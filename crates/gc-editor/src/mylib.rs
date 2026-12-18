//! My library (phase 23, milestone 3b; `docs/studio.md`, My library): the person's own store
//! of assets, shared by all their projects, in the studio library's layout. **Save to My
//! library** writes a sprite, background, song, sound effect or stamp there with its
//! `asset.json`; saving a copy that came from My library again replaces that asset and
//! raises its revision. **Update from My library** (or the studio's) replaces a project's
//! copy when its library has a newer revision, keeping the copy's id, name and files.
//!
//! The folder is `%APPDATA%\gcstudio\library` unless the editor's config chooses another
//! (`App::set_my_library`); `library.rs` reads it.

use std::path::Path;

use serde_json::{Value, json};

use crate::assets;
use crate::library::{self, MINE};
use crate::project::Project;
use crate::shelf;

/// The kind of asset a project folder holds, for `asset.json`.
fn kind_of(folder: &str) -> Option<&'static str> {
    match folder {
        "sprites" => Some("sprite"),
        "backgrounds" => Some("background"),
        "music" => Some("music"),
        "sounds" => Some("sound"),
        _ => None,
    }
}

/// The default folder: in the editor's own folder.
pub fn default_dir() -> Option<std::path::PathBuf> {
    Some(crate::config::dir()?.join("library"))
}

fn write(dir: &Path, rel: &str, data: &[u8]) -> Result<(), String> {
    let full = dir.join(rel);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&full, data).map_err(|e| format!("{}: {e}", full.display()))
}

fn pretty(v: &Value) -> Vec<u8> {
    let mut t = serde_json::to_string_pretty(v).expect("JSON values serialise");
    t.push('\n');
    t.into_bytes()
}

/// The revision My library's asset `local` has, if it's there.
fn revision_in(dir: &Path, local: &str) -> Option<u64> {
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join(local).join("asset.json")).ok()?).ok()?;
    v["revision"].as_u64()
}

/// Save the project's sprite, background, song or sound effect `id` to My library. A copy
/// from My library replaces its asset there (one revision on); anything else becomes a new
/// asset named after it. Returns the project with the copy's `from` pointing at the saved
/// asset (so it's up to date) and the asset's key.
pub fn save(p: &Project, id: &str) -> Result<(Project, String), String> {
    let dir = library::my_library_dir().ok_or("Choose My library's folder first (the Library view).")?;
    let item = shelf::item(p, id).ok_or("It isn't in the game's files.")?;
    let kind = kind_of(item.folder).ok_or("Only sprites, backgrounds, music and sound effects are saved to My library.")?;
    let v = p.read_json(&item.path).ok_or("Its file can't be read.")?;
    if crate::areas::is_area(&v) {
        return Err("An animated area is saved with its background.".into());
    }
    if kind == "background" && !crate::areas::sprites_of(p, id).is_empty() {
        return Err("Backgrounds with animated areas can't be saved to My library yet.".into());
    }
    let stem = assets::stem_of(&item.name);
    // The same asset again when it came from My library and is still there.
    let local = match (&v["from"]["library"], v["from"]["asset"].as_str()) {
        (l, Some(a)) if l == "mine" && revision_in(&dir, a).is_some() && a.starts_with(&format!("{}/", item.folder)) => a.to_owned(),
        _ => (1..)
            .map(|n| if n == 1 { format!("{}/{stem}", item.folder) } else { format!("{}/{stem}_{n}", item.folder) })
            .find(|l| !dir.join(l).exists())
            .unwrap(),
    };
    let leaf = local.rsplit('/').next().unwrap_or(&stem).to_owned();
    let revision = revision_in(&dir, &local).map_or(1, |r| r + 1);
    // The asset's own copy of the file: no `from`, and its other files at their project paths.
    let mut saved = v.clone();
    if let Some(o) = saved.as_object_mut() {
        o.remove("from");
    }
    let mut files = serde_json::Map::new();
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    for key in ["source", "sample"] {
        let Some(path) = v[key].as_str() else { continue };
        let data = p.files.get(path).ok_or_else(|| format!("{path} is missing"))?;
        let ext = path.rsplit_once('.').map_or("png", |(_, e)| e);
        let name = format!("{leaf}.{ext}");
        let to = format!("{}/{name}", path.rsplit_once('/').map_or(item.folder, |(d, _)| d));
        saved[key] = to.clone().into();
        files.insert(name.clone(), to.into());
        out.push((name, data.to_vec()));
    }
    let json_name = format!("{leaf}.json");
    files.insert(json_name.clone(), format!("{}/{json_name}", item.folder).into());
    out.push((json_name, pretty(&saved)));
    let asset = json!({
        "format": "gcs-asset", "version": 1, "id": local, "name": item.name, "kind": kind,
        "revision": revision, "files": files,
    });
    // A folder saved again holds only this revision's files.
    let folder = dir.join(&local);
    if folder.is_dir() {
        let _ = std::fs::remove_dir_all(&folder);
    }
    for (name, data) in &out {
        write(&dir, &format!("{local}/{name}"), data)?;
    }
    write(&dir, &format!("{local}/asset.json"), &pretty(&asset))?;
    library::reload_my_library();
    let mut copy = v;
    copy["from"] = json!({ "library": "mine", "asset": local, "revision": revision });
    Ok((p.with_json(&item.path, &copy), format!("{MINE}{local}")))
}

