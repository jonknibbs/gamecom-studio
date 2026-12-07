//! Game.com Studio compiler: a project folder (schemas/) to a cart image.
//!
//! The project becomes one assembly file for the shared engine (engine/*.s) plus image
//! banks, which gc-asm assembles and gc-pack packs. Formats: docs/engine.md; what the
//! compiler supports: docs/studio.md.

pub mod aseprite;
pub mod bios;
pub mod cart;
pub mod engine;
pub mod font;
pub mod image;
pub mod json;
pub mod pack;
pub mod password;
pub mod project;
pub mod script;
pub mod sound;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;

use image::{Pens, Sheet};
use project::{Dir, FrameEvent, Loop, MoveKind, Project, Report, SCREEN_H, SCREEN_W, SceneKind, Sprite};
use script::{Body, Ctx, End, Gen, Sym};

/// Where the compiler reads a project from (a folder, or memory in the web editor).
pub trait Files {
    /// A file, by its project-relative path with forward slashes.
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
    /// The names of the files in a folder (empty if there is none).
    fn list(&self, dir: &str) -> Vec<String>;
}

/// A project folder on disk.
pub struct DirFiles(pub PathBuf);

impl Files for DirFiles {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.0.join(path)).map_err(|e| format!("can't read it: {e}"))
    }
    fn list(&self, dir: &str) -> Vec<String> {
        std::fs::read_dir(self.0.join(dir))
            .map(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
            .unwrap_or_default()
    }
}

/// A project in memory: path -> contents.
#[derive(Default, Clone)]
pub struct MemFiles(pub BTreeMap<String, Vec<u8>>);

impl Files for MemFiles {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0.get(path).cloned().ok_or_else(|| "no such file".to_owned())
    }
    fn list(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.0.keys().filter_map(|k| k.strip_prefix(&prefix)).filter(|k| !k.contains('/')).map(str::to_owned).collect()
    }
}

/// An error or warning, about a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub file: String,
    pub message: String,
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.file.is_empty() { write!(f, "{}", self.message) } else { write!(f, "{}: {}", self.file, self.message) }
    }
}

/// A finished build.
pub struct Build {
    pub rom: Vec<u8>,
    /// Labels, `BB:AAAA name` (as `gcs asm` writes).
    pub sym: String,
    /// Variables, scenes and events with their addresses, as JSON (for live watch and tracing).
    pub map: String,
    /// The generated assembly, for reading and debugging.
    pub source: String,
    /// The assembler's `=` constants (`AF_ONCE`, `SAVE_BYTES`, `SCENE_MAX`) by name: what
    /// tests check the compiler's own copies against.
    pub consts: Vec<(String, i64)>,
    pub warnings: Vec<Diag>,
    /// A few lines on what was built and how much space it takes.
    pub summary: String,
    pub usage: Usage,
}

impl Build {
    /// The address of a label (`text_open`, `cam_x`, an event's `g_ev_...`), from the symbols:
    /// what tests and tools read RAM by, so they follow the engine's layout.
    pub fn label(&self, name: &str) -> Option<u16> {
        let l = self.sym.lines().find(|l| l.split_whitespace().nth(1) == Some(name))?;
        u16::from_str_radix(l.get(3..7)?, 16).ok()
    }

    /// The value of an assembler constant (`NAME = value` in the engine or the generated source).
    pub fn constant(&self, name: &str) -> Option<i64> {
        self.consts.iter().find(|(n, _)| n == name).map(|&(_, v)| v)
    }
}

/// How much of each limited resource the game uses, against the limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// The engine and the game's tables (sprites, animations, frames), in bytes (banks $20-$21).
    pub code: usize,
    pub code_limit: usize,
    /// The engine's own part of `code`, the same in every game: the rest is the game's.
    pub engine: usize,
    /// 16 KiB cart banks for backgrounds, sprite frames, the icon, samples, and the 8 KiB data
    /// banks of scripts and scenes (two to an image bank).
    pub image_banks: usize,
    pub image_bank_limit: usize,
    /// Number variables: the game's, plus the most any one scene has.
    pub variables: usize,
    pub variable_limit: usize,
    pub flags: usize,
    pub flag_limit: usize,
    /// Bits the saved variables take in the save record.
    pub save_bits: usize,
    pub save_bit_limit: usize,
}

/// Bits a save holds for variables: the record's 61 data bytes, less the layout version and
/// the checksum (engine/save.s).
pub const SAVE_BITS: usize = 59 * 8;

/// Bits a saved number in lo..=hi takes.
pub fn save_width(lo: i32, hi: i32) -> u8 {
    let span = (hi - lo) as u32;
    (32 - span.leading_zeros()).max(1) as u8
}

/// The failure of a build: its errors and the warnings so far.
#[derive(Debug)]
pub struct Failed {
    pub errors: Vec<Diag>,
    pub warnings: Vec<Diag>,
}

/// Bytes the engine's code and the game's data may take in banks $20-$21 (MMU2 and MMU3).
pub const CODE_LIMIT: usize = 0x4000 - 0x20;
/// The widest and tallest scene, in pixels (project::MAX_CELLS cells).
pub const MAX_SCENE: usize = 8 * project::MAX_CELLS;
/// A data bank: 8 KiB, read through MMU4 at $8000 (scripts, scene data, collision grids).
pub const DATA_BANK_SIZE: usize = 0x2000;
/// The most bytes of a scene's data (engine/ram.s, SCENE_MAX).
pub const SCENE_MAX: usize = 1024;

pub fn build(files: &dyn Files) -> Result<Build, Failed> {
    let mut r = Report { errors: vec![], warnings: vec![] };
    let built = project::load(files, &mut r).and_then(|p| compile(files, &p, &mut r));
    match built {
        Some(mut b) if r.errors.is_empty() => {
            b.warnings = r.warnings;
            Ok(b)
        }
        _ => Err(Failed { errors: r.errors, warnings: r.warnings }),
    }
}

/// An image to put in a bank.
struct Placed {
    bank: u8,
    x: usize,
    y: usize,
}

/// Frames, animations and sprite records, deduplicated.
#[derive(Default)]
struct Tables {
    images: Vec<Pens>,
    image_ids: HashMap<Pens, usize>,
    /// image, dx, dy
    frames: Vec<(usize, i32, i32)>,
    frame_ids: HashMap<(usize, i32, i32), usize>,
    anims: Vec<AnimRec>,
    anim_ids: HashMap<AnimRec, usize>,
    /// Frame event lists, as assembly lines.
    fevents: Vec<Vec<String>>,
    fevent_ids: HashMap<Vec<String>, usize>,
    /// hitbox w, h, its offset x, y; per animation (standing, walking, then the named ones
    /// in `Names::anims` order) its records facing down, up, right and left
    sprites: Vec<SpriteRec>,
    sprite_ids: HashMap<(String, String), usize>,
}

/// An animation record (engine.s): flags (AF_*), the next animation ($FF: none), and steps:
/// frame, ticks, frame events (0: none, n: list n - 1).
type AnimRec = (u8, u8, Vec<(usize, u8, usize)>);
/// A sprite's hitbox (w, h, x, y) and its animations' records, as in `Names::sprites`.
type SpriteRec = (i32, i32, i32, i32, Vec<[usize; 4]>);

/// Animation record flags (engine.s), checked against the engine by tests/layout.rs.
pub const AF_MIRROR: u8 = 1;
pub const AF_ONCE: u8 = 2;
pub const AF_HOLD: u8 = 4;
pub const AF_EVENTS: u8 = 8;
/// Steps an animation record can hold (the engine reaches them with byte offsets).
const MAX_STEPS: usize = 126;
/// Named animations scripts can play (the engine's sprite records hold 32 in all).
const MAX_NAMED_ANIMS: usize = 30;
/// The animations a platformer's player plays by itself, besides idle and walk.
pub const PLATFORM_ANIMS: [&str; 3] = ["jump", "fall", "climb"];

/// Project-wide numbers for what the engine names with bytes.
#[derive(Default)]
pub struct Names {
    /// The animations scripts play (actor.set_animation) or once animations go on to, by
    /// name: the engine's animation numbers from 2 (0 and 1 are standing and walking).
    pub anims: BTreeMap<String, u8>,
    /// Signals frame events send, from 1.
    pub signals: BTreeMap<String, u8>,
    /// The sound effects' ids.
    pub effects: HashSet<String>,
}

impl Tables {
    fn image(&mut self, p: Pens) -> usize {
        if let Some(&i) = self.image_ids.get(&p) {
            return i;
        }
        self.images.push(p.clone());
        self.image_ids.insert(p, self.images.len() - 1);
        self.images.len() - 1
    }
    fn frame(&mut self, f: (usize, i32, i32)) -> usize {
        *self.frame_ids.entry(f).or_insert_with(|| {
            self.frames.push(f);
            self.frames.len() - 1
        })
    }
    fn anim(&mut self, a: AnimRec) -> usize {
        if let Some(&i) = self.anim_ids.get(&a) {
            return i;
        }
        self.anims.push(a.clone());
        self.anim_ids.insert(a, self.anims.len() - 1);
        self.anims.len() - 1
    }
    /// The number of a frame's event list (0: none).
    fn fevent(&mut self, events: &[FrameEvent], names: &Names) -> Result<usize, String> {
        if events.is_empty() {
            return Ok(0);
        }
        let mut l = vec![];
        for e in events {
            match e {
                FrameEvent::Sound(id) if names.effects.contains(id) => {
                    l.push("        .db FE_SOUND".to_owned());
                    l.push(format!("        .dw g_sf_{id}"));
                }
                FrameEvent::Sound(id) => return Err(format!("a frame event plays \"{id}\", which is not a sound effect")),
                FrameEvent::Signal(n) => l.push(format!("        .db FE_SIGNAL, {}", names.signals[n])),
                FrameEvent::Palette(d, t) => l.push(format!("        .db FE_PALETTE, ${d:02X}, {t}")),
            }
        }
        l.push("        .db FE_END".to_owned());
        if let Some(&i) = self.fevent_ids.get(&l) {
            return Ok(i + 1);
        }
        self.fevents.push(l.clone());
        self.fevent_ids.insert(l, self.fevents.len() - 1);
        Ok(self.fevents.len())
    }
}

