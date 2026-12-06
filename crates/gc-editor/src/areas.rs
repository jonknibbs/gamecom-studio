//! Animated areas (`ux-plan.md` §4.4): spots of a background that animate, such as water
//! and torches. Each is a sprite of kind `area` whose frames are drawn over the background,
//! placed by an `animatedAreas` entry: on the background, so every scene using it plays it,
//! or in one scene. The compiler adds a background's areas to each scene using it; the engine
//! draws each as an actor that's visible, not solid and always playing, so each takes one of
//! a scene's 16 actor slots.

use gc_studio::image::{Pens, Rgba};
use serde_json::{Value, json};

use crate::assets::{self, Kind};
use crate::model;
use crate::paint::Area;
use crate::project::Project;

/// The animation an area plays.
pub const ANIM: &str = "play";

/// The largest an area is each way (a sprite's hitbox limit).
pub const MAX_SIZE: i64 = 255;

/// A new area's frames last this many ticks (10 a second).
pub const DURATION: u8 = 6;

pub fn is_area(sprite: &Value) -> bool {
    sprite["kind"] == "area"
}

/// An animated area of a background, wherever it's placed.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaRef {
    pub id: String,
    pub name: String,
    pub sprite: String,
    /// The sprite's animation it plays.
    pub animation: String,
    pub x: i64,
    pub y: i64,
    /// The scene it plays in, or None: on the background, in every scene using it.
    pub scene: Option<String>,
}

fn entry(id: &str, v: &Value, scene: Option<&str>) -> AreaRef {
    AreaRef {
        id: id.to_owned(),
        name: v["name"].as_str().unwrap_or(id).to_owned(),
        sprite: v["sprite"].as_str().unwrap_or("").to_owned(),
        animation: v["animation"].as_str().unwrap_or(ANIM).to_owned(),
        x: v["x"].as_i64().unwrap_or(0),
        y: v["y"].as_i64().unwrap_or(0),
        scene: scene.map(str::to_owned),
    }
}

/// The areas drawn on a background: its own, then those placed in scenes using it whose
/// sprite was drawn on it.
pub fn of_background(p: &Project, bg: &str) -> Vec<AreaRef> {
    let mut out = vec![];
    if let Some(b) = assets::find(p, Kind::Background, bg) {
        for (id, v) in b.v["animatedAreas"].as_object().into_iter().flatten() {
            out.push(entry(id, v, None));
        }
    }
    for s in model::scenes(p).iter().filter(|s| s.scene["background"] == bg) {
        for (id, v) in s.scene["animatedAreas"].as_object().into_iter().flatten() {
            let drawn_here = v["sprite"].as_str().and_then(|sp| assets::find(p, Kind::Sprite, sp)).is_some_and(|sp| is_area(&sp.v) && sp.v["background"] == bg);
            if drawn_here {
                out.push(entry(id, v, Some(s.id())));
            }
        }
    }
    out
}

/// Every area a scene shows: its background's, then its own.
pub fn of_scene(p: &Project, scene: &Value) -> Vec<AreaRef> {
    let mut out = vec![];
    if let Some(b) = scene["background"].as_str().and_then(|b| assets::find(p, Kind::Background, b)) {
        for (id, v) in b.v["animatedAreas"].as_object().into_iter().flatten() {
            out.push(entry(id, v, None));
        }
    }
    for (id, v) in scene["animatedAreas"].as_object().into_iter().flatten() {
        out.push(entry(id, v, scene["id"].as_str()));
    }
    out
}

