//! The editor's tests, one program: each file a module (the window driven through
//! egui_kittest, the book's tutorials, the schemas, ...). One program rather than one a file
//! keeps one copy of the editor and its libraries on disk (docs/editor.md, Tests). nextest
//! still runs each test in a process of its own: `cargo nextest run -p gc-editor -E
//! 'test(layers::)'` runs one file's.

/// One render at a time: on Windows without a GPU, wgpu runs on WARP (d3d10warp.dll), which
/// crashes when tests render side by side (`cargo test` runs them as threads of this one
/// process).
pub static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[path = "../../../gc-studio/tests/schema_check/mod.rs"]
mod schema_check;

mod areas;
mod arrive;
mod assets;
mod background;
mod collectables;
mod events;
mod feedback;
mod first_time;
mod import;
mod keys;
mod layers;
mod library;
mod look;
mod make_prop;
mod music;
mod my_library;
mod objects;
mod outside;
mod props;
mod schemas;
mod shelf;
mod shell;
mod site;
mod sprites;
mod stamps;
mod starters;
mod tutorials;
mod two_rooms;
mod ui;
mod views;
mod work;
