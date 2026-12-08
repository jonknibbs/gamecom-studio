//! What comes from outside the window: a path on the command line (a project folder or its
//! project.json, so Windows' Open with works), files dropped on the window (a project, a
//! picture, a MIDI file), and the other windows (one window a project: `instance.rs`).

use super::*;

/// What a path given to the editor is.
#[derive(Clone, Debug, PartialEq)]
pub enum Arrival {
    /// A project: its folder (from the folder or its project.json).
    Project(PathBuf),
    /// A picture to import (PNG, JPEG or Aseprite).
    Picture(PathBuf),
    /// A MIDI file to import as music.
    Midi(PathBuf),
    /// Something the editor doesn't open.
    Other(PathBuf),
}

/// What `path` is, by its name (and whether it's a folder).
pub fn arrival(path: &Path) -> Arrival {
    if path.is_dir() {
        return Arrival::Project(path.to_owned());
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        // (A bare "project.json": the folder it's in, the current one.)
        _ if name == "project.json" => Arrival::Project(path.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_owned)),
        "png" | "jpg" | "jpeg" | "aseprite" | "ase" => Arrival::Picture(path.to_owned()),
        "mid" | "midi" => Arrival::Midi(path.to_owned()),
        _ => Arrival::Other(path.to_owned()),
    }
}

/// The project folder a path on the command line names: the folder, or its project.json's.
pub fn project_dir(path: &Path) -> PathBuf {
    match arrival(path) {
        Arrival::Project(d) => d,
        _ => path.to_owned(),
    }
}

/// A file's name, for what the editor says.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl App {
    /// Open the project in `dir` (File, Open; Recent; a drop): open in another window, that
    /// window comes forward; otherwise asking first about unsaved work here.
    pub fn open_dir(&mut self, dir: &Path) {
        if let Some(i) = &self.instance
            && let Some(other) = i.find(dir)
        {
            crate::instance::raise(i.root(), other);
            self.say(format!("{} is open in another window: that window is in front now.", file_name(dir)));
            return;
        }
        match read_folder(dir) {
            Ok(p) => self.replace(p, Some(dir.to_owned())),
            Err(e) => self.say_error(e),
        }
    }

    /// Take this window's part in one window a project: its entry in `root`, and a thread
    /// that brings it forward when another window asks (the gcstudio binary; tests use their
    /// own `root` and leave out `ctx`).
    pub fn enable_instance(&mut self, root: &Path, id: u32, ctx: Option<egui::Context>) {
        match crate::instance::Instance::start(root, id) {
            Ok(mut i) => {
                i.set_project(self.dir.as_deref());
                if let Some(ctx) = ctx {
                    crate::instance::Instance::watch(root.to_owned(), id, ctx);
                }
                self.instance = Some(i);
            }
            Err(e) => eprintln!("gcstudio: can't keep one window a project: {e}"),
        }
    }

    /// Say which project this window has open, when that changes.
    pub(super) fn tell_instance(&mut self) {
        let dir = if self.home { None } else { self.dir.clone() };
        if let Some(i) = &mut self.instance {
            i.set_project(dir.as_deref());
        }
    }

    /// Files dropped on the window this frame: the first is opened or imported. While files
    /// are dragged over it, the window says what a drop does.
    pub(super) fn drops(&mut self, ui: &Ui) {
        let (hovered, dropped) = ui.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if hovered {
            let p = crate::theme::palette(ui);
            let rect = ui.ctx().content_rect();
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop-here")));
            painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(140));
            let text = if self.home { "Drop a project folder to open it" } else { "Drop a project to open it, or a picture or MIDI file to import it" };
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(20.0), p.on_accent);
        }
        let Some(path) = dropped.first().map(|f| f.path().to_owned()) else { return };
        if dropped.len() > 1 {
            self.say("One at a time: the first file dropped is opened.");
        }
        self.arrive(&path);
    }

    /// Open or import a path from outside (a drop; tests).
    pub fn arrive(&mut self, path: &Path) {
        let what = arrival(path);
        if self.home && matches!(what, Arrival::Picture(_) | Arrival::Midi(_)) {
            self.say("Open a game first, then drop pictures and MIDI files on it to import them.");
            return;
        }
        if self.dialog.is_some() || self.import.is_some() {
            self.say("Finish the window that's open first.");
            return;
        }
        let name = file_name(path);
        match what {
            Arrival::Project(dir) => self.open_dir(&dir),
            Arrival::Picture(p) => match std::fs::read(&p) {
                Ok(data) if assets::is_aseprite(&name) => self.import(Kind::Sprite, &name, data),
                Ok(data) => match &self.view {
                    View::Sprite(_) => self.import(Kind::Sprite, &name, data),
                    View::Background(_) => self.import(Kind::Background, &name, data),
                    // A picture about a screen or more each way is most likely a background (a
                    // sprite's sheet is wide but short; a JPEG is a photo).
                    _ => {
                        let big = crate::model::png_size(&data).is_none_or(|(w, h)| w >= 160 && h >= 128);
                        self.dialog = Some(Dialog::ImportAs(name, data, if big { Kind::Background } else { Kind::Sprite }));
                    }
                },
                Err(e) => self.say_error(format!("Couldn't read {name}: {e}")),
            },
            Arrival::Midi(p) => match std::fs::read(&p) {
                Ok(data) => self.import_midi(&name, &data),
                Err(e) => self.say_error(format!("Couldn't read {name}: {e}")),
            },
            Arrival::Other(_) => self.say_error(format!("{name} isn't something the editor opens: drop a project folder (or its project.json), a picture or a MIDI file.")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_told_by_its_name() {
        let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
        assert_eq!(arrival(&demo), Arrival::Project(demo.clone()));
        assert_eq!(arrival(&demo.join("project.json")), Arrival::Project(demo.clone()));
        assert_eq!(arrival(&demo.join("Project.JSON")), Arrival::Project(demo.clone()));
        assert_eq!(project_dir(&demo.join("project.json")), demo);
        assert_eq!(project_dir(Path::new("project.json")), PathBuf::from("."), "in the current folder");
        for p in ["a/hero.png", "b/Sky.JPG", "c/walk.aseprite", "d/x.ase", "e/y.jpeg"] {
            assert_eq!(arrival(Path::new(p)), Arrival::Picture(p.into()), "{p}");
        }
        assert_eq!(arrival(Path::new("tune.MID")), Arrival::Midi("tune.MID".into()));
        assert_eq!(arrival(Path::new("notes.txt")), Arrival::Other("notes.txt".into()));
        assert_eq!(arrival(Path::new("scene.json")), Arrival::Other("scene.json".into()));
    }
}
