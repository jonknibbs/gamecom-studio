//! Loading a project folder (schemas/) into a model, with the checks the compiler relies on.
//! Scripts stay as JSON and are compiled by `script.rs`.

use std::collections::BTreeMap;

use crate::image::{Dither, Import};
use crate::json::Value;
use crate::{Diag, Files};

pub const SCREEN_W: i32 = 200;
pub const SCREEN_H: i32 = 160;
pub const GRID_W: usize = 25;
pub const GRID_H: usize = 20;
/// The most collision cells across or down (2040 pixels: the engine keeps a cell's column and
/// row in a byte).
pub const MAX_CELLS: usize = 255;
/// The most bytes of collision (one data bank).
pub const MAX_GRID: usize = 0x2000;

/// A JSON value and where it is, for error messages.
#[derive(Clone)]
pub struct N<'a> {
    pub v: &'a Value,
    pub path: String,
}

impl<'a> N<'a> {
    pub fn root(v: &'a Value) -> Self {
        N { v, path: String::new() }
    }

    pub fn err(&self, msg: impl std::fmt::Display) -> String {
        if self.path.is_empty() { msg.to_string() } else { format!("{}: {msg}", self.path) }
    }

    fn child(&self, key: &str) -> String {
        if self.path.is_empty() { key.to_owned() } else { format!("{}.{key}", self.path) }
    }

    pub fn get(&self, key: &str) -> Option<N<'a>> {
        self.v.get(key).map(|v| N { v, path: self.child(key) })
    }

    pub fn req(&self, key: &str) -> Result<N<'a>, String> {
        self.get(key).ok_or_else(|| self.err(format!("\"{key}\" is missing")))
    }

    pub fn str(&self) -> Result<&'a str, String> {
        match self.v {
            Value::Str(s) => Ok(s),
            v => Err(self.err(format!("expected a string, found {}", v.kind()))),
        }
    }

    pub fn int(&self) -> Result<i64, String> {
        match self.v {
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => Ok(*n as i64),
            v => Err(self.err(format!("expected a whole number, found {}", v.kind()))),
        }
    }

    pub fn int_in(&self, lo: i64, hi: i64) -> Result<i64, String> {
        let n = self.int()?;
        if (lo..=hi).contains(&n) { Ok(n) } else { Err(self.err(format!("{n} is outside {lo}..{hi}"))) }
    }

    pub fn num(&self) -> Result<f64, String> {
        match self.v {
            Value::Num(n) => Ok(*n),
            v => Err(self.err(format!("expected a number, found {}", v.kind()))),
        }
    }

    pub fn bool(&self) -> Result<bool, String> {
        match self.v {
            Value::Bool(b) => Ok(*b),
            v => Err(self.err(format!("expected true or false, found {}", v.kind()))),
        }
    }

    pub fn arr(&self) -> Result<Vec<N<'a>>, String> {
        match self.v {
            Value::Arr(items) => {
                Ok(items.iter().enumerate().map(|(i, v)| N { v, path: format!("{}[{i}]", self.path) }).collect())
            }
            v => Err(self.err(format!("expected an array, found {}", v.kind()))),
        }
    }

    pub fn obj(&self) -> Result<Vec<(&'a str, N<'a>)>, String> {
        match self.v {
            Value::Obj(fields) => Ok(fields.iter().map(|(k, v)| (k.as_str(), N { v, path: self.child(k) })).collect()),
            v => Err(self.err(format!("expected an object, found {}", v.kind()))),
        }
    }

    pub fn opt_str(&self, key: &str) -> Result<Option<&'a str>, String> {
        self.get(key).map(|n| n.str()).transpose()
    }
    pub fn opt_bool(&self, key: &str, default: bool) -> Result<bool, String> {
        self.get(key).map_or(Ok(default), |n| n.bool())
    }
    pub fn opt_int_in(&self, key: &str, lo: i64, hi: i64) -> Result<Option<i64>, String> {
        self.get(key).map(|n| n.int_in(lo, hi)).transpose()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Down = 0,
    Up = 1,
    Right = 2,
    Left = 3,
}

pub fn dir(n: &N) -> Result<Dir, String> {
    match n.str()? {
        "down" => Ok(Dir::Down),
        "up" => Ok(Dir::Up),
        "right" => Ok(Dir::Right),
        "left" => Ok(Dir::Left),
        s => Err(n.err(format!("\"{s}\" is not a direction"))),
    }
}

/// A script: a list of events, kept as JSON until compiled.
#[derive(Clone)]
pub struct Script {
    pub file: String,
    pub path: String,
    pub events: Value,
}

impl Script {
    pub fn node(&self) -> N<'_> {
        N { v: &self.events, path: self.path.clone() }
    }
}

pub struct Var {
    pub id: String,
    pub name: String,
    pub flag: bool,
    pub initial: i32,
    /// Kept in the BIOS save record.
    pub saved: bool,
    /// The values it can take, when declared: a saved number takes only the bits they need.
    pub range: Option<(i32, i32)>,
}

/// Where a level (or the scene after the last) starts: a scene, and where the player arrives
/// in it (its sprite's origin; left out in a scene without a player) facing which way.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrival {
    pub scene: String,
    pub at: Option<(i32, i32)>,
    pub dir: Option<Dir>,
}

pub fn arrival(n: &N) -> Result<Arrival, String> {
    let at = match (n.opt_int_in("x", -32768, 32767)?, n.opt_int_in("y", -32768, 32767)?) {
        (Some(x), Some(y)) => Some((x as i32, y as i32)),
        (None, None) => None,
        _ => return Err(n.err("give both x and y, or neither")),
    };
    Ok(Arrival { scene: n.req("scene")?.str()?.to_owned(), at, dir: n.get("direction").map(|d| dir(&d)).transpose()? })
}

/// Something that stays where it was left, across scenes and in the save (project.json
/// `objects`; docs/engine.md, Objects).
pub const NOWHERE: &str = "nowhere";

pub struct Object {
    pub id: String,
    pub name: String,
    pub sprite: String,
    /// Where it starts: a scene, and its sprite's origin there; or `NOWHERE`, out of the
    /// world until something gives it (`object.carry`, a Use entry's swap, `object.move`).
    pub scene: String,
    pub x: i32,
    pub y: i32,
    pub solid: bool,
    /// Its place is kept in the save (when something moves it).
    pub saved: bool,
    /// The player picks it up (the talk button, near it).
    pub carry: bool,
    /// What using it does (`object.use`), the first that fits.
    pub uses: Vec<Use>,
}

/// One entry of an object's Use table: what it is used on, the script, and what becomes of it.
pub struct Use {
    pub on: UseOn,
    pub script: Option<Script>,
    pub then: UseThen,
}

pub enum UseOn {
    /// An actor (by id, in its scene) the player faces, as talking needs.
    Actor(String),
    /// A trigger (by id, in its scene) the player stands in.
    Trigger(String),
    Anywhere,
}

pub enum UseThen {
    Keep,
    /// It goes out of the world.
    Take,
    /// It goes out of the world, and the player carries this one.
    Swap(String),
}

/// What the player carries (project.json `inventory`; docs/engine.md, Objects).
pub struct Inventory {
    /// The most objects carried, 1-8.
    pub size: u8,
    /// With full hands, picking one up asks which to put down in its place.
    pub swap: bool,
    /// Said when the hands are full (and `swap` is off).
    pub full_text: String,
    /// Said when an object can't be put down: no actor slot is free here.
    pub no_room_text: String,
    /// Said when using an object fits none of its Use table.
    pub use_text: String,
    /// Where the inventory's menu is: its row, its column (None: centred), two columns.
    pub row: u8,
    pub column: Option<u8>,
    pub two: bool,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory { size: 3, swap: false, full_text: "Your hands are full.".into(), no_room_text: "There's no room to put it down.".into(), use_text: "That doesn't help.".into(), row: 1, column: None, two: false }
    }
}

