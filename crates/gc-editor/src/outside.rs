//! Files changed by other programs: the project's pictures and JSON files reload when another
//! program saves them (a thread looks at each one's time and size twice a second and wakes
//! the window when one changes), and a picture opens in Aseprite or in the program the system
//! opens PNGs with.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::project::Project;

/// The files that are pictures (PNG and Aseprite).
pub fn is_picture(path: &str) -> bool {
    let l = path.to_lowercase();
    l.ends_with(".png") || l.ends_with(".aseprite") || l.ends_with(".ase")
}

/// The files watched for saves from other programs: pictures, and the project's JSON (scenes,
/// sprites, backgrounds, music, scripts, project.json).
pub fn is_watched(path: &str) -> bool {
    is_picture(path) || path.to_lowercase().ends_with(".json")
}

/// Each watched file's modified time and size on disk, as last seen.
#[derive(Default, Debug, Clone)]
pub struct Stamps(BTreeMap<String, (Option<SystemTime>, u64)>);

fn stamp(full: &Path) -> Option<(Option<SystemTime>, u64)> {
    let m = std::fs::metadata(full).ok()?;
    Some((m.modified().ok(), m.len()))
}

impl Stamps {
    /// The project's watched files in `dir` as they are now.
    pub fn of(dir: &Path, p: &Project) -> Stamps {
        Stamps(p.files.keys().filter(|k| is_watched(k)).filter_map(|k| Some((k.clone(), stamp(&dir.join(k))?))).collect())
    }

    /// The project's watched files that another program has saved since they were last seen,
    /// with their new contents (those that read the same as `p` has them are left out).
    pub fn changed(&mut self, dir: &Path, p: &Project) -> Vec<(String, Vec<u8>)> {
        let mut out = vec![];
        for (path, data) in p.files.iter().filter(|(k, _)| is_watched(k)) {
            let full = dir.join(path);
            let Some(now) = stamp(&full) else { continue };
            if self.0.get(path) == Some(&now) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&full) else { continue };
            // Saved while it was being written: look again next time.
            if stamp(&full) != Some(now) {
                continue;
            }
            self.0.insert(path.clone(), now);
            if bytes.as_slice() != data.as_slice() && !bytes.is_empty() {
                out.push((path.clone(), bytes));
            }
        }
        out
    }
}

/// What the watching thread looks at, and what it found.
#[derive(Default)]
struct Watched {
    dir: Option<PathBuf>,
    paths: Vec<String>,
    /// The pictures as the window last saw them: a change from these wakes it.
    known: Stamps,
    /// A picture's time or size changed since the window last asked.
    changed: bool,
}

/// Watches the project's pictures from a thread of its own, which ends with the window.
#[derive(Default)]
pub struct Watch {
    shared: Arc<Mutex<Watched>>,
    started: bool,
}

impl Watch {
    /// Look at the project's pictures in `dir` (None: none), as `known` has them.
    pub fn set(&self, dir: Option<&Path>, p: &Project, known: &Stamps) {
        if let Ok(mut w) = self.shared.lock() {
            w.dir = dir.map(Path::to_owned);
            w.paths = p.files.keys().filter(|k| is_watched(k)).cloned().collect();
            w.known = known.clone();
        }
    }

    /// Start the thread, once; it wakes the window when it finds a change.
    pub fn start(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let shared = Arc::downgrade(&self.shared);
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("file watch".into()).spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let Some(shared) = shared.upgrade() else { return };
                let (dir, paths, mut known) = match shared.lock() {
                    Ok(w) => (w.dir.clone(), w.paths.clone(), w.known.clone()),
                    Err(_) => return,
                };
                let Some(dir) = dir else { continue };
                let mut changed = false;
                for p in paths {
                    if let Some(now) = stamp(&dir.join(&p))
                        && known.0.get(&p) != Some(&now)
                    {
                        known.0.insert(p, now);
                        changed = true;
                    }
                }
                if changed {
                    if let Ok(mut w) = shared.lock() {
                        w.changed = true;
                        w.known = known; // once for each change
                    }
                    ctx.request_repaint();
                }
            }
        });
    }

    /// Whether a picture changed since this was last asked.
    pub fn take(&self) -> bool {
        self.shared.lock().is_ok_and(|mut w| std::mem::take(&mut w.changed))
    }
}

