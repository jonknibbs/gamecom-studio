//! Actors that move themselves and hit things (phase 7, milestone 2): the wander, follow and
//! patrol movement types, speeds, hit scripts and collision groups, projectiles launched and
//! removed, removing actors, and patrolling enemies with gravity in a platformer. Runs under
//! the real BIOS (skipped without it).

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles, build};

const ACTORS: u16 = 0xE100;
const EXT: u16 = 0x800;
const FLAGS: u16 = 0;
const X: u16 = 2;
const Y: u16 = 4;
const DIR: u16 = 15;
const GROUND: u16 = EXT + 10;
const MDIR: u16 = EXT + 24;

/// Open floor with walls round the edge of the screen, unless `rows` says otherwise.
fn open_rows() -> Vec<String> {
    vec![".".repeat(25); 20]
}

/// A project with one scene of type `kind`: an 8x8 box sprite (idle and walk) for the player
/// and the actors, a 4x4 bullet, and the variables `v_hits` and `v_ouch`.
fn project(kind: &str, rows: &[String], start: (i32, i32), actors: &str, scene_extra: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    let platform = if kind == "platformer" { r#", "platform": { "jumpHeight": 24 }"# } else { "" };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "ACTORS", "programId": "0000" }},
  "start": {{ "scene": "sc_room", "x": {}, "y": {}, "direction": "right" }},
  "player": {{ "sprite": "sp_box", "speed": 1{platform} }},
  "variables": {{
    "v_hits": {{ "name": "hits", "kind": "number" }},
    "v_ouch": {{ "name": "ouch", "kind": "number" }}
  }}
}}"#,
            start.0, start.1
        )
        .as_bytes(),
    );
    let collision = rows.iter().map(|r| format!("\"{r}\"")).collect::<Vec<_>>().join(",\n    ");
    put(
        "scenes/room.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_room", "name": "Room", "type": "{kind}",
  "background": "bg_plain",
  "collision": [
    {collision}
  ],
  "actors": {{ {actors} }}
  {scene_extra}
}}"#
        )
        .as_bytes(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 16, h: 8, px: vec![2; 16 * 8] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
  "hitbox": { "x": 0, "y": 0, "w": 8, "h": 8 },
  "animations": {
    "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } },
    "walk": { "facings": { "all": [{ "rect": { "x": 8, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } }
  } }"#,
    );
    put("sprites/bullet.png", &encode_png(&Pens { w: 4, h: 4, px: vec![3; 16] }, true));
    put(
        "sprites/bullet.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_bullet", "name": "Bullet", "source": "sprites/bullet.png",
  "hitbox": { "x": 0, "y": 0, "w": 4, "h": 4 },
  "animations": {
    "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 4, "h": 4 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } }
  } }"#,
    );
    f
}

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

