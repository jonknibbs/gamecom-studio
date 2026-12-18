//! Props in the real editor window (phase 23, milestone 5): the Props tool (R) picks a
//! library picture and places it on the Room, adding its sprite, in one undo step; a prop is
//! dragged (snapped to 8 pixels, or free with Alt), flipped, given walls, reordered, copied
//! with Ctrl+D and deleted, each an undo step; a sprite dragged from the sidebar becomes a
//! prop. Screenshots go to the temp folder as `gcstudio-props-*.png`.

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::{model, props};
use serde_json::Value;

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a
    });
    h.run();
    h.get_all_by_label("Room").next().unwrap().click(); // the scene (a background is called Room too)
    h.run();
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-props-{name}.png")));
    }
}

fn on_canvas(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

fn button(h: &mut Harness<App>, pos: Pos2, pressed: bool, modifiers: Modifiers) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers });
}

fn click_canvas(h: &mut Harness<App>, x: f32, y: f32) {
    let at = on_canvas(h, x, y);
    h.event(Event::PointerMoved(at));
    button(h, at, true, Modifiers::NONE);
    button(h, at, false, Modifiers::NONE);
    h.run();
}

/// Drag on the canvas from one scene pixel to another, in small steps, with `modifiers` held.
fn drag(h: &mut Harness<App>, from: (f32, f32), to: (f32, f32), modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    let a = on_canvas(h, from.0, from.1);
    h.event(Event::PointerMoved(a));
    button(h, a, true, modifiers);
    h.run();
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.event(Event::PointerMoved(on_canvas(h, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)));
        h.run();
    }
    button(h, on_canvas(h, to.0, to.1), false, modifiers);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

fn room(h: &Harness<App>) -> Value {
    model::scene_by_id(h.state().project(), "sc_room").expect("the Room").scene
}

fn the_props(h: &Harness<App>) -> Vec<Value> {
    props::list(&room(h))
}

fn press(h: &mut Harness<App>, key: Key, modifiers: Modifiers) {
    h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.run();
}

#[test]
fn a_library_picture_is_placed_moved_and_changed() {
    let mut h = harness();
    // The canvas has the keys.
    click_canvas(&mut h, 2.0, 150.0);
    press(&mut h, Key::R, Modifiers::NONE);
    assert_eq!(h.state().scene_ui().unwrap().tool(), gc_editor::scene::Tool::Props);
    shot(&mut h, "palette");
    let sprites_before = model::sprites(h.state().project()).len();
    h.get_by_label("Barrel, in the library").click();
    h.run();
    click_canvas(&mut h, 61.0, 99.0);
    shot(&mut h, "placed");
    let all = the_props(&h);
    assert_eq!(all.len(), 1);
    assert_eq!(props::at(&all[0]), (64, 96), "snapped to 8 pixels");
    assert_eq!(model::sprites(h.state().project()).len(), sprites_before + 1, "the Barrel added to the game");
    // One undo step takes both back.
    press(&mut h, Key::Z, Modifiers::COMMAND);
    assert!(the_props(&h).is_empty());
    assert_eq!(model::sprites(h.state().project()).len(), sprites_before, "the Barrel gone too");
    press(&mut h, Key::Y, Modifiers::COMMAND);
    assert_eq!(the_props(&h).len(), 1);

    // Dragged: snapped, then free with Alt.
    drag(&mut h, (64.0, 90.0), (83.0, 90.0), Modifiers::NONE);
    assert_eq!(props::at(&the_props(&h)[0]), (80, 96));
    drag(&mut h, (80.0, 90.0), (83.0, 91.0), Modifiers::ALT);
    assert_eq!(props::at(&the_props(&h)[0]), (83, 97), "Alt moves it off the grid");

    // Flip, walls: each an undo step.
    h.get_by_label("Flip").click();
    h.run();
    h.get_by_label("Adds walls").click();
    h.run();
    let p = &the_props(&h)[0];
    assert_eq!((p["flip"].clone(), p["walls"].clone()), (Value::Bool(true), Value::Bool(true)));
    assert!(!props::walls(h.state().project(), &room(&h)).is_empty(), "its hitbox's cells are walls");
    shot(&mut h, "walls");
    press(&mut h, Key::Z, Modifiers::COMMAND);
    assert!(the_props(&h)[0].get("walls").is_none(), "Undo takes the walls off");
    assert_eq!(the_props(&h)[0]["flip"], true, "and leaves the flip");

    // A copy with Ctrl+D, in front; To the back puts it under; Delete takes it out.
    press(&mut h, Key::D, Modifiers::COMMAND);
    let ids: Vec<String> = the_props(&h).iter().map(|p| p["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Prop(ids[1].clone())), "the copy selected");
    h.get_by_label("To back").click();
    h.run();
    assert_eq!(the_props(&h)[0]["id"], ids[1].as_str(), "the copy is under the first now");
    press(&mut h, Key::Delete, Modifiers::NONE);
    assert_eq!(the_props(&h).len(), 1);
    assert_eq!(the_props(&h)[0]["id"], ids[0].as_str());
    // The scene's inspector says what they cost.
    press(&mut h, Key::Escape, Modifiers::NONE);
    h.get_by_label("Select").click();
    h.run();
    click_canvas(&mut h, 2.0, 150.0);
    assert!(h.query_by_label_contains("1 prop: ").is_some(), "the scene's inspector gives the cost");
    shot(&mut h, "scene");
}

#[test]
fn a_sprite_dragged_from_the_sidebar_is_a_prop() {
    let mut h = harness();
    let row = h.get_by_label("Old man").rect().center();
    h.event(Event::PointerMoved(row));
    button(&mut h, row, true, Modifiers::NONE);
    h.run();
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        h.event(Event::PointerMoved(row.lerp(on_canvas(&h, 100.0, 60.0), t)));
        h.run();
    }
    let drop = on_canvas(&h, 100.0, 60.0);
    button(&mut h, drop, false, Modifiers::NONE);
    h.run();
    h.run();
    let all = the_props(&h);
    assert_eq!(all.len(), 1, "dropped on the scene");
    assert_eq!(all[0]["sprite"], "sp_old_man");
    assert_eq!(props::at(&all[0]), (104, 64), "snapped");
    shot(&mut h, "dropped");
}
