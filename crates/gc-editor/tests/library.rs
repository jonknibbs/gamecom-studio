//! The Library view driven in the window (phase 23, milestone 3): opened from the sidebar,
//! searched and filtered, a card opened large, Add to game (and Undo), and Add and place in
//! the scene last open. Its pictures are saved to the temp folder.

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::model;

fn harness() -> Harness<'static, App> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mut h = Harness::builder().with_size((1280.0, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a
    });
    h.run();
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-library-{name}.png")));
    }
}

fn sprite_names(h: &Harness<App>) -> Vec<String> {
    assets::all(h.state().project(), Kind::Sprite).iter().map(|a| a.name().to_owned()).collect()
}

/// Click a card, a heading's button or another button by its name.
fn card(h: &mut Harness<App>, name: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, name).click();
}

fn open_library(h: &mut Harness<App>) {
    h.get_by_label("Library").click();
    h.run();
    assert_eq!(h.state().view(), "library");
}

/// Search finds the Slime; its card opens it large; Add to game adds it, and Undo takes it
/// out again.
#[test]
fn a_sprite_is_found_and_added() {
    let mut h = harness();
    open_library(&mut h);
    shot(&mut h, "all");
    assert!(h.query_by_label("Slime").is_some() && h.query_by_label("Scene templates").is_some(), "every heading shows at first");

    h.get_by_label("Search the library").click();
    h.run();
    h.get_by_label("Search the library").type_text("slime");
    h.run();
    assert!(h.query_by_label("Coin").is_none(), "the search leaves only the Slime");
    card(&mut h, "Slime");
    h.run();
    shot(&mut h, "slime");
    assert!(h.query_by_label("Add to game").is_some());

    assert!(!sprite_names(&h).contains(&"Slime".to_owned()));
    h.get_by_label("Add to game").click();
    h.run();
    assert!(sprite_names(&h).contains(&"Slime".to_owned()), "{:?}", sprite_names(&h));
    assert_eq!(h.state().view(), "library", "the library stays open to add more");

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert!(!sprite_names(&h).contains(&"Slime".to_owned()), "one undo step takes it out");
}

/// The headings narrow the cards, and a background opens with its size and cost.
#[test]
fn a_heading_narrows_the_cards() {
    let mut h = harness();
    open_library(&mut h);
    card(&mut h, "Backgrounds");
    h.run();
    assert!(h.query_by_label("Slime").is_none(), "only backgrounds");
    card(&mut h, "Village");
    h.run();
    shot(&mut h, "village");
    assert!(h.query_by_label_contains("bytes of image banks").is_some());

    card(&mut h, "Scene templates");
    h.run();
    card(&mut h, "Cave");
    h.run();
    shot(&mut h, "cave-template");
    h.get_by_label("Add to game").click();
    h.run();
    // A scene template opens once added, its background with it.
    let view = h.state().view();
    let id = view.strip_prefix("scene:").expect("the new scene opens");
    let sc = model::scene_by_id(h.state().project(), id).unwrap();
    assert_eq!(sc.name(), "Cave");
    assert_eq!(sc.scene["type"], "platformer");
    let bg = sc.scene["background"].as_str().unwrap().to_owned();
    assert_eq!(assets::find(h.state().project(), Kind::Background, &bg).unwrap().name(), "Cave");
}

/// Add and place puts the sprite in the scene last open as an actor, opens the scene and
/// chooses the actor; without a scene open first, the button waits for one.
#[test]
fn a_sprite_is_added_and_placed() {
    let mut h = harness();
    open_library(&mut h);
    card(&mut h, "Bat");
    h.run();
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Add and place")).is_disabled(), "no scene has been open yet");

    h.get_all_by_label("Room").next().unwrap().click(); // the scene (a background has the name too)
    h.run();
    open_library(&mut h);
    // The Bat is still open, as the view was left.
    if h.query_by_label("Add and place in Room").is_none() {
        card(&mut h, "Bat");
        h.run();
    }
    let before = model::scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"].as_object().unwrap().len();
    h.get_by_label("Add and place in Room").click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_room");
    let sc = model::scene_by_id(h.state().project(), "sc_room").unwrap();
    let actors = sc.scene["actors"].as_object().unwrap();
    assert_eq!(actors.len(), before + 1);
    let bat = assets::all(h.state().project(), Kind::Sprite).into_iter().find(|a| a.name() == "Bat").expect("the Bat is in the game");
    let placed = actors.iter().find(|(_, a)| a["sprite"] == bat.id()).expect("an actor uses it");
    assert!(matches!(&h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Actor(id)) if id == placed.0));
    shot(&mut h, "placed");
}
