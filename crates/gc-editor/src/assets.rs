//! Sprites and backgrounds: importing pictures (PNG, Aseprite), import settings, animations,
//! facings and frames. Like model.rs, every function returns a new project and the files
//! stay in the formats of schemas/.

use gc_studio::aseprite::Ase;
use gc_studio::image::{Import, Pens};
use serde_json::{Map, Value, json};

use crate::model::{self, new_id, project_json, scenes};
use crate::project::Project;

/// The facing sets, in the order files keep them.
pub const SETS: [&str; 5] = ["all", "down", "up", "side", "left"];

/// A sprite or background file: where it is and its JSON.
pub struct Asset {
    pub path: String,
    pub v: Value,
}

impl Asset {
    pub fn id(&self) -> &str {
        self.v["id"].as_str().unwrap_or("?")
    }
    pub fn name(&self) -> &str {
        self.v["name"].as_str().unwrap_or("?")
    }
    pub fn source(&self) -> &str {
        self.v["source"].as_str().unwrap_or("")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Sprite,
    Background,
}

impl Kind {
    fn dir(self) -> &'static str {
        match self {
            Kind::Sprite => "sprites",
            Kind::Background => "backgrounds",
        }
    }
}

pub fn all(p: &Project, kind: Kind) -> Vec<Asset> {
    p.files_in(kind.dir())
        .into_iter()
        .filter(|f| f.ends_with(".json"))
        .filter_map(|path| Some(Asset { v: p.read_json(&path).filter(|v| v["id"].is_string())?, path }))
        .collect()
}

pub fn find(p: &Project, kind: Kind, id: &str) -> Option<Asset> {
    all(p, kind).into_iter().find(|a| a.id() == id)
}

/// Apply `f` to a sprite's or background's JSON and write it back.
pub fn update(p: &Project, kind: Kind, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some(mut a) = find(p, kind, id) else { return p.clone() };
    f(&mut a.v);
    p.with_json(&a.path, &a.v)
}

pub fn is_aseprite(path: &str) -> bool {
    let l = path.to_lowercase();
    l.ends_with(".aseprite") || l.ends_with(".ase")
}

pub(crate) fn extension(file: &str) -> String {
    file.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())
}

/// The file name without folders or extension.
fn base(file: &str) -> &str {
    let f = file.rsplit(['/', '\\']).next().unwrap_or(file);
    f.rsplit_once('.').map_or(f, |(s, _)| s)
}

/// A display name from a file name: "old_man-2.png" -> "Old man 2".
pub fn name_from_file(file: &str) -> String {
    let words: Vec<&str> = base(file).split(['_', '-', ' ']).filter(|w| !w.is_empty()).collect();
    let s = words.join(" ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => "Picture".into(),
    }
}

/// A file stem for the project: lower case letters, digits and _.
pub(crate) fn stem_of(file: &str) -> String {
    let s: String = base(file).to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let s = s.trim_matches('_');
    if s.is_empty() { "picture".into() } else { s.to_owned() }
}

/// `dir/stem.ext` and `dir/stem.json`, numbered until neither exists.
pub(crate) fn free_paths(p: &Project, dir: &str, stem: &str, ext: &str) -> (String, String) {
    (1..)
        .map(|n| if n == 1 { stem.to_owned() } else { format!("{stem}_{n}") })
        .map(|s| (format!("{dir}/{s}.{ext}"), format!("{dir}/{s}.json")))
        .find(|(a, b)| !p.files.contains_key(a) && !p.files.contains_key(b))
        .unwrap()
}

/// A name used as an identifier (animations): `^[A-Za-z_][A-Za-z0-9_]{0,31}$`.
pub fn identifier(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        let c = if c.is_ascii_alphanumeric() { c } else { '_' };
        if !(c == '_' && out.ends_with('_')) {
            out.push(c);
        }
    }
    let mut out = out.trim_matches('_').to_owned();
    if out.is_empty() {
        out = "anim".into();
    }
    if out.as_bytes()[0].is_ascii_digit() {
        out.insert_str(0, "a_");
    }
    out.truncate(32);
    out
}

pub fn ticks_from_ms(ms: u16) -> u8 {
    ((ms as u32 * 60 + 500) / 1000).clamp(1, 255) as u8
}

pub fn ms_from_ticks(t: i64) -> i64 {
    (t * 1000 + 30) / 60
}

/// A hitbox for new sprites: about 5/8 of the frame wide and 3/8 tall, standing on the origin
/// (10x6 for a 16x16 frame, as the example's hero has).
pub fn default_hitbox(w: usize, h: usize) -> Value {
    let (hw, hh) = ((w * 5 / 8).max(1) as i64, (h * 3 / 8).max(1) as i64);
    json!({ "x": -(hw / 2), "y": -hh, "w": hw, "h": hh })
}

fn rect_frame(x: usize, y: usize, w: usize, h: usize, duration: u8) -> Value {
    json!({ "rect": { "x": x, "y": y, "w": w, "h": h }, "origin": { "x": w / 2, "y": h }, "duration": duration })
}

fn source_frame(n: usize, w: usize, h: usize, duration: u8) -> Value {
    json!({ "sourceFrame": n, "origin": { "x": w / 2, "y": h }, "duration": duration })
}

/// A picture as pens, with the default import settings.
fn pens_of(file: &str, data: &[u8]) -> Result<(Pens, Option<gc_studio::FrameSize>), String> {
    gc_studio::source_pens(file, data, &Import::default())
}

/// Whether a size can be a background's: the screen (200x160) or bigger, up to 2040 each
/// way, in multiples of 8 (the collision cells). A bigger one scrolls.
pub fn background_size_ok(w: usize, h: usize) -> bool {
    let max = gc_studio::MAX_SCENE;
    (200..=max).contains(&w) && (160..=max).contains(&h) && w.is_multiple_of(8) && h.is_multiple_of(8)
}

/// Check a picture (a PNG or JPEG) can be a background once `settings` (an `import` object,
/// or null) crop and scale it.
fn check_background(file: &str, data: &[u8], settings: &Value) -> Result<(), String> {
    if !gc_studio::image::is_picture(file) {
        return Err("A background is a PNG or JPEG picture.".into());
    }
    let img = gc_studio::image::decode_image(data)?;
    let (w, h) = gc_studio::image::reframed_size(img.w, img.h, &import_settings(settings));
    if !background_size_ok(w, h) {
        let max = gc_studio::MAX_SCENE;
        return Err(format!("A background is 200x160 pixels (the screen) or bigger, up to {max}x{max}, in multiples of 8; this picture is {w}x{h}."));
    }
    Ok(())
}

/// Import settings from an `import` object (or null), as the compiler reads them.
pub fn import_settings(settings: &Value) -> Import {
    crate::images::import_of(&json!({ "import": settings }))
}

