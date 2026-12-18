//! The libraries (phase 23): the studio's (`library/`), built into the program by
//! `build.rs` so it is there however the editor is run, and My library, the person's own
//! folder (`mylib.rs` saves to it). Their assets are listed from their `asset.json`, and
//! added to a project as copies.
//!
//! An asset is known by its key: its folder from the library's root for the studio's
//! (`sprites/enemies/slime`), and `mine:` before it for My library's (`mine:sprites/frog`).
//!
//! Adding an asset copies its files where its `asset.json` puts them. Whatever is taken in
//! the project is given a new one, as Duplicate does: the file (`slime_2.png`), the id (a
//! fresh `sp_n`), the name ("Slime 2"); and the references inside the copies follow (a scene
//! template's background). What an asset `needs` is added first. Each copy remembers where it
//! came from (`from`: the library, the asset and its revision), for Update. The format is in
//! `docs/studio.md`, The library, the shelf and props.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde_json::{Value, json};

use crate::assets::{self, Kind};
use crate::duplicate::{Fresh, copy_name, swap_ids};
use crate::model;
use crate::project::Project;

include!(concat!(env!("OUT_DIR"), "/library.rs"));

/// The prefix of My library's keys.
pub const MINE: &str = "mine:";

/// A file of the studio's library, by its path from `library/`.
pub fn file(path: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(p, _)| *p == path).map(|(_, b)| *b)
}

/// My library: its folder (None: there is none, as in tests that don't give one) and its
/// files, read when the folder is set and again after each save.
#[derive(Default)]
struct Mine {
    dir: Option<PathBuf>,
    files: Project,
}

fn mine() -> Arc<Mine> {
    MINE_NOW.read().unwrap().clone()
}

static MINE_NOW: std::sync::LazyLock<RwLock<Arc<Mine>>> = std::sync::LazyLock::new(Default::default);