/// The sprite record for `sprite` standing with animation `idle` (walking with "walk" if it
/// has one).
/// A sprite's pixels: a PNG sheet, or an Aseprite file's frames side by side (with their
/// width and height).
struct SpriteSheet {
    px: Pens,
    frame_size: Option<(usize, usize, usize)>,
}

fn load_sprite_sheet(files: &dyn Files, s: &Sprite) -> Result<SpriteSheet, String> {
    let data = files.read(&s.source).map_err(|e| format!("{}: {e}", s.source))?;
    let (px, frame_size) = source_pens(&s.source, &data, &s.import).map_err(|e| format!("{}: {e}", s.source))?;
    Ok(SpriteSheet { px, frame_size })
}

/// An Aseprite file's frame width, height and frame count.
pub type FrameSize = (usize, usize, usize);

/// An image file as pens, converted exactly as a build converts it: a PNG, or an Aseprite
/// file's frames side by side (then also its frame width, height and count). The editor
/// draws scenes from this, so it shows what the cart will.
pub fn source_pens(path: &str, data: &[u8], import: &image::Import) -> Result<(Pens, Option<FrameSize>), String> {
    if !(path.ends_with(".aseprite") || path.ends_with(".ase")) {
        return Ok((image::to_pens(&image::decode_image(data)?, import)?, None));
    }
    let ase = aseprite::decode(data)?;
    let n = ase.frames.len();
    if ase.w * n > 16384 {
        return Err("too many frames".into());
    }
    // One strip, converted at once, so every frame maps its colours the same way.
    let mut strip = image::Rgba { w: ase.w * n, h: ase.h, px: vec![[0; 4]; ase.w * n * ase.h] };
    for (i, f) in ase.frames.iter().enumerate() {
        for y in 0..ase.h {
            strip.px[y * strip.w + i * ase.w..][..ase.w].copy_from_slice(&f.px[y * ase.w..][..ase.w]);
        }
    }
    Ok((image::to_pens(&strip, import)?, Some((ase.w, ase.h, n))))
}

fn sprite_variant(
    t: &mut Tables,
    sheets: &HashMap<String, SpriteSheet>,
    s: &Sprite,
    idle: &str,
    names: &Names,
) -> Result<usize, String> {
    let key = (s.id.clone(), idle.to_owned());
    if let Some(&i) = t.sprite_ids.get(&key) {
        return Ok(i);
    }
    let (hx, hy, hw, hh) = s.hitbox;
    if hw > 255 || hh > 255 || !(-128..128).contains(&hx) || !(-128..128).contains(&hy) {
        return Err("the hitbox must be at most 255x255, within 128 pixels of the origin".into());
    }
    let find = |name: &str| s.anims.iter().find(|a| a.name == name);
    let idle_anim = find(idle).ok_or_else(|| format!("sprite \"{}\" has no animation \"{idle}\"", s.id))?;
    let walk_anim = find("walk").unwrap_or(idle_anim);
    let mut slots = vec![anim_records(t, sheets, s, idle_anim, names)?, anim_records(t, sheets, s, walk_anim, names)?];
    for name in names.anims.keys() {
        // A platformer's player without a fall animation falls with its jump one, and one
        // without a run animation runs with its walk one.
        let anim = find(name)
            .or_else(|| match name.as_str() {
                "fall" => find("jump"),
                "run" => find("walk"),
                _ => None,
            })
            .unwrap_or(idle_anim);
        slots.push(anim_records(t, sheets, s, anim, names)?);
    }
    t.sprites.push((hw, hh, hx, hy, slots));
    t.sprite_ids.insert(key, t.sprites.len() - 1);
    Ok(t.sprites.len() - 1)
}

/// An animation's records facing down, up, right and left.
fn anim_records(
    t: &mut Tables,
    sheets: &HashMap<String, SpriteSheet>,
    s: &Sprite,
    anim: &project::Anim,
    names: &Names,
) -> Result<[usize; 4], String> {
    let SpriteSheet { px: sheet, frame_size } = &sheets[&s.id];
    let (hx, hy, ..) = s.hitbox;
    let mut recs = [0; 4];
    for (di, d) in [Dir::Down, Dir::Up, Dir::Right, Dir::Left].into_iter().enumerate() {
        let f = &anim.facings;
        let (set, mirror) = if f.contains_key("all") {
            ("all", false)
        } else {
            match d {
                Dir::Right => ("side", false),
                Dir::Left if f.contains_key("left") => ("left", false),
                Dir::Left => ("side", true),
                Dir::Down if f.contains_key("down") => ("down", false),
                Dir::Up if f.contains_key("up") => ("up", false),
                _ => ("side", false),
            }
        };
        let frames = &f[set];
        let mut order: Vec<usize> = (0..frames.len()).collect();
        if anim.mode == Loop::PingPong && frames.len() > 2 {
            order.extend((1..frames.len() - 1).rev());
        }
        let mut steps = vec![];
        for i in order {
            let fr = &frames[i];
            let (rx, ry, rw, rh) = match (fr.rect, fr.source_frame, frame_size) {
                (Some(r), ..) => r,
                (None, Some(n), Some((w, h, count))) if n < *count => ((n * w) as i32, 0, *w as i32, *h as i32),
                (None, Some(n), _) => {
                    return Err(format!("animation \"{}\" {set} frame {i}: {} has no frame {n}", anim.name, s.source));
                }
                _ => unreachable!("checked when loading"),
            };
            if rx < 0 || ry < 0 || (rx + rw) as usize > sheet.w || (ry + rh) as usize > sheet.h {
                return Err(format!(
                    "animation \"{}\" {set} frame {i}: rect is outside the {}x{} image",
                    anim.name, sheet.w, sheet.h
                ));
            }
            let cut = sheet.crop(rx as usize, ry as usize, rw as usize, rh as usize);
            let (tx, ty, tw, th) = cut.bounds().unwrap_or((0, 0, 1, 1));
            if tw > SCREEN_W as usize || th > SCREEN_H as usize {
                return Err(format!("animation \"{}\": a frame is larger than the screen", anim.name));
            }
            let img = t.image(cut.crop(tx, ty, tw, th));
            let (ox, oy) = fr.origin;
            let (tx, ty, tw) = (tx as i32, ty as i32, tw as i32);
            // Mirrored frames are drawn reversed, about the origin.
            let dx = if mirror { ox - tw - tx - hx } else { tx - ox - hx };
            let dy = ty - oy - hy;
            if !(-128..128).contains(&dx) || !(-128..128).contains(&dy) {
                return Err(format!("animation \"{}\": a frame is more than 128 pixels from the hitbox", anim.name));
            }
            let ev = t.fevent(&fr.events, names).map_err(|e| format!("animation \"{}\" {set} frame {i}: {e}", anim.name))?;
            steps.push((t.frame((img, dx, dy)), fr.duration, ev));
        }
        if steps.len() > MAX_STEPS {
            return Err(format!("animation \"{}\" has more than {MAX_STEPS} steps", anim.name));
        }
        let mut flags = if mirror { AF_MIRROR } else { 0 };
        flags |= match anim.mode {
            Loop::Once => AF_ONCE,
            Loop::Hold => AF_HOLD,
            _ => 0,
        };
        if steps.iter().any(|st| st.2 != 0) {
            flags |= AF_EVENTS;
        }
        let then = anim.then.as_ref().map_or(0xFF, |n| names.anims[n]);
        recs[di] = t.anim((flags, then, steps));
    }
    Ok(recs)
}

/// Every script in the project.
fn all_scripts(p: &Project) -> Vec<&project::Script> {
    let mut v: Vec<&project::Script> = vec![];
    for s in &p.scenes {
        v.extend(s.init.iter().chain(&s.update).chain(&s.touch).chain(&s.player_hit));
        for a in &s.actors {
            v.extend(a.init.iter().chain(&a.interact).chain(&a.update).chain(&a.anim_end).chain(&a.hit).chain(&a.stomped));
        }
        for t in &s.triggers {
            v.extend(t.enter.iter().chain(&t.leave));
        }
        v.extend(s.touch_regions.iter().filter_map(|t| t.tap.as_ref()));
    }
    v.extend(p.customs.iter().map(|c| &c.body));
    v
}

/// Every event object of type `ty` in a script, nested ones too.
fn events_of<'v>(v: &'v json::Value, ty: &str, out: &mut Vec<&'v json::Value>) {
    match v {
        json::Value::Arr(items) => items.iter().for_each(|i| events_of(i, ty, out)),
        json::Value::Obj(fields) => {
            if v.get("type").is_some_and(|t| matches!(t, json::Value::Str(s) if s == ty)) {
                out.push(v);
            }
            fields.iter().for_each(|(_, f)| events_of(f, ty, out));
        }
        _ => {}
    }
}

