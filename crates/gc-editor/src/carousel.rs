//! The carousel (phase 23, milestones 3a and 3c): a strip of cards above the sidebar's
//! Sprites, Backgrounds, Music and Sounds, holding what the project can see but the game
//! doesn't use: the shelf's assets first, then the library's. A picture's card plays its walk
//! while the pointer is on it; a song's or sound's gives its name, its length and Play. My
//! library's cards come before the studio's. Scripts and Scenes have strips of the
//! libraries' only (their shelved ones stay in their lists, marked), a scene's card its
//! background with its actors; the Actors strip's cards are placed in the scene open.
//!
//! A card clicked, or dragged into the list below, is added to the game; a row of the list
//! dragged onto the strip is taken out of the game, onto the shelf. Each is one undo step
//! (`app/sidebar.rs` does them).

use std::collections::HashMap;

use egui::{Rect, RichText, Sense, Ui, vec2};
use serde_json::Value;

use crate::images::Images;
use crate::library::{self, Asset};
use crate::library_ui::{card_pose, frame_of, paint_asset, paint_fit, ticks, whole_of};
use crate::project::Project;
use crate::shelf::{self, Item};
use crate::{icons, music, theme};

/// Where a card comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A shelved asset of the project, by id.
    Shelf(String),
    /// An asset of the studio's library, by its folder.
    Library(String),
}

/// A card being dragged (into the list, to add it).
#[derive(Clone, Debug)]
pub struct CardDrag(pub Source);

/// A row of the list being dragged (onto the strip, to take it out): its id.
#[derive(Clone, Debug)]
pub struct RowDrag(pub String);

/// What the strip asks the window to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Add it to the game: off the shelf, or copied from the library.
    Add(Source),
    /// Copy the library's asset into the project, on the shelf.
    Shelve(String),
    /// Take the game's asset out, onto the shelf.
    TakeOut(String),
    /// Open the shelved asset's editor.
    Open(String),
    /// Hear a song or sound (by id), or stop it.
    Play(String),
    /// Hear a library's song or sound (by its key) before it's added.
    Audition(String),
    Stop,
}

/// What the strips keep between frames: the library's JSON, read once.
#[derive(Default)]
pub struct Carousel {
    jsons: HashMap<String, Option<Value>>,
    read_at: usize,
}

impl Carousel {
    fn json(&mut self, a: &Asset) -> Option<Value> {
        if self.read_at != library::generation() {
            self.jsons.clear();
            self.read_at = library::generation();
        }
        self.jsons.entry(a.id.clone()).or_insert_with(|| library::json(a)).clone()
    }
}

/// A picture card's size, and a song's.
const PICTURE: egui::Vec2 = vec2(44.0, 44.0);
const SONG: egui::Vec2 = vec2(150.0, 44.0);

/// The library's kind for a folder of the project, if the library has any.
fn library_kind(folder: &str) -> Option<&'static str> {
    match folder {
        "sprites" => Some("sprite"),
        "backgrounds" => Some("background"),
        "music" => Some("music"),
        "sounds" => Some("sound"),
        "scripts" => Some("script"),
        "scenes" => Some("scene"),
        "actors" => Some("actor"),
        _ => None,
    }
}

/// One card: its source, name, and where it is, for people.
struct Card {
    source: Source,
    name: String,
    shelved: Option<Item>,
    asset: Option<Asset>,
}

fn cards(p: &Project, folder: &str) -> Vec<Card> {
    // Shelved scripts and scenes stay in their lists.
    let shelved = if matches!(folder, "scripts" | "scenes" | "actors") { vec![] } else { shelf::shelved_in(p, folder) };
    let mut out: Vec<Card> = shelved
        .into_iter()
        .filter(|i| p.read_json(&i.path).is_none_or(|v| !crate::areas::is_area(&v)))
        .map(|i| Card { source: Source::Shelf(i.id.clone()), name: i.name.clone(), shelved: Some(i), asset: None })
        .collect();
    if let Some(kind) = library_kind(folder) {
        // My library's first: the person's own, then the studio's.
        let mut all: Vec<Asset> = library::assets().into_iter().filter(|a| a.kind == kind).collect();
        all.sort_by_key(|a| !a.mine);
        out.extend(all.into_iter().map(|a| Card {
            source: Source::Library(a.id.clone()),
            name: a.name.clone(),
            shelved: None,
            asset: Some(a),
        }));
    }
    out
}

