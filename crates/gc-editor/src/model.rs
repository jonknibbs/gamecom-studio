//! Editing scenes, actors, triggers and doors, speech, settings, variables and custom
//! scripts. Every function returns a new project (project.rs); the files stay the source of
//! truth, in the formats of schemas/.

use serde_json::{Value, json};

use crate::project::Project;

pub const GRID_W: usize = 25;
pub const GRID_H: usize = 20;
pub const DIRS: [&str; 4] = ["down", "up", "left", "right"];
/// The ways a projectile flies: the facings and the diagonals.
pub const WAYS: [&str; 8] = ["up", "down", "left", "right", "up_left", "up_right", "down_left", "down_right"];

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

/// Every animation name the project's sprites have, sorted.
pub fn animation_names(p: &Project) -> Vec<String> {
    let mut v: Vec<String> = sprites(p).iter().flat_map(|s| s["animations"].as_object().into_iter().flatten().map(|(k, _)| k.clone())).collect();
    v.sort();
    v.dedup();
    v
}

/// Every signal an animation frame sends, sorted.
pub fn signal_names(p: &Project) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for s in sprites(p) {
        for a in s["animations"].as_object().into_iter().flatten().map(|(_, a)| a) {
            for set in a["facings"].as_object().into_iter().flatten().map(|(_, f)| f) {
                for f in set.as_array().into_iter().flatten() {
                    for e in f["events"].as_array().into_iter().flatten() {
                        if e["type"] == "signal"
                            && let Some(n) = e["name"].as_str()
                        {
                            v.push(n.to_owned());
                        }
                    }
                }
            }
        }
    }
    v.sort();
    v.dedup();
    v
}

pub fn backgrounds(p: &Project) -> Vec<Value> {
    objects(p, "backgrounds")
}

/// Music (`music/*.json`) and sound effects (`sounds/*.json`).
pub fn music(p: &Project) -> Vec<Value> {
    objects(p, "music")
}

pub fn sound_effects(p: &Project) -> Vec<Value> {
    objects(p, "sounds")
}

pub fn project_json(p: &Project) -> Value {
    p.read_json("project.json").unwrap_or(Value::Null)
}

pub fn update_project_json(p: &Project, f: impl FnOnce(&mut Value)) -> Project {
    let mut j = project_json(p);
    f(&mut j);
    p.with_json("project.json", &j)
}

/// The project as Play from here builds it: starting in `scene` with the player's origin at
/// x, y, facing the start's way. The project itself keeps its start.
pub fn play_from(p: &Project, scene: &str, x: i64, y: i64) -> Project {
    update_project_json(p, |j| {
        j["start"]["scene"] = scene.into();
        j["start"]["x"] = x.into();
        j["start"]["y"] = y.into();
    })
}

/// The project with variables starting at other values (Play here's starting values): the
/// game's (a flag at 0 or 1) and scene `scene`'s, each kept within its min and max. Ids that
/// are no longer variables are left out.
pub fn with_starting_values(p: &Project, scene: &str, values: &std::collections::BTreeMap<String, i32>) -> Project {
    let j = project_json(p);
    let (game, local): (Vec<_>, Vec<_>) = values.iter().partition(|(id, _)| j["variables"].get(id.as_str()).is_some());
    let q = update_project_json(p, |j| {
        for (id, v) in &game {
            let var = &mut j["variables"][id.as_str()];
            var["initial"] = if var["kind"] == "flag" {
                (**v != 0).into()
            } else {
                let lo = var["min"].as_i64().unwrap_or(-32768) as i32;
                let hi = var["max"].as_i64().unwrap_or(32767) as i32;
                (**v).clamp(lo, hi.max(lo)).into()
            };
        }
    });
    update_scene(&q, scene, |s| {
        for (id, v) in &local {
            if let Some(var) = s["variables"].get_mut(id.as_str()) {
                var["initial"] = (**v).into();
            }
        }
    })
}

/// Apply `f` to the scene and write it back.
pub fn update_scene(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some(mut s) = scene_by_id(p, id) else { return p.clone() };
    f(&mut s.scene);
    p.with_json(&s.path, &s.scene)
}

/// "1 actor", "2 actors": a count and its noun.
pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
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

/// The room turned round, its doorway in the left wall: new scenes' room, so the start room's
/// doorway leads into a room entered from the left, with no gap leading nowhere.
pub fn room_left_collision() -> Vec<String> {
    room_collision().into_iter().map(|r| r.chars().rev().collect()).collect()
}

/// The new room's background id; `with_left_room` adds it.
pub const ROOM_LEFT: &str = "bg_room_left";

