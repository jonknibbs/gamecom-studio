//! Game.com Studio: the editor. `gcstudio [PROJECT_DIR]`.

#![cfg_attr(not(test), windows_subsystem = "windows")]

use gc_editor::app::App;

fn main() -> eframe::Result {
    let open = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]).with_title("Game.com Studio"),
        ..Default::default()
    };
    eframe::run_native("Game.com Studio", options, Box::new(|_cc| Ok(Box::new(App::new(open)))))
}
