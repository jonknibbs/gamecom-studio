//! Variables and constants (global, scene and actor), their names, saving, levels and the
//! password.

use super::*;

/// Who a variable belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    /// project.json: global variables and flags.
    Game,
    Scene(String),
    Actor(String, String),
}

/// Every name variables, constants and parameters use, with the id that has it.
fn all_names(p: &Project) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut add = |o: &Value| {
        for (id, x) in o.as_object().into_iter().flatten() {
            out.push((x["name"].as_str().unwrap_or("").to_owned(), id.clone()));
        }
    };
    let pj = project_json(p);
    add(&pj["variables"]);
    add(&pj["constants"]);
    for s in scenes(p) {
        add(&s.scene["variables"]);
        for a in s.scene["actors"].as_object().into_iter().flatten().map(|(_, a)| a) {
            add(&a["variables"]);
        }
    }
    for s in custom_scripts(p) {
        for x in s.value["params"].as_array().into_iter().flatten() {
            out.push((x["name"].as_str().unwrap_or("").to_owned(), x["id"].as_str().unwrap_or("").to_owned()));
        }
    }
    out
}

/// `base_1`, `base_2`, ...: the first no variable, constant or parameter has.
pub fn unique_name(p: &Project, base: &str) -> String {
    let names = all_names(p);
    (1..).map(|n| format!("{base}_{n}")).find(|n| !names.iter().any(|x| &x.0 == n)).unwrap()
}

/// Whether `name` can name the variable `id`: a word expressions can use, not taken.
pub fn check_name(p: &Project, id: &str, name: &str) -> Result<(), String> {
    let ok = name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !ok {
        return Err("letters, digits and _, starting with a letter (up to 32)".into());
    }
    if crate::expr::KEYWORDS.contains(&name) {
        return Err(format!("\"{name}\" is a word expressions use"));
    }
    if all_names(p).iter().any(|(n, other)| n == name && other != id) {
        return Err(format!("something else is called \"{name}\""));
    }
    Ok(())
}

/// The file and the JSON pointer of the `variables` (or `constants`) object holding `id`.
fn var_home(p: &Project, id: &str) -> Option<(String, String)> {
    let pj = project_json(p);
    for k in ["variables", "constants"] {
        if pj[k].get(id).is_some() {
            return Some(("project.json".into(), format!("/{k}")));
        }
    }
    for s in scenes(p) {
        if s.scene["variables"].get(id).is_some() {
            return Some((s.path, "/variables".into()));
        }
        for (a, x) in s.scene["actors"].as_object().into_iter().flatten() {
            if x["variables"].get(id).is_some() {
                return Some((s.path.clone(), format!("/actors/{a}/variables")));
            }
        }
    }
    None
}

/// Change a variable or constant wherever it lives.
pub fn update_var(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some((file, ptr)) = var_home(p, id) else { return p.clone() };
    let Some(mut root) = p.read_json(&file) else { return p.clone() };
    if let Some(v) = root.pointer_mut(&format!("{ptr}/{id}")) {
        f(v);
    }
    p.with_json(&file, &root)
}

/// The save layout changed: old saves must read as no save.
pub fn bump_layout(j: &mut Value) {
    let v = j["save"]["layoutVersion"].as_u64().unwrap_or(0);
    j["save"]["layoutVersion"] = (v % 255 + 1).into();
}

/// A program id for a game that saves: not 0000 (no saves), and not one whose security check
/// bytes all fall in the code banks (table row 10), so the cart always packs.
pub fn fresh_program_id(seed: &str) -> u16 {
    let mut h: u32 = 2166136261;
    for b in seed.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let mut id = (h ^ (h >> 16)) as u16;
    while id == 0 || gc_pack::checksum_for(id) & 0xF == 10 {
        id = id.wrapping_add(1);
    }
    id
}

/// Tick or untick "saved" on a global variable. The layout version goes up, and a game that
/// starts saving with program id 0000 gets an id of its own.
pub fn set_saved(p: &Project, id: &str, saved: bool) -> Project {
    let q = update_var(p, id, |v| {
        if saved {
            v["saved"] = true.into();
        } else if let Some(o) = v.as_object_mut() {
            o.remove("saved");
        }
    });
    update_project_json(&q, |j| {
        bump_layout(j);
        if saved {
            give_program_id(j);
        }
    })
}

