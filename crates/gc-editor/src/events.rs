//! Events: the kinds the editor offers, a new event of each kind, a one-line summary of any
//! event, and edits on event lists. A list is named by its file and a JSON pointer to the
//! array (`/actors/a_old_man/scripts/interact`); an event by its id, unique in the project.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::expr::{self, Scope};
use crate::model;
use crate::project::Project;

pub struct Kind {
    pub ty: &'static str,
    pub label: &'static str,
    pub group: &'static str,
}

const fn k(ty: &'static str, label: &'static str, group: &'static str) -> Kind {
    Kind { ty, label, group }
}

/// The events engine v0 runs, in menu order.
pub const KINDS: &[Kind] = &[
    k("text.show", "Show text", "Text"),
    k("text.choice", "Ask a question", "Text"),
    k("text.number", "Ask for a number", "Text"),
    k("text.print", "Print text", "Text"),
    k("text.clear", "Clear text", "Text"),
    k("menu", "Menu", "Text"),
    k("control.if", "If", "Control"),
    k("control.loop", "Repeat", "Control"),
    k("control.while", "Repeat while", "Control"),
    k("control.wait", "Wait", "Control"),
    k("control.wait_until", "Wait until", "Control"),
    k("control.call", "Call a script", "Control"),
    k("control.stop", "Stop this script", "Control"),
    k("var.set", "Set a variable", "Variables"),
    k("var.add", "Add to a variable", "Variables"),
    k("var.random", "Random number", "Variables"),
    k("flag.set", "Set a flag", "Variables"),
    k("flag.toggle", "Toggle a flag", "Variables"),
    k("actor.move_to", "Move to", "Actors"),
    k("actor.move_by", "Move by", "Actors"),
    k("actor.set_position", "Put at", "Actors"),
    k("actor.face", "Face", "Actors"),
    k("actor.show", "Show", "Actors"),
    k("actor.hide", "Hide", "Actors"),
    k("actor.set_animation", "Play an animation", "Actors"),
    k("actor.release_animation", "Back to idle and walk", "Actors"),
    k("actor.wait_signal", "Wait for an animation's signal", "Actors"),
    k("actor.set_palette", "Change shades", "Actors"),
    k("actor.set_speed", "Set speed", "Actors"),
    k("actor.launch", "Launch a projectile", "Actors"),
    k("actor.remove", "Remove", "Actors"),
    k("object.carry", "Give an object", "Objects"),
    k("object.drop", "Put an object down", "Objects"),
    k("object.use", "Use an object", "Objects"),
    k("object.move", "Move an object", "Objects"),
    k("object.remove", "Take an object away", "Objects"),
    k("object.reset", "Put every object back", "Objects"),
    k("inventory.open", "Open the inventory", "Objects"),
    k("inventory.tap", "The adventure's tap", "Objects"),
    k("collectable.if_all", "If all are collected", "Objects"),
    k("collectable.reset", "Put collectables back", "Objects"),
    k("scene.change", "Go to a scene", "Scene"),
    k("scene.shake", "Shake the screen", "Scene"),
    k("level.next", "Go to the next level", "Scene"),
    k("level.go", "Go to a level", "Scene"),
    k("input.wait", "Wait for a button", "Input"),
    k("input.attach", "When a button is pressed", "Input"),
    k("input.detach", "Forget a button", "Input"),
    k("sound.music", "Play music", "Sound"),
    k("sound.stop_music", "Stop the music", "Sound"),
    k("sound.effect", "Play a sound effect", "Sound"),
    k("save.save", "Save the game", "Save"),
    k("save.load", "Load the save", "Save"),
    k("save.if_saved", "If there's a save", "Save"),
    k("save.erase", "Erase the save", "Save"),
    k("password.show", "Show the password", "Save"),
    k("password.enter", "Enter a password", "Save"),
    k("comment", "Comment", "Other"),
    k("raw.bytecode", "VM bytecode", "Other"),
];

pub const GROUPS: [&str; 10] = ["Text", "Control", "Variables", "Actors", "Objects", "Scene", "Input", "Sound", "Save", "Other"];

pub fn kind(ty: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.ty == ty)
}

/// The keys of an event that hold nested event lists, in display order.
pub fn bodies(ty: &str) -> &'static [&'static str] {
    match ty {
        "control.if" | "save.if_saved" | "password.enter" | "collectable.if_all" => &["then", "else"],
        "control.loop" | "control.while" => &["body"],
        "input.attach" => &["script"],
        _ => &[],
    }
}

