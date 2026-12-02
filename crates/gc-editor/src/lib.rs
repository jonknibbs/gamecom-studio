//! Game.com Studio's editor (egui): projects, the world and scene editors, events and
//! variables, sprites and backgrounds, Play (with live watch), Export and the budget bar.
//! The binary is `gcstudio` (main.rs). Design: docs/editor-plan.md; progress: docs/editor.md.

pub mod app;
pub mod assets;
pub mod assets_ui;
pub mod config;
pub mod events;
pub mod expr;
pub mod history;
pub mod images;
pub mod model;
pub mod play;
pub mod project;
pub mod scene;
pub mod script_ui;
pub mod settings;
pub mod template;
pub mod variables;
pub mod world;
