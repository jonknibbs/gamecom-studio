//! Editing scenes, actors, triggers and settings. Every function returns a new project
//! (project.rs); the files stay the source of truth, in the formats of schemas/.

use serde_json::{Value, json};

use crate::project::Project;

pub const GRID_W: usize = 25;
pub const GRID_H: usize = 20;
pub const DIRS: [&str; 4] = ["down", "up", "left", "right"];

/// A scene file and its scene.
pub struct SceneFile {
    pub path: String,
    pub scene: Value,
}

impl SceneFile {
    pub fn id(&self) -> &str {
        self.scene["id"].as_str().unwrap_or("?")
    }
    pub fn name(&self) -> &str {
        self.scene["name"].as_str().unwrap_or("?")
    }
}

pub fn scenes(p: &Project) -> Vec<SceneFile> {
    p.files_in("scenes")
        .into_iter()
        .filter(|f| f.ends_with(".json"))
        .filter_map(|path| Some(SceneFile { scene: p.read_json(&path).filter(|s| s["id"].is_string())?, path }))
        .collect()
}

pub fn scene_by_id(p: &Project, id: &str) -> Option<SceneFile> {
    scenes(p).into_iter().find(|s| s.id() == id)
}

/// The JSON objects in one of the asset folders (sprites, backgrounds), with an id.
fn objects(p: &Project, dir: &str) -> Vec<Value> {
    p.files_in(dir)
        .into_iter()
        .filter(|f| f.ends_with(".json"))
        .filter_map(|f| p.read_json(&f).filter(|v| v["id"].is_string()))
        .collect()
}

pub fn sprites(p: &Project) -> Vec<Value> {
    objects(p, "sprites")
}

pub fn backgrounds(p: &Project) -> Vec<Value> {
    objects(p, "backgrounds")
}

pub fn project_json(p: &Project) -> Value {
    p.read_json("project.json").unwrap_or(Value::Null)
}

pub fn update_project_json(p: &Project, f: impl FnOnce(&mut Value)) -> Project {
    let mut j = project_json(p);
    f(&mut j);
    p.with_json("project.json", &j)
}

/// Apply `f` to the scene and write it back.
pub fn update_scene(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some(mut s) = scene_by_id(p, id) else { return p.clone() };
    f(&mut s.scene);
    p.with_json(&s.path, &s.scene)
}

/// An id no JSON file mentions: `prefix_n`.
pub fn new_id(p: &Project, prefix: &str) -> String {
    let text: String = p
        .files
        .iter()
        .filter(|(k, _)| k.ends_with(".json"))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    (1..).map(|n| format!("{prefix}_{n}")).find(|id| !text.contains(&format!("\"{id}\""))).unwrap()
}

/// The walled room of new projects: a gap in the right wall's rows 9-10 is a doorway.
pub fn room_wall(cx: usize, cy: usize) -> bool {
    (cx == 0 || cy == 0 || cy == GRID_H - 1 || cx == GRID_W - 1) && !(cx == GRID_W - 1 && (9..=10).contains(&cy))
}

pub fn room_collision() -> Vec<String> {
    (0..GRID_H).map(|cy| (0..GRID_W).map(|cx| if room_wall(cx, cy) { '#' } else { '.' }).collect()).collect()
}

fn scene_path(p: &Project, name: &str) -> String {
    let stem: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let stem = stem.trim_matches('_');
    let stem = if stem.is_empty() { "scene" } else { stem };
    (1..)
        .map(|n| if n == 1 { format!("scenes/{stem}.json") } else { format!("scenes/{stem}_{n}.json") })
        .find(|path| !p.files.contains_key(path))
        .unwrap()
}

/// A new scene with the first background, right of the others in the world view.
pub fn add_scene(p: &Project, name: &str) -> (Project, String) {
    let id = new_id(p, "sc");
    let bg = backgrounds(p).first().and_then(|b| b["id"].as_str().map(str::to_owned)).unwrap_or("bg_room".into());
    let right = scenes(p).iter().map(|s| s.scene["world"]["x"].as_i64().unwrap_or(0)).max().map_or(0, |x| x + 240);
    let collision: Vec<String> =
        if bg == "bg_room" { room_collision() } else { vec![".".repeat(GRID_W); GRID_H] };
    let scene = json!({
        "format": "gcs-scene",
        "version": 1,
        "id": id,
        "name": name,
        "type": "topdown",
        "world": { "x": right, "y": 0 },
        "background": bg,
        "collision": collision,
    });
    (p.with_json(&scene_path(p, name), &scene), id)
}

