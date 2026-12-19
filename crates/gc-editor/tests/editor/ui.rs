//! The editor's UI, driven headlessly with egui_kittest: navigation, selecting and dragging
//! an actor on the canvas, undo, painting walls, a new scene, Play, live watch, Play here,
//! editing a script's events, renaming a variable, the sprite view, importing pictures and
//! the budget bar. Screenshots of each step go to the OS temp folder (gcstudio-ui-*.png) to
//! look at; the checks are on state.

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::model::{is_solid, scene_by_id};
use gc_editor::scene::Sel;
use serde_json::{Value, json};

fn example() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

fn harness() -> Harness<'static, App> {
    Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(example())))
}

use crate::RENDER; // one render at a time (main.rs)

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-ui-{name}.png")));
    }
}

/// A point on the scene canvas, in scene pixels.
fn on_canvas(h: &Harness<App>, x: f32, y: f32) -> Pos2 {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z)
}

/// Press or release the mouse at scene pixel x, y.
fn press(h: &mut Harness<App>, x: f32, y: f32, pressed: bool) {
    let pos = on_canvas(h, x, y);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run();
}

/// Click at scene pixel x, y: press and release a frame apart, as a mouse does.
fn click(h: &mut Harness<App>, x: f32, y: f32) {
    let pos = on_canvas(h, x, y);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn old_man_x(h: &Harness<App>) -> i64 {
    scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"]["a_old_man"]["x"].as_i64().unwrap()
}

#[test]
fn an_actor_is_set_to_patrol_and_be_hit() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Actor("a_old_man".into())));
    let man = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"]["a_old_man"].clone();
    h.get_by_label("Moves").click();
    h.run();
    h.get_by_label("Patrols: walks, turns back at walls").click();
    h.run();
    assert_eq!(man(&h)["movement"], json!({ "type": "patrol", "speed": 0.5 }));
    // Hit by the player (the default) and group 2.
    h.get_by_label("group 2").click();
    h.run();
    assert_eq!(man(&h)["hitBy"], json!(["player", "2"]));
    h.get_by_label("Group").click();
    h.run();
    h.get_all_by_label("group 3").next().unwrap().click(); // the dropdown's, not the checkbox
    h.run();
    assert_eq!(man(&h)["collisionGroup"], "3");
    shot(&mut h, "patrol");
}

#[test]
fn edits_a_scene_with_the_mouse_and_undoes() {
    let mut h = harness();
    h.run();
    assert_eq!(h.state().view(), "world");
    shot(&mut h, "1-world");

    h.get_all_by_label("Room").next().unwrap().click(); // the scene, listed before the background
    h.run();
    assert_eq!(h.state().view(), "scene:sc_room");
    shot(&mut h, "2-room");

    // Click the old man (his origin is 146, 66; his body is above it): selected.
    click(&mut h, 146.0, 60.0);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Actor("a_old_man".into())));
    shot(&mut h, "3-selected");

    // Drag him 20 pixels left, in small steps as a mouse would.
    press(&mut h, 146.0, 60.0, true);
    for i in 1..=10 {
        let pos = on_canvas(&h, 146.0 - 2.0 * i as f32, 60.0);
        h.event(Event::PointerMoved(pos));
        h.run();
    }
    press(&mut h, 126.0, 60.0, false);
    assert_eq!(old_man_x(&h), 126, "dragged");
    shot(&mut h, "4-dragged");

    // One undo puts the whole drag back.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(old_man_x(&h), 146, "undone in one step");

    // Paint a wall in the middle of the floor.
    h.get_by_label("Walls").click();
    h.run();
    click(&mut h, 100.0, 100.0);
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    assert!(is_solid(&room, 100 / 8, 100 / 8), "a wall");
    shot(&mut h, "5-wall");
}

#[test]
fn a_shmup_scene_gets_a_shot_in_game_settings() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("Shoot-'em-up: the player flies eight ways and fires with A").click();
    h.run();
    assert_eq!(scene_by_id(h.state().project(), "sc_room").unwrap().scene["type"], "shmup");
    let shot_of = |h: &Harness<App>| gc_editor::model::project_json(h.state().project())["player"]["shot"].clone();
    h.get_by_label("Game settings").click();
    h.run();
    h.get_by_label("Shot").click();
    h.run();
    h.get_all_by_label("Old man").last().unwrap().click(); // the dropdown's, after the sprite list's
    h.run();
    assert_eq!(shot_of(&h), json!({ "sprite": "sp_old_man", "speed": 3, "cooldown": 12 }));
    h.get_by_label("Shot direction").click();
    h.run();
    h.get_by_label("up-right").click();
    h.run();
    assert_eq!(shot_of(&h)["direction"], "up_right");
    shot(&mut h, "shmup-settings");
}

#[test]
fn a_platformer_scene_gets_one_way_and_ladder_cells() {
    use gc_editor::model::{LADDER, ONE_WAY, WALL, cell};
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let room = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene;

    // The scene's kind, in the inspector.
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("Platformer: the player runs, jumps with A and climbs").click();
    h.run();
    assert_eq!(room(&h)["type"], "platformer");

    // Walls offers the three cells; paint a one-way cell and a ladder, and rub one out.
    h.get_by_label("Walls").click();
    h.run();
    h.get_by_label("One-way").click();
    h.run();
    click(&mut h, 100.0, 100.0);
    h.get_by_label("Ladder").click();
    h.run();
    click(&mut h, 60.0, 100.0);
    click(&mut h, 60.0, 108.0);
    click(&mut h, 60.0, 108.0);
    let r = room(&h);
    assert_eq!((cell(&r, 12, 12), cell(&r, 7, 12), cell(&r, 7, 13)), (ONE_WAY, LADDER, b'.'));
    shot(&mut h, "platformer-cells");
    h.get_by_label("Wall").click();
    h.run();
    click(&mut h, 140.0, 100.0);
    assert_eq!(cell(&room(&h), 17, 12), WALL);

    // Game settings show the jump.
    h.get_by_label("Game settings").click();
    h.run();
    assert!(h.query_by_label("Jump height").is_some());
    // No running until a button is picked; then its speed.
    let platform = |h: &Harness<App>| gc_editor::model::project_json(h.state().project())["player"]["platform"].clone();
    assert!(h.query_by_label("Run speed").is_none());
    h.get_by_label("Run while holding").click();
    h.run();
    h.get_by_label("C").click();
    h.run();
    assert_eq!(platform(&h)["runButton"], "c");
    assert!(h.query_by_label("Run speed").is_some());
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.source.lines().any(|l| l == "RUN_MASK = 2"), "the build runs with C");
    shot(&mut h, "platformer-settings");
    h.get_by_label("Run while holding").click();
    h.run();
    h.get_by_label("nothing (no running)").click();
    h.run();
    assert!(platform(&h).get("runButton").is_none(), "{}", platform(&h));
    // The jump: fixed, then steered again (left out).
    h.get_by_label("Jump").click();
    h.run();
    h.get_by_label("Fixed: the way it starts, the whole height, rolling").click();
    h.run();
    assert_eq!(platform(&h)["jump"], "fixed");
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.source.lines().any(|l| l == "JUMP_FIXED = 1"));
    h.get_by_label("Jump").click();
    h.run();
    h.get_by_label("Steered: Left and Right steer it, a tap jumps lower").click();
    h.run();
    assert!(platform(&h).get("jump").is_none(), "{}", platform(&h));

    // Back to walking around: the one-way and ladder cells go (undo brings them back).
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("Walk around: the player moves with the D-pad").click();
    h.run();
    let r = room(&h);
    assert_eq!((r["type"].as_str(), cell(&r, 12, 12), cell(&r, 7, 12), cell(&r, 17, 12)), (Some("topdown"), b'.', b'.', WALL));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    let r = room(&h);
    assert_eq!((r["type"].as_str(), cell(&r, 12, 12), cell(&r, 7, 12)), (Some("platformer"), ONE_WAY, LADDER));
}