/// The accessible name of a card: its name and where it is.
pub fn card_label(name: &str, source: &Source) -> String {
    match source {
        Source::Shelf(_) => format!("{name}, on the shelf"),
        Source::Library(key) if key.starts_with(library::MINE) => format!("{name}, in My library"),
        Source::Library(_) => format!("{name}, in the library"),
    }
}

/// The strip for `folder` (`sprites`, `backgrounds`, `music` or `sounds`). `playing` is the
/// song or sound being heard.
pub fn show(ui: &mut Ui, images: &mut Images, st: &mut Carousel, p: &Project, folder: &str, playing: Option<&str>, open: Option<&str>) -> Option<Action> {
    let pal = theme::palette(ui);
    let mut act = None;
    let all = cards(p, folder);
    // A row of this kind being dragged (only this kind's strip takes it).
    let dragging_row = egui::DragAndDrop::payload::<RowDrag>(ui.ctx()).is_some_and(|r| shelf::item(p, &r.0).is_some_and(|i| i.folder == folder));
    // An empty strip shows only while a row is dragged, as somewhere to drop it.
    if all.is_empty() && !dragging_row {
        return None;
    }
    let size = card_size(folder, false);
    let top = ui.cursor().min;
    egui::ScrollArea::horizontal().id_salt(("carousel", folder)).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::XS;
            if all.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
                let text = "Drop it here to put it on the shelf";
                let font = egui::FontId::proportional(theme::size::SMALL);
                let galley = ui.painter().layout(text.to_owned(), font, pal.weak, r.width());
                ui.painter().galley(r.left_top() + vec2(0.0, (r.height() - galley.size().y) / 2.0), galley, pal.weak);
            }
            for c in &all {
                if let Some(a) = card(ui, images, st, p, c, folder, false, playing, open)
                    && act.is_none()
                {
                    act = Some(a);
                }
            }
        });
    });
    // The strip takes rows dragged from the list: they go onto the shelf.
    let strip = Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().min.y));
    let over = ui.rect_contains_pointer(strip);
    if over && dragging_row {
        ui.painter().rect_stroke(strip, theme::RADIUS, egui::Stroke::new(2.0, pal.accent), egui::StrokeKind::Inside);
        if ui.input(|i| i.pointer.any_released())
            && let Some(row) = egui::DragAndDrop::take_payload::<RowDrag>(ui.ctx())
        {
            act = Some(Action::TakeOut(row.0.clone()));
        }
    }
    act
}

/// A card's size for `folder`: in the sidebar's strip, or (`grid`) in a New dialog, where a
/// picture's card is bigger and has its name under it.
fn card_size(folder: &str, grid: bool) -> egui::Vec2 {
    match (folder, grid) {
        ("music" | "sounds" | "scripts", _) => SONG,
        ("scenes", false) => vec2(56.0, 44.0),
        ("scenes", true) => vec2(88.0, 86.0),
        (_, false) => PICTURE,
        (_, true) => vec2(64.0, 80.0),
    }
}

/// The cards for `folder` in a New dialog (the sidebar's +), wrapped in rows: what the
/// shelf and the libraries hold of that kind, to click and add. None when there are none.
pub fn grid(ui: &mut Ui, images: &mut Images, st: &mut Carousel, p: &Project, folder: &str, playing: Option<&str>) -> Option<Option<Action>> {
    let all = cards(p, folder);
    if all.is_empty() {
        return None;
    }
    let mut act = None;
    egui::ScrollArea::vertical().id_salt(("library-grid", folder)).max_height(260.0).min_scrolled_height(200.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::space::XS, theme::space::XS);
            for c in &all {
                if let Some(a) = card(ui, images, st, p, c, folder, true, playing, None)
                    && act.is_none()
                {
                    act = Some(a);
                }
            }
        });
    });
    Some(act)
}