/// The animations scripts play and once animations go on to, and the signals frame events
/// send, numbered.
fn names(p: &Project, r: &mut Report) -> Names {
    let mut anims: BTreeSet<String> = BTreeSet::new();
    for sc in all_scripts(p) {
        let mut evs = vec![];
        events_of(&sc.events, "actor.set_animation", &mut evs);
        for e in evs {
            if let Some(json::Value::Str(a)) = e.get("animation") {
                anims.insert(a.clone());
            }
        }
    }
    // A platformer's player jumps, falls and climbs with these.
    if p.scenes.iter().any(|s| s.kind == SceneKind::Platformer) {
        anims.extend(PLATFORM_ANIMS.map(str::to_owned));
        // And runs with this, when the game has a run button.
        if p.platform.run_button != 0 {
            anims.insert("run".to_owned());
        }
    }
    // What a once animation goes on to, for every animation that can play.
    let mut standing: BTreeSet<String> = ["idle", "walk"].map(str::to_owned).into();
    for s in &p.scenes {
        standing.extend(s.actors.iter().filter_map(|a| a.animation.clone()));
        standing.extend(s.areas.iter().map(|a| a.animation.clone()));
    }
    loop {
        let before = anims.len();
        for sp in &p.sprites {
            for a in &sp.anims {
                if let Some(then) = &a.then
                    && (anims.contains(&a.name) || standing.contains(&a.name))
                {
                    anims.insert(then.clone());
                }
            }
        }
        if anims.len() == before {
            break;
        }
    }
    if anims.len() > MAX_NAMED_ANIMS {
        r.error("", format!("scripts play {} different animations; the engine has room for {MAX_NAMED_ANIMS}", anims.len()));
    }
    let effects: HashSet<String> = p.sounds.iter().filter(|s| s.effect.is_some()).map(|s| s.id.clone()).collect();
    let mut signals: BTreeSet<String> = BTreeSet::new();
    for sp in &p.sprites {
        for a in &sp.anims {
            for fr in a.facings.values().flatten() {
                for e in &fr.events {
                    match e {
                        FrameEvent::Signal(n) => {
                            signals.insert(n.clone());
                        }
                        FrameEvent::Sound(id) if !effects.contains(id) => r.error(
                            &sp.file,
                            format!("animation \"{}\": a frame event plays \"{id}\", which is not a sound effect", a.name),
                        ),
                        _ => {}
                    }
                }
            }
        }
    }
    if signals.len() > 255 {
        r.error("", "more than 255 different signals".into());
    }
    if anims.len() > 253 {
        r.error("", "more than 253 different animation names".into());
    }
    Names {
        anims: anims.into_iter().enumerate().map(|(i, n)| (n, (i + 2).min(255) as u8)).collect(),
        signals: signals.into_iter().enumerate().map(|(i, n)| (n, (i + 1).min(255) as u8)).collect(),
        effects,
    }
}

fn load_pens(files: &dyn Files, path: &str, import: &image::Import) -> Result<Pens, String> {
    let data = files.read(path).map_err(|e| format!("{path}: {e}"))?;
    let rgba = image::decode_image(&data).map_err(|e| format!("{path}: {e}"))?;
    image::to_pens(&rgba, import).map_err(|e| format!("{path}: {e}"))
}

fn hex_word(v: i32) -> String {
    format!("${:04X}", v as u16)
}