pub struct Project {
    pub title: String,
    pub program_id: u16,
    pub chip: Option<&'static str>,
    /// The 64x64 menu icon: source and import settings.
    pub icon: Option<(String, Import)>,
    pub start_scene: String,
    pub start: (i32, i32),
    pub start_dir: Dir,
    pub player_sprite: String,
    /// Pixels per tick, 8.8 fixed point.
    pub player_speed: u16,
    pub platform: Platform,
    /// A shmup player's shot, fired with A.
    pub shot: Option<Shot>,
    pub vars: Vec<Var>,
    /// In the order of the engine's table (`g_obj`).
    pub objects: Vec<Object>,
    pub inventory: Inventory,
    /// The kinds of collectable, in project.json's order.
    pub collectables: Vec<Kind>,
    /// Each kind's numbers, made by `load` (expand_collectables).
    pub kinds: BTreeMap<String, KindInfo>,
    /// Written into the save record; old saves with another version read as no save.
    pub save_version: u8,
    /// The variables a password holds (save.password), in order.
    pub password: Vec<String>,
    /// The level list (`levels.list`), in order: level 1 first.
    pub levels: Vec<Arrival>,
    /// Where `level.next` goes after the last level (`levels.after`; the start when left out).
    pub after_levels: Option<Arrival>,
    /// The level is kept in the save record (`levels.saved`), and in the password, first
    /// (`levels.password`).
    pub level_saved: bool,
    pub level_password: bool,
    pub consts: BTreeMap<String, i32>,
    pub scenes: Vec<Scene>,
    pub sprites: Vec<Sprite>,
    pub backgrounds: Vec<Background>,
    pub customs: Vec<Custom>,
    pub sounds: Vec<crate::sound::Sound>,
    /// The ids on the shelf (`shelf` in project.json): their files are in the project but
    /// not in the game, so `load` skips them (docs/studio.md, The shelf).
    pub shelf: Vec<String>,
}

pub struct Scene {
    pub file: String,
    pub id: String,
    /// Its name, for people (the id when it has none).
    pub name: String,
    pub background: String,
    /// `grid_cols` x `grid_rows` cells, row by row (CELL_*). Empty when the scene has no
    /// collision: open cells the size of its background.
    pub grid: Vec<u8>,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub vars: Vec<(String, i32)>,
    pub actors: Vec<Actor>,
    pub triggers: Vec<Trigger>,
    pub areas: Vec<Area>,
    pub init: Option<Script>,
    /// `showName`: printing the scene's name as it starts, before `init` (a text.print).
    pub show_name: Option<Script>,
    pub update: Option<Script>,
    pub kind: SceneKind,
    pub touch_regions: Vec<TouchRegion>,
    /// Runs on a tap outside every touch region.
    pub touch: Option<Script>,
    /// Runs when the stylus is let go outside every touch region.
    pub release: Option<Script>,
    /// Runs when an actor of a group in `player_hit_by` starts to touch the player.
    pub player_hit: Option<Script>,
    /// GROUP_* bits.
    pub player_hit_by: u8,
    /// Its props in drawing order, each with whether it's still (drawn into the background);
    /// the animated ones are in `areas` too.
    pub props: Vec<(crate::props::Prop, bool)>,
    /// The collectables placed in it (made actors by `load`).
    pub collectables: Vec<Placed>,
}

/// Collision groups (engine/ram.s, GROUP_*): bits of an actor's group and hit-by mask.
pub const GROUP_PLAYER: u8 = 1;

/// A group name in the project files ("player", "1", "2", "3") as its GROUP_* bit.
pub fn group_bit(n: &N) -> Result<u8, String> {
    match n.str()? {
        "player" => Ok(GROUP_PLAYER),
        "1" => Ok(2),
        "2" => Ok(4),
        "3" => Ok(8),
        s => Err(n.err(format!("unknown collision group \"{s}\" (player, 1, 2 or 3)"))),
    }
}

/// A list of group names as GROUP_* bits; `default` when it is left out.
fn group_mask(n: Option<N>, default: u8) -> Result<u8, String> {
    match n {
        None => Ok(default),
        Some(n) => n.arr()?.iter().try_fold(0, |m, g| Ok(m | group_bit(g)?)),
    }
}

/// A speed in pixels a tick (1/16 to 8, in sixteenths) as 8.8 fixed point.
pub fn speed(n: &N) -> Result<u16, String> {
    let s = n.num()?;
    if !(0.0625..=8.0).contains(&s) || (s * 16.0).fract() != 0.0 {
        return Err(n.err("a speed is 1/16 to 8 pixels a tick, in sixteenths"));
    }
    Ok((s * 256.0) as u16)
}

/// How an actor moves itself (engine/ram.s, MOVE_*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    Static = 0,
    Wander = 1,
    Follow = 2,
    Patrol = 3,
    Fly = 5,
    Zigzag = 6,
    /// A moving platform: back and forth through everything, carrying the player.
    Platform = 7,
}

impl MoveKind {
    /// Walks (and in a platformer falls), rather than flying through everything.
    pub fn walks(self) -> bool {
        matches!(self, MoveKind::Wander | MoveKind::Follow | MoveKind::Patrol)
    }
}

/// A zigzag's sway when the project doesn't give one, in pixels.
pub const DEFAULT_SWAY: u8 = 24;
/// A moving platform's range when none is given, in pixels.
pub const DEFAULT_RANGE: u8 = 48;

/// A projectile's way (`common.schema.json#/$defs/way`) as the engine's DIR_* name.
pub fn way(n: &N) -> Result<&'static str, String> {
    Ok(match n.str()? {
        "down" => "DIR_DOWN",
        "up" => "DIR_UP",
        "right" => "DIR_RIGHT",
        "left" => "DIR_LEFT",
        "down_left" => "DIR_DOWN_LEFT",
        "down_right" => "DIR_DOWN_RIGHT",
        "up_left" => "DIR_UP_LEFT",
        "up_right" => "DIR_UP_RIGHT",
        s => return Err(n.err(format!("unknown direction \"{s}\""))),
    })
}

/// A shmup player's shot (project.json `player.shot`).
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub sprite: String,
    /// 8.8 pixels a tick.
    pub speed: u16,
    /// DIR_* name.
    pub dir: &'static str,
    /// Ticks between shots while A is held.
    pub cooldown: u8,
    /// GROUP_* bit.
    pub group: u8,
}

/// The speed an actor's movement has when the project doesn't give one: half a pixel a tick.
pub const DEFAULT_MOVE_SPEED: u16 = 0x80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneKind {
    /// The player walks on the collision grid.
    TopDown,
    /// No player: taps and menus drive it.
    PointClick,
    /// The player runs, jumps and climbs, pulled down by gravity.
    Platformer,
    /// The player flies eight ways, facing one way, and fires with A.
    Shmup,
}

/// Collision cells (engine/ram.s, CELL_*).
pub const CELL_SOLID: u8 = 1;
pub const CELL_ONEWAY: u8 = 2;
pub const CELL_LADDER: u8 = 3;

/// A platformer's physics (project.json `player.platform`), in pixels and ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Platform {
    /// Pixels the player rises holding A.
    pub jump_height: i32,
    /// Added to the speed down each tick, 8.8 fixed point.
    pub gravity: u16,
    /// The fastest fall, 8.8.
    pub max_fall: u16,
    /// The run button, as its bit in the engine's pad2 (`RUN_BUTTONS`; 0: none).
    pub run_button: u8,
    /// The player's speed while it runs, 8.8.
    pub run_speed: u16,
    /// `jump: "fixed"`: a jump keeps the way it started, at its whole height, rolling.
    pub jump_fixed: bool,
}

impl Default for Platform {
    fn default() -> Self {
        Platform { jump_height: 32, gravity: 0x40, max_fall: 0x400, run_button: 0, run_speed: 0x200, jump_fixed: false }
    }
}

/// `player.platform.runButton`'s names and their bits in the engine's pad2 (`PAD2_*`).
pub const RUN_BUTTONS: [(&str, u8); 3] = [("b", 1), ("c", 2), ("d", 8)];

impl Platform {
    /// The pixels the engine rises with a jump that starts at speed `v` (8.8, up), A held:
    /// each tick the speed gains gravity (at most `max_fall`), then y (8.8) gains the speed.
    pub fn rise(&self, v: u16) -> i32 {
        let (mut vy, mut y, mut top) = (-(v as i32), 0i32, 0i32);
        loop {
            vy = (vy + self.gravity as i32).min(self.max_fall as i32);
            y += vy;
            top = top.min(y >> 8);
            if vy >= 0 {
                return -top;
            }
        }
    }

