//! Scrolling (phase 7, milestone 4): scenes larger than the screen, the camera following the
//! player and kept inside the scene, backgrounds in 256x256 blocks drawn in up to four pieces,
//! actors cut at the screen's edges, and 16-bit positions for walls, talking and triggers.
//! Every check compares the whole screen with the background at the camera plus the actors.
//! Runs under the real BIOS (skipped without it).

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles, build};

/// The background's pen at a world pixel: diagonal bands, so any shift shows.
fn pen(x: usize, y: usize) -> u8 {
    ((x / 8 + 2 * (y / 8)) % 4) as u8
}

/// A scene `w` x `h` with an 8x8 box for the player (at `start`) and `actors`; `wall_col` makes
/// a column of solid cells; `extra` goes into the scene's JSON.
fn project(w: usize, h: usize, start: (usize, usize), wall_col: Option<usize>, actors: &str, extra: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "SCROLL", "programId": "0000" }},
  "start": {{ "scene": "sc_big", "x": {}, "y": {}, "direction": "right" }},
  "player": {{ "sprite": "sp_box", "speed": 2 }},
  "variables": {{ "v_talks": {{ "name": "talks", "kind": "number" }}, "v_far": {{ "name": "far", "kind": "number" }} }}
}}"#,
            start.0, start.1
        )
        .as_bytes(),
    );
    let rows: Vec<String> = (0..h / 8)
        .map(|_| format!("\"{}\"", (0..w / 8).map(|c| if Some(c) == wall_col { '#' } else { '.' }).collect::<String>()))
        .collect();
    put(
        "scenes/big.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_big", "name": "Big", "type": "topdown", "background": "bg_big",
  "collision": [{}], "actors": {{ {actors} }} {extra} }}"#,
            rows.join(",")
        )
        .as_bytes(),
    );
    put(
        "backgrounds/big.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_big", "name": "Big", "source": "backgrounds/big.png" }"#,
    );
    let px = (0..h).flat_map(|y| (0..w).map(move |x| pen(x, y))).collect();
    put("backgrounds/big.png", &encode_png(&Pens { w, h, px }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 8, h: 8, px: vec![2; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
  "hitbox": { "x": 0, "y": 0, "w": 8, "h": 8 },
  "animations": { "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } } } }"#,
    );
    f
}

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

struct Console {
    sys: gc_core::System,
    b: Build,
    map: gc_studio::json::Value,
}

impl Console {
    fn launch(b: Build) -> Option<Console> {
        let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
        let mut sys = gc_core::System::new(gc_core::Bios::find_in_dir(&dir).ok()?);
        sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
        let map = gc_studio::json::parse(&b.map).unwrap();
        let mut c = Console { sys, b, map };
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

    fn hold(&mut self, buttons: u16, n: u32) {
        self.sys.input_mut().buttons = buttons;
        self.frames(n);
        self.sys.input_mut().buttons = 0;
    }

    fn word(&self, name: &str) -> u16 {
        let a = self.b.label(name).unwrap_or_else(|| panic!("no {name}"));
        u16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn camera(&self) -> (usize, usize) {
        (self.word("cam_x") as usize, self.word("cam_y") as usize)
    }

    /// Actor `i`'s world position (its hitbox's top-left), 16-bit.
    fn pos(&self, i: u16) -> (usize, usize) {
        let a = 0xE100 + 32 * i;
        let ext = a + 0x800;
        (
            u16::from_be_bytes([self.sys.peek(ext + 25), self.sys.peek(a + 2)]) as usize,
            u16::from_be_bytes([self.sys.peek(ext + 26), self.sys.peek(a + 4)]) as usize,
        )
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(gc_studio::json::Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    /// The screen must be the background at the camera, with each active actor's 8x8 box (pen
    /// 2) cut at the screen's edges.
    fn check_screen(&mut self) {
        self.frames(4); // both pages drawn with this camera
        let (cx, cy) = self.camera();
        let pal = gc_core::system::lcd_palette(self.sys.peek(gc_core::regs::LCDC));
        let fb = self.sys.framebuffer().to_vec();
        let boxes: Vec<(usize, usize)> = (0..16).filter(|&i| self.sys.peek(0xE100 + 32 * i) & 3 == 3).map(|i| self.pos(i)).collect();
        for y in 0..160 {
            for x in 0..200 {
                let (wx, wy) = (cx + x, cy + y);
                let in_box = boxes.iter().any(|&(bx, by)| (bx..bx + 8).contains(&wx) && (by..by + 8).contains(&wy));
                let want = if in_box { 2 } else { pen(wx, wy) };
                assert_eq!(fb[y * 200 + x], pal[want as usize], "screen pixel ({x},{y}), world ({wx},{wy}), camera {cx},{cy}");
            }
        }
    }
}

#[test]
fn the_camera_follows_across_a_wide_scene() {
    // 600x160: three blocks across (256, 256, 88). A wall at column 60 (x 480).
    let b = compiled(&project(600, 160, (20, 76), Some(60), "", ""));
    let Some(mut c) = Console::launch(b) else { return };
    assert_eq!((c.pos(0), c.camera()), ((20, 76), (0, 0)), "the camera stays at the scene's left");
    c.check_screen();
    // Right: the camera keeps the player's centre (x + 4) in the middle of the screen.
    c.hold(button::RIGHT, 100);
    let (x, _) = c.pos(0);
    assert!((214..=226).contains(&x), "two pixels a tick: {x}");
    assert_eq!(c.camera().0, x + 4 - 100, "centred");
    c.check_screen(); // across the edge of the first block: two pieces
    // On to the wall at x 480: the player stops there, still centred (472 + 4 - 100).
    c.hold(button::RIGHT, 200);
    assert_eq!(c.pos(0).0, 480 - 8, "stopped by the wall at x 480");
    assert_eq!(c.camera().0, 376, "centred on the player");
    c.check_screen();
    // All the way back.
    c.hold(button::LEFT, 300);
    assert_eq!((c.pos(0).0, c.camera().0), (0, 0));
    c.check_screen();
}

#[test]
fn a_view_across_four_blocks_and_actors_cut_at_the_edges() {
    // 520x520: the view at the middle crosses the blocks' corner at 256, 256.
    let actors = r#""a_npc": { "name": "Npc", "sprite": "sp_box", "x": 300, "y": 240, "solid": false }"#;
    let b = compiled(&project(520, 520, (100, 100), None, actors, ""));
    let Some(mut c) = Console::launch(b) else { return };
    c.check_screen();
    c.hold(button::RIGHT | button::DOWN, 80); // to about 260, 260
    let (x, y) = c.pos(0);
    assert!(x > 200 && y > 200, "{x},{y}");
    let (cx, cy) = c.camera();
    assert!(cx < 256 && cx + 200 > 256 && cy < 256 && cy + 160 > 256, "the view crosses the corner: {cx},{cy}");
    c.check_screen();
    // Walk until the NPC (x 300) is partly off the screen's left edge: it is cut, not moved.
    for _ in 0..200 {
        c.hold(button::RIGHT, 1);
        let cx = c.camera().0;
        if cx > 300 - 4 && cx < 300 + 2 {
            break;
        }
    }
    let cx = c.camera().0;
    assert!((297..302).contains(&cx), "the NPC straddles the left edge: camera {cx}");
    c.check_screen();
}

#[test]
fn walls_talk_and_triggers_work_far_into_the_scene() {
    // An NPC at x 500 to talk to, and a trigger at x 560 that counts.
    let actors = r#""a_far": { "name": "Far", "sprite": "sp_box", "x": 520, "y": 76,
        "scripts": { "interact": [{ "id": "e_t", "type": "var.add", "var": "v_talks", "value": 1 }] } }"#;
    let trig = r#", "triggers": { "t_end": { "name": "End", "rect": { "x": 560, "y": 0, "w": 40, "h": 160 },
        "scripts": { "enter": [{ "id": "e_e", "type": "var.add", "var": "v_far", "value": 1 }] } } }"#;
    let b = compiled(&project(600, 160, (480, 76), None, actors, trig));
    let Some(mut c) = Console::launch(b) else { return };
    c.hold(button::RIGHT, 40);
    assert_eq!(c.pos(0).0, 520 - 8, "the solid NPC stops the player");
    c.hold(button::A, 2);
    c.frames(5);
    assert_eq!(c.var("v_talks"), 1, "talked to across the 256-pixel line");
    c.hold(button::UP, 20);
    c.hold(button::RIGHT, 40);
    assert!(c.pos(0).0 >= 560, "{:?}", c.pos(0));
    assert_eq!(c.var("v_far"), 1, "the trigger at x 560");
    assert_eq!(c.camera().0, 400);
}

#[test]
fn scrolling_keeps_up_in_the_emulator() {
    // Walking right across a wide scene, the camera moves every tick: each frame redraws the
    // whole background. The logic must still run a tick per tick; report how often the pages
    // flip (the emulator's DMA model; hardware numbers come from the calibration ROM).
    let b = compiled(&project(2040, 160, (8, 76), None, "", ""));
    let Some(mut c) = Console::launch(b) else { return };
    let page = c.b.label("back_page").unwrap();
    let t0 = c.word("tick_count");
    let mut flips = 0;
    let mut last = c.sys.peek(page);
    c.sys.input_mut().buttons = button::RIGHT;
    for _ in 0..300 {
        c.frames(1);
        let p = c.sys.peek(page);
        flips += (p != last) as u32;
        last = p;
    }
    c.sys.input_mut().buttons = 0;
    let ticks = c.word("tick_count").wrapping_sub(t0);
    eprintln!("scrolling: {flips} page flips and {ticks} ticks in 300 frames; camera {:?}", c.camera());
    assert!((300..=310).contains(&ticks), "the logic kept up: {ticks} ticks");
    assert!(c.camera().0 > 500, "it scrolled: {:?}", c.camera());
    assert!(flips >= 140, "at least a new picture every other frame: {flips}");
}

#[test]
fn the_example_trail_scrolls() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/scroller");
    let b = build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.summary.contains("4 image banks"), "800x160 is four blocks across: {}", b.summary);
    let Some(mut c) = Console::launch(b) else { return };
    c.hold(button::A, 3); // the intro text
    c.frames(5);
    // Right, jumping every so often (over the steps): the camera follows along the trail.
    let mut furthest = 0;
    for i in 0..900 {
        let jump = if i % 40 < 12 { button::A } else { 0 };
        c.hold(button::RIGHT | jump, 1);
        furthest = furthest.max(c.camera().0);
        assert_eq!(c.camera().1, 0, "a trail one screen high doesn't scroll down");
        assert!(c.camera().0 <= 600, "the camera stays inside the 800-pixel trail");
        if c.sys.peek(c.b.label("text_open").unwrap()) != 0 {
            c.hold(button::A, 3);
        }
    }
    assert!(furthest > 100, "the trail scrolled: the camera got to {furthest}");
}
