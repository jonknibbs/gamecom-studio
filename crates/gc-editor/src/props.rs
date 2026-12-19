//! Props in the scene editor (phase 23, milestone 5): pictures from the game's sprites (or the
//! library's, added on the way) placed on a scene's background, in its `props` array (drawing
//! order: later on top). A still prop is drawn into the background by the build
//! (`gc_studio::props`), so the canvas draws the scene's background with them baked in by the
//! same code; an animated one plays, as an animated area. The format is in `docs/studio.md`,
//! Props.

use gc_studio::image::Pens;
use serde_json::{Value, json};

use crate::model;
use crate::project::Project;

/// A scene's props, in drawing order.
pub fn list(scene: &Value) -> Vec<Value> {
    scene["props"].as_array().cloned().unwrap_or_default()
}

/// The prop `id` of a scene.
pub fn get(scene: &Value, id: &str) -> Option<Value> {
    list(scene).into_iter().find(|p| p["id"] == id)
}

fn index(scene: &Value, id: &str) -> Option<usize> {
    list(scene).iter().position(|p| p["id"] == id)
}

/// The animation, facing set and frames a prop shows, as the compiler picks them: its own,
/// or `idle` (the first without one) and the first set of `gc_studio::props::SETS` it has.
pub fn picture(sprite: &Value, prop: &Value) -> Option<(String, String, Vec<Value>)> {
    let anims = sprite["animations"].as_object()?;
    let anim = match prop["animation"].as_str() {
        Some(a) => a.to_owned(),
        None if anims.contains_key("idle") => "idle".to_owned(),
        None => anims.keys().next()?.clone(),
    };
    let f = anims.get(&anim)?["facings"].as_object()?;
    let set = match prop["facing"].as_str() {
        Some(s) => s.to_owned(),
        None => gc_studio::props::SETS.iter().find(|k| f.contains_key(**k))?.to_string(),
    };
    let frames = f.get(&set)?.as_array()?.clone();
    (!frames.is_empty()).then_some((anim, set, frames))
}

/// Whether a prop plays its animation (an animated area, a slot) rather than standing still.
pub fn animated(sprite: &Value, prop: &Value) -> bool {
    prop["frame"].is_null() && picture(sprite, prop).is_some_and(|(.., f)| f.len() > 1)
}

/// The frame a still prop shows (its `frame`, else the first), or an animated one's at `tick`.
pub fn frame_at(sprite: &Value, prop: &Value, tick: u64) -> Option<Value> {
    let (anim, _, frames) = picture(sprite, prop)?;
    if let Some(i) = prop["frame"].as_u64() {
        return frames.get(i as usize).cloned();
    }
    if frames.len() == 1 {
        return frames.first().cloned();
    }
    let d: Vec<u8> = frames.iter().map(|f| f["duration"].as_u64().unwrap_or(1) as u8).collect();
    let mode = sprite["animations"][&anim]["loop"].as_str().unwrap_or("loop");
    frames.get(crate::assets::frame_at(&d, mode, tick)).cloned()
}

/// A prop's shades: the pens drawn for its pens 1, 2 and 3.
pub fn shades(prop: &Value) -> [u8; 3] {
    match prop["shades"].as_array() {
        Some(a) if a.len() == 3 => [0, 1, 2].map(|i| a[i].as_u64().unwrap_or(i as u64 + 1).min(3) as u8),
        _ => gc_studio::props::SHADES,
    }
}

/// A prop's x and y.
pub fn at(prop: &Value) -> (i64, i64) {
    (prop["x"].as_i64().unwrap_or(0), prop["y"].as_i64().unwrap_or(0))
}

/// A new prop of `sprite` in `scene` at (x, y), on top of the others. Returns its id.
pub fn add(p: &Project, scene: &str, sprite: &str, (x, y): (i64, i64)) -> (Project, String) {
    let id = model::new_id(p, "pr");
    let q = model::update_scene(p, scene, |s| {
        if !s["props"].is_array() {
            s["props"] = json!([]);
        }
        s["props"].as_array_mut().unwrap().push(json!({ "id": id, "sprite": sprite, "x": x, "y": y }));
    });
    (q, id)
}

/// The library's picture `key` placed as a prop: its sprite added to the game first (the
/// game's copy, if it has one), in the same step.
pub fn add_from_library(p: &Project, scene: &str, key: &str, at: (i64, i64)) -> Result<(Project, String), String> {
    let a = crate::library::asset(key).ok_or_else(|| format!("The library has no {key}."))?;
    let copy = model::sprites(p).into_iter().find(|s| crate::library::key_from(s).as_deref() == Some(key));
    let (q, sprite) = match copy {
        Some(s) => (crate::shelf::add_to_game(p, s["id"].as_str().unwrap_or("")), s["id"].as_str().unwrap_or("").to_owned()),
        None if a.kind == "sprite" => crate::library::add(p, key)?,
        None => return Err(format!("{} isn't a picture.", a.name)),
    };
    Ok(add(&q, scene, &sprite, at))
}

