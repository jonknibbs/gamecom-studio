//! The keyboard: the commands of `keys::TABLE` run from their
//! shortcuts and from the menus, the command palette (Ctrl+K), the Keyboard shortcuts sheet,
//! the focus ring while moving with Tab, and the hook the OS's file dialogs go through (so
//! tests can press every shortcut without one opening).

use super::*;
use crate::icons;
use crate::keys::{self, Cmd};
use crate::theme;

/// What a file dialog asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskKind {
    Folder,
    OpenFile,
    SaveFile,
}

/// A file dialog: its kind, title, the file name it suggests and its filter.
#[derive(Clone, Debug)]
pub struct Ask {
    pub kind: AskKind,
    pub title: String,
    pub file_name: Option<String>,
    pub filter: Option<(&'static str, &'static [&'static str])>,
}

/// Answers file dialogs: the OS's (`ask_with_rfd`), or a test's.
pub type Asker = Box<dyn FnMut(&Ask) -> Option<PathBuf>>;

/// The OS's file dialogs.
pub fn ask_with_rfd(a: &Ask) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title(&a.title);
    if let Some(n) = &a.file_name {
        d = d.set_file_name(n);
    }
    if let Some((name, exts)) = a.filter {
        d = d.add_filter(name, exts);
    }
    match a.kind {
        AskKind::Folder => d.pick_folder(),
        AskKind::OpenFile => d.pick_file(),
        AskKind::SaveFile => d.save_file(),
    }
}

/// Where the palette leads.
#[derive(Clone, PartialEq)]
enum Goal {
    Run(Cmd),
    Go(View),
    Look(Option<theme::Choice>, Option<f32>),
}

/// One of the palette's lines: its name, what kind of thing it is, its icon, the shortcut.
struct Line {
    name: String,
    kind: &'static str,
    glyph: &'static str,
    keys: String,
    goal: Goal,
}

/// The palette while it's open: what's typed and the line chosen.
#[derive(Default)]
pub struct Palette {
    query: String,
    chosen: usize,
}

impl App {
    /// Ask a file question through the asker.
    pub(super) fn ask(&mut self, kind: AskKind, title: &str, file_name: Option<String>, filter: Option<(&'static str, &'static [&'static str])>) -> Option<PathBuf> {
        (self.asker)(&Ask { kind, title: title.to_owned(), file_name, filter })
    }

    /// The last commands run (up to 32), latest last (tests).
    pub fn ran(&self) -> &[Cmd] {
        &self.ran
    }

    /// Whether `cmd` can run now: it has something to act on.
    pub fn available(&self, cmd: Cmd) -> bool {
        let open = !self.home;
        let editing = open && self.console.is_none();
        match cmd {
            Cmd::NewGame | Cmd::Open | Cmd::Palette | Cmd::Shortcuts | Cmd::Book => true,
            Cmd::Save | Cmd::SaveAs | Cmd::CloseGame | Cmd::Export => open,
            Cmd::Undo => open && !self.history.past.is_empty(),
            Cmd::Redo => open && !self.history.future.is_empty(),
            Cmd::Play => editing,
            Cmd::Stop => self.console.is_some(),
            Cmd::Duplicate => editing && self.scene_here().is_some_and(|s| matches!(s.sel, Some(scene::Sel::Actor(_) | scene::Sel::Prop(_)))),
            Cmd::Delete => editing && self.scene_here().is_some_and(|s| s.can_remove()),
            Cmd::Rename => editing && self.rename.is_some(),
            Cmd::ZoomIn | Cmd::ZoomOut | Cmd::ZoomFit => editing && self.zoomable(),
            Cmd::LastView | Cmd::LastViewBack => open && self.views.iter().filter(|v| self.exists(v)).count() > 1,
        }
    }

    /// The scene being edited, if the view is one.
    fn scene_here(&self) -> Option<&SceneUi> {
        match &self.view {
            View::Scene(id) => self.scene_ui.as_ref().filter(|s| &s.scene == id),
            _ => None,
        }
    }

    /// Whether the view has a canvas the zoom keys zoom.
    fn zoomable(&self) -> bool {
        match &self.view {
            View::Scene(_) => true,
            View::Sprite(_) => self.sprite_ui.as_ref().is_some_and(|s| s.paint.on),
            View::Background(_) => true,
            View::Music(_) => self.music_ui.as_ref().is_some_and(|m| m.view == music_ui::View::Roll),
            _ => false,
        }
    }

    /// Run `cmd`, if it can run now.
    pub fn run(&mut self, ui: &Ui, cmd: Cmd) {
        if !self.available(cmd) {
            return;
        }
        if self.ran.len() >= 32 {
            self.ran.remove(0);
        }
        self.ran.push(cmd);
        match cmd {
            Cmd::NewGame => self.dialog = Some(Dialog::NewProject("My game".into(), crate::starter::Starter::Room)),
            Cmd::Open => self.open(),
            Cmd::Save => self.save(),
            Cmd::SaveAs => self.save_as(),
            Cmd::CloseGame => self.close_game(),
            Cmd::Export => self.export(),
            Cmd::Undo => self.step(ui, false),
            Cmd::Redo => self.step(ui, true),
            Cmd::Play => self.play(),
            Cmd::Stop => self.console = None,
            Cmd::Duplicate => {
                let Some(st) = &mut self.scene_ui else { return };
                if let Some(scene::Sel::Actor(a)) = st.sel.clone()
                    && let Some((q, new)) = template::duplicate_actor(&self.history.present, &st.scene, &a)
                {
                    self.history.apply(q, None);
                    st.sel = Some(scene::Sel::Actor(new));
                } else if let Some(scene::Sel::Prop(a)) = st.sel.clone()
                    && let Some((q, new)) = crate::props::duplicate(&self.history.present, &st.scene, &a)
                {
                    self.history.apply(q, None);
                    st.sel = Some(scene::Sel::Prop(new));
                }
            }
            Cmd::Delete => {
                if let Some(st) = &mut self.scene_ui {
                    scene::remove_selected(&mut self.history, st);
                }
            }
            Cmd::Rename => {
                if let Some(id) = self.rename {
                    ui.memory_mut(|m| m.request_focus(id));
                    // All of the name selected, so typing replaces it.
                    let mut s = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(usize::MAX / 2));
                    s.cursor.set_char_range(Some(all));
                    s.store(ui.ctx(), id);
                }
            }
            Cmd::ZoomIn => self.zoom(1),
            Cmd::ZoomOut => self.zoom(-1),
            Cmd::ZoomFit => self.zoom(0),
            Cmd::LastView => self.cycle_views(1),
            Cmd::LastViewBack => self.cycle_views(-1),
            Cmd::Palette => self.dialog = Some(Dialog::Palette(Box::default())),
            Cmd::Shortcuts => self.dialog = Some(Dialog::Shortcuts),
            Cmd::Book => self.open_book("index.html"),
        }
    }

    fn zoom(&mut self, by: i32) {
        match &self.view {
            View::Scene(_) => {
                if let Some(s) = &mut self.scene_ui {
                    s.zoom_step(by);
                }
            }
            View::Sprite(_) => {
                if let Some(s) = &mut self.sprite_ui {
                    s.paint.zoom_step(by);
                }
            }
            View::Background(_) => {
                if let Some(s) = &mut self.background_ui {
                    s.paint.zoom_step(by);
                }
            }
            View::Music(_) => {
                if let Some(m) = &mut self.music_ui {
                    m.zoom_roll(by);
                }
            }
            _ => {}
        }
    }

    /// Note that `v` is shown, for Ctrl+Tab: the views opened lately, the latest first.
    pub(super) fn note_view(&mut self, v: &View) {
        if self.cycling.is_some() {
            return; // going through them: the order stays until Ctrl is let go
        }
        self.views.retain(|o| o != v);
        self.views.insert(0, v.clone());
        self.views.truncate(10);
    }

    /// Ctrl+Tab: one further back through the views opened lately (`by` -1: the other way).
    /// Letting go of Ctrl ends the trip, and the view reached goes to the front.
    fn cycle_views(&mut self, by: i32) {
        // What was deleted (or undone) since it was shown is passed over.
        let views = std::mem::take(&mut self.views);
        self.views = views.into_iter().filter(|v| self.exists(v)).collect();
        if self.views.len() < 2 {
            return;
        }
        let n = self.views.len() as i32;
        let at = self.cycling.unwrap_or(0) as i32;
        let next = (at + by).rem_euclid(n) as usize;
        self.cycling = Some(next);
        let v = self.views[next].clone();
        self.go(v);
    }

    /// Run the shortcuts pressed this frame. Keys a view uses for itself (Delete in a text
    /// field, Ctrl+D on the score) are left to it when the command has nothing to act on.
    pub(super) fn shortcuts(&mut self, ui: &mut Ui) {
        if self.cycling.is_some() && !ui.input(|i| i.modifiers.command) {
            self.cycling = None;
            let v = self.view.clone();
            self.note_view(&v);
        }
        let typing = ui.ctx().egui_wants_keyboard_input();
        for b in keys::TABLE {
            for k in b.keys {
                // A key without Ctrl is the text field's while one is being typed in.
                if (typing && !k.modifiers.command) || !self.available(b.cmd) {
                    continue;
                }
                if ui.input_mut(|i| consume_exact(i, k)) {
                    self.run(ui, b.cmd);
                }
            }
        }
    }

    /// A menu item for `cmd`: its name and shortcut, greyed when it can't run.
    pub(super) fn command_item(&mut self, ui: &mut Ui, cmd: Cmd) {
        let b = keys::binding(cmd);
        if theme::menu_item(ui, b.name, &keys::shortcut(cmd), self.available(cmd)).on_hover_text(b.about).clicked() {
            self.run(ui, cmd);
        }
    }

    /// The ring round what has the keyboard, while it's moved with Tab (a click hides it).
    pub(super) fn focus_ring(&mut self, ui: &Ui) {
        // Tab and Shift+Tab move the focus; Ctrl+Tab changes the view.
        let (tab, press) = ui.input(|i| (i.key_pressed(egui::Key::Tab) && !i.modifiers.command, i.pointer.any_pressed()));
        if tab {
            self.tabbing = true;
        } else if press {
            self.tabbing = false;
        }
        if !self.tabbing {
            return;
        }
        let Some(r) = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)) else { return };
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("focus-ring")));
        let accent = theme::palette(ui).accent;
        painter.rect_stroke(r.rect.expand(2.0), theme::RADIUS, egui::Stroke::new(2.0, accent), egui::StrokeKind::Outside);
    }

    /// Everything the palette can go to, commands first.
    fn palette_lines(&self) -> Vec<Line> {
        let mut out = vec![];
        for b in keys::TABLE.iter().filter(|b| b.cmd != Cmd::Palette && self.available(b.cmd)) {
            out.push(Line { name: b.name.trim_end_matches("...").to_owned(), kind: "Command", glyph: icons::COMMAND, keys: keys::shortcut(b.cmd), goal: Goal::Run(b.cmd) });
        }
        if !self.home {
            let p = self.project();
            for (v, name, glyph) in [(View::World, "World", icons::MAP), (View::Variables, "Variables", icons::VARIABLES), (View::Settings, "Game settings", icons::SLIDERS), (View::Library, "Library", icons::BOOKS)] {
                out.push(Line { name: name.into(), kind: "View", glyph, keys: String::new(), goal: Goal::Go(v) });
            }
            out.push(Line { name: "Levels".into(), kind: "Game settings", glyph: icons::SLIDERS, keys: String::new(), goal: Goal::Go(View::Settings) });
            for s in model::scenes(p) {
                out.push(Line { name: s.name().into(), kind: "Scene", glyph: icons::SCENE, keys: String::new(), goal: Goal::Go(View::Scene(s.id().into())) });
            }
            for s in model::custom_scripts(p) {
                out.push(Line { name: s.name().into(), kind: "Script", glyph: icons::SCRIPT, keys: String::new(), goal: Goal::Go(View::Script(s.id().into())) });
            }
            for (is_music, kind) in [(true, "Music"), (false, "Sound")] {
                for s in music::all(p, is_music) {
                    out.push(Line { name: s.name().into(), kind, glyph: icons::MUSIC, keys: String::new(), goal: Goal::Go(View::Music(s.id().into())) });
                }
            }
            for a in assets::all(p, Kind::Sprite).into_iter().filter(|a| !crate::areas::is_area(&a.v)) {
                out.push(Line { name: a.name().into(), kind: "Sprite", glyph: icons::SPRITE, keys: String::new(), goal: Goal::Go(View::Sprite(a.id().into())) });
            }
            for a in assets::all(p, Kind::Background) {
                out.push(Line { name: a.name().into(), kind: "Background", glyph: icons::IMAGE, keys: String::new(), goal: Goal::Go(View::Background(a.id().into())) });
            }
        }
        for (c, name) in theme::Choice::ALL {
            out.push(Line { name: format!("Theme: {name}"), kind: "Setting", glyph: icons::SUN, keys: String::new(), goal: Goal::Look(Some(c), None) });
        }
        for s in theme::SCALES {
            out.push(Line { name: format!("Size: {:.0}%", s * 100.0), kind: "Setting", glyph: icons::SUN, keys: String::new(), goal: Goal::Look(None, Some(s)) });
        }
        out
    }

    /// The command palette: type to find, Up and Down to choose, Enter to go, Escape to close.
    pub(super) fn palette_ui(&mut self, ui: &mut Ui) {
        let lines = self.palette_lines();
        let Some(Dialog::Palette(st)) = &mut self.dialog else { return };
        let found = find(&lines, &st.query);
        let (up, down, enter, escape) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if down {
            st.chosen = (st.chosen + 1).min(found.len().saturating_sub(1));
        }
        if up {
            st.chosen = st.chosen.saturating_sub(1);
        }
        let mut go = enter.then(|| found.get(st.chosen).map(|&k| lines[k].goal.clone())).flatten();
        let p = theme::palette(ui);
        let modal = egui::Modal::new(egui::Id::unique("palette")).show(ui.ctx(), |ui| {
            ui.set_width(480.0);
            let r = ui.add(egui::TextEdit::singleline(&mut st.query).hint_text("Type a command, scene, sprite, script or music...").desired_width(f32::INFINITY));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Go to anything"));
            r.request_focus();
            if r.changed() {
                st.chosen = 0;
            }
            ui.add_space(theme::space::S);
            if found.is_empty() {
                ui.label(egui::RichText::new("Nothing by that name.").color(p.weak));
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (n, &k) in found.iter().enumerate() {
                    let l = &lines[k];
                    let on = n == st.chosen;
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &l.name));
                    if on || resp.hovered() {
                        ui.painter().rect_filled(rect, theme::RADIUS, if on { p.selection } else { p.hover });
                    }
                    if on && (up || down) {
                        resp.scroll_to_me(None);
                    }
                    let text = if on { p.on_selection } else { p.text };
                    let left = rect.left_center() + egui::vec2(theme::space::S, 0.0);
                    let icon_font = egui::FontId::new(theme::size::ICON, egui::FontFamily::Name(theme::ICONS.into()));
                    ui.painter().text(left, egui::Align2::LEFT_CENTER, l.glyph, icon_font, p.weak);
                    ui.painter().text(left + egui::vec2(26.0, 0.0), egui::Align2::LEFT_CENTER, &l.name, egui::FontId::proportional(theme::size::BODY), text);
                    let right = if l.keys.is_empty() { l.kind.to_owned() } else { format!("{}   {}", l.kind, l.keys) };
                    ui.painter().text(rect.right_center() - egui::vec2(theme::space::S, 0.0), egui::Align2::RIGHT_CENTER, right, egui::FontId::proportional(theme::size::SMALL), p.weak);
                    if resp.clicked() {
                        go = Some(l.goal.clone());
                    }
                }
            });
        });
        if escape || modal.should_close() {
            self.dialog = None;
        }
        if let Some(g) = go {
            self.dialog = None;
            match g {
                Goal::Run(c) => self.run(ui, c),
                Goal::Go(v) => self.go(v),
                Goal::Look(c, s) => self.set_look(c.unwrap_or(self.look.0), s.unwrap_or(self.look.1)),
            }
        }
    }

    /// The Keyboard shortcuts sheet, from `keys::TABLE` and `keys::VIEW_KEYS`.
    pub(super) fn shortcuts_ui(&mut self, ui: &mut Ui) {
        let mut close = false;
        egui::Modal::new(egui::Id::unique("shortcuts")).show(ui.ctx(), |ui| {
            ui.set_width(620.0);
            ui.heading("Keyboard shortcuts");
            ui.add_space(theme::space::S);
            egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.7).show(ui, |ui| {
                let mut groups: Vec<&str> = vec![];
                for b in keys::TABLE {
                    if !groups.contains(&b.group) {
                        groups.push(b.group);
                    }
                }
                for g in groups {
                    theme::group_label(ui, g);
                    let rows: Vec<(Vec<String>, String)> = keys::TABLE
                        .iter()
                        .filter(|b| b.group == g)
                        .map(|b| (b.keys.iter().map(keys::text).collect(), format!("{}: {}", b.name.trim_end_matches("..."), b.about.to_lowercase())))
                        .collect();
                    key_grid(ui, g, &rows);
                    ui.add_space(theme::space::S);
                }
                for (view, list) in keys::VIEW_KEYS {
                    theme::group_label(ui, view);
                    let rows: Vec<(Vec<String>, String)> = list.iter().map(|(k, w)| (vec![k.to_string()], w.to_string())).collect();
                    key_grid(ui, &format!("view: {view}"), &rows);
                    ui.add_space(theme::space::S);
                }
            });
            if theme::dialog_buttons(ui, "Close", Ok(()), &[], None) != theme::Pressed::Nothing {
                close = true;
            }
        });
        if close {
            self.dialog = None;
        }
    }
}

