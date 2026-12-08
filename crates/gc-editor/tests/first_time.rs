//! A first-time user's two-room game, made in the real window with only the mouse and the
//! keyboard: New, a second scene, a door in the doorway, someone there who talks, Play.
//! Screenshots of each step go to the OS temp folder (gcstudio-first-*.png).

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::{Speech, arrivals, project_json, scene_by_id, scenes, speech_of};
use gc_editor::scene::Sel;

fn example() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-first-{name}.png")));
    }
}

fn on_canvas(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

fn button(h: &mut Harness<App>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

/// Drag on the canvas from one scene pixel to another, in small steps as a mouse would.
fn drag(h: &mut Harness<App>, from: (f32, f32), to: (f32, f32)) {
    let a = on_canvas(h, from.0, from.1);
    h.event(Event::PointerMoved(a));
    button(h, a, true);
    h.run();
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = on_canvas(h, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        h.event(Event::PointerMoved(p));
        h.run();
    }
    button(h, on_canvas(h, to.0, to.1), false);
    h.run();
}

fn click(h: &mut Harness<App>, x: f32, y: f32) {
    let p = on_canvas(h, x, y);
    h.event(Event::PointerMoved(p));
    button(h, p, true);
    button(h, p, false);
    h.run();
}

fn press_key(h: &mut Harness<App>, key: Key, pressed: bool) {
    h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
}

/// Hold a key down for `steps` steps of the window, then let go.
fn hold(h: &mut Harness<App>, key: Key, steps: usize) {
    press_key(h, key, true);
    for _ in 0..steps {
        h.step();
    }
    press_key(h, key, false);
    h.step();
}

/// The player's hitbox x in the running game (5 pixels left of the hero's origin).
fn player_x(h: &Harness<App>) -> u8 {
    h.state().console().unwrap().sys.peek(0xE102)
}

/// The player's hitbox y.
fn player_y(h: &Harness<App>) -> u8 {
    h.state().console().unwrap().sys.peek(0xE104)
}

#[test]
fn a_new_user_makes_a_two_room_game() {
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(example())));
    h.run();

    // New game.
    h.get_by_label("File").click();
    h.run();
    h.get_by_label("New game...").click();
    h.run();
    shot(&mut h, "01-new-dialog");
    h.get_by_label("Create").click();
    h.run();
    assert_eq!(scenes(h.state().project()).len(), 1);
    assert!(h.query_by_label("My game (unsaved)").is_some(), "the title: the game's name, once");
    assert!(h.state().note().starts_with("A new game"), "{}", h.state().note());
    shot(&mut h, "02-new-game");

    // A second scene: the dialog offers the room turned round, its doorway on the left.
    h.get_by_label("+ Scene").click();
    h.run();
    assert!(h.query_by_label("Its picture:").is_some(), "the new scene's picture can be picked");
    h.get_by_label("Its picture:").click();
    h.run();
    assert_eq!(h.query_all_by_label("Room").count(), 2, "the Room is offered too (and listed on the left)");
    h.get_all_by_label("Room, door on the left").last().unwrap().click(); // the turned room, as it starts
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let second = scenes(h.state().project()).iter().find(|s| s.id() != "sc_start").unwrap().id().to_owned();
    assert_eq!(h.state().view(), format!("scene:{second}"));
    assert_eq!(h.state().note(), "", "the new game's note goes with the first change");
    shot(&mut h, "03-second-scene");

    // Back to the first room; a trigger over the doorway in the right wall.
    h.get_by_label("Start").click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_start");
    shot(&mut h, "04-first-room");
    h.get_by_label("Door / trigger").click();
    h.run();
    drag(&mut h, (192.0, 72.0), (199.0, 87.0));
    shot(&mut h, "05-trigger");
    h.get_by_label("Leads to").click();
    h.run();
    shot(&mut h, "06-leads-to-menu");
    h.get_all_by_label("Scene 2").last().unwrap().click(); // the menu's, not the list's
    h.run();
    shot(&mut h, "07-door");
    // Leading somewhere, it's a door: so the inspector calls it.
    assert!(h.query_by_label("Delete door").is_some() && h.query_by_label("Delete trigger").is_none());
    let room = scene_by_id(h.state().project(), "sc_start").unwrap().scene;
    let door = room["triggers"].as_object().unwrap().values().next().unwrap().clone();
    assert_eq!(door["scripts"]["enter"][0]["scene"], second.as_str(), "{door}");
    assert_eq!(door["name"], "Door to Scene 2", "named for where it leads");

    // The second scene shows where the door brings the player in: by its own doorway, on the
    // left. Dragged a little, to move it.
    h.get_by_label("Scene 2").click();
    h.run();
    let arrival = &arrivals(h.state().project(), &second)[0];
    assert_eq!((arrival.x, arrival.y), (32, 86), "the door's arrival point, inside the doorway on the left");
    // Hovering it says what it is (it is drawn dashed until selected, so it never looks selected).
    h.event(Event::PointerMoved(on_canvas(&h, 32.0, 78.0)));
    for _ in 0..10 {
        h.run();
    }
    assert!(
        h.query_all_by_label_contains("Where the player arrives through Start's door").next().is_some(),
        "the marker's tooltip"
    );
    shot(&mut h, "08-arrival-tooltip");
    click(&mut h, 32.0, 78.0);
    assert!(matches!(h.state().scene_ui().unwrap().sel, Some(Sel::Arrival { .. })), "selected by clicking the marker");
    drag(&mut h, (32.0, 78.0), (30.0, 76.0));
    let arrival = &arrivals(h.state().project(), &second)[0];
    assert_eq!((arrival.x, arrival.y), (30, 84), "dragged");
    shot(&mut h, "08-arrival");

    // Someone there who talks: placed clear of the arrival point, then dragged beside it.
    h.get_by_label("New actor").click();
    h.run();
    let room = scene_by_id(h.state().project(), &second).unwrap().scene;
    let (id, a) = room["actors"].as_object().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    let (ax, ay) = (a["x"].as_i64().unwrap(), a["y"].as_i64().unwrap());
    assert!((ax - 30).abs().max((ay - 84).abs()) >= 20, "not on the arrival point: {ax}, {ay}");
    assert_eq!(a["sprite"], "sp_old_man", "a sprite that isn't the player's");
    let says = "When the player talks to it (A), it says:";
    h.get_by_label(says).focus(); // clicked into, as a person would
    h.run();
    h.get_by_label(says).type_text("Hello from the second room!");
    h.run();
    // What it says, as the console draws it: the text box, in capitals.
    assert!(h.query_by_label("On the console:").is_some(), "the text box preview");
    drag(&mut h, (ax as f32, ay as f32 - 6.0), (70.0, 78.0));
    let room = scene_by_id(h.state().project(), &second).unwrap().scene;
    assert_eq!((room["actors"][&id]["x"].as_i64(), room["actors"][&id]["y"].as_i64()), (Some(70), Some(84)));
    assert_eq!(speech_of(&room["actors"][&id]), Speech::Says("Hello from the second room!".into()));
    shot(&mut h, "09-actor");

    // Play.
    assert_eq!(project_json(h.state().project())["start"]["scene"], "sc_start");
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    assert!(h.state().console().unwrap().launched());
    assert_eq!(h.state().playing_scene().as_deref(), Some("sc_start"));
    assert!(h.query_by_label("Start (playing)").is_some(), "the scenes list marks the scene the game is in");
    shot(&mut h, "10-playing");

    // Up into line with the doorway (a window step runs several frames, so watch the y),
    // then right until the player is in the second room.
    let y0 = player_y(&h);
    press_key(&mut h, Key::ArrowUp, true);
    while player_y(&h) + 6 > y0 {
        h.step();
    }
    press_key(&mut h, Key::ArrowUp, false);
    h.step();
    let mut arrived = false;
    press_key(&mut h, Key::ArrowRight, true);
    for _ in 0..400 {
        let before = player_x(&h);
        h.step();
        if player_x(&h) + 50 < before {
            arrived = true;
            break;
        }
    }
    press_key(&mut h, Key::ArrowRight, false);
    h.step();
    assert!(arrived, "through the door");
    assert_eq!(h.state().playing_scene(), Some(second.clone()));
    assert!(h.query_by_label("Scene 2 (playing)").is_some() && h.query_by_label("Start (playing)").is_none(), "the mark follows the game");
    // Arrived at 25 (origin 30, hitbox 5 to the left), then walked on for the rest of the step.
    assert!((25..30).contains(&player_x(&h)), "arrived where the marker was dragged: {}", player_x(&h));
    shot(&mut h, "11-second-room");
    hold(&mut h, Key::ArrowRight, 40); // into the actor
    hold(&mut h, Key::Z, 2); // A
    for _ in 0..6 {
        h.step();
    }
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert_ne!(h.state().console().unwrap().sys.peek(b.label("text_open").unwrap()), 0, "the text box is open");
    shot(&mut h, "12-talking");
}
