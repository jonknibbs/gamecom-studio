//! The files the editor writes for a new project, its cards, its level list and a stamp's
//! walls validate
//! against the schemas in schemas/ (gc-studio's tests/schemas.rs checks the examples and the
//! schemas themselves).

#[path = "../../gc-studio/tests/schema_check/mod.rs"]
mod schema_check;

use gc_editor::template::{CARDS, add_card, blank_project};
use schema_check::Schemas;

#[test]
fn a_new_project_validates() {
    let schemas = Schemas::load();
    // Every card (a menu with Continue too: the level is saved), and two levels.
    let mut p = gc_editor::model::set_level_kept(&blank_project("Test game"), "saved", true);
    for (card, name, _) in CARDS {
        p = add_card(&p, card, name, None, true).0;
    }
    let p = gc_editor::model::add_level(&gc_editor::model::add_level(&p, "sc_start"), "sc_start");
    let p = gc_editor::model::set_levels_after(&p, Some("sc_start"));
    // A stamp from the library that brings walls (stamps/rock.json).
    let p = gc_editor::stamps::bring(&p, &gc_editor::stamps::find(&p, "stamps/rock.png").unwrap());
    assert!(p.files.contains_key("stamps/rock.json"));
    let files = p.mem_files();
    let mut checked = 0;
    let mut failures = vec![];
    for (path, bytes) in files.0.iter().filter(|(p, _)| p.ends_with(".json")) {
        let doc: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
        let errs = schemas.errors(&doc);
        if !errs.is_empty() {
            failures.push(format!("{path}\n    {}", errs.join("\n    ")));
        }
        checked += 1;
    }
    assert!(checked >= 5, "only {checked} JSON files in a new project");
    assert!(failures.is_empty(), "a new project's files fail their schema:\n{}", failures.join("\n"));
}
