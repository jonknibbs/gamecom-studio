//! Objects in the editor (phase 16, milestone 6): one made, given, asked about in an
//! expression and used through its Use table with the editor's operations, then built and
//! played; placed, used and listed in the window (the canvas, its inspector, the sidebar,
//! the world view and Game settings' Inventory); and a build problem in a Use script found.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::events::{self, insert, new_event, summary};
use gc_editor::expr::{Place, Scope, parse};
use gc_editor::model::{add_global, project_json, update_var};
use gc_editor::objects;
use gc_editor::play::{BiosChoice, Console, watch_list};
use gc_editor::project::Project;
use gc_editor::scene::Sel;
use gc_editor::template::blank_project;
use serde_json::{Value, json};

use crate::RENDER;

/// Add an event of kind `ty` at the end of `list` in `file`, with fields set by `f`.
fn add(p: &mut Project, file: &str, list: &str, at: &Place, ty: &str, f: impl FnOnce(&mut Value, &Scope)) -> Value {
    let scope = Scope::new(p, at);
    let mut e = new_event(p, ty, &scope);
    f(&mut e, &scope);
    *p = insert(p, file, list, None, e.clone());
    e
}

#[test]
fn an_object_made_with_the_editor_is_given_asked_about_and_used() {
    let p = blank_project("Key");
    let (p, used) = add_global(&p, false);
    let p = update_var(&p, &used, |v| v["name"] = "used".into());
    let (p, held) = add_global(&p, false);
    let p = update_var(&p, &held, |v| v["name"] = "held".into());
    let (p, key) = objects::add(&p, "sc_start", 40, 120);
    let mut p = objects::update(&p, &key, |o| {
        o["name"] = "Key".into();
        o["uses"] = json!([{ "on": "anywhere", "then": "take" }]);
    });
    // Its use: used = 7.
    let anywhere = Place::default();
    add(&mut p, "project.json", &format!("/objects/{key}/uses/0/script"), &anywhere, "var.set", |e, _| {
        e["var"] = used.clone().into();
        e["value"] = 7.into();
    });
    // The start: given the key, held = key.carried, then the key used.
    let at = Place { scene: Some("sc_start".into()), ..Default::default() };
    let init = "/scripts/init";
    let give = add(&mut p, "scenes/start.json", init, &at, "object.carry", |_, _| {});
    assert_eq!(give["object"], key.as_str(), "the game's first object, to start with");
    add(&mut p, "scenes/start.json", init, &at, "var.set", |e, s| {
        e["var"] = held.clone().into();
        e["value"] = parse("key.carried", s).unwrap();
    });
    let used_ev = add(&mut p, "scenes/start.json", init, &at, "object.use", |e, _| e["object"] = key.clone().into());
    let scope = Scope::new(&p, &at);
    assert_eq!(summary(&give, &scope, &p), "Give the player Key");
    assert_eq!(summary(&used_ev, &scope, &p), "Use Key");
    assert_eq!(summary(&new_event(&p, "object.drop", &scope), &scope, &p), "Put the object picked in the inventory down where the player stands");

    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
    c.watch = watch_list(&b.map, &p);
    while !c.launched() {
        c.launch_step();
    }
    for _ in 0..120 {
        c.frame();
    }
    let word = |c: &Console, id: &str| c.read(&c.watch.iter().find(|w| w.id == id).unwrap().clone());
    assert_eq!(word(&c, &held), 1, "key.carried, once given");
    assert_eq!(word(&c, &used), 7, "its Use table's entry ran");
}

#[test]
fn a_problem_in_a_use_script_is_found() {
    let p = blank_project("Key");
    let (p, key) = objects::add(&p, "sc_start", 40, 120);
    let p = objects::update(&p, &key, |o| o["uses"] = json!([{ "on": "anywhere", "script": [{ "id": "e_9", "type": "var.set", "var": "", "value": 1 }] }]));
    let l = events::locate(&p, "project.json", &format!("objects.{key}.uses[0].script[0].var: \"\" doesn't exist")).unwrap();
    assert_eq!(l.place, "object Object 1 › used on anywhere › event 1 ((choose) = 1)");
    assert_eq!((l.scene.as_deref(), l.owner), (Some("sc_start"), Some(("objects".to_owned(), key.clone()))));
    assert_eq!(l.events, ["e_9"]);
    // The Use script's slot is one of the project's, for renames and Find.
    assert!(events::slots(&p).iter().any(|s| s.file == "project.json" && s.list == format!("/objects/{key}/uses/0/script")));
}

