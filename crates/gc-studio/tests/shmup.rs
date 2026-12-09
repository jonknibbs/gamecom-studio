//! Shmup scenes (phase 7, milestone 3): the player flies eight ways keeping its facing, A fires
//! the project's shot (again every cooldown while held), the fly and zigzag patterns wrap round
//! the screen, and projectiles fly the diagonals. Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles, build};

const ACTORS: u16 = 0xE100;
const FLAGS: u16 = 0;
const X: u16 = 2;
const Y: u16 = 4;
const DIR: u16 = 15;

/// A shmup with a ship (8x8) starting at 96, 140 facing up, a shot (`shot`, the JSON of
/// `player.shot`, or none), a 4x4 bullet and an 8x8 box for enemies, and `v_hits`.
fn project(shot: &str, actors: &str, scene_extra: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "SHMUP", "programId": "0000" }},
  "start": {{ "scene": "sc_space", "x": 96, "y": 140, "direction": "up" }},
  "player": {{ "sprite": "sp_ship", "speed": 2{shot} }},
  "variables": {{ "v_hits": {{ "name": "hits", "kind": "number" }} }}
}}"#
        )
        .as_bytes(),
    );
    put(
        "scenes/space.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_space", "name": "Space", "type": "shmup",
  "background": "bg_plain", "actors": {{ {actors} }} {scene_extra} }}"#
        )
        .as_bytes(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    for (id, size) in [("ship", 8), ("box", 8), ("bullet", 4)] {
        put(&format!("sprites/{id}.png"), &encode_png(&Pens { w: size, h: size, px: vec![2; size * size] }, true));
        put(
            &format!("sprites/{id}.json"),
            format!(
                r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_{id}", "name": "{id}", "source": "sprites/{id}.png",
  "hitbox": {{ "x": 0, "y": 0, "w": {size}, "h": {size} }},
  "animations": {{ "idle": {{ "facings": {{ "all": [{{ "rect": {{ "x": 0, "y": 0, "w": {size}, "h": {size} }}, "origin": {{ "x": 0, "y": 0 }}, "duration": 10 }}] }} }} }} }}"#
            )
            .as_bytes(),
        );
    }
    f
}

const SHOT: &str = r#", "shot": { "sprite": "sp_bullet", "speed": 3, "cooldown": 10 }"#;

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

#[test]
fn the_ship_flies_eight_ways_facing_up() {
    let b = compiled(&project(SHOT, "", ""));
    let mut c = Console::launch(&b);
    assert_eq!((c.pos(0), c.actor(0, DIR)), ((96, 140), 1), "where it starts, facing up");
    c.hold(button::UP | button::LEFT, 10);
    let (x, y) = c.pos(0);
    assert!((76..=82).contains(&x) && (120..=126).contains(&y), "up and left two pixels a tick: {x},{y}");
    c.hold(button::RIGHT, 5);
    c.hold(button::DOWN, 5);
    assert_eq!(c.actor(0, DIR), 1, "it still faces up");
    // Kept on the screen.
    c.hold(button::UP, 120);
    assert_eq!(c.actor(0, Y), 0);
}

#[test]
fn a_fires_and_holding_it_fires_every_cooldown() {
    let b = compiled(&project(SHOT, "", ""));
    let mut c = Console::launch(&b);
    let bullets = |c: &Console| (1..16).filter(|&i| c.active(i)).count();
    assert_eq!(bullets(&c), 0);
    c.hold(button::A, 1);
    c.frames(1);
    assert_eq!(bullets(&c), 1, "one shot");
    let (x, y) = c.pos(1);
    assert!(x == 98 && (128..=138).contains(&y), "from the ship's middle, going up: {x},{y}");
    c.frames(5);
    assert!(c.actor(1, Y) < y - 10, "three pixels a tick");
    c.frames(60);
    assert_eq!(bullets(&c), 0, "gone at the top of the screen");

    // Held for 100 ticks: a shot every 10.
    let mut fired = 0;
    let mut was = [false; 16];
    c.sys.input_mut().buttons = button::A;
    for _ in 0..100 {
        c.frames(1);
        for (i, w) in was.iter_mut().enumerate().skip(1) {
            let now = c.active(i as u16);
            fired += (now && !*w) as u32;
            *w = now;
        }
    }
    c.sys.input_mut().buttons = 0;
    assert!((9..=11).contains(&fired), "about one shot every 10 ticks: {fired}");
}

