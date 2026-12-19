//! The per-view passes (phase 14 milestones 6-8): the sidebar's
//! tree (rename where it is, its right-click menu, the filter), event cards (search, drag to
//! move, Escape), the scene's toolbar (tool keys, the zoom buttons, Ctrl and the wheel, Space
//! and drag), the drawing tools, music's toolbar, Play's toolbar, Game settings and Variables.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::{self, scene_by_id};
use gc_editor::scene::Tool;
use serde_json::Value;

fn example() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

fn harness() -> Harness<'static, App> {
    // Steps a frame apart, so two clicks a step apart are a double-click.
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).with_step_dt(1.0 / 60.0).build_eframe(|_| {
        let mut a = App::new(Some(example()));
        a.without_speakers();
        a.launcher = Box::new(|_| Ok(()));
        a
    });
    h.run();
    h
}

fn open_room(h: &mut Harness<App>) {
    h.get_all_by_label("Room").next().unwrap().click(); // the scene (a background has the name too)
    h.run();
    assert_eq!(h.state().view(), "scene:sc_room");
}

fn scene_names(h: &Harness<App>) -> Vec<String> {
    model::scenes(h.state().project()).iter().map(|s| s.name().to_owned()).collect()
}

fn init(h: &Harness<App>) -> Vec<Value> {
    scene_by_id(h.state().project(), "sc_room").unwrap().scene["scripts"]["init"].as_array().unwrap().clone()
}

