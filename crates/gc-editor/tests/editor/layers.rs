//! Background layers in the real editor window (egui_kittest): a layer added, drawn on,
//! hidden and deleted, each leaving the others as they were; a stamp layer's stamps placed,
//! dragged and deleted with the ground whole under them; and a flattened picture changed by
//! another program, kept as a layer. Screenshots go to the temp folder as
//! `gcstudio-layers-*.png`.

use std::path::{Path, PathBuf};

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::layers;
use gc_editor::paint::Tool;
use gc_studio::image::Pens;

fn harness(dir: PathBuf) -> Harness<'static, App> {
    Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(dir)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-layers-{name}.png")));
    }
}

fn id(h: &Harness<App>) -> String {
    h.state().view().strip_prefix("background:").expect("a background's view").to_owned()
}

fn bg(h: &Harness<App>) -> serde_json::Value {
    assets::find(h.state().project(), Kind::Background, &id(h)).unwrap().v
}

/// What the game gets: the flattened picture.
fn flat(h: &Harness<App>) -> Pens {
    gc_editor::images::convert_pens(h.state().project(), &bg(h)).unwrap()
}

/// Layer `k` (bottom first) as it is drawn.
fn layer(h: &Harness<App>, k: usize) -> Pens {
    let l = &layers::list(&bg(h))[k];
    layers::layer_pens(h.state().project(), l, 200, 160).unwrap()
}

fn chosen(h: &Harness<App>) -> Option<String> {
    h.state().background_ui().unwrap().paint.layer.clone()
}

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

fn click(h: &mut Harness<App>, x: i64, y: i64) {
    let p = on(h, x, y);
    h.event(Event::PointerMoved(p));
    button(h, p, true);
    h.run();
    button(h, p, false);
    h.run();
}

fn press(h: &mut Harness<App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

/// A copy of the demo in a temp folder of its own.
fn demo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gcstudio-layers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let p = gc_editor::project::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")).unwrap();
    gc_editor::project::save_to_folder(&dir, &p, None).unwrap();
    dir
}

