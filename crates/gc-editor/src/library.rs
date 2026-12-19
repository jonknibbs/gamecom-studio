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
//!
//! Scripts, actors and scenes (milestone 3c) bring what they use: their `needs` are added
//! first (each once), and the game variables, flags and constants they use (`variables`)
//! are matched to the game's by a `Mapping` (the variables dialog's choices: one of the
//! game's, or a new one), then every id in the copies is changed to the game's at once. The
//! ids a copy defines (a scene's actors, triggers and variables; an actor's variables; a
//! script's parameters) are kept where the game hasn't got them, else made fresh, and its
//! events numbered afresh. An actor goes into a scene (`place_actor`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde_json::{Value, json};

use crate::assets::{self, Kind};
use crate::duplicate::{Fresh, copy_name, renumber_events, swap_ids};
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
    /// One line on what it does (an actor's), from `about`.
    pub about: Option<String>,
    pub category: Option<String>,
    pub tags: Vec<String>,
    /// Each file in its folder, and where it goes in a project.
    pub files: Vec<(String, String)>,
    pub needs: Vec<String>,
    pub revision: u64,
    /// The game variables, flags and constants its files use (its needs' are theirs).
    pub variables: Vec<LibVar>,
}

/// A game variable, flag or constant an asset's files use, as its `asset.json` lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct LibVar {
    /// The id its files use.
    pub id: String,
    pub name: String,
    /// `number`, `flag` or `constant`.
    pub kind: String,
    /// The rest of its entry (initial, min, max, description; a constant's value), for a new
    /// one.
    pub def: Value,
}

/// What a library's variable becomes in the game: one of the game's (by id), or a new one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Use(String),
    New,
}

/// The choices, by the library's variable id; one left out takes its default.
pub type Mapping = BTreeMap<String, Choice>;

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
        about: v["about"].as_str().map(str::to_owned),
        category: v["category"].as_str().map(str::to_owned),
        tags: strings("tags"),
        files: v["files"].as_object()?.iter().filter_map(|(k, to)| Some((k.clone(), to.as_str()?.to_owned()))).collect(),
        // Needs are of the same library.
        needs: strings("needs").into_iter().map(|n| format!("{prefix}{n}")).collect(),
        revision: v["revision"].as_u64().unwrap_or(1),
        variables: v["variables"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| {
                let mut def = x.clone();
                let o = def.as_object_mut()?;
                let id = o.remove("id")?.as_str()?.to_owned();
                let name = o.remove("name")?.as_str()?.to_owned();
                let kind = o.remove("kind")?.as_str()?.to_owned();
                Some(LibVar { id, name, kind, def })
            })
            .collect(),
    })
}

/// The variables an asset and everything it needs use, each once.
pub fn variables_of(key: &str) -> Vec<LibVar> {
    let mut out: Vec<LibVar> = vec![];
    let mut seen = vec![];
    let mut todo = vec![key.to_owned()];
    while let Some(k) = todo.pop() {
        if seen.contains(&k) {
            continue;
        }
        let Some(a) = asset(&k) else { continue };
        seen.push(k);
        for v in a.variables {
            if !out.iter().any(|o| o.id == v.id) {
                out.push(v);
            }
        }
        todo.extend(a.needs);
    }
    out
}

/// The game's variables of a kind (`number`, `flag` or `constant`): id and name.
pub fn game_vars(p: &Project, kind: &str) -> Vec<(String, String)> {
    let pj = model::project_json(p);
    let (table, want) = if kind == "constant" { ("constants", None) } else { ("variables", Some(kind)) };
    pj[table]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, x)| want.is_none_or(|k| x["kind"].as_str().unwrap_or("number") == k))
        .map(|(id, x)| (id.clone(), x["name"].as_str().unwrap_or(id).to_owned()))
        .collect()
}

/// A library variable's default: the game's of the same name and kind, else a new one.
pub fn default_choice(p: &Project, v: &LibVar) -> Choice {
    game_vars(p, &v.kind).into_iter().find(|(_, n)| *n == v.name).map_or(Choice::New, |(id, _)| Choice::Use(id))
}

