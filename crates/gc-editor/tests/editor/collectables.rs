//! Collectables in the editor (phase 16, milestone 8): kinds made, placed, counted in an
//! expression and in text, tested and reset with the editor's operations, then built and
//! played; placed, changed, listed and deleted in the window (the canvas, its inspector, the
//! scene list, the world view and Game settings); and a build problem in an On collect script
//! found.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::collectables;
use gc_editor::events::{self, insert, new_event, summary};
use gc_editor::expr::{Place, Scope, parse, text_ids};
use gc_editor::model::{add_global, project_json, scene_by_id, update_var};
use gc_editor::play::{BiosChoice, Console, watch_list};
use gc_editor::project::Project;
use gc_editor::scene::Sel;
use gc_editor::template::blank_project;
use serde_json::Value;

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
fn collectables_made_with_the_editor_are_counted_tested_and_reset() {
    let p = blank_project("Gems");
    let mut vars = vec![];
    let mut p = p;
    for name in ["left", "all", "after", "score"] {
        let (q, v) = add_global(&p, false);
        p = update_var(&q, &v, |x| x["name"] = name.into());
        vars.push(v);
    }
    let [left, all, after, score] = [&vars[0], &vars[1], &vars[2], &vars[3]].map(String::clone);
    // Two gems: one at the player's start (taken at once), one out of reach.
    let (p, gem) = collectables::add_kind(&p, "Gem");
    let start = project_json(&p)["start"].clone();
    let (sx, sy) = (start["x"].as_i64().unwrap(), start["y"].as_i64().unwrap());
    let (p, _) = collectables::place(&p, "sc_start", &gem, sx, sy);
    let (mut p, _) = collectables::place(&p, "sc_start", &gem, 24, 24);
    // On collect: score += 5.
    add(&mut p, "project.json", &format!("/collectables/{gem}/script"), &Place::default(), "var.add", |e, _| {
        e["var"] = score.clone().into();
        e["value"] = 5.into();
    });
    // The start: wait, left = gem.left, If all collected in this scene (no), reset, after = gem.taken.
    let at = Place { scene: Some("sc_start".into()), ..Default::default() };
    let init = "/scripts/init";
    add(&mut p, "scenes/start.json", init, &at, "control.wait", |e, _| e["ticks"] = 20.into());
    add(&mut p, "scenes/start.json", init, &at, "text.print", |e, s| {
        e["text"] = text_ids("Gems {$Gem}/{$gem.total}", s).into();
        e["row"] = 0.into();
    });
    add(&mut p, "scenes/start.json", init, &at, "var.set", |e, s| {
        e["var"] = left.clone().into();
        e["value"] = parse("gem.left", s).unwrap();
    });
    let test = add(&mut p, "scenes/start.json", init, &at, "collectable.if_all", |_, _| {});
    assert_eq!(test["kind"], gem.as_str(), "the game's first kind, to start with");
    let tid = test["id"].as_str().unwrap().to_owned();
    let path = |p: &Project| {
        let root = p.read_json("scenes/start.json").unwrap();
        events::find(&root, &tid).unwrap()
    };
    let then = format!("{}/then", path(&p));
    add(&mut p, "scenes/start.json", &then, &at, "var.set", |e, _| {
        e["var"] = all.clone().into();
        e["value"] = 1.into();
    });
    let reset = add(&mut p, "scenes/start.json", init, &at, "collectable.reset", |_, _| {});
    add(&mut p, "scenes/start.json", init, &at, "var.set", |e, s| {
        e["var"] = after.clone().into();
        e["value"] = parse("gem.taken", s).unwrap();
    });
    let scope = Scope::new(&p, &at);
    let root = p.read_json("scenes/start.json").unwrap();
    let test = root.pointer(&path(&p)).unwrap().clone();
    assert_eq!(summary(&test, &scope, &p), "If every Gem in this scene is collected");
    assert_eq!(summary(&reset, &scope, &p), "Put every collectable back, none collected");

    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
    c.watch = watch_list(&b.map, &p);
    while !c.launched() {
        c.launch_step();
    }
    for _ in 0..120 {
        c.frame();
    }
    let word = |c: &Console, id: &str| c.read(&c.watch.iter().find(|w| w.id == id).unwrap().clone());
    assert_eq!(word(&c, &score), 5, "On collect ran, once");
    assert_eq!(word(&c, &left), 1, "one of two left");
    assert_eq!(word(&c, &all), 0, "not all of them");
    assert_eq!(word(&c, &after), 0, "reset: none taken");
}

