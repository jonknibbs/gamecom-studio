//! The shelf driven in the window (phase 23, milestone 3a): Put on the shelf from the Library
//! view, a shelved row (marked in its list) added by its menu, a row taken out by its menu
//! (refused while it's used), choosing a shelved sprite for an actor, and a shelved asset in
//! use fixed from the problems panel. Its pictures are saved to the temp folder.

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::theme::Tone;
use gc_editor::{assets, model, shelf};

fn harness() -> Harness<'static, App> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a
    });
    h.run();
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-shelf-{name}.png")));
    }
}

fn button(h: &mut Harness<App>, label: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label).click();
    h.run();
}

/// The id of the project's sprite named `name`.
fn sprite(h: &Harness<App>, name: &str) -> Option<String> {
    assets::all(h.state().project(), assets::Kind::Sprite).into_iter().find(|a| a.name() == name).map(|a| a.id().to_owned())
}

fn shelved(h: &Harness<App>) -> Vec<String> {
    shelf::list(h.state().project())
}

/// Step (in real time: the build is on a thread) until `done`.
fn until(h: &mut Harness<App>, what: &str, done: impl Fn(&Harness<App>) -> bool) {
    for _ in 0..1000 {
        if done(h) {
            return;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shot(h, "never");
    panic!("never: {what}");
}

/// Right-click the sidebar's row `name` (drawn before a view's card of that name), then
/// choose `item`.
fn row_menu(h: &mut Harness<App>, name: &str, item: &str) {
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, name).next().unwrap().click_secondary();
    h.run();
    h.get_all_by_label(item).last().unwrap().click(); // the menu's, drawn last
    h.run();
}

/// Put on the shelf copies the Slime into the project but not the game: its row is marked,
/// and the game builds without it. Add to game in its menu adds it; Undo puts it back.
#[test]
fn put_on_the_shelf_then_added_from_its_row() {
    let mut h = harness();
    h.get_by_label("Library").click();
    h.run();
    button(&mut h, "Slime");
    button(&mut h, "Put on the shelf");
    let id = sprite(&h, "Slime").expect("the Slime's files are in the project");
    assert_eq!(shelved(&h), std::slice::from_ref(&id));
    h.get_by_label("World").click();
    h.run();
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Slime").is_some(), "a row of the list, marked");
    shot(&mut h, "on-the-shelf");

    row_menu(&mut h, "Slime", "Add to game");
    assert!(shelved(&h).is_empty(), "added to the game");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(shelved(&h), [id], "one undo step puts it back");
}

/// A library sprite added from New sprite's cards; its row's menu takes it out, onto the
/// shelf, its row staying; a sprite something uses is refused, naming what uses it.
#[test]
fn taken_out_of_the_game_from_the_list() {
    let mut h = harness();
    h.get_by_label("New sprite").click();
    h.run();
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Child, in the library").last().unwrap().click();
    h.run();
    let child = sprite(&h, "Child").expect("the Child is added");
    assert!(shelved(&h).is_empty());

    row_menu(&mut h, "Child", "Take out of game");
    assert_eq!(shelved(&h), std::slice::from_ref(&child));
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Child").is_some(), "still listed, marked");

    // The Old man is an actor of the Room.
    row_menu(&mut h, "Old man", "Take out of game");
    assert_eq!(shelved(&h), [child]);
    let (tone, text) = *h.state().notices().last().unwrap();
    assert_eq!(tone, Tone::Error);
    assert!(text.contains("Room: Old man"), "{text}");
}

/// Choosing a shelved sprite (here, placing an actor with it) adds it to the game in the
/// same step, so the game never names something on the shelf.
#[test]
fn choosing_a_shelved_sprite_adds_it() {
    let mut h = harness();
    h.get_by_label("Library").click();
    h.run();
    button(&mut h, "Bat");
    button(&mut h, "Put on the shelf");
    let bat = sprite(&h, "Bat").unwrap();
    let p = h.state().project().clone();
    let (q, _) = model::add_actor(&p, "sc_room", &bat, 40, 40);
    h.state_mut().apply(q);
    h.run();
    assert!(shelved(&h).is_empty(), "{:?}", shelved(&h));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(shelved(&h), [bat], "Undo takes the actor away and puts the Bat back");
}

/// A shelved sprite in use (the file changed outside, say) is a problem whose fix adds it.
#[test]
fn a_shelved_sprite_in_use_is_a_problem_with_a_fix() {
    let mut h = harness();
    let old = sprite(&h, "Old man").unwrap();
    let p = shelf::put(h.state().project(), std::slice::from_ref(&old));
    h.state_mut().apply(p);
    h.run();
    assert_eq!(shelved(&h), std::slice::from_ref(&old), "shelving it isn't an edit that names it");
    // One problem for each actor using it.
    let shelf_problem = |h: &Harness<App>| {
        !h.state().building() && matches!(h.state().build_result(), Some(Err(f)) if f.errors.iter().any(|e| e.message.ends_with("is on the shelf")))
    };
    until(&mut h, "the problem", shelf_problem);
    h.state_mut().export(); // opens the problems
    h.run();
    assert!(h.query_all_by_label_contains("Old man is on the shelf").next().is_some(), "named for people");
    shot(&mut h, "problem");
    h.get_all_by_label("Add Old man to game").next().unwrap().click();
    h.run();
    assert!(shelved(&h).is_empty());
    until(&mut h, "the build fixed", |h| !h.state().building() && matches!(h.state().build_result(), Some(Ok(_))));
}

/// A shelved scene says so: dimmed and labelled in the World view, and a line in its
/// inspector, whose Add to game puts it in the game.
#[test]
fn a_shelved_scene_says_so_in_the_world_and_its_inspector() {
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(None);
        a.without_speakers();
        a
    });
    h.run();
    h.get_by_label("New game...").click();
    h.run();
    h.get_by_label("Top-down").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let village = model::scenes(h.state().project()).into_iter().find(|s| s.name() == "Village").unwrap().id().to_owned();
    assert!(shelf::on_shelf(h.state().project(), &village));
    h.get_by_label("World").click();
    h.run();
    assert!(h.query_by_label_contains("Scene Village, on the shelf").is_some(), "the World view says so");
    assert!(h.query_by_label_contains("Scene Grass field, on the shelf").is_none(), "and only of shelved scenes");
    shot(&mut h, "world");
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Village").next().unwrap().click();
    h.run();
    assert!(h.query_by_label_contains("On the shelf: not in the game yet").is_some(), "its inspector says so");
    shot(&mut h, "scene-line");
    button(&mut h, "Add to game");
    assert!(!shelf::on_shelf(h.state().project(), &village), "added");
    assert!(h.query_by_label_contains("On the shelf: not in the game yet").is_none(), "the line gone");
}