/// A new event of kind `ty`, filled in with something sensible for where it goes.
pub fn new_event(p: &Project, ty: &str, scope: &Scope) -> Value {
    let id = model::new_id(p, "e");
    let actor = scope.actors.first().map_or("$player", |a| a.1.as_str()).to_owned();
    let number = scope.numbers().next().map_or(String::new(), |v| v.id.clone());
    let flag = scope.flags().next().map_or(String::new(), |v| v.id.clone());
    let object = crate::objects::all(p).first().map_or(String::new(), |o| o.0.clone());
    let mut e = match ty {
        "comment" => json!({ "text": "" }),
        "control.if" => json!({ "condition": 1, "then": [] }),
        "save.if_saved" | "password.enter" => json!({ "then": [] }),
        "sound.music" => json!({ "music": model::music(p).first().and_then(|m| m["id"].as_str()).unwrap_or("") }),
        "sound.effect" => json!({ "sound": model::sound_effects(p).first().and_then(|m| m["id"].as_str()).unwrap_or("") }),
        "control.loop" => json!({ "count": 3, "body": [] }),
        "control.while" => json!({ "condition": 0, "body": [] }),
        "control.wait" => json!({ "ticks": 30 }),
        "control.wait_until" => json!({ "condition": 1 }),
        "control.call" => {
            let s = model::custom_scripts(p).first().map_or(String::new(), |s| s.id().to_owned());
            json!({ "script": s })
        }
        "var.set" | "var.add" => json!({ "var": number, "value": 1 }),
        "var.random" => json!({ "var": number, "min": 1, "max": 6 }),
        "flag.set" => json!({ "flag": flag, "value": true }),
        "flag.toggle" => json!({ "flag": flag }),
        "actor.move_to" | "actor.set_position" => json!({ "actor": actor, "x": 100, "y": 80 }),
        "actor.move_by" => json!({ "actor": actor, "dx": 16, "dy": 0 }),
        "actor.face" => json!({ "actor": actor, "direction": "down" }),
        "actor.show" | "actor.hide" | "actor.release_animation" => json!({ "actor": actor }),
        "actor.remove" => {
            let a = scope.actors.iter().map(|a| a.1.as_str()).find(|a| *a != "$player").unwrap_or("$self");
            json!({ "actor": a })
        }
        "actor.set_speed" => json!({ "actor": actor, "speed": 1 }),
        "actor.launch" => {
            // A sprite that looks like a projectile: the smallest one.
            let sprites = model::sprites(p);
            let size = |s: &&Value| s["hitbox"]["w"].as_i64().unwrap_or(99) * s["hitbox"]["h"].as_i64().unwrap_or(99);
            let s = sprites.iter().min_by_key(size).and_then(|s| s["id"].as_str()).unwrap_or("").to_owned();
            json!({ "actor": "$self", "sprite": s, "speed": 2, "group": "1" })
        }
        "actor.set_animation" => {
            let names = model::animation_names(p);
            let a = names.iter().find(|n| *n != "idle" && *n != "walk").or(names.first()).cloned().unwrap_or_default();
            json!({ "actor": actor, "animation": a })
        }
        "actor.wait_signal" => json!({ "actor": actor, "signal": model::signal_names(p).first().cloned().unwrap_or_default() }),
        "actor.set_palette" => json!({ "actor": actor, "effect": { "effect": "flash", "pen": 0, "ticks": 8 } }),
        "text.show" => json!({ "pages": ["Hello!"] }),
        "text.choice" => json!({ "var": number, "prompt": "Are you sure?", "options": ["Yes", "No"] }),
        "text.number" => json!({ "var": number, "prompt": "How many?", "min": 0, "max": 99 }),
        "text.print" => json!({ "text": "PRESS START", "row": 9 }),
        "text.clear" => json!({}),
        "menu" => json!({ "options": [{ "text": "Start" }, { "text": "Options" }], "row": 7, "var": number }),
        "scene.change" => {
            let s = model::scenes(p).first().map_or(String::new(), |s| s.id().to_owned());
            json!({ "scene": s, "x": 100, "y": 80, "transition": "none" })
        }
        "scene.shake" => json!({ "ticks": 30, "strength": 2 }),
        "level.next" => json!({ "transition": "none" }),
        "level.go" => json!({ "level": 1, "transition": "none" }),
        "input.wait" => json!({ "buttons": ["a"] }),
        "object.carry" | "object.remove" => json!({ "object": object }),
        "object.drop" | "object.use" => json!({ "object": "$used" }),
        "collectable.if_all" => json!({ "kind": crate::collectables::kinds(p).first().map_or(String::new(), |k| k.0.clone()), "in": "scene", "then": [] }),
        "collectable.reset" => json!({}),
        "object.move" => {
            let scene = scope.scenes.first().map_or(String::new(), |s| s.0.clone());
            json!({ "object": object, "scene": scene, "x": 100, "y": 80 })
        }
        "input.attach" => json!({ "button": "a", "script": [] }),
        "input.detach" => json!({ "button": "a" }),
        "raw.bytecode" => json!({ "hex": "00" }),
        _ => json!({}),
    };
    let o = e.as_object_mut().unwrap();
    let mut out = serde_json::Map::new();
    out.insert("id".into(), id.into());
    out.insert("type".into(), ty.into());
    out.append(o);
    Value::Object(out)
}

/// With a capital first letter.
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A palette effect in a few words.
pub fn palette_summary(v: &Value) -> String {
    let pen = v["pen"].as_u64().unwrap_or(0);
    match v["effect"].as_str().unwrap_or("none") {
        "flash" => format!("flash pen {pen} for {} ticks", v["ticks"].as_u64().unwrap_or(0)),
        "silhouette" => format!("all pen {pen}"),
        "remap" => {
            let m: Vec<String> = (1..4).map(|i| v["map"][i].as_u64().unwrap_or(i as u64).to_string()).collect();
            format!("pens 1, 2, 3 drawn as {}", m.join(", "))
        }
        _ => "shades as drawn".into(),
    }
}

fn quote(s: &str, n: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > n { format!("\"{}...\"", flat.chars().take(n).collect::<String>()) } else { format!("\"{flat}\"") }
}

/// Text with `{$id}` shown as `{name}`.
fn named(text: &str, scope: &Scope) -> String {
    let t = scope.vars.iter().fold(text.to_owned(), |t, v| t.replace(&format!("{{${}}}", v.id), &format!("{{{}}}", v.name)));
    scope.kinds.iter().fold(t, |t, k| t.replace(&format!("{{${}}}", k.1), &format!("{{{}}}", k.2)).replace(&format!("{{${}.", k.1), &format!("{{{}.", k.2)))
}

/// The object an event names: its name, or the one picked in the inventory (`$used`).
fn object_label(p: &Project, e: &Value) -> String {
    match e["object"].as_str() {
        Some("$used") => "the object picked in the inventory".into(),
        Some(id) if !id.is_empty() => crate::objects::name(p, id),
        _ => "(choose)".into(),
    }
}

