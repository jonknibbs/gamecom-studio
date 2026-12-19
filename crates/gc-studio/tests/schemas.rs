//! The project-file schemas in schemas/, kept honest (this replaces tools/check_schemas.py):
//!
//! 1. every schema is valid draft 2020-12;
//! 2. every file in schemas/examples/ and in the studio examples (examples/*, not the
//!    assembly ones) validates against the schema its "format" names;
//! 3. a set of broken copies of the two-rooms example is rejected.
//!
//! The compiler does the real validation and the cross-reference checks; the schemas are
//! for editors and other tools, so they must accept everything the studio writes.

mod schema_check;

use schema_check::{Schemas, json_files, load, root, schema_files};
use serde_json::{Value, json};

#[test]
fn the_schemas_are_draft_2020_12() {
    for p in schema_files() {
        if let Err(e) = jsonschema::draft202012::meta::validate(&load(&p)) {
            panic!("{}: {e}", p.display());
        }
    }
}

#[test]
fn the_examples_validate() {
    let schemas = Schemas::load();
    let mut files = vec![];
    json_files(&root().join("schemas/examples"), &mut files);
    for e in std::fs::read_dir(root().join("examples")).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() && p.file_name().unwrap() != "asm" {
            json_files(&p, &mut files);
        }
    }
    assert!(files.len() > 30, "found only {} example files", files.len());
    let mut failures = vec![];
    for p in &files {
        let errs = schemas.errors(&load(p));
        if !errs.is_empty() {
            let rel = p.strip_prefix(root()).unwrap_or(p).display().to_string();
            failures.push(format!("{rel}\n    {}", errs.join("\n    ")));
        }
    }
    assert!(failures.is_empty(), "{} files fail their schema:\n{}", failures.len(), failures.join("\n"));
}

/// The studio's library (library/, phase 23): every asset.json and every studio file beside
/// it validates, and each asset's files are there and named in its asset.json.
#[test]
fn the_library_validates() {
    let schemas = Schemas::load();
    let mut files = vec![];
    json_files(&root().join("library"), &mut files);
    let assets: Vec<_> = files.iter().filter(|p| p.file_name().unwrap() == "asset.json").collect();
    assert!(assets.len() >= 40, "found only {} library assets", assets.len());
    let mut failures = vec![];
    for p in &files {
        let errs = schemas.errors(&load(p));
        if !errs.is_empty() {
            let rel = p.strip_prefix(root()).unwrap_or(p).display().to_string();
            failures.push(format!("{rel}\n    {}", errs.join("\n    ")));
        }
    }
    let lib = root().join("library");
    for p in &assets {
        let a = load(p);
        let dir = p.parent().unwrap();
        let rel = dir.strip_prefix(&lib).unwrap().to_string_lossy().replace('\\', "/");
        if a["id"] != rel.as_str() {
            failures.push(format!("{rel}/asset.json: its id is {}, not its folder", a["id"]));
        }
        // The schema lets My library leave these out; the studio's library always gives them.
        if !a["credit"].is_string() || a["licence"] != "CC0-1.0" {
            failures.push(format!("{rel}/asset.json: a credit and the CC0-1.0 licence"));
        }
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n != "asset.json")
            .collect();
        on_disk.sort();
        let mut listed: Vec<String> = a["files"].as_object().map_or(vec![], |o| o.keys().cloned().collect());
        listed.sort();
        if on_disk != listed {
            failures.push(format!("{rel}: files {on_disk:?}, asset.json lists {listed:?}"));
        }
    }
    assert!(failures.is_empty(), "{} library files fail:\n{}", failures.len(), failures.join("\n"));
}

/// A two-rooms example file with one change.
fn broken(file: &str, change: impl FnOnce(&mut Value)) -> Value {
    let mut doc = load(&root().join("schemas/examples/two-rooms").join(file));
    change(&mut doc);
    doc
}

fn at<'v>(doc: &'v mut Value, pointer: &str) -> &'v mut Value {
    doc.pointer_mut(pointer).unwrap_or_else(|| panic!("no {pointer}"))
}

fn push(doc: &mut Value, pointer: &str, v: Value) {
    at(doc, pointer).as_array_mut().unwrap().push(v);
}

fn set(doc: &mut Value, pointer: &str, key: &str, v: Value) {
    at(doc, pointer).as_object_mut().unwrap().insert(key.to_owned(), v);
}

fn remove(doc: &mut Value, pointer: &str, key: &str) {
    at(doc, pointer).as_object_mut().unwrap().remove(key);
}

