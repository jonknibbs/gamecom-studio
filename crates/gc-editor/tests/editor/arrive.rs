//! What comes from outside the window (phase 14, milestone 9): a project named on the command
//! line by its project.json (Windows' Open with), files dropped on the window, one window a
//! project, and What's new once after an update.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::theme::Tone;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gcstudio-arrive-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn harness(open: Option<PathBuf>) -> Harness<'static, App> {
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).build_eframe(move |_| {
        let mut a = App::new(open);
        a.without_speakers();
        a
    });
    h.run();
    h
}

/// A file dropped on the window, as the window system hands it over.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn drop_file(h: &mut Harness<App>, path: PathBuf) {
    h.input_mut().dropped_files.push(Arc::new(Dropped(path)));
    h.run();
}

fn said(h: &Harness<App>, tone: Tone, words: &str) -> bool {
    h.state().notices().iter().any(|(t, text)| *t == tone && text.contains(words))
}

/// Open with gcstudio on a project.json opens its folder's project.
#[test]
fn a_project_json_on_the_command_line_opens_its_project() {
    let h = harness(Some(examples().join("demo/project.json")));
    assert!(!h.state().is_home());
    assert_eq!(h.state().project().cart_name(), "DEMO");
}

/// A project dropped opens; a sprite's sheet asks with Sprite first, a screen-sized picture
/// with Background first, and the answer opens the import window; a MIDI file opens its
/// import; anything else says what can be dropped. On the start screen, only a project.
#[test]
fn files_dropped_on_the_window() {
    let mut h = harness(None);
    assert!(h.state().is_home());
    drop_file(&mut h, examples().join("demo/sprites/hero.png"));
    assert!(h.state().is_home() && said(&h, Tone::Info, "Open a game first"));

    drop_file(&mut h, examples().join("demo/project.json"));
    assert!(!h.state().is_home(), "the project opened");
    assert_eq!(h.state().project().cart_name(), "DEMO");

    drop_file(&mut h, examples().join("demo/sprites/hero.png"));
    assert!(h.query_by_label("Import hero.png").is_some(), "asked how");
    let primary = h.get_all_by_label("Sprite").last().unwrap().rect().left();
    let other = h.get_all_by_label("Background").last().unwrap().rect().left();
    assert!(primary < other, "Sprite first (the primary, leftmost in Windows' order)");
    h.get_all_by_label("Sprite").last().unwrap().click();
    h.run();
    assert!(h.state().import_ui().is_some(), "the import window");
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.state().import_ui().is_none());

    drop_file(&mut h, examples().join("demo/backgrounds/garden.png"));
    let primary = h.get_all_by_label("Background").last().unwrap().rect().left();
    let other = h.get_all_by_label("Sprite").last().unwrap().rect().left();
    assert!(primary < other, "Background first for a screen-sized picture");
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("Import garden.png").is_none(), "Escape: nothing imported");

    drop_file(&mut h, Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/clean-room.mid"));
    assert!(h.query_by_label("Import a MIDI file").is_some(), "the MIDI import");
    h.key_press(Key::Escape);
    h.run();

    let notes = temp("other").join("notes.txt");
    std::fs::write(&notes, "hi").unwrap();
    drop_file(&mut h, notes);
    assert!(said(&h, Tone::Error, "isn't something the editor opens"));
}

/// One window a project: opening a project another window has open brings that window
/// forward (it finds the ask) and opens nothing here.
#[test]
fn a_project_open_in_another_window_comes_forward() {
    let root = temp("instances");
    let demo = examples().join("demo");
    let mut first = App::new(Some(demo.clone()));
    first.enable_instance(&root, 101, None);
    let mut second = App::new(None);
    second.enable_instance(&root, 102, None);
    second.arrive(&demo);
    assert!(second.is_home(), "nothing opened here");
    assert!(second.notices().iter().any(|(_, t)| t.contains("open in another window")));
    assert!(root.join("101.raise").exists(), "the first window was asked forward");
    // Another project opens here as usual.
    second.arrive(&examples().join("platformer"));
    assert!(!second.is_home());
    drop(first);
    drop(second);
    let _ = std::fs::remove_dir_all(&root);
}

/// What's new: not on a first run (the version is only noted), once after an update, and
/// from Help at any time.
#[test]
fn whats_new_shows_once_after_an_update() {
    let dir = temp("config");
    let file = dir.join("config.json");
    let heading = format!("What's new in {}", env!("CARGO_PKG_VERSION"));
    let start = |file: PathBuf| {
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).build_eframe(move |_| {
            let mut a = App::new(None);
            a.without_speakers();
            a.use_config(file);
            a
        });
        h.run();
        h
    };
    let h = start(file.clone());
    assert!(h.query_by_label(&heading).is_none(), "a first run");
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved["seenVersion"], env!("CARGO_PKG_VERSION"));
    drop(h);

    std::fs::write(&file, r#"{ "seenVersion": "0.0.1" }"#).unwrap();
    let mut h = start(file.clone());
    assert!(h.query_by_label(&heading).is_some(), "after an update");
    // Its section's first line, whatever the version.
    let log = include_str!("../../../../CHANGELOG.md");
    let section = log.split(&format!("## {} ", env!("CARGO_PKG_VERSION"))).nth(1).expect("this version is in CHANGELOG.md");
    let first = section.lines().skip(1).map(str::trim).find(|l| !l.is_empty()).unwrap();
    assert!(h.query_by_label_contains(first).is_some(), "its section of the changelog: {first}");
    h.get_by_label("Close").click();
    h.run();
    assert!(h.query_by_label(&heading).is_none());
    drop(h);

    let mut h = start(file.clone());
    assert!(h.query_by_label(&heading).is_none(), "once");
    h.get_by_label("Help").click();
    h.run();
    h.get_by_label("What's new").click();
    h.run();
    assert!(h.query_by_label(&heading).is_some(), "from Help");
    let _ = std::fs::remove_dir_all(&dir);
}