fn errors(files: &MemFiles) -> String {
    build(files).err().map(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

struct Console {
    sys: gc_core::System,
    map: gc_studio::json::Value,
}

impl Console {
    fn launch(b: &Build) -> Option<Console> {
        let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
        let mut sys = gc_core::System::new(gc_core::Bios::find_in_dir(&dir).ok()?);
        sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        c.frames(700);
        c.sys.input_mut().set_stylus_pixel(30, 40);
        c.frames(30);
        c.sys.input_mut().stylus = None;
        c.frames(500);
        Some(c)
    }

    /// Under the studio's open BIOS, which starts the game at once: never skipped.
    fn open(b: &Build) -> Console {
        let img = gc_studio::bios::images();
        let mut sys = gc_core::System::new(gc_core::Bios::from_bytes(&img.internal, &img.kernel).unwrap());
        sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        c.frames(30);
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

    /// A byte of actor `i`'s record (`EXT` + offset for its other fields).
    fn actor(&self, i: u16, off: u16) -> u8 {
        self.sys.peek(ACTORS + 32 * i + off)
    }
    fn active(&self, i: u16) -> bool {
        self.actor(i, FLAGS) & 1 != 0
    }
    fn pos(&self, i: u16) -> (u8, u8) {
        (self.actor(i, X), self.actor(i, Y))
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(gc_studio::json::Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }
}

/// Count every tick that `pred` holds, for `n` frames.
fn count(c: &mut Console, n: u32, mut pred: impl FnMut(&Console) -> bool) -> u32 {
    (0..n)
        .filter(|_| {
            c.frames(1);
            pred(c)
        })
        .count() as u32
}

#[test]
fn patrol_walks_its_way_and_turns_back_at_the_edge() {
    // A patrol at speed 2, facing right, from x 100; the player out of the way at the bottom.
    let actors = r#""a_guard": { "name": "Guard", "sprite": "sp_box", "x": 100, "y": 20, "direction": "right", "solid": false,
                    "movement": { "type": "patrol", "speed": 2 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 140), actors, ""));
    let Some(mut c) = Console::launch(&b) else { return };
    // It has been walking since the game started: watch it go back and forth for 300 frames.
    let (mut lo, mut hi, mut path, mut turns) = (255u8, 0u8, 0u32, 0);
    let (mut x, mut dir) = (c.actor(1, X), c.actor(1, DIR));
    for _ in 0..300 {
        c.frames(1);
        let (nx, nd) = (c.actor(1, X), c.actor(1, DIR));
        assert!(matches!(nd, 2 | 3), "facing across");
        assert_eq!(c.actor(1, MDIR), nd, "walking the way it faces");
        assert_eq!(c.actor(1, Y), 20, "along its row");
        assert!(nx.abs_diff(x) <= 4, "two pixels a tick (twice in a catch-up frame)");
        path += nx.abs_diff(x) as u32;
        turns += (nd != dir) as u32;
        lo = lo.min(nx);
        hi = hi.max(nx);
        (x, dir) = (nx, nd);
    }
    assert_eq!((lo, hi), (0, 192), "edge to edge");
    assert!(turns >= 2, "turning back at each edge: {turns}");
    assert!((560..=620).contains(&path), "two pixels a tick: {path} in 300 frames");
}

#[test]
fn patrol_turns_at_walls() {
    // A box of walls: columns 4 and 12 on row 5.
    let mut rows = open_rows();
    rows[5] = format!("....#.......#{}", ".".repeat(12));
    let actors = r#""a_guard": { "name": "Guard", "sprite": "sp_box", "x": 64, "y": 40, "direction": "left",
                    "movement": { "type": "patrol", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &rows, (20, 140), actors, ""));
    let Some(mut c) = Console::launch(&b) else { return };
    let (mut lo, mut hi) = (255u8, 0u8);
    for _ in 0..300 {
        c.frames(1);
        lo = lo.min(c.actor(1, X));
        hi = hi.max(c.actor(1, X));
    }
    assert_eq!((lo, hi), (40, 88), "between the walls (x 40 to 96)");
}

#[test]
fn follow_walks_to_the_player_and_stops_touching_it() {
    let actors = r#""a_dog": { "name": "Dog", "sprite": "sp_box", "x": 150, "y": 20, "solid": false,
                  "movement": { "type": "follow", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &open_rows(), (40, 100), actors, ""));
    let Some(mut c) = Console::launch(&b) else { return };
    c.frames(200);
    let (px, py) = c.pos(0);
    let (dx, dy) = c.pos(1);
    let touching = |a: u8, b: u8| a.abs_diff(b) <= 9;
    assert!(touching(px, dx) && touching(py, dy), "beside the player: player {px},{py}, dog {dx},{dy}");
    assert!(!(px.abs_diff(dx) < 8 && py.abs_diff(dy) < 8), "but not on top of it: {px},{py} / {dx},{dy}");
    assert_eq!(c.actor(1, MDIR), 0xFF, "standing");
    let at = c.pos(1);
    c.frames(30);
    assert_eq!(c.pos(1), at, "it stays");
    // The player walks off: it follows again.
    c.hold(button::DOWN, 40);
    c.frames(60);
    let (px, py) = c.pos(0);
    let (dx, dy) = c.pos(1);
    assert!(touching(px, dx) && touching(py, dy), "followed: player {px},{py}, dog {dx},{dy}");
}