/// Where Aseprite is: the one chosen, else the usual places it installs to (and Steam's),
/// else on the PATH.
pub fn find_aseprite(chosen: Option<&Path>) -> Option<PathBuf> {
    if let Some(c) = chosen.filter(|c| c.is_file()) {
        return Some(c.to_owned());
    }
    let mut places: Vec<PathBuf> = vec![];
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(var).map(PathBuf::from) {
            places.push(pf.join("Aseprite").join("Aseprite.exe"));
            places.push(pf.join("Steam").join("steamapps").join("common").join("Aseprite").join("Aseprite.exe"));
        }
    }
    places.push("/Applications/Aseprite.app/Contents/MacOS/aseprite".into());
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        places.push(home.join("Library/Application Support/Steam/steamapps/common/Aseprite/Aseprite.app/Contents/MacOS/aseprite"));
        places.push(home.join(".steam/steam/steamapps/common/Aseprite/aseprite"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            places.push(d.join(if cfg!(windows) { "aseprite.exe" } else { "aseprite" }));
        }
    }
    places.into_iter().find(|p| p.is_file())
}

/// A picture to open elsewhere: in this program (Aseprite), or with the system's own choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: Option<PathBuf>,
    pub file: PathBuf,
}

/// What opens a picture elsewhere: `launch`, or a recorder in tests.
pub type Launcher = Box<dyn Fn(&Launch) -> Result<(), String>>;

/// Open it.
pub fn launch(l: &Launch) -> Result<(), String> {
    let mut c = match &l.program {
        Some(prog) => {
            let mut c = std::process::Command::new(prog);
            c.arg(&l.file);
            c
        }
        None if cfg!(windows) => {
            let mut c = std::process::Command::new("cmd");
            c.args(["/C", "start", ""]).arg(&l.file);
            c
        }
        None if cfg!(target_os = "macos") => {
            let mut c = std::process::Command::new("open");
            c.arg(&l.file);
            c
        }
        None => {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(&l.file);
            c
        }
    };
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture or JSON file saved by another program is found once, with its new bytes; a
    /// picture saved with what the project already has, and other files (a WAV), aren't.
    #[test]
    fn files_saved_elsewhere_are_found() {
        let dir = std::env::temp_dir().join(format!("gcstudio-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sprites")).unwrap();
        std::fs::create_dir_all(dir.join("sounds")).unwrap();
        let p = Project::new("T").with_file("sprites/a.png", Some(vec![1, 2, 3])).with_file("sprites/b.aseprite", Some(vec![4])).with_file("project.json", Some(b"{}".to_vec())).with_file("sounds/s.wav", Some(vec![5]));
        crate::project::save_to_folder(&dir, &p, None).unwrap();
        let mut st = Stamps::of(&dir, &p);
        assert!(st.changed(&dir, &p).is_empty());
        std::fs::write(dir.join("sprites/a.png"), [9, 9, 9, 9]).unwrap();
        std::fs::write(dir.join("project.json"), b"{ }").unwrap();
        std::fs::write(dir.join("sounds/s.wav"), [6]).unwrap();
        assert_eq!(st.changed(&dir, &p), [("project.json".to_owned(), b"{ }".to_vec()), ("sprites/a.png".to_owned(), vec![9, 9, 9, 9])]);
        assert!(st.changed(&dir, &p).is_empty(), "once");
        // The same bytes as the project's (our own save) aren't a change.
        std::fs::write(dir.join("sprites/b.aseprite"), [4]).unwrap();
        let mut st = Stamps::default();
        assert!(st.changed(&dir, &p).iter().all(|(k, _)| k != "sprites/b.aseprite"));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(find_aseprite(Some(Path::new("/nowhere/aseprite"))).is_none_or(|a| a.is_file()));
    }
}