/// The prop changed by `f`.
pub fn update(p: &Project, scene: &str, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    model::update_scene(p, scene, |s| {
        if let Some(x) = s["props"].as_array_mut().and_then(|a| a.iter_mut().find(|x| x["id"] == id)) {
            f(x);
        }
    })
}

/// The prop moved, its origin at (x, y).
pub fn move_to(p: &Project, scene: &str, id: &str, (x, y): (i64, i64)) -> Project {
    update(p, scene, id, |v| {
        v["x"] = x.into();
        v["y"] = y.into();
    })
}

/// (x, y) on the 8-pixel grid, the nearest point.
pub fn snap((x, y): (i64, i64)) -> (i64, i64) {
    ((x + 4).div_euclid(8) * 8, (y + 4).div_euclid(8) * 8)
}

/// A value set on a prop, or left out when it's the default (`flip`, `walls`).
pub fn set_flag(p: &Project, scene: &str, id: &str, key: &str, on: bool) -> Project {
    update(p, scene, id, |v| {
        if on {
            v[key] = true.into();
        } else if let Some(o) = v.as_object_mut() {
            o.remove(key);
        }
    })
}

/// The prop's shades, left out when they're the picture's own.
pub fn set_shades(p: &Project, scene: &str, id: &str, s: [u8; 3]) -> Project {
    update(p, scene, id, |v| {
        if s == gc_studio::props::SHADES {
            v.as_object_mut().map(|o| o.remove("shades"));
        } else {
            v["shades"] = json!(s);
        }
    })
}

/// Every pen one shade lighter (`by` -1) or darker (1), held between 0 and 3.
pub fn shift(s: [u8; 3], by: i8) -> [u8; 3] {
    s.map(|v| (v as i8 + by).clamp(0, 3) as u8)
}

/// Still at frame `frame` (Some), or playing its animation (None).
pub fn set_frame(p: &Project, scene: &str, id: &str, frame: Option<usize>) -> Project {
    update(p, scene, id, |v| match frame {
        Some(f) => v["frame"] = f.into(),
        None => {
            v.as_object_mut().map(|o| o.remove("frame"));
        }
    })
}

/// Where a prop goes in the drawing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Front,
    Forward,
    Backward,
    Back,
}

/// The prop moved in the drawing order (later is on top).
pub fn reorder(p: &Project, scene: &str, id: &str, to: Order) -> Project {
    model::update_scene(p, scene, |s| {
        let Some(a) = s["props"].as_array_mut() else { return };
        let Some(i) = a.iter().position(|x| x["id"] == id) else { return };
        let item = a.remove(i);
        let j = match to {
            Order::Front => a.len(),
            Order::Back => 0,
            Order::Forward => (i + 1).min(a.len()),
            Order::Backward => i.saturating_sub(1),
        };
        a.insert(j, item);
    })
}

/// A copy of the prop, 8 pixels right and down, just above it. Returns its id.
pub fn duplicate(p: &Project, scene: &str, id: &str) -> Option<(Project, String)> {
    let s = model::scene_by_id(p, scene)?;
    let i = index(&s.scene, id)?;
    let mut copy = list(&s.scene)[i].clone();
    let new = model::new_id(p, "pr");
    copy["id"] = new.clone().into();
    let (x, y) = at(&copy);
    copy["x"] = (x + 8).into();
    copy["y"] = (y + 8).into();
    let q = model::update_scene(p, scene, |s| {
        s["props"].as_array_mut().unwrap().insert(i + 1, copy);
    });
    Some((q, new))
}

/// The scene without prop `id`.
pub fn remove(p: &Project, scene: &str, id: &str) -> Project {
    model::update_scene(p, scene, |s| {
        if let Some(a) = s["props"].as_array_mut() {
            a.retain(|x| x["id"] != id);
            if a.is_empty() {
                s.as_object_mut().map(|o| o.remove("props"));
            }
        }
    })
}

/// A prop's frame cut from its sprite's picture, and its origin.
fn frame_pens(p: &Project, sprite: &Value, frame: &Value) -> Option<(Pens, (i32, i32))> {
    let path = sprite["source"].as_str()?;
    let pens = crate::images::convert_pens(p, sprite).ok()?;
    let fs = crate::assets::is_aseprite(path).then(|| gc_studio::source_pens(path, p.files.get(path)?, &crate::images::import_of(sprite)).ok()?.1).flatten();
    let (rx, ry, rw, rh) = crate::assets::frame_rect(frame, fs.map(|(w, h, _)| (w, h)));
    if rx + rw > pens.w || ry + rh > pens.h {
        return None;
    }
    let o = (frame["origin"]["x"].as_i64().unwrap_or(0) as i32, frame["origin"]["y"].as_i64().unwrap_or(0) as i32);
    Some((pens.crop(rx, ry, rw, rh), o))
}