#[test]
fn shots_hit_enemies_in_their_group() {
    let actors = r#""a_rock": { "name": "Rock", "sprite": "sp_box", "x": 96, "y": 40, "hitBy": ["1"],
        "scripts": { "hit": [
          { "id": "e_h1", "type": "var.add", "var": "v_hits", "value": 1 },
          { "id": "e_h2", "type": "actor.hide", "actor": "$self" } ] } }"#;
    let b = compiled(&project(SHOT, actors, ""));
    let mut c = Console::launch(&b);
    c.hold(button::A, 1);
    c.frames(60);
    assert_eq!(c.var("v_hits"), 1, "hit");
    assert_eq!(c.actor(1, FLAGS) & 2, 0, "and hidden");
    c.hold(button::A, 1);
    c.frames(60);
    assert_eq!(c.var("v_hits"), 1, "a hidden rock isn't hit");
}

#[test]
fn zigzag_and_fly_wrap_round_the_screen() {
    let actors = r#"
      "a_zig": { "name": "Zig", "sprite": "sp_box", "x": 40, "y": 0, "direction": "down", "solid": false,
                 "movement": { "type": "zigzag", "speed": 1, "width": 16 } },
      "a_fly": { "name": "Fly", "sprite": "sp_box", "x": 100, "y": 60, "direction": "left", "solid": false,
                 "movement": { "type": "fly", "speed": 2 } }"#;
    // A wall the fly goes through.
    let wall = r#", "collision": [ "....##...................", "....##...................", "....##...................",
        "....##...................", "....##...................", "....##...................", "....##...................",
        "....##...................", "....##...................", "....##...................", "....##...................",
        "....##...................", "....##...................", "....##...................", "....##...................",
        "....##...................", "....##...................", "....##...................", "....##...................",
        "....##..................." ]"#;
    let b = compiled(&project(SHOT, actors, wall));
    let mut c = Console::launch(&b);
    let (mut zx, mut zy, mut fx) = ((255u8, 0u8), (255u8, 0u8), (255u8, 0u8));
    let (mut zwraps, mut fwraps) = (0, 0);
    let (mut last_zy, mut last_fx) = (c.actor(1, Y), c.actor(2, X));
    for _ in 0..400 {
        c.frames(1);
        let (x, y) = c.pos(1);
        zx = (zx.0.min(x), zx.1.max(x));
        zy = (zy.0.min(y), zy.1.max(y));
        zwraps += (y < last_zy) as u32;
        last_zy = y;
        let x = c.actor(2, X);
        fx = (fx.0.min(x), fx.1.max(x));
        fwraps += (x > last_fx + 8) as u32;
        last_fx = x;
        assert_eq!(c.actor(2, Y), 60, "the fly keeps its row");
    }
    assert!(zx.1 - zx.0 <= 17 && zx.1 - zx.0 >= 15, "the zigzag sways 16 pixels: {zx:?}");
    assert_eq!(zy, (0, 152), "it flies down the whole screen");
    assert!(zwraps >= 1, "and comes back in at the top");
    assert_eq!(fx, (0, 192), "the fly crosses the screen, through the wall");
    assert!(fwraps >= 2, "and comes back in at the right: {fwraps}");
}

#[test]
fn projectiles_fly_the_diagonals() {
    let actors = r#""a_gun": { "name": "Gun", "sprite": "sp_box", "x": 20, "y": 20,
        "scripts": { "init": [{ "id": "e_g", "type": "control.loop", "body": [
          { "id": "e_w", "type": "input.wait", "buttons": ["b"] },
          { "id": "e_f", "type": "actor.launch", "actor": "$self", "sprite": "sp_bullet", "speed": 1, "direction": "down_right", "group": "2" } ] }] } }"#;
    let b = compiled(&project(SHOT, actors, ""));
    let mut c = Console::launch(&b);
    c.hold(button::B, 2);
    c.frames(1);
    let (x0, y0) = c.pos(2);
    assert_eq!(c.actor(2, DIR), 0, "facing down");
    c.frames(20);
    let (x1, y1) = c.pos(2);
    assert!(x1 > x0 + 15 && x1 - x0 == y1 - y0, "down and right alike: {x0},{y0} -> {x1},{y1}");
}

