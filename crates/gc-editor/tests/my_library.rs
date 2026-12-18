//! My library driven in the window (phase 23, milestone 3b): Save to My library from the
//! sidebar's menu, its asset under the Library view's My library heading and on the
//! carousel, a copy added from it, saved again and the copy updated, and a song auditioned
//! from its card and from the Library view before it's added. My library is a temp folder of each test's own (the
//! process has one, so the tests take turns). Pictures go to the temp folder.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::{assets, library, mylib};

/// One test at a time: My library is the process's.
static ONE: Mutex<()> = Mutex::new(());

struct Mine {
    dir: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Drop for Mine {
    fn drop(&mut self) {
        library::set_my_library(None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start(name: &str) -> (Harness<'static, App>, Mine) {
    let turn = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("gcstudio-my-library-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let mine = dir.clone();
    let mut h = Harness::builder().with_size((1280.0, 900.0)).with_max_steps(16).wgpu().build_eframe(move |_| {
        let mut a = App::new(Some(demo));
        a.without_speakers();
        a.use_my_library(mine);
        a
    });
    h.run();
    (h, Mine { dir, _turn: turn })
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-my-library-{name}.png")));
    }
}

/// Right-click the sidebar row `row` and choose `item`.
fn menu(h: &mut Harness<App>, row: &str, item: &str) {
    h.get_all_by_role_and_label(Role::Button, row).next().unwrap().click_secondary();
    h.run();
    h.get_by_label(item).click();
    h.run();
}

fn sprites_named(h: &Harness<App>, name: &str) -> Vec<serde_json::Value> {
    assets::all(h.state().project(), assets::Kind::Sprite).into_iter().filter(|a| a.name().starts_with(name)).map(|a| a.v).collect()
}

/// Saved from the sidebar, the Old man is in the Library view under My library and on the
/// Sprites carousel; added from there, the copy remembers it.
#[test]
fn saved_to_my_library_and_added_back() {
    let (mut h, mine) = start("save");
    menu(&mut h, "Old man", "Save to My library");
    assert!(mine.dir.join("sprites/old_man/asset.json").is_file(), "written to the folder");
    assert_eq!(h.state().notices().last().map(|n| n.1), Some("Saved Old man to My library: every game of yours can use it now."));
    assert_eq!(sprites_named(&h, "Old man")[0]["from"]["library"], "mine", "the game's copy is the saved one");

    h.get_by_label("Library").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "My library").click();
    h.run();
    let shown = format!("My library: {}", mine.dir.display()); // not the notice, which also says "My library: "
    assert!(h.query_by_label(&shown).is_some(), "the folder is shown");
    h.get_all_by_role_and_label(Role::Button, "Old man").last().unwrap().click(); // its card, after the sidebar's row
    h.run();
    shot(&mut h, "view");
    assert!(h.query_by_label("Add to game").is_some());

    // The Sprites carousel has it before the studio's cards.
    button(&mut h, "Old man, in My library");
    let copies = sprites_named(&h, "Old man");
    assert_eq!(copies.len(), 2, "a second copy");
    assert!(copies.iter().any(|v| v["name"] == "Old man 2" && v["from"]["asset"] == "sprites/old_man"));
}

fn button(h: &mut Harness<App>, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run();
}

/// Saved again after a change, an older copy is marked and updates from its menu.
#[test]
fn an_older_copy_updates() {
    let (mut h, _mine) = start("update");
    menu(&mut h, "Old man", "Save to My library");
    button(&mut h, "Old man, in My library"); // Old man 2: revision 1
    let old = sprites_named(&h, "Old man").into_iter().find(|v| v["name"] == "Old man").unwrap()["id"].as_str().unwrap().to_owned();
    let p = assets::set_all_origins(h.state().project(), &old, 2, 9);
    h.state_mut().apply(p);
    h.run();
    menu(&mut h, "Old man", "Save to My library");
    assert_eq!(library::asset("mine:sprites/old_man").unwrap().revision, 2);
    assert!(h.state().notices().last().unwrap().1.contains("again"));

    shot(&mut h, "older");
    menu(&mut h, "Old man 2", "Update from My library");
    let copy = sprites_named(&h, "Old man 2").remove(0);
    assert_eq!(copy["from"]["revision"], 2);
    assert!(mylib::newer(&copy).is_none());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run();
    assert_eq!(sprites_named(&h, "Old man 2")[0]["from"]["revision"], 1, "one undo step");
}

/// A song saved to My library has a card on the Music carousel whose Play hears it before
/// it's added; the game is unchanged until the card is clicked.
#[test]
fn a_song_is_heard_from_its_card() {
    let (mut h, _mine) = start("song");
    let (p, id) = gc_editor::music::add_music(h.state().project(), "Theme");
    h.state_mut().apply(p);
    h.run();
    menu(&mut h, "Theme", "Save to My library");
    // Out of this game, so its card is My library's alone.
    let p = gc_editor::music::delete(h.state().project(), &id).unwrap();
    h.state_mut().apply(p);
    h.run();
    let before = h.state().project().files.len();
    // A preview keeps the window drawing: steps, not settling.
    h.get_by_role_and_label(Role::Button, "Play Theme").click();
    h.run_steps(4);
    assert_eq!(h.state().preview().map(|pv| pv.id.as_str()), Some("mine:music/theme"));
    assert_eq!(h.state().project().files.len(), before, "hearing it adds nothing");
    shot(&mut h, "song");
    h.get_by_role_and_label(Role::Button, "Stop Theme").click();
    h.run_steps(4);
    assert!(h.state().preview().is_none());
    button(&mut h, "Theme, in My library");
    assert_eq!(gc_editor::music::all(h.state().project(), true).len(), 1);
}

/// In the Library view, a song from My library shows its length and plays from its detail.
#[test]
fn a_song_plays_in_the_library_view() {
    let (mut h, _mine) = start("view-song");
    let (p, _) = gc_editor::music::add_music(h.state().project(), "Theme");
    h.state_mut().apply(p);
    h.run();
    menu(&mut h, "Theme", "Save to My library");
    h.get_by_label("Library").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "My library").click();
    h.run();
    h.get_all_by_role_and_label(Role::Button, "Theme").last().unwrap().click();
    h.run();
    assert!(h.query_by_label_contains("once through").is_some(), "its length");
    h.get_all_by_role_and_label(Role::Button, "Play").last().unwrap().click(); // after the toolbar's Play
    h.run_steps(4);
    shot(&mut h, "view-song");
    assert_eq!(h.state().preview().map(|pv| pv.id.as_str()), Some("mine:music/theme"));
    // Its Play is a Stop while it plays.
    h.get_by_role_and_label(Role::Button, "Stop").click();
    h.run_steps(4);
    assert!(h.state().preview().is_none());
}