/// `name`, or the first `name_2`, `name_3`... no variable, constant or parameter of the game
/// (nor `also`) has.
fn free_name(p: &Project, name: &str, also: &mut Vec<String>) -> String {
    let ok = |n: &str, also: &Vec<String>| model::check_name(p, "", n).is_ok() && !also.iter().any(|a| a == n);
    let out = if ok(name, also) {
        name.to_owned()
    } else {
        let base = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
        let base = if base.is_empty() { "v" } else { base };
        (2..).map(|n| format!("{base}_{n}")).find(|n| ok(n, also)).unwrap()
    };
    also.push(out.clone());
    out
}

/// What adding gathers: each id changed (old, new) for the references of what's added after,
/// each asset added (its key and its copy's id) so a need is added once, and what to tell
/// people.
#[derive(Default)]
pub struct Adding {
    ids: Vec<(String, String)>,
    done: Vec<(String, String)>,
    /// Needs the game already had a copy of (key, the copy's id): not shelved with the rest.
    reused: Vec<(String, String)>,
    /// Things worth saying once it's added (a door to a scene the game hasn't got).
    pub notes: Vec<String>,
}

/// The game's variables for `vars` by `mapping`: each matched to one of the game's or made
/// new (named as the library's, numbered if that's taken), its id change noted.
fn settle_vars(p: &Project, vars: &[LibVar], mapping: &Mapping, ad: &mut Adding) -> Project {
    let mut q = p.clone();
    let mut names = vec![];
    for v in vars {
        let choice = mapping.get(&v.id).cloned().unwrap_or_else(|| default_choice(&q, v));
        if let Choice::Use(id) = &choice
            && game_vars(&q, &v.kind).iter().any(|(g, _)| g == id)
        {
            ad.ids.push((v.id.clone(), id.clone()));
            continue;
        }
        let id = fresh_if_taken(&q, &v.id);
        let name = free_name(&q, &v.name, &mut names);
        let mut def = v.def.clone();
        if !def.is_object() {
            def = json!({});
        }
        def["name"] = name.into();
        let table = if v.kind == "constant" { "constants" } else { "variables" };
        if v.kind != "constant" {
            def["kind"] = v.kind.clone().into();
        }
        q = model::update_project_json(&q, |j| {
            if !j[table].is_object() {
                j[table] = json!({});
            }
            j[table][&id] = def;
        });
        ad.ids.push((v.id.clone(), id));
    }
    q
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

/// An asset's files where a project puts them, as a project of their own.
pub fn placed(a: &Asset) -> Project {
    let files = a.files.iter().filter_map(|(f, to)| Some((to.clone(), Arc::new(bytes(a, f)?)))).collect();
    Project { name: a.name.clone(), files: Arc::new(files) }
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
    let mut out: Vec<String> = a.files.iter().filter(|(f, _)| f.ends_with(".png") || assets::is_aseprite(f)).map(|(f, _)| format!("{}/{f}", a.local)).collect();
    // A layered background shows its flattened picture, not a layer's.
    if a.kind == "background" {
        out.sort_by_key(|f| !f.ends_with(".flat.png"));
        out.retain(|f| !f.contains("/stamps/"));
    }
    out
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
        ("actor", _) => "Actors",
        ("script", _) => "Scripts",
        _ => "Other",
    }
}

/// The headings, in the order the Library view shows them.
pub const HEADINGS: [&str; 10] = ["My library", "Characters", "Enemies", "Objects", "Collectables", "Effects", "Actors", "Backgrounds", "Stamps", "Scene templates"];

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
    add_mapped(p, id, &Mapping::new()).map(|(q, new, _)| (q, new))
}