/// The scene's background with its still props drawn in, as the build bakes it; None when it
/// has none (or no background).
pub fn baked(p: &Project, scene: &Value) -> Option<Pens> {
    let props = list(scene);
    let sprites = model::sprites(p);
    let still: Vec<(&Value, &Value)> = props
        .iter()
        .filter_map(|pr| Some((pr, sprites.iter().find(|s| s["id"] == pr["sprite"])?)))
        .filter(|(pr, s)| !animated(s, pr))
        .collect();
    if still.is_empty() {
        return None;
    }
    let bg = model::backgrounds(p).into_iter().find(|b| b["id"] == scene["background"])?;
    let mut out = crate::images::convert_pens(p, &bg).ok()?;
    for (pr, s) in still {
        let Some(frame) = frame_at(s, pr, 0) else { continue };
        let Some((pens, origin)) = frame_pens(p, s, &frame) else { continue };
        let (x, y) = at(pr);
        gc_studio::props::draw(&mut out, &pens, origin, (x as i32, y as i32), pr["flip"] == true, shades(pr));
    }
    Some(out)
}

/// A number that changes when what `baked` draws could: the scene's props and background,
/// and the files of their pictures.
pub fn baked_version(p: &Project, scene: &Value) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    scene["props"].to_string().hash(&mut h);
    scene["background"].to_string().hash(&mut h);
    let sprites = model::sprites(p);
    let bgs = model::backgrounds(p);
    let owners = list(scene).iter().filter_map(|pr| sprites.iter().find(|s| s["id"] == pr["sprite"]).cloned()).chain(bgs.into_iter().filter(|b| b["id"] == scene["background"])).collect::<Vec<_>>();
    for o in owners {
        o.to_string().hash(&mut h);
        if let Some(f) = o["source"].as_str().and_then(|s| p.files.get(s)) {
            (std::sync::Arc::as_ptr(f) as usize).hash(&mut h);
        }
    }
    h.finish() as usize
}

/// The rectangle a prop's frame covers in the scene (x, y, w, h), and the frame.
pub fn bounds(p: &Project, prop: &Value, tick: u64) -> Option<((i64, i64, i64, i64), Value)> {
    let s = model::sprites(p).into_iter().find(|s| s["id"] == prop["sprite"])?;
    let frame = frame_at(&s, prop, tick)?;
    let path = s["source"].as_str()?;
    let fs = crate::assets::is_aseprite(path).then(|| gc_studio::source_pens(path, p.files.get(path)?, &crate::images::import_of(&s)).ok()?.1).flatten();
    let (_, _, w, h) = crate::assets::frame_rect(&frame, fs.map(|(w, h, _)| (w, h)));
    let o = (frame["origin"]["x"].as_i64().unwrap_or(0) as i32, frame["origin"]["y"].as_i64().unwrap_or(0) as i32);
    let (x, y) = at(prop);
    let r = gc_studio::props::frame_rect((w, h), o, (x as i32, y as i32), prop["flip"] == true);
    Some(((r.0 as i64, r.1 as i64, r.2 as i64, r.3 as i64), frame))
}

/// The cells (column, row) the scene's props with walls make solid.
pub fn walls(p: &Project, scene: &Value) -> Vec<(usize, usize)> {
    let (w, h) = model::scene_size(p, scene);
    let sprites = model::sprites(p);
    let mut out = vec![];
    for pr in list(scene).iter().filter(|pr| pr["walls"] == true) {
        let Some(s) = sprites.iter().find(|s| s["id"] == pr["sprite"]) else { continue };
        let hb = &s["hitbox"];
        let g = |k: &str| hb[k].as_i64().unwrap_or(0) as i32;
        let (x, y) = at(pr);
        out.extend(gc_studio::props::wall_cells((g("x"), g("y"), g("w"), g("h")), (x as i32, y as i32), pr["flip"] == true, w / 8, h / 8));
    }
    out
}

/// How many animated props the scene has (each takes an actor slot).
pub fn animated_count(p: &Project, scene: &Value) -> usize {
    let sprites = model::sprites(p);
    list(scene).iter().filter(|pr| sprites.iter().find(|s| s["id"] == pr["sprite"]).is_some_and(|s| animated(s, pr))).count()
}