/// Make part of a background (`sel`, in its pixels) an animated area: a sprite whose one
/// frame is the picture there, placed on the background. Returns the area's id.
pub fn animate(p: &Project, bg: &str, sel: Area) -> Result<(Project, String), String> {
    let b = assets::find(p, Kind::Background, bg).ok_or("The background is gone.")?;
    let pens = crate::images::convert_pens(p, &b.v)?;
    let (x, y, w, h) = sel;
    if w < 1 || h < 1 || x < 0 || y < 0 || x + w > pens.w as i64 || y + h > pens.h as i64 {
        return Err("Select part of the picture first.".into());
    }
    if w > MAX_SIZE || h > MAX_SIZE {
        return Err(format!("An animated area is at most {MAX_SIZE}x{MAX_SIZE} pixels ({w}x{h})."));
    }
    let frame = pens.crop(x as usize, y as usize, w as usize, h as usize);
    let n = (1..).find(|n| !of_background(p, bg).iter().any(|a| a.name == format!("Area {n}"))).unwrap();
    let name = format!("Area {n}");
    let sprite = model::new_id(p, "sp");
    let stem = format!("{}_{}", b.source().rsplit('/').next().unwrap_or("bg").rsplit_once('.').map_or("bg", |s| s.0), assets::identifier(&name).to_lowercase());
    let (src, path) = (1..)
        .map(|k| if k == 1 { stem.clone() } else { format!("{stem}_{k}") })
        .map(|s| (format!("sprites/{s}.png"), format!("sprites/{s}.json")))
        .find(|(a, j)| !p.files.contains_key(a) && !p.files.contains_key(j))
        .unwrap();
    let v = json!({
        "format": "gcs-sprite", "version": 1, "id": sprite, "name": format!("{} {name}", b.name()),
        "source": src, "kind": "area", "background": bg,
        "hitbox": { "x": 0, "y": 0, "w": w, "h": h },
        "animations": { ANIM: { "facings": { "all": [frame_json(0, w, h, DURATION)] } } },
    });
    let p = p.with_file(&src, Some(gc_studio::image::encode_png(&frame, true))).with_json(&path, &v);
    let id = model::new_id(&p, "aa");
    let p = assets::update(&p, Kind::Background, bg, |b| {
        b["animatedAreas"][&id] = json!({ "name": name, "x": x, "y": y, "sprite": sprite, "animation": ANIM });
    });
    Ok((p, id))
}

fn frame_json(x: i64, w: i64, h: i64, duration: u8) -> Value {
    json!({ "rect": { "x": x, "y": 0, "w": w, "h": h }, "origin": { "x": 0, "y": 0 }, "duration": duration })
}

fn find_entry(p: &Project, bg: &str, id: &str) -> Option<AreaRef> {
    of_background(p, bg).into_iter().find(|a| a.id == id)
}

fn remove_entry(p: &Project, a: &AreaRef, bg: &str) -> Project {
    let drop = |o: &mut Value| {
        if let Some(m) = o["animatedAreas"].as_object_mut() {
            m.remove(&a.id);
            if m.is_empty() {
                o.as_object_mut().map(|o| o.remove("animatedAreas"));
            }
        }
    };
    match &a.scene {
        Some(s) => model::update_scene(p, s, drop),
        None => assets::update(p, Kind::Background, bg, drop),
    }
}

/// Place sprite `sprite`'s animation `anim` in scene `scene` as one of its own animated areas,
/// its origin at x, y. Returns its id.
pub fn place(p: &Project, scene: &str, sprite: &str, anim: &str, x: i64, y: i64) -> (Project, String) {
    let names: Vec<String> = model::scene_by_id(p, scene).map(|s| of_scene(p, &s.scene).into_iter().map(|a| a.name).collect()).unwrap_or_default();
    let n = (1..).find(|n| !names.contains(&format!("Area {n}"))).unwrap();
    let id = model::new_id(p, "aa");
    let v = json!({ "name": format!("Area {n}"), "x": x, "y": y, "sprite": sprite, "animation": anim });
    (model::update_scene(p, scene, |s| s["animatedAreas"][&id] = v), id)
}