#[test]
fn enter_creates_the_new_scene() {
    let mut h = harness();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().view(), "scene:sc_1", "Enter in the name field is Create");
    assert!(scene_by_id(h.state().project(), "sc_1").is_some());
}

/// Copy a folder, for a project the test may write into.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn export_writes_the_cart_into_the_project_folder() {
    // Opening a project records it in the user's config as the last project; put that back.
    let config = std::env::var_os("APPDATA").map(|a| Path::new(&a).join("gcstudio").join("config.json"));
    let saved_config = config.as_ref().and_then(|c| std::fs::read(c).ok());
    let dir = std::env::temp_dir().join(format!("gcstudio-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&example(), &dir);
    let _ = std::fs::remove_dir_all(dir.join("build"));
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe({
        let dir = dir.clone();
        move |_| App::new(Some(dir))
    });
    h.run();
    let opened = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    h.state_mut().launcher = Box::new({
        let opened = opened.clone();
        move |l| {
            opened.borrow_mut().push(l.file.clone());
            Ok(())
        }
    });
    h.state_mut().export();
    h.run();
    // The result stands out, with a button to its folder.
    let note = h.state().note().to_owned();
    assert_eq!(h.state().notices()[0].0, gc_editor::theme::Tone::Done);
    h.get_by_label("Show in folder").click();
    h.run();
    assert_eq!(h.state().note(), "", "the notice goes once its button is used");
    let carts: Vec<_> = std::fs::read_dir(dir.join("build")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(carts.len(), 1, "{carts:?}");
    assert_eq!(carts[0].extension().unwrap(), "tgc");
    let rom = std::fs::read(&carts[0]).unwrap();
    assert!(gc_pack::verify(&rom).is_ok(), "a cart whose header checks pass");
    let opened = opened.borrow().clone();
    if let (Some(c), Some(b)) = (&config, &saved_config) {
        let _ = std::fs::write(c, b);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(note.starts_with("Exported"), "{note}");
    assert!(!(note.contains('/') && note.contains('\\')), "one kind of separator: {note}");
    assert_eq!(opened, [dir.join("build")], "Show in folder opens the build folder");
}

#[test]
fn makes_a_scene_and_plays() {
    let mut h = harness();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_1");
    assert!(scene_by_id(h.state().project(), "sc_1").is_some());
    shot(&mut h, "6-new-scene");
    // A variable of the room's own, to see in the live watch.
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    h.get_by_label("+ Variable").click();
    h.run();
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let local = room["variables"].as_object().expect("a scene variable").values().next().unwrap()["name"].as_str().unwrap().to_owned();
    let new = scene_by_id(h.state().project(), "sc_1").unwrap().scene["name"].as_str().unwrap().to_owned();
    h.get_by_label(&new).click();
    h.run();

    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step(); // the launch sequence runs in slices, one per frame
    }
    let c = h.state().console().expect("playing");
    assert!(c.launched(), "launched after {} frames", c.frames);
    assert_eq!(c.sys.peek(0xE100) & 1, 1, "the player is there");
    shot(&mut h, "7-playing");

    // Live watch: the demo's variables beside the screen; a change goes into the game's RAM.
    let value = |h: &Harness<App>, name: &str| {
        let c = h.state().console().unwrap();
        c.read(c.watch.iter().find(|w| w.name == name).expect(name))
    };
    assert_eq!(value(&h, "met_old_man"), 0);
    h.get_by_label("met_old_man").click();
    h.step();
    assert_eq!(value(&h, "met_old_man"), 1, "ticked: the flag is set in RAM");
    h.get_by_label("talks").focus();
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label("talks").type_text("7");
    h.key_press(Key::Enter);
    h.step();
    h.step();
    assert_eq!(value(&h, "talks"), 7, "typed: the number is in RAM");
    // The scene playing's own variables, under its name.
    assert_eq!(h.state().console().unwrap().scene_playing(), Some("sc_room"));
    assert!(h.query_by_label("In Room").is_some());
    assert_eq!(value(&h, &local), 0);
    h.get_by_label(&local).focus();
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label(&local).type_text("5");
    h.key_press(Key::Enter);
    h.step();
    h.step();
    assert_eq!(value(&h, &local), 5, "a scene's variable changed in RAM");
    shot(&mut h, "7b-live-watch");

    // Play from here: in the new scene, the player standing where the canvas was clicked.
    h.get_by_label("Stop").click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_1");
    h.get_by_label("Play here").click();
    h.run();
    // Starting with talks at 9 and met_old_man ticked.
    for name in ["talks", "met_old_man"] {
        h.get_by_label("+ Starting value").click();
        h.run();
        h.get_by_label(name).click();
        h.run();
    }
    retype(&mut h, "talks", "9");
    h.get_by_label("met_old_man").click();
    h.run();
    shot(&mut h, "8a-starting-values");
    // A click, stepped rather than run: once the game plays, the window repaints every frame.
    let pos = on_canvas(&h, 120.0, 100.0);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..40 {
        h.step();
    }
    let c = h.state().console().expect("playing from here");
    assert!(c.launched(), "launched after {} frames", c.frames);
    assert_eq!(c.sys.peek(0xE102), 115, "the hero's hitbox is 5 left of the clicked origin");
    let start = gc_editor::model::project_json(h.state().project())["start"].clone();
    assert_eq!((start["scene"].as_str(), start["x"].as_i64()), (Some("sc_room"), Some(45)), "the game's start is unchanged");
    assert_eq!((value(&h, "talks"), value(&h, "met_old_man")), (9, 1), "the starting values");
    let vars = &gc_editor::model::project_json(h.state().project())["variables"];
    assert!(vars.as_object().unwrap().values().all(|v| v["initial"] != 9), "the project's own are unchanged");
    shot(&mut h, "8-playing-from-here");
}

fn talk_script(h: &Harness<App>) -> Vec<Value> {
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    room["actors"]["a_old_man"]["scripts"]["interact"].as_array().unwrap().clone()
}

/// Select all in the focused field and type over it.
fn retype(h: &mut Harness<App>, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label(label).type_text(text);
    h.run();
}

#[test]
fn edits_events_and_variables() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click(); // the scene, listed before the background
    h.run();
    click(&mut h, 146.0, 60.0);
    // The old man's talk script is listed, one line per event.
    assert!(h.query_by_label("When talked to (5)").is_some());
    h.get_by_label("talks += 1").click();
    h.run();
    shot(&mut h, "8-event");

    // An expression typed as text is stored as a tree.
    let add = "Add (negative to take away)";
    retype(&mut h, add, "visits + 2");
    assert_eq!(talk_script(&h)[0]["value"], json!({ "op": "+", "args": [{ "var": "v_visits" }, 2] }));
    // A mistake is explained, and the project keeps the last value that made sense.
    h.get_by_label(add).type_text(" *");
    h.run();
    assert!(h.query_by_label_contains("missing at the end").is_some());
    assert_eq!(talk_script(&h)[0]["value"]["args"][1], 2);
    shot(&mut h, "9-expression");
    // The typing was one undo step.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(talk_script(&h)[0]["value"], 1);
    assert!(h.query_by_label("talks += 1").is_some());

    // A new event from the menu: + Event > Text > Show text (the list's own + Event is last).
    h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_by_label("Text").click();
    h.run();
    h.get_by_label("Show text").click();
    h.run();
    let s = talk_script(&h);
    assert_eq!((s.len(), s[5]["type"].as_str()), (6, Some("text.show")));
    retype(&mut h, "Text (a blank line starts a new box)", "You've talked {$v_talks} times.");
    assert_eq!(talk_script(&h)[5]["pages"], json!(["You've talked {$v_talks} times."]));
    shot(&mut h, "10-new-event");

    // Rename a variable: scripts show the new name and their files don't change.
    let before = h.state().project().files["scenes/room.json"].clone();
    h.get_by_label("Variables").click();
    h.run();
    assert_eq!(h.state().view(), "variables");
    // The field (and the text inside it) have the value.
    h.get_all_by_value("talks").next().unwrap().focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_all_by_value("talks").next().unwrap().type_text("chats");
    h.run();
    shot(&mut h, "11-variables");
    assert_eq!(gc_editor::model::project_json(h.state().project())["variables"]["v_talks"]["name"], "chats");
    assert_eq!(h.state().project().files["scenes/room.json"], before);
    h.get_all_by_label("Room").next().unwrap().click(); // the scene, listed before the background
    h.run();
    click(&mut h, 146.0, 60.0);
    assert!(h.query_by_label("chats += 1").is_some(), "the summary uses the new name");
}

fn hero(h: &Harness<App>) -> Value {
    gc_editor::assets::find(h.state().project(), gc_editor::assets::Kind::Sprite, "sp_hero").unwrap().v
}

/// Click at a point on the screen.
fn click_at(h: &mut Harness<App>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

/// Scroll the view under the middle of the window by `dy` points (negative: down the page).
fn scroll(h: &mut Harness<App>, dy: f32) {
    h.event(Event::PointerMoved(egui::pos2(500.0, 500.0)));
    h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    h.run();
}

#[test]
fn edits_a_sprite_and_imports_pictures() {
    use gc_editor::assets::Kind;
    let mut h = harness();
    h.run();
    h.get_all_by_label("Hero").next().unwrap().click();
    h.run();
    assert_eq!(h.state().view(), "sprite:sp_hero");
    let st = h.state().sprite_ui().unwrap();
    assert_eq!((st.anim.as_str(), st.set.as_str(), st.frame), ("idle", "down", 0));
    shot(&mut h, "12-sprite");

    // Click the third 16x16 cell of the picture (scrolled into view, below the frame and
    // the previews): it's added after the selected frame.
    scroll(&mut h, -400.0);
    let (r, z) = h.state().sprite_ui().unwrap().sheet.unwrap();
    click_at(&mut h, r.min + egui::vec2(40.0 * z, 8.0 * z));
    scroll(&mut h, 400.0);
    let f = &hero(&h)["animations"]["idle"]["facings"]["down"];
    assert_eq!(f.as_array().unwrap().len(), 2);
    assert_eq!(f[1]["rect"], json!({ "x": 32, "y": 0, "w": 16, "h": 16 }));
    assert_eq!(h.state().sprite_ui().unwrap().frame, 1, "the new frame is selected");

    // A click on the frame puts its origin there; undo takes it back.
    let (r, z) = h.state().sprite_ui().unwrap().frame_view.unwrap();
    click_at(&mut h, r.min + egui::vec2(3.5 * z, 5.5 * z));
    assert_eq!(hero(&h)["animations"]["idle"]["facings"]["down"][1]["origin"], json!({ "x": 3, "y": 5 }));
    shot(&mut h, "13-origin");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(hero(&h)["animations"]["idle"]["facings"]["down"][1]["origin"], json!({ "x": 8, "y": 16 }));
    h.get_by_label("Frame 1").click();
    h.run();
    assert_eq!(h.state().sprite_ui().unwrap().frame, 0);

    // Rename an animation: the field applies it while typing.
    h.get_by_label("walk").click();
    h.run();
    retype(&mut h, "Animation name", "stroll");
    assert_eq!(gc_editor::assets::anim_names(&hero(&h)), ["idle", "stroll"]);

    // A background: imported, opened, deleted (no scene uses it).
    let mut stripes = gc_studio::image::Pens::new(200, 160);
    stripes.px.iter_mut().enumerate().for_each(|(i, v)| *v = (i / 3 % 4) as u8);
    h.state_mut().import(Kind::Background, "stripes.png", gc_studio::image::encode_png(&stripes, false));
    h.run();
    // The import window comes first; a screen-sized picture is used as it is.
    assert!(h.state().import_ui().is_some());
    assert_eq!(h.state().import_ui().unwrap().size, gc_editor::import_ui::Size::Own);
    shot(&mut h, "14-import-window");
    h.get_by_label("Import").click();
    h.run();
    assert!(h.state().import_ui().is_none());
    assert_eq!(h.state().view(), "background:bg_1");
    shot(&mut h, "14b-background");
    h.get_by_label("Delete background").click();
    h.run();
    assert_eq!(h.state().view(), "world");
    assert!(!h.state().project().files.contains_key("backgrounds/stripes.png"));

    // A PNG sprite opens the import window, which asks for its frame size.
    let mut blocks = gc_studio::image::Pens::new(32, 16);
    blocks.px.iter_mut().enumerate().for_each(|(i, v)| *v = if i % 32 % 16 > 2 { 3 } else { 0 });
    h.state_mut().import(Kind::Sprite, "blocks.png", gc_studio::image::encode_png(&blocks, true));
    h.run();
    assert!(h.query_by_label_contains("2 frame(s)").is_some());
    shot(&mut h, "15-import-sheet");
    h.get_by_label("Import").click();
    h.run();
    assert_eq!(h.state().view(), "sprite:sp_1");
    shot(&mut h, "16-imported-sprite");
}

/// Step until the build made after a pause in editing has `variables` number variables. It
/// runs on a thread of its own, so this waits by the clock (a slow machine takes longer).
fn wait_for_build(h: &mut Harness<App>, variables: usize) {
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(60) {
        if h.state().usage().is_some_and(|u| u.variables == variables) {
            return;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no build with {variables} variables: {:?}", h.state().usage());
}

#[test]
fn the_budget_bar_follows_the_edits() {
    let mut h = harness();
    h.run();
    wait_for_build(&mut h, 3); // answer, talks, visits
    let u = *h.state().usage().unwrap();
    assert_eq!((u.flags, u.image_banks), (1, 4), "two image banks, one for the text and motion banks, one for scripts and scenes");
    assert!(u.code > 4096 && u.code < u.code_limit, "{u:?}");
    assert!(u.engine > 8_000 && u.engine < u.code, "the engine's own part of Code: {u:?}");
    for meter in ["Code", "Banks", "Numbers", "Flags"] {
        assert!(h.query_by_label(meter).is_some(), "the {meter} meter");
    }
    shot(&mut h, "budget-1");

    h.get_by_label("Variables").click();
    h.run();
    h.get_by_label("+ Number").click();
    h.run();
    wait_for_build(&mut h, 4);
    assert_eq!(h.state().usage().unwrap().flags, 1);
    shot(&mut h, "budget-2");

    // Tick "saved" on the first number: the game gets a program id and the Save meter counts it.
    h.get_all_by_label("saved").next().unwrap().click();
    h.run();
    let pj = gc_editor::model::project_json(h.state().project());
    assert_ne!(pj["cart"]["programId"], "0000");
    for _ in 0..200 {
        if h.state().usage().is_some_and(|u| u.save_bits == 16) {
            break;
        }
        h.step();
    }
    assert_eq!(h.state().usage().unwrap().save_bits, 16, "a number without a range takes 16 bits");
    assert!(h.query_by_label("Save data").is_some(), "the save data meter");
    shot(&mut h, "budget-3-saved");
}

#[test]
fn a_touch_region_made_with_the_mouse_runs_when_tapped() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();

    // Drag over two cells of the touch grid with the Touch tool.
    h.get_by_label("Touch").click();
    h.run();
    press(&mut h, 16.0, 20.0, true);
    for i in 1..=6 {
        let pos = on_canvas(&h, 16.0 + 5.0 * i as f32, 20.0);
        h.event(Event::PointerMoved(pos));
        h.run();
    }
    press(&mut h, 46.0, 20.0, false);
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let (id, t) = room["touchRegions"].as_object().expect("a touch region").iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    assert_eq!((t["col"].as_i64(), t["row"].as_i64(), t["cols"].as_i64(), t["rows"].as_i64()), (Some(1), Some(1), Some(2), Some(1)));
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Touch(id.clone())));
    shot(&mut h, "touch-1-region");

    // Its script: + Event > Variables > Add to a variable.
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_all_by_label("Variables").last().unwrap().click(); // the menu's, not the nav's
    h.run();
    h.get_by_label("Add to a variable").click();
    h.run();
    let room = scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let tap = room["touchRegions"][&id]["scripts"]["tap"].as_array().expect("a tap script").clone();
    let var = tap[0]["var"].as_str().unwrap().to_owned();
    shot(&mut h, "touch-2-script");

    // A point-and-click room: no player, the touch grid shown.
    h.key_press(Key::Escape);
    click(&mut h, 100.0, 150.0); // nothing there: the scene's own inspector
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("Point and click: no player; taps and menus drive it").click();
    h.run();
    assert_eq!(scene_by_id(h.state().project(), "sc_room").unwrap().scene["type"], "pointclick");
    shot(&mut h, "touch-3-pointclick");

    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    let value = |h: &Harness<App>| {
        let c = h.state().console().unwrap();
        c.read(c.watch.iter().find(|w| w.id == var).unwrap())
    };
    let before = value(&h);
    // Tap the region's cells with the mouse on the game's screen.
    let (r, scale) = h.state().screen_rect.unwrap();
    let pos = r.min + egui::vec2(25.0 * scale, 20.0 * scale);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    for _ in 0..3 {
        h.step();
    }
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(value(&h), before + 1, "the tap ran the region's script");
    shot(&mut h, "touch-4-tapped");
}

#[test]
fn frame_events_and_what_a_once_animation_goes_on_to() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Hero").next().unwrap().click();
    h.run();
    let events = |h: &Harness<App>| hero(h)["animations"]["idle"]["facings"]["down"][0]["events"].clone();

    // Each kind of frame event, from the frame inspector's buttons.
    h.get_by_label("+ Signal").scroll_to_me();
    h.run();
    h.get_by_label("+ Signal").click();
    h.run();
    h.get_by_label("+ Shades").scroll_to_me();
    h.run();
    h.get_by_label("+ Shades").click();
    h.run();
    assert_eq!(
        events(&h),
        json!([{ "type": "signal", "name": "hit" }, { "type": "palette", "effect": { "effect": "flash", "pen": 0, "ticks": 8 } }])
    );
    retype(&mut h, "Send the signal", "swing");
    assert_eq!(events(&h)[0]["name"], "swing");
    shot(&mut h, "30-frame-events");
    h.get_all_by_label("Remove").last().unwrap().click();
    h.run();
    assert_eq!(events(&h), json!([{ "type": "signal", "name": "swing" }]));

    // Walk plays once, then goes on to idle.
    h.get_by_label("walk").click();
    h.run();
    h.get_by_label("Plays").click();
    h.run();
    h.get_by_label("Once").click();
    h.run();
    h.get_by_label("Then").click();
    h.run();
    h.get_all_by_label("idle").last().unwrap().click();
    h.run();
    let walk = &hero(&h)["animations"]["walk"];
    assert_eq!((walk["loop"].as_str(), walk["then"].as_str()), (Some("once"), Some("idle")));
    shot(&mut h, "31-then");

    // A script that waits for the signal builds.
    assert_eq!(gc_editor::model::signal_names(h.state().project()), ["swing"]);
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
}

