//! What the editor remembers between runs: the BIOS folder, the projects opened lately, the
//! window's place and size, the panels' sizes, the theme and the UI's size, the version that last ran, and
//! the update check's setting. Kept in the user's config folder
//! (`%APPDATA%\gcstudio\config.json`, `~/.config/gcstudio/config.json`).
//!
//! A config is written only when it has a file (`Config::file`): the gcstudio binary gives it
//! the user's (`App::enable_preferences`); tests read the user's (for the BIOS folder) but
//! write nothing there, or use a file of their own (`App::use_config`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// Projects kept in the Recent list.
pub const RECENT: usize = 10;

pub struct Config {
    pub bios_dir: Option<PathBuf>,
    /// The projects opened lately, the latest first.
    pub recent: Vec<Recent>,
    /// Aseprite, when it was chosen by hand.
    pub aseprite: Option<PathBuf>,
    /// The theme, and the UI's size as a zoom factor (`theme.rs`).
    pub theme: crate::theme::Choice,
    pub ui_scale: f32,
    /// The window as it was last closed.
    pub window: Option<Window>,
    /// The sizes the person gave the resizable panels, by name (`panel_sizes.rs`).
    pub panels: BTreeMap<String, f32>,
    /// The version that last ran (What's new shows once after it changes).
    pub seen: Option<String>,
    /// My library's folder, when one was chosen (else `mylib::default_dir`).
    pub library_dir: Option<PathBuf>,
    /// Look for a newer version at start, at most once a day (`update.rs`; on unless turned
    /// off), when it last looked (seconds since 1970), and the newer version it last offered
    /// (a check at start doesn't offer the same one twice).
    pub check_updates: bool,
    pub update_checked: u64,
    pub update_offered: Option<String>,
    /// Where the config is written (None: it isn't).
    pub file: Option<PathBuf>,
}

/// A project opened lately: its folder and when (seconds since 1970).
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub dir: PathBuf,
    pub opened: u64,
}

impl Recent {
    /// What the Recent list calls it: its folder's name.
    pub fn name(&self) -> String {
        self.dir.file_name().map_or_else(|| self.dir.display().to_string(), |n| n.to_string_lossy().into_owned())
    }
}

/// The window's place and size in points, and whether it was maximised.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub maximized: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { bios_dir: None, recent: vec![], aseprite: None, theme: Default::default(), ui_scale: 1.0, window: None, panels: BTreeMap::new(), seen: None, library_dir: None, check_updates: true, update_checked: 0, update_offered: None, file: None }
    }
}

/// The editor's own folder in the user's config folder: the config, recovery copies and
/// crash reports.
pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("gcstudio"))
}

/// The user's config file.
pub fn default_file() -> Option<PathBuf> {
    Some(dir()?.join("config.json"))
}

/// Whether two paths name one folder (Windows paths ignore case).
fn same_dir(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase().replace('\\', "/") == b.to_string_lossy().to_lowercase().replace('\\', "/")
}

impl Config {

    /// The config in `file`, written back there (a missing or damaged file: the defaults).
    pub fn read(file: &Path) -> Config {
        let v = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
        let mut c = Config::from_value(&v);
        c.file = Some(file.to_owned());
        c
    }

