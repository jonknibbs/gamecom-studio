//! My library (phase 23, milestone 3b; `docs/studio.md`, My library): the person's own store
//! of assets, shared by all their projects, in the studio library's layout. **Save to My
//! library** writes a sprite, background, song, sound effect or stamp there with its
//! `asset.json`; saving a copy that came from My library again replaces that asset and
//! raises its revision. **Update from My library** (or the studio's) replaces a project's
//! copy when its library has a newer revision, keeping the copy's id, name and files.
//!
//! The folder is `%APPDATA%\gcstudio\library` unless the editor's config chooses another
//! (`App::set_my_library`); `library.rs` reads it.

use std::collections::BTreeSet;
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
        "scripts" => Some("script"),
        "scenes" => Some("scene"),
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

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// My library's asset `local` as it is on disk: its `asset.json` and its JSON file.
fn on_disk(dir: &Path, local: &str) -> Option<(Value, Value)> {
    let asset = read_json(&dir.join(local).join("asset.json"))?;
    let name = asset["files"].as_object()?.keys().find(|f| f.ends_with(".json"))?.clone();
    Some((asset.clone(), read_json(&dir.join(local).join(name))?))
}

/// The revision My library's asset `local` has, if it's there.
fn revision_in(dir: &Path, local: &str) -> Option<u64> {
    read_json(&dir.join(local).join("asset.json"))?["revision"].as_u64()
}

/// Every string in `v`, keys too, and the ids text prints (`{$v_gold}`).
fn strings(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) => {
            out.insert(s.clone());
            let mut rest = s.as_str();
            while let Some(i) = rest.find("{$") {
                let after = &rest[i + 2..];
                let Some(j) = after.find('}') else { break };
                out.insert(after[..j].to_owned());
                rest = &after[j..];
            }
        }
        Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Object(o) => {
            for (k, x) in o {
                out.insert(k.clone());
                strings(x, out);
            }
        }
        _ => {}
    }
}

/// The game variables, flags and constants `v` uses, as `asset.json` lists them.
fn variables(p: &Project, v: &Value) -> Vec<Value> {
    let mut used = BTreeSet::new();
    strings(v, &mut used);
    let pj = crate::model::project_json(p);
    let mut out = vec![];
    for (table, constant) in [("variables", false), ("constants", true)] {
        for (id, x) in pj[table].as_object().into_iter().flatten().filter(|(id, _)| used.contains(*id)) {
            let mut e = json!({ "id": id, "name": x["name"], "kind": if constant { "constant" } else { x["kind"].as_str().unwrap_or("number") } });
            for k in ["initial", "min", "max", "value", "description"] {
                if !x[k].is_null() {
                    e[k] = x[k].clone();
                }
            }
            out.push(e);
        }
    }
    out
}

/// Ids changed, old to new.
type IdChanges = Vec<(String, String)>;

/// An asset saved, or found already saved, this time: the game's id, My library's folder
/// for it, and the id its file there has.
#[derive(Clone)]
struct Done {
    id: String,
    local: String,
    lib_id: String,
}

/// A save to My library: the asset asked for and what it needs, each once.
struct Saving {
    dir: std::path::PathBuf,
    p: Project,
    done: Vec<Done>,
}

impl Saving {
    /// My library's folder for an asset of the game: the one it came from if that's still
    /// there, else a new one named after it.
    fn local_for(&self, v: &Value, folder: &str, name: &str) -> String {
        match (&v["from"]["library"], v["from"]["asset"].as_str()) {
            (l, Some(a)) if l == "mine" && revision_in(&self.dir, a).is_some() && a.starts_with(&format!("{folder}/")) => a.to_owned(),
            _ => {
                let stem = assets::stem_of(name);
                (1..)
                    .map(|n| if n == 1 { format!("{folder}/{stem}") } else { format!("{folder}/{stem}_{n}") })
                    .find(|l| !self.dir.join(l).exists() && !self.done.iter().any(|d| d.local == *l))
                    .unwrap()
            }
        }
    }

