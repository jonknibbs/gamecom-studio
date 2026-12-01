//! The editor window: projects (new, open, save, undo), the views, Play, Export and build
//! problems.

use std::path::PathBuf;

use egui::{Color32, Key, KeyboardShortcut, Modifiers, RichText, TextureOptions, Ui};

use crate::config::Config;
use crate::history::History;
use crate::images::Images;
use crate::play::{Console, KEYS, default_bios_dir};
use crate::project::{Project, changed_paths, read_folder, save_to_folder};
use crate::scene::SceneUi;
use crate::script_ui::ScriptUi;
use crate::world::WorldUi;
use crate::{model, scene, settings, template, variables, world};

#[derive(Clone, PartialEq, Eq)]
enum View {
    Settings,
    World,
    Variables,
    Scene(String),
    /// A custom script, by id.
    Script(String),
}

enum Dialog {
    NewProject(String),
    NewScene(String),
    NewScript(String),
    /// Replacing the project would lose unsaved changes: ask first.
    Discard(Project, Option<PathBuf>),
}

/// What a dialog's button does once the dialog is closed.
type Then = Box<dyn FnOnce(&mut App)>;

pub struct App {
    history: History,
    /// The value last opened or saved (None: never saved).
    saved: Option<Project>,
    dir: Option<PathBuf>,
    view: View,
    images: Images,
    scene_ui: Option<SceneUi>,
    world_ui: WorldUi,
    scripts: ScriptUi,
    build: Option<Result<gc_studio::Build, gc_studio::Failed>>,
    console: Option<Console>,
    screen: Option<egui::TextureHandle>,
    config: Config,
    note: String,
    dialog: Option<Dialog>,
}

impl App {
    pub fn new(open: Option<PathBuf>) -> Self {
        let config = Config::load();
        let mut app = App {
            history: History::new(template::blank_project("My game")),
            saved: None,
            dir: None,
            view: View::World,
            images: Images::default(),
            scene_ui: None,
            world_ui: WorldUi::default(),
            scripts: ScriptUi::default(),
            build: None,
            console: None,
            screen: None,
            config,
            note: "A new game: one room and the player. Press Play to try it.".into(),
            dialog: None,
        };
        if let Some(dir) = open.or_else(|| app.config.last_project.clone()) {
            match read_folder(&dir) {
                Ok(p) => app.load(p, Some(dir)),
                Err(e) => app.note = e,
            }
        }
        app
    }

    pub fn project(&self) -> &Project {
        &self.history.present
    }

    /// What the main area shows: "settings", "world", "variables", "scene:<id>" or
    /// "script:<id>" (for tests).
    pub fn view(&self) -> String {
        match &self.view {
            View::Settings => "settings".into(),
            View::World => "world".into(),
            View::Variables => "variables".into(),
            View::Scene(id) => format!("scene:{id}"),
            View::Script(id) => format!("script:{id}"),
        }
    }

    pub fn scene_ui(&self) -> Option<&SceneUi> {
        self.scene_ui.as_ref()
    }

