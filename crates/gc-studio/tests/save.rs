//! Saves: a game that loads its save, changes it and saves again, played across three
//! power-ups of the console with the battery RAM kept, then with a new layout version, and
//! the errors for saves that can't work. Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

/// The BIOS's records of save data, kept by the console's battery.
const BATTERY: std::ops::Range<u16> = 0xFC60..0xFEE0;

fn project(version: u32, init: &str) -> MemFiles {
    project_with_id(version, init, "5A17")
}

fn project_with_id(version: u32, init: &str, id: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "SAVES", "programId": "{id}" }},
  "start": {{ "scene": "sc_main", "x": 100, "y": 100 }},
  "player": {{ "sprite": "sp_box", "speed": 1 }},
  "save": {{ "layoutVersion": {version} }},
  "variables": {{
    "v_boots": {{ "name": "boots", "kind": "number", "min": 0, "max": 255, "saved": true }},
    "v_score": {{ "name": "score", "kind": "number", "min": -500, "max": 1500, "saved": true }},
    "v_lives": {{ "name": "lives", "kind": "number", "saved": true }},
    "v_temp": {{ "name": "temp", "kind": "number" }},
    "f_key": {{ "name": "key", "kind": "flag", "saved": true }},
    "f_loaded": {{ "name": "loaded", "kind": "flag" }}
  }}
}}"#
        )
        .into(),
    );
    put(
        "scenes/main.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_main", "name": "Main", "type": "topdown",
                 "background": "bg_plain", "scripts": {{ "init": {init} }} }}"#
        )
        .into(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#.to_vec(),
    );
    put("backgrounds/plain.png", encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#
            .to_vec(),
    );
    f
}

/// Load the save if there is one, change every saved variable, save, then change one again
/// (that change isn't saved).
const PLAY: &str = r#"[
  { "id": "e1", "type": "save.if_saved", "then": [
    { "id": "e2", "type": "save.load" },
    { "id": "e3", "type": "flag.set", "flag": "f_loaded", "value": true }
  ] },
  { "id": "e4", "type": "var.add", "var": "v_boots", "value": 1 },
  { "id": "e5", "type": "var.add", "var": "v_score", "value": 123 },
  { "id": "e6", "type": "var.add", "var": "v_lives", "value": -1000 },
  { "id": "e7", "type": "flag.toggle", "flag": "f_key" },
  { "id": "e8", "type": "var.set", "var": "v_temp", "value": 55 },
  { "id": "e9", "type": "save.save" },
  { "id": "e10", "type": "var.set", "var": "v_boots", "value": 99 }
]"#;

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

struct Console {
    sys: gc_core::System,
    map: Value,
}

impl Console {
    /// Power on with `battery` in the battery RAM, launch the game and let its script run.
    fn play(b: &Build, battery: &[u8]) -> Console {
        let sys = common::launch(&b.rom, |sys| {
            for (a, &v) in BATTERY.zip(battery) {
                sys.poke(a, v);
            }
        });
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        c.frames(500);
        c
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    fn battery(&self) -> Vec<u8> {
        BATTERY.map(|a| self.sys.peek(a)).collect()
    }

    fn addr(&self, id: &str) -> u16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap_or_else(|| panic!("{id} in the map"));
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        u16::from_str_radix(a, 16).unwrap()
    }

    fn var(&self, id: &str) -> i16 {
        let a = self.addr(id);
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn flag(&self, id: &str) -> bool {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Num(bit)) = v.get("bit") else { panic!() };
        self.sys.peek(self.addr(id)) >> *bit as u8 & 1 != 0
    }

    /// boots, score, lives, key, loaded.
    fn state(&self) -> (i16, i16, i16, bool, bool) {
        (self.var("v_boots"), self.var("v_score"), self.var("v_lives"), self.flag("f_key"), self.flag("f_loaded"))
    }
}

#[test]
fn a_save_lasts_across_power_ups() {
    let b = compiled(&project(1, PLAY));
    assert_eq!(b.usage.save_bits, 8 + 11 + 16 + 1, "boots 0-255, score -500..1500, lives unranged, key");
    let first = Console::play(&b, &[0; 0x280]);
    assert_eq!(first.state(), (99, 123, -1000, true, false), "no save yet: the else part, then saved");
    assert_eq!(first.var("v_temp"), 55);

    // The battery keeps the record; a new power-up loads it.
    let second = Console::play(&b, &first.battery());
    assert_eq!(second.state(), (99, 246, -2000, false, true), "loaded boots 1, score 123, lives -1000, key on");
    let third = Console::play(&b, &second.battery());
    assert_eq!(third.state(), (99, 369, -3000, true, true), "loaded boots 2, the rest as saved");

    // Another layout version: the old save reads as no save.
    let b2 = compiled(&project(2, PLAY));
    let other = Console::play(&b2, &third.battery());
    assert_eq!(other.state(), (99, 123, -1000, true, false));
}

