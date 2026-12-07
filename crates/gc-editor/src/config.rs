//! What the editor remembers between runs: the BIOS folder and the last project. Kept in
//! the user's config folder (`%APPDATA%\gcstudio`, `~/.config/gcstudio`).

use std::path::PathBuf;

use serde_json::{Value, json};

#[derive(Default)]
pub struct Config {
    pub bios_dir: Option<PathBuf>,
    pub last_project: Option<PathBuf>,
    /// Aseprite, when it was chosen by hand.
    pub aseprite: Option<PathBuf>,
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

fn path() -> Option<PathBuf> {
    Some(dir()?.join("config.json"))
}

impl Config {
    pub fn load() -> Config {
        let Some(v) = path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
            return Config::default();
        };
        let p = |k: &str| v[k].as_str().map(PathBuf::from);
        Config { bios_dir: p("bios"), last_project: p("lastProject"), aseprite: p("aseprite") }
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        let v = json!({ "bios": self.bios_dir, "lastProject": self.last_project, "aseprite": self.aseprite });
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serde_json::to_string_pretty(&v).unwrap());
    }
}
