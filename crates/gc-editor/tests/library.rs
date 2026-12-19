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

/// A stamp set says where its stamps are used, and has nothing to add: painting with one
/// brings it in.
#[test]
fn a_stamp_set_says_where_it_is_used() {
    let mut h = harness();
    open_library(&mut h);
    h.get_by_label("Search the library").click();
    h.run();
    h.get_by_label("Search the library").type_text("outdoors");
    h.run();
    card(&mut h, "Outdoors");
    h.run();
    shot(&mut h, "stamps");
    assert!(h.query_by_label_contains("Paint with them in a background").is_some(), "where they're used");
    assert!(h.query_by_label("Add to game").is_none() && h.query_by_label("Put on the shelf").is_none(), "nothing to add");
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

/// The last button named `label`: a New dialog's card, drawn after the sidebar's strip.
fn last_button(h: &mut Harness<App>, label: &str) {
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, label).last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, label).last().unwrap().click();
    h.run();
}

/// A kind's + offers the libraries' too: New sprite's dialog has the library's sprites, and
/// one clicked is added to the game and opened, the dialog closed; Undo takes it out again.
#[test]
fn new_sprite_offers_the_library() {
    let mut h = harness();
    let before = sprite_names(&h);
    h.get_by_label("New sprite").click();
    h.run();
    assert!(h.query_by_label_contains("Click one to add a copy").is_some());
    shot(&mut h, "new-sprite");
    last_button(&mut h, "Slime, in the library");
    assert!(sprite_names(&h).contains(&"Slime".to_owned()), "{:?}", sprite_names(&h));
    assert!(h.state().view().starts_with("sprite"), "opened: {}", h.state().view());
    assert!(h.query_by_label_contains("Click one to add a copy").is_none(), "the dialog closed");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(sprite_names(&h), before);
}

/// New scene's dialog has the scene templates: one clicked comes with its background, opened.
#[test]
fn new_scene_offers_the_templates() {
    let mut h = harness();
    h.get_by_label("New scene").click();
    h.run();
    last_button(&mut h, "Cave, in the library");
    let p = h.state().project();
    let cave = model::scenes(p).into_iter().find(|s| s.name() == "Cave").expect("added");
    assert_eq!(h.state().view(), format!("scene:{}", cave.id()));
}

/// The Actors' + lists the library's actors; one clicked is placed in the scene open,
/// through the variables dialog when it uses any.
#[test]
fn place_an_actor_from_its_plus() {
    let mut h = harness();
    // The scene's row, before the background's.
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Room").next().unwrap().click();
    h.run();
    h.get_by_label("Place an actor").click();
    h.run();
    assert!(h.query_by_label_contains("Click one to put it in Room").is_some());
    shot(&mut h, "place-actor");
    last_button(&mut h, "Slime that patrols, in the library");
    if h.query_by_label("Add Slime that patrols").is_some() {
        card(&mut h, "Add");
        h.run();
    }
    let room = model::scene_by_id(h.state().project(), "sc_room").unwrap();
    let placed = room.scene["actors"].as_object().unwrap().values().any(|a| a["from"]["asset"] == "actors/patrolling_slime");
    assert!(placed, "placed: {}", room.scene["actors"]);
    assert!(h.query_by_label_contains("Click one to put it in Room").is_none(), "the dialog closed");
}

/// Place an actor is the one picker: the scene's ready-made kits, the library's actors with
/// what each does, and its characters. A character is placed saying Hello!, a kit its actor,
/// each one undo step with the new actor selected.
#[test]
fn place_an_actor_offers_kits_actors_and_characters() {
    let mut h = harness();
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Room").next().unwrap().click();
    h.run();
    let actors = |h: &Harness<App>| model::scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"].as_object().unwrap().clone();
    let before = actors(&h);
    h.get_by_label("Place an actor").click();
    h.run();
    for name in ["Character", "Enemy", "Key", "Shopkeeper, in the library", "Villager, in the library"] {
        assert!(h.query_by_label(name).is_some(), "{name} offered");
    }
    assert!(h.query_by_label("Slime that patrols, in the library").is_some(), "names in full");
    assert!(h.query_by_label("Hero, in the library").is_none(), "not the player's sprites");
    shot(&mut h, "place-actor-all");

    // A character from the library: its sprite added, saying Hello!.
    last_button(&mut h, "Villager, in the library");
    let after = actors(&h);
    let (id, v) = after.iter().find(|(k, _)| !before.contains_key(*k)).expect("placed");
    assert_eq!(v["scripts"]["interact"][0]["pages"][0], "Hello!");
    let sprite = v["sprite"].as_str().unwrap();
    assert_eq!(model::sprites(h.state().project()).iter().find(|s| s["id"] == sprite).unwrap()["name"], "Villager");
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Actor(id.clone())), "selected");
    assert!(h.query_by_label_contains("Click one to put it in Room").is_none(), "the dialog closed");

    // A kit: the enemy.
    h.get_by_label("Place an actor").click();
    h.run();
    last_button(&mut h, "Enemy");
    let more = actors(&h);
    assert_eq!(more.len(), after.len() + 1, "the slime placed");
    let new = more.keys().find(|k| !after.contains_key(*k)).unwrap();
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Actor(new.clone())));
    h.event(egui::Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    assert_eq!(actors(&h).len(), after.len(), "one undo step");
}

/// New game's starters: Platformer makes a game from the library, its start a platformer
/// scene, its player the platformer hero, the rest of the platformer art on the shelf.
#[test]
fn new_game_starts_from_the_library() {
    let mut h = harness();
    h.get_by_label("File").click();
    h.run();
    h.get_by_label("New game...").click();
    h.run();
    assert!(h.query_by_label("One room").is_some() && h.query_by_label("Point-and-click").is_some(), "the starters are offered");
    h.get_by_label("Platformer").click();
    h.run();
    shot(&mut h, "new-game");
    h.get_by_label("Create").click();
    h.run();
    let p = h.state().project().clone();
    let j = model::project_json(&p);
    let start = model::scene_by_id(&p, j["start"]["scene"].as_str().unwrap()).unwrap();
    assert_eq!((start.name(), &start.scene["type"]), ("Cave", &serde_json::json!("platformer")));
    assert_eq!(gc_editor::starter::player_name(&p).as_deref(), Some("Hero (platformer)"));
    assert!(sprite_names(&h).iter().any(|n| n == "Bat"), "the rest on the shelf");
    assert!(gc_editor::shelf::on_shelf(&p, model::sprites(&p).iter().find(|s| s["name"] == "Bat").unwrap()["id"].as_str().unwrap()));
    assert!(!h.state().unsaved_work(), "an untouched new game has nothing to lose");
    shot(&mut h, "new-game-platformer");
}

/// The Actors heading lists the scene open's actors: one clicked is selected there.
#[test]
fn the_actors_heading_lists_the_scene_s_actors() {
    let mut h = harness();
    assert!(h.query_by_label_contains("Open a scene: its actors are listed here").is_some(), "says what it lists");
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Garden").next().unwrap().click();
    h.run();
    assert!(h.query_by_label_contains("None in Garden yet").is_some());
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Room").next().unwrap().click();
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, None);
    card(&mut h, "Old man, in Room");
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(gc_editor::scene::Sel::Actor("a_old_man".into())), "selected");
    shot(&mut h, "actors-list");
}
