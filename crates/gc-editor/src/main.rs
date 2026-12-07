//! Game.com Studio: the editor. `gcstudio [PROJECT_DIR]`.

#![cfg_attr(not(test), windows_subsystem = "windows")]

use gc_editor::app::App;
use gc_editor::recovery;

fn main() -> eframe::Result {
    recovery::install_panic_hook();
    let open = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]).with_title("Game.com Studio"),
        ..Default::default()
    };
    eframe::run_native(
        "Game.com Studio",
        options,
        Box::new(|_cc| {
            let mut app = App::new(open);
            app.enable_preferences();
            if let Some(root) = recovery::default_root() {
                app.enable_recovery(root, recovery::AFTER);
            }
            Ok(Box::new(app))
        }),
    )
}
