//! The look the person chose: the theme and the UI's size (`theme.rs`), from the gear menu
//! in the top bar or egui's own Ctrl+plus and Ctrl+minus, kept in the config.

use super::*;
use crate::theme::{self, Choice};

impl App {
    /// Use the person's own look, from the config, and keep it there when it changes (the
    /// gcstudio binary). Without it the editor is dark at 100%, as tests expect.
    pub fn enable_preferences(&mut self) {
        self.preferences = true;
        self.look = (self.config.theme, self.config.ui_scale);
        self.restyle = true;
    }

    /// Change the look (the gear menu; tests).
    pub fn set_look(&mut self, choice: Choice, scale: f32) {
        self.look = (choice, scale);
        self.restyle = true;
        if self.preferences {
            self.config.theme = choice;
            self.config.ui_scale = scale;
            self.config.save();
        }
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

    /// The gear menu in the top bar: the theme and the UI's size.
    pub(super) fn look_menu(&mut self, ui: &mut Ui) {
        let (mut choice, scale) = self.look;
        let mut new_scale = scale;
        let r = ui.menu_button(theme::icon(crate::icons::GEAR).size(theme::size::ICON), |ui| {
            theme::group_label(ui, "Theme");
            for (c, name) in Choice::ALL {
                ui.radio_value(&mut choice, c, name);
            }
            ui.separator();
            theme::group_label(ui, "Size");
            ui.horizontal(|ui| {
                for s in theme::SCALES {
                    let on = (s - scale).abs() < 0.001;
                    if ui.selectable_label(on, format!("{:.0}%", s * 100.0)).clicked() {
                        new_scale = s;
                    }
                }
            });
            ui.weak("Ctrl+plus and Ctrl+minus also change the size; Ctrl+0 puts it back.");
        });
        let enabled = r.response.enabled();
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, "Preferences"));
        r.response.on_hover_text("Preferences: the theme and the size of everything");
        if choice != self.look.0 || new_scale != scale {
            self.set_look(choice, new_scale);
        }
    }
}