/// The image banks the scene's still props cost: the 256-pixel blocks of its background they
/// change, when another scene shows that background without them (when none does, the baked
/// copy takes the background's place and costs nothing more).
pub fn extra_banks(p: &Project, scene: &Value) -> usize {
    let Some(baked) = baked(p, scene) else { return 0 };
    let shelf = crate::shelf::list(p);
    let plain_elsewhere = model::scenes(p).iter().any(|s| {
        s.scene["background"] == scene["background"] && s.scene["id"] != scene["id"] && !shelf.iter().any(|x| s.scene["id"] == x.as_str()) && shows_plain(p, &s.scene)
    });
    if !plain_elsewhere {
        return 0;
    }
    let Some(bg) = model::backgrounds(p).into_iter().find(|b| b["id"] == scene["background"]) else { return 0 };
    let Ok(plain) = crate::images::convert_pens(p, &bg) else { return 0 };
    let (cols, rows) = (plain.w.div_ceil(256), plain.h.div_ceil(256));
    let mut n = 0;
    for by in 0..rows {
        for bx in 0..cols {
            let changed = (by * 256..(by * 256 + 256).min(plain.h)).any(|y| (bx * 256..(bx * 256 + 256).min(plain.w)).any(|x| plain.px[y * plain.w + x] != baked.px[y * plain.w + x]));
            n += changed as usize;
        }
    }
    n
}

/// Whether a scene shows its background as it is (no still props).
fn shows_plain(p: &Project, scene: &Value) -> bool {
    baked(p, scene).is_none()
}

// ------------------------------------------------------------------ actors and props (milestone 7)

/// The facing set an animation shows for a direction, and whether it's mirrored, as the
/// engine picks it (`gc_studio`'s sprite records): `all`; else `side` for right, `left` (or
/// `side` mirrored) for left, and `down` or `up` when it has them, `side` when not.
fn set_for(facings: &serde_json::Map<String, Value>, dir: &str) -> (String, bool) {
    let has = |k: &str| facings.contains_key(k);
    let (set, mirror) = if has("all") {
        ("all", false)
    } else {
        match dir {
            "left" if has("left") => ("left", false),
            "left" => ("side", true),
            "down" if has("down") => ("down", false),
            "up" if has("up") => ("up", false),
            _ => ("side", false),
        }
    };
    (set.to_owned(), mirror)
}

/// The shades an actor's `palette` draws its pens 1-3 with; None for a flash, which a prop
/// can't do.
fn palette_shades(palette: &Value) -> Option<[u8; 3]> {
    let pen = |v: &Value| v.as_u64().unwrap_or(0).min(3) as u8;
    Some(match palette["effect"].as_str() {
        None | Some("none") => gc_studio::props::SHADES,
        Some("silhouette") => [pen(&palette["pen"]); 3],
        Some("remap") => [1, 2, 3].map(|i| pen(&palette["map"][i])),
        _ => return None,
    })
}

/// The prop an actor would become, keeping its picture and place: its sprite, animation,
/// facing (mirrored for a left without its own frames), palette as shades, and walls when
/// solid. Err: why it can't be one, for people.
fn prop_of(p: &Project, scene: &Value, id: &str) -> Result<Value, Vec<String>> {
    let a = &scene["actors"][id];
    let mut why = vec![];
    if a["scripts"].as_object().is_some_and(|o| o.values().any(|l| l.as_array().is_some_and(|l| !l.is_empty()))) {
        why.push("it has scripts".to_owned());
    }
    if a["movement"]["type"].as_str().is_some_and(|t| t != "static") {
        why.push("it moves".to_owned());
    }
    if a["visible"] == false {
        why.push("it starts hidden".to_owned());
    }
    if a["variables"].as_object().is_some_and(|o| !o.is_empty()) {
        why.push("it has variables".to_owned());
    }
    if a["stompable"] == true {
        why.push("it can be stomped".to_owned());
    }
    if a["collisionGroup"].is_string() {
        why.push("it's in a collision group (touching it does something)".to_owned());
    }
    let shades = palette_shades(&a["palette"]);
    if shades.is_none() {
        why.push("it flashes".to_owned());
    }
    let uses = crate::events::uses(p, id);
    if !uses.is_empty() {
        let mut places: Vec<String> = uses.into_iter().map(|(place, _)| place).collect();
        places.dedup();
        why.push(format!("scripts name it ({})", places.join("; ")));
    }
    let sprite = model::sprites(p).into_iter().find(|s| s["id"] == a["sprite"]);
    let anim = a["animation"].as_str().unwrap_or("idle");
    let facings = sprite.as_ref().and_then(|s| s["animations"][anim]["facings"].as_object().cloned());
    let Some(facings) = facings else {
        why.push(format!("its sprite has no animation \"{anim}\""));
        return Err(why);
    };
    let (set, flip) = set_for(&facings, a["direction"].as_str().unwrap_or("down"));
    let mut prop = json!({ "id": "", "sprite": a["sprite"], "x": a["x"], "y": a["y"] });
    if let Some(n) = a["animation"].as_str() {
        prop["animation"] = n.into();
    }
    // The facing, unless it's the one a prop shows anyway.
    if gc_studio::props::SETS.iter().find(|k| facings.contains_key(**k)).is_none_or(|k| *k != set) {
        prop["facing"] = set.clone().into();
    }
    if flip {
        prop["flip"] = true.into();
    }
    if a["solid"] != false {
        prop["walls"] = true.into();
    }
    if let Some(s) = shades.filter(|s| *s != gc_studio::props::SHADES) {
        prop["shades"] = json!(s);
    }
    let s = sprite.unwrap();
    if animated(&s, &prop) && (prop.get("facing").is_some() || flip || prop.get("shades").is_some()) {
        let what = if prop.get("shades").is_some() { "its palette" } else { "the way it faces" };
        why.push(format!("it plays its animation, and an animated prop can't keep {what}"));
    }
    if why.is_empty() { Ok(prop) } else { Err(why) }
}

