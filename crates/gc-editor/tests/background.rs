//! Drawing a background in the real editor window (egui_kittest): + Background makes a new
//! one that opens ready to draw; a stroke, a stamp made from a selection, drawn with and renamed,
//! a pattern fill, zooming about the pointer and panning; a scene's walls shown over it and
//! made from the picture; and the background in a scene, on the console's screen in Play.
//! Screenshots go to the temp folder as `gcstudio-background-*.png`.

use std::path::Path;

use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::paint::Tool;
use gc_studio::image::Pens;

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1280.0, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-background-{name}.png")));
    }
}

fn id(h: &Harness<App>) -> String {
    h.state().view().strip_prefix("background:").expect("a background's view").to_owned()
}

fn pens(h: &Harness<App>) -> Pens {
    let a = assets::find(h.state().project(), Kind::Background, &id(h)).unwrap();
    gc_editor::images::convert_pens(h.state().project(), &a.v).unwrap()
}

/// Picture pixel x, y on the screen.
fn on(h: &Harness<App>, x: i64, y: i64) -> Pos2 {
    let (r, z, (ax, ay)) = h.state().background_ui().unwrap().paint.canvas.expect("the canvas is showing");
    r.min + vec2(((x - ax) as f32 + 0.5) * z, ((y - ay) as f32 + 0.5) * z)
}

fn button(h: &mut Harness<App>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

fn drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)) {
    let pa = on(h, a.0, a.1);
    h.event(Event::PointerMoved(pa));
    button(h, pa, true);
    h.run();
    for k in 1..=4 {
        let p = on(h, a.0, a.1).lerp(on(h, b.0, b.1), k as f32 / 4.0);
        h.event(Event::PointerMoved(p));
        h.run();
    }
    let pb = on(h, b.0, b.1);
    button(h, pb, false);
    h.run();
}

/// A command in the Transform menu (opened if it isn't).
fn transform(h: &mut Harness<App>, name: &str) {
    if h.query_by_label(name).is_none() {
        h.get_by_label("Transform").click();
        h.run();
    }
    h.get_by_label(name).click();
    h.run();
    // The menu stays open for another; closed, so it covers nothing.
    if h.query_by_label(name).is_some() {
        h.get_by_label("Transform").click();
        h.run();
    }
}

fn click(h: &mut Harness<App>, x: i64, y: i64) {
    let p = on(h, x, y);
    h.event(Event::PointerMoved(p));
    button(h, p, true);
    h.run();
    button(h, p, false);
    h.run();
}

