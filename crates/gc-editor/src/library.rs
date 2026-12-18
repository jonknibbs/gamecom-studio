//! The studio's library (`library/`, phase 23), built into the program by `build.rs` so it
//! is there however the editor is run: its assets listed from their `asset.json`, and added
//! to a project as copies.
//!
//! Adding an asset copies its files where its `asset.json` puts them. Whatever is taken in
//! the project is given a new one, as Duplicate does: the file (`slime_2.png`), the id (a
//! fresh `sp_n`), the name ("Slime 2"); and the references inside the copies follow (a scene
//! template's background). What an asset `needs` is added first. The format is in
//! `docs/studio.md`, The library, the shelf and props.

use serde_json::Value;

use crate::assets::{self, Kind};
use crate::duplicate::{Fresh, copy_name, swap_ids};
use crate::model;
use crate::project::Project;

include!(concat!(env!("OUT_DIR"), "/library.rs"));

/// A file of the library, by its path from `library/`.
pub fn file(path: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(p, _)| *p == path).map(|(_, b)| *b)
}

/// One asset of the library, from its `asset.json`.
#[derive(Clone, Debug)]
pub struct Asset {
    /// Its folder from `library/`: `sprites/enemies/slime`.
    pub id: String,
    pub name: String,
    /// `sprite`, `background`, `stamps` or `scene`.
    pub kind: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    /// Each file in its folder, and where it goes in a project.
    pub files: Vec<(String, String)>,
    pub needs: Vec<String>,
}

/// Every asset in the library, in the order of their folders.
pub fn assets() -> Vec<Asset> {
    FILES.iter().filter_map(|(p, _)| p.strip_suffix("/asset.json")).filter_map(asset).collect()
}

/// The asset whose folder is `id`.
pub fn asset(id: &str) -> Option<Asset> {
    let v: Value = serde_json::from_slice(file(&format!("{id}/asset.json"))?).ok()?;
    let strings = |k: &str| v[k].as_array().map_or(vec![], |a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect());
    Some(Asset {
        id: id.to_owned(),
        name: v["name"].as_str()?.to_owned(),
        kind: v["kind"].as_str()?.to_owned(),
        category: v["category"].as_str().map(str::to_owned),
        tags: strings("tags"),
        files: v["files"].as_object()?.iter().filter_map(|(k, to)| Some((k.clone(), to.as_str()?.to_owned()))).collect(),
        needs: strings("needs"),
    })
}

/// The asset's file that ends with `ext`, and its bytes.
fn part(a: &Asset, ext: &str) -> Option<(&'static [u8], String)> {
    let (f, to) = a.files.iter().find(|(f, _)| f.ends_with(ext))?;
    Some((file(&format!("{}/{f}", a.id))?, to.clone()))
}

/// The library as a project whose files keep their library paths (`sprites/enemies/slime/
/// slime.png`), made once, so the editor's pictures can be made and kept from it.
pub fn as_project() -> &'static Project {
    static P: std::sync::OnceLock<Project> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let files = FILES.iter().map(|(p, b)| ((*p).to_owned(), std::sync::Arc::new(b.to_vec()))).collect();
        Project { name: "library".into(), files: std::sync::Arc::new(files) }
    })
}

/// An asset's JSON file (a sprite's, background's or scene's).
pub fn json(a: &Asset) -> Option<Value> {
    json_part(a).ok()
}

/// The library paths of an asset's pictures, in order (a stamp set has one a stamp).
pub fn pictures(a: &Asset) -> Vec<String> {
    a.files.iter().filter(|(f, _)| f.ends_with(".png")).map(|(f, _)| format!("{}/{f}", a.id)).collect()
}

/// The heading an asset is listed under in the Library view.
pub fn heading(a: &Asset) -> &'static str {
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
pub const HEADINGS: [&str; 8] = ["Characters", "Enemies", "Objects", "Collectables", "Effects", "Backgrounds", "Stamps", "Scene templates"];

fn json_part(a: &Asset) -> Result<Value, String> {
    let (bytes, _) = part(a, ".json").ok_or_else(|| format!("{} has no JSON file", a.id))?;
    serde_json::from_slice(bytes).map_err(|e| format!("{}: {e}", a.id))
}

/// Add the library's asset `id` to the project. Returns the project and the id of what it
/// added (the sprite's, background's or scene's; empty for stamps).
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
        "stamps" => {
            // A stamp already in the project with the same name is left as it is.
            for (f, to) in &a.files {
                if !q.files.contains_key(to)
                    && let Some(b) = file(&format!("{}/{f}", a.id))
                {
                    q = q.with_file(to, Some(b.to_vec()));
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
    let (png, to) = part(a, ".png").ok_or_else(|| format!("{} has no picture", a.id))?;
    let taken: Vec<String> = assets::all(p, kind).iter().map(|x| x.name().to_owned()).collect();
    let name = if taken.contains(&a.name) { copy_name(&a.name, &taken) } else { a.name.clone() };
    let old = v["id"].as_str().unwrap_or("").to_owned();
    let new = fresh_if_taken(p, &old);
    let dir = to.rsplit_once('/').map_or("sprites", |(d, _)| d);
    let (src, path) = assets::free_paths(p, dir, &assets::stem_of(&name), "png");
    v["id"] = new.clone().into();
    v["name"] = name.into();
    v["source"] = src.clone().into();
    ids.push((old, new.clone()));
    Ok((p.with_file(&src, Some(png.to_vec())).with_json(&path, &v), new))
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
    v["world"] = serde_json::json!({ "x": right, "y": 0 });
    ids.push((old, new.clone()));
    Ok((p.with_json(&model::scene_path(p, &name), &v), new))
}

/// `id` if no file of the project uses it, else a fresh one like it.
fn fresh_if_taken(p: &Project, id: &str) -> String {
    let used = p.files.iter().filter(|(k, _)| k.ends_with(".json")).any(|(_, b)| String::from_utf8_lossy(b).contains(&format!("\"{id}\"")));
    if used { Fresh::new(p).like(id) } else { id.to_owned() }
}

/// The library's stamps the project hasn't got: (set, the stamp's file in the library, its
/// path in a project), the sets in the library's order.
pub fn stamps_missing(p: &Project) -> Vec<(String, String, String)> {
    let mut out = vec![];
    for a in assets().into_iter().filter(|a| a.kind == "stamps") {
        for (f, to) in &a.files {
            if f.ends_with(".png") && !p.files.contains_key(to) {
                out.push((a.name.clone(), format!("{}/{f}", a.id), to.clone()));
            }
        }
    }
    out
}

/// Copy one of the library's stamps (its file in the library) into the project at `to`.
pub fn add_stamp(p: &Project, file_in_library: &str, to: &str) -> Option<Project> {
    Some(p.with_file(to, Some(file(file_in_library)?.to_vec())))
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