/// Put `settings` (an `import` object; empty or null: none) into an asset's JSON.
fn put_import(v: &mut Value, settings: &Value) {
    match (settings.as_object(), v.as_object_mut()) {
        (Some(m), _) if !m.is_empty() => v["import"] = settings.clone(),
        (_, Some(o)) => {
            o.shift_remove("import");
        }
        _ => {}
    }
}

/// Add a background from a PNG or JPEG called `file` (any folder; only its name is kept),
/// with import settings (an `import` object, or null).
pub fn import_background(p: &Project, file: &str, data: &[u8], settings: &Value) -> Result<(Project, String), String> {
    check_background(file, data, settings)?;
    let id = new_id(p, "bg");
    let (src, path) = free_paths(p, "backgrounds", &stem_of(file), &extension(file));
    let mut v = json!({ "format": "gcs-background", "version": 1, "id": id, "name": name_from_file(file), "source": src });
    put_import(&mut v, settings);
    Ok((p.with_file(&src, Some(data.to_vec())).with_json(&path, &v), id))
}

/// The sizes a new background can be, in screens across and down (200x160 each).
pub const MAX_SCREENS: (usize, usize) = (gc_studio::MAX_SCENE / 200, gc_studio::MAX_SCENE / 160);

/// A new background called `name`, `w` x `h` pixels of `fill`. Its picture is a PNG of the
/// four greys, so drawing keeps it exactly.
pub fn new_background(p: &Project, name: &str, w: usize, h: usize, fill: u8) -> Result<(Project, String), String> {
    if !background_size_ok(w, h) {
        return Err(format!("A background is 200x160 or bigger, up to 2040 each way, in multiples of 8 ({w}x{h})."));
    }
    let mut pens = Pens::new(w, h);
    pens.px.fill(fill & 3);
    let id = new_id(p, "bg");
    let name = if name.trim().is_empty() { "Background" } else { name.trim() };
    let (src, path) = free_paths(p, "backgrounds", &stem_of(name), "png");
    let v = json!({ "format": "gcs-background", "version": 1, "id": id, "name": name, "source": src });
    Ok((p.with_file(&src, Some(gc_studio::image::encode_png(&pens, false))).with_json(&path, &v), id))
}

/// Turn a picture into its four shades, so it can be drawn on: the pens as the cart shows
/// them are saved as a PNG of greys in its place, with no import settings, and the original
/// picture is kept beside it as `<name>-original.<ext>` (not used by the game).
pub fn make_drawn(p: &Project, kind: Kind, id: &str) -> Result<Project, String> {
    let a = find(p, kind, id).ok_or("It's gone.")?;
    if is_aseprite(a.source()) {
        return Err("An Aseprite sprite is drawn in Aseprite.".into());
    }
    let pens = crate::images::convert_pens(p, &a.v)?;
    let old = a.source().to_owned();
    let (stem, ext) = old.rsplit_once('.').map_or((old.as_str(), "png"), |(s, e)| (s, e));
    let kept = (1..)
        .map(|n| if n == 1 { format!("{stem}-original.{ext}") } else { format!("{stem}-original_{n}.{ext}") })
        .find(|f| !p.files.contains_key(f))
        .unwrap();
    let data = p.files.get(&old).ok_or("The picture is missing.")?.to_vec();
    let src = format!("{stem}.png");
    let transparent = kind == Kind::Sprite;
    let mut np = p.with_file(&old, None).with_file(&kept, Some(data)).with_file(&src, Some(gc_studio::image::encode_png(&pens, transparent)));
    let mut v = a.v.clone();
    v["source"] = src.into();
    put_import(&mut v, &Value::Null);
    np = np.with_json(&a.path, &v);
    Ok(np)
}

/// A stamp: a piece of picture kept to draw with (`stamps/*.png`).
pub struct Stamp {
    pub path: String,
    pub name: String,
    pub pens: Pens,
}