/// One line saying what an event does, with the scope's names.
pub fn summary(e: &Value, scope: &Scope, p: &Project) -> String {
    let x = |k: &str| expr::print(&e[k], scope);
    let var = |k: &str| {
        let id = e[k].as_str().unwrap_or("");
        scope.var(id).map_or_else(|| if id.is_empty() { "(choose)".into() } else { format!("?{id}") }, |v| v.name.clone())
    };
    let actor = || scope.actor_label(e["actor"].as_str().unwrap_or(""));
    let ty = e["type"].as_str().unwrap_or("?");
    match ty {
        "comment" => format!("# {}", e["text"].as_str().unwrap_or("")),
        "control.if" => format!("If {}", x("condition")),
        "control.loop" => match e.get("count") {
            Some(c) => format!("Repeat {} times", expr::print(c, scope)),
            None => "Repeat forever".into(),
        },
        "control.while" => format!("Repeat while {}", x("condition")),
        "control.wait" => format!("Wait {} ticks", x("ticks")),
        "control.wait_until" => format!("Wait until {}", x("condition")),
        "control.call" => {
            let id = e["script"].as_str().unwrap_or("");
            let name = model::custom_scripts(p).into_iter().find(|s| s.id() == id).map_or_else(|| format!("?{id}"), |s| s.name().to_owned());
            let args: Vec<String> = e["args"].as_array().into_iter().flatten().map(|a| expr::print(a, scope)).collect();
            if args.is_empty() { format!("Call {name}") } else { format!("Call {name}({})", args.join(", ")) }
        }
        "control.stop" => "Stop this script".into(),
        "var.set" => format!("{} = {}", var("var"), x("value")),
        "var.add" => format!("{} += {}", var("var"), x("value")),
        "var.random" => format!("{} = a random number from {} to {}", var("var"), x("min"), x("max")),
        "flag.set" => format!("{} = {}", var("flag"), if e["value"] == true { "on" } else { "off" }),
        "flag.toggle" => format!("Toggle {}", var("flag")),
        "actor.move_to" | "actor.move_by" => {
            let (what, a, b) = if ty == "actor.move_to" { ("to", "x", "y") } else { ("by", "dx", "dy") };
            let walls = if e["collide"] == true { ", stopping at walls" } else { "" };
            format!("Move {} {what} {}, {}{walls}", actor(), x(a), x(b))
        }
        "actor.set_position" => format!("Put {} at {}, {}", actor(), x("x"), x("y")),
        "actor.face" => {
            // At the start of the line: "This actor faces down".
            let who = cap(&actor());
            match e["towards"].as_str() {
                Some(t) => format!("{who} faces {}", scope.actor_label(t)),
                None => format!("{who} faces {}", e["direction"].as_str().unwrap_or("?")),
            }
        }
        "actor.show" => format!("Show {}", actor()),
        "actor.set_animation" => format!(
            "{} plays {}{}",
            cap(&actor()),
            e["animation"].as_str().unwrap_or("?"),
            if e["wait"] == true { " and waits for it" } else { "" }
        ),
        "actor.release_animation" => format!("{} goes back to idle and walk", cap(&actor())),
        "actor.wait_signal" => format!("Wait for {}'s signal {}", actor(), e["signal"].as_str().unwrap_or("?")),
        "actor.set_palette" => format!("{}: {}", cap(&actor()), palette_summary(&e["effect"])),
        "actor.hide" => format!("Hide {}", actor()),
        "actor.remove" => format!("Remove {}", actor()),
        "actor.set_speed" => format!("{}'s speed: {} pixels a tick", cap(&actor()), e["speed"].as_f64().map_or("?".into(), |s| s.to_string())),
        "actor.launch" => {
            let id = e["sprite"].as_str().unwrap_or("");
            let name = model::sprites(p).iter().find(|s| s["id"] == id).and_then(|s| s["name"].as_str()).map_or_else(|| format!("?{id}"), str::to_owned);
            let way = e["direction"].as_str().map_or_else(|| "the way it faces".to_owned(), |d| d.to_owned());
            format!("{} launches {name} {way}", cap(&actor()))
        }
        "text.show" => {
            let pages: Vec<&str> = e["pages"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).collect();
            let more = if pages.len() > 1 { format!(" (+{} more)", pages.len() - 1) } else { String::new() };
            let top = if e["position"] == "top" { " at the top" } else { "" };
            format!("Say {}{more}{top}", quote(&named(pages.first().copied().unwrap_or(""), scope), 32))
        }
        "text.choice" => {
            let opts: Vec<&str> = e["options"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).collect();
            format!("Ask {} [{}] into {}", quote(&named(e["prompt"].as_str().unwrap_or(""), scope), 24), opts.join(" / "), var("var"))
        }
        "text.number" => format!(
            "Ask {} for {} ({} to {})",
            quote(&named(e["prompt"].as_str().unwrap_or(""), scope), 24),
            var("var"),
            e["min"].as_i64().unwrap_or(0),
            e["max"].as_i64().unwrap_or(0)
        ),
        "text.print" => {
            let at = match e["column"].as_i64() {
                Some(c) => format!("column {c}, row {}", e["row"].as_i64().unwrap_or(0)),
                None => format!("the middle of row {}", e["row"].as_i64().unwrap_or(0)),
            };
            let light = if e["ink"] == "light" { " in light ink" } else { "" };
            format!("Print {} at {at}{light}", quote(&named(e["text"].as_str().unwrap_or(""), scope), 24))
        }
        "menu" => {
            let opts: Vec<String> = e["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|o| {
                    let t = o.as_str().or(o["text"].as_str()).unwrap_or("");
                    if o["if"].is_null() { t.to_owned() } else { format!("{t}?") }
                })
                .collect();
            let into = if e["var"].is_string() { format!(" into {}", var("var")) } else { String::new() };
            format!("Menu [{}]{into}", opts.join(" / "))
        }
        "text.clear" => {
            let (from, to) = (e["from"].as_i64().unwrap_or(0), e["to"].as_i64().unwrap_or(gc_studio::engine::PT_ROWS as i64 - 1));
            if from == 0 && to == gc_studio::engine::PT_ROWS as i64 - 1 {
                "Clear the printed text".into()
            } else if from == to {
                format!("Clear the printed text on row {from}")
            } else {
                format!("Clear the printed text on rows {from} to {to}")
            }
        }
        "scene.change" => {
            let id = e["scene"].as_str().unwrap_or("");
            let name = model::scene_by_id(p, id).map_or_else(|| format!("?{id}"), |s| s.name().to_owned());
            let how = match e["transition"].as_str() {
                Some("fade") => ", fading",
                Some("flash") => ", with a flash",
                _ => "",
            };
            match (e["x"].as_i64(), e["y"].as_i64()) {
                (Some(x), Some(y)) => format!("Go to {name} at {x}, {y}{how}"),
                _ => format!("Go to {name}, where the player is{how}"),
            }
        }
        "scene.shake" => format!("Shake the screen for {} ticks", e["ticks"].as_i64().unwrap_or(0)),
        "level.next" | "level.go" => {
            let how = match e["transition"].as_str() {
                Some("fade") => ", fading",
                Some("flash") => ", with a flash",
                _ => "",
            };
            if ty == "level.next" { format!("Go to the next level{how}") } else { format!("Go to level {}{how}", x("level")) }
        }
        "input.wait" => {
            let b: Vec<&str> = e["buttons"].as_array().into_iter().flatten().filter_map(|b| b.as_str()).collect();
            format!("Wait for {}", b.join(" or "))
        }
        "input.attach" => format!("When {} is pressed, from now on:", e["button"].as_str().unwrap_or("?")),
        "input.detach" => format!("Forget {}", e["button"].as_str().unwrap_or("?")),
        "raw.bytecode" => format!("Bytecode {}", e["hex"].as_str().unwrap_or("")),
        "sound.music" | "sound.effect" => {
            let (key, all, what) = if ty == "sound.music" { ("music", model::music(p), "music") } else { ("sound", model::sound_effects(p), "sound") };
            let id = e[key].as_str().unwrap_or("");
            let name = all.iter().find(|m| m["id"] == id).and_then(|m| m["name"].as_str()).map_or_else(|| format!("?{id}"), str::to_owned);
            format!("Play {what} {name}")
        }
        "sound.stop_music" => "Stop the music".into(),
        "save.save" => "Save the game".into(),
        "save.load" => "Load the save".into(),
        "save.if_saved" => "If there's a save".into(),
        "save.erase" => "Erase the save".into(),
        "password.show" => "Show the password".into(),
        "object.carry" => format!("Give the player {}", object_label(p, e)),
        "object.drop" => format!("Put {} down where the player stands", object_label(p, e)),
        "object.use" => format!("Use {}", object_label(p, e)),
        "object.remove" => format!("Take {} out of the world", object_label(p, e)),
        "object.move" => {
            let id = e["scene"].as_str().unwrap_or("");
            let name = model::scene_by_id(p, id).map_or_else(|| format!("?{id}"), |s| s.name().to_owned());
            format!("Move {} to {name} at {}, {}", object_label(p, e), e["x"].as_i64().unwrap_or(0), e["y"].as_i64().unwrap_or(0))
        }
        "object.reset" => "Put every object back where it started".into(),
        "inventory.open" => if e["cancel"] == false { "Open the inventory (B doesn't close it)".into() } else { "Open the inventory".into() },
        "inventory.tap" => "The adventure's tap: the inventory, talking, using and putting down".into(),
        "password.enter" => "If a password is entered".into(),
        "collectable.if_all" => {
            let k = crate::collectables::kind_name(p, e["kind"].as_str().unwrap_or(""));
            if e["in"] == "scene" { format!("If every {k} in this scene is collected") } else { format!("If every {k} in the game is collected") }
        }
        "collectable.reset" => match e["kind"].as_str() {
            Some(k) => format!("Put every {} back, none collected", crate::collectables::kind_name(p, k)),
            None => "Put every collectable back, none collected".into(),
        },
        other => format!("{other} (the engine can't run this yet)"),
    }
}

