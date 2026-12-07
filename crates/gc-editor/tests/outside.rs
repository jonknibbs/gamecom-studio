//! Pictures drawn in other programs, in the real editor window (egui_kittest), on a copy of
//! the demo in the temp folder: the Hero's PNG saved by another program reloads (the
//! project stays saved, Undo takes it back), Open in another program asks the system to
//! open it; an Aseprite sprite opens in Aseprite, reloads when Aseprite saves it, and is
//! made a studio sprite. Another saves a scene's JSON elsewhere: it reloads (a half-saved
//! file doesn't). Screenshots go to the temp folder as `gcstudio-outside-*.png`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::assets::{self, Kind};
use gc_editor::outside::Launch;
use gc_studio::aseprite::write::{CelSpec, file};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() {
            copy_dir(&a, &b);
        } else {
            std::fs::copy(&a, &b).unwrap();
        }
    }
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-outside-{name}.png")));
    }
}

fn click(h: &mut Harness<App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

/// An 8x8 Aseprite file of two frames: a block of black at x, then at x + 2.
fn bat(x: i16) -> Vec<u8> {
    let cels = (0..2).map(|i| vec![Some(CelSpec::Image(x + 2 * i, 2, 3, 3, vec![[0, 0, 0, 255]; 9]))]).collect::<Vec<_>>();
    file(8, 8, &[("art", true)], &cels, &[])
}

/// Step until `done`, at most 5 seconds (the watching thread looks twice a second).
fn until(h: &mut Harness<App>, done: impl Fn(&App) -> bool) {
    for _ in 0..50 {
        if done(h.state()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        h.step();
    }
    assert!(done(h.state()), "it didn't happen: {}", h.state().note());
}

#[test]
fn pictures_saved_in_other_programs_reload() {
    let dir: PathBuf = std::env::temp_dir().join(format!("gcstudio-outside-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo"), &dir);
    // An Aseprite sprite, the bat.
    {
        let p = gc_editor::project::read_folder(&dir).unwrap();
        let (q, _) = assets::import_sprite(&p, "bat.aseprite", &bat(0), (0, 0), &serde_json::Value::Null).unwrap();
        gc_editor::project::save_to_folder(&dir, &q, Some(&p)).unwrap();
    }
    let opened: Arc<Mutex<Vec<Launch>>> = Arc::default();
    let rec = opened.clone();
    let d2 = dir.clone();
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(d2)));
    h.state_mut().launcher = Box::new(move |l| {
        rec.lock().unwrap().push(l.clone());
        Ok(())
    });
    let fake = dir.join("Aseprite.exe");
    std::fs::write(&fake, b"").unwrap();
    h.state_mut().use_aseprite(fake.clone());
    h.run();
    h.get_all_by_label("Hero").next().unwrap().click();
    h.run();
    assert_eq!(h.state().view(), "sprite:sp_hero");

    // Another program saves the Hero's PNG with its top row black: it reloads.
    let png = dir.join("sprites/hero.png");
    let before = std::fs::read(&png).unwrap();
    let mut img = gc_studio::image::decode_png(&before).unwrap();
    for x in 0..img.w {
        img.px[x] = [0, 0, 0, 255];
    }
    let after = gc_studio::image::encode_rgba(&img);
    std::fs::write(&png, &after).unwrap();
    until(&mut h, |a| a.project().files["sprites/hero.png"].as_slice() == after.as_slice());
    assert!(h.state().note().contains("Reloaded sprites/hero.png"), "{}", h.state().note());
    let s = assets::find(h.state().project(), Kind::Sprite, "sp_hero").unwrap().v;
    let pens = gc_editor::images::convert_pens(h.state().project(), &s).unwrap();
    assert!((0..pens.w).all(|x| pens.at(x, 0) == 3), "the canvas shows the new picture");
    assert!(h.query_by_label_contains("(unsaved)").is_none(), "the folder has it: still saved");
    shot(&mut h, "1-reloaded");

    // Open in another program: the system's choice, with the file in the folder.
    click(&mut h, "Open in another program");
    assert_eq!(opened.lock().unwrap().last(), Some(&Launch { program: None, file: dir.join("sprites/hero.png") }));
    // Undo takes the reload back; then the picture isn't saved, so it doesn't open.
    click(&mut h, "Undo");
    assert_eq!(h.state().project().files["sprites/hero.png"].as_slice(), before.as_slice());
    assert!(h.query_by_label_contains("(unsaved)").is_some());
    click(&mut h, "Open in another program");
    assert!(h.state().note().contains("Save first"));
    assert_eq!(opened.lock().unwrap().len(), 1);
    click(&mut h, "Redo");

    // The bat: Open in Aseprite, then Aseprite saves it with the block moved: it reloads.
    h.get_all_by_label("Bat").next().unwrap().click();
    h.run();
    let bat_id = h.state().view().strip_prefix("sprite:").unwrap().to_owned();
    click(&mut h, "Open in Aseprite");
    assert_eq!(opened.lock().unwrap().last(), Some(&Launch { program: Some(fake.clone()), file: dir.join("sprites/bat.aseprite") }));
    std::fs::write(dir.join("sprites/bat.aseprite"), bat(4)).unwrap();
    until(&mut h, |a| a.project().files["sprites/bat.aseprite"].as_slice() == bat(4).as_slice());
    let s = assets::find(h.state().project(), Kind::Sprite, &bat_id).unwrap().v;
    let pens = gc_editor::images::convert_pens(h.state().project(), &s).unwrap();
    assert!(pens.at(4, 2) != 0 && pens.at(0, 2) == 0, "the moved block");

    // Make it a studio sprite: a PNG the editor lays out, drawn here from now on.
    click(&mut h, "Make it a studio sprite");
    let s = assets::find(h.state().project(), Kind::Sprite, &bat_id).unwrap().v;
    assert_eq!(s["source"], "sprites/bat.png");
    assert!(gc_editor::sprites::is_owned(&s));
    assert!(h.query_by_label("Open in another program").is_some());
    assert!(h.query_by_label("Open in Aseprite").is_none());
    shot(&mut h, "2-studio");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The project's JSON saved by another program (a text editor, say) reloads: a scene renamed
/// and its old man moved shows at once in the scene's view, still saved, and Undo takes it
/// back; a file saved half-done (not JSON) isn't reloaded, and says so, until it's fixed.
#[test]
fn json_saved_in_other_programs_reloads() {
    let dir: PathBuf = std::env::temp_dir().join(format!("gcstudio-outside-json-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo"), &dir);
    let d2 = dir.clone();
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| App::new(Some(d2)));
    h.run();
    h.get_all_by_label("Room").next().unwrap().click(); // the scene
    h.run();
    let room = |a: &App| gc_editor::model::scene_by_id(a.project(), "sc_room").unwrap().scene;
    let before = room(h.state());

    // Saved with another name and the old man moved, as another program writes it.
    let path = dir.join("scenes/room.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    v["name"] = "Parlour".into();
    v["actors"]["a_old_man"]["x"] = 150.into();
    std::fs::write(&path, serde_json::to_string(&v).unwrap()).unwrap();
    until(&mut h, |a| room(a)["name"] == "Parlour");
    assert_eq!(room(h.state())["actors"]["a_old_man"]["x"], 150);
    assert_eq!(room(h.state())["actors"].as_object().unwrap().len(), before["actors"].as_object().unwrap().len());
    assert!(h.state().note().contains("Reloaded scenes/room.json"), "{}", h.state().note());
    assert!(h.query_by_label("Parlour").is_some(), "the scene list shows the new name");
    assert!(h.query_by_label_contains("(unsaved)").is_none(), "the folder has it: still saved");
    shot(&mut h, "3-json");

    // Saved half-done: left as it was, and the note says why.
    std::fs::write(&path, b"{ \"format\": \"gcs-scene\", ").unwrap();
    until(&mut h, |a| a.note().contains("Not reloaded: scenes/room.json"));
    assert_eq!(room(h.state())["name"], "Parlour");
    // Fixed: it reloads.
    v["name"] = "Hall".into();
    std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    until(&mut h, |a| room(a)["name"] == "Hall");

    // Undo takes each reload back.
    click(&mut h, "Undo");
    assert_eq!(room(h.state())["name"], "Parlour");
    click(&mut h, "Undo");
    assert_eq!(room(h.state()), before);
    let _ = std::fs::remove_dir_all(&dir);
}