/// Where an area plays: on the background (None: every scene using it) or in one scene.
pub fn set_place(p: &Project, bg: &str, id: &str, scene: Option<&str>) -> Project {
    let Some(a) = find_entry(p, bg, id) else { return p.clone() };
    if a.scene.as_deref() == scene {
        return p.clone();
    }
    let v = json!({ "name": a.name, "x": a.x, "y": a.y, "sprite": a.sprite, "animation": a.animation });
    let p = remove_entry(p, &a, bg);
    match scene {
        Some(s) => model::update_scene(&p, s, |o| o["animatedAreas"][id] = v),
        None => assets::update(&p, Kind::Background, bg, |o| o["animatedAreas"][id] = v),
    }
}

/// Rename an area (and its sprite).
pub fn rename(p: &Project, bg: &str, id: &str, name: &str) -> Project {
    let Some(a) = find_entry(p, bg, id) else { return p.clone() };
    let set = |o: &mut Value| o["animatedAreas"][id]["name"] = json!(name);
    let p = match &a.scene {
        Some(s) => model::update_scene(p, s, set),
        None => assets::update(p, Kind::Background, bg, set),
    };
    let bg_name = assets::find(&p, Kind::Background, bg).map(|b| b.name().to_owned()).unwrap_or_default();
    assets::update(&p, Kind::Sprite, &a.sprite, |s| s["name"] = json!(format!("{bg_name} {name}")))
}

/// Remove an area, its sprite and its picture.
pub fn delete(p: &Project, bg: &str, id: &str) -> Project {
    let Some(a) = find_entry(p, bg, id) else { return p.clone() };
    let mut p = remove_entry(p, &a, bg);
    if let Some(s) = assets::find(&p, Kind::Sprite, &a.sprite) {
        let src = s.source().to_owned();
        p = p.with_file(&s.path, None).with_file(&src, None);
    }
    p
}

/// The area sprites drawn on a background (deleted with it).
pub fn sprites_of(p: &Project, bg: &str) -> Vec<String> {
    assets::all(p, Kind::Sprite).into_iter().filter(|s| is_area(&s.v) && s.v["background"] == bg).map(|s| s.id().to_owned()).collect()
}

/// An area's frames.
pub fn frames(sprite: &Value) -> Vec<Value> {
    assets::frames(sprite, ANIM, "all")
}

/// Add a frame after frame `after`, a copy of it: the picture grows by a frame to the right.
pub fn add_frame(p: &Project, sprite: &str, after: usize) -> Result<Project, String> {
    let s = assets::find(p, Kind::Sprite, sprite).ok_or("The area is gone.")?;
    let fr = frames(&s.v);
    let f = fr.get(after).ok_or("No such frame.")?;
    if fr.len() >= assets::MAX_FRAMES {
        return Err(format!("An animation has at most {} frames.", assets::MAX_FRAMES));
    }
    let src = s.source().to_owned();
    let img = gc_studio::image::decode_png(p.files.get(&src).ok_or("The picture is missing.")?)?;
    let (fx, fy, fw, fh) = assets::frame_rect(f, None);
    let mut out = Rgba { w: img.w + fw, h: img.h.max(fy + fh), px: vec![[0, 0, 0, 0]; (img.w + fw) * img.h.max(fy + fh)] };
    for y in 0..img.h {
        for x in 0..img.w {
            out.px[y * out.w + x] = img.px[y * img.w + x];
        }
    }
    for y in 0..fh {
        for x in 0..fw {
            out.px[(fy + y) * out.w + img.w + x] = img.px[(fy + y) * img.w + fx + x];
        }
    }
    let mut nf = frame_json(img.w as i64, fw as i64, fh as i64, f["duration"].as_u64().unwrap_or(DURATION as u64) as u8);
    nf["rect"]["y"] = json!(fy);
    let p = p.with_file(&src, Some(gc_studio::image::encode_rgba(&out)));
    Ok(assets::update_frames(&p, sprite, ANIM, "all", |v| v.insert(after + 1, nf)))
}

/// Remove frame `i` (the last one stays). Its pixels stay in the picture, unused.
pub fn delete_frame(p: &Project, sprite: &str, i: usize) -> Project {
    assets::update_frames(p, sprite, ANIM, "all", |v| {
        if i < v.len() {
            v.remove(i);
        }
    })
}

