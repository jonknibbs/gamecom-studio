//! The editor's UI, driven headlessly with egui_kittest: navigation, selecting and dragging
//! an actor on the canvas, undo, painting walls, a new scene, Play, editing a script's events
//! and renaming a variable. Screenshots of each
//! step go to the OS temp folder (gcstudio-ui-*.png) to look at; the checks are on state.

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::{is_solid, scene_by_id};
use gc_editor::scene::Sel;
use serde_json::{Value, json};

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

fn talk_script(h: &Harness<App>) -> Vec<Value> {
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    room["actors"]["a_old_man"]["scripts"]["interact"].as_array().unwrap().clone()
}

/// Select all in the focused field and type over it.
fn retype(h: &mut Harness<App>, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label(label).type_text(text);
    h.run();
}

#[test]
fn edits_events_and_variables() {
    let mut h = harness();
    h.run();
    h.get_by_label("Room").click();
    h.run();
    click(&mut h, 146.0, 60.0);
    // The old man's talk script is listed, one line per event.
    assert!(h.query_by_label("When talked to (5)").is_some());
    h.get_by_label("talks += 1").click();
    h.run();
    shot(&mut h, "8-event");

    // An expression typed as text is stored as a tree.
    let add = "Add (negative to take away)";
    retype(&mut h, add, "visits + 2");
    assert_eq!(talk_script(&h)[0]["value"], json!({ "op": "+", "args": [{ "var": "v_visits" }, 2] }));
    // A mistake is explained, and the project keeps the last value that made sense.
    h.get_by_label(add).type_text(" *");
    h.run();
    assert!(h.query_by_label_contains("missing at the end").is_some());
    assert_eq!(talk_script(&h)[0]["value"]["args"][1], 2);
    shot(&mut h, "9-expression");
    // The typing was one undo step.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(talk_script(&h)[0]["value"], 1);
    assert!(h.query_by_label("talks += 1").is_some());

    // A new event from the menu: + Event > Text > Show text (the list's own + Event is last).
    h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_by_label("Text").click();
    h.run();
    h.get_by_label("Show text").click();
    h.run();
    let s = talk_script(&h);
    assert_eq!((s.len(), s[5]["type"].as_str()), (6, Some("text.show")));
    retype(&mut h, "Text (a blank line starts a new box)", "You've talked {$v_talks} times.");
    assert_eq!(talk_script(&h)[5]["pages"], json!(["You've talked {$v_talks} times."]));
    shot(&mut h, "10-new-event");

    // Rename a variable: scripts show the new name and their files don't change.
    let before = h.state().project().files["scenes/room.json"].clone();
    h.get_by_label("Variables").click();
    h.run();
    assert_eq!(h.state().view(), "variables");
    // The field (and the text inside it) have the value.
    h.get_all_by_value("talks").next().unwrap().focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_all_by_value("talks").next().unwrap().type_text("chats");
    h.run();
    shot(&mut h, "11-variables");
    assert_eq!(gc_editor::model::project_json(h.state().project())["variables"]["v_talks"]["name"], "chats");
    assert_eq!(h.state().project().files["scenes/room.json"], before);
    h.get_by_label("Room").click();
    h.run();
    click(&mut h, 146.0, 60.0);
    assert!(h.query_by_label("chats += 1").is_some(), "the summary uses the new name");
}