/// The hero's picture as pens, as the editor converts it.
fn hero_pens(h: &Harness<App>) -> gc_studio::image::Pens {
    gc_editor::images::convert_pens(h.state().project(), &hero(h)).unwrap()
}

/// A point on the drawing canvas, in picture pixels.
fn on_paint(h: &Harness<App>, x: i64, y: i64) -> Pos2 {
    let st = if h.state().view().starts_with("sprite:") { &h.state().sprite_ui().unwrap().paint } else { &h.state().background_ui().unwrap().paint };
    let (r, z, (ax, ay)) = st.canvas.expect("the canvas is showing");
    r.min + egui::vec2(((x - ax) as f32 + 0.5) * z, ((y - ay) as f32 + 0.5) * z)
}

/// Press at a, move through to b, release: a drag on the canvas.
fn paint_drag(h: &mut Harness<App>, a: (i64, i64), b: (i64, i64), ctrl: bool) {
    let mods = if ctrl { Modifiers::COMMAND } else { Modifiers::NONE };
    let pa = on_paint(h, a.0, a.1);
    h.event(Event::PointerMoved(pa));
    h.event(Event::PointerButton { pos: pa, button: PointerButton::Primary, pressed: true, modifiers: mods });
    h.run();
    for k in 1..=4 {
        let t = k as f32 / 4.0;
        let pb = on_paint(h, a.0, a.1).lerp(on_paint(h, b.0, b.1), t);
        h.event(Event::PointerMoved(pb));
        h.run();
    }
    let pb = on_paint(h, b.0, b.1);
    h.event(Event::PointerButton { pos: pb, button: PointerButton::Primary, pressed: false, modifiers: mods });
    h.run();
}