/// Make `dir` My library (None: none), reading what it holds.
pub fn set_my_library(dir: Option<PathBuf>) {
    let files = dir.as_deref().map(read_tree).unwrap_or_default();
    *MINE_NOW.write().unwrap() = Arc::new(Mine { dir, files });
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

static GENERATION: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A number that changes whenever My library is read again: what views that keep its
/// assets compare, to read them again.
pub fn generation() -> usize {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Read My library's folder again (after a save, or when it changed outside).
pub fn reload_my_library() {
    set_my_library(my_library_dir());
}

/// My library's folder, if there is one.
pub fn my_library_dir() -> Option<PathBuf> {
    mine().dir.clone()
}

/// Every file under `dir`, by its path from there (`sprites/frog/frog.png`).
fn read_tree(dir: &Path) -> Project {
    fn walk(dir: &Path, prefix: &str, out: &mut std::collections::BTreeMap<String, Arc<Vec<u8>>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = e.path();
            if path.is_dir() {
                walk(&path, &format!("{prefix}{name}/"), out);
            } else if let Ok(data) = std::fs::read(&path) {
                out.insert(format!("{prefix}{name}"), Arc::new(data));
            }
        }
    }
    let mut files = std::collections::BTreeMap::new();
    walk(dir, "", &mut files);
    Project { name: "My library".into(), files: Arc::new(files) }
}

/// One asset of a library, from its `asset.json`.
#[derive(Clone, Debug)]
pub struct Asset {
    /// Its key: its folder from its library's root, after `mine:` for My library's.
    pub id: String,
    /// Its folder from its library's root: `sprites/enemies/slime`.
    pub local: String,
    /// It's in My library.
    pub mine: bool,
    pub name: String,
    /// `sprite`, `background`, `stamps`, `scene`, `music` or `sound`.
    pub kind: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    /// Each file in its folder, and where it goes in a project.
    pub files: Vec<(String, String)>,
    pub needs: Vec<String>,
    pub revision: u64,
}

/// Every asset in both libraries: the studio's in the order of their folders, then My
/// library's.
pub fn assets() -> Vec<Asset> {
    let mut out: Vec<Asset> = FILES.iter().filter_map(|(p, _)| p.strip_suffix("/asset.json")).filter_map(asset).collect();
    let m = mine();
    out.extend(m.files.files.keys().filter_map(|p| p.strip_suffix("/asset.json")).filter_map(|id| asset(&format!("{MINE}{id}"))));
    out
}

/// The asset with key `key`.
pub fn asset(key: &str) -> Option<Asset> {
    let (mine_, local) = match key.strip_prefix(MINE) {
        Some(l) => (true, l),
        None => (false, key),
    };
    let bytes = if mine_ { mine().files.files.get(&format!("{local}/asset.json"))?.to_vec() } else { file(&format!("{local}/asset.json"))?.to_vec() };
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let strings = |k: &str| v[k].as_array().map_or(vec![], |a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect());
    let prefix = if mine_ { MINE } else { "" };
    Some(Asset {
        id: key.to_owned(),
        local: local.to_owned(),
        mine: mine_,
        name: v["name"].as_str()?.to_owned(),
        kind: v["kind"].as_str()?.to_owned(),
        category: v["category"].as_str().map(str::to_owned),
        tags: strings("tags"),
        files: v["files"].as_object()?.iter().filter_map(|(k, to)| Some((k.clone(), to.as_str()?.to_owned()))).collect(),
        // Needs are of the same library.
        needs: strings("needs").into_iter().map(|n| format!("{prefix}{n}")).collect(),
        revision: v["revision"].as_u64().unwrap_or(1),
    })
}

/// The bytes of one of an asset's files (by its name in the asset's folder).
pub fn bytes(a: &Asset, f: &str) -> Option<Vec<u8>> {
    project_of(a).files.get(&format!("{}/{f}", a.local)).map(|b| b.to_vec())
}

/// The asset's file that ends with `ext`, and where it goes.
fn part(a: &Asset, ext: &str) -> Option<(Vec<u8>, String)> {
    let (f, to) = a.files.iter().find(|(f, _)| f.ends_with(ext))?;
    Some((bytes(a, f)?, to.clone()))
}

/// A sprite's or background's picture file (PNG or Aseprite), and where it goes.
fn picture_part(a: &Asset) -> Option<(Vec<u8>, String)> {
    let (f, to) = a.files.iter().find(|(f, _)| !f.ends_with(".json"))?;
    Some((bytes(a, f)?, to.clone()))
}

/// The studio's library as a project whose files keep their library paths (`sprites/
/// enemies/slime/slime.png`), made once, so the editor's pictures can be made and kept
/// from it.
pub fn as_project() -> &'static Project {
    static P: std::sync::OnceLock<Project> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let files = FILES.iter().map(|(p, b)| ((*p).to_owned(), Arc::new(b.to_vec()))).collect();
        Project { name: "library".into(), files: Arc::new(files) }
    })
}

/// The library an asset is in, as a project of its files by their library paths.
pub fn project_of(a: &Asset) -> Project {
    if a.mine { mine().files.clone() } else { as_project().clone() }
}

/// An asset's JSON file (a sprite's, background's, scene's, song's or sound's).
pub fn json(a: &Asset) -> Option<Value> {
    json_part(a).ok()
}

/// The library paths of an asset's pictures, in order (a stamp set has one a stamp), in
/// `project_of(a)`.
pub fn pictures(a: &Asset) -> Vec<String> {
    a.files.iter().filter(|(f, _)| f.ends_with(".png") || assets::is_aseprite(f)).map(|(f, _)| format!("{}/{f}", a.local)).collect()
}