/// Swap frame `i` with the one before (`later` false) or after.
pub fn move_frame(p: &Project, sprite: &str, i: usize, later: bool) -> Project {
    assets::update_frames(p, sprite, ANIM, "all", |v| {
        let j = if later { i + 1 } else { i.wrapping_sub(1) };
        if i < v.len() && j < v.len() {
            v.swap(i, j);
        }
    })
}

/// Move frame `from` to before position `to` (0..=the number of frames), as dragged in the
/// timeline.
pub fn move_to(p: &Project, sprite: &str, from: usize, to: usize) -> Project {
    assets::update_frames(p, sprite, ANIM, "all", |v| {
        if from < v.len() && to <= v.len() {
            let f = v.remove(from);
            v.insert(crate::sprites::landing(from, to), f);
        }
    })
}

/// How long frame `i` shows, in ticks (1-255).
pub fn set_duration(p: &Project, sprite: &str, i: usize, ticks: i64) -> Project {
    assets::update_frames(p, sprite, ANIM, "all", |v| {
        if let Some(f) = v.get_mut(i) {
            f["duration"] = json!(ticks.clamp(1, 255));
        }
    })
}

/// The frame an area shows `tick` ticks in (60 a second), and its rectangle in the picture.
pub fn frame_at(sprite: &Value, tick: u64) -> Option<(usize, Value)> {
    frame_of(sprite, ANIM, tick)
}

/// The frame a sprite's animation `anim` shows `tick` ticks in, facing down as an area does
/// (its `all` frames, else `down`, else `side`).
pub fn frame_of(sprite: &Value, anim: &str, tick: u64) -> Option<(usize, Value)> {
    let a = &sprite["animations"][anim];
    let (set, _) = crate::walk::set_for(a, crate::walk::DIR_DOWN);
    let fr = assets::frames(sprite, anim, set);
    if fr.is_empty() {
        return None;
    }
    let d: Vec<u8> = fr.iter().map(|f| f["duration"].as_u64().unwrap_or(1) as u8).collect();
    let mode = a["loop"].as_str().unwrap_or("loop");
    let i = assets::frame_at(&d, mode, tick);
    Some((i, fr[i].clone()))
}

/// The background's pixels under an area's frames (shown beneath them while drawing).
pub fn backdrop(p: &Project, bg: &str, a: &AreaRef, w: usize, h: usize) -> Option<Pens> {
    let b = assets::find(p, Kind::Background, bg)?;
    let pens = crate::images::convert_pens(p, &b.v).ok()?;
    let mut out = Pens::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (bx, by) = (a.x + x as i64, a.y + y as i64);
            if bx >= 0 && by >= 0 && (bx as usize) < pens.w && (by as usize) < pens.h {
                out.px[y * w + x] = pens.at(bx as usize, by as usize);
            }
        }
    }
    Some(out)
}

