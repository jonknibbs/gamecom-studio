//! GC COMplete Studio compiler: a project folder (schemas/) to a cart image.
//!
//! The project becomes one assembly file for the shared engine (engine/*.s) plus image
//! banks, which gc-asm assembles and gc-pack packs. Formats: docs/engine.md; what the
//! compiler supports: docs/studio.md.

pub mod aseprite;
pub mod bios;
pub mod cart;
mod compile;
pub mod engine;
pub mod font;
pub mod image;
pub mod json;
pub mod pack;
pub mod password;
pub mod project;
pub mod props;
mod puzzles;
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
    /// Each scene with still props: its id and its background with them drawn in, as the
    /// cart has it (`gcs studio build` writes them to `build/baked/<scene>.png`).
    pub baked: Vec<(String, Pens)>,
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
    let mut shelf = vec![];
    let built = project::load(files, &mut r).and_then(|p| {
        shelf = p.shelf.clone();
        puzzles::check(&p, &mut r);
        compile::compile(files, &p, &mut r)
    });
    project::name_shelved(&shelf, &mut r.errors);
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
    /// hitbox w, h, its offset x, y; its animations (see `SpriteRec`)
    sprites: Vec<SpriteRec>,
    sprite_ids: HashMap<(String, String), usize>,
}

/// An animation record (engine.s): flags (AF_*), the next animation ($FF: none), and steps:
/// frame, ticks, frame events (0: none, n: list n - 1).
type AnimRec = (u8, u8, Vec<(usize, u8, usize)>);
/// A sprite's hitbox (w, h, x, y) and its animations: each one's number (0 standing, 1
/// walking, then `Names::anims`) and records facing down, up, right and left. The standing
/// one comes first; the others only where they differ from it, as the engine plays the
/// first for a number the sprite doesn't list.
type SpriteRec = (i32, i32, i32, i32, Vec<(u8, [usize; 4])>);

/// Animation record flags (engine.s), checked against the engine by tests/layout.rs.
pub const AF_MIRROR: u8 = 1;
pub const AF_ONCE: u8 = 2;
pub const AF_HOLD: u8 = 4;
pub const AF_EVENTS: u8 = 8;
/// Steps an animation record can hold (its step count is a byte).
const MAX_STEPS: usize = 255;
/// Named animations scripts can play: numbered from 2 in a byte, and `$FF` is a once
/// animation's "none" (engine.s, anim_end).
const MAX_NAMED_ANIMS: usize = 253;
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
    let idle_recs = anim_records(t, sheets, s, idle_anim, names)?;
    let mut slots = vec![(0, idle_recs)];
    let mut add = |n: u8, recs: [usize; 4]| {
        if recs != idle_recs {
            slots.push((n, recs));
        }
    };
    add(1, anim_records(t, sheets, s, walk_anim, names)?);
    for (name, &n) in &names.anims {
        // A platformer's player without a fall animation falls with its jump one, one
        // without a run animation runs with its walk one, and one without a roll animation
        // rolls with its jump one.
        let anim = find(name)
            .or_else(|| match name.as_str() {
                "fall" | "roll" => find("jump"),
                "run" => find("walk"),
                _ => None,
            })
            .unwrap_or(idle_anim);
        add(n, anim_records(t, sheets, s, anim, names)?);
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
            let why = if anim.mode == Loop::PingPong { " (ping-pong plays its middle frames twice, so 128 frames at most)" } else { "" };
            return Err(format!("animation \"{}\" has more than {MAX_STEPS} steps{why}", anim.name));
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
        v.extend(s.init.iter().chain(&s.update).chain(&s.touch).chain(&s.release).chain(&s.player_hit));
        for a in &s.actors {
            v.extend(a.init.iter().chain(&a.interact).chain(&a.update).chain(&a.anim_end).chain(&a.hit).chain(&a.stomped));
        }
        for t in &s.triggers {
            v.extend(t.enter.iter().chain(&t.leave));
        }
        v.extend(s.touch_regions.iter().flat_map(|t| t.tap.iter().chain(&t.release)));
    }
    v.extend(p.customs.iter().map(|c| &c.body));
    v.extend(p.objects.iter().flat_map(|o| o.uses.iter().filter_map(|u| u.script.as_ref())));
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
        // And rolls through a fixed jump with this.
        if p.platform.jump_fixed {
            anims.insert("roll".to_owned());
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