/// The heading an asset is listed under in the Library view: My library's all under one.
pub fn heading(a: &Asset) -> &'static str {
    if a.mine {
        return "My library";
    }
    match (a.kind.as_str(), a.category.as_deref()) {
        ("sprite", Some("character")) => "Characters",
        ("sprite", Some("enemy")) => "Enemies",
        ("sprite", Some("collectable")) => "Collectables",
        ("sprite", Some("effect")) => "Effects",
        ("sprite", _) => "Objects",
        ("background", _) => "Backgrounds",
        ("stamps", _) => "Stamps",
        ("scene", _) => "Scene templates",
        _ => "Other",
    }
}

/// The headings, in the order the Library view shows them.
pub const HEADINGS: [&str; 9] = ["My library", "Characters", "Enemies", "Objects", "Collectables", "Effects", "Backgrounds", "Stamps", "Scene templates"];

fn json_part(a: &Asset) -> Result<Value, String> {
    let (bytes, _) = part(a, ".json").ok_or_else(|| format!("{} has no JSON file", a.id))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", a.id))
}

/// Where a copy of `a` came from, for its file's `from`.
pub fn from_of(a: &Asset) -> Value {
    json!({ "library": if a.mine { "mine" } else { "studio" }, "asset": a.local, "revision": a.revision })
}

/// The key of the asset a project's file came from (its `from`), if it says.
pub fn key_from(v: &Value) -> Option<String> {
    let f = &v["from"];
    let local = f["asset"].as_str()?;
    Some(if f["library"] == "mine" { format!("{MINE}{local}") } else { local.to_owned() })
}

/// Add the library's asset `id` (its key) to the project. Returns the project and the id of
/// what it added (the sprite's, background's, scene's, song's or sound's; empty for stamps).
pub fn add(p: &Project, id: &str) -> Result<(Project, String), String> {
    let mut ids = vec![];
    let (q, new) = add_with(p, id, &mut ids)?;
    Ok((q, new))
}

/// `add`, with the asset and everything it brought on the shelf.
pub fn add_to_shelf(p: &Project, id: &str) -> Result<(Project, String), String> {
    let mut ids = vec![];
    let (q, new) = add_with(p, id, &mut ids)?;
    let copies: Vec<String> = ids.into_iter().map(|(_, new)| new).collect();
    Ok((crate::shelf::put(&q, &copies), new))
}

/// `add`, gathering each copied asset's (old id, new id) in `ids` for the references of
/// what is added after it.
fn add_with(p: &Project, id: &str, ids: &mut Vec<(String, String)>) -> Result<(Project, String), String> {
    let a = asset(id).ok_or_else(|| format!("The library has no {id}."))?;
    let mut q = p.clone();
    for need in &a.needs {
        q = add_with(&q, need, ids)?.0;
    }
    match a.kind.as_str() {
        "sprite" => picture(&q, &a, Kind::Sprite, ids),
        "background" => picture(&q, &a, Kind::Background, ids),
        "scene" => scene(&q, &a, ids),
        "music" | "sound" => sound(&q, &a, ids),
        "stamps" => {
            // A stamp already in the project with the same name is left as it is.
            for (f, to) in &a.files {
                if f.ends_with(".png")
                    && !q.files.contains_key(to)
                    && let Some(b) = bytes(&a, f)
                {
                    q = q.with_file(to, Some(b));
                }
            }
            Ok((q, String::new()))
        }
        k => Err(format!("{id}: the editor can't add a {k} yet.")),
    }
}

