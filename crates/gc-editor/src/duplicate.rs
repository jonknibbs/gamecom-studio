//! Copies of whole things, for Duplicate in the sidebar's menu: a scene with its actors,
//! triggers and scripts, a script, a tune or a sound effect, a sprite, or a background with
//! its animated areas.
//!
//! A copy gets fresh ids for everything it defines, wherever its own scripts name them;
//! fresh names for its variables and parameters (those names are the whole game's); fresh
//! event ids; and a name of its own ("Cave" makes "Cave 2"). A sprite's or background's
//! picture is copied too, so drawing on one leaves the other alone. A sound effect's
//! recording is shared: deleting one keeps it while the other plays it.

use std::collections::HashSet;

use serde_json::Value;

use crate::assets::{self, Kind};
use crate::model;
use crate::project::Project;

/// Ids no file of the project uses, handed out one at a time.
pub(crate) struct Fresh {
    text: String,
    given: HashSet<String>,
}

impl Fresh {
    pub(crate) fn new(p: &Project) -> Fresh {
        let text = p.files.iter().filter(|(k, _)| k.ends_with(".json")).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect::<Vec<_>>().join("\n");
        Fresh { text, given: HashSet::new() }
    }

    /// A fresh id like `old`: the same prefix, the first free number.
    pub(crate) fn like(&mut self, old: &str) -> String {
        let prefix = old.split_once('_').map_or(old, |(p, _)| p);
        let prefix = if prefix.is_empty() { "x" } else { prefix };
        let id = (1..).map(|n| format!("{prefix}_{n}")).find(|id| !self.given.contains(id) && !self.text.contains(&format!("\"{id}\""))).unwrap();
        self.given.insert(id.clone());
        id
    }

    /// Keep `id` as it is if no file uses it and it wasn't handed out: whether it was kept.
    pub(crate) fn keep(&mut self, id: &str) -> bool {
        if self.given.contains(id) || self.text.contains(&format!("\"{id}\"")) {
            return false;
        }
        self.given.insert(id.to_owned());
        true
    }
}

/// "Cave" -> "Cave 2", "Level 3" -> "Level 4": the next number not in `taken`.
pub fn copy_name(name: &str, taken: &[String]) -> String {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let (base, from) = match name[base.len()..].trim().parse::<u32>() {
        Ok(n) if !base.is_empty() => (base, n + 1),
        _ => (name, 2),
    };
    (from..).map(|n| format!("{base} {n}")).find(|n| !taken.iter().any(|t| t == n)).unwrap()
}

/// `v` with each old id of `ids` changed to its new one, wherever a string or a key is
/// exactly it or text prints it (`{$id}`). All at once, so an id changed to one that is
/// itself changed (a library's `v_2` to the game's `v_3`, its `v_3` to `v_4`) isn't changed
/// twice.
pub(crate) fn swap_ids(v: &Value, ids: &[(String, String)]) -> Value {
    let map: std::collections::HashMap<&str, &str> = ids.iter().rev().map(|(o, n)| (o.as_str(), n.as_str())).collect();
    fn text(s: &str, map: &std::collections::HashMap<&str, &str>) -> String {
        if let Some(n) = map.get(s) {
            return (*n).to_owned();
        }
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find("{$") {
            out.push_str(&rest[..i + 2]);
            let after = &rest[i + 2..];
            match after.find('}') {
                Some(j) => {
                    let id = &after[..j];
                    out.push_str(map.get(id).copied().unwrap_or(id));
                    rest = &after[j..];
                }
                None => rest = after,
            }
        }
        out.push_str(rest);
        out
    }
    fn walk(v: &Value, map: &std::collections::HashMap<&str, &str>) -> Value {
        match v {
            Value::String(s) => Value::String(text(s, map)),
            Value::Array(a) => Value::Array(a.iter().map(|x| walk(x, map)).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (map.get(k.as_str()).map_or_else(|| k.clone(), |n| (*n).to_owned()), walk(x, map))).collect()),
            _ => v.clone(),
        }
    }
    walk(v, &map)
}

/// Fresh names for the variables or parameters in `names` (id, name), none taken in `p` nor
/// by each other: `talks` -> `talks_2`.
pub(crate) fn fresh_var_names(p: &Project, names: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for (id, name) in names {
        let base = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
        let base = if base.is_empty() { "v" } else { base };
        let named = (2..).map(|n| format!("{base}_{n}")).find(|n| model::check_name(p, id, n).is_ok() && !out.iter().any(|(_, m)| m == n)).unwrap();
        out.push((id.clone(), named));
    }
    out
}