fn compile(files: &dyn Files, p: &Project, r: &mut Report) -> Option<Build> {
    // ---------------------------------------------------------------- names
    let mut syms: HashMap<String, Sym> = HashMap::new();
    let mut add = |r: &mut Report, file: &str, id: &str, s: Sym| {
        if syms.insert(id.to_owned(), s).is_some() {
            r.error(file, format!("id \"{id}\" is used for two things"));
        }
    };
    let (mut nglobal, mut nflag) = (0usize, 0usize);
    for v in &p.vars {
        if v.flag {
            add(r, "project.json", &v.id, Sym::Flag(nflag as u16));
            nflag += 1;
        } else {
            add(r, "project.json", &v.id, Sym::Global(nglobal as u8));
            nglobal += 1;
        }
    }
    for (id, &v) in &p.consts {
        add(r, "project.json", id, Sym::Const(v));
    }
    let scene_var_max = p.scenes.iter().map(|s| s.vars.len()).max().unwrap_or(0);
    if nglobal + scene_var_max > engine::ram::MAX_VARS {
        r.error("project.json", format!("{nglobal} variables plus {scene_var_max} scene variables is more than 256"));
        return None;
    }
    if nflag > engine::ram::MAX_FLAGS {
        r.error("project.json", format!("{nflag} flags is more than {}", engine::ram::MAX_FLAGS));
    }
    for s in &p.scenes {
        add(r, &s.file, &s.id, Sym::Scene(format!("g_sc_{}", s.id)));
        for (i, (id, _)) in s.vars.iter().enumerate() {
            add(r, &s.file, id, Sym::SceneVar { scene: s.id.clone(), slot: (nglobal + i) as u8 });
        }
        if s.actors.len() + s.areas.len() + 1 > engine::ram::MAX_ACTORS {
            r.error(&s.file, format!("the player, actors and animated areas take more than {} slots", engine::ram::MAX_ACTORS));
        }
        for (i, a) in s.actors.iter().enumerate() {
            add(r, &s.file, &a.id, Sym::Actor { scene: s.id.clone(), index: (i + 1) as u8 });
            for (n, (id, _)) in a.vars.iter().enumerate() {
                add(r, &s.file, id, Sym::ActorVar { actor: a.id.clone(), n: n as u8 });
            }
        }
        for t in &s.triggers {
            add(r, &s.file, &t.id, Sym::Other("trigger"));
        }
        for a in s.areas.iter().filter(|a| !a.shared) {
            add(r, &s.file, &a.id, Sym::Other("animated area"));
        }
        for t in &s.touch_regions {
            add(r, &s.file, &t.id, Sym::Other("touch region"));
        }
    }
    for s in &p.sprites {
        add(r, &s.file, &s.id, Sym::Other("sprite"));
    }
    for b in &p.backgrounds {
        add(r, &b.file, &b.id, Sym::Other("background"));
        for a in &b.areas {
            add(r, &b.file, &a.id, Sym::Other("animated area"));
        }
    }
    for s in &p.sounds {
        add(r, &s.file, &s.id, Sym::Other(if s.effect.is_some() { "sound effect" } else { "music" }));
    }
    for c in &p.customs {
        add(r, &c.body.file, &c.id, Sym::Script { label: format!("g_scr_{}", c.id), params: c.params.len() });
        for (i, id) in c.params.iter().enumerate() {
            add(r, &c.body.file, id, Sym::Param { script: c.id.clone(), i });
        }
    }
    // ---------------------------------------------------------------- the save layout
    // (width, bit 7 for a flag; variable index or flag number; minimum) per saved variable.
    let entry = |v: &project::Var| match syms.get(&v.id) {
        Some(Sym::Flag(i)) => Some((0x81, *i, 0)),
        Some(Sym::Global(i)) => Some(match v.range {
            Some((lo, hi)) => (save_width(lo, hi), *i as u16, lo),
            None => (16, *i as u16, 0),
        }),
        _ => None,
    };
    let mut save: Vec<(u8, u16, i32)> = p.vars.iter().filter(|v| v.saved).filter_map(entry).collect();
    // The level (0 to the number of levels) is variable $FFFF to the engine: cur_level sits
    // just below vars. It goes first in a save and a password.
    let level_entry = (save_width(0, p.levels.len() as i32), 0xFFFF, 0);
    if p.level_saved {
        save.insert(0, level_entry);
    }
    // The password's variables, in the same packing (password.rs).
    let mut pass: Vec<(u8, u16, i32)> = vec![];
    if p.level_password {
        pass.push(level_entry);
    }
    for id in &p.password {
        match p.vars.iter().find(|v| &v.id == id).and_then(entry) {
            Some(e) => pass.push(e),
            None => r.error("project.json", format!("save.password: there is no variable or flag \"{id}\"")),
        }
    }
    let pass_bits: usize = pass.iter().map(|e| (e.0 & 0x1F) as usize).sum();
    if pass_bits > password::MAX_BITS {
        r.error(
            "project.json",
            format!(
                "the password's variables take {pass_bits} bits; a password ({} characters) holds {}. Give numbers a smaller range (min and max), or put fewer in it",
                password::MAX_CHARS,
                password::MAX_BITS
            ),
        );
    }
    let pass_bytes = password::bytes_for(pass_bits);
    let save_bits: usize = save.iter().map(|e| (e.0 & 0x1F) as usize).sum();
    if save_bits > SAVE_BITS {
        r.error("project.json", format!("the saved variables take {save_bits} bits; a save holds {SAVE_BITS}. Give numbers a smaller range (min and max), or save fewer"));
    }
    if !save.is_empty() && p.program_id == 0 {
        r.error("project.json", "a game that saves needs a program id other than 0000 (Game settings): the BIOS keeps saves by program id".into());
    }

    let scene = |id: &str| p.scenes.iter().find(|s| s.id == id);
    let sprite = |id: &str| p.sprites.iter().find(|s| s.id == id);
    if scene(&p.start_scene).is_none() {
        r.error("project.json", format!("start: there is no scene \"{}\"", p.start_scene));
    }
    if sprite(&p.player_sprite).is_none() {
        r.error("project.json", format!("player: there is no sprite \"{}\"", p.player_sprite));
    }
    let after = p.after_levels.iter().map(|a| ("levels.after".to_owned(), a));
    for (what, a) in p.levels.iter().enumerate().map(|(i, a)| (format!("level {}", i + 1), a)).chain(after) {
        match scene(&a.scene) {
            None => r.error("project.json", format!("{what}: there is no scene \"{}\"", a.scene)),
            Some(s) if a.at.is_none() && s.kind != SceneKind::PointClick => r.error(
                "project.json",
                format!("{what}: give where the player arrives in \"{}\" (x and y)", a.scene),
            ),
            _ => {}
        }
    }
    if p.levels.len() > 255 {
        r.error("project.json", format!("there are {} levels; the most is 255", p.levels.len()));
    }
    if (p.level_saved || p.level_password) && p.levels.is_empty() {
        r.error("project.json", "levels: the level is saved, but there are no levels".into());
    }
    if !r.errors.is_empty() {
        return None;
    }

    // ---------------------------------------------------------------- images
    let mut sheets: HashMap<String, SpriteSheet> = HashMap::new();
    for s in &p.sprites {
        match load_sprite_sheet(files, s) {
            Ok(px) => {
                sheets.insert(s.id.clone(), px);
            }
            Err(e) => r.error(&s.file, e),
        }
    }
    let mut backgrounds: Vec<(String, Pens)> = vec![];
    for s in &p.scenes {
        if backgrounds.iter().any(|(id, _)| *id == s.background) {
            continue;
        }
        let Some(b) = p.backgrounds.iter().find(|b| b.id == s.background) else {
            r.error(&s.file, format!("background: there is no background \"{}\"", s.background));
            continue;
        };
        match load_pens(files, &b.source, &b.import) {
            Ok(px) if (SCREEN_W as usize..=MAX_SCENE).contains(&px.w)
                && (SCREEN_H as usize..=MAX_SCENE).contains(&px.h)
                && px.w % 8 == 0
                && px.h % 8 == 0 =>
            {
                backgrounds.push((b.id.clone(), px))
            }
            Ok(px) => r.error(
                &b.file,
                format!(
                    "{} is {}x{}; a background is 200x160 (one screen) up to {MAX_SCENE}x{MAX_SCENE}, in multiples of 8 pixels",
                    b.source, px.w, px.h
                ),
            ),
            Err(e) => r.error(&b.file, e),
        }
    }
    // Each scene is its background's size, and its collision one cell per 8 pixels of it.
    let bg_size: HashMap<String, (usize, usize)> = backgrounds.iter().map(|(id, px)| (id.clone(), (px.w, px.h))).collect();
    let mut scene_size: Vec<(usize, usize)> = vec![];
    let mut scene_grid: Vec<Vec<u8>> = vec![];
    for s in &p.scenes {
        let (w, h) = bg_size.get(&s.background).copied().unwrap_or((SCREEN_W as usize, SCREEN_H as usize));
        let (cols, rows) = (w / 8, h / 8);
        if s.grid.is_empty() {
            scene_grid.push(vec![0; cols * rows]);
        } else {
            if (s.grid_cols, s.grid_rows) != (cols, rows) {
                r.error(
                    &s.file,
                    format!(
                        "the collision is {} cells across and {} down; a {w}x{h} background needs {cols} by {rows}",
                        s.grid_cols, s.grid_rows
                    ),
                );
            }
            scene_grid.push(s.grid.clone());
        }
        if cols * rows > project::MAX_GRID {
            r.error(&s.file, format!("{w}x{h} takes {} bytes of collision; a scene has room for {}", cols * rows, project::MAX_GRID));
        }
        scene_size.push((w, h));
    }
    // The menu icon: 64x64, all four pens opaque. The BIOS shows it in the two-cart chooser.
    let icon = match &p.icon {
        Some((source, import)) => match load_pens(files, source, import) {
            Ok(px) if px.w == 64 && px.h == 64 => Some(px),
            Ok(px) => {
                r.error("project.json", format!("cart.icon: {source} is {}x{}; an icon is 64x64", px.w, px.h));
                None
            }
            Err(e) => {
                r.error("project.json", format!("cart.icon: {e}"));
                None
            }
        },
        None => None,
    };
    if !r.errors.is_empty() {
        return None;
    }

    // ---------------------------------------------------------------- sprites
    let names = names(p, r);
    let mut t = Tables::default();
    let mut variant = |r: &mut Report, file: &str, id: &str, idle: &str| -> Option<usize> {
        let Some(s) = sprite(id) else {
            r.error(file, format!("there is no sprite \"{id}\""));
            return None;
        };
        sprite_variant(&mut t, &sheets, s, idle, &names).map_err(|e| r.error(&s.file, e)).ok()
    };
    let player_sprite = variant(r, "project.json", &p.player_sprite, "idle");
    // Sprites scripts launch as projectiles, standing (their idle animation).
    let mut launched: BTreeSet<String> = BTreeSet::new();
    for sc in all_scripts(p) {
        let mut evs = vec![];
        events_of(&sc.events, "actor.launch", &mut evs);
        for e in evs {
            if let Some(json::Value::Str(s)) = e.get("sprite") {
                launched.insert(s.clone());
            }
        }
    }
    if let Some(sh) = &p.shot {
        if sprite(&sh.sprite).is_none() {
            r.error("project.json", format!("player.shot: there is no sprite \"{}\"", sh.sprite));
        }
        launched.insert(sh.sprite.clone());
    }
    let mut launch_sprites: HashMap<String, usize> = HashMap::new();
    for id in &launched {
        if sprite(id).is_some()
            && let Some(v) = variant(r, "", id, "idle")
        {
            launch_sprites.insert(id.clone(), v);
        }
    }
    struct ActorRec {
        flags: String,
        sprite: usize,
        x: i32,
        y: i32,
        dir: Dir,
        talk: Option<String>,
    }
    let hitbox_of = |id: &str| sprite(id).map_or((0, 0, 1, 1), |s| s.hitbox);
    let mut scene_actors: Vec<Vec<ActorRec>> = vec![];
    for s in &p.scenes {
        let mut recs = vec![];
        let (hx, hy, ..) = hitbox_of(&p.player_sprite);
        // Scene changes place the player; only the start scene's record is used as is.
        let (x, y) = if s.id == p.start_scene { (p.start.0 + hx, p.start.1 + hy) } else { (0, 0) };
        recs.push(ActorRec {
            // A point-and-click scene has no player: its record stays inactive.
            flags: match s.kind {
                SceneKind::PointClick => "0",
                SceneKind::TopDown => "F_ACTIVE | F_VISIBLE | F_PLAYER",
                SceneKind::Platformer => "F_ACTIVE | F_VISIBLE | F_PLAYER | F_GRAVITY",
                SceneKind::Shmup => "F_ACTIVE | F_VISIBLE | F_PLAYER | F_SHMUP",
            }
            .to_owned(),
            sprite: player_sprite.unwrap_or(0),
            x,
            y,
            dir: p.start_dir,
            talk: None,
        });
        for a in &s.actors {
            let idle = a.animation.as_deref().unwrap_or("idle");
            let Some(v) = variant(r, &s.file, &a.sprite, idle) else { continue };
            let (hx, hy, ..) = hitbox_of(&a.sprite);
            let mut flags = "F_ACTIVE".to_owned();
            if a.visible {
                flags += " | F_VISIBLE";
            }
            if a.solid {
                flags += " | F_SOLID";
            }
            // In a platformer, actors that move themselves fall, and walk across.
            let mut dir = a.dir;
            if s.kind == SceneKind::Platformer && a.movement.walks() {
                flags += " | F_GRAVITY";
                if matches!(dir, Dir::Down | Dir::Up) {
                    dir = Dir::Right;
                }
            }
            let talk = a.interact.as_ref().map(|_| format!("g_talk_{}", a.id));
            recs.push(ActorRec { flags, sprite: v, x: a.x + hx, y: a.y + hy, dir, talk });
        }
        for a in &s.areas {
            let Some(v) = variant(r, &s.file, &a.sprite, &a.animation) else { continue };
            let (hx, hy, ..) = hitbox_of(&a.sprite);
            recs.push(ActorRec { flags: "F_ACTIVE | F_VISIBLE".into(), sprite: v, x: a.x + hx, y: a.y + hy, dir: Dir::Down, talk: None });
        }
        let (sw, sh) = scene_size[scene_actors.len()];
        for (i, a) in recs.iter().enumerate() {
            if !(0..sw as i32).contains(&a.x) || !(0..sh as i32).contains(&a.y) {
                let what = if i == 0 { "the player's start".to_owned() } else { format!("actor {i}") };
                r.error(&s.file, format!("{what} is off the scene ({}, {} for its hitbox; the scene is {sw}x{sh})", a.x, a.y));
            }
        }
        scene_actors.push(recs);
    }
    if t.frames.len() > 256 {
        r.error("", format!("{} distinct sprite frames; the engine has room for 256", t.frames.len()));
    }
    if !r.errors.is_empty() {
        return None;
    }

    // ---------------------------------------------------------------- image banks
    let icon_image = icon.map(|px| t.image(px));
    // The font for printed text (engine/text.s, print_draw), drawn by transparent blits.
    let print_font = t.image(print_font_sheet());
    // Security check 2 rewrites one of three bytes; keep one of them out of the image banks.
    let row = gc_pack::ROM_CHECK_TABLE[(gc_pack::checksum_for(p.program_id) & 0xF) as usize];
    let reserved = row.iter().filter(|&&o| o >= 0x4000).map(|&o| (0x20 + (o as usize >> 13)) as u8 / 2).max();
    let mut next_bank = 0x11u8;
    let mut new_bank = || -> Option<u8> {
        while Some(next_bank) == reserved {
            next_bank += 1;
        }
        let b = next_bank;
        next_bank = next_bank.checked_add(1)?;
        (b < 0x80).then_some(b)
    };
    let mut banks: Vec<(u8, pack::Space, Sheet)> = vec![];
    // A background in 256x256 blocks, an image bank each, row by row (engine.s, bg_blit); the
    // rest of a smaller block's bank takes sprite frames.
    let mut bg_blocks: HashMap<String, (usize, Vec<u8>)> = HashMap::new();
    for (id, px) in &backgrounds {
        let (cols, rows) = (px.w.div_ceil(256), px.h.div_ceil(256));
        let mut list = vec![];
        for by in 0..rows {
            for bx in 0..cols {
                let Some(b) = new_bank() else {
                    r.error("", "the images don't fit in a 2 MiB cart".into());
                    return None;
                };
                let (w, h) = ((px.w - bx * 256).min(256), (px.h - by * 256).min(256));
                let block = Pens {
                    w,
                    h,
                    px: (0..h).flat_map(|y| px.px[(by * 256 + y) * px.w + bx * 256..][..w].to_vec()).collect(),
                };
                let mut sheet = Sheet::default();
                sheet.put(0, 0, &block);
                banks.push((b, pack::Space::around(w, h), sheet));
                list.push(b);
            }
        }
        bg_blocks.insert(id.clone(), (cols, list));
    }

    let mut order: Vec<usize> = (0..t.images.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(t.images[i].w * t.images[i].h), i));
    let mut placed: Vec<Option<Placed>> = (0..t.images.len()).map(|_| None).collect();
    for i in order {
        let (w, h) = (t.images[i].w, t.images[i].h);
        let mut spot = banks.iter_mut().find_map(|(b, space, sheet)| space.take(w, h).map(|(x, y)| (*b, x, y, sheet)));
        if spot.is_none() {
            let Some(b) = new_bank() else {
                r.error("", "the images don't fit in a 2 MiB cart".into());
                return None;
            };
            banks.push((b, pack::Space::empty(), Sheet::default()));
            let (b, space, sheet) = banks.last_mut().unwrap();
            spot = space.take(w, h).map(|(x, y)| (*b, x, y, sheet));
        }
        let (bank, x, y, sheet) = spot.expect("a frame fits an empty bank");
        sheet.put(x, y, &t.images[i]);
        placed[i] = Some(Placed { bank, x, y });
    }
    // Samples: image banks of their own, consecutive, so their 8 KiB memory banks can be read
    // one after another through MMU4 (engine/sound.s).
    let mut sample_banks: Vec<(u8, Vec<u8>)> = vec![];
    let mut sample_at: HashMap<String, (u8, usize)> = HashMap::new();
    let mut skipped_banks = 0; // given up at the gap: used, as far as the budget goes
    for s in &p.sounds {
        let Some(src) = &s.sample else { continue };
        let data = match files.read(src).and_then(|d| sound::wav_to_samples(&d)) {
            Ok(d) => d,
            Err(e) => {
                r.error(&s.file, format!("{src}: {e}"));
                continue;
            }
        };
        let mut run: Vec<u8> = vec![];
        while run.len() < data.len().div_ceil(0x4000) {
            let Some(b) = new_bank() else {
                r.error(&s.file, "the samples don't fit in a 2 MiB cart".into());
                return None;
            };
            if run.last().is_some_and(|&l| b != l + 1) {
                skipped_banks += run.len(); // a gap (the security check's bank): start again after it
                run.clear();
            }
            run.push(b);
        }
        for (k, &b) in run.iter().enumerate() {
            let mut chunk = data[k * 0x4000..((k + 1) * 0x4000).min(data.len())].to_vec();
            chunk.resize(0x4000, 0x88);
            sample_banks.push((b, chunk));
        }
        sample_at.insert(s.id.clone(), (2 * run[0], data.len()));
    }

    // ---------------------------------------------------------------- scripts
    let mut g = Gen::new(&syms);
    g.anims = names.anims.clone();
    g.signals = names.signals.clone();
    g.player_sprite = p.player_sprite.clone();
    for s in &p.sprites {
        g.sprite_anims.insert(s.id.clone(), s.anims.iter().map(|a| a.name.clone()).collect());
        g.sprite_boxes.insert(s.id.clone(), (s.hitbox.2, s.hitbox.3));
    }
    for s in &p.scenes {
        for a in &s.actors {
            g.actor_sprites.insert(a.id.clone(), a.sprite.clone());
        }
    }
    let g_launch = launch_sprites.clone();
    g.launch_sprites = launch_sprites;
    g.saves = !save.is_empty();
    g.levels = p.levels.len();
    g.password = (!pass.is_empty()).then(|| (pass_bytes, password::chars_for(pass_bytes)));
    let mut bodies: Vec<(String, Body)> = vec![];
    let mut customs: HashMap<String, Body> = HashMap::new();
    let mut entries: Vec<(String, String)> = vec![]; // (file, label) of thread entry bodies
    let fail = |r: &mut Report, e: Diag| r.errors.push(e);
    for c in &p.customs {
        let cx = Ctx { scene: None, actor: None, custom: Some((&c.id, c.params.len())) };
        match g.compile(&cx, &format!("g_scr_{}", c.id), &[], Some(&c.body), End::Ret) {
            Ok(b) => {
                customs.insert(c.id.clone(), b);
            }
            Err(e) => fail(r, e),
        }
    }
    let mut scene_init: Vec<Option<String>> = vec![];
    for s in &p.scenes {
        let mut threads = 1;
        let mut pro: Vec<String> = vec![];
        for (i, (_, v)) in s.vars.iter().enumerate() {
            pro.push(format!("OP_PUSH, w:{}", hex_word(*v)));
            pro.push(format!("OP_STORE, {}", nglobal + i));
        }
        for (i, a) in s.actors.iter().enumerate() {
            let index = i + 1;
            let cx = Ctx { scene: Some(&s.id), actor: Some(&a.id), custom: None };
            if a.init.is_some() || a.vars.iter().any(|(_, v)| *v != 0) {
                let label = format!("g_ai_{}", a.id);
                let resets: Vec<String> = a
                    .vars
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, v))| *v != 0)
                    .flat_map(|(n, (_, v))| [format!("OP_PUSH, w:{}", hex_word(*v)), format!("OP_STOREL, {n}")])
                    .collect();
                let resets: Vec<&str> = resets.iter().map(String::as_str).collect();
                match g.compile(&cx, &label, &resets, a.init.as_ref(), End::Stop) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                pro.push(format!("OP_STARTA, {index}, w:{label}"));
                entries.push((s.file.clone(), label));
                threads += 1;
            }
            if let Some(u) = &a.update {
                let label = format!("g_au_{}", a.id);
                match g.compile(&cx, &label, &[], Some(u), End::EveryTick) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                pro.push(format!("OP_STARTA, {index}, w:{label}"));
                entries.push((s.file.clone(), label));
                threads += 1;
            }
            if let Some((d, ticks)) = a.palette {
                pro.push(format!("OP_APAL, {index}, ${d:02X}, {ticks}"));
            }
            if let Some(e) = &a.anim_end {
                let label = format!("g_ae_{}", a.id);
                match g.compile(&cx, &label, &[], Some(e), End::Stop) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                pro.push(format!("OP_AEND, {index}, w:{label}"));
                entries.push((s.file.clone(), label));
            }
            if let Some(i) = &a.interact {
                let label = format!("g_talk_{}", a.id);
                match g.compile(&cx, &label, &["OP_LOCK"], Some(i), End::Stop) {
                    Ok(b) => bodies.push((label.clone(), b)),
                    Err(e) => fail(r, e),
                }
                entries.push((s.file.clone(), label));
            }
            if a.movement != MoveKind::Static {
                pro.push(format!("OP_AMOVET, {index}, {}, w:{}, {}", a.movement as u8, hex_word(a.speed as i32), a.width));
            } else if a.speed != 0 {
                pro.push(format!("OP_ASPEED, {index}, w:{}", hex_word(a.speed as i32)));
            }
            let hit = match &a.hit {
                Some(h) => {
                    let label = format!("g_hit_{}", a.id);
                    match g.compile(&cx, &label, &[], Some(h), End::Stop) {
                        Ok(b) => bodies.push((label.clone(), b)),
                        Err(e) => fail(r, e),
                    }
                    entries.push((s.file.clone(), label.clone()));
                    Some(label)
                }
                None => None,
            };
            let stomped = match &a.stomped {
                Some(sc) => {
                    let label = format!("g_stomp_{}", a.id);
                    match g.compile(&cx, &label, &[], Some(sc), End::Stop) {
                        Ok(b) => bodies.push((label.clone(), b)),
                        Err(e) => fail(r, e),
                    }
                    entries.push((s.file.clone(), label.clone()));
                    Some(label)
                }
                None => None,
            };
            if hit.is_some() || a.group != 0 || stomped.is_some() {
                let mask = if hit.is_some() { a.hit_by } else { 0 };
                pro.push(format!("OP_AHIT, {index}, {}, {mask}, w:{}, w:{}", a.group, hit.as_deref().unwrap_or("0"), stomped.as_deref().unwrap_or("0")));
            }
        }
        let cx = Ctx { scene: Some(&s.id), actor: None, custom: None };
        if let Some(h) = &s.player_hit {
            let label = format!("g_ph_{}", s.id);
            match g.compile(&cx, &label, &[], Some(h), End::Stop) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            entries.push((s.file.clone(), label.clone()));
            pro.push(format!("OP_AHIT, 0, {}, {}, w:{label}, w:0", project::GROUP_PLAYER, s.player_hit_by));
        }
        if let Some(u) = &s.update {
            let label = format!("g_su_{}", s.id);
            match g.compile(&cx, &label, &[], Some(u), End::EveryTick) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            pro.push(format!("OP_START, w:{label}"));
            entries.push((s.file.clone(), label));
            threads += 1;
        }
        for t in &s.triggers {
            for (slot, tag) in [(&t.enter, "te"), (&t.leave, "tl")] {
                if let Some(sc) = slot {
                    let label = format!("g_{tag}_{}", t.id);
                    match g.compile(&cx, &label, &[], Some(sc), End::Stop) {
                        Ok(b) => bodies.push((label.clone(), b)),
                        Err(e) => fail(r, e),
                    }
                    entries.push((s.file.clone(), label));
                }
            }
        }
        let taps = s.touch_regions.iter().filter_map(|t| t.tap.as_ref().map(|sc| (format!("g_tap_{}", t.id), sc)));
        for (label, sc) in taps.chain(s.touch.as_ref().map(|sc| (format!("g_st_{}", s.id), sc))) {
            match g.compile(&cx, &label, &[], Some(sc), End::Stop) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            entries.push((s.file.clone(), label));
        }
        if threads > engine::ram::MAX_THREADS {
            r.error(&s.file, format!("{threads} scripts run at the start of the scene; the engine runs {}", engine::ram::MAX_THREADS));
        }
        if s.init.is_some() || !pro.is_empty() {
            let label = format!("g_si_{}", s.id);
            let pro: Vec<&str> = pro.iter().map(String::as_str).collect();
            match g.compile(&cx, &label, &pro, s.init.as_ref(), End::Stop) {
                Ok(b) => bodies.push((label.clone(), b)),
                Err(e) => fail(r, e),
            }
            entries.push((s.file.clone(), label.clone()));
            scene_init.push(Some(label));
        } else {
            scene_init.push(None);
        }
    }
    // Scripts compiled inside others (input.attach's) are thread entries of their own.
    for (label, file, b) in std::mem::take(&mut g.inner) {
        bodies.push((label.clone(), b));
        entries.push((file, label));
    }
    // Stack depth, following calls into custom scripts.
    fn total(id: &str, customs: &HashMap<String, Body>, seen: &mut Vec<String>) -> Result<i32, String> {
        if seen.iter().any(|s| s == id) {
            return Err(format!("script \"{id}\" calls itself (through {})", seen.join(" -> ")));
        }
        let Some(b) = customs.get(id) else { return Ok(0) };
        seen.push(id.to_owned());
        let mut m = b.max + 2; // its frame: the return address and the caller's bank
        for (d, callee) in &b.calls {
            m = m.max(d + 1 + total(callee, customs, seen)?);
        }
        seen.pop();
        Ok(m)
    }
    let depth_limit = engine::ram::STACK_DEPTH as i32;
    for (file, label) in &entries {
        let Some((_, b)) = bodies.iter().find(|(l, _)| l == label) else { continue }; // it failed
        let mut m = b.max;
        for (d, callee) in &b.calls {
            match total(callee, &customs, &mut vec![]) {
                Ok(t) => m = m.max(d + t),
                Err(e) => r.error(file, e),
            }
        }
        if m > depth_limit {
            r.error(file, format!("{label} needs {m} stack entries; a script thread has {depth_limit}"));
        }
    }
    r.warnings.append(&mut g.warnings);
    if !r.errors.is_empty() {
        return None;
    }

    // ---------------------------------------------------------------- assembly
    let mut s = String::new();
    let mut line = |l: &str| {
        s.push_str(l);
        s.push('\n');
    };
    line(&format!("; {} (generated by gc-studio from the project files: don't edit)", p.title));
    line(&format!("        .title {}", script::db_string(p.title.as_bytes()).trim_start().trim_start_matches(".db ")));
    line(&format!("        .program_id ${:04X}", p.program_id));
    if let Some(c) = p.chip {
        line(&format!("        .chip {c}"));
    }
    line("        .include \"ram.s\"");
    line("        .bank $20");
    line("        .org $4020");
    line("        .include \"engine.s\"");
    line("engine_end:");
    line("");
    line(&format!("PLAYER_SPEED = ${:04X}", p.player_speed));
    // Platformer physics (engine.s, move_platform) and the animations it plays (0: idle).
    let pf = &p.platform;
    line(&format!("GRAVITY = ${:04X}", pf.gravity));
    line(&format!("JUMP_VY = ${:04X}", pf.jump_speed().wrapping_neg()));
    line(&format!("MAX_FALL = ${:04X}", pf.max_fall));
    for name in PLATFORM_ANIMS {
        line(&format!("ANIM_{} = {}", name.to_uppercase(), names.anims.get(name).copied().unwrap_or(0)));
    }
    // Running (motion.s, move_platform): its button in pad2 (0: none), speed and animation.
    line(&format!("RUN_MASK = {}", pf.run_button));
    line(&format!("RUN_SPEED = ${:04X}", pf.run_speed));
    match names.anims.get("run") {
        Some(n) => line(&format!("ANIM_RUN = {n}")),
        None => line("ANIM_RUN = ANIM_WALK"),
    }
    // A shmup player's shot (engine.s, fire); SHOT_SPRITE $FF: none.
    match &p.shot {
        Some(sh) => {
            line(&format!("SHOT_SPRITE = {}", g_launch.get(&sh.sprite).copied().unwrap_or(0)));
            line(&format!("SHOT_DIR = {}", sh.dir));
            line(&format!("SHOT_SPEED = ${:04X}", sh.speed));
            line(&format!("SHOT_GROUP = {}", sh.group));
            line(&format!("SHOT_COOLDOWN = {}", sh.cooldown));
        }
        None => {
            line("SHOT_SPRITE = $FF");
            line("SHOT_DIR = DIR_UP");
            line("SHOT_SPEED = $0100");
            line("SHOT_GROUP = GROUP_1");
            line("SHOT_COOLDOWN = 1");
        }
    }
    line(&format!("start_scene = g_sc_{}", p.start_scene));
    // Initial values: the variables (words), then the flags (bits), up to the last non-zero byte.
    let mut init = vec![0u8; 2 * engine::ram::MAX_VARS + engine::ram::MAX_FLAGS / 8];
    for v in &p.vars {
        match syms[&v.id] {
            Sym::Global(i) => init[2 * i as usize..][..2].copy_from_slice(&(v.initial as i16).to_be_bytes()),
            Sym::Flag(i) if v.initial != 0 => init[2 * engine::ram::MAX_VARS + i as usize / 8] |= 1 << (i % 8),
            _ => {}
        }
    }
    let init_len = init.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    line("var_init:");
    for chunk in init[..init_len].chunks(16) {
        line(&format!("        .db {}", chunk.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")));
    }
    line(&format!("VAR_INIT_LEN = {init_len}"));
    line("");
    // Collision grids, shared when equal.
    // Collision grids, shared when their bytes are equal (each scene reads its own width).
    let mut grids: Vec<&Vec<u8>> = vec![];
    for g in &scene_grid {
        if !grids.contains(&g) {
            grids.push(g);
        }
    }
    // Scene data, collision grids and scripts go in data banks (below); the engine's banks
    // keep a far pointer to each (engine/ram.s, farptr).
    struct Chunk {
        lines: Vec<String>,
        size: usize,
        what: String,
    }
    let mut chunks: Vec<Chunk> = vec![];
    for (si, sc) in p.scenes.iter().enumerate() {
        let mut l: Vec<String> = vec![];
        let mut n = 0usize;
        let db = |l: &mut Vec<String>, n: &mut usize, bytes: usize, text: String| {
            *n += bytes;
            l.push(format!("        {text}"));
        };
        let (sw, sh) = scene_size[si];
        let (cols, blocks) = &bg_blocks[&sc.background];
        db(&mut l, &mut n, 4, format!(".dw {sw}, {sh}"));
        db(&mut l, &mut n, 1 + blocks.len(), format!(".db {cols}, {}", blocks.iter().map(|b| format!("${b:02X}")).collect::<Vec<_>>().join(", ")));
        db(&mut l, &mut n, 3, format!("farptr g_grid_{}", grids.iter().position(|g| *g == &scene_grid[si]).unwrap()));
        db(&mut l, &mut n, 2, format!(".dw {}", scene_init[si].as_deref().unwrap_or("0")));
        db(&mut l, &mut n, 1, format!(".db {}", sc.triggers.len()));
        for tr in &sc.triggers {
            let (x, y, w, h) = tr.rect;
            let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + w).min(sw as i32), (y + h).min(sh as i32));
            if x1 <= x0 || y1 <= y0 {
                r.error(&sc.file, format!("trigger \"{}\" is off the screen", tr.id));
                continue;
            }
            let enter = tr.enter.as_ref().map_or("0".into(), |_| format!("g_te_{}", tr.id));
            let leave = tr.leave.as_ref().map_or("0".into(), |_| format!("g_tl_{}", tr.id));
            db(&mut l, &mut n, 8, format!(".dw {x0}, {y0}, {}, {}", x1 - x0, y1 - y0));
            db(&mut l, &mut n, 4, format!(".dw {enter}, {leave}"));
        }
        let recs = &scene_actors[si];
        db(&mut l, &mut n, 1, format!(".db {}", recs.len()));
        for a in recs {
            db(&mut l, &mut n, 2, format!(".db {}, {}", a.flags, a.sprite));
            db(&mut l, &mut n, 4, format!(".dw {}, {}", a.x, a.y));
            db(&mut l, &mut n, 1, format!(".db {}", a.dir as u8));
            db(&mut l, &mut n, 2, format!(".dw {}", a.talk.as_deref().unwrap_or("0")));
        }
        // Touch: the scene's script for a tap outside the regions, then the regions.
        db(&mut l, &mut n, 2, format!(".dw {}", sc.touch.as_ref().map_or("0".into(), |_| format!("g_st_{}", sc.id))));
        db(&mut l, &mut n, 1, format!(".db {}", sc.touch_regions.len()));
        for t in &sc.touch_regions {
            let tap = t.tap.as_ref().map_or("0".into(), |_| format!("g_tap_{}", t.id));
            db(&mut l, &mut n, 4, format!(".db {}, {}, {}, {}", t.col, t.row, t.cols, t.rows));
            db(&mut l, &mut n, 2, format!(".dw {tap}"));
        }
        if n > SCENE_MAX {
            r.error(&sc.file, format!("the scene's data takes {n} bytes; the engine copies at most {SCENE_MAX}"));
        }
        line(&format!("g_sc_{}: farptr g_scd_{}", sc.id, sc.id));
        let mut lines = vec![format!("g_scd_{}:", sc.id), format!("        .dw {n}")];
        lines.extend(l);
        chunks.push(Chunk { lines, size: n + 2, what: format!("scene \"{}\"", sc.id) });
    }
    for (i, grid) in grids.iter().enumerate() {
        let mut lines = vec![format!("g_grid_{i}:")];
        for row in grid.chunks(project::GRID_W) {
            lines.push(format!("        .db {}", row.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")));
        }
        chunks.push(Chunk { lines, size: grid.len(), what: "a collision grid".into() });
    }
    // Scripts: each body with its strings, behind a far pointer with the body's own label.
    let customs_sorted: BTreeMap<&String, &Body> = customs.iter().collect();
    let all_bodies: Vec<(String, &Body)> = bodies
        .iter()
        .map(|(l, b)| (l.clone(), b))
        .chain(customs_sorted.into_iter().map(|(id, b)| (format!("g_scr_{id}"), b)))
        .collect();
    for (label, b) in &all_bodies {
        line(&format!("{label}: farptr {label}__b"));
        let mut lines = vec![format!("{label}__b:")];
        // The body starts with its label, which the far pointer now has.
        lines.extend(b.lines.iter().skip(1).map(|l| fix_prologue(l)));
        lines.extend(b.data.iter().cloned());
        chunks.push(Chunk { lines, size: b.size, what: format!("script {label}") });
    }
    line("");
    line(&format!(
        "sprites: .dw {}",
        (0..t.sprites.len()).map(|i| format!("g_spr_{i}")).collect::<Vec<_>>().join(", ")
    ));
    for (i, (w, h, ox, oy, slots)) in t.sprites.iter().enumerate() {
        line(&format!("g_spr_{i}: .db {w}, {h}, {ox}, {oy}, {}", slots.len()));
        for recs in slots {
            line(&format!("        .dw {}", recs.iter().map(|a| format!("g_anim_{a}")).collect::<Vec<_>>().join(", ")));
        }
    }
    for (i, (flags, then, steps)) in t.anims.iter().enumerate() {
        let st: Vec<String> = steps.iter().map(|(f, d, _)| format!("{f}, {d}")).collect();
        line(&format!("g_anim_{i}: .db {flags}, {}, ${then:02X}, {}", steps.len(), st.join(", ")));
        if flags & AF_EVENTS != 0 {
            line(&format!("        .db {}", steps.iter().map(|s| s.2.to_string()).collect::<Vec<_>>().join(", ")));
        }
    }
    line(&format!(
        "frame_events: {}",
        if t.fevents.is_empty() {
            String::new()
        } else {
            format!(".dw {}", (0..t.fevents.len()).map(|i| format!("g_fe_{i}")).collect::<Vec<_>>().join(", "))
        }
    ));
    for (i, l) in t.fevents.iter().enumerate() {
        line(&format!("g_fe_{i}:"));
        for x in l {
            line(x);
        }
    }
    // Songs and effects: their data in a data bank, behind a far pointer (engine/sound.s).
    for s in &p.sounds {
        let label = s.label();
        line(&format!("{label}: farptr {label}__d"));
        let lines = s.asm(sample_at.get(&s.id).copied());
        let size = lines.iter().map(|l| data_bytes(l)).sum();
        chunks.push(Chunk { lines, size, what: format!("{} \"{}\"", if s.effect.is_some() { "sound effect" } else { "music" }, s.id) });
    }
    let pf = placed[print_font].as_ref().unwrap();
    line(&format!("PT_FONT_BANK = ${:02X}", pf.bank));
    line(&format!("PT_FONT_X = {}", pf.x));
    line(&format!("PT_FONT_Y = {}", pf.y));
    line("frames:");
    for &(img, dx, dy) in &t.frames {
        let pl = placed[img].as_ref().unwrap();
        let px = &t.images[img];
        line(&format!("        .db ${:02X}, {}, {}, {}, {}, {dx}, {dy}, 0", pl.bank, pl.x, pl.y, px.w, px.h));
    }
    // The level list (op_level): the count, then per entry the scene, the player's hitbox x
    // and y, and a facing ($FF: keep); entry 0 is where level.next goes after the last.
    let start = project::Arrival { scene: p.start_scene.clone(), at: Some(p.start), dir: Some(p.start_dir) };
    let (hx, hy, ..) = sprite(&p.player_sprite).map_or((0, 0, 1, 1), |s| s.hitbox);
    line("g_levels:");
    line(&format!("        .db {}", p.levels.len()));
    for a in std::iter::once(p.after_levels.as_ref().unwrap_or(&start)).chain(&p.levels) {
        let (x, y) = a.at.unwrap_or((0, 0));
        let d = a.dir.map_or("$FF".to_owned(), |d| (d as u8).to_string());
        line(&format!("        .dw g_sc_{}, {}, {}", a.scene, (x + hx) as u16, (y + hy) as u16));
        line(&format!("        .db {d}"));
    }
    line("");
    line("g_end:");
    // Pack the chunks into 8 KiB memory banks, first fit, taking image banks (two memory banks
    // each) from the same pool as the pictures.
    let mut data_banks: Vec<(u8, usize, Vec<String>)> = vec![];
    let mut data_image_banks = 0;
    // The text bank (engine/text.s, with menu.s), the motion bank (engine/motion.s) and the
    // save bank (engine/save.s, with the save and password tables): the engine's code that
    // runs at $6000 through MMU3. The first two are the halves of an image bank; the save
    // bank is half of another, whose other half is the first data bank's.
    let (Some(b), Some(b2)) = (new_bank(), new_bank()) else {
        r.error("", "the engine's banks don't fit in a 2 MiB cart".into());
        return None;
    };
    data_image_banks += 2;
    let mut spare: Option<u8> = Some(2 * b2 + 1);
    let text_bank = 2 * b;
    let motion_bank = 2 * b + 1;
    let save_bank = 2 * b2;
    for c in chunks {
        if c.size > DATA_BANK_SIZE {
            r.error("", format!("{} takes {} bytes; a data bank holds {DATA_BANK_SIZE}", c.what, c.size));
            continue;
        }
        let i = match data_banks.iter().position(|(_, used, _)| used + c.size <= DATA_BANK_SIZE) {
            Some(i) => i,
            None => {
                let mb = match spare.take() {
                    Some(m) => m,
                    None => {
                        let Some(b) = new_bank() else {
                            r.error("", "the scripts and scenes don't fit in a 2 MiB cart".into());
                            return None;
                        };
                        data_image_banks += 1;
                        spare = Some(2 * b + 1);
                        2 * b
                    }
                };
                data_banks.push((mb, 0, vec![]));
                data_banks.len() - 1
            }
        };
        data_banks[i].1 += c.size;
        data_banks[i].2.extend(c.lines);
    }
    for (b, ..) in &banks {
        line(&format!("        .bank ${:02X}", 2 * *b as usize));
        line("        .org $6000");
        line(&format!("g_img_{b:02X}: .incbin \"img_{b:02X}.bin\""));
    }
    for (b, _) in &sample_banks {
        line(&format!("        .bank ${:02X}", 2 * *b as usize));
        line("        .org $6000");
        line(&format!("g_smp_{b:02X}: .incbin \"smp_{b:02X}.bin\""));
    }
    line(&format!("        .bank ${motion_bank:02X}"));
    line("        .org $6000");
    line("        .include \"motion.s\"");
    line(&format!("        .bank ${text_bank:02X}"));
    line("        .org $6000");
    line("        .include \"text.s\"");
    line(&format!("        .bank ${save_bank:02X}"));
    line("        .org $6000");
    line("        .include \"save.s\"");
    // The save table, read by save.s in the save bank, so it is there too.
    line("g_save:");
    line(&format!("        .dw ${:04X}", p.program_id));
    line(&format!("        .db {}, {}", p.save_version, save.len()));
    for (w, i, min) in &save {
        line(&format!("        .db ${w:02X}"));
        line(&format!("        .dw {i}, ${:04X}", *min as u16));
    }
    // The password table: the same format (engine/save.s, PWSHOW and PWENTER).
    line("g_pass:");
    line(&format!("        .dw ${:04X}", p.program_id));
    line(&format!("        .db {}, {}", p.save_version, pass.len()));
    for (w, i, min) in &pass {
        line(&format!("        .db ${w:02X}"));
        line(&format!("        .dw {i}, ${:04X}", *min as u16));
    }
    for (mb, _, lines) in &data_banks {
        line(&format!("        .bank ${mb:02X}"));
        line("        .org $8000");
        for l in lines {
            line(l);
        }
    }
    if !r.errors.is_empty() {
        return None;
    }

    let mut bins: HashMap<String, Vec<u8>> =
        engine::assets().into_iter().map(|(n, b)| (n.to_owned(), b)).collect();
    for (b, _, sheet) in &banks {
        bins.insert(format!("img_{b:02X}.bin"), sheet.to_bank());
    }
    for (b, data) in &sample_banks {
        bins.insert(format!("smp_{b:02X}.bin"), data.clone());
    }
    let load = |name: &str| match engine::SOURCES.iter().find(|(n, _)| *n == name) {
        Some((_, text)) => Ok(text.as_bytes().to_vec()),
        None => bins.get(name).cloned().ok_or_else(|| "not found".to_owned()),
    };
    let out = match gc_asm::assemble("game.s", &s, &load) {
        Ok(o) => o,
        Err(errors) => {
            for e in errors {
                r.error("game.s", format!("{e} (a compiler bug: please report it)"));
            }
            return None;
        }
    };
    let end = &lookup(&out, "g_end").expect("g_end is defined");
    let used = (end.bank.unwrap_or(0x22) as usize - 0x20) * 0x2000 + (end.value as usize & 0x1FFF) - 0x20;
    let engine_used = lookup(&out, "engine_end").map_or(0, |e| (e.bank.unwrap_or(0x20) as usize - 0x20) * 0x2000 + (e.value as usize & 0x1FFF) - 0x20);
    if end.bank.is_none_or(|b| b > 0x21) || (end.bank == Some(0x21) && end.value > 0x8000) {
        r.error("", format!("the engine and the game's tables (sprites, animations, frames, variables) take more than {CODE_LIMIT} bytes"));
        return None;
    }
    let icon = icon_image.and_then(|i| placed[i].as_ref()).map_or(gc_pack::Icon::None, |pl| gc_pack::Icon::Image {
        image_bank: pl.bank,
        x: pl.x as u8,
        y: pl.y as u8,
    });
    let rom = match cart::cart_with_icon(&out, icon) {
        Ok(rom) => rom,
        Err(e) => {
            r.error("", format!("can't pack the cart: {e}. Try another program id"));
            return None;
        }
    };
    let sym = cart::symbol_file(&out);
    let consts = out.symbols.iter().filter(|(_, s)| !s.label).map(|(n, s)| (n.clone(), s.value)).collect();
    let map = symbol_map(p, &syms, &out, nglobal);
    let cart_banks = banks.len() + sample_banks.len() + skipped_banks + data_image_banks;
    let n = |count: usize, one: &str, many: &str| format!("{count} {}", if count == 1 { one } else { many });
    let summary = format!(
        "{}: {}, {} in {}, scripts and scenes in {}; engine and tables {used} of {CODE_LIMIT} bytes; {cart_banks} of {} cart banks; {} KiB cart",
        p.title,
        n(p.scenes.len(), "scene", "scenes"),
        n(t.frames.len(), "sprite frame", "sprite frames"),
        n(banks.len(), "image bank", "image banks"),
        n(data_banks.len(), "data bank", "data banks"),
        (0x11u8..0x80).filter(|&b| Some(b) != reserved).count(),
        rom.len() / 1024
    );
    let usage = Usage {
        code: used,
        code_limit: CODE_LIMIT,
        engine: engine_used,
        image_banks: cart_banks,
        image_bank_limit: (0x11u8..0x80).filter(|&b| Some(b) != reserved).count(),
        variables: nglobal + scene_var_max,
        variable_limit: engine::ram::MAX_VARS,
        flags: nflag,
        flag_limit: engine::ram::MAX_FLAGS,
        save_bits,
        save_bit_limit: SAVE_BITS,
    };
    Some(Build { rom, sym, map, source: s, consts, warnings: vec![], summary, usage })
}

/// Turn prologue items "OP_X, w:label" into separate .db and .dw lines.
/// The font as a sheet for the engine's printed text (engine/text.s, print_draw): characters 32-95 in
/// two rows of 32, each in a cell 6 wide and 8 tall, the glyph in pen 3 (the ink, which the
/// blit's pen map makes black or white) on pen 0 (transparent).
pub fn print_font_sheet() -> Pens {
    let (cols, cw, ch) = (32, 6, 8);
    let mut p = Pens { w: cols * cw, h: 2 * ch, px: vec![0; cols * cw * 2 * ch] };
    for i in 0..64 {
        let rows = font::glyph((32 + i as u8) as char);
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                if b == b'#' {
                    p.px[((i / cols) * ch + y) * p.w + (i % cols) * cw + x] = 3;
                }
            }
        }
    }
    p
}

