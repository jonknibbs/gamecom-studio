//! The sidebar: the game's views and everything in it as one tree
//! with an icon for each kind. Each kind folds, and its + sits at the same place on its
//! header. A double-click (or Rename in its right-click menu) renames an item where it is;
//! the menu also opens, duplicates (`duplicate.rs`), deletes (with Undo) and shows the item's
//! file. A filter box comes
//! once a game has many things.
//!
//! Above Music, Sounds, Sprites and Backgrounds, the carousel (`carousel.rs`): what the
//! shelf and the library hold, added by a click or a drag into the list; a row dragged onto
//! it is taken out of the game. Scenes and Scripts have the libraries' strips too (their
//! shelved ones stay in their lists, marked), and Actors is a strip alone: the libraries'
//! actors, placed in the scene open.

use std::path::Path;

use super::*;
use crate::icons;
use crate::theme;

/// What the sidebar keeps between frames: the filter typed, and the item being renamed (its
/// view and the name as typed).
#[derive(Default)]
pub struct Sidebar {
    filter: String,
    renaming: Option<(View, String)>,
    /// The rename field is new: give it the keyboard, the name selected.
    focus: bool,
    pub(super) carousel: crate::carousel::Carousel,
}

/// Things in a game before the filter box shows.
const FILTER_FROM: usize = 16;

/// A row of the tree.
struct Item {
    view: View,
    name: String,
    /// Its file, for Show in Explorer.
    path: String,
    /// A mark at the row's end: its icon and what it says.
    mark: Option<(&'static str, &'static str)>,
}

/// One kind: its title, icon, its + (accessible name, tooltip) and its rows.
struct Kind_ {
    title: &'static str,
    glyph: &'static str,
    add: Option<(&'static str, &'static str)>,
    /// Empty for Actors, which has no list of its own.
    items: Vec<Item>,
    /// The kind's folder, and whether it has a carousel (its shelved assets are there,
    /// not in the list).
    folder: &'static str,
    strip: bool,
}

