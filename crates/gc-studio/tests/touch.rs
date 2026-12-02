//! Touch: a point-and-click scene (no player) whose script waits for a tap, touch regions with
//! tap scripts, the scene's script for a tap elsewhere, and the touch cell as engine values.
//! Runs under the real BIOS (skipped without it).

use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

const ACTORS: u16 = 0xE100;

fn project(scene_type: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        br#"{
  "format": "gcs-project", "version": 1,
  "cart": { "name": "TOUCH", "programId": "0000" },
  "start": { "scene": "sc_menu", "x": 100, "y": 100 },
  "player": { "sprite": "sp_box", "speed": 1 },
  "variables": {
    "v_waited": { "name": "waited", "kind": "number" },
    "v_hit": { "name": "hit", "kind": "number" },
    "v_col": { "name": "col", "kind": "number" },
    "v_row": { "name": "row", "kind": "number" },
    "v_count": { "name": "count", "kind": "number" },
    "v_tick": { "name": "tick", "kind": "number" }
  }
}"#,
    );
    let scene = r#"{ "format": "gcs-scene", "version": 1, "id": "sc_menu", "name": "Menu", "type": "TYPE",
  "background": "bg_plain",
  "touchRegions": {
    "tr_left": { "name": "Left", "col": 0, "row": 0, "cols": 3, "rows": 2, "scripts": { "tap": [
      { "id": "l0", "type": "actor.move_by", "actor": "$self", "dx": 8, "dy": 0 },
      { "id": "l1", "type": "var.set", "var": "v_hit", "value": 1 },
      { "id": "l2", "type": "var.set", "var": "v_col", "value": { "engine": "touch_col" } },
      { "id": "l3", "type": "var.set", "var": "v_row", "value": { "engine": "touch_row" } }
    ] } },
    "tr_right": { "name": "Right", "col": 10, "row": 8, "cols": 3, "rows": 2, "scripts": { "tap": [
      { "id": "r1", "type": "var.set", "var": "v_hit", "value": 2 },
      { "id": "r2", "type": "var.add", "var": "v_count", "value": 1 }
    ] } }
  },
  "scripts": {
    "init": [
      { "id": "i1", "type": "input.wait", "buttons": [], "touch": true },
      { "id": "i2", "type": "var.set", "var": "v_waited", "value": 1 }
    ],
    "touch": [
      { "id": "t1", "type": "var.set", "var": "v_hit", "value": 9 },
      { "id": "t2", "type": "var.set", "var": "v_tick", "value": { "engine": "tick" } }
    ]
  }
}"#
    .replace("TYPE", scene_type);
    put("scenes/menu.json", scene.as_bytes());
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#,
    );
    f
}

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

struct Console {
    sys: gc_core::System,
    map: Value,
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

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    /// Hold the stylus on a touch cell for `frames`, then lift it.
    fn tap(&mut self, col: u8, row: u8, frames: u32) {
        self.sys.input_mut().stylus = Some((col, row));
        self.frames(frames);
        self.sys.input_mut().stylus = None;
        self.frames(10);
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }
}

#[test]
fn taps_run_the_regions_scripts() {
    let b = compiled(&project("pointclick"));
    let Some(mut c) = Console::launch(&b) else { return };
    assert_eq!(c.sys.peek(ACTORS) & 1, 0, "a point-and-click scene has no player");
    assert_eq!((c.var("v_waited"), c.var("v_hit")), (0, 0), "waiting for a tap");

    c.tap(1, 1, 4);
    assert_eq!(c.var("v_waited"), 1, "the tap ended the wait");
    assert_eq!((c.var("v_hit"), c.var("v_col"), c.var("v_row")), (1, 1, 1), "the left region, and the cell");

    c.tap(6, 5, 4);
    assert_eq!(c.var("v_hit"), 9, "outside every region: the scene's touch script");
    let t0 = c.var("v_tick");
    c.frames(120);
    c.tap(6, 5, 4);
    let t1 = c.var("v_tick");
    assert!(t0 > 0 && (100..200).contains(&(t1 - t0)), "the tick count goes up with time: {t0}, {t1}");

    c.tap(12, 9, 60);
    assert_eq!((c.var("v_hit"), c.var("v_count")), (2, 1), "the right region, once for a long press");
    c.tap(11, 8, 4);
    assert_eq!(c.var("v_count"), 2);
}