    pub fn console(&self) -> Option<&Console> {
        self.console.as_ref()
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    fn dirty(&self) -> bool {
        match &self.saved {
            None => true,
            Some(s) => !s.same(self.project()) && !changed_paths(s, self.project()).is_empty(),
        }
    }

    /// Replace the project; `dir` is where it lives (None: not saved yet).
    fn load(&mut self, p: Project, dir: Option<PathBuf>) {
        self.saved = dir.as_ref().map(|_| p.clone());
        self.history = History::new(p);
        if let Some(d) = &dir {
            self.config.last_project = Some(d.clone());
            self.config.save();
        }
        self.dir = dir;
        self.view = View::World;
        self.scene_ui = None;
        self.scripts = ScriptUi::default();
        self.console = None;
        self.build = None;
        self.note.clear();
    }

    /// Load, asking first if there are unsaved changes.
    fn replace(&mut self, p: Project, dir: Option<PathBuf>) {
        if self.dirty() && self.dir.is_some() {
            self.dialog = Some(Dialog::Discard(p, dir));
        } else {
            self.load(p, dir);
        }
    }

    fn open(&mut self) {
        let Some(dir) = rfd::FileDialog::new().set_title("Open a project folder").pick_folder() else { return };
        match read_folder(&dir) {
            Ok(p) => self.replace(p, Some(dir)),
            Err(e) => self.note = e,
        }
    }

    fn save(&mut self) {
        let dir = match &self.dir {
            Some(d) => d.clone(),
            None => {
                let Some(d) = rfd::FileDialog::new().set_title("Save the project in a folder").pick_folder() else { return };
                d
            }
        };
        let first = self.dir.is_none();
        match save_to_folder(&dir, self.project(), if first { None } else { self.saved.as_ref() }) {
            Ok(n) => {
                self.note = if first { format!("Saved to {}.", dir.display()) } else { format!("Saved {n} file(s).") };
                self.saved = Some(self.project().clone());
                self.config.last_project = Some(dir.clone());
                self.config.save();
                self.dir = Some(dir);
            }
            Err(e) => self.note = format!("Couldn't save: {e}"),
        }
    }

    fn compile(&mut self) -> Option<Vec<u8>> {
        let b = gc_studio::build(&self.project().mem_files());
        let rom = b.as_ref().ok().map(|b| b.rom.clone());
        self.build = Some(b);
        rom
    }

    fn play(&mut self) {
        let Some(bios) = self.config.bios_dir.clone().or_else(default_bios_dir) else {
            self.note = "Play needs your console's BIOS dumps: choose the folder that holds them (BIOS...).".into();
            return;
        };
        let Some(rom) = self.compile() else { return };
        match Console::new(&bios, &rom) {
            Ok(c) => self.console = Some(c),
            Err(e) => self.note = format!("The emulator couldn't start: {e}. Choose the BIOS folder again (BIOS...)."),
        }
    }

    fn export(&mut self) {
        let Some(rom) = self.compile() else { return };
        let stem: String = self.project().cart_name().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let Some(path) = rfd::FileDialog::new().set_file_name(format!("{}.tgc", stem.trim_matches('-'))).add_filter("Game.com cart", &["tgc"]).save_file()
        else {
            return;
        };
        self.note = match std::fs::write(&path, rom) {
            Ok(()) => format!("Exported {}.", path.display()),
            Err(e) => format!("Couldn't export: {e}"),
        };
    }

    fn choose_bios(&mut self) {
        let Some(dir) = rfd::FileDialog::new().set_title("The folder with your BIOS dumps").pick_folder() else { return };
        match gc_core::Bios::find_paths_in_dir(&dir) {
            Ok(_) => {
                self.config.bios_dir = Some(dir);
                self.config.save();
                self.note = "BIOS found.".into();
            }
            Err(e) => self.note = format!("{e}: the folder needs the 4 KiB internal ROM and the 256 KiB external ROM."),
        }
    }

    /// Undo or redo; text being typed is dropped so fields show the restored values.
    fn step(&mut self, ui: &Ui, redo: bool) {
        if redo {
            self.history.redo();
        } else {
            self.history.undo();
        }
        self.scripts.edits.clear();
        ui.memory_mut(|m| m.stop_text_input());
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        let sc = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        if ui.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))) {
            self.step(ui, true);
        }
        if ui.input_mut(|i| i.consume_shortcut(&sc(Key::Z))) {
            self.step(ui, false);
        }
        if ui.input_mut(|i| i.consume_shortcut(&sc(Key::Y))) {
            self.step(ui, true);
        }
        if ui.input_mut(|i| i.consume_shortcut(&sc(Key::S))) {
            self.save();
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong("Game.com Studio");
            let title = format!("{} ({}){}", self.project().cart_name(), self.project().name, if self.dirty() { " (unsaved)" } else { "" });
            ui.weak(title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let bios = self.config.bios_dir.is_some() || default_bios_dir().is_some();
                if ui.button(if bios { "BIOS: found" } else { "BIOS..." }).clicked() {
                    self.choose_bios();
                }
                if ui.button("Export").clicked() {
                    self.export();
                }
                if self.console.is_some() {
                    if ui.button("Stop").clicked() {
                        self.console = None;
                    }
                } else if ui.add(egui::Button::new(RichText::new("Play").strong()).fill(Color32::from_rgb(0x3f, 0x7a, 0x4a))).clicked() {
                    self.play();
                }
                ui.separator();
                if ui.add_enabled(!self.history.future.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Y").clicked() {
                    self.step(ui, true);
                }
                if ui.add_enabled(!self.history.past.is_empty(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
                    self.step(ui, false);
                }
                ui.separator();
                if ui.button("Save").on_hover_text("Ctrl+S").clicked() {
                    self.save();
                }
                if ui.button("Open...").clicked() {
                    self.open();
                }
                if ui.button("New").clicked() {
                    self.dialog = Some(Dialog::NewProject("My game".into()));
                }
            });
        });
    }

    fn nav(&mut self, ui: &mut Ui) {
        let mut go = None;
        if ui.selectable_label(self.view == View::Settings, "Game settings").clicked() {
            go = Some(View::Settings);
        }
        if ui.selectable_label(self.view == View::World, "World").clicked() {
            go = Some(View::World);
        }
        if ui.selectable_label(self.view == View::Variables, "Variables").clicked() {
            go = Some(View::Variables);
        }
        ui.add_space(8.0);
        ui.label(RichText::new("SCENES").small().weak());
        for s in model::scenes(self.project()) {
            let v = View::Scene(s.id().to_owned());
            if ui.selectable_label(self.view == v, s.name()).clicked() {
                go = Some(v);
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("SCRIPTS").small().weak());
            if ui.small_button("+ Script").on_hover_text("A script any other script can call").clicked() {
                let n = model::custom_scripts(self.project()).len() + 1;
                self.dialog = Some(Dialog::NewScript(format!("Script {n}")));
            }
        });
        for s in model::custom_scripts(self.project()) {
            let v = View::Script(s.id().to_owned());
            if ui.selectable_label(self.view == v, s.name()).clicked() {
                go = Some(v);
            }
        }
        ui.add_space(8.0);
        ui.collapsing("Files", |ui| {
            for f in self.project().files.keys() {
                ui.label(RichText::new(f).small().weak());
            }
        });
        if let Some(v) = go {
            self.go(v);
        }
    }

    fn go(&mut self, v: View) {
        self.console = None;
        if let View::Scene(id) = &v
            && self.scene_ui.as_ref().is_none_or(|s| &s.scene != id)
        {
            self.scene_ui = Some(SceneUi::new(id));
        }
        self.view = v;
    }

    fn problems(&self, ui: &mut Ui) {
        let err = ui.visuals().error_fg_color;
        let warn = ui.visuals().warn_fg_color;
        match &self.build {
            Some(Ok(b)) => {
                ui.weak(&b.summary);
                for w in &b.warnings {
                    ui.colored_label(warn, w.to_string());
                }
            }
            Some(Err(f)) => {
                ui.colored_label(err, format!("{} problem(s) stop the build:", f.errors.len()));
                for e in &f.errors {
                    ui.colored_label(err, e.to_string());
                }
                for w in &f.warnings {
                    ui.colored_label(warn, w.to_string());
                }
            }
            None => {}
        }
        if !self.note.is_empty() {
            ui.weak(&self.note);
        }
    }

    fn play_view(&mut self, ui: &mut Ui) {
        let dt = ui.input(|i| i.stable_dt) as f64;
        let buttons = if ui.ctx().egui_wants_keyboard_input() {
            0
        } else {
            ui.input(|i| KEYS.iter().filter(|(k, _)| i.key_down(*k)).fold(0, |b, (_, bit)| b | bit))
        };
        let Some(c) = &mut self.console else { return };
        c.advance(dt, buttons);
        let image = c.image();
        match &mut self.screen {
            Some(t) => t.set(image, TextureOptions::NEAREST),
            None => self.screen = Some(ui.ctx().load_texture("screen", image, TextureOptions::NEAREST)),
        }
        let launched = c.launched();
        let progress = c.frames as f32 / crate::play::LAUNCHED as f32;
        ui.vertical_centered(|ui| {
            let scale = ((ui.available_width() / 200.0).min((ui.available_height() - 40.0) / 160.0)).floor().clamp(1.0, 4.0);
            let tex = self.screen.as_ref().unwrap();
            let resp = ui.add(egui::Image::new((tex.id(), egui::vec2(200.0 * scale, 160.0 * scale))).sense(egui::Sense::drag()));
            // The mouse is the stylus.
            if let Some(c) = &mut self.console {
                match resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()) {
                    Some(pos) => {
                        let x = ((pos.x - resp.rect.min.x) / scale).clamp(0.0, 199.0) as u32;
                        let y = ((pos.y - resp.rect.min.y) / scale).clamp(0.0, 159.0) as u32;
                        c.sys.input_mut().set_stylus_pixel(x, y);
                    }
                    None if launched => c.sys.input_mut().stylus = None,
                    None => {}
                }
            }
            if launched {
                ui.weak("Arrows: D-pad, Z: A, X: B, C: C, V: D, Enter: Pause, click: tap");
            } else {
                ui.add(egui::ProgressBar::new(progress).text("Starting the console...").desired_width(200.0 * scale));
            }
        });
        ui.ctx().request_repaint();
    }

    fn dialogs(&mut self, ui: &mut Ui) {
        let Some(d) = &mut self.dialog else { return };
        let mut close = false;
        let mut action: Option<Then> = None;
        egui::Modal::new(egui::Id::unique("dialog")).show(ui.ctx(), |ui| {
            ui.set_width(320.0);
            match d {
                Dialog::NewProject(name) => {
                    ui.heading("New game");
                    let l = ui.label("What's your game called?").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    r.request_focus();
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let name = name.clone();
                            action = Some(Box::new(move |app: &mut App| {
                                app.replace(template::blank_project(&name), None);
                                app.note = "A new game: one room and the player. Press Play to try it, Save to keep it.".into();
                            }));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::NewScene(name) => {
                    ui.heading("New scene");
                    let l = ui.label("Its name:").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    r.request_focus();
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let name = name.clone();
                            action = Some(Box::new(move |app: &mut App| {
                                let (p, id) = model::add_scene(app.project(), &name);
                                app.history.apply(p, None);
                                app.go(View::Scene(id));
                            }));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::NewScript(name) => {
                    ui.heading("New script");
                    let l = ui.label("Its name:").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    r.request_focus();
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let name = name.clone();
                            action = Some(Box::new(move |app: &mut App| {
                                let (p, id) = model::add_custom_script(app.project(), &name);
                                app.history.apply(p, None);
                                app.go(View::Script(id));
                            }));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::Discard(..) => {
                    ui.heading("Unsaved changes");
                    ui.label("Your changes since the last save will be lost.");
                    ui.horizontal(|ui| {
                        if ui.button("Discard them").clicked() {
                            action = Some(Box::new(|app: &mut App| {
                                if let Some(Dialog::Discard(p, dir)) = app.dialog.take() {
                                    app.load(p, dir);
                                }
                            }));
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                }
            }
        });
        if let Some(a) = action {
            let keep = matches!(self.dialog, Some(Dialog::Discard(..)));
            if !keep {
                self.dialog = None;
            }
            a(self);
            self.dialog = None;
        } else if close {
            self.dialog = None;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if self.dialog.is_none() {
            self.shortcuts(ui);
        }
        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("problems").resizable(true).max_size(200.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.problems(ui));
        });
        egui::Panel::left("nav").resizable(false).exact_size(180.0).show(ui, |ui| self.nav(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.console.is_some() {
                self.play_view(ui);
                return;
            }
            match self.view.clone() {
                View::Settings => settings::show(ui, &mut self.history),
                View::Variables => variables::show(ui, &mut self.history, &mut self.scripts),
                View::Script(id) => {
                    if variables::custom(ui, &mut self.history, &mut self.scripts, &id) {
                        self.note = "Script deleted.".into();
                        self.go(View::World);
                    }
                }
                View::World => match world::show(ui, &mut self.history, &mut self.images, &mut self.world_ui) {
                    Some(world::Action::Open(id)) => self.go(View::Scene(id)),
                    Some(world::Action::NewScene) => {
                        let n = model::scenes(self.project()).len() + 1;
                        self.dialog = Some(Dialog::NewScene(format!("Scene {n}")));
                    }
                    None => {}
                },
                View::Scene(id) => {
                    let st = self.scene_ui.get_or_insert_with(|| SceneUi::new(&id));
                    if let Some(note) = scene::show(ui, &mut self.history, &mut self.images, st, &mut self.scripts) {
                        self.note = note;
                        self.go(View::World);
                    }
                }
            }
        });
        self.dialogs(ui);
        // A deleted scene or script (or one gone after undo) sends the view back to the world.
        let gone = match &self.view {
            View::Scene(id) => model::scene_by_id(self.project(), id).is_none(),
            View::Script(id) => !model::custom_scripts(self.project()).iter().any(|s| s.id() == id),
            _ => false,
        };
        if gone {
            self.view = View::World;
        }
    }
}