/// What a click in the sidebar asked for.
enum Ask {
    Go(View),
    New(&'static str),
    Rename(View, String),
    StartRename(View, String),
    Duplicate(View),
    Delete(View),
    Show(String),
    Carousel(crate::carousel::Action),
    AddToGame(String),
    SaveToMyLibrary(String),
    Update(String),
}

impl App {
    fn kinds(&self) -> Vec<Kind_> {
        let p = self.project();
        let start = model::project_json(p)["start"]["scene"].as_str().unwrap_or("").to_owned();
        let playing = self.playing_scene();
        let shelf = crate::shelf::list(p);
        let shelved = |id: &str| shelf.iter().any(|s| s == id);
        const ON_SHELF: (&str, &str) = (icons::SHELF, "On the shelf: not in the game. Right-click to add it");
        const NEWER: (&str, &str) = (icons::RESTART, "Its library has a newer copy: right-click to update it");
        let newer = |v: &serde_json::Value| crate::mylib::newer(v).is_some();
        let mut scenes: Vec<Item> = model::scenes(p)
            .into_iter()
            .map(|s| {
                let mark = if self.console.is_some() && playing.as_deref() == Some(s.id()) {
                    Some((icons::PLAY, "The game is in this scene. Click to edit it."))
                } else if s.id() == start {
                    Some((icons::FLAG, "The game starts in this scene"))
                } else if shelved(s.id()) {
                    Some(ON_SHELF)
                } else {
                    None
                };
                Item { view: View::Scene(s.id().into()), name: s.name().into(), path: s.path.clone(), mark }
            })
            .collect();
        scenes.sort_by_key(|s| !matches!(&s.view, View::Scene(id) if *id == start)); // the start first
        let scripts = model::custom_scripts(p)
            .into_iter()
            .map(|s| Item { view: View::Script(s.id().into()), name: s.name().into(), path: s.path.clone(), mark: shelved(s.id()).then_some(ON_SHELF) })
            .collect();
        let sounds = |music: bool| {
            music::all(p, music)
                .into_iter()
                .filter(|s| !shelved(s.id()))
                .map(|s| Item { view: View::Music(s.id().into()), name: s.name().into(), path: s.path.clone(), mark: newer(&s.value).then_some(NEWER) })
                .collect::<Vec<_>>()
        };
        let pictures = |kind: Kind| {
            assets::all(p, kind)
                .into_iter()
                .filter(|a| !crate::areas::is_area(&a.v)) // animated areas are listed under their background
                .filter(|a| !shelved(a.id()))
                .map(|a| Item {
                    view: if kind == Kind::Sprite { View::Sprite(a.id().into()) } else { View::Background(a.id().into()) },
                    name: a.name().into(),
                    path: a.path.clone(),
                    mark: newer(&a.v).then_some(NEWER),
                })
                .collect::<Vec<_>>()
        };
        vec![
            Kind_ { title: "Scenes", glyph: icons::SCENE, add: Some(("New scene", "A new room, title card, intermission card or menu screen")), items: scenes, folder: "scenes", strip: true },
            Kind_ { title: "Actors", glyph: icons::PERSON, add: Some(("Place an actor", "An actor from the library: placed in the scene open, with its sprite and scripts")), items: vec![], folder: "actors", strip: true },
            Kind_ { title: "Scripts", glyph: icons::SCRIPT, add: Some(("New script", "A script any other script can call")), items: scripts, folder: "scripts", strip: true },
            Kind_ { title: "Music", glyph: icons::MUSIC, add: Some(("New music", "A tune: rows of notes on up to three channels")), items: sounds(true), folder: "music", strip: true },
            Kind_ { title: "Sounds", glyph: icons::SPEAKER, add: Some(("New sound", "A sound effect: notes on one channel, or a recording")), items: sounds(false), folder: "sounds", strip: true },
            Kind_ {
                title: "Sprites",
                glyph: icons::SPRITE,
                add: Some(("New sprite", "A new sprite to draw, or import a PNG sheet or an Aseprite file")),
                items: pictures(Kind::Sprite),
                folder: "sprites",
                strip: true,
            },
            Kind_ { title: "Backgrounds", glyph: icons::IMAGE, add: Some(("New background", "A new background to draw, or import a picture")), items: pictures(Kind::Background), folder: "backgrounds", strip: true },
        ]
    }

