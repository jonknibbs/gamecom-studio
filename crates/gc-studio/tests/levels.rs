//! The level list (phase 11, milestone 3): `levels` in project.json, `engine.level`, and the
//! events `level.next` and `level.go`. Through the list in order, past its end to the scene
//! after it, to a level by number, the player placed where each level says, and the level
//! kept in a save and a password. Under the open BIOS (common::Run).

mod common;

use common::*;
use gc_core::button;
use gc_studio::MemFiles;
use gc_studio::password::decode;

/// `scenes` (point and click, the first the start) and a top-down `sc_walk` whose init is
/// `walk`, with `levels` (the JSON of project.json's levels object) and `extra` (more of
/// project.json, ending in a comma) added.
fn game(scenes: &[(&str, &str)], walk: &str, levels: &str, extra: &str) -> MemFiles {
    let mut f = project_scenes(scenes);
    let p = String::from_utf8(f.0["project.json"].clone())
        .unwrap()
        .replace(r#"  "variables""#, &format!(r#"  "levels": {levels}, {extra}  "variables""#));
    f.0.insert("project.json".into(), p.into_bytes());
    let w = r#"{ "format": "gcs-scene", "version": 1, "id": "sc_walk", "name": "Walk", "type": "topdown",
  "background": "bg_plain", "scripts": { "init": [ EVENTS ] } }"#
        .replace("EVENTS", walk);
    f.0.insert("scenes/sc_walk.json".into(), w.into_bytes());
    f
}