#[test]
fn wander_moves_about_and_stays_out_of_walls() {
    // Walls round a 10x8-cell pen (x 40-119, y 40-103).
    let mut rows = open_rows();
    for (y, r) in rows.iter_mut().enumerate() {
        let mut b = r.clone().into_bytes();
        if y == 4 || y == 13 {
            b[4..=15].fill(b'#');
        } else if (5..13).contains(&y) {
            b[4] = b'#';
            b[15] = b'#';
        }
        *r = String::from_utf8(b).unwrap();
    }
    let actors = r#""a_hen": { "name": "Hen", "sprite": "sp_box", "x": 72, "y": 64,
                  "movement": { "type": "wander", "speed": 1 } }"#;
    let b = compiled(&project("topdown", &rows, (20, 140), actors, ""));
    let Some(mut c) = Console::launch(&b) else { return };
    let mut seen = std::collections::HashSet::new();
    let mut walked = 0;
    for _ in 0..600 {
        c.frames(1);
        let (x, y) = c.pos(1);
        assert!((40..=112).contains(&x) && (40..=96).contains(&y), "inside the pen: {x},{y}");
        seen.insert((x, y));
        walked += (c.actor(1, MDIR) != 0xFF) as u32;
    }
    assert!(seen.len() > 30, "it wandered: {} places", seen.len());
    assert!(walked > 60 && walked < 600, "walking some of the time, not all: {walked}");
}

#[test]
fn hit_scripts_run_once_as_a_touch_starts() {
    // A patrolling ghost (not solid) walks through the player; a solid crate the player walks
    // into. Each counts its hits in v_hits / v_ouch.
    let actors = r#"
      "a_ghost": { "name": "Ghost", "sprite": "sp_box", "x": 20, "y": 40, "direction": "right", "solid": false,
                   "movement": { "type": "patrol", "speed": 1 },
                   "scripts": { "hit": [{ "id": "e_h1", "type": "var.add", "var": "v_hits", "value": 1 }] } },
      "a_crate": { "name": "Crate", "sprite": "sp_box", "x": 120, "y": 120,
                   "scripts": { "hit": [{ "id": "e_h2", "type": "var.add", "var": "v_ouch", "value": 1 }] } }"#;
    let b = compiled(&project("topdown", &open_rows(), (100, 40), actors, ""));
    let Some(mut c) = Console::launch(&b) else { return };
    // The ghost goes back and forth through the player: one hit each time a touch starts (the
    // hitboxes overlap or meet), however long it lasts.
    let touching = |c: &Console| c.actor(1, X).abs_diff(c.actor(0, X)) <= 8;
    let (h0, mut starts, mut was, mut during) = (c.var("v_hits"), 0, touching(&c), 0);
    for _ in 0..600 {
        c.frames(1);
        let now = touching(&c);
        starts += (now && !was) as i16;
        during += now as u32;
        was = now;
    }
    assert!(starts >= 2 && during >= 14 * starts as u32, "it passed through the player {starts} times, {during} frames");
    // A frame's catch-up can join a start to the tick before; the count matches within one.
    let hits = c.var("v_hits") - h0;
    assert!(hits.abs_diff(starts) <= 1 && hits >= 2, "a hit for each pass: {hits} for {starts}");

    // Walk down into the crate's column, then into it from above: it blocks, and touching counts.
    c.hold(button::DOWN, 2);
    let mut ok = false;
    for _ in 0..30 {
        c.hold(button::RIGHT, 1);
        if c.actor(0, X) >= 120 {
            ok = true;
            break;
        }
    }
    assert!(ok);
    c.sys.input_mut().buttons = button::DOWN;
    c.frames(120);
    c.sys.input_mut().buttons = 0;
    assert_eq!(c.actor(0, Y), 112, "stopped on top of the solid crate");
    assert_eq!(c.var("v_ouch"), 1, "one hit while it touches");
    // Off and on again: another.
    c.hold(button::UP, 10);
    c.hold(button::DOWN, 30);
    assert_eq!(c.var("v_ouch"), 2);
}