#[test]
fn draws_on_a_frame_and_a_background() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Hero").next().unwrap().click();
    h.run();
    h.get_by_label("Draw").click();
    h.run();
    let px = |h: &Harness<App>, x: usize, y: usize| hero_pens(h).at(x, y);
    let before = hero_pens(&h);

    // A pencil stroke across the top row of the frame (picture 0,0-15,15): one undo step.
    h.get_by_label("Shade 2").click();
    h.run();
    paint_drag(&mut h, (0, 0), (15, 0), false);
    assert!((0..16).all(|x| px(&h, x, 0) == 2), "the stroke covers the row");
    shot(&mut h, "40-paint-stroke");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(hero_pens(&h), before, "undone in one step");

    // Key 4 picks shade 3; a rectangle; a fill inside it; Pick takes a shade back.
    h.key_press(Key::Num4);
    h.get_by_label("Rectangle").click();
    h.run();
    paint_drag(&mut h, (0, 0), (5, 4), false);
    assert_eq!((px(&h, 0, 0), px(&h, 5, 4), px(&h, 5, 0)), (3, 3, 3));
    h.get_by_label("Shade 1").click();
    h.get_by_label("Fill").click();
    h.run();
    let at = on_paint(&h, 2, 2);
    click_at(&mut h, at);
    assert_eq!(px(&h, 2, 2), 1, "filled inside the rectangle");
    assert_eq!(px(&h, 0, 2), 3, "the outline stays");
    h.get_by_label("Pick a shade").click();
    h.run();
    let at = on_paint(&h, 0, 0);
    click_at(&mut h, at);
    assert_eq!(h.state().sprite_ui().unwrap().paint.pen, 3);

    // Select the rectangle and move it 6 right; Ctrl-drag copies it back.
    let rect_px: Vec<u8> = (0..5).flat_map(|y| (0..6).map(move |x| (x, y))).map(|(x, y)| px(&h, x, y)).collect();
    h.get_by_label("Select").click();
    h.run();
    paint_drag(&mut h, (0, 0), (5, 4), false);
    assert_eq!(h.state().sprite_ui().unwrap().paint.sel, Some((0, 0, 6, 5)));
    paint_drag(&mut h, (2, 2), (8, 2), false);
    let moved: Vec<u8> = (0..5).flat_map(|y| (6..12).map(move |x| (x, y))).map(|(x, y)| px(&h, x, y)).collect();
    assert_eq!(moved, rect_px, "moved 6 to the right");
    assert_eq!(px(&h, 0, 0), 0, "the hole it left is shade 0");
    paint_drag(&mut h, (8, 2), (2, 2), true);
    assert_eq!(px(&h, 0, 0), 3, "a Ctrl-drag copied it back");
    assert_eq!(px(&h, 6, 0), 3, "and left the original");
    shot(&mut h, "41-paint-select");

    // Flip and shift act on the selection.
    h.get_by_label("Transform").click();
    h.run();
    h.get_by_label("Flip left-right").click();
    h.run();
    h.get_by_label("Shift down").click();
    h.run();
    assert_eq!(h.state().sprite_ui().unwrap().paint.sel, Some((0, 0, 6, 5)));
    assert_eq!(px(&h, 3, 0), rect_px[2 + 4 * 6], "the bottom row came round to the top, mirrored");
    gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));

    // A background: a line across it.
    h.get_all_by_label("Garden").last().unwrap().click(); // the background, listed after the scene
    h.run();
    assert_eq!(h.state().view(), "background:bg_garden");
    h.get_by_label("Line").click();
    h.run();
    paint_drag(&mut h, (10, 150), (190, 150), false);
    shot(&mut h, "42-paint-background");
    let bg = gc_editor::assets::find(h.state().project(), gc_editor::assets::Kind::Background, "bg_garden").unwrap().v;
    let pens = gc_editor::images::convert_pens(h.state().project(), &bg).unwrap();
    let pen = h.state().background_ui().unwrap().paint.pen;
    assert!((10..=190).all(|x| pens.at(x, 150) == pen), "the line is drawn in shade {pen}");
}

