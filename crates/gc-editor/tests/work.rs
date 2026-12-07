//! Not losing work (docs/polish-plan.md §4, phase 14 milestone 1): closing the window or
//! replacing the project with unsaved work asks Save, Don't save or Cancel; recovery copies
//! are written while working and offered back after a crash; a deletion's toast undoes it.

use std::path::{Path, PathBuf};

use egui::{Key, ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::recovery;

/// A copy of the demo to work in, a recovery root, and the user's config put back after (an
/// opened project is recorded there as the last one).
struct Place {
    dir: PathBuf,
    root: PathBuf,
    config: Option<(PathBuf, Vec<u8>)>,
}

impl Place {
    fn new(name: &str) -> Place {
        let config = std::env::var_os("APPDATA").map(|a| Path::new(&a).join("gcstudio").join("config.json"));
        let config = config.and_then(|c| std::fs::read(&c).ok().map(|b| (c, b)));
        let base = std::env::temp_dir().join(format!("gcstudio-work-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("game");
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo"), &dir);
        Place { dir, root: base.join("recovery"), config }
    }

    fn open(&self) -> Harness<'static, App> {
        let (dir, root) = (self.dir.clone(), self.root.clone());
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(move |_| {
            let mut app = App::new(Some(dir));
            app.without_speakers();
            app.enable_recovery(root, 0.0);
            app
        });
        h.run();
        h
    }

    fn copy(&self) -> Option<recovery::Found> {
        recovery::find(&self.root, &recovery::key(Some(&self.dir)))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Some((c, b)) = &self.config {
            let _ = std::fs::write(c, b);
        }
        let _ = std::fs::remove_dir_all(self.dir.parent().unwrap());
    }
}

/// One render at a time: wgpu on WARP crashes when tests render side by side.
static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A screenshot in the temp folder, gcstudio-work-<name>.png.
fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-work-{name}.png")));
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

/// An edit: a new scene, made through its dialog. Returns its id.
fn add_scene(h: &mut Harness<App>) -> String {
    h.get_by_label("World").click();
    h.run();
    h.get_by_label("+ Scene").click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    h.state().view().strip_prefix("scene:").expect("the new scene opens").to_owned()
}

fn has_scene(h: &Harness<App>, id: &str) -> bool {
    gc_editor::model::scene_by_id(h.state().project(), id).is_some()
}

/// Press the window's close button; returns whether the app cancelled the close.
fn close(h: &mut Harness<App>) -> bool {
    h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
    h.step();
    let cancelled = h.output().viewport_output.get(&ViewportId::ROOT).is_some_and(|o| o.commands.contains(&ViewportCommand::CancelClose));
    h.run();
    cancelled
}

#[test]
fn closing_with_unsaved_work_asks_first() {
    let place = Place::new("close");
    let mut h = place.open();
    assert!(!h.state().unsaved_work());
    let scenes = std::fs::read_dir(place.dir.join("scenes")).unwrap().count();
    let id = add_scene(&mut h);
    assert!(h.state().unsaved_work());
    assert!(place.copy().is_some_and(|f| f.project.files == h.state().project().files), "a recovery copy is kept while working");

    // Cancel: the window stays, and so does the work.
    assert!(close(&mut h), "the close is held back");
    assert!(h.query_by_label("Unsaved changes").is_some());
    shot(&mut h, "unsaved");
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.query_by_label("Unsaved changes").is_none());
    assert!(!h.state().closing() && has_scene(&h, &id));

    // Don't save: it closes, and the recovery copy goes with the work.
    assert!(close(&mut h));
    h.get_by_label("Don't save").click();
    h.step();
    let closed = h.output().viewport_output.get(&ViewportId::ROOT).is_some_and(|o| o.commands.contains(&ViewportCommand::Close));
    assert!(closed && h.state().closing());
    assert!(place.copy().is_none());
    assert_eq!(std::fs::read_dir(place.dir.join("scenes")).unwrap().count(), scenes, "nothing was saved");
}

#[test]
fn save_in_the_dialog_saves_then_closes() {
    let place = Place::new("save");
    let mut h = place.open();
    add_scene(&mut h);
    let before = std::fs::read_dir(place.dir.join("scenes")).unwrap().count();
    assert!(close(&mut h));
    h.get_all_by_label("Save").last().unwrap().click(); // the dialog's, not the top bar's
    h.run();
    assert!(h.state().closing());
    assert_eq!(std::fs::read_dir(place.dir.join("scenes")).unwrap().count(), before + 1, "the new scene is in the folder");
    assert!(place.copy().is_none(), "saved: no recovery copy left");

    // Nothing unsaved: the window closes without a question.
    let mut h = place.open();
    assert!(!close(&mut h));
    assert!(h.state().closing());
}

#[test]
fn new_asks_about_a_new_game_that_was_changed() {
    let place = Place::new("new");
    let mut h = place.open();
    h.get_by_label("File").click();
    h.run();
    h.get_by_label("New game...").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    assert!(!h.state().unsaved_work(), "a new game, untouched, has nothing to lose");
    let id = add_scene(&mut h);
    assert!(h.state().unsaved_work(), "a new game changed: work, though never saved");

    // New again asks (it used to replace a never-saved game without a word).
    h.get_by_label("File").click();
    h.run();
    h.get_by_label("New game...").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    assert!(h.query_by_label("Unsaved changes").is_some());
    h.get_by_label("Cancel").click();
    h.run();
    assert!(has_scene(&h, &id), "Cancel keeps the game");

    h.get_by_label("File").click();

    h.run();

    h.get_by_label("New game...").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    h.get_by_label("Don't save").click();
    h.run();
    assert!(!has_scene(&h, &id), "Don't save starts the new game");
    assert!(!h.state().unsaved_work());
}

#[test]
fn unsaved_work_is_offered_back_after_a_crash() {
    let place = Place::new("crash");
    let id = {
        let mut h = place.open();
        add_scene(&mut h)
        // Dropped without closing: as a crash or a power cut leaves it.
    };
    assert!(place.copy().is_some());

    // Discard: the copy goes, the project is as saved.
    {
        let saved = place.copy().unwrap();
        let mut h = place.open();
        assert!(h.query_by_label("Recovered work").is_some());
        h.get_by_label("Discard").click();
        h.run();
        assert!(!has_scene(&h, &id) && place.copy().is_none());
        // Put the copy back for the rest of the test.
        recovery::write(&place.root, &recovery::key(Some(&place.dir)), Some(&place.dir), &saved.project, None).unwrap();
    }

    // Restore: the work is back, unsaved, and Undo takes it off again.
    let mut h = place.open();
    shot(&mut h, "recovered");
    h.get_by_label("Restore").click();
    h.run();
    assert!(has_scene(&h, &id), "restored");
    assert!(h.state().unsaved_work());
    assert!(h.state().note().starts_with("Restored the unsaved work"), "{}", h.state().note());
    h.state_mut().save();
    h.run();
    assert!(place.copy().is_none(), "saved: the copy goes");
    assert!(!h.state().unsaved_work());
}

#[test]
fn a_deleted_scene_comes_back_with_the_toasts_undo() {
    let place = Place::new("toast");
    let mut h = place.open();
    let id = add_scene(&mut h);
    let name = gc_editor::model::scene_by_id(h.state().project(), &id).unwrap().name().to_owned();
    h.get_by_label("Delete scene").click();
    h.run();
    assert!(!has_scene(&h, &id));
    assert_eq!(h.state().toast_text(), Some(format!("Deleted the scene {name}.").as_str()));
    shot(&mut h, "toast");
    h.get_all_by_label("Undo").last().unwrap().click(); // the toast's, over the top bar's
    h.run();
    assert!(has_scene(&h, &id), "back");
    assert!(h.state().toast_text().is_none(), "the toast goes once used");
}
