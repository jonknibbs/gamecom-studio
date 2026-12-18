//! The shelf driven in the window (phase 23, milestone 3a): Put on the shelf from the Library
//! view, the carousel's cards added by a click and by a drag into the list, a row taken out
//! by its menu and by a drag onto the strip (refused while it's used), choosing a shelved
//! sprite for an actor, and a shelved asset in use fixed from the problems panel. Its pictures
//! are saved to the temp folder.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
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
    for _ in 0..300 {
        if done(h) {
            return;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never: {what}");
}

/// Press at `a`, move to `b` in steps, let go.
fn drag(h: &mut Harness<App>, a: Pos2, b: Pos2) {
    h.event(Event::PointerMoved(a));
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for k in 1..=6 {
        h.event(Event::PointerMoved(a.lerp(b, k as f32 / 6.0)));
        h.run();
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

/// Put on the shelf copies the Slime into the project but not the game: it's a card of the
/// carousel, not a row of the list, and the game builds without it. Its card clicked adds
/// it; Undo puts it back.
#[test]
fn put_on_the_shelf_then_added_from_the_carousel() {
    let mut h = harness();
    h.get_by_label("Library").click();
    h.run();
    button(&mut h, "Slime");
    button(&mut h, "Put on the shelf");
    let id = sprite(&h, "Slime").expect("the Slime's files are in the project");
    assert_eq!(shelved(&h), std::slice::from_ref(&id));
    assert!(h.query_by_label("Slime, on the shelf").is_some(), "a card on the strip");
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Slime").is_none() || h.state().view() == "library", "not a row of the list");
    shot(&mut h, "on-the-shelf");

    button(&mut h, "Slime, on the shelf");
    assert!(shelved(&h).is_empty(), "a click adds it to the game");
    assert_eq!(h.state().notices().last().map(|n| n.1), Some("Added Slime to the game."));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(shelved(&h), [id], "one undo step puts it back");
}

/// A library card clicked (the first ones: the strip scrolls) is copied into the game; its row's menu takes it out, onto the
/// shelf; a sprite something uses is refused, naming what uses it.
#[test]
fn taken_out_of_the_game_from_the_list() {
    let mut h = harness();
    button(&mut h, "Child, in the library");
    let child = sprite(&h, "Child").expect("the Child is added");
    assert!(shelved(&h).is_empty());

    h.get_by_role_and_label(egui::accesskit::Role::Button, "Child").click_secondary();
    h.run();
    h.get_by_label("Take out of game").click();
    h.run();
    assert_eq!(shelved(&h), std::slice::from_ref(&child));
    assert!(h.query_by_label("Child, on the shelf").is_some());

    // The Old man is an actor of the Room.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Old man").click_secondary();
    h.run();
    h.get_by_label("Take out of game").click();
    h.run();
    assert_eq!(shelved(&h), [child]);
    let (tone, text) = *h.state().notices().last().unwrap();
    assert_eq!(tone, Tone::Error);
    assert!(text.contains("Room: Old man"), "{text}");
}

/// A card dragged into the list is added; a row dragged onto the strip is taken out.
#[test]
fn dragged_between_the_strip_and_the_list() {
    let mut h = harness();
    let card = h.get_by_label("Guard, in the library").rect().center();
    let list = h.get_by_role_and_label(egui::accesskit::Role::Button, "Hero").rect().center();
    drag(&mut h, card, list);
    let guard = sprite(&h, "Guard").expect("the Guard is added by the drag");
    assert!(!shelved(&h).contains(&guard));

    let row = h.get_by_role_and_label(egui::accesskit::Role::Button, "Guard").rect().center();
    let strip = h.get_by_label("Child, in the library").rect().center();
    drag(&mut h, row, strip);
    assert_eq!(shelved(&h), [guard]);
    shot(&mut h, "dragged-out");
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
    until(&mut h, "the problem counted", |h| h.query_by_label("1 problem").is_some());
    h.get_by_label("1 problem").click();
    h.run();
    assert!(h.query_by_label_contains("Old man is on the shelf").is_some(), "named for people");
    shot(&mut h, "problem");
    button(&mut h, "Add Old man to game");
    assert!(shelved(&h).is_empty());
    until(&mut h, "the build fixed", |h| h.query_by_label("1 problem").is_none() && !h.state().building());
}