/// Why actor `id` of the scene can't be a prop (empty: it can).
pub fn prop_blockers(p: &Project, scene: &Value, id: &str) -> Vec<String> {
    prop_of(p, scene, id).err().unwrap_or_default()
}

/// Whether actor `id` would be a still prop: drawn into the background, its slot freed.
pub fn would_be_still(p: &Project, scene: &Value, id: &str) -> bool {
    let Ok(prop) = prop_of(p, scene, id) else { return false };
    model::sprites(p).into_iter().find(|s| s["id"] == prop["sprite"]).is_some_and(|s| !animated(&s, &prop))
}

/// **Make it a prop**: actor `id` replaced by a prop showing the same picture in the same
/// place, on top of the scene's props, in one step. Returns the prop's id; Err: why not.
pub fn from_actor(p: &Project, scene: &str, id: &str) -> Result<(Project, String), Vec<String>> {
    let s = model::scene_by_id(p, scene).ok_or_else(|| vec!["there's no such scene".to_owned()])?;
    let mut prop = prop_of(p, &s.scene, id)?;
    let new = model::new_id(p, "pr");
    prop["id"] = new.clone().into();
    let q = model::update_scene(p, scene, |s| {
        if let Some(o) = s["actors"].as_object_mut() {
            o.remove(id);
        }
        if !s["props"].is_array() {
            s["props"] = json!([]);
        }
        s["props"].as_array_mut().unwrap().push(prop);
    });
    Ok((q, new))
}

/// What a prop loses as an actor (empty: nothing): a frame held still, a mirror its facing
/// can't give.
pub fn actor_changes(p: &Project, prop: &Value) -> Vec<String> {
    let Some(s) = model::sprites(p).into_iter().find(|s| s["id"] == prop["sprite"]) else { return vec![] };
    let Some((anim, set, frames)) = picture(&s, prop) else { return vec![] };
    let mut out = vec![];
    if prop["frame"].is_u64() && frames.len() > 1 {
        out.push(format!("it will play \"{anim}\" rather than hold frame {}", prop["frame"].as_u64().unwrap_or(0) + 1));
    }
    let facings = s["animations"][&anim]["facings"].as_object().cloned().unwrap_or_default();
    let flip = prop["flip"] == true;
    let dir = actor_dir(&set, flip);
    if set_for(&facings, dir) != (set.clone(), flip) {
        out.push(if flip { "it won't be flipped".to_owned() } else { format!("it will show its {} frames", set_for(&facings, dir).0) });
    }
    out
}

/// The direction an actor faces to show facing set `set`, mirrored or not.
fn actor_dir(set: &str, flip: bool) -> &'static str {
    match set {
        "up" => "up",
        "left" => "left",
        "side" if flip => "left",
        "side" => "right",
        _ => "down",
    }
}