/// The project's stamps, by name.
pub fn stamps(p: &Project) -> Vec<Stamp> {
    let mut out: Vec<Stamp> = p
        .files_in("stamps")
        .into_iter()
        .filter(|f| f.ends_with(".png"))
        .filter_map(|path| {
            let pens = gc_studio::source_pens(&path, p.files.get(&path)?, &Import::default()).ok()?.0;
            let name = crate::stamps::name_of(&path);
            Some(Stamp { path, name, pens })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Keep `pens` as a new stamp (a layer's see-through pixels see-through); returns its path.
pub fn add_stamp(p: &Project, pens: &Pens) -> (Project, String) {
    let path = (1..).map(|n| format!("stamps/stamp_{n}.png")).find(|f| !p.files.contains_key(f)).unwrap();
    let data = if pens.px.contains(&crate::layers::CLEAR) { crate::layers::encode(pens) } else { gc_studio::image::encode_png(pens, false) };
    (p.with_file(&path, Some(data)), path)
}

/// Rename the stamp at `path`: its file becomes `stamps/<name>.png` (letters and digits kept,
/// anything else `_`, which shows as a space). Returns the new path.
pub fn rename_stamp(p: &Project, path: &str, name: &str) -> Result<(Project, String), String> {
    let stem: String = name.trim().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let stem = stem.trim_matches('_');
    if stem.is_empty() {
        return Err("A stamp's name needs a letter or digit.".into());
    }
    let new = format!("stamps/{stem}.png");
    if new == path {
        return Ok((p.clone(), new));
    }
    if p.files.keys().any(|f| f != path && f.eq_ignore_ascii_case(&new)) {
        return Err(format!("There's already a stamp called {}.", stem.replace('_', " ")));
    }
    let data = p.files.get(path).ok_or("The stamp is gone.")?.to_vec();
    // Its walls and variants go with it.
    let meta = p.files.get(&crate::stamps::beside(path)).map(|b| b.to_vec());
    let q = p.with_file(path, None).with_file(&crate::stamps::beside(path), None).with_file(&new, Some(data));
    // Stamp layers placing it place it under its new name.
    let q = crate::layers::rename_stamp(&q.with_file(&crate::stamps::beside(&new), meta), path, &new);
    Ok((q, new))
}

/// Change a sprite's or background's import settings (and, for a background, its picture
/// to `new` = (file name, data) if given). Scenes using a background whose size changes have
/// their collision fitted to it.
pub fn set_import(p: &Project, kind: Kind, id: &str, settings: &Value, new: Option<(&str, &[u8])>) -> Result<Project, String> {
    let Some(a) = find(p, kind, id) else { return Err("It's gone.".into()) };
    let before = (kind == Kind::Background).then(|| model::background_size(p, id));
    let mut np = p.clone();
    let mut v = a.v.clone();
    if let Some((file, data)) = new {
        if kind == Kind::Background {
            check_background(file, data, settings)?;
        }
        let old = a.source().to_owned();
        let ext = extension(file);
        let src = if extension(&old) == ext {
            old.clone()
        } else {
            let stem = old.rsplit_once('.').map_or(old.as_str(), |(s, _)| s).rsplit('/').next().unwrap_or("picture").to_owned();
            np = np.with_file(&old, None);
            (1..)
                .map(|n| if n == 1 { format!("{}/{stem}.{ext}", kind.dir()) } else { format!("{}/{stem}_{n}.{ext}", kind.dir()) })
                .find(|f| !np.files.contains_key(f))
                .unwrap()
        };
        np = np.with_file(&src, Some(data.to_vec()));
        v["source"] = src.into();
    } else if kind == Kind::Background {
        let data = p.files.get(a.source()).ok_or("The picture is missing.")?;
        check_background(a.source(), data, settings)?;
    }
    put_import(&mut v, settings);
    np = np.with_json(&a.path, &v);
    if let Some(before) = before {
        let (w, h) = model::background_size(&np, id);
        if (w, h) != before {
            for s in scenes(&np) {
                if s.scene["background"] == id {
                    np = model::update_scene(&np, s.id(), |sc| model::fit_collision(sc, w / 8, h / 8));
                }
            }
        }
    }
    Ok(np)
}

/// The frame size a PNG sheet probably uses: square frames as tall as the picture when they
/// fit across it exactly, else 16x16 when that fits exactly, else the whole picture.
pub fn guess_frame(w: usize, h: usize) -> (usize, usize) {
    if h > 0 && w.is_multiple_of(h) {
        (h, h)
    } else if w.is_multiple_of(16) && h.is_multiple_of(16) {
        (16, 16)
    } else {
        (w.max(1), h.max(1))
    }
}

/// The cells of a `fw` x `fh` grid with something drawn in them (a pen other than 0, which
/// sprites leave out), in reading order: their top-left corners.
pub fn drawn_cells(pens: &Pens, fw: usize, fh: usize) -> Vec<(usize, usize)> {
    let mut out = vec![];
    if fw == 0 || fh == 0 {
        return out;
    }
    for cy in 0..pens.h / fh {
        for cx in 0..pens.w / fw {
            let (x, y) = (cx * fw, cy * fh);
            if (0..fh).any(|dy| (0..fw).any(|dx| pens.at(x + dx, y + dy) != 0)) {
                out.push((x, y));
            }
        }
    }
    out
}

/// Frames in one animation set, at most: the engine's steps in an animation (a ping-pong
/// one plays its middle frames twice, so the compiler holds it to 128).
pub const MAX_FRAMES: usize = 255;

/// Add a sprite from a PNG sheet (cut into `frame`-sized cells: every drawn cell becomes a
/// frame of "idle") or an Aseprite file (its tags become animations; see `anims_from_ase`).
pub fn import_sprite(p: &Project, file: &str, data: &[u8], frame: (usize, usize), settings: &Value) -> Result<(Project, String), String> {
    let ext = extension(file);
    let (animations, size) = match ext.as_str() {
        "aseprite" | "ase" => {
            let ase = gc_studio::aseprite::decode(data)?;
            pens_of(file, data)?;
            (anims_from_ase(&ase), (ase.w, ase.h))
        }
        "png" => {
            let (pens, _) = gc_studio::source_pens(file, data, &import_settings(settings))?;
            let (fw, fh) = frame;
            if fw == 0 || fh == 0 || fw > pens.w || fh > pens.h {
                return Err(format!("Frames of {fw}x{fh} don't fit in this {}x{} picture.", pens.w, pens.h));
            }
            let cells = drawn_cells(&pens, fw, fh);
            if cells.is_empty() {
                return Err("Nothing is drawn in it: every pixel is see-through or the lightest shade, which sprites don't draw.".into());
            }
            let duration = if cells.len() == 1 { 255 } else { FRAME_TICKS };
            let frames: Vec<Value> = cells.iter().take(MAX_FRAMES).map(|&(x, y)| rect_frame(x, y, fw, fh, duration)).collect();
            (json!({ "idle": { "facings": { "all": frames } } }), frame)
        }
        _ => return Err("A sprite is a PNG or an Aseprite file (.aseprite, .ase).".into()),
    };
    let id = new_id(p, "sp");
    let (src, path) = free_paths(p, "sprites", &stem_of(file), &ext);
    let mut v = json!({
        "format": "gcs-sprite",
        "version": 1,
        "id": id,
        "name": name_from_file(file),
        "source": src,
        "hitbox": default_hitbox(size.0, size.1),
        "animations": animations,
    });
    put_import(&mut v, settings);
    Ok((p.with_file(&src, Some(data.to_vec())).with_json(&path, &v), id))
}

/// Whether facing sets make a valid animation: `all` alone, or `side` with optional `left`
/// and with `down` and `up` together.
pub fn valid_sets(sets: &[&str]) -> bool {
    let has = |k: &str| sets.contains(&k);
    if has("all") {
        return sets.len() == 1;
    }
    has("side") && has("down") == has("up")
}

/// An Aseprite file's animations. Each tag is one; a tag ending in `_down`, `_up`, `_side`,
/// `_right` or `_left` is that facing of the animation before it (`walk_down`, `walk_up` and
/// `walk_side` make `walk`). Sets that don't go together become animations of their own.
/// Without tags, every frame plays as "idle"; without an "idle" tag, "idle" is the first
/// frame of the first animation. Durations are kept, in ticks.
pub fn anims_from_ase(ase: &Ase) -> Value {
    let n = ase.frames.len();
    let frame = |i: usize| source_frame(i, ase.w, ase.h, ticks_from_ms(ase.durations.get(i).copied().unwrap_or(100)));
    let mut groups: Vec<(String, Map<String, Value>)> = vec![];
    let tags: Vec<(String, usize, usize)> = if ase.tags.is_empty() { vec![("idle".into(), 0, n.saturating_sub(1))] } else { ase.tags.clone() };
    for (name, from, to) in tags {
        let id = identifier(&name);
        let (anim, set) = [("_down", "down"), ("_up", "up"), ("_side", "side"), ("_right", "side"), ("_left", "left")]
            .iter()
            .find_map(|(suf, set)| id.strip_suffix(suf).filter(|b| !b.is_empty()).map(|b| (b.to_owned(), *set)))
            .unwrap_or((id, "all"));
        let frames: Vec<Value> = (from..=to.min(n.saturating_sub(1))).take(MAX_FRAMES).map(frame).collect();
        if frames.is_empty() {
            continue;
        }
        let g = match groups.iter().position(|(a, _)| *a == anim) {
            Some(i) => &mut groups[i].1,
            None => {
                groups.push((anim, Map::new()));
                &mut groups.last_mut().unwrap().1
            }
        };
        g.entry(set).or_insert(Value::Array(frames));
    }
    let mut out = Map::new();
    for (anim, sets) in groups {
        let names: Vec<&str> = sets.keys().map(String::as_str).collect();
        if valid_sets(&names) {
            out.entry(anim).or_insert_with(|| json!({ "facings": ordered(sets) }));
        } else {
            for (set, frames) in sets {
                let name = if set == "all" { anim.clone() } else { identifier(&format!("{anim}_{set}")) };
                out.entry(name).or_insert_with(|| json!({ "facings": { "all": frames } }));
            }
        }
    }
    if out.is_empty() {
        out.insert("idle".into(), json!({ "facings": { "all": [frame(0)] } }));
    }
    if !out.contains_key("idle") {
        let first = &out.values().next().unwrap()["facings"];
        let sets: Map<String, Value> = first
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                let mut f = v[0].clone();
                f["duration"] = 255.into();
                (k.clone(), json!([f]))
            })
            .collect();
        let mut with_idle = Map::new();
        with_idle.insert("idle".into(), json!({ "facings": sets }));
        with_idle.extend(out);
        out = with_idle;
    }
    Value::Object(out)
}

/// Facing sets in the usual order.
fn ordered(mut sets: Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for k in SETS {
        if let Some(v) = sets.remove(k) {
            out.insert(k.into(), v);
        }
    }
    out.extend(sets);
    out
}

/// Replace a sprite's or background's picture, keeping its frames and settings. A sprite
/// cut from a PNG takes a PNG and one from Aseprite takes an Aseprite file.
pub fn replace_source(p: &Project, kind: Kind, id: &str, file: &str, data: &[u8]) -> Result<Project, String> {
    let Some(a) = find(p, kind, id) else { return Err("It's gone.".into()) };
    match kind {
        Kind::Background => check_background(file, data, &a.v["import"])?,
        Kind::Sprite => {
            if is_aseprite(a.source()) != is_aseprite(file) {
                return Err(if is_aseprite(a.source()) {
                    "This sprite's frames are numbered Aseprite frames: pick an Aseprite file, or import the PNG as a new sprite.".into()
                } else {
                    "This sprite's frames are cut from a PNG sheet: pick a PNG, or import the Aseprite file as a new sprite.".into()
                });
            }
            if !is_aseprite(file) && extension(file) != "png" {
                return Err("A sprite is a PNG or an Aseprite file (.aseprite, .ase).".into());
            }
            pens_of(file, data)?;
        }
    }
    Ok(p.with_file(a.source(), Some(data.to_vec())))
}

/// Where a sprite is used: "the player", or "Scene: actor".
pub fn sprite_uses(p: &Project, id: &str) -> Vec<String> {
    let mut out = vec![];
    if project_json(p)["player"]["sprite"] == id {
        out.push("the player".into());
    }
    for s in scenes(p) {
        for a in s.scene["actors"].as_object().into_iter().flat_map(|o| o.values()) {
            if a["sprite"] == id {
                out.push(format!("{}: {}", s.name(), a["name"].as_str().unwrap_or("an actor")));
            }
        }
    }
    out
}

/// The scenes a background is used by.
pub fn background_uses(p: &Project, id: &str) -> Vec<String> {
    scenes(p).iter().filter(|s| s.scene["background"] == id).map(|s| s.name().to_owned()).collect()
}

/// Remove a sprite or background, and its picture if nothing else uses it. Refused (with
/// where it's used) while something uses it.
pub fn delete(p: &Project, kind: Kind, id: &str) -> Result<Project, String> {
    let uses = match kind {
        Kind::Sprite => sprite_uses(p, id),
        Kind::Background => background_uses(p, id),
    };
    if !uses.is_empty() {
        return Err(format!("It's used by {}: change those first.", uses.join(", ")));
    }
    let Some(a) = find(p, kind, id) else { return Ok(p.clone()) };
    let mut next = p.with_file(&a.path, None);
    // A background's animated areas go with it.
    if kind == Kind::Background {
        for sp in crate::areas::sprites_of(p, id) {
            if let Some(s) = find(&next, Kind::Sprite, &sp) {
                let src = s.source().to_owned();
                next = next.with_file(&s.path, None).with_file(&src, None);
            }
        }
    }
    let src = a.source().to_owned();
    let shared = [Kind::Sprite, Kind::Background].iter().any(|&k| all(&next, k).iter().any(|o| o.source() == src))
        || project_json(&next)["cart"]["icon"]["source"] == src.as_str();
    let mut next = if shared { next } else { next.with_file(&src, None) };
    // A layered background's layer pictures go too, unless another background uses them.
    for f in crate::layers::files_of(&a.v) {
        if !all(&next, Kind::Background).iter().any(|o| crate::layers::files_of(&o.v).contains(&f) || o.source() == f) {
            next = next.with_file(&f, None);
        }
    }
    Ok(next)
}

/// The colours of a picture, up to 5 (5 means "more than 4"): opaque pixels only, as the
/// conversion counts them.
pub fn colours(img: &gc_studio::image::Rgba) -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = vec![];
    for c in img.px.iter().filter(|c| c[3] >= 128) {
        let rgb = [c[0], c[1], c[2]];
        if !out.contains(&rgb) {
            out.push(rgb);
            if out.len() > 4 {
                break;
            }
        }
    }
    out
}

pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// A `colourOrder` (pen i is colour i) giving each colour of `pens` (colour, pen) its pen.
/// Pens no colour uses get filler colours that aren't in the picture.
pub fn colour_order(pens: &[([u8; 3], u8)]) -> Value {
    let top = pens.iter().map(|&(_, p)| p).max().unwrap_or(0);
    let mut filler = 0u32;
    let order: Vec<String> = (0..=top)
        .map(|pen| match pens.iter().find(|&&(_, p)| p == pen) {
            Some(&(c, _)) => hex(c),
            None => loop {
                filler += 1;
                let c = [(filler >> 16) as u8, (filler >> 8) as u8, filler as u8 ^ 0x5a];
                if !pens.iter().any(|&(o, _)| o == c) {
                    break hex(c);
                }
            },
        })
        .collect();
    json!(order)
}

// ---------------------------------------------------------------- animations

/// Check an animation name: an identifier, not taken by another animation of the sprite.
pub fn check_anim_name(sprite: &Value, old: Option<&str>, name: &str) -> Result<(), String> {
    let ok = name.len() <= 32
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !ok {
        return Err("Letters, digits and _, not starting with a digit (up to 32).".into());
    }
    if Some(name) != old && sprite["animations"].get(name).is_some() {
        return Err(format!("There is already an animation called {name}."));
    }
    Ok(())
}

/// The names of a sprite's animations, in file order.
pub fn anim_names(sprite: &Value) -> Vec<String> {
    sprite["animations"].as_object().map_or(vec![], |o| o.keys().cloned().collect())
}

/// The facing sets an animation has, in the usual order.
pub fn sets_of(anim: &Value) -> Vec<String> {
    SETS.iter().filter(|s| anim["facings"].get(**s).is_some()).map(|s| s.to_string()).collect()
}

/// A new animation: one frame, the first frame of the sprite's first animation.
pub fn add_animation(p: &Project, sprite: &str, name: &str) -> Result<Project, String> {
    let Some(s) = find(p, Kind::Sprite, sprite) else { return Err("The sprite is gone.".into()) };
    check_anim_name(&s.v, None, name)?;
    let first = s.v["animations"].as_object().and_then(|o| o.values().next()).cloned().unwrap_or(Value::Null);
    let frame = sets_of(&first).first().map(|set| first["facings"][set][0].clone()).unwrap_or_else(|| rect_frame(0, 0, 16, 16, 8));
    Ok(update(p, Kind::Sprite, sprite, |s| {
        if !s["animations"].is_object() {
            s["animations"] = json!({});
        }
        s["animations"][name] = json!({ "facings": { "all": [frame] } });
    }))
}

/// Rename an animation, in place in the file's order. Actors of this sprite that start in it,
/// and animations that go on to it (`then`), follow.
pub fn rename_animation(p: &Project, sprite: &str, old: &str, new: &str) -> Result<Project, String> {
    let Some(s) = find(p, Kind::Sprite, sprite) else { return Err("The sprite is gone.".into()) };
    check_anim_name(&s.v, Some(old), new)?;
    if old == new {
        return Ok(p.clone());
    }
    let mut next = update(p, Kind::Sprite, sprite, |s| {
        let Some(o) = s["animations"].as_object() else { return };
        let renamed: Map<String, Value> = o
            .iter()
            .map(|(k, v)| {
                let mut v = v.clone();
                if v["then"] == old {
                    v["then"] = new.into();
                }
                (if k == old { new.to_owned() } else { k.clone() }, v)
            })
            .collect();
        s["animations"] = Value::Object(renamed);
    });
    for sc in scenes(&next.clone()) {
        let starts = |a: &Value| a["sprite"] == sprite && a["animation"] == old;
        if sc.scene["actors"].as_object().is_some_and(|o| o.values().any(starts)) {
            next = model::update_scene(&next, sc.id(), |s| {
                for a in s["actors"].as_object_mut().unwrap().values_mut() {
                    if starts(a) {
                        a["animation"] = new.into();
                    }
                }
            });
        }
    }
    Ok(next)
}

/// Remove an animation (not the last one). Actors that started in it go back to the usual
/// one; `then`s pointing at it are removed.
pub fn delete_animation(p: &Project, sprite: &str, name: &str) -> Result<Project, String> {
    let Some(s) = find(p, Kind::Sprite, sprite) else { return Err("The sprite is gone.".into()) };
    if anim_names(&s.v).len() <= 1 {
        return Err("A sprite needs at least one animation.".into());
    }
    let mut next = update(p, Kind::Sprite, sprite, |s| {
        let o = s["animations"].as_object_mut().unwrap();
        o.shift_remove(name);
        for v in o.values_mut() {
            if v["then"] == name
                && let Some(m) = v.as_object_mut()
            {
                m.remove("then");
            }
        }
    });
    for sc in scenes(&next.clone()) {
        let starts = |a: &Value| a["sprite"] == sprite && a["animation"] == name;
        if sc.scene["actors"].as_object().is_some_and(|o| o.values().any(starts)) {
            next = model::update_scene(&next, sc.id(), |s| {
                for a in s["actors"].as_object_mut().unwrap().values_mut() {
                    if starts(a) {
                        a.as_object_mut().unwrap().remove("animation");
                    }
                }
            });
        }
    }
    Ok(next)
}

pub const LOOPS: [(&str, &str); 4] =
    [("loop", "Loop"), ("pingpong", "Ping-pong (forwards, then back)"), ("once", "Once"), ("hold", "Once, then hold the last frame")];

/// What a once animation goes on to (None: back to idle and walk).
pub fn set_then(p: &Project, sprite: &str, anim: &str, then: Option<&str>) -> Project {
    update(p, Kind::Sprite, sprite, |s| {
        let Some(a) = s["animations"][anim].as_object_mut() else { return };
        match then {
            Some(t) => {
                a.insert("then".into(), t.into());
            }
            None => {
                a.remove("then");
            }
        }
    })
}

/// Set how an animation repeats ("loop" is the default, so it's left out of the file).
pub fn set_loop(p: &Project, sprite: &str, anim: &str, mode: &str) -> Project {
    update(p, Kind::Sprite, sprite, |s| {
        let Some(a) = s["animations"][anim].as_object_mut() else { return };
        if mode == "loop" {
            a.remove("loop");
        } else {
            a.insert("loop".into(), mode.into());
        }
        if mode != "once" {
            a.remove("then");
        }
    })
}

/// Which facing sets an animation has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// One set for every direction.
    All,
    /// Facing right, mirrored for left; also used for down and up.
    Side,
    /// Down, up and right (mirrored for left).
    Three,
}