/// The bytes an assembly line of numbers and labels takes: `.db` items a byte each, `.dw`
/// items two; a label line none. (Sound data, which has no strings.)
fn data_bytes(l: &str) -> usize {
    let l = l.trim();
    let items = |rest: &str| rest.split(',').filter(|x| !x.trim().is_empty()).count();
    if let Some(rest) = l.strip_prefix(".db ") {
        debug_assert!(!rest.contains('"'), "a string in {l}");
        items(rest)
    } else if let Some(rest) = l.strip_prefix(".dw ") {
        2 * items(rest)
    } else {
        0
    }
}

fn fix_prologue(l: &str) -> String {
    let Some(rest) = l.trim_start().strip_prefix(".db ") else { return l.to_owned() };
    if !rest.contains("w:") {
        return l.to_owned();
    }
    let mut out = vec![];
    for part in rest.split(", ") {
        match part.strip_prefix("w:") {
            Some(w) => out.push(format!("        .dw {w}")),
            None => out.push(format!("        .db {part}")),
        }
    }
    out.join("\n")
}

fn lookup<'o>(out: &'o gc_asm::Output, label: &str) -> Option<&'o gc_asm::Symbol> {
    out.symbols.iter().find(|(n, _)| n == label).map(|(_, s)| s)
}