/// Scroll to the one widget with this label and click it.
fn press_label(h: &mut Harness<App>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run();
    h.get_by_label(label).click();
    h.run();
}

#[test]
fn a_question_gets_more_answers_text_goes_to_the_top_and_a_number_is_asked() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    let add = |h: &mut Harness<App>, group: &str, event: &str| {
        h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
        h.run();
        h.get_all_by_label("+ Event").last().unwrap().click();
        h.run();
        h.get_by_label(group).click();
        h.run();
        h.get_by_label(event).click();
        h.run();
    };
    add(&mut h, "Text", "Ask a question");
    let n = talk_script(&h).len();
    let options = |h: &Harness<App>| talk_script(h)[n - 1]["options"].clone();
    assert_eq!(options(&h), json!(["Yes", "No"]));
    assert!(h.query_by_label("Remove").is_none(), "two answers is the fewest");
    press_label(&mut h, "+ Answer");
    press_label(&mut h, "+ Answer");
    assert_eq!(options(&h), json!(["Yes", "No", "Answer 3", "Answer 4"]));
    assert!(h.query_by_label("+ Answer").is_none(), "four is the most");
    // Three or four answers share lines: a long one is too long.
    retype(&mut h, "Answer 4", "Maybe another day");
    assert!(h.query_by_label_contains("13 fit with 4 answers").is_some());
    retype(&mut h, "Answer 4", "Later");
    assert!(h.query_by_label_contains("fit with 4 answers").is_none());
    // B picks answer 4, then answer 2 is removed: B's choice goes with it.
    press_label(&mut h, "B button");
    press_label(&mut h, "picks answer 4");
    assert_eq!(talk_script(&h)[n - 1]["cancel"], 3);
    shot(&mut h, "12-four-answers");
    h.get_all_by_label("Remove").nth(1).unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("Remove").nth(1).unwrap().click();
    h.run();
    assert_eq!(options(&h), json!(["Yes", "Answer 3", "Later"]));
    assert!(talk_script(&h)[n - 1].get("cancel").is_none(), "answer 4 is gone");

    add(&mut h, "Text", "Show text");
    press_label(&mut h, "Where");
    press_label(&mut h, "at the top of the screen");
    assert_eq!(talk_script(&h)[n]["position"], "top");
    assert!(h.query_by_label_contains("at the top").is_some());

    add(&mut h, "Text", "Ask for a number");
    assert_eq!(talk_script(&h)[n + 1]["type"], "text.number");
    assert!(h.query_by_label_contains("(0 to 99)").is_some(), "the summary has its range");
    assert!(h.query_by_label("From").is_some() && h.query_by_label("To").is_some());

    // A button's script: its events go under Do, through its own + Event.
    add(&mut h, "Input", "When a button is pressed");
    assert_eq!(talk_script(&h)[n + 2]["script"], json!([]));
    assert!(h.query_by_label("When a is pressed, from now on:").is_some());
    let k = h.get_all_by_label("+ Event").count();
    let inner = h.get_all_by_label("+ Event").nth(k - 2).unwrap(); // Do's, before the list's
    inner.scroll_to_me();
    h.run();
    h.get_all_by_label("+ Event").nth(k - 2).unwrap().click();
    h.run();
    h.get_by_label("Text").click();
    h.run();
    h.get_by_label("Show text").click();
    h.run();
    assert_eq!(talk_script(&h)[n + 2]["script"][0]["type"], "text.show");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    if let Err(f) = gc_studio::build(&files) {
        panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    }
}

#[test]
fn a_scene_change_fades_and_the_screen_shakes() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    let add = |h: &mut Harness<App>, group: &str, event: &str| {
        h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
        h.run();
        h.get_all_by_label("+ Event").last().unwrap().click();
        h.run();
        h.get_all_by_label(group).last().unwrap().click(); // the menu's, not the form's
        h.run();
        h.get_by_label(event).click();
        h.run();
    };
    let n = talk_script(&h).len();
    add(&mut h, "Scene", "Go to a scene");
    assert_eq!(talk_script(&h)[n]["transition"], "none", "a cut, unless chosen");
    press_label(&mut h, "Transition");
    press_label(&mut h, "Fade through black");
    assert_eq!(talk_script(&h)[n]["transition"], "fade");
    assert!(h.query_by_label_contains(", fading").is_some(), "the summary says so");

    add(&mut h, "Scene", "Shake the screen");
    assert_eq!(talk_script(&h)[n + 1], json!({ "id": talk_script(&h)[n + 1]["id"], "type": "scene.shake", "ticks": 30, "strength": 2 }));
    assert!(h.query_by_label("Shake the screen for 30 ticks").is_some());
    assert!(h.query_by_label("Pixels").is_some());
    shot(&mut h, "13-fade-and-shake");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    if let Err(f) = gc_studio::build(&files) {
        panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    }
}

#[test]
fn a_scripted_move_stops_at_walls_when_ticked() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_all_by_label("Actors").last().unwrap().click(); // the menu's, not the form's
    h.run();
    h.get_by_label("Move to").click();
    h.run();
    let n = talk_script(&h).len() - 1;
    assert_eq!(talk_script(&h)[n]["type"], "actor.move_to");
    assert!(talk_script(&h)[n].get("collide").is_none(), "through walls, unless ticked");
    press_label(&mut h, "Stop at walls");
    assert_eq!(talk_script(&h)[n]["collide"], true);
    assert!(h.query_by_label_contains(", stopping at walls").is_some(), "the summary says so");
    shot(&mut h, "14-stop-at-walls");
    press_label(&mut h, "Stop at walls");
    assert!(talk_script(&h)[n].get("collide").is_none(), "unticked, the key goes");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    if let Err(f) = gc_studio::build(&files) {
        panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    }
}

/// The dark pixels in a scene-pixel rectangle of the canvas, as rendered.
fn dark_on_canvas(h: &mut Harness<App>, (x, y, w, hh): (f32, f32, f32, f32)) -> usize {
    let (a, b) = (on_canvas(h, x, y), on_canvas(h, x + w - 1.0, y + hh - 1.0));
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    let img = h.render().expect("renders");
    let s = img.width() as f32 / 1200.0;
    let mut n = 0;
    for py in (a.y * s) as u32..=(b.y * s) as u32 {
        for px in (a.x * s) as u32..=(b.x * s) as u32 {
            let p = img.get_pixel(px, py);
            n += usize::from(p[0] < 80 && p[1] < 80 && p[2] < 80);
        }
    }
    n
}