    /// What `v` (an asset of the game, or an actor) uses of the game's assets, each saved or
    /// found in My library: their folders there, and the game's ids changed to theirs.
    fn needs_of(&mut self, v: &Value, own: &str) -> Result<(Vec<String>, IdChanges), String> {
        let mut used = BTreeSet::new();
        strings(v, &mut used);
        let items: Vec<shelf::Item> = shelf::items(&self.p).into_iter().filter(|i| i.folder != "scenes" && i.id != own && used.contains(&i.id)).collect();
        // What can't be saved is said before anything is written.
        for i in &items {
            let v = self.p.read_json(&i.path).unwrap_or(Value::Null);
            if crate::areas::is_area(&v) || (i.folder == "backgrounds" && !crate::areas::sprites_of(&self.p, &i.id).is_empty()) {
                return Err(format!("It uses {}, which has animated areas: those can't be saved to My library yet.", i.name));
            }
        }
        let (mut needs, mut ids) = (vec![], vec![]);
        for i in items {
            let d = self.need(&i.id)?;
            if !needs.contains(&d.local) {
                needs.push(d.local.clone());
            }
            if d.lib_id != d.id {
                ids.push((d.id.clone(), d.lib_id.clone()));
            }
        }
        Ok((needs, ids))
    }

    /// An asset something needs: one that came from My library and hasn't changed since is
    /// used as it is there; anything else is saved.
    fn need(&mut self, id: &str) -> Result<Done, String> {
        if let Some(d) = self.done.iter().find(|d| d.id == id) {
            return Ok(d.clone());
        }
        let item = shelf::item(&self.p, id).ok_or("Something it uses isn't in the game's files.")?;
        let v = self.p.read_json(&item.path).ok_or("A file it uses can't be read.")?;
        if v["from"]["library"] == "mine"
            && let Some(local) = v["from"]["asset"].as_str()
            && let Some((_, lib)) = on_disk(&self.dir, local)
            && self.unchanged(&v, local, &lib)
        {
            let d = Done { id: id.to_owned(), local: local.to_owned(), lib_id: lib["id"].as_str().unwrap_or(id).to_owned() };
            self.done.push(d.clone());
            return Ok(d);
        }
        self.save(id)?;
        Ok(self.done.iter().find(|d| d.id == id).cloned().expect("saved"))
    }

    /// Whether a picture's or sound's copy `v` is as My library's `local` (file `lib`) has
    /// it, its id, name and paths aside.
    fn unchanged(&self, v: &Value, local: &str, lib: &Value) -> bool {
        if !v["animations"].is_object() && v["source"].is_null() && v["sample"].is_null() && v["format"] != "gcs-music" && v["format"] != "gcs-sound" {
            return false; // scripts are saved again
        }
        let strip = |x: &Value| {
            let mut x = x.clone();
            if let Some(o) = x.as_object_mut() {
                for k in ["from", "id", "name", "source", "sample", "$schema"] {
                    o.remove(k);
                }
            }
            x
        };
        if strip(v) != strip(lib) {
            return false;
        }
        let Some((asset, _)) = on_disk(&self.dir, local) else { return false };
        ["source", "sample"].iter().all(|k| match (v[*k].as_str(), lib[*k].as_str()) {
            (None, None) => true,
            (Some(ours), Some(theirs)) => {
                let file = asset["files"].as_object().and_then(|o| o.iter().find(|(_, to)| *to == theirs).map(|(f, _)| f.clone()));
                let data = file.and_then(|f| std::fs::read(self.dir.join(local).join(f)).ok());
                data.is_some_and(|d| self.p.files.get(ours).is_some_and(|b| **b == d))
            }
            _ => false,
        })
    }

    /// Save the game's asset `id` (a sprite, background, song, sound, script or scene) and
    /// what it needs. Returns its key.
    fn save(&mut self, id: &str) -> Result<String, String> {
        let p = self.p.clone();
        let item = shelf::item(&p, id).ok_or("It isn't in the game's files.")?;
        let kind = kind_of(item.folder).ok_or("Only sprites, backgrounds, music, sound effects, scripts and scenes are saved to My library.")?;
        let v = p.read_json(&item.path).ok_or("Its file can't be read.")?;
        if crate::areas::is_area(&v) {
            return Err("An animated area is saved with its background.".into());
        }
        if kind == "background" && !crate::areas::sprites_of(&p, id).is_empty() {
            return Err(format!("{} has animated areas, and backgrounds with them can't be saved to My library yet.", item.name));
        }
        let local = self.local_for(&v, item.folder, &item.name);
        let lib_id = on_disk(&self.dir, &local).and_then(|(_, f)| f["id"].as_str().map(str::to_owned)).unwrap_or_else(|| id.to_owned());
        self.done.push(Done { id: id.to_owned(), local: local.clone(), lib_id: lib_id.clone() });
        let (needs, ids) = if matches!(kind, "script" | "scene") { self.needs_of(&v, id)? } else { (vec![], vec![]) };
        let vars = if matches!(kind, "script" | "scene") { variables(&p, &v) } else { vec![] };
        let mut saved = crate::duplicate::swap_ids(&v, &ids);
        if let Some(o) = saved.as_object_mut() {
            o.remove("from");
        }
        saved["id"] = lib_id.into();
        self.write_asset(&local, &item.name, kind, item.folder, saved, Some(&v), needs, vars)?;
        // The game's copy is now the saved one.
        let mut copy = v;
        copy["from"] = json!({ "library": "mine", "asset": local, "revision": revision_in(&self.dir, &local).unwrap_or(1) });
        self.p = self.p.with_json(&item.path, &copy);
        Ok(format!("{MINE}{local}"))
    }

