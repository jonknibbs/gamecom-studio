//! The application's shell (phase 14 milestone 3): the start screen
//! and its Recent list, the menus, Close game, About, the book, the window's title.

use std::path::{Path, PathBuf};

use egui::{Key, Modifiers, ViewportCommand, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::config::{Config, Recent};

/// A copy of the demo, a config file naming it and a folder that is gone in its Recent list,
/// and the editor started with no game (the start screen).
struct Place {
    base: PathBuf,
    game: PathBuf,
    config: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let base = std::env::temp_dir().join(format!("gcstudio-shell-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let game = base.join("Quest");
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo"), &game);
        let config = base.join("config.json");
        let mut c = Config::read(&config);
        let now = gc_editor::recovery::now();
        c.recent = vec![Recent { dir: game.clone(), opened: now - 3 * 3600 }, Recent { dir: base.join("Lost"), opened: now - 2 * 86400 }];
        c.save();
        Place { base, game, config }
    }

    fn start(&self) -> Harness<'static, App> {
        let config = self.config.clone();
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).build_eframe(move |_| {
            let mut a = App::new(None);
            a.without_speakers();
            a.use_config(config);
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

fn menu(h: &mut Harness<App>, menu: &str, item: &str) {
    h.get_by_label(menu).click();
    h.run();
    h.get_by_label(item).click();
    h.run();
}

fn sent(h: &Harness<App>, f: impl Fn(&ViewportCommand) -> bool) -> bool {
    h.output().viewport_output.get(&ViewportId::ROOT).is_some_and(|o| o.commands.iter().any(f))
}

/// The person's own config (their Recent list, folders, window) is the binary's alone: an `App`
/// made in a test starts from the defaults, so no one's folders show in tests or the book.
#[test]
fn an_app_never_reads_the_persons_config_unless_asked() {
    let a = App::new(None);
    assert!(a.recent().is_empty());
}

#[test]
fn the_start_screen_opens_a_recent_game_and_forgets_a_lost_one() {
    let place = Place::new("recent");
    let mut h = place.start();
    assert!(h.state().is_home());
    assert_eq!(h.state().window_title(), "GC COMplete Studio");
    assert!(h.query_by_label("New game...").is_some() && h.query_by_label("Open...").is_some());
    assert!(h.state().has_thumbnail(&place.game), "a picture of the game");
    assert!(!h.state().has_thumbnail(&place.base.join("Lost")), "none of a lost one");

    // A folder that is gone can't be opened, only taken off the list (and the file says so).
    h.get_by_label("Remove Lost from the list").click();
    h.run();
    assert_eq!(h.state().recent().len(), 1);
    assert_eq!(Config::read(&place.config).recent.len(), 1, "written back");

    // The game: opened, the start screen gone, its name in the window's title.
    h.get_by_label("Quest").click();
    h.step();
    assert!(sent(&h, |c| matches!(c, ViewportCommand::Title(t) if t == "Quest — GC COMplete Studio")), "the title is sent");
    h.run();
    assert!(!h.state().is_home());
    assert_eq!(h.state().view(), "world");
    assert_eq!(h.state().recent()[0].dir, place.game);

    // A change puts a dot in the title.
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().window_title(), "Quest • — GC COMplete Studio");
}

#[test]
fn close_game_asks_then_goes_back_to_the_start_screen() {
    let place = Place::new("close");
    let mut h = place.start();
    h.get_by_label("Quest").click();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    menu(&mut h, "File", "Close game");
    assert!(h.query_by_label("Unsaved changes").is_some());
    h.get_by_label("Cancel").click();
    h.run();
    assert!(!h.state().is_home());
    // Ctrl+W, the same.
    h.key_press_modifiers(Modifiers::COMMAND, Key::W);
    h.run();
    h.get_by_label("Don't save").click();
    h.run();
    assert!(h.state().is_home());
    assert!(!h.state().unsaved_work(), "the blank game behind the start screen has nothing to lose");
    assert_eq!(h.state().window_title(), "GC COMplete Studio");

    // Ctrl+N on the start screen: a new game.
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    h.run();
    h.get_by_label("Create").click();
    h.run();
    assert!(!h.state().is_home());
    assert_eq!(h.state().project().name, "My game");
}

#[test]
fn exit_closes_the_window_as_its_close_button_does() {
    let place = Place::new("exit");
    let mut h = place.start();
    h.get_by_label("Quest").click();
    h.run();
    h.get_by_label("File").click();
    h.run();
    h.get_by_label("Exit").click();
    h.step();
    assert!(sent(&h, |c| *c == ViewportCommand::Close), "Exit asks the window to close");
    // The window then says it is closing, as its close button does: nothing unsaved, so it goes.
    h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    h.run();
    assert!(h.state().closing());
}

#[test]
fn about_shows_the_version_and_the_licences() {
    let place = Place::new("about");
    let mut h = place.start();
    menu(&mut h, "Help", "About GC COMplete Studio");
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    assert!(h.query_all(egui_kittest::kittest::by().label_contains(&version)).next().is_some());
    assert!(h.query_all(egui_kittest::kittest::by().label_contains("Inter, the text font")).next().is_some());
    h.get_by_label("Close").click();
    h.run();
    assert!(h.query_all(egui_kittest::kittest::by().label_contains(&version)).next().is_none(), "closed");
}

#[test]
fn help_opens_the_book_when_it_is_built() {
    let Some(index) = App::book() else {
        eprintln!("skipped: the book isn't built (mdbook build site)");
        return;
    };
    let place = Place::new("book");
    let mut h = place.start();
    let opened = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    h.state_mut().launcher = Box::new({
        let opened = opened.clone();
        move |l| {
            opened.borrow_mut().push(l.file.clone());
            Ok(())
        }
    });
    menu(&mut h, "Help", "The book");
    assert_eq!(*opened.borrow(), [index]);
}

/// Help › Check for updates: a newer release offers its page (no network: a stand-in answers
/// as GitHub would), and the dialog's checkbox turns the check at start off.
#[test]
fn check_for_updates_offers_a_newer_release() {
    let place = Place::new("update");
    let mut h = place.start();
    let page = "https://github.com/jonknibbs/gc-complete-studio/releases/tag/v99.0.0";
    h.state_mut().update_fetcher = std::sync::Arc::new(move || Ok(format!(r#"{{"tag_name": "v99.0.0", "html_url": "{page}"}}"#)));
    let opened = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    h.state_mut().launcher = Box::new({
        let opened = opened.clone();
        move |l| {
            opened.borrow_mut().push(l.file.clone());
            Ok(())
        }
    });
    assert!(h.state().checks_updates(), "on unless turned off");
    menu(&mut h, "Help", "Check for updates...");
    for _ in 0..200 {
        if h.query_by_label("Download page").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run();
    }
    assert!(h.query_all(egui_kittest::kittest::by().label_contains("99.0.0 is out")).next().is_some());
    h.get_by_label("Check for updates at start").click();
    h.run();
    assert!(!h.state().checks_updates() && !Config::read(&place.config).check_updates, "turned off, and kept");
    h.get_by_label("Download page").click();
    h.run();
    assert_eq!(*opened.borrow(), [PathBuf::from(page)]);
    assert!(h.query_by_label("Download page").is_none(), "closed");
}

/// The sidebar and the inspectors open at the sizes the person gave them last time, and a
/// panel left alone keeps no size, so its default still follows the window.
#[test]
fn the_panels_open_at_the_sizes_they_were_left() {
    let place = Place::new("panels");
    let mut c = Config::read(&place.config);
    c.panels.insert("nav".into(), 300.0);
    c.save();
    let mut h = place.start();
    h.get_by_label("Quest").click();
    h.run();
    // The sidebar was shown 300 points wide: a size other than that would have been noted.
    let kept = gc_editor::panel_sizes::sizes(&h.ctx);
    assert_eq!(kept.get("nav"), Some(&300.0), "{kept:?}");
    assert!(!kept.contains_key("inspector") && !kept.contains_key("problems"), "untouched panels keep nothing: {kept:?}");

    // Closing writes them back with the window.
    h.get_by_label("File").click();
    h.run();
    h.get_by_label("Exit").click();
    h.step();
    h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    h.run();
    assert!(h.state().closing());
    assert_eq!(Config::read(&place.config).panels.get("nav"), Some(&300.0));
}
