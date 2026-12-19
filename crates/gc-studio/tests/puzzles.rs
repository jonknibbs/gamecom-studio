//! The build's check that each puzzle can be solved (phase 16, milestone 6; src/puzzles.rs):
//! a key behind the door it opens, a use that can only happen behind it, and the same world
//! put right. The compiler only: no emulator.

use gc_studio::image::{Pens, encode_png};
use gc_studio::{MemFiles, build};

/// A hall (the start) whose door to the cellar opens once v_open is on, and a key whose one
/// use, `on`, turns it on. The key starts in `key_in`.
fn world(key_in: &str, on: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "PUZZLES", "programId": "0C0D" }},
  "start": {{ "scene": "sc_hall", "x": 100, "y": 80 }},
  "player": {{ "sprite": "sp_box", "speed": 1 }},
  "variables": {{ "v_open": {{ "name": "open", "kind": "flag" }} }},
  "objects": {{
    "o_key": {{ "name": "Key", "sprite": "sp_box", "scene": "{key_in}", "x": 60, "y": 60,
      "uses": [{{ "on": {on}, "then": "take",
                  "script": [{{ "id": "u1", "type": "flag.set", "flag": "v_open", "value": true }}] }}] }}
  }}
}}"#
        )
        .into(),
    );
    let scene = |id: &str, name: &str, rest: &str| {
        format!(r#"{{ "format": "gcs-scene", "version": 1, "id": "{id}", "name": "{name}", "type": "topdown", "background": "bg_plain"{rest} }}"#).into_bytes()
    };
    put(
        "scenes/hall.json",
        scene(
            "sc_hall",
            "Hall",
            r#", "scripts": { "touch": [{ "id": "t1", "type": "inventory.tap" }] },
              "triggers": {
                "t_lock": { "name": "Lock", "rect": { "x": 150, "y": 60, "w": 16, "h": 16 } },
                "t_door": { "name": "Door", "rect": { "x": 184, "y": 60, "w": 16, "h": 16 }, "scripts": { "enter": [
                  { "id": "d1", "type": "control.if", "condition": { "var": "v_open" },
                    "then": [{ "id": "d2", "type": "scene.change", "scene": "sc_cellar", "x": 20, "y": 80 }],
                    "else": [{ "id": "d3", "type": "text.show", "pages": ["LOCKED."] }] }] } } }"#,
        ),
    );
    put(
        "scenes/cellar.json",
        scene("sc_cellar", "Cellar", r#", "actors": { "a_rat": { "name": "Rat", "sprite": "sp_box", "x": 100, "y": 100 } }"#),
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

/// The build's warnings, as text.
fn warnings(f: &MemFiles) -> Vec<String> {
    match build(f) {
        Ok(b) => b.warnings.iter().map(|w| w.to_string()).collect(),
        Err(e) => panic!("{:?}", e.errors),
    }
}

#[test]
fn a_key_behind_the_door_it_opens_is_found() {
    let w = warnings(&world("sc_cellar", r#"{ "trigger": "t_lock" }"#));
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("project.json: objects.o_key: Key can never be carried: it starts in Cellar"), "{w:?}");
}

#[test]
fn a_use_behind_the_door_it_opens_is_found() {
    // The key is in the hall, but its only use is on the rat in the cellar, behind the door
    // that use opens.
    let w = warnings(&world("sc_hall", r#"{ "actor": "a_rat" }"#));
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("project.json: objects.o_key.uses[0]: using Key there can never happen: the player can't get to Cellar"), "{w:?}");
}

#[test]
fn an_object_that_starts_nowhere_must_be_given() {
    // Out of the world, and nothing gives it.
    let w = warnings(&world("nowhere", r#"{ "trigger": "t_lock" }"#));
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("project.json: objects.o_key: Key can never be carried: it starts out of the world, and nothing that can happen gives it"), "{w:?}");
    // Given as the hall starts: solvable.
    let mut f = world("nowhere", r#"{ "trigger": "t_lock" }"#);
    let s = String::from_utf8(f.0["scenes/hall.json"].clone())
        .unwrap()
        .replace(r#""scripts": { "touch""#, r#""scripts": { "init": [{ "id": "g1", "type": "object.carry", "object": "o_key" }], "touch""#);
    f.0.insert("scenes/hall.json".into(), s.into_bytes());
    assert_eq!(warnings(&f), Vec::<String>::new());
}

#[test]
fn a_puzzle_that_can_be_solved_says_nothing() {
    assert_eq!(warnings(&world("sc_hall", r#"{ "trigger": "t_lock" }"#)), Vec::<String>::new());
    // A door that opens as the game starts leaves the cellar open, wherever the key is.
    let mut f = world("sc_cellar", r#"{ "trigger": "t_lock" }"#);
    let s = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""kind": "flag" }"#, r#""kind": "flag", "initial": true }"#);
    f.0.insert("project.json".into(), s.into_bytes());
    assert_eq!(warnings(&f), Vec::<String>::new());
}