// ------------------------------------------------------------------ list edits

/// The JSON pointer to the event with this id, searching nested lists.
pub fn find(v: &Value, id: &str) -> Option<String> {
    fn walk(v: &Value, id: &str, at: &mut String) -> Option<String> {
        match v {
            Value::Object(o) => {
                if o.get("id").and_then(|x| x.as_str()) == Some(id) && o.contains_key("type") {
                    return Some(at.clone());
                }
                for (k, x) in o {
                    let n = at.len();
                    at.push('/');
                    at.push_str(k);
                    if let Some(r) = walk(x, id, at) {
                        return Some(r);
                    }
                    at.truncate(n);
                }
                None
            }
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    let n = at.len();
                    at.push_str(&format!("/{i}"));
                    if let Some(r) = walk(x, id, at) {
                        return Some(r);
                    }
                    at.truncate(n);
                }
                None
            }
            _ => None,
        }
    }
    walk(v, id, &mut String::new())
}

/// The array at `ptr`, made (with any objects on the way) if it isn't there.
fn list_mut<'a>(root: &'a mut Value, ptr: &str) -> &'a mut Vec<Value> {
    let mut v = root;
    for key in ptr.split('/').skip(1) {
        if !v.is_object() && !v.is_array() {
            *v = json!({});
        }
        v = match v {
            Value::Array(a) => {
                let i: usize = key.parse().unwrap_or(0);
                &mut a[i]
            }
            _ => v.as_object_mut().unwrap().entry(key).or_insert(Value::Null),
        };
    }
    if !v.is_array() {
        *v = json!([]);
    }
    v.as_array_mut().unwrap()
}

/// Split `/a/b/3` into (`/a/b`, 3).
fn parent(ptr: &str) -> Option<(&str, usize)> {
    let (list, i) = ptr.rsplit_once('/')?;
    Some((list, i.parse().ok()?))
}

/// After a removal: an empty top-level script slot goes, and so does an empty `scripts`.
fn tidy(root: &mut Value, list: &str) {
    // Only slots in a `scripts` object: a custom script's own list, or a then, stays.
    let Some((owner, slot)) = list.rsplit_once('/').filter(|(o, _)| o.ends_with("/scripts")) else { return };
    if !root.pointer(list).and_then(|l| l.as_array()).is_some_and(|l| l.is_empty()) {
        return;
    }
    let Some(o) = root.pointer_mut(owner).and_then(|o| o.as_object_mut()) else { return };
    o.remove(slot);
    if o.is_empty() {
        let (holder, key) = owner.rsplit_once('/').unwrap();
        if let Some(h) = root.pointer_mut(holder).and_then(|h| h.as_object_mut()) {
            h.remove(key);
        }
    }
}

fn update_file(p: &Project, file: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some(mut root) = p.read_json(file) else { return p.clone() };
    f(&mut root);
    p.with_json(file, &root)
}

/// Insert `e` into the list at `list` (made if needed), at `index` or the end.
pub fn insert(p: &Project, file: &str, list: &str, index: Option<usize>, e: Value) -> Project {
    update_file(p, file, |root| {
        let l = list_mut(root, list);
        let i = index.unwrap_or(l.len()).min(l.len());
        l.insert(i, e);
    })
}

