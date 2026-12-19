//! Editing scenes, actors, triggers and doors, speech, settings, variables and custom
//! scripts. Every function returns a new project (project.rs); the files stay the source of
//! truth, in the formats of schemas/.

use serde_json::{Value, json};

use crate::project::Project;

mod doors;
mod vars;
pub use doors::*;
pub use vars::*;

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

pub(crate) fn scene_path(p: &Project, name: &str) -> String {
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
    if let Some((_, o)) = crate::objects::in_scene(p, id).first() {
        return Err(format!("{} starts in this scene: give it another (its inspector's Starts in) first.", o["name"].as_str().unwrap_or("An object")));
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

/// The name a new actor of `sprite` gets: its sprite's ("Actor" for none).
fn actor_base(p: &Project, sprite: &str) -> String {
    sprites(p).into_iter().find(|s| s["id"] == sprite).and_then(|s| s["name"].as_str().map(str::to_owned)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Actor".to_owned())
}

/// A name for an actor of `sprite` in `scene`: the sprite's, numbered after the first ("Old
/// man", "Old man 2"), and not one another actor there (other than `skip`) has.
fn actor_name(p: &Project, scene: &str, sprite: &str, skip: Option<&str>) -> String {
    let base = actor_base(p, sprite);
    let taken: Vec<String> = scene_by_id(p, scene).map_or(vec![], |s| {
        s.scene["actors"].as_object().into_iter().flatten().filter(|(k, _)| Some(k.as_str()) != skip).filter_map(|(_, a)| a["name"].as_str().map(str::to_owned)).collect()
    });
    (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|n| !taken.contains(n)).unwrap()
}

/// Whether `name` is one an actor of `sprite` was given (its sprite's name, maybe numbered),
/// or the editor's old "Actor 1": not one chosen by hand.
fn default_actor_name(p: &Project, sprite: &str, name: &str) -> bool {
    ["Actor".to_owned(), actor_base(p, sprite)].iter().any(|base| {
        name == base || name.strip_prefix(base.as_str()).and_then(|r| r.strip_prefix(' ')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Give an actor another sprite. A name it was given for its old sprite follows the new one;
/// a name chosen by hand stays.
pub fn set_actor_sprite(p: &Project, scene: &str, actor: &str, sprite: &str) -> Project {
    let Some(a) = scene_by_id(p, scene).map(|s| s.scene["actors"][actor].clone()).filter(|a| a.is_object()) else { return p.clone() };
    let rename = default_actor_name(p, a["sprite"].as_str().unwrap_or(""), a["name"].as_str().unwrap_or(""));
    let name = rename.then(|| actor_name(p, scene, sprite, Some(actor)));
    update_scene(p, scene, |s| {
        s["actors"][actor]["sprite"] = sprite.into();
        if let Some(n) = &name {
            s["actors"][actor]["name"] = n.clone().into();
        }
    })
}

/// A new actor of `sprite` at x, y, named after its sprite ("Old man", then "Old man 2" in
/// the same scene), so searching for the sprite's name finds it too.
pub fn add_actor(p: &Project, scene: &str, sprite: &str, x: i64, y: i64) -> (Project, String) {
    let id = new_id(p, "a");
    let name = actor_name(p, scene, sprite, None);
    let p = update_scene(p, scene, |s| {
        insert(s, "actors", &id, json!({ "name": name, "sprite": sprite, "x": x, "y": y, "direction": "down" }))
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

pub(crate) fn file_for(p: &Project, dir: &str, name: &str) -> String {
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
        assert!((a.0 - 100).abs().max((a.1 - 80).abs()) >= 28, "{a:?}");
        let (p, _) = add_actor(&p, &second, "sp_hero", a.0, a.1);
        let b = free_spot(&p, &second);
        assert!((b.0 - a.0).abs().max((b.1 - a.1).abs()) >= 28, "{a:?} {b:?}");
        let s = scene_by_id(&p, &second).unwrap().scene;
        assert!(!is_solid(&s, b.0 as usize / 8, (b.1 - 1) as usize / 8));
        // The start counts in the start scene.
        let c = free_spot(&p, "sc_start");
        assert!((c.0 - 100).abs().max((c.1 - 90).abs()) >= 28, "{c:?}");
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
        // A door in the top wall: the bottom wall has no opening, so it arrives at the
        // cellar's doorway on the left.
        let (p, top) = add_trigger(&p, "sc_start", 96, 0, 16, 8);
        assert_eq!(default_arrival(&p, "sc_start", &top, &third), (32, 79));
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
        // Named after its sprite, numbered after one of that name in the scene.
        let name = |p: &Project, scene: &str, a: &str| scene_by_id(p, scene).unwrap().scene["actors"][a]["name"].clone();
        assert_eq!(room["actors"]["a_old_man"]["name"], "Old man");
        assert_eq!(name(&s, "sc_room", &a), "Old man 2");
        let (g, b) = add_actor(&p, "sc_garden", "sp_old_man", 50, 50);
        assert_eq!(name(&g, "sc_garden", &b), "Old man", "the first in its scene");
        let (g, b) = add_actor(&g, "sc_garden", "sp_missing", 50, 50);
        assert_eq!(name(&g, "sc_garden", &b), "Actor", "no sprite of that id");
        // Another sprite: a given name follows it, one chosen by hand stays.
        let q = set_actor_sprite(&s, "sc_room", &a, "sp_hero");
        assert_eq!(name(&q, "sc_room", &a), "Hero");
        assert_eq!(scene_by_id(&q, "sc_room").unwrap().scene["actors"][&a]["sprite"], "sp_hero");
        let q = set_actor_sprite(&q, "sc_room", &a, "sp_old_man");
        assert_eq!(name(&q, "sc_room", &a), "Old man 2", "the other Old man keeps its name");
        let q = set_actor_sprite(&g, "sc_garden", &b, "sp_hero");
        assert_eq!(name(&q, "sc_garden", &b), "Hero", "the old Actor too");
        let q = set_actor_sprite(&p, "sc_room", "a_old_man", "sp_hero");
        assert_eq!(name(&q, "sc_room", "a_old_man"), "Hero", "Old man was its sprite's name");
        let hand = update_scene(&s, "sc_room", |sc| sc["actors"][&a]["name"] = "Shopkeeper".into());
        assert_eq!(name(&set_actor_sprite(&hand, "sc_room", &a, "sp_hero"), "sc_room", &a), "Shopkeeper");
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