/// A real power cycle, the whole of battery RAM kept: the console's BIOS keeps it only while
/// its store (E000-F3FB) and the store's signature (F3FC) are whole, and the engine's RAM
/// is around them (engine/ram.s), so the save is still there to load.
#[test]
fn a_save_lasts_a_power_cycle() {
    let b = compiled(&project(1, PLAY));
    let first = Console::play(&b, &[0; 0x280]);
    assert_eq!(first.state(), (99, 123, -1000, true, false));
    let real = common::bios().1;
    let mut again = Console { sys: common::power_cycle(first.sys, real), map: first.map };
    again.frames(500);
    assert_eq!(again.state(), (99, 246, -2000, false, true), "the save loaded after a power cycle");
}

#[test]
fn erase_and_a_damaged_save() {
    let erase = r#"[
      { "id": "e1", "type": "save.erase" },
      { "id": "e2", "type": "save.if_saved", "then": [{ "id": "e3", "type": "flag.set", "flag": "f_loaded", "value": true }] },
      { "id": "e4", "type": "save.load" }
    ]"#;
    let b = compiled(&project(1, PLAY));
    let saved = Console::play(&b, &[0; 0x280]);
    let c = Console::play(&compiled(&project(1, erase)), &saved.battery());
    assert_eq!(c.state(), (0, 0, 0, false, false), "erased: no save, and loading changes nothing");

    // One changed byte in the packed data: the checksum no longer matches.
    let mut battery = saved.battery();
    let rec = battery.chunks(64).position(|r| r[..2] == [0x5A, 0x17]).expect("the game's record") * 64;
    battery[rec + 3 + 4] ^= 0x10;
    let c = Console::play(&b, &battery);
    assert!(!c.flag("f_loaded"), "a damaged save reads as no save");
}

#[test]
fn saves_that_cant_work_are_errors() {
    let errors = |f: &MemFiles| build(f).err().map(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
    let mut f = project(1, PLAY);
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap().replace("5A17", "0000");
    f.0.insert("project.json".into(), pj.into());
    assert!(errors(&f).contains("needs a program id other than 0000"), "{}", errors(&f));

    let mut f = project(1, PLAY);
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""saved": true"#, r#""saved": false"#);
    f.0.insert("project.json".into(), pj.into());
    assert!(errors(&f).contains("no variable is saved"), "{}", errors(&f));

    let mut f = project(1, "[]");
    let many: Vec<String> = (0..30).map(|i| format!(r#""n{i}": {{ "name": "n{i}", "kind": "number", "saved": true }}"#)).collect();
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""variables": {"#, &format!(r#""variables": {{ {},"#, many.join(",")));
    f.0.insert("project.json".into(), pj.into());
    assert!(errors(&f).contains("a save holds 472"), "{}", errors(&f));
}

#[test]
fn another_game_never_loads_this_ones_save() {
    // The BIOS makes a new record by moving the others along and writing only its header, so
    // a new record's data is the previous game's: game B must still see no save.
    let a = compiled(&project(1, PLAY));
    let saved = Console::play(&a, &[0; 0x280]);
    let b = compiled(&project_with_id(1, PLAY, "175A")); // same layout, an id with the same byte sum
    let c = Console::play(&b, &saved.battery());
    assert_eq!(c.state(), (99, 123, -1000, true, false), "game B starts afresh");
    // And A's save is still there afterwards.
    let again = Console::play(&a, &c.battery());
    assert!(again.flag("f_loaded"), "game A still has its save");
}

#[test]
fn checking_for_a_save_makes_no_record() {
    let check = r#"[{ "id": "e1", "type": "save.if_saved", "then": [{ "id": "e2", "type": "save.load" }] }, { "id": "e3", "type": "save.erase" }]"#;
    let c = Console::play(&compiled(&project(1, check)), &[0; 0x280]);
    assert!(c.battery().chunks(64).all(|r| r[..2] != [0x5A, 0x17]), "no record for this game");
}


#[test]
fn the_save_call_leaves_stack_to_spare() {
    // The BIOS call runs on the engine's stack (03C0-03FF, growing down): fill what's free with
    // a marker while the script waits, let it save, and see how deep the stack went.
    let late = PLAY.replace(r#"{ "id": "e9", "type": "save.save" }"#, r#"{ "id": "w1", "type": "control.wait", "ticks": 700 }, { "id": "e9", "type": "save.save" }"#);
    let mut c = Console::play(&compiled(&project(1, &late)), &[0; 0x280]);
    assert!(c.battery().chunks(64).all(|r| r[..2] != [0x5A, 0x17]), "not saved yet");
    let sp = u16::from_be_bytes([c.sys.peek(gc_core::regs::SPH), c.sys.peek(gc_core::regs::SPL)]);
    assert!((0x03E0..=0x0400).contains(&sp), "the main loop's stack pointer: {sp:04X}");
    let marked = 0x03C0..sp - 16; // a margin for an interrupt arriving meanwhile
    for a in marked.clone() {
        c.sys.poke(a, 0xA5);
    }
    c.frames(400);
    assert!(c.battery().chunks(64).any(|r| r[..2] == [0x5A, 0x17]), "saved");
    let deepest = marked.clone().find(|&a| c.sys.peek(a) != 0xA5).unwrap_or(marked.end);
    eprintln!("main loop SP {sp:04X}; the stack reached {deepest:04X}");
    assert!(deepest >= 0x03D0, "16 bytes or more to spare: reached {deepest:04X}");
}