#[test]
fn broken_copies_are_rejected() {
    const TALK: &str = "/actors/a_old_man/scripts/interact";
    let house = "scenes/house.json";
    let cases: Vec<(&str, Value)> = vec![
        ("unknown event type", broken(house, |d| push(d, TALK, json!({ "id": "x", "type": "actor.fly" })))),
        ("object move without a scene", broken(house, |d| push(d, TALK, json!({ "id": "x", "type": "object.move", "object": "o_torch", "x": 1, "y": 1 })))),
        (
            "object condition both in and near",
            broken(house, |d| {
                push(d, TALK, json!({ "id": "x", "type": "var.set", "var": "v_coins", "value": { "object": "o_torch", "in": "here", "near": 8 } }))
            }),
        ),
        (
            "object use that ends neither kept, taken nor swapped",
            broken("project.json", |d| {
                set(d, "/objects/o_torch", "uses", json!([{ "on": "anywhere", "then": "eat" }]))
            }),
        ),
        ("event missing a field", broken(house, |d| push(d, TALK, json!({ "id": "x", "type": "var.set", "var": "v_coins" })))),
        (
            "event with a stray field",
            broken(house, |d| push(d, TALK, json!({ "id": "x", "type": "control.wait", "ticks": 5, "frames": 5 }))),
        ),
        (
            "argument-free event with an argument",
            broken(house, |d| push(d, TALK, json!({ "id": "x", "type": "save.save", "slot": 1 }))),
        ),
        ("face with direction and towards", broken(house, |d| set(d, &format!("{TALK}/0"), "direction", json!("up")))),
        (
            "unary op with two args",
            broken(house, |d| {
                push(d, TALK, json!({ "id": "x", "type": "var.set", "var": "v_coins", "value": { "op": "neg", "args": [1, 2] } }))
            }),
        ),
        (
            "number out of 16-bit range",
            broken(house, |d| push(d, TALK, json!({ "id": "x", "type": "var.set", "var": "v_coins", "value": 40000 }))),
        ),
        ("touch region off the grid", broken("scenes/garden.json", |d| set(d, "/touchRegions/tr_well", "col", json!(13)))),
        (
            "fifth actor variable",
            broken(house, |d| {
                let vars: serde_json::Map<String, Value> = (0..5).map(|i| (format!("av{i}"), json!({ "name": format!("v{i}") }))).collect();
                set(d, "/actors/a_old_man", "variables", Value::Object(vars));
            }),
        ),
        ("bad collision character", broken(house, |d| *at(d, "/collision/0") = json!("#########x###############"))),
        (
            "flag with a range",
            broken("project.json", |d| {
                set(d, "/variables/v_has_key", "min", json!(0));
                set(d, "/variables/v_has_key", "max", json!(1));
            }),
        ),
        ("number with min but no max", broken("project.json", |d| set(d, "/variables/v_answer", "min", json!(0)))),
        ("flag with a number initial", broken("project.json", |d| set(d, "/variables/v_has_key", "initial", json!(3)))),
        ("variable name with a space", broken("project.json", |d| set(d, "/variables/v_coins", "name", json!("gold coins")))),
        ("cart name too long", broken("project.json", |d| set(d, "/cart", "name", json!("TWO ROOMS!")))),
        ("lower-case program id", broken("project.json", |d| set(d, "/cart", "programId", json!("7a01")))),
        (
            "facing all plus side",
            broken("sprites/torch.json", |d| {
                let all = at(d, "/animations/burn/facings/all").clone();
                set(d, "/animations/burn/facings", "side", all);
            }),
        ),
        ("left without side", broken("sprites/old_man.json", |d| remove(d, "/animations/idle/facings", "side"))),
        ("down without up", broken("sprites/hero.json", |d| remove(d, "/animations/idle/facings", "up"))),
        ("then on a looping animation", broken("sprites/hero.json", |d| set(d, "/animations/walk", "then", json!("idle")))),
        (
            "frame with rect and sourceFrame",
            broken("sprites/hero.json", |d| {
                set(d, "/animations/idle/facings/down/0", "rect", json!({ "x": 0, "y": 0, "w": 16, "h": 24 }))
            }),
        ),
        ("frame duration 0", broken("sprites/torch.json", |d| set(d, "/animations/burn/facings/all/0", "duration", json!(0)))),
        (
            "flash without ticks",
            broken("sprites/hero.json", |d| remove(d, "/animations/hurt/facings/all/0/events/0/effect", "ticks")),
        ),
        (
            "five script params",
            broken("scripts/give_coins.json", |d| {
                for i in 0..4 {
                    push(d, "/params", json!({ "id": format!("p{i}"), "name": format!("p{i}") }));
                }
            }),
        ),
        ("path escaping the project", broken("backgrounds/house.json", |d| set(d, "", "source", json!("../house.png")))),
        ("no layers", broken("backgrounds/house.json", |d| set(d, "", "layers", json!([])))),
        ("layer without a name", broken("backgrounds/house.json", |d| remove(d, "/layers/1", "name"))),
        ("layer with a picture and stamps", broken("backgrounds/house.json", |d| set(d, "/layers/1", "stamps", json!([])))),
        ("layer with neither", broken("backgrounds/house.json", |d| remove(d, "/layers/1", "picture"))),
        ("stamp layer with import settings", broken("backgrounds/house.json", |d| set(d, "/layers/2", "import", json!({})))),
        ("placed stamp without a place", broken("backgrounds/house.json", |d| remove(d, "/layers/2/stamps/0", "x"))),
        ("placed stamp not a PNG", broken("backgrounds/house.json", |d| set(d, "/layers/2/stamps/0", "stamp", json!("stamps/table.aseprite")))),
    ];
    let schemas = Schemas::load();
    let accepted: Vec<&str> = cases.iter().filter(|(_, doc)| schemas.errors(doc).is_empty()).map(|(label, _)| *label).collect();
    assert!(accepted.is_empty(), "the schemas accept broken files: {}", accepted.join(", "));
}
