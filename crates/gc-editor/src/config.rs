//! What the editor remembers between runs: the BIOS folder, the last project, the theme and
//! the UI's size. Kept in
//! the user's config folder (`%APPDATA%\gcstudio`, `~/.config/gcstudio`).

use std::path::PathBuf;

use serde_json::{Value, json};

pub struct Config {
    pub bios_dir: Option<PathBuf>,
    pub last_project: Option<PathBuf>,
    /// Aseprite, when it was chosen by hand.
    pub aseprite: Option<PathBuf>,
    /// The theme, and the UI's size as a zoom factor (`theme.rs`).
    pub theme: crate::theme::Choice,
    pub ui_scale: f32,
}

impl Default for Config {
    fn default() -> Self {
        Config { bios_dir: None, last_project: None, aseprite: None, theme: Default::default(), ui_scale: 1.0 }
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

fn path() -> Option<PathBuf> {
    Some(dir()?.join("config.json"))
}

impl Config {
    pub fn load() -> Config {
        let Some(v) = path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
            return Config::default();
        };
        let p = |k: &str| v[k].as_str().map(PathBuf::from);
        let scale = v["uiScale"].as_f64().map_or(1.0, |s| (s as f32).clamp(0.5, 3.0));
        let theme = crate::theme::Choice::parse(v["theme"].as_str().unwrap_or(""));
        Config { bios_dir: p("bios"), last_project: p("lastProject"), aseprite: p("aseprite"), theme, ui_scale: scale }
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        let v = json!({
            "bios": self.bios_dir,
            "lastProject": self.last_project,
            "aseprite": self.aseprite,
            "theme": self.theme.as_str(),
            "uiScale": self.ui_scale,
        });
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serde_json::to_string_pretty(&v).unwrap());
    }
}