/// A sprite or background: its picture and its JSON, named and numbered to fit.
fn picture(p: &Project, a: &Asset, kind: Kind, ids: &mut Vec<(String, String)>) -> Result<(Project, String), String> {
    let mut v = json_part(a)?;
    let (pic, to) = picture_part(a).ok_or_else(|| format!("{} has no picture", a.id))?;
    let taken: Vec<String> = assets::all(p, kind).iter().map(|x| x.name().to_owned()).collect();
    let name = if taken.contains(&a.name) { copy_name(&a.name, &taken) } else { a.name.clone() };
    let old = v["id"].as_str().unwrap_or("").to_owned();
    let new = fresh_if_taken(p, &old);
    let dir = to.rsplit_once('/').map_or("sprites", |(d, _)| d);
    let ext = to.rsplit_once('.').map_or("png", |(_, e)| e);
    let (src, path) = assets::free_paths(p, dir, &assets::stem_of(&name), ext);
    v["id"] = new.clone().into();
    v["name"] = name.into();
    v["source"] = src.clone().into();
    v["from"] = from_of(a);
    ids.push((old, new.clone()));
    Ok((p.with_file(&src, Some(pic)).with_json(&path, &v), new))
}

/// A song or sound effect: its JSON and its recording, if it has one, named to fit.
fn sound(p: &Project, a: &Asset, ids: &mut Vec<(String, String)>) -> Result<(Project, String), String> {
    let mut v = json_part(a)?;
    let music = a.kind == "music";
    let taken: Vec<String> = crate::music::all(p, music).iter().map(|x| x.name().to_owned()).collect();
    let name = if taken.contains(&a.name) { copy_name(&a.name, &taken) } else { a.name.clone() };
    let old = v["id"].as_str().unwrap_or("").to_owned();
    let new = fresh_if_taken(p, &old);
    let path = crate::music::file_for(p, if music { "music" } else { "sounds" }, &name);
    let mut q = p.clone();
    if let Some((wav, to)) = part(a, ".wav") {
        let dir = to.rsplit_once('/').map_or("sounds", |(d, _)| d);
        let (src, _) = assets::free_paths(&q, dir, &assets::stem_of(&name), "wav");
        q = q.with_file(&src, Some(wav));
        v["sample"] = src.into();
    }
    v["id"] = new.clone().into();
    v["name"] = name.into();
    v["from"] = from_of(a);
    ids.push((old, new.clone()));
    Ok((q.with_json(&path, &v), new))
}

/// A scene template: placed right of the world's scenes, its references to what it needed
/// pointing at their copies.
fn scene(p: &Project, a: &Asset, ids: &mut Vec<(String, String)>) -> Result<(Project, String), String> {
    let v = swap_ids(&json_part(a)?, ids);
    let mut v = v;
    let taken: Vec<String> = model::scenes(p).iter().map(|s| s.name().to_owned()).collect();
    let name = if taken.contains(&a.name) { copy_name(&a.name, &taken) } else { a.name.clone() };
    let old = v["id"].as_str().unwrap_or("").to_owned();
    let new = fresh_if_taken(p, &old);
    let right = model::scenes(p).iter().map(|s| s.scene["world"]["x"].as_i64().unwrap_or(0)).max().map_or(0, |x| x + 240);
    v["id"] = new.clone().into();
    v["name"] = name.clone().into();
    v["world"] = json!({ "x": right, "y": 0 });
    v["from"] = from_of(a);
    ids.push((old, new.clone()));
    Ok((p.with_json(&model::scene_path(p, &name), &v), new))
}

/// `id` if no file of the project uses it, else a fresh one like it.
fn fresh_if_taken(p: &Project, id: &str) -> String {
    let used = p.files.iter().filter(|(k, _)| k.ends_with(".json")).any(|(_, b)| String::from_utf8_lossy(b).contains(&format!("\"{id}\"")));
    if used { Fresh::new(p).like(id) } else { id.to_owned() }
}

/// A stamp of a library the project hasn't got.
pub struct LibraryStamp {
    /// Its set's heading ("Library · Cave", "My library · My stamps").
    pub set: String,
    /// The set's key, and the stamp's file in it.
    pub asset: String,
    pub file: String,
    /// Its path in a project.
    pub to: String,
}

