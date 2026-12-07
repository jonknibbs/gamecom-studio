//! Recovery copies: unsaved work kept outside the project folder, so a crash or a power cut
//! loses a few seconds, not everything since the last Save (`docs/polish-plan.md` §4).
//!
//! Each project has a folder under the root (`%APPDATA%\gcstudio\recovery`), named from its
//! own folder's path, or `new` for a game never saved. It holds `meta.json` (the project's
//! folder, its name and when the copy was made) and `files/`, the project's files. The app
//! writes it a moment after each change while there is unsaved work, removes it once the work
//! is saved or discarded, and offers it back when the project is opened again.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::project::{Project, read_folder, save_to_folder};

/// Seconds the project must have differed from its recovery copy before it is written again.
pub const AFTER: f64 = 5.0;

/// Where recovery copies go for the editor as run by people: beside the config.
pub fn default_root() -> Option<PathBuf> {
    crate::config::dir().map(|d| d.join("recovery"))
}

/// The recovery folder's name for a project in `dir` (None: never saved).
pub fn key(dir: Option<&Path>) -> String {
    let Some(dir) = dir else { return "new".into() };
    let full = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned());
    // FNV-1a over the path, case-folded: Windows paths differ only in case for one folder.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in full.to_string_lossy().to_lowercase().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// A recovery copy found on disk.
pub struct Found {
    /// The folder the project was saved in (None: never saved).
    pub dir: Option<PathBuf>,
    pub project: Project,
    /// When the copy was written, in seconds since 1970.
    pub saved_at: u64,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The recovery copy under `root` for `key`, if there is a whole one.
pub fn find(root: &Path, key: &str) -> Option<Found> {
    let at = root.join(key);
    let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(at.join("meta.json")).ok()?).ok()?;
    let mut project = read_folder(&at.join("files")).ok()?;
    project.name = meta["name"].as_str().unwrap_or("Recovered game").to_owned();
    Some(Found { dir: meta["dir"].as_str().map(PathBuf::from), project, saved_at: meta["savedAt"].as_u64().unwrap_or(0) })
}

/// Write `p`'s recovery copy. `before` is what was last written there in this run: only the
/// files that differ from it are written (None: the folder is cleared and written whole).
pub fn write(root: &Path, key: &str, dir: Option<&Path>, p: &Project, before: Option<&Project>) -> Result<(), String> {
    let at = root.join(key);
    if before.is_none() {
        let _ = std::fs::remove_dir_all(&at);
    }
    let files = at.join("files");
    std::fs::create_dir_all(&files).map_err(|e| format!("{}: {e}", files.display()))?;
    save_to_folder(&files, p, before)?;
    // The meta last: a copy without it is not offered (`find`), so one half written by a
    // crash during the first write is passed over.
    let meta = json!({ "dir": dir, "name": p.name, "savedAt": now() });
    std::fs::write(at.join("meta.json"), serde_json::to_string_pretty(&meta).unwrap()).map_err(|e| format!("{}: {e}", at.display()))
}

/// Remove the recovery copy for `key`: the work was saved or discarded.
pub fn remove(root: &Path, key: &str) {
    let _ = std::fs::remove_dir_all(root.join(key));
}

/// "a few seconds ago", "5 minutes ago", "3 hours ago", "2 days ago".
pub fn ago(then: u64, now: u64) -> String {
    let s = now.saturating_sub(then);
    let n = |v: u64, one: &str, many: &str| format!("{v} {} ago", if v == 1 { one } else { many });
    match s {
        0..60 => "a few seconds ago".into(),
        60..3600 => n(s / 60, "minute", "minutes"),
        3600..86400 => n(s / 3600, "hour", "hours"),
        _ => n(s / 86400, "day", "days"),
    }
}

/// The app's recovery state: where copies go and what was last written.
pub struct Recovery {
    pub root: PathBuf,
    /// The project's key and folder.
    pub key: String,
    pub dir: Option<PathBuf>,
    /// Seconds after a change before the copy is written (`AFTER`; tests use 0).
    pub after: f64,
    /// The copy last written in this run, for this key.
    pub written: Option<Project>,
    /// When (egui time) the project was first seen to differ from the copy.
    pub since: Option<f64>,
}

impl Recovery {
    pub fn new(root: PathBuf, dir: Option<&Path>, after: f64) -> Self {
        Recovery { root, key: key(dir), dir: dir.map(Path::to_owned), after, written: None, since: None }
    }