#[test]
fn projectiles_fly_hit_and_are_removed() {
    // B launches a bullet from the player (group 1) the way it faces, at 2 pixels a tick. A
    // target (hit by group 1) counts the hit and removes itself; a wall at column 20 stops
    // bullets; a ghost in group 2 lets them through.
    let mut rows = open_rows();
    for r in &mut rows[..10] {
        let mut b = r.clone().into_bytes();
        b[20] = b'#';
        *r = String::from_utf8(b).unwrap();
    }
    let actors = r#"
      "a_target": { "name": "Target", "sprite": "sp_box", "x": 120, "y": 100, "collisionGroup": "2", "hitBy": ["1"],
                    "scripts": { "hit": [
                      { "id": "e_t1", "type": "var.add", "var": "v_hits", "value": 1 },
                      { "id": "e_t2", "type": "actor.remove", "actor": "$self" } ] } },
      "a_ghost": { "name": "Ghost", "sprite": "sp_box", "x": 80, "y": 100, "solid": false, "hitBy": ["2"],
                   "scripts": { "hit": [{ "id": "e_g1", "type": "var.add", "var": "v_ouch", "value": 1 }] } }"#;
    let fire = r#", "scripts": { "init": [{ "id": "e_l", "type": "control.loop", "body": [
        { "id": "e_w", "type": "input.wait", "buttons": ["b"] },
        { "id": "e_f", "type": "actor.launch", "actor": "$player", "sprite": "sp_bullet", "speed": 2, "group": "1" } ] }] }"#;
    let b = compiled(&project("topdown", &rows, (20, 100), actors, fire));
    let Some(mut c) = Console::launch(&b) else { return };
    // Slot 3 is the first free one: after the player, the target and the ghost.
    assert!(!c.active(3));
    c.hold(button::B, 2);
    c.frames(1);
    assert!(c.active(3), "a bullet");
    let (bx, by) = c.pos(3);
    assert!((24..=36).contains(&bx) && by == 102, "from the player's centre: {bx},{by}");
    c.frames(10);
    assert!(c.actor(3, X) >= bx + 16, "flying right two pixels a tick: {}", c.actor(3, X));
    // Through the ghost (group 1 isn't what hits it), into the target.
    let mut gone = 0;
    for i in 0..80 {
        c.frames(1);
        if !c.active(3) {
            gone = i;
            break;
        }
    }
    assert!(gone > 0, "the bullet is gone");
    assert_eq!((c.var("v_hits"), c.var("v_ouch")), (1, 0), "it hit the target only");
    c.frames(2);
    assert!(!c.active(1), "the target removed itself");

    // The next one flies to the wall at x 160, which stops it, and nothing else is hit.
    c.hold(button::UP, 30); // up into rows 0-9, beside the wall
    c.hold(button::RIGHT, 1);
    let y = c.actor(0, Y);
    assert!(y < 80, "beside the wall: y {y}");
    c.hold(button::B, 2);
    let mut last = 0;
    for _ in 0..90 {
        c.frames(1);
        if !c.active(3) && !c.active(1) {
            break;
        }
        last = c.actor(3, X).max(c.actor(1, X));
    }
    assert!(!c.active(1) && !c.active(3), "removed at the wall");
    assert!((150..=156).contains(&last), "it got to the wall: x {last}");
    assert_eq!(c.var("v_hits"), 1);
}

#[test]
fn the_player_is_hit_by_enemy_bullets_and_lifetimes_end() {
    // A turret on the right fires left every 40 ticks (group 2); the player's hit script counts
    // them. A second launch with a lifetime of 10 ticks never gets far.
    let actors = r#"
      "a_turret": { "name": "Turret", "sprite": "sp_box", "x": 180, "y": 60, "direction": "left",
                    "scripts": { "init": [{ "id": "e_l", "type": "control.loop", "body": [
                      { "id": "e_w", "type": "control.wait", "ticks": 40 },
                      { "id": "e_f", "type": "actor.launch", "actor": "$self", "sprite": "sp_bullet", "speed": 3, "group": "2" } ] }] } },
      "a_short": { "name": "Short", "sprite": "sp_box", "x": 100, "y": 130, "direction": "left",
                   "scripts": { "init": [
                      { "id": "e_c", "type": "input.wait", "buttons": ["c"] },
                      { "id": "e_s", "type": "actor.launch", "actor": "$self", "sprite": "sp_bullet", "speed": 1, "group": "3", "lifetime": 10 } ] } }"#;
    let hit = r#", "playerHitBy": ["2"], "scripts": { "playerHit": [{ "id": "e_p", "type": "var.add", "var": "v_ouch", "value": 1 }] }"#;
    let b = compiled(&project("topdown", &open_rows(), (40, 60), actors, hit));
    let Some(mut c) = Console::launch(&b) else { return };
    let n0 = c.var("v_ouch");
    assert!(n0 >= 2, "the turret has been firing since the game started: {n0}");
    c.frames(400);
    let n = c.var("v_ouch") - n0;
    assert!((9..=11).contains(&n), "a bullet every 40 ticks hit the player: {n} in 400 frames");
    // C: the short-lived one is gone within its lifetime, a few pixels from where it started.
    c.hold(button::C, 2);
    let short = |c: &Console| (3..16).find(|&i| c.active(i) && c.actor(i, Y) > 120);
    let alive = count(&mut c, 30, |c| short(c).is_some());
    assert!((8..=12).contains(&alive), "lived about 10 ticks: {alive}");
}