fn harness() -> Harness<'static, App> {
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(demo)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-objects-{name}.png")));
    }
}

/// Click at scene pixel x, y.
fn click(h: &mut Harness<App>, x: f32, y: f32) {
    let (r, z) = h.state().scene_ui().and_then(|s| s.canvas).expect("the canvas is showing");
    let pos: Pos2 = r.min + egui::vec2((x + 0.5) * z, (y + 0.5) * z);
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

#[test]
fn an_object_is_placed_used_listed_and_deleted_in_the_window() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let all = |h: &Harness<App>| objects::all(h.state().project());
    assert!(all(&h).is_empty());
    h.get_all_by_label("New object").next().unwrap().click();
    h.run();
    let (id, o) = all(&h).pop().expect("one made");
    assert_eq!((o["name"].as_str(), o["scene"].as_str()), (Some("Object 1"), Some("sc_room")));
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Object(id.clone())));
    assert!(h.query_by_label("The player picks it up").is_some(), "its inspector");

    // A use: on the room's first actor, used up.
    h.get_by_label("+ Use").click();
    h.run();
    assert_eq!(objects::get(h.state().project(), &id).unwrap()["uses"][0]["on"], json!({ "actor": "a_old_man" }));
    h.get_by_label("Then").click();
    h.run();
    h.get_by_label("it's used up").click();
    h.run();
    assert_eq!(objects::get(h.state().project(), &id).unwrap()["uses"][0]["then"], "take");
    shot(&mut h, "inspector");

    // Clicked away from, then on again.
    let (x, y) = (o["x"].as_f64().unwrap() as f32, o["y"].as_f64().unwrap() as f32);
    click(&mut h, 4.0, 150.0);
    assert_ne!(h.state().scene_ui().unwrap().sel, Some(Sel::Object(id.clone())));
    click(&mut h, x, y - 2.0);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Object(id.clone())), "its sprite on the canvas");

    // In the sidebar's Objects, in the world view, and Game settings' Inventory.
    h.get_by_label("Object 1, starts in Room").click();
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Object(id.clone())));
    h.get_by_label("World").click();
    h.run();
    shot(&mut h, "world");
    h.get_by_label("Game settings").click();
    h.run();
    h.get_by_label("Two columns").scroll_to_me();
    h.run();
    h.get_by_label("Two columns").click();
    h.run();
    assert_eq!(project_json(h.state().project())["inventory"]["columns"], 2);

    // Deleted with the Delete key, and back with Undo.
    h.get_by_label("Object 1, starts in Room").click();
    h.run();
    h.key_press(Key::Delete);
    h.run();
    assert!(all(&h).is_empty());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(all(&h).len(), 1, "undone");
}

#[test]
fn an_object_can_start_nowhere_in_the_window() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    h.get_all_by_label("New object").next().unwrap().click();
    h.run();
    let (id, o) = objects::all(h.state().project()).pop().expect("one made");
    let (x, y) = (o["x"].as_f64().unwrap() as f32, o["y"].as_f64().unwrap() as f32);

    // Starts in: Nowhere. Off the canvas, its place gone from the inspector, listed so.
    h.get_by_label("Starts in").click();
    h.run();
    h.get_by_label(objects::NOWHERE_LABEL).click();
    h.run();
    assert_eq!(objects::get(h.state().project(), &id).unwrap()["scene"], objects::NOWHERE);
    assert!(h.query_by_label("Nothing shows it until something gives it to the player.").is_some());
    assert!(objects::in_scene(h.state().project(), "sc_room").is_empty());
    click(&mut h, 4.0, 150.0);
    click(&mut h, x, y - 2.0);
    assert_ne!(h.state().scene_ui().unwrap().sel, Some(Sel::Object(id.clone())), "not on the canvas");
    h.get_by_label("Object 1, starts in nowhere (something gives it)").click();
    h.run();
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Object(id.clone())), "opened from the sidebar in the scene open");
    shot(&mut h, "nowhere");
    let b = gc_studio::build(&h.state().project().mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.warnings.is_empty(), "it can't be picked up, so nothing needs to give it: {:?}", b.warnings);

    // Back in the room: somewhere free in it.
    h.get_by_label("Starts in").click();
    h.run();
    h.get_all_by_label("Room").last().unwrap().click();
    h.run();
    let o = objects::get(h.state().project(), &id).unwrap();
    assert_eq!(o["scene"], "sc_room");
    assert_eq!(objects::in_scene(h.state().project(), "sc_room").len(), 1);
}