pub const LAYOUTS: [(Layout, &str); 3] = [
    (Layout::All, "The same in every direction"),
    (Layout::Side, "Facing right (mirrored for left)"),
    (Layout::Three, "Down, up and right (mirrored for left)"),
];

/// An animation's layout, and whether it has its own left set.
pub fn layout_of(anim: &Value) -> (Layout, bool) {
    let f = &anim["facings"];
    let layout = if f.get("all").is_some() {
        Layout::All
    } else if f.get("down").is_some() {
        Layout::Three
    } else {
        Layout::Side
    };
    (layout, layout != Layout::All && f.get("left").is_some())
}

/// Change an animation's facing sets. Sets kept keep their frames; new ones start as a copy
/// of the right-facing (or the only) set.
pub fn set_layout(p: &Project, sprite: &str, anim: &str, layout: Layout, left: bool) -> Project {
    update(p, Kind::Sprite, sprite, |s| {
        let f = &s["animations"][anim]["facings"];
        let Some(old) = f.as_object() else { return };
        let base = ["side", "all", "down", "up", "left"].iter().find_map(|k| old.get(*k)).cloned().unwrap_or(json!([]));
        let side = old.get("side").cloned().unwrap_or(base.clone());
        let keep = |k: &str, or: &Value| old.get(k).cloned().unwrap_or(or.clone());
        let mut out = Map::new();
        match layout {
            Layout::All => {
                out.insert("all".into(), keep("all", &base));
            }
            Layout::Side | Layout::Three => {
                if layout == Layout::Three {
                    out.insert("down".into(), keep("down", &side));
                    out.insert("up".into(), keep("up", &side));
                }
                out.insert("side".into(), side.clone());
                if left {
                    out.insert("left".into(), keep("left", &side));
                }
            }
        }
        s["animations"][anim]["facings"] = Value::Object(out);
    })
}

