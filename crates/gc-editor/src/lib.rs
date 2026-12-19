//! GC COMplete Studio's editor (egui): projects, the world and scene editors, events and
//! variables, sprites and backgrounds, music and sound effects (with Preview), Play (with
//! live watch), Export and the budget bar.
//! The binary is `gcstudio` (main.rs). Progress: docs/editor.md.

pub mod app;
pub mod areas;
pub mod assets;
pub mod assets_ui;
pub mod audio;
pub mod cart_icon;
pub mod config;
pub mod duplicate;
pub mod events;
pub mod expr;
pub mod history;
pub mod icons;
pub mod images;
pub mod instance;
pub mod keys;
pub mod library;
pub mod library_ui;
pub mod import_ui;
pub mod midi;
pub mod midi_in;
pub mod model;
pub mod music;
pub mod music_ui;
pub mod mylib;
pub mod objects;
pub mod outside;
pub mod paint;
pub mod paint_ui;
pub mod panel_sizes;
pub mod picker;
pub mod play;
pub mod preview;
pub mod project;
pub mod props;
pub mod props_ui;
pub mod recovery;
pub mod roll;
pub mod scene;
pub mod score;
pub mod score_ui;
pub mod script_ui;
pub mod settings;
pub mod shelf;
pub mod stamps;
pub mod starter;
pub mod sprites;
pub mod synth;
pub mod template;
pub mod theme;
pub mod update;
pub mod variables;
pub mod walk;
pub mod world;
