//! The resizable panels' sizes, kept between runs: the sidebar, the inspectors, the live
//! watch and the problems panel. While the editor runs they live in egui's data, so views
//! that don't see the config can use them; `App` loads them from the config on the first
//! frame and writes them back with the window's place (`config.rs`, `panels`).
//!
//! A panel the person hasn't resized keeps no size, so its default (often a share of the
//! window) still follows the window.

use std::collections::BTreeMap;

use egui::{Context, Id, Response, Ui};

/// The panels whose sizes are kept, by the names their views pass.
pub const PANELS: [&str; 5] = ["nav", "problems", "live-watch", "inspector", "sprite-inspector"];

fn key(name: &str) -> Id {
    Id::unique(("kept-panel-size", name))
}

/// The size to open the panel `name` at: the one kept, else `default`.
pub fn size(ui: &Ui, name: &str, default: f32) -> f32 {
    ui.data(|d| d.get_temp::<f32>(key(name))).unwrap_or(default)
}

/// Note the panel's size after it was shown: kept when it isn't `default`.
pub fn note(ui: &Ui, name: &str, default: f32, shown: &Response, vertical: bool) {
    let now = if vertical { shown.rect.height() } else { shown.rect.width() };
    ui.data_mut(|d| {
        if (now - default).abs() < 0.5 {
            d.remove::<f32>(key(name));
        } else {
            d.insert_temp(key(name), now);
        }
    });
}

/// Put the sizes from the config into egui's data.
pub fn load(ctx: &Context, sizes: &BTreeMap<String, f32>) {
    ctx.data_mut(|d| {
        for name in PANELS {
            if let Some(&s) = sizes.get(name) {
                d.insert_temp(key(name), s);
            }
        }
    });
}

/// The sizes kept now, for the config.
pub fn sizes(ctx: &Context) -> BTreeMap<String, f32> {
    ctx.data(|d| PANELS.iter().filter_map(|&n| Some((n.to_owned(), d.get_temp::<f32>(key(n))?))).collect())
}
