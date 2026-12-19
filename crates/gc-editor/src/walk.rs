//! A sprite walking with the D-pad in the editor, as the engine walks the player of a top-down
//! scene (`engine/engine.s`: `move_player`, `set_anim`, `animate`): the same animation (idle
//! or walk), facing, step and position each tick, worked out in Rust so the preview is
//! instant. A test plays the engine beside it and compares them tick by tick.

use serde_json::Value;

use crate::project::Project;

/// The engine's pad bits (`engine/ram.s`, `PAD_*`).
pub const UP: u8 = 1 << 0;
pub const DOWN: u8 = 1 << 1;
pub const LEFT: u8 = 1 << 2;
pub const RIGHT: u8 = 1 << 3;

/// Facings, as the engine numbers them (`DIR_*`).
pub const DIR_DOWN: u8 = 0;
pub const DIR_UP: u8 = 1;
pub const DIR_RIGHT: u8 = 2;
pub const DIR_LEFT: u8 = 3;

/// A (jump, or fire in a shmup).
pub const A: u8 = 1 << 7;
/// The run button held (the preview's own bit: the engine reads it from pad2).
pub const RUN: u8 = 1 << 4;

/// The animations the engine gives a player as it moves (`ANIM_IDLE`, `ANIM_WALK`), and a
/// platformer's besides (the engine numbers those by the project's named animations; these
/// are the preview's own numbers).
pub const IDLE: u8 = 0;
pub const WALK: u8 = 1;
pub const JUMP: u8 = 2;
pub const FALL: u8 = 3;
pub const CLIMB: u8 = 4;
pub const RUN_ANIM: u8 = 5;
pub const ROLL: u8 = 6;

/// Collision cells (`CELL_*`).
pub const SOLID: u8 = 1;
pub const ONEWAY: u8 = 2;
pub const LADDER: u8 = 3;

/// The sprite's animation for `anim`, as the compiler picks it: idle is `idle` (a sprite
/// without one stands with its first), walk is `walk`, jump `jump`, climb `climb`, fall
/// `fall` or else `jump`, run `run` or else `walk`, roll `roll` or else `jump`, each else idle.
pub fn anim_name(s: &Value, anim: u8) -> Option<String> {
    let names: Vec<&String> = s["animations"].as_object()?.keys().collect();
    let idle = names.iter().find(|n| **n == "idle").or(names.first())?.to_string();
    let has = |n: &str| names.iter().any(|k| *k == n);
    let wants: &[&str] = match anim {
        WALK => &["walk"],
        JUMP => &["jump"],
        FALL => &["fall", "jump"],
        CLIMB => &["climb"],
        RUN_ANIM => &["run", "walk"],
        ROLL => &["roll", "jump"],
        _ => &[],
    };
    Some(wants.iter().find(|n| has(n)).map_or(idle, |n| n.to_string()))
}

/// How the scene moves its player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moves {
    TopDown,
    /// Gravity and jumps: the speed down gained each tick, the jump's starting speed (up,
    /// negative), the fastest fall and the run speed (0: no run button), all 8.8, and
    /// whether jumps are fixed (`jump: "fixed"`).
    Platformer { gravity: i32, jump_vy: i32, max_fall: i32, run: u16, fixed: bool },
    /// As top-down, but it keeps facing the same way (its shots aren't shown).
    Shmup,
}

/// Where the player walks: the scene's size, its collision cells (a row of `cols` after
/// another; none: no walls) and how it moves.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub w: i32,
    pub h: i32,
    pub cols: usize,
    pub rows: usize,
    pub grid: Vec<u8>,
    pub moves: Moves,
}

impl World {
    /// A scene with no walls, walked top-down.
    pub fn plain(w: i32, h: i32) -> World {
        World { w, h, cols: 0, rows: 0, grid: vec![], moves: Moves::TopDown }
    }

    /// A scene's: its background's size (`w`, `h`), its `collision` rows and its `type`, with
    /// the project's platformer physics (`player.platform`) as the compiler reads them.
    pub fn of_scene(scene: &Value, project: &Value, w: i32, h: i32) -> World {
        let rows: Vec<&str> = scene["collision"].as_array().map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let cols = rows.first().map_or(0, |r| r.len());
        let grid = rows
            .iter()
            .flat_map(|r| (0..cols).map(move |i| match r.as_bytes().get(i) {
                Some(b'#') => SOLID,
                Some(b'-') => ONEWAY,
                Some(b'H') => LADDER,
                _ => 0,
            }))
            .collect();
        let moves = match scene["type"].as_str() {
            Some("platformer") => {
                let pl = &project["player"]["platform"];
                let d = gc_studio::project::Platform::default();
                let fixed = |k: &str, dflt: u16| pl[k].as_f64().map_or(dflt, |x| (x * 256.0).round().max(1.0) as u16);
                let p = gc_studio::project::Platform {
                    jump_height: pl["jumpHeight"].as_i64().map_or(d.jump_height, |x| x as i32),
                    gravity: fixed("gravity", d.gravity),
                    max_fall: fixed("maxFall", d.max_fall),
                    ..d
                };
                let run = match pl["runButton"].as_str() {
                    Some("b" | "c" | "d") => fixed("runSpeed", d.run_speed),
                    _ => 0,
                };
                let fixed = pl["jump"].as_str() == Some("fixed");
                Moves::Platformer { gravity: p.gravity as i32, jump_vy: -(p.jump_speed() as i32), max_fall: p.max_fall as i32, run, fixed }
            }
            Some("shmup") => Moves::Shmup,
            _ => Moves::TopDown,
        };
        World { w, h, cols, rows: rows.len(), grid, moves }
    }

    /// The cell at column `c`, row `r` (none past the grid).
    pub fn cell(&self, c: i32, r: i32) -> u8 {
        if c < 0 || r < 0 || c as usize >= self.cols || r as usize >= self.rows {
            return 0;
        }
        self.grid[r as usize * self.cols + c as usize]
    }

