//! Validating project files against the schemas in schemas/ (draft 2020-12). Shared by
//! gc-studio's tests/schemas.rs and gc-editor's tests/schemas.rs (through `#[path]`).

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use jsonschema::{Registry, Validator};
use serde_json::Value;

/// The repository's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn load(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The JSON files under `dir`, sorted.
pub fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            json_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "json") {
            out.push(p);
        }
    }
}

/// The schema files, schemas/*.schema.json.
pub fn schema_files() -> Vec<PathBuf> {
    let mut files = vec![];
    json_files(&root().join("schemas"), &mut files);
    files.retain(|p| p.to_string_lossy().ends_with(".schema.json"));
    files
}

fn schema_file(format: &str) -> &'static str {
    match format {
        "gcs-project" => "project.schema.json",
        "gcs-scene" => "scene.schema.json",
        "gcs-sprite" => "sprite.schema.json",
        "gcs-background" => "background.schema.json",
        "gcs-script" => "script.schema.json",
        "gcs-music" | "gcs-sound" => "music.schema.json",
        "gcs-asset" => "asset.schema.json",
        "gcs-actor" => "actor.schema.json",
        "gcs-stamp" => "stamp.schema.json",
        _ => panic!("no schema for format {format:?}"),
    }
}

/// A validator for each schema, the schemas registered under their `$id`s so their
/// references to each other resolve.
pub struct Schemas {
    by_file: Vec<(String, Validator)>,
}

impl Schemas {
    pub fn load() -> Self {
        let schemas: Vec<(String, Value)> =
            schema_files().iter().map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), load(p))).collect();
        let mut builder = Registry::new();
        for (_, s) in &schemas {
            let id = s["$id"].as_str().expect("every schema has an $id");
            builder = builder.add(id, s.clone()).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        let registry = builder.prepare().expect("the schemas' references resolve");
        let by_file = schemas
            .iter()
            .map(|(name, s)| {
                let v = jsonschema::options().with_registry(&registry).build(s).unwrap_or_else(|e| panic!("{name}: {e}"));
                (name.clone(), v)
            })
            .collect();
        Schemas { by_file }
    }

    /// The first few errors validating `doc` against the schema its "format" names.
    pub fn errors(&self, doc: &Value) -> Vec<String> {
        let file = schema_file(doc["format"].as_str().expect("a \"format\""));
        let (_, v) = self.by_file.iter().find(|(n, _)| n == file).unwrap_or_else(|| panic!("{file} not found"));
        v.iter_errors(doc).take(5).map(|e| format!("at {}: {e}", e.instance_path())).collect()
    }
}
