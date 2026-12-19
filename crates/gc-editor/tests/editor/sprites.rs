//! Making a sprite in the real editor window (egui_kittest): + Sprite's New sprite dialog
//! makes a 16x24 Character from the mannequin, which opens ready to draw; a stroke, the hitbox
//! resized and the origin moved on the canvas (each one undo step), a frame added and
//! deleted in a walk facing; then it's made the player's sprite and walks in Play, its walk
//! frames changing. Another makes a four-frame walk by dragging in the timeline, and another
//! walks a new character in the preview with the arrow keys and then on the console. One
//! copies pixels from one frame and pastes them into another frame and another sprite; one
//! shows the canvas in greys; one drags the hitbox in Animate; one jumps the platformer
//! example's hero in the preview.
//! Screenshots go to the temp folder as `gcstudio-sprites-*.png`.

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
    Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)))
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
    click(&mut h, "New sprite");
    assert!(h.query_by_label("16x24").is_some(), "the New sprite dialog");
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
    // A left facing of its own, the right frames flipped.
    click(&mut h, "Make left from right");
    assert_eq!(assets::sets_of(&sprite(&h)["animations"]["walk"]), ["down", "up", "side", "left"]);
    assert_eq!(h.state().sprite_ui().unwrap().set, "left");
    let mut flipped = frame_pens(&h, "walk", "side", 0);
    gc_editor::paint::mirror(&mut flipped, (0, 0, 16, 24), true);
    assert_eq!(frame_pens(&h, "walk", "left", 0), flipped);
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
        frames.insert(u16::from_be_bytes([peek(&h, 0xE100 + 18), peek(&h, 0xE100 + 19)]));
    }
    shot(&mut h, "4-walking");
    key(&mut h, Key::ArrowRight, false);
    h.step();
    assert!(peek(&h, 0xE102) > x0 + 10, "it moved right: {x0} to {}", peek(&h, 0xE102));
    assert!(frames.len() >= 2, "its walk frames play: {frames:?}");
}

fn retype(h: &mut Harness<App>, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label(label).type_text(text);
    h.run();
}

/// Where frame `i` of the timeline is.
fn tile(h: &Harness<App>, i: usize) -> egui::Rect {
    h.state().sprite_ui().unwrap().tiles[i]
}

/// Drag on the screen from `a` to `b` holding `mods`.
fn drag_screen(h: &mut Harness<App>, a: Pos2, b: Pos2, mods: Modifiers) {
    h.event(Event::ModifiersChanged(mods));
    h.event(Event::PointerMoved(a));
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: mods });
    h.run();
    for k in 1..=5 {
        h.event(Event::PointerMoved(a.lerp(b, k as f32 / 5.0)));
        h.run();
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: mods });
    h.run();
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

/// Past the timeline's last frame.
fn after_last(h: &Harness<App>) -> Pos2 {
    let t = h.state().sprite_ui().unwrap().tiles.last().copied().unwrap();
    t.right_center() + vec2(20.0, 0.0)
}

