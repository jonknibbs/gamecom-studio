//! The application's shell: the menu bar and the toolbar beside
//! it, the start screen with the projects opened lately, the window's title, its place and
//! size kept between runs, Close game, and Help (the book, What's new, About).

use std::path::Path;

use super::*;
use crate::config::{Config, Window};
use crate::icons;
use crate::keys::{self, Cmd};
use crate::theme::{self, Choice};

/// The icon, as drawn by `assets/make_icon.py`.
pub const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

/// The changes, version by version (`CHANGELOG.md`), for What's new.
pub const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

/// What changed in `version`: its section of `changelog` (`## VERSION ...` up to the next
/// `## `), without its heading.
pub fn whats_new<'a>(changelog: &'a str, version: &str) -> Option<&'a str> {
    let mut at = 0;
    let mut start = None;
    for line in changelog.split_inclusive('\n') {
        let heading = line.strip_prefix("## ");
        match (start, heading) {
            (None, Some(h)) if h.split_whitespace().next() == Some(version) => start = Some(at + line.len()),
            (Some(s), Some(_)) => return Some(changelog[s..at].trim()),
            _ => {}
        }
        at += line.len();
    }
    start.map(|s| changelog[s..].trim())
}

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
        self.check_version();
    }

    /// What's new, once after an update: due when the config last saw another version (not
    /// on a first run, with nothing to compare, nor for a version with nothing written down).
    /// It waits for other dialogs (recovered work comes first), and the version counts as
    /// seen only once it shows.
    pub(super) fn check_version(&mut self) {
        let now = env!("CARGO_PKG_VERSION");
        match self.config.seen.as_deref() {
            Some(v) if v == now => {}
            Some(_) if whats_new(CHANGELOG, now).is_some() => self.whats_new_due = true,
            _ => self.see_version(),
        }
    }

    fn see_version(&mut self) {
        self.config.seen = Some(env!("CARGO_PKG_VERSION").to_owned());
        self.config.save();
    }

    /// Show What's new when it's due and nothing else is up.
    pub(super) fn show_whats_new(&mut self) {
        if self.whats_new_due && self.dialog.is_none() && self.import.is_none() && !self.closing {
            self.whats_new_due = false;
            self.dialog = Some(Dialog::WhatsNew);
            self.see_version();
        }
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
        self.home = true;
    }

    /// Open the project in `dir` from the Recent list (or say why it can't be).
    pub fn open_recent(&mut self, dir: &Path) {
        self.open_dir(dir);
    }

    /// Send the window's title when it changes: the game's name, a dot when it has unsaved
    /// work, and the program's name.
    pub(super) fn keep_title(&mut self, ui: &Ui) {
        let title = if self.home {
            "GC COMplete Studio".to_owned()
        } else {
            format!("{}{} — GC COMplete Studio", self.project().name, if self.unsaved_work() { " •" } else { "" })
        };
        if title != self.title {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Note the window's place and size, in the OS's points, and the panels' sizes, to
    /// start there next time.
    pub(super) fn track_window(&mut self, ui: &Ui) {
        self.config.panels = crate::panel_sizes::sizes(ui.ctx());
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
    pub(super) fn open_book(&mut self, page: &str) {
        let Some(index) = Self::book() else {
            self.say_error("The book isn't here: build it with mdbook (site/README.md).");
            return;
        };
        let file = index.parent().unwrap().join(page);
        let file = if file.exists() { file } else { index };
        if let Err(e) = (self.launcher)(&crate::outside::Launch { program: None, file }) {
            self.say_error(format!("Couldn't open the book: {e}"));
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
            BiosChoice::Dumps(_) => ("BIOS: your dumps", "Play uses your console's BIOS dumps. Click to choose another folder."),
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
            if theme::icon_text(ui, icons::STOP, "Stop").on_hover_text(keys::tip(Cmd::Stop)).clicked() {
                self.console = None;
            }
        } else if theme::primary_icon(ui, icons::PLAY, "Play").on_hover_text(keys::tip(Cmd::Play)).clicked() {
            self.play();
        }
        ui.separator();
        let redo = ui.add_enabled_ui(!self.history.future.is_empty(), |ui| theme::icon_button_tip(ui, icons::REDO, "Redo", &keys::tip(Cmd::Redo))).inner;
        if redo.clicked() {
            self.step(ui, true);
        }
        let undo = ui.add_enabled_ui(!self.history.past.is_empty(), |ui| theme::icon_button_tip(ui, icons::UNDO, "Undo", &keys::tip(Cmd::Undo))).inner;
        if undo.clicked() {
            self.step(ui, false);
        }
        if theme::icon_button_tip(ui, icons::FLOPPY_DISK, "Save", &keys::tip(Cmd::Save)).clicked() {
            self.save();
        }
    }

    fn menus(&mut self, ui: &mut Ui) {
        let open = !self.home;
        ui.menu_button("File", |ui| {
            self.command_item(ui, Cmd::NewGame);
            self.command_item(ui, Cmd::Open);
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
            self.command_item(ui, Cmd::Save);
            self.command_item(ui, Cmd::SaveAs);
            if theme::menu_item(ui, "Show in Explorer", "", open && self.dir.is_some()).on_hover_text("Open the game's folder").clicked()
                && let Some(d) = self.dir.clone()
            {
                let _ = (self.launcher)(&crate::outside::Launch { program: None, file: d });
            }
            ui.separator();
            self.command_item(ui, Cmd::Export);
            ui.separator();
            self.command_item(ui, Cmd::CloseGame);
            if theme::menu_item(ui, "Exit", "Alt+F4", true).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.menu_button("Edit", |ui| {
            self.command_item(ui, Cmd::Undo);
            self.command_item(ui, Cmd::Redo);
            ui.separator();
            self.command_item(ui, Cmd::Duplicate);
            self.command_item(ui, Cmd::Delete);
            self.command_item(ui, Cmd::Rename);
        });
        ui.menu_button("View", |ui| {
            for (v, name) in [(View::World, "World"), (View::Variables, "Variables"), (View::Settings, "Game settings"), (View::Library, "Library")] {
                if theme::menu_item(ui, name, "", open).clicked() {
                    self.go(v);
                }
            }
            self.command_item(ui, Cmd::LastView);
            ui.separator();
            self.command_item(ui, Cmd::ZoomIn);
            self.command_item(ui, Cmd::ZoomOut);
            self.command_item(ui, Cmd::ZoomFit);
            ui.separator();
            self.look_menus(ui);
        });
        ui.menu_button("Game", |ui| {
            if self.console.is_some() {
                self.command_item(ui, Cmd::Stop);
            } else {
                self.command_item(ui, Cmd::Play);
            }
            self.command_item(ui, Cmd::Export);
            ui.separator();
            if theme::menu_item(ui, "BIOS...", "", true).on_hover_text("Choose the folder with your console's BIOS dumps").clicked() {
                self.choose_bios();
            }
        });
        ui.menu_button("Help", |ui| {
            self.command_item(ui, Cmd::Palette);
            self.command_item(ui, Cmd::Shortcuts);
            ui.separator();
            let book = Self::book().is_some();
            let tip = if book { "Open the editor's book in your browser" } else { "Build the book with mdbook first (site/README.md)" };
            if theme::menu_item(ui, "The book", &keys::shortcut(Cmd::Book), book).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
                self.open_book("index.html");
            }
            if theme::menu_item(ui, "Tutorial: make your first game", "", book).clicked() {
                self.open_book("tutorials/first-game.html");
            }
            ui.separator();
            if theme::menu_item(ui, "What's new", "", true).on_hover_text("What changed in this version").clicked() {
                self.dialog = Some(Dialog::WhatsNew);
            }
            let checking = self.update.is_some();
            if theme::menu_item(ui, "Check for updates...", "", !checking).on_hover_text("Ask GitHub whether there's a newer version").clicked() {
                self.check_for_updates(ui.ctx());
            }
            let mut auto = self.config.check_updates;
            if ui.checkbox(&mut auto, "Check for updates at start").on_hover_text("At most once a day, in the background").changed() {
                self.set_check_updates(auto);
            }
            if theme::menu_item(ui, "About GC COMplete Studio", "", true).clicked() {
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
                            ui.label(RichText::new("GC COMplete Studio").size(28.0).family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
                            ui.label(RichText::new(format!("Make games for the Game.com · version {}", env!("CARGO_PKG_VERSION"))).color(p.weak));
                        });
                    });
                    ui.add_space(theme::space::XL);
                    ui.horizontal(|ui| {
                        if theme::primary_icon(ui, icons::FILE_PLUS, "New game...").clicked() {
                            self.dialog = Some(Dialog::NewProject("My game".into(), crate::starter::Starter::Room));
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
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 48.0), egui::Sense::click());
            let name = r.name();
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, there, &name));
            if resp.hovered() && there {
                ui.painter().rect_filled(rect, theme::RADIUS, p.hover);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            // A picture of the game: its start scene's first screen, a quarter size.
            let thumb = egui::Rect::from_min_size(rect.min + egui::vec2(theme::space::S, 4.0), egui::vec2(50.0, 40.0));
            if there && let Some(t) = self.thumbs.entry(r.dir.clone()).or_insert_with(|| thumbnail(ui.ctx(), &r.dir)) {
                ui.painter().image(t.id(), thumb, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            } else {
                ui.painter().rect_filled(thumb, 2.0, p.field);
            }
            ui.painter().rect_stroke(thumb, 2.0, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Outside);
            let left = rect.min + egui::vec2(theme::space::S + 58.0, 7.0);
            let semibold = egui::FontId::new(theme::size::BODY, egui::FontFamily::Name(theme::SEMIBOLD.into()));
            ui.painter().text(left, egui::Align2::LEFT_TOP, &name, semibold, if there { p.text } else { p.weak });
            let (line, colour) = if there { (r.dir.display().to_string(), p.weak) } else { (format!("Not found: {}", r.dir.display()), p.danger) };
            // Clear of the X, long paths lose their middle (the drive and the game's folder stay).
            let line = fit_middle(ui, &line, theme::size::SMALL, width - theme::space::S - 44.0 - 58.0);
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

impl App {
    /// Whether the start screen has a picture of the game in `dir` (for tests).
    pub fn has_thumbnail(&self, dir: &Path) -> bool {
        self.thumbs.get(dir).is_some_and(Option::is_some)
    }
}

/// A picture of the game in `dir`: its start scene's background, the first screen of it.
fn thumbnail(ctx: &egui::Context, dir: &Path) -> Option<egui::TextureHandle> {
    let p = crate::project::read_folder(dir).ok()?;
    let start = model::project_json(&p)["start"]["scene"].as_str()?.to_owned();
    let scene = model::scene_by_id(&p, &start)?.scene;
    let bg = model::backgrounds(&p).into_iter().find(|b| b["id"] == scene["background"])?;
    let pens = crate::images::convert_pens(&p, &bg).ok()?;
    let img = crate::images::color_image(&pens, (0, 0, 200, 160), false, false);
    // A quarter size, each pixel the average of 4x4, so thin walls still show.
    let mut px = Vec::with_capacity(50 * 40);
    for y in 0..40 {
        for x in 0..50 {
            let mut sum = [0u32; 3];
            for dy in 0..4 {
                for dx in 0..4 {
                    let c = img.pixels[(y * 4 + dy) * 200 + x * 4 + dx];
                    for (s, v) in sum.iter_mut().zip([c.r(), c.g(), c.b()]) {
                        *s += v as u32;
                    }
                }
            }
            px.push(egui::Color32::from_rgb((sum[0] / 16) as u8, (sum[1] / 16) as u8, (sum[2] / 16) as u8));
        }
    }
    let small = egui::ColorImage::new([50, 40], px);
    Some(ctx.load_texture(format!("recent:{}", dir.display()), small, egui::TextureOptions::LINEAR))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A version's section, up to the next; a version not written down: none.
    #[test]
    fn whats_new_is_the_versions_section() {
        let log = "# Changes

Intro.

## 0.2.0 (2027-01-01)

- New thing.

## 0.1.0 (2026-12-08)

The first.
";
        assert_eq!(whats_new(log, "0.2.0"), Some("- New thing."));
        assert_eq!(whats_new(log, "0.1.0"), Some("The first."));
        assert_eq!(whats_new(log, "0.1"), None);
        assert_eq!(whats_new(log, "0.3.0"), None);
        assert!(whats_new(CHANGELOG, env!("CARGO_PKG_VERSION")).is_some(), "this version is in CHANGELOG.md");
    }

    /// After an update, What's new waits while another dialog (recovered work) is up, and the
    /// version counts as seen only once it has shown.
    #[test]
    fn whats_new_waits_for_another_dialog() {
        let file = std::env::temp_dir().join(format!("gcstudio-seen-{}.json", std::process::id()));
        std::fs::write(&file, r#"{ "seenVersion": "0.0.1" }"#).unwrap();
        let mut app = App::new(None);
        app.dialog = Some(Dialog::About);
        app.use_config(file.clone());
        app.show_whats_new();
        assert!(matches!(app.dialog, Some(Dialog::About)), "the other dialog stays");
        assert_eq!(Config::read(&file).seen.as_deref(), Some("0.0.1"), "not seen yet");
        app.dialog = None;
        app.show_whats_new();
        assert!(matches!(app.dialog, Some(Dialog::WhatsNew)));
        assert_eq!(Config::read(&file).seen.as_deref(), Some(env!("CARGO_PKG_VERSION")));
        let _ = std::fs::remove_file(&file);
    }
}