/// Every event in `v` (each object with a type and an id) given a fresh id.
pub(crate) fn renumber_events(p: &Project, v: &mut Value) {
    fn blank(v: &mut Value) {
        match v {
            Value::Object(o) => {
                if o.contains_key("type") && o.contains_key("id") {
                    o.insert("id".into(), "".into());
                }
                o.values_mut().for_each(blank);
            }
            Value::Array(a) => a.iter_mut().for_each(blank),
            _ => {}
        }
    }
    blank(v);
    crate::template::number(p, v);
}

/// The keys of the object at `v[k]`.
fn keys(v: &Value, k: &str) -> Vec<String> {
    v[k].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// The ids of a scene's props (an array, each with its `id`).
pub fn prop_ids(v: &Value) -> Vec<String> {
    v["props"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str().map(str::to_owned)).collect()
}

/// A copy of scene `id`, right of the others in the world view. Returns the copy's id.
pub fn scene(p: &Project, id: &str) -> Result<(Project, String), String> {
    let s = model::scene_by_id(p, id).ok_or("It's gone.")?;
    let v = &s.scene;
    let mut fresh = Fresh::new(p);
    let new = fresh.like(id);
    let mut ids = vec![(id.to_owned(), new.clone())];
    // Its variables, and its actors' (id, name), for their fresh names.
    let mut vars: Vec<(String, String)> = vec![];
    let mut var_of = |o: &Value, ids: &mut Vec<(String, String)>, fresh: &mut Fresh| {
        for (k, x) in o.as_object().into_iter().flatten() {
            let n = fresh.like(k);
            vars.push((n.clone(), x["name"].as_str().unwrap_or("").to_owned()));
            ids.push((k.clone(), n));
        }
    };
    var_of(&v["variables"], &mut ids, &mut fresh);
    for (_, a) in v["actors"].as_object().into_iter().flatten() {
        var_of(&a["variables"], &mut ids, &mut fresh);
    }
    for map in ["actors", "triggers", "touchRegions", "animatedAreas"] {
        for k in keys(v, map) {
            let n = fresh.like(&k);
            ids.push((k, n));
        }
    }
    for k in prop_ids(v) {
        let n = fresh.like(&k);
        ids.push((k, n));
    }
    let mut copy = swap_ids(v, &ids);
    let names = fresh_var_names(p, &vars);
    // (get_mut, not indexing: indexing would add the key, null, where there is none.)
    let rename = |o: &mut Value| {
        for (vid, named) in &names {
            if let Some(x) = o.get_mut("variables").and_then(|v| v.get_mut(vid)) {
                x["name"] = named.clone().into();
            }
        }
    };
    rename(&mut copy);
    if let Some(actors) = copy.get_mut("actors").and_then(Value::as_object_mut) {
        actors.values_mut().for_each(rename);
    }
    renumber_events(p, &mut copy);
    copy["id"] = new.clone().into();
    let taken: Vec<String> = model::scenes(p).iter().map(|s| s.name().to_owned()).collect();
    let name = copy_name(s.name(), &taken);
    copy["name"] = name.clone().into();
    let right = model::scenes(p).iter().map(|s| s.scene["world"]["x"].as_i64().unwrap_or(0)).max().unwrap_or(0) + 240;
    copy["world"] = serde_json::json!({ "x": right, "y": v["world"]["y"].as_i64().unwrap_or(0) });
    Ok((p.with_json(&model::scene_path(p, &name), &copy), new))
}

/// A copy of the script `id`, its parameters renamed. Returns the copy's id.
pub fn script(p: &Project, id: &str) -> Result<(Project, String), String> {
    let s = model::custom_scripts(p).into_iter().find(|s| s.id() == id).ok_or("It's gone.")?;
    let mut fresh = Fresh::new(p);
    let new = fresh.like(id);
    let mut ids = vec![(id.to_owned(), new.clone())];
    let mut params = vec![];
    for x in s.value["params"].as_array().into_iter().flatten() {
        let old = x["id"].as_str().unwrap_or("").to_owned();
        let n = fresh.like(&old);
        params.push((n.clone(), x["name"].as_str().unwrap_or("").to_owned()));
        ids.push((old, n));
    }
    let mut copy = swap_ids(&s.value, &ids);
    let names = fresh_var_names(p, &params);
    for x in copy["params"].as_array_mut().into_iter().flatten() {
        if let Some((_, named)) = names.iter().find(|(i, _)| x["id"] == i.as_str()) {
            x["name"] = named.clone().into();
        }
    }
    renumber_events(p, &mut copy["script"]);
    copy["id"] = new.clone().into();
    let taken: Vec<String> = model::custom_scripts(p).iter().map(|s| s.name().to_owned()).collect();
    let name = copy_name(s.name(), &taken);
    copy["name"] = name.clone().into();
    Ok((p.with_json(&model::file_for(p, "scripts", &name), &copy), new))
}

/// A copy of the music or sound effect `id`. Returns the copy's id.
pub fn sound(p: &Project, id: &str) -> Result<(Project, String), String> {
    let s = crate::music::find(p, id).ok_or("It's gone.")?;
    let new = Fresh::new(p).like(id);
    let mut copy = s.value.clone();
    copy["id"] = new.clone().into();
    let taken: Vec<String> = crate::music::all(p, s.is_music()).iter().map(|s| s.name().to_owned()).collect();
    let name = copy_name(s.name(), &taken);
    copy["name"] = name.clone().into();
    let dir = if s.is_music() { "music" } else { "sounds" };
    Ok((p.with_json(&crate::music::file_for(p, dir, &name), &copy), new))
}

/// A copy of the sprite or background `id`, with a copy of its picture; a background's
/// animated areas are copied with it. Returns the copy's id.
pub fn picture(p: &Project, kind: Kind, id: &str) -> Result<(Project, String), String> {
    let a = assets::find(p, kind, id).ok_or("It's gone.")?;
    let taken: Vec<String> = assets::all(p, kind).iter().map(|a| a.name().to_owned()).collect();
    let name = copy_name(a.name(), &taken);
    let (mut q, new) = copy_picture(p, kind, &a, &name, |_| {})?;
    if kind == Kind::Background {
        // Each area's sprite copied for the new background, and the background's areas
        // (fresh ids) pointed at the copies.
        let mut ids = vec![];
        for sp in crate::areas::sprites_of(p, id) {
            let Some(area) = assets::find(&q, Kind::Sprite, &sp) else { continue };
            let named = area.name().strip_prefix(a.name()).map_or_else(|| area.name().to_owned(), |rest| format!("{name}{rest}"));
            let new_bg = new.clone();
            let (r, copy) = copy_picture(&q, Kind::Sprite, &area, &named, |v| v["background"] = new_bg.into())?;
            q = r;
            ids.push((sp, copy));
        }
        let mut fresh = Fresh::new(&q);
        for k in keys(&a.v, "animatedAreas") {
            let n = fresh.like(&k);
            ids.push((k, n));
        }
        q = assets::update(&q, Kind::Background, &new, |b| *b = swap_ids(b, &ids));
    }
    Ok((q, new))
}

/// One sprite or background copied as `name`, its picture beside it, `f` applied to its JSON.
fn copy_picture(p: &Project, kind: Kind, a: &assets::Asset, name: &str, f: impl FnOnce(&mut Value)) -> Result<(Project, String), String> {
    let new = Fresh::new(p).like(a.id());
    let data = p.files.get(a.source()).ok_or("Its picture is missing.")?.to_vec();
    let dir = a.source().rsplit_once('/').map_or(if kind == Kind::Sprite { "sprites" } else { "backgrounds" }, |(d, _)| d);
    let (src, path) = assets::free_paths(p, dir, &assets::stem_of(name), &assets::extension(a.source()));
    let mut copy = a.v.clone();
    copy["id"] = new.clone().into();
    copy["name"] = name.into();
    copy["source"] = src.clone().into();
    f(&mut copy);
    // A layered background's layers get pictures of their own.
    if kind == Kind::Background && crate::layers::is_layered(&a.v) {
        let stem = path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".json").to_owned();
        copy["source"] = a.v["source"].clone();
        let (q, mut v) = crate::layers::copy_files(p, &copy, p.clone(), &stem);
        v["id"] = copy["id"].clone();
        return Ok((q.with_json(&path, &v), new));
    }
    Ok((p.with_file(&src, Some(data)).with_json(&path, &copy), new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_numbered() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(copy_name("Cave", &names(&["Cave"])), "Cave 2");
        assert_eq!(copy_name("Cave 2", &names(&["Cave", "Cave 2"])), "Cave 3");
        assert_eq!(copy_name("Cave", &names(&["Cave", "Cave 2", "Cave 3"])), "Cave 4");
        assert_eq!(copy_name("Level 3", &names(&["Level 3", "Level 4"])), "Level 5");
        assert_eq!(copy_name("42", &names(&["42"])), "42 2");
    }

    fn example(name: &str) -> Project {
        crate::project::read_folder(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name)).unwrap()
    }

    fn builds(p: &Project, what: &str) {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{what}: {:?}", f.errors));
    }

    /// Every scene, sprite and background of every example, copied alone: the game still
    /// builds, and nothing of the original changed.
    #[test]
    fn every_copy_builds() {
        for ex in ["demo", "quest", "platformer", "shmup", "scroller", "adventure"] {
            let p = example(ex);
            let mut copies: Vec<(String, Project)> = vec![];
            for s in model::scenes(&p) {
                copies.push((format!("{ex}: scene {}", s.name()), scene(&p, s.id()).unwrap().0));
            }
            for kind in [Kind::Sprite, Kind::Background] {
                for a in assets::all(&p, kind).iter().filter(|a| !crate::areas::is_area(&a.v)) {
                    copies.push((format!("{ex}: {kind:?} {}", a.name()), picture(&p, kind, a.id()).unwrap().0));
                }
            }
            for (what, q) in copies {
                for (path, data) in p.files.iter() {
                    assert_eq!(q.files.get(path), Some(data), "{what}: {path} changed");
                }
                assert!(q.files.len() > p.files.len(), "{what}: no new file");
                builds(&q, &what);
            }
        }
    }

    /// A scene's copy: its own ids, variable names and event ids; its scripts name its own
    /// variables; right of the others.
    #[test]
    fn a_scene_copy_has_its_own_ids_and_names() {
        let p = example("quest");
        let (q, new) = scene(&p, "sc_card").unwrap();
        let old = model::scene_by_id(&q, "sc_card").unwrap().scene;
        let copy = model::scene_by_id(&q, &new).unwrap().scene;
        assert_eq!(copy["name"], "Intermission 2");
        let max_x = model::scenes(&p).iter().map(|s| s.scene["world"]["x"].as_i64().unwrap()).max().unwrap();
        assert_eq!(copy["world"]["x"], max_x + 240);
        let (ov, cv) = (keys(&old, "variables"), keys(&copy, "variables"));
        assert_eq!(ov.len(), cv.len());
        assert!(ov.iter().all(|v| !cv.contains(v)), "{ov:?} {cv:?}");
        for v in &cv {
            assert!(copy["scripts"].to_string().contains(&format!("\"{v}\"")), "its scripts use {v}");
            assert!(model::check_name(&q, v, copy["variables"][v]["name"].as_str().unwrap()).is_ok(), "a name of its own");
        }
        fn event_ids(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => {
                    if o.contains_key("type") {
                        out.extend(o.get("id").and_then(Value::as_str).map(str::to_owned));
                    }
                    o.values().for_each(|x| event_ids(x, out));
                }
                Value::Array(a) => a.iter().for_each(|x| event_ids(x, out)),
                _ => {}
            }
        }
        let (mut oe, mut ce) = (vec![], vec![]);
        event_ids(&old, &mut oe);
        event_ids(&copy, &mut ce);
        assert_eq!(oe.len(), ce.len());
        assert!(!ce.is_empty() && ce.iter().all(|e| !e.is_empty() && !oe.contains(e)), "{oe:?} {ce:?}");
        builds(&q, "the copy");
    }

    /// A script's copy renames its parameters; music's copy is a new file.
    #[test]
    fn scripts_and_music_copy() {
        let p = crate::template::blank_project("Copies");
        let (p, s) = model::add_custom_script(&p, "Hop");
        let (p, prm) = model::add_param(&p, &s).unwrap();
        let (q, new) = script(&p, &s).unwrap();
        let copy = model::custom_scripts(&q).into_iter().find(|x| x.id() == new).unwrap();
        assert_eq!(copy.name(), "Hop 2");
        let param = &copy.value["params"][0];
        assert_ne!(param["id"], prm.as_str());
        assert_ne!(param["name"], "param_1");
        builds(&q, "the script's copy");

        let (p, mu) = crate::music::add_music(&p, "Theme");
        let (q, new) = sound(&p, &mu).unwrap();
        let copy = crate::music::find(&q, &new).unwrap();
        assert_eq!(copy.name(), "Theme 2");
        assert!(copy.is_music() && copy.path != crate::music::find(&q, &mu).unwrap().path);
        builds(&q, "the music's copy");
    }

    /// A background's copy has its own areas: copies of their sprites, on the copy.
    #[test]
    fn a_background_copy_takes_its_animated_areas() {
        let p = example("demo");
        let (p, area) = crate::areas::animate(&p, "bg_garden", (40, 24, 16, 8)).unwrap();
        let (q, new) = picture(&p, Kind::Background, "bg_garden").unwrap();
        let copy = assets::find(&q, Kind::Background, &new).unwrap();
        let old = assets::find(&q, Kind::Background, "bg_garden").unwrap();
        assert_ne!(copy.source(), old.source());
        assert_eq!(q.files[copy.source()], q.files[old.source()]);
        let theirs = keys(&copy.v, "animatedAreas");
        assert_eq!(theirs.len(), 1);
        assert_ne!(theirs[0], area);
        let sprite = copy.v["animatedAreas"][&theirs[0]]["sprite"].as_str().unwrap();
        assert_ne!(sprite, old.v["animatedAreas"][&area]["sprite"].as_str().unwrap());
        let s = assets::find(&q, Kind::Sprite, sprite).unwrap();
        assert_eq!(s.v["background"], new.as_str());
        assert!(s.name().starts_with(copy.name()), "{}", s.name());
        assert_eq!(crate::areas::sprites_of(&q, "bg_garden").len(), 1, "the original keeps its own");
        builds(&q, "the background's copy");
    }
}