    /// `box_in_scene` and `box_grid`: a `w` x `h` box at x, y lies inside the scene and clear
    /// of solid cells.
    fn open(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if x < 0 || y < 0 || x > self.w - w || y > self.h - h {
            return false;
        }
        for r in y / 8..=(y + h - 1) / 8 {
            for c in x / 8..=(x + w - 1) / 8 {
                if self.cell(c, r) == SOLID {
                    return false;
                }
            }
        }
        true
    }
}

/// The set of frames the compiler uses for facing `dir`, and whether it is drawn mirrored
/// (`gc_studio`'s `anim_records`).
pub fn set_for(anim: &Value, dir: u8) -> (&'static str, bool) {
    let f = &anim["facings"];
    let has = |k: &str| f.get(k).is_some();
    if has("all") {
        return ("all", false);
    }
    match dir {
        DIR_RIGHT => ("side", false),
        DIR_LEFT if has("left") => ("left", false),
        DIR_LEFT => ("side", true),
        DIR_DOWN if has("down") => ("down", false),
        DIR_UP if has("up") => ("up", false),
        _ => ("side", false),
    }
}

/// One animation facing one way, as the engine plays it.
#[derive(Debug, Clone, PartialEq)]
pub struct Steps {
    pub set: &'static str,
    pub mirror: bool,
    /// Each step: the set's frame and how many ticks it lasts (pingpong's way back included).
    pub steps: Vec<(usize, u8)>,
    /// Once and hold stay on their last step (as idle or walk, once holds).
    pub stops: bool,
}

pub fn steps(s: &Value, anim: u8, dir: u8) -> Option<Steps> {
    let a = &s["animations"][anim_name(s, anim)?];
    let (set, mirror) = set_for(a, dir);
    let fr = a["facings"][set].as_array()?;
    if fr.is_empty() {
        return None;
    }
    let mode = a["loop"].as_str().unwrap_or("loop");
    let order = crate::assets::play_order(fr.len(), mode);
    let steps = order.into_iter().map(|i| (i, fr[i]["duration"].as_u64().unwrap_or(1).clamp(1, 255) as u8)).collect();
    Some(Steps { set, mirror, steps, stops: mode == "once" || mode == "hold" })
}

/// The player: where its hitbox's top-left is, the fraction of a pixel it has yet to move,
/// its animation and facing, and the step it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Walker {
    pub x: i32,
    pub y: i32,
    /// `speed_acc`: the fraction carried from tick to tick.
    pub frac: u8,
    pub anim: u8,
    pub dir: u8,
    pub step: usize,
    /// Ticks left on the step.
    pub timer: u8,
    /// A once or hold animation's last step is over: it stays.
    pub ended: bool,
    /// A platformer's: its speed down (8.8, `A_VY`), the fraction of its y (`A_Y+1`), and
    /// whether it stands on something and is on a ladder.
    pub vy: i16,
    pub yfrac: u8,
    pub ground: bool,
    pub climb: bool,
    /// A fixed jump's (`plat_jump`): bit 7 while it jumps, and the way it keeps.
    pub kept: u8,
    /// The pad last tick, for the buttons newly pressed (`pad`).
    pub last: u8,
}

/// What the walker shows: the animation's name, the set, the frame in it, and mirrored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub anim: String,
    pub set: &'static str,
    pub frame: usize,
    pub mirror: bool,
}

impl Walker {
    /// Standing (idle) at x, y facing `dir`, from its first step, as a scene starts.
    pub fn new(s: &Value, x: i32, y: i32, dir: u8) -> Walker {
        let mut w = Walker { x, y, frac: 0, anim: IDLE, dir, step: 0, timer: 1, ended: false, vy: 0, yfrac: 0, ground: false, climb: false, kept: 0, last: 0 };
        w.restart(s);
        w
    }

    fn restart(&mut self, s: &Value) {
        self.step = 0;
        self.ended = false;
        self.timer = steps(s, self.anim, self.dir).map_or(1, |st| st.steps[0].1);
    }

    /// `set_anim`: a new animation or facing starts from its first step.
    fn set_anim(&mut self, s: &Value, anim: u8, dir: u8) {
        if (anim, dir) != (self.anim, self.dir) {
            self.anim = anim;
            self.dir = dir;
            self.restart(s);
        }
    }

    /// One tick with the pad held so (`move_player`, then `animate`), `speed` pixels a tick
    /// in 8.8, with a `hw` x `hh` hitbox in `world`. Top-down: it faces the last way the pad
    /// holds, walks or stands, and moves a pixel at a time, kept in the scene and out of solid
    /// cells. A shmup's player moves so but keeps its facing. A platformer's walks left and
    /// right, jumps with A, falls, lands on one-way cells and ladder tops, and climbs ladders
    /// (`move_platform`, `fall`).
    pub fn tick(&mut self, s: &Value, pad: u8, speed: u16, world: &World, hitbox: (i32, i32)) {
        let new = pad & !self.last;
        self.last = pad;
        match world.moves {
            Moves::Platformer { gravity, jump_vy, max_fall, run, fixed } => {
                // Running: the run speed while its button is held.
                let run = if pad & RUN != 0 { run } else { 0 };
                self.platform(s, pad, new, (speed, run), world, hitbox, (gravity, jump_vy, max_fall, fixed))
            }
            moves => self.top_down(s, pad, speed, world, hitbox, moves == Moves::Shmup),
        }
        self.animate(s);
    }

    fn top_down(&mut self, s: &Value, pad: u8, speed: u16, world: &World, hitbox: (i32, i32), shmup: bool) {
        let pad = pad & 0x0F;
        if pad == 0 {
            self.set_anim(s, IDLE, self.dir);
            return;
        }
        let mut dir = self.dir;
        if !shmup {
            for (bit, d) in [(UP, DIR_UP), (DOWN, DIR_DOWN), (LEFT, DIR_LEFT), (RIGHT, DIR_RIGHT)] {
                if pad & bit != 0 {
                    dir = d;
                }
            }
        }
        self.set_anim(s, WALK, dir);
        for _ in 0..self.steps(speed) {
            for (bit, dx, dy) in [(RIGHT, 1, 0), (LEFT, -1, 0), (DOWN, 0, 1), (UP, 0, -1)] {
                if pad & bit != 0 {
                    self.try_move(dx, dy, world, hitbox);
                }
            }
        }
    }