#[test]
fn a_four_frame_walk_is_made_by_dragging() {
    let mut h = harness();
    h.run();
    // A Projectile: two 8x8 frames of 6 ticks, made the walk.
    click(&mut h, "New sprite");
    click(&mut h, "Projectile");
    click(&mut h, "8x8");
    click(&mut h, "Create");
    retype(&mut h, "Animation name", "walk");
    assert_eq!(assets::anim_names(&sprite(&h)), ["walk"]);
    let count = |h: &Harness<App>| assets::frames(&sprite(h), "walk", "all").len();
    let links = |h: &Harness<App>| gc_editor::sprites::links(&sprite(h), "walk", "all");
    // A step (a foot forward), then standing.
    drag(&mut h, (0, 7), (3, 7));
    click(&mut h, "Frame 2");
    drag(&mut h, (2, 7), (5, 7));
    let step = frame_pens(&h, "walk", "all", 0);
    let stand = frame_pens(&h, "walk", "all", 1);

    // Alt-drag the step to the end: a copy of its own, drawn on as the other step.
    let (a, b) = (tile(&h, 0).center(), after_last(&h));
    drag_screen(&mut h, a, b, Modifiers::ALT);
    assert_eq!((count(&h), links(&h)), (3, vec![None, None, None]));
    assert_eq!(h.state().sprite_ui().unwrap().frame, 2, "the copy is picked");
    assert_eq!(frame_pens(&h, "walk", "all", 2), step);
    drag(&mut h, (4, 6), (7, 6));
    assert_eq!(frame_pens(&h, "walk", "all", 0), step, "the copy is its own");
    let other = frame_pens(&h, "walk", "all", 2);

    // Alt-Shift-drag the standing frame to the end: linked, shown as one.
    let (a, b) = (tile(&h, 1).center(), after_last(&h));
    drag_screen(&mut h, a, b, Modifiers::ALT | Modifiers::SHIFT);
    assert_eq!((count(&h), links(&h)), (4, vec![None, None, None, Some(1)]));
    shot(&mut h, "5-linked");
    // Drawing on the linked frame draws on both.
    drag(&mut h, (0, 0), (1, 0));
    assert_eq!(frame_pens(&h, "walk", "all", 1), frame_pens(&h, "walk", "all", 3));
    assert_ne!(frame_pens(&h, "walk", "all", 1), stand);

    // A plain drag: the other step to the front, then back between the standing frames.
    let (a, b) = (tile(&h, 2).center(), tile(&h, 0).left_center() + vec2(4.0, 0.0));
    drag_screen(&mut h, a, b, Modifiers::NONE);
    assert_eq!(frame_pens(&h, "walk", "all", 0), other);
    // [other, step, stand, stand]: the other step dropped before the last frame.
    let (a, b) = (tile(&h, 0).center(), tile(&h, 3).left_center() + vec2(4.0, 0.0));
    drag_screen(&mut h, a, b, Modifiers::NONE);
    let order: Vec<_> = (0..4).map(|i| frame_pens(&h, "walk", "all", i)).collect();
    assert_eq!((&order[0], &order[2]), (&step, &other));
    assert_eq!(order[1], order[3]);
    assert_eq!(links(&h), [None, None, None, Some(1)], "still linked");

    // All four picked (Shift-click), then the first's right edge dragged 8 pixels: 2 ticks
    // longer each.
    click(&mut h, "Frame 1");
    for i in 2..=4 {
        h.event(Event::ModifiersChanged(Modifiers::SHIFT));
        h.get_by_label(&format!("Frame {i}")).click();
        h.run();
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run();
    }
    assert_eq!(h.state().sprite_ui().unwrap().selected.len(), 3);
    let e = tile(&h, 0).right_center() - vec2(3.0, 0.0);
    drag_screen(&mut h, e, e + vec2(8.0, 0.0), Modifiers::NONE);
    let d: Vec<_> = assets::frames(&sprite(&h), "walk", "all").iter().map(|f| f["duration"].as_i64().unwrap()).collect();
    assert_eq!(d, [8, 8, 8, 8]);
    shot(&mut h, "6-walk");
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
}

/// A new character walks in the preview with the arrow keys once it's clicked: walking
/// right, then right and up held (right wins, as on the console), then up alone, then
/// standing facing up; plain or over a background; then on the console, where the engine
/// walks it right with the walk animation.
#[test]
fn a_sprite_walks_in_the_preview_and_on_the_console() {
    use gc_editor::walk;
    let mut h = harness();
    h.run();
    click(&mut h, "New sprite");
    click(&mut h, "Create");
    let walker = |h: &Harness<App>| h.state().sprite_ui().unwrap().walk.expect("the walking preview");
    let w0 = walker(&h);
    assert_eq!((w0.anim, w0.dir), (walk::IDLE, walk::DIR_DOWN));
    assert_eq!(h.state().sprite_ui().unwrap().walk_over, Some(walk::Over::Scene("sc_room".into())), "over the start scene");
    assert!(h.query_by_label_contains("Standing, facing down").is_some());

    // The arrows do nothing until it's clicked.
    key(&mut h, Key::ArrowRight, true);
    h.run();
    h.step();
    assert_eq!(walker(&h).anim, walk::IDLE);
    key(&mut h, Key::ArrowRight, false);
    click(&mut h, "Walking preview (click it, then use the arrow keys)");

    key(&mut h, Key::ArrowRight, true);
    for _ in 0..3 {
        h.step();
    }
    let w = walker(&h);
    assert_eq!((w.anim, w.dir), (walk::WALK, walk::DIR_RIGHT));
    assert!(w.x > w0.x && w.y == w0.y, "it walked right: {} to {}", w0.x, w.x);
    h.step();
    assert!(h.query_by_label_contains("Walking right: walk").is_some());
    shot(&mut h, "7-walking");
    key(&mut h, Key::ArrowUp, true);
    h.step();
    assert_eq!(walker(&h).dir, walk::DIR_RIGHT, "right wins over up");
    key(&mut h, Key::ArrowRight, false);
    h.step();
    let w = walker(&h);
    assert_eq!((w.anim, w.dir), (walk::WALK, walk::DIR_UP));
    key(&mut h, Key::ArrowUp, false);
    h.step();
    h.step();
    let w = walker(&h);
    assert_eq!((w.anim, w.dir), (walk::IDLE, walk::DIR_UP));
    assert!(h.query_by_label_contains("Standing, facing up: idle").is_some());

    // Plain, from the middle again.
    click(&mut h, "Over");
    click(&mut h, "Nothing (plain)");
    assert_eq!(h.state().sprite_ui().unwrap().walk_over, Some(walk::Over::Plain));
    let w = walker(&h);
    assert_eq!((w.x, w.y, w.anim, w.dir), (w0.x, w0.y, walk::IDLE, walk::DIR_DOWN));

    // On the console: right walks it right, with the walk animation.
    click(&mut h, "Over");
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    h.get_by_label("Walk it on the console").click(); // the console repaints every frame: step, don't run
    h.step();
    assert!(h.state().console().is_some(), "the console runs the sprite's cart: {}", h.state().note());
    while !h.state().console().unwrap().launched() {
        h.step();
    }
    let x0 = h.state().console().unwrap().sys.peek(0xE102);
    key(&mut h, Key::ArrowRight, true);
    for _ in 0..8 {
        h.step();
    }
    let c = h.state().console().unwrap();
    let (x, anim, dir) = (c.sys.peek(0xE102), c.sys.peek(0xE100 + 14), c.sys.peek(0xE100 + 15));
    shot(&mut h, "8-console");
    assert_eq!((anim, dir), (walk::WALK, walk::DIR_RIGHT));
    assert!(x > x0, "the engine walked it right: {x0} to {x}");
    key(&mut h, Key::ArrowRight, false);
}

