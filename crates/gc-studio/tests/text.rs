//! Text at the top of the screen, choices of 3 and 4 options two to a line (the D-pad moving
//! across and down, B's cancel), and options picked with a tap. Runs under the open BIOS.

use gc_core::{Bios, Cart, System, button};
use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

const W: usize = 200;

fn project(events: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        br#"{
  "format": "gcs-project", "version": 1,
  "cart": { "name": "TEXT", "programId": "0000" },
  "start": { "scene": "sc_main", "x": 100, "y": 80 },
  "player": { "sprite": "sp_box", "speed": 1 },
  "variables": {
    "v_a": { "name": "a", "kind": "number", "initial": -1 },
    "v_b": { "name": "b", "kind": "number", "initial": -1 },
    "v_c": { "name": "c", "kind": "number", "initial": -1 },
    "v_d": { "name": "d", "kind": "number", "initial": -1 },
    "v_e": { "name": "e", "kind": "number", "initial": -1 },
    "v_done": { "name": "done", "kind": "number" }
  }
}"#,
    );
    let scene = r#"{ "format": "gcs-scene", "version": 1, "id": "sc_main", "name": "Main", "type": "pointclick",
  "background": "bg_plain", "scripts": { "init": [ EVENTS ] } }"#
        .replace("EVENTS", events);
    put("scenes/main.json", scene.as_bytes());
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

fn errors_of(files: &MemFiles) -> String {
    match build(files) {
        Ok(_) => String::new(),
        Err(f) => f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"),
    }
}

struct Run {
    sys: System,
    map: Value,
}

impl Run {
    fn start(b: &Build) -> Run {
        let img = gc_studio::bios::images();
        let mut sys = System::new(Bios::from_bytes(&img.internal, &img.kernel).unwrap());
        sys.insert_cart(0, Cart::from_bytes(&b.rom).unwrap());
        let mut r = Run { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        r.frames(90);
        r
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    fn press(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        self.frames(3);
        self.sys.input_mut().buttons = 0;
        self.frames(6);
    }

    fn tap(&mut self, col: u8, row: u8) {
        self.sys.input_mut().stylus = Some((col, row));
        self.frames(4);
        self.sys.input_mut().stylus = None;
        self.frames(6);
    }

    /// Save the screen as a PNG in the temp folder, for looking at.
    fn shot(&self, name: &str) {
        let path = std::env::temp_dir().join(format!("gcs-text-{name}.png"));
        std::fs::write(path, gc_core::png::encode_rgba(200, 160, &self.sys.framebuffer_rgba())).unwrap();
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    /// Whether anything but the plain background shows in screen rows `rows`.
    fn drawn(&self, rows: std::ops::Range<usize>) -> bool {
        let fb = self.sys.framebuffer();
        let bg = fb[W * 80 + 100];
        rows.flat_map(|y| (0..W).map(move |x| (x, y))).any(|(x, y)| fb[y * W + x] != bg)
    }
}

#[test]
fn text_shows_at_the_top_and_closes() {
    let b = compiled(&project(
        r#"{ "id": "t1", "type": "text.show", "position": "top", "pages": ["Up here", "Still up here"] },
           { "id": "t2", "type": "text.show", "pages": ["Down here"] },
           { "id": "t3", "type": "var.set", "var": "v_done", "value": 1 }"#,
    ));
    let mut r = Run::start(&b);
    r.shot("top");
    assert!(r.drawn(0..52), "the box is at the top");
    assert!(!r.drawn(52..160), "and only there");
    r.press(button::A);
    assert!(r.drawn(0..52) && !r.drawn(52..160), "the second page is at the top too");
    r.press(button::A);
    assert!(!r.drawn(0..108) && r.drawn(108..160), "TEXT is at the bottom, and the top box is gone");
    r.press(button::A);
    r.frames(4);
    assert!(!r.drawn(0..160), "closed");
    assert_eq!(r.var("v_done"), 1);
}

const FOUR: &str = r#""options": ["North", "East", "South", "West"]"#;

#[test]
fn three_and_four_options_two_to_a_line() {
    let b = compiled(&project(&format!(
        r#"{{ "id": "c1", "type": "text.choice", "var": "v_a", "prompt": "Which way?", {FOUR} }},
           {{ "id": "c2", "type": "text.choice", "var": "v_b", "prompt": "Again", {FOUR} }},
           {{ "id": "c3", "type": "text.choice", "var": "v_c", "options": ["One", "Two", "Three"] }},
           {{ "id": "c4", "type": "text.choice", "var": "v_d", "options": ["One", "Two", "Three"] }},
           {{ "id": "c5", "type": "text.choice", "var": "v_e", "prompt": "Quit?", {FOUR}, "cancel": 3 }},
           {{ "id": "c6", "type": "var.set", "var": "v_done", "value": 1 }}"#
    )));
    let mut r = Run::start(&b);
    assert!(r.drawn(108..160));
    r.shot("four");
    // Right, then down: the fourth. Left and up past the edges do nothing.
    r.press(button::LEFT);
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::DOWN);
    r.shot("four-west");
    assert_eq!(r.var("v_a"), -1, "still choosing");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 3, "East, then down to West");
    // Down, then left (nothing: already in the left column), up, right, down, left.
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::A);
    assert_eq!(r.var("v_b"), 2, "round the square to South");
    // Three: there is no fourth to go right to.
    r.press(button::DOWN);
    r.press(button::RIGHT);
    r.press(button::A);
    assert_eq!(r.var("v_c"), 2, "Three, and right from it does nothing");
    // Nor down from the second.
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::A);
    assert_eq!(r.var("v_d"), 1, "Two, and down from it does nothing");
    // B picks the cancel option.
    r.press(button::RIGHT);
    r.sys.input_mut().buttons = button::B;
    r.frames(3);
    r.sys.input_mut().buttons = 0;
    r.frames(6);
    assert_eq!(r.var("v_e"), 3, "B: the cancel option");
    assert_eq!(r.var("v_done"), 1);
    r.frames(4);
    assert!(!r.drawn(0..160), "the box is closed");
}