    /// The jump's starting speed (8.8, up): the slowest that rises `jump_height` pixels.
    pub fn jump_speed(&self) -> u16 {
        (1..=0x7FFF).find(|&v| self.rise(v) >= self.jump_height).unwrap_or(0x7FFF)
    }
}

/// A block of cells on the 13x10 touch grid, and what a tap on it runs.
pub struct TouchRegion {
    pub id: String,
    pub col: u8,
    pub row: u8,
    pub cols: u8,
    pub rows: u8,
    pub tap: Option<Script>,
    /// Runs when the stylus is let go, the cell last touched in the region.
    pub release: Option<Script>,
}

pub const TOUCH_COLS: u8 = 13;
pub const TOUCH_ROWS: u8 = 10;

pub struct Actor {
    pub id: String,
    pub sprite: String,
    pub x: i32,
    pub y: i32,
    pub dir: Dir,
    pub animation: Option<String>,
    pub solid: bool,
    pub visible: bool,
    pub vars: Vec<(String, i32)>,
    /// DMPL and flash ticks to draw it with, when not 1:1 (`palette`).
    pub palette: Option<(u8, u8)>,
    pub init: Option<Script>,
    pub interact: Option<Script>,
    pub update: Option<Script>,
    /// A once or hold animation ends.
    pub anim_end: Option<Script>,
    /// An actor of a group in `hit_by` starts to touch it.
    pub hit: Option<Script>,
    /// Platformers, `stompable`: the player lands on it (its `stomped` script, else one that
    /// removes it). None: it can't be stomped.
    pub stomped: Option<Script>,
    pub movement: MoveKind,
    /// 8.8 pixels a tick, for its movement and scripted walks.
    pub speed: u16,
    /// Its GROUP_* bit (0: none).
    pub group: u8,
    /// GROUP_* bits that set off `hit`.
    pub hit_by: u8,
    /// A zigzag's sway, in pixels.
    pub width: u8,
}

pub struct Trigger {
    pub id: String,
    pub rect: (i32, i32, i32, i32),
    pub enter: Option<Script>,
    pub leave: Option<Script>,
}

#[derive(Clone)]
pub struct Area {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub sprite: String,
    pub animation: String,
    /// Drawn on the scene's background (and so in every scene using it), not the scene's own.
    pub shared: bool,
}

/// A scene's or background's `animatedAreas`.
fn areas(n: &N) -> Result<Vec<Area>, String> {
    let mut out = vec![];
    if let Some(a) = n.get("animatedAreas") {
        for (id, a) in a.obj()? {
            out.push(Area {
                id: id.to_owned(),
                x: a.req("x")?.int_in(-32768, 32767)? as i32,
                y: a.req("y")?.int_in(-32768, 32767)? as i32,
                sprite: a.req("sprite")?.str()?.to_owned(),
                animation: a.req("animation")?.str()?.to_owned(),
                shared: false,
            });
        }
    }
    Ok(out)
}

pub struct Sprite {
    pub file: String,
    pub id: String,
    pub source: String,
    pub import: Import,
    pub hitbox: (i32, i32, i32, i32),
    pub anims: Vec<Anim>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loop {
    Loop,
    Once,
    Hold,
    PingPong,
}

pub struct Anim {
    pub name: String,
    pub mode: Loop,
    /// The animation a once animation goes on to.
    pub then: Option<String>,
    /// Frames per facing set: all, down, up, side, left.
    pub facings: BTreeMap<String, Vec<Frame>>,
}

pub struct Frame {
    /// A frame's rectangle in a PNG sheet, or the number of a frame in an Aseprite file.
    pub rect: Option<(i32, i32, i32, i32)>,
    pub source_frame: Option<usize>,
    pub origin: (i32, i32),
    pub duration: u8,
    pub events: Vec<FrameEvent>,
}

/// Something that happens when an animation frame is shown.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FrameEvent {
    /// A sound effect, by id.
    Sound(String),
    /// Wakes scripts waiting in actor.wait_signal.
    Signal(String),
    /// DMPL and flash ticks, as `palette`.
    Palette(u8, u8),
}

/// The DMA pen map that draws source pen i as `map[i]` (pen 0 stays transparent in sprites).
pub fn dmpl(map: [u8; 4]) -> u8 {
    map.iter().enumerate().fold(0, |acc, (i, &p)| acc | (p & 3) << (2 * i))
}

/// A paletteEffect: the DMPL to draw with and, for a flash, its ticks (0: from now on).
pub fn palette(n: &N) -> Result<(u8, u8), String> {
    let e = n.req("effect")?;
    let pen = || -> Result<u8, String> { Ok(n.req("pen")?.int_in(0, 3)? as u8) };
    Ok(match e.str()? {
        "none" => (dmpl([0, 1, 2, 3]), 0),
        "flash" => {
            let p = pen()?;
            (dmpl([0, p, p, p]), n.req("ticks")?.int_in(1, 255)? as u8)
        }
        "silhouette" => {
            let p = pen()?;
            (dmpl([0, p, p, p]), 0)
        }
        "remap" => {
            let m = n.req("map")?;
            let pens = m.arr()?;
            if pens.len() != 4 {
                return Err(m.err("a map has 4 pens"));
            }
            let mut map = [0; 4];
            for (i, p) in pens.iter().enumerate() {
                map[i] = p.int_in(0, 3)? as u8;
            }
            (dmpl(map), 0)
        }
        s => return Err(e.err(format!("unknown effect \"{s}\""))),
    })
}

fn frame_event(n: &N) -> Result<FrameEvent, String> {
    let t = n.req("type")?;
    Ok(match t.str()? {
        "sound" => FrameEvent::Sound(n.req("sound")?.str()?.to_owned()),
        "signal" => FrameEvent::Signal(n.req("name")?.str()?.to_owned()),
        "palette" => {
            let (d, ticks) = palette(&n.req("effect")?)?;
            FrameEvent::Palette(d, ticks)
        }
        s => return Err(t.err(format!("unknown frame event \"{s}\""))),
    })
}

pub struct Background {
    pub file: String,
    pub id: String,
    pub source: String,
    pub import: Import,
    /// Animated areas drawn on it: every scene using it shows them, before its own.
    pub areas: Vec<Area>,
}

/// A kind of collectable (`collectables` in project.json; docs/studio.md, Collectables): a
/// coin, a gem, a heart.
pub struct Kind {
    pub id: String,
    pub name: String,
    pub sprite: String,
    /// Back each time a scene starts (as coins were), instead of staying taken across
    /// scenes and in the save.
    pub comes_back: bool,
    /// Runs when one is collected (`script`).
    pub script: Option<Script>,
}

/// A collectable placed in a scene (a scene's `collectables`): its id, kind and where (its
/// sprite's origin).
pub struct Placed {
    pub id: String,
    pub kind: String,
    pub x: i32,
    pub y: i32,
}

/// What the compiler keeps of a kind of collectable: how many are placed, whether they come
/// back, the count taken (a hidden variable) and each one's scene and flag.
#[derive(Clone, Debug)]
pub struct KindInfo {
    pub total: i32,
    pub comes_back: bool,
    pub got: String,
    pub placed: Vec<(String, String)>,
}

/// The hidden variable counting kind `k` taken, the flag of collectable `c` (on once taken),
/// and the custom script of kind `k`'s On collect.
pub fn got_var(k: &str) -> String {
    format!("_got_{k}")
}
pub fn taken_flag(c: &str) -> String {
    format!("_has_{c}")
}
pub fn collect_script(k: &str) -> String {
    format!("_collect_{k}")
}

