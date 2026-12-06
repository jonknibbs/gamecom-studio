//! The files the editor writes for a new project validate against the schemas in schemas/
//! (gc-studio's tests/schemas.rs checks the examples and the schemas themselves).

#[path = "../../gc-studio/tests/schema_check/mod.rs"]
mod schema_check;

use gc_editor::template::blank_project;
use schema_check::Schemas;

#[test]
fn a_new_project_validates() {
    let schemas = Schemas::load();
    let files = blank_project("Test game").mem_files();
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
