//! GC COMplete Studio: the editor. `gcstudio [PROJECT]`: the game in that folder (or with that
//! project.json), or the start screen. A game already open in another window brings that
//! window forward instead.

#![cfg_attr(not(test), windows_subsystem = "windows")]

use gc_editor::app::App;
use gc_editor::{config, instance, recovery};

fn main() -> eframe::Result {
    recovery::install_panic_hook();
    let open = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    // One window a project: that window comes forward, and this one never opens.
    let instances = instance::default_root();
    if let (Some(root), Some(o)) = (&instances, &open)
        && let Some(id) = instance::find(root, &gc_editor::app::project_dir(o), None)
    {
        instance::raise(root, id);
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1280.0, 820.0]).with_min_inner_size([800.0, 560.0]).with_title("GC COMplete Studio");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(gc_editor::app::ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    // Where the window was last closed, and its size.
    if let Some(w) = config::default_file().map(|f| config::Config::read(&f)).and_then(|c| c.window) {
        viewport = viewport.with_inner_size([w.w, w.h]).with_position([w.x, w.y]).with_maximized(w.maximized);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "GC COMplete Studio",
        options,
        Box::new(move |cc| {
            let mut app = App::new(open);
            app.enable_preferences();
            if let Some(root) = &instances {
                app.enable_instance(root, std::process::id(), Some(cc.egui_ctx.clone()));
            }
            if let Some(root) = recovery::default_root() {
                app.enable_recovery(root, recovery::AFTER);
            }
            Ok(Box::new(app))
        }),
    )
}