#[test]
fn text_is_printed_and_cleared_and_the_scene_shows_it() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    let add = |h: &mut Harness<App>, event: &str| {
        h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
        h.run();
        h.get_all_by_label("+ Event").last().unwrap().click();
        h.run();
        h.get_all_by_label("Text").last().unwrap().click(); // the menu's
        h.run();
        h.get_by_label(event).click();
        h.run();
    };
    // "PRESS START", centred on row 9: cells 11 to 21, pixels 66 to 131, rows 108 to 115.
    let strip = (66.0, 108.0, 66.0, 8.0);
    let before = dark_on_canvas(&mut h, strip);
    let n = talk_script(&h).len();
    add(&mut h, "Print text");
    let id = talk_script(&h)[n]["id"].clone();
    assert_eq!(talk_script(&h)[n], json!({ "id": id, "type": "text.print", "text": "PRESS START", "row": 9 }));
    assert!(h.query_by_label("Print \"PRESS START\" at the middle of row 9").is_some(), "the summary");
    assert!(h.query_by_label_contains("Repeat (forever) Print text, Wait 30, Clear text").is_some(), "the help shows how to blink");
    let after = dark_on_canvas(&mut h, strip);
    assert!(after > before + 40, "the canvas shows the text where it goes: {before} dark pixels, then {after}");
    shot(&mut h, "17-print-text");

    // Not centred: column 0; light ink.
    press_label(&mut h, "Centred");
    assert_eq!(talk_script(&h)[n]["column"], 0);
    assert!(h.query_by_label("Print \"PRESS START\" at column 0, row 9").is_some());
    press_label(&mut h, "Ink");
    press_label(&mut h, "Light (for a dark background)");
    assert_eq!(talk_script(&h)[n]["ink"], "light");
    // Too wide for where it starts: the build's message.
    let wide = "W".repeat(34);
    // The field scrolls as it's typed in: let it settle (retype's run wouldn't).
    let retype = |h: &mut Harness<App>, label: &str, text: &str| {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(10);
        h.get_by_label(label).focus();
        h.run_steps(10);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.get_by_label(label).type_text(text);
        h.run_steps(10);
    };
    retype(&mut h, "Text (one line; {$name} shows a variable's value, {$engine.level} the level)", &wide);
    assert!(h.query_by_label("the text takes 34 columns (a value counts as 6); 33 fit from column 0").is_some());
    retype(&mut h, "Text (one line; {$name} shows a variable's value, {$engine.level} the level)", "TALKS {$talks}");
    // Typed by name, stored by id, and shown by name again.
    assert_eq!(talk_script(&h)[n]["text"], "TALKS {$v_talks}");
    h.key_press(Key::Tab);
    h.run_steps(5);
    assert_eq!(talk_script(&h)[n]["text"], "TALKS {$v_talks}");
    assert!(h.query_all_by_value("TALKS {$talks}").next().is_some());

    add(&mut h, "Clear text");
    assert_eq!(talk_script(&h)[n + 1]["type"], "text.clear");
    assert!(h.query_by_label("Clear the printed text").is_some());
    shot(&mut h, "18-clear-text");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    if let Err(f) = gc_studio::build(&files) {
        panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    }
}

#[test]
fn a_menu_is_made_and_shown_on_the_scene() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    // "> Start" centred on row 7: the widest is "Options", 7, so the menu is 9 wide from
    // column 12: pixels 72-125, rows 84-91.
    let strip = (72.0, 84.0, 42.0, 8.0);
    let before = dark_on_canvas(&mut h, strip);
    let n = talk_script(&h).len();
    h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
    h.run();
    h.get_all_by_label("+ Event").last().unwrap().click();
    h.run();
    h.get_all_by_label("Text").last().unwrap().click();
    h.run();
    h.get_by_label("Menu").click();
    h.run();
    let id = talk_script(&h)[n]["id"].clone();
    assert_eq!(
        talk_script(&h)[n],
        json!({ "id": id, "type": "menu", "options": [{ "text": "Start" }, { "text": "Options" }], "row": 7, "var": "v_answer" })
    );
    assert!(h.query_by_label("Menu [Start / Options] into answer").is_some(), "the summary");
    let after = dark_on_canvas(&mut h, strip);
    assert!(after > before + 40, "the canvas shows the menu where it goes: {before} dark pixels, then {after}");
    shot(&mut h, "19-menu");

    // A third option, only once the old man is met; two columns, two rows apart, wrapping,
    // B picking Options.
    press_label(&mut h, "+ Option");
    assert_eq!(talk_script(&h)[n]["options"][2], json!({ "text": "Option 3" }));
    assert!(h.query_by_label("Menu [Start / Options / Option 3] into answer").is_some());
    h.get_all_by_label("    only if").nth(2).unwrap().scroll_to_me();
    h.run_steps(10);
    h.get_all_by_label("    only if").nth(2).unwrap().focus();
    h.run_steps(10);
    h.get_all_by_label("    only if").nth(2).unwrap().type_text("met_old_man");
    h.run_steps(10);
    assert_eq!(talk_script(&h)[n]["options"][2], json!({ "text": "Option 3", "if": { "var": "v_met" } }));
    assert!(h.query_by_label_contains("Option 3?]").is_some(), "the summary marks it");
    for label in ["Two columns", "Two rows apart", "Wraps round"] {
        press_label(&mut h, label);
    }
    press_label(&mut h, "B button");
    press_label(&mut h, "1 (Options)");
    let m = &talk_script(&h)[n];
    assert_eq!((m["columns"].clone(), m["spacing"].clone(), m["wrap"].clone(), m["cancel"].clone()), (json!(2), json!(2), json!(true), json!(1)));
    shot(&mut h, "20-menu-two-columns");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    if let Err(f) = gc_studio::build(&files) {
        panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    }
}

#[test]
fn level_events_are_made_in_the_window() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, 146.0, 60.0);
    let n = talk_script(&h).len();
    for (i, name) in ["Go to the next level", "Go to a level"].into_iter().enumerate() {
        h.get_all_by_label("+ Event").last().unwrap().scroll_to_me();
        h.run_steps(10);
        h.get_all_by_label("+ Event").last().unwrap().click();
        h.run();
        h.get_all_by_label("Scene").last().unwrap().click();
        h.run();
        h.get_by_label(name).click();
        h.run_steps(10);
        assert_eq!(talk_script(&h).len(), n + i + 1, "{name} added");
    }
    let (a, b) = (talk_script(&h)[n].clone(), talk_script(&h)[n + 1].clone());
    assert_eq!(a, json!({ "id": a["id"], "type": "level.next", "transition": "none" }));
    assert_eq!(b, json!({ "id": b["id"], "type": "level.go", "level": 1, "transition": "none" }));
    assert!(h.query_by_label("Go to the next level").is_some() && h.query_by_label("Go to level 1").is_some(), "the summaries");
    h.get_all_by_label("Transition").last().unwrap().scroll_to_me();
    h.run_steps(10);
    h.get_all_by_label("Transition").last().unwrap().click();
    h.run_steps(10);
    press_label(&mut h, "Fade through black");
    assert_eq!(talk_script(&h)[n + 1]["transition"], "fade");
    assert!(h.query_by_label("Go to level 1, fading").is_some());
    shot(&mut h, "21-level-go");
    // The demo lists no levels: it builds, and the warning says where to list them.
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    let b = gc_studio::build(&files).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.iter().any(|w| w.message.contains("level.next: the game has no levels yet (Game settings, Levels)")), "{:?}", b.warnings);
}