/// The libraries' stamps the project hasn't got, the sets in the libraries' order.
pub fn stamps_missing(p: &Project) -> Vec<LibraryStamp> {
    let mut out = vec![];
    for a in assets().into_iter().filter(|a| a.kind == "stamps") {
        for (f, to) in &a.files {
            if f.ends_with(".png") && !p.files.contains_key(to) {
                let set = if a.mine { format!("My library · {}", a.name) } else { format!("Library · {}", a.name) };
                out.push(LibraryStamp { set, asset: a.id.clone(), file: f.clone(), to: to.clone() });
            }
        }
    }
    out
}

/// Copy a library's stamp into the project at its path.
pub fn add_stamp(p: &Project, s: &LibraryStamp) -> Option<Project> {
    let a = asset(&s.asset)?;
    Some(p.with_file(&s.to, Some(bytes(&a, &s.file)?)))
}

/// The sprite named as the library's asset `id` is (or as one of `also`, older names the
/// kits gave it), added from the library if the project has none: the kits' sprites.
pub fn sprite(p: &Project, id: &str, also: &[&str]) -> (Project, String) {
    let a = asset(id).unwrap_or_else(|| panic!("the library has {id}"));
    let has = model::sprites(p).into_iter().find(|s| s["name"] == a.name.as_str() || also.iter().any(|n| s["name"] == *n));
    if let Some(s) = has {
        return (p.clone(), s["id"].as_str().unwrap_or("").to_owned());
    }
    add(p, id).unwrap_or_else(|e| panic!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(name: &str) -> Project {
        crate::project::read_folder(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name)).unwrap()
    }

    #[test]
    fn the_library_is_built_in() {
        let all = assets();
        assert!(all.len() >= 50, "only {} assets", all.len());
        for kind in ["sprite", "background", "stamps", "scene"] {
            assert!(all.iter().any(|a| a.kind == kind), "no {kind}");
        }
        for a in &all {
            for (f, _) in &a.files {
                assert!(file(&format!("{}/{f}", a.id)).is_some(), "{}: {f} is missing", a.id);
            }
        }
    }

    /// Every sprite and every scene template added to the demo: each lands under a name and
    /// id of its own, and the game still builds.
    #[test]
    fn every_asset_adds_and_the_game_builds() {
        let mut p = example("demo");
        for a in assets().iter().filter(|a| a.kind != "stamps") {
            let (q, id) = add(&p, &a.id).unwrap();
            assert!(!id.is_empty(), "{}", a.id);
            p = q;
        }
        // Twice: the second copies are numbered.
        let (p, hero2) = add(&p, "sprites/characters/hero").unwrap();
        let s = assets::find(&p, Kind::Sprite, &hero2).unwrap();
        assert_eq!(s.name(), "Hero 3", "the demo had a Hero, the library's was Hero 2");
        assert!(s.source().ends_with("hero_3.png"), "{}", s.source());
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    #[test]
    fn a_scene_template_brings_its_background() {
        let p = example("demo");
        let (p, sc) = add(&p, "scenes/cave").unwrap();
        let s = model::scene_by_id(&p, &sc).unwrap();
        let bg = s.scene["background"].as_str().unwrap().to_owned();
        let b = assets::find(&p, Kind::Background, &bg).expect("its background came with it");
        assert_eq!(b.name(), "Cave");
        assert_eq!(s.scene["type"], "platformer");
        // A second one gets a background of its own, as each copy is.
        let (p, sc2) = add(&p, "scenes/cave").unwrap();
        let s2 = model::scene_by_id(&p, &sc2).unwrap();
        assert_ne!(s2.scene["background"], bg.as_str());
        assert_eq!(s2.scene["name"], "Cave 2");
    }

    #[test]
    fn stamps_are_added_once() {
        let p = example("demo");
        let (p, _) = add(&p, "stamps/cave").unwrap();
        assert!(p.files.contains_key("stamps/ladder.png"));
        let n = p.files.len();
        let (p, _) = add(&p, "stamps/cave").unwrap();
        assert_eq!(p.files.len(), n);
    }
}