/// Copy and paste between frames and sprites: a selection copied (Ctrl+C) in one frame is
/// pasted (Ctrl+V) into another frame at its top-left, selected; pasted into another sprite;
/// a cut leaves shade 0. Each paste is one undo step. Text pasted from elsewhere pastes nothing.
#[test]
fn pixels_are_copied_and_pasted_between_frames_and_sprites() {
    let mut h = harness();
    h.run();
    let new_projectile = |h: &mut Harness<App>| {
        click(h, "New sprite");
        click(h, "Projectile");
        click(h, "8x8");
        click(h, "Create");
    };
    new_projectile(&mut h);
    let first = h.state().view().to_owned();
    drag(&mut h, (1, 1), (3, 1));
    // Select the stroke (S), copy it.
    click(&mut h, "Select");
    drag(&mut h, (1, 1), (3, 2));
    assert_eq!(h.state().sprite_ui().unwrap().paint.sel, Some((1, 1, 3, 2)));
    h.event(Event::Copy);
    h.run();
    let copied = frame_pens(&h, "idle", "all", 0).crop(1, 1, 3, 2);
    let paste = |h: &mut Harness<App>| {
        h.event(Event::Paste(format!("{} 3x2", gc_editor::paint_ui::CLIP_TEXT)));
        h.run();
    };
    // Into frame 2: at its top-left, selected (and so can be dragged into place).
    click(&mut h, "Frame 2");
    let before = frame_pens(&h, "idle", "all", 1);
    paste(&mut h);
    assert_eq!(frame_pens(&h, "idle", "all", 1).crop(0, 0, 3, 2), copied);
    let s = h.state().sprite_ui().unwrap();
    assert_eq!((s.paint.sel.map(|a| (a.2, a.3)), s.paint.tool), (Some((3, 2)), Tool::Select));
    click(&mut h, "Undo");
    assert_eq!(frame_pens(&h, "idle", "all", 1), before, "one undo step");
    // Text from another program pastes nothing.
    h.event(Event::Paste("hello".into()));
    h.run();
    assert_eq!(frame_pens(&h, "idle", "all", 1), before);
    // Into another sprite.
    new_projectile(&mut h);
    assert_ne!(h.state().view(), first);
    click(&mut h, "Paste"); // the button does as Ctrl+V
    assert_eq!(frame_pens(&h, "idle", "all", 0).crop(0, 0, 3, 2), copied);
    shot(&mut h, "7-pasted");
    // A cut leaves shade 0.
    h.event(Event::Cut);
    h.run();
    assert!(frame_pens(&h, "idle", "all", 0).px.iter().all(|&p| p == 0), "cut");
}

/// LCD colours, unticked, shows the pictures in greys: the canvas's see-through shade turns
/// from the LCD's light green to white, and back when ticked again.
#[test]
fn the_canvas_shows_greys_or_the_lcds_colours() {
    let mut h = harness();
    h.run();
    click(&mut h, "New sprite");
    click(&mut h, "Projectile");
    click(&mut h, "8x8");
    click(&mut h, "Create");
    let colour = |h: &mut Harness<App>| {
        let p = on(h, 0, 0);
        let img = h.render().expect("a render");
        let ppp = img.width() as f32 / 1280.0;
        let c = img.get_pixel((p.x * ppp) as u32, (p.y * ppp) as u32).0;
        [c[0], c[1], c[2]]
    };
    let lcd = gc_editor::images::LCD[0].to_array();
    assert_eq!(colour(&mut h), [lcd[0], lcd[1], lcd[2]], "the LCD's colours at first");
    click(&mut h, "View options");
    click(&mut h, "LCD colours");
    assert!(gc_editor::images::greys());
    let grey = colour(&mut h);
    shot(&mut h, "8-greys");
    if h.query_by_label("LCD colours").is_none() {
        click(&mut h, "View options");
    }
    click(&mut h, "LCD colours");
    assert!(!gc_editor::images::greys());
    assert_eq!(grey, [255, 255, 255], "shade 0 in greys");
    assert_eq!(colour(&mut h), [lcd[0], lcd[1], lcd[2]], "and back");
}

