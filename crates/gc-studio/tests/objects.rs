//! Objects (phase 16, milestone 1; docs/engine.md, Objects): things that stay where they were
//! left. Played in the emulator: an object moved to another scene is gone from this one and
//! there when that scene starts, the conditions on where it is, out of the world and back
//! home, and its place kept in the save through a power cycle; and the compiler's errors.
//! Runs under the console's BIOS when its dumps are found, otherwise the open BIOS.

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles};

/// The engine's records (engine/ram.s): actors, an object's place.
const ACTORS: u16 = 0xE100;
const ACTOR_SIZE: u16 = 32;
const A_EXT: u16 = 0x800;
const A_XH: u16 = A_EXT + 25;
const A_YH: u16 = A_EXT + 26;
const OBJ_SIZE: u16 = 4;

/// Two top-down scenes, sc_a (the start) and sc_b, with these init scripts, and three
/// objects: the bone (its home in sc_a), the bucket (sc_b) and the cake (sc_a), which
/// nothing moves.
fn project(init_a: &str, init_b: &str) -> MemFiles {
    project_with(init_a, init_b, "")
}

/// As `project`, with more objects (JSON members after the three).
fn project_with(init_a: &str, init_b: &str, more: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "OBJECTS", "programId": "0B1E" }},
  "start": {{ "scene": "sc_a", "x": 100, "y": 80 }},
  "player": {{ "sprite": "sp_box", "speed": 1 }},
  "save": {{ "layoutVersion": 1 }},
  "variables": {{
    "v_phase": {{ "name": "phase", "kind": "number" }},
    "v_a": {{ "name": "a", "kind": "number", "initial": -1 }},
    "v_b": {{ "name": "b", "kind": "number", "initial": -1 }},
    "v_c": {{ "name": "c", "kind": "number", "initial": -1 }},
    "v_d": {{ "name": "d", "kind": "number", "initial": -1 }},
    "v_e": {{ "name": "e", "kind": "number", "initial": -1 }},
    "v_f": {{ "name": "f", "kind": "number", "initial": -1 }},
    "v_g": {{ "name": "g", "kind": "number", "initial": -1 }},
    "v_h": {{ "name": "h", "kind": "number", "initial": -1 }},
    "v_done": {{ "name": "done", "kind": "number" }}
  }},
  "objects": {{
    "o_bone": {{ "name": "Bone", "sprite": "sp_box", "scene": "sc_a", "x": 52, "y": 52 }},
    "o_bucket": {{ "name": "Bucket", "sprite": "sp_box", "scene": "sc_b", "x": 140, "y": 132 }},
    "o_cake": {{ "name": "Cake", "sprite": "sp_box", "scene": "sc_a", "x": 148, "y": 124 }}{more}
  }}
}}"#
        )
        .into(),
    );
    for (id, init) in [("sc_a", init_a), ("sc_b", init_b)] {
        put(
            &format!("scenes/{id}.json"),
            format!(
                r#"{{ "format": "gcs-scene", "version": 1, "id": "{id}", "name": "{id}", "type": "topdown",
                     "background": "bg_plain", "scripts": {{ "init": [ {init} ] }} }}"#
            )
            .into(),
        );
    }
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
    objects: u16,
}

