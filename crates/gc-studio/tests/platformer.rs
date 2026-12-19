//! Platformer scenes (phase 7, milestone 1): gravity, jumping, one-way cells, ladders, the
//! jump, fall and climb animations, and talking with B; dropping through one-way cells and
//! running (phase 12, milestone 2). Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::project::Platform;
use gc_studio::{Build, MemFiles, build};

const PLAYER: u16 = 0xE100;
const X: u16 = PLAYER + 2;
const Y: u16 = PLAYER + 4;
const ANIM: u16 = PLAYER + 14;
const DIR: u16 = PLAYER + 15;
const VY: u16 = PLAYER + 0x808;
const GROUND: u16 = PLAYER + 0x80A;
const CLIMB: u16 = PLAYER + 0x80B;

/// The level, 8x8 cells. The player is an 8x8 box whose origin is its top-left, so standing
/// on the floor (row 19, from y 152) puts it at y 144.
/// - a one-way platform on row 16 (y 128), columns 2-8 (x 16-71);
/// - a ladder in column 15 (x 120-127), rows 10-18 (y 80-151);
/// - a solid ceiling on row 14 (y 112-119), columns 19-22 (x 152-183).
fn level() -> Vec<String> {
    let mut rows = vec![vec![b'.'; 25]; 20];
    rows[19].fill(b'#');
    rows[16][2..=8].fill(b'-');
    for r in &mut rows[10..=18] {
        r[15] = b'H';
    }
    rows[14][19..=22].fill(b'#');
    rows.into_iter().map(|r| String::from_utf8(r).unwrap()).collect()
}

fn project(start_x: i32, extra_actors: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "PLATFORM", "programId": "0000" }},
  "start": {{ "scene": "sc_level", "x": {start_x}, "y": 144, "direction": "right" }},
  "player": {{ "sprite": "sp_box", "speed": 1, "platform": {{ "jumpHeight": 32, "gravity": 0.25, "maxFall": 4 }} }},
  "variables": {{ "v_talks": {{ "name": "talks", "kind": "number" }} }}
}}"#
        )
        .as_bytes(),
    );
    let collision = level().iter().map(|r| format!("\"{r}\"")).collect::<Vec<_>>().join(",\n    ");
    put(
        "scenes/level.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_level", "name": "Level", "type": "platformer",
  "background": "bg_plain",
  "collision": [
    {collision}
  ],
  "actors": {{ {extra_actors} }}
}}"#
        )
        .as_bytes(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    // Five 8x8 frames side by side, one per animation.
    let mut px = vec![0u8; 40 * 8];
    for (i, p) in px.iter_mut().enumerate() {
        *p = 1 + ((i % 40) / 8 % 3) as u8;
    }
    put("sprites/box.png", &encode_png(&Pens { w: 40, h: 8, px }, true));
    let frame = |n: i32| format!(r#"{{ "all": [{{ "rect": {{ "x": {}, "y": 0, "w": 8, "h": 8 }}, "origin": {{ "x": 0, "y": 0 }}, "duration": 10 }}] }}"#, n * 8);
    put(
        "sprites/box.json",
        format!(
            r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
  "hitbox": {{ "x": 0, "y": 0, "w": 8, "h": 8 }},
  "animations": {{ "idle": {{ "facings": {} }}, "walk": {{ "facings": {} }}, "jump": {{ "facings": {} }},
                  "fall": {{ "facings": {} }}, "climb": {{ "facings": {} }} }} }}"#,
            frame(0),
            frame(1),
            frame(2),
            frame(3),
            frame(4)
        )
        .as_bytes(),
    );
    f
}

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

