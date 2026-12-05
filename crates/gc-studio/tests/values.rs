//! The engine values `scene` (the scene playing, compared with a scene by its id) and
//! `choice` (the option last picked, B's cancel too, kept across scenes). Runs under the open
//! BIOS.

mod common;

use common::*;
use gc_core::button;

fn is_scene(id: &str) -> String {
    format!(r#"{{ "op": "==", "args": [{{ "engine": "scene" }}, {{ "const": "{id}" }}] }}"#)
}

#[test]
fn scripts_read_the_scene_and_the_last_choice() {
    let one = format!(
        r#"{{ "id": "e1", "type": "var.set", "var": "v_a", "value": {} }},
           {{ "id": "e2", "type": "var.set", "var": "v_b", "value": {} }},
           {{ "id": "e3", "type": "text.choice", "var": "v_d", "prompt": "Which?", "options": ["Left", "Right"] }},
           {{ "id": "e4", "type": "var.set", "var": "v_c", "value": {{ "engine": "choice" }} }},
           {{ "id": "e5", "type": "scene.change", "scene": "sc_two", "x": 100, "y": 80, "transition": "none" }}"#,
        is_scene("sc_one"),
        is_scene("sc_two")
    );
    let two = format!(
        r#"{{ "id": "f1", "type": "var.set", "var": "v_e", "value": {} }},
           {{ "id": "f2", "type": "text.choice", "var": "v_b", "options": ["Yes", "No", "Maybe"], "cancel": 2 }},
           {{ "id": "f3", "type": "var.set", "var": "v_done", "value": {{ "op": "+", "args": [{{ "engine": "choice" }}, 10] }} }}"#,
        is_scene("sc_two")
    );
    let b = compiled(&project_scenes(&[("sc_one", &one), ("sc_two", &two)]));
    let mut r = Run::start(&b);
    assert_eq!((r.var("v_a"), r.var("v_b")), (1, 0), "in sc_one, not sc_two");
    r.press(button::DOWN);
    r.press(button::A);
    r.frames(4);
    assert_eq!((r.var("v_d"), r.var("v_c")), (1, 1), "Right: the choice's variable and engine.choice");
    r.frames(10);
    assert_eq!(r.var("v_e"), 1, "now in sc_two");
    assert_eq!(r.var("v_done"), 0, "the second choice waits");
    // B picks the cancel option, and engine.choice is it.
    r.sys.input_mut().buttons = button::B;
    r.frames(3);
    r.sys.input_mut().buttons = 0;
    r.frames(6);
    assert_eq!((r.var("v_b"), r.var("v_done")), (2, 12));
}

#[test]
fn the_compiler_checks_scenes_in_expressions() {
    let set = |value: &str| format!(r#"{{ "id": "e1", "type": "var.set", "var": "v_a", "value": {value} }}"#);
    let e = errors_of(&project(&set(r#"{ "const": "sc_nowhere" }"#)));
    assert!(e.contains("sc_nowhere"), "{e}");
    let e = errors_of(&project(&set(r#"{ "const": "v_b" }"#)));
    assert!(e.contains("\"v_b\" is not a constant or a scene"), "{e}");
    let e = errors_of(&project(&set(r#"{ "engine": "weather" }"#)));
    assert!(e.contains("the engine has no value \"weather\""), "{e}");
}