#[test]
fn a_problem_in_an_on_collect_script_is_found() {
    let p = blank_project("Gems");
    let (p, gem) = collectables::add_kind(&p, "Gem");
    let (mut p, placed) = collectables::place(&p, "sc_start", &gem, 40, 40);
    let e = add(&mut p, "project.json", &format!("/collectables/{gem}/script"), &Place::default(), "var.set", |e, _| e["var"] = "v_nobody".into());
    let f = gc_studio::build(&p.mem_files()).err().expect("v_nobody doesn't exist");
    let d = f.errors.iter().find(|d| d.file == "project.json").expect("in project.json");
    let l = events::locate(&p, &d.file, &d.message).expect("located");
    assert!(l.place.starts_with("collectable Gem › on collect › event 1"), "{}", l.place);
    assert_eq!((l.scene.as_deref(), l.owner), (Some("sc_start"), Some(("collectables".to_owned(), placed))), "opened on one placed");
    assert_eq!(l.events, [e["id"].as_str().unwrap()]);
    assert!(events::slots(&p).iter().any(|s| s.file == "project.json" && s.list == format!("/collectables/{gem}/script")));
}

fn harness() -> Harness<'static, App> {
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(demo)))
}

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-collectables-{name}.png")));
    }
}

/// The book's picture `name` (`site/src/guide/collectables.md`), once the game is built so
/// the status bar reads the same in every run: written to site/src/images with
/// `GCS_SITE_SHOTS=1`, else to the temp folder.
fn site_shot(h: &mut Harness<App>, name: &str) {
    for _ in 0..300 {
        if h.state().up_to_date() {
            break;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    let path = if std::env::var_os("GCS_SITE_SHOTS").is_some() {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../site/src/images/{name}.png"))
    } else {
        std::env::temp_dir().join(format!("gcstudio-{name}.png"))
    };
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        img.save(path).unwrap();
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
fn collectables_are_placed_changed_listed_and_deleted_in_the_window() {
    let mut h = harness();
    h.run();
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    let room = |h: &Harness<App>| scene_by_id(h.state().project(), "sc_room").unwrap().scene;
    assert!(collectables::kinds(h.state().project()).is_empty());

    // The first: a new kind, Coin, made for it; selected, its inspector beside.
    h.get_all_by_label("New collectable").next().unwrap().click();
    h.run();
    let kinds = collectables::kinds(h.state().project());
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0].1["name"], "Coin");
    let (id, c) = collectables::placed(&room(&h)).pop().expect("one placed");
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Collectable(id.clone())));
    assert!(h.query_by_label("Comes back each time its scene starts").is_some(), "its kind's settings");

    // Another: the same kind. Then the second's kind: a new one, Gem.
    h.get_all_by_label("New collectable").next().unwrap().click();
    h.run();
    assert_eq!(collectables::total(h.state().project(), &kinds[0].0), 2);
    h.get_by_label("Kind").click();
    h.run();
    h.get_by_label("New kind: Gem").click();
    h.run();
    let line = collectables::count_line(h.state().project(), &room(&h));
    assert_eq!(line.as_deref(), Some("1 Coin, 1 Gem"));
    site_shot(&mut h, "collectables-01-inspector");
    // The Gem comes back.
    h.get_by_label("Comes back each time its scene starts").click();
    h.run();
    let gem = collectables::kinds(h.state().project()).into_iter().find(|k| k.1["name"] == "Gem").unwrap();
    assert!(collectables::comes_back(&gem.1));
    shot(&mut h, "inspector");

    // Clicked away from, then on again.
    let (x, y) = (c["x"].as_f64().unwrap() as f32, c["y"].as_f64().unwrap() as f32);
    click(&mut h, 4.0, 150.0);
    assert_ne!(h.state().scene_ui().unwrap().sel, Some(Sel::Collectable(id.clone())));
    click(&mut h, x, y - 2.0);
    assert_eq!(h.state().scene_ui().unwrap().sel, Some(Sel::Collectable(id.clone())), "its sprite on the canvas");

    // Counted in the world view, and listed in Game settings.
    h.get_by_label("World").click();
    h.run();
    shot(&mut h, "world");
    h.get_by_label("Game settings").click();
    h.run();
    h.get_by_label("Gem (1 placed)").scroll_to_me();
    h.run();
    assert!(h.query_by_label("Coin (1 placed)").is_some());
    shot(&mut h, "settings");

    // Deleted with the Delete key, and back with Undo.
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    click(&mut h, x, y - 2.0);
    h.key_press(Key::Delete);
    h.run();
    assert!(collectables::get(&room(&h), &id).is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert!(collectables::get(&room(&h), &id).is_some(), "undone");
}
