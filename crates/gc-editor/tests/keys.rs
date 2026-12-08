//! The keyboard (docs/polish-plan.md §8, phase 14 milestone 5): every shortcut in
//! `keys::TABLE` pressed and its command seen to run; the command palette; the Keyboard
//! shortcuts sheet; Tab moving through a dialog; the canvases named for screen readers.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::keys::{self, Cmd};
use gc_editor::{model, scene};

/// A copy of the demo of the test's own, and what the file dialogs were asked.
struct Place {
    base: PathBuf,
    game: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let base = std::env::temp_dir().join(format!("gcstudio-keys-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let game = base.join("Quest");
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo"), &game);
        Place { base, game }
    }

    /// The editor on the copy; file dialogs answer Cancel, and are written down in `asked`.
    fn start(&self, asked: &Rc<RefCell<Vec<String>>>) -> Harness<'static, App> {
        let game = self.game.clone();
        let asked = asked.clone();
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).build_eframe(move |_| {
            let mut a = App::new(Some(game));
            a.without_speakers();
            let asked = asked.clone();
            a.asker = Box::new(move |q| {
                asked.borrow_mut().push(q.title.clone());
                None
            });
            a.launcher = Box::new(|_| Ok(()));
            a
        });
        h.run();
        h
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            if e.file_name() != "build" {
                copy_dir(&e.path(), &to.join(e.file_name()));
            }
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

fn press(h: &mut Harness<App>, k: &egui::KeyboardShortcut) {
    h.key_press_modifiers(k.modifiers, k.logical_key);
    settle(h);
}

/// Run until the window settles, or a few frames while a game plays (it never does).
fn settle(h: &mut Harness<App>) {
    h.step();
    if h.state().console().is_some() {
        h.run_steps(4);
    } else {
        h.run();
    }
}

/// Ctrl+Tab with Ctrl held down afterwards (`hold`), as a person going back through views.
fn ctrl_tab(h: &mut Harness<App>) {
    h.event(egui::Event::ModifiersChanged(Modifiers::COMMAND));
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: Key::Tab, pressed, modifiers: Modifiers::COMMAND, repeat: false, physical_key: None });
    }
    h.run();
}

fn open_room(h: &mut Harness<App>) {
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    assert_eq!(h.state().view(), "scene:sc_room");
}

fn select_old_man(h: &mut Harness<App>) {
    open_room(h);
    h.state_mut().scene_ui_mut().unwrap().sel = Some(scene::Sel::Actor("a_old_man".into()));
    h.run();
}

fn actors(h: &Harness<App>) -> usize {
    model::scene_by_id(h.state().project(), "sc_room").unwrap().scene["actors"].as_object().unwrap().len()
}

fn add_scene(h: &mut Harness<App>) {
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
}

fn scenes(h: &Harness<App>) -> usize {
    model::scenes(h.state().project()).len()
}