/// The project with background `ROOM_LEFT`: the Room background's picture turned round.
fn with_left_room(p: &Project) -> Project {
    if backgrounds(p).iter().any(|b| b["id"] == ROOM_LEFT) {
        return p.clone();
    }
    let room = backgrounds(p).into_iter().find(|b| b["id"] == "bg_room");
    let source = room.as_ref().and_then(|b| b["source"].as_str()).and_then(|s| p.files.get(s));
    let png = match source.map(|d| gc_studio::image::decode_png(d)) {
        Some(Ok(img)) => {
            let px = (0..img.h).flat_map(|y| (0..img.w).rev().map(move |x| (x, y))).map(|(x, y)| img.px[y * img.w + x]).collect();
            gc_studio::image::encode_rgba(&gc_studio::image::Rgba { w: img.w, h: img.h, px })
        }
        _ => {
            let r = crate::template::room_pens();
            let mut m = r.clone();
            for y in 0..r.h {
                for x in 0..r.w {
                    m.px[y * r.w + x] = r.px[y * r.w + r.w - 1 - x];
                }
            }
            gc_studio::image::encode_png(&m, false)
        }
    };
    let stem = (1..).map(|n| if n == 1 { "room_left".to_owned() } else { format!("room_left_{n}") });
    let stem = stem.into_iter().find(|s| !p.files.contains_key(&format!("backgrounds/{s}.json"))).unwrap();
    p.with_file(&format!("backgrounds/{stem}.png"), Some(png)).with_json(
        &format!("backgrounds/{stem}.json"),
        &json!({ "format": "gcs-background", "version": 1, "id": ROOM_LEFT, "name": "Room, door on the left", "source": format!("backgrounds/{stem}.png") }),
    )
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

/// The width and height a PNG says it is, from its header.
pub fn png_size(png: &[u8]) -> Option<(usize, usize)> {
    if png.len() < 24 || &png[12..16] != b"IHDR" {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
    Some((be(16), be(20)))
}

/// A JPEG's width and height, from its frame header.
pub fn jpeg_size(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF {
            return None;
        }
        let m = d[i + 1];
        let len = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        // SOF0-SOF15, except DHT (C4), JPG (C8) and DAC (CC).
        if (0xC0..=0xCF).contains(&m) && ![0xC4, 0xC8, 0xCC].contains(&m) {
            let h = u16::from_be_bytes([d[i + 5], d[i + 6]]) as usize;
            let w = u16::from_be_bytes([d[i + 7], d[i + 8]]) as usize;
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

/// A PNG's or JPEG's width and height.
pub fn picture_size(d: &[u8]) -> Option<(usize, usize)> {
    png_size(d).or_else(|| jpeg_size(d))
}

/// A background's size in pixels once its import settings crop and scale it.
pub fn background_value_size(p: &Project, b: &Value) -> Option<(usize, usize)> {
    let (w, h) = b["source"].as_str().and_then(|src| p.files.get(src)).and_then(|d| picture_size(d))?;
    Some(gc_studio::image::reframed_size(w, h, &crate::images::import_of(b)))
}

/// The size of background `id` in pixels (one screen if it can't be read).
pub fn background_size(p: &Project, id: &str) -> (usize, usize) {
    backgrounds(p).iter().find(|b| b["id"] == id).and_then(|b| background_value_size(p, b)).unwrap_or((200, 160))
}

/// A scene's size in pixels: its background's.
pub fn scene_size(p: &Project, scene: &Value) -> (usize, usize) {
    background_size(p, scene["background"].as_str().unwrap_or(""))
}

/// Make a scene's collision `cols` cells across and `rows` down, keeping the cells it has
/// (new ones open).
pub fn fit_collision(scene: &mut Value, cols: usize, rows: usize) {
    let old: Vec<String> = scene["collision"].as_array().map_or(vec![], |a| a.iter().filter_map(|r| r.as_str().map(str::to_owned)).collect());
    if old.len() == rows && old.iter().all(|r| r.len() == cols) {
        return;
    }
    let fitted: Vec<String> = (0..rows)
        .map(|y| {
            let r = old.get(y).map_or("", String::as_str);
            let mut b: Vec<u8> = r.bytes().take(cols).collect();
            b.resize(cols, OPEN);
            String::from_utf8(b).unwrap()
        })
        .collect();
    scene["collision"] = json!(fitted);
}

/// A new game's Room: background `bg_room`, one screen.
fn has_room(p: &Project) -> bool {
    backgrounds(p).iter().any(|b| b["id"] == "bg_room") && background_size(p, "bg_room") == (200, 160)
}

/// The backgrounds a new scene can have, id and name, the one it gets unless another is picked
/// first: in a new game the Room with its doorway on the left (made when picked, if it isn't
/// there yet), then every background.
pub fn new_scene_backgrounds(p: &Project) -> Vec<(String, String)> {
    let mut out = vec![];
    let all = backgrounds(p);
    if has_room(p) && !all.iter().any(|b| b["id"] == ROOM_LEFT) {
        out.push((ROOM_LEFT.to_owned(), "Room, door on the left".to_owned()));
    }
    let mut rest: Vec<(String, String)> = all
        .iter()
        .filter_map(|b| Some((b["id"].as_str()?.to_owned(), b["name"].as_str().or(b["id"].as_str())?.to_owned())))
        .collect();
    // The turned room first when it is there already, as when it is offered.
    rest.sort_by_key(|(id, _)| id != ROOM_LEFT);
    out.extend(rest);
    out
}

/// A new scene with the first of `new_scene_backgrounds`, right of the others in the world view.
pub fn add_scene(p: &Project, name: &str) -> (Project, String) {
    let bg = new_scene_backgrounds(p).first().map(|(id, _)| id.clone());
    add_scene_on(p, name, bg.as_deref())
}

/// A new scene on background `bg`. The Room and the Room turned round (`with_left_room`,
/// made if need be) come with their walls; any other background with none.
pub fn add_scene_on(p: &Project, name: &str, bg: Option<&str>) -> (Project, String) {
    let id = new_id(p, "sc");
    let right = scenes(p).iter().map(|s| s.scene["world"]["x"].as_i64().unwrap_or(0)).max().map_or(0, |x| x + 240);
    let bg = bg.unwrap_or("bg_room").to_owned();
    let (p, collision) = if bg == ROOM_LEFT && (has_room(p) || backgrounds(p).iter().any(|b| b["id"] == ROOM_LEFT)) {
        (with_left_room(p), room_left_collision())
    } else if bg == "bg_room" && has_room(p) {
        (p.clone(), room_collision())
    } else {
        let (w, h) = background_size(p, &bg);
        (p.clone(), vec![".".repeat(w / 8); h / 8])
    };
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
    (p.with_json(&scene_path(&p, name), &scene), id)
}

/// Remove a scene; refused (with the reason) for the start scene.
pub fn delete_scene(p: &Project, id: &str) -> Result<Project, String> {
    let j = project_json(p);
    if j["start"]["scene"] == id {
        return Err("The game starts in this scene: pick another start scene first.".into());
    }
    if let Some(&n) = level_numbers(p, id).first() {
        return Err(format!("Level {n} is in this scene: take it out of the levels (Game settings) first."));
    }
    if j["levels"]["after"]["scene"] == id {
        return Err("The game goes here after the last level: pick another in Game settings first.".into());
    }
    Ok(match scene_by_id(p, id) {
        Some(s) => p.with_file(&s.path, None),
        None => p.clone(),
    })
}

pub fn is_solid(scene: &Value, cx: usize, cy: usize) -> bool {
    cell(scene, cx, cy) == WALL
}

/// Collision cells, as the scene file writes them.
pub const OPEN: u8 = b'.';
pub const WALL: u8 = b'#';
/// Platformers: stood on from above, passed through from below.
pub const ONE_WAY: u8 = b'-';
/// Platformers: climbed with Up and Down.
pub const LADDER: u8 = b'H';

/// The cell at cx, cy ('.' where the grid has none).
pub fn cell(scene: &Value, cx: usize, cy: usize) -> u8 {
    scene["collision"][cy].as_str().and_then(|r| r.as_bytes().get(cx).copied()).unwrap_or(OPEN)
}

pub fn set_cell(scene: &mut Value, cx: usize, cy: usize, solid: bool) {
    set_cell_to(scene, cx, cy, if solid { WALL } else { OPEN });
}

pub fn set_cell_to(scene: &mut Value, cx: usize, cy: usize, ch: u8) {
    if !scene["collision"].is_array() {
        scene["collision"] = json!(vec![".".repeat(GRID_W); GRID_H]);
    }
    if let Some(row) = scene["collision"][cy].as_str() {
        let mut b = row.as_bytes().to_vec();
        if let Some(c) = b.get_mut(cx) {
            *c = ch;
        }
        scene["collision"][cy] = Value::String(String::from_utf8(b).unwrap());
    }
}

/// Change a scene's kind. One-way and ladder cells work only in platformers: other kinds turn
/// them back into open cells. The number of cells cleared comes back too.
pub fn set_kind(scene: &mut Value, kind: &str) -> usize {
    scene["type"] = kind.into();
    if kind == "platformer" {
        return 0;
    }
    let mut cleared = 0;
    if let Some(rows) = scene["collision"].as_array_mut() {
        for r in rows {
            if let Some(s) = r.as_str() {
                cleared += s.bytes().filter(|&c| c == ONE_WAY || c == LADDER).count();
                *r = Value::String(s.replace([ONE_WAY as char, LADDER as char], "."));
            }
        }
    }
    cleared
}

/// Set how an actor moves itself. Static leaves no `movement` at all; a moving type keeps the
/// speed it had, or starts at half a pixel a tick.
pub fn set_movement(actor: &mut Value, ty: &str) {
    if ty == "static" {
        if let Some(o) = actor.as_object_mut() {
            o.remove("movement");
        }
        return;
    }
    let speed = actor["movement"]["speed"].as_f64().unwrap_or(0.5);
    actor["movement"] = json!({ "type": ty, "speed": speed });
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

/// The touch grid: 13 columns over 200 pixels, 10 rows of 16.
pub const TOUCH_COLS: i64 = 13;
pub const TOUCH_ROWS: i64 = 10;

/// The screen x where touch column `c` starts (c = 13: the right edge).
pub fn touch_x(c: i64) -> i64 {
    (c * 200 + TOUCH_COLS - 1) / TOUCH_COLS
}

/// The touch cell holding screen pixel x, y (as the emulator maps the stylus).
pub fn touch_cell(x: i64, y: i64) -> (i64, i64) {
    (x.clamp(0, 199) * TOUCH_COLS / 200, y.clamp(0, 159) * TOUCH_ROWS / 160)
}

/// A touch region's cells: col, row, cols, rows.
pub fn touch_cells(t: &Value) -> (i64, i64, i64, i64) {
    let g = |k: &str, d: i64| t[k].as_i64().unwrap_or(d);
    (g("col", 0), g("row", 0), g("cols", 1), g("rows", 1))
}

/// Its screen rectangle: x, y, w, h.
pub fn touch_rect(t: &Value) -> (i64, i64, i64, i64) {
    let (c, r, cs, rs) = touch_cells(t);
    (touch_x(c), r * 16, touch_x(c + cs) - touch_x(c), rs * 16)
}

/// Add a touch region over the cells from (c0, r0) to (c1, r1), either way round.
pub fn add_touch_region(p: &Project, scene: &str, (c0, r0): (i64, i64), (c1, r1): (i64, i64)) -> (Project, String) {
    let id = new_id(p, "tr");
    let n = scene_by_id(p, scene).map_or(0, |s| s.scene["touchRegions"].as_object().map_or(0, |o| o.len())) + 1;
    let (col, row) = (c0.min(c1), r0.min(r1));
    let (cols, rows) = ((c0 - c1).abs() + 1, (r0 - r1).abs() + 1);
    let p = update_scene(p, scene, |s| {
        insert(s, "touchRegions", &id, json!({ "name": format!("Touch {n}"), "col": col, "row": row, "cols": cols, "rows": rows }))
    });
    (p, id)
}

/// Move a touch region so its top-left cell is (col, row), kept on the grid.
pub fn move_touch_region(p: &Project, scene: &str, id: &str, col: i64, row: i64) -> Project {
    update_scene(p, scene, |s| {
        let t = &mut s["touchRegions"][id];
        let (_, _, cs, rs) = touch_cells(t);
        t["col"] = col.clamp(0, TOUCH_COLS - cs).into();
        t["row"] = row.clamp(0, TOUCH_ROWS - rs).into();
    })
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
/// A trigger keeps the name it was given; a default one ("Trigger 2") or one this named
/// ("Door to Shop") follows where the door leads.
pub fn set_door(p: &Project, scene: &str, trigger: &str, to: Option<(&str, i64, i64)>) -> Project {
    let event = new_id(p, "e");
    let names: Vec<String> = scenes(p).iter().map(|s| format!("Door to {}", s.name())).collect();
    let to_name = to.and_then(|(t, ..)| scene_by_id(p, t)).map(|s| format!("Door to {}", s.name()));
    update_scene(p, scene, |s| {
        let t = &mut s["triggers"][trigger];
        let name = t["name"].as_str().unwrap_or("");
        let default = name.strip_prefix("Trigger ").is_some_and(|n| n.parse::<u32>().is_ok()) || name.is_empty();
        if default || names.iter().any(|n| n == name) {
            match &to_name {
                Some(n) => t["name"] = n.clone().into(),
                None if !default => t["name"] = "Trigger".into(),
                None => {}
            }
        }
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

/// A door that leads into a scene: where it is and where the player arrives.
#[derive(Debug, PartialEq, Eq)]
pub struct Arrival {
    pub from: String,
    pub from_name: String,
    pub trigger: String,
    pub x: i64,
    pub y: i64,
}

/// The doors (plain ones, from any scene) that lead into `scene`.
pub fn arrivals(p: &Project, scene: &str) -> Vec<Arrival> {
    let mut out = vec![];
    for s in scenes(p) {
        for (id, t) in s.scene["triggers"].as_object().into_iter().flatten() {
            if let Door::To { scene: to, x, y } = door_of(t)
                && to == scene
            {
                out.push(Arrival { from: s.id().to_owned(), from_name: s.name().to_owned(), trigger: id.clone(), x, y });
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn opposite(self) -> Edge {
        match self {
            Edge::Left => Edge::Right,
            Edge::Right => Edge::Left,
            Edge::Top => Edge::Bottom,
            Edge::Bottom => Edge::Top,
        }
    }
}

type Rect = (i64, i64, i64, i64);

fn rect_of(t: &Value) -> Rect {
    let g = |k: &str| t["rect"][k].as_i64().unwrap_or(0);
    (g("x"), g("y"), g("w").max(1), g("h").max(1))
}

/// The scene edge nearest a rectangle.
fn nearest_edge((x, y, w, h): Rect, (sw, sh): (i64, i64)) -> Edge {
    [(x, Edge::Left), (sw - x - w, Edge::Right), (y, Edge::Top), (sh - y - h, Edge::Bottom)]
        .into_iter()
        .min_by_key(|&(d, _)| d)
        .unwrap()
        .1
}

/// Where the player stands just inside an opening `r` on edge `e`: 16 pixels clear of it,
/// across it at `along` (the player's feet y for side walls, x for the top and bottom) kept
/// within it, so the hitbox (6 high, above the feet) fits the opening.
fn inside((x, y, w, h): Rect, e: Edge, along: i64) -> (i64, i64) {
    let feet = along.clamp(y + 7, (y + h - 2).max(y + 7));
    let mid = along.clamp(x + 6, (x + w - 6).max(x + 6));
    match e {
        Edge::Left => (x + w + 16, feet),
        Edge::Right => (x - 16, feet),
        Edge::Top => (mid, y + h + 16),
        Edge::Bottom => (mid, y - 16),
    }
}

/// The open cells of `scene`'s edge `e`, as pixel rectangles a run each.
fn openings(scene: &Value, (sw, sh): (i64, i64), e: Edge) -> Vec<Rect> {
    let (cols, rows) = (sw / 8, sh / 8);
    type CellAt = Box<dyn Fn(i64) -> (i64, i64)>;
    let (n, cell_at): (i64, CellAt) = match e {
        Edge::Left => (rows, Box::new(|i| (0, i))),
        Edge::Right => (rows, Box::new(move |i| (cols - 1, i))),
        Edge::Top => (cols, Box::new(|i| (i, 0))),
        Edge::Bottom => (cols, Box::new(move |i| (i, rows - 1))),
    };
    let mut runs: Vec<(i64, i64)> = vec![];
    for i in 0..n {
        let (cx, cy) = cell_at(i);
        if is_solid(scene, cx as usize, cy as usize) {
            continue;
        }
        match runs.last_mut() {
            Some((_, end)) if *end == i => *end = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    runs.into_iter()
        .map(|(a, b)| {
            let ((x0, y0), (x1, y1)) = (cell_at(a), cell_at(b - 1));
            (x0 * 8, y0 * 8, (x1 - x0 + 1) * 8, (y1 - y0 + 1) * 8)
        })
        .collect()
}

/// The player's hitbox (about 10 across, 6 high above the feet) at x, y is clear of walls and
/// inside the scene.
fn clear_at(scene: &Value, (sw, sh): (i64, i64), x: i64, y: i64) -> bool {
    x - 5 >= 0 && x + 5 < sw && y - 6 >= 0 && y <= sh && [x - 5, x + 5].iter().all(|&px| [y - 1, y - 6].iter().all(|&py| !is_solid(scene, px as usize / 8, py as usize / 8)))
}

/// Where a door from trigger `trigger` in scene `from` brings the player into scene `to`, as
/// a door is first made: just inside `to`'s door back to `from` if it has one; otherwise just
/// inside the opening in the wall facing the door (the left wall for a door on the right), or
/// by that wall if it has none. Never in the middle, where the player could walk straight
/// back through a door.
pub fn default_arrival(p: &Project, from: &str, trigger: &str, to: &str) -> (i64, i64) {
    let (Some(f), Some(t)) = (scene_by_id(p, from), scene_by_id(p, to)) else { return (100, 80) };
    let size = |s: &Value| {
        let (w, h) = scene_size(p, s);
        (w as i64, h as i64)
    };
    let (fsize, tsize) = (size(&f.scene), size(&t.scene));
    let src = rect_of(&f.scene["triggers"][trigger]);
    let src_edge = nearest_edge(src, fsize);
    let (feet, mid) = (inside(src, Edge::Left, src.1 + src.3 - 2).1, src.0 + src.2 / 2);
    let along = |e: Edge| if matches!(e, Edge::Left | Edge::Right) { feet } else { mid };
    let fits = |(x, y): (i64, i64)| clear_at(&t.scene, tsize, x, y);

    let back = t.scene["triggers"].as_object().into_iter().flatten().find(|(id, tr)| {
        !(to == from && id.as_str() == trigger) && matches!(door_of(tr), Door::To { scene, .. } if scene == from)
    });
    if let Some((_, tr)) = back {
        let r = rect_of(tr);
        let e = nearest_edge(r, tsize);
        let spot = inside(r, e, along(e));
        if fits(spot) {
            return spot;
        }
    }
    let e = src_edge.opposite();
    let a = along(e);
    let dist = |r: &Rect| if matches!(e, Edge::Left | Edge::Right) { (r.1 + r.3 / 2 - a).abs() } else { (r.0 + r.2 / 2 - a).abs() };
    // Each opening with the cell inside it, where a door drawn over it reaches
    // (`scene::reach_in`), so the player arrives where a door drawn there later would leave it.
    let mut runs: Vec<Rect> = openings(&t.scene, tsize, e)
        .into_iter()
        .map(|(x, y, w, h)| match e {
            Edge::Left => (x, y, w + 8, h),
            Edge::Right => (x - 8, y, w + 8, h),
            Edge::Top => (x, y, w, h + 8),
            Edge::Bottom => (x, y - 8, w, h + 8),
        })
        .collect();
    runs.sort_by_key(dist);
    if let Some(spot) = runs.iter().map(|r| inside(*r, e, a)).find(|&s| fits(s)) {
        return spot;
    }
    // No opening: by the wall, past its first cell.
    let (tw, th) = tsize;
    let spot = match e {
        Edge::Left => (24, a.clamp(8, th - 2)),
        Edge::Right => (tw - 24, a.clamp(8, th - 2)),
        Edge::Top => (a.clamp(8, tw - 8), 24),
        Edge::Bottom => (a.clamp(8, tw - 8), th - 16),
    };
    if fits(spot) { spot } else { free_spot(p, to) }
}

/// Where a new actor goes in `scene`: the floor spot nearest the middle that is clear of
/// walls and at least 20 pixels from the start, the arrival points and the other actors.
pub fn free_spot(p: &Project, scene: &str) -> (i64, i64) {
    let Some(sf) = scene_by_id(p, scene) else { return (100, 80) };
    let s = &sf.scene;
    let pj = project_json(p);
    let mut taken: Vec<(i64, i64)> = arrivals(p, scene).iter().map(|a| (a.x, a.y)).collect();
    if pj["start"]["scene"] == scene {
        taken.push((pj["start"]["x"].as_i64().unwrap_or(0), pj["start"]["y"].as_i64().unwrap_or(0)));
    }
    for a in s["actors"].as_object().into_iter().flatten().map(|(_, a)| a) {
        taken.push((a["x"].as_i64().unwrap_or(0), a["y"].as_i64().unwrap_or(0)));
    }
    let floor = |x: i64, y: i64| [y - 1, y - 12].iter().all(|&py| !is_solid(s, x as usize / 8, py as usize / 8));
    let mut spots: Vec<(i64, i64)> = (2..24).flat_map(|cx| (3..20).map(move |cy| (cx * 8 + 4, cy * 8))).collect();
    spots.sort_by_key(|&(x, y)| ((x - 100).pow(2) + (y - 80).pow(2), x, y));
    spots
        .into_iter()
        .find(|&(x, y)| floor(x, y) && taken.iter().all(|&(tx, ty)| (tx - x).abs().max((ty - y).abs()) >= 20))
        .unwrap_or((100, 80))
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

// ------------------------------------------------------------------ custom scripts

/// A custom script file (scripts/*.json): callable from any script, with up to 4 parameters.
pub struct ScriptFile {
    pub path: String,
    pub value: Value,
}

impl ScriptFile {
    pub fn id(&self) -> &str {
        self.value["id"].as_str().unwrap_or("?")
    }
    pub fn name(&self) -> &str {
        self.value["name"].as_str().unwrap_or("?")
    }
}

/// The event with id `id`, wherever it is: the event, its place (for its names), and where it
/// is, to read: the scene and the actor, trigger or touch region, or the custom script.
pub fn find_event(p: &Project, id: &str) -> Option<(Value, crate::expr::Place, String)> {
    fn search<'v>(v: &'v Value, id: &str) -> Option<&'v Value> {
        match v {
            Value::Object(o) => {
                if o.get("id").and_then(Value::as_str) == Some(id) && o.contains_key("type") {
                    return Some(v);
                }
                o.values().find_map(|x| search(x, id))
            }
            Value::Array(a) => a.iter().find_map(|x| search(x, id)),
            _ => None,
        }
    }
    for s in scenes(p) {
        let place = |actor: Option<String>| crate::expr::Place { scene: Some(s.id().to_owned()), actor, custom: None };
        for kind in ["actors", "triggers", "touchRegions"] {
            for (oid, o) in s.scene[kind].as_object().into_iter().flatten() {
                if let Some(e) = search(&o["scripts"], id) {
                    let actor = (kind == "actors").then(|| oid.clone());
                    return Some((e.clone(), place(actor), format!("{} · {}", s.name(), o["name"].as_str().unwrap_or(oid))));
                }
            }
        }
        if let Some(e) = search(&s.scene["scripts"], id) {
            return Some((e.clone(), place(None), s.name().to_owned()));
        }
    }
    custom_scripts(p).into_iter().find_map(|c| {
        let e = search(&c.value["script"], id)?.clone();
        Some((e, crate::expr::Place { scene: None, actor: None, custom: Some(c.id().to_owned()) }, format!("script {}", c.name())))
    })
}

pub fn custom_scripts(p: &Project) -> Vec<ScriptFile> {
    p.files_in("scripts")
        .into_iter()
        .filter(|f| f.ends_with(".json"))
        .filter_map(|path| Some(ScriptFile { value: p.read_json(&path).filter(|s| s["id"].is_string())?, path }))
        .collect()
}

fn file_for(p: &Project, dir: &str, name: &str) -> String {
    let stem: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let stem = stem.trim_matches('_');
    let stem = if stem.is_empty() { dir.trim_end_matches('s') } else { stem };
    (1..)
        .map(|n| if n == 1 { format!("{dir}/{stem}.json") } else { format!("{dir}/{stem}_{n}.json") })
        .find(|path| !p.files.contains_key(path))
        .unwrap()
}

pub fn add_custom_script(p: &Project, name: &str) -> (Project, String) {
    let id = new_id(p, "scr");
    let v = json!({ "format": "gcs-script", "version": 1, "id": id, "name": name, "params": [], "script": [] });
    (p.with_json(&file_for(p, "scripts", name), &v), id)
}

pub fn update_custom_script(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some(mut s) = custom_scripts(p).into_iter().find(|s| s.id() == id) else { return p.clone() };
    f(&mut s.value);
    p.with_json(&s.path, &s.value)
}

pub fn delete_custom_script(p: &Project, id: &str) -> Project {
    match custom_scripts(p).into_iter().find(|s| s.id() == id) {
        Some(s) => p.with_file(&s.path, None),
        None => p.clone(),
    }
}

/// Add a parameter (at most 4); returns None when full.
pub fn add_param(p: &Project, script: &str) -> Option<(Project, String)> {
    let s = custom_scripts(p).into_iter().find(|s| s.id() == script)?;
    let n = s.value["params"].as_array().map_or(0, |a| a.len());
    if n >= 4 {
        return None;
    }
    let id = new_id(p, "prm");
    let name = unique_name(p, "param");
    let q = update_custom_script(p, script, |v| {
        if !v["params"].is_array() {
            v["params"] = json!([]);
        }
        v["params"].as_array_mut().unwrap().push(json!({ "id": id, "name": name }));
    });
    Some((q, id))
}

// ------------------------------------------------------------------ variables

/// Who a variable belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    /// project.json: global variables and flags.
    Game,
    Scene(String),
    Actor(String, String),
}

/// Every name variables, constants and parameters use, with the id that has it.
fn all_names(p: &Project) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut add = |o: &Value| {
        for (id, x) in o.as_object().into_iter().flatten() {
            out.push((x["name"].as_str().unwrap_or("").to_owned(), id.clone()));
        }
    };
    let pj = project_json(p);
    add(&pj["variables"]);
    add(&pj["constants"]);
    for s in scenes(p) {
        add(&s.scene["variables"]);
        for a in s.scene["actors"].as_object().into_iter().flatten().map(|(_, a)| a) {
            add(&a["variables"]);
        }
    }
    for s in custom_scripts(p) {
        for x in s.value["params"].as_array().into_iter().flatten() {
            out.push((x["name"].as_str().unwrap_or("").to_owned(), x["id"].as_str().unwrap_or("").to_owned()));
        }
    }
    out
}

/// `base_1`, `base_2`, ...: the first no variable, constant or parameter has.
pub fn unique_name(p: &Project, base: &str) -> String {
    let names = all_names(p);
    (1..).map(|n| format!("{base}_{n}")).find(|n| !names.iter().any(|x| &x.0 == n)).unwrap()
}

/// Whether `name` can name the variable `id`: a word expressions can use, not taken.
pub fn check_name(p: &Project, id: &str, name: &str) -> Result<(), String> {
    let ok = name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !ok {
        return Err("letters, digits and _, starting with a letter (up to 32)".into());
    }
    if crate::expr::KEYWORDS.contains(&name) {
        return Err(format!("\"{name}\" is a word expressions use"));
    }
    if all_names(p).iter().any(|(n, other)| n == name && other != id) {
        return Err(format!("something else is called \"{name}\""));
    }
    Ok(())
}

/// The file and the JSON pointer of the `variables` (or `constants`) object holding `id`.
fn var_home(p: &Project, id: &str) -> Option<(String, String)> {
    let pj = project_json(p);
    for k in ["variables", "constants"] {
        if pj[k].get(id).is_some() {
            return Some(("project.json".into(), format!("/{k}")));
        }
    }
    for s in scenes(p) {
        if s.scene["variables"].get(id).is_some() {
            return Some((s.path, "/variables".into()));
        }
        for (a, x) in s.scene["actors"].as_object().into_iter().flatten() {
            if x["variables"].get(id).is_some() {
                return Some((s.path.clone(), format!("/actors/{a}/variables")));
            }
        }
    }
    None
}

/// Change a variable or constant wherever it lives.
pub fn update_var(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some((file, ptr)) = var_home(p, id) else { return p.clone() };
    let Some(mut root) = p.read_json(&file) else { return p.clone() };
    if let Some(v) = root.pointer_mut(&format!("{ptr}/{id}")) {
        f(v);
    }
    p.with_json(&file, &root)
}

/// The save layout changed: old saves must read as no save.
fn bump_layout(j: &mut Value) {
    let v = j["save"]["layoutVersion"].as_u64().unwrap_or(0);
    j["save"]["layoutVersion"] = (v % 255 + 1).into();
}

/// A program id for a game that saves: not 0000 (no saves), and not one whose security check
/// bytes all fall in the code banks (table row 10), so the cart always packs.
pub fn fresh_program_id(seed: &str) -> u16 {
    let mut h: u32 = 2166136261;
    for b in seed.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let mut id = (h ^ (h >> 16)) as u16;
    while id == 0 || gc_pack::checksum_for(id) & 0xF == 10 {
        id = id.wrapping_add(1);
    }
    id
}

/// Tick or untick "saved" on a global variable. The layout version goes up, and a game that
/// starts saving with program id 0000 gets an id of its own.
pub fn set_saved(p: &Project, id: &str, saved: bool) -> Project {
    let q = update_var(p, id, |v| {
        if saved {
            v["saved"] = true.into();
        } else if let Some(o) = v.as_object_mut() {
            o.remove("saved");
        }
    });
    update_project_json(&q, |j| {
        bump_layout(j);
        if saved {
            give_program_id(j);
        }
    })
}

/// A game that starts saving with program id 0000 gets an id of its own.
fn give_program_id(j: &mut Value) {
    if j["cart"]["programId"].as_str().is_none_or(|s| s == "0000") {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let seed = format!("{}{nanos}", j["cart"]["name"]);
        j["cart"]["programId"] = format!("{:04X}", fresh_program_id(&seed)).into();
    }
}

// ---------------------------------------------------------------- the level list
// project.json's levels (gc_studio::project::Arrival): list, after, saved, password.

/// The levels, in order (level 1 first): each a scene, x, y and maybe a direction.
pub fn levels(p: &Project) -> Vec<Value> {
    project_json(p)["levels"]["list"].as_array().cloned().unwrap_or_default()
}

/// The numbers (1 for the first) of the levels in scene `id`.
pub fn level_numbers(p: &Project, id: &str) -> Vec<usize> {
    levels(p).iter().enumerate().filter(|(_, l)| l["scene"] == id).map(|(i, _)| i + 1).collect()
}

/// Write the list, f applied. A saved level takes the bits 0 to the number of levels need,
/// so when that changes the layout version goes up.
fn update_levels(p: &Project, f: impl FnOnce(&mut Vec<Value>)) -> Project {
    let mut list = levels(p);
    let before = gc_studio::save_width(0, list.len() as i32);
    f(&mut list);
    let after = gc_studio::save_width(0, list.len() as i32);
    update_project_json(p, |j| {
        if !j["levels"].is_object() {
            j["levels"] = json!({});
        }
        j["levels"]["list"] = json!(list);
        if before != after && j["levels"]["saved"] == true {
            bump_layout(j);
        }
    })
}

/// A new level at the end, in scene `id`: the player arrives at the scene's middle (or at
/// the start, in the start scene), facing down.
pub fn add_level(p: &Project, id: &str) -> Project {
    let j = project_json(p);
    let (x, y) = if j["start"]["scene"] == id {
        (j["start"]["x"].as_i64().unwrap_or(0), j["start"]["y"].as_i64().unwrap_or(0))
    } else {
        let (w, h) = scene_by_id(p, id).map_or((200, 160), |s| scene_size(p, &s.scene));
        (w as i64 / 2, h as i64 / 2)
    };
    update_levels(p, |l| l.push(json!({ "scene": id, "x": x, "y": y, "direction": "down" })))
}

/// Level `from` (0 for the first) moved to be level `to`, the others closing up.
pub fn move_level(p: &Project, from: usize, to: usize) -> Project {
    update_levels(p, |l| {
        if from < l.len() && to < l.len() {
            let v = l.remove(from);
            l.insert(to, v);
        }
    })
}

pub fn remove_level(p: &Project, i: usize) -> Project {
    update_levels(p, |l| {
        if i < l.len() {
            l.remove(i);
        }
    })
}

/// Change level `i` (0 for the first).
pub fn update_level(p: &Project, i: usize, f: impl FnOnce(&mut Value)) -> Project {
    update_levels(p, |l| {
        if let Some(v) = l.get_mut(i) {
            f(v);
        }
    })
}

/// Where the game goes after the last level: a scene (the player at its middle, as it
/// faced), or None for the start.
pub fn set_levels_after(p: &Project, scene: Option<&str>) -> Project {
    let at = scene.map(|id| {
        let (w, h) = scene_by_id(p, id).map_or((200, 160), |s| scene_size(p, &s.scene));
        json!({ "scene": id, "x": w / 2, "y": h / 2 })
    });
    update_project_json(p, |j| {
        if !j["levels"].is_object() {
            j["levels"] = json!({ "list": [] });
        }
        match at {
            Some(a) => j["levels"]["after"] = a,
            None => {
                j["levels"].as_object_mut().unwrap().remove("after");
            }
        }
    })
}

/// Keep the level in the save (the layout version goes up; a game that starts saving gets a
/// program id), or in the password (first).
pub fn set_level_kept(p: &Project, key: &str, on: bool) -> Project {
    update_project_json(p, |j| {
        if !j["levels"].is_object() {
            j["levels"] = json!({ "list": [] });
        }
        if on {
            j["levels"][key] = true.into();
        } else {
            j["levels"].as_object_mut().unwrap().remove(key);
        }
        if key == "saved" {
            bump_layout(j);
            if on {
                give_program_id(j);
            }
        } else if !j["save"]["layoutVersion"].is_u64() {
            j["save"]["layoutVersion"] = 1.into();
        }
    })
}

/// The variables in the password (project.json's save.password), in order.
pub fn password_vars(p: &Project) -> Vec<String> {
    project_json(p)["save"]["password"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_owned)).collect()
}

/// Put a global variable in the password (at the end) or take it out. Unlike "saved", this
/// leaves the layout version alone, so the game's saves still load.
pub fn set_in_password(p: &Project, id: &str, on: bool) -> Project {
    let mut list = password_vars(p);
    list.retain(|x| x != id);
    if on {
        list.push(id.to_owned());
    }
    update_project_json(p, |j| {
        if list.is_empty() {
            if let Some(s) = j["save"].as_object_mut() {
                s.remove("password");
            }
        } else {
            if !j["save"]["layoutVersion"].is_u64() {
                j["save"]["layoutVersion"] = 1.into();
            }
            j["save"]["password"] = json!(list);
        }
    })
}

/// Set or clear a number's range (min, max); its starting value is kept inside it. A saved
/// number's range is part of the save layout.
pub fn set_range(p: &Project, id: &str, range: Option<(i64, i64)>) -> Project {
    let mut saved = false;
    let q = update_var(p, id, |v| {
        saved = v["saved"] == true;
        let o = v.as_object_mut().unwrap();
        match range {
            Some((lo, hi)) => {
                let (lo, hi) = (lo.min(hi), lo.max(hi));
                o.insert("min".into(), lo.into());
                o.insert("max".into(), hi.into());
                let init = o.get("initial").and_then(Value::as_i64).unwrap_or(0).clamp(lo, hi);
                o.insert("initial".into(), init.into());
            }
            None => {
                o.remove("min");
                o.remove("max");
            }
        }
    });
    if saved { update_project_json(&q, bump_layout) } else { q }
}

pub fn delete_var(p: &Project, id: &str) -> Project {
    let Some((file, ptr)) = var_home(p, id) else { return p.clone() };
    let Some(mut root) = p.read_json(&file) else { return p.clone() };
    let mut saved = false;
    if let Some(o) = root.pointer_mut(&ptr).and_then(|o| o.as_object_mut()) {
        saved = o.remove(id).is_some_and(|v| v["saved"] == true);
        if o.is_empty() && file != "project.json" {
            let (holder, key) = ptr.rsplit_once('/').unwrap();
            if let Some(h) = root.pointer_mut(holder).and_then(|h| h.as_object_mut()) {
                h.remove(key);
            }
        }
    }
    if saved {
        bump_layout(&mut root); // saved variables are globals, in project.json
    }
    let q = p.with_json(&file, &root);
    if password_vars(&q).iter().any(|x| x == id) { set_in_password(&q, id, false) } else { q }
}

/// A new global number or flag.
pub fn add_global(p: &Project, flag: bool) -> (Project, String) {
    let id = new_id(p, "v");
    let name = unique_name(p, if flag { "flag" } else { "number" });
    let v = if flag { json!({ "name": name, "kind": "flag" }) } else { json!({ "name": name, "kind": "number" }) };
    (update_project_json(p, |j| insert(j, "variables", &id, v)), id)
}

pub fn add_constant(p: &Project) -> (Project, String) {
    let id = new_id(p, "k");
    let name = unique_name(p, "constant");
    (update_project_json(p, |j| insert(j, "constants", &id, json!({ "name": name, "value": 0 }))), id)
}

/// A scene variable (at most 32) or actor variable (at most 4).
pub fn add_local(p: &Project, owner: &Owner) -> Result<(Project, String), String> {
    let id = new_id(p, "v");
    let name = unique_name(p, "local");
    let (scene, max) = match owner {
        Owner::Game => return Ok(add_global(p, false)),
        Owner::Scene(s) => (s, 32),
        Owner::Actor(s, _) => (s, 4),
    };
    let sc = scene_by_id(p, scene).ok_or("no such scene")?;
    let holder = match owner {
        Owner::Actor(_, a) => &sc.scene["actors"][a],
        _ => &sc.scene,
    };
    if holder["variables"].as_object().is_some_and(|o| o.len() >= max) {
        return Err(format!("{max} is the most it can have"));
    }
    let q = update_scene(p, scene, |s| {
        let h = match owner {
            Owner::Actor(_, a) => &mut s["actors"][a],
            _ => s,
        };
        insert(h, "variables", &id, json!({ "name": name, "initial": 0 }));
    });
    Ok((q, id))
}

#[cfg(test)]
mod tests {
    #[test]
    fn starting_values_change_only_the_copy_and_keep_in_range() {
        let p = crate::template::blank_project("T");
        let p = update_project_json(&p, |j| {
            j["variables"]["v_n"] = serde_json::json!({ "name": "n", "kind": "number", "initial": 1, "min": 0, "max": 10 });
            j["variables"]["v_f"] = serde_json::json!({ "name": "f", "kind": "flag" });
        });
        let p = update_scene(&p, "sc_start", |s| s["variables"] = serde_json::json!({ "v_s": { "name": "s", "initial": 0 } }));
        let values = [("v_n", 50), ("v_f", 1), ("v_s", -3), ("v_gone", 4)].map(|(k, v)| (k.to_owned(), v)).into_iter().collect();
        let q = with_starting_values(&p, "sc_start", &values);
        let j = project_json(&q);
        assert_eq!((j["variables"]["v_n"]["initial"].as_i64(), j["variables"]["v_f"]["initial"].as_bool()), (Some(10), Some(true)), "kept to its max; a flag ticked");
        assert_eq!(scene_by_id(&q, "sc_start").unwrap().scene["variables"]["v_s"]["initial"], -3);
        assert!(j["variables"].get("v_gone").is_none() && !scene_by_id(&q, "sc_start").unwrap().scene.to_string().contains("v_gone"));
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    use super::*;
    use crate::project::tests::example;

    #[test]
    fn levels_are_added_moved_removed_and_kept() {
        let p = example();
        let scenes_of = |p: &Project| levels(p).iter().map(|l| l["scene"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        let p = add_level(&p, "sc_garden");
        let p = add_level(&p, "sc_room");
        let p = add_level(&p, "sc_garden");
        assert_eq!(scenes_of(&p), ["sc_garden", "sc_room", "sc_garden"]);
        assert_eq!(level_numbers(&p, "sc_garden"), [1, 3]);
        // In the start scene, the player arrives at the start; elsewhere at the middle.
        let start = &project_json(&p)["start"];
        assert_eq!((levels(&p)[1]["x"].clone(), levels(&p)[1]["y"].clone()), (start["x"].clone(), start["y"].clone()));
        let (w, h) = scene_size(&p, &scene_by_id(&p, "sc_garden").unwrap().scene);
        assert_eq!(levels(&p)[0], json!({ "scene": "sc_garden", "x": w / 2, "y": h / 2, "direction": "down" }));
        let q = move_level(&p, 2, 0);
        assert_eq!(scenes_of(&q), ["sc_garden", "sc_garden", "sc_room"]);
        let q = move_level(&q, 0, 2);
        assert_eq!(scenes_of(&q), ["sc_garden", "sc_room", "sc_garden"]);
        let q = remove_level(&q, 1);
        assert_eq!(scenes_of(&q), ["sc_garden", "sc_garden"]);
        // A scene holding a level, or after them, can't be deleted.
        assert!(delete_scene(&p, "sc_garden").unwrap_err().contains("Level 1"));
        let r = set_levels_after(&remove_level(&remove_level(&q, 0), 0), Some("sc_garden"));
        assert!(delete_scene(&r, "sc_garden").unwrap_err().contains("after the last level"));
        assert!(delete_scene(&set_levels_after(&r, None), "sc_garden").is_ok());
        // Keeping the level in the save changes the layout (and gives a program id); so does
        // a list long enough to need another bit, but not one that doesn't.
        let v = |p: &Project| project_json(p)["save"]["layoutVersion"].as_u64();
        let k = set_level_kept(&p, "saved", true);
        assert_ne!(project_json(&k)["cart"]["programId"], "0000");
        assert_ne!(v(&k), v(&p));
        let four = add_level(&k, "sc_room"); // 0-3 to 0-4: 2 bits to 3
        assert_ne!(v(&four), v(&k));
        let moved = move_level(&four, 0, 1);
        assert_eq!(v(&moved), v(&four), "the same count");
        let pw = set_level_kept(&p, "password", true);
        assert_eq!(project_json(&pw)["levels"]["password"], true);
        let b = gc_studio::build(&k.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    }

    #[test]
    fn password_variables() {
        let p = crate::template::blank_project("Pw");
        let (p, gold) = add_global(&p, false);
        let (p, key) = add_global(&p, true);
        let p = set_in_password(&p, &gold, true);
        let p = set_in_password(&p, &key, true);
        assert_eq!(password_vars(&p), [gold.clone(), key.clone()]);
        assert_eq!(project_json(&p)["save"]["layoutVersion"], 1, "a save section needs one");
        let saved = set_saved(&p, &gold, true);
        let v = project_json(&saved)["save"]["layoutVersion"].clone();
        assert_eq!(project_json(&set_in_password(&saved, &gold, false))["save"]["layoutVersion"], v, "saves still load");
        assert!(gc_studio::build(&p.mem_files()).is_ok());
        let q = delete_var(&p, &gold);
        assert_eq!(password_vars(&q), std::slice::from_ref(&key), "a deleted variable leaves the password");
        let q = set_in_password(&q, &key, false);
        assert!(project_json(&q)["save"].get("password").is_none());
    }

    #[test]
    fn saving_variables() {
        let p = crate::template::blank_project("Saver");
        let (p, gold) = add_global(&p, false);
        let (p, key) = add_global(&p, true);
        let version = |p: &Project| project_json(p)["save"]["layoutVersion"].as_u64();
        let id = |p: &Project| project_json(p)["cart"]["programId"].as_str().unwrap().to_owned();
        assert_eq!((version(&p), id(&p).as_str()), (None, "0000"));

        // Ticking "saved" raises the layout version, and the game gets a program id.
        let p = set_saved(&p, &gold, true);
        assert_eq!(version(&p), Some(1));
        let pid = u16::from_str_radix(&id(&p), 16).unwrap();
        assert!(pid != 0 && gc_pack::checksum_for(pid) & 0xF != 10, "{pid:04X}");
        let p = set_saved(&p, &key, true);
        assert_eq!((version(&p), id(&p)), (Some(2), format!("{pid:04X}")), "the id stays");

        // A range keeps the starting value inside it; on a saved number it's a new layout.
        let p = update_var(&p, &gold, |v| v["initial"] = 500.into());
        let p = set_range(&p, &gold, Some((100, 0)));
        let g = &project_json(&p)["variables"][&gold];
        assert_eq!((g["min"].as_i64(), g["max"].as_i64(), g["initial"].as_i64()), (Some(0), Some(100), Some(100)));
        assert_eq!(version(&p), Some(3));
        let p = set_range(&p, &gold, None);
        assert!(project_json(&p)["variables"][&gold].get("min").is_none());

        // Deleting a saved variable changes the layout too; unticking does.
        let p = delete_var(&p, &key);
        assert_eq!(version(&p), Some(5));
        let q = set_saved(&p, &gold, false);
        assert!(project_json(&q)["variables"][&gold].get("saved").is_none());

        // The game builds, and counts its saved bits.
        let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert_eq!(b.usage.save_bits, 16);
    }

    #[test]
    fn arrivals_and_free_spots() {
        let p = crate::template::blank_project("T");
        let (p, second) = add_scene(&p, "Second");
        let (p, door) = add_trigger(&p, "sc_start", 192, 72, 8, 16);
        let p = set_door(&p, "sc_start", &door, Some((&second, 100, 80)));
        assert_eq!(
            arrivals(&p, &second),
            [Arrival { from: "sc_start".into(), from_name: "Start".into(), trigger: door, x: 100, y: 80 }]
        );
        assert!(arrivals(&p, "sc_start").is_empty());
        // Clear of the arrival point, then of the first actor too; never on a wall.
        let a = free_spot(&p, &second);
        assert!((a.0 - 100).abs().max((a.1 - 80).abs()) >= 20, "{a:?}");
        let (p, _) = add_actor(&p, &second, "sp_hero", a.0, a.1);
        let b = free_spot(&p, &second);
        assert!((b.0 - a.0).abs().max((b.1 - a.1).abs()) >= 20, "{a:?} {b:?}");
        let s = scene_by_id(&p, &second).unwrap().scene;
        assert!(!is_solid(&s, b.0 as usize / 8, (b.1 - 1) as usize / 8));
        // The start counts in the start scene.
        let c = free_spot(&p, "sc_start");
        assert!((c.0 - 100).abs().max((c.1 - 90).abs()) >= 20, "{c:?}");
    }

    #[test]
    fn new_rooms_open_on_the_left_and_doors_arrive_beside_them() {
        let p = crate::template::blank_project("T");
        let (p, shop) = add_scene(&p, "Shop");
        let s = scene_by_id(&p, &shop).unwrap().scene;
        assert_eq!(s["background"], ROOM_LEFT);
        assert_eq!(s["collision"], json!(room_left_collision()));
        assert!(is_solid(&s, GRID_W - 1, 9) && !is_solid(&s, 0, 9), "the doorway is on the left");
        // The picture is the room's, turned round.
        let png = |path: &str| gc_studio::image::decode_png(&p.files[path]).unwrap();
        let (a, b) = (png("backgrounds/room.png"), png("backgrounds/room_left.png"));
        assert!((0..160).all(|y| (0..200).all(|x| a.px[y * 200 + x] == b.px[y * 200 + 199 - x])));
        let (p, third) = add_scene(&p, "Cellar");
        assert_eq!(scene_by_id(&p, &third).unwrap().scene["background"], ROOM_LEFT);
        assert_eq!(backgrounds(&p).len(), 2, "one turned room, shared");

        // The start room's doorway leads in by the shop's; the shop's back out by the start's.
        // Doors as the scene editor draws them over a doorway, a cell further in (`reach_in`).
        let (p, door) = add_trigger(&p, "sc_start", 184, 72, 16, 16);
        assert_eq!(default_arrival(&p, "sc_start", &door, &shop), (32, 86), "16 clear of where its door will be");
        let p = set_door(&p, "sc_start", &door, Some((&shop, 32, 86)));
        let (p, back) = add_trigger(&p, &shop, 0, 72, 16, 16);
        assert_eq!(default_arrival(&p, &shop, &back, "sc_start"), (168, 86), "16 clear of the door in");
        // A door in the top wall arrives by the bottom wall, which has no opening.
        let (p, top) = add_trigger(&p, "sc_start", 96, 0, 16, 8);
        assert_eq!(default_arrival(&p, "sc_start", &top, &third), (104, 144));
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    #[test]
    fn doors_are_named_for_where_they_lead() {
        assert_eq!((count(1, "actor", "actors"), count(0, "actor", "actors")), ("1 actor".into(), "0 actors".into()));
        let p = crate::template::blank_project("T");
        let (p, shop) = add_scene(&p, "Shop");
        let (p, cellar) = add_scene(&p, "Cellar");
        let (p, door) = add_trigger(&p, "sc_start", 184, 72, 16, 16);
        let name = |p: &Project| scene_by_id(p, "sc_start").unwrap().scene["triggers"][&door]["name"].clone();
        assert_eq!(name(&p), "Trigger 1");
        let p = set_door(&p, "sc_start", &door, Some((&shop, 32, 86)));
        assert_eq!(name(&p), "Door to Shop");
        let p = set_door(&p, "sc_start", &door, Some((&cellar, 32, 86)));
        assert_eq!(name(&p), "Door to Cellar", "follows a new target");
        let q = set_door(&p, "sc_start", &door, None);
        assert_eq!(name(&q), "Trigger", "no longer a door");
        // A name of the user's own stays.
        let p = update_scene(&p, "sc_start", |s| s["triggers"][&door]["name"] = "Trapdoor".into());
        let p = set_door(&p, "sc_start", &door, Some((&shop, 32, 86)));
        assert_eq!(name(&p), "Trapdoor");
    }

    #[test]
    fn a_new_scene_picks_its_background() {
        let p = crate::template::blank_project("T");
        let names = |p: &Project| new_scene_backgrounds(p).into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        assert_eq!(names(&p), ["Room, door on the left", "Room"], "the turned room offered before it exists");
        let (p, a) = add_scene_on(&p, "Right", Some("bg_room"));
        let s = scene_by_id(&p, &a).unwrap().scene;
        assert_eq!((s["background"].as_str(), s["collision"].clone()), (Some("bg_room"), json!(room_collision())), "the Room, walls and all");
        assert_eq!(backgrounds(&p).len(), 1, "nothing made for it");
        let (p, b) = add_scene(&p, "Left");
        assert_eq!(scene_by_id(&p, &b).unwrap().scene["background"], ROOM_LEFT);
        assert_eq!(names(&p), ["Room, door on the left", "Room"], "listed once it exists, still first");
        let (p, c) = add_scene_on(&p, "Again", Some(ROOM_LEFT));
        assert_eq!(scene_by_id(&p, &c).unwrap().scene["collision"], json!(room_left_collision()));
        assert_eq!(backgrounds(&p).len(), 2);
    }

    #[test]
    fn variables_and_custom_scripts() {
        let p = example();
        let (q, v) = add_global(&p, false);
        assert_eq!(project_json(&q)["variables"][&v], json!({ "name": "number_1", "kind": "number" }));
        assert!(check_name(&q, &v, "talks").unwrap_err().contains("something else"));
        assert!(check_name(&q, &v, "number_1").is_ok(), "its own name");
        assert!(check_name(&q, &v, "2x").is_err());
        assert!(check_name(&q, &v, "and").is_err());
        let q = update_var(&q, &v, |x| x["name"] = "gold".into());
        assert_eq!(project_json(&q)["variables"][&v]["name"], "gold");
        let q = delete_var(&q, &v);
        assert!(project_json(&q)["variables"].get(&v).is_none());
        let (q, k) = add_constant(&q);
        assert_eq!(project_json(&q)["constants"][&k]["name"], "constant_1");

        let owner = Owner::Actor("sc_room".into(), "a_old_man".into());
        let mut q = q;
        for _ in 0..4 {
            q = add_local(&q, &owner).unwrap().0;
        }
        assert!(add_local(&q, &owner).unwrap_err().contains("4 is the most"));
        let (q, sv) = add_local(&q, &Owner::Scene("sc_garden".into())).unwrap();
        assert_eq!(scene_by_id(&q, "sc_garden").unwrap().scene["variables"][&sv]["initial"], 0);
        let q = delete_var(&q, &sv);
        assert!(scene_by_id(&q, "sc_garden").unwrap().scene.get("variables").is_none(), "an empty variables goes");

        let (q, s) = add_custom_script(&q, "Give gold");
        assert!(q.files.contains_key("scripts/give_gold.json"));
        let (q, prm) = add_param(&q, &s).unwrap();
        assert_eq!(custom_scripts(&q)[0].value["params"][0]["id"], prm.as_str());
        let mut r = q.clone();
        for _ in 0..3 {
            r = add_param(&r, &s).unwrap().0;
        }
        assert!(add_param(&r, &s).is_none());
        assert!(custom_scripts(&delete_custom_script(&q, &s)).is_empty());
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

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

    #[test]
    fn a_bigger_background_fits_the_collision_to_it() {
        let png = gc_studio::image::encode_png(&gc_studio::image::Pens { w: 400, h: 240, px: vec![0; 400 * 240] }, false);
        assert_eq!(png_size(&png), Some((400, 240)));
        let mut scene = json!({ "collision": ["#.#", "..."] });
        fit_collision(&mut scene, 5, 3);
        assert_eq!(scene["collision"], json!(["#.#..", ".....", "....."]), "cells kept, the rest open");
        fit_collision(&mut scene, 2, 1);
        assert_eq!(scene["collision"], json!(["#."]));
        let mut fitted = scene.clone();
        fit_collision(&mut fitted, 2, 1);
        assert_eq!(fitted, scene, "already that size: unchanged");
    }

    #[test]
    fn movement_and_hits() {
        let p = example();
        let (p, a) = add_actor(&p, "sc_room", "sp_old_man", 50, 50);
        let actor = |p: &Project| scene_by_id(p, "sc_room").unwrap().scene["actors"][&a].clone();
        let q = update_scene(&p, "sc_room", |s| set_movement(&mut s["actors"][&a], "patrol"));
        assert_eq!(actor(&q)["movement"], json!({ "type": "patrol", "speed": 0.5 }));
        // Another type keeps the speed; static leaves no movement.
        let q = update_scene(&q, "sc_room", |s| s["actors"][&a]["movement"]["speed"] = 2.0.into());
        let q = update_scene(&q, "sc_room", |s| set_movement(&mut s["actors"][&a], "wander"));
        assert_eq!(actor(&q)["movement"], json!({ "type": "wander", "speed": 2.0 }));
        assert!(actor(&update_scene(&q, "sc_room", |s| set_movement(&mut s["actors"][&a], "static"))).get("movement").is_none());
        // What the inspector writes compiles: the wanderer, in group 2, hit by the player.
        let q = update_scene(&q, "sc_room", |s| {
            s["actors"][&a]["collisionGroup"] = "2".into();
            s["actors"][&a]["hitBy"] = json!(["player"]);
            s["actors"][&a]["scripts"] = json!({ "hit": [{ "id": "e_hit1", "type": "actor.remove", "actor": "$self" }] });
            s["playerHitBy"] = json!(["2"]);
        });
        let b = gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert!(b.source.contains("OP_AMOVET") && b.source.contains("OP_AHIT") && b.source.contains("OP_AREMOVE"));
    }
}
