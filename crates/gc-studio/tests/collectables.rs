//! Collectables (phase 16, milestone 8; docs/studio.md, Collectables): kinds of thing placed
//! across the world that stay taken once taken. Played in the emulator: taken in one scene,
//! counted, still gone after leaving and coming back while a kind that comes back does; kept
//! in the save through a power cycle; If all collected and Reset collectables; taken in a
//! platformer and a shmup scene too; and the compiler's errors. Runs under the console's BIOS
//! when its dumps are found, otherwise the open BIOS.

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles};

const ACTORS: u16 = 0xE100;
const ACTOR_SIZE: u16 = 32;

/// Two scenes of `kind`, sc_a (the start, the player at 100, 80) and sc_b, with these init
/// scripts. Gems (they stay taken): g1 in sc_a at `g1` (the player's start: taken at once),
/// g2 and g3 in sc_b. A coin (it comes back, adding 10 to score) at the player's start in
/// sc_a. Each gem adds 1 to score. cs_here sets v_i to the gems left in the scene playing.
fn project(kind: &str, init_a: &str, init_b: &str, g1: (i32, i32)) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    let vars: String = ["a", "b", "c", "d", "e", "f", "g", "h", "i"].iter().map(|v| format!(r#""v_{v}": {{ "name": "{v}", "kind": "number", "initial": -1 }}, "#)).collect();
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "COLLECT", "programId": "0C01" }},
  "start": {{ "scene": "sc_a", "x": 100, "y": 80 }},
  "player": {{ "sprite": "sp_box", "speed": 1 }},
  "save": {{ "layoutVersion": 1 }},
  "variables": {{ {vars} "v_score": {{ "name": "score", "kind": "number" }}, "v_done": {{ "name": "done", "kind": "number" }} }},
  "collectables": {{
    "k_gem": {{ "name": "Gem", "sprite": "sp_box", "script": [{{ "id": "k1", "type": "var.add", "var": "v_score", "value": 1 }}] }},
    "k_coin": {{ "name": "Coin", "sprite": "sp_box", "comesBack": true, "script": [{{ "id": "k2", "type": "var.add", "var": "v_score", "value": 10 }}] }}
  }}
}}"#
        )
        .into(),
    );
    let scene = |id: &str, init: &str, collectables: &str| {
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "{id}", "name": "{id}", "type": "{kind}", "background": "bg_plain",
                 "collectables": {{ {collectables} }}, "scripts": {{ "init": [ {init} ] }} }}"#
        )
        .into_bytes()
    };
    put("scenes/a.json", scene("sc_a", init_a, &format!(r#""g1": {{ "kind": "k_gem", "x": {}, "y": {} }}, "c1": {{ "kind": "k_coin", "x": 100, "y": 80 }}"#, g1.0, g1.1)));
    put("scenes/b.json", scene("sc_b", init_b, r#""g2": { "kind": "k_gem", "x": 40, "y": 40 }, "g3": { "kind": "k_gem", "x": 60, "y": 40 }"#));
    put(
        "scripts/here.json",
        br#"{ "format": "gcs-script", "version": 1, "id": "cs_here", "name": "Here",
              "script": [{ "id": "h1", "type": "var.set", "var": "v_i", "value": { "collectable": "k_gem", "count": "here" } }] }"#
            .to_vec(),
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

struct Console {
    sys: gc_core::System,
    map: Value,
    b: Build,
}

impl Console {
    fn play(b: Build, battery: &[u8]) -> Console {
        let sys = common::launch(&b.rom, |sys| {
            for (a, &v) in (0xFC60..0xFEE0).zip(battery) {
                sys.poke(a, v);
            }
        });
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap(), b };
        c.frames(400);
        c
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap_or_else(|| panic!("{id} in the map"));
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn active(&self, slot: u16) -> bool {
        self.sys.peek(ACTORS + slot * ACTOR_SIZE) & 1 != 0
    }

    /// Printed text row `row`.
    fn printed(&self, row: u16) -> String {
        let cells = self.b.label("pt_cells").unwrap() + row * 33;
        (0..33).map(|c| self.sys.peek(cells + c) & 0x7F).map(|c| if c == 0 { ' ' } else { c as char }).collect::<String>().trim().to_owned()
    }
}

/// sc_a's actor slots: the player, then g1 and c1.
const G1: u16 = 1;
const C1: u16 = 2;

#[test]
fn collected_once_counted_and_still_gone_on_coming_back() {
    // First time in sc_a: the gem and the coin at the start are taken at once. Counted, then
    // to sc_b and back, arriving away from them: the gem stays taken, the coin is back.
    let a = r#"
      { "id": "a0", "type": "text.print", "text": "GEMS {$k_gem}/{$k_gem.total}", "row": 0 },
      { "id": "a1", "type": "control.wait", "ticks": 20 },
      { "id": "a2", "type": "control.if", "condition": { "op": "==", "args": [{ "var": "v_done" }, 0] }, "then": [
        { "id": "a3", "type": "text.print", "text": "GEMS {$k_gem}/{$k_gem.total}", "row": 1 },
        { "id": "a4", "type": "var.set", "var": "v_a", "value": { "collectable": "k_gem" } },
        { "id": "a5", "type": "var.set", "var": "v_b", "value": { "collectable": "k_gem", "count": "here" } },
        { "id": "a6", "type": "var.set", "var": "v_c", "value": { "collectable": "k_gem", "count": "left" } },
        { "id": "a7", "type": "var.set", "var": "v_d", "value": { "collectable": "k_gem", "count": "total" } },
        { "id": "a8", "type": "var.set", "var": "v_e", "value": { "var": "v_score" } },
        { "id": "a9", "type": "var.set", "var": "v_done", "value": 1 },
        { "id": "a10", "type": "scene.change", "scene": "sc_b", "x": 150, "y": 120 }
      ], "else": [
        { "id": "a11", "type": "var.set", "var": "v_f", "value": { "collectable": "k_coin", "count": "here" } },
        { "id": "a12", "type": "var.set", "var": "v_h", "value": { "collectable": "k_gem", "count": "here" } },
        { "id": "a13", "type": "control.call", "script": "cs_here" },
        { "id": "a14", "type": "var.set", "var": "v_done", "value": 2 }
      ] }"#;
    let b = r#"
      { "id": "b1", "type": "var.set", "var": "v_g", "value": { "collectable": "k_gem", "count": "here" } },
      { "id": "b2", "type": "scene.change", "scene": "sc_a", "x": 20, "y": 20 }"#;
    let build = common::compiled(&project("topdown", a, b, (100, 80)));
    let c = Console::play(build, &[]);
    assert_eq!(c.var("v_done"), 2);
    assert_eq!((c.var("v_a"), c.var("v_b"), c.var("v_c"), c.var("v_d")), (1, 0, 2, 3), "taken, here, left in the world, total");
    assert_eq!(c.var("v_e"), 11, "each kind's On collect ran once");
    assert_eq!(c.var("v_g"), 2, "sc_b's two, not taken");
    assert_eq!((c.var("v_f"), c.var("v_h")), (1, 0), "back in sc_a: the coin came back, the gem didn't");
    assert_eq!(c.var("v_i"), 0, "here, in a custom script: the scene playing's");
    assert!(!c.active(G1), "the gem's actor went as the scene started");
    assert!(c.active(C1), "the coin is there again");
    assert_eq!(c.printed(0), "GEMS 1/3", "the counter, printed as the scene started");
}

#[test]
fn what_is_taken_is_kept_in_the_save() {
    // First play: the player walks onto g1 (just below the start), then the game saves.
    // After a power cycle the save is loaded in sc_a: g1 goes, counted; the coin is back.
    let a = r#"
      { "id": "a1", "type": "save.if_saved", "then": [
        { "id": "a2", "type": "save.load" },
        { "id": "a3", "type": "var.set", "var": "v_a", "value": { "collectable": "k_gem" } },
        { "id": "a4", "type": "var.set", "var": "v_b", "value": { "collectable": "k_gem", "count": "here" } },
        { "id": "a5", "type": "var.set", "var": "v_done", "value": 2 }
      ], "else": [
        { "id": "a6", "type": "actor.move_to", "actor": "$player", "x": 100, "y": 96 },
        { "id": "a7", "type": "control.wait", "ticks": 10 },
        { "id": "a8", "type": "save.save" },
        { "id": "a9", "type": "var.set", "var": "v_done", "value": 1 }
      ] }"#;
    let build = common::compiled(&project("topdown", a, "", (100, 92)));
    let first = Console::play(build, &[0; 0x280]);
    assert_eq!(first.var("v_done"), 1);
    assert!(!first.active(G1), "walked onto: taken");
    let real = common::bios().1;
    let mut again = Console { sys: common::power_cycle(first.sys, real), map: first.map, b: first.b };
    again.frames(400);
    assert_eq!(again.var("v_done"), 2, "the save was found");
    assert_eq!((again.var("v_a"), again.var("v_b")), (1, 0), "taken, as saved");
    assert!(!again.active(G1), "its actor went once the save was loaded");
}

#[test]
fn all_collected_and_reset() {
    let a = r#"
      { "id": "a1", "type": "control.wait", "ticks": 20 },
      { "id": "a2", "type": "collectable.if_all", "kind": "k_gem", "in": "scene",
        "then": [{ "id": "a3", "type": "var.set", "var": "v_a", "value": 1 }],
        "else": [{ "id": "a4", "type": "var.set", "var": "v_a", "value": 2 }] },
      { "id": "a5", "type": "collectable.if_all", "kind": "k_gem",
        "then": [{ "id": "a6", "type": "var.set", "var": "v_b", "value": 1 }],
        "else": [{ "id": "a7", "type": "var.set", "var": "v_b", "value": 2 }] },
      { "id": "a8", "type": "collectable.reset", "kind": "k_gem" },
      { "id": "a9", "type": "var.set", "var": "v_c", "value": { "collectable": "k_gem" } },
      { "id": "a10", "type": "var.set", "var": "v_d", "value": { "collectable": "k_gem", "count": "left" } },
      { "id": "a11", "type": "var.set", "var": "v_e", "value": { "collectable": "k_coin" } },
      { "id": "a12", "type": "collectable.reset" },
      { "id": "a13", "type": "var.set", "var": "v_f", "value": { "collectable": "k_coin" } },
      { "id": "a14", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&project("topdown", a, "", (100, 80)));
    let c = Console::play(build, &[]);
    assert_eq!(c.var("v_done"), 1);
    assert_eq!((c.var("v_a"), c.var("v_b")), (1, 2), "all of sc_a's gems, not all the world's");
    assert_eq!((c.var("v_c"), c.var("v_d")), (0, 3), "reset: none taken, all three left");
    assert_eq!((c.var("v_e"), c.var("v_f")), (1, 0), "the coin's count, until every kind is reset");
}

#[test]
fn collectables_are_taken_in_every_kind_of_scene() {
    let a = r#"
      { "id": "a1", "type": "control.wait", "ticks": 20 },
      { "id": "a2", "type": "var.set", "var": "v_a", "value": { "collectable": "k_gem" } },
      { "id": "a3", "type": "var.set", "var": "v_done", "value": 1 }"#;
    for kind in ["topdown", "platformer", "shmup"] {
        let build = common::compiled(&project(kind, a, "", (100, 80)));
        let c = Console::play(build, &[]);
        assert_eq!((c.var("v_done"), c.var("v_a")), (1, 1), "{kind}: the gem at the start, taken");
        assert!(!c.active(G1), "{kind}");
    }
}

#[test]
fn the_save_keeps_a_bit_for_each() {
    // The gems: a flag each and their count (0-3: 2 bits); the coins come back: nothing.
    let build = common::compiled(&project("topdown", "", "", (100, 80)));
    assert_eq!(build.usage.save_bits, 3 + 2);
}

#[test]
fn the_compiler_checks_collectables() {
    let errors = |a: &str| common::errors_of(&project("topdown", a, "", (100, 80)));
    let count = |what: &str| format!(r#"{{ "id": "x1", "type": "var.set", "var": "v_a", "value": {{ "collectable": "k_gem", "count": "{what}" }} }}"#);
    assert!(errors(&count("most")).contains("taken, total, left or here"));
    assert!(errors(r#"{ "id": "x1", "type": "var.set", "var": "v_a", "value": { "collectable": "k_ruby" } }"#).contains("\"k_ruby\" is not a kind of collectable"));
    assert!(errors(r#"{ "id": "x1", "type": "collectable.reset", "kind": "v_a" }"#).contains("\"v_a\" is not a kind of collectable"));
    assert!(errors(r#"{ "id": "x1", "type": "collectable.if_all", "kind": "k_gem", "in": "house" }"#).contains("scene or world"));
    let mut f = project("topdown", "", "", (100, 80));
    let s = String::from_utf8(f.0["scenes/b.json"].clone()).unwrap().replace(r#""g3": { "kind": "k_gem""#, r#""g3": { "kind": "k_ruby""#);
    f.0.insert("scenes/b.json".into(), s.into_bytes());
    assert!(common::errors_of(&f).contains("collectable \"g3\": there is no kind of collectable \"k_ruby\""));
}

#[test]
fn too_many_for_the_save_is_an_error() {
    // 40 more scenes of 12 gems: 483 in all.
    let mut f = project("topdown", "", "", (100, 80));
    for s in 0..40 {
        let many: String = (0..12).map(|i| format!(r#""m{s}_{i}": {{ "kind": "k_gem", "x": {}, "y": 40 }}"#, 8 + i * 12)).collect::<Vec<_>>().join(", ");
        let scene = format!(r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_m{s}", "name": "m{s}", "type": "topdown", "background": "bg_plain", "collectables": {{ {many} }} }}"#);
        f.0.insert(format!("scenes/m{s}.json"), scene.into_bytes());
    }
    let e = common::errors_of(&f);
    assert!(e.contains("483 of them for the collectables placed (a bit each); a save holds 472"), "{e}");
}
