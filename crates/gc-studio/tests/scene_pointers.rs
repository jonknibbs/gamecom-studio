//! A scene's own scripts keep their far pointers in its data, which the engine copies to
//! `scene_ram` as the scene starts, not in the engine's banks: a scene costs those banks the
//! same however many scripts it has, and its scripts still start after another scene has
//! been in `scene_ram`. Custom scripts, which any scene calls, keep theirs in the engine's
//! banks. Runs under the console's BIOS when its dumps are found, otherwise the open BIOS
//! (common::launch).

mod common;

use common::*;
use gc_core::button;

/// Two scenes that go back and forth on A, each counting its starts and calling a custom
/// script that attaches B.
fn two_scenes() -> gc_studio::MemFiles {
    let scene = |count: &str, to: &str| {
        format!(
            r#"{{ "id": "{count}1", "type": "var.add", "var": "{count}", "value": 1 }},
               {{ "id": "{count}2", "type": "control.call", "script": "s_bind" }},
               {{ "id": "{count}3", "type": "input.attach", "button": "a", "script": [
                   {{ "id": "{count}4", "type": "scene.change", "scene": "{to}" }} ] }}"#
        )
    };
    let (a, b) = (scene("v_a", "sc_two"), scene("v_b", "sc_one"));
    let mut f = project_scenes(&[("sc_one", &a), ("sc_two", &b)]);
    f.0.insert(
        "scripts/bind.json".into(),
        br#"{ "format": "gcs-script", "version": 1, "id": "s_bind", "name": "bind", "script": [
    { "id": "c1", "type": "input.attach", "button": "b", "script": [
        { "id": "c2", "type": "var.add", "var": "v_c", "value": 1 } ] } ] }"#
            .to_vec(),
    );
    f
}

#[test]
fn a_scenes_scripts_start_from_its_data() {
    let b = compiled(&two_scenes());
    // The init scripts' far pointers are in scene_ram.
    let ram = b.label("scene_ram").unwrap()..b.label("scene_ram_end").unwrap();
    for sc in ["sc_one", "sc_two"] {
        let at = b.constant(&format!("g_si_{sc}")).unwrap_or_else(|| panic!("g_si_{sc}")) as u16;
        assert!(ram.contains(&at), "{sc}'s init script's far pointer at {at:04X}, not in scene_ram {ram:04X?}");
    }
    let mut r = Run::start(&b);
    r.frames(10);
    // project_scenes' variables start at -1.
    let starts = |r: &Run| (r.var("v_a") + 1, r.var("v_b") + 1);
    assert_eq!(starts(&r), (1, 0), "the first scene started");
    // Each scene's init script and A's script start from its own data, after the other
    // scene's was there.
    for (a, bb) in [(1, 1), (2, 1), (2, 2), (3, 2)] {
        r.press(button::A);
        r.frames(10);
        assert_eq!(starts(&r), (a, bb));
    }
    // The custom script's B script, attached again in each scene, starts from the engine's banks.
    r.press(button::B);
    assert_eq!(r.var("v_c") + 1, 1, "B runs the custom script's attached script");
}

#[test]
fn a_scenes_scripts_cost_the_engines_banks_nothing() {
    let attach = |n: usize| {
        (0..n)
            .map(|i| format!(r#"{{ "id": "x{i}", "type": "input.attach", "button": "a", "script": [{{ "id": "y{i}", "type": "var.add", "var": "v_a", "value": {i} }}] }}"#))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let code = |n: usize| compiled(&project_scenes(&[("sc_main", &attach(n))])).usage.code;
    assert_eq!(code(1), code(40), "40 scripts in a scene take no more of the engine's banks than 1");
}