#[test]
fn a_tap_picks_an_option() {
    let b = compiled(&project(&format!(
        r#"{{ "id": "c1", "type": "text.choice", "var": "v_a", "prompt": "Tap one", {FOUR} }},
           {{ "id": "c2", "type": "text.choice", "var": "v_b", "prompt": "Tap one", {FOUR} }},
           {{ "id": "c3", "type": "text.choice", "var": "v_c", "prompt": "Yes or no?", "options": ["Yes", "No"] }},
           {{ "id": "c4", "type": "text.choice", "var": "v_d", "prompt": "Yes or no?", "options": ["Yes", "No"] }},
           {{ "id": "c5", "type": "var.set", "var": "v_done", "value": 1 }}"#
    )));
    let mut r = Run::start(&b);
    // The prompt and the screen above the box pick nothing.
    r.tap(3, 7);
    r.tap(3, 2);
    assert_eq!(r.var("v_a"), -1, "taps off the options");
    // Options are on text lines 1 and 2: touch rows 8 and 9; columns from 7 are the right ones.
    r.tap(9, 9);
    assert_eq!(r.var("v_a"), 3, "bottom right: West");
    r.tap(2, 8);
    assert_eq!(r.var("v_b"), 0, "top left: North");
    r.tap(5, 9);
    assert_eq!(r.var("v_c"), 1, "the second line: No");
    r.tap(11, 8);
    assert_eq!(r.var("v_d"), 0, "the first line, anywhere across: Yes");
    assert_eq!(r.var("v_done"), 1);
}

