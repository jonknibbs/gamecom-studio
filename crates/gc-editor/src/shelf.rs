//! The shelf (phase 23, milestone 3a; `docs/studio.md`, The shelf): assets whose files are in
//! the project but not in the game, listed by id in project.json's `shelf`. The build skips
//! them, so they cost nothing; Add to game and Take out of game move an asset between the
//! two, keeping its files.
//!
//! The game's files are every JSON file whose id isn't shelved, and project.json. Something
//! uses an asset when one of the game's files names its id. An edit that makes the game name
//! a shelved asset (an actor given a shelved sprite, a shelved song played) takes it off the
//! shelf in the same step (`settle`, from `History::apply`), so choosing it is adding it.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::model;
use crate::project::{Project, changed_paths};

/// The folders of what can be shelved, and what each holds, for people.
pub const FOLDERS: [(&str, &str); 6] =
    [("sprites", "sprite"), ("backgrounds", "background"), ("music", "music"), ("sounds", "sound"), ("scripts", "script"), ("scenes", "scene")];

/// The ids on the shelf, in project.json's order.
pub fn list(p: &Project) -> Vec<String> {
    shelf_of(&model::project_json(p))
}

fn shelf_of(project: &Value) -> Vec<String> {
    project["shelf"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_owned)).collect()
}

pub fn on_shelf(p: &Project, id: &str) -> bool {
    list(p).iter().any(|s| s == id)
}

/// The project with its shelf set to `ids` (the key goes when it's empty).
fn with_list(p: &Project, ids: &[String]) -> Project {
    model::update_project_json(p, |j| match j.as_object_mut() {
        Some(o) if ids.is_empty() => {
            o.remove("shelf");
        }
        Some(o) => {
            o.insert("shelf".into(), ids.iter().cloned().map(Value::from).collect());
        }
        None => {}
    })
}

/// A shelvable file of the project: its path, id, name and folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub path: String,
    pub id: String,
    pub name: String,
    /// One of `FOLDERS`' folders.
    pub folder: &'static str,
}

/// Every file that can be shelved, in the folders' order.
pub fn items(p: &Project) -> Vec<Item> {
    let mut out = vec![];
    for (folder, _) in FOLDERS {
        for path in p.files_in(folder).into_iter().filter(|f| f.ends_with(".json")) {
            let Some(v) = p.read_json(&path) else { continue };
            let Some(id) = v["id"].as_str() else { continue };
            out.push(Item { id: id.to_owned(), name: v["name"].as_str().unwrap_or(id).to_owned(), path, folder });
        }
    }
    out
}

pub fn item(p: &Project, id: &str) -> Option<Item> {
    items(p).into_iter().find(|i| i.id == id)
}

/// The shelf's assets in one folder, in the shelf's order.
pub fn shelved_in(p: &Project, folder: &str) -> Vec<Item> {
    let all = items(p);
    list(p).iter().filter_map(|id| all.iter().find(|i| i.id == *id && i.folder == folder).cloned()).collect()
}

/// Every string a file names: its own id (the root's `id`) and project.json's shelf aside.
fn names(v: &Value, root: bool, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) => {
            out.insert(s.clone());
        }
        Value::Array(a) => a.iter().for_each(|x| names(x, false, out)),
        Value::Object(o) => {
            for (k, x) in o {
                if root && (k == "id" || k == "shelf") {
                    continue;
                }
                names(x, false, out);
            }
        }
        _ => {}
    }
}

fn names_in(p: &Project, path: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if let Some(v) = p.read_json(path) {
        names(&v, true, &mut out);
    }
    out
}

/// Whether a file is one of the game's: project.json, or a shelvable file not on the shelf.
fn in_game(p: &Project, shelf: &[String], path: &str) -> bool {
    if path == "project.json" {
        return true;
    }
    if !FOLDERS.iter().any(|(f, _)| path.strip_prefix(f).is_some_and(|r| r.starts_with('/'))) || !path.ends_with(".json") {
        return false;
    }
    match p.read_json(path).as_ref().and_then(|v| v["id"].as_str().map(str::to_owned)) {
        Some(id) => !shelf.contains(&id),
        None => false,
    }
}

