//! Making a sprite in the real editor window (egui_kittest): + Sprite's New sprite dialog
//! makes a 16x24 Character from the mannequin, which opens ready to draw; a stroke, the hitbox
//! resized and the origin moved on the canvas (each one undo step), a frame added and
//! deleted in a walk facing; then it's made the player's sprite and walks in Play, its walk
//! frames changing. Screenshots go to the temp folder as `gcstudio-sprites-*.png`.

use std::collections::BTreeSet;
use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::paint::Tool;
use serde_json::json;

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1280.0, 900.0)).wgpu().build_eframe(|_| App::new(Some(dir)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-sprites-{name}.png")));
    }
}

fn click(h: &mut Harness<App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn sprite(h: &Harness<App>) -> serde_json::Value {
    let id = h.state().view().strip_prefix("sprite:").expect("a sprite's view").to_owned();
    assets::find(h.state().project(), Kind::Sprite, &id).unwrap().v
}

/// Frame pixel x, y (in the frame being drawn) on the screen.
fn on(h: &Harness<App>, x: i64, y: i64) -> Pos2 {
    let (r, z, _) = h.state().sprite_ui().unwrap().paint.canvas.expect("the canvas is showing");
    r.min + vec2((x as f32 + 0.5) * z, (y as f32 + 0.5) * z)
}

fn drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)) {
    let pa = on(h, a.0, a.1);
    h.event(Event::PointerMoved(pa));
    h.event(Event::PointerButton { pos: pa, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=4 {
        h.event(Event::PointerMoved(on(h, a.0, a.1).lerp(on(h, b.0, b.1), k as f32 / 4.0)));
        h.run();
    }
    let pb = on(h, b.0, b.1);
    h.event(Event::PointerButton { pos: pb, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

/// The pens of a frame of the sprite.
fn frame_pens(h: &Harness<App>, anim: &str, set: &str, i: usize) -> gc_studio::image::Pens {
    let s = sprite(h);
    let pens = gc_editor::images::convert_pens(h.state().project(), &s).unwrap();
    let (x, y, w, hh) = assets::frame_rect(&s["animations"][anim]["facings"][set][i], None);
    pens.crop(x, y, w, hh)
}

fn key(h: &mut Harness<App>, k: Key, pressed: bool) {
    h.event(Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
}

#[test]
fn a_new_character_is_drawn_and_walks_in_play() {
    let mut h = harness();
    h.run();
    click(&mut h, "+ Sprite");
    assert!(h.query_by_label("New sprite").is_some());
    click(&mut h, "16x24");
    shot(&mut h, "1-new");
    click(&mut h, "Create");

    // Open in Draw on the first frame, with the pencil and the darkest shade.
    {
        let st = h.state().sprite_ui().expect("the new sprite's view");
        assert!(st.paint.on, "drawing");
        assert_eq!((st.paint.tool, st.paint.pen), (Tool::Pencil, 3));
        assert_eq!((st.anim.as_str(), st.set.as_str(), st.frame), ("idle", "down", 0));
    }
    let s = sprite(&h);
    assert_eq!(s["layout"], "frames");
    assert_eq!(assets::anim_names(&s), ["idle", "walk"]);
    assert!(frame_pens(&h, "idle", "down", 0).px.contains(&1), "the figure to draw over");

    // A stroke across the figure's head.
    drag(&mut h, (3, 4), (12, 4));
    assert!((3..=12).all(|x| frame_pens(&h, "idle", "down", 0).at(x, 4) == 3));
    shot(&mut h, "2-drawn");

    // Origin and hitbox (key H): the hitbox (x -4, y -6, 8x6 from the origin at 8,23) made
    // wider by its corner, then the origin dragged up a pixel, and that undone alone.
    key(&mut h, Key::H, true);
    key(&mut h, Key::H, false);
    h.run();
    assert_eq!(h.state().sprite_ui().unwrap().paint.tool, Tool::Origin);
    assert_eq!(sprite(&h)["hitbox"], json!({ "x": -4, "y": -6, "w": 8, "h": 6 }));
    drag(&mut h, (11, 22), (13, 22));
    assert_eq!(sprite(&h)["hitbox"], json!({ "x": -4, "y": -6, "w": 10, "h": 6 }));
    drag(&mut h, (8, 23), (8, 21));
    assert_eq!(sprite(&h)["animations"]["idle"]["facings"]["down"][0]["origin"], json!({ "x": 8, "y": 21 }));
    shot(&mut h, "3-origin");
    click(&mut h, "Undo");
    assert_eq!(sprite(&h)["animations"]["idle"]["facings"]["down"][0]["origin"], json!({ "x": 8, "y": 23 }));
    assert_eq!(sprite(&h)["hitbox"]["w"], 10, "the hitbox's change is its own step");

    // The walk, facing right: a frame added (its own cell) and deleted again.
    click(&mut h, "walk");
    click(&mut h, "Right (mirrored for left)");
    let before = frame_pens(&h, "walk", "side", 0);
    click(&mut h, "+ Frame");
    assert_eq!(assets::frames(&sprite(&h), "walk", "side").len(), 5);
    assert_eq!(h.state().sprite_ui().unwrap().frame, 1);
    assert!(frame_pens(&h, "walk", "side", 1).px.iter().all(|&v| v == 0), "a blank frame");
    assert_eq!(frame_pens(&h, "walk", "side", 0), before);
    click(&mut h, "Delete frame");
    assert_eq!(assets::frames(&sprite(&h), "walk", "side").len(), 4);
    let id = sprite(&h)["id"].as_str().unwrap().to_owned();
    let name = sprite(&h)["name"].as_str().unwrap().to_owned();

    // The player's sprite, in Game settings.
    click(&mut h, "Game settings");
    click(&mut h, "Player's sprite");
    h.get_all_by_label(&name).last().unwrap().click();
    h.run();
    assert_eq!(gc_editor::model::project_json(h.state().project())["player"]["sprite"], id.as_str());

    // Play: it walks right, its walk's frames changing.
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    assert!(h.state().console().unwrap().launched());
    let peek = |h: &Harness<App>, a: u16| h.state().console().unwrap().sys.peek(a);
    let x0 = peek(&h, 0xE102);
    key(&mut h, Key::ArrowRight, true);
    let mut frames = BTreeSet::new();
    for _ in 0..30 {
        h.step();
        assert_eq!((peek(&h, 0xE100 + 14), peek(&h, 0xE100 + 15)), (1, 2), "walking, facing right");
        frames.insert(peek(&h, 0xE100 + 18));
    }
    shot(&mut h, "4-walking");
    key(&mut h, Key::ArrowRight, false);
    h.step();
    assert!(peek(&h, 0xE102) > x0 + 10, "it moved right: {x0} to {}", peek(&h, 0xE102));
    assert!(frames.len() >= 2, "its walk frames play: {frames:?}");
}