/// A set's frames.
pub fn frames(sprite: &Value, anim: &str, set: &str) -> Vec<Value> {
    sprite["animations"][anim]["facings"][set].as_array().cloned().unwrap_or_default()
}

/// How long a frame lasts when the animation has others: 8 ticks, about 133 ms.
pub const FRAME_TICKS: u8 = 8;

/// Change a set's frames. A set can't be left empty or longer than `MAX_FRAMES`: such a
/// change is ignored. A still picture (one frame, held for the longest a frame can last)
/// that gains frames is animated: its 255 ticks become `FRAME_TICKS`.
pub fn update_frames(p: &Project, sprite: &str, anim: &str, set: &str, f: impl FnOnce(&mut Vec<Value>)) -> Project {
    let Some(s) = find(p, Kind::Sprite, sprite) else { return p.clone() };
    let mut fr = frames(&s.v, anim, set);
    let still = fr.len() == 1;
    f(&mut fr);
    if fr.is_empty() || fr.len() > MAX_FRAMES {
        return p.clone();
    }
    if still && fr.len() > 1 {
        for x in fr.iter_mut().filter(|x| x["duration"] == 255) {
            x["duration"] = FRAME_TICKS.into();
        }
    }
    update(p, Kind::Sprite, sprite, |s| s["animations"][anim]["facings"][set] = Value::Array(fr))
}

