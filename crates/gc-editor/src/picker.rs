//! The libraries' cards in a New dialog (phase 23): under the form of each sidebar kind's +
//! (New scene, script, music, sound, sprite, background) and in Place an actor, a grid of
//! My library's assets of that kind, then the studio's. A picture's card plays its walk while
//! the pointer is on it, its name under it; a song's or sound's gives its name, its length
//! and Play; a script's its name and what it brings. A card clicked is added to the game and
//! opened (an actor placed in the scene open); `app/sidebar.rs` (`picked_in_new`) does it.

use std::collections::HashMap;

use egui::{Rect, RichText, Sense, Ui, vec2};
use serde_json::Value;

use crate::images::Images;
use crate::library::{self, Asset};
use crate::library_ui::{paint_asset, ticks};
use crate::{icons, music, theme};

/// What a card asks the window to do, by the asset's key.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Add it to the game and open it (an actor: place it in the scene open).
    Add(String),
    /// Copy it into the project, on the shelf.
    Shelve(String),
    /// Hear a song or sound before it's added.
    Audition(String),
    Stop,
    /// Place an actor's ready-made kit (by name) in the scene open.
    Kit(String),
    /// Place a library character (a sprite's key) in the scene open, saying Hello!.
    Character(String),
}

/// What the grids keep between frames: the library's JSON, read once.
#[derive(Default)]
pub struct Picker {
    jsons: HashMap<String, Option<Value>>,
    read_at: usize,
    /// Names left out of the next grids: Place an actor's ready-made kits, which the
    /// library's actors of the same name would only repeat.
    pub skip: Vec<String>,
}

impl Picker {
    fn json(&mut self, a: &Asset) -> Option<Value> {
        if self.read_at != library::generation() {
            self.jsons.clear();
            self.read_at = library::generation();
        }
        self.jsons.entry(a.id.clone()).or_insert_with(|| library::json(a)).clone()
    }
}

/// The library's kind for a folder of the project.
fn library_kind(folder: &str) -> Option<&'static str> {
    match folder {
        "sprites" => Some("sprite"),
        "backgrounds" => Some("background"),
        "music" => Some("music"),
        "sounds" => Some("sound"),
        "scripts" => Some("script"),
        "scenes" => Some("scene"),
        "actors" => Some("actor"),
        "characters" => Some("sprite"),
        _ => None,
    }
}

/// The libraries' assets for `folder`: My library's first, then the studio's.
fn cards(folder: &str) -> Vec<Asset> {
    let Some(kind) = library_kind(folder) else { return vec![] };
    let mut all: Vec<Asset> = library::assets().into_iter().filter(|a| a.kind == kind && (folder != "characters" || (a.category.as_deref() == Some("character") && !a.tags.iter().any(|t| t == "player")))).collect();
    all.sort_by_key(|a| !a.mine);
    all
}

/// The accessible name of a card: its name and which library it's in.
pub fn card_label(a: &Asset) -> String {
    if a.mine { format!("{}, in My library", a.name) } else { format!("{}, in the library", a.name) }
}

/// A card's size for `folder`.
fn card_size(folder: &str) -> egui::Vec2 {
    match folder {
        "music" | "sounds" | "scripts" => vec2(150.0, 44.0),
        "scenes" => vec2(88.0, 86.0),
        "actors" | "characters" => vec2(250.0, 44.0),
        _ => vec2(64.0, 80.0),
    }
}

/// The cards for `folder`, wrapped in rows: what a card clicked asked for. None when the
/// libraries have none of that kind.
pub fn grid(ui: &mut Ui, images: &mut Images, st: &mut Picker, folder: &str, playing: Option<&str>) -> Option<Option<Action>> {
    let all: Vec<Asset> = cards(folder).into_iter().filter(|a| a.mine || !st.skip.contains(&a.name)).collect();
    if all.is_empty() {
        return None;
    }
    let mut act = None;
    egui::ScrollArea::vertical().id_salt(("library-grid", folder)).max_height(260.0).min_scrolled_height(200.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::space::XS, theme::space::XS);
            for a in &all {
                if let Some(x) = card(ui, images, st, a, folder, playing)
                    && act.is_none()
                {
                    act = Some(x);
                }
            }
        });
    });
    Some(act)
}