    /// Write an asset's folder: its JSON file `saved` (its picture or recording beside it,
    /// from the game's file `game`), and its `asset.json` one revision on.
    #[allow(clippy::too_many_arguments)]
    fn write_asset(&self, local: &str, name: &str, kind: &str, folder: &str, mut saved: Value, game: Option<&Value>, needs: Vec<String>, vars: Vec<Value>) -> Result<(), String> {
        let leaf = local.rsplit('/').next().unwrap_or(local).to_owned();
        let revision = revision_in(&self.dir, local).map_or(1, |r| r + 1);
        let mut files = serde_json::Map::new();
        let mut out: Vec<(String, Vec<u8>)> = vec![];
        // A layered background: its layers' pictures and the stamps it places, not its
        // flattened picture (made again when it's taken).
        if let Some(g) = game.filter(|g| crate::layers::is_layered(g)) {
            let (parts, v) = crate::layers::library_files(&self.p, g, &leaf);
            saved["layers"] = v["layers"].clone();
            saved["source"] = v["source"].clone();
            for (file, to, data) in parts {
                files.insert(file.clone(), to.into());
                out.push((file, data));
            }
        }
        for key in ["source", "sample"] {
            if game.is_some_and(crate::layers::is_layered) {
                break;
            }
            let Some(path) = game.and_then(|g| g[key].as_str()) else { continue };
            let data = self.p.files.get(path).ok_or_else(|| format!("{path} is missing"))?;
            let ext = path.rsplit_once('.').map_or("png", |(_, e)| e);
            let file = format!("{leaf}.{ext}");
            let to = format!("{}/{file}", path.rsplit_once('/').map_or(folder, |(d, _)| d));
            saved[key] = to.clone().into();
            files.insert(file.clone(), to.into());
            out.push((file, data.to_vec()));
        }
        let json_name = format!("{leaf}.json");
        files.insert(json_name.clone(), format!("{folder}/{json_name}").into());
        out.push((json_name, pretty(&saved)));
        let mut asset = json!({
            "format": "gcs-asset", "version": 1, "id": local, "name": name, "kind": kind,
            "revision": revision, "files": files,
        });
        if !needs.is_empty() {
            asset["needs"] = needs.into();
        }
        if !vars.is_empty() {
            asset["variables"] = vars.into();
        }
        // A folder saved again holds only this revision's files.
        let dir = self.dir.join(local);
        if dir.is_dir() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        for (f, data) in &out {
            write(&self.dir, &format!("{local}/{f}"), data)?;
        }
        write(&self.dir, &format!("{local}/asset.json"), &pretty(&asset))
    }
}

fn start() -> Result<std::path::PathBuf, String> {
    library::my_library_dir().ok_or_else(|| "Choose My library's folder first (the Library view).".into())
}

/// Save the project's sprite, background, song, sound effect, script or scene `id` to My
/// library, with what it uses (a script's or scene's sprites, sounds and scripts, saved too
/// unless they came from My library unchanged; the game variables it uses listed by name). A
/// copy from My library replaces its asset there (one revision on); anything else becomes a
/// new asset named after it. Returns the project with each saved copy's `from` pointing at
/// its asset (so it's up to date) and the asset's key.
pub fn save(p: &Project, id: &str) -> Result<(Project, String), String> {
    let mut s = Saving { dir: start()?, p: p.clone(), done: vec![] };
    let key = s.save(id);
    library::reload_my_library();
    Ok((s.p, key?))
}