/// Change the event with this id.
pub fn update(p: &Project, file: &str, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    update_file(p, file, |root| {
        if let Some(ptr) = find(root, id)
            && let Some(e) = root.pointer_mut(&ptr)
        {
            f(e);
        }
    })
}

pub fn remove(p: &Project, file: &str, id: &str) -> Project {
    update_file(p, file, |root| {
        let Some((list, i)) = find(root, id).as_deref().and_then(parent).map(|(l, i)| (l.to_owned(), i)) else { return };
        if let Some(l) = root.pointer_mut(&list).and_then(|l| l.as_array_mut()) {
            l.remove(i);
        }
        tidy(root, &list);
    })
}

/// Move an event up (-1) or down (+1) within its list.
pub fn shift(p: &Project, file: &str, id: &str, by: i64) -> Project {
    update_file(p, file, |root| {
        let Some((list, i)) = find(root, id).as_deref().and_then(parent).map(|(l, i)| (l.to_owned(), i)) else { return };
        if let Some(l) = root.pointer_mut(&list).and_then(|l| l.as_array_mut()) {
            let j = i as i64 + by;
            if (0..l.len() as i64).contains(&j) {
                l.swap(i, j as usize);
            }
        }
    })
}

/// Move event `id` to place `to` in its list (counted without it): dragged there.
pub fn move_to(p: &Project, file: &str, id: &str, to: usize) -> Project {
    update_file(p, file, |root| {
        let Some((list, i)) = find(root, id).as_deref().and_then(parent).map(|(l, i)| (l.to_owned(), i)) else { return };
        if let Some(l) = root.pointer_mut(&list).and_then(|l| l.as_array_mut()) {
            let e = l.remove(i);
            l.insert(to.min(l.len()), e);
        }
    })
}

/// A copy of `e` (and every event inside it) with ids no file uses.
pub fn fresh(p: &Project, e: &Value) -> Value {
    let text: String = p.files.iter().filter(|(k, _)| k.ends_with(".json")).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect();
    let mut taken = HashSet::new();
    let mut n = 0;
    let mut next = || loop {
        n += 1;
        let id = format!("e_{n}");
        if !text.contains(&format!("\"{id}\"")) && taken.insert(id.clone()) {
            return id;
        }
    };
    fn walk(v: &mut Value, next: &mut dyn FnMut() -> String) {
        if let Some(o) = v.as_object_mut() {
            if o.contains_key("type") && o.contains_key("id") {
                o.insert("id".into(), next().into());
            }
            for x in o.values_mut() {
                walk(x, next);
            }
        } else if let Some(a) = v.as_array_mut() {
            for x in a {
                walk(x, next);
            }
        }
    }
    let mut c = e.clone();
    walk(&mut c, &mut next);
    c
}

/// Put a copy of the event right after it.
pub fn duplicate(p: &Project, file: &str, id: &str) -> Project {
    let Some(root) = p.read_json(file) else { return p.clone() };
    let Some(ptr) = find(&root, id) else { return p.clone() };
    let Some((list, i)) = parent(&ptr) else { return p.clone() };
    let copy = fresh(p, root.pointer(&ptr).unwrap());
    insert(p, file, list, Some(i + 1), copy)
}

/// Every top-level script slot in the project.
pub struct Slot {
    pub file: String,
    pub list: String,
    /// Who it belongs to and when it runs, for people: "Room: Old man, when talked to".
    pub place: String,
    pub at: expr::Place,
}

pub const ACTOR_SLOTS: [(&str, &str); 5] = [
    ("interact", "when talked to"),
    ("init", "at the start"),
    ("update", "every tick"),
    ("hit", "when hit"),
    ("animationEnd", "when an animation ends"),
];
/// A stompable actor's (platformers), after ACTOR_SLOTS.
pub const STOMPED_SLOT: (&str, &str) = ("stomped", "when stomped on");
pub const TRIGGER_SLOTS: [(&str, &str); 2] = [("enter", "on entering"), ("leave", "on leaving")];
pub const SCENE_SLOTS: [(&str, &str); 5] = [
    ("init", "on entering the scene"),
    ("update", "every tick"),
    ("touch", "when tapped elsewhere"),
    ("release", "when the stylus is let go elsewhere"),
    ("playerHit", "when the player is hit"),
];
pub const TOUCH_SLOTS: [(&str, &str); 2] = [("tap", "when tapped"), ("release", "when the stylus is let go")];

pub fn slots(p: &Project) -> Vec<Slot> {
    let mut out = vec![];
    for s in model::scenes(p) {
        let at = |actor: Option<&str>| expr::Place { scene: Some(s.id().to_owned()), actor: actor.map(str::to_owned), custom: None };
        for (slot, when) in SCENE_SLOTS {
            out.push(Slot { file: s.path.clone(), list: format!("/scripts/{slot}"), place: format!("{}, {when}", s.name()), at: at(None) });
        }
        for (id, a) in s.scene["actors"].as_object().into_iter().flatten() {
            let stomp = (a["stompable"] == true).then_some(STOMPED_SLOT);
            for (slot, when) in ACTOR_SLOTS.into_iter().chain(stomp) {
                let place = format!("{}: {}, {when}", s.name(), a["name"].as_str().unwrap_or(id));
                out.push(Slot { file: s.path.clone(), list: format!("/actors/{id}/scripts/{slot}"), place, at: at(Some(id)) });
            }
        }
        for (id, t) in s.scene["triggers"].as_object().into_iter().flatten() {
            for (slot, when) in TRIGGER_SLOTS {
                let place = format!("{}: {}, {when}", s.name(), t["name"].as_str().unwrap_or(id));
                out.push(Slot { file: s.path.clone(), list: format!("/triggers/{id}/scripts/{slot}"), place, at: at(None) });
            }
        }
        for (id, t) in s.scene["touchRegions"].as_object().into_iter().flatten() {
            for (slot, when) in TOUCH_SLOTS {
                let place = format!("{}: {}, {when}", s.name(), t["name"].as_str().unwrap_or(id));
                out.push(Slot { file: s.path.clone(), list: format!("/touchRegions/{id}/scripts/{slot}"), place, at: at(None) });
            }
        }
    }
    for (id, o) in crate::objects::all(p) {
        for (i, u) in o["uses"].as_array().into_iter().flatten().enumerate() {
            let on = if u["on"].is_null() { json!("anywhere") } else { u["on"].clone() };
            let place = format!("{}, used on {}", o["name"].as_str().unwrap_or(&id), crate::objects::on_label(p, &on));
            let at = expr::Place { scene: crate::objects::on_scene(p, &on), ..Default::default() };
            out.push(Slot { file: "project.json".into(), list: format!("/objects/{id}/uses/{i}/script"), place, at });
        }
    }
    for (id, k) in crate::collectables::kinds(p) {
        let place = format!("{}, on collect", k["name"].as_str().unwrap_or(&id));
        out.push(Slot { file: "project.json".into(), list: format!("/collectables/{id}/script"), place, at: expr::Place::default() });
    }
    for c in model::custom_scripts(p) {
        let at = expr::Place { custom: Some(c.id().to_owned()), ..Default::default() };
        out.push(Slot { file: c.path.clone(), list: "/script".into(), place: format!("script {}", c.name()), at });
    }
    out
}