impl Console {
    fn play(b: &Build, battery: &[u8]) -> Console {
        let sys = common::launch(&b.rom, |sys| {
            for (a, &v) in (0xFC60..0xFEE0).zip(battery) {
                sys.poke(a, v);
            }
        });
        let mut c = Console { sys, map: gc_studio::json::parse(&b.map).unwrap(), objects: b.label("objects").unwrap() };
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

    /// Object `i`'s place: its room, cells across and down, and its actor slot ($FF none).
    fn place(&self, i: u16) -> [u8; 4] {
        let a = self.objects + i * OBJ_SIZE;
        [0, 1, 2, 3].map(|k| self.sys.peek(a + k))
    }

    /// Whether actor `slot` is active, and its hitbox's top-left.
    fn actor(&self, slot: u16) -> (bool, u16, u16) {
        let a = ACTORS + slot * ACTOR_SIZE;
        let word = |hi: u16, lo: u16| u16::from_be_bytes([self.sys.peek(a + hi), self.sys.peek(a + lo)]);
        (self.sys.peek(a) & 1 != 0, word(A_XH, 2), word(A_YH, 4))
    }

    fn battery(&self) -> Vec<u8> {
        (0xFC60..0xFEE0).map(|a| self.sys.peek(a)).collect()
    }
}

const BONE: u16 = 0;
const BUCKET: u16 = 1;
const CAKE: u16 = 2;

#[test]
fn an_object_stays_where_it_was_left_across_scenes() {
    let a = r#"
      { "id": "a1", "type": "control.if", "condition": { "op": "==", "args": [{ "var": "v_phase" }, 0] }, "then": [
        { "id": "a2", "type": "var.set", "var": "v_a", "value": { "object": "o_bone", "in": "here" } },
        { "id": "a3", "type": "var.set", "var": "v_b", "value": { "object": "o_bone", "near": 8 } },
        { "id": "a4", "type": "object.move", "object": "o_bone", "scene": "sc_b", "x": 60, "y": 64 },
        { "id": "a5", "type": "var.set", "var": "v_c", "value": { "object": "o_bone", "in": "here" } },
        { "id": "a6", "type": "var.set", "var": "v_d", "value": { "object": "o_bone", "in": "sc_b" } },
        { "id": "a7", "type": "var.set", "var": "v_phase", "value": 1 },
        { "id": "a8", "type": "scene.change", "scene": "sc_b", "x": 100, "y": 80 }
      ], "else": [
        { "id": "a9", "type": "var.set", "var": "v_e", "value": { "object": "o_bone", "in": "here" } },
        { "id": "a10", "type": "var.set", "var": "v_done", "value": 1 }
      ] }"#;
    let b = r#"
      { "id": "b1", "type": "var.set", "var": "v_f", "value": { "object": "o_bone", "in": "here" } },
      { "id": "b2", "type": "var.set", "var": "v_g", "value": { "object": "o_bone", "near": 40 } },
      { "id": "b3", "type": "var.set", "var": "v_h", "value": { "object": "o_bone", "near": 8 } },
      { "id": "b4", "type": "control.wait", "ticks": 30 },
      { "id": "b5", "type": "var.set", "var": "v_phase", "value": 2 },
      { "id": "b6", "type": "scene.change", "scene": "sc_a", "x": 100, "y": 80 }"#;
    let build = common::compiled(&project(a, b));
    let c = Console::play(&build, &[]);
    assert_eq!(c.var("v_done"), 1, "the game went from sc_a to sc_b and back");
    // In sc_a at first: the bone was there, and not near the player 48 pixels away.
    assert_eq!((c.var("v_a"), c.var("v_b")), (1, 0));
    // Moved: gone from sc_a, in sc_b.
    assert_eq!((c.var("v_c"), c.var("v_d")), (0, 1));
    // In sc_b: there, within 40 pixels of the player but not 8.
    assert_eq!((c.var("v_f"), c.var("v_g"), c.var("v_h")), (1, 1, 0));
    // Back in sc_a: still in sc_b.
    assert_eq!(c.var("v_e"), 0);
    // Its place: room 1, the cell of its hitbox's top-left (56, 60): 7, 8 (rounded), no actor.
    assert_eq!(c.place(BONE), [1, 7, 8, 0xFF]);
    // In sc_a now, only the cake: the highest slot, at its home's cells (144, 120).
    assert_eq!(c.place(CAKE), [0, 18, 15, 15]);
    assert_eq!(c.actor(15), (true, 144, 120));
    assert!(!c.actor(14).0, "nothing else took a slot");
    assert_eq!(c.place(BUCKET), [1, 17, 16, 0xFF]);
}

#[test]
fn an_object_in_the_scene_playing_appears_and_goes_at_once() {
    // Moved within sc_a, out of the world, then everything home again.
    let a = r#"
      { "id": "a1", "type": "control.wait", "ticks": 20 },
      { "id": "a2", "type": "object.move", "object": "o_bucket", "scene": "sc_a", "x": 20, "y": 20 },
      { "id": "a3", "type": "var.set", "var": "v_a", "value": { "object": "o_bucket", "in": "here" } },
      { "id": "a4", "type": "control.wait", "ticks": 20 },
      { "id": "a5", "type": "object.remove", "object": "o_bone" },
      { "id": "a6", "type": "var.set", "var": "v_b", "value": { "object": "o_bone", "in": "nowhere" } },
      { "id": "a7", "type": "var.set", "var": "v_c", "value": { "object": "o_bone", "in": "here" } },
      { "id": "a8", "type": "var.set", "var": "v_done", "value": 1 },
      { "id": "a9", "type": "control.wait", "ticks": 20 },
      { "id": "a10", "type": "object.reset" },
      { "id": "a11", "type": "var.set", "var": "v_d", "value": { "object": "o_bone", "in": "here" } },
      { "id": "a12", "type": "var.set", "var": "v_e", "value": { "object": "o_bucket", "in": "sc_b" } },
      { "id": "a13", "type": "var.set", "var": "v_done", "value": 2 }"#;
    let build = common::compiled(&project(a, ""));
    let c = Console::play(&build, &[]);
    assert_eq!(c.var("v_done"), 2);
    assert_eq!(c.var("v_a"), 1, "the bucket, moved into the scene playing, is here");
    assert_eq!((c.var("v_b"), c.var("v_c")), (1, 0), "the bone, removed, is out of the world");
    assert_eq!((c.var("v_d"), c.var("v_e")), (1, 1), "reset: each object at home");
    // Home again: the bone and the cake in sc_a's highest slots, in the table's order.
    assert_eq!(c.place(BONE), [0, 6, 6, 15]);
    assert_eq!(c.place(CAKE), [0, 18, 15, 14]);
    assert_eq!(c.place(BUCKET)[3], 0xFF);
    assert_eq!(c.actor(15), (true, 48, 48));
    assert!(!c.actor(13).0, "the bucket's actor went with it");
}

/// While the bucket was in sc_a it had an actor, drawn where it was put, and the bone's went
/// when it left the world.
#[test]
fn a_moved_object_is_drawn_where_it_was_put() {
    let a = r#"
      { "id": "a1", "type": "object.move", "object": "o_bucket", "scene": "sc_a", "x": 20, "y": 20 },
      { "id": "a2", "type": "object.remove", "object": "o_bone" }"#;
    let build = common::compiled(&project(a, ""));
    let c = Console::play(&build, &[]);
    // The bone had 15, the cake 14; the bucket took 13 (the highest free); the bone's went.
    assert_eq!(c.place(BUCKET), [0, 2, 2, 13]);
    assert_eq!(c.actor(13), (true, 16, 16));
    assert!(!c.actor(15).0);
    let fb = c.sys.framebuffer();
    let bg = fb[common::W * 100 + 60];
    assert_ne!(fb[common::W * 18 + 18], bg, "the bucket is drawn at 16, 16");
    assert_eq!(fb[common::W * 50 + 50], bg, "the bone isn't drawn any more");
}

#[test]
fn an_objects_place_is_kept_in_the_save() {
    // First play: no save; move the bone to sc_b, save, then move it again (not saved).
    // Then, after a power cycle: the save puts it back in sc_b.
    let a = r#"
      { "id": "a1", "type": "save.if_saved", "then": [
        { "id": "a2", "type": "save.load" },
        { "id": "a3", "type": "var.set", "var": "v_a", "value": { "object": "o_bone", "in": "sc_b" } },
        { "id": "a4", "type": "var.set", "var": "v_done", "value": 2 }
      ], "else": [
        { "id": "a5", "type": "object.move", "object": "o_bone", "scene": "sc_b", "x": 60, "y": 64 },
        { "id": "a6", "type": "save.save" },
        { "id": "a7", "type": "object.move", "object": "o_bone", "scene": "sc_a", "x": 20, "y": 20 },
        { "id": "a8", "type": "var.set", "var": "v_done", "value": 1 }
      ] }"#;
    let build = common::compiled(&project(a, ""));
    // Only the bone is moved by anything: its room (sc_a, sc_b, carried or gone: 2 bits)
    // and its cells (25 across: 5 bits; 20 down: 5 bits).
    assert_eq!(build.usage.save_bits, 12);
    let first = Console::play(&build, &[0; 0x280]);
    assert_eq!(first.var("v_done"), 1);
    assert_eq!(first.place(BONE), [0, 2, 2, 15], "moved again after the save");
    let real = common::bios().1;
    let mut again = Console { sys: common::power_cycle(first.sys, real), map: first.map, objects: first.objects };
    again.frames(400);
    assert_eq!(again.var("v_done"), 2, "the save was found");
    assert_eq!(again.var("v_a"), 1, "the bone is in sc_b, as saved");
    assert_eq!(again.place(BONE), [1, 7, 8, 0xFF]);
    // Loaded in sc_a: its actor there went; the cake took the highest slot again.
    assert_eq!(again.place(CAKE)[3], 15);
    assert!(!again.actor(14).0);
    // The battery has it for the next power-up too.
    let third = Console::play(&build, &again.battery());
    assert_eq!(third.var("v_a"), 1);
}

#[test]
fn the_compiler_checks_objects() {
    let errors = |a: &str, more: &str| common::errors_of(&project_with(a, "", more));
    assert!(errors("", r#", "o_lost": { "name": "Lost", "sprite": "sp_box", "scene": "sc_x", "x": 10, "y": 10 }"#).contains("there is no scene \"sc_x\""));
    assert!(errors("", r#", "o_far": { "name": "Far", "sprite": "sp_box", "scene": "sc_a", "x": 400, "y": 10 }"#).contains("object \"o_far\" is off scene \"sc_a\""));
    let move_to = |scene: &str| format!(r#"{{ "id": "m1", "type": "object.move", "object": "o_bone", "scene": "{scene}", "x": 10, "y": 10 }}"#);
    assert!(errors(&move_to("v_a"), "").contains("\"v_a\" is not a scene"));
    let off = r#"{ "id": "m1", "type": "object.move", "object": "o_bone", "scene": "sc_a", "x": 300, "y": 10 }"#;
    assert!(errors(off, "").contains("puts the object off scene \"sc_a\""));
    let not_object = r#"{ "id": "m1", "type": "object.remove", "object": "v_a" }"#;
    assert!(errors(not_object, "").contains("\"v_a\" is not an object"));
    let bad_in = r#"{ "id": "m1", "type": "var.set", "var": "v_a", "value": { "object": "o_bone", "in": "attic" } }"#;
    assert!(errors(bad_in, "").contains("\"attic\" isn't a scene, here, carried or nowhere"));
    // Sixteen slots: the player and the objects that start in sc_a (2 + 14 more is 17).
    let many: String = (0..14).map(|i| format!(r#", "o_{i}": {{ "name": "N{i}", "sprite": "sp_box", "scene": "sc_a", "x": 100, "y": 100 }}"#)).collect();
    assert!(errors("", &many).contains("the 16 objects that start here take more than 16 slots"), "{}", errors("", &many));
    let fits: String = (0..13).map(|i| format!(r#", "o_{i}": {{ "name": "N{i}", "sprite": "sp_box", "scene": "sc_a", "x": 100, "y": 100 }}"#)).collect();
    assert_eq!(errors("", &fits), "");
    // 64 objects at most.
    let world: String = (0..62).map(|i| format!(r#", "o_{i}": {{ "name": "N{i}", "sprite": "sp_box", "scene": "sc_b", "x": 100, "y": 100 }}"#)).collect();
    assert!(errors("", &world).contains("65 objects is more than 64"));
}