/// Every key of every command in the table, each in an editor of its own set up so the
/// command has something to act on; then what it did.
#[test]
fn every_shortcut_in_the_table_runs_its_command() {
    for b in keys::TABLE {
        for k in b.keys {
            let place = Place::new(&format!("{:?}", b.cmd).to_lowercase());
            let asked = Rc::new(RefCell::new(vec![]));
            let mut h = place.start(&asked);
            let what = format!("{} ({})", b.name, keys::text(k));
            // Set up.
            match b.cmd {
                Cmd::Save | Cmd::Undo => add_scene(&mut h),
                Cmd::Redo => {
                    add_scene(&mut h);
                    press(&mut h, &keys::binding(Cmd::Undo).keys[0]);
                }
                Cmd::Duplicate | Cmd::Delete => select_old_man(&mut h),
                Cmd::Rename | Cmd::ZoomIn | Cmd::ZoomOut => open_room(&mut h),
                Cmd::ZoomFit => {
                    open_room(&mut h);
                    h.state_mut().scene_ui_mut().unwrap().zoom_step(1);
                }
                Cmd::Stop => press(&mut h, &keys::binding(Cmd::Play).keys[0]),
                Cmd::LastView | Cmd::LastViewBack => {
                    open_room(&mut h);
                    h.get_by_label("Variables").click();
                    h.run();
                }
                _ => {}
            }
            let (before_scenes, before_actors) = (scenes(&h), actors(&h));
            press(&mut h, k);
            assert_eq!(h.state().ran().last(), Some(&b.cmd), "{what}: didn't run");
            let s = h.state();
            match b.cmd {
                Cmd::NewGame => assert!(h.query_by_label("What's your game called?").is_some(), "{what}"),
                Cmd::Open => assert_eq!(asked.borrow().as_slice(), ["Open a project folder"], "{what}"),
                Cmd::Save => assert!(!s.unsaved_work(), "{what}: saved"),
                Cmd::SaveAs => assert_eq!(asked.borrow().as_slice(), ["Save the project in another folder"], "{what}"),
                Cmd::CloseGame => assert!(s.is_home(), "{what}"),
                Cmd::Export => assert!(place.game.join("build").read_dir().is_ok_and(|mut d| d.next().is_some()), "{what}: a cart in build/"),
                Cmd::Undo => assert_eq!(before_scenes - 1, scenes(&h), "{what}"),
                Cmd::Redo => assert_eq!(before_scenes + 1, scenes(&h), "{what}"),
                Cmd::Duplicate => assert_eq!(before_actors + 1, actors(&h), "{what}"),
                Cmd::Delete => assert_eq!(before_actors - 1, actors(&h), "{what}"),
                Cmd::Rename => {
                    // The scene's name is selected: typing replaces it.
                    h.event(egui::Event::Text("Hall".into()));
                    h.run();
                    assert_eq!(model::scene_by_id(h.state().project(), "sc_room").unwrap().name(), "Hall", "{what}");
                }
                Cmd::Play => assert!(s.console().is_some(), "{what}"),
                Cmd::Stop => assert!(s.console().is_none(), "{what}"),
                Cmd::ZoomIn | Cmd::ZoomOut => assert!(s.scene_ui().unwrap().zoom().is_some(), "{what}: a zoom of its own"),
                Cmd::ZoomFit => assert_eq!(s.scene_ui().unwrap().zoom(), None, "{what}"),
                Cmd::LastView => assert_eq!(s.view(), "scene:sc_room", "{what}"),
                Cmd::LastViewBack => assert_eq!(s.view(), "world", "{what}: round the other way, to the oldest"),
                Cmd::Palette => assert!(h.query_by_label("Go to anything").is_some(), "{what}"),
                Cmd::Shortcuts => assert!(h.query_by_label("Keyboard shortcuts").is_some(), "{what}"),
                Cmd::Book => {} // the launcher is the test's; ran is enough
            }
        }
    }
}

#[test]
fn keys_without_ctrl_belong_to_a_text_field_being_typed_in() {
    let place = Place::new("typing");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    select_old_man(&mut h);
    let before = actors(&h);
    // F2: the actor's name field has the keyboard, so Delete is the field's, not the scene's.
    h.key_press(Key::F2);
    h.run();
    h.key_press(Key::Delete);
    h.run();
    assert_eq!(actors(&h), before, "the old man is still there");
    assert!(!h.state().ran().contains(&Cmd::Delete));
}

#[test]
fn ctrl_tab_goes_back_through_the_views_and_letting_go_ends_the_trip() {
    let place = Place::new("tab");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    open_room(&mut h); // world, then the room
    h.get_by_label("Game settings").click();
    h.run();
    h.get_by_label("Variables").click();
    h.run();
    // Ctrl held: Variables -> Game settings -> Room.
    ctrl_tab(&mut h);
    assert_eq!(h.state().view(), "settings");
    ctrl_tab(&mut h);
    assert_eq!(h.state().view(), "scene:sc_room");
    // Ctrl let go: the room is now the latest, and Ctrl+Tab goes back to Variables.
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::Tab);
    h.run();
    assert_eq!(h.state().view(), "variables");
}

#[test]
fn the_palette_finds_things_by_name_and_goes_there() {
    let place = Place::new("palette");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    h.event(egui::Event::Text("hero".into()));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().view().starts_with("sprite:"), "the Hero sprite: {}", h.state().view());
    assert!(h.query_by_label("Go to anything").is_none(), "closed");

    // Words in any order, Down to the next match, a command run.
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    h.event(egui::Event::Text("set game".into()));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().view(), "settings");
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    h.event(egui::Event::Text("size 125".into()));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().look().1, 1.25);

    // Escape closes it, nothing done.
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    h.event(egui::Event::Text("room".into()));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("Go to anything").is_none());
    assert_eq!(h.state().view(), "settings");
}