    /// `player_steps`: whole pixels this tick, the fraction carried.
    fn steps(&mut self, speed: u16) -> u16 {
        let sum = self.frac as u16 + (speed & 0xFF);
        self.frac = sum as u8;
        (speed >> 8) + (sum >> 8)
    }

    /// `try_move`: a pixel's move, if the hitbox there is open. Whether it moved.
    fn try_move(&mut self, dx: i32, dy: i32, world: &World, (hw, hh): (i32, i32)) -> bool {
        let (nx, ny) = (self.x + dx, self.y + dy);
        if world.open(nx, ny, hw, hh) {
            (self.x, self.y) = (nx, ny);
            true
        } else {
            false
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// `speed`: the player's speed and, while it runs, the run speed (else 0).
    /// `fixed`: a jump keeps the way it started until it lands (`JUMP_FIXED`).
    fn platform(&mut self, s: &Value, pad: u8, new: u8, (speed, run): (u16, u16), world: &World, hitbox: (i32, i32), (gravity, jump_vy, max_fall, fixed): (i32, i32, i32, bool)) {
        let mut jump = false;
        if self.climb {
            if new & A != 0 {
                self.climb = false;
                jump = true;
            }
        } else {
            let mut onto = false;
            if pad & (UP | DOWN) != 0 && self.ladder_in(pad & DOWN != 0, world, hitbox) {
                // Onto a ladder.
                self.climb = true;
                self.yfrac = 0;
                self.ground = false;
                self.vy = 0;
                onto = true;
            }
            jump = !onto && new & A != 0 && self.ground;
            // Down and A on a one-way cell: a pixel down into it, and it falls.
            if jump && pad & DOWN != 0 && self.land_hit(world, hitbox) {
                jump = false;
                if self.try_move(0, 1, world, hitbox) {
                    self.ground = false;
                }
            }
        }
        if jump {
            self.vy = jump_vy as i16;
            self.ground = false;
            self.yfrac = 0;
            if fixed {
                self.kept = 0x80 | pad & (LEFT | RIGHT);
            }
        }
        // Left and Right walk, and on a ladder Up and Down climb. A fixed jump goes the way
        // it started (none off a ledge).
        let dirs = if fixed && !self.climb && !self.ground {
            self.kept & (LEFT | RIGHT)
        } else {
            if fixed {
                self.kept = 0;
            }
            pad & if self.climb { 0x0F } else { LEFT | RIGHT }
        };
        if dirs != 0 {
            // A ladder is climbed at the player's speed, never run.
            let n = self.steps(if run != 0 && !self.climb { run } else { speed });
            if n > 0 {
                for _ in 0..n {
                    // A wall stops a fixed jump's way across.
                    if dirs & RIGHT != 0 && !self.try_move(1, 0, world, hitbox) && fixed {
                        self.kept &= 0x80;
                    }
                    if dirs & LEFT != 0 && !self.try_move(-1, 0, world, hitbox) && fixed {
                        self.kept &= 0x80;
                    }
                    if self.climb {
                        if dirs & UP != 0 {
                            self.try_move(0, -1, world, hitbox);
                        }
                        // Solid ground below: off the ladder.
                        if dirs & DOWN != 0 && !self.try_move(0, 1, world, hitbox) {
                            self.climb = false;
                        }
                    }
                }
                if self.climb {
                    self.climb = self.ladder_in(true, world, hitbox);
                }
            }
        }
        self.fall(if fixed { pad | A } else { pad }, world, hitbox, gravity, max_fall);
        // Facing left or right, the way it moves; climbing faces up.
        let mut dir = self.dir;
        if dirs & RIGHT != 0 {
            dir = DIR_RIGHT;
        }
        if dirs & LEFT != 0 {
            dir = DIR_LEFT;
        }
        if self.climb {
            self.set_anim(s, CLIMB, DIR_UP);
            return;
        }
        if dir < DIR_RIGHT {
            dir = DIR_RIGHT;
        }
        let anim = if !self.ground {
            if self.kept & 0x80 != 0 {
                ROLL
            } else if self.vy < 0 {
                JUMP
            } else {
                FALL
            }
        } else if pad & (LEFT | RIGHT) != 0 {
            if run != 0 { RUN_ANIM } else { WALK }
        } else {
            IDLE
        };
        self.set_anim(s, anim, dir);
    }

    /// `fall`: gravity, unless it climbs.
    fn fall(&mut self, pad: u8, world: &World, hitbox: (i32, i32), gravity: i32, max_fall: i32) {
        if self.climb {
            return;
        }
        let mut vy = self.vy as i32;
        // Rising without A held: half the speed up.
        if vy < 0 && pad & A == 0 {
            vy >>= 1;
        }
        vy = (vy + gravity) as i16 as i32;
        if vy > max_fall {
            vy = max_fall;
        }
        self.vy = vy as i16;
        // y (8.8, its low byte) and the speed: the pixels to move.
        let low = self.y as u8;
        let t = ((low as u16) << 8 | self.yfrac as u16).wrapping_add(vy as u16);
        self.yfrac = t as u8;
        let d = ((t >> 8) as u8).wrapping_sub(low) as i8;
        let mut stop = false;
        if d < 0 {
            for _ in 0..-(d as i32) {
                if !self.try_move(0, -1, world, hitbox) {
                    stop = true; // its head hit something
                    break;
                }
            }
        } else {
            for _ in 0..d {
                if self.land_hit(world, hitbox) || !self.try_move(0, 1, world, hitbox) {
                    stop = true;
                    break;
                }
            }
        }
        if stop {
            self.vy = 0;
            self.yfrac = 0;
        }
        // On the ground: only when not rising; standing, gravity starts from 0 each tick.
        self.ground = false;
        if self.vy >= 0 && self.on_ground(world, hitbox) {
            self.vy = 0;
            self.yfrac = 0;
            self.ground = true;
        }
    }

    /// `on_ground`: it stands on a solid cell or the scene's bottom, or would land on a
    /// one-way cell or a ladder's top.
    fn on_ground(&self, world: &World, (hw, hh): (i32, i32)) -> bool {
        self.land_hit(world, (hw, hh)) || !world.open(self.x, self.y + 1, hw, hh)
    }

    /// `land_hit`: moving down a pixel, its feet land on a one-way cell or a ladder's top (a
    /// ladder cell with no ladder above). Not while it climbs.
    fn land_hit(&self, world: &World, (hw, hh): (i32, i32)) -> bool {
        let feet = self.y + hh;
        if self.climb || feet & 7 != 0 || feet / 8 >= world.rows as i32 {
            return false;
        }
        let r = feet / 8;
        (self.x / 8..=(self.x + hw - 1) / 8).any(|c| match world.cell(c, r) {
            ONEWAY => true,
            LADDER => r == 0 || world.cell(c, r - 1) != LADDER,
            _ => false,
        })
    }

    /// `ladder_in`: a ladder cell in its centre column, in the rows its hitbox covers (and
    /// with `below`, the row below its feet).
    fn ladder_in(&self, below: bool, world: &World, (hw, hh): (i32, i32)) -> bool {
        let last = if below { self.y + hh } else { self.y + hh - 1 } / 8;
        let c = (self.x + hw / 2) / 8;
        for r in self.y / 8..=last {
            if r >= world.rows as i32 {
                return false;
            }
            if world.cell(c, r) == LADDER {
                return true;
            }
        }
        false
    }

    fn animate(&mut self, s: &Value) {
        if self.ended {
            return;
        }
        self.timer = self.timer.wrapping_sub(1);
        if self.timer != 0 {
            return;
        }
        let Some(st) = steps(s, self.anim, self.dir) else { return };
        let mut next = self.step + 1;
        if next >= st.steps.len() {
            if st.stops {
                self.ended = true;
                return;
            }
            next = 0;
        }
        self.step = next;
        self.timer = st.steps[next].1;
    }

    pub fn shown(&self, s: &Value) -> Option<Shown> {
        let st = steps(s, self.anim, self.dir)?;
        let step = self.step.min(st.steps.len() - 1);
        Some(Shown { anim: anim_name(s, self.anim)?, set: st.set, frame: st.steps[step].0, mirror: st.mirror })
    }
}

/// Where the walker starts (its hitbox's top-left): the hitbox in the middle of the first screen.
pub fn start(s: &Value) -> (i32, i32) {
    let g = |k: &str| s["hitbox"][k].as_i64().unwrap_or(0) as i32;
    (100 - g("w") / 2, 80 - g("h") / 2)
}

/// Where it starts in `world`: the middle of the first screen, or if a wall is there, the
/// nearest place clear of walls (looked for every 4 pixels).
pub fn start_in(s: &Value, world: &World) -> (i32, i32) {
    let g = |k: &str| s["hitbox"][k].as_i64().unwrap_or(0) as i32;
    let (hw, hh) = (g("w"), g("h"));
    let (x0, y0) = start(s);
    if world.open(x0, y0, hw, hh) {
        return (x0, y0);
    }
    let mut best: Option<(i64, (i32, i32))> = None;
    for y in (0..=world.h - hh).step_by(4) {
        for x in (0..=world.w - hw).step_by(4) {
            let d = ((x - x0) as i64).pow(2) + ((y - y0) as i64).pow(2);
            if best.is_none_or(|b| d < b.0) && world.open(x, y, hw, hh) {
                best = Some((d, (x, y)));
            }
        }
    }
    best.map_or((x0, y0), |b| b.1)
}

/// What the sprite walks over in the preview: nothing, a background, or a scene (its
/// background, walls and kind).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Over {
    Plain,
    Background(String),
    Scene(String),
}

impl Over {
    /// The background shown, if any.
    pub fn background(&self, p: &Project) -> Option<String> {
        match self {
            Over::Plain => None,
            Over::Background(b) => Some(b.clone()),
            Over::Scene(sc) => crate::model::scene_by_id(p, sc).and_then(|s| s.scene["background"].as_str().map(str::to_owned)),
        }
    }