/// Whether an event itself (not the events nested in it) mentions `id`: as its variable or
/// flag, in an expression, as a called script, or as `{$id}` in its text.
pub fn mentions(e: &Value, id: &str) -> bool {
    let nested = bodies(e["type"].as_str().unwrap_or(""));
    fn any(v: &Value, id: &str) -> bool {
        match v {
            Value::String(s) => s == id || s.contains(&format!("{{${id}}}")) || s.contains(&format!("{{${id}.")),
            Value::Array(a) => a.iter().any(|x| any(x, id)),
            Value::Object(o) => o.values().any(|x| any(x, id)),
            _ => false,
        }
    }
    e.as_object()
        .is_some_and(|o| o.iter().any(|(k, v)| k != "id" && k != "type" && !nested.contains(&k.as_str()) && any(v, id)))
}

/// Where `id` is used: (where, for people; the event's id).
pub fn uses(p: &Project, id: &str) -> Vec<(String, String)> {
    fn walk(list: &Value, id: &str, place: &str, out: &mut Vec<(String, String)>) {
        for e in list.as_array().into_iter().flatten() {
            if mentions(e, id) {
                out.push((place.to_owned(), e["id"].as_str().unwrap_or("").to_owned()));
            }
            for b in bodies(e["type"].as_str().unwrap_or("")) {
                walk(&e[*b], id, place, out);
            }
        }
    }
    let mut out = vec![];
    for s in slots(p) {
        if let Some(root) = p.read_json(&s.file)
            && let Some(list) = root.pointer(&s.list)
        {
            walk(list, id, &s.place, &mut out);
        }
    }
    out
}

/// Where a build problem is, for people, and how to get there.
#[derive(Debug, Clone, PartialEq)]
pub struct Located {
    /// "Room › Old man › when talked to › event 2 (Set talks to talks + 1)".
    pub place: String,
    /// What is wrong, without the JSON path.
    pub message: String,
    /// The scene to open, or the custom script.
    pub scene: Option<String>,
    pub custom: Option<String>,
    /// What to select in the scene: ("actors" | "triggers" | "touchRegions", id).
    pub owner: Option<(String, String)>,
    /// The script list's owner pointer ("/actors/a_1", "" for the scene) and slot.
    pub slot: Option<(String, String)>,
    /// The events to open, outermost first.
    pub events: Vec<String>,
}