#[test]
fn the_sheet_lists_every_command_and_closes() {
    let place = Place::new("sheet");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    h.get_by_label("Help").click();
    h.run();
    h.get_by_label("Keyboard shortcuts").click();
    h.run();
    for b in keys::TABLE {
        let line = format!("{}: ", b.name.trim_end_matches("..."));
        assert!(h.query_all(egui_kittest::kittest::by().label_contains(&line)).next().is_some(), "{line}");
        for k in b.keys {
            assert!(h.query_all_by_label(&keys::text(k)).next().is_some(), "{}", keys::text(k));
        }
    }
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("Close").is_none(), "closed");
}

#[test]
fn tab_moves_through_a_dialog_and_the_name_field_lets_it() {
    let place = Place::new("dialog-tab");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.run();
    assert!(h.get_by_label("What's your game called?").is_focused());
    h.key_press(Key::Tab);
    h.run();
    h.run();
    assert!(!h.get_by_label("What's your game called?").is_focused(), "Tab moved on, and the field didn't take it back");
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    h.run();
    assert!(h.get_by_label("What's your game called?").is_focused());
}

#[test]
fn the_canvases_have_names_for_screen_readers() {
    let place = Place::new("names");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    assert!(h.query_by_label("Scene Room (click to open, drag to move)").is_some(), "the world's tiles");
    open_room(&mut h);
    assert!(h.query_by_label("The scene").is_some());
    h.key_press(Key::F5);
    settle(&mut h);
    assert!(h.query_by_label("The console's screen (the mouse is the stylus)").is_some());
}

/// A key with Shift is its own command's, even when that command can't run: Ctrl+Shift+Z
/// with nothing to redo doesn't undo, and Shift+F5 while editing doesn't play.
#[test]
fn a_shortcut_with_shift_never_falls_through_to_the_one_without() {
    let place = Place::new("exact");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    add_scene(&mut h);
    let n = scenes(&h);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run();
    assert_eq!(scenes(&h), n, "not undone");
    h.key_press_modifiers(Modifiers::SHIFT, Key::F5);
    h.run();
    assert!(h.state().console().is_none(), "not playing");
    assert!(h.state().ran().is_empty(), "{:?}", h.state().ran());
}

/// Ctrl+Tab passes over a view whose scene is gone, and starts afresh with another game.
#[test]
fn ctrl_tab_passes_over_what_is_gone() {
    let place = Place::new("gone");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    add_scene(&mut h); // opens the new scene
    let new = h.state().view();
    assert!(new.starts_with("scene:"));
    h.get_by_label("Variables").click();
    h.run();
    press(&mut h, &keys::binding(Cmd::Undo).keys[0]); // the new scene is gone
    h.key_press_modifiers(Modifiers::COMMAND, Key::Tab);
    h.run();
    assert_eq!(h.state().view(), "world", "past the scene that's gone, to the world");

    // Another game: none of this one's views.
    press(&mut h, &keys::binding(Cmd::CloseGame).keys[0]);
    if h.query_by_label("Don't save").is_some() {
        h.get_by_label("Don't save").click();
        h.run();
    }
    h.state_mut().open_recent(&place.game);
    h.run();
    assert!(!h.state().available(Cmd::LastView), "a game just opened has only the world");
}

/// Ctrl+N while typing in a field: the dialog's name field gets the keyboard.
#[test]
fn a_dialog_opened_while_typing_takes_the_keyboard() {
    let place = Place::new("dialog-focus");
    let mut h = place.start(&Rc::new(RefCell::new(vec![])));
    open_room(&mut h);
    h.key_press(Key::F2); // the scene's name field
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.run();
    assert!(h.get_by_label("What's your game called?").is_focused());
    h.event(egui::Event::Text("!".into()));
    h.run();
    assert_eq!(model::scene_by_id(h.state().project(), "sc_room").unwrap().name(), "Room", "nothing typed behind the dialog");
}