    /// The world, for a background `w` x `h` pixels (at least a screen).
    pub fn world(&self, p: &Project, w: i32, h: i32) -> World {
        let (w, h) = (w.max(200), h.max(160));
        match self {
            Over::Scene(sc) => match crate::model::scene_by_id(p, sc) {
                Some(s) => World::of_scene(&s.scene, &p.read_json("project.json").unwrap_or_default(), w, h),
                None => World::plain(w, h),
            },
            _ => World::plain(w, h),
        }
    }
}

/// The cart for walking sprite `id` on the console: a new project's, its one scene showing
/// what it walks `over` (none: the new project's room; a scene's walls and kind, and the
/// game's platformer physics, come with it), the sprite as the player (its first animation as
/// `idle` if it has none; frame events left out) at the game's speed, standing where the
/// preview starts it, facing down.
pub fn cart(p: &Project, id: &str, over: &Over) -> Result<Project, String> {
    use crate::assets::{Kind, find};
    let s = find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    let mut v = s.v.clone();
    let names: Vec<String> = v["animations"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    if names.is_empty() {
        return Err("It has no animations.".into());
    }
    if !names.iter().any(|n| n == "idle") {
        let o = v["animations"].as_object_mut().unwrap();
        let first = o.remove(&names[0]).unwrap();
        o.insert("idle".into(), first);
    }
    for a in v["animations"].as_object_mut().unwrap().values_mut() {
        if let Some(a) = a.as_object_mut() {
            a.remove("then");
            if a.get("loop").and_then(Value::as_str) == Some("once") {
                a.insert("loop".into(), "hold".into());
            }
        }
        for set in a["facings"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
            for f in set.as_array_mut().into_iter().flatten() {
                if let Some(f) = f.as_object_mut() {
                    f.remove("events");
                }
            }
        }
    }
    let source = v["source"].as_str().unwrap_or("").to_owned();
    let pj = p.read_json("project.json").unwrap_or_default();
    let speed = if pj["player"]["speed"].is_null() { Value::from(1) } else { pj["player"]["speed"].clone() };
    let mut q = crate::template::blank_project("Sprite").with_json(&s.path, &v).with_file(&source, p.files.get(&source).map(|d| d.to_vec()));
    let mut bg_id = "bg_room".to_owned();
    let mut size = (200, 160);
    if let Some(b) = over.background(p) {
        let b = find(p, Kind::Background, &b).ok_or("The background is gone.")?;
        let mut bv = b.v.clone();
        if let Some(o) = bv.as_object_mut() {
            o.remove("animatedAreas");
        }
        let src = bv["source"].as_str().unwrap_or("").to_owned();
        let pens = crate::images::convert_pens(p, &bv)?;
        size = (pens.w as i32, pens.h as i32);
        q = q.with_json(&b.path, &bv).with_file(&src, p.files.get(&src).map(|d| d.to_vec()));
        bg_id = b.id().to_owned();
    }
    let scene = match over {
        Over::Scene(sc) => Some(crate::model::scene_by_id(p, sc).ok_or("The scene is gone.")?.scene.clone()),
        _ => None,
    };
    // project.json's start is the origin.
    let (x, y) = start_in(&v, &over.world(p, size.0, size.1));
    let (x, y) = (x - v["hitbox"]["x"].as_i64().unwrap_or(0) as i32, y - v["hitbox"]["y"].as_i64().unwrap_or(0) as i32);
    q = crate::model::update_project_json(&q, |j| {
        j["player"]["sprite"] = id.into();
        j["player"]["speed"] = speed.clone();
        if !pj["player"]["platform"].is_null() {
            j["player"]["platform"] = pj["player"]["platform"].clone();
        }
        j["start"] = serde_json::json!({ "scene": "sc_start", "x": x, "y": y, "direction": "down" });
    });
    Ok(crate::model::update_scene(&q, "sc_start", |sc| {
        sc["background"] = bg_id.clone().into();
        match &scene {
            Some(from) => {
                sc["type"] = from["type"].clone();
                sc["collision"] = from["collision"].clone();
                if let Some(o) = sc.as_object_mut() {
                    o.retain(|_, v| !v.is_null());
                }
            }
            None => {
                if let Some(o) = sc.as_object_mut() {
                    o.remove("collision");
                }
            }
        }
    }))
}

/// The pad bits for the arrow keys held now, Space for A and Shift for the run button.
pub fn pad_of(i: &egui::InputState) -> u8 {
    use egui::Key;
    let run = if i.modifiers.shift { RUN } else { 0 };
    [(Key::ArrowUp, UP), (Key::ArrowDown, DOWN), (Key::ArrowLeft, LEFT), (Key::ArrowRight, RIGHT), (Key::Space, A)]
        .into_iter()
        .filter(|(k, _)| i.key_down(*k))
        .fold(run, |m, (_, b)| m | b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sprite() -> Value {
        let f = |x: u64, d: u64| json!({ "rect": { "x": x, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 7 }, "duration": d });
        json!({ "hitbox": { "x": -4, "y": -6, "w": 8, "h": 6 }, "animations": {
            "idle": { "facings": { "down": [f(0, 255)], "up": [f(8, 255)], "side": [f(16, 255)] } },
            "walk": { "facings": { "down": [f(0, 2), f(8, 3)], "up": [f(8, 2), f(16, 2)], "side": [f(16, 2), f(24, 2), f(32, 2)] }, "loop": "pingpong" },
        } })
    }

    /// Facing follows the last way the pad holds (right over left, left and right over up and
    /// down); walk while held, idle after, in the same facing; left mirrors the side frames.
    #[test]
    fn it_walks_and_faces_as_the_engine_says() {
        let s = sprite();
        let mut w = Walker::new(&s, 50, 50, DIR_DOWN);
        let go = |w: &mut Walker, pad, n| {
            for _ in 0..n {
                w.tick(&s, pad, 0x0180, &World::plain(200, 160), (8, 6));
            }
        };
        go(&mut w, UP | LEFT, 1);
        assert_eq!((w.anim, w.dir), (WALK, DIR_LEFT));
        assert_eq!(w.shown(&s).unwrap(), Shown { anim: "walk".into(), set: "side", frame: 0, mirror: true });
        go(&mut w, LEFT | RIGHT, 1);
        assert_eq!(w.dir, DIR_RIGHT);
        go(&mut w, DOWN | UP, 1);
        assert_eq!(w.dir, DIR_DOWN);
        go(&mut w, 0, 1);
        assert_eq!((w.anim, w.dir), (IDLE, DIR_DOWN));
        // 1.5 pixels a tick: 3 pixels in 2 ticks.
        let (x, y) = (w.x, w.y);
        go(&mut w, RIGHT, 2);
        assert_eq!((w.x - x, w.y), (3, y));
        // The pingpong walk: frames 0 1 2 1 0 ..., two ticks each, from the first as it turns.
        go(&mut w, DOWN, 1);
        go(&mut w, RIGHT, 1);
        let mut seen = vec![];
        for _ in 0..10 {
            seen.push(w.shown(&s).unwrap().frame);
            go(&mut w, RIGHT, 1);
        }
        // (The turn's tick already counted one of the first frame's two.)
        assert_eq!(seen, [0, 1, 1, 2, 2, 1, 1, 0, 0, 1]);
        // Kept inside the scene.
        go(&mut w, LEFT | UP, 200);
        assert_eq!((w.x, w.y), (0, 0));
        go(&mut w, RIGHT | DOWN, 300);
        assert_eq!((w.x, w.y), (192, 154));
    }

    /// The engine and the walker, tick by tick, with the D-pad held in turn every way and
    /// two ways at once, at 1.5 pixels a tick, a pingpong walk with uneven steps and a left
    /// facing of its own, into the scene's edges: the same animation, facing, step, ticks
    /// left on it, mirroring, position and fraction every tick. The engine runs the console
    /// cart (`cart`), which builds with a background chosen and without.
    #[test]
    fn it_walks_as_the_engine_does() {
        use crate::play::{BiosChoice, Console};
        use crate::sprites::{NewKind, make_left, new_sprite};
        let p = crate::template::blank_project("T");
        let (p, id) = new_sprite(&p, "Walker", 16, 16, NewKind::Character, true).unwrap();
        let p = make_left(&p, &id, "walk").unwrap();
        let p = crate::assets::update(&p, crate::assets::Kind::Sprite, &id, |s| {
            s["animations"]["walk"]["loop"] = "pingpong".into();
            for (set, d) in [("down", [3, 5, 2, 7]), ("side", [4, 4, 6, 2]), ("left", [2, 9, 3, 3]), ("up", [5, 1, 5, 1])] {
                for (k, f) in s["animations"]["walk"]["facings"][set].as_array_mut().unwrap().iter_mut().enumerate() {
                    f["duration"] = d[k].into();
                }
            }
        });
        let p = crate::model::update_project_json(&p, |j| j["player"]["speed"] = 1.5.into());
        let q = cart(&p, &id, &Over::Background("bg_room".into())).unwrap();
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let q = cart(&p, &id, &Over::Plain).unwrap();
        let b = gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let s = crate::assets::find(&q, crate::assets::Kind::Sprite, &id).unwrap().v;
        let sym = |n: &str| crate::play::symbol(&b.sym, n).unwrap();
        let (pad, acc, ticks) = (sym("pad"), sym("speed_acc"), sym("tick_count"));
        let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
        while !c.launched() {
            c.launch_step();
        }
        const A: u16 = 0xE100;
        let ram = |c: &Console| {
            let k = |o: u16| c.sys.peek(A + o);
            Walker {
                x: k(2) as i32 + 256 * k(0x800 + 25) as i32,
                y: k(4) as i32 + 256 * k(0x800 + 26) as i32,
                frac: c.sys.peek(acc),
                anim: k(14),
                dir: k(15),
                step: k(16) as usize,
                timer: k(17),
                ended: k(0x800 + 1) != 0,
                vy: i16::from_be_bytes([k(0x808), k(0x809)]),
                yfrac: k(5),
                ground: k(0x800 + 10) != 0,
                climb: k(0x800 + 11) != 0,
                kept: 0,
                last: c.sys.peek(pad),
            }
        };
        let tick = |c: &Console| u16::from_be_bytes([c.sys.peek(ticks), c.sys.peek(ticks + 1)]);
        let mut last = tick(&c);
        while tick(&c) == last {
            c.frame();
        }
        last = tick(&c);
        let hb = (s["hitbox"]["w"].as_i64().unwrap() as i32, s["hitbox"]["h"].as_i64().unwrap() as i32);
        let mut w = ram(&c);
        assert_eq!((w.x, w.y), start(&s), "it starts in the middle");
        let speed = 0x180;
        use gc_core::button as b_;
        let script: [(u16, usize); 12] = [
            (b_::RIGHT, 40),
            (b_::RIGHT | b_::UP, 17),
            (b_::UP, 23),
            (0, 9),
            (b_::LEFT, 31),
            (b_::LEFT | b_::DOWN, 12),
            (b_::DOWN, 45),
            (0, 4),
            (b_::LEFT | b_::RIGHT, 6),
            (b_::UP, 200),
            (b_::LEFT, 150),
            (b_::DOWN | b_::RIGHT, 300),
        ];
        let mut walked = 0;
        for (buttons, frames) in script {
            for _ in 0..frames {
                c.sys.input_mut().buttons = buttons;
                c.frame();
                let now = tick(&c);
                let n = now.wrapping_sub(last);
                // Now and then the engine catches up with two ticks in a frame, both with
                // the buttons held through it.
                assert!(n <= 2, "at most two ticks a frame: {n} at {now}");
                last = now;
                if n > 0 {
                    let held = c.sys.peek(pad);
                    walked += n as usize * (held & 0x0F != 0) as usize;
                    for _ in 0..n {
                        w.tick(&s, held, speed, &World::plain(200, 160), hb);
                    }
                    let e = ram(&c);
                    assert_eq!(w, e, "tick {now}, pad {held:04b}");
                    assert_eq!(w.shown(&s).unwrap().mirror, c.sys.peek(A + 0x800 + 31) != 0, "tick {now}: mirroring");
                }
            }
        }
        assert!(walked > 700, "the pad was seen: {walked} ticks walking");
        assert_eq!((w.x, w.y), (200 - hb.0, 160 - hb.1), "in the bottom-right corner");
    }

    /// The engine and the walker in a platformer, tick by tick: falling onto the floor,
    /// walking into a wall, a tapped jump and a held one, a jump under a low ceiling (the head
    /// hits it), onto a ladder, up it and onto its top, down it to the floor, jumping off it,
    /// up through a one-way platform to land on it, Down and A through it again, and running
    /// with B. The same state every tick, and every animation seen (the sprite has no fall
    /// animation: it falls with its jump one; nor a run one: it runs with its walk one).
    #[test]
    fn it_jumps_falls_and_climbs_as_the_engine_does() {
        jumps_beside_the_engine(false);
    }

    /// The same with `jump: "fixed"`: every jump as high, rolling (with the jump animation,
    /// having no roll one), keeping the way it started; and two more: a jump to the right with
    /// Right let go keeps going right, and one straight up doesn't steer.
    #[test]
    fn a_fixed_jump_keeps_its_way_as_the_engine_does() {
        jumps_beside_the_engine(true);
    }

    fn jumps_beside_the_engine(fixed: bool) {
        use crate::play::{BiosChoice, Console};
        use crate::sprites::{NewKind, new_sprite};
        let p = crate::template::blank_project("T");
        let (p, id) = new_sprite(&p, "Walker", 16, 16, NewKind::Character, true).unwrap();
        let p = crate::assets::update(&p, crate::assets::Kind::Sprite, &id, |s| {
            for (name, d) in [("jump", [3, 2, 4, 2]), ("climb", [5, 4, 5, 4])] {
                let mut a = s["animations"]["walk"].clone();
                for set in a["facings"].as_object_mut().unwrap().values_mut() {
                    for (k, f) in set.as_array_mut().unwrap().iter_mut().enumerate() {
                        f["duration"] = d[k % 4].into();
                    }
                }
                s["animations"][name] = a;
            }
        });
        let p = crate::model::update_project_json(&p, |j| {
            j["player"]["speed"] = 1.25.into();
            j["player"]["platform"] = json!({ "jumpHeight": 70, "gravity": 0.25, "maxFall": 4, "runButton": "b", "runSpeed": 2.5 });
            if fixed {
                j["player"]["platform"]["jump"] = "fixed".into();
            }
        });
        let rows = [
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            ".........................",
            "..............------.....",
            ".....#####...........H...",
            ".....................H...",
            ".....................H...",
            ".....................H...",
            "..#..................H...",
            "..#..................H...",
            "..#..................H...",
            "#########################",
            "#########################",
        ];
        let p = crate::model::update_scene(&p, "sc_start", |sc| {
            sc["type"] = "platformer".into();
            sc["collision"] = json!(rows);
        });
        let q = cart(&p, &id, &Over::Scene("sc_start".into())).unwrap();
        let b = gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let s = crate::assets::find(&q, crate::assets::Kind::Sprite, &id).unwrap().v;
        let world = Over::Scene("sc_start".into()).world(&q, 200, 160);
        assert!(matches!(world.moves, Moves::Platformer { .. }));
        let sym = |n: &str| crate::play::symbol(&b.sym, n).unwrap();
        let (pad, pad2, acc, ticks) = (sym("pad"), sym("pad2"), sym("speed_acc"), sym("tick_count"));
        // The engine's pad as the walker reads it: B (pad2's bit 0) is the run button.
        let pad_of = |c: &Console| c.sys.peek(pad) | if c.sys.peek(pad2) & 1 != 0 { RUN } else { 0 };
        let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
        while !c.launched() {
            c.launch_step();
        }
        const AC: u16 = 0xE100;
        // The engine numbers the project's named animations (climb, fall, jump, roll, run) from
        // 2, as the build's ANIM_ constants say.
        let engine_anim = |name: &str| b.source.lines().find_map(|l| l.strip_prefix(&format!("ANIM_{name} = "))?.parse::<u8>().ok());
        let anims: Vec<(u8, u8)> =
            [(CLIMB, "CLIMB"), (FALL, "FALL"), (JUMP, "JUMP"), (ROLL, "ROLL"), (RUN_ANIM, "RUN")].iter().filter_map(|&(a, n)| Some((engine_anim(n)?, a))).collect();
        assert_eq!(anims.len(), if fixed { 5 } else { 4 });
        let plat_jump = sym("plat_jump");
        let ram = |c: &Console| {
            let k = |o: u16| c.sys.peek(AC + o);
            Walker {
                x: k(2) as i32 + 256 * k(0x800 + 25) as i32,
                y: k(4) as i32 + 256 * k(0x800 + 26) as i32,
                frac: c.sys.peek(acc),
                anim: anims.iter().find(|(e, _)| *e == k(14)).map_or(k(14), |&(_, a)| a),
                dir: k(15),
                step: k(16) as usize,
                timer: k(17),
                ended: k(0x800 + 1) != 0,
                vy: i16::from_be_bytes([k(0x808), k(0x809)]),
                yfrac: k(5),
                ground: k(0x800 + 10) != 0,
                climb: k(0x800 + 11) != 0,
                kept: c.sys.peek(plat_jump),
                last: pad_of(c),
            }
        };
        let tick = |c: &Console| u16::from_be_bytes([c.sys.peek(ticks), c.sys.peek(ticks + 1)]);
        let mut last = tick(&c);
        while tick(&c) == last {
            c.frame();
        }
        last = tick(&c);
        let hb = (s["hitbox"]["w"].as_i64().unwrap() as i32, s["hitbox"]["h"].as_i64().unwrap() as i32);
        let mut w = ram(&c);
        // (The game has run a few ticks as it launched: it may have fallen already.)
        assert_eq!(w.x, start_in(&s, &world).0, "it starts where the preview starts it");
        let speed = 0x140;
        use gc_core::button as b_;
        let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
        let head_hit = std::cell::Cell::new(false);
        // Hold `buttons` for `frames` frames, or until `done` (then stop).
        let mut run = |c: &mut Console, w: &mut Walker, buttons: u16, frames: usize, done: &dyn Fn(&Walker) -> bool| {
            for _ in 0..frames {
                if done(w) {
                    return true;
                }
                c.sys.input_mut().buttons = buttons;
                c.frame();
                let now = tick(c);
                let n = now.wrapping_sub(last);
                assert!(n <= 2, "at most two ticks a frame: {n} at {now}");
                last = now;
                for _ in 0..n {
                    let rising = w.vy < 0;
                    w.tick(&s, pad_of(c), speed, &world, hb);
                    head_hit.set(head_hit.get() || (rising && w.vy == 0 && !w.ground));
                    seen.borrow_mut().insert(w.anim);
                }
                if n > 0 {
                    assert_eq!(*w, ram(c), "tick {now}, buttons {buttons:04x}");
                }
            }
            done(w)
        };
        let never = |_: &Walker| false;
        assert!(run(&mut c, &mut w, 0, 120, &|w| w.ground), "it falls onto the floor");
        run(&mut c, &mut w, b_::LEFT, 90, &never);
        assert_eq!(w.x, 24, "stopped by the wall");
        run(&mut c, &mut w, b_::A, 1, &never);
        run(&mut c, &mut w, 0, 40, &never);
        run(&mut c, &mut w, b_::A, 50, &never);
        run(&mut c, &mut w, 0, 30, &never);
        // Under the low block (x 40 to 79), and jump.
        run(&mut c, &mut w, b_::RIGHT, 200, &|w| w.x >= 50);
        run(&mut c, &mut w, b_::A, 40, &never);
        run(&mut c, &mut w, 0, 60, &|w| w.ground);
        assert!(head_hit.get(), "the head hit the low block");
        assert!(run(&mut c, &mut w, b_::RIGHT | b_::UP, 300, &|w| w.climb), "onto the ladder");
        assert!(run(&mut c, &mut w, b_::UP, 300, &|w| !w.climb), "off the top");
        assert!(run(&mut c, &mut w, 0, 60, &|w| w.ground), "standing on the ladder's top");
        assert_eq!(w.y + hb.1, 88);
        assert!(run(&mut c, &mut w, b_::DOWN, 30, &|w| w.climb), "down onto it");
        assert!(run(&mut c, &mut w, b_::DOWN, 300, &|w| !w.climb), "down to the floor");
        assert_eq!(w.y + hb.1, 144);
        assert!(run(&mut c, &mut w, b_::UP, 30, &|w| w.climb));
        run(&mut c, &mut w, b_::UP, 15, &never);
        run(&mut c, &mut w, b_::A, 1, &never);
        assert!(!w.climb, "jumped off the ladder");
        run(&mut c, &mut w, 0, 90, &|w| w.ground);
        // Under the one-way platform (x 112 to 159), up through it and onto it.
        run(&mut c, &mut w, b_::LEFT, 200, &|w| w.x <= 130);
        run(&mut c, &mut w, b_::A, 60, &never);
        run(&mut c, &mut w, 0, 90, &|w| w.ground);
        assert_eq!((w.y + hb.1, w.ground), (80, true), "standing on the one-way platform");
        // Down and A: through it to the floor.
        run(&mut c, &mut w, b_::DOWN, 3, &never);
        run(&mut c, &mut w, b_::DOWN | b_::A, 2, &never);
        assert!(!w.ground && w.y + hb.1 > 80, "dropping through");
        assert!(run(&mut c, &mut w, 0, 90, &|w| w.ground));
        assert_eq!(w.y + hb.1, 144, "on the floor");
        // Running with B, then a running jump.
        let x = w.x;
        run(&mut c, &mut w, b_::LEFT | b_::B, 10, &never);
        assert!(x - w.x >= 20, "running: {x} to {}", w.x);
        run(&mut c, &mut w, b_::LEFT | b_::B | b_::A, 10, &never);
        run(&mut c, &mut w, b_::LEFT | b_::B, 90, &|w| w.ground);
        if fixed {
            // Right and A, then Right let go: it keeps going right until it lands.
            let x = w.x;
            run(&mut c, &mut w, b_::RIGHT | b_::A, 1, &never);
            assert!(run(&mut c, &mut w, 0, 120, &|w| w.ground));
            assert!(w.x - x >= 10, "kept going right: {x} to {}", w.x);
            // Straight up, Right held in the air: it doesn't steer.
            let x = w.x;
            run(&mut c, &mut w, b_::A, 1, &never);
            assert!(run(&mut c, &mut w, b_::RIGHT, 120, &|w| w.ground));
            assert!(w.x - x <= 2, "no steering: {x} to {}", w.x);
            assert_eq!(*seen.borrow(), [IDLE, WALK, FALL, CLIMB, RUN_ANIM, ROLL].into(), "every animation");
            assert_eq!(anim_name(&s, ROLL).as_deref(), Some("jump"));
        } else {
            assert_eq!(*seen.borrow(), [IDLE, WALK, JUMP, FALL, CLIMB, RUN_ANIM].into(), "every animation");
        }
        assert_eq!(anim_name(&s, RUN_ANIM).as_deref(), Some("walk"));
        // It fell with the jump animation, having no fall one.
        assert_eq!(anim_name(&s, FALL).as_deref(), Some("jump"));
    }
    /// A scene's walls and kind: solid cells stop a top-down walker (one-way and ladder
    /// cells don't), a shmup's player keeps its facing, and the platformer's physics are the
    /// compiler's (its jump speed from the jump height).
    #[test]
    fn walls_stop_it_and_shmups_keep_their_facing() {
        let s = sprite();
        let scene = json!({ "type": "topdown", "collision": ["..........", "....#.....", "....-H...."] });
        let world = World::of_scene(&scene, &json!({}), 200, 160);
        assert_eq!((world.cols, world.rows, world.cell(4, 1), world.cell(4, 2), world.cell(5, 2), world.cell(40, 0)), (10, 3, SOLID, ONEWAY, LADDER, 0));
        // Its 8x6 hitbox at x 20, y 8: right into the wall at x 32.
        let mut w = Walker::new(&s, 20, 8, DIR_DOWN);
        for _ in 0..20 {
            w.tick(&s, RIGHT, 0x100, &world, (8, 6));
        }
        assert_eq!((w.x, w.y), (24, 8), "stopped by the wall");
        // Below the wall, over the one-way and ladder cells: walked through.
        let mut w = Walker::new(&s, 20, 17, DIR_DOWN);
        for _ in 0..20 {
            w.tick(&s, RIGHT, 0x100, &world, (8, 6));
        }
        assert_eq!(w.x, 40);
        let shmup = World { moves: Moves::Shmup, ..World::plain(200, 160) };
        let mut w = Walker::new(&s, 50, 50, DIR_UP);
        w.tick(&s, LEFT, 0x100, &shmup, (8, 6));
        assert_eq!((w.anim, w.dir, w.x), (WALK, DIR_UP, 49), "a shmup's player keeps facing up");
        let pl = World::of_scene(&json!({ "type": "platformer" }), &json!({ "player": { "platform": { "jumpHeight": 40, "gravity": 0.5 } } }), 200, 160);
        let want = gc_studio::project::Platform { jump_height: 40, gravity: 128, max_fall: 0x400, ..Default::default() };
        assert_eq!(pl.moves, Moves::Platformer { gravity: 128, jump_vy: -(want.jump_speed() as i32), max_fall: 0x400, run: 0, fixed: false });
    }
}