fn drag(h: &mut Harness<App>, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(from + (to - from) * (i as f32 / 6.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

/// A double-click renames a scene where it is: Enter keeps the name, Escape doesn't.
#[test]
fn the_sidebar_renames_in_place() {
    let mut h = harness();
    let garden = h.get_all_by_label("Garden").next().unwrap().rect().center(); // the scene
    for _ in 0..2 {
        h.event(Event::PointerMoved(garden));
        h.event(Event::PointerButton { pos: garden, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.event(Event::PointerButton { pos: garden, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run();
    let field = h.get_by_label("New name");
    assert!(field.is_focused(), "the field takes the keyboard");
    // The name is selected: typing replaces it.
    h.event(Event::Text("Meadow".into()));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert!(h.query_by_label("New name").is_none());
    assert!(scene_names(&h).contains(&"Meadow".to_owned()), "{:?}", scene_names(&h));

    // Rename from the right-click menu, then think better of it.
    h.get_by_label("Meadow").click_secondary(); // the scene; the background keeps its name
    h.run();
    h.get_by_label("Rename").click();
    h.run();
    h.event(Event::Text("Swamp".into()));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("New name").is_none());
    assert!(scene_names(&h).contains(&"Meadow".to_owned()), "Escape keeps the old name: {:?}", scene_names(&h));
}

/// The right-click menu deletes (Undo brings it back), and says why when it can't.
#[test]
fn the_sidebar_menu_deletes() {
    let mut h = harness();
    h.get_all_by_label("Garden").next().unwrap().click_secondary();
    h.run();
    assert!(h.query_by_label("Open").is_some() && h.query_by_label("Show in Explorer").is_some());
    h.get_by_label("Delete").click();
    h.run();
    assert_eq!(scene_names(&h), ["Room"], "the garden is gone");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(scene_names(&h).len(), 2, "and back");
    // A sprite in use stays, and the editor says why.
    h.get_by_label("Old man").click_secondary();
    h.run();
    h.get_by_label("Delete").click();
    h.run();
    assert_eq!(gc_editor::assets::all(h.state().project(), gc_editor::assets::Kind::Sprite).len(), 2);
    assert!(h.query_all_by_label_contains("Couldn't delete it").count() > 0, "a notice says why");
}

/// The right-click menu duplicates a scene or a sprite, opening the copy; Undo takes it away.
#[test]
fn the_sidebar_menu_duplicates() {
    let mut h = harness();
    h.get_all_by_label("Garden").next().unwrap().click_secondary();
    h.run();
    h.get_by_label("Duplicate").click();
    h.run();
    assert_eq!(scene_names(&h).len(), 3);
    let copy = model::scenes(h.state().project()).into_iter().find(|s| s.name() == "Garden 2").expect("a copy called Garden 2");
    assert_eq!(h.state().view(), format!("scene:{}", copy.id()), "the copy is opened");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(scene_names(&h).len(), 2, "Undo takes it away");

    h.get_by_label("Old man").click_secondary();
    h.run();
    h.get_by_label("Duplicate").click();
    h.run();
    let sprites = gc_editor::assets::all(h.state().project(), gc_editor::assets::Kind::Sprite);
    let copy = sprites.iter().find(|a| a.name() == "Old man 2").expect("a copy called Old man 2");
    assert_eq!(h.state().view(), format!("sprite:{}", copy.id()));
}

/// A legend says what the colours over the scene mean, for the kinds of wall it has, and goes
/// with the walls when they're hidden.
#[test]
fn the_walls_have_a_legend() {
    let mut h = harness();
    open_room(&mut h);
    assert!(h.query_by_label("Wall cells").is_some(), "the room has walls");
    assert!(h.query_by_label("Ladder cells").is_none(), "and no ladders");
    h.get_by_label("Show walls").click();
    h.run();
    assert!(h.query_by_label("Wall cells").is_none());
}

/// With many things in the game, the filter box shows and keeps only the names that match.
#[test]
fn the_sidebar_filters_a_long_list() {
    let mut h = harness();
    assert!(h.query_by_label("Filter the list").is_none(), "a short list has no filter");
    // Enough scripts to make the list long.
    for _ in 0..12 {
        let p = h.state().project().clone();
        let (q, _) = model::add_custom_script(&p, "Script");
        h.state_mut().apply(q);
    }
    h.run();
    h.get_by_label("Filter the list").focus();
    h.run();
    h.event(Event::Text("gard".into()));
    h.run();
    assert_eq!(h.query_all_by_label("Garden").count(), 2, "the scene and the background");
    assert!(h.query_by_label("Room").is_none(), "Room doesn't match");
    assert!(h.query_by_label("Old man").is_none(), "nor the old man");
}

/// "+ Event" searches the events: Enter adds the first found. The new event's card drags to
/// the top of its list, and Escape closes its form.
#[test]
fn event_cards_are_searched_dragged_and_closed() {
    let mut h = harness();
    open_room(&mut h);
    let n = init(&h).len();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_by_label("Search events").focus();
    h.run();
    h.event(Event::Text("wait".into()));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    let after = init(&h);
    assert_eq!(after.len(), n + 1);
    assert_eq!(after[n]["type"], "control.wait", "{}", after[n]);
    let id = after[n]["id"].as_str().unwrap().to_owned();

    // Escape closes the forms open (not while typing in a field).
    h.state_mut().script_ui_mut().open.insert(id.clone());
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(h.state().script_ui().open.is_empty(), "Escape closes the form");

    // Drag the wait (the last of the top list) by its handle to the top of the list.
    let grips: Vec<_> = h.get_all_by_label("Drag to move").map(|g| g.rect()).collect();
    let from = grips.iter().max_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap().center();
    let first = grips.iter().min_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap();
    drag(&mut h, from, first.center() - egui::vec2(0.0, 8.0));
    let moved = init(&h);
    assert_eq!(moved.len(), n + 1);
    assert_eq!(moved[0]["id"], id.as_str(), "{:?}", moved.iter().map(|e| e["type"].clone()).collect::<Vec<_>>());
}

/// The scene's tools by their keys, the zoom buttons, Ctrl and the wheel, and Space and drag.
#[test]
fn the_scene_toolbar_keys_zoom_and_pan() {
    let mut h = harness();
    open_room(&mut h);
    let tool = |h: &Harness<App>| h.state().scene_ui().unwrap().tool();
    for (key, t) in [(Key::W, Tool::Walls), (Key::D, Tool::Trigger), (Key::T, Tool::Touch), (Key::P, Tool::PlayHere), (Key::V, Tool::Select)] {
        h.key_press(key);
        h.run();
        assert_eq!(tool(&h), t, "{key:?}");
    }
    // A key typed into a field is text, not a tool.
    h.get_by_label("Name").focus();
    h.run();
    h.key_press(Key::W);
    h.run();
    assert_eq!(tool(&h), Tool::Select);
    h.key_press(Key::Escape);
    h.run();

    let zoom = |h: &Harness<App>| h.state().scene_ui().unwrap().canvas.unwrap().1;
    let fit = zoom(&h);
    h.get_by_label("Zoom in (Ctrl+=, or Ctrl and the wheel)").click();
    h.run();
    assert_eq!(zoom(&h), fit + 1.0);
    h.get_by_label(&format!("Zoom {}x", fit + 1.0));
    h.get_by_label("Zoom out (Ctrl+-)").click();
    h.run();
    assert_eq!(zoom(&h), fit);
    // Ctrl and the wheel, over the canvas.
    let (r, _) = h.state().scene_ui().unwrap().canvas.unwrap();
    h.event(Event::PointerMoved(r.center()));
    h.event(Event::Zoom(1.3));
    h.run();
    assert_eq!(zoom(&h), fit + 1.0, "a notch of Ctrl and the wheel zooms in a step");
    // A pinch: many small changes, which add up to one step, not one each.
    for _ in 0..3 {
        h.event(Event::Zoom(1.03));
        h.step();
    }
    h.run();
    assert_eq!(zoom(&h), fit + 1.0, "not yet a step");
    for _ in 0..4 {
        h.event(Event::Zoom(1.03));
        h.step();
    }
    h.run();
    assert_eq!(zoom(&h), fit + 2.0, "seven small changes make one step");
    h.event(Event::Zoom(1.0 / 1.3));
    h.run();
    assert_eq!(zoom(&h), fit + 1.0, "and out");
    h.get_by_label("Fit to the window (Ctrl+0)").click();
    h.run();
    assert_eq!(zoom(&h), fit);
    // Zoomed in, Space and drag moves the view, and moves nothing in the scene.
    h.state_mut().scene_ui_mut().unwrap().zoom_step(1);
    h.state_mut().scene_ui_mut().unwrap().zoom_step(1);
    h.run();
    let before = scene_by_id(h.state().project(), "sc_room").unwrap().scene.clone();
    let (r, z) = h.state().scene_ui().unwrap().canvas.unwrap();
    // The old man, if he's on screen; somewhere on the canvas that is, if not.
    let old_man = (r.min + egui::vec2(150.0 * z, 74.0 * z)).min(r.min + egui::vec2(200.0, 200.0));
    h.event(Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.step();
    drag(&mut h, old_man, old_man - egui::vec2(60.0, 40.0));
    h.event(Event::Key { key: Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run();
    let (r2, _) = h.state().scene_ui().unwrap().canvas.unwrap();
    assert!(r2.min.x < r.min.x || r2.min.y < r.min.y, "the view moved: {r:?} to {r2:?}");
    assert_eq!(scene_by_id(h.state().project(), "sc_room").unwrap().scene, before, "nothing in the scene moved");
}


/// Keys go to what is on top: with a dialog up, Escape closes it (not the forms behind) and a
/// tool's letter changes nothing behind it.
#[test]
fn a_dialog_takes_the_keys_from_the_view_behind() {
    let mut h = harness();
    open_room(&mut h);
    let first = init(&h)[0]["id"].as_str().unwrap().to_owned();
    h.state_mut().script_ui_mut().open.insert(first);
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::Slash); // the Keyboard shortcuts sheet
    h.run();
    assert!(h.query_by_label("Keyboard shortcuts").is_some());
    h.key_press(Key::W);
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().tool(), Tool::Select, "W was the sheet's, not the scene's");
    h.key_press(Key::Escape);
    h.run();
    assert!(!h.state().script_ui().open.is_empty(), "Escape closed the sheet, not the form behind");
}

/// A right-click anywhere on an event's card opens its menu.
#[test]
fn an_event_card_has_a_right_click_menu() {
    let mut h = harness();
    open_room(&mut h);
    let card = h.get_all_by_label("Drag to move").next().unwrap().rect();
    let pos = card.right_center() + egui::vec2(60.0, 0.0); // the card's own space, past its grip
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert!(h.query_by_label("Move down").is_some(), "the event's menu");
    let n = init(&h).len();
    h.get_by_label("Duplicate").click();
    h.run();
    assert_eq!(init(&h).len(), n + 1);
}

/// A drag with nowhere to drop ends with the button: it never moves an event later.
#[test]
fn a_drag_left_over_moves_nothing_later() {
    let mut h = harness();
    open_room(&mut h);
    let before = init(&h);
    // Drag a grip and let go outside every list.
    let grip = h.get_all_by_label("Drag to move").next().unwrap().rect().center();
    drag(&mut h, grip, egui::pos2(20.0, 780.0));
    // Clicks elsewhere, with the pointer over the list, move nothing.
    let last = h.get_all_by_label("Drag to move").last().unwrap().rect().center();
    h.event(Event::PointerMoved(last));
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(init(&h), before);
}

/// The filter stays on screen while it filters, and a newly opened game starts without it.
#[test]
fn the_filter_never_hides_things_out_of_sight() {
    let mut h = harness();
    let mut made = vec![];
    for _ in 0..12 {
        let p = h.state().project().clone();
        let (q, id) = model::add_custom_script(&p, "Script");
        made.push(id);
        h.state_mut().apply(q);
    }
    h.run();
    h.get_by_label("Filter the list").focus();
    h.run();
    h.event(Event::Text("old".into()));
    h.run();
    // Down to fewer things than bring the box: it stays while it filters.
    for _ in 0..12 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
    }
    assert!(model::custom_scripts(h.state().project()).len() < 12);
    assert!(h.query_by_label("Filter the list").is_some(), "the box stays, to clear it");
    let _ = made;
}

/// The hero's frame, open to draw.
fn draw_hero(h: &mut Harness<App>) {
    h.get_all_by_label("Hero").next().unwrap().click();
    h.run();
    h.get_by_label("Draw").click();
    h.run();
    assert!(h.state().sprite_ui().unwrap().paint.on);
}

fn paint<'a>(h: &'a Harness<'_, App>) -> &'a gc_editor::paint_ui::PaintUi {
    &h.state().sprite_ui().unwrap().paint
}

/// The drawing tools' letters (phase 14 milestone 7): U picks the rectangle and then the
/// ellipse, G fills, M selects, X swaps the shade and the second shade (right-click sets it),
/// Shift+M mirrors; and the palette's buttons pick the same tools.
#[test]
fn the_drawing_tools_have_the_usual_letters() {
    use gc_editor::paint::Tool;
    let mut h = harness();
    draw_hero(&mut h);
    for (key, t) in [(Key::U, Tool::Rect), (Key::U, Tool::Ellipse), (Key::U, Tool::Rect), (Key::G, Tool::Fill), (Key::M, Tool::Select), (Key::I, Tool::Pick), (Key::E, Tool::Eraser), (Key::L, Tool::Line), (Key::B, Tool::Pencil)] {
        h.key_press(key);
        h.run();
        assert_eq!(paint(&h).tool, t, "{key:?}");
    }
    h.get_by_label("Ellipse").click();
    h.run();
    assert_eq!(paint(&h).tool, Tool::Ellipse);
    assert!(h.query_by_label("Filled").is_some(), "a shape's options");
    assert!(h.query_by_label("Pixel-perfect").is_none(), "and not the pencil's");
    // A held key's repeats don't go back and forth.
    let key = |pressed, repeat| Event::Key { key: Key::U, physical_key: None, pressed, repeat, modifiers: Modifiers::NONE };
    h.event(key(true, false)); // held down
    h.run();
    assert_eq!(paint(&h).tool, Tool::Rect);
    for _ in 0..3 {
        h.event(key(true, true));
        h.run();
    }
    h.event(key(false, false));
    h.run();
    assert_eq!(paint(&h).tool, Tool::Rect, "a repeat isn't a press");
    h.get_by_label("Ellipse").click();
    h.run();
    // The second shade: a right-click sets it, X swaps.
    let shade1 = h.get_by_label("Shade 1").rect().center();
    h.event(Event::PointerMoved(shade1));
    h.event(Event::PointerButton { pos: shade1, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: shade1, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!((paint(&h).pen, paint(&h).alt), (3, 1));
    h.key_press(Key::X);
    h.run();
    assert_eq!((paint(&h).pen, paint(&h).alt), (1, 3));
    h.get_by_label("Swap the shades").click();
    h.run();
    assert_eq!((paint(&h).pen, paint(&h).alt), (3, 1));
    // Dither starts with the second shade; Shift+M mirrors (M alone is Select).
    h.key_press(Key::D);
    h.run();
    assert_eq!(paint(&h).dither, Some(1));
    h.key_press_modifiers(Modifiers::SHIFT, Key::M);
    h.run();
    assert!(paint(&h).mirror.0);
    assert_eq!(paint(&h).tool, Tool::Ellipse, "Shift+M isn't Select");
}

/// The Transform menu stays open for several steps; the view's menu holds the grid and LCD
/// options; the zoom buttons step.
#[test]
fn the_transform_and_view_menus() {
    let mut h = harness();
    draw_hero(&mut h);
    h.get_by_label("Transform").click();
    h.run();
    h.get_by_label("Shift right").click();
    h.run();
    let right = h.state().project().files["sprites/hero.png"].clone();
    h.get_by_label("Shift left").click();
    h.run();
    h.get_by_label("Shift right").click();
    h.run();
    assert_eq!(h.state().project().files["sprites/hero.png"], right, "right, left and right: as after the first, the menu open throughout");
    // The shade to replace, picked in the menu, which stays open.
    h.get_by_label("Replace shade 2").click();
    h.run();
    assert_eq!(paint(&h).replace_from, 2);
    assert!(h.query_by_label("with the chosen one").is_some(), "the menu is still open");
    h.key_press(Key::Escape);
    h.run();
    h.get_by_label("View options").click();
    h.run();
    assert!(h.query_by_label("LCD colours").is_some() && h.query_by_label("Tile grid every").is_some());
    h.key_press(Key::Escape);
    h.run();
    let z = paint(&h).canvas.unwrap().1;
    h.get_by_label("Zoom in (Ctrl+=, or Ctrl and the wheel)").click();
    h.run();
    assert_eq!(paint(&h).canvas.unwrap().1, z.round() + 1.0);
    h.get_by_label("Fit to the window (Ctrl+0)").click();
    h.run();
    assert_eq!(paint(&h).canvas.unwrap().1, z);
}

/// The frames stay in sight at the bottom, however far the view above them scrolls.
#[test]
fn the_frame_strip_is_always_in_sight() {
    let mut h = harness();
    draw_hero(&mut h);
    let window = h.ctx.content_rect();
    let strip = h.get_by_label("Frame 1").rect();
    assert!(window.contains_rect(strip), "{strip:?} in {window:?}");
    // Scrolled to the bottom of the view above it, it's in the same place.
    let mid = h.get_by_label("Walking in a scene").rect().center();
    h.event(Event::PointerMoved(mid));
    for _ in 0..10 {
        h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, -5.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
        h.step();
    }
    h.run_steps(4);
    assert_eq!(h.get_by_label("Frame 1").rect(), strip);
    // The preview folds away.
    // (Play is also the toolbar's.)
    let plays = h.query_all_by_label("Play").count();
    h.get_by_label("Preview").click();
    h.run_steps(4);
    assert_eq!(h.query_all_by_label("Play").count(), plays - 1, "folded");
}

/// Music: the views are one segmented control, the transport and Mute and Solo are icon
/// toggles that keep their names, and how to use a view is in the status bar, not on it.
#[test]
fn the_music_toolbar() {
    let mut h = harness();
    h.get_by_label("New music").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    fn st<'a>(h: &'a Harness<'_, App>) -> &'a gc_editor::music_ui::MusicUi {
        h.state().music_ui().unwrap()
    }
    assert_eq!(st(&h).view, gc_editor::music_ui::View::Score);
    // Preview is as wide as Stop will be, so the buttons after it don't move.
    assert!(h.get_by_label("Preview").rect().width() >= 92.0);
    h.get_by_label("Piano roll").click();
    h.run();
    assert_eq!(st(&h).view, gc_editor::music_ui::View::Roll);
    for name in ["Metronome", "Loop selection"] {
        h.get_by_label(name).click();
        h.run();
    }
    assert!(st(&h).metronome && st(&h).looping);
    h.get_by_label("Metronome").click();
    h.run();
    assert!(!st(&h).metronome, "a second click turns it off");
    h.get_by_label("Mute Tone 2").click();
    h.get_by_label("Solo Tone 1").click();
    h.run();
    assert_eq!((st(&h).mute, st(&h).solo), ([false, true, false], [true, false, false]));
    // The piano roll's help: on the status bar while the pointer is on the notes.
    assert!(h.query_by_label_contains("Click to add a note").is_none(), "not on the view");
    h.get_by_label("Notes (the piano roll)").hover();
    h.run();
    assert!(h.state().hint().starts_with("Click to add a note"), "{}", h.state().hint());
}

fn play(h: &mut Harness<App>) {
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    assert!(h.state().console().expect("playing").launched());
}

/// Play's toolbar: Pause holds the game still and Step runs it a frame; Restart starts it
/// again; a screenshot is saved where asked; Mute and the LCD grid are toggles.
#[test]
fn the_play_toolbar() {
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("gcstudio-play-shot-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("shot.png");
    let to = file.clone();
    h.state_mut().asker = Box::new(move |q| {
        assert_eq!(q.title, "Save a screenshot");
        Some(to.clone())
    });
    play(&mut h);
    let frames = |h: &Harness<App>| h.state().console().unwrap().frames;
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Step a frame")).is_disabled(), "Step waits for Pause");
    h.get_by_label("Pause").click();
    h.step();
    let at = frames(&h);
    h.run_steps(10);
    assert_eq!(frames(&h), at, "paused");
    assert!(h.query_by_label_contains("Paused at frame").is_some());
    assert!(h.query_by_label("Paused").is_some(), "the status bar says so too");
    assert!(h.query_by_label("Pause").is_none(), "the button says how to go on");
    h.get_by_label("Step a frame").click();
    h.step();
    assert_eq!(frames(&h), at + 1, "a step");
    h.get_by_label("Resume").click();
    h.run_steps(10);
    assert!(frames(&h) > at + 1, "going again");

    h.get_by_label("Save a screenshot").click();
    h.step();
    let png = std::fs::read(&file).expect("saved");
    assert_eq!(gc_editor::model::png_size(&png), Some((200, 160)));
    let _ = std::fs::remove_dir_all(&dir);

    assert!(!h.state().play_muted && !h.state().play_lcd);
    h.get_by_label("Mute").click();
    h.get_by_label("LCD grid").click();
    h.step();
    assert!(h.state().play_muted && h.state().play_lcd);

    let before = frames(&h);
    h.get_by_label("Restart").click();
    h.step();
    assert!(frames(&h) < before, "started again: {} after {before}", frames(&h));
    // The watch is docked beside the screen, and the screen at a whole-number scale.
    let (screen, scale) = h.state().screen_rect.unwrap();
    assert_eq!(scale.fract(), 0.0);
    assert!(h.get_all_by_label("Variables").any(|n| n.rect().left() >= screen.right()), "the watch's heading");

    // Restart after Play from here starts there again, not at the game's start.
    h.state_mut().play_from("sc_garden", 40, 40);
    for _ in 0..40 {
        h.step();
    }
    assert_eq!(h.state().console().unwrap().scene_playing(), Some("sc_garden"));
    h.get_by_label("Restart").click();
    for _ in 0..40 {
        h.step();
    }
    assert_eq!(h.state().console().unwrap().scene_playing(), Some("sc_garden"), "restarted where it was played from");
}

/// Game settings: property rows in folding sections; Variables: a section a kind.
#[test]
fn settings_and_variables_are_sections_of_rows() {
    let mut h = harness();
    h.get_by_label("Game settings").click();
    h.run();
    for title in ["The cart", "Where it starts", "The player", "Levels"] {
        assert!(h.query_by_label(title).is_some(), "{title}");
    }
    // The labels line up in a column.
    let x = h.get_by_label("Name on the cart").rect().left();
    for label in ["0000: the game doesn't save", "Start in", "Facing", "Player's sprite", "Player speed", "After the last level"] {
        assert_eq!(h.get_by_label(label).rect().left(), x, "{label}");
    }
    // The program id says what it means; Change makes it a field.
    assert!(h.query_by_label("0000: the game doesn't save").is_some());
    h.get_by_label("Change").click();
    h.run();
    assert!(h.query_by_label("0000: the game doesn't save").is_none(), "a field now");
    // The cartridge icon shows as the console will; Remove takes it away.
    assert!(h.query_by_label("The cartridge icon").is_some());
    assert!(h.query_by_label("Choose picture...").is_some());
    h.get_by_label("Remove").click();
    h.run();
    assert!(h.query_by_label("The cartridge icon").is_none());
    assert!(h.query_by_label("None: the console shows no picture for this game.").is_some());
    assert!(gc_editor::cart_icon::icon(h.state().project()).is_none());
    // A section folds.
    h.get_by_label("The cart").click();
    h.run();
    assert!(h.query_by_label("Program id").is_none());

    h.get_all_by_label("Variables").next().unwrap().click();
    h.run();
    assert_eq!(h.state().view(), "variables");
    for title in ["Numbers", "Flags", "Constants"] {
        assert!(h.query_by_label(title).is_some(), "{title}");
    }
    let n = h.query_all_by_label("Name").count();
    h.get_by_label("+ Constant").click();
    h.run();
    assert_eq!(h.query_all_by_label("Name").count(), n + 1);
}

/// At the smallest window (1200x800), nothing is drawn over something else or cut off (the
/// polish review): every shade and the Swap button above the frame strip, the preview's text
/// inside its column, and the score's Plays clear of the Instruments panel.
#[test]
fn nothing_is_cut_off_at_the_smallest_size() {
    let mut h = harness();
    draw_hero(&mut h);
    let strip = h.get_by_label("Frame 1").rect();
    for name in ["Shade 0", "Shade 3", "Swap the shades"] {
        let r = h.get_by_label(name).rect();
        assert!(r.max.y <= strip.min.y, "{name} at {r:?}, the strip at {strip:?}");
    }
    let inspector = h.get_all_by_label("Sprite").map(|n| n.rect()).find(|r| r.min.x > 600.0).expect("the inspector's heading");
    let walk = h.get_by_label_contains("Standing, facing down").rect();
    assert!(walk.max.x < inspector.min.x, "{walk:?} past the inspector at {inspector:?}");

    h.get_by_label("New music").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    let panel = h.get_by_label("Instruments").rect();
    for name in ["Plays", "Duplicate bar"] {
        let r = h.get_by_label(name).rect();
        assert!(r.max.x < panel.min.x, "{name} at {r:?}, the panel at {panel:?}");
    }
    // A label and its control are on one line.
    let ys: Vec<f32> = h.get_all_by_label("Key").map(|n| n.rect().center().y).collect();
    assert!(ys.iter().all(|y| (y - ys[0]).abs() < 4.0), "{ys:?}");
}