#[test]
fn a_title_card_and_levels_are_made_placed_and_drawn() {
    let mut h = harness();
    h.run_steps(10);
    // A title card, where the game starts.
    h.get_by_label("+ Scene").click();
    h.run_steps(10);
    h.get_by_label("Title card").click();
    h.run_steps(10);
    shot(&mut h, "22-new-title-card");
    h.get_by_label("Create").click();
    h.run_steps(10);
    let p = h.state().project().clone();
    let title = scene_by_id(&p, "sc_1").expect("made").scene;
    assert_eq!((title["type"].as_str(), title["name"].as_str()), (Some("pointclick"), Some("Title")), "named for its kind");
    assert_ne!(title["background"], gc_editor::model::ROOM_LEFT, "a card isn't given the turned room");
    assert_eq!(title["scripts"]["init"][0], serde_json::json!({ "id": title["scripts"]["init"][0]["id"], "type": "text.print", "text": "DEMO", "row": 3 }), "the game's name");
    assert_eq!(title["scripts"]["init"][1]["type"], "input.attach");
    assert_eq!(gc_editor::model::project_json(&p)["start"]["scene"], "sc_1", "the game starts there");

    // Two levels in Game settings, then the second moved up.
    h.get_by_label("Game settings").click();
    h.run_steps(10);
    for _ in 0..2 {
        h.get_by_label("+ Level").scroll_to_me();
        h.run_steps(10);
        h.get_by_label("+ Level").click();
        h.run_steps(10);
    }
    let levels = |h: &Harness<App>| gc_editor::model::levels(h.state().project()).iter().map(|l| l["scene"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let first = levels(&h);
    assert_eq!(first.len(), 2);
    assert!(!first.contains(&"sc_1".to_owned()), "not the title: {first:?}");
    h.get_all_by_label("Up").nth(1).unwrap().click();
    h.run_steps(10);
    assert_eq!(levels(&h), [first[1].clone(), first[0].clone()], "Up moves the second first");
    // Dragging the first level's handle onto the second row puts it back.
    let from = h.get_all_by_label("Move this level").next().unwrap().rect().center();
    let to = h.get_by_label("Level 2").rect().center();
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(4);
    for k in 1..=8 {
        h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 8.0)));
        h.run_steps(2);
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(10);
    assert_eq!(levels(&h), first, "dragged back");
    h.get_all_by_label("Up").nth(1).unwrap().click();
    h.run_steps(10);
    shot(&mut h, "23-levels");

    // The level in the Room is marked there; clicking it shows where it begins.
    let k = levels(&h).iter().position(|s| s == "sc_room").expect("a level in the Room");
    let l = gc_editor::model::levels(h.state().project())[k].clone();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run_steps(10);
    let (x, y) = (l["x"].as_i64().unwrap() as f32, l["y"].as_i64().unwrap() as f32);
    click(&mut h, x, y - 3.0);
    assert!(h.query_by_label(&format!("Level {}", k + 1)).is_some(), "the level's panel");
    press(&mut h, x, y - 3.0, true);
    let pos = on_canvas(&h, x + 16.0, y - 3.0);
    h.event(Event::PointerMoved(pos));
    h.run_steps(10);
    press(&mut h, x + 16.0, y - 3.0, false);
    assert_eq!(gc_editor::model::levels(h.state().project())[k]["x"].as_i64().unwrap(), x as i64 + 16, "dragged");
    shot(&mut h, "24-level-on-its-scene");

    h.get_by_label("World").click();
    h.run_steps(10);
    shot(&mut h, "25-world-levels");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    let b = gc_studio::build(&files).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
}

/// Picks a ready-made piece from the scene's "Add to the scene" menu; one the scene already
/// has is greyed, and the menu is then closed with Escape.
fn kit(h: &mut Harness<App>, name: &str) {
    h.get_by_label("Add to the scene").scroll_to_me();
    h.run_steps(10);
    h.get_by_label("Add to the scene").click();
    h.run_steps(10);
    // The menu's row is the last of that name (a sprite in the list may share it).
    h.get_all_by_label(name).last().unwrap().click();
    h.run_steps(10);
    if egui::Popup::is_any_open(&h.ctx) {
        h.key_press(Key::Escape);
        h.run_steps(10);
    }
}

/// Whether the scene's "Add to the scene" menu offers a piece.
fn has_kit(h: &mut Harness<App>, name: &str) -> bool {
    let before = h.query_all_by_label(name).count();
    h.get_by_label("Add to the scene").scroll_to_me();
    h.run_steps(10);
    h.get_by_label("Add to the scene").click();
    h.run_steps(10);
    let has = h.query_all_by_label(name).count() > before;
    h.key_press(Key::Escape);
    h.run_steps(10);
    has
}

#[test]
fn a_pause_menu_is_added_to_a_scene() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    // Where the menu would print: row 4, "> Quit to title" centred (columns 9-23).
    let strip = (54.0, 48.0, 90.0, 8.0);
    let before = dark_on_canvas(&mut h, strip);
    kit(&mut h, "Pause menu");
    assert_eq!(dark_on_canvas(&mut h, strip), before, "a pause menu shows only while paused, not on the canvas");
    let init = scene_by_id(h.state().project(), "sc_room").unwrap().scene["scripts"]["init"].clone();
    let attach = init.as_array().unwrap().last().unwrap().clone();
    assert_eq!((attach["type"].as_str(), attach["button"].as_str()), (Some("input.attach"), Some("pause")));
    let menu = &attach["script"][0];
    assert_eq!((menu["pause"].clone(), menu["options"].clone()), (json!(true), json!([{ "text": "Resume" }, { "text": "Quit to title" }])), "no levels: no Restart");
    let quit = &attach["script"][1]["then"][0];
    assert_eq!((quit["scene"].as_str(), quit["x"].as_i64(), quit["y"].as_i64()), (Some("sc_room"), Some(45), Some(86)), "to the start, where the game starts");
    assert!(h.query_by_label("When pause is pressed, from now on:").is_some(), "in On entering the scene");
    kit(&mut h, "Pause menu");
    assert_eq!(scene_by_id(h.state().project(), "sc_room").unwrap().scene["scripts"]["init"], init, "one is enough: the button is off");
    shot(&mut h, "26-pause-menu");
    let files = gc_studio::MemFiles(h.state().project().files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect());
    let b = gc_studio::build(&files).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
}

#[test]
fn lives_are_added_to_a_scene() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    kit(&mut h, "Lives");
    let p = h.state().project().clone();
    let pj = gc_editor::model::project_json(&p);
    let (id, lives) = pj["variables"].as_object().unwrap().iter().find(|(_, v)| v["name"] == "lives").expect("a lives variable");
    assert_eq!((lives["kind"].as_str(), lives["initial"].as_i64()), (Some("number"), Some(3)));
    let room = scene_by_id(&p, "sc_room").unwrap().scene;
    assert_eq!(room["scripts"]["init"][0]["text"], format!("LIVES {{${id}}}"), "printed first as the scene starts");
    let hit = &room["scripts"]["playerHit"][0];
    assert_eq!(hit["type"], "control.call");
    let lose = gc_editor::model::custom_scripts(&p).into_iter().find(|s| s.name() == gc_editor::template::LOSE_A_LIFE).expect("Lose a life");
    assert_eq!(hit["script"], lose.id(), "a hit calls Lose a life");
    let over = gc_editor::model::scenes(&p).into_iter().find(|s| s.name() == "Game over").expect("a Game over card");
    assert!(lose.value["script"].to_string().contains(&format!("\"scene\":\"{}\"", over.id())), "at none: the card");
    // Once is enough: the button is off.
    kit(&mut h, "Lives");
    assert_eq!(scene_by_id(h.state().project(), "sc_room").unwrap().scene, room);
    shot(&mut h, "27-lives");
    // The Game over card is in the scene list, and the game builds without warnings.
    assert!(h.query_by_label("Game over").is_some());
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    // Undo takes it all back.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert!(gc_editor::model::scenes(h.state().project()).iter().all(|s| s.name() != "Game over"));
    assert!(scene_by_id(h.state().project(), "sc_room").unwrap().scene["scripts"]["playerHit"].is_null());
}

#[test]
fn a_walk_around_scene_gets_a_sword_enemies_keys_doors_and_hearts() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let room = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let actors = |h: &Harness<App>| -> Vec<String> {
        let mut n: Vec<String> = room(h)["actors"].as_object().map_or(vec![], |o| o.values().map(|v| v["name"].as_str().unwrap_or("").to_owned()).collect());
        n.sort();
        n
    };
    assert!(!has_kit(&mut h, "Pit") && has_kit(&mut h, "Sword"), "a walk-around scene's pieces");
    let before = actors(&h).len();
    for b in ["Character", "Door", "Sword", "Enemy", "Enemy", "Key", "Locked door", "Heart"] {
        kit(&mut h, b);
    }
    assert_eq!(actors(&h).len(), before + 6, "a character, two enemies, a key, a locked door and a heart");
    let doors: Vec<String> = room(&h)["triggers"].as_object().unwrap().values().map(|t| t["name"].as_str().unwrap_or("").to_owned()).collect();
    assert!(doors.contains(&"Door to Garden".to_owned()), "a plain door to the other scene: {doors:?}");
    let names = actors(&h);
    for n in ["Enemy", "Enemy 2", "Key", "Locked door", "Heart"] {
        assert!(names.contains(&n.to_owned()), "{n} in {names:?}");
    }
    assert_eq!(room(&h)["playerHitBy"], serde_json::json!(["2"]));
    let init = room(&h)["scripts"]["init"].to_string();
    assert!(init.contains("input.attach") && init.contains("LIVES") && init.contains("KEYS"), "{init}");
    // One sword is enough: the button is off.
    let before = room(&h);
    kit(&mut h, "Sword");
    assert_eq!(room(&h)["scripts"], before["scripts"]);
    shot(&mut h, "topdown-kit");
    assert!(gc_studio::build(&h.state().project().mem_files()).is_ok(), "it builds");
}