/// What in the game uses `id`, for people: "the game's settings", a scene ("Room", or
/// "Room: Old man" for an actor), "the script hello", a sprite, background or song by name.
pub fn uses(p: &Project, id: &str) -> Vec<String> {
    let shelf = list(p);
    let mut out = vec![];
    let mut paths: Vec<String> = vec!["project.json".into()];
    paths.extend(items(p).into_iter().filter(|i| i.id != id).map(|i| i.path));
    for path in paths {
        if !in_game(p, &shelf, &path) || !names_in(p, &path).contains(id) {
            continue;
        }
        let Some(v) = p.read_json(&path) else { continue };
        let name = v["name"].as_str().unwrap_or("?").to_owned();
        if path == "project.json" {
            out.push("the game's settings".into());
        } else if path.starts_with("scenes/") {
            let actors: Vec<String> = v["actors"]
                .as_object()
                .into_iter()
                .flat_map(|o| o.values())
                .filter(|a| {
                    let mut n = BTreeSet::new();
                    names(a, false, &mut n);
                    n.contains(id)
                })
                .map(|a| format!("{name}: {}", a["name"].as_str().unwrap_or("an actor")))
                .collect();
            if actors.is_empty() { out.push(name) } else { out.extend(actors) }
        } else if path.starts_with("scripts/") {
            out.push(format!("the script {name}"));
        } else {
            out.push(name);
        }
    }
    out
}

/// Put assets on the shelf (ids already there stay where they are).
pub fn put(p: &Project, ids: &[String]) -> Project {
    let mut shelf = list(p);
    for id in ids {
        if !id.is_empty() && !shelf.contains(id) {
            shelf.push(id.clone());
        }
    }
    with_list(p, &shelf)
}

/// Take an asset out of the game onto the shelf, its files kept. Refused, naming them, while
/// something in the game uses it.
pub fn take_out(p: &Project, id: &str) -> Result<Project, String> {
    let users = uses(p, id);
    if !users.is_empty() {
        return Err(format!("It's used by {}: change those first.", users.join(", ")));
    }
    Ok(put(p, &[id.to_owned()]))
}

/// Add a shelved asset to the game, with the shelved assets it names (a scene's background
/// and sprites, a script's songs), so the game never names something on the shelf.
pub fn add_to_game(p: &Project, id: &str) -> Project {
    let mut shelf = list(p);
    let mut todo = vec![id.to_owned()];
    while let Some(id) = todo.pop() {
        let Some(at) = shelf.iter().position(|s| *s == id) else { continue };
        shelf.remove(at);
        if let Some(i) = item(p, &id) {
            todo.extend(names_in(p, &i.path).into_iter().filter(|n| shelf.contains(n)));
        }
    }
    with_list(p, &shelf)
}

/// `next`, with any shelved asset that an edit (from `before`) made the game name taken off
/// the shelf: what `History::apply` keeps every change to.
pub fn settle(before: &Project, next: Project) -> Project {
    let shelf = list(&next);
    if shelf.is_empty() {
        return next;
    }
    let mut named: Vec<String> = vec![];
    for path in changed_paths(before, &next) {
        if !in_game(&next, &shelf, &path) {
            continue;
        }
        let was = names_in(before, &path);
        named.extend(names_in(&next, &path).into_iter().filter(|n| shelf.contains(n) && !was.contains(n)));
    }
    // An asset just added to the game brings what it names, as Add to game does.
    for id in list(before).iter().filter(|id| !shelf.contains(id)) {
        if let Some(i) = item(&next, id) {
            named.extend(names_in(&next, &i.path).into_iter().filter(|n| shelf.contains(n)));
        }
    }
    named.into_iter().fold(next, |q, id| if on_shelf(&q, &id) { add_to_game(&q, &id) } else { q })
}