/// `add`, its variables matched by `mapping`. Also returns what's worth telling people.
pub fn add_mapped(p: &Project, id: &str, mapping: &Mapping) -> Result<(Project, String, Vec<String>), String> {
    // The game's copy on the shelf (a starter's) is taken off it, not copied again.
    if let Some(a) = asset(id)
        && let Some(copy) = copy_in(p, &a).filter(|c| crate::shelf::on_shelf(p, c))
    {
        return Ok((crate::shelf::add_to_game(p, &copy), copy, vec!["It was on the shelf: the game's copy is in the game now.".to_owned()]));
    }
    let mut ad = Adding::default();
    let q = settle_vars(p, &variables_of(id), mapping, &mut ad);
    let (q, new) = add_with(&q, id, &mut ad)?;
    Ok((q, new, ad.notes))
}

/// `add`, with the asset and everything it brought on the shelf.
pub fn add_to_shelf(p: &Project, id: &str) -> Result<(Project, String), String> {
    add_to_shelf_mapped(p, id, &Mapping::new()).map(|(q, new, _)| (q, new))
}

/// `add_to_shelf`, its variables matched by `mapping`.
pub fn add_to_shelf_mapped(p: &Project, id: &str, mapping: &Mapping) -> Result<(Project, String, Vec<String>), String> {
    // Already on the shelf: nothing to copy.
    if let Some(a) = asset(id)
        && let Some(copy) = copy_in(p, &a).filter(|c| crate::shelf::on_shelf(p, c))
    {
        return Ok((p.clone(), copy, vec!["The game already had it on the shelf.".to_owned()]));
    }
    let mut ad = Adding::default();
    let q = settle_vars(p, &variables_of(id), mapping, &mut ad);
    let (q, new) = add_with(&q, id, &mut ad)?;
    let copies: Vec<String> = ad.done.iter().map(|(_, new)| new.clone()).collect();
    Ok((crate::shelf::put(&q, &copies), new, ad.notes))
}

/// Put the library's actor `key` in `scene` at (x, y), with what it needs (into the game),
/// its variables matched by `mapping`. Returns the project, the actor's id and what's worth
/// telling people.
pub fn place_actor(p: &Project, key: &str, scene: &str, (x, y): (i64, i64), mapping: &Mapping) -> Result<(Project, String, Vec<String>), String> {
    let a = asset(key).filter(|a| a.kind == "actor").ok_or_else(|| format!("The library has no actor {key}."))?;
    model::scene_by_id(p, scene).ok_or("The scene is gone.")?;
    let mut ad = Adding::default();
    let mut q = settle_vars(p, &variables_of(key), mapping, &mut ad);
    for need in &a.needs {
        q = need_with(&q, need, &mut ad)?;
    }
    let file = json_part(&a)?;
    let old = file["id"].as_str().unwrap_or("a_actor").to_owned();
    let mut own = vec![old.clone()];
    own.extend(keys(&file["actor"], "variables"));
    let pairs = rekey(&mut Fresh::new(&q), &own);
    let new = pairs[0].1.clone();
    let mut all = ad.ids.clone();
    all.extend(pairs);
    let mut actor = swap_ids(&file["actor"], &all);
    rename_locals(&q, &mut actor, &mut vec![]);
    renumber_events(&q, &mut actor);
    actor["x"] = x.into();
    actor["y"] = y.into();
    actor["from"] = from_of(&a);
    let q = model::update_scene(&q, scene, |s| {
        if !s["actors"].is_object() {
            s["actors"] = json!({});
        }
        s["actors"][&new] = actor;
    });
    Ok((q, new, ad.notes))
}