/// A game that starts saving with program id 0000 gets an id of its own.
pub fn give_program_id(j: &mut Value) {
    if j["cart"]["programId"].as_str().is_none_or(|s| s == "0000") {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let seed = format!("{}{nanos}", j["cart"]["name"]);
        j["cart"]["programId"] = format!("{:04X}", fresh_program_id(&seed)).into();
    }
}

// ---------------------------------------------------------------- the level list
// project.json's levels (gc_studio::project::Arrival): list, after, saved, password.

/// The levels, in order (level 1 first): each a scene, x, y and maybe a direction.
pub fn levels(p: &Project) -> Vec<Value> {
    project_json(p)["levels"]["list"].as_array().cloned().unwrap_or_default()
}

/// The numbers (1 for the first) of the levels in scene `id`.
pub fn level_numbers(p: &Project, id: &str) -> Vec<usize> {
    levels(p).iter().enumerate().filter(|(_, l)| l["scene"] == id).map(|(i, _)| i + 1).collect()
}

/// Write the list, f applied. A saved level takes the bits 0 to the number of levels need,
/// so when that changes the layout version goes up.
fn update_levels(p: &Project, f: impl FnOnce(&mut Vec<Value>)) -> Project {
    let mut list = levels(p);
    let before = gc_studio::save_width(0, list.len() as i32);
    f(&mut list);
    let after = gc_studio::save_width(0, list.len() as i32);
    update_project_json(p, |j| {
        if !j["levels"].is_object() {
            j["levels"] = json!({});
        }
        j["levels"]["list"] = json!(list);
        if before != after && j["levels"]["saved"] == true {
            bump_layout(j);
        }
    })
}

/// A new level at the end, in scene `id`: the player arrives at the scene's middle (or at
/// the start, in the start scene), facing down.
pub fn add_level(p: &Project, id: &str) -> Project {
    let j = project_json(p);
    let (x, y) = if j["start"]["scene"] == id {
        (j["start"]["x"].as_i64().unwrap_or(0), j["start"]["y"].as_i64().unwrap_or(0))
    } else {
        let (w, h) = scene_by_id(p, id).map_or((200, 160), |s| scene_size(p, &s.scene));
        (w as i64 / 2, h as i64 / 2)
    };
    update_levels(p, |l| l.push(json!({ "scene": id, "x": x, "y": y, "direction": "down" })))
}

/// Level `from` (0 for the first) moved to be level `to`, the others closing up.
pub fn move_level(p: &Project, from: usize, to: usize) -> Project {
    update_levels(p, |l| {
        if from < l.len() && to < l.len() {
            let v = l.remove(from);
            l.insert(to, v);
        }
    })
}

pub fn remove_level(p: &Project, i: usize) -> Project {
    update_levels(p, |l| {
        if i < l.len() {
            l.remove(i);
        }
    })
}

/// Change level `i` (0 for the first).
pub fn update_level(p: &Project, i: usize, f: impl FnOnce(&mut Value)) -> Project {
    update_levels(p, |l| {
        if let Some(v) = l.get_mut(i) {
            f(v);
        }
    })
}

/// Where the game goes after the last level: a scene (the player at its middle, as it
/// faced), or None for the start.
pub fn set_levels_after(p: &Project, scene: Option<&str>) -> Project {
    let at = scene.map(|id| {
        let (w, h) = scene_by_id(p, id).map_or((200, 160), |s| scene_size(p, &s.scene));
        json!({ "scene": id, "x": w / 2, "y": h / 2 })
    });
    update_project_json(p, |j| {
        if !j["levels"].is_object() {
            j["levels"] = json!({ "list": [] });
        }
        match at {
            Some(a) => j["levels"]["after"] = a,
            None => {
                j["levels"].as_object_mut().unwrap().remove("after");
            }
        }
    })
}

/// Keep the level in the save (the layout version goes up; a game that starts saving gets a
/// program id), or in the password (first).
pub fn set_level_kept(p: &Project, key: &str, on: bool) -> Project {
    update_project_json(p, |j| {
        if !j["levels"].is_object() {
            j["levels"] = json!({ "list": [] });
        }
        if on {
            j["levels"][key] = true.into();
        } else {
            j["levels"].as_object_mut().unwrap().remove(key);
        }
        if key == "saved" {
            bump_layout(j);
            if on {
                give_program_id(j);
            }
        } else if !j["save"]["layoutVersion"].is_u64() {
            j["save"]["layoutVersion"] = 1.into();
        }
    })
}