/// Give every frame of the sprite the same origin.
pub fn set_all_origins(p: &Project, sprite: &str, x: i64, y: i64) -> Project {
    update(p, Kind::Sprite, sprite, |s| {
        for a in s["animations"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
            for set in a["facings"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
                for f in set.as_array_mut().into_iter().flatten() {
                    f["origin"] = json!({ "x": x, "y": y });
                }
            }
        }
    })
}

/// The order a set's frames play in, as the cart plays them: ping-pong runs back without
/// repeating the ends. (Engine v0 loops every animation, "once" and "hold" too.)
pub fn play_order(n: usize, mode: &str) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    if mode == "pingpong" && n > 2 {
        order.extend((1..n - 1).rev());
    }
    order
}

/// The frame shown `tick` ticks into a looping animation with these durations.
pub fn frame_at(durations: &[u8], mode: &str, tick: u64) -> usize {
    let order = play_order(durations.len(), mode);
    let total: u64 = order.iter().map(|&i| durations[i].max(1) as u64).sum();
    if total == 0 {
        return 0;
    }
    let mut t = tick % total;
    for &i in &order {
        let d = durations[i].max(1) as u64;
        if t < d {
            return i;
        }
        t -= d;
    }
    0
}

/// The rectangle a frame takes in its picture: `rect` in a PNG sheet, or Aseprite frame n of
/// a strip of `frame`-sized frames.
pub fn frame_rect(frame: &Value, frame_size: Option<(usize, usize)>) -> (usize, usize, usize, usize) {
    let g = |k: &str| frame["rect"][k].as_u64().unwrap_or(0) as usize;
    match (frame["rect"].is_object(), frame_size) {
        (true, _) => (g("x"), g("y"), g("w"), g("h")),
        (false, Some((w, h))) => (frame["sourceFrame"].as_u64().unwrap_or(0) as usize * w, 0, w, h),
        _ => (0, 0, 1, 1),
    }
}