fn errors(files: &MemFiles) -> String {
    build(files).err().map(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

/// The value of a constant in the generated assembly.
fn constant(b: &Build, name: &str) -> i64 {
    let l = b.source.lines().find(|l| l.starts_with(&format!("{name} = "))).unwrap_or_else(|| panic!("no {name}"));
    let v = l.split(" = ").nth(1).unwrap().trim();
    match v.strip_prefix('$') {
        Some(h) => i64::from_str_radix(h, 16).unwrap(),
        None => v.parse().unwrap(),
    }
}

struct Console {
    sys: gc_core::System,
    map: gc_studio::json::Value,
}

impl Console {
    fn launch(b: &Build) -> Console {
        let sys = common::launch(&b.rom, |_| {});
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        c.frames(500);
        c
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    fn hold(&mut self, buttons: u16, n: u32) {
        self.sys.input_mut().buttons = buttons;
        self.frames(n);
        self.sys.input_mut().buttons = 0;
    }

    /// Frames until the player stands still on the ground again; the highest point (lowest y)
    /// on the way.
    fn until_landed(&mut self) -> u8 {
        let mut top = self.y();
        for _ in 0..200 {
            self.frames(1);
            top = top.min(self.y());
            if self.peek(GROUND) != 0 {
                return top;
            }
        }
        panic!("never landed (y {})", self.y());
    }

    fn peek(&self, a: u16) -> u8 {
        self.sys.peek(a)
    }
    fn x(&self) -> u8 {
        self.peek(X)
    }
    fn y(&self) -> u8 {
        self.peek(Y)
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(gc_studio::json::Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }
}

#[test]
fn the_jump_speed_rises_the_jump_height() {
    for (h, g, max) in [(32, 0x40, 0x400), (8, 0x40, 0x400), (48, 0x30, 0x300), (100, 0x80, 0x800), (1, 0x100, 0x100)] {
        let p = Platform { jump_height: h, gravity: g, max_fall: max, ..Default::default() };
        let v = p.jump_speed();
        assert!(p.rise(v) >= h && p.rise(v - 1) < h, "height {h}: speed {v:#x} rises {}", p.rise(v));
    }
}

#[test]
fn the_player_stands_walks_and_jumps_its_height() {
    // Between the one-way platform and the ladder, which it walks past.
    let b = compiled(&project(80, ""));
    let mut c = Console::launch(&b);
    let anim = |n: &str| constant(&b, &format!("ANIM_{n}")) as u8;
    assert!(anim("JUMP") >= 2 && anim("FALL") >= 2 && anim("CLIMB") >= 2);

    assert_eq!((c.x(), c.y(), c.peek(GROUND)), (80, 144, 1), "standing on the floor");
    assert_eq!((c.peek(VY), c.peek(VY + 1)), (0, 0), "no speed while standing");
    assert_eq!((c.peek(ANIM), c.peek(DIR)), (0, 2), "idle, facing right");
    c.frames(60);
    assert_eq!(c.y(), 144, "it stays on the floor");

    c.sys.input_mut().buttons = button::RIGHT;
    c.frames(30);
    assert_eq!(c.peek(ANIM), 1, "walking");
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    assert!((108..=112).contains(&c.x()), "a pixel a tick: {}", c.x());
    assert_eq!((c.y(), c.peek(ANIM)), (144, 0));
    c.hold(button::LEFT, 2);
    assert_eq!(c.peek(DIR), 3, "facing left");

    // Hold A: up 32 pixels and back down.
    c.sys.input_mut().buttons = button::A;
    c.frames(3);
    assert_eq!((c.peek(GROUND), c.peek(ANIM)), (0, anim("JUMP")), "rising with the jump animation");
    let top = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert_eq!((top, c.y()), (144 - 32, 144), "the jump height, then the floor");

    // Holding A after landing doesn't jump again; a tap jumps lower.
    c.frames(5);
    c.hold(button::A, 2);
    let short = c.until_landed();
    assert!(short > 144 - 32 + 8 && short < 144, "a tap jumps lower: top {short}");

    // The fall animation on the way down.
    c.sys.input_mut().buttons = button::A;
    c.frames(25);
    c.sys.input_mut().buttons = 0;
    let mut fell = false;
    for _ in 0..60 {
        c.frames(1);
        fell |= c.peek(ANIM) == anim("FALL");
    }
    assert!(fell && c.y() == 144, "fell with the fall animation and landed");
}

#[test]
fn one_way_platforms_are_jumped_through_and_stood_on() {
    let b = compiled(&project(40, ""));
    let mut c = Console::launch(&b);
    // Under the platform (y 128-135): jump up through it and land on top.
    c.sys.input_mut().buttons = button::A;
    let top = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert!(top < 128 - 8, "the head went through: top {top}");
    assert_eq!(c.y(), 120, "standing on the platform");
    c.frames(30);
    assert_eq!((c.y(), c.peek(GROUND)), (120, 1), "and stays there");

    // Off its end (x 71): down to the floor.
    c.sys.input_mut().buttons = button::RIGHT;
    for _ in 0..60 {
        c.frames(1);
        if c.x() >= 75 {
            break;
        }
    }
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    let _ = c.until_landed();
    assert_eq!(c.y(), 144, "fell off the end onto the floor");

    // Falling onto it from above (a jump from beside it, drifting over it).
    c.hold(button::LEFT, 1);
    c.sys.input_mut().buttons = button::A | button::LEFT;
    c.frames(20);
    c.sys.input_mut().buttons = button::LEFT;
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert_eq!(c.y(), 120, "landed on it from above, at x {}", c.x());
}

#[test]
fn ladders_are_climbed_and_stood_on() {
    let b = compiled(&project(120, ""));
    let mut c = Console::launch(&b);
    let climb_anim = constant(&b, "ANIM_CLIMB") as u8;
    assert_eq!((c.y(), c.peek(CLIMB)), (144, 0), "standing in front of the ladder");

    c.sys.input_mut().buttons = button::UP;
    c.frames(20);
    assert_eq!(c.peek(CLIMB), 1, "climbing");
    assert_eq!((c.peek(ANIM), c.peek(DIR)), (climb_anim, 1), "the climb animation, facing up");
    assert!((122..=126).contains(&c.y()), "a pixel a tick: {}", c.y());
    c.sys.input_mut().buttons = 0;
    c.frames(30);
    let y = c.y();
    assert_eq!((c.peek(CLIMB), y), (1, y), "hanging on: no gravity on a ladder");

    // Up to the top (y 80): it stands on the ladder's top.
    c.hold(button::UP, 90);
    c.frames(10);
    assert_eq!((c.y(), c.peek(CLIMB), c.peek(GROUND)), (72, 0, 1), "standing on the ladder's top");
    c.frames(30);
    assert_eq!(c.y(), 72);

    // Down from the top, back to the floor.
    c.hold(button::DOWN, 10);
    assert_eq!(c.peek(CLIMB), 1, "climbing down");
    assert!(c.y() > 72);
    c.hold(button::DOWN, 90);
    c.frames(5);
    assert_eq!((c.y(), c.peek(CLIMB), c.peek(GROUND)), (144, 0, 1), "off the ladder at the bottom");

    // Jumping off it halfway up.
    c.hold(button::UP, 30);
    assert_eq!(c.peek(CLIMB), 1);
    c.hold(button::A, 2);
    assert_eq!(c.peek(CLIMB), 0, "A jumps off");
    let _ = c.until_landed();
    assert_eq!(c.y(), 144);

    // Walking past the ladder without Up doesn't climb it.
    c.hold(button::RIGHT, 20);
    assert_eq!((c.peek(CLIMB), c.y()), (0, 144));
}

#[test]
fn ceilings_stop_a_jump() {
    let b = compiled(&project(160, ""));
    let mut c = Console::launch(&b);
    c.sys.input_mut().buttons = button::A;
    c.frames(4);
    let top = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert_eq!((top, c.y()), (120, 144), "the head stops under the ceiling (y 112-119)");
}

#[test]
fn b_talks_and_a_jumps() {
    let man = r#""a_man": { "name": "Man", "sprite": "sp_box", "x": 52, "y": 144,
      "scripts": { "interact": [{ "id": "m1", "type": "var.add", "var": "v_talks", "value": 1 }] } }"#;
    let b = compiled(&project(40, man));
    let mut c = Console::launch(&b);
    c.hold(button::RIGHT, 6);
    c.frames(2);
    assert_eq!(c.x(), 44, "walked up to the man, who is solid");
    c.hold(button::A, 2);
    assert_eq!(c.var("v_talks"), 0, "A jumps");
    assert_eq!(c.peek(GROUND), 0);
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    c.hold(button::B, 3);
    c.frames(5);
    assert_eq!(c.var("v_talks"), 1, "B talks");
}

/// The project with a run button (`runButton`, at 2 pixels a tick), and with `anim` a run
/// animation for the box.
fn project_running(start_x: i32, button: &str, anim: bool) -> MemFiles {
    let mut f = project(start_x, "");
    let p = String::from_utf8(f.0["project.json"].clone())
        .unwrap()
        .replace(r#""maxFall": 4 }"#, &format!(r#""maxFall": 4, "runButton": "{button}", "runSpeed": 2 }}"#));
    f.0.insert("project.json".into(), p.into_bytes());
    if anim {
        let s = String::from_utf8(f.0["sprites/box.json"].clone()).unwrap().replace(
            r#""climb": {"#,
            r#""run": { "facings": { "all": [{ "rect": { "x": 8, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } }, "climb": {"#,
        );
        f.0.insert("sprites/box.json".into(), s.into_bytes());
    }
    f
}

#[test]
fn down_and_a_drop_through_a_one_way_platform() {
    let b = compiled(&project(40, ""));
    let mut c = Console::launch(&b);
    // Up onto the platform (y 120), as above.
    c.sys.input_mut().buttons = button::A;
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    c.frames(10);
    assert_eq!((c.y(), c.peek(GROUND)), (120, 1), "standing on the platform");

    // Down alone stays; Down and A drops through, to the floor.
    c.hold(button::DOWN, 20);
    assert_eq!((c.y(), c.peek(GROUND)), (120, 1), "Down alone doesn't drop");
    c.sys.input_mut().buttons = button::DOWN;
    c.frames(2);
    c.sys.input_mut().buttons = button::DOWN | button::A;
    c.frames(3);
    assert_eq!(c.peek(GROUND), 0, "falling");
    assert!(c.y() > 120, "through the platform: y {}", c.y());
    let top = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert!(top >= 120 && c.y() == 144, "straight down to the floor, no jump: top {top}, y {}", c.y());

    // On the floor, Down and A jumps as A does.
    c.frames(10);
    c.sys.input_mut().buttons = button::DOWN;
    c.frames(2);
    c.sys.input_mut().buttons = button::DOWN | button::A;
    c.frames(3);
    assert!(c.y() < 144, "jumped from the solid floor: y {}", c.y());
    c.sys.input_mut().buttons = 0;
    let _ = c.until_landed();
    // Down and A on the ladder's top climbs down, as Down does.
    let b = compiled(&project(120, ""));
    let mut c = Console::launch(&b);
    c.hold(button::UP, 120);
    c.frames(10);
    assert_eq!((c.y(), c.peek(GROUND)), (72, 1), "on the ladder's top");
    c.hold(button::DOWN | button::A, 10);
    assert_eq!(c.peek(CLIMB), 1, "climbing down, not dropping");
}

#[test]
fn the_run_button_runs_with_its_animation() {
    // Between the platform and the ladder, running right with C held.
    let b = compiled(&project_running(80, "c", true));
    let mut c = Console::launch(&b);
    let run = constant(&b, "ANIM_RUN") as u8;
    assert!(run >= 2, "a run animation of its own: {run}");
    assert_eq!(constant(&b, "RUN_MASK"), 2, "C in pad2");
    assert_eq!(constant(&b, "RUN_SPEED"), 0x200);

    c.sys.input_mut().buttons = button::RIGHT | button::C;
    c.frames(20);
    assert_eq!(c.peek(ANIM), run, "running");
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    assert!((116..=124).contains(&c.x()), "two pixels a tick: {}", c.x());

    // Let go of C: walking again, a pixel a tick.
    let x = c.x();
    c.sys.input_mut().buttons = button::LEFT;
    c.frames(20);
    assert_eq!(c.peek(ANIM), 1, "walking");
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    assert!((x - 22..=x - 18).contains(&c.x()), "a pixel a tick: {x} to {}", c.x());

    // C alone, standing: idle. A jump while running goes on at the run speed.
    c.hold(button::C, 10);
    assert_eq!(c.peek(ANIM), 0, "C alone stands");
    let x = c.x();
    c.sys.input_mut().buttons = button::LEFT | button::C | button::A;
    c.frames(10);
    c.sys.input_mut().buttons = button::LEFT | button::C;
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert!(x - c.x() > 30, "a running jump: {x} to {}", c.x());

    // On a ladder it climbs at its speed, not the run speed.
    let b = compiled(&project_running(120, "c", true));
    let mut c = Console::launch(&b);
    c.sys.input_mut().buttons = button::UP | button::C;
    c.frames(20);
    c.sys.input_mut().buttons = 0;
    assert_eq!(c.peek(CLIMB), 1);
    assert!((122..=126).contains(&c.y()), "a pixel a tick on the ladder: {}", c.y());
}

#[test]
fn a_run_button_without_a_run_animation_runs_with_the_walk_one() {
    // The run animation's slot holds the walk one (as a fall plays the jump one).
    let b = compiled(&project_running(80, "d", false));
    assert_eq!(constant(&b, "RUN_MASK"), 8, "D in pad2");
    let run = constant(&b, "ANIM_RUN") as u8;
    let mut c = Console::launch(&b);
    c.sys.input_mut().buttons = button::RIGHT | button::D;
    c.frames(20);
    assert_eq!(c.peek(ANIM), run, "the run slot");
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    assert!((116..=124).contains(&c.x()), "two pixels a tick: {}", c.x());

    // No run button: C and D change nothing.
    let b = compiled(&project(80, ""));
    assert_eq!(constant(&b, "RUN_MASK"), 0);
    assert!(b.source.lines().any(|l| l == "ANIM_RUN = ANIM_WALK"), "no run slot without a run button");
    let mut c = Console::launch(&b);
    c.sys.input_mut().buttons = button::RIGHT | button::C | button::D | button::B;
    c.frames(20);
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    assert!((98..=102).contains(&c.x()), "a pixel a tick: {}", c.x());

    let e = errors(&project_running(80, "a", false));
    assert!(e.contains("isn't a run button"), "{e}");
}

/// The project with the player starting at `start` (feet in the air, so it falls), the
/// scene's player-hit script counting hits in v_talks, and `actors`.
fn project_hits(start: (i32, i32), actors: &str) -> MemFiles {
    let mut f = project(start.0, actors);
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""y": 144, "direction""#, &format!(r#""y": {}, "direction""#, start.1));
    f.0.insert("project.json".into(), p.into_bytes());
    let s = String::from_utf8(f.0["scenes/level.json"].clone()).unwrap().replace(
        r#""actors": {"#,
        r#""scripts": { "playerHit": [{ "id": "ph", "type": "var.add", "var": "v_talks", "value": 1 }] }, "actors": {"#,
    );
    f.0.insert("scenes/level.json".into(), s.into_bytes());
    f
}

const GOOMBA: &str = r#""a_foe": { "name": "Foe", "sprite": "sp_box", "x": 80, "y": 144, "solid": false, "collisionGroup": "1", "stompable": true }"#;
const FOE: u16 = PLAYER + 32;

#[test]
fn landing_on_a_stompable_actor_removes_it_and_bounces() {
    // The player starts 40 pixels over the foe and falls onto it.
    let b = compiled(&project_hits((80, 100), GOOMBA));
    let c = Console::launch(&b);
    // (Console::launch runs 500 frames: long done.)
    assert_eq!(c.peek(FOE) & 1, 0, "the foe was stomped and removed");
    assert_eq!(c.var("v_talks"), 0, "landing on it isn't a hit");
    assert_eq!((c.y(), c.peek(GROUND)), (144, 1), "the player came down on the floor after");

    // Watched from the start: the player lands on its top and bounces up off it.
    let mut c2 = Console { sys: common::launch(&b.rom, |_| {}), map: gc_studio::json::parse(&b.map).unwrap() };
    let (mut lowest, mut rose, mut there, mut at_removal) = (0u8, false, false, None);
    for _ in 0..600 {
        c2.frames(1);
        there |= c2.peek(FOE) & 1 != 0;
        if !there {
            continue; // the game hasn't started its scene yet
        }
        let y = c2.y();
        rose |= y < lowest && lowest > 120;
        lowest = lowest.max(y);
        if c2.peek(FOE) & 1 == 0 && at_removal.is_none() {
            at_removal = Some(lowest);
        }
    }
    // Removed: the player's feet were at the foe's top (y 144 - 8) when it landed.
    assert_eq!(at_removal, Some(136), "it landed on the foe's top");
    assert!(rose, "it bounced up");
}

#[test]
fn walking_into_a_stompable_actor_is_a_hit() {
    let b = compiled(&project_hits((40, 144), GOOMBA));
    let mut c = Console::launch(&b);
    c.hold(button::RIGHT, 60);
    assert!(c.var("v_talks") >= 1, "touched from the side: a hit");
    assert_eq!(c.peek(FOE) & 1, 1, "and it is still there");
}

#[test]
fn a_stomped_script_runs_on_each_landing_in_place_of_removing() {
    let foe = r#""a_foe": { "name": "Foe", "sprite": "sp_box", "x": 80, "y": 144, "solid": true, "collisionGroup": "1", "stompable": true,
      "scripts": { "stomped": [{ "id": "st", "type": "var.add", "var": "v_talks", "value": 10 }] } }"#;
    let b = compiled(&project_hits((80, 60), foe));
    let c = Console::launch(&b);
    // It stays (solid): the player bounces off it, lower each time without A, and each
    // landing is a stomp, never a hit.
    assert_eq!(c.peek(FOE) & 1, 1, "its script didn't remove it");
    let n = c.var("v_talks");
    assert!(n >= 20 && n % 10 == 0, "stomped again and again, no hit: {n}");
    assert!(c.y() <= 136, "on top of it, not beside it: y {}", c.y());

    // Not stompable (its script kept, unused): landing on it is a hit, and it stands there.
    let b = compiled(&project_hits((80, 60), &foe.replace(r#""stompable": true,"#, "")));
    let c = Console::launch(&b);
    assert_eq!((c.var("v_talks"), c.y()), (1, 136), "one hit, standing on it");
}

/// A moving platform (the box sprite, 8x8) at `at`, facing `dir`, over `range` pixels.
fn lift(at: (i32, i32), dir: &str, range: i32) -> String {
    format!(
        r#""a_lift": {{ "name": "Lift", "sprite": "sp_box", "x": {}, "y": {}, "direction": "{dir}", "solid": false,
      "movement": {{ "type": "platform", "range": {range}, "speed": 1 }} }}"#,
        at.0, at.1
    )
}

/// Frames after the start, with the player and the platform (actor 1) seen each frame.
fn watch(b: &Build, frames: u32, mut each: impl FnMut(&Console, (u8, u8), (u8, u8))) {
    let mut c = Console { sys: common::launch(&b.rom, |_| {}), map: gc_studio::json::parse(&b.map).unwrap() };
    let mut started = false;
    for _ in 0..frames {
        c.frames(1);
        started |= c.peek(FOE) & 1 != 0;
        if started {
            each(&c, (c.x(), c.y()), (c.peek(FOE + 2), c.peek(FOE + 4)));
        }
    }
}

#[test]
fn a_moving_platform_carries_the_player_across() {
    // The player stands on the lift (top y 120), which goes right 24 pixels and back.
    let b = compiled(&project_hits((80, 112), &lift((80, 120), "right", 24)));
    let (mut lo, mut hi, mut n) = (255u8, 0u8, 0);
    watch(&b, 700, |c, (px, py), (fx, fy)| {
        if c.peek(GROUND) == 0 {
            return; // still landing on it
        }
        n += 1;
        assert_eq!((fy, py, px), (120, 112, fx), "riding it, in step");
        lo = lo.min(fx);
        hi = hi.max(fx);
    });
    assert!(n > 300, "on it most of the time: {n}");
    assert_eq!((lo, hi), (80, 104), "back and forth over its range");
}

#[test]
fn a_moving_platform_lifts_the_player_up_and_down() {
    let b = compiled(&project_hits((80, 128), &lift((80, 136), "up", 40)));
    let (mut lo, mut riding) = (255u8, 0);
    watch(&b, 700, |c, (px, py), (fx, fy)| {
        lo = lo.min(fy);
        if c.peek(GROUND) != 0 && py + 8 == fy && px == fx {
            riding += 1;
        }
    });
    assert_eq!(lo, 96, "up 40 pixels");
    assert!(riding > 400, "the player rides it up and down: {riding} frames");
}

#[test]
fn a_moving_platform_pushes_the_player_out_of_its_way() {
    // On the floor at x 90; the lift, on the floor too, comes from x 60 to 100.
    let b = compiled(&project_hits((90, 144), &lift((60, 144), "right", 40)));
    let mut furthest = 0u8;
    watch(&b, 400, |_, (px, _), (fx, _)| {
        assert!(px >= fx + 8 || px + 8 <= fx, "never inside it: player {px}, lift {fx}");
        furthest = furthest.max(px);
    });
    assert_eq!(furthest, 108, "pushed to x 108, the lift's far end (100) + 8");
}

#[test]
fn one_way_and_ladder_cells_need_a_platformer() {
    let mut f = project(40, "");
    let s = String::from_utf8(f.0["scenes/level.json"].clone()).unwrap().replace("platformer", "topdown");
    f.0.insert("scenes/level.json".into(), s.into_bytes());
    let e = errors(&f);
    assert!(e.contains("'H' (ladder) cells work in platformer scenes only"), "{e}");

    let mut f = project(40, "");
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""jumpHeight": 32"#, r#""jumpHeight": 0"#);
    f.0.insert("project.json".into(), p.into_bytes());
    assert!(errors(&f).contains("jumpHeight"), "{}", errors(&f));
}

/// The address of a label in the build's symbol file.
fn symbol(b: &Build, name: &str) -> u16 {
    let l = b.sym.lines().find(|l| l.ends_with(&format!(" {name}"))).unwrap_or_else(|| panic!("no {name}"));
    u16::from_str_radix(&l[3..7], 16).unwrap()
}

/// Save the screen as a PNG in the temp folder, to look at.
fn shot(c: &Console, name: &str) {
    let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
    let px = c.sys.framebuffer().iter().map(|p| (0..4).find(|&i| pal[i as usize] == *p).unwrap_or(0)).collect();
    let png = encode_png(&Pens { w: 200, h: 160, px }, false);
    let _ = std::fs::write(std::env::temp_dir().join(format!("gcs-platformer-{name}.png")), png);
}

#[test]
fn the_example_plays() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platformer");
    let b = compiled_dir(&dir);
    let mut c = Console::launch(&b);
    let text_open = symbol(&b, "text_open");
    let bg = symbol(&b, "bg_bank");
    let hills = c.peek(bg);
    shot(&c, "1-start");
    // The hero's hitbox is 10x15, 5 left of and 15 above its feet.
    assert_eq!((c.x(), c.y(), c.peek(GROUND)), (24 - 5, 144 - 15, 1));

    // Run right into the step (x 88-111, top y 120) and jump up onto it.
    c.hold(button::RIGHT, 60);
    assert_eq!(c.x(), 88 - 10, "stopped by the step");
    c.sys.input_mut().buttons = button::A | button::RIGHT;
    c.frames(12);
    c.sys.input_mut().buttons = button::RIGHT;
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    shot(&c, "2-step");
    // Over the step and on to the ladder (column 20, x 160-167): its centre column.
    c.sys.input_mut().buttons = button::RIGHT;
    for _ in 0..200 {
        c.frames(1);
        if c.x() >= 157 && c.peek(GROUND) != 0 {
            break;
        }
    }
    c.sys.input_mut().buttons = 0;
    c.frames(2);
    assert_eq!(c.y(), 144 - 15, "back on the floor at x {}", c.x());

    // Up the ladder onto the ledge (y 64).
    c.hold(button::UP, 30);
    assert_eq!(c.peek(CLIMB), 1, "climbing");
    shot(&c, "3-climbing");
    c.hold(button::UP, 80);
    c.frames(4);
    assert_eq!((c.y(), c.peek(CLIMB), c.peek(GROUND)), (64 - 15, 0, 1), "on the ledge");

    // Right to the old man, then B: he talks (two pages).
    c.hold(button::RIGHT, 30);
    assert_eq!(c.x(), 178 - 10, "the old man stops the hero");
    c.hold(button::B, 3);
    c.frames(10);
    assert_ne!(c.peek(text_open), 0, "B talks");
    shot(&c, "4-talk");
    for _ in 0..2 {
        c.hold(button::A, 3);
        c.frames(10);
    }
    assert_eq!((c.peek(text_open), c.var("v_talks"), c.y()), (0, 1, 64 - 15), "the box closed; A didn't jump while it was open");

    // Back down the ladder and right, into the cave.
    c.sys.input_mut().buttons = button::LEFT;
    for _ in 0..60 {
        c.frames(1);
        if c.x() <= 162 {
            break;
        }
    }
    c.sys.input_mut().buttons = 0;
    c.hold(button::DOWN, 100);
    c.frames(4);
    assert_eq!((c.y(), c.peek(CLIMB)), (144 - 15, 0), "down the ladder");
    c.sys.input_mut().buttons = button::RIGHT;
    for _ in 0..60 {
        c.frames(1);
        if c.peek(bg) != hills {
            break;
        }
    }
    c.sys.input_mut().buttons = 0;
    assert_ne!(c.peek(bg), hills, "in the cave");
    assert_eq!((c.x(), c.y()), (16 - 5, 144 - 15), "arrived at the cave's entrance");
    c.frames(30);
    assert_eq!(c.peek(GROUND), 1, "on the cave's floor");
    shot(&c, "5-cave");

    // The slug patrols the floor between the rock pile and the wall (its hitbox x 104 to 159).
    const SLUG: u16 = PLAYER + 32;
    let (mut lo, mut hi) = (255u8, 0u8);
    for _ in 0..600 {
        c.frames(1);
        assert_eq!(c.peek(SLUG + 4), 144 - 7, "on the floor");
        lo = lo.min(c.peek(SLUG + 2));
        hi = hi.max(c.peek(SLUG + 2));
    }
    assert_eq!((lo, hi), (104, 160 - 14), "from the rocks to the wall");
    shot(&c, "6-slug");
}

fn compiled_dir(dir: &std::path::Path) -> Build {
    build(&gc_studio::DirFiles(dir.to_owned()))
        .unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

/// `jump: "fixed"`, with a roll animation (frame 1's picture).
fn project_fixed(start_x: i32) -> MemFiles {
    let mut f = project(start_x, "");
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""maxFall": 4 }"#, r#""maxFall": 4, "jump": "fixed" }"#);
    f.0.insert("project.json".into(), p.into_bytes());
    let s = String::from_utf8(f.0["sprites/box.json"].clone()).unwrap().replace(
        r#""climb": {"#,
        r#""roll": { "facings": { "all": [{ "rect": { "x": 8, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } }, "climb": {"#,
    );
    f.0.insert("sprites/box.json".into(), s.into_bytes());
    f
}

#[test]
fn a_fixed_jump_rolls_its_whole_height_the_way_it_started() {
    let b = compiled(&project_fixed(80));
    assert_eq!(constant(&b, "JUMP_FIXED"), 1);
    let roll = constant(&b, "ANIM_ROLL") as u8;
    assert!(roll >= 2 && roll != constant(&b, "ANIM_JUMP") as u8, "a roll slot of its own");
    let mut c = Console::launch(&b);
    assert_eq!((c.x(), c.y(), c.peek(GROUND)), (80, 144, 1));

    // A tapped: the whole height all the same, rolling up and down.
    c.hold(button::A, 1);
    c.frames(2);
    assert_eq!((c.peek(GROUND), c.peek(ANIM)), (0, roll), "rolling up");
    let mut top = c.y();
    while c.peek(VY) & 0x80 != 0 {
        c.frames(1);
        top = top.min(c.y());
    }
    c.frames(3);
    assert_eq!(c.peek(ANIM), roll, "and rolling down");
    let top = top.min(c.until_landed());
    assert_eq!((top, c.y(), c.x()), (144 - 32, 144, 80), "the jump height, straight up");

    // Right and A, then nothing held: it keeps going right until it lands.
    c.hold(button::RIGHT | button::A, 1);
    let _ = c.until_landed();
    assert!(c.x() >= 80 + 30, "kept going right: {}", c.x());
    assert_eq!(c.peek(DIR), 2, "facing right");

    // Straight up with Left held in the air: no steering, and it keeps facing right.
    let x = c.x();
    c.hold(button::A, 1);
    c.sys.input_mut().buttons = button::LEFT;
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert!(c.x() + 1 >= x, "no steering: {x} to {}", c.x());
    assert_eq!(c.peek(DIR), 2);
}

#[test]
fn a_fixed_jump_falls_straight_off_a_ledge_and_stops_at_a_wall() {
    // Under the one-way platform (x 16-71, its top y 128): straight up onto it.
    let b = compiled(&project_fixed(40));
    let mut c = Console::launch(&b);
    c.hold(button::A, 1);
    let _ = c.until_landed();
    assert_eq!(c.y(), 120, "on the platform");
    // Right off its end: straight down, Right still held.
    c.sys.input_mut().buttons = button::RIGHT;
    for _ in 0..200 {
        if c.peek(GROUND) == 0 {
            break;
        }
        c.frames(1);
    }
    let x = c.x();
    assert_eq!(c.peek(ANIM), constant(&b, "ANIM_FALL") as u8, "falling, not rolling");
    let _ = c.until_landed();
    c.sys.input_mut().buttons = 0;
    assert_eq!(c.y(), 144);
    assert!(c.x() <= x + 1, "straight down: {x} to {}", c.x());

    // A jump to the right that meets the solid block's face (x 152, y 112-119) near its top
    // goes on straight down: below the block, the way is clear again, but it isn't kept.
    let b = compiled(&project_fixed(130));
    let mut c = Console::launch(&b);
    c.hold(button::RIGHT | button::A, 1);
    let _ = c.until_landed();
    assert_eq!((c.x(), c.y()), (144, 144), "against the block's face, then straight down");

    let mut f = project(80, "");
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""maxFall": 4 }"#, r#""maxFall": 4, "jump": "hop" }"#);
    f.0.insert("project.json".into(), p.into_bytes());
    assert!(errors(&f).contains("isn't a jump: steer or fixed"), "{}", errors(&f));
}
