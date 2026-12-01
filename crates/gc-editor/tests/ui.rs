//! The editor's UI, driven headlessly with egui_kittest: navigation, selecting and dragging
//! an actor on the canvas, undo, painting walls, a new scene, and Play. Screenshots of each
//! step go to the OS temp folder (gcstudio-ui-*.png) to look at; the checks are on state.

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::{is_solid, scene_by_id};
use gc_editor::scene::Sel;

fn example() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

fn harness() -> Harness<'static, App> {
    Harness::builder().with_size((1200.0, 800.0)).wgpu().build_eframe(|_| App::new(Some(example())))
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-ui-{name}.png")));
    }
}

/// A point on the scene canvas, in scene pixels.
fn on_canvas(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

/// Press or release the mouse at scene pixel x, y.
fn press(h: &mut Harness<App>, x: f32, y: f32, pressed: bool) {
    let pos = on_canvas(h, x, y);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run();
}

/// Click at scene pixel x, y: press and release a frame apart, as a mouse does.
fn click(h: &mut Harness<App>, x: f32, y: f32) {
    let pos = on_canvas(h, x, y);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn old_man_x(h: &Harness<App>) -> i64 {
    scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"]["a_old_man"]["x"].as_i64().unwrap()
}

#[test]
fn edits_a_scene_with_the_mouse_and_undoes() {
    let mut h = harness();
    h.run();
    assert_eq!(h.state().view(), "world");
    shot(&mut h, "1-world");

    h.get_by_label("Room").click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_room");
    shot(&mut h, "2-room");

    // Click the old man (his origin is 146, 66; his body is above it): selected.
    click(&mut h, 146.0, 60.0);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Actor("a_old_man".into())));
    shot(&mut h, "3-selected");

    // Drag him 20 pixels left, in small steps as a mouse would.
    press(&mut h, 146.0, 60.0, true);
    for i in 1..=10 {
        let pos = on_canvas(&h, 146.0 - 2.0 * i as f32, 60.0);
        h.event(Event::PointerMoved(pos));
        h.run();
    }
    press(&mut h, 126.0, 60.0, false);
    assert_eq!(old_man_x(&h), 126, "dragged");
    shot(&mut h, "4-dragged");

    // One undo puts the whole drag back.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(old_man_x(&h), 146, "undone in one step");

    // Paint a wall in the middle of the floor.
    h.get_by_label("Walls").click();
    h.run();
    click(&mut h, 100.0, 100.0);
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    assert!(is_solid(&room, 100 / 8, 100 / 8), "a wall");
    shot(&mut h, "5-wall");
}

#[test]
fn makes_a_scene_and_plays() {
    let mut h = harness();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_1");
    assert!(scene_by_id(h.state().project(), "sc_1").is_some());
    shot(&mut h, "6-new-scene");

    if gc_editor::play::default_bios_dir().is_none() {
        return;
    }
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step(); // the launch sequence runs in slices, one per frame
    }
    let c = h.state().console().expect("playing");
    assert!(c.launched(), "launched after {} frames", c.frames);
    assert_eq!(c.sys.peek(0xE100) & 1, 1, "the player is there");
    shot(&mut h, "7-playing");
}
