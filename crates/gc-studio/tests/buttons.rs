//! Scripts attached to buttons (`input.attach`, `input.detach`): a press starts the script,
//! not again while it still runs, not while the text box is open, and not after it is
//! detached or the scene changes. Runs under the open BIOS.

mod common;

use common::*;
use gc_core::button;

#[test]
fn a_press_runs_the_attached_script() {
    let b = compiled(&project_scenes(&[
        (
            "sc_main",
            r#"{ "id": "i0", "type": "var.set", "var": "v_a", "value": 0 },
               { "id": "i1", "type": "var.set", "var": "v_b", "value": 0 },
               { "id": "i2", "type": "var.set", "var": "v_c", "value": 0 },
               { "id": "i3", "type": "input.attach", "button": "a", "script": [
                   { "id": "a1", "type": "var.add", "var": "v_a", "value": 1 },
                   { "id": "a2", "type": "control.if", "condition": { "op": ">=", "args": [{ "var": "v_a" }, 3] }, "then": [
                       { "id": "a3", "type": "input.detach", "button": "a" } ] } ] },
               { "id": "i4", "type": "input.attach", "button": "b", "script": [
                   { "id": "b1", "type": "var.add", "var": "v_b", "value": 1 },
                   { "id": "b2", "type": "control.wait", "ticks": 30 } ] },
               { "id": "i5", "type": "input.attach", "button": "up", "script": [
                   { "id": "u1", "type": "var.add", "var": "v_c", "value": 1 },
                   { "id": "u2", "type": "text.show", "pages": ["Hello"] } ] },
               { "id": "i6", "type": "input.attach", "button": "pause", "script": [
                   { "id": "p1", "type": "scene.change", "scene": "sc_two" } ] },
               { "id": "i7", "type": "var.set", "var": "v_done", "value": 1 }"#,
        ),
        ("sc_two", r#"{ "id": "t1", "type": "var.set", "var": "v_done", "value": 2 }"#),
    ]));
    let mut r = Run::start(&b);
    assert_eq!(r.var("v_done"), 1, "the scene's init script ran to the end");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 1, "A runs its script");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 2, "every time");

    // B's script waits 30 ticks: a press while it runs doesn't start it again.
    r.press(button::B);
    r.press(button::B);
    assert_eq!(r.var("v_b"), 1, "not again while it runs");
    r.frames(30);
    r.press(button::B);
    assert_eq!(r.var("v_b"), 2, "again once it has ended");

    // Up's script opens the text box: no button scripts run until it closes, and the A that
    // closes it doesn't run A's.
    r.press(button::UP);
    assert_eq!(r.var("v_c"), 1);
    assert!(r.drawn(108..160), "the text box is open");
    r.press(button::UP);
    r.press(button::B);
    assert_eq!((r.var("v_c"), r.var("v_b")), (1, 2), "nothing while the box is open");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 2, "the A that closed the box ran nothing");
    r.frames(4);
    assert!(!r.drawn(108..160), "closed");

    // A's script detaches itself on its third run.
    r.press(button::A);
    assert_eq!(r.var("v_a"), 3);
    r.press(button::A);
    assert_eq!(r.var("v_a"), 3, "detached");

    // Pause changes scene, which takes every attachment away.
    r.press(button::PAUSE);
    assert_eq!(r.var("v_done"), 2, "in the second scene");
    r.press(button::B);
    r.press(button::UP);
    assert_eq!((r.var("v_b"), r.var("v_c")), (2, 1), "the second scene attached nothing");
}

#[test]
fn the_compiler_checks_attachments() {
    let e = errors_of(&project(r#"{ "id": "i1", "type": "input.attach", "button": "menu", "script": [] }"#));
    assert!(e.contains("unknown button"), "{e}");
    let e = errors_of(&project(r#"{ "id": "i1", "type": "input.attach", "button": "a", "script": [ { "id": "x1", "type": "var.set", "var": "v_nope", "value": 1 } ] }"#));
    assert!(e.contains("v_nope"), "the attached script's own errors: {e}");
    let e = errors_of(&project(r#"{ "id": "i1", "type": "input.detach", "button": "c" }"#));
    assert!(e.is_empty(), "{e}");
}
