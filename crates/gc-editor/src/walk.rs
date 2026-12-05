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

/// The animations the engine gives a player as it moves (`ANIM_IDLE`, `ANIM_WALK`).
pub const IDLE: u8 = 0;
pub const WALK: u8 = 1;

/// The sprite's animation the engine numbers `anim`: idle is `idle` (the player's), walk is
/// `walk`, or idle if it has none. A sprite without `idle` stands with its first.
pub fn anim_name(s: &Value, anim: u8) -> Option<String> {
    let names: Vec<&String> = s["animations"].as_object()?.keys().collect();
    let idle = names.iter().find(|n| **n == "idle").or(names.first())?.to_string();
    if anim == WALK && names.iter().any(|n| *n == "walk") {
        return Some("walk".into());
    }
    Some(idle)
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
        let mut w = Walker { x, y, frac: 0, anim: IDLE, dir, step: 0, timer: 1, ended: false };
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

    /// One tick with the pad held so: `move_player` (facing, idle or walk, `speed` pixels
    /// a tick in 8.8, kept inside the scene's `w` x `h` with a `hw` x `hh` hitbox), then
    /// `animate`.
    pub fn tick(&mut self, s: &Value, pad: u8, speed: u16, scene: (i32, i32), hitbox: (i32, i32)) {
        let pad = pad & 0x0F;
        if pad == 0 {
            self.set_anim(s, IDLE, self.dir);
        } else {
            let mut dir = self.dir;
            for (bit, d) in [(UP, DIR_UP), (DOWN, DIR_DOWN), (LEFT, DIR_LEFT), (RIGHT, DIR_RIGHT)] {
                if pad & bit != 0 {
                    dir = d;
                }
            }
            self.set_anim(s, WALK, dir);
            // player_steps: whole pixels this tick, the fraction carried.
            let sum = self.frac as u16 + (speed & 0xFF);
            self.frac = sum as u8;
            let n = (speed >> 8) + (sum >> 8);
            for _ in 0..n {
                for (bit, dx, dy) in [(RIGHT, 1, 0), (LEFT, -1, 0), (DOWN, 0, 1), (UP, 0, -1)] {
                    if pad & bit != 0 {
                        let (nx, ny) = (self.x + dx, self.y + dy);
                        // box_in_scene
                        if nx >= 0 && ny >= 0 && nx <= scene.0 - hitbox.0 && ny <= scene.1 - hitbox.1 {
                            (self.x, self.y) = (nx, ny);
                        }
                    }
                }
            }
        }
        self.animate(s);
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

/// The cart for walking sprite `id` on the console: a new project's, its one scene showing
/// `background` (none: the new project's room) with no walls, the sprite as the player (its
/// first animation as `idle` if it has none; frame events left out) at the game's speed,
/// standing in the middle of the first screen facing down.
pub fn cart(p: &Project, id: &str, background: Option<&str>) -> Result<Project, String> {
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
    let speed = p.read_json("project.json").map(|j| j["player"]["speed"].clone()).unwrap_or(Value::from(1));
    // project.json's start is the origin.
    let (x, y) = start(&v);
    let (x, y) = (x - v["hitbox"]["x"].as_i64().unwrap_or(0) as i32, y - v["hitbox"]["y"].as_i64().unwrap_or(0) as i32);
    let mut q = crate::template::blank_project("Sprite").with_json(&s.path, &v).with_file(&source, p.files.get(&source).map(|d| d.to_vec()));
    let mut bg_id = "bg_room".to_owned();
    if let Some(b) = background {
        let b = find(p, Kind::Background, b).ok_or("The background is gone.")?;
        let mut bv = b.v.clone();
        if let Some(o) = bv.as_object_mut() {
            o.remove("animatedAreas");
        }
        let src = bv["source"].as_str().unwrap_or("").to_owned();
        q = q.with_json(&b.path, &bv).with_file(&src, p.files.get(&src).map(|d| d.to_vec()));
        bg_id = b.id().to_owned();
    }
    q = crate::model::update_project_json(&q, |j| {
        j["player"]["sprite"] = id.into();
        j["player"]["speed"] = speed.clone();
        j["start"] = serde_json::json!({ "scene": "sc_start", "x": x, "y": y, "direction": "down" });
    });
    Ok(crate::model::update_scene(&q, "sc_start", |sc| {
        sc["background"] = bg_id.clone().into();
        if let Some(o) = sc.as_object_mut() {
            o.remove("collision");
        }
    }))
}

/// The pad bits for the arrow keys held now.
pub fn pad_of(i: &egui::InputState) -> u8 {
    use egui::Key;
    [(Key::ArrowUp, UP), (Key::ArrowDown, DOWN), (Key::ArrowLeft, LEFT), (Key::ArrowRight, RIGHT)]
        .into_iter()
        .filter(|(k, _)| i.key_down(*k))
        .fold(0, |m, (_, b)| m | b)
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
                w.tick(&s, pad, 0x0180, (200, 160), (8, 6));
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
        let q = cart(&p, &id, Some("bg_room")).unwrap();
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let q = cart(&p, &id, None).unwrap();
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
                        w.tick(&s, held, speed, (200, 160), hb);
                    }
                    let e = ram(&c);
                    assert_eq!(w, e, "tick {now}, pad {held:04b}");
                    assert_eq!(w.shown(&s).unwrap().mirror, c.sys.peek(A + 19) != 0, "tick {now}: mirroring");
                }
            }
        }
        assert!(walked > 700, "the pad was seen: {walked} ticks walking");
        assert_eq!((w.x, w.y), (200 - hb.0, 160 - hb.1), "in the bottom-right corner");
    }

}
