//! The look the person chose: the theme and the UI's size (`theme.rs`), from View › Theme and
//! View › Size or Go to anything, kept in the config. (Ctrl+plus and Ctrl+minus zoom the
//! canvas: `keys.rs`.)

use super::*;
use crate::theme::{self, Choice};

impl App {
    /// Use the person's own look, from the config, and keep it there when it changes (the
    /// gcstudio binary). Without it the editor is dark at 100%, as tests expect.
    pub fn enable_preferences(&mut self) {
        self.preferences = true;
        // The person's config, written back from now on (the Recent list, the window, the look).
        if let Some(file) = crate::config::default_file() {
            self.config = crate::config::Config::read(&file);
        }
        if let Some(dir) = self.dir.clone() {
            self.config.remember(&dir, crate::recovery::now()); // the game opened before this
        }
        self.config.save();
        self.check_version();
        // My library: the folder chosen, or the default one.
        crate::library::set_my_library(self.config.library_dir.clone().or_else(crate::mylib::default_dir));
        self.look = (self.config.theme, self.config.ui_scale);
        self.restyle = true;
    }

    /// Change the look (the View menu; tests).
    pub fn set_look(&mut self, choice: Choice, scale: f32) {
        self.look = (choice, scale);
        self.restyle = true;
        self.config.theme = choice;
        self.config.ui_scale = scale;
        self.config.save(); // when it has a file: the binary's, or a test's own
    }

    /// The look in use: the theme chosen and the UI's size.
    pub fn look(&self) -> (Choice, f32) {
        self.look
    }

    /// Apply a changed look, and follow the size egui's zoom keys set.
    pub(super) fn keep_look(&mut self, ui: &Ui) {
        if std::mem::take(&mut self.restyle) {
            theme::apply(ui.ctx(), self.look.0, self.look.1);
            return;
        }
        let zoom = ui.ctx().zoom_factor();
        if (zoom - self.look.1).abs() > 0.001 {
            self.set_look(self.look.0, zoom);
            self.restyle = false; // already applied, by egui
        }
    }
}
