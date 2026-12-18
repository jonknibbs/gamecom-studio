//! Stamps from the library in the real window (phase 23, milestone 5a): with the Stamp tool
//! on, a palette beside the picture holds the library's stamps by set; one picked paints at
//! once, and the first stroke copies it into the game's stamps in the same undo step. A
//! library object (the Tree) paints only its own pixels, on the 8-pixel grid, flipped.
//! Screenshots go to the temp folder as `gcstudio-stamps-*.png`.

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::stamps;
use gc_studio::image::Pens;

fn harness() -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)));
    h.run();
    // The Garden background (the scene of that name comes first in the sidebar).
    h.get_all_by_label("Garden").last().unwrap().click();
    h.run();
    assert!(h.state().view().starts_with("background:"), "{}", h.state().view());
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stamp").click();
    h.run();
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-stamps-{name}.png")));
    }
}

fn pens(h: &Harness<App>) -> Pens {
    let id = h.state().view().strip_prefix("background:").unwrap().to_owned();
    let a = assets::find(h.state().project(), Kind::Background, &id).unwrap();
    gc_editor::images::convert_pens(h.state().project(), &a.v).unwrap()
}

/// Picture pixel x, y on the screen.
fn on(h: &Harness<App>, x: i64, y: i64) -> Pos2 {
    let (r, z, (ax, ay)) = h.state().background_ui().unwrap().paint.canvas.expect("the canvas is showing");
    r.min + vec2(((x - ax) as f32 + 0.5) * z, ((y - ay) as f32 + 0.5) * z)
}

fn click(h: &mut Harness<App>, x: i64, y: i64) {
    let p = on(h, x, y);
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

#[test]
fn a_library_stamp_paints_at_once_and_comes_into_the_game() {
    let mut h = harness();
    assert!(h.query_by_label("Search the stamps").is_some(), "the palette is beside the picture");
    shot(&mut h, "palette");
    h.get_by_label("Ladder, in the library").click();
    h.run();
    assert_eq!(h.state().background_ui().unwrap().paint.stamp.as_deref(), Some("stamps/ladder.png"));
    assert!(!h.state().project().files.contains_key("stamps/ladder.png"), "nothing added by picking it");
    let before = pens(&h);
    click(&mut h, 60, 60);
    assert!(h.state().project().files.contains_key("stamps/ladder.png"), "the stroke brought it in");
    assert_ne!(pens(&h), before, "and painted it");
    assert!(h.query_by_label("Ladder, in the library").is_none(), "it's the game's now");
    assert!(h.query_by_label("ladder").is_some());
    shot(&mut h, "painted");
    // One undo step takes back both.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert!(!h.state().project().files.contains_key("stamps/ladder.png"));
    assert_eq!(pens(&h), before);
}

#[test]
fn an_object_stamp_paints_its_own_pixels_on_the_grid_flipped() {
    let mut h = harness();
    // Found by searching.
    h.get_by_label("Search the stamps").click();
    h.run();
    h.get_by_label("Search the stamps").type_text("tree");
    h.run();
    assert!(h.query_by_label("Ladder, in the library").is_none(), "only trees");
    h.get_by_label("Tree, in the library").click();
    h.run();
    let tree = stamps::find(h.state().project(), "stamps/tree.png").unwrap();
    // On the 8-pixel grid, mirrored.
    h.get_by_label("Snap").click();
    h.run();
    h.get_by_label("8 pixels").click();
    h.run();
    h.get_by_label("Flip the stamp").click();
    h.run();
    let before = pens(&h);
    let px = (61, 43);
    click(&mut h, px.0, px.1);
    shot(&mut h, "tree");
    let at = stamps::place(px, (tree.pens.w, tree.pens.h), 8);
    assert_eq!((at.0 % 8, at.1 % 8), (0, 0));
    let flipped = tree.flipped();
    let after = pens(&h);
    for y in 0..tree.pens.h {
        for x in 0..tree.pens.w {
            let (dx, dy) = ((at.0 + x as i64) as usize, (at.1 + y as i64) as usize);
            let want = if flipped.mask[y * tree.pens.w + x] { flipped.pens.at(x, y) } else { before.at(dx, dy) };
            assert_eq!(after.at(dx, dy), want, "pixel {x}, {y}");
        }
    }
    let saved = stamps::find(h.state().project(), "stamps/tree.png").unwrap();
    assert!(saved.add.is_none() && saved.mask == tree.mask, "in the game, see-through and all");
}
