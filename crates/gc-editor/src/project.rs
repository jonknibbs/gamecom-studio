//! A project as the editor holds it: project-relative path -> file bytes, the same files the
//! compiler and the CLI read (schemas/). A value is never changed in place: edits make a
//! new value that shares the unchanged files, so undo is a list of values.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

pub type Bytes = Arc<Vec<u8>>;

#[derive(Clone, Default)]
pub struct Project {
    /// The folder's name, for titles and exported files.
    pub name: String,
    pub files: Arc<BTreeMap<String, Bytes>>,
}

impl std::fmt::Debug for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Project({}, {} files)", self.name, self.files.len())
    }
}

impl Project {
    pub fn new(name: &str) -> Self {
        Project { name: name.to_owned(), files: Arc::default() }
    }

    /// The same value (not just equal contents): what undo and "unsaved" compare.
    pub fn same(&self, other: &Project) -> bool {
        Arc::ptr_eq(&self.files, &other.files)
    }

    pub fn read_json(&self, path: &str) -> Option<Value> {
        serde_json::from_slice(self.files.get(path)?).ok()
    }

    /// A copy with one file replaced, added or (with None) removed.
    pub fn with_file(&self, path: &str, data: Option<Vec<u8>>) -> Project {
        let mut files = (*self.files).clone();
        match data {
            Some(d) => files.insert(path.to_owned(), Arc::new(d)),
            None => files.remove(path),
        };
        Project { name: self.name.clone(), files: Arc::new(files) }
    }

    /// JSON as project files keep it: two-space indents, key order kept, a final newline.
    pub fn with_json(&self, path: &str, v: &Value) -> Project {
        let mut text = serde_json::to_string_pretty(v).expect("JSON values serialise");
        text.push('\n');
        self.with_file(path, Some(text.into_bytes()))
    }

    /// The files directly in one of the project's folders, sorted.
    pub fn files_in(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.files.keys().filter(|k| k.strip_prefix(&prefix).is_some_and(|r| !r.contains('/'))).cloned().collect()
    }

    /// The files for the compiler.
    pub fn mem_files(&self) -> gc_studio::MemFiles {
        gc_studio::MemFiles(self.files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect())
    }

    /// The cart name from project.json.
    pub fn cart_name(&self) -> String {
        self.read_json("project.json")
            .and_then(|j| j["cart"]["name"].as_str().map(str::to_owned))
            .unwrap_or_else(|| self.name.clone())
    }
}

/// Paths whose contents differ between two projects (added, changed or removed).
pub fn changed_paths(a: &Project, b: &Project) -> Vec<String> {
    let mut out: Vec<String> = b
        .files
        .iter()
        .filter(|(k, v)| a.files.get(*k).is_none_or(|o| !Arc::ptr_eq(o, v) && o != *v))
        .map(|(k, _)| k.clone())
        .collect();
    out.extend(a.files.keys().filter(|k| !b.files.contains_key(*k)).cloned());
    out.sort();
    out
}

/// What a project folder keeps: not build output or hidden files.
fn skip(name: &str) -> bool {
    name.starts_with('.') || name == "build" || name == "node_modules"
}

/// Read the project in a folder.
pub fn read_folder(dir: &Path) -> Result<Project, String> {
    fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Bytes>) -> Result<(), String> {
        let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if skip(&name) {
                continue;
            }
            let path = e.path();
            if path.is_dir() {
                walk(&path, &format!("{prefix}{name}/"), out)?;
            } else {
                let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                out.insert(format!("{prefix}{name}"), Arc::new(data));
            }
        }
        Ok(())
    }
    // Looked for first: a folder that isn't a project (Documents, dropped by mistake) is never
    // read through.
    if !dir.join("project.json").is_file() {
        return Err(format!("{} has no project.json: pick a project's folder", dir.display()));
    }
    let mut files = BTreeMap::new();
    walk(dir, "", &mut files)?;
    let name = dir.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
    Ok(Project { name, files: Arc::new(files) })
}