/// The keys of the object at `v[k]`.
fn keys(v: &Value, k: &str) -> Vec<String> {
    v[k].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// Each of `olds` kept where the game hasn't got it, else a fresh id like it.
fn rekey(fresh: &mut Fresh, olds: &[String]) -> Vec<(String, String)> {
    let kept: Vec<bool> = olds.iter().map(|o| fresh.keep(o)).collect();
    olds.iter().zip(kept).map(|(o, k)| (o.clone(), if k { o.clone() } else { fresh.like(o) })).collect()
}

/// The names of the local variables in `v["variables"]` that the game has made free.
fn rename_locals(p: &Project, v: &mut Value, also: &mut Vec<String>) {
    if let Some(vars) = v.get_mut("variables").and_then(Value::as_object_mut) {
        for x in vars.values_mut() {
            let name = x["name"].as_str().unwrap_or("v").to_owned();
            x["name"] = free_name(p, &name, also).into();
        }
    }
}

/// Add the asset `id` (each once), its needs first, noting what it changed in `ad`.
fn add_with(p: &Project, id: &str, ad: &mut Adding) -> Result<(Project, String), String> {
    if let Some((_, new)) = ad.done.iter().chain(&ad.reused).find(|(k, _)| k == id) {
        return Ok((p.clone(), new.clone()));
    }
    let a = asset(id).ok_or_else(|| format!("The library has no {id}."))?;
    let mut q = p.clone();
    for need in &a.needs {
        q = need_with(&q, need, ad)?;
    }
    let ids = &mut ad.ids;
    let (q, new) = match a.kind.as_str() {
        "sprite" => picture(&q, &a, Kind::Sprite, ids),
        "background" => picture(&q, &a, Kind::Background, ids),
        "scene" => scene(&q, &a, ad),
        "script" => script(&q, &a, ids),
        "actor" => Err(format!("{} is an actor: it's placed in a scene.", a.name)),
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
    }?;
    if !new.is_empty() {
        ad.done.push((id.to_owned(), new.clone()));
    }
    Ok((q, new))
}

/// What an asset needs: the game's copy of it when it has one as new (a second key uses the
/// first's sprite), else a copy added.
fn need_with(p: &Project, key: &str, ad: &mut Adding) -> Result<Project, String> {
    if let Some(a) = asset(key)
        && let Some(copy) = copy_in(p, &a)
    {
        if !ad.reused.iter().any(|(k, _)| k == key) {
            let lib_id = json_part(&a).ok().and_then(|v| v["id"].as_str().map(str::to_owned)).unwrap_or_default();
            ad.ids.push((lib_id, copy.clone()));
            ad.reused.push((key.to_owned(), copy));
        }
        return Ok(p.clone());
    }
    Ok(add_with(p, key, ad)?.0)
}

/// Whether the game has a copy of the library's asset `key` (in it or on the shelf).
pub fn has_copy(p: &Project, key: &str) -> bool {
    asset(key).is_some_and(|a| copy_in(p, &a).is_some())
}

/// The id of the game's copy of `a` at its revision or newer, if it has one.
fn copy_in(p: &Project, a: &Asset) -> Option<String> {
    let lib = if a.mine { "mine" } else { "studio" };
    crate::shelf::items(p).into_iter().find_map(|i| {
        let v = p.read_json(&i.path)?;
        (v["from"]["library"] == lib && v["from"]["asset"] == a.local.as_str() && v["from"]["revision"].as_u64().unwrap_or(0) >= a.revision).then_some(i.id)
    })
}

/// A custom script: its id and parameters kept where they're free, its parameters' names
/// made free, its events numbered afresh, named to fit.
fn script(p: &Project, a: &Asset, ids: &mut Vec<(String, String)>) -> Result<(Project, String), String> {
    let file = json_part(a)?;
    let old = file["id"].as_str().unwrap_or("scr").to_owned();
    let mut own = vec![old.clone()];
    own.extend(file["params"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str().map(str::to_owned)));
    let pairs = rekey(&mut Fresh::new(p), &own);
    let new = pairs[0].1.clone();
    let mut all = ids.clone();
    all.extend(pairs);
    let mut v = swap_ids(&file, &all);
    let mut names = vec![];
    for x in v["params"].as_array_mut().into_iter().flatten() {
        let name = x["name"].as_str().unwrap_or("param").to_owned();
        x["name"] = free_name(p, &name, &mut names).into();
    }
    renumber_events(p, &mut v["script"]);
    let taken: Vec<String> = model::custom_scripts(p).iter().map(|s| s.name().to_owned()).collect();
    let name = if taken.contains(&a.name) { copy_name(&a.name, &taken) } else { a.name.clone() };
    v["id"] = new.clone().into();
    v["name"] = name.clone().into();
    v["from"] = from_of(a);
    ids.push((old, new.clone()));
    Ok((p.with_json(&model::file_for(p, "scripts", &name), &v), new))
}

/// The scenes the game hasn't got that `v`'s scene changes go to.
fn missing_scenes(p: &Project, v: &Value, own: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            if o.get("type").and_then(Value::as_str) == Some("scene.change")
                && let Some(s) = o.get("scene").and_then(Value::as_str)
                && s != own
                && model::scene_by_id(p, s).is_none()
                && !out.iter().any(|x| x == s)
            {
                out.push(s.to_owned());
            }
            o.values().for_each(|x| missing_scenes(p, x, own, out));
        }
        Value::Array(a) => a.iter().for_each(|x| missing_scenes(p, x, own, out)),
        _ => {}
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
    v["from"] = from_of(a);
    ids.push((old, new.clone()));
    // A layered background: each layer's picture and the stamps it places come too.
    if kind == Kind::Background && crate::layers::is_layered(&v) {
        let stem = path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".json").to_owned();
        let (q, v) = crate::layers::take_files(&placed(a), &v, p.clone(), &stem);
        return Ok((q.with_json(&path, &v), new));
    }
    v["source"] = src.clone().into();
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
fn scene(p: &Project, a: &Asset, ad: &mut Adding) -> Result<(Project, String), String> {
    let file = json_part(a)?;
    let old = file["id"].as_str().unwrap_or("").to_owned();
    // What it defines: itself, its variables, actors (and theirs), triggers and areas.
    let mut own = vec![old.clone()];
    own.extend(keys(&file, "variables"));
    for (k, actor) in file["actors"].as_object().into_iter().flatten() {
        own.push(k.clone());
        own.extend(keys(actor, "variables"));
    }
    for map in ["triggers", "touchRegions", "animatedAreas"] {
        own.extend(keys(&file, map));
    }
    own.extend(crate::duplicate::prop_ids(&file));
    let pairs = rekey(&mut Fresh::new(p), &own);
    let new = pairs[0].1.clone();
    let mut all = ad.ids.clone();
    all.extend(pairs);
    let mut v = swap_ids(&file, &all);
    let mut names = vec![];
    rename_locals(p, &mut v, &mut names);
    if let Some(actors) = v.get_mut("actors").and_then(Value::as_object_mut) {
        actors.values_mut().for_each(|x| rename_locals(p, x, &mut names));
    }
    renumber_events(p, &mut v);
    let mut gone = vec![];
    missing_scenes(p, &v, &new, &mut gone);
    if !gone.is_empty() {
        ad.notes.push(format!("{} goes to {} this game hasn't got: choose others in its scripts (the problems say where).", a.name, if gone.len() == 1 { "a scene" } else { "scenes" }));
    }
    let ids = &mut ad.ids;
    let taken: Vec<String> = model::scenes(p).iter().map(|s| s.name().to_owned()).collect();
    let name = if taken.contains(&a.name) { copy_name(&a.name, &taken) } else { a.name.clone() };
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
        for kind in ["sprite", "background", "stamps", "scene", "actor"] {
            assert!(all.iter().any(|a| a.kind == kind), "no {kind}");
        }
        for a in &all {
            for (f, _) in &a.files {
                assert!(file(&format!("{}/{f}", a.id)).is_some(), "{}: {f} is missing", a.id);
            }
        }
    }

    /// Every picture of the studio's library is the console's: only the four shades (each
    /// pixel one of the four greys, fully solid or fully clear), and its kind's sizes: a
    /// sprite's frames inside its picture, 8 to 64 pixels in steps of 8; a background 200x160
    /// or more, in steps of 8; a stamp whole 8-pixel cells, a terrain a sheet of 5 by 3.
    #[test]
    fn every_picture_has_the_four_shades_and_fits_its_kind() {
        let greys = [0u8, 85, 170, 255];
        let mut pictures = 0;
        for a in assets().iter().filter(|a| !a.mine) {
            let json = json(a);
            for (f, _) in a.files.iter().filter(|(f, _)| f.ends_with(".png")) {
                let what = format!("{}/{f}", a.id);
                let img = gc_studio::image::decode_image(&bytes(a, f).unwrap()).unwrap_or_else(|e| panic!("{what}: {e}"));
                pictures += 1;
                for px in &img.px {
                    assert!(px[3] == 0 || (px[3] == 255 && px[0] == px[1] && px[1] == px[2] && greys.contains(&px[0])), "{what}: {px:?} isn't one of the four shades");
                }
                let (w, h) = (img.w, img.h);
                match a.kind.as_str() {
                    "sprite" => {
                        let v = json.as_ref().unwrap_or_else(|| panic!("{what}: no sprite file"));
                        let frames = v["animations"].as_object().unwrap().values().flat_map(|an| an["facings"].as_object().into_iter().flat_map(|f| f.values())).flat_map(|l| l.as_array().into_iter().flatten());
                        for fr in frames {
                            let (x, y, fw, fh) = crate::assets::frame_rect(fr, None);
                            assert!(x + fw <= w && y + fh <= h, "{what}: a frame outside the picture");
                            assert!((8..=64).contains(&fw) && (8..=64).contains(&fh) && fw % 8 == 0 && fh % 8 == 0, "{what}: a {fw}x{fh} frame");
                        }
                    }
                    "background" => assert!(w >= 200 && h >= 160 && w % 8 == 0 && h % 8 == 0, "{what}: {w}x{h}"),
                    "stamps" => {
                        assert!(w % 8 == 0 && h % 8 == 0, "{what}: {w}x{h}");
                        let c = crate::stamps::find(&crate::template::blank_project("T"), &a.files.iter().find(|(g, _)| g == f).unwrap().1);
                        if let Some(c) = c.filter(|c| c.terrain) {
                            assert!(crate::stamps::terrain_cell(&c).is_some(), "{what}: a terrain's sheet is 5 by 3 cells");
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(pictures >= 80, "only {pictures} pictures");
    }

    /// Every sprite and every scene template added to the demo: each lands under a name and
    /// id of its own, and the game still builds.
    #[test]
    fn every_asset_adds_and_the_game_builds() {
        let mut p = example("demo");
        for a in assets().iter().filter(|a| !matches!(a.kind.as_str(), "stamps" | "actor")) {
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

    /// The library's backgrounds are drawn in layers (the ground, then paths and water, then
    /// scenery): each comes into a game with its own layer files, flattening to its picture,
    /// and its scenery can be moved off the ground with the ground whole under it.
    #[test]
    fn the_library_backgrounds_come_in_layers() {
        let mut p = example("demo");
        for a in assets().iter().filter(|a| a.kind == "background" && !a.mine) {
            let (q, id) = add(&p, &a.id).unwrap();
            p = q;
            let b = assets::find(&p, Kind::Background, &id).unwrap();
            let list = crate::layers::list(&b.v);
            assert!(crate::layers::is_layered(&b.v) && list.len() >= 2, "{}: {} layers", a.id, list.len());
            for f in crate::layers::files_of(&b.v) {
                assert!(p.files.contains_key(&f), "{}: {f}", a.id);
            }
            assert!(pictures(a)[0].ends_with(".flat.png"), "{}: its card shows the whole picture", a.id);
            let flat = crate::layers::flatten(&p, &b.v).unwrap();
            assert_eq!(crate::images::convert_pens(&p, &b.v).unwrap(), flat, "{}", a.id);
            // The top layer (scenery) moved away: the ground under it is whole.
            let top = list.last().unwrap();
            let moved = crate::layers::nudge(&p, &id, &top.id, 400, 0).unwrap();
            let moved = crate::layers::settle(&p, &moved);
            let under = crate::layers::flatten(&moved, &assets::find(&moved, Kind::Background, &id).unwrap().v).unwrap();
            let ground = crate::layers::layer_pens(&p, &list[0], flat.w, flat.h).unwrap();
            assert!(!under.px.contains(&crate::layers::CLEAR), "{}: no holes", a.id);
            if list.len() == 2 {
                assert_eq!(under, ground, "{}: only the ground left", a.id);
            }
        }
        assert!(crate::layers::stale(&p).is_empty());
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
        // A second one uses the same background: the game has it already.
        let (p, sc2) = add(&p, "scenes/cave").unwrap();
        let s2 = model::scene_by_id(&p, &sc2).unwrap();
        assert_eq!(s2.scene["background"], bg.as_str());
        assert_eq!(s2.scene["name"], "Cave 2");
        assert_ne!(sc2, sc, "a scene of its own");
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

    /// Every actor of the studio's placed in the demo's room, with its variables by default:
    /// each brings its sprite once, the game builds, and a second of the same kind uses the
    /// same variables.
    #[test]
    fn every_actor_is_placed_and_the_game_builds() {
        let mut p = example("demo");
        let actors: Vec<Asset> = assets().into_iter().filter(|a| a.kind == "actor").collect();
        assert!(actors.len() >= 4, "{actors:?}");
        for a in &actors {
            let (q, id, _) = place_actor(&p, &a.id, "sc_room", (60, 60), &Mapping::new()).unwrap();
            let actor = &model::scene_by_id(&q, "sc_room").unwrap().scene["actors"][&id];
            assert_eq!(actor["x"], 60);
            assert_eq!(actor["from"]["asset"], a.local.as_str());
            p = q;
        }
        let (q, _, _) = place_actor(&p, "actors/key", "sc_room", (80, 60), &Mapping::new()).unwrap();
        assert_eq!(game_vars(&q, "number").len(), game_vars(&p, "number").len(), "keys is matched by name, not made again");
        let keys = model::sprites(&q).into_iter().filter(|s| s["name"].as_str().unwrap_or("").starts_with("Key")).count();
        assert_eq!(keys, 1, "the second key uses the first's sprite");
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    /// The variables dialog's choices: the shopkeeper's coins mapped to the game's own number,
    /// its potions made new; its local variable's name made free.
    #[test]
    fn variables_map_to_the_games() {
        let p = example("demo");
        let vars = variables_of("actors/shopkeeper");
        assert_eq!(vars.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["coins", "potions"]);
        assert_eq!(default_choice(&p, &vars[0]), Choice::New);
        let mut m = Mapping::new();
        m.insert("v_coins".into(), Choice::Use("v_talks".into()));
        let (q, id, _) = place_actor(&p, "actors/shopkeeper", "sc_room", (60, 60), &m).unwrap();
        let actor = model::scene_by_id(&q, "sc_room").unwrap().scene["actors"][&id].to_string();
        assert!(actor.contains("\"v_talks\"") && actor.contains("{$v_talks}"), "coins is the game's talks: {actor}");
        let potions = game_vars(&q, "number").into_iter().find(|(_, n)| n == "potions").expect("potions made");
        assert!(actor.contains(&format!("{{${}}}", potions.0)));
        assert!(game_vars(&q, "number").iter().all(|(_, n)| n != "coins"), "no coins made");
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        // Placed again, its local "choice" is taken, so it's another name.
        let (r, id2, _) = place_actor(&q, "actors/shopkeeper", "sc_room", (90, 60), &m).unwrap();
        let second = &model::scene_by_id(&r, "sc_room").unwrap().scene["actors"][&id2];
        let local = second["variables"].as_object().unwrap().values().next().unwrap()["name"].as_str().unwrap().to_owned();
        assert_eq!(local, "choice_2");
        gc_studio::build(&r.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    #[test]
    fn adding_what_the_shelf_has_takes_it_off_the_shelf() {
        let p = crate::starter::new_game("T", crate::starter::Starter::TopDown);
        let old_man = copy_in(&p, &asset("sprites/characters/old_man").unwrap()).expect("the starter shelved the Old man");
        let house = copy_in(&p, &asset("scenes/house_inside").unwrap()).expect("and House inside");
        assert!(crate::shelf::on_shelf(&p, &old_man) && crate::shelf::on_shelf(&p, &house));
        let (sprites, scenes, files) = (model::sprites(&p).len(), model::scenes(&p).len(), p.files.len());
        // Added: the shelf's copy, no second one.
        let (q, id, notes) = add_mapped(&p, "sprites/characters/old_man", &Mapping::new()).unwrap();
        assert_eq!(id, old_man);
        assert!(!crate::shelf::on_shelf(&q, &old_man));
        assert_eq!(model::sprites(&q).len(), sprites, "no Old man 2");
        assert_eq!(notes.len(), 1, "it says so");
        let (q, id) = add(&q, "scenes/house_inside").unwrap();
        assert_eq!(id, house);
        assert!(!crate::shelf::on_shelf(&q, &house));
        assert_eq!(model::scenes(&q).len(), scenes, "no House inside 2");
        assert_eq!(q.files.len(), files, "nothing copied");
        // Shelving what's already shelved changes nothing.
        let bat = copy_in(&p, &asset("sprites/enemies/bat").unwrap()).expect("the starter shelved the Bat");
        let (r, id) = add_to_shelf(&p, "sprites/enemies/bat").unwrap();
        assert_eq!((id, r.files), (bat, p.files.clone()));
        // Something already in the game is copied again, to change on its own.
        let (r, id) = add(&q, "sprites/characters/old_man").unwrap();
        assert_ne!(id, old_man);
        assert_eq!(model::sprites(&r).len(), sprites + 1);
    }

    #[test]
    fn a_placed_actor_stands_where_it_can_be_talked_to() {
        let p = crate::starter::new_game("T", crate::starter::Starter::TopDown);
        let (p, house) = add(&p, "scenes/house_inside").unwrap();
        let (x, y) = model::free_spot(&p, &house);
        let s = model::scene_by_id(&p, &house).unwrap().scene;
        // Not behind the table (it's at cells 10-14, rows 9-10): the floor in front is clear.
        for px in [x - 6, x + 5] {
            for py in [y - 12, y - 1, y + 4, y + 14] {
                assert!(!model::is_solid(&s, px as usize / 8, py as usize / 8), "({x}, {y}): a wall at ({px}, {py})");
            }
        }
        let (p, keeper, _) = place_actor(&p, "actors/shopkeeper", &house, (x, y), &Mapping::new()).unwrap();
        let (x2, y2) = model::free_spot(&p, &house);
        assert!((x2 - x).abs().max((y2 - y).abs()) >= 28, "the next one clear of {keeper}: ({x2}, {y2})");
    }

    #[test]
    fn a_door_into_house_inside_arrives_at_its_doorway() {
        // House inside has no opening in its left wall: its doorway is in the bottom one.
        let p = crate::starter::new_game("T", crate::starter::Starter::TopDown);
        let field = model::project_json(&p)["start"]["scene"].as_str().unwrap().to_owned();
        let house = copy_in(&p, &asset("scenes/house_inside").unwrap()).unwrap();
        let (p, door) = model::add_trigger(&p, &field, 184, 64, 16, 32);
        let (x, y) = model::default_arrival(&p, &field, &door, &house);
        assert!((80..120).contains(&x) && y >= 120, "just inside the doorway (cells 10-13 of the bottom row): {x}, {y}");
    }

    #[test]
    fn ids_swap_all_at_once() {
        let v = json!({ "a": "v_1", "b": "say {$v_2} and {$v_1}", "v_2": ["v_2", "x"] });
        let ids = vec![("v_1".to_owned(), "v_2".to_owned()), ("v_2".to_owned(), "v_3".to_owned())];
        assert_eq!(swap_ids(&v, &ids), json!({ "a": "v_2", "b": "say {$v_3} and {$v_2}", "v_3": ["v_3", "x"] }));
    }
}