    pub fn from_value(v: &Value) -> Config {
        let p = |k: &str| v[k].as_str().map(PathBuf::from);
        let scale = v["uiScale"].as_f64().map_or(1.0, |s| (s as f32).clamp(0.5, 3.0));
        let theme = crate::theme::Choice::parse(v["theme"].as_str().unwrap_or(""));
        let mut recent: Vec<Recent> = v["recent"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| Some(Recent { dir: PathBuf::from(r["dir"].as_str()?), opened: r["opened"].as_u64().unwrap_or(0) }))
            .take(RECENT)
            .collect();
        // Configs from before the Recent list kept only the last project.
        if recent.is_empty()
            && let Some(last) = p("lastProject")
        {
            recent.push(Recent { dir: last, opened: 0 });
        }
        let w = &v["window"];
        let f = |k: &str| w[k].as_f64().map(|n| n as f32);
        let window = match (f("x"), f("y"), f("w"), f("h")) {
            (Some(x), Some(y), Some(w_), Some(h)) if w_ >= 200.0 && h >= 150.0 => Some(Window { x, y, w: w_, h, maximized: w["maximized"].as_bool().unwrap_or(false) }),
            _ => None,
        };
        let panels = v["panels"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, s)| Some((k.clone(), s.as_f64().filter(|s| (20.0..=4000.0).contains(s))? as f32)))
            .collect();
        let seen = v["seenVersion"].as_str().map(str::to_owned);
        let check_updates = v["checkUpdates"].as_bool().unwrap_or(true);
        let update_checked = v["updateChecked"].as_u64().unwrap_or(0);
        let update_offered = v["updateOffered"].as_str().map(str::to_owned);
        Config { bios_dir: p("bios"), recent, aseprite: p("aseprite"), theme, ui_scale: scale, window, panels, seen, library_dir: p("library"), check_updates, update_checked, update_offered, file: None }
    }

    pub fn to_value(&self) -> Value {
        json!({
            "bios": self.bios_dir,
            "recent": self.recent.iter().map(|r| json!({ "dir": r.dir, "opened": r.opened })).collect::<Vec<_>>(),
            "aseprite": self.aseprite,
            "theme": self.theme.as_str(),
            "uiScale": self.ui_scale,
            "window": self.window.map(|w| json!({ "x": w.x, "y": w.y, "w": w.w, "h": w.h, "maximized": w.maximized })),
            "panels": self.panels,
            "seenVersion": self.seen,
            "library": self.library_dir,
            "checkUpdates": self.check_updates,
            "updateChecked": self.update_checked,
            "updateOffered": self.update_offered,
        })
    }

    /// Write it to its file, if it has one.
    pub fn save(&self) {
        let Some(path) = &self.file else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serde_json::to_string_pretty(&self.to_value()).unwrap());
    }

    /// The project in `dir` was opened or saved just now: first in the Recent list.
    pub fn remember(&mut self, dir: &Path, now: u64) {
        self.recent.retain(|r| !same_dir(&r.dir, dir));
        self.recent.insert(0, Recent { dir: dir.to_owned(), opened: now });
        self.recent.truncate(RECENT);
        self.save();
    }

    /// Take a project off the Recent list.
    pub fn forget(&mut self, dir: &Path) {
        self.recent.retain(|r| !same_dir(&r.dir, dir));
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_its_file() {
        let file = std::env::temp_dir().join(format!("gcstudio-config-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut c = Config::read(&file);
        assert!(c.recent.is_empty() && c.window.is_none(), "a missing file: the defaults");
        c.theme = crate::theme::Choice::Light;
        c.ui_scale = 1.25;
        c.window = Some(Window { x: 10.0, y: 20.0, w: 1300.0, h: 900.0, maximized: true });
        c.seen = Some("0.1.0".into());
        c.panels.insert("nav".into(), 260.0);
        assert!(c.check_updates, "updates are looked for unless turned off");
        (c.check_updates, c.update_checked, c.update_offered) = (false, 1234, Some("0.2.0".into()));
        c.remember(Path::new("C:/games/one"), 100);
        c.remember(Path::new("C:/games/two"), 200);
        c.remember(Path::new("C:/Games/ONE"), 300); // the same folder again: moved to the top
        let back = Config::read(&file);
        assert_eq!(back.recent.iter().map(|r| r.opened).collect::<Vec<_>>(), [300, 200]);
        assert_eq!(back.recent[0].name(), "ONE");
        assert_eq!((back.theme, back.ui_scale, back.window), (c.theme, 1.25, c.window));
        assert_eq!(back.seen.as_deref(), Some("0.1.0"));
        assert_eq!(back.panels.get("nav"), Some(&260.0));
        assert_eq!((back.check_updates, back.update_checked, back.update_offered.as_deref()), (false, 1234, Some("0.2.0")));
        let mut back = back;
        back.forget(Path::new("c:\\games\\two"));
        assert_eq!(Config::read(&file).recent.len(), 1);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn keeps_ten_and_reads_the_old_last_project() {
        let mut c = Config::default();
        for i in 0..15 {
            c.remember(Path::new(&format!("C:/g/{i}")), i);
        }
        assert_eq!(c.recent.len(), RECENT);
        assert_eq!(c.recent[0].name(), "14");
        let old = Config::from_value(&json!({ "lastProject": "C:/g/old", "window": { "x": 0, "y": 0, "w": 10, "h": 10 } }));
        assert_eq!(old.recent[0].dir, PathBuf::from("C:/g/old"));
        assert!(old.window.is_none(), "a window too small to use is ignored");
    }

    #[test]
    fn a_config_without_a_file_writes_nothing() {
        let c = Config::default();
        c.save(); // no file: nothing to do, and no panic
        assert!(c.file.is_none());
    }
}