#[test]
fn the_compiler_checks_choices_and_positions() {
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["One", "Two", "Three", "Four", "Five"] }"#));
    assert!(e.contains("2 to 4 options"), "{e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["A long option", "Two", "Three"] }"#));
    assert!(e.is_empty(), "13 characters fit: {e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["A longer option", "Two", "Three"] }"#));
    assert!(e.contains("1 to 13 characters") && e.contains("two share a line"), "{e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["A longer option is fine", "with two"] }"#));
    assert!(e.is_empty(), "{e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["One", "Two", "Three"], "cancel": 3 }"#));
    assert!(e.contains("cancel"), "a cancel past the last option: {e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "prompt": "Two lines of prompt is one more than a choice of three has room for", "options": ["One", "Two", "Three"] }"#));
    assert!(e.contains("1 fit"), "the prompt has one line: {e}");
    let e = errors_of(&project(r#"{ "id": "t1", "type": "text.show", "position": "middle", "pages": ["Hi"] }"#));
    assert!(e.contains("top or bottom"), "{e}");
}

/// The text bank (engine/text.s) runs at 6000 in place of bank $21, so the engine reaches it
/// only through the tx_ routines, which must sit below $6000, and it may only call engine
/// routines below $6000 too. Every call or jump out of text.s is checked against the build.
#[test]
fn the_text_bank_reaches_only_what_stays_mapped() {
    let b = compiled(&project(r#"{ "id": "t1", "type": "text.show", "pages": ["Hi"] }"#));
    let at = |name: &str| -> (String, u16) {
        let line = b.sym.lines().find(|l| l.split_once(' ').is_some_and(|(_, n)| n == name)).unwrap_or_else(|| panic!("no {name}"));
        let (bank, addr) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
        (bank.to_owned(), u16::from_str_radix(addr, 16).unwrap())
    };
    let text_bank = at("show_text").0;
    assert!(at("show_text").1 >= 0x6000, "the text bank runs at 6000");
    assert!(at("tx_end").1 < 0x6000, "the tx_ routines are below 6000: {:04X}", at("tx_end").1);
    let src = gc_studio::engine::SOURCES.iter().find(|(n, _)| *n == "text.s").unwrap().1;
    let own: Vec<&str> = src.lines().filter_map(|l| l.split_once(':').map(|(n, _)| n.trim())).filter(|n| !n.is_empty() && !n.starts_with(';') && !n.starts_with('.') && !n.contains(' ')).collect();
    let mut outside = 0;
    for l in src.lines() {
        let l = l.split(';').next().unwrap().trim();
        let Some(target) = l.strip_prefix("call ").or_else(|| l.strip_prefix("jmp ")).map(|t| t.rsplit(',').next().unwrap().trim()) else { continue };
        if target.starts_with('.') || own.contains(&target) {
            continue;
        }
        let (bank, addr) = at(target);
        assert!(bank != text_bank && addr < 0x6000, "text.s calls {target} at {bank}:{addr:04X}, which isn't mapped while the text bank is");
        outside += 1;
    }
    assert!(outside >= 4, "the check sees text.s's calls out ({outside})");
}

#[test]
fn a_number_is_entered_with_the_d_pad() {
    let b = compiled(&project(
        r#"{ "id": "n0", "type": "var.set", "var": "v_a", "value": 5 },
           { "id": "n1", "type": "text.number", "var": "v_a", "prompt": "How many apples? {$v_c}", "min": 0, "max": 99 },
           { "id": "n2", "type": "text.number", "var": "v_b", "prompt": "Below zero", "min": -50, "max": -10 },
           { "id": "n3", "type": "var.set", "var": "v_c", "value": 32767 },
           { "id": "n4", "type": "text.number", "var": "v_c", "min": -32768, "max": 32767 },
           { "id": "n5", "type": "var.set", "var": "v_d", "value": -32768 },
           { "id": "n6", "type": "text.number", "var": "v_d", "min": -32768, "max": 32767 },
           { "id": "n7", "type": "var.set", "var": "v_done", "value": 1 }"#,
    ));
    let mut r = Run::start(&b);
    assert!(r.drawn(108..160) && !r.drawn(0..108), "in the box at the bottom");
    r.shot("number");
    // It starts at the variable's value: 5. Up 1, Right 10, Down 1, Left 10, kept at 0 or more.
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::LEFT);
    assert_eq!(r.var("v_a"), 5, "nothing is stored until A");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 0, "5 + 1 + 10 - 2 - 20, kept at the least, 0");
    // Starting at 0, outside -50..-10: it starts at -10. Down to -11, Left to -21.
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.shot("number-negative");
    r.press(button::A);
    assert_eq!(r.var("v_b"), -21);
    // The biggest number: Up and Right keep it there. Then the smallest.
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::A);
    assert_eq!(r.var("v_c"), 32767);
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::A);
    assert_eq!(r.var("v_d"), -32768);
    assert_eq!(r.var("v_done"), 1);
    r.frames(4);
    assert!(!r.drawn(0..160), "closed");
}

#[test]
fn a_held_direction_repeats() {
    let b = compiled(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "min": 0, "max": 500 }"#));
    let mut r = Run::start(&b);
    // v_a starts at -1, so the entry starts at 0. Right held: 10 at once, then after 20 ticks
    // every 4: 10 at 0, 20, 24, 28 and 32 ticks: 50 after 34 ticks.
    r.sys.input_mut().buttons = button::RIGHT;
    r.frames(34);
    r.sys.input_mut().buttons = 0;
    r.frames(3);
    r.press(button::A);
    let v = r.var("v_a");
    assert!((40..=60).contains(&v), "about 50 after a little over half a second: {v}");
    assert_eq!(v % 10, 0);
}

#[test]
fn the_compiler_checks_numbers() {
    let e = errors_of(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "min": 10, "max": 9 }"#));
    assert!(e.contains("less than the least"), "{e}");
    let e = errors_of(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "prompt": "A prompt that runs on for long enough to need three lines of the text box, which is too many here", "min": 0, "max": 9 }"#));
    assert!(e.contains("2 fit"), "the prompt has two lines: {e}");
    let e = errors_of(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "min": 0, "max": 40000 }"#));
    assert!(e.contains("outside"), "{e}");
}