/// What an area costs: the bytes the DMA moves each time its frame changes (restoring the
/// background, then drawing the frame) and how many times a second that is.
pub fn dma_cost(sprite: &Value) -> (usize, f64) {
    let fr = frames(sprite);
    let Some(f) = fr.first() else { return (0, 0.0) };
    let (_, _, w, h) = assets::frame_rect(f, None);
    let ticks: u64 = fr.iter().map(|f| f["duration"].as_u64().unwrap_or(1)).sum();
    let changes = if fr.len() < 2 { 0.0 } else { fr.len() as f64 * 60.0 / ticks.max(1) as f64 };
    (w * h / 4 * 2, changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    fn bg_of(p: &Project, scene: &str) -> String {
        model::scene_by_id(p, scene).unwrap().scene["background"].as_str().unwrap().to_owned()
    }

    #[test]
    fn an_area_is_made_from_the_background_and_placed() {
        let p = example();
        let bg = bg_of(&p, "sc_room");
        let pens = crate::images::convert_pens(&p, &assets::find(&p, Kind::Background, &bg).unwrap().v).unwrap();
        assert!(animate(&p, &bg, (0, 0, 256, 8)).is_err(), "too wide");
        assert!(animate(&p, &bg, (190, 0, 16, 8)).is_err(), "off the picture");
        let (p, id) = animate(&p, &bg, (40, 24, 16, 8)).unwrap();
        let areas = of_background(&p, &bg);
        assert_eq!(areas.len(), 1);
        let a = &areas[0];
        assert_eq!((a.id.as_str(), a.name.as_str(), a.x, a.y, a.scene.clone()), (id.as_str(), "Area 1", 40, 24, None));
        // Its sprite is an area of this background whose one frame is the picture there.
        let s = assets::find(&p, Kind::Sprite, &a.sprite).unwrap();
        assert!(is_area(&s.v));
        assert_eq!(s.v["background"], bg.as_str());
        let fp = crate::images::convert_pens(&p, &s.v).unwrap();
        assert_eq!((fp.w, fp.h), (16, 8));
        assert_eq!(fp, pens.crop(40, 24, 16, 8));
        assert_eq!(backdrop(&p, &bg, a, 16, 8).unwrap(), pens.crop(40, 24, 16, 8));

        // Frames: a copy added, a duration set, moved, deleted.
        let p = add_frame(&p, &a.sprite, 0).unwrap();
        let s = assets::find(&p, Kind::Sprite, &a.sprite).unwrap();
        let fr = frames(&s.v);
        assert_eq!(fr.len(), 2);
        assert_eq!(fr[1]["rect"], json!({ "x": 16, "y": 0, "w": 16, "h": 8 }));
        let fp = crate::images::convert_pens(&p, &s.v).unwrap();
        assert_eq!((fp.w, fp.crop(16, 0, 16, 8)), (32, fp.crop(0, 0, 16, 8)), "a copy of the first");
        let p = set_duration(&p, &a.sprite, 1, 20);
        let p = move_frame(&p, &a.sprite, 1, false);
        let s = assets::find(&p, Kind::Sprite, &a.sprite).unwrap();
        assert_eq!(frames(&s.v)[0]["duration"], 20);
        assert_eq!(frame_at(&s.v, 19).unwrap().0, 0);
        assert_eq!(frame_at(&s.v, 20).unwrap().0, 1);
        assert_eq!(dma_cost(&s.v), (64, 2.0 * 60.0 / 26.0));
        let p = delete_frame(&p, &a.sprite, 0);
        assert_eq!(frames(&assets::find(&p, Kind::Sprite, &a.sprite).unwrap().v).len(), 1);

        // Moved to the Room only, renamed, and back; the build takes both.
        let p = set_place(&p, &bg, &id, Some("sc_room"));
        assert_eq!(of_background(&p, &bg)[0].scene.as_deref(), Some("sc_room"));
        assert!(assets::find(&p, Kind::Background, &bg).unwrap().v.get("animatedAreas").is_none());
        let room = model::scene_by_id(&p, "sc_room").unwrap().scene;
        assert_eq!(of_scene(&p, &room).len(), 1);
        let p = rename(&p, &bg, &id, "Torch");
        assert_eq!(of_background(&p, &bg)[0].name, "Torch");
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{}: {:?}", "builds with the area in the scene", f.errors));
        let p = set_place(&p, &bg, &id, None);
        assert_eq!(of_background(&p, &bg)[0].scene, None);
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{}: {:?}", "builds with the area on the background", f.errors));

        // Deleted with its sprite and picture.
        let src = assets::find(&p, Kind::Sprite, &a.sprite).unwrap().source().to_owned();
        let p = delete(&p, &bg, &id);
        assert!(of_background(&p, &bg).is_empty());
        assert!(assets::find(&p, Kind::Sprite, &a.sprite).is_none());
        assert!(!p.files.contains_key(&src));
    }
}
