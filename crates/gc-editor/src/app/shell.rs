//! The application's shell (`docs/polish-plan.md` §3): the menu bar and the toolbar beside
//! it, the start screen with the projects opened lately, the window's title, its place and
//! size kept between runs, Close game, and Help (the book, About).

use std::path::Path;

use super::*;
use crate::config::{Config, Window};
use crate::icons;
use crate::theme::{self, Choice};

/// The icon, as drawn by `assets/make_icon.py`.
pub const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

impl App {
    /// Whether the start screen shows (no game open).
    pub fn is_home(&self) -> bool {
        self.home
    }

    /// The window's title, as last sent to the window.
    pub fn window_title(&self) -> &str {
        &self.title
    }

    /// Read and write the config in `file` in place of the user's (tests).
    pub fn use_config(&mut self, file: PathBuf) {
        self.config = Config::read(&file);
    }

    /// The Recent list (tests).
    pub fn recent(&self) -> &[crate::config::Recent] {
        &self.config.recent
    }

    /// Close the game, asking first if there is unsaved work, and show the start screen.
    pub fn close_game(&mut self) {
        if self.unsaved_work() {
            self.dialog = Some(Dialog::Unsaved(Pending::Home));
        } else {
            self.go_home();
        }
    }

    /// The start screen, with an untouched blank game behind it.
    pub(super) fn go_home(&mut self) {
        self.load(template::blank_project("My game"), None);
        self.note.clear();
        self.home = true;
    }

    /// Open the project in `dir` from the Recent list (or say why it can't be).
    pub fn open_recent(&mut self, dir: &Path) {
        match read_folder(dir) {
            Ok(p) => self.replace(p, Some(dir.to_owned())),
            Err(e) => self.note = e,
        }
    }

