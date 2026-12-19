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
    assert!(h.query_by_label("Ladder").is_some(), "named as the library named it");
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

fn garden_walls(h: &Harness<App>) -> Vec<String> {
    let s = gc_editor::model::scene_by_id(h.state().project(), "sc_garden").expect("the Garden scene").scene;
    s["collision"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_stamp_paints_its_walls_into_the_scene_shown() {
    let mut h = harness();
    // The Garden's walls over its picture.
    h.get_by_label("Show the walls of").click();
    h.run();
    h.get_all_by_label("Garden").last().unwrap().click();
    h.run();
    // The Cave's (the Objects' Rock comes after).
    h.get_all_by_label("Rock, in the library").next().unwrap().click();
    h.run();
    assert_eq!(h.state().background_ui().unwrap().paint.stamp.as_deref(), Some("stamps/rock.png"));
    assert!(h.query_by_label("Paint its walls into Garden").is_some(), "offered: the rock is solid");
    let before = garden_walls(&h);
    assert_eq!(before[8].as_bytes()[8], b'.');
    // Drawn at 64, 64 (centred on 68, 68): its cell is solid now, in one step with the picture.
    click(&mut h, 68, 68);
    shot(&mut h, "walls");
    assert_eq!(garden_walls(&h)[8].as_bytes()[8], b'#');
    assert_eq!(stamps::walls_of(h.state().project(), "stamps/rock.png"), ["#"], "its walls came with it");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(garden_walls(&h), before);
    assert!(!h.state().project().files.contains_key("stamps/rock.png") && !h.state().project().files.contains_key("stamps/rock.json"));

    // Unticked: the picture only.
    h.get_by_label("Paint its walls into Garden").click();
    h.run();
    click(&mut h, 68, 68);
    assert!(h.state().project().files.contains_key("stamps/rock.png"));
    assert_eq!(garden_walls(&h), before);

    // The game's rock now: the Stamp walls menu changes them (a click on its one cell: open).
    h.get_by_label("Stamp walls").click();
    h.run();
    h.run(); // the menu in its place
    let cell = h.get_by_label("The stamp's walls").rect().center();
    h.event(Event::PointerMoved(cell));
    h.event(Event::PointerButton { pos: cell, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    h.event(Event::PointerButton { pos: cell, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    shot(&mut h, "walls-menu");
    assert!(stamps::walls_of(h.state().project(), "stamps/rock.png").is_empty(), "open: no walls");
    assert!(!h.state().project().files.contains_key("stamps/rock.json"));
}

fn drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64)) {
    let pa = on(h, a.0, a.1);
    h.event(Event::PointerMoved(pa));
    h.event(Event::PointerButton { pos: pa, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=4 {
        h.event(Event::PointerMoved(pa.lerp(on(h, b.0, b.1), k as f32 / 4.0)));
        h.run();
    }
    let pb = on(h, b.0, b.1);
    h.event(Event::PointerButton { pos: pb, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

/// The 8x8 pixels of `p` with their top-left at `at`.
fn block(p: &Pens, at: (i64, i64)) -> Pens {
    p.crop(at.0 as usize, at.1 as usize, 8, 8)
}

#[test]
fn a_stamp_with_variants_paints_one_or_the_other() {
    let mut h = harness();
    // A stamp of the garden's wall corner, and the grass beside it as its variant.
    h.get_by_label("Select").click();
    h.run();
    drag(&mut h, (0, 0), (7, 7));
    h.get_by_label("Make a stamp").click();
    h.run();
    let path = h.state().background_ui().unwrap().paint.stamp.clone().unwrap();
    let corner = block(&pens(&h), (0, 0));
    let grass = block(&pens(&h), (40, 40));
    assert_ne!(corner, grass);
    h.get_by_label("Select").click();
    h.run();
    drag(&mut h, (40, 40), (47, 47));
    h.get_by_label("Add as a variant").click();
    h.run();
    assert_eq!(stamps::variants_of(h.state().project(), &path), 2);
    assert!(h.query_by_label("Variant").is_some());

    // Stamped on the grid across the middle: each is one of the two, and both turn up.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stamp").click();
    h.run();
    h.get_by_label("Snap").click();
    h.run();
    h.get_by_label("8 pixels").click();
    h.run();
    let mut seen = std::collections::HashSet::new();
    for k in 0..8 {
        let at = (48 + k * 8, 64);
        click(&mut h, at.0 + 4, at.1 + 4);
        let b = block(&pens(&h), at);
        assert!(b == corner || b == grass, "stamp {k} is a variant");
        assert_eq!(b == corner, stamps::variant_at(at, 2) == 0, "chosen by its place");
        seen.insert(b == corner);
    }
    assert_eq!(seen.len(), 2, "both variants painted");
    shot(&mut h, "variants");

    // One chosen: only it.
    h.get_by_label("Variant").click();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "2").click();
    h.run();
    for k in 0..4 {
        let at = (48 + k * 8, 96);
        click(&mut h, at.0 + 4, at.1 + 4);
        assert_eq!(block(&pens(&h), at), grass);
    }
    // And taken away.
    h.get_by_label("Remove this variant").click();
    h.run();
    assert_eq!(stamps::variants_of(h.state().project(), &path), 1);
    assert_eq!(stamps::find(h.state().project(), &path).unwrap().pens, corner);
}

#[test]
fn the_pattern_brush_paints_the_pattern_lined_up() {
    let mut h = harness();
    // P is the pattern fill, and again the pattern brush.
    let canvas = on(&h, 100, 100);
    h.event(Event::PointerMoved(canvas));
    h.key_press(Key::P);
    h.run();
    assert_eq!(h.state().background_ui().unwrap().paint.tool, gc_editor::paint::Tool::Pattern);
    h.key_press(Key::P);
    h.run();
    assert_eq!(h.state().background_ui().unwrap().paint.tool, gc_editor::paint::Tool::PatternBrush);
    assert!(h.query_by_label("Search the stamps").is_some(), "the palette is beside the picture");
    h.get_by_label("Grass, in the library").click();
    h.run();
    h.get_by_label("Brush size 16").click();
    h.run();
    let before = pens(&h);
    drag(&mut h, (20, 30), (90, 52));
    shot(&mut h, "pattern-brush");
    let grass = stamps::find(h.state().project(), "stamps/grass.png").expect("the stroke brought the grass in");
    assert!(grass.add.is_none() && grass.variants == 3, "{:?} {}", grass.add, grass.variants);
    let after = pens(&h);
    // Every pixel painted is the pattern's for its place: strokes meet seamlessly.
    let mut changed = 0;
    for y in 0..after.h {
        for x in 0..after.w {
            if after.at(x, y) != before.at(x, y) {
                changed += 1;
                assert_eq!(Some(after.at(x, y)), stamps::pattern_at(&grass, (x as i64, y as i64), None), "pixel {x}, {y}");
            }
        }
    }
    // (The garden is grass already in places, where nothing changes.)
    assert!(changed > 300, "a broad stroke ({changed} pixels)");
    // The whole brush where it began and ended.
    for (cx, cy) in [(20, 30), (90, 52)] {
        for y in cy - 7..cy + 9 {
            for x in cx - 7..cx + 9 {
                assert_eq!(Some(after.at(x as usize, y as usize)), stamps::pattern_at(&grass, (x, y), None), "pixel {x}, {y}");
            }
        }
    }
    // One undo step takes back both.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(pens(&h), before);
    assert!(!h.state().project().files.contains_key("stamps/grass.png"));
}

/// A terrain's sheet of 8-pixel cells: on the left a square bordered in the darkest shade
/// and filled with the dark one, two pixels in from its edge; on the right a bordered hole.
/// See-through outside.
fn road_sheet() -> Vec<u8> {
    let grey = |v: u8| [[255, 255, 255, 255], [170, 170, 170, 255], [85, 85, 85, 255], [0, 0, 0, 255]][v as usize];
    let mut img = gc_studio::image::Rgba { w: 40, h: 24, px: vec![[255, 255, 255, 0]; 40 * 24] };
    for y in 0..24 {
        for x in 0..40 {
            let v = if x < 24 {
                ((2..22).contains(&x) && (2..22).contains(&y)).then_some(if x == 2 || x == 21 || y == 2 || y == 21 { 3 } else { 2 })
            } else if y < 16 {
                let (hx, hy) = (x - 24, y);
                let hole = (6..10).contains(&hx) && (6..10).contains(&hy);
                (!hole).then_some(if (5..11).contains(&hx) && (5..11).contains(&hy) { 3 } else { 2 })
            } else {
                None
            };
            if let Some(v) = v {
                img.px[y * 40 + x] = grey(v);
            }
        }
    }
    gc_studio::image::encode_rgba(&img)
}

#[test]
fn the_terrain_brush_paints_a_path_with_its_edges_and_corners() {
    let mut h = harness();
    // The game's road stamp, drawn as a terrain's sheet.
    let p = h.state().project().with_file("stamps/road.png", Some(road_sheet()));
    h.state_mut().apply(p);
    h.run();
    h.get_by_label("Road").click();
    h.run();
    // Made a terrain: the terrain brush takes it up, and only terrains are beside it.
    h.get_by_label("Terrain").click();
    h.run();
    assert_eq!(h.state().background_ui().unwrap().paint.tool, gc_editor::paint::Tool::Terrain);
    assert!(h.query_by_label("Grass, in the library").is_none(), "no plain stamps in the palette");
    assert!(h.query_by_label("Road").is_some());
    // On the library's grass.
    h.get_by_label("Ground").click();
    h.run();
    h.get_by_label("Grass, in the library").scroll_to_me();
    h.run();
    h.get_by_label("Grass, in the library").click();
    h.run();
    // Its name, Save and Delete are in a menu, out of the toolbar.
    assert!(h.query_by_label("Delete terrain").is_none() && h.query_by_label("Stamp name").is_none(), "not in the toolbar");
    h.get_by_label("More for this terrain").click();
    h.run();
    assert!(h.query_by_label("Delete terrain").is_some() && h.query_by_label("Save to My library").is_some(), "in its menu");
    h.key_press(egui::Key::Escape);
    h.run();
    let road = stamps::find(h.state().project(), "stamps/road.png").unwrap();
    assert!(road.terrain);
    assert_eq!(road.ground.as_deref(), Some("stamps/grass.png"));
    let grass = stamps::find(h.state().project(), "stamps/grass.png").unwrap();
    let before = pens(&h);
    let area = (0, 0, before.w as i64, before.h as i64);

    // An L of a path: along, then down.
    drag(&mut h, (2 * 8 + 4, 3 * 8 + 4), (8 * 8 + 4, 3 * 8 + 4));
    drag(&mut h, (8 * 8 + 4, 3 * 8 + 4), (8 * 8 + 4, 7 * 8 + 4));
    shot(&mut h, "terrain");
    assert!(h.state().project().files.contains_key("stamps/grass.png"), "the ground came in with the first stroke");
    let cells: Vec<(i64, i64)> = (2..=8).map(|x| (x, 3)).chain((4..=7).map(|y| (8, y))).collect();
    let mut want = before.clone();
    stamps::paint_terrain(&mut want, area, &road, Some(&grass), &cells, true);
    let after = pens(&h);
    assert_eq!(after, want, "every cell fitted to the cells round it");
    for y in 1..10 {
        for x in 0..11 {
            assert_eq!(stamps::is_terrain(&after, area, &road, Some(&grass), (x, y)), cells.contains(&(x, y)), "cell {x}, {y}");
        }
    }

    // Erased from the middle of the path: the grass there, the path's ends fitted round it.
    h.get_by_label("Erase").click();
    h.run();
    click(&mut h, 5 * 8 + 4, 3 * 8 + 4);
    let erased = pens(&h);
    assert!(!stamps::is_terrain(&erased, area, &road, Some(&grass), (5, 3)));
    assert!(stamps::is_terrain(&erased, area, &road, Some(&grass), (4, 3)) && stamps::is_terrain(&erased, area, &road, Some(&grass), (6, 3)));
    for y in 24..32 {
        for x in 40..48 {
            assert_eq!(Some(erased.at(x, y)), stamps::pattern_at(&grass, (x as i64, y as i64), None), "grass at {x}, {y}");
        }
    }

    // Undone, the picture is as it was and the grass gone again.
    for _ in 0..3 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
    }
    assert_eq!(pens(&h), before);
    assert!(!h.state().project().files.contains_key("stamps/grass.png"));
}

#[test]
fn a_solid_terrain_paints_its_walls_into_the_scene_shown() {
    let mut h = harness();
    h.get_by_label("Show the walls of").click();
    h.run();
    h.get_all_by_label("Garden").last().unwrap().click();
    h.run();
    // T again: the terrain brush, and the library's pond.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Terrain brush").click();
    h.run();
    h.get_by_label("Pond, in the library").click();
    h.run();
    assert!(h.query_by_label("Paint its walls into Garden").is_some(), "offered: the pond is solid");
    let before = garden_walls(&h);
    assert_eq!(&before[10][4..9], ".....");
    drag(&mut h, (4 * 8 + 4, 10 * 8 + 4), (8 * 8 + 4, 10 * 8 + 4));
    shot(&mut h, "pond");
    assert_eq!(&garden_walls(&h)[10][4..9], "#####", "each cell of it a wall");
    assert_eq!(stamps::walls_of(h.state().project(), "stamps/pond.png"), ["#"], "its walls came with it");
    // Erased: open again.
    h.get_by_label("Erase").click();
    h.run();
    click(&mut h, 6 * 8 + 4, 10 * 8 + 4);
    assert_eq!(&garden_walls(&h)[10][4..9], "##.##");
    // Undone, as it was: one step each.
    for _ in 0..2 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
    }
    assert_eq!(garden_walls(&h), before);
    assert!(!h.state().project().files.contains_key("stamps/pond.png"));
}

#[test]
fn the_pattern_tools_list_the_grounds_first() {
    let mut h = harness();
    // (Headings are shown in capitals.)
    let y = |h: &Harness<App>, heading: &str| h.get_by_label(&heading.to_uppercase()).rect().min.y;
    // The game's one stamp a tree: no ground in it.
    let tree = stamps::find(h.state().project(), "stamps/tree.png").unwrap();
    let p = stamps::bring(h.state().project(), &tree);
    h.state_mut().apply(p);
    h.run();
    assert!(y(&h, "In the game") < y(&h, "Library · Outdoors"), "the Stamp tool: the game's first");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Pattern brush").click();
    h.run();
    assert!(y(&h, "In the game") > y(&h, "Library · Outdoors"), "the pattern brush: the grounds first");
    assert!(y(&h, "Library · Objects") > y(&h, "Library · Outdoors"));
}

/// Choosing a stamp tool keeps the picture where it was, at its zoom: every tool fits the
/// picture beside the palette's room, and the bar's rows are as tall whatever the tool.
#[test]
fn a_stamp_tool_keeps_the_picture_in_place() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)));
    h.run();
    h.get_all_by_label("Garden").last().unwrap().click();
    h.run();
    let canvas = |h: &Harness<App>| {
        let (r, z, _) = h.state().background_ui().unwrap().paint.canvas.expect("the canvas");
        (r.min, z)
    };
    let before = canvas(&h);
    for tool in ["Stamp", "Pencil"] {
        h.get_by_role_and_label(egui::accesskit::Role::Button, tool).click();
        h.run();
        h.run();
        assert_eq!(canvas(&h), before, "{tool}: the picture stays put, at its zoom");
    }
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Stamp").click();
    h.run();
    shot(&mut h, "palette-beside");
    assert!(h.query_by_label("Search the stamps").is_some(), "the palette shows");
}

#[test]
fn a_new_terrain_is_made_from_a_pattern_and_an_edge() {
    let mut h = harness();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Terrain brush").click();
    h.run();
    h.get_by_label("New terrain...").click();
    h.run();
    // Not ready without a name.
    assert!(h.query_by_label("Give the stamp a name.").is_some(), "it says what's missing");
    h.get_by_label("Terrain name").focus();
    h.run();
    h.get_by_label("Terrain name").type_text("Moat");
    h.run();
    // Water in the middle, a shore round it, on the library's grass, solid.
    for (combo, pick) in [("Middle", "Water, in the library"), ("Edge", "Shore")] {
        h.get_by_label(combo).click();
        h.run();
        h.get_by_label(pick).scroll_to_me();
        h.run();
        h.get_by_label(pick).click();
        h.run();
    }
    h.get_by_label("Solid").click();
    h.run();
    shot(&mut h, "new-terrain");
    h.get_by_label("Make it").click();
    h.run();
    assert!(h.query_by_label("Make it").is_none(), "the dialog closed");
    let p = h.state().project();
    let moat = stamps::find(p, "stamps/Moat.png").expect("the terrain is in the game");
    assert!(moat.terrain);
    assert_eq!((moat.ground.as_deref(), stamps::terrain_wall(&moat)), (Some("stamps/grass.png"), '#'));
    assert!(p.files.contains_key("stamps/grass.png"), "its ground came with it");
    // The library's pond is the same terrain: water with a shore.
    let pond = stamps::find(p, "stamps/pond.png").unwrap();
    assert_eq!((moat.pens.clone(), moat.mask.clone()), (pond.pens, pond.mask));
    // Chosen, with the terrain brush, ready to paint.
    let ui = h.state().background_ui().unwrap();
    assert_eq!((ui.paint.tool, ui.paint.stamp.as_deref()), (gc_editor::paint::Tool::Terrain, Some("stamps/Moat.png")));
    let before = pens(&h);
    drag(&mut h, (2 * 8 + 4, 3 * 8 + 4), (6 * 8 + 4, 3 * 8 + 4));
    let area = (0, 0, before.w as i64, before.h as i64);
    let grass = stamps::find(h.state().project(), "stamps/grass.png").unwrap();
    assert!((2..=6).all(|x| stamps::is_terrain(&pens(&h), area, &moat, Some(&grass), (x, 3))), "painted with it");
    // Two undo steps: the stroke, then the terrain and its ground.
    for _ in 0..2 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
    }
    assert_eq!(pens(&h), before);
    assert!(!h.state().project().files.contains_key("stamps/Moat.png") && !h.state().project().files.contains_key("stamps/grass.png"));
}