/// The variables in the password (project.json's save.password), in order.
pub fn password_vars(p: &Project) -> Vec<String> {
    project_json(p)["save"]["password"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_owned)).collect()
}

/// Put a global variable in the password (at the end) or take it out. Unlike "saved", this
/// leaves the layout version alone, so the game's saves still load.
pub fn set_in_password(p: &Project, id: &str, on: bool) -> Project {
    let mut list = password_vars(p);
    list.retain(|x| x != id);
    if on {
        list.push(id.to_owned());
    }
    update_project_json(p, |j| {
        if list.is_empty() {
            if let Some(s) = j["save"].as_object_mut() {
                s.remove("password");
            }
        } else {
            if !j["save"]["layoutVersion"].is_u64() {
                j["save"]["layoutVersion"] = 1.into();
            }
            j["save"]["password"] = json!(list);
        }
    })
}

/// Set or clear a number's range (min, max); its starting value is kept inside it. A saved
/// number's range is part of the save layout.
pub fn set_range(p: &Project, id: &str, range: Option<(i64, i64)>) -> Project {
    let mut saved = false;
    let q = update_var(p, id, |v| {
        saved = v["saved"] == true;
        let o = v.as_object_mut().unwrap();
        match range {
            Some((lo, hi)) => {
                let (lo, hi) = (lo.min(hi), lo.max(hi));
                o.insert("min".into(), lo.into());
                o.insert("max".into(), hi.into());
                let init = o.get("initial").and_then(Value::as_i64).unwrap_or(0).clamp(lo, hi);
                o.insert("initial".into(), init.into());
            }
            None => {
                o.remove("min");
                o.remove("max");
            }
        }
    });
    if saved { update_project_json(&q, bump_layout) } else { q }
}

pub fn delete_var(p: &Project, id: &str) -> Project {
    let Some((file, ptr)) = var_home(p, id) else { return p.clone() };
    let Some(mut root) = p.read_json(&file) else { return p.clone() };
    let mut saved = false;
    if let Some(o) = root.pointer_mut(&ptr).and_then(|o| o.as_object_mut()) {
        saved = o.remove(id).is_some_and(|v| v["saved"] == true);
        if o.is_empty() && file != "project.json" {
            let (holder, key) = ptr.rsplit_once('/').unwrap();
            if let Some(h) = root.pointer_mut(holder).and_then(|h| h.as_object_mut()) {
                h.remove(key);
            }
        }
    }
    if saved {
        bump_layout(&mut root); // saved variables are globals, in project.json
    }
    let q = p.with_json(&file, &root);
    if password_vars(&q).iter().any(|x| x == id) { set_in_password(&q, id, false) } else { q }
}

/// A new global number or flag.
pub fn add_global(p: &Project, flag: bool) -> (Project, String) {
    let id = new_id(p, "v");
    let name = unique_name(p, if flag { "flag" } else { "number" });
    let v = if flag { json!({ "name": name, "kind": "flag" }) } else { json!({ "name": name, "kind": "number" }) };
    (update_project_json(p, |j| insert(j, "variables", &id, v)), id)
}

pub fn add_constant(p: &Project) -> (Project, String) {
    let id = new_id(p, "k");
    let name = unique_name(p, "constant");
    (update_project_json(p, |j| insert(j, "constants", &id, json!({ "name": name, "value": 0 }))), id)
}

/// A scene variable (at most 32) or actor variable (at most 4).
pub fn add_local(p: &Project, owner: &Owner) -> Result<(Project, String), String> {
    let id = new_id(p, "v");
    let name = unique_name(p, "local");
    let (scene, max) = match owner {
        Owner::Game => return Ok(add_global(p, false)),
        Owner::Scene(s) => (s, 32),
        Owner::Actor(s, _) => (s, 4),
    };
    let sc = scene_by_id(p, scene).ok_or("no such scene")?;
    let holder = match owner {
        Owner::Actor(_, a) => &sc.scene["actors"][a],
        _ => &sc.scene,
    };
    if holder["variables"].as_object().is_some_and(|o| o.len() >= max) {
        return Err(format!("{max} is the most it can have"));
    }
    let q = update_scene(p, scene, |s| {
        let h = match owner {
            Owner::Actor(_, a) => &mut s["actors"][a],
            _ => s,
        };
        insert(h, "variables", &id, json!({ "name": name, "initial": 0 }));
    });
    Ok((q, id))
}