#[test]
fn shots_and_directions_are_checked() {
    let e = errors(&project(r#", "shot": { "sprite": "sp_nope", "speed": 3 }"#, "", ""));
    assert!(e.contains("player.shot: there is no sprite \"sp_nope\""), "{e}");
    let e = errors(&project(r#", "shot": { "sprite": "sp_bullet", "speed": 3, "direction": "sideways" }"#, "", ""));
    assert!(e.contains("unknown direction \"sideways\""), "{e}");
    let e = errors(&project(SHOT, r#""a": { "name": "A", "sprite": "sp_box", "x": 0, "y": 0, "movement": { "type": "zigzag", "width": 0 } }"#, ""));
    assert!(e.contains("width"), "{e}");
    // Without a shot, A does nothing; the ship's flags say shmup.
    let b = compiled(&project("", "", ""));
    assert!(b.source.contains("SHOT_SPRITE = $FF") && b.source.contains("F_SHMUP"));
}

/// A RAM label's address, from the build's symbols.
fn label(b: &Build, name: &str) -> u16 {
    let l = b.sym.lines().find(|l| l.ends_with(&format!(" {name}"))).unwrap_or_else(|| panic!("no {name}"));
    u16::from_str_radix(&l[3..7], 16).unwrap()
}

/// The shmup example's files, in memory.
fn example() -> gc_studio::MemFiles {
    fn walk(root: &std::path::Path, dir: &std::path::Path, f: &mut gc_studio::MemFiles) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, f);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                f.0.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shmup");
    let mut f = gc_studio::MemFiles::default();
    walk(&dir, &dir, &mut f);
    f
}

#[test]
fn the_example_plays() {
    plays(&example());
}

/// The same with the score printed at the top every half second (text.print over the
/// action): it still keeps up.
#[test]
fn the_example_plays_with_its_score_printed() {
    let mut f = example();
    // (Its line ends as checked out: CRLF where Git converts them.)
    let scene = String::from_utf8(f.0["scenes/space.json"].clone()).unwrap().replace("\r\n", "\n");
    // After the intro text, which waits for A, a loop at the end of the scene's init.
    let intro = r#""Arrows fly the ship. A fires. Saucers 10, darts 25!"
        ]
      }"#;
    let hud = r#", { "id": "e_hud", "type": "control.loop", "body": [
        { "id": "e_hud1", "type": "text.print", "text": "SCORE {$v_score}", "row": 0, "column": 0, "ink": "light" },
        { "id": "e_hud2", "type": "control.wait", "ticks": 30 } ] }"#;
    assert!(scene.contains(intro), "the intro as the example has it");
    let scene = scene.replacen(intro, &format!("{intro}{hud}"), 1);
    assert!(scene.contains("e_hud1"));
    f.0.insert("scenes/space.json".into(), scene.into_bytes());
    plays(&f);
}

fn plays(files: &gc_studio::MemFiles) {
    let b = build(files).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut c = Console::launch(&b);
    let text_open = label(&b, "text_open");
    let ticks = label(&b, "tick_count");
    assert_ne!(c.sys.peek(text_open), 0, "the intro text");
    c.hold(button::A, 3);
    c.frames(5);
    assert_eq!(c.sys.peek(text_open), 0, "closed with A");
    assert_eq!((c.var("v_score"), c.var("v_lives")), (0, 3));
    // Sweep left and right firing for 20 seconds: saucers are shot, and the logic keeps up
    // with every enemy, bomb and laser moving (a tick of logic per tick of the clock).
    let tick = |c: &Console| u16::from_be_bytes([c.sys.peek(ticks), c.sys.peek(ticks + 1)]);
    let (t0, f0) = (tick(&c), c.sys.frame());
    let mut busiest = 0;
    let mut hit = false; // a game over puts the lives back to 3, so watch them as it plays
    let mut best = 0; // and the score back to 0
    for i in 0..1200 {
        let way = if (i / 90) % 2 == 0 { button::LEFT } else { button::RIGHT };
        c.sys.input_mut().buttons = button::A | way;
        c.frames(1);
        busiest = busiest.max((1..16).filter(|&a| c.active(a)).count());
        hit |= c.var("v_lives") < 3;
        best = best.max(c.var("v_score"));
        if c.sys.peek(text_open) != 0 {
            // Game over: start again. A is held while it plays, so let go of it first: the
            // text box closes on a new press.
            c.hold(0, 1);
            c.hold(button::A, 3);
        }
    }
    c.sys.input_mut().buttons = 0;
    // The clock ticks a little faster than the LCD's frames (60.3 Hz against 59.73): a game
    // over's restart adds frames of its own, so compare with the frames that ran.
    let elapsed = tick(&c).wrapping_sub(t0) as u64;
    let frames = c.sys.frame() - f0;
    assert!((frames..=frames + frames / 40).contains(&elapsed), "the logic kept up: {elapsed} ticks in {frames} frames");
    assert!(busiest >= 8, "busy: {busiest} actors at once");
    assert!(best >= 100, "saucers and darts were shot: score {best}");
    // Whether a bomb found the ship in that sweep is down to timing; held fire, the saucers
    // live to drop more, and one hits within half a minute.
    for i in 0..1800 {
        if hit {
            break;
        }
        c.sys.input_mut().buttons = if (i / 90) % 2 == 0 { button::LEFT } else { button::RIGHT };
        c.frames(1);
        hit |= c.var("v_lives") < 3;
    }
    c.sys.input_mut().buttons = 0;
    assert!(hit, "and bombs hit the ship");
}