/// Take a press of shortcut `k` with exactly its modifiers: Ctrl+Shift+Z is Redo's alone, not
/// Undo's (Ctrl+Z) too, whether or not Redo can run. Shift is allowed on Plus, which needs it
/// on most keyboards.
fn consume_exact(i: &mut egui::InputState, k: &egui::KeyboardShortcut) -> bool {
    let fits = |m: &egui::Modifiers| {
        m.command == k.modifiers.command && m.alt == k.modifiers.alt && (m.shift == k.modifiers.shift || k.logical_key == egui::Key::Plus)
    };
    let at = i.events.iter().position(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k.logical_key && fits(modifiers)));
    match at {
        Some(n) => {
            i.events.remove(n);
            true
        }
        None => false,
    }
}

/// Two columns: the keys (in a chip each) and what they do.
fn key_grid(ui: &mut Ui, id: &str, rows: &[(Vec<String>, String)]) {
    let p = theme::palette(ui);
    egui::Grid::new(("keys", id)).num_columns(2).min_col_width(170.0).spacing(egui::vec2(theme::space::M, 4.0)).show(ui, |ui| {
        for (keys, what) in rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::XS;
                for k in keys {
                    egui::Frame::new().fill(p.raised).stroke(egui::Stroke::new(1.0, p.border)).corner_radius(3).inner_margin(egui::Margin::symmetric(5, 1)).show(ui, |ui| {
                        ui.label(egui::RichText::new(k).size(theme::size::SMALL).family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
                    });
                }
            });
            ui.label(what);
            ui.end_row();
        }
    });
}

/// The lines matching `query`, best first. Every word typed starts a word of the line's name
/// (or, three letters or more, is inside it or starts its kind: "scene"); names that start with
/// what's typed come before the rest.
fn find(lines: &[Line], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..lines.len()).collect();
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits: Vec<(u8, usize)> = lines
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let name = l.name.to_lowercase();
            let kind = l.kind.to_lowercase();
            let starts = |text: &str, w: &str| text.split(|c: char| !c.is_alphanumeric()).any(|t| t.starts_with(w));
            let fits = |w: &&str| starts(&name, w) || (w.len() >= 3 && (name.contains(*w) || starts(&kind, w)));
            if !words.iter().all(fits) {
                return None;
            }
            let rank = if name.starts_with(&q) { 0 } else if words.iter().all(|w| starts(&name, w)) { 1 } else { 2 };
            Some((rank, k))
        })
        .collect();
    hits.sort(); // by rank, then the table's order
    hits.into_iter().map(|(_, k)| k).collect()
}