    /// Send the window's title when it changes: the game's name, a dot when it has unsaved
    /// work, and the program's name.
    pub(super) fn keep_title(&mut self, ui: &Ui) {
        let title = if self.home {
            "Game.com Studio".to_owned()
        } else {
            format!("{}{} — Game.com Studio", self.project().name, if self.unsaved_work() { " •" } else { "" })
        };
        if title != self.title {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Note the window's place and size, in the OS's points, to start there next time.
    pub(super) fn track_window(&mut self, ui: &Ui) {
        let zoom = ui.ctx().zoom_factor();
        let (outer, inner, maximized) = ui.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.inner_rect, v.maximized.unwrap_or(false))
        });
        let (Some(outer), Some(inner)) = (outer, inner) else { return };
        let w = match (&self.config.window, maximized) {
            // Maximised: the size to go back to stays the one before.
            (Some(old), true) => Window { maximized: true, ..*old },
            _ => Window { x: outer.min.x * zoom, y: outer.min.y * zoom, w: inner.width() * zoom, h: inner.height() * zoom, maximized },
        };
        self.config.window = Some(w);
    }

    /// The book (`site/`, built with mdBook): beside the program, or in this checkout.
    pub fn book() -> Option<PathBuf> {
        let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("book")));
        let checkout = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/book"));
        [beside, checkout].into_iter().flatten().map(|d| d.join("index.html")).find(|i| i.exists())
    }

    /// Open a page of the book in the browser.
    fn open_book(&mut self, page: &str) {
        let Some(index) = Self::book() else {
            self.note = "The book isn't here: build it with mdbook (site/README.md).".into();
            return;
        };
        let file = index.parent().unwrap().join(page);
        let file = if file.exists() { file } else { index };
        if let Err(e) = (self.launcher)(&crate::outside::Launch { program: None, file }) {
            self.note = format!("Couldn't open the book: {e}");
        }
    }

    /// The bar at the top: the menus, the game's name, and the toolbar.
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            self.menus(ui);
            if !self.home {
                ui.add_space(theme::space::M);
                let title = format!("{}{}", self.project().name, if self.dirty() { " (unsaved)" } else { "" });
                ui.weak(title).on_hover_text(format!("The cart's name is {} (in Game settings).", self.project().cart_name()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.home {
                    self.toolbar(ui);
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let (label, tip) = match self.bios() {
            BiosChoice::Dumps(_) => ("BIOS: yours", "Play uses your console's BIOS dumps. Click to choose another folder."),
            BiosChoice::Open => (
                "BIOS: open",
                "Play uses the studio's open BIOS, which starts games at once. Click to choose your console's BIOS dumps, to play as on the console, menu and all.",
            ),
        };
        if theme::quiet(ui, label).on_hover_text(tip).clicked() {
            self.choose_bios();
        }
        let tip = if self.dir.is_some() { "Make the cart: build/ in the project folder (Ctrl+E)" } else { "Make the cart, asking where to put it (Ctrl+E)" };
        if theme::icon_text(ui, icons::EXPORT, "Export").on_hover_text(tip).clicked() {
            self.export();
        }
        if self.console.is_some() {
            if theme::icon_text(ui, icons::STOP, "Stop").on_hover_text("Back to editing (Shift+F5)").clicked() {
                self.console = None;
            }
        } else if theme::primary_icon(ui, icons::PLAY, "Play").on_hover_text("Play the game from its start (F5)").clicked() {
            self.play();
        }
        ui.separator();
        let redo = ui.add_enabled_ui(!self.history.future.is_empty(), |ui| theme::icon_button(ui, icons::REDO, "Redo")).inner;
        if redo.on_hover_text("Ctrl+Y").clicked() {
            self.step(ui, true);
        }
        let undo = ui.add_enabled_ui(!self.history.past.is_empty(), |ui| theme::icon_button(ui, icons::UNDO, "Undo")).inner;
        if undo.on_hover_text("Ctrl+Z").clicked() {
            self.step(ui, false);
        }
        if theme::icon_button(ui, icons::FLOPPY_DISK, "Save").on_hover_text("Ctrl+S").clicked() {
            self.save();
        }
    }

    fn menus(&mut self, ui: &mut Ui) {
        let open = !self.home;
        ui.menu_button("File", |ui| {
            if theme::menu_item(ui, "New game...", "Ctrl+N", true).clicked() {
                self.dialog = Some(Dialog::NewProject("My game".into()));
            }
            if theme::menu_item(ui, "Open...", "Ctrl+O", true).clicked() {
                self.open();
            }
            ui.add_enabled_ui(!self.config.recent.is_empty(), |ui| {
                ui.menu_button("Open recent", |ui| {
                    for r in self.config.recent.clone() {
                        if ui.button(r.name()).on_hover_text(r.dir.display().to_string()).clicked() {
                            self.open_recent(&r.dir);
                        }
                    }
                    ui.separator();
                    if ui.button("Clear the list").clicked() {
                        self.config.recent.clear();
                        self.config.save();
                    }
                });
            });
            ui.separator();
            if theme::menu_item(ui, "Save", "Ctrl+S", open).clicked() {
                self.save();
            }
            if theme::menu_item(ui, "Save as...", "Ctrl+Shift+S", open).clicked() {
                self.save_as();
            }
            if theme::menu_item(ui, "Show in Explorer", "", open && self.dir.is_some()).on_hover_text("Open the game's folder").clicked()
                && let Some(d) = self.dir.clone()
            {
                let _ = (self.launcher)(&crate::outside::Launch { program: None, file: d });
            }
            ui.separator();
            if theme::menu_item(ui, "Export cart", "Ctrl+E", open).clicked() {
                self.export();
            }
            ui.separator();
            if theme::menu_item(ui, "Close game", "Ctrl+W", open).clicked() {
                self.close_game();
            }
            if theme::menu_item(ui, "Exit", "Alt+F4", true).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.menu_button("Edit", |ui| {
            if theme::menu_item(ui, "Undo", "Ctrl+Z", open && !self.history.past.is_empty()).clicked() {
                self.step(ui, false);
            }
            if theme::menu_item(ui, "Redo", "Ctrl+Y", open && !self.history.future.is_empty()).clicked() {
                self.step(ui, true);
            }
        });
        ui.menu_button("View", |ui| {
            for (v, name) in [(View::World, "World"), (View::Variables, "Variables"), (View::Settings, "Game settings")] {
                if theme::menu_item(ui, name, "", open).clicked() {
                    self.go(v);
                }
            }
            ui.separator();
            self.look_menus(ui);
        });
        ui.menu_button("Game", |ui| {
            if self.console.is_some() {
                if theme::menu_item(ui, "Stop", "Shift+F5", true).clicked() {
                    self.console = None;
                }
            } else if theme::menu_item(ui, "Play", "F5", open).clicked() {
                self.play();
            }
            if theme::menu_item(ui, "Export cart", "Ctrl+E", open).clicked() {
                self.export();
            }
            ui.separator();
            if theme::menu_item(ui, "BIOS...", "", true).on_hover_text("Choose the folder with your console's BIOS dumps").clicked() {
                self.choose_bios();
            }
        });
        ui.menu_button("Help", |ui| {
            let book = Self::book().is_some();
            let tip = if book { "Open the editor's book in your browser" } else { "Build the book with mdbook first (site/README.md)" };
            if theme::menu_item(ui, "The book", "", book).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
                self.open_book("index.html");
            }
            if theme::menu_item(ui, "Tutorial: your first game", "", book).clicked() {
                self.open_book("tutorials/first-game.html");
            }
            ui.separator();
            if theme::menu_item(ui, "About Game.com Studio", "", true).clicked() {
                self.dialog = Some(Dialog::About);
            }
        });
    }

    /// The View menu's Theme and Size.
    fn look_menus(&mut self, ui: &mut Ui) {
        let (mut choice, scale) = self.look;
        let mut new_scale = scale;
        ui.menu_button("Theme", |ui| {
            for (c, name) in Choice::ALL {
                ui.radio_value(&mut choice, c, name);
            }
        });
        ui.menu_button("Size", |ui| {
            for s in theme::SCALES {
                let on = (s - scale).abs() < 0.001;
                if ui.radio(on, format!("{:.0}%", s * 100.0)).clicked() {
                    new_scale = s;
                }
            }
            ui.separator();
            ui.weak("Ctrl+plus and Ctrl+minus too; Ctrl+0 puts it back.");
        });
        if choice != self.look.0 || new_scale != scale {
            self.set_look(choice, new_scale);
        }
    }

    /// The icon as a texture (the start screen, About).
    pub(super) fn logo(&mut self, ui: &Ui) -> egui::TextureHandle {
        self.logo
            .get_or_insert_with(|| {
                let img = gc_studio::image::decode_png(ICON_PNG).expect("the bundled icon");
                ui.ctx().load_texture("gcstudio-logo", crate::images::rgba_image(&img), TextureOptions::NEAREST)
            })
            .clone()
    }

    /// The start screen: New game, Open, the projects opened lately, and the book.
    pub(super) fn home_screen(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui);
        let logo = self.logo(ui);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let width = ui.available_width().min(640.0);
            let margin = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(margin);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.add_space(48.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new((logo.id(), egui::vec2(72.0, 72.0))));
                        ui.add_space(theme::space::M);
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            ui.label(RichText::new("Game.com Studio").size(28.0).family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
                            ui.label(RichText::new(format!("Make games for the Game.com · version {}", env!("CARGO_PKG_VERSION"))).color(p.weak));
                        });
                    });
                    ui.add_space(theme::space::XL);
                    ui.horizontal(|ui| {
                        if theme::primary_icon(ui, icons::FILE_PLUS, "New game...").clicked() {
                            self.dialog = Some(Dialog::NewProject("My game".into()));
                        }
                        if theme::icon_text(ui, icons::FOLDER_OPEN, "Open...").on_hover_text("Open a game's folder (Ctrl+O)").clicked() {
                            self.open();
                        }
                    });
                    ui.add_space(theme::space::XL);
                    theme::group_label(ui, "Recent");
                    self.recent_list(ui, width);
                    // Shown even when the book isn't built, so the screen looks the same
                    // everywhere: a click then says how to build it.
                    ui.add_space(theme::space::XL);
                    theme::group_label(ui, "Learn");
                    if ui.link("The book: how the editor works").clicked() {
                        self.open_book("index.html");
                    }
                    if ui.link("Tutorial: make your first game").clicked() {
                        self.open_book("tutorials/first-game.html");
                    }
                    if !self.note.is_empty() {
                        ui.add_space(theme::space::L);
                        theme::message(ui, theme::Tone::Error, self.note.clone());
                    }
                });
            });
        });
    }

    fn recent_list(&mut self, ui: &mut Ui, width: f32) {
        let p = theme::palette(ui);
        if self.config.recent.is_empty() {
            ui.label(RichText::new("The games you open or save will be listed here.").color(p.weak));
            return;
        }
        let now = crate::recovery::now();
        let mut open = None;
        let mut forget = None;
        for r in &self.config.recent {
            let there = r.dir.join("project.json").exists();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 44.0), egui::Sense::click());
            let name = r.name();
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, there, &name));
            if resp.hovered() && there {
                ui.painter().rect_filled(rect, theme::RADIUS, p.hover);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let left = rect.min + egui::vec2(theme::space::S, 5.0);
            let semibold = egui::FontId::new(theme::size::BODY, egui::FontFamily::Name(theme::SEMIBOLD.into()));
            ui.painter().text(left, egui::Align2::LEFT_TOP, &name, semibold, if there { p.text } else { p.weak });
            let (line, colour) = if there { (r.dir.display().to_string(), p.weak) } else { (format!("Not found: {}", r.dir.display()), p.danger) };
            // Clear of the X, long paths lose their middle (the drive and the game's folder stay).
            let line = fit_middle(ui, &line, theme::size::SMALL, width - theme::space::S - 44.0);
            ui.painter().text(left + egui::vec2(0.0, 19.0), egui::Align2::LEFT_TOP, line, egui::FontId::proportional(theme::size::SMALL), colour);
            if r.opened > 0 {
                let ago = crate::recovery::ago(r.opened, now);
                ui.painter().text(rect.right_top() + egui::vec2(-40.0, 5.0), egui::Align2::RIGHT_TOP, ago, egui::FontId::proportional(theme::size::SMALL), p.weak);
            }
            // Remove from the list: at the row's right end.
            let x = egui::Rect::from_center_size(rect.right_center() - egui::vec2(18.0, 0.0), egui::vec2(24.0, 24.0));
            let xr = ui.put(x, egui::Button::new(theme::icon(icons::CLOSE)).frame_when_inactive(false));
            let label = format!("Remove {name} from the list");
            xr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            if xr.on_hover_text("Remove from the list (the folder stays)").clicked() {
                forget = Some(r.dir.clone());
            } else if resp.clicked() && there {
                open = Some(r.dir.clone());
            }
            if there {
                resp.on_hover_text(format!("Open {name}"));
            }
        }
        if let Some(d) = forget {
            self.config.forget(&d);
        }
        if let Some(d) = open {
            self.open_recent(&d);
        }
    }
}

/// `text` in `width` pixels at `size`: whole if it fits, otherwise with its middle as "…".
fn fit_middle(ui: &Ui, text: &str, size: f32, width: f32) -> String {
    let font = egui::FontId::proportional(size);
    let fits = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE).size().x) <= width;
    if fits(text) {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len().saturating_sub(1);
    while keep > 1 {
        let head = keep / 3; // more of the end, where the game's folder is
        let tail = keep - head;
        let t: String = chars[..head].iter().chain(['…'].iter()).chain(chars[chars.len() - tail..].iter()).collect();
        if fits(&t) {
            return t;
        }
        keep -= 1 + keep / 16;
    }
    "…".into()
}