/// One card: what it asks for.
fn card(ui: &mut Ui, images: &mut Images, st: &mut Picker, a: &Asset, folder: &str, playing: Option<&str>) -> Option<Action> {
    let pal = theme::palette(ui);
    let mut act = None;
    let size = card_size(folder);
    let actors = matches!(folder, "actors" | "characters");
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let label = card_label(a);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    ui.painter().rect_filled(rect, theme::RADIUS, if r.hovered() { pal.hover } else { pal.field });
    let small = egui::FontId::proportional(theme::size::SMALL);
    match folder {
        "music" | "sounds" => act = song_card(ui, st, a, rect, playing),
        "scripts" => {
            let glyph = egui::FontId::new(20.0, egui::FontFamily::Name(theme::ICONS.into()));
            ui.painter().text(rect.left_center() + vec2(18.0, 0.0), egui::Align2::CENTER_CENTER, icons::SCRIPT, glyph, pal.weak);
            let font = egui::FontId::proportional(theme::size::SMALL + 1.0);
            let name = fit(ui, &a.name, rect.width() - 48.0, &font);
            ui.painter().text(rect.left_top() + vec2(36.0, 6.0), egui::Align2::LEFT_TOP, name, font, pal.text);
            let line = if a.needs.is_empty() { "Script".to_owned() } else { format!("Script, and {} more", a.needs.len()) };
            ui.painter().text(rect.left_top() + vec2(36.0, 24.0), egui::Align2::LEFT_TOP, line, small, pal.weak);
        }
        "actors" | "characters" => {
            // A row: the picture, its whole name and what it does.
            let pic = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(36.0, 36.0));
            ui.painter().rect_filled(pic, 2.0, crate::images::shade(0));
            let tick = r.hovered().then(|| {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                ticks(ui)
            });
            paint_asset(ui, images, &mut |x| st.json(x), a, pic.shrink(2.0), tick, 2.0);
            let semibold = egui::FontId::new(theme::size::BODY, egui::FontFamily::Name(theme::SEMIBOLD.into()));
            let left = rect.left_top() + vec2(48.0, 4.0);
            ui.painter().text(left, egui::Align2::LEFT_TOP, fit(ui, &a.name, rect.width() - 52.0, &semibold), semibold, pal.text);
            let line = what_it_does(a, folder);
            ui.painter().text(left + vec2(0.0, 19.0), egui::Align2::LEFT_TOP, fit(ui, &line, rect.width() - 52.0, &small), small.clone(), pal.weak);
        }
        _ => {
            // The picture, its name under it.
            let area = Rect::from_min_size(rect.min, vec2(size.x, size.y - 16.0));
            let pic = Rect::from_center_size(area.center(), area.size() - vec2(8.0, 8.0));
            ui.painter().rect_filled(pic, 2.0, crate::images::shade(0));
            let tick = r.hovered().then(|| {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                ticks(ui)
            });
            let most = if matches!(a.kind.as_str(), "sprite" | "actor") { 2.0 } else { 1.0 };
            paint_asset(ui, images, &mut |x| st.json(x), a, pic.shrink(2.0), tick, most);
            let name = fit(ui, &a.name, size.x - 4.0, &small);
            ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, name, small, pal.text);
        }
    }
    let todo = if actors { "Click to place it in the scene open" } else { "Click to add it to the game and open it" };
    let r = if actors {
        theme::hint(r, todo).on_hover_text(format!("{}: {} {todo}.", a.name, what_it_does(a, folder)))
    } else {
        theme::hint(r, todo).on_hover_text(format!("{}: {}. {todo}", a.name, if a.mine { "in My library" } else { "in the library" }))
    };
    let chosen = || if folder == "characters" { Action::Character(a.id.clone()) } else { Action::Add(a.id.clone()) };
    if r.clicked() && act.is_none() {
        act = Some(chosen());
    }
    r.context_menu(|ui| {
        if ui.button(if actors { "Place in the scene" } else { "Add to game" }).clicked() {
            act = Some(chosen());
        }
        if !actors && ui.button("Put on the shelf").on_hover_text("Copy it into the project but not the game").clicked() {
            act = Some(Action::Shelve(a.id.clone()));
        }
    });
    act
}

/// The line under an actor's or a character's name: what it does.
fn what_it_does(a: &Asset, folder: &str) -> String {
    match (&a.about, folder) {
        (Some(about), _) => about.clone(),
        (None, "characters") => "Talks: says Hello!".to_owned(),
        (None, _) => if a.mine { "From My library, with its scripts.".to_owned() } else { "With its sprite and scripts.".to_owned() },
    }
}

/// A song's or sound's card: its name, its length and Play (or Stop while it plays).
fn song_card(ui: &mut Ui, st: &mut Picker, a: &Asset, rect: Rect, playing: Option<&str>) -> Option<Action> {
    let pal = theme::palette(ui);
    let v = st.json(a).unwrap_or(Value::Null);
    let wav = a.files.iter().find(|(f, _)| f.ends_with(".wav")).and_then(|(f, _)| library::bytes(a, f));
    let left = rect.left_top() + vec2(36.0, 6.0);
    let font = egui::FontId::proportional(theme::size::SMALL + 1.0);
    let name = fit(ui, &a.name, rect.width() - 48.0, &font);
    ui.painter().text(left, egui::Align2::LEFT_TOP, name, font, pal.text);
    let length = seconds(&v, wav.as_deref()).map_or("?".to_owned(), |s| format!("{}:{:02}", s as u64 / 60, s as u64 % 60));
    ui.painter().text(left + vec2(0.0, 18.0), egui::Align2::LEFT_TOP, length, egui::FontId::proportional(theme::size::SMALL), pal.weak);
    let on = playing == Some(a.id.as_str());
    let button = Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(26.0, 26.0));
    let (glyph, what) = if on { (icons::STOP, "Stop") } else { (icons::PLAY, "Play") };
    let r = ui.put(button, egui::Button::new(RichText::new(glyph).family(egui::FontFamily::Name(theme::ICONS.into()))));
    let r = r.on_hover_text(format!("{what} {}", a.name));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{what} {}", a.name)));
    r.clicked().then(|| if on { Action::Stop } else { Action::Audition(a.id.clone()) })
}

/// `text` cut with "…" to fit in `width` pixels.
pub fn fit(ui: &Ui, text: &str, width: f32, font: &egui::FontId) -> String {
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