#[test]
fn an_adventure_room_gets_hazards_energy_and_its_name() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let room = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("Platformer: the player runs, jumps with A and climbs").click();
    h.run();
    for b in ["Hazard", "Hazard", "Energy"] {
        kit(&mut h, b);
    }
    let mut names: Vec<String> = room(&h)["triggers"].as_object().unwrap().values().map(|t| t["name"].as_str().unwrap_or("").to_owned()).collect();
    names.sort();
    assert_eq!(names, ["Door to the garden", "Hazard", "Hazard 2"]);
    assert!(room(&h)["scripts"]["playerHit"].to_string().contains("control.call"), "a hit takes energy");
    let pj = gc_editor::model::project_json(h.state().project());
    assert_eq!(pj["variables"].as_object().unwrap().values().filter(|v| v["name"] == "energy").count(), 1);
    // A game has lives or energy: Lives does nothing now.
    let before = room(&h);
    kit(&mut h, "Lives");
    assert_eq!(room(&h)["scripts"], before["scripts"], "no lives beside the energy");

    // The room's name, shown at the bottom, then not.
    h.get_by_label("Show its name at the bottom").click();
    h.run();
    assert_eq!(room(&h)["showName"], true);
    h.get_by_label("Show its name at the bottom").click();
    h.run();
    assert!(room(&h).get("showName").is_none(), "left out again");
}

#[test]
fn a_platformer_gets_a_pit_checkpoint_coins_and_a_stompable_platform() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let room = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    let names = |h: &Harness<App>, what: &str| -> Vec<String> {
        let mut n: Vec<String> = room(h)[what].as_object().map_or(vec![], |o| o.values().map(|v| v["name"].as_str().unwrap_or("").to_owned()).collect());
        n.sort();
        n
    };
    assert!(!has_kit(&mut h, "Pit"), "only a platformer has a pit");
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("Platformer: the player runs, jumps with A and climbs").click();
    h.run();
    for b in ["Pit", "Checkpoint", "Coin", "Coin"] {
        kit(&mut h, b);
    }
    assert_eq!(names(&h, "triggers"), ["Checkpoint", "Door to the garden", "Pit"]);
    let coins = room(&h)["collectables"].as_object().cloned().unwrap_or_default();
    let kinds = h.state().project().read_json("project.json").unwrap()["collectables"].clone();
    assert_eq!(coins.len(), 2, "two coins placed: collectables");
    assert!(coins.values().all(|c| kinds[c["kind"].as_str().unwrap()]["name"] == "Coin"), "of one kind, Coin");
    assert_eq!(kinds.as_object().unwrap().len(), 1);
    let init = room(&h)["scripts"]["init"].to_string();
    assert_eq!(init.matches("COINS").count(), 1, "the count printed once as the scene starts");
    assert_eq!(init.matches("\"prop\":\"x\"").count(), 1, "the respawn point set once, for the pit and checkpoint both");
    // One pit is enough: the button is off.
    let before = room(&h);
    kit(&mut h, "Pit");
    assert_eq!(room(&h)["triggers"], before["triggers"]);
    shot(&mut h, "platformer-kit");

    // The old man: stomped on, a moving platform, and a duplicate of him.
    click(&mut h, 146.0, 60.0);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Actor("a_old_man".into())));
    h.get_by_label("Stomped on: landing on it defeats it").click();
    h.run();
    assert_eq!(room(&h)["actors"]["a_old_man"]["stompable"], true);
    assert!(h.query_by_label("When stomped on").is_some(), "its script slot");
    h.get_by_label("Moves").click();
    h.run();
    h.get_by_label("Moving platform: back and forth, carrying the player").click();
    h.run();
    assert_eq!(room(&h)["actors"]["a_old_man"]["movement"]["type"], "platform");
    h.get_by_label("Duplicate").scroll_to_me(); // below the fold of the actor's inspector
    h.run_steps(10);
    h.get_by_label("Duplicate").click();
    h.run();
    let Some(Sel::Actor(copy)) = h.state().scene_ui().unwrap().sel.clone() else { panic!("the copy is selected") };
    let (a, c) = (&room(&h)["actors"]["a_old_man"], &room(&h)["actors"][&copy]);
    assert_ne!(copy, "a_old_man");
    assert_eq!((c["x"].as_i64(), &c["movement"], &c["stompable"]), (Some(a["x"].as_i64().unwrap() + 16), &a["movement"], &a["stompable"]));
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
}

#[test]
fn the_script_trace_lists_events_as_they_start() {
    // Under the open BIOS, where the game starts in Play's first frame: the trace must be on
    // by then, or a restart misses the room's On entering.
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| {
        let mut a = App::new(Some(example()));
        a.without_dumps();
        a
    });
    h.run();
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    h.get_by_label("Script trace").click();
    h.step();
    assert!(h.state().console().unwrap().trace.as_ref().unwrap().on, "on while open");
    // Again from the start, the trace open: the room's On entering the scene, by name.
    h.get_by_label("Stop").click();
    h.run();
    h.get_by_label("Play").click();
    for _ in 0..40 {
        h.step();
    }
    let t = h.state().console().unwrap().trace.clone().unwrap();
    assert!(!t.log.is_empty());
    assert!(h.query_by_label("visits += 1").is_some(), "{:?}", t.log);
    shot(&mut h, "7c-script-trace");
    // Closed, it stops.
    h.get_by_label("Script trace").click();
    h.step();
    assert!(!h.state().console().unwrap().trace.as_ref().unwrap().on);
    h.step();
    assert!(h.state().console().unwrap().sys.breakpoints().is_empty(), "the breakpoint goes");
}

#[test]
fn a_build_problem_says_where_it_is_and_goes_there() {
    // The old man's fourth event, an If, moves an actor that isn't there in its second.
    let dir = std::env::temp_dir().join(format!("gcstudio-ui-problem-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = gc_editor::project::read_folder(&example()).unwrap();
    let mut room: Value = p.read_json("scenes/room.json").unwrap();
    room["actors"]["a_old_man"]["scripts"]["interact"][3]["then"][1]["actor"] = "a_nobody".into();
    p = p.with_json("scenes/room.json", &room);
    gc_editor::project::save_to_folder(&dir, &p, None).unwrap();
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir.clone())));
    // Built in the background: the status bar counts the problem, and opens the panel.
    for _ in 0..40 {
        h.run_steps(5);
        std::thread::sleep(std::time::Duration::from_millis(50));
        if h.query_by_label("1 problem").is_some() {
            break;
        }
    }
    assert!(!h.state().problems_open(), "the panel waits to be asked for");
    h.get_by_label("1 problem").click();
    h.run();
    assert!(h.query_by_label_contains("Room › Old man › when talked to › event 4").is_some());
    assert!(h.query_by_label(": \"a_nobody\" doesn't exist").is_some());
    shot(&mut h, "problem-link");
    h.get_by_label_contains("Room › Old man › when talked to › event 4 (If answer == 0) › then › event 2 (").click();
    h.run_steps(5);
    assert_eq!(h.state().view(), "scene:sc_room");
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Actor("a_old_man".into())));
    // The If is open, showing its events, the broken one among them.
    assert!(h.query_by_label_contains("\"Very well.\"").is_some());
    shot(&mut h, "problem-there");
    let _ = std::fs::remove_dir_all(&dir);
}