/// Save the actor `actor` of `scene` to My library, with what it uses. Refused when its
/// scripts name other things of its scene (they can't go with it).
pub fn save_actor(p: &Project, scene: &str, actor: &str) -> Result<(Project, String), String> {
    let mut s = Saving { dir: start()?, p: p.clone(), done: vec![] };
    let sc = crate::model::scene_by_id(p, scene).ok_or("The scene is gone.")?;
    let v = sc.scene["actors"].get(actor).cloned().ok_or("The actor is gone.")?;
    let name = v["name"].as_str().unwrap_or("Actor").to_owned();
    // The scene's own things it names: other actors, triggers, areas, the scene's variables.
    let mut used = BTreeSet::new();
    strings(&v, &mut used);
    let mut theirs: Vec<String> = vec![];
    for (map, what) in [("actors", "the actor"), ("triggers", "the trigger"), ("touchRegions", "the touch region"), ("animatedAreas", "the area"), ("variables", "the scene variable")] {
        for (k, x) in sc.scene[map].as_object().into_iter().flatten() {
            if k != actor && used.contains(k) {
                theirs.push(format!("{what} {}", x["name"].as_str().unwrap_or(k)));
            }
        }
    }
    if used.contains(sc.id()) {
        theirs.push(format!("the scene {}", sc.name()));
    }
    if !theirs.is_empty() {
        return Err(format!("{name}'s scripts use {} in {}, which can't go with it. Use $self, or save the whole scene.", theirs.join(", "), sc.name()));
    }
    let local = s.local_for(&v, "actors", &name);
    let lib_id = on_disk(&s.dir, &local).and_then(|(_, f)| f["id"].as_str().map(str::to_owned)).unwrap_or_else(|| actor.to_owned());
    let (needs, ids) = s.needs_of(&v, actor)?;
    let vars = variables(p, &v);
    let mut saved = crate::duplicate::swap_ids(&v, &ids);
    if let Some(o) = saved.as_object_mut() {
        o.remove("from");
    }
    let file = json!({ "format": "gcs-actor", "version": 1, "id": lib_id, "name": name, "actor": saved });
    let written = s.write_asset(&local, &name, "actor", "actors", file, None, needs, vars);
    library::reload_my_library();
    written?;
    let revision = revision_in(&s.dir, &local).unwrap_or(1);
    let q = crate::model::update_scene(&s.p, scene, |sc| sc["actors"][actor]["from"] = json!({ "library": "mine", "asset": local, "revision": revision }));
    Ok((q, format!("{MINE}{local}")))
}

/// The set My library's stamps are saved in.
pub const STAMP_SET: &str = "stamps/my_stamps";