fn addr(out: &gc_asm::Output, label: &str) -> String {
    lookup(out, label).map_or("null".into(), |s| match s.bank {
        Some(b) => format!("\"{b:02X}:{:04X}\"", s.value),
        None => format!("\"--:{:04X}\"", s.value),
    })
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Where everything is, as JSON: variables (RAM addresses: the game's, each scene's while it
/// plays, each actor's in its record), scenes and events (ROM), and `playing`, where the
/// engine keeps the scene playing (a scene's address there, without its bank), and for a
/// trace `vm.next`, where the VM fetches each opcode (the script's PC in rr12, its thread's
/// record in rr14), and `vm.threads`, the records.
fn symbol_map(p: &Project, syms: &HashMap<String, Sym>, out: &gc_asm::Output, _nglobal: usize) -> String {
    let mut vars = vec![];
    for v in &p.vars {
        let e = match syms[&v.id] {
            Sym::Global(i) => format!("\"kind\": \"number\", \"address\": \"{:04X}\"", engine::ram::VARS + 2 * i as u16),
            Sym::Flag(i) => format!("\"kind\": \"flag\", \"address\": \"{:04X}\", \"bit\": {}", engine::ram::FLAGS + i / 8, i % 8),
            _ => continue,
        };
        vars.push(format!("    {}: {{\"name\": {}, {e}}}", json_str(&v.id), json_str(&v.name)));
    }
    for s in &p.scenes {
        for (id, _) in &s.vars {
            if let Sym::SceneVar { slot, .. } = syms[id] {
                vars.push(format!(
                    "    {}: {{\"kind\": \"scene\", \"scene\": {}, \"address\": \"{:04X}\"}}",
                    json_str(id),
                    json_str(&s.id),
                    engine::ram::VARS + 2 * slot as u16
                ));
            }
        }
        for (k, a) in s.actors.iter().enumerate() {
            for (n, (id, _)) in a.vars.iter().enumerate() {
                let at = engine::ram::ACTORS + engine::ram::ACTOR_SIZE * (k as u16 + 1) + engine::ram::A_VARS + 2 * n as u16;
                vars.push(format!(
                    "    {}: {{\"kind\": \"actor\", \"scene\": {}, \"actor\": {}, \"address\": \"{at:04X}\"}}",
                    json_str(id),
                    json_str(&s.id),
                    json_str(&a.id)
                ));
            }
        }
    }
    let scenes: Vec<String> =
        p.scenes.iter().map(|s| format!("    {}: {}", json_str(&s.id), addr(out, &format!("g_sc_{}", s.id)))).collect();
    let mut events: Vec<(&String, String)> = out
        .symbols
        .iter()
        .filter_map(|(name, _)| name.strip_prefix("g_ev_").map(|id| (name, id.to_owned())))
        .collect();
    events.sort_by(|a, b| a.1.cmp(&b.1));
    let events: Vec<String> = events.iter().map(|(name, id)| format!("    {}: {}", json_str(id), addr(out, name))).collect();
    format!(
        "{{\n  \"playing\": {},\n  \"vm\": {{\"next\": {}, \"threads\": {}}},\n  \"variables\": {{\n{}\n  }},\n  \"scenes\": {{\n{}\n  }},\n  \"events\": {{\n{}\n  }}\n}}\n",
        lookup(out, "cur_scene").map_or("null".into(), |s| format!("\"{:04X}\"", s.value)),
        addr(out, "vm_next"),
        addr(out, "threads"),
        vars.join(",\n"),
        scenes.join(",\n"),
        events.join(",\n")
    )
}