/// Write the files that differ from `saved` (all of them without it), and delete the ones
/// that were removed. Returns how many paths it touched.
pub fn save_to_folder(dir: &Path, p: &Project, saved: Option<&Project>) -> Result<usize, String> {
    let paths = match saved {
        Some(s) => changed_paths(s, p),
        None => p.files.keys().cloned().collect(),
    };
    for path in &paths {
        let full = dir.join(path);
        match p.files.get(path) {
            Some(data) => {
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                std::fs::write(&full, data.as_slice()).map_err(|e| format!("{}: {e}", full.display()))?;
            }
            None => {
                let _ = std::fs::remove_file(&full);
            }
        }
    }
    Ok(paths.len())
}

/// The folder to save a project called `name` in when `chosen` was picked: `chosen` itself
/// when it is empty, otherwise a new folder in it named after the game, so a project never
/// mixes its files with another's or with whatever else is there.
pub fn target_folder(chosen: &Path, name: &str) -> Result<PathBuf, String> {
    let empty = |d: &Path| std::fs::read_dir(d).map_or(true, |mut r| r.next().is_none());
    if chosen.join("project.json").exists() {
        return Err(format!("{} already holds a project. Choose an empty folder, or one to make the game's folder in.", chosen.display()));
    }
    if empty(chosen) {
        return Ok(chosen.to_owned());
    }
    let sub = chosen.join(folder_name(name));
    if !empty(&sub) {
        return Err(format!("{} already exists. Choose another folder.", sub.display()));
    }
    Ok(sub)
}

/// A game's name as a folder name: no characters Windows refuses, no trailing dots or spaces.
pub fn folder_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_owned();
    if s.is_empty() { "My game".into() } else { s }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn example() -> Project {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
        let mut p = read_folder(&dir).unwrap();
        p.name = "demo".into();
        p
    }

    #[test]
    fn saving_into_a_folder_never_mixes_projects() {
        let root = std::env::temp_dir().join(format!("gcstudio-target-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(target_folder(&root, "Quest").unwrap(), root, "an empty folder is used as it is");
        std::fs::write(root.join("notes.txt"), "x").unwrap();
        assert_eq!(target_folder(&root, "Quest: Part 2?").unwrap(), root.join("Quest_ Part 2_"), "a folder made for it");
        std::fs::create_dir_all(root.join("Quest")).unwrap();
        assert_eq!(target_folder(&root, "Quest").unwrap(), root.join("Quest"), "an empty one already there will do");
        std::fs::write(root.join("Quest").join("a.txt"), "x").unwrap();
        assert!(target_folder(&root, "Quest").is_err(), "a full one won't");
        std::fs::write(root.join("project.json"), "{}").unwrap();
        assert!(target_folder(&root, "Other").unwrap_err().contains("already holds a project"));
        assert_eq!(folder_name(" ..."), "My game");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn edits_share_unchanged_files_and_track_changes() {
        let a = example();
        assert_eq!(a.cart_name(), "DEMO");
        assert!(a.files_in("sprites").contains(&"sprites/hero.json".to_owned()));
        let mut j = a.read_json("project.json").unwrap();
        j["cart"]["name"] = "OTHER".into();
        let b = a.with_json("project.json", &j);
        assert_eq!((a.cart_name(), b.cart_name()), ("DEMO".into(), "OTHER".into()));
        assert!(Arc::ptr_eq(&a.files["icon.png"], &b.files["icon.png"]));
        let c = b.with_file("icon.png", None).with_file("new.txt", Some(vec![1]));
        assert_eq!(changed_paths(&a, &c), ["icon.png", "new.txt", "project.json"]);
        // Same bytes in a new allocation is not a change.
        let d = a.with_file("icon.png", Some(a.files["icon.png"].to_vec()));
        assert!(changed_paths(&a, &d).is_empty());
    }

    #[test]
    fn saves_only_what_changed() {
        let dir = std::env::temp_dir().join(format!("gc-editor-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = example();
        assert_eq!(save_to_folder(&dir, &a, None).unwrap(), a.files.len());
        let b = a.with_file("scenes/extra.json", Some(b"{}".to_vec())).with_file("icon.png", None);
        assert_eq!(save_to_folder(&dir, &b, Some(&a)).unwrap(), 2);
        let back = read_folder(&dir).unwrap();
        assert!(changed_paths(&b, &back).is_empty());
        assert!(read_folder(&dir.join("scenes")).unwrap_err().contains("no project.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