/// Save the project's stamp at `path` to My library's stamp set (one revision on).
pub fn save_stamp(p: &Project, path: &str) -> Result<String, String> {
    let dir = library::my_library_dir().ok_or("Choose My library's folder first (the Library view).")?;
    let data = p.files.get(path).ok_or("The stamp is gone.")?;
    let name = path.rsplit('/').next().unwrap_or(path).to_owned();
    // A terrain: its ground goes too (first), named by its file in the set.
    let meta = p.read_json(&crate::stamps::beside(path)).unwrap_or(Value::Null);
    let terrain = meta["terrain"].as_bool() == Some(true);
    let ground = meta["ground"].as_str().filter(|g| terrain && *g != path && p.files.contains_key(*g));
    if let Some(g) = ground {
        save_stamp(p, g)?;
    }
    let file = dir.join(STAMP_SET).join("asset.json");
    let mut asset: Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        json!({ "format": "gcs-asset", "version": 1, "id": STAMP_SET, "name": "My stamps", "kind": "stamps", "revision": 0, "files": {} })
    });
    asset["revision"] = (asset["revision"].as_u64().unwrap_or(0) + 1).into();
    asset["files"][&name] = path.into();
    // Its walls and variants, as a set says them.
    let (walls, variants) = (crate::stamps::walls_of(p, path), crate::stamps::variants_of(p, path));
    if walls.is_empty() && variants <= 1 && !terrain {
        if let Some(o) = asset["stamps"].as_object_mut() {
            o.remove(&name);
        }
    } else {
        if !asset["stamps"].is_object() {
            asset["stamps"] = json!({});
        }
        let mut said = json!({});
        if !walls.is_empty() {
            said["walls"] = json!(walls);
        }
        if variants > 1 {
            said["variants"] = variants.into();
        }
        if terrain {
            said["terrain"] = true.into();
            if let Some(g) = ground {
                said["ground"] = g.rsplit('/').next().unwrap_or(g).into();
            }
        }
        asset["stamps"][&name] = said;
    }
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
    // A layered background: the old pictures go, the library's layers come, under the copy's
    // name.
    if crate::layers::is_layered(&next) || crate::layers::is_layered(&v) {
        for f in crate::layers::files_of(&v).into_iter().chain(v["source"].as_str().map(str::to_owned)) {
            q = q.with_file(&f, None);
        }
        let stem = item.path.rsplit('/').next().unwrap_or(&item.path).trim_end_matches(".json").to_owned();
        let (nq, nv) = if crate::layers::is_layered(&next) {
            crate::layers::take_files(&library::placed(&a), &next, q, &stem)
        } else {
            let lib_path = next["source"].as_str().unwrap_or("").to_owned();
            let data = library::placed(&a).files.get(&lib_path).map(|b| b.to_vec()).ok_or_else(|| format!("{lib_path} is missing from the library"))?;
            let path = assets::free_paths(&q, item.folder, &stem, lib_path.rsplit_once('.').map_or("png", |(_, e)| e)).0;
            let mut nv = next.clone();
            nv["source"] = path.clone().into();
            (q.with_file(&path, Some(data)), nv)
        };
        let mut nv = nv;
        nv["id"] = v["id"].clone();
        nv["name"] = v["name"].clone();
        nv["from"] = library::from_of(&a);
        return Ok(nq.with_json(&item.path, &nv));
    }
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
    fn a_layered_background_is_saved_with_its_layers_and_stamps_and_taken_whole() {
        let (_g, dir) = mine("layers");
        let p = crate::template::blank_project("Layers");
        let (p, id) = assets::new_background(&p, "Field", 200, 160, 1).unwrap();
        let mut tree = gc_studio::image::Pens::new(4, 4);
        tree.px.fill(3);
        let p = p.with_file("stamps/tree.png", Some(crate::stamps::encode_masked(&tree, &[true; 16])));
        let (p, l) = crate::layers::add(&p, &id, None, true).unwrap();
        let p = crate::layers::set_items(&p, &id, &l, vec![crate::layers::Placed { stamp: "stamps/tree.png".into(), x: 8, y: 8, flip: false, variant: 0 }]).unwrap();
        let flat = |p: &Project, id: &str| crate::layers::flatten(p, &assets::find(p, assets::Kind::Background, id).unwrap().v).unwrap();
        let (p, key) = save(&p, &id).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(dir.join("backgrounds/field/asset.json")).unwrap()).unwrap();
        assert_eq!(v["files"]["stamp.tree.png"], "stamps/tree.png", "{v}");
        assert_eq!(v["files"]["field.ly_picture.png"], "backgrounds/field.layers/ly_picture.png", "{v}");
        assert!(v["files"].as_object().unwrap().keys().all(|f| !f.contains('/')), "{v}");
        // Into a game without the stamp: it comes too, and the picture is the same.
        let (q, new) = library::add(&crate::template::blank_project("Other"), &key).unwrap();
        assert!(q.files.contains_key("stamps/tree.png"));
        let copy = assets::find(&q, assets::Kind::Background, &new).unwrap();
        assert_eq!(crate::layers::stamps_used(&copy.v), ["stamps/tree.png"]);
        assert_eq!(flat(&q, &new), flat(&p, &id));
        assert!(crate::layers::stale(&q).is_empty());
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        // Changed and saved again: the other copy updates to the new layers.
        let p = crate::layers::set_items(&p, &id, &l, vec![]).unwrap();
        let (p, _) = save(&p, &id).unwrap();
        let q = update(&q, &new).unwrap();
        assert_eq!(flat(&q, &new), flat(&p, &id));
        assert_eq!(flat(&q, &new).at(9, 9), 1, "the tree's gone");
        let _ = std::fs::remove_dir_all(dir);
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
        // It plays the same in both: the same notes and instruments in each cart.
        let (here, there) = (song_data(&playing(&p, &id), &id), song_data(&playing(&q, &new), &new));
        assert!(here.len() > 4, "{here:?}");
        assert_eq!(here, there);

        let (p, path) = assets::add_stamp(&p, &gc_studio::image::Pens { w: 8, h: 8, px: vec![2; 64] });
        let p = crate::stamps::set_walls(&p, &path, &["#".to_owned()]);
        assert_eq!(save_stamp(&p, &path).unwrap(), "stamp 1");
        let sets = crate::stamps::palette(&crate::template::blank_project("Other"), "");
        let s = sets.iter().find(|s| s.heading == "My library · My stamps").expect("in the Stamp palette");
        assert_eq!(s.choices.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["stamps/stamp_1.png"]);
        assert_eq!(s.choices[0].walls, ["#"], "its walls with it");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn builds(p: &Project) -> Result<(), String> {
        gc_studio::build(&p.mem_files()).map(|_| ()).map_err(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))
    }

    /// The demo's room with the old man calling a script `Greet` of the game's.
    /// `p` built with song `id` playing as its first scene starts.
    fn playing(p: &Project, id: &str) -> gc_studio::Build {
        let start = crate::model::project_json(p)["start"]["scene"].as_str().unwrap().to_owned();
        let play = json!({ "id": "e_song", "type": "sound.music", "music": id });
        let p = crate::model::update_scene(p, &start, |s| {
            let init = s["scripts"]["init"].as_array().cloned().unwrap_or_default();
            s["scripts"]["init"] = json!([play].into_iter().chain(init).collect::<Vec<_>>());
        });
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors))
    }

    /// A song's data in a build's assembly (its own labels, its id taken out).
    fn song_data(b: &gc_studio::Build, id: &str) -> Vec<String> {
        let me = format!("g_mu_{id}");
        let lines: Vec<&str> = b.source.lines().map(str::trim).collect();
        let start = lines.iter().position(|l| *l == format!("{me}__d:")).unwrap_or_else(|| panic!("{me} isn't in the build"));
        lines[start..].iter().take_while(|l| !l.ends_with(':') || l.starts_with(&me)).map(|l| l.replace(&me, "SONG")).collect()
    }

    fn room_with_a_script() -> (Project, String) {
        let (p, scr) = crate::model::add_custom_script(&demo(), "Greet");
        let p = crate::model::update_custom_script(&p, &scr, |s| s["script"] = json!([{ "id": "e_lib1", "type": "var.add", "var": "v_talks", "value": 1 }]));
        let call = json!({ "id": "e_lib2", "type": "control.call", "script": scr });
        let p = crate::model::update_scene(&p, "sc_room", |s| s["actors"]["a_old_man"]["scripts"]["interact"].as_array_mut().unwrap().insert(0, call));
        builds(&p).unwrap();
        (p, scr)
    }

    /// A scene saved with what it uses (its background, the old man's sprite, the script he
    /// calls) and the game variables, listed by name; added to another game it builds there
    /// but for its door to a scene that game hasn't got, which adding says.
    #[test]
    fn a_scene_goes_with_what_it_uses() {
        let (_g, dir) = mine("scene");
        let (p, scr) = room_with_a_script();
        let (p, key) = save(&p, "sc_room").unwrap();
        assert_eq!(key, "mine:scenes/room");
        let a = library::asset(&key).unwrap();
        let mut needs = a.needs.clone();
        needs.sort();
        assert_eq!(needs, ["mine:backgrounds/room", "mine:scripts/greet", "mine:sprites/old_man"]);
        let mut names: Vec<String> = a.variables.iter().map(|v| v.name.clone()).collect();
        names.sort();
        assert_eq!(names, ["answer", "met_old_man", "talks", "visits"]);
        assert_eq!(library::variables_of(&key).len(), 4, "the script's talks is the scene's");
        assert!(dir.join("scripts/greet/greet.json").is_file());
        // Each saved copy in the game remembers its asset.
        let script = crate::model::custom_scripts(&p).into_iter().find(|s| s.id() == scr).unwrap();
        assert_eq!(script.value["from"]["asset"], "scripts/greet");

        // Into a new game: everything comes, the variables made, the ids its own.
        let other = crate::template::blank_project("Other");
        let (q, sc, notes) = library::add_mapped(&other, &key, &library::Mapping::new()).unwrap();
        assert!(notes.iter().any(|n| n.contains("this game hasn't got")), "{notes:?}");
        let errs = builds(&q).unwrap_err();
        assert!(errs.lines().all(|l| l.contains("sc_garden")), "only the door to the garden: {errs}");
        let room = crate::model::scene_by_id(&q, &sc).unwrap();
        assert_eq!(room.name(), "Room");
        assert_eq!(library::game_vars(&q, "number").len(), 3);
        assert_eq!(crate::model::custom_scripts(&q).len(), 1);
        // With its door pointed home, it plays.
        let q = crate::model::update_scene(&q, &sc, |s| s["triggers"] = json!({}));
        builds(&q).unwrap();

        // Saved again unchanged, the pictures are used as they are; the scene and the script
        // are saved again.
        let (_, _) = save(&p, "sc_room").unwrap();
        assert_eq!(library::asset("mine:sprites/old_man").unwrap().revision, 1);
        assert_eq!(library::asset(&key).unwrap().revision, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A scene carried to another game plays the same there: the player below the old man
    /// walks up to him and presses A; his talk counts in the scene's `talks` (his own event and the
    /// Greet script's), and his words open the text box, in both games alike.
    #[test]
    fn a_carried_scene_plays_the_same() {
        let (_g, dir) = mine("plays");
        let (p, _) = room_with_a_script();
        let (_, key) = save(&p, "sc_room").unwrap();
        let (q, sc, _) = library::add_mapped(&crate::template::blank_project("Other"), &key, &library::Mapping::new()).unwrap();
        let q = crate::model::update_scene(&q, &sc, |s| s["triggers"] = json!({}));
        let talk = |p: &Project, scene: &str| -> (i32, bool) {
            let p = crate::model::play_from(p, scene, 146, 84);
            let p = crate::model::update_project_json(&p, |j| j["start"]["direction"] = "up".into());
            let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
            let w = crate::play::watch_list(&b.map, &p);
            let mut c = crate::play::Console::new(&crate::play::BiosChoice::find(None), &b.rom).unwrap();
            while !c.launched() {
                c.launch_step();
            }
            (0..30).for_each(|_| c.frame());
            // Up against him, then A.
            (0..20).for_each(|_| c.step(gc_core::button::UP));
            (0..2).for_each(|_| c.step(0));
            (0..2).for_each(|_| c.step(gc_core::button::A));
            (0..30).for_each(|_| c.step(0));
            let talks = c.read(w.iter().find(|w| w.name == "talks").expect("the scene's talks"));
            (talks, c.sys.peek(b.label("text_open").unwrap()) != 0)
        };
        let here = talk(&p, "sc_room");
        assert_eq!(here, (2, true), "talked to: counted twice, his words shown");
        assert_eq!(talk(&q, &sc), here, "the same in the other game");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An actor saved alone, with its sprite and the script it calls, placed in another
    /// game's scene; one that names another of its scene's actors is refused.
    #[test]
    fn an_actor_is_saved_and_placed() {
        let (_g, dir) = mine("actor");
        let (p, _) = room_with_a_script();
        let (p, key) = save_actor(&p, "sc_room", "a_old_man").unwrap();
        assert_eq!(key, "mine:actors/old_man");
        let a = library::asset(&key).unwrap();
        assert_eq!(a.kind, "actor");
        assert_eq!(library::heading(&a), "My library");
        let actor = &crate::model::scene_by_id(&p, "sc_room").unwrap().scene["actors"]["a_old_man"];
        assert_eq!(actor["from"]["asset"], "actors/old_man");
        builds(&p).unwrap();

        let other = crate::template::blank_project("Other");
        let (q, id, _) = library::place_actor(&other, &key, "sc_start", (50, 60), &library::Mapping::new()).unwrap();
        let placed = &crate::model::scene_by_id(&q, "sc_start").unwrap().scene["actors"][&id];
        assert_eq!(placed["name"], "Old man");
        builds(&q).unwrap();

        let (p, guard) = crate::model::add_actor(&p, "sc_room", "sp_old_man", 30, 30);
        let mv = json!({ "id": "e_lib3", "type": "actor.move_to", "actor": guard, "x": 10, "y": 10 });
        let p = crate::model::update_scene(&p, "sc_room", |s| s["actors"]["a_old_man"]["scripts"]["interact"].as_array_mut().unwrap().push(mv));
        let e = save_actor(&p, "sc_room", "a_old_man").unwrap_err();
        assert!(e.contains("the actor ") && e.contains("$self"), "{e}");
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