/// Remove a scene; refused (with the reason) for the start scene.
pub fn delete_scene(p: &Project, id: &str) -> Result<Project, String> {
    if project_json(p)["start"]["scene"] == id {
        return Err("The game starts in this scene: pick another start scene first.".into());
    }
    Ok(match scene_by_id(p, id) {
        Some(s) => p.with_file(&s.path, None),
        None => p.clone(),
    })
}

pub fn is_solid(scene: &Value, cx: usize, cy: usize) -> bool {
    scene["collision"][cy].as_str().and_then(|r| r.as_bytes().get(cx).copied()) == Some(b'#')
}

pub fn set_cell(scene: &mut Value, cx: usize, cy: usize, solid: bool) {
    if !scene["collision"].is_array() {
        scene["collision"] = json!(vec![".".repeat(GRID_W); GRID_H]);
    }
    if let Some(row) = scene["collision"][cy].as_str() {
        let mut b = row.as_bytes().to_vec();
        if let Some(c) = b.get_mut(cx) {
            *c = if solid { b'#' } else { b'.' };
        }
        scene["collision"][cy] = Value::String(String::from_utf8(b).unwrap());
    }
}

/// Insert into a keyed collection (actors, triggers), creating it if needed.
fn insert(scene: &mut Value, key: &str, id: &str, v: Value) {
    if !scene[key].is_object() {
        scene[key] = json!({});
    }
    scene[key][id] = v;
}

pub fn add_actor(p: &Project, scene: &str, sprite: &str, x: i64, y: i64) -> (Project, String) {
    let id = new_id(p, "a");
    let n = scene_by_id(p, scene).map_or(0, |s| s.scene["actors"].as_object().map_or(0, |o| o.len())) + 1;
    let p = update_scene(p, scene, |s| {
        insert(s, "actors", &id, json!({ "name": format!("Actor {n}"), "sprite": sprite, "x": x, "y": y, "direction": "down" }))
    });
    (p, id)
}

pub fn add_trigger(p: &Project, scene: &str, x: i64, y: i64, w: i64, h: i64) -> (Project, String) {
    let id = new_id(p, "t");
    let n = scene_by_id(p, scene).map_or(0, |s| s.scene["triggers"].as_object().map_or(0, |o| o.len())) + 1;
    let p = update_scene(p, scene, |s| {
        insert(s, "triggers", &id, json!({ "name": format!("Trigger {n}"), "rect": { "x": x, "y": y, "w": w, "h": h } }))
    });
    (p, id)
}

/// What a trigger does when entered, as the editor can show it.
#[derive(Debug, PartialEq, Eq)]
pub enum Door {
    /// No enter script: free to become a door.
    None,
    /// A plain door: its enter script is one scene change.
    To { scene: String, x: i64, y: i64 },
    /// A script of its own, with this many events.
    Script(usize),
}

pub fn door_of(trigger: &Value) -> Door {
    let Some(enter) = trigger["scripts"]["enter"].as_array().filter(|a| !a.is_empty()) else { return Door::None };
    match &enter[..] {
        [e] if e["type"] == "scene.change" => Door::To {
            scene: e["scene"].as_str().unwrap_or("").to_owned(),
            x: e["x"].as_i64().unwrap_or(100),
            y: e["y"].as_i64().unwrap_or(80),
        },
        _ => Door::Script(enter.len()),
    }
}

/// Make a trigger a door to `to` (scene, arrival x, y), or clear its enter script.
pub fn set_door(p: &Project, scene: &str, trigger: &str, to: Option<(&str, i64, i64)>) -> Project {
    let event = new_id(p, "e");
    update_scene(p, scene, |s| {
        let t = &mut s["triggers"][trigger];
        let id = t["scripts"]["enter"][0]["id"].as_str().map_or(event, str::to_owned);
        if !t["scripts"].is_object() {
            t["scripts"] = json!({});
        }
        match to {
            Some((scene, x, y)) => {
                t["scripts"]["enter"] =
                    json!([{ "id": id, "type": "scene.change", "scene": scene, "x": x, "y": y, "transition": "none" }])
            }
            None => {
                t["scripts"].as_object_mut().unwrap().remove("enter");
            }
        }
    })
}

/// What an actor's talk script is, as the editor can show it.
#[derive(Debug, PartialEq, Eq)]
pub enum Speech {
    None,
    /// One text box event: its pages, joined by blank lines.
    Says(String),
    Script(usize),
}