/// One card, in the strip or (`grid`) a New dialog's grid: what it asks for.
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut Ui, images: &mut Images, st: &mut Carousel, p: &Project, c: &Card, folder: &str, grid: bool, playing: Option<&str>, open: Option<&str>) -> Option<Action> {
    let pal = theme::palette(ui);
    let mut act = None;
    let size = card_size(folder, grid);
    let song = matches!(folder, "music" | "sounds");
    let named = folder == "scripts";
    let actors = folder == "actors";
    let sense = if grid { Sense::click() } else { Sense::click_and_drag() };
    let (rect, r) = ui.allocate_exact_size(size, sense);
    let label = card_label(&c.name, &c.source);
    // A shelved asset open in its editor is chosen, as its row would be.
    let on = matches!(&c.source, Source::Shelf(id) if Some(id.as_str()) == open);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
    let fill = if on { pal.selection } else if r.hovered() { pal.hover } else { pal.field };
    ui.painter().rect_filled(rect, theme::RADIUS, fill);
    // A shelved asset's card has a corner mark, the library's none.
    if c.shelved.is_some() {
        let at = rect.right_top() + vec2(-7.0, 7.0);
        let font = egui::FontId::new(theme::size::SMALL, egui::FontFamily::Name(theme::ICONS.into()));
        ui.painter().text(at, egui::Align2::CENTER_CENTER, icons::SHELF, font, pal.weak);
    }
    if song {
        act = song_card(ui, st, p, c, rect, playing);
    } else if named {
        let glyph = egui::FontId::new(20.0, egui::FontFamily::Name(theme::ICONS.into()));
        ui.painter().text(rect.left_center() + vec2(18.0, 0.0), egui::Align2::CENTER_CENTER, icons::SCRIPT, glyph, pal.weak);
        let font = egui::FontId::proportional(theme::size::SMALL + 1.0);
        let name = fit(ui, &c.name, rect.width() - 48.0, &font);
        ui.painter().text(rect.left_top() + vec2(36.0, 6.0), egui::Align2::LEFT_TOP, name, font, pal.text);
        let what = c.asset.as_ref().map_or(0, |a| a.needs.len());
        let line = if what == 0 { "Script".to_owned() } else { format!("Script, and {what} more") };
        ui.painter().text(rect.left_top() + vec2(36.0, 24.0), egui::Align2::LEFT_TOP, line, egui::FontId::proportional(theme::size::SMALL), pal.weak);
    } else {
        // In the grid the name goes under the picture.
        let below = if grid { 16.0 } else { 0.0 };
        let area = Rect::from_min_size(rect.min, vec2(size.x, size.y - below));
        let pic = Rect::from_center_size(area.center(), area.size() - vec2(8.0, 8.0));
        ui.painter().rect_filled(pic, 2.0, crate::images::shade(0));
        let tick = r.hovered().then(|| {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
            ticks(ui)
        });
        draw(ui, images, st, p, c, pic.shrink(2.0), tick);
        if grid {
            let font = egui::FontId::proportional(theme::size::SMALL);
            let name = fit(ui, &c.name, size.x - 4.0, &font);
            ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, name, font, pal.text);
        }
    }
    let todo = match (actors, grid) {
        (true, _) => "Click to place it in the scene open",
        (false, true) => "Click to add it to the game and open it",
        (false, false) => "Click or drag it into the list to add it to the game",
    };
    let tip = match &c.source {
        Source::Shelf(_) => format!("{}: on the shelf. {todo}", c.name),
        Source::Library(key) if key.starts_with(library::MINE) => format!("{}: in My library. {todo}", c.name),
        Source::Library(_) => format!("{}: in the library. {todo}", c.name),
    };
    let short = if actors || grid { todo } else { "Click to add it to the game; right-click for more" };
    let r = theme::hint(r, short).on_hover_text(tip);
    if r.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), CardDrag(c.source.clone()));
    }
    if r.clicked() && act.is_none() {
        act = Some(Action::Add(c.source.clone()));
    }
    r.context_menu(|ui| {
        if ui.button(if actors { "Place in the scene" } else { "Add to game" }).clicked() {
            act = Some(Action::Add(c.source.clone()));
        }
        match &c.source {
            Source::Library(_) if actors => {}
            Source::Shelf(id) => {
                if ui.button("Open").on_hover_text("Edit it on the shelf").clicked() {
                    act = Some(Action::Open(id.clone()));
                }
            }
            Source::Library(id) => {
                if ui.button("Put on the shelf").on_hover_text("Copy it into the project but not the game").clicked() {
                    act = Some(Action::Shelve(id.clone()));
                }
            }
        }
    });
    act
}