/// The set My library's stamps are saved in.
pub const STAMP_SET: &str = "stamps/my_stamps";

/// Save the project's stamp at `path` to My library's stamp set (one revision on).
pub fn save_stamp(p: &Project, path: &str) -> Result<String, String> {
    let dir = library::my_library_dir().ok_or("Choose My library's folder first (the Library view).")?;
    let data = p.files.get(path).ok_or("The stamp is gone.")?;
    let name = path.rsplit('/').next().unwrap_or(path).to_owned();
    let file = dir.join(STAMP_SET).join("asset.json");
    let mut asset: Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        json!({ "format": "gcs-asset", "version": 1, "id": STAMP_SET, "name": "My stamps", "kind": "stamps", "revision": 0, "files": {} })
    });
    asset["revision"] = (asset["revision"].as_u64().unwrap_or(0) + 1).into();
    asset["files"][&name] = path.into();
    write(&dir, &format!("{STAMP_SET}/{name}"), data)?;
    write(&dir, &format!("{STAMP_SET}/asset.json"), &pretty(&asset))?;
    library::reload_my_library();
    Ok(name.trim_end_matches(".png").replace('_', " "))
}

/// The library asset a project's file came from, when the library has a newer revision.
pub fn newer(v: &Value) -> Option<library::Asset> {
    let a = library::asset(&library::key_from(v)?)?;
    (a.revision > v["from"]["revision"].as_u64().unwrap_or(0)).then_some(a)
}