#[test]
fn a_new_background_is_drawn_and_shows_in_play() {
    let mut h = harness();
    h.run();
    h.get_by_label("New background").click();
    h.run();
    assert!(h.query_by_label("Screens across").is_some(), "the New background dialog");
    shot(&mut h, "1-new");
    h.get_by_label("Create").click();
    h.run();
    let bg = id(&h);
    {
        let st = h.state().background_ui().unwrap();
        assert_eq!((st.paint.tool, st.paint.pen), (Tool::Pencil, 3), "ready to draw");
    }
    let p = pens(&h);
    assert_eq!((p.w, p.h), (200, 160));
    assert!(p.px.iter().all(|&v| v == 0), "filled with the lightest shade");

    // A pencil stroke along row 120, saved once at the release.
    drag(&mut h, (10, 120), (60, 120));
    assert!((10..=60).all(|x| pens(&h).at(x, 120) == 3));

    // A 2x2 checker drawn with the pencil, selected, made a stamp.
    h.get_by_label("Shade 2").click();
    h.run();
    click(&mut h, 100, 100);
    click(&mut h, 101, 101);
    h.get_by_label("Select").click();
    h.run();
    drag(&mut h, (100, 100), (101, 101));
    assert_eq!(h.state().background_ui().unwrap().paint.sel, Some((100, 100, 2, 2)));
    h.get_by_label("Make a stamp").click();
    h.run();
    assert!(h.state().project().files.contains_key("stamps/stamp_1.png"));
    assert_eq!(h.state().background_ui().unwrap().paint.tool, Tool::Stamp);
    // Drawn centred on the pointer: its top-left at the pointer less half its size.
    click(&mut h, 151, 21);
    let p = pens(&h);
    assert_eq!((p.at(150, 20), p.at(151, 20), p.at(150, 21), p.at(151, 21)), (2, 0, 0, 2));

    // Pattern fill: the area below the stroke (rows 121 and on are one open area) fills with
    // the checker, lined up from the top-left.
    h.get_by_label("Pattern fill").click();
    h.run();
    click(&mut h, 30, 140);
    let p = pens(&h);
    assert_eq!((p.at(30, 140), p.at(31, 140), p.at(30, 141), p.at(31, 141)), (2, 0, 0, 2));
    assert_eq!(p.at(30, 120), 3, "the stroke stays");
    shot(&mut h, "2-drawn");

    // Undo takes the fill back in one step.
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(pens(&h).at(30, 140), 0);
    h.get_by_label("Redo").click();
    h.run();

    // The stamp renamed: its file follows, still chosen.
    h.get_by_label("Stamp name").focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.get_by_label("Stamp name").type_text("Brick wall");
    h.key_press(egui::Key::Enter);
    h.run();
    let files = &h.state().project().files;
    assert!(files.contains_key("stamps/Brick_wall.png") && !files.contains_key("stamps/stamp_1.png"), "renamed");
    assert_eq!(h.state().background_ui().unwrap().paint.stamp.as_deref(), Some("stamps/Brick_wall.png"));
    assert_eq!(assets::stamps(h.state().project())[0].name, "Brick wall");

    // Zoom in about the pointer: the pixel under it stays under it; the wheel then pans. (With
    // the Pencil: the stamp tools have their palette beside the picture, leaving it less room.)
    h.get_by_label("Pencil").click();
    h.run();
    let under = on(&h, 50, 50);
    h.event(Event::PointerMoved(under));
    // Far enough that the picture is taller than the view, so it pans both ways.
    h.event(Event::Zoom(3.0));
    h.run();
    let z = h.state().background_ui().unwrap().paint.canvas.unwrap().1;
    assert!(z > 3.0, "zoomed in: {z}");
    assert!((on(&h, 50, 50) - under).length() < z, "the pixel under the pointer stays");
    let before = on(&h, 50, 50);
    h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -120.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    for _ in 0..30 {
        h.step();
    }
    assert!(on(&h, 50, 50).y < before.y, "the wheel moved the picture up");
    h.get_by_label("Fit to the window (Ctrl+0)").click();
    h.run();

    // Use it in the Room (the start scene), then show the Room's walls over it.
    h.get_all_by_label("Room").next().unwrap().click(); // the scene, listed before the background
    h.run();
    h.get_by_label("Background").click();
    h.run();
    h.get_all_by_label("Background 3").last().unwrap().click();
    h.run();
    let room = gc_editor::model::scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    assert_eq!(room["background"], bg.as_str());

    h.get_all_by_label("Background 3").next().unwrap().click();
    h.run();
    assert_eq!(id(&h), bg);
    h.get_by_label("Show the walls of").click();
    h.run();
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    assert!(h.state().background_ui().unwrap().paint.walls.is_some(), "the Room's walls are drawn over it");
    shot(&mut h, "3-walls");
    // The bottom 4 rows of cells made all dark, then walls from the darkest shade (the
    // one-pixel stroke at row 120 is too little of its cells to make walls).
    h.get_by_label("Shade 3").click();
    h.run();
    h.get_by_label("Line").click();
    h.run();
    for y in 128..160 {
        drag(&mut h, (0, y), (199, y));
    }
    h.get_by_label("Walls from the picture").click();
    h.run();
    let room = gc_editor::model::scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let rows: Vec<&str> = room["collision"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    assert_eq!(rows.len(), 20);
    assert!(rows[16..].iter().all(|r| *r == "#".repeat(25)), "the dark rows are walls");
    assert!(rows[..15].iter().all(|r| !r.contains('#')), "the light ones are open: {rows:?}");
    shot(&mut h, "4-walls-made");

    // Play: the Room shows the new background (the bottom rows, away from the actors).
    let drawn = pens(&h);
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    let c = h.state().console().expect("playing");
    assert!(c.launched());
    let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
    let fb = c.sys.framebuffer();
    for y in 100..160 {
        for x in 0..200 {
            assert_eq!(fb[y * 200 + x], pal[drawn.at(x, y) as usize], "pixel ({x},{y})");
        }
    }
    shot(&mut h, "5-playing");
}

#[test]
fn a_photo_is_turned_into_shades_before_drawing() {
    let mut h = harness();
    h.run();
    // A gradient of many colours, imported as it is.
    let px = (0..200 * 160).map(|i| [(i % 200) as u8, 90, 40, 255]).collect();
    let png = gc_studio::image::encode_rgba(&gc_studio::image::Rgba { w: 200, h: 160, px });
    h.state_mut().import(Kind::Background, "sunset.png", png.clone());
    h.run();
    h.get_by_label("Import").click();
    h.run();
    let shown = pens(&h);
    // Drawing waits until it's turned into shades.
    drag(&mut h, (10, 10), (50, 10));
    assert_eq!(pens(&h), shown, "nothing drawn yet");
    shot(&mut h, "6-photo");
    h.get_by_label("Turn it into shades").click();
    h.run();
    let a = assets::find(h.state().project(), Kind::Background, &id(&h)).unwrap();
    assert_eq!(a.source(), "backgrounds/sunset.png");
    assert_eq!(h.state().project().files["backgrounds/sunset-original.png"].as_slice(), png.as_slice());
    assert_eq!(pens(&h), shown, "it looks the same");
    drag(&mut h, (10, 10), (50, 10));
    assert!((10..=50).all(|x| pens(&h).at(x, 10) == 3), "now it draws");
}

#[test]
fn a_scrolling_background_is_drawn_in_blocks() {
    let mut h = harness();
    h.run();
    h.get_by_label("New background").click();
    h.run();
    // Each value is typed, then kept by clicking the next field.
    for (label, n) in [("Screens across", "3"), ("down", "2")] {
        h.get_by_label(label).click();
        h.run();
        h.get_by_label(label).type_text(n);
        h.run();
    }
    h.get_by_label("Its name:").click();
    h.run();
    assert!(h.query_by_label_contains("600x320 pixels").is_some(), "the size is shown");
    h.get_by_label("Create").click();
    h.run();
    let p = pens(&h);
    assert_eq!((p.w, p.h), (600, 320));
    // Fitted, the whole picture is in view; a stroke across a screen's edge lands.
    drag(&mut h, (190, 150), (210, 170));
    let p = pens(&h);
    assert_eq!((p.at(190, 150), p.at(200, 160), p.at(210, 170)), (3, 3, 3));
    assert!(h.state().background_ui().unwrap().paint.screens, "the screens' edges are shown");
    shot(&mut h, "7-scrolling");
}

#[test]
fn the_new_tools_draw_in_the_window() {
    let mut h = harness();
    h.run();
    h.get_by_label("New background").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let paint = |h: &Harness<App>| h.state().background_ui().unwrap().paint.brush();

    // A filled ellipse, 8x5.
    h.get_by_label("Ellipse").click();
    h.run();
    h.get_by_label("Filled").click();
    h.run();
    drag(&mut h, (10, 10), (17, 14));
    let p = pens(&h);
    let want = gc_editor::paint::ellipse_points((10, 10), (17, 14), true);
    for y in 10..15 {
        for x in 10..18 {
            assert_eq!(p.at(x, y), if want.contains(&(x as i64, y as i64)) { 3 } else { 0 }, "ellipse ({x},{y})");
        }
    }

    // The eraser (key E) with a 2-pixel brush rubs out two rows.
    h.key_press(egui::Key::E);
    h.run();
    h.get_by_label("Brush size 2").click();
    h.run();
    drag(&mut h, (10, 12), (17, 12));
    let p = pens(&h);
    assert!((10..18).all(|x| p.at(x, 12) == 0 && p.at(x, 13) == 0));
    assert_eq!((p.at(12, 11), p.at(12, 14)), (3, 3));

    // The pencil (key B), 1 pixel, dithered (key D) and mirrored (Shift+M) about the middle.
    h.key_press(egui::Key::B);
    h.key_press(egui::Key::D);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::M);
    h.run();
    h.get_by_label("Brush size 1").click();
    h.run();
    assert_eq!((paint(&h).dither, paint(&h).mirror_x), (Some(0), true));
    drag(&mut h, (20, 40), (40, 40));
    let p = pens(&h);
    // The checker is the picture's, so the mirrored copy keeps to it too.
    let want = |x: usize| if (x + 40) % 2 == 1 { 0 } else { 3 };
    for x in 20..=40 {
        assert_eq!((p.at(x, 40), p.at(199 - x, 40)), (want(x), want(199 - x)), "x {x}");
    }
    assert_eq!((p.at(20, 40), p.at(179, 40), p.at(178, 40)), (3, 0, 3), "the mirror drew too");
    shot(&mut h, "8-tools");
    h.key_press(egui::Key::D);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::M);
    h.run();
    assert_eq!((paint(&h).dither, paint(&h).mirror_x), (None, false));

    // Three pixels in a row, selected and turned a quarter: they stand up about the middle one.
    for x in 60..63 {
        click(&mut h, x, 100);
    }
    h.get_by_label("Shade 1").click();
    h.run();
    click(&mut h, 60, 100);
    h.get_by_label("Select").click();
    h.run();
    drag(&mut h, (60, 100), (62, 100));
    transform(&mut h, "Rotate right");
    h.run();
    let p = pens(&h);
    assert_eq!((p.at(61, 99), p.at(61, 100), p.at(61, 101), p.at(60, 100), p.at(62, 100)), (1, 3, 3, 0, 0));
    assert_eq!(h.state().background_ui().unwrap().paint.sel, Some((61, 99, 1, 3)));

    // Outlined in shade 2 inside a larger selection, then its light pixels made shade 1.
    drag(&mut h, (58, 96), (64, 104));
    h.get_by_label("Shade 2").click();
    h.run();
    transform(&mut h, "Outline");
    h.run();
    let p = pens(&h);
    assert_eq!((p.at(61, 98), p.at(60, 99), p.at(62, 101), p.at(61, 102), p.at(60, 98)), (2, 2, 2, 2, 0));
    h.get_by_label("Shade 1").click();
    h.run();
    transform(&mut h, "with the chosen one");
    h.run();
    let p = pens(&h);
    assert_eq!((p.at(58, 96), p.at(64, 104), p.at(61, 98), p.at(61, 100)), (1, 1, 2, 3));
    assert_eq!((p.at(57, 96), p.at(65, 104)), (0, 0), "only in the selection");
    shot(&mut h, "9-turned");
}