    /// The sidebar.
    pub(super) fn nav(&mut self, ui: &mut Ui) {
        let pal = theme::palette(ui);
        let mut ask = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (v, name, glyph) in [(View::Settings, "Game settings", icons::SLIDERS), (View::World, "World", icons::MAP), (View::Variables, "Variables", icons::VARIABLES), (View::Library, "Library", icons::BOOKS)] {
                let on = self.view == v && self.console.is_none();
                if row(ui, glyph, name, name, on, None, false).clicked() {
                    ask = Some(Ask::Go(v));
                }
            }
            let kinds = self.kinds();
            let total: usize = kinds.iter().map(|k| k.items.len()).sum();
            // The box stays while a filter is typed, so it can always be cleared.
            if total >= FILTER_FROM || !self.sidebar.filter.is_empty() {
                ui.add_space(theme::space::S);
                ui.horizontal(|ui| {
                    ui.label(theme::icon(icons::FUNNEL).color(pal.weak));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.sidebar.filter).hint_text("Filter").desired_width(f32::INFINITY));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, "Filter the list"));
                });
            }
            let filter = self.sidebar.filter.trim().to_lowercase();
            for k in kinds {
                ui.add_space(theme::space::S);
                let items: Vec<&Item> = k.items.iter().filter(|i| filter.is_empty() || i.name.to_lowercase().contains(&filter)).collect();
                let actors = k.folder == "actors"; // no list of its own: a strip alone
                if !filter.is_empty() && (items.is_empty() || actors) {
                    continue;
                }
                let id = ui.make_persistent_id(("sidebar", k.title));
                let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
                let (_, _, body) = state
                    .show_header(ui, |ui| {
                        ui.label(theme::icon(k.glyph).color(pal.weak));
                        theme::group_label(ui, k.title);
                        if let Some(add) = k.add {
                            if !actors {
                                ui.label(RichText::new(k.items.len().to_string()).size(theme::size::SMALL).color(pal.weak));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::icon_button_tip(ui, icons::PLUS, add.0, add.1).clicked() {
                                    ask = Some(Ask::New(add.0));
                                }
                            });
                        }
                    })
                    .body(|ui| {
                        if k.strip && filter.is_empty() {
                            let playing = self.preview().map(|pv| pv.id.clone());
                            let p = self.history.present.clone();
                            let open = view_id(&self.view).map(str::to_owned);
                            if let Some(a) = crate::carousel::show(ui, &mut self.images, &mut self.sidebar.carousel, &p, k.folder, playing.as_deref(), open.as_deref()) {
                                ask = Some(Ask::Carousel(a));
                            }
                        }
                        let top = ui.cursor().min;
                        if actors {
                            ui.label(RichText::new("Click one to place it in the scene open.").size(theme::size::SMALL).color(pal.weak));
                            return;
                        }
                        if items.is_empty() {
                            ui.label(RichText::new("None yet").size(theme::size::SMALL).color(pal.weak));
                        }
                        for it in items {
                            if let Some(a) = self.item(ui, k.glyph, it, k.strip) {
                                ask = Some(a);
                            }
                        }
                        // The list takes cards dragged from the carousel: they're added.
                        if k.strip {
                            let list = egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().min.y));
                            if ui.rect_contains_pointer(list) && egui::DragAndDrop::has_payload_of_type::<crate::carousel::CardDrag>(ui.ctx()) {
                                ui.painter().rect_stroke(list, theme::RADIUS, egui::Stroke::new(2.0, pal.accent), egui::StrokeKind::Inside);
                                if ui.input(|i| i.pointer.any_released())
                                    && let Some(c) = egui::DragAndDrop::take_payload::<crate::carousel::CardDrag>(ui.ctx())
                                {
                                    ask = Some(Ask::Carousel(crate::carousel::Action::Add(c.0.clone())));
                                }
                            }
                        }
                    });
                let _ = body;
            }
            ui.add_space(theme::space::S);
            ui.collapsing(RichText::new("Files").size(theme::size::SMALL).color(pal.weak), |ui| {
                for f in self.project().files.keys() {
                    ui.label(RichText::new(f).small().weak());
                }
            });
        });
        match ask {
            Some(Ask::Go(v)) => self.go(v),
            Some(Ask::New(what)) => self.new_thing(what),
            Some(Ask::StartRename(v, name)) => {
                self.sidebar.renaming = Some((v, name));
                self.sidebar.focus = true;
            }
            Some(Ask::Rename(v, name)) => self.rename_thing(&v, &name),
            Some(Ask::Duplicate(v)) => self.duplicate_thing(&v),
            Some(Ask::Delete(v)) => self.delete_thing(&v),
            Some(Ask::Carousel(a)) => self.carousel_action(a),
            Some(Ask::AddToGame(id)) => self.add_to_game(&id),
            Some(Ask::SaveToMyLibrary(id)) => self.save_to_my_library(&id),
            Some(Ask::Update(id)) => self.update_from_library(&id),
            Some(Ask::Show(path)) => {
                if let Some(d) = &self.dir {
                    let folder = d.join(&path).parent().map(Path::to_path_buf).unwrap_or_else(|| d.clone());
                    if let Err(e) = (self.launcher)(&crate::outside::Launch { program: None, file: folder }) {
                        self.say_error(format!("Couldn't show the folder: {e}"));
                    }
                }
            }
            None => {}
        }
    }

    /// An item's row, or its rename field; its right-click menu.
    fn item(&mut self, ui: &mut Ui, glyph: &str, it: &Item, draggable: bool) -> Option<Ask> {
        if let Some((v, text)) = &mut self.sidebar.renaming
            && *v == it.view
        {
            let r = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "New name"));
            if std::mem::take(&mut self.sidebar.focus) {
                r.request_focus();
                let mut s = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
                s.store(ui.ctx(), r.id);
            }
            // Taken, so the view behind doesn't see them too (Escape closes forms there).
            let (enter, escape) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
            if escape {
                self.sidebar.renaming = None;
            } else if r.lost_focus() || enter {
                let name = text.trim().to_owned();
                let v = v.clone();
                self.sidebar.renaming = None;
                if !name.is_empty() && name != it.name {
                    return Some(Ask::Rename(v, name));
                }
            }
            return None;
        }
        let on = self.view == it.view && self.console.is_none();
        let playing = it.mark.is_some_and(|m| m.0 == icons::PLAY);
        let label = if playing { format!("{} (playing)", it.name) } else { it.name.clone() };
        let r = row(ui, glyph, &it.name, &label, on || playing, it.mark, draggable);
        let r = theme::hint(r, "Click to open; double-click to rename; right-click for more");
        let id = view_id(&it.view).map(str::to_owned);
        if draggable
            && r.drag_started()
            && let Some(id) = &id
        {
            egui::DragAndDrop::set_payload(ui.ctx(), crate::carousel::RowDrag(id.clone()));
        }
        let shelved = id.as_deref().is_some_and(|id| crate::shelf::on_shelf(self.project(), id));
        let mut ask = None;
        if r.double_clicked() {
            ask = Some(Ask::StartRename(it.view.clone(), it.name.clone()));
        } else if r.clicked() {
            ask = Some(Ask::Go(it.view.clone()));
        }
        r.context_menu(|ui| {
            if ui.button("Open").clicked() {
                ask = Some(Ask::Go(it.view.clone()));
            }
            if theme::menu_item(ui, "Rename", "", true).clicked() {
                ask = Some(Ask::StartRename(it.view.clone(), it.name.clone()));
            }
            if theme::menu_item(ui, "Duplicate", "", true).on_hover_text("A copy with a name of its own, opened").clicked() {
                ask = Some(Ask::Duplicate(it.view.clone()));
            }
            let saved = self.dir.is_some();
            let tip = if saved { "Open the folder its file is in" } else { "Save the game first: then it has a folder" };
            if theme::menu_item(ui, "Show in Explorer", "", saved).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
                ask = Some(Ask::Show(it.path.clone()));
            }
            // My library: sprites, backgrounds, songs, sounds, scripts and scenes.
            if let Some(id) = id.as_ref().filter(|_| matches!(it.view, View::Sprite(_) | View::Background(_) | View::Music(_) | View::Script(_) | View::Scene(_))) {
                ui.separator();
                let tip = if matches!(it.view, View::Script(_) | View::Scene(_)) {
                    "Keep a copy in My library, with what it uses, for every game of yours (in the Library view and the carousels)"
                } else {
                    "Keep a copy in My library, for every game of yours (in the Library view and the carousels)"
                };
                if theme::menu_item(ui, "Save to My library", "", true).on_hover_text(tip).clicked() {
                    ask = Some(Ask::SaveToMyLibrary(id.clone()));
                }
                let updates = matches!(it.view, View::Sprite(_) | View::Background(_) | View::Music(_));
                let from = self.project().read_json(&it.path).filter(|_| updates).and_then(|v| crate::mylib::newer(&v));
                if let Some(a) = from {
                    let what = if a.mine { "Update from My library" } else { "Update from the library" };
                    if theme::menu_item(ui, what, "", true).on_hover_text("Replace it with the library's newer copy, keeping its name and what uses it").clicked() {
                        ask = Some(Ask::Update(id.clone()));
                    }
                }
            }
            if let Some(id) = &id {
                ui.separator();
                if shelved {
                    if theme::menu_item(ui, "Add to game", "", true).on_hover_text("Take it off the shelf into the game").clicked() {
                        ask = Some(Ask::AddToGame(id.clone()));
                    }
                } else if theme::menu_item(ui, "Take out of game", "", true).on_hover_text("Put it on the shelf: its files are kept, and it costs nothing").clicked() {
                    ask = Some(Ask::Carousel(crate::carousel::Action::TakeOut(id.clone())));
                }
            }
            ui.separator();
            if theme::danger(ui, "Delete").clicked() {
                ask = Some(Ask::Delete(it.view.clone()));
            }
        });
        ask
    }

    /// What a carousel asked for.
    fn carousel_action(&mut self, a: crate::carousel::Action) {
        use crate::carousel::{Action, Source};
        match a {
            Action::Add(Source::Shelf(id)) => self.add_to_game(&id),
            Action::Add(Source::Library(id)) => self.add_from_library(&id, None),
            Action::Shelve(id) => self.shelve_from_library(&id),
            Action::TakeOut(id) => self.take_out_of_game(&id),
            Action::Open(id) => {
                if let Some(v) = self.view_of(&id) {
                    self.go(v);
                }
            }
            Action::Play(id) => self.start_preview(&id, 0, None),
            Action::Audition(key) => self.audition_library(&key),
            Action::Stop => self.stop_preview(),
        }
    }

    /// The view that edits the project's asset `id`.
    pub(super) fn view_of(&self, id: &str) -> Option<View> {
        let id = id.to_owned();
        crate::shelf::item(self.project(), &id).and_then(|i| match i.folder {
            "sprites" => Some(View::Sprite(id)),
            "backgrounds" => Some(View::Background(id)),
            "music" | "sounds" => Some(View::Music(id)),
            "scripts" => Some(View::Script(id)),
            "scenes" => Some(View::Scene(id)),
            _ => None,
        })
    }

    /// A card picked in a New dialog's library grid: added to the game and opened (an actor
    /// placed in the scene open); the rest as the strip does it.
    pub(super) fn picked_in_new(&mut self, a: crate::carousel::Action) {
        use crate::carousel::{Action, Source};
        match a {
            Action::Add(Source::Shelf(id)) => {
                self.add_to_game(&id);
                if let Some(v) = self.view_of(&id) {
                    self.go(v);
                }
            }
            Action::Add(Source::Library(key)) if crate::library::asset(&key).is_some_and(|a| a.kind == "actor") => self.add_from_library(&key, None),
            Action::Add(Source::Library(key)) => self.library_add(&key, LibThen::Open),
            other => self.carousel_action(other),
        }
    }

    /// The + of a kind: its New dialog.
    fn new_thing(&mut self, what: &str) {
        let p = self.project();
        self.dialog = Some(match what {
            "New scene" => Dialog::NewScene(format!("Scene {}", model::scenes(p).len() + 1), None, template::Card::Room, true),
            "New script" => Dialog::NewScript(format!("Script {}", model::custom_scripts(p).len() + 1)),
            "New music" => Dialog::NewSound(true, format!("Music {}", music::all(p, true).len() + 1), 0),
            "New sound" => Dialog::NewSound(false, format!("Sound {}", music::all(p, false).len() + 1), 0),
            "New sprite" => {
                let n = assets::all(p, Kind::Sprite).iter().filter(|a| !crate::areas::is_area(&a.v)).count() + 1;
                Dialog::NewSprite(NewSprite::new(&format!("Sprite {n}")))
            }
            "Place an actor" => Dialog::PlaceActor,
            _ => Dialog::NewBackground(format!("Background {}", assets::all(p, Kind::Background).len() + 1), 1, 1, 0),
        });
    }

    /// Give what view `v` shows the name `name`.
    fn rename_thing(&mut self, v: &View, name: &str) {
        let p = self.project();
        let n = name.to_owned();
        let q = match v {
            View::Scene(id) => model::update_scene(p, id, |s| s["name"] = n.into()),
            View::Script(id) => model::update_custom_script(p, id, |s| s["name"] = n.into()),
            View::Music(id) => music::update(p, id, |s| s["name"] = n.into()),
            View::Sprite(id) => assets::update(p, Kind::Sprite, id, |s| s["name"] = n.into()),
            View::Background(id) => assets::update(p, Kind::Background, id, |s| s["name"] = n.into()),
            _ => return,
        };
        self.history.apply(q, None);
    }

    /// A copy of what view `v` shows, opened.
    fn duplicate_thing(&mut self, v: &View) {
        let p = self.project();
        let done = match v {
            View::Scene(id) => crate::duplicate::scene(p, id).map(|(q, id)| (q, View::Scene(id))),
            View::Script(id) => crate::duplicate::script(p, id).map(|(q, id)| (q, View::Script(id))),
            View::Music(id) => crate::duplicate::sound(p, id).map(|(q, id)| (q, View::Music(id))),
            View::Sprite(id) => crate::duplicate::picture(p, Kind::Sprite, id).map(|(q, id)| (q, View::Sprite(id))),
            View::Background(id) => crate::duplicate::picture(p, Kind::Background, id).map(|(q, id)| (q, View::Background(id))),
            _ => return,
        };
        match done {
            Ok((q, new)) => {
                self.history.apply(q, None);
                self.go(new);
            }
            Err(e) => self.say_error(format!("Couldn't duplicate it: {e}")),
        }
    }

    /// Delete what view `v` shows, saying so with Undo (or why it can't be).
    fn delete_thing(&mut self, v: &View) {
        let p = self.project();
        let done = match v {
            View::Scene(id) => model::delete_scene(p, id),
            View::Script(id) => Ok(model::delete_custom_script(p, id)),
            View::Music(id) => music::delete(p, id),
            View::Sprite(id) => assets::delete(p, Kind::Sprite, id),
            View::Background(id) => assets::delete(p, Kind::Background, id),
            _ => return,
        };
        match done {
            Ok(q) => {
                self.history.apply(q, None);
                self.deleted(v);
            }
            Err(e) => self.say_error(format!("Couldn't delete it: {e}")),
        }
    }
}

