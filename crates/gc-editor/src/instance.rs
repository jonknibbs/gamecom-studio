//! One window a project: each running editor says which project it has open, so opening that
//! project again brings its window forward instead of opening a second copy.
//!
//! Each window keeps three files in a folder of the editor's own (`%APPDATA%\gcstudio\
//! instances`), named by its id (the process id): `ID.lock`, which it holds locked while it
//! runs (so a window that crashed leaves a lock anyone can take: its files are stale);
//! `ID.project`, the folder of the project it has open (empty: none); and `ID.raise`, which
//! another window writes to ask it to come forward. Files only: no sockets, nothing on the
//! network.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often a window looks for `ID.raise`.
const POLL: Duration = Duration::from_millis(250);

/// The folder the windows' files are kept in.
pub fn default_root() -> Option<PathBuf> {
    Some(crate::config::dir()?.join("instances"))
}

/// This window's entry, held while it runs.
pub struct Instance {
    root: PathBuf,
    id: u32,
    /// Locked while it lives.
    _lock: File,
    /// The project it last said it had open.
    project: Option<PathBuf>,
}

/// A folder, as two windows compare it: the whole path, without case on Windows.
fn key(dir: &Path) -> String {
    let full = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned());
    let s = full.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/');
    if cfg!(windows) { s.to_lowercase() } else { s.to_owned() }
}

impl Instance {
    /// This window's entry, `id` its own (the process id; tests use others).
    pub fn start(root: &Path, id: u32) -> std::io::Result<Instance> {
        fs::create_dir_all(root)?;
        // A window gone before, with this id (ids are reused): its project goes first, so no
        // one takes the new lock, free for a moment, for its own stale one and clears it.
        let _ = fs::remove_file(root.join(format!("{id}.project")));
        let _ = fs::remove_file(root.join(format!("{id}.raise")));
        let lock = File::create(root.join(format!("{id}.lock")))?;
        lock.lock()?;
        fs::write(root.join(format!("{id}.project")), "")?;
        Ok(Instance { root: root.to_owned(), id, _lock: lock, project: None })
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    /// The folder the windows' files are kept in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Say which project this window has open (None: none). Written only when it changes.
    pub fn set_project(&mut self, dir: Option<&Path>) {
        if self.project.as_deref() == dir {
            return;
        }
        self.project = dir.map(Path::to_owned);
        // The whole path: another window, started elsewhere, reads it from its own folder.
        let full = dir.map(|d| fs::canonicalize(d).unwrap_or_else(|_| d.to_owned()));
        let _ = fs::write(self.root.join(format!("{}.project", self.id)), full.map(|d| d.to_string_lossy().into_owned()).unwrap_or_default());
    }

    /// Another window with the project in `dir` open (not this one).
    pub fn find(&self, dir: &Path) -> Option<u32> {
        find(&self.root, dir, Some(self.id))
    }

    /// Whether another window asked this one to come forward (once: the ask is taken).
    pub fn take_raise(&self) -> bool {
        fs::remove_file(self.root.join(format!("{}.raise", self.id))).is_ok()
    }

    /// Look for asks to come forward, on a thread of its own: each one brings the window
    /// forward (and wakes it to draw).
    pub fn watch(root: PathBuf, id: u32, ctx: egui::Context) {
        let raise = root.join(format!("{id}.raise"));
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(POLL);
                if fs::remove_file(&raise).is_ok() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
                    ctx.request_repaint();
                }
            }
        });
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        for ext in ["project", "raise", "lock"] {
            let _ = fs::remove_file(self.root.join(format!("{}.{ext}", self.id)));
        }
    }
}

/// A running window (other than `not`) with the project in `dir` open. A window's files left
/// behind by one that's gone (its lock free) are cleared away.
pub fn find(root: &Path, dir: &Path, not: Option<u32>) -> Option<u32> {
    let want = key(dir);
    let entries = fs::read_dir(root).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".project").and_then(|n| n.parse::<u32>().ok()) else { continue };
        if Some(id) == not {
            continue;
        }
        if !alive(root, id) {
            for ext in ["project", "raise", "lock"] {
                let _ = fs::remove_file(root.join(format!("{id}.{ext}")));
            }
            continue;
        }
        let project = fs::read_to_string(e.path()).unwrap_or_default();
        if !project.is_empty() && key(Path::new(&project)) == want {
            return Some(id);
        }
    }
    None
}

/// Whether window `id` still runs: its lock is held.
fn alive(root: &Path, id: u32) -> bool {
    let Ok(f) = File::open(root.join(format!("{id}.lock"))) else { return false };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(_) => true,
    }
}

/// Ask window `id` (its process) to come forward. Windows lets only the program in front bring
/// a window forward, so this one, in front, lets it first.
pub fn raise(root: &Path, id: u32) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn AllowSetForegroundWindow(process: u32) -> i32;
        }
        // SAFETY: a plain call with a number; it fails harmlessly for a process that's gone.
        unsafe {
            AllowSetForegroundWindow(id);
        }
    }
    let _ = fs::write(root.join(format!("{id}.raise")), "");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gcstudio-instances-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    /// A window says what it has open; another finds it there (case and a trailing slash
    /// aside), asks it forward, and the first sees the ask once. Closed, it's found no more.
    #[test]
    fn a_window_is_found_by_its_project_and_raised() {
        let r = root("find");
        let game = r.join("Games/Demo");
        fs::create_dir_all(&game).unwrap();
        let mut a = Instance::start(&r, 1).unwrap();
        let b = Instance::start(&r, 2).unwrap();
        assert_eq!(b.find(&game), None, "nothing open yet");
        a.set_project(Some(&game));
        assert_eq!(b.find(&game), Some(1));
        let written = fs::read_to_string(r.join("1.project")).unwrap();
        assert!(Path::new(&written).is_absolute(), "the whole path: {written}");
        let loose = format!("{}/", game.display());
        let loose = if cfg!(windows) { loose.to_uppercase() } else { loose };
        assert_eq!(b.find(Path::new(&loose)), Some(1), "the same folder written another way");
        assert_eq!(a.find(&game), None, "not itself");
        assert!(!a.take_raise());
        raise(&r, a.id());
        assert!(a.take_raise());
        assert!(!a.take_raise(), "once");
        a.set_project(None);
        assert_eq!(b.find(&game), None, "closed the project");
        a.set_project(Some(&game));
        drop(a);
        assert_eq!(b.find(&game), None, "the window closed");
        drop(b);
        let _ = fs::remove_dir_all(&r);
    }

    /// A new window with the id of one that crashed starts clean: its old project is gone.
    #[test]
    fn a_reused_id_starts_clean() {
        let r = root("reused");
        fs::create_dir_all(&r).unwrap();
        fs::write(r.join("9.project"), "C:/old/game").unwrap();
        fs::write(r.join("9.raise"), "").unwrap();
        let a = Instance::start(&r, 9).unwrap();
        assert_eq!(fs::read_to_string(r.join("9.project")).unwrap(), "");
        assert!(!a.take_raise(), "no old ask");
        drop(a);
        let _ = fs::remove_dir_all(&r);
    }

    /// Files left by a window that crashed (its lock not held) don't count, and are cleared.
    #[test]
    fn a_crashed_window_is_cleared_away() {
        let r = root("stale");
        let game = r.join("g");
        fs::create_dir_all(&game).unwrap();
        fs::write(r.join("7.lock"), "").unwrap();
        fs::write(r.join("7.project"), game.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(find(&r, &game, None), None);
        assert!(!r.join("7.project").exists() && !r.join("7.lock").exists());
        let _ = fs::remove_dir_all(&r);
    }
}