/// About how many bytes of ROM a sprite's frames take: each distinct frame trimmed to its
/// drawn pixels, at 2 bits a pixel. (Mirrored facings cost nothing.)
pub fn sprite_cost(sprite: &Value, pens: &Pens, frame_size: Option<(usize, usize)>) -> usize {
    let mut seen: Vec<Pens> = vec![];
    for a in sprite["animations"].as_object().into_iter().flat_map(|o| o.values()) {
        for set in a["facings"].as_object().into_iter().flat_map(|o| o.values()) {
            for f in set.as_array().into_iter().flatten() {
                let (x, y, w, h) = frame_rect(f, frame_size);
                let w = w.min(pens.w.saturating_sub(x));
                let h = h.min(pens.h.saturating_sub(y));
                let c = pens.crop(x, y, w, h);
                let t = match c.bounds() {
                    Some((bx, by, bw, bh)) => c.crop(bx, by, bw, bh),
                    None => Pens::new(0, 0),
                };
                if !seen.contains(&t) {
                    seen.push(t);
                }
            }
        }
    }
    seen.iter().map(|t| (t.w * t.h).div_ceil(4)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;
    use gc_studio::aseprite::write::{CelSpec, file};
    use gc_studio::image::encode_png;

    fn build(p: &Project) -> gc_studio::Build {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors))
    }

    /// A sheet of `n` 8x12 frames, each a block of pen n+1 % 4 (never 0), and an empty cell.
    fn sheet(n: usize) -> Vec<u8> {
        let mut pens = Pens::new(8 * (n + 1), 12);
        for i in 0..n {
            for y in 2..12 {
                for x in 1..7 {
                    pens.px[y * pens.w + i * 8 + x] = (i % 3 + 1) as u8;
                }
            }
        }
        encode_png(&pens, true)
    }

    fn bg_png(w: usize, h: usize) -> Vec<u8> {
        let mut pens = Pens::new(w, h);
        for (i, v) in pens.px.iter_mut().enumerate() {
            *v = (i % 7 % 4) as u8;
        }
        encode_png(&pens, false)
    }

    #[test]
    fn names_from_files() {
        assert_eq!(name_from_file("C:\\art\\old_man-2.png"), "Old man 2");
        assert_eq!(stem_of("My Hero!.aseprite"), "my_hero");
        assert_eq!(identifier("Walk Down"), "walk_down");
        assert_eq!(identifier("2nd"), "a_2nd");
        assert_eq!(identifier("!!"), "anim");
        assert_eq!(ticks_from_ms(100), 6);
        assert_eq!(ticks_from_ms(0), 1);
        assert_eq!(ticks_from_ms(60000), 255);
        assert_eq!(ms_from_ticks(6), 100);
        assert_eq!(guess_frame(48, 16), (16, 16));
        assert_eq!(guess_frame(40, 32), (40, 32));
        assert_eq!(guess_frame(64, 48), (16, 16));
        assert_eq!(default_hitbox(16, 16), json!({ "x": -5, "y": -6, "w": 10, "h": 6 }));
    }

    #[test]
    fn imports_a_background_and_uses_it() {
        let p = blank_project("T");
        let e = import_background(&p, "big.png", &bg_png(100, 80), &Value::Null).unwrap_err();
        assert!(e.contains("200x160") && e.contains("100x80"), "{e}");
        assert!(import_background(&p, "x.aseprite", &[], &Value::Null).is_err());
        let (p, id) = import_background(&p, "C:/pics/Room.png", &bg_png(200, 160), &Value::Null).unwrap();
        let a = find(&p, Kind::Background, &id).unwrap();
        assert_eq!((a.path.as_str(), a.source(), a.name()), ("backgrounds/room_2.json", "backgrounds/room_2.png", "Room"));
        let p = model::update_scene(&p, "sc_start", |s| s["background"] = id.clone().into());
        assert_eq!(background_uses(&p, &id), ["Start"]);
        assert!(delete(&p, Kind::Background, &id).unwrap_err().contains("Start"));
        build(&p);
        // Replacing keeps the file and the id; a wrong size is refused.
        assert!(replace_source(&p, Kind::Background, &id, "a.png", &bg_png(10, 10)).is_err());
        let p = replace_source(&p, Kind::Background, &id, "a.png", &encode_png(&Pens::new(200, 160), false)).unwrap();
        assert_eq!(p.files["backgrounds/room_2.png"].as_slice(), encode_png(&Pens::new(200, 160), false));
        // Unused, it goes with its picture.
        let p = model::update_scene(&p, "sc_start", |s| s["background"] = "bg_room".into());
        let p = delete(&p, Kind::Background, &id).unwrap();
        assert!(!p.files.contains_key("backgrounds/room_2.png") && !p.files.contains_key("backgrounds/room_2.json"));
    }

    #[test]
    fn import_settings_crop_scale_and_refit_scenes() {
        let p = blank_project("T");
        // A 100x80 picture can be a background once scaled to the screen.
        let s = json!({ "size": { "w": 200, "h": 160 } });
        let (p, id) = import_background(&p, "small.png", &bg_png(100, 80), &s).unwrap();
        assert_eq!(model::background_size(&p, &id), (200, 160));
        assert_eq!(find(&p, Kind::Background, &id).unwrap().v["import"], s);
        let p = model::update_scene(&p, "sc_start", |sc| sc["background"] = id.clone().into());
        build(&p);
        // Made bigger, the scene's collision grows with it (new cells open).
        let p = set_import(&p, Kind::Background, &id, &json!({ "size": { "w": 400, "h": 320 } }), None).unwrap();
        assert_eq!(model::background_size(&p, &id), (400, 320));
        let sc = model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert_eq!((sc["collision"].as_array().unwrap().len(), sc["collision"][0].as_str().unwrap().len()), (40, 50));
        build(&p);
        // A size that can't be a background is refused; no settings goes back to the picture's.
        assert!(set_import(&p, Kind::Background, &id, &json!({ "size": { "w": 201, "h": 160 } }), None).unwrap_err().contains("201x160"));
        assert!(set_import(&p, Kind::Background, &id, &Value::Null, None).unwrap_err().contains("100x80"));
        // A new picture of another type takes a new file, and the old one goes.
        let jpg = include_bytes!("../../gc-studio/testdata/two-tone.jpg");
        let p = set_import(&p, Kind::Background, &id, &json!({ "size": { "w": 200, "h": 160 } }), Some(("photo.jpg", jpg))).unwrap();
        let a = find(&p, Kind::Background, &id).unwrap();
        assert_eq!(a.source(), "backgrounds/small.jpg");
        assert!(!p.files.contains_key("backgrounds/small.png"));
        assert_eq!(model::background_size(&p, &id), (200, 160));
        build(&p);
    }

    #[test]
    fn new_backgrounds_and_stamps() {
        let p = blank_project("T");
        assert!(new_background(&p, "Odd", 210, 160, 0).is_err());
        let (p, id) = new_background(&p, "Big field", 400, 320, 1).unwrap();
        let a = find(&p, Kind::Background, &id).unwrap();
        assert_eq!((a.source(), a.name()), ("backgrounds/big_field.png", "Big field"));
        let pens = crate::images::convert_pens(&p, &a.v).unwrap();
        assert_eq!((pens.w, pens.h), (400, 320));
        assert!(pens.px.iter().all(|&v| v == 1));
        assert!(crate::paint::exact(&p, &a.v));
        assert_eq!(MAX_SCREENS, (10, 12));
        // Stamps are kept in stamps/, numbered, and the build doesn't mind them.
        let mut st = Pens::new(3, 2);
        st.px = vec![0, 1, 2, 3, 2, 1];
        let (p, path) = add_stamp(&p, &st);
        let (p, path2) = add_stamp(&p, &st);
        assert_eq!((path.as_str(), path2.as_str()), ("stamps/stamp_1.png", "stamps/stamp_2.png"));
        let all = stamps(&p);
        assert_eq!(all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Stamp 1", "Stamp 2"]);
        assert_eq!(all[0].pens, st);
        let p = model::update_scene(&p, "sc_start", |s| {
            s["background"] = id.clone().into();
            model::fit_collision(s, 50, 40);
        });
        build(&p);
    }

    #[test]
    fn imports_a_png_sheet_as_drawn_cells() {
        let p = blank_project("T");
        assert!(import_sprite(&p, "s.png", &sheet(3), (100, 12), &Value::Null).unwrap_err().contains("don't fit"));
        assert!(import_sprite(&p, "s.png", &encode_png(&Pens::new(16, 16), true), (16, 16), &Value::Null).unwrap_err().contains("Nothing"));
        let (p, id) = import_sprite(&p, "bat.png", &sheet(3), (8, 12), &Value::Null).unwrap();
        let s = find(&p, Kind::Sprite, &id).unwrap();
        let f = frames(&s.v, "idle", "all");
        assert_eq!(f.len(), 3, "the empty fourth cell is left out");
        assert_eq!(f[2], json!({ "rect": { "x": 16, "y": 0, "w": 8, "h": 12 }, "origin": { "x": 4, "y": 12 }, "duration": 8 }));
        assert_eq!(s.v["hitbox"], json!({ "x": -2, "y": -4, "w": 5, "h": 4 }));
        let (p, _) = model::add_actor(&p, "sc_start", &id, 60, 60);
        assert_eq!(sprite_uses(&p, &id), ["Start: Bat"], "named after its sprite");
        build(&p);
        let (pic, _) = gc_studio::source_pens("bat.png", &sheet(3), &Import::default()).unwrap();
        assert_eq!(sprite_cost(&s.v, &pic, None), 3 * (6 * 10 / 4));
    }

    fn ase(tags: &[(&str, u16, u16)], frames: usize) -> Vec<u8> {
        let cels: Vec<Vec<Option<CelSpec>>> =
            (0..frames).map(|i| vec![Some(CelSpec::Image(i as i16 % 4, 2, 4, 6, vec![[0, 0, 0, 255]; 24]))]).collect();
        file(8, 8, &[("art", true)], &cels, tags)
    }

    #[test]
    fn imports_aseprite_tags_as_animations() {
        let p = blank_project("T");
        let data = ase(&[("Walk Down", 0, 1), ("walk_up", 2, 3), ("walk_side", 4, 5), ("hurt", 6, 6), ("jump_left", 7, 7)], 8);
        let (p, id) = import_sprite(&p, "hero2.aseprite", &data, (0, 0), &Value::Null).unwrap();
        let s = find(&p, Kind::Sprite, &id).unwrap();
        assert_eq!(anim_names(&s.v), ["idle", "walk", "hurt", "jump_left"], "jump has only a left set: its own animation");
        assert_eq!(sets_of(&s.v["animations"]["walk"]), ["down", "up", "side"]);
        assert_eq!(s.v["animations"]["walk"]["facings"]["up"][1], json!({ "sourceFrame": 3, "origin": { "x": 4, "y": 8 }, "duration": 6 }));
        assert_eq!(s.v["animations"]["idle"]["facings"]["side"], json!([{ "sourceFrame": 4, "origin": { "x": 4, "y": 8 }, "duration": 255 }]));
        let (p, _) = model::add_actor(&p, "sc_start", &id, 60, 60);
        build(&p);

        // No tags: every frame is idle.
        let (p, id) = import_sprite(&p, "torch.ase", &ase(&[], 3), (0, 0), &Value::Null).unwrap();
        let s = find(&p, Kind::Sprite, &id).unwrap();
        assert_eq!(anim_names(&s.v), ["idle"]);
        assert_eq!(frames(&s.v, "idle", "all").len(), 3);
        assert_eq!(s.path, "sprites/torch.json");
        // A PNG can't replace an Aseprite file.
        assert!(replace_source(&p, Kind::Sprite, &id, "t.png", &sheet(1)).unwrap_err().contains("Aseprite"));
        assert!(replace_source(&p, Kind::Sprite, &id, "t.aseprite", &ase(&[], 2)).is_ok());
    }

    #[test]
    fn edits_animations_and_their_users() {
        let p = blank_project("T");
        let (p, actor) = model::add_actor(&p, "sc_start", "sp_hero", 60, 60);
        let p = model::update_scene(&p, "sc_start", |s| s["actors"][&actor]["animation"] = "walk".into());
        let hero = |p: &Project| find(p, Kind::Sprite, "sp_hero").unwrap().v;
        assert!(rename_animation(&p, "sp_hero", "walk", "idle").unwrap_err().contains("already"));
        assert!(rename_animation(&p, "sp_hero", "walk", "9x").is_err());
        let p = rename_animation(&p, "sp_hero", "walk", "stroll").unwrap();
        assert_eq!(anim_names(&hero(&p)), ["idle", "stroll"], "order kept");
        let actor_anim = |p: &Project| model::scene_by_id(p, "sc_start").unwrap().scene["actors"][&actor]["animation"].clone();
        assert_eq!(actor_anim(&p), "stroll");
        let p = add_animation(&p, "sp_hero", "wave").unwrap();
        assert_eq!(frames(&hero(&p), "wave", "all").len(), 1);
        let p = set_loop(&p, "sp_hero", "wave", "pingpong");
        assert_eq!(hero(&p)["animations"]["wave"]["loop"], "pingpong");
        let p = set_loop(&p, "sp_hero", "wave", "loop");
        assert!(hero(&p)["animations"]["wave"].get("loop").is_none());

        // Layouts: all -> three ways (copies) -> side with a left set -> all.
        let p = set_layout(&p, "sp_hero", "wave", Layout::Three, false);
        assert_eq!(sets_of(&hero(&p)["animations"]["wave"]), ["down", "up", "side"]);
        let p = set_layout(&p, "sp_hero", "wave", Layout::Side, true);
        assert_eq!(sets_of(&hero(&p)["animations"]["wave"]), ["side", "left"]);
        assert_eq!(layout_of(&hero(&p)["animations"]["wave"]), (Layout::Side, true));
        build(&p);
        let p = set_layout(&p, "sp_hero", "wave", Layout::All, false);
        assert_eq!(sets_of(&hero(&p)["animations"]["wave"]), ["all"]);

        // Frames: add, move, and never empty. A still frame given a second is animated: its
        // 255 ticks become 8, the copy's too.
        let p = update_frames(&p, "sp_hero", "wave", "all", |f| f[0]["duration"] = 255.into());
        assert_eq!(frames(&hero(&p), "wave", "all")[0]["duration"], 255, "one frame: as it was set");
        let p = update_frames(&p, "sp_hero", "wave", "all", |f| f.push(f[0].clone()));
        assert_eq!(frames(&hero(&p), "wave", "all").iter().map(|f| f["duration"].clone()).collect::<Vec<_>>(), [json!(8), json!(8)]);
        let same = update_frames(&p, "sp_hero", "wave", "all", |f| f.clear());
        assert!(same.same(&p));
        let p = set_all_origins(&p, "sp_hero", 7, 15);
        assert_eq!(frames(&hero(&p), "stroll", "side")[1]["origin"], json!({ "x": 7, "y": 15 }));

        // Deleting the actor's animation sends it back to idle.
        let p = delete_animation(&p, "sp_hero", "stroll").unwrap();
        assert!(actor_anim(&p).is_null());
        let p = delete_animation(&p, "sp_hero", "wave").unwrap();
        assert!(delete_animation(&p, "sp_hero", "idle").is_err(), "the last one stays");
        build(&p);
    }

    #[test]
    fn previews_play_as_the_cart_does() {
        assert_eq!(play_order(4, "pingpong"), [0, 1, 2, 3, 2, 1]);
        assert_eq!(play_order(2, "pingpong"), [0, 1]);
        let d = [2, 3, 1];
        let seq: Vec<usize> = (0..8).map(|t| frame_at(&d, "loop", t)).collect();
        assert_eq!(seq, [0, 0, 1, 1, 1, 2, 0, 0]);
        let seq: Vec<usize> = (0..9).map(|t| frame_at(&d, "pingpong", t)).collect();
        assert_eq!(seq, [0, 0, 1, 1, 1, 2, 1, 1, 1]);
    }

    #[test]
    fn colour_orders_fill_unused_pens() {
        let o = colour_order(&[([255, 0, 0], 3), ([0, 0, 255], 0)]);
        let o: Vec<&str> = o.as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!((o.len(), o[0], o[3]), (4, "#0000ff", "#ff0000"));
        assert!(o[1] != o[2]);
    }
}