#[test]
fn platformer_enemies_fall_and_patrol_their_platform() {
    // A solid platform at row 12 (y 96), columns 5-10 (x 40-87); the floor at row 19.
    let mut rows = open_rows();
    rows[19] = "#".repeat(25);
    rows[12] = format!("{}{}{}", ".".repeat(5), "#".repeat(6), ".".repeat(14));
    let actors = r#"
      "a_slug": { "name": "Slug", "sprite": "sp_box", "x": 60, "y": 20, "direction": "up",
                  "movement": { "type": "patrol", "speed": 1 } },
      "a_bat": { "name": "Bat", "sprite": "sp_box", "x": 150, "y": 20, "solid": false } "#;
    let b = compiled(&project("platformer", &rows, (20, 144), actors, ""));
    let Some(mut c) = Console::launch(&b) else { return };
    c.frames(60);
    assert_eq!((c.actor(1, Y), c.actor(1, GROUND)), (88, 1), "fell onto the platform");
    assert!(matches!(c.actor(1, DIR), 2 | 3), "facing across");
    assert_eq!(c.pos(2), (150, 20), "a static actor doesn't fall");
    let (mut lo, mut hi) = (255u8, 0u8);
    for _ in 0..300 {
        c.frames(1);
        assert_eq!(c.actor(1, Y), 88, "it never walks off");
        lo = lo.min(c.actor(1, X));
        hi = hi.max(c.actor(1, X));
    }
    assert_eq!((lo, hi), (40, 80), "from end to end of the platform");
}

#[test]
fn set_speed_changes_the_player_and_scripted_walks() {
    let actors = r#"
      "a_runner": { "name": "Runner", "sprite": "sp_box", "x": 20, "y": 20, "movement": { "type": "static", "speed": 4 },
                    "scripts": { "init": [{ "id": "e_m", "type": "actor.move_to", "actor": "$self", "x": 180, "y": 20 },
                                          { "id": "e_d", "type": "var.set", "var": "v_hits", "value": 1 }] } }"#;
    let fast = r#", "scripts": { "init": [{ "id": "e_s", "type": "actor.set_speed", "actor": "$player", "speed": 2 }] }"#;
    let b = compiled(&project("topdown", &open_rows(), (20, 100), actors, fast));
    let Some(mut c) = Console::launch(&b) else { return };
    // 160 pixels at 4 a tick: there in about 40 ticks, long before.
    assert_eq!(c.var("v_hits"), 1, "the runner got there");
    assert_eq!(c.pos(1), (180, 20));
    let x0 = c.actor(0, X);
    c.hold(button::RIGHT, 20);
    let moved = c.actor(0, X) - x0;
    assert!((36..=44).contains(&moved), "the player walks two pixels a tick: {moved} in 20 frames");
}