/// Replace the project's copy `id` with its library's newer revision: the library's file,
/// keeping the copy's id, name and file paths (so whatever uses it still does), and its
/// picture or recording. One undo step.
pub fn update(p: &Project, id: &str) -> Result<Project, String> {
    let item = shelf::item(p, id).ok_or("It isn't in the game's files.")?;
    let v = p.read_json(&item.path).ok_or("Its file can't be read.")?;
    let a = newer(&v).ok_or("Its library has nothing newer.")?;
    let mut next = library::json(&a).ok_or("The library's copy can't be read.")?;
    let mut q = p.clone();
    for key in ["source", "sample"] {
        let Some(lib_path) = next[key].as_str().map(str::to_owned) else { continue };
        let (f, _) = a.files.iter().find(|(_, to)| *to == lib_path).ok_or_else(|| format!("{lib_path} is missing from the library"))?;
        let data = library::bytes(&a, f).ok_or_else(|| format!("{f} is missing from the library"))?;
        // Kept where the copy had it when the kind of file is the same.
        let ext = lib_path.rsplit_once('.').map_or("", |(_, e)| e);
        let path = match v[key].as_str() {
            Some(old) if old.ends_with(&format!(".{ext}")) => old.to_owned(),
            Some(old) => {
                q = q.with_file(old, None);
                let (dir, stem) = old.rsplit_once('/').unwrap_or((item.folder, old));
                assets::free_paths(&q, dir, stem.rsplit_once('.').map_or(stem, |(s, _)| s), ext).0
            }
            None => assets::free_paths(&q, item.folder, &assets::stem_of(&item.name), ext).0,
        };
        q = q.with_file(&path, Some(data));
        next[key] = path.into();
    }
    next["id"] = v["id"].clone();
    next["name"] = v["name"].clone();
    next["from"] = library::from_of(&a);
    Ok(q.with_json(&item.path, &next))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// My library in a temp folder of its own, for one test at a time (it's the process's),
    /// none again when the test ends.
    struct Held(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

    impl Drop for Held {
        fn drop(&mut self) {
            library::set_my_library(None);
        }
    }

    fn mine(name: &str) -> (Held, std::path::PathBuf) {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gcstudio-mylib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        library::set_my_library(Some(dir.clone()));
        (Held(guard), dir)
    }

    fn demo() -> Project {
        crate::project::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")).unwrap()
    }

    fn sprite_id(p: &Project, name: &str) -> String {
        model_sprites(p).into_iter().find(|s| s["name"] == name).unwrap()["id"].as_str().unwrap().to_owned()
    }

    fn model_sprites(p: &Project) -> Vec<Value> {
        crate::model::sprites(p)
    }

    #[test]
    fn a_sprite_is_saved_and_added_to_another_game() {
        let (_g, dir) = mine("sprite");
        let p = demo();
        let old = sprite_id(&p, "Old man");
        let (p, key) = save(&p, &old).unwrap();
        assert_eq!(key, "mine:sprites/old_man");
        assert!(dir.join("sprites/old_man/asset.json").is_file() && dir.join("sprites/old_man/old_man.png").is_file());
        let a = library::asset(&key).unwrap();
        assert_eq!((a.kind.as_str(), a.revision, a.name.as_str()), ("sprite", 1, "Old man"));
        assert_eq!(library::heading(&a), "My library");
        assert!(newer(&p.read_json(&shelf::item(&p, &old).unwrap().path).unwrap()).is_none(), "the copy is the saved one");
        // The asset.json validates as the studio's do, and so does the copy's `from`.
        let v: Value = serde_json::from_slice(&std::fs::read(dir.join("sprites/old_man/asset.json")).unwrap()).unwrap();
        assert_eq!(v["files"]["old_man.png"], "sprites/old_man.png");

        // Into a new game: a copy named as it is, remembering where it came from.
        let fresh = crate::template::blank_project("Other");
        let (q, new) = library::add(&fresh, &key).unwrap();
        let copy = q.read_json(&shelf::item(&q, &new).unwrap().path).unwrap();
        assert!(copy["name"].as_str().unwrap().starts_with("Old man"), "{}", copy["name"]);
        assert_eq!(copy["from"], json!({ "library": "mine", "asset": "sprites/old_man", "revision": 1 }));
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn saved_again_it_is_a_newer_revision_that_other_copies_update_to() {
        let (_g, dir) = mine("update");
        let p = demo();
        let old = sprite_id(&p, "Old man");
        let (p, key) = save(&p, &old).unwrap();
        // Another game takes a copy, then the first changes the sprite and saves it again.
        let (other, copy) = library::add(&crate::template::blank_project("Other"), &key).unwrap();
        let p = assets::set_all_origins(&p, &old, 3, 4);
        let (p, key2) = save(&p, &old).unwrap();
        assert_eq!(key2, key, "the same asset");
        assert_eq!(library::asset(&key).unwrap().revision, 2);
        assert!(newer(&p.read_json(&shelf::item(&p, &old).unwrap().path).unwrap()).is_none());
        let path = shelf::item(&other, &copy).unwrap().path;
        assert!(newer(&other.read_json(&path).unwrap()).is_some(), "the other game's copy is older");
        let other = update(&other, &copy).unwrap();
        let v = other.read_json(&path).unwrap();
        assert_eq!(v["id"], copy.as_str(), "its id is kept");
        assert_eq!(v["from"]["revision"], 2);
        let frame = &v["animations"]["idle"]["facings"].as_object().unwrap().values().next().unwrap()[0];
        assert_eq!(frame["origin"], json!({ "x": 3, "y": 4 }));
        assert!(newer(&v).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_song_and_a_stamp_are_saved() {
        let (_g, dir) = mine("song");
        let (p, id) = crate::music::add_music(&demo(), "Theme");
        let (p, key) = save(&p, &id).unwrap();
        assert_eq!(library::asset(&key).unwrap().kind, "music");
        let (q, new) = library::add(&crate::template::blank_project("Other"), &key).unwrap();
        assert_eq!(crate::music::find(&q, &new).unwrap().name(), "Theme");
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));

        let (p, path) = assets::add_stamp(&p, &gc_studio::image::Pens { w: 8, h: 8, px: vec![2; 64] });
        assert_eq!(save_stamp(&p, &path).unwrap(), "stamp 1");
        let missing = library::stamps_missing(&crate::template::blank_project("Other"));
        let s = missing.iter().find(|s| s.set == "My library · My stamps").expect("on the Stamp list");
        assert_eq!(s.to, "stamps/stamp_1.png");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn without_a_folder_saving_says_so() {
        let (_g, _) = mine("none");
        library::set_my_library(None);
        let p = demo();
        let e = save(&p, &sprite_id(&p, "Hero")).unwrap_err();
        assert!(e.contains("Choose My library's folder"), "{e}");
    }
}