#[test]
fn layers_are_added_drawn_on_hidden_and_deleted_each_alone() {
    let dir = demo("draw");
    let mut h = harness(dir.clone());
    h.run();
    press(&mut h, "New background");
    press(&mut h, "Create");
    assert!(h.query_by_label("Layer Picture").is_some(), "one layer, the picture");

    // A layer over it, chosen; a stroke on it.
    press(&mut h, "+ Layer");
    let list = layers::list(&bg(&h));
    assert_eq!(list.len(), 2);
    assert_eq!(chosen(&h).as_deref(), Some(list[1].id.as_str()), "the new layer is chosen");
    assert!(bg(&h)["source"].as_str().unwrap().ends_with(".flat.png"), "the game's picture is made from the layers");
    drag(&mut h, (10, 50), (60, 50));
    assert!((10..=60).all(|x| flat(&h).at(x, 50) == 3), "the game's picture has the stroke");
    assert!(layer(&h, 0).px.iter().all(|&v| v == 0), "the picture under it is as it was");
    assert_eq!(layer(&h, 1).at(30, 50), 3);
    assert_eq!(layer(&h, 1).at(30, 60), layers::CLEAR, "see-through off the stroke");
    shot(&mut h, "1-drawn");

    // The eraser makes the layer see-through again, not white.
    press(&mut h, "Eraser");
    click(&mut h, 30, 50);
    assert_eq!(layer(&h, 1).at(30, 50), layers::CLEAR);
    assert_eq!(flat(&h).at(30, 50), 0, "the picture under it shows");
    press(&mut h, "Undo");

    // Hidden, it's left out of the game's picture; shown, it's back.
    press(&mut h, "Hide Layer 2");
    assert_eq!(flat(&h).at(30, 50), 0);
    press(&mut h, "Show Layer 2");
    assert_eq!(flat(&h).at(30, 50), 3);

    // Drawing on the picture under it leaves the layer alone.
    press(&mut h, "Layer Picture");
    press(&mut h, "Pencil");
    drag(&mut h, (10, 80), (60, 80));
    assert_eq!(layer(&h, 0).at(30, 80), 3);
    assert_eq!(layer(&h, 1).at(30, 80), layers::CLEAR, "the layer above is as it was");

    // Locked, it can't be drawn on.
    press(&mut h, "Lock Picture");
    drag(&mut h, (10, 90), (60, 90));
    assert_eq!(layer(&h, 0).at(30, 90), 0, "locked");
    press(&mut h, "Unlock Picture");

    // The layer deleted: the picture is the bottom one's again.
    press(&mut h, "Layer Layer 2");
    press(&mut h, "Delete layer");
    assert_eq!(layers::list(&bg(&h)).len(), 1);
    assert_eq!(flat(&h).at(30, 50), 0);
    assert_eq!(flat(&h).at(30, 80), 3);
    shot(&mut h, "2-deleted");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stamp_layer_keeps_its_stamps_apart_from_the_ground() {
    let dir = demo("stamps");
    let mut h = harness(dir.clone());
    h.run();
    press(&mut h, "New background");
    press(&mut h, "Create");
    // A 2x2 stamp made from the picture; the ground keeps the pixels it came from.
    press(&mut h, "Shade 2");
    click(&mut h, 100, 100);
    click(&mut h, 101, 101);
    press(&mut h, "Select");
    drag(&mut h, (100, 100), (101, 101));
    press(&mut h, "Make a stamp");
    assert_eq!(h.state().background_ui().unwrap().paint.tool, Tool::Stamp);
    let ground = layer(&h, 0);

    press(&mut h, "+ Stamp layer");
    assert!(layers::list(&bg(&h))[1].is_stamps());
    assert_eq!(h.state().background_ui().unwrap().paint.tool, Tool::Stamp);
    // Placed centred on the pointer, as the Stamp tool draws.
    click(&mut h, 41, 41);
    let items = layers::list(&bg(&h))[1].items().to_vec();
    assert_eq!(items.len(), 1, "placed");
    assert_eq!((items[0].x, items[0].y), (40, 40));
    assert_eq!((flat(&h).at(40, 40), flat(&h).at(41, 41), flat(&h).at(41, 40)), (2, 2, 0));
    shot(&mut h, "3-placed");

    // Dragged with another tool: it moves, the ground under it whole.
    press(&mut h, "Select");
    drag(&mut h, (40, 40), (80, 60));
    let items = layers::list(&bg(&h))[1].items().to_vec();
    assert_eq!(items.len(), 1);
    assert_ne!((items[0].x, items[0].y), (40, 40), "moved");
    assert_eq!(flat(&h).at(40, 40), 0);
    assert_eq!(layer(&h, 0), ground, "the ground is as it was");

    // Chosen and deleted.
    press(&mut h, "Delete");
    assert!(layers::list(&bg(&h))[1].items().is_empty());
    assert_eq!(flat(&h), ground, "only the ground left");
    assert_eq!(layer(&h, 0), ground);
    // The stamp it placed can't be deleted while a layer places it.
    press(&mut h, "Undo");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stamp").click();
    h.run();
    assert!(h.query_by_label("Delete stamp").is_none(), "placed on a stamp layer");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_flattened_picture_changed_elsewhere_is_kept_as_a_layer() {
    let dir = demo("stale");
    // A layered background whose flattened picture another program then changed.
    let p = gc_editor::project::read_folder(&dir).unwrap();
    let (p, bg) = assets::new_background(&p, "Field", 200, 160, 1).unwrap();
    let (p, _) = layers::add(&p, &bg, None, false).unwrap();
    let p = layers::settle(&gc_editor::project::Project::default(), &p);
    gc_editor::project::save_to_folder(&dir, &p, None).unwrap();
    let src = assets::find(&p, Kind::Background, &bg).unwrap().v["source"].as_str().unwrap().to_owned();
    let mut other = Pens::new(200, 160);
    other.px.fill(2);
    std::fs::write(dir.join(&src), gc_studio::image::encode_png(&other, false)).unwrap();

    let mut h = harness(dir.clone());
    h.run();
    h.run();
    assert!(h.query_by_label("Changed in another program").is_some(), "asked about it");
    shot(&mut h, "4-stale");
    press(&mut h, "Keep it as a layer");
    let v = assets::find(h.state().project(), Kind::Background, &bg).unwrap().v;
    let list = layers::list(&v);
    assert_eq!(list.len(), 3);
    assert_eq!(list[2].name, "Changed elsewhere");
    assert!(layers::stale(h.state().project()).is_empty());
    assert_eq!(gc_editor::images::convert_pens(h.state().project(), &v).unwrap().at(5, 5), 2, "the change is kept");
    let _ = std::fs::remove_dir_all(dir);
}

/// A background drawn in layers plays on the console exactly as the canvas shows it, under
/// the open BIOS and, when they're found, the console's own dumps.
#[test]
fn a_background_in_layers_plays_as_the_canvas_shows_it() {
    use gc_editor::play::{BiosChoice, Console};
    let p = gc_editor::template::blank_project("Layers");
    let sc = gc_editor::model::scene_by_id(&p, "sc_start").unwrap().scene;
    let bg = sc["background"].as_str().unwrap().to_owned();
    let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
    let (w, hh) = layers::size(&p, &v).unwrap();
    // A line on a layer, a stamp on a stamp layer, a hidden layer of dark.
    let (p, line) = layers::add(&p, &bg, None, false).unwrap();
    let mut pens = Pens { w, h: hh, px: vec![layers::CLEAR; w * hh] };
    for x in 0..w {
        pens.px[120 * w + x] = 3;
    }
    let p = layers::save_pens(&p, &bg, &line, &pens).unwrap();
    let mut tree = Pens::new(8, 8);
    tree.px.fill(2);
    let p = p.with_file("stamps/tree.png", Some(gc_editor::stamps::encode_masked(&tree, &[true; 64])));
    let (p, st) = layers::add(&p, &bg, None, true).unwrap();
    let p = layers::set_items(&p, &bg, &st, vec![layers::Placed { stamp: "stamps/tree.png".into(), x: 40, y: 136, flip: false, variant: 0 }]).unwrap();
    let (p, dark) = layers::add(&p, &bg, None, false).unwrap();
    let p = layers::save_pens(&p, &bg, &dark, &Pens { w, h: hh, px: vec![2; w * hh] }).unwrap();
    let p = layers::set_hidden(&p, &bg, &dark, true).unwrap();
    let p = layers::settle(&gc_editor::project::Project::default(), &p);
    let v = assets::find(&p, Kind::Background, &bg).unwrap().v;
    let (below, above) = layers::stack(&p, &v, &line).unwrap();
    let shown = layers::compose(&below, &pens, &above);
    assert_eq!((shown.at(5, 120), shown.at(41, 137)), (3, 2));

    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut bioses = vec![BiosChoice::Open];
    if let Some(d) = gc_editor::play::default_bios_dir() {
        bioses.push(BiosChoice::Dumps(d));
    }
    for bios in bioses {
        let mut c = Console::new(&bios, &b.rom).unwrap();
        while !c.launched() {
            c.launch_step();
        }
        for _ in 0..10 {
            c.frame();
        }
        let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
        let fb = c.sys.framebuffer();
        // Away from the player and the actors.
        for y in 110..160 {
            for x in 0..w {
                assert_eq!(fb[y * w + x], pal[shown.at(x, y) as usize], "{bios:?}: pixel ({x},{y})");
            }
        }
    }
}

/// A background made before layers, opened and saved unchanged, keeps its files as they were.
#[test]
fn an_old_background_saved_unchanged_keeps_its_files() {
    let dir = demo("old");
    let before = gc_editor::project::read_folder(&dir).unwrap();
    let mut h = harness(dir.clone());
    h.run();
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    assert!(h.state().view().starts_with("background:"));
    assert!(h.query_by_label("Layer Picture").is_some(), "one layer");
    h.state_mut().save();
    h.run();
    let after = gc_editor::project::read_folder(&dir).unwrap();
    assert_eq!(gc_editor::project::changed_paths(&before, &after), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}
