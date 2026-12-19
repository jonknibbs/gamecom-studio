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
fn an_object_can_start_nowhere() {
    // The note starts out of the world (no x or y), until a script gives it; a reset puts it
    // back out.
    let a = r#"
      { "id": "a1", "type": "var.set", "var": "v_a", "value": { "object": "o_note", "in": "nowhere" } },
      { "id": "a2", "type": "object.carry", "object": "o_note" },
      { "id": "a3", "type": "var.set", "var": "v_b", "value": { "object": "o_note", "in": "carried" } },
      { "id": "a4", "type": "object.reset" },
      { "id": "a5", "type": "var.set", "var": "v_c", "value": { "object": "o_note", "in": "nowhere" } },
      { "id": "a6", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&project_with(a, "", r#", "o_note": { "name": "Note", "sprite": "sp_box", "scene": "nowhere" }"#));
    let c = Console::play(&build, &[]);
    assert_eq!(c.var("v_done"), 1);
    assert_eq!((c.var("v_a"), c.var("v_b"), c.var("v_c")), (1, 1, 1), "out of the world, given, and out again on a reset");
    assert!(!c.actor(13).0, "nothing in sc_a but the bone and the cake");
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
    // Each object the player can pick up (all three): its room (sc_a, sc_b, carried or
    // gone: 2 bits) and its cells (25 across: 5 bits; 20 down: 5 bits).
    assert_eq!(build.usage.save_bits, 3 * 12);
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

// ---------------------------------------------------------------- the inventory (milestone 2)

/// As `project_with`, with `inventory` in project.json (a JSON object) and the bone just
/// below the player, where A (the talk button in a top-down scene) reaches it.
fn inventory_project(init_a: &str, inventory: &str, more: &str) -> MemFiles {
    let mut f = project_with(init_a, "", more);
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap();
    let pj = pj
        .replace(r#""scene": "sc_a", "x": 52, "y": 52"#, r#""scene": "sc_a", "x": 100, "y": 84"#)
        .replace(r#""save": {"#, &format!(r#""inventory": {inventory}, "save": {{"#));
    f.0.insert("project.json".into(), pj.into_bytes());
    f
}

impl Console {
    fn press(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        self.frames(3);
        self.sys.input_mut().buttons = 0;
        self.frames(30);
    }

    fn byte(&self, b: &Build, label: &str) -> u8 {
        self.sys.peek(b.label(label).unwrap_or_else(|| panic!("no {label}")))
    }

    /// The objects carried, in order.
    fn carried(&self, b: &Build) -> Vec<u8> {
        let list = b.label("inv_list").unwrap();
        (0..self.byte(b, "inv_n") as u16).map(|i| self.sys.peek(list + i)).collect()
    }

    /// Printed text row `row` (engine/ram.s pt_cells: 33 cells a row, bit 7 the ink).
    fn printed(&self, b: &Build, row: u16) -> Vec<u8> {
        let cells = b.label("pt_cells").unwrap() + row * 33;
        (0..33).map(|c| self.sys.peek(cells + c) & 0x7F).collect()
    }
}

fn shows(row: &[u8], name: &str) -> bool {
    let (bytes, _) = gc_studio::script::layout_width(name, 1, usize::MAX).unwrap();
    row.windows(bytes.len()).any(|w| w == bytes)
}

#[test]
fn the_talk_button_picks_an_object_up() {
    let build = common::compiled(&inventory_project("", "{}", ""));
    let mut c = Console::play(&build, &[]);
    assert_eq!(c.place(BONE), [0, 12, 10, 15], "the bone is just below the player");
    c.press(gc_core::button::A);
    assert_eq!(c.place(BONE)[0], 0xFF, "carried");
    assert_eq!(c.place(BONE)[3], 0xFF, "its actor gone");
    assert!(!c.actor(15).0);
    assert_eq!(c.carried(&build), [0]);
}

#[test]
fn with_full_hands_an_object_is_left_where_it_is() {
    // One hand, holding the cake: the bone stays, and the box says so.
    let a = r#"{ "id": "a1", "type": "object.carry", "object": "o_cake" }"#;
    let build = common::compiled(&inventory_project(a, r#"{ "size": 1, "fullText": "Too much." }"#, ""));
    let mut c = Console::play(&build, &[]);
    assert_eq!(c.carried(&build), [CAKE as u8]);
    c.press(gc_core::button::A);
    assert_eq!(c.place(BONE)[0], 0, "still in sc_a");
    assert_ne!(c.byte(&build, "text_open"), 0, "Too much.");
    assert_eq!(c.carried(&build), [CAKE as u8]);
}

#[test]
fn with_full_hands_an_object_can_be_swapped() {
    // One hand, holding the cake: A on the bone asks which to put down (the cake, the only
    // one), and A picks it: the cake goes at the player's feet, the bone into the hand.
    let a = r#"{ "id": "a1", "type": "object.carry", "object": "o_cake" }"#;
    let build = common::compiled(&inventory_project(a, r#"{ "size": 1, "whenFull": "swap", "row": 2 }"#, ""));
    let mut c = Console::play(&build, &[]);
    c.press(gc_core::button::A);
    assert_ne!(c.byte(&build, "menu_open"), 0, "the menu of what's carried");
    assert!(shows(&c.printed(&build, 2), "Cake"), "{:?}", c.printed(&build, 2));
    c.press(gc_core::button::A);
    assert_eq!(c.carried(&build), [BONE as u8]);
    // The cake: at the player's x (96, cell 12) with its bottom on the player's (76 + 4 - 4:
    // cell 10 of 76, the nearest).
    assert_eq!(c.place(CAKE)[..3], [0, 12, 10]);
    assert_ne!(c.place(CAKE)[3], 0xFF, "drawn: it has an actor");
}

#[test]
fn the_inventory_picks_an_object_to_drop() {
    // Carrying the bone and the cake, the menu lists both in the order they were picked up;
    // Down and A pick the cake, which is put down; then B cancels a second menu.
    let a = r#"
      { "id": "a1", "type": "object.carry", "object": "o_bone" },
      { "id": "a2", "type": "object.carry", "object": "o_cake" },
      { "id": "a3", "type": "var.set", "var": "v_a", "value": { "engine": "carried" } },
      { "id": "a4", "type": "inventory.open" },
      { "id": "a5", "type": "var.set", "var": "v_b", "value": { "object": "o_cake", "used": true } },
      { "id": "a6", "type": "object.drop", "object": "$used" },
      { "id": "a7", "type": "var.set", "var": "v_c", "value": { "engine": "carried" } },
      { "id": "a8", "type": "inventory.open" },
      { "id": "a9", "type": "var.set", "var": "v_d", "value": { "object": "o_bone", "used": true } },
      { "id": "a10", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&inventory_project(a, r#"{ "row": 3 }"#, ""));
    let mut c = Console::play(&build, &[]);
    assert_eq!(c.var("v_a"), 2);
    assert!(shows(&c.printed(&build, 3), "Bone") && shows(&c.printed(&build, 4), "Cake"));
    c.press(gc_core::button::DOWN);
    c.press(gc_core::button::A);
    assert_eq!((c.var("v_b"), c.var("v_c")), (1, 1), "the cake was picked, and put down");
    assert_eq!(c.place(CAKE)[..3], [0, 12, 10]);
    assert_eq!(c.carried(&build), [BONE as u8]);
    c.press(gc_core::button::B);
    assert_eq!(c.var("v_done"), 1);
    assert_eq!(c.var("v_d"), 0, "cancelled: nothing used");
    assert_eq!(c.byte(&build, "inv_used"), 0xFF);
}

#[test]
fn an_object_isnt_put_down_where_there_is_no_room() {
    // sc_a full: the player and 15 objects. Carrying the bone frees a slot; the bucket,
    // moved in, takes it; then the bone can't be put down.
    let more: String = (0..13).map(|i| format!(r#", "o_{i}": {{ "name": "N{i}", "sprite": "sp_box", "scene": "sc_a", "x": {}, "y": 140 }}"#, 10 + i * 12)).collect();
    let a = r#"
      { "id": "a1", "type": "object.carry", "object": "o_bone" },
      { "id": "a2", "type": "object.move", "object": "o_bucket", "scene": "sc_a", "x": 20, "y": 20 },
      { "id": "a3", "type": "object.drop", "object": "o_bone" },
      { "id": "a4", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&inventory_project(a, r#"{ "noRoomText": "No room." }"#, &more));
    let mut c = Console::play(&build, &[]);
    assert_eq!(c.var("v_done"), 0, "waiting on the box");
    assert_ne!(c.byte(&build, "text_open"), 0, "No room.");
    assert_eq!(c.carried(&build), [BONE as u8]);
    c.press(gc_core::button::A);
    assert_eq!(c.var("v_done"), 1);
}

#[test]
fn what_is_carried_is_kept_in_the_save() {
    let a = r#"
      { "id": "a1", "type": "save.if_saved", "then": [
        { "id": "a2", "type": "save.load" },
        { "id": "a3", "type": "var.set", "var": "v_a", "value": { "engine": "carried" } },
        { "id": "a4", "type": "var.set", "var": "v_done", "value": 2 }
      ], "else": [
        { "id": "a5", "type": "object.carry", "object": "o_cake" },
        { "id": "a6", "type": "save.save" },
        { "id": "a7", "type": "var.set", "var": "v_done", "value": 1 }
      ] }"#;
    let build = common::compiled(&inventory_project(a, "{}", ""));
    let first = Console::play(&build, &[0; 0x280]);
    assert_eq!(first.var("v_done"), 1);
    let again = Console::play(&build, &first.battery());
    assert_eq!((again.var("v_done"), again.var("v_a")), (2, 1));
    assert_eq!(again.carried(&build), [CAKE as u8]);
    assert_eq!(again.place(CAKE)[3], 0xFF, "carried: no actor in sc_a");
}

#[test]
fn the_compiler_checks_the_inventory() {
    let long = r#", "o_long": { "name": "A very long name here", "sprite": "sp_box", "scene": "sc_a", "x": 10, "y": 10 }"#;
    assert!(common::errors_of(&inventory_project("", "{}", long)).contains("at most 15 characters"));
    let fixed = r#", "o_long": { "name": "A very long name here", "sprite": "sp_box", "scene": "sc_a", "x": 10, "y": 10, "carry": false }"#;
    assert_eq!(common::errors_of(&inventory_project("", "{}", fixed)), "", "not carried: its name never shows");
    assert!(common::errors_of(&inventory_project("", r#"{ "size": 9 }"#, "")).contains("size"));
    assert!(common::errors_of(&inventory_project("", r#"{ "whenFull": "drop" }"#, "")).contains("leave or swap"));
}

// ---------------------------------------------------------------- using objects (milestone 3)

/// sc_a with a dog just below the player (A reaches it facing down) and a fire round the
/// player; the bone is used on the dog (then taken), the bucket on the fire (then swapped for
/// the cake), and the cake on nothing.
fn use_project(init_a: &str) -> MemFiles {
    let mut f = inventory_project(init_a, r#"{ "useText": "Nothing happens." }"#, "");
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap()
        .replace(
            r#""scene": "sc_a", "x": 100, "y": 84 }"#,
            r#""scene": "sc_b", "x": 60, "y": 60, "uses": [
              { "on": { "actor": "a_dog" }, "script": [{ "id": "u1", "type": "var.set", "var": "v_a", "value": 1 }], "then": "take" } ] }"#,
        )
        .replace(
            r#""scene": "sc_b", "x": 140, "y": 132 }"#,
            r#""scene": "sc_b", "x": 140, "y": 132, "uses": [
              { "on": { "actor": "a_dog" }, "script": [{ "id": "u2", "type": "var.set", "var": "v_e", "value": 1 }] },
              { "on": { "trigger": "t_fire" }, "script": [{ "id": "u3", "type": "var.set", "var": "v_b", "value": 1 }], "then": { "swap": "o_cake" } } ] }"#,
        );
    f.0.insert("project.json".into(), pj.into_bytes());
    let sc = String::from_utf8(f.0["scenes/sc_a.json"].clone()).unwrap().replace(
        r#""background": "bg_plain","#,
        r#""background": "bg_plain",
           "actors": { "a_dog": { "name": "Dog", "sprite": "sp_box", "x": 100, "y": 84 } },
           "triggers": { "t_fire": { "name": "Fire", "rect": { "x": 80, "y": 60, "w": 40, "h": 30 } } },"#,
    );
    f.0.insert("scenes/sc_a.json".into(), sc.into_bytes());
    f
}

#[test]
fn an_object_is_used_on_what_fits() {
    // Facing up, then down at the dog: the first entry that fits is used each time.
    let a = r#"
      { "id": "a1", "type": "object.carry", "object": "o_bone" },
      { "id": "a2", "type": "object.carry", "object": "o_bucket" },
      { "id": "a3", "type": "actor.face", "actor": "$player", "direction": "up" },
      { "id": "a4", "type": "object.use", "object": "o_bucket" },
      { "id": "a5", "type": "object.use", "object": "o_bone" },
      { "id": "a6", "type": "var.set", "var": "v_c", "value": { "engine": "carried" } },
      { "id": "a7", "type": "actor.face", "actor": "$player", "direction": "down" },
      { "id": "a8", "type": "object.use", "object": "o_bone" },
      { "id": "a9", "type": "object.use", "object": "o_cake" },
      { "id": "a10", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&use_project(a));
    let mut c = Console::play(&build, &[]);
    // Facing up, away from the dog: the bucket on the fire round the player, swapped for
    // the cake; the bone fits nothing ("Nothing happens.", waiting for A).
    assert_eq!((c.var("v_b"), c.var("v_e")), (1, -1), "the fire's entry, not the dog's (-1: never set)");
    assert_eq!(c.place(BUCKET)[0], 0xFE, "the bucket went");
    assert_eq!(c.var("v_a"), -1);
    assert_ne!(c.byte(&build, "text_open"), 0, "Nothing happens.");
    // A closes the box and the script runs on (v_c was set on the way, before the dog).
    c.press(gc_core::button::A);
    assert_eq!(c.var("v_c"), 2, "the bone and the cake");
    // Facing the dog: the bone on it, taken; then the cake fits nothing.
    assert_eq!(c.var("v_a"), 1);
    assert_eq!(c.place(BONE)[0], 0xFE);
    assert_ne!(c.byte(&build, "text_open"), 0);
    c.press(gc_core::button::A);
    assert_eq!(c.var("v_done"), 1);
    assert_eq!(c.carried(&build), [CAKE as u8]);
}

#[test]
fn the_object_picked_in_the_inventory_is_used() {
    let a = r#"
      { "id": "a1", "type": "object.carry", "object": "o_cake" },
      { "id": "a2", "type": "object.carry", "object": "o_bone" },
      { "id": "a3", "type": "inventory.open" },
      { "id": "a4", "type": "object.use", "object": "$used" },
      { "id": "a5", "type": "inventory.open" },
      { "id": "a6", "type": "object.use", "object": "$used" },
      { "id": "a7", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&use_project(a));
    let mut c = Console::play(&build, &[]);
    c.press(gc_core::button::DOWN);
    c.press(gc_core::button::A);
    assert_eq!(c.var("v_a"), 1, "the bone, picked, was used on the dog");
    assert_eq!(c.carried(&build), [CAKE as u8]);
    // B: nothing picked, nothing used, nothing said.
    c.press(gc_core::button::B);
    assert_eq!(c.var("v_done"), 1);
    assert_eq!(c.byte(&build, "text_open"), 0);
}

#[test]
fn the_compiler_checks_use_tables() {
    let bad = |uses: &str| {
        let mut f = use_project("");
        let pj = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""name": "Cake","#, &format!(r#""name": "Cake", "uses": [{uses}],"#));
        f.0.insert("project.json".into(), pj.into_bytes());
        common::errors_of(&f)
    };
    assert!(bad(r#"{ "on": { "actor": "a_cat" } }"#).contains("there is no actor \"a_cat\""));
    assert!(bad(r#"{ "on": { "trigger": "t_ice" } }"#).contains("there is no trigger \"t_ice\""));
    assert!(bad(r#"{ "on": "anywhere", "then": { "swap": "v_a" } }"#).contains("\"v_a\" to swap it for is not an object"));
    assert!(bad(r#"{ "on": "somewhere" }"#).contains("a use is on anywhere"));
    assert!(bad(r#"{ "on": "anywhere", "then": "eat" }"#).contains("keep, take or"));
    assert_eq!(bad(r#"{ "on": "anywhere", "script": [{ "id": "u9", "type": "actor.face", "actor": "$player", "direction": "up" }] }"#), "");
}

// ---------------------------------------------------------------- touch (milestone 5)

impl Console {
    /// The stylus on a touch cell for 3 frames, then lifted; then 30 frames.
    fn touch(&mut self, col: u8, row: u8) {
        self.sys.input_mut().stylus = Some((col, row));
        self.frames(3);
        self.sys.input_mut().stylus = None;
        self.frames(30);
    }
}

/// use_project, sc_a's taps going to inventory.tap, the dog saying something (v_b = 5).
fn tap_project(init_a: &str) -> MemFiles {
    let mut f = use_project(init_a);
    let sc = String::from_utf8(f.0["scenes/sc_a.json"].clone())
        .unwrap()
        .replace(
            r#""a_dog": { "name": "Dog", "sprite": "sp_box", "x": 100, "y": 84 }"#,
            r#""a_dog": { "name": "Dog", "sprite": "sp_box", "x": 100, "y": 84, "scripts": { "interact": [{ "id": "d1", "type": "var.set", "var": "v_b", "value": 5 }] } }"#,
        )
        .replace(r#""scripts": { "init": ["#, r#""scripts": { "touch": [{ "id": "tp", "type": "inventory.tap" }], "init": ["#);
    f.0.insert("scenes/sc_a.json".into(), sc.into_bytes());
    f
}

#[test]
fn taps_use_the_inventory() {
    // The player at 100, 80 (cell 6, 4), the dog just below it (cell 6, 5).
    let a = r#"
      { "id": "a1", "type": "object.carry", "object": "o_bone" },
      { "id": "a2", "type": "object.carry", "object": "o_cake" },
      { "id": "a3", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let build = common::compiled(&tap_project(a));
    let mut c = Console::play(&build, &[]);
    assert_eq!(c.var("v_done"), 1);
    let hand = |c: &Console| c.byte(&build, "inv_used");

    // The player: the inventory; A picks the bone, into the hand.
    c.touch(6, 4);
    assert_eq!(c.byte(&build, "tap_res"), 1, "the player");
    assert_ne!(c.byte(&build, "menu_open"), 0, "the inventory's menu");
    c.press(gc_core::button::A);
    assert_eq!(hand(&c), BONE as u8);

    // The dog, in reach once the player faces it: the bone is used on it (its entry takes it).
    c.touch(6, 5);
    assert_eq!(c.byte(&build, "tap_res"), 2, "the dog, in reach");
    assert_eq!(c.sys.peek(0xE100 + 15), 0, "the player faces down, at it");
    assert_eq!(c.var("v_a"), 1, "the dog's entry");
    assert_eq!(c.place(BONE)[0], 0xFE, "taken");
    assert_eq!((hand(&c), c.carried(&build)), (0xFF, vec![CAKE as u8]), "the hand empty");

    // The cake in hand, used where nothing fits it: the use text.
    c.touch(6, 4);
    c.press(gc_core::button::A);
    assert_eq!(hand(&c), CAKE as u8);
    c.touch(0, 0);
    assert_eq!(c.byte(&build, "tap_res"), 0, "nothing there");
    assert_ne!(c.byte(&build, "text_open"), 0, "Nothing happens.");
    c.press(gc_core::button::A);
    assert_eq!(hand(&c), 0xFF);

    // In hand again, then the player: put down where it stands.
    c.touch(6, 4);
    c.press(gc_core::button::A);
    c.touch(6, 4);
    assert_eq!(c.byte(&build, "menu_open"), 0, "no menu: put down");
    assert_eq!((c.place(CAKE)[0], c.carried(&build), hand(&c)), (0, vec![], 0xFF), "in sc_a, at the player's feet");

    // The dog with nothing in hand: it talks.
    c.touch(6, 5);
    assert_eq!(c.var("v_b"), 5);
}