/// **Make it an actor**: prop `id` replaced by an actor showing the same picture in the same
/// place (to give it a script), solid when the prop added walls, in one step. Returns the
/// actor's id.
pub fn to_actor(p: &Project, scene: &str, id: &str) -> Option<(Project, String)> {
    let s = model::scene_by_id(p, scene)?;
    let prop = get(&s.scene, id)?;
    let sprite = prop["sprite"].as_str()?.to_owned();
    // The animation named unless it's idle, which an actor shows anyway (a prop without one
    // shows the sprite's first when it has no idle).
    let (anim, set) = model::sprites(p).into_iter().find(|s| s["id"] == sprite.as_str()).and_then(|s| picture(&s, &prop)).map(|(a, set, _)| (a, set)).unwrap_or_default();
    let (x, y) = at(&prop);
    let (q, aid) = model::add_actor(&remove(p, scene, id), scene, &sprite, x, y);
    let sh = shades(&prop);
    let q = model::update_scene(&q, scene, |s| {
        let a = &mut s["actors"][&aid];
        a["direction"] = actor_dir(&set, prop["flip"] == true).into();
        if !anim.is_empty() && anim != "idle" {
            a["animation"] = anim.clone().into();
        }
        if prop["walls"] != true {
            a["solid"] = false.into();
        }
        if sh != gc_studio::props::SHADES {
            a["palette"] = json!({ "effect": "remap", "map": [0, sh[0], sh[1], sh[2]] });
        }
    });
    Some((q, aid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    #[test]
    fn props_are_placed_moved_ordered_copied_and_removed() {
        let p = blank_project("T");
        let (p, a) = add(&p, "sc_start", "sp_old_man", (40, 40));
        let (p, b) = add(&p, "sc_start", "sp_hero", (80, 40));
        let order = |p: &Project| list(&model::scene_by_id(p, "sc_start").unwrap().scene).iter().map(|x| x["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        assert_eq!(order(&p), [a.clone(), b.clone()]);
        let p = reorder(&p, "sc_start", &a, Order::Front);
        assert_eq!(order(&p), [b.clone(), a.clone()]);
        let p = reorder(&p, "sc_start", &a, Order::Backward);
        assert_eq!(order(&p), [a.clone(), b.clone()]);
        let p = move_to(&p, "sc_start", &a, snap((45, 43)));
        assert_eq!(at(&get(&model::scene_by_id(&p, "sc_start").unwrap().scene, &a).unwrap()), (48, 40));
        let (p, c) = duplicate(&p, "sc_start", &a).unwrap();
        assert_eq!(order(&p), [a.clone(), c.clone(), b.clone()], "the copy just above it");
        let p = set_flag(&p, "sc_start", &c, "flip", true);
        assert_eq!(get(&model::scene_by_id(&p, "sc_start").unwrap().scene, &c).unwrap()["flip"], true);
        let p = set_flag(&p, "sc_start", &c, "flip", false);
        assert!(get(&model::scene_by_id(&p, "sc_start").unwrap().scene, &c).unwrap().get("flip").is_none(), "the default left out");
        let p = [a, b, c].iter().fold(p, |p, id| remove(&p, "sc_start", id));
        assert!(model::scene_by_id(&p, "sc_start").unwrap().scene.get("props").is_none());
        assert_eq!(shift([1, 2, 3], 1), [2, 3, 3]);
        assert_eq!(shift([1, 2, 3], -1), [0, 1, 2]);
    }

    #[test]
    fn the_canvas_bakes_props_as_the_build_does() {
        let p = blank_project("T");
        let (p, a) = add(&p, "sc_start", "sp_old_man", (40, 60));
        let (p, b) = add(&p, "sc_start", "sp_hero", (120, 100));
        let p = set_flag(&p, "sc_start", &b, "flip", true);
        let p = set_flag(&p, "sc_start", &b, "walls", true);
        let p = set_shades(&p, "sc_start", &a, [3, 3, 1]);
        // The hero walks: still, at its idle frame.
        let p = set_frame(&p, "sc_start", &b, Some(0));
        let p = set_frame(&p, "sc_start", &a, Some(0));
        let built = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let scene = model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert_eq!(built.baked.len(), 1);
        assert_eq!(baked(&p, &scene).unwrap(), built.baked[0].1, "the canvas's picture is the cart's");
        assert!(!walls(&p, &scene).is_empty());
        assert_eq!(extra_banks(&p, &scene), 0, "no scene shows the room without them");
        let (p, _) = model::add_scene_on(&p, "Two", Some("bg_room"));
        assert_eq!(extra_banks(&p, &model::scene_by_id(&p, "sc_start").unwrap().scene), 1, "the room shown both ways");
    }

    fn scene(p: &Project) -> Value {
        model::scene_by_id(p, "sc_start").unwrap().scene
    }

    /// A background drawn in layers (a line on one, a stamp on a stamp layer, a hidden
    /// layer of dark) builds as its flattened picture: the canvas's stack whichever layer is
    /// chosen, the props baked over it as the canvas shows them, and the same cart and budget
    /// as that picture without layers.
    #[test]
    fn a_background_in_layers_builds_as_the_canvas_shows_it() {
        use crate::assets::{self, Kind};
        use crate::layers;
        let p = blank_project("T");
        let bg = scene(&p)["background"].as_str().unwrap().to_owned();
        let (w, h) = layers::size(&p, &assets::find(&p, Kind::Background, &bg).unwrap().v).unwrap();
        let (p, line) = layers::add(&p, &bg, None, false).unwrap();
        let mut pens = Pens { w, h, px: vec![layers::CLEAR; w * h] };
        for x in 0..w {
            pens.px[30 * w + x] = 3;
        }
        let p = layers::save_pens(&p, &bg, &line, &pens).unwrap();
        let mut tree = Pens::new(8, 8);
        tree.px.fill(2);
        let p = p.with_file("stamps/tree.png", Some(crate::stamps::encode_masked(&tree, &[true; 64])));
        let (p, st) = layers::add(&p, &bg, None, true).unwrap();
        let p = layers::set_items(&p, &bg, &st, vec![layers::Placed { stamp: "stamps/tree.png".into(), x: 100, y: 100, flip: false, variant: 0 }]).unwrap();
        let (p, dark) = layers::add(&p, &bg, None, false).unwrap();
        let p = layers::save_pens(&p, &bg, &dark, &Pens { w, h, px: vec![2; w * h] }).unwrap();
        let p = layers::set_hidden(&p, &bg, &dark, true).unwrap();
        let p = layers::settle(&Project::default(), &p);
        let (p, a) = add(&p, "sc_start", "sp_old_man", (40, 60));
        let p = set_frame(&p, "sc_start", &a, Some(0));

        let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
        let flat = layers::flatten(&p, &v).unwrap();
        assert_eq!(crate::images::convert_pens(&p, &v).unwrap(), flat, "the source is the flattened layers");
        assert_eq!((flat.at(5, 30), flat.at(101, 101)), (3, 2));
        let ground = layers::layer_pens(&p, &layers::list(&v)[0], w, h).unwrap();
        assert!((0..w).all(|x| flat.at(x, 150) == ground.at(x, 150)), "the hidden layer is left out");
        assert!(ground.px.contains(&0) || ground.px.contains(&1) || ground.px.contains(&3), "the ground isn't all the hidden layer's shade");
        for l in layers::list(&v) {
            let (below, above) = layers::stack(&p, &v, &l.id).unwrap();
            let own = layers::layer_pens(&p, &l, w, h).unwrap();
            let seen = if l.hidden { layers::compose(&below, &Pens { w, h, px: vec![layers::CLEAR; w * h] }, &above) } else { layers::compose(&below, &own, &above) };
            assert_eq!(seen, flat, "the canvas with {} chosen", l.name);
        }
        let built = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert_eq!(built.baked.len(), 1);
        assert_eq!(baked(&p, &scene(&p)).unwrap(), built.baked[0].1, "the canvas's picture is the cart's");
        // Without its layers, the same picture: the same cart, the same cost.
        let one = assets::update(&p, Kind::Background, &bg, |v| {
            v.as_object_mut().unwrap().shift_remove("layers");
        });
        let plain = gc_studio::build(&one.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert_eq!(plain.usage, built.usage);
        assert!(plain.rom == built.rom, "the same cart");
    }

    fn actor(p: &Project, sprite: &str, (x, y): (i64, i64), f: impl FnOnce(&mut Value)) -> (Project, String) {
        let (p, id) = model::add_actor(p, "sc_start", sprite, x, y);
        let p = model::update_scene(&p, "sc_start", |s| f(&mut s["actors"][&id]));
        (p, id)
    }

    #[test]
    fn only_an_actor_that_just_stands_there_becomes_a_prop() {
        let p = blank_project("T");
        let (p, plain) = actor(&p, "sp_hero", (40, 40), |_| {});
        assert!(prop_blockers(&p, &scene(&p), &plain).is_empty());
        assert!(would_be_still(&p, &scene(&p), &plain));
        let blocked = |f: fn(&mut Value), why: &str| {
            let (p, id) = actor(&p, "sp_hero", (60, 40), f);
            let b = prop_blockers(&p, &scene(&p), &id);
            assert!(b.iter().any(|w| w.contains(why)), "{why}: {b:?}");
            assert!(from_actor(&p, "sc_start", &id).is_err());
        };
        blocked(|a| a["scripts"] = json!({ "interact": [{ "id": "e_1", "type": "text.show", "text": "Hi" }] }), "scripts");
        blocked(|a| a["movement"] = json!({ "type": "wander", "speed": 0.5 }), "moves");
        blocked(|a| a["visible"] = false.into(), "hidden");
        blocked(|a| a["collisionGroup"] = "enemy".into(), "collision group");
        blocked(|a| a["palette"] = json!({ "effect": "flash", "pen": 3, "ticks": 8 }), "flashes");
        // Named by the scene's script: something still drives it.
        let q = model::update_scene(&p, "sc_start", |s| s["scripts"] = json!({ "init": [{ "id": "e_9", "type": "actor.hide", "actor": plain }] }));
        assert!(prop_blockers(&q, &scene(&q), &plain).iter().any(|w| w.contains("scripts name it")));
        // An animated one can't keep a mirror.
        let (q, spin) = actor(&p, "sp_old_man", (40, 80), |a| a["palette"] = json!({ "effect": "silhouette", "pen": 3 }));
        assert!(prop_blockers(&q, &scene(&q), &spin).iter().any(|w| w.contains("palette")));
        let (q, spin) = actor(&p, "sp_old_man", (40, 80), |_| {});
        assert!(prop_blockers(&q, &scene(&q), &spin).is_empty());
        assert!(!would_be_still(&q, &scene(&q), &spin), "it plays: an animated area");
    }

    #[test]
    fn actors_and_props_turn_into_each_other_keeping_their_picture() {
        let p = blank_project("T");
        // Left: the side frames mirrored. Solid (the default): walls.
        let (p, left) = actor(&p, "sp_hero", (40, 40), |a| a["direction"] = "left".into());
        let (p, up) = actor(&p, "sp_hero", (80, 40), |a| {
            a["direction"] = "up".into();
            a["solid"] = false.into();
            a["palette"] = json!({ "effect": "remap", "map": [0, 3, 2, 1] });
        });
        let (p, l) = from_actor(&p, "sc_start", &left).unwrap();
        let (p, u) = from_actor(&p, "sc_start", &up).unwrap();
        let s = scene(&p);
        assert!(s["actors"].as_object().unwrap().is_empty());
        let lp = get(&s, &l).unwrap();
        assert_eq!((lp["facing"].as_str(), lp["flip"].as_bool(), lp["walls"].as_bool(), at(&lp)), (Some("side"), Some(true), Some(true), (40, 40)));
        let upp = get(&s, &u).unwrap();
        assert_eq!((upp["facing"].as_str(), upp.get("flip"), upp.get("walls"), shades(&upp)), (Some("up"), None, None, [3, 2, 1]));
        assert!(actor_changes(&p, &lp).is_empty() && actor_changes(&p, &upp).is_empty());
        // And back.
        let (p, a) = to_actor(&p, "sc_start", &l).unwrap();
        let (p, b) = to_actor(&p, "sc_start", &u).unwrap();
        let s = scene(&p);
        assert!(s.get("props").is_none_or(|v| v.as_array().unwrap().is_empty()));
        let (a, b) = (&s["actors"][&a], &s["actors"][&b]);
        assert_eq!((a["direction"].as_str(), a.get("solid"), a["x"].as_i64()), (Some("left"), None, Some(40)));
        assert_eq!((b["direction"].as_str(), b["solid"].as_bool(), &b["palette"]), (Some("up"), Some(false), &json!({ "effect": "remap", "map": [0, 3, 2, 1] })));
        // What a prop can do that an actor can't.
        let (p, f) = add(&p, "sc_start", "sp_old_man", (40, 80));
        let p = set_flag(&p, "sc_start", &f, "flip", true);
        let p = set_frame(&p, "sc_start", &f, Some(1));
        let c = actor_changes(&p, &get(&scene(&p), &f).unwrap());
        assert_eq!(c.len(), 2, "{c:?}");
    }

    #[test]
    fn a_scene_with_an_animated_prop_is_copied_with_its_own_ids() {
        let p = blank_project("T");
        // The coin spins: an animated prop, an area with the prop's id.
        let (p, a) = add_from_library(&p, "sc_start", "sprites/collectables/coin", (40, 60)).unwrap();
        let coin = model::sprites(&p).into_iter().find(|s| s["name"] == "Coin").unwrap();
        assert!(animated(&coin, &get(&model::scene_by_id(&p, "sc_start").unwrap().scene, &a).unwrap()));
        assert_eq!(animated_count(&p, &model::scene_by_id(&p, "sc_start").unwrap().scene), 1);
        let (q, copy) = crate::duplicate::scene(&p, "sc_start").unwrap();
        let ids = crate::duplicate::prop_ids(&model::scene_by_id(&q, &copy).unwrap().scene);
        assert!(ids.len() == 1 && ids[0] != a, "{ids:?}");
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    #[test]
    fn a_library_picture_is_added_once() {
        let p = blank_project("T");
        let (p, a) = add_from_library(&p, "sc_start", "sprites/objects/barrel", (40, 60)).unwrap();
        let (p, b) = add_from_library(&p, "sc_start", "sprites/objects/barrel", (80, 60)).unwrap();
        let scene = model::scene_by_id(&p, "sc_start").unwrap().scene;
        let (sa, sb) = (get(&scene, &a).unwrap()["sprite"].clone(), get(&scene, &b).unwrap()["sprite"].clone());
        assert_eq!(sa, sb, "the game's copy used again");
        assert_eq!(model::sprites(&p).iter().filter(|s| s["name"] == "Barrel").count(), 1);
        assert!(add_from_library(&p, "sc_start", "backgrounds/cave", (0, 0)).is_err());
    }
}