#[test]
fn touch_works_in_top_down_scenes_too() {
    let b = compiled(&project("topdown"));
    let Some(mut c) = Console::launch(&b) else { return };
    assert_eq!(c.sys.peek(ACTORS) & 1, 1, "the player is there");
    c.tap(2, 1, 4);
    assert_eq!((c.var("v_waited"), c.var("v_hit"), c.var("v_col")), (1, 1, 2));
}

#[test]
fn touch_regions_off_the_grid_are_errors() {
    let mut f = project("pointclick");
    let s = String::from_utf8(f.0["scenes/menu.json"].clone()).unwrap().replace(r#""col": 10, "row": 8, "cols": 3"#, r#""col": 11, "row": 8, "cols": 3"#);
    f.0.insert("scenes/menu.json".into(), s.into_bytes());
    let e = build(&f).err().map(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
    assert!(e.contains("past the edge of the 13x10 touch grid"), "{e}");
}

#[test]
fn a_held_tap_leaves_the_pad_working() {
    // Every row and column: while the stylus is held, the D-pad still moves the player and no
    // other button appears pressed.
    let b = compiled(&project("topdown"));
    let Some(mut c) = Console::launch(&b) else { return };
    c.tap(1, 1, 4); // past the init script's wait
    const PAD2: u16 = 0xE005; // ram.s: ticks, done_ticks, back_page, bg_bank, pad, pad2
    for (col, row) in [(3, 9), (6, 8), (8, 9), (12, 9), (7, 4)] {
        let x0 = c.sys.peek(ACTORS + 2);
        c.sys.input_mut().stylus = Some((col, row));
        c.sys.input_mut().buttons = if x0 > 100 { gc_core::button::LEFT } else { gc_core::button::RIGHT };
        c.frames(20);
        assert_eq!(c.sys.peek(PAD2), 0x80, "cell {col},{row}: only the tap is down");
        c.sys.input_mut().buttons = 0;
        c.sys.input_mut().stylus = None;
        c.frames(10);
        assert_ne!(c.sys.peek(ACTORS + 2), x0, "cell {col},{row}: the player moved");
    }
}

#[test]
fn no_one_talks_without_a_player() {
    // Someone right below where the hidden player's record sits: A must not start their script.
    let mut f = project("pointclick");
    let s = String::from_utf8(f.0["scenes/menu.json"].clone()).unwrap().replace(
        r#""background": "bg_plain","#,
        r#""background": "bg_plain",
  "actors": { "a_man": { "name": "Man", "sprite": "sp_box", "x": 100, "y": 106,
    "scripts": { "interact": [{ "id": "m1", "type": "var.set", "var": "v_count", "value": 50 }] } } },"#,
    );
    f.0.insert("scenes/menu.json".into(), s.into_bytes());
    let Some(mut c) = Console::launch(&compiled(&f)) else { return };
    for _ in 0..3 {
        c.sys.input_mut().buttons = gc_core::button::A;
        c.frames(3);
        c.sys.input_mut().buttons = 0;
        c.frames(10);
    }
    assert_eq!(c.var("v_count"), 0);

    // The same scene walking around: the player faces down onto the man and talks.
    let mut f2 = f.clone();
    let s = String::from_utf8(f2.0["scenes/menu.json"].clone()).unwrap().replace("pointclick", "topdown");
    f2.0.insert("scenes/menu.json".into(), s.into_bytes());
    let mut c = Console::launch(&compiled(&f2)).unwrap();
    c.sys.input_mut().buttons = gc_core::button::A;
    c.frames(3);
    c.sys.input_mut().buttons = 0;
    c.frames(10);
    assert_eq!(c.var("v_count"), 50, "the check above means something");
}
