//! Feedback (phase 14 milestone 4): notices in place of the one-line
//! note, the status bar and its problems panel, building off the UI thread, and dialogs that
//! answer Enter and Escape and say what's wrong before Create is pressed.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::theme::Tone;
use serde_json::Value;

/// A copy of the demo in the temp folder (with the old man's If broken when `broken`).
struct Place {
    dir: PathBuf,
}

impl Place {
    fn new(name: &str, broken: bool) -> Place {
        let dir = std::env::temp_dir().join(format!("gcstudio-feedback-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = gc_editor::project::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")).unwrap();
        if broken {
            let mut room: Value = p.read_json("scenes/room.json").unwrap();
            room["actors"]["a_old_man"]["scripts"]["interact"][3]["then"][1]["actor"] = "a_nobody".into();
            p = p.with_json("scenes/room.json", &room);
        }
        gc_editor::project::save_to_folder(&dir, &p, None).unwrap();
        Place { dir }
    }

    fn start(&self) -> Harness<'static, App> {
        let dir = self.dir.clone();
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).build_eframe(move |_| {
            let mut a = App::new(Some(dir));
            a.without_speakers();
            a
        });
        h.run();
        h
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Step (in real time: the build is on a thread) until `done`.
fn until(h: &mut Harness<App>, what: &str, done: impl Fn(&Harness<App>) -> bool) {
    for _ in 0..200 {
        if done(h) {
            return;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("never: {what}");
}

/// Replace the text in the field labelled `label`.
fn retype(h: &mut Harness<App>, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label(label).type_text(text);
    h.run();
}

#[test]
fn the_build_runs_off_the_ui_thread_and_the_status_bar_says_so() {
    let place = Place::new("build", false);
    let mut h = place.start();
    // The first build starts after a pause in editing, on its own thread: the frame that
    // starts it returns at once, with the build under way.
    until(&mut h, "a build under way", |h| h.state().building());
    assert!(h.state().usage().is_none(), "nothing built yet");
    assert!(h.query_by_label("Building...").is_some());
    until(&mut h, "the build in", |h| !h.state().building() && h.state().usage().is_some());
    h.run();
    assert!(h.query_by_label("Ready").is_some(), "the status bar says it's built");
    for meter in ["Code", "Banks", "Numbers", "Flags", "Save data"] {
        assert!(h.query_by_label(meter).is_some(), "the {meter} meter");
    }
    // Each says how full it is as a number too: Flags, from the build's own figures.
    let u = *h.state().usage().unwrap();
    let flags = format!("{}%", (u.flags as f32 / u.flag_limit.max(1) as f32 * 100.0).round() as i32);
    assert!(h.query_all_by_label(&flags).next().is_some(), "{flags} beside the Flags meter");
    // A change builds again.
    h.get_by_label("Variables").click();
    h.run();
    h.get_by_label("+ Number").click();
    h.run();
    until(&mut h, "the new number built", |h| h.state().usage().is_some_and(|u| u.variables == 4));
}

#[test]
fn problems_are_counted_in_the_status_bar_and_listed_in_their_panel() {
    let place = Place::new("problems", true);
    let mut h = place.start();
    until(&mut h, "the problem counted", |h| h.query_by_label("1 problem").is_some());
    assert!(!h.state().problems_open());
    h.get_by_label("1 problem").click();
    h.run();
    assert!(h.state().problems_open());
    assert!(h.query_by_label("Problems").is_some());
    assert!(h.query_by_label_contains("Room › Old man › when talked to › event 4").is_some());
    // Closed again, from its own X or the badge.
    h.get_by_label("Close the problems").click();
    h.run();
    assert!(!h.state().problems_open());

    // Export with a problem: an error that stays, and the panel opens by itself.
    h.state_mut().export();
    h.run();
    assert!(h.state().problems_open(), "the problems show");
    assert_eq!(h.state().notices(), [(Tone::Error, "1 problem stops the export: see the problems below.")]);
    h.run_steps(300); // five seconds
    assert_eq!(h.state().notices().len(), 1, "an error stays until it is closed");
    h.get_by_label("Close the message").click();
    h.run();
    assert!(h.state().notices().is_empty());
}

#[test]
fn passing_notices_go_by_themselves_or_with_the_next_change() {
    let place = Place::new("notices", false);
    let mut h = place.start();
    // Saved: a done notice, which passes after a few seconds.
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run();
    let n = h.state().notices();
    assert!(n.len() == 1 && n[0].0 == Tone::Done && n[0].1.starts_with("Saved "), "{n:?}");
    h.run_steps(300);
    assert!(h.state().notices().is_empty(), "gone after a few seconds");

    // ... or once the game changes, so it never describes a game that has moved on.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run();
    assert_eq!(h.state().notices().len(), 1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    h.run();
    assert!(h.state().notices().is_empty(), "gone with the change");
}

#[test]
fn dialogs_answer_enter_and_escape_and_say_whats_wrong_first() {
    let place = Place::new("dialogs", false);
    let mut h = place.start();
    let scenes = |h: &Harness<App>| gc_editor::model::scenes(h.state().project()).len();
    let before = scenes(&h);
    // Escape cancels.
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("Its picture:").is_none(), "Escape closes it");
    assert_eq!(scenes(&h), before);

    // A name in use, or none: said in the dialog, Create greyed out, Enter does nothing.
    h.get_by_label("+ Scene").click();
    h.run();
    retype(&mut h, "Its name:", "Garden");
    assert!(h.query_by_label("There is already a scene called Garden.").is_some());
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Create")).is_disabled());
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(scenes(&h), before, "Enter can't make it");
    retype(&mut h, "Its name:", " ");
    assert!(h.query_by_label("Give the scene a name.").is_some());

    // A new name: Enter makes it.
    retype(&mut h, "Its name:", "Cellar");
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(scenes(&h), before + 1);
    assert!(gc_editor::model::scenes(h.state().project()).iter().any(|s| s.name() == "Cellar"));
}

#[test]
fn the_status_bar_shows_what_the_pointer_is_on() {
    let place = Place::new("hint", false);
    let mut h = place.start();
    h.get_by_label("Export").hover();
    h.run();
    assert_eq!(h.state().hint(), "Export");
}