#[test]
fn movement_hits_and_launches_are_checked() {
    let rows = open_rows();
    let one = |actor: &str| errors(&project("topdown", &rows, (20, 100), actor, ""));
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "teleport" } }"#);
    assert!(e.contains("unknown movement \"teleport\""), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "wander", "speed": 0.3 } }"#);
    assert!(e.contains("a speed is 1/16 to 8"), "{e}");
    let e = one(r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "collisionGroup": "4" }"#);
    assert!(e.contains("unknown collision group \"4\""), "{e}");
    let e = one(
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0,
              "scripts": { "init": [{ "id": "e1", "type": "actor.remove", "actor": "$player" }] } }"#,
    );
    assert!(e.contains("the player can't be removed"), "{e}");
    let e = one(
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0,
              "scripts": { "init": [{ "id": "e1", "type": "actor.launch", "actor": "$self", "sprite": "sp_nope", "speed": 1 }] } }"#,
    );
    assert!(e.contains("no sprite \"sp_nope\""), "{e}");

    // What the scene's init script sets up.
    let b = compiled(&project(
        "topdown",
        &rows,
        (20, 100),
        r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "follow" }, "collisionGroup": "3",
                  "hitBy": ["player", "1"], "scripts": { "hit": [] } }"#,
        "",
    ));
    // The bytes and words after an opcode, whatever lines they are on.
    let after = |op: &str, n: usize| {
        let i = b.source.find(op).unwrap_or_else(|| panic!("no {op}"));
        let s = b.source[i..].replace(".db", " ").replace(".dw", " ").replace("w:", "");
        s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).take(n).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(after("OP_AMOVET", 4), "OP_AMOVET 1 2 $0080", "follow at the default half a pixel a tick");
    assert_eq!(after("OP_AHIT", 5), "OP_AHIT 1 8 3 g_hit_a", "group 3, hit by the player and group 1");
}

#[test]
fn scripted_moves_stop_at_walls_and_solid_actors() {
    // Four walkers head right from x 20 to 180: on row 2 into a wall (column 12, x 96), on
    // row 4 into the same wall without collide, at y 60 into a solid block at x 100, and at
    // y 100 into the player at x 100. Each sets a variable once its walk is over.
    let mut rows = open_rows();
    rows[2] = format!("{}#{}", ".".repeat(12), ".".repeat(12));
    rows[4] = rows[2].clone();
    let walk = |id: &str, y: i32, ev: &str, var: &str| {
        format!(
            r#""{id}": {{ "name": "{id}", "sprite": "sp_box", "x": 20, "y": {y}, "solid": false,
                 "scripts": {{ "init": [{ev}, {{ "id": "{id}_d", "type": "var.set", "var": "{var}", "value": 1 }}] }} }}"#
        )
    };
    let to = |id: &str, y: i32, collide: bool| format!(r#"{{ "id": "{id}_m", "type": "actor.move_to", "actor": "$self", "x": 180, "y": {y}, "collide": {collide} }}"#);
    let actors = [
        walk("a_wall", 16, &to("a_wall", 16, true), "v_hits"),
        walk("a_ghost", 32, &to("a_ghost", 32, false), "v_ouch"),
        walk("a_bump", 60, r#"{ "id": "a_bump_m", "type": "actor.move_by", "actor": "$self", "dx": 160, "dy": 0, "collide": true }"#, "v_a"),
        walk("a_meet", 100, &to("a_meet", 100, true), "v_b"),
        r#""a_block": { "name": "Block", "sprite": "sp_box", "x": 100, "y": 60 }"#.to_owned(),
    ]
    .join(",
");
    let mut f = project("topdown", &rows, (100, 100), &actors, "");
    let vars = r#""v_a": { "name": "a", "kind": "number" }, "v_b": { "name": "b", "kind": "number" },"#;
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""variables": {"#, &format!(r#""variables": {{ {vars}"#));
    f.0.insert("project.json".into(), pj.into_bytes());
    let b = compiled(&f);
    assert!(b.warnings.is_empty(), "collide is no longer warned about: {:?}", b.warnings);
    let mut c = Console::open(&b);
    c.frames(240);
    assert_eq!(c.pos(1), (88, 16), "stopped at the wall, its hitbox touching it");
    assert_eq!(c.pos(2), (180, 32), "without collide, through it");
    assert_eq!(c.pos(3), (92, 60), "stopped at the solid block");
    assert_eq!(c.pos(4), (92, 100), "stopped at the player");
    assert_eq!(c.pos(0), (100, 100), "who stays put");
    for (i, var) in [(1, "v_hits"), (2, "v_ouch"), (3, "v_a"), (4, "v_b")] {
        assert_eq!(c.var(var), 1, "walker {i}'s script went on once its walk was over");
        assert_eq!(c.actor(i, FLAGS) & 0x90, 0, "walker {i} is walking no more");
        assert_eq!(c.actor(i, DIR), 2, "walker {i} faces right, the way it tried");
    }
    let at = c.pos(1);
    c.frames(30);
    assert_eq!(c.pos(1), at, "and it stays");
}
