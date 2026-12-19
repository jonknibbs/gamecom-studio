//! Animated areas in the real editor window (egui_kittest): part of the Room's background
//! made an area with Animate this area, its two frames drawn over the background (a torch
//! that flickers), a second area placed in the Room only, and both played: the first flickers
//! on the console in the Room and in the Garden (given the same background), the second only
//! in the Room. Another reorders an area's frames by dragging, and another places the hero's
//! walk in the Room with + Area. Screenshots go to the temp
//! folder as `gcstudio-areas-*.png`.

use std::collections::BTreeSet;
use std::path::Path;

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::areas;

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-areas-{name}.png")));
    }
}

/// Picture pixel x, y on the screen: the background's canvas, or the area's while one is drawn.
fn on(h: &Harness<App>, x: i64, y: i64) -> Pos2 {
    let st = h.state().background_ui().unwrap();
    let paint = if st.area.is_some() { &st.area_paint } else { &st.paint };
    let (r, z, (ax, ay)) = paint.canvas.expect("the canvas is showing");
    r.min + vec2(((x - ax) as f32 + 0.5) * z, ((y - ay) as f32 + 0.5) * z)
}

fn drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)) {
    let pa = on(h, a.0, a.1);
    h.event(Event::PointerMoved(pa));
    h.event(Event::PointerButton { pos: pa, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=4 {
        let p = on(h, a.0, a.1).lerp(on(h, b.0, b.1), k as f32 / 4.0);
        h.event(Event::PointerMoved(p));
        h.run();
    }
    let pb = on(h, b.0, b.1);
    h.event(Event::PointerButton { pos: pb, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn click(h: &mut Harness<App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

/// Select a 16x16 square of the background at x, y, animate it, and draw its two frames:
/// the first all `a`, the second all `b`.
fn torch(h: &mut Harness<App>, x: i64, y: i64, a: u8, b: u8) -> String {
    h.get_all_by_label("Select").next().unwrap().click(); // the background's (an area's may show too)
    h.run();
    drag(h, (x, y), (x + 15, y + 15));
    click(h, "Animate this area");
    let id = h.state().background_ui().unwrap().area.clone().expect("drawing the new area");
    click(h, "Rectangle");
    if !h.state().background_ui().unwrap().area_paint.filled {
        click(h, "Filled");
    }
    click(h, &format!("Shade {a}"));
    drag(h, (0, 0), (15, 15));
    click(h, "+ Frame");
    assert_eq!(h.state().background_ui().unwrap().frame, 1, "drawing the new frame");
    click(h, &format!("Shade {b}"));
    drag(h, (16, 0), (31, 15));
    id
}

/// The shades seen at x, y on the console's screen over a second of play.
fn seen(h: &mut Harness<App>, x: usize, y: usize) -> BTreeSet<u8> {
    let mut out = BTreeSet::new();
    for _ in 0..60 {
        h.step();
        let c = h.state().console().expect("playing");
        if !c.launched() {
            continue;
        }
        let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
        let px = c.sys.framebuffer()[y * 200 + x];
        if let Some(k) = pal.iter().position(|&v| v == px) {
            out.insert(k as u8);
        }
    }
    out
}

#[test]
fn a_torch_flickers_in_every_scene_using_its_background() {
    let mut h = harness();
    h.run();
    // The Garden uses the Room's background too.
    h.get_all_by_label("Garden").next().unwrap().click(); // the scene, listed before the background
    h.run();
    click(&mut h, "Background");
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    assert_eq!(gc_editor::model::scene_by_id(h.state().project(), "sc_garden").unwrap().scene["background"], "bg_room");

    // The Room's background: a torch at 16,120, for every scene.
    h.get_all_by_label("Room").last().unwrap().click(); // the background, listed after the scene
    h.run();
    assert_eq!(h.state().view(), "background:bg_room");
    let torch_id = torch(&mut h, 16, 120, 3, 1);
    shot(&mut h, "1-drawn");
    // Undo and redo the second frame's drawing.
    click(&mut h, "Undo");
    click(&mut h, "Redo");
    click(&mut h, "Back to the background");
    assert!(h.state().background_ui().unwrap().paint.marks.iter().any(|(r, n)| *r == (16, 120, 16, 16) && n == "Area 1"));

    // A second area, played in the Room only.
    let lamp_id = torch(&mut h, 160, 120, 2, 3);
    click(&mut h, "Plays in");
    h.get_by_label("Only Room").click();
    h.run();
    shot(&mut h, "2-second");
    let p = h.state().project();
    let all = areas::of_background(p, "bg_room");
    assert_eq!(all.len(), 2);
    assert_eq!(all.iter().find(|a| a.id == torch_id).unwrap().scene, None);
    assert_eq!(all.iter().find(|a| a.id == lamp_id).unwrap().scene.as_deref(), Some("sc_room"));
    click(&mut h, "Back to the background");
    shot(&mut h, "3-marked");

    // The Room's canvas plays both.
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    shot(&mut h, "4-scene");
    assert!(h.query_by_label_contains("Actor slots: 4 of 16").is_some(), "the player, the old man and both areas");

    // Play (the Room): the torch flickers between its shades, and so does the lamp.
    h.get_by_label("Play").click(); // the console repaints every frame: step, don't run
    h.step();
    let torch_room = seen(&mut h, 24, 128);
    let lamp_room = seen(&mut h, 168, 128);
    shot(&mut h, "5-playing");
    assert_eq!(torch_room, BTreeSet::from([1, 3]), "the torch flickers in the Room");
    assert_eq!(lamp_room, BTreeSet::from([2, 3]), "the Room's own area plays");

    // From the Garden: the torch flickers there too; the lamp isn't there.
    let bg = gc_editor::images::convert_pens(h.state().project(), &gc_editor::assets::find(h.state().project(), gc_editor::assets::Kind::Background, "bg_room").unwrap().v).unwrap();
    h.state_mut().play_from("sc_garden", 100, 60);
    let torch_garden = seen(&mut h, 24, 128);
    let lamp_garden = seen(&mut h, 168, 128);
    shot(&mut h, "6-garden");
    assert_eq!(torch_garden, BTreeSet::from([1, 3]), "the torch flickers in the Garden");
    assert_eq!(lamp_garden, BTreeSet::from([bg.at(168, 128)]), "the Garden shows the background there");
}

/// An area's frames reordered by dragging in its timeline: the second dragged before the
/// first, a line showing where it goes, and the move one undo step.
#[test]
fn an_areas_frames_are_reordered_by_dragging() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").last().unwrap().click(); // the background
    h.run();
    let area = torch(&mut h, 16, 120, 3, 1);
    let id = areas::of_background(h.state().project(), "bg_room").into_iter().find(|a| a.id == area).unwrap().sprite;
    let rects = |h: &Harness<App>| {
        let s = gc_editor::assets::find(h.state().project(), gc_editor::assets::Kind::Sprite, &id).unwrap().v;
        areas::frames(&s).iter().map(|f| f["rect"].clone()).collect::<Vec<_>>()
    };
    let before = rects(&h);
    let tiles = h.state().background_ui().unwrap().area_tiles.clone();
    assert_eq!(tiles.len(), 2);
    let (a, b) = (tiles[1].center(), tiles[0].left_center() + vec2(4.0, 0.0));
    h.event(Event::PointerMoved(a));
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=5 {
        h.event(Event::PointerMoved(a.lerp(b, k as f32 / 5.0)));
        h.run();
    }
    shot(&mut h, "5-dragging");
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(rects(&h), [before[1].clone(), before[0].clone()], "the second first");
    assert_eq!(h.state().background_ui().unwrap().frame, 0, "the moved frame picked");
    click(&mut h, "Undo");
    assert_eq!(rects(&h), before, "one undo step");
}

/// In the scene editor, + Area places another sprite's animation as one of the scene's own
/// animated areas: the sprite and animation picked in the inspector, dragged on the canvas,
/// counted in the actor slots, built, and deleted (undone).
#[test]
fn a_sprites_animation_is_placed_as_a_scenes_area() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click(); // the scene
    h.run();
    click(&mut h, "New area");
    let area = |h: &Harness<App>| {
        let sc = gc_editor::model::scene_by_id(h.state().project(), "sc_room").unwrap().scene;
        sc["animatedAreas"].as_object().and_then(|o| o.iter().next().map(|(k, v)| (k.clone(), v.clone())))
    };
    let (id, a) = area(&h).expect("an area in the scene");
    assert_eq!((a["name"].as_str(), a["sprite"].as_str()), (Some("Area 1"), Some("sp_old_man")), "the first sprite not the player's");
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Area(id.clone())));
    // The hero's walk.
    click(&mut h, "Sprite");
    h.get_all_by_label("Hero").last().unwrap().click();
    h.run();
    click(&mut h, "Animation");
    h.get_by_label("walk").click();
    h.run();
    let (_, a) = area(&h).unwrap();
    assert_eq!((a["sprite"].as_str(), a["animation"].as_str()), (Some("sp_hero"), Some("walk")));
    // Dragged 20 right and 10 down, from just above its origin.
    let (x, y) = (a["x"].as_i64().unwrap(), a["y"].as_i64().unwrap());
    let (r, z) = h.state().scene_ui().unwrap().canvas.unwrap();
    let at = |x: i64, y: i64| r.min + vec2(x as f32 + 0.5, y as f32 + 0.5) * z;
    let (p0, p1) = (at(x, y - 4), at(x + 20, y + 6));
    h.event(Event::PointerMoved(p0));
    h.event(Event::PointerButton { pos: p0, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=4 {
        h.event(Event::PointerMoved(p0.lerp(p1, k as f32 / 4.0)));
        h.run();
    }
    h.event(Event::PointerButton { pos: p1, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    let (_, a) = area(&h).unwrap();
    assert_eq!((a["x"].as_i64().unwrap(), a["y"].as_i64().unwrap()), (x + 20, y + 10), "dragged");
    shot(&mut h, "6-scene-area");
    // Nothing selected, the scene's inspector counts it.
    let empty = at(196, 4);
    h.event(Event::PointerMoved(empty));
    h.event(Event::PointerButton { pos: empty, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: empty, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, None);
    assert!(h.query_by_label_contains("Actor slots: 3 of 16").is_some(), "the player, the old man and the area");
    // Clicked, it's selected again.
    let on_it = at(x + 20, y + 6);
    h.event(Event::PointerMoved(on_it));
    h.event(Event::PointerButton { pos: on_it, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: on_it, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Area(id.clone())));
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    click(&mut h, "Delete area");
    assert!(area(&h).is_none(), "deleted");
    click(&mut h, "Undo");
    assert!(area(&h).is_some(), "and back");
}