/// Collectables made of what the engine has (no engine code; docs/engine.md, Collectables):
/// each placed one an actor of its scene, touched by the player, with a flag that is set once
/// it's taken (saved, unless its kind comes back); each kind a hidden count of those taken
/// (saved with them), and its On collect a custom script. As a scene starts, the ones already
/// taken are removed, or, for a kind that comes back, their flags cleared. Returns each
/// kind's KindInfo, for expressions.
fn expand_collectables(p: &mut Project, r: &mut Report) -> BTreeMap<String, KindInfo> {
    let mut info = BTreeMap::new();
    let parse = |s: String| crate::json::parse(&s).expect("generated events parse");
    for k in &p.collectables {
        let placed: Vec<(String, String)> =
            p.scenes.iter().flat_map(|s| s.collectables.iter().filter(|c| c.kind == k.id).map(|c| (s.id.clone(), c.id.clone()))).collect();
        let total = placed.len() as i32;
        p.vars.push(Var { id: got_var(&k.id), name: got_var(&k.id), flag: false, initial: 0, saved: !k.comes_back, range: (!k.comes_back).then_some((0, total.max(1))) });
        for (_, c) in &placed {
            p.vars.push(Var { id: taken_flag(c), name: taken_flag(c), flag: true, initial: 0, saved: !k.comes_back, range: None });
        }
        if let Some(s) = &k.script {
            p.customs.push(Custom { id: collect_script(&k.id), params: vec![], body: Script { file: "project.json".into(), path: s.path.clone(), events: s.events.clone() } });
        }
        info.insert(k.id.clone(), KindInfo { total, comes_back: k.comes_back, got: got_var(&k.id), placed });
    }
    for s in &mut p.scenes {
        let mut start = vec![];
        for c in std::mem::take(&mut s.collectables) {
            let Some(k) = p.collectables.iter().find(|k| k.id == c.kind) else {
                r.error(&s.file, format!("collectable \"{}\": there is no kind of collectable \"{}\"", c.id, c.kind));
                continue;
            };
            let (id, flag) = (c.id.clone(), taken_flag(&c.id));
            // Touched: gone at once, counted, its kind's On collect, then its actor removed.
            let call = if k.script.is_some() { format!(r#"{{ "id": "_{id}_s", "type": "control.call", "script": "{}" }},"#, collect_script(&k.id)) } else { String::new() };
            let hit = parse(format!(
                r#"[{{ "id": "_{id}_h", "type": "actor.hide", "actor": "$self" }},
                    {{ "id": "_{id}_f", "type": "flag.set", "flag": "{flag}", "value": true }},
                    {{ "id": "_{id}_n", "type": "var.add", "var": "{}", "value": 1 }},
                    {call}
                    {{ "id": "_{id}_r", "type": "actor.remove", "actor": "$self" }}]"#,
                got_var(&k.id)
            ));
            start.push(parse(if k.comes_back {
                format!(r#"{{ "id": "_{id}_b", "type": "flag.set", "flag": "{flag}", "value": false }}"#)
            } else {
                format!(r#"{{ "id": "_{id}_t", "type": "control.if", "condition": {{ "var": "{flag}" }}, "then": [{{ "id": "_{id}_g", "type": "actor.remove", "actor": "{id}" }}] }}"#)
            }));
            s.actors.push(Actor {
                id: c.id,
                sprite: k.sprite.clone(),
                x: c.x,
                y: c.y,
                dir: Dir::Down,
                animation: None,
                solid: false,
                visible: true,
                vars: vec![],
                palette: None,
                init: None,
                interact: None,
                update: None,
                anim_end: None,
                hit: Some(Script { file: s.file.clone(), path: format!("collectables.{id}"), events: hit }),
                stomped: None,
                movement: MoveKind::Static,
                speed: 0,
                group: 0,
                hit_by: GROUP_PLAYER,
                width: DEFAULT_SWAY,
            });
        }
        if !start.is_empty() {
            let (path, rest) = match s.init.take() {
                Some(i) => (i.path, match i.events {
                    Value::Arr(a) => a,
                    other => vec![other],
                }),
                None => ("scripts.init".to_owned(), vec![]),
            };
            start.extend(rest);
            s.init = Some(Script { file: s.file.clone(), path, events: Value::Arr(start) });
        }
    }
    info
}

pub struct Custom {
    pub id: String,
    pub params: Vec<String>,
    pub body: Script,
}

/// Collects errors and warnings while loading.
pub struct Report {
    pub errors: Vec<Diag>,
    pub warnings: Vec<Diag>,
}

impl Report {
    pub fn error(&mut self, file: &str, msg: String) {
        self.errors.push(Diag { file: file.to_owned(), message: msg });
    }
    pub fn warn(&mut self, file: &str, msg: String) {
        self.warnings.push(Diag { file: file.to_owned(), message: msg });
    }
}

fn read_json(files: &dyn Files, path: &str, r: &mut Report) -> Option<Value> {
    let bytes = match files.read(path) {
        Ok(b) => b,
        Err(e) => {
            r.error(path, e);
            return None;
        }
    };
    let Ok(text) = String::from_utf8(bytes) else {
        r.error(path, "not UTF-8 text".into());
        return None;
    };
    match crate::json::parse(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            r.error(path, e.to_string());
            None
        }
    }
}

pub(crate) fn check_header(n: &N, format: &str) -> Result<(), String> {
    let f = n.req("format")?;
    if f.str()? != format {
        return Err(f.err(format!("expected \"{format}\"")));
    }
    let v = n.req("version")?;
    if v.int()? != 1 {
        return Err(v.err("this compiler reads version 1 files"));
    }
    Ok(())
}

/// The `import` settings of a background, sprite or icon object.
pub fn import(n: &N) -> Result<Import, String> {
    let mut out = Import::default();
    let Some(i) = n.get("import") else { return Ok(out) };
    if let Some(d) = i.get("dither") {
        out.dither = match d.str()? {
            "none" => Dither::None,
            "ordered" => Dither::Ordered,
            "diffusion" => Dither::Diffusion,
            "atkinson" => Dither::Atkinson,
            s => return Err(d.err(format!("unknown dither \"{s}\""))),
        };
    }
    out.dither_strength = i.opt_int_in("ditherStrength", 0, 100)?.unwrap_or(100) as i32;
    out.brightness = i.opt_int_in("brightness", -100, 100)?.unwrap_or(0) as i32;
    out.contrast = i.opt_int_in("contrast", -100, 100)?.unwrap_or(0) as i32;
    out.gamma = i.opt_int_in("gamma", 10, 1000)?.unwrap_or(100) as i32;
    out.invert = i.opt_bool("invert", false)?;
    out.sharpen = i.opt_int_in("sharpen", 0, 100)?.unwrap_or(0) as i32;
    out.fill = i.opt_int_in("fill", 0, 3)?.unwrap_or(0) as u8;
    if let Some(l) = i.get("levels") {
        let v = l.arr()?;
        if v.len() != 3 {
            return Err(l.err("levels are three numbers"));
        }
        let mut out_l = [0u8; 3];
        for (k, x) in v.iter().enumerate() {
            out_l[k] = x.int_in(0, 255)? as u8;
        }
        if !(out_l[0] < out_l[1] && out_l[1] < out_l[2]) {
            return Err(l.err("levels go up: darkest first"));
        }
        out.levels = Some(out_l);
    }
    if let Some(c) = i.get("crop") {
        out.crop = Some((
            c.req("x")?.int_in(-16384, 16384)? as i32,
            c.req("y")?.int_in(-16384, 16384)? as i32,
            c.req("w")?.int_in(1, 16384)? as usize,
            c.req("h")?.int_in(1, 16384)? as usize,
        ));
    }
    if let Some(z) = i.get("size") {
        out.size = Some((z.req("w")?.int_in(1, 4096)? as usize, z.req("h")?.int_in(1, 4096)? as usize));
    }
    if let Some(sc) = i.get("scale") {
        out.nearest = match sc.str()? {
            "smooth" => false,
            "nearest" => true,
            s => return Err(sc.err(format!("unknown scale \"{s}\""))),
        };
    }
    if let Some(order) = i.get("colourOrder") {
        for c in order.arr()? {
            let s = c.str()?;
            let bad = || c.err(format!("\"{s}\" is not a #rrggbb colour"));
            if s.len() != 7 || !s.starts_with('#') {
                return Err(bad());
            }
            let v = u32::from_str_radix(&s[1..], 16).map_err(|_| bad())?;
            out.colour_order.push([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
    }
    Ok(out)
}

fn rect(n: &N) -> Result<(i32, i32, i32, i32), String> {
    Ok((
        n.req("x")?.int_in(-32768, 32767)? as i32,
        n.req("y")?.int_in(-32768, 32767)? as i32,
        n.req("w")?.int_in(1, 1024)? as i32,
        n.req("h")?.int_in(1, 1024)? as i32,
    ))
}

fn use_entry(u: &N) -> Result<Use, String> {
    let on = u.req("on")?;
    let on = match on.str() {
        Ok("anywhere") => UseOn::Anywhere,
        Ok(other) => return Err(on.err(format!("\"{other}\": a use is on anywhere, an actor or a trigger"))),
        Err(_) => match (on.get("actor"), on.get("trigger")) {
            (Some(a), None) => UseOn::Actor(a.str()?.to_owned()),
            (None, Some(t)) => UseOn::Trigger(t.str()?.to_owned()),
            _ => return Err(on.err("a use is on anywhere, { \"actor\" } or { \"trigger\" }")),
        },
    };
    let then = match u.get("then") {
        None => UseThen::Keep,
        Some(t) => match t.str() {
            Ok("keep") => UseThen::Keep,
            Ok("take") => UseThen::Take,
            Ok(other) => return Err(t.err(format!("then \"{other}\" is keep, take or {{ \"swap\" }}"))),
            Err(_) => UseThen::Swap(t.req("swap")?.str()?.to_owned()),
        },
    };
    Ok(Use { on, script: script("project.json", u.get("script")), then })
}

/// A scene's `showName` (true, or `{ row, ink }`: row 12 and dark by default) as a script of
/// one text.print of its name, centred; None when it is left out or false.
fn show_name(file: &str, n: &N) -> Result<Option<Script>, String> {
    let Some(sn) = n.get("showName") else { return Ok(None) };
    let (row, ink) = match sn.v {
        Value::Bool(false) => return Ok(None),
        Value::Bool(true) => (12, "dark"),
        Value::Obj(_) => {
            let ink = sn.opt_str("ink")?.unwrap_or("dark");
            if ink != "dark" && ink != "light" {
                return Err(sn.err(format!("ink \"{ink}\" is dark or light")));
            }
            (sn.opt_int_in("row", 0, 12)?.unwrap_or(12), ink)
        }
        v => return Err(sn.err(format!("expected true, false or {{ \"row\", \"ink\" }}, found {}", v.kind()))),
    };
    let name = n.req("name")?.str()?;
    crate::script::check_print(name, None).map_err(|m| sn.err(format!("the scene's name doesn't fit a line: {m}")))?;
    let s = |t: &str| Value::Str(t.to_owned());
    let print = Value::Obj(vec![
        ("id".into(), s(&format!("show_name_{}", n.req("id")?.str()?))),
        ("type".into(), s("text.print")),
        ("text".into(), s(name)),
        ("row".into(), Value::Num(row as f64)),
        ("ink".into(), s(ink)),
    ]);
    Ok(Some(Script { file: file.to_owned(), path: sn.path.clone(), events: Value::Arr(vec![print]) }))
}

fn script(file: &str, n: Option<N>) -> Option<Script> {
    n.map(|n| Script { file: file.to_owned(), path: n.path.clone(), events: n.v.clone() })
}

pub const LATER: &str = "not supported by engine v0 yet (docs/studio.md lists what is)";

/// The json files in a folder, sorted.
pub(crate) fn json_files(files: &dyn Files, dir: &str) -> Vec<String> {
    let mut v: Vec<String> =
        files.list(dir).into_iter().filter(|f| f.ends_with(".json")).map(|f| format!("{dir}/{f}")).collect();
    v.sort();
    v
}

/// Whether a file's `id` is on the shelf.
fn on_shelf(shelf: &[String], v: &Value) -> bool {
    match N::root(v).get("id").map(|i| i.str()) {
        Some(Ok(id)) => shelf.iter().any(|s| s == id),
        _ => false,
    }
}

/// An error about a missing asset that is on the shelf says so (`"sp_hero_2" is on the
/// shelf`), so the editor can offer Add to game: the compiler's ways of saying an id is
/// missing are `there is no <kind> "<id>"`, `"<id>" doesn't exist` and `"<id>" is not <a
/// kind>`, each at the end.
pub fn name_shelved(shelf: &[String], errors: &mut [Diag]) {
    for d in errors {
        for id in shelf {
            let q = format!("\"{id}\"");
            let m = &d.message;
            let at = if m.ends_with(&q) {
                // "... there is no <kind> "<id>""
                let i = m.len() - q.len();
                m[..i].rfind("there is no ").filter(|&j| !m[j + 12..i].trim_end().contains(' '))
            } else if m.ends_with(&format!("{q} doesn't exist")) {
                Some(m.len() - q.len() - 14)
            } else {
                m.rfind(&format!("{q} is not "))
            };
            if let Some(i) = at {
                d.message = format!("{}{q} is on the shelf", &m[..i]);
                break;
            }
        }
    }
}

pub fn load(files: &dyn Files, r: &mut Report) -> Option<Project> {
    let root = read_json(files, "project.json", r)?;
    let project = match load_project(&N::root(&root)) {
        Ok(p) => p,
        Err(e) => {
            r.error("project.json", e);
            return None;
        }
    };
    let mut project = project;
    for path in json_files(files, "scenes") {
        let Some(v) = read_json(files, &path, r) else { continue };
        if on_shelf(&project.shelf, &v) {
            continue;
        }
        match load_scene(&path, &N::root(&v), r) {
            Ok(s) => project.scenes.push(s),
            Err(e) => r.error(&path, e),
        }
    }
    for (dir, load) in [("music", crate::sound::load_music as fn(&str, &N) -> _), ("sounds", crate::sound::load_effect)] {
        for path in json_files(files, dir) {
            let Some(v) = read_json(files, &path, r) else { continue };
            if on_shelf(&project.shelf, &v) {
                continue;
            }
            match load(&path, &N::root(&v)) {
                Ok(s) => project.sounds.push(s),
                Err(e) => r.error(&path, e),
            }
        }
    }
    for path in json_files(files, "sprites") {
        let Some(v) = read_json(files, &path, r) else { continue };
        if on_shelf(&project.shelf, &v) {
            continue;
        }
        match load_sprite(&path, &N::root(&v)) {
            Ok(s) => project.sprites.push(s),
            Err(e) => r.error(&path, e),
        }
    }
    for path in json_files(files, "backgrounds") {
        let Some(v) = read_json(files, &path, r) else { continue };
        if on_shelf(&project.shelf, &v) {
            continue;
        }
        let n = N::root(&v);
        let bg = (|| -> Result<Background, String> {
            check_header(&n, "gcs-background")?;
            Ok(Background {
                file: path.clone(),
                id: n.req("id")?.str()?.to_owned(),
                source: n.req("source")?.str()?.to_owned(),
                import: import(&n)?,
                areas: areas(&n)?.into_iter().map(|a| Area { shared: true, ..a }).collect(),
            })
        })();
        match bg {
            Ok(b) => project.backgrounds.push(b),
            Err(e) => r.error(&path, e),
        }
    }
    for path in json_files(files, "scripts") {
        let Some(v) = read_json(files, &path, r) else { continue };
        if on_shelf(&project.shelf, &v) {
            continue;
        }
        let n = N::root(&v);
        let c = (|| -> Result<Custom, String> {
            check_header(&n, "gcs-script")?;
            let params = match n.get("params") {
                Some(p) => p.arr()?.iter().map(|p| Ok(p.req("id")?.str()?.to_owned())).collect::<Result<_, String>>()?,
                None => vec![],
            };
            if params.len() > 4 {
                return Err(n.err("a script takes at most 4 parameters"));
            }
            Ok(Custom {
                id: n.req("id")?.str()?.to_owned(),
                params,
                body: script(&path, Some(n.req("script")?)).unwrap(),
            })
        })();
        match c {
            Ok(c) => project.customs.push(c),
            Err(e) => r.error(&path, e),
        }
    }
    project.kinds = expand_collectables(&mut project, r);
    // A background's animated areas play in every scene using it.
    for s in &mut project.scenes {
        if let Some(b) = project.backgrounds.iter().find(|b| b.id == s.background) {
            s.areas.splice(0..0, b.areas.iter().cloned());
        }
    }
    // Animated props are animated areas; still ones stay, to be drawn into the background.
    for s in &mut project.scenes {
        let mut kept = vec![];
        for (prop, _) in std::mem::take(&mut s.props) {
            let Some(sprite) = project.sprites.iter().find(|x| x.id == prop.sprite) else {
                r.error(&s.file, format!("prop \"{}\": there is no sprite \"{}\"", prop.id, prop.sprite));
                continue;
            };
            let (anim, set) = match crate::props::picture(&prop, sprite) {
                Ok(x) => x,
                Err(e) => {
                    r.error(&s.file, format!("prop \"{}\": {e}", prop.id));
                    continue;
                }
            };
            if !crate::props::animated(&prop, anim, set) {
                kept.push((prop, true));
                continue;
            }
            if prop.flip || prop.facing.is_some() || prop.shades != crate::props::SHADES {
                r.error(&s.file, format!("prop \"{}\" is animated: it plays as its sprite is drawn, so flip, facing and shades are for still props (give it a frame)", prop.id));
                continue;
            }
            s.areas.push(Area { id: prop.id.clone(), x: prop.x, y: prop.y, sprite: prop.sprite.clone(), animation: anim.name.clone(), shared: false });
            kept.push((prop, false));
        }
        s.props = kept;
    }
    Some(project)
}

fn load_project(n: &N) -> Result<Project, String> {
    check_header(n, "gcs-project")?;
    let cart = n.req("cart")?;
    let name = cart.req("name")?;
    let title = name.str()?.to_owned();
    if title.is_empty() || title.len() > 9 || !title.bytes().all(|b| (32..127).contains(&b)) {
        return Err(name.err("a cart name is 1-9 plain ASCII characters"));
    }
    let id = cart.req("programId")?;
    let program_id = match id.str()? {
        s if s.len() == 4 => u16::from_str_radix(s, 16).map_err(|_| id.err("expected 4 hex digits"))?,
        _ => return Err(id.err("expected 4 hex digits")),
    };
    let chip = match cart.opt_str("romSize")? {
        None | Some("auto") => None,
        Some(s @ ("256K" | "512K" | "1M" | "2M")) => Some(match s {
            "256K" => "256K",
            "512K" => "512K",
            "1M" => "1M",
            _ => "2M",
        }),
        Some(s) => return Err(cart.req("romSize")?.err(format!("unknown size \"{s}\""))),
    };
    let icon = match cart.get("icon") {
        Some(i) => Some((i.req("source")?.str()?.to_owned(), import(&i)?)),
        None => None,
    };
    let start = n.req("start")?;
    let player = n.req("player")?;
    let player_speed = speed(&player.req("speed")?)?;
    let platform = match player.get("platform") {
        None => Platform::default(),
        Some(pl) => {
            let d = Platform::default();
            // 8.8 fixed point from pixels (a tick), in steps of 1/256.
            let fixed = |key: &str, lo: f64, hi: f64, default: u16| -> Result<u16, String> {
                let Some(v) = pl.get(key) else { return Ok(default) };
                let x = v.num()?;
                if !(lo..=hi).contains(&x) {
                    return Err(v.err(format!("{x} is outside {lo}..{hi}")));
                }
                Ok((x * 256.0).round().max(1.0) as u16)
            };
            Platform {
                jump_height: pl.opt_int_in("jumpHeight", 1, 150)?.map_or(d.jump_height, |h| h as i32),
                gravity: fixed("gravity", 0.01, 2.0, d.gravity)?,
                max_fall: fixed("maxFall", 0.25, 8.0, d.max_fall)?,
                run_button: match pl.get("runButton") {
                    None => 0,
                    Some(b) => match b.str()? {
                        "none" => 0,
                        name => RUN_BUTTONS.iter().find(|(n, _)| *n == name).map(|(_, bit)| *bit).ok_or_else(|| b.err(format!("\"{name}\" isn't a run button: none, b, c or d")))?,
                    },
                },
                run_speed: fixed("runSpeed", 0.25, 8.0, d.run_speed)?,
                jump_fixed: match pl.get("jump") {
                    None => false,
                    Some(j) => match j.str()? {
                        "steer" => false,
                        "fixed" => true,
                        other => return Err(j.err(format!("\"{other}\" isn't a jump: steer or fixed"))),
                    },
                },
            }
        }
    };
    let shot = match player.get("shot") {
        None => None,
        Some(sh) => Some(Shot {
            sprite: sh.req("sprite")?.str()?.to_owned(),
            speed: speed(&sh.req("speed")?)?,
            dir: match sh.get("direction") {
                Some(d) => way(&d)?,
                None => "DIR_UP",
            },
            cooldown: sh.opt_int_in("cooldown", 1, 255)?.unwrap_or(12) as u8,
            group: match sh.get("group") {
                Some(g) => group_bit(&g)?,
                None => 2,
            },
        }),
    };
    let mut vars = vec![];
    if let Some(vs) = n.get("variables") {
        for (id, v) in vs.obj()? {
            let kind = v.req("kind")?;
            let flag = match kind.str()? {
                "number" => false,
                "flag" => true,
                k => return Err(kind.err(format!("unknown kind \"{k}\""))),
            };
            let initial = match v.get("initial") {
                None => 0,
                Some(i) if flag => i.bool()? as i32,
                Some(i) => i.int_in(-32768, 32767)? as i32,
            };
            let range = match (v.opt_int_in("min", -32768, 32767)?, v.opt_int_in("max", -32768, 32767)?) {
                (Some(lo), Some(hi)) if lo > hi || !(lo..=hi).contains(&(initial as i64)) => {
                    return Err(v.err("needs min <= initial <= max"));
                }
                (Some(lo), Some(hi)) if !flag => Some((lo as i32, hi as i32)),
                _ => None,
            };
            let saved = v.opt_bool("saved", false)?;
            vars.push(Var { id: id.to_owned(), name: v.req("name")?.str()?.to_owned(), flag, initial, saved, range });
        }
    }
    let mut objects = vec![];
    if let Some(os) = n.get("objects") {
        for (id, o) in os.obj()? {
            objects.push(Object {
                id: id.to_owned(),
                name: o.req("name")?.str()?.to_owned(),
                sprite: o.req("sprite")?.str()?.to_owned(),
                scene: o.req("scene")?.str()?.to_owned(),
                // Out of the world, it has no place yet.
                x: if o.get("scene").and_then(|s| s.str().ok()) == Some(NOWHERE) { o.opt_int_in("x", -32768, 32767)?.unwrap_or(0) as i32 } else { o.req("x")?.int_in(-32768, 32767)? as i32 },
                y: if o.get("scene").and_then(|s| s.str().ok()) == Some(NOWHERE) { o.opt_int_in("y", -32768, 32767)?.unwrap_or(0) as i32 } else { o.req("y")?.int_in(-32768, 32767)? as i32 },
                solid: o.opt_bool("solid", false)?,
                saved: o.opt_bool("saved", true)?,
                carry: o.opt_bool("carry", true)?,
                uses: match o.get("uses") {
                    None => vec![],
                    Some(us) => us.arr()?.iter().map(use_entry).collect::<Result<_, _>>()?,
                },
            });
        }
    }
    let mut inventory = Inventory::default();
    if let Some(iv) = n.get("inventory") {
        if let Some(size) = iv.opt_int_in("size", 1, 8)? {
            inventory.size = size as u8;
        }
        inventory.swap = match iv.opt_str("whenFull")? {
            None | Some("leave") => false,
            Some("swap") => true,
            Some(other) => return Err(iv.err(format!("whenFull \"{other}\" is leave or swap"))),
        };
        if let Some(t) = iv.opt_str("fullText")? {
            inventory.full_text = t.to_owned();
        }
        if let Some(t) = iv.opt_str("noRoomText")? {
            inventory.no_room_text = t.to_owned();
        }
        if let Some(t) = iv.opt_str("useText")? {
            inventory.use_text = t.to_owned();
        }
        if let Some(r) = iv.opt_int_in("row", 0, 12)? {
            inventory.row = r as u8;
        }
        inventory.column = match iv.get("column") {
            None => None,
            Some(c) if c.str().is_ok_and(|s| s == "center") => None,
            Some(c) => Some(c.int_in(0, 32)? as u8),
        };
        inventory.two = iv.opt_int_in("columns", 1, 2)?.unwrap_or(1) == 2;
    }
    let mut consts = BTreeMap::new();
    if let Some(cs) = n.get("constants") {
        for (id, c) in cs.obj()? {
            consts.insert(id.to_owned(), c.req("value")?.int_in(-32768, 32767)? as i32);
        }
    }
    Ok(Project {
        title,
        program_id,
        chip,
        icon,
        start_scene: start.req("scene")?.str()?.to_owned(),
        start: (start.req("x")?.int_in(-32768, 32767)? as i32, start.req("y")?.int_in(-32768, 32767)? as i32),
        start_dir: start.get("direction").map(|d| dir(&d)).transpose()?.unwrap_or(Dir::Down),
        player_sprite: player.req("sprite")?.str()?.to_owned(),
        player_speed,
        platform,
        shot,
        vars,
        objects,
        inventory,
        collectables: match n.get("collectables") {
            None => vec![],
            Some(ks) => ks
                .obj()?
                .into_iter()
                .map(|(id, k)| {
                    Ok(Kind {
                        id: id.to_owned(),
                        name: k.req("name")?.str()?.to_owned(),
                        sprite: k.req("sprite")?.str()?.to_owned(),
                        comes_back: k.opt_bool("comesBack", false)?,
                        script: script("project.json", k.get("script")),
                    })
                })
                .collect::<Result<_, String>>()?,
        },
        kinds: BTreeMap::new(),
        save_version: match n.get("save") {
            Some(s) => s.req("layoutVersion")?.int_in(1, 255)? as u8,
            None => 1,
        },
        password: match n.get("save").and_then(|s| s.get("password")) {
            Some(list) => list.arr()?.iter().map(|x| x.str().map(str::to_owned)).collect::<Result<_, _>>()?,
            None => vec![],
        },
        levels: match n.get("levels").and_then(|l| l.get("list")) {
            Some(list) => list.arr()?.iter().map(arrival).collect::<Result<_, _>>()?,
            None => vec![],
        },
        after_levels: n.get("levels").and_then(|l| l.get("after")).map(|a| arrival(&a)).transpose()?,
        level_saved: match n.get("levels") {
            Some(l) => l.opt_bool("saved", false)?,
            None => false,
        },
        level_password: match n.get("levels") {
            Some(l) => l.opt_bool("password", false)?,
            None => false,
        },
        consts,
        scenes: vec![],
        sprites: vec![],
        backgrounds: vec![],
        customs: vec![],
        sounds: vec![],
        shelf: match n.get("shelf") {
            Some(list) => list.arr()?.iter().map(|x| x.str().map(str::to_owned)).collect::<Result<_, _>>()?,
            None => vec![],
        },
    })
}

fn local_vars(n: &N, max: usize) -> Result<Vec<(String, i32)>, String> {
    let Some(vs) = n.get("variables") else { return Ok(vec![]) };
    let vs = vs.obj()?;
    if vs.len() > max {
        return Err(n.err(format!("at most {max} variables")));
    }
    vs.iter()
        .map(|(id, v)| Ok((id.to_string(), v.opt_int_in("initial", -32768, 32767)?.unwrap_or(0) as i32)))
        .collect()
}

fn load_scene(file: &str, n: &N, r: &mut Report) -> Result<Scene, String> {
    check_header(n, "gcs-scene")?;
    let t = n.req("type")?;
    let kind = match t.str()? {
        "topdown" => SceneKind::TopDown,
        "pointclick" => SceneKind::PointClick,
        "platformer" => SceneKind::Platformer,
        "shmup" => SceneKind::Shmup,
        other => return Err(t.err(format!("\"{other}\" scenes: {LATER}"))),
    };
    let mut touch_regions = vec![];
    if let Some(regions) = n.get("touchRegions") {
        for (id, g) in regions.obj()? {
            let col = g.req("col")?.int_in(0, TOUCH_COLS as i64 - 1)? as u8;
            let row = g.req("row")?.int_in(0, TOUCH_ROWS as i64 - 1)? as u8;
            let cols = g.opt_int_in("cols", 1, TOUCH_COLS as i64)?.unwrap_or(1) as u8;
            let rows = g.opt_int_in("rows", 1, TOUCH_ROWS as i64)?.unwrap_or(1) as u8;
            if col + cols > TOUCH_COLS || row + rows > TOUCH_ROWS {
                return Err(g.err("goes past the edge of the 13x10 touch grid"));
            }
            let scripts = g.get("scripts");
            let tap = script(file, scripts.as_ref().and_then(|s| s.get("tap")));
            let release = script(file, scripts.as_ref().and_then(|s| s.get("release")));
            touch_regions.push(TouchRegion { id: id.to_owned(), col, row, cols, rows, tap, release });
        }
    }
    if touch_regions.len() > 32 {
        return Err(n.err("a scene has at most 32 touch regions"));
    }
    let (mut grid, mut grid_cols, mut grid_rows) = (vec![], 0, 0);
    if let Some(c) = n.get("collision") {
        let rows = c.arr()?;
        if rows.is_empty() || rows.len() > MAX_CELLS {
            return Err(c.err(format!("the collision has 1 to {MAX_CELLS} rows, one per 8 pixels of the background's height")));
        }
        grid_rows = rows.len();
        for (y, row) in rows.iter().enumerate() {
            let s = row.str()?;
            if y == 0 {
                grid_cols = s.len();
                if !(1..=MAX_CELLS).contains(&grid_cols) {
                    return Err(row.err(format!("a row has 1 to {MAX_CELLS} cells, one per 8 pixels of the background's width")));
                }
            } else if s.len() != grid_cols {
                return Err(row.err(format!("every row has the same number of cells: the first has {grid_cols}, this one {}", s.len())));
            }
            for ch in s.bytes() {
                grid.push(match ch {
                    b'.' => 0,
                    b'#' => CELL_SOLID,
                    b'-' | b'H' if kind != SceneKind::Platformer => {
                        return Err(row.err(format!(
                            "'{}' ({}) cells work in platformer scenes only",
                            ch as char,
                            if ch == b'-' { "one-way" } else { "ladder" }
                        )));
                    }
                    b'-' => CELL_ONEWAY,
                    b'H' => CELL_LADDER,
                    _ => return Err(row.err(format!("unknown cell '{}'", ch as char))),
                });
            }
        }
    }
    let mut actors = vec![];
    if let Some(a) = n.get("actors") {
        for (id, a) in a.obj()? {
            // A zigzag's sway, or a platform's range: the pixels before it turns back.
            let width = match a.get("movement") {
                Some(m) if m.get("type").is_some_and(|t| t.str().ok() == Some("platform")) => {
                    m.opt_int_in("range", 1, 255)?.map_or(DEFAULT_RANGE, |w| w as u8)
                }
                Some(m) => m.opt_int_in("width", 1, 255)?.map_or(DEFAULT_SWAY, |w| w as u8),
                None => DEFAULT_SWAY,
            };
            let (movement, speed) = match a.get("movement") {
                None => (MoveKind::Static, 0),
                Some(m) => {
                    let t = m.req("type")?;
                    let kind = match t.str()? {
                        "static" => MoveKind::Static,
                        "wander" => MoveKind::Wander,
                        "follow" => MoveKind::Follow,
                        "patrol" => MoveKind::Patrol,
                        "fly" => MoveKind::Fly,
                        "zigzag" => MoveKind::Zigzag,
                        "platform" => MoveKind::Platform,
                        s => return Err(t.err(format!("unknown movement \"{s}\""))),
                    };
                    let sp = m.get("speed").map(|s| speed(&s)).transpose()?;
                    (kind, sp.unwrap_or(if kind == MoveKind::Static { 0 } else { DEFAULT_MOVE_SPEED }))
                }
            };
            let scripts = a.get("scripts");
            let slot = |k: &str| script(file, scripts.as_ref().and_then(|s| s.get(k)));
            actors.push(Actor {
                id: id.to_owned(),
                sprite: a.req("sprite")?.str()?.to_owned(),
                x: a.req("x")?.int_in(-32768, 32767)? as i32,
                y: a.req("y")?.int_in(-32768, 32767)? as i32,
                dir: a.get("direction").map(|d| dir(&d)).transpose()?.unwrap_or(Dir::Down),
                animation: a.opt_str("animation")?.map(str::to_owned),
                // A moving platform is stood on: always solid.
                solid: a.opt_bool("solid", true)? || movement == MoveKind::Platform,
                visible: a.opt_bool("visible", true)?,
                vars: local_vars(&a, 4)?,
                palette: a.get("palette").map(|p| palette(&p)).transpose()?.filter(|&p| p != (dmpl([0, 1, 2, 3]), 0)),
                init: slot("init"),
                interact: slot("interact"),
                update: slot("update"),
                anim_end: slot("animationEnd"),
                hit: slot("hit"),
                // (A stomped script without stompable is kept, unused: unticked in the editor.)
                stomped: match a.opt_bool("stompable", false)? {
                    false => None,
                    true if kind != SceneKind::Platformer => return Err(a.err("stompable actors work in platformer scenes only")),
                    true => Some(slot("stomped").unwrap_or_else(|| Script {
                        file: file.to_owned(),
                        path: format!("{}.scripts.stomped", a.path),
                        events: crate::json::parse(&format!(r#"[{{ "id": "stomp_{id}", "type": "actor.remove", "actor": "$self" }}]"#)).unwrap(),
                    })),
                },
                movement,
                speed,
                group: a.get("collisionGroup").map(|g| group_bit(&g)).transpose()?.unwrap_or(0),
                hit_by: group_mask(a.get("hitBy"), GROUP_PLAYER)?,
                width,
            });
        }
    }
    let mut triggers = vec![];
    if let Some(t) = n.get("triggers") {
        for (id, t) in t.obj()? {
            let scripts = t.get("scripts");
            let slot = |k: &str| script(file, scripts.as_ref().and_then(|s| s.get(k)));
            triggers.push(Trigger { id: id.to_owned(), rect: rect(&t.req("rect")?)?, enter: slot("enter"), leave: slot("leave") });
        }
    }
    if triggers.len() > 16 {
        return Err(n.err("a scene has at most 16 triggers"));
    }
    let areas = areas(n)?;
    let scripts = n.get("scripts");
    let slot = |k: &str| script(file, scripts.as_ref().and_then(|s| s.get(k)));
    let _ = r;
    let show_name = show_name(file, n)?;
    let id = n.req("id")?.str()?.to_owned();
    Ok(Scene {
        file: file.to_owned(),
        name: n.opt_str("name")?.map_or_else(|| id.clone(), str::to_owned),
        id,
        background: n.req("background")?.str()?.to_owned(),
        grid,
        grid_cols,
        grid_rows,
        vars: local_vars(n, 32)?,
        actors,
        triggers,
        areas,
        init: slot("init"),
        show_name,
        update: slot("update"),
        kind,
        touch_regions,
        touch: slot("touch"),
        release: slot("release"),
        player_hit: slot("playerHit"),
        player_hit_by: group_mask(n.get("playerHitBy"), 2 | 4 | 8)?,
        props: crate::props::parse(n)?.into_iter().map(|p| (p, true)).collect(),
        collectables: match n.get("collectables") {
            None => vec![],
            Some(cs) => cs
                .obj()?
                .into_iter()
                .map(|(id, c)| {
                    Ok(Placed { id: id.to_owned(), kind: c.req("kind")?.str()?.to_owned(), x: c.req("x")?.int_in(-32768, 32767)? as i32, y: c.req("y")?.int_in(-32768, 32767)? as i32 })
                })
                .collect::<Result<_, String>>()?,
        },
    })
}

fn load_sprite(file: &str, n: &N) -> Result<Sprite, String> {
    check_header(n, "gcs-sprite")?;
    let source = n.req("source")?.str()?.to_owned();
    let aseprite = source.ends_with(".aseprite") || source.ends_with(".ase");
    let mut anims = vec![];
    for (name, a) in n.req("animations")?.obj()? {
        let mode = match a.opt_str("loop")? {
            None | Some("loop") => Loop::Loop,
            Some("once") => Loop::Once,
            Some("hold") => Loop::Hold,
            Some("pingpong") => Loop::PingPong,
            Some(s) => return Err(a.req("loop")?.err(format!("unknown loop mode \"{s}\""))),
        };
        let mut facings = BTreeMap::new();
        let f = a.req("facings")?;
        for (set, frames) in f.obj()? {
            if !["all", "down", "up", "side", "left"].contains(&set) {
                return Err(frames.err(format!("unknown facing set \"{set}\"")));
            }
            let mut out = vec![];
            for fr in frames.arr()? {
                let source_frame = fr.opt_int_in("sourceFrame", 0, 65535)?.map(|n| n as usize);
                let frame_rect = fr.get("rect").map(|r| rect(&r)).transpose()?;
                if source_frame.is_some() == frame_rect.is_some() {
                    return Err(fr.err("a frame has either \"rect\" (a PNG sheet) or \"sourceFrame\" (Aseprite)"));
                }
                if source_frame.is_some() != aseprite {
                    return Err(fr.err("use \"sourceFrame\" with an Aseprite source and \"rect\" with a PNG"));
                }
                let events = match fr.get("events") {
                    Some(ev) => ev.arr()?.iter().map(frame_event).collect::<Result<_, _>>()?,
                    None => vec![],
                };
                let o = fr.req("origin")?;
                out.push(Frame {
                    rect: frame_rect,
                    source_frame,
                    origin: (o.req("x")?.int_in(-32768, 32767)? as i32, o.req("y")?.int_in(-32768, 32767)? as i32),
                    duration: fr.req("duration")?.int_in(1, 255)? as u8,
                    events,
                });
            }
            if out.is_empty() {
                return Err(frames.err("needs at least one frame"));
            }
            facings.insert(set.to_owned(), out);
        }
        let has = |k: &str| facings.contains_key(k);
        if facings.is_empty() || (has("all") && facings.len() > 1) || (!has("all") && !has("side")) {
            return Err(f.err("use \"all\" alone, or \"side\" with optional \"down\", \"up\" and \"left\""));
        }
        if has("down") != has("up") {
            return Err(f.err("\"down\" and \"up\" go together"));
        }
        let then = a.opt_str("then")?.map(str::to_owned);
        if then.is_some() && mode != Loop::Once {
            return Err(a.req("then")?.err("only a once animation goes on to another"));
        }
        anims.push(Anim { name: name.to_owned(), mode, then, facings });
    }
    Ok(Sprite {
        file: file.to_owned(),
        id: n.req("id")?.str()?.to_owned(),
        source,
        import: import(n)?,
        hitbox: rect(&n.req("hitbox")?)?,
        anims,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Import, String> {
        let v = crate::json::parse(text).map_err(|e| e.to_string())?;
        import(&N::root(&v))
    }

    #[test]
    fn import_settings_parse() {
        let i = parse(
            r#"{ "import": { "crop": { "x": -4, "y": 2, "w": 300, "h": 240 }, "size": { "w": 200, "h": 160 },
                "scale": "nearest", "fill": 3, "dither": "atkinson", "ditherStrength": 40, "gamma": 150,
                "invert": true, "sharpen": 20, "levels": [30, 100, 200] } }"#,
        )
        .unwrap();
        assert_eq!(i.crop, Some((-4, 2, 300, 240)));
        assert_eq!(i.size, Some((200, 160)));
        assert!(i.nearest && i.invert);
        assert_eq!((i.fill, i.dither, i.dither_strength, i.gamma, i.sharpen), (3, Dither::Atkinson, 40, 150, 20));
        assert_eq!(i.levels, Some([30, 100, 200]));
        assert_eq!(parse("{}").unwrap(), Import::default());
        assert!(parse(r#"{ "import": { "levels": [100, 50, 200] } }"#).unwrap_err().contains("go up"));
        assert!(parse(r#"{ "import": { "levels": [1, 2] } }"#).is_err());
        assert!(parse(r#"{ "import": { "scale": "bicubic" } }"#).is_err());
        assert!(parse(r#"{ "import": { "size": { "w": 0, "h": 1 } } }"#).is_err());
    }
}
