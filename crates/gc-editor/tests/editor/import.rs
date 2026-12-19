//! The import window in the real editor window (egui_kittest): a photo cropped by dragging
//! the frame and its corner, the starting points, the shade marks, a JPEG, and opening the
//! window again from a background's view. Screenshots go to the temp folder as
//! `gcstudio-import-*.png`.

use std::path::Path;

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::import_ui::{Fit, Size, Target};
use serde_json::json;

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1200.0, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-import-{name}.png")));
    }
}

/// A 400x300 picture of many colours: gradients and a bright disc.
fn photo() -> Vec<u8> {
    let (w, h) = (400usize, 300usize);
    let px = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let d = ((x - 260.0).powi(2) + (y - 120.0).powi(2)).sqrt();
            let v = (x / 400.0 * 140.0 + y / 300.0 * 60.0 + if d < 60.0 { 50.0 } else { 0.0 }) as u8;
            [v, v / 2 + 40, 255 - v, 255]
        })
        .collect();
    gc_studio::image::encode_rgba(&gc_studio::image::Rgba { w, h, px })
}

/// A point on the picture in the window, in the picture's pixels.
fn on_picture(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().import_ui().and_then(|w| w.source_view).expect("the window is showing");
    r.min + vec2(x * z, y * z)
}

fn drag(h: &mut Harness<App>, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for i in 1..=8 {
        h.event(Event::PointerMoved(from + (to - from) * (i as f32 / 8.0)));
        h.run();
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn crop(h: &Harness<App>) -> serde_json::Value {
    h.state().import_ui().unwrap().settings["crop"].clone()
}

#[test]
fn a_photo_is_cropped_adjusted_and_imported() {
    let mut h = harness();
    h.run();
    h.state_mut().import(Kind::Background, "forest.png", photo());
    h.run();
    {
        let w = h.state().import_ui().expect("the import window opens");
        assert_eq!((w.size, w.fit, &w.target), (Size::Screen, Fit::Crop, &Target::New));
    }
    assert_eq!(crop(&h), json!({ "x": 12, "y": 0, "w": 375, "h": 300 }));
    shot(&mut h, "1-photo");

    // Drag the frame left: it stops at the picture's edge.
    let (a, b) = (on_picture(&h, 200.0, 150.0), on_picture(&h, 120.0, 150.0));
    drag(&mut h, a, b);
    assert_eq!(crop(&h), json!({ "x": 0, "y": 0, "w": 375, "h": 300 }));
    // Drag its corner in: it keeps the screen's shape.
    let (a, b) = (on_picture(&h, 375.0, 300.0), on_picture(&h, 200.0, 150.0));
    drag(&mut h, a, b);
    assert_eq!(crop(&h), json!({ "x": 0, "y": 0, "w": 200, "h": 160 }));

    // A starting point, then the shade marks: Even takes the levels away, Auto puts them back.
    h.get_by_label("Photo").click();
    h.run();
    assert_eq!(h.state().import_ui().unwrap().settings["dither"], "diffusion");
    let auto = h.state().import_ui().unwrap().settings["levels"].clone();
    assert!(auto.is_array());
    h.get_by_label("Even").click();
    h.run();
    assert!(h.state().import_ui().unwrap().settings.get("levels").is_none());
    h.get_by_label("Auto").click();
    h.run();
    assert_eq!(h.state().import_ui().unwrap().settings["levels"], auto);
    h.get_by_label("Compare").click();
    h.run();
    shot(&mut h, "2-adjusted");

    h.get_by_label("Import").click();
    h.run();
    assert!(h.state().import_ui().is_none());
    let view = h.state().view();
    let id = view.strip_prefix("background:").expect("the new background opens").to_owned();
    let a = assets::find(h.state().project(), Kind::Background, &id).unwrap();
    assert_eq!(a.source(), "backgrounds/forest.png");
    assert_eq!(a.v["import"]["crop"], json!({ "x": 0, "y": 0, "w": 200, "h": 160 }));
    assert_eq!(a.v["import"]["levels"], auto);
    assert_eq!(gc_editor::model::background_size(h.state().project(), &id), (200, 160));
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    // It lands on the shelf, its row (marked) chosen while its view is open.
    assert_eq!(gc_editor::shelf::list(h.state().project()), std::slice::from_ref(&id));
    let row = h.get_by_role_and_label(egui::accesskit::Role::Button, a.name());
    assert_eq!(egui_kittest::kittest::NodeT::accesskit_node(&row).toggled(), Some(egui::accesskit::Toggled::True), "its row is chosen");
    shot(&mut h, "3-imported");

    // Open it again from its view, and fit all of it with bars instead.
    h.get_by_label("Adjust the picture...").click();
    h.run();
    assert_eq!(h.state().import_ui().unwrap().target, Target::Adjust(id.clone()));
    assert_eq!(crop(&h), json!({ "x": 0, "y": 0, "w": 200, "h": 160 }), "it opens as it was");
    h.get_by_label("Fit with bars").click();
    h.run();
    // 400x300 in 200x160: scaled by 1/2, so 400x320 with 10 rows of bars above and below.
    assert_eq!(crop(&h), json!({ "x": 0, "y": -10, "w": 400, "h": 320 }));
    shot(&mut h, "4-bars");
    h.get_by_label("Done").click();
    h.run();
    let a = assets::find(h.state().project(), Kind::Background, &id).unwrap();
    assert_eq!(a.v["import"]["crop"], json!({ "x": 0, "y": -10, "w": 400, "h": 320 }));
    assert_eq!(h.state().view(), format!("background:{id}"));

    // Undo takes the adjustment back in one step.
    h.get_by_label("Undo").click();
    h.run();
    let a = assets::find(h.state().project(), Kind::Background, &id).unwrap();
    assert_eq!(a.v["import"]["crop"], json!({ "x": 0, "y": 0, "w": 200, "h": 160 }));
}

#[test]
fn a_jpeg_is_scaled_to_the_screen_and_cancel_adds_nothing() {
    let mut h = harness();
    h.run();
    let jpg = include_bytes!("../../../gc-studio/testdata/two-tone.jpg").to_vec();
    let before = h.state().project().files.len();
    h.state_mut().import(Kind::Background, "two-tone.jpg", jpg.clone());
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.state().import_ui().is_none());
    assert_eq!(h.state().project().files.len(), before, "nothing added");

    h.state_mut().import(Kind::Background, "two-tone.jpg", jpg);
    h.run();
    // 16x8 is too small to be a background as it is, so it's made the screen's size.
    assert_eq!(h.state().import_ui().unwrap().size, Size::Screen);
    h.get_by_label("Import").click();
    h.run();
    let id = h.state().view().strip_prefix("background:").unwrap().to_owned();
    let a = assets::find(h.state().project(), Kind::Background, &id).unwrap();
    assert_eq!(a.source(), "backgrounds/two_tone.jpg");
    let pens = gc_editor::images::convert_pens(h.state().project(), &a.v).unwrap();
    assert_eq!((pens.w, pens.h), (200, 160));
    assert_eq!((pens.at(10, 80), pens.at(190, 80)), (3, 0), "black on the left, white on the right");
}