/// A song's or sound's card: its name, its length and Play (or Stop while it plays).
fn song_card(ui: &mut Ui, st: &mut Carousel, p: &Project, c: &Card, rect: Rect, playing: Option<&str>) -> Option<Action> {
    let pal = theme::palette(ui);
    // A shelved one is heard by its id, a library's by its key (copied into a cart of its own).
    let (id, v, wav) = match (&c.source, &c.asset) {
        (Source::Shelf(id), _) => {
            let v = c.shelved.as_ref().and_then(|i| p.read_json(&i.path)).unwrap_or(Value::Null);
            let wav = music::sample_of(&v).and_then(|w| p.files.get(w)).map(|b| b.to_vec());
            (id.clone(), v, wav)
        }
        (Source::Library(key), Some(a)) => {
            let v = st.json(a).unwrap_or(Value::Null);
            let wav = a.files.iter().find(|(f, _)| f.ends_with(".wav")).and_then(|(f, _)| library::bytes(a, f));
            (key.clone(), v, wav)
        }
        _ => return None,
    };
    let left = rect.left_top() + vec2(36.0, 6.0);
    let font = egui::FontId::proportional(theme::size::SMALL + 1.0);
    let name = fit(ui, &c.name, rect.width() - 48.0, &font);
    ui.painter().text(left, egui::Align2::LEFT_TOP, name, font, pal.text);
    let length = seconds(&v, wav.as_deref()).map_or("?".to_owned(), |s| format!("{}:{:02}", s as u64 / 60, s as u64 % 60));
    ui.painter().text(left + vec2(0.0, 18.0), egui::Align2::LEFT_TOP, length, egui::FontId::proportional(theme::size::SMALL), pal.weak);
    let on = playing == Some(id.as_str());
    let button = Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(26.0, 26.0));
    let (glyph, what) = if on { (icons::STOP, "Stop") } else { (icons::PLAY, "Play") };
    let r = ui.put(button, egui::Button::new(RichText::new(glyph).family(egui::FontFamily::Name(theme::ICONS.into()))));
    let r = r.on_hover_text(format!("{what} {}", c.name));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{what} {}", c.name)));
    r.clicked().then(|| match (&c.source, on) {
        (_, true) => Action::Stop,
        (Source::Shelf(_), false) => Action::Play(id.clone()),
        (Source::Library(_), false) => Action::Audition(id.clone()),
    })
}

/// `text` cut with "…" to fit in `width` pixels.
fn fit(ui: &Ui, text: &str, width: f32, font: &egui::FontId) -> String {
    let w = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE).size().x);
    if w(text) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    (1..chars.len()).rev().map(|n| chars[..n].iter().chain(['…'].iter()).collect::<String>()).find(|t| w(t) <= width).unwrap_or_else(|| "…".into())
}

/// How long a song or sound plays once through, in seconds: its rows at its speed, or its
/// recording's length.
pub fn seconds(v: &Value, wav: Option<&[u8]>) -> Option<f64> {
    if music::sample_of(v).is_some() {
        return music::sample_seconds(wav?).ok();
    }
    let ticks = v["ticksPerRow"].as_u64().unwrap_or(1) as f64;
    Some(music::row_count(v) as f64 * ticks / 60.0)
}

/// A picture card's picture: a sprite standing (or walking at `tick`), a background whole.
fn draw(ui: &Ui, images: &mut Images, st: &mut Carousel, p: &Project, c: &Card, rect: Rect, tick: Option<u64>) {
    let (proj, key, v, source) = match (&c.shelved, &c.asset) {
        (Some(i), _) => {
            let Some(v) = p.read_json(&i.path) else { return };
            let src = v["source"].as_str().unwrap_or("").to_owned();
            (p, format!("shelf:{}", i.id), v, src)
        }
        (None, Some(a)) => {
            let most = if a.kind == "sprite" || a.kind == "actor" { 2.0 } else { 1.0 };
            return paint_asset(ui, images, &mut |x| st.json(x), a, rect, tick, most);
        }
        _ => return,
    };
    if v["animations"].is_object() {
        let conv = images.picture(proj, &source, &v);
        let Ok(pic) = conv.as_ref() else { return };
        let Some((anim, set)) = card_pose(&v, tick.is_some()) else { return };
        if let Some((t, size)) = frame_of(ui, images, &key, &v, pic, &anim, &set, tick.unwrap_or(0)) {
            paint_fit(ui, &t, size, rect, 2.0);
        }
    } else if let Some((t, size)) = whole_of(ui, images, proj, &key, &source, &v) {
        paint_fit(ui, &t, size, rect, 1.0);
    }
}