/// A build problem's place in a project file (`actors.a_1.scripts.interact[1].var: ...`),
/// named for people. None when the message has no path the editor knows.
pub fn locate(p: &Project, file: &str, message: &str) -> Option<Located> {
    let (path, rest) = message.split_once(": ")?;
    if path.is_empty() || !path.chars().all(|c| c.is_ascii_alphanumeric() || "_.[]$-".contains(c)) {
        return None;
    }
    // `a.b[1].c` as keys and indexes.
    let mut toks: Vec<Result<String, usize>> = vec![];
    for part in path.split('.') {
        let mut it = part.split('[');
        let key = it.next().unwrap_or("");
        if !key.is_empty() {
            toks.push(Ok(key.to_owned()));
        }
        for i in it {
            toks.push(Err(i.strip_suffix(']')?.parse().ok()?));
        }
    }
    let message = if rest == "\"\" doesn't exist" { "nothing is chosen".to_owned() } else { rest.to_owned() };
    let root = p.read_json(file)?;
    let mut loc = Located { place: String::new(), message, scene: None, custom: None, owner: None, slot: None, events: vec![] };
    let mut names: Vec<String> = vec![];
    let mut at = expr::Place::default();
    let mut toks = toks.into_iter().peekable();
    let key = |t: Option<&Result<String, usize>>| t.and_then(|t| t.as_ref().ok().cloned());
    let mut node = &root;
    let mut owner_ptr = String::new();
    let mut slots: &[(&str, &str)] = &SCENE_SLOTS;
    let mut stepped = false;
    if file.starts_with("scenes/") {
        names.push(root["name"].as_str().unwrap_or(file).to_owned());
        loc.scene = root["id"].as_str().map(str::to_owned);
        at.scene = loc.scene.clone();
        if let Some(kind) = key(toks.peek()).filter(|k| ["actors", "triggers", "touchRegions"].contains(&k.as_str())) {
            toks.next();
            let id = key(toks.peek())?;
            toks.next();
            node = root.get(&kind)?.get(&id)?;
            names.push(node["name"].as_str().unwrap_or(&id).to_owned());
            owner_ptr = format!("/{kind}/{id}");
            slots = match kind.as_str() {
                "actors" => &ACTOR_SLOTS,
                "triggers" => &TRIGGER_SLOTS,
                _ => &TOUCH_SLOTS,
            };
            if kind == "actors" {
                at.actor = Some(id.clone());
            }
            loc.owner = Some((kind, id));
        }
    } else if file.starts_with("scripts/") {
        names.push(format!("script {}", root["name"].as_str().unwrap_or(file)));
        loc.custom = root["id"].as_str().map(str::to_owned);
        at.custom = loc.custom.clone();
    } else if file == "project.json" && key(toks.peek()).as_deref() == Some("objects") {
        // An object's Use table: `objects.o_1.uses[0].script[2]`, opened in its home scene.
        toks.next();
        let id = key(toks.peek())?;
        toks.next();
        let o = root.get("objects")?.get(&id)?;
        names.push(format!("object {}", o["name"].as_str().unwrap_or(&id)));
        // One that starts nowhere: opened in the start scene.
        loc.scene = if crate::objects::starts_nowhere(o) { root["start"]["scene"].as_str() } else { o["scene"].as_str() }.map(str::to_owned);
        loc.owner = Some(("objects".into(), id.clone()));
        if key(toks.peek()).as_deref() == Some("uses") {
            toks.next();
            if let Some(Err(i)) = toks.peek().cloned() {
                toks.next();
                let on = if o["uses"][i]["on"].is_null() { json!("anywhere") } else { o["uses"][i]["on"].clone() };
                names.push(format!("used on {}", crate::objects::on_label(p, &on)));
                at.scene = crate::objects::on_scene(p, &on);
                if key(toks.peek()).as_deref() == Some("script") {
                    toks.next();
                    node = &o["uses"][i];
                    stepped = true;
                }
            }
        }
    } else if file == "project.json" && key(toks.peek()).as_deref() == Some("collectables") {
        // A kind's On collect: `collectables.k_1.script[2]`, opened on one placed, in its scene.
        toks.next();
        let id = key(toks.peek())?;
        toks.next();
        let k = root.get("collectables")?.get(&id)?;
        names.push(format!("collectable {}", k["name"].as_str().unwrap_or(&id)));
        names.push("on collect".into());
        if let Some((s, c)) = model::scenes(p).into_iter().find_map(|s| crate::collectables::placed(&s.scene).into_iter().find(|c| c.1["kind"] == id.as_str()).map(|c| (s.id().to_owned(), c.0))) {
            loc.scene = Some(s);
            loc.owner = Some(("collectables".into(), c));
        }
        if key(toks.peek()).as_deref() == Some("script") {
            toks.next();
            node = k;
            stepped = true;
        }
    } else {
        return None;
    }
    // The script list: `scripts.<slot>` in a scene, `script` in a custom script.
    let list = match key(toks.peek()).as_deref() {
        Some("scripts") if loc.custom.is_none() => {
            toks.next();
            let slot = key(toks.peek())?;
            toks.next();
            let when = slots.iter().chain([&STOMPED_SLOT]).find(|s| s.0 == slot).map_or(slot.as_str(), |s| s.1);
            names.push(when.to_owned());
            loc.slot = Some((owner_ptr, slot.clone()));
            node.get("scripts")?.get(&slot)
        }
        Some("script") if loc.custom.is_some() => {
            toks.next();
            root.get("script")
        }
        // An object's use entry or a kind of collectable: its script, already stepped into.
        _ if stepped => node.get("script"),
        _ => None,
    };
    if let Some(mut list) = list {
        let scope = Scope::new(p, &at);
        while let Some(Err(i)) = toks.peek().cloned() {
            toks.next();
            let Some(e) = list.get(i) else { break };
            loc.events.push(e["id"].as_str().unwrap_or("").to_owned());
            let s = summary(e, &scope, p);
            let s = if s.chars().count() > 40 { format!("{}...", s.chars().take(40).collect::<String>()) } else { s };
            names.push(format!("event {} ({s})", i + 1));
            // Into the events nested in it: `then[0]`, `body[2]`.
            match key(toks.peek()) {
                Some(b) if bodies(e["type"].as_str().unwrap_or("")).contains(&b.as_str()) => {
                    toks.next();
                    if !matches!(toks.peek(), Some(Err(_))) {
                        break;
                    }
                    names.push(b);
                    list = &e[names.last().unwrap().as_str()];
                }
                _ => break,
            }
        }
    }
    loc.place = names.join(" › ");
    Some(loc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Place;
    use crate::project::tests::example;

    const ROOM: &str = "scenes/room.json";
    const TALK: &str = "/actors/a_old_man/scripts/interact";

    fn list(p: &Project, file: &str, ptr: &str) -> Vec<String> {
        p.read_json(file).and_then(|r| r.pointer(ptr).cloned()).and_then(|l| l.as_array().cloned()).unwrap_or_default().iter().map(|e| e["id"].as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn build_problems_are_placed_for_people() {
        let p = example();
        let l = locate(&p, ROOM, "actors.a_old_man.scripts.interact[3].then[2].var: \"\" doesn't exist").unwrap();
        assert_eq!(l.message, "nothing is chosen");
        assert_eq!(l.events, ["e_m4", "e_m7"]);
        assert_eq!(l.owner, Some(("actors".into(), "a_old_man".into())));
        assert_eq!(l.slot, Some(("/actors/a_old_man".into(), "interact".into())));
        assert!(l.place.starts_with("Room › Old man › when talked to › event 4 ("), "{}", l.place);
        assert!(l.place.contains(") › then › event 3 ("), "{}", l.place);
        let l = locate(&p, ROOM, "scripts.init[0]: too deep").unwrap();
        assert_eq!((l.owner, l.slot, l.message.as_str()), (None, Some((String::new(), "init".into())), "too deep"));
        assert!(l.place.starts_with("Room › on entering the scene › event 1"), "{}", l.place);
        let l = locate(&p, ROOM, "actors.a_old_man.sprite: \"s_x\" doesn't exist").unwrap();
        assert_eq!((l.place.as_str(), l.slot), ("Room › Old man", None));
        assert_eq!(locate(&p, ROOM, "the scene is too big: 3 banks"), None);
        assert_eq!(locate(&p, "project.json", "variables.v_1: bad"), None);
    }

    #[test]
    fn finds_inserts_moves_and_removes() {
        let p = example();
        let root = p.read_json(ROOM).unwrap();
        assert_eq!(find(&root, "e_m7").unwrap(), format!("{TALK}/3/then/2"));
        assert_eq!(list(&p, ROOM, TALK), ["e_m1", "e_m2", "e_m3", "e_m4", "e_m11"]);
        let q = shift(&p, ROOM, "e_m2", -1);
        assert_eq!(list(&q, ROOM, TALK)[..2], ["e_m2", "e_m1"]);
        assert!(shift(&q, ROOM, "e_m2", -1).files[ROOM] == q.files[ROOM], "already first");
        // Dragged: the first to third, the last to first, and past the end.
        assert_eq!(list(&move_to(&p, ROOM, "e_m1", 2), ROOM, TALK), ["e_m2", "e_m3", "e_m1", "e_m4", "e_m11"]);
        assert_eq!(list(&move_to(&p, ROOM, "e_m11", 0), ROOM, TALK), ["e_m11", "e_m1", "e_m2", "e_m3", "e_m4"]);
        assert_eq!(list(&move_to(&p, ROOM, "e_m1", 99), ROOM, TALK), ["e_m2", "e_m3", "e_m4", "e_m11", "e_m1"]);
        let q = duplicate(&p, ROOM, "e_m4");
        let ids = list(&q, ROOM, TALK);
        assert_eq!(ids.len(), 6);
        let copy = q.read_json(ROOM).unwrap().pointer(&format!("{TALK}/4")).cloned().unwrap();
        assert_eq!(copy["type"], "control.if");
        assert_ne!(copy["then"][0]["id"], "e_m5", "nested events get new ids too");
        let q = remove(&p, ROOM, "e_m7");
        assert!(find(&q.read_json(ROOM).unwrap(), "e_m7").is_none());
        // A new script slot is made, and goes again when emptied.
        let sc = Scope::new(&p, &Place { scene: Some("sc_room".into()), ..Default::default() });
        let e = new_event(&p, "control.wait", &sc);
        let id = e["id"].as_str().unwrap().to_owned();
        let q = insert(&p, ROOM, "/scripts/update", None, e);
        assert_eq!(list(&q, ROOM, "/scripts/update"), std::slice::from_ref(&id));
        let q = remove(&q, ROOM, &id);
        assert!(q.read_json(ROOM).unwrap()["scripts"].get("update").is_none());
        // An actor's last script goes with its "scripts".
        let mut q = p.clone();
        for e in list(&p, "scenes/garden.json", "/triggers/t_gate/scripts/enter") {
            q = remove(&q, "scenes/garden.json", &e);
        }
        assert!(q.read_json("scenes/garden.json").unwrap()["triggers"]["t_gate"].get("scripts").is_none());
    }

    #[test]
    fn every_kind_has_a_summary_and_builds() {
        let p = example();
        let at = Place { scene: Some("sc_room".into()), actor: Some("a_old_man".into()), custom: None };
        let sc = Scope::new(&p, &at);
        let q = model::set_saved(&p, "v_talks", true); // the save events need something saved
        let q = model::set_in_password(&q, "v_talks", true); // ...and the password events
        // ...and the sound events, music and an effect.
        let inst = json!({ "beep": { "volume": [20] } });
        let q = q
            .with_json("music/tune.json", &json!({ "format": "gcs-music", "version": 1, "id": "mu_tune", "name": "Tune", "instruments": inst, "channels": [["C4 beep"]] }))
            .with_json("sounds/beep.json", &json!({ "format": "gcs-sound", "version": 1, "id": "sf_beep", "name": "Beep", "instruments": inst, "rows": ["C5 beep"] }));
        // ...and waiting for a signal, a frame that sends one.
        let q = crate::assets::update(&q, crate::assets::Kind::Sprite, "sp_old_man", |s| {
            s["animations"]["idle"]["facings"]["all"][0]["events"] = json!([{ "type": "signal", "name": "blink" }]);
        });
        // ...and the level events, a level.
        let mut pj = model::project_json(&q);
        pj["levels"] = json!({ "list": [{ "scene": "sc_room", "x": 40, "y": 40 }] });
        let q = q.with_json("project.json", &pj);
        // ...and the object events, an object.
        let (q, _) = crate::objects::add(&q, "sc_room", 40, 40);
        // ...and the collectable events, a kind placed.
        let (q, gem) = crate::collectables::add_kind(&q, "Gem");
        let (mut q, _) = crate::collectables::place(&q, "sc_room", &gem, 60, 40);
        for k in KINDS {
            let e = new_event(&q, k.ty, &sc);
            assert!(!summary(&e, &sc, &q).contains("can't run"), "{}", k.ty);
            if k.ty != "control.call" && k.ty != "raw.bytecode" {
                q = insert(&q, ROOM, "/actors/a_old_man/scripts/update", None, e);
            }
        }
        let room = q.read_json(ROOM).unwrap();
        let e = |id: &str| room.pointer(&find(&room, id).unwrap()).unwrap().clone();
        assert_eq!(summary(&e("e_m1"), &sc, &q), "talks += 1");
        assert_eq!(summary(&e("e_m4"), &sc, &q), "If answer == 0");
        assert_eq!(summary(&e("e_m11"), &sc, &q), "met_old_man = on");
        assert_eq!(summary(&e("e_m6"), &sc, &q), "Move this actor to 166, 66");
        assert_eq!(summary(&e("e_m9"), &sc, &q), "This actor faces down");
        assert_eq!(summary(&e("e_m3"), &sc, &q), "Ask \"Shall I step aside?\" [Yes / No] into answer");
        // Every default event compiles (the update script loops them).
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    #[test]
    fn finds_uses() {
        let p = example();
        let u = uses(&p, "v_answer");
        assert_eq!(u.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["e_m3", "e_m4"]);
        assert_eq!(u[0].0, "Room: Old man, when talked to");
        assert_eq!(uses(&p, "v_visits").len(), 2);
        assert_eq!(uses(&p, "sc_garden").iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["e_r1"]);
        let q = update(&p, ROOM, "e_m2", |e| e["pages"][0] = "You've talked {$v_talks} times.".into());
        let sc = Scope::new(&q, &Place { scene: Some("sc_room".into()), actor: Some("a_old_man".into()), custom: None });
        let room = q.read_json(ROOM).unwrap();
        assert_eq!(summary(room.pointer(&find(&room, "e_m2").unwrap()).unwrap(), &sc, &q), "Say \"You've talked {talks} times.\"");
        assert_eq!(uses(&q, "v_talks").len(), 2);
        assert!(uses(&p, "v_nothing").is_empty());
    }
}