/// The id of what a view shows, for the shelf.
fn view_id(v: &View) -> Option<&str> {
    match v {
        View::Scene(id) | View::Script(id) | View::Music(id) | View::Sprite(id) | View::Background(id) => Some(id),
        _ => None,
    }
}

/// A row: its icon, its name, a mark at its end, chosen or not. `label` is its accessible name.
fn row(ui: &mut Ui, glyph: &str, name: &str, label: &str, on: bool, mark: Option<(&'static str, &'static str)>, draggable: bool) -> egui::Response {
    let pal = theme::palette(ui);
    let sense = if draggable { egui::Sense::click_and_drag() } else { egui::Sense::click() };
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), sense);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    if on {
        ui.painter().rect_filled(rect, theme::RADIUS, pal.selection);
    } else if r.hovered() {
        ui.painter().rect_filled(rect, theme::RADIUS, pal.hover);
    }
    let text = if on { pal.on_selection } else { pal.text };
    let left = rect.left_center() + egui::vec2(theme::space::XS + 2.0, 0.0);
    let icon_font = egui::FontId::new(theme::size::BODY + 1.0, egui::FontFamily::Name(theme::ICONS.into()));
    ui.painter().text(left, egui::Align2::LEFT_CENTER, glyph, icon_font.clone(), if on { text } else { pal.weak });
    let room = rect.width() - 24.0 - if mark.is_some() { 22.0 } else { 6.0 };
    let shown = fit_end(ui, name, room);
    ui.painter().text(left + egui::vec2(20.0, 0.0), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(theme::size::BODY), text);
    let mut r = r;
    if let Some((g, tip)) = mark {
        let colour = if g == icons::PLAY { pal.success } else { pal.weak };
        ui.painter().text(rect.right_center() - egui::vec2(theme::space::S, 0.0), egui::Align2::RIGHT_CENTER, g, icon_font, colour);
        r = r.on_hover_text(tip);
    }
    if name.len() > shown_len(ui, name, room) {
        r = r.on_hover_text(name);
    }
    r
}

/// How many bytes of `name` fit in `width` (all of it when it fits).
fn shown_len(ui: &Ui, name: &str, width: f32) -> usize {
    fit_end(ui, name, width).trim_end_matches('…').len()
}

/// `name` cut with "…" to fit in `width` pixels.
fn fit_end(ui: &Ui, name: &str, width: f32) -> String {
    let font = egui::FontId::proportional(theme::size::BODY);
    let w = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE).size().x);
    if w(name) <= width {
        return name.to_owned();
    }
    let chars: Vec<char> = name.chars().collect();
    for n in (1..chars.len()).rev() {
        let t: String = chars[..n].iter().chain(['…'].iter()).collect();
        if w(&t) <= width {
            return t;
        }
    }
    "…".into()
}