/// The shelved id a build problem names (`"sp_hero_2" is on the shelf`), for its fix.
pub fn named_by(message: &str) -> Option<&str> {
    let rest = message.strip_suffix("\" is on the shelf")?;
    Some(&rest[rest.rfind('"')? + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Project {
        crate::project::read_folder(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")).unwrap()
    }

    fn builds(p: &Project) -> Result<gc_studio::Build, String> {
        gc_studio::build(&p.mem_files()).map_err(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))
    }

    #[test]
    fn taking_out_is_refused_while_used() {
        let p = demo();
        let hero = model::project_json(&p)["player"]["sprite"].as_str().unwrap().to_owned();
        let e = take_out(&p, &hero).unwrap_err();
        assert!(e.contains("the game's settings"), "{e}");
        let old = model::sprites(&p).into_iter().find(|s| s["name"] == "Old man").unwrap();
        let e = take_out(&p, old["id"].as_str().unwrap()).unwrap_err();
        assert!(e.contains(": "), "names the scene and the actor: {e}");
        // A background used by the demo's scenes.
        let bg = model::backgrounds(&p)[0]["id"].as_str().unwrap().to_owned();
        assert!(take_out(&p, &bg).is_err());
    }

    #[test]
    fn a_shelved_library_sprite_builds_and_comes_back() {
        let (p, id) = crate::library::add(&demo(), "sprites/enemies/slime").unwrap();
        let p = take_out(&p, &id).unwrap();
        assert_eq!(list(&p), std::slice::from_ref(&id));
        assert!(model::project_json(&p)["shelf"].is_array());
        builds(&p).unwrap();
        let q = add_to_game(&p, &id);
        assert!(list(&q).is_empty());
        assert!(model::project_json(&q).get("shelf").is_none(), "an empty shelf leaves no key");
        assert!(q.files.keys().eq(p.files.keys()), "the files are kept both ways");
    }

    /// A shelved asset costs nothing: the cart and the budget are as if it weren't there.
    #[test]
    fn a_shelved_asset_changes_neither_the_cart_nor_the_budget() {
        let p = demo();
        let (q, slime) = crate::library::add(&p, "sprites/enemies/slime").unwrap();
        let (q, cave) = crate::library::add(&q, "scenes/cave").unwrap();
        let bg = model::scene_by_id(&q, &cave).unwrap().scene["background"].as_str().unwrap().to_owned();
        let shelved = put(&q, &[slime, cave, bg]);
        let (a, b) = (builds(&p).unwrap(), builds(&shelved).unwrap());
        assert!(a.rom == b.rom, "the same cart");
        assert_eq!(a.usage, b.usage, "the same budget");
        // Not shelved, they cost something.
        assert_ne!(builds(&q).unwrap().usage, a.usage);
    }

    /// Take out, then Add to game: the files come back as they were, an edit and all.
    #[test]
    fn taken_out_and_added_back_an_edited_copy_is_kept() {
        let (p, id) = crate::library::add(&demo(), "sprites/enemies/slime").unwrap();
        let p = crate::assets::set_all_origins(&p, &id, 3, 4);
        let png = model::sprites(&p).into_iter().find(|s| s["id"] == id.as_str()).unwrap()["source"].as_str().unwrap().to_owned();
        // Its picture changed too (the old man's in its place).
        let old = model::sprites(&p).into_iter().find(|s| s["name"] == "Old man").unwrap()["source"].as_str().unwrap().to_owned();
        let p = p.with_file(&png, Some(p.files[&old].to_vec()));
        assert_ne!(p.files[&png], crate::library::add(&demo(), "sprites/enemies/slime").unwrap().0.files[&png]);
        let out = take_out(&p, &id).unwrap();
        assert!(on_shelf(&out, &id));
        let back = add_to_game(&out, &id);
        for (k, v) in p.files.iter().filter(|(k, _)| k.as_str() != "project.json") {
            assert!(back.files.get(k) == Some(v), "{k} as it was");
        }
        assert_eq!(back.files.len(), p.files.len());
        assert_eq!(model::project_json(&back), model::project_json(&p), "the shelf empty again, the rest as it was");
        let sprite = model::sprites(&back).into_iter().find(|s| s["id"] == id.as_str()).unwrap();
        let frame = &sprite["animations"].as_object().unwrap().values().next().unwrap()["facings"].as_object().unwrap().values().next().unwrap()[0];
        assert_eq!(frame["origin"], serde_json::json!({ "x": 3, "y": 4 }), "the edit kept");
    }

    #[test]
    fn choosing_a_shelved_sprite_adds_it() {
        let (p, id) = crate::library::add(&demo(), "sprites/enemies/slime").unwrap();
        let p = take_out(&p, &id).unwrap();
        let scene = model::scenes(&p)[0].id().to_owned();
        let (next, _) = model::add_actor(&p, &scene, &id, 50, 50);
        let next = settle(&p, next);
        assert!(!on_shelf(&next, &id), "placing it in a scene takes it off the shelf");
        builds(&next).unwrap();
        // An edit that names nothing shelved leaves the shelf alone.
        let (p2, other) = crate::library::add(&p, "sprites/enemies/bat").unwrap();
        let p2 = take_out(&p2, &other).unwrap();
        let moved = settle(&p2, model::add_actor(&p2, &scene, &id, 10, 10).0);
        assert_eq!(list(&moved), [other]);
    }

    #[test]
    fn a_scene_brings_its_shelved_background() {
        let (p, sc) = crate::library::add(&demo(), "scenes/cave").unwrap();
        let bg = model::scene_by_id(&p, &sc).unwrap().scene["background"].as_str().unwrap().to_owned();
        let p = put(&p, &[sc.clone(), bg.clone()]);
        builds(&p).unwrap();
        // The background is used only by a shelved scene, so it can be taken out; the scene
        // added brings it back.
        assert!(uses(&p, &bg).is_empty());
        let q = add_to_game(&p, &sc);
        assert!(list(&q).is_empty(), "{:?}", list(&q));
    }

    #[test]
    fn the_problem_names_the_shelved_id() {
        let p = demo();
        let hero = model::project_json(&p)["player"]["sprite"].as_str().unwrap().to_owned();
        let e = builds(&put(&p, std::slice::from_ref(&hero))).err().unwrap();
        let line = e.lines().find(|l| l.contains("on the shelf")).unwrap_or_else(|| panic!("{e}"));
        assert_eq!(named_by(line), Some(hero.as_str()));
        assert_eq!(named_by("there is no sprite \"x\""), None);
    }
}