    /// The project now lives in `dir` (None: a new game): copies go under its key.
    pub fn reset(&mut self, dir: Option<&Path>) {
        self.key = key(dir);
        self.dir = dir.map(Path::to_owned);
        self.written = None;
        self.since = None;
    }
}

/// What a crash writes: the root, the key, the project's folder and the project as it was
/// at the last frame. The app updates it each frame while there is unsaved work.
pub struct Latest {
    pub root: PathBuf,
    pub key: String,
    pub dir: Option<PathBuf>,
    pub project: Project,
}

pub static LATEST: Mutex<Option<Latest>> = Mutex::new(None);

/// Keep `latest` for a crash to write (None: nothing unsaved).
pub fn set_latest(latest: Option<Latest>) {
    if let Ok(mut l) = LATEST.try_lock() {
        let same = match (&*l, &latest) {
            (Some(a), Some(b)) => a.key == b.key && Arc::ptr_eq(&a.project.files, &b.project.files),
            (None, None) => true,
            _ => false,
        };
        if !same {
            *l = latest;
        }
    }
}

/// On a panic: write the recovery copy of the latest project, a report beside the config,
/// and (on the main thread, where the window is) tell the person what happened. Installed by
/// the `gcstudio` binary only, so tests' expected panics stay quiet.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let kept = LATEST.try_lock().ok().and_then(|l| l.as_ref().map(|l| write(&l.root, &l.key, l.dir.as_deref(), &l.project, None).is_ok()));
        let report = crash_report(&info.to_string(), &std::backtrace::Backtrace::force_capture().to_string());
        if std::thread::current().name() != Some("main") {
            return;
        }
        let mut text = String::from("Game.com Studio has stopped because of a fault in the editor.\n\n");
        match kept {
            Some(true) => text.push_str("Your unsaved work was kept: it will be offered when you open the editor again.\n\n"),
            Some(false) => text.push_str("Your unsaved work couldn't be kept.\n\n"),
            None => {}
        }
        if let Some(r) = &report {
            text.push_str(&format!("A report for the developers is in\n{}", r.display()));
        }
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Game.com Studio").set_description(text).show();
    }));
}

/// Write a crash report (the panic and its backtrace) beside the config; returns its path.
pub fn crash_report(message: &str, backtrace: &str) -> Option<PathBuf> {
    let dir = crate::config::dir()?.join("crashes");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("crash-{}.txt", now()));
    let text = format!("Game.com Studio {}\n\n{message}\n\n{backtrace}\n", env!("CARGO_PKG_VERSION"));
    std::fs::write(&path, text).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gcstudio-recovery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_copy_is_written_found_updated_and_removed() {
        let root = temp("cycle");
        let a = example();
        let dir = Path::new("C:/games/demo");
        let k = key(Some(dir));
        assert!(find(&root, &k).is_none());
        write(&root, &k, Some(dir), &a, None).unwrap();
        let f = find(&root, &k).expect("written");
        assert_eq!(f.dir.as_deref(), Some(dir));
        assert_eq!(f.project.name, "demo");
        assert_eq!(f.project.files, a.files);
        assert!(now() - f.saved_at < 60);

        // Only what changed is written; a file taken away goes.
        let gone = a.files.keys().find(|k| *k != "project.json").unwrap().clone();
        let b = a.with_file("scripts/new.json", Some(b"{}".to_vec())).with_file(&gone, None);
        write(&root, &k, Some(dir), &b, Some(&a)).unwrap();
        let f = find(&root, &k).unwrap();
        assert_eq!(f.project.files, b.files);

        remove(&root, &k);
        assert!(find(&root, &k).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_copy_without_its_meta_is_passed_over() {
        let root = temp("half");
        let a = example();
        write(&root, "new", None, &a, None).unwrap();
        std::fs::remove_file(root.join("new").join("meta.json")).unwrap();
        assert!(find(&root, "new").is_none(), "a first write cut short by a crash");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn keys_tell_folders_apart_but_not_by_case() {
        assert_eq!(key(None), "new");
        let a = key(Some(Path::new("C:/games/one")));
        assert_ne!(a, key(Some(Path::new("C:/games/two"))));
        assert_eq!(a, key(Some(Path::new("C:/Games/ONE"))));
    }

    #[test]
    fn ages_read_as_people_say_them() {
        assert_eq!(ago(100, 130), "a few seconds ago");
        assert_eq!(ago(0, 60), "1 minute ago");
        assert_eq!(ago(0, 7200), "2 hours ago");
        assert_eq!(ago(0, 3 * 86400), "3 days ago");
    }
}