fn set(id: &str, var: &str, value: &str) -> String {
    format!(r#"{{ "id": "{id}", "type": "var.set", "var": "{var}", "value": {value} }}"#)
}

const LEVEL: &str = r#"{ "engine": "level" }"#;

fn wait(id: &str) -> String {
    format!(r#"{{ "id": "{id}", "type": "input.wait", "buttons": ["a"] }}"#)
}

/// A, then long enough for a fade out and in.
fn next(r: &mut Run) {
    r.press(button::A);
    r.frames(60);
}

#[test]
fn levels_run_in_order_then_back_to_the_start() {
    let next_ev = |id: &str| format!(r#"{{ "id": "{id}", "type": "level.next", "transition": "fade" }}"#);
    let f = game(
        &[
            ("sc_title", &[set("t1", "v_a", LEVEL), wait("t2"), next_ev("t3")].join(",")),
            ("sc_one", &[set("o1", "v_b", LEVEL), set("o2", "v_a", "7"), wait("o3"), next_ev("o4")].join(",")),
        ],
        &[
            set("w1", "v_c", LEVEL),
            set("w2", "v_d", r#"{ "actor": "$player", "prop": "x" }"#),
            set("w3", "v_e", r#"{ "actor": "$player", "prop": "y" }"#),
            set("w4", "v_done", r#"{ "actor": "$player", "prop": "direction" }"#),
            wait("w5"),
            next_ev("w6"),
        ]
        .join(","),
        r#"{ "list": [ { "scene": "sc_one" }, { "scene": "sc_walk", "x": 50, "y": 60, "direction": "left" }, { "scene": "sc_one" } ] }"#,
        "",
    );
    let mut r = Run::start(&compiled(&f));
    assert_eq!(r.var("v_a"), 0, "no level before the first");
    next(&mut r);
    assert_eq!(r.var("v_b"), 1, "level 1");
    next(&mut r);
    assert_eq!(r.var("v_c"), 2, "level 2");
    assert_eq!((r.var("v_d"), r.var("v_e")), (50, 60), "the player arrives where level 2 says");
    assert_eq!(r.var("v_done"), 3, "facing left");
    next(&mut r);
    assert_eq!(r.var("v_b"), 3, "level 3: the same scene as level 1");
    assert_eq!(r.var("v_a"), 7);
    next(&mut r);
    assert_eq!(r.var("v_a"), 0, "after the last, the start, with no level");
    next(&mut r);
    assert_eq!(r.var("v_b"), 1, "and level.next begins again");
}

#[test]
fn level_go_jumps_and_past_the_list_goes_after_it() {
    let go = |id: &str, n: &str| format!(r#"{{ "id": "{id}", "type": "level.go", "level": {n} }}"#);
    let f = game(
        &[
            ("sc_title", &[set("t1", "v_e", "2"), wait("t2"), go("t3", r#"{ "var": "v_e" }"#)].join(",")),
            ("sc_one", &[set("o1", "v_d", LEVEL), wait("o2"), go("o3", "0")].join(",")),
            ("sc_two", &[set("w1", "v_b", LEVEL), wait("w2"), go("w3", "5")].join(",")),
            (
                "sc_end",
                &[
                    set("e1", "v_c", LEVEL),
                    set("e2", "v_done", r#"{ "op": "+", "args": [{ "var": "v_done" }, 1] }"#),
                    wait("e3"),
                    go("e4", "1"),
                ]
                .join(","),
            ),
        ],
        "",
        r#"{ "list": [ { "scene": "sc_one" }, { "scene": "sc_two" } ], "after": { "scene": "sc_end" } }"#,
        "",
    );
    let mut r = Run::start(&compiled(&f));
    next(&mut r);
    assert_eq!(r.var("v_b"), 2, "level.go 2, from a variable");
    next(&mut r);
    assert_eq!((r.var("v_c"), r.var("v_done")), (0, 1), "level.go 5: past the list, to after it, level 0");
    next(&mut r);
    assert_eq!(r.var("v_d"), 1, "level.go 1");
    next(&mut r);
    assert_eq!((r.var("v_c"), r.var("v_done")), (0, 2), "level.go 0: after it too");
}

#[test]
fn the_level_is_kept_in_a_save_and_a_password() {
    // Level 2 saves, shows the password, and goes back to the title; the title loads the
    // save, which brings level 2 back, so level.next goes on to level 3.
    let one = r#"{ "id": "o1", "type": "var.set", "var": "v_c", "value": { "engine": "level" } },
      { "id": "o2", "type": "control.if", "condition": { "op": "==", "args": [{ "engine": "level" }, 2] },
        "then": [ { "id": "o3", "type": "save.save" }, { "id": "o4", "type": "password.show" },
                  { "id": "o5", "type": "var.set", "var": "v_e", "value": 1 },
                  { "id": "o6", "type": "level.go", "level": 0 } ],
        "else": [ { "id": "o7", "type": "input.wait", "buttons": ["a"] }, { "id": "o8", "type": "level.next" } ] }"#;
    let title = r#"{ "id": "t1", "type": "var.set", "var": "v_a", "value": { "engine": "level" } },
      { "id": "t2", "type": "control.if", "condition": { "op": "==", "args": [{ "var": "v_e" }, 1] },
        "then": [ { "id": "t3", "type": "save.load" },
                  { "id": "t4", "type": "var.set", "var": "v_b", "value": { "engine": "level" } } ] },
      { "id": "t5", "type": "input.wait", "buttons": ["a"] }, { "id": "t6", "type": "level.next" }"#;
    let mut f = game(
        &[("sc_title", title), ("sc_one", one)],
        "",
        r#"{ "list": [ { "scene": "sc_one" }, { "scene": "sc_one" }, { "scene": "sc_one" } ], "saved": true, "password": true }"#,
        "",
    );
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""programId": "0000""#, r#""programId": "0042""#);
    f.0.insert("project.json".into(), p.into_bytes());
    let b = compiled(&f);
    let mut r = Run::start(&b);
    assert_eq!(r.var("v_a"), 0);
    next(&mut r);
    assert_eq!(r.var("v_c"), 1);
    next(&mut r);
    assert_eq!(r.var("v_c"), 2);
    // The password shows: level 2 of 0-3, in 2 bits, the first (and only) value.
    let pw_text = b.sym.lines().find(|l| l.ends_with(" pw_text")).map(|l| u16::from_str_radix(&l[3..7], 16).unwrap()).unwrap();
    let text: String = (0..96).map(|i| r.sys.peek(pw_text + i)).take_while(|&b| b != 0).map(|b| b as char).collect();
    let pw: String = text.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    assert_eq!(decode(0x0042, 1, &[2], &pw[pw.len() - gc_studio::password::chars_for(gc_studio::password::bytes_for(2))..]), Some(vec![2]), "{text}");
    next(&mut r); // closes the password: back to the title
    assert_eq!((r.var("v_a"), r.var("v_b")), (0, 2), "the title starts at no level; the save brings level 2 back");
    next(&mut r);
    assert_eq!(r.var("v_c"), 3, "so level.next goes on to level 3");
}

#[test]
fn the_compiler_checks_levels() {
    let e = |levels: &str, events: &str| errors_of(&game(&[("sc_title", events)], "", levels, ""));
    let one = r#"{ "list": [ { "scene": "sc_title" } ] }"#;
    let next = r#"{ "id": "n1", "type": "level.next" }"#;
    assert!(e(one, next).is_empty(), "{}", e(one, next));
    // No levels: it builds, going to the start, with a warning.
    let b = compiled(&game(&[("sc_title", next)], "", r#"{ "list": [] }"#, ""));
    let w: Vec<String> = b.warnings.iter().map(|w| w.to_string()).collect();
    assert!(w.iter().any(|w| w.contains("level.next: the game has no levels yet")), "{w:?}");
    assert!(e(r#"{ "list": [ { "scene": "sc_nope" } ] }"#, "").contains("level 1: there is no scene \"sc_nope\""));
    assert!(e(r#"{ "list": [ { "scene": "sc_title" }, { "scene": "sc_walk" } ] }"#, "").contains("level 2: give where the player arrives"));
    assert!(e(r#"{ "list": [ { "scene": "sc_walk", "x": 4 } ] }"#, "").contains("both x and y"));
    assert!(e(r#"{ "list": [ { "scene": "sc_walk", "x": 4, "y": 4, "direction": "north" } ] }"#, "").contains("not a direction"));
    assert!(e(r#"{ "list": [], "after": { "scene": "sc_gone" } }"#, "").contains("levels.after: there is no scene"));
    assert!(e(r#"{ "list": [], "saved": true }"#, "").contains("there are no levels"));
    assert!(e(one, r#"{ "id": "g1", "type": "level.go" }"#).contains("level"));
    assert!(e(one, r#"{ "id": "g1", "type": "level.go", "level": 1, "transition": "wipe" }"#).contains("none, fade or flash"));
}