pub fn speech_of(actor: &Value) -> Speech {
    let Some(s) = actor["scripts"]["interact"].as_array().filter(|a| !a.is_empty()) else { return Speech::None };
    match &s[..] {
        [e] if e["type"] == "text.show" => Speech::Says(
            e["pages"].as_array().map_or(vec![], |p| p.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>()).join("\n\n"),
        ),
        _ => Speech::Script(s.len()),
    }
}

/// The pages of what an actor says: split at blank lines.
pub fn pages(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split("\n\n")
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Set the actor's talk script to saying `text`; "" removes it.
pub fn set_speech(p: &Project, scene: &str, actor: &str, text: &str) -> Project {
    let event = new_id(p, "e");
    let pages = pages(text);
    update_scene(p, scene, |s| {
        let a = &mut s["actors"][actor];
        let id = a["scripts"]["interact"][0]["id"].as_str().map_or(event, str::to_owned);
        if !a["scripts"].is_object() {
            a["scripts"] = json!({});
        }
        if pages.is_empty() {
            a["scripts"].as_object_mut().unwrap().remove("interact");
        } else {
            a["scripts"]["interact"] = json!([{ "id": id, "type": "text.show", "pages": pages }]);
        }
    })
}

/// Remove an actor or trigger (`key` is "actors" or "triggers").
pub fn remove(p: &Project, scene: &str, key: &str, id: &str) -> Project {
    update_scene(p, scene, |s| {
        if let Some(o) = s[key].as_object_mut() {
            o.remove(id);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    #[test]
    fn ids_scenes_and_walls() {
        let p = example();
        assert_eq!(new_id(&p, "sc"), "sc_1");
        assert_eq!(new_id(&p, "e_m"), "e_m_1");
        let (q, id) = add_scene(&p, "Cellar");
        let s = scene_by_id(&q, &id).unwrap();
        assert_eq!(s.path, "scenes/cellar.json");
        assert_eq!(s.scene["world"]["x"], 480);
        assert!(add_scene(&q, "Cellar").0.files.contains_key("scenes/cellar_2.json"));
        assert!(delete_scene(&q, "sc_room").unwrap_err().contains("starts in this scene"));
        assert!(scene_by_id(&delete_scene(&q, &id).unwrap(), &id).is_none());
        let r = update_scene(&p, "sc_room", |s| set_cell(s, 5, 5, true));
        assert!(is_solid(&scene_by_id(&r, "sc_room").unwrap().scene, 5, 5));
        assert_eq!(room_collision().iter().filter(|r| r.len() == GRID_W).count(), GRID_H);
    }

    #[test]
    fn doors_and_speech() {
        let p = example();
        let room = scene_by_id(&p, "sc_room").unwrap().scene;
        assert_eq!(door_of(&room["triggers"]["t_door"]), Door::To { scene: "sc_garden".into(), x: 15, y: 83 });
        assert_eq!(speech_of(&room["actors"]["a_old_man"]), Speech::Script(5));
        let (q, t) = add_trigger(&p, "sc_room", 10, 10, 8, 8);
        let trig = |p: &Project| scene_by_id(p, "sc_room").unwrap().scene["triggers"][&t].clone();
        assert_eq!(door_of(&trig(&q)), Door::None);
        let r = set_door(&q, "sc_room", &t, Some(("sc_garden", 50, 60)));
        assert_eq!(door_of(&trig(&r)), Door::To { scene: "sc_garden".into(), x: 50, y: 60 });
        assert_eq!(door_of(&trig(&set_door(&r, "sc_room", &t, None))), Door::None);
        let (s, a) = add_actor(&p, "sc_room", "sp_old_man", 50, 50);
        let t2 = set_speech(&s, "sc_room", &a, "Hello!\n\nSecond box.");
        let actor = |p: &Project| scene_by_id(p, "sc_room").unwrap().scene["actors"][&a].clone();
        assert_eq!(actor(&t2)["scripts"]["interact"][0]["pages"], json!(["Hello!", "Second box."]));
        assert_eq!(speech_of(&actor(&t2)), Speech::Says("Hello!\n\nSecond box.".into()));
        assert_eq!(speech_of(&actor(&set_speech(&t2, "sc_room", &a, ""))), Speech::None);
        assert!(scene_by_id(&remove(&t2, "sc_room", "actors", &a), "sc_room").unwrap().scene["actors"].get(&a).is_none());
    }
}