/// In Animate, the hitbox is dragged on the frame: from inside it moves, from its corner it
/// resizes (each drag one undo step), and a click away from it still moves the origin.
#[test]
fn the_hitbox_is_dragged_in_animate() {
    let mut h = harness();
    h.run();
    click(&mut h, "New sprite");
    click(&mut h, "16x24");
    click(&mut h, "Create");
    click(&mut h, "Animate");
    let hitbox = |h: &Harness<App>| {
        let b = &sprite(h)["hitbox"];
        (b["x"].as_i64().unwrap(), b["y"].as_i64().unwrap(), b["w"].as_i64().unwrap(), b["h"].as_i64().unwrap())
    };
    let origin = |h: &Harness<App>| {
        let o = &assets::frames(&sprite(h), "idle", "down")[0]["origin"];
        (o["x"].as_i64().unwrap(), o["y"].as_i64().unwrap())
    };
    // A pixel, counted from the origin, on the screen.
    let at = |h: &Harness<App>, cx: i64, cy: i64| {
        let (r, z) = h.state().sprite_ui().unwrap().frame_view.expect("the frame view");
        let (ox, oy) = origin(h);
        r.min + vec2((ox + cx) as f32 + 0.5, (oy + cy) as f32 + 0.5) * z
    };
    let (x, y, w, hh) = hitbox(&h);
    let o = origin(&h);
    // Moved: from a pixel inside it (not the origin's), 2 right and 1 up.
    let (a, b) = (at(&h, x + 1, y + 1), at(&h, x + 3, y));
    drag_screen(&mut h, a, b, Modifiers::NONE);
    assert_eq!(hitbox(&h), (x + 2, y - 1, w, hh), "moved");
    assert_eq!(origin(&h), o, "the origin stays");
    // Resized by its corner: 1 wider and 2 taller.
    let (a, b) = (at(&h, x + 2 + w - 1, y - 1 + hh - 1), at(&h, x + 2 + w, y - 1 + hh + 1));
    drag_screen(&mut h, a, b, Modifiers::NONE);
    assert_eq!(hitbox(&h), (x + 2, y - 1, w + 1, hh + 2), "resized");
    shot(&mut h, "9-hitbox");
    click(&mut h, "Undo");
    assert_eq!(hitbox(&h), (x + 2, y - 1, w, hh), "one undo step a drag");
    // A click away from it moves the origin.
    let p = at(&h, x - 3, y - 3);
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(origin(&h), (o.0 + x - 3, o.1 + y - 3), "the origin moved");
}

/// In a platformer scene (the platformer example's start), the preview walks the player as
/// the engine does: it falls to the ground, walks right, and jumps with Space, then lands.
#[test]
fn the_preview_jumps_in_a_platformer_scene() {
    use gc_editor::walk;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platformer");
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)));
    h.run();
    click(&mut h, "Hero");
    let walker = |h: &Harness<App>| h.state().sprite_ui().unwrap().walk.expect("the walking preview");
    assert_eq!(h.state().sprite_ui().unwrap().walk_over, Some(walk::Over::Scene("sc_hills".into())), "over the start scene");
    assert!(h.query_by_label_contains("jump with Space").is_some());
    click(&mut h, "Walking preview (click it, then use the arrow keys)");
    for _ in 0..200 {
        if walker(&h).ground {
            break;
        }
        h.step();
    }
    let w0 = walker(&h);
    assert!(w0.ground, "it fell onto the ground");
    key(&mut h, Key::ArrowRight, true);
    for _ in 0..3 {
        h.step();
    }
    key(&mut h, Key::ArrowRight, false);
    let w = walker(&h);
    assert!(w.x > w0.x, "walked right: {:?}", (w0.x, w.x));
    let ground_y = w.y;
    key(&mut h, Key::Space, true);
    h.step();
    let w = walker(&h);
    assert!(!w.ground && w.y < ground_y && w.anim == walk::JUMP, "jumping: {w:?}");
    assert!(h.query_by_label_contains("Jumping, facing right").is_some(), "said under it");
    shot(&mut h, "10-jumping");
    key(&mut h, Key::Space, false);
    for _ in 0..200 {
        if walker(&h).ground {
            break;
        }
        h.step();
    }
    assert!(walker(&h).ground, "landed");
}
