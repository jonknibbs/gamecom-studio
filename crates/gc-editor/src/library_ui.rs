//! The Library view (phase 23, milestone 3): the studio's library (`library.rs`) as cards
//! under their headings (Characters, Enemies, Objects, Collectables, Effects, Backgrounds,
//! Stamps, Scene templates), filtered by heading, by tag and by a search; a card plays its
//! animation while the pointer is on it. A card clicked opens the asset large beside the
//! cards, every animation playing in each of its facings, with its size, what it costs once
//! the game uses it, **Add to game** and, for a sprite, **Add and place** in the scene last
//! open (as an actor), and **Put on the shelf** (in the project, not in the game).

use std::collections::HashMap;

use egui::{Color32, Rect, RichText, Sense, TextureHandle, Ui, pos2, vec2};
use serde_json::Value;

use crate::images::{self, Images};
use crate::library::{self, Asset};
use crate::{assets, icons, theme};

/// What the view keeps between frames.
#[derive(Default)]
pub struct LibraryUi {
    pub search: String,
    /// The heading shown, or every heading.
    pub heading: Option<&'static str>,
    /// Only assets with this tag.
    pub tag: Option<String>,
    /// The asset shown large, by id.
    pub open: Option<String>,
    /// The library song or sound being heard, by key: its Play is a Stop.
    pub playing: Option<String>,
    /// The library's assets and their JSON, read once.
    all: Vec<Asset>,
    jsons: HashMap<String, Option<Value>>,
    /// The libraries' generation `all` was read at.
    read_at: Option<usize>,
}

/// What the view asks the window to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Add the asset to the game.
    Add(String),
    /// Add the sprite to the game and place it in the scene as an actor.
    Place(String),
    /// Hear a song or sound before it's added, or stop it.
    Audition(String),
    Stop,
    /// Choose My library's folder, or open it.
    ChooseFolder,
    OpenFolder,
    /// Copy the asset into the project, on the shelf.
    Shelve(String),
}

/// A card's size and its picture's.
const CARD: egui::Vec2 = vec2(112.0, 118.0);
const PICTURE: f32 = 88.0;
/// The width of the open asset's column.
const DETAIL: f32 = 420.0;

impl LibraryUi {
    fn load(&mut self) {
        let now = library::generation();
        if self.read_at != Some(now) {
            self.all = library::assets();
            self.jsons.clear();
            self.read_at = Some(now);
        }
    }

    fn json(&mut self, a: &Asset) -> Option<Value> {
        self.jsons.entry(a.id.clone()).or_insert_with(|| library::json(a)).clone()
    }

    /// The assets the heading, the tag and the search leave, in heading order.
    pub fn shown(&mut self) -> Vec<Asset> {
        self.load();
        let words: Vec<String> = self.search.split_whitespace().map(str::to_lowercase).collect();
        let mut out: Vec<Asset> = self
            .all
            .iter()
            .filter(|a| self.heading.is_none_or(|h| library::heading(a) == h))
            .filter(|a| self.tag.as_ref().is_none_or(|t| a.tags.contains(t)))
            .filter(|a| {
                let hay = format!("{} {} {}", a.name, library::heading(a), a.tags.join(" ")).to_lowercase();
                words.iter().all(|w| hay.contains(w.as_str()))
            })
            .cloned()
            .collect();
        out.sort_by_key(|a| library::HEADINGS.iter().position(|h| *h == library::heading(a)));
        out
    }

    /// The tags of the assets under the heading chosen, sorted.
    fn tags(&mut self) -> Vec<String> {
        self.load();
        let mut t: Vec<String> = self.all.iter().filter(|a| self.heading.is_none_or(|h| library::heading(a) == h)).flat_map(|a| a.tags.clone()).collect();
        t.sort();
        t.dedup();
        t
    }
}

/// The view. `place_in` is the scene a sprite would be placed in (its id and name), and
/// `banks` the image banks the game uses and has, from the last build.
pub fn show(ui: &mut Ui, images: &mut Images, st: &mut LibraryUi, place_in: Option<(&str, &str)>, banks: Option<(usize, usize)>) -> Option<Action> {
    let pal = theme::palette(ui);
    let mut act = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Library").size(theme::size::HEADING).family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
        ui.add_space(theme::space::M);
        ui.label(theme::icon(icons::SEARCH).color(pal.weak));
        let r = ui.add(egui::TextEdit::singleline(&mut st.search).hint_text("Search").desired_width(200.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, "Search the library"));
        // My library's folder, chosen here.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let dir = library::my_library_dir();
            if dir.is_some() && theme::quiet(ui, "Open folder").on_hover_text("Show My library's folder in Explorer").clicked() {
                act = Some(Action::OpenFolder);
            }
            let tip = "Choose the folder My library keeps its assets in: a synced or shared one works too";
            if theme::quiet(ui, "Choose folder...").on_hover_text(tip).clicked() {
                act = Some(Action::ChooseFolder);
            }
            let shown = dir.map_or("no folder chosen".to_owned(), |d| d.display().to_string());
            ui.add(egui::Label::new(RichText::new(format!("My library: {shown}")).size(theme::size::SMALL).color(pal.weak)).truncate());
        });
    });
    ui.add_space(theme::space::XS);
    let mut options: Vec<(Option<&'static str>, &str, &str)> = vec![(None, "All", "Everything in the library")];
    options.extend(library::HEADINGS.iter().map(|h| (Some(*h), *h, "")));
    if theme::segmented(ui, &mut st.heading, &options) {
        st.tag = None;
    }
    let tags = st.tags();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Tags").size(theme::size::SMALL).color(pal.weak));
        for t in tags {
            let on = st.tag.as_ref() == Some(&t);
            if ui.selectable_label(on, RichText::new(&t).size(theme::size::SMALL)).clicked() {
                st.tag = if on { None } else { Some(t) };
            }
        }
    });
    ui.separator();
    let shown = st.shown();
    let open = st.open.clone().and_then(|id| library::asset(&id));
    let height = ui.available_height();
    ui.horizontal_top(|ui| {
        let cards_w = (ui.available_width() - if open.is_some() { DETAIL + theme::space::L } else { 0.0 }).max(CARD.x);
        ui.allocate_ui_with_layout(vec2(cards_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("library-cards").auto_shrink(false).show(ui, |ui| cards(ui, images, st, &shown));
        });
        if let Some(a) = &open {
            ui.separator();
            ui.allocate_ui_with_layout(vec2(DETAIL, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("library-detail").auto_shrink(false).show(ui, |ui| {
                    act = detail(ui, images, st, a, place_in, banks);
                });
            });
        }
    });
    act
}

/// The cards, under their headings.
fn cards(ui: &mut Ui, images: &mut Images, st: &mut LibraryUi, shown: &[Asset]) {
    let pal = theme::palette(ui);
    if shown.is_empty() {
        if st.heading == Some("My library") && st.search.is_empty() {
            theme::empty_state(ui, icons::BOOKS, "My library is empty", "Right-click a sprite, background, song or sound in the sidebar and choose Save to My library: then every game of yours can use it.");
        } else {
            theme::empty_state(ui, icons::BOOKS, "Nothing matches", "Try other words, another tag or All.");
        }
        return;
    }
    for h in library::HEADINGS {
        let under: Vec<&Asset> = shown.iter().filter(|a| library::heading(a) == h).collect();
        if under.is_empty() {
            continue;
        }
        ui.add_space(theme::space::S);
        theme::group_label(ui, h);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::space::S, theme::space::S);
            for a in under {
                let on = st.open.as_deref() == Some(a.id.as_str());
                let (rect, r) = ui.allocate_exact_size(CARD, Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &a.name));
                let fill = if on { pal.selection } else if r.hovered() { pal.hover } else { pal.field };
                ui.painter().rect_filled(rect, theme::RADIUS, fill);
                let pic = Rect::from_min_size(rect.min + vec2((CARD.x - PICTURE) / 2.0, 6.0), vec2(PICTURE, PICTURE));
                ui.painter().rect_filled(pic, 2.0, images::shade(0));
                let tick = if r.hovered() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                    Some(ticks(ui))
                } else {
                    None
                };
                draw(ui, images, st, a, pic.shrink(4.0), tick, 4.0);
                let text = if on { pal.on_selection } else { pal.text };
                let font = egui::FontId::proportional(theme::size::SMALL + 1.0);
                ui.painter().text(pos2(rect.center().x, pic.bottom() + 12.0), egui::Align2::CENTER_CENTER, &a.name, font, text);
                if theme::hint(r, "Click to see it large, with what it costs and Add to game").clicked() {
                    st.open = if on { None } else { Some(a.id.clone()) };
                }
            }
        });
    }
}

/// Ticks of the console (60 a second) since the editor started, for animations.
pub(crate) fn ticks(ui: &Ui) -> u64 {
    (ui.input(|i| i.time) * 60.0) as u64
}

/// The open asset: large, what it is and costs, and its buttons.
fn detail(ui: &mut Ui, images: &mut Images, st: &mut LibraryUi, a: &Asset, place_in: Option<(&str, &str)>, banks: Option<(usize, usize)>) -> Option<Action> {
    let pal = theme::palette(ui);
    let mut act = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(&a.name).size(theme::size::HEADING).family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::icon_button(ui, icons::CLOSE, "Close").clicked() {
                st.open = None;
            }
        });
    });
    let mut kind = if a.mine { format!("My library · {}", kind_word(&a.kind)) } else { one(library::heading(a)).to_owned() };
    if !a.tags.is_empty() {
        kind = format!("{kind} · {}", a.tags.join(", "));
    }
    ui.label(RichText::new(kind).color(pal.weak));
    ui.add_space(theme::space::S);
    ui.horizontal(|ui| {
        if a.kind == "actor" {
            let label = place_in.map_or("Place in a scene".to_owned(), |(_, name)| format!("Place in {name}"));
            let r = ui.add_enabled(place_in.is_some(), theme::primary_button(ui, label));
            let r = r.on_hover_text("Put it in the scene, with what it uses (Undo takes it out)").on_disabled_hover_text("Open a scene first: then it's placed there");
            if r.clicked() {
                act = Some(Action::Place(a.id.clone()));
            }
            return;
        }
        // Stamps need no adding: painting with one copies it into the game.
        if a.kind == "stamps" {
            return;
        }
        if theme::primary_icon(ui, icons::PLUS, "Add to game").on_hover_text("Copy it into the game (Undo takes it out)").clicked() {
            act = Some(Action::Add(a.id.clone()));
        }
        if a.kind == "sprite" {
            let label = place_in.map_or("Add and place".to_owned(), |(_, name)| format!("Add and place in {name}"));
            let r = ui.add_enabled(place_in.is_some(), egui::Button::new(label));
            let r = r.on_hover_text("Add it and put it in the scene as an actor").on_disabled_hover_text("Open a scene first: then it's placed there");
            if r.clicked() {
                act = Some(Action::Place(a.id.clone()));
            }
        }
        if theme::icon_text(ui, icons::SHELF, "Put on the shelf").on_hover_text("Copy it into the project but not the game: it costs nothing until it's added").clicked() {
            act = Some(Action::Shelve(a.id.clone()));
        }
    });
    ui.add_space(theme::space::S);
    let Some(v) = st.json(a).or_else(|| (a.kind == "stamps").then(|| serde_json::json!({}))) else {
        theme::message(ui, theme::Tone::Error, format!("{} can't be read.", a.id));
        return act;
    };
    let tick = ticks(ui);
    match a.kind.as_str() {
        "actor" => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
            let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, images::shade(0));
            draw(ui, images, st, a, r.shrink(8.0), Some(tick), 4.0);
            let actor = &v["actor"];
            let moves = actor["movement"]["type"].as_str().unwrap_or("static");
            let scripts: Vec<&str> = actor["scripts"]
                .as_object()
                .map_or(vec![], |o| o.keys().map(String::as_str).collect())
                .into_iter()
                .map(|k| match k {
                    "interact" => "when talked to",
                    "hit" => "when hit",
                    "init" => "at the start",
                    "update" => "every tick",
                    "animationEnd" => "when an animation ends",
                    "stomped" => "when stomped",
                    k => k,
                })
                .collect();
            let mut lines = vec![format!("An actor: {}", if moves == "static" { "it stays where it's put".to_owned() } else { format!("it moves ({moves})") })];
            if !scripts.is_empty() {
                lines.push(format!("It does things {}.", scripts.join(", ")));
            }
            lines.push("It takes one of the scene's 15 actor slots.".into());
            facts(ui, &lines);
        }
        "script" => {
            let params: Vec<&str> = v["params"].as_array().map_or(vec![], |a| a.iter().filter_map(|x| x["name"].as_str()).collect());
            let events = v["script"].as_array().map_or(0, |a| a.len());
            let mut lines = vec![format!("A script any other script can call: {}.", count(events, "event"))];
            if !params.is_empty() {
                lines.push(format!("It's called with {}.", params.join(", ")));
            }
            facts(ui, &lines);
        }
        "music" | "sound" => {
            let wav = a.files.iter().find(|(f, _)| f.ends_with(".wav")).and_then(|(f, _)| library::bytes(a, f));
            let length = crate::picker::seconds(&v, wav.as_deref()).map_or("?".to_owned(), |s| format!("{}:{:02}", s as u64 / 60, s as u64 % 60));
            let what = if a.kind == "music" { "Music" } else { "A sound effect" };
            facts(ui, &[format!("{what}, {length} once through"), "Music and sounds are built only when something plays them.".into()]);
            if st.playing.as_deref() == Some(a.id.as_str()) {
                if theme::icon_text(ui, icons::STOP, "Stop").clicked() {
                    act = Some(Action::Stop);
                }
            } else if theme::icon_text(ui, icons::PLAY, "Play").on_hover_text("Hear it as the game will, before it's added").clicked() {
                act = Some(Action::Audition(a.id.clone()));
            }
        }
        "sprite" => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
            let Some(pic) = picture(images, a, &v) else { return act };
            let pic = pens(&pic);
            let anims = v["animations"].as_object().cloned().unwrap_or_default();
            let (fw, fh, frames) = sprite_size(&v, pic);
            let bytes = assets::sprite_cost(&v, &pic.pens, pic.frame);
            facts(ui, &[
                format!("{fw}x{fh}, {} in {}", count(frames, "frame"), count(anims.len(), "animation")),
                format!("About {bytes} bytes of ROM once an actor uses it; nothing before."),
            ]);
            for (name, an) in &anims {
                ui.add_space(theme::space::S);
                theme::group_label(ui, name);
                ui.horizontal_wrapped(|ui| {
                    for set in an["facings"].as_object().into_iter().flat_map(|o| o.keys()) {
                        ui.vertical(|ui| {
                            let z = if fw.max(fh) > 16 { 3.0 } else { 4.0 };
                            let (r, _) = ui.allocate_exact_size(vec2(fw as f32 * z + 8.0, fh as f32 * z + 8.0), Sense::hover());
                            ui.painter().rect_filled(r, 2.0, images::shade(0));
                            if let Some((t, size)) = sprite_frame(ui, images, a, &v, pic, name, set, tick) {
                                paint_fit(ui, &t, size, r.shrink(4.0), z);
                            }
                            ui.label(RichText::new(set).size(theme::size::SMALL).color(pal.weak));
                        });
                    }
                });
            }
        }
        "background" | "scene" => {
            let (bg, bv) = if a.kind == "scene" {
                match need_of(a, "background", v["background"].as_str(), &mut |x| st.json(x)) {
                    Some(b) => {
                        let bv = st.json(&b);
                        (b, bv)
                    }
                    None => return act,
                }
            } else {
                (a.clone(), Some(v.clone()))
            };
            let Some(bv) = bv else { return act };
            let Some(pic) = picture(images, &bg, &bv) else { return act };
            let (w, h) = (pens(&pic).pens.w, pens(&pic).pens.h);
            // The largest whole scale that fits, so every pixel is the same size.
            let fit = ui.available_width() / w as f32;
            let z = if fit >= 1.0 { fit.floor() } else { fit };
            let (r, _) = ui.allocate_exact_size(vec2(w as f32 * z, h as f32 * z), Sense::hover());
            draw(ui, images, st, a, r, None, z);
            if a.kind == "scene" {
                walls(ui, &v, r);
                let actors = v["actors"].as_object().map_or(0, |o| o.len());
                let mut lines = vec![format!("A {} scene, {w}x{h}, its walls painted (shown red; lines are one-way, H ladders).", v["type"].as_str().unwrap_or("topdown"))];
                if actors > 0 {
                    lines.push(format!("{}, with their scripts.", count(actors, "actor")));
                }
                facts(ui, &lines);
            } else {
                let screens = (w.div_ceil(200), h.div_ceil(160));
                facts(ui, &[
                    format!("{w}x{h}, {} across and {} down", count(screens.0, "screen"), screens.1),
                    format!("About {} bytes of image banks once a scene uses it; nothing before.", w * h / 4),
                ]);
            }
        }
        "stamps" => {
            let paths = library::pictures(a);
            facts(ui, &[
                count(paths.len(), "stamp"),
                "Paint with them in a background: open one under Backgrounds, then choose the Stamp tool (T), Pattern fill (P) or, for a path or water, the Terrain brush (T again).".into(),
                "A stamp comes into the game the first time you paint with it. They're drawn into the background, so they cost nothing of their own.".into(),
            ]);
            ui.horizontal_wrapped(|ui| {
                for path in &paths {
                    let (r, _) = ui.allocate_exact_size(vec2(8.0 * 4.0 + 4.0, 8.0 * 4.0 + 4.0), Sense::hover());
                    if let Some((t, size)) = whole(ui, images, a, path, &v) {
                        paint_fit(ui, &t, size, r.shrink(2.0), 4.0);
                    }
                }
            });
        }
        _ => {}
    }
    // What comes with it, and the variables it asks about.
    let brings: Vec<String> = a.needs.iter().filter_map(|n| library::asset(n)).map(|n| n.name).collect();
    if !brings.is_empty() {
        facts(ui, &[format!("It brings: {}.", brings.join(", "))]);
    }
    let vars: Vec<String> = library::variables_of(&a.id).into_iter().map(|v| v.name).collect();
    if !vars.is_empty() {
        let mut vars = vars;
        vars.dedup();
        facts(ui, &[format!("It uses {}: your game's own, or new ones (you choose as it's added).", vars.join(", "))]);
    }
    ui.add_space(theme::space::S);
    let budget = match banks {
        Some((used, limit)) if !matches!(a.kind.as_str(), "music" | "sound") => format!(" The game uses {used} of its {limit} image banks."),
        _ => String::new(),
    };
    if a.kind != "stamps" {
        ui.label(RichText::new(format!("Adding it changes nothing in the cart until something uses it.{budget}")).size(theme::size::SMALL).color(pal.weak));
    }
    act
}

/// What an asset of a kind is called.
fn kind_word(kind: &str) -> &str {
    match kind {
        "sprite" => "Sprite",
        "background" => "Background",
        "music" => "Music",
        "sound" => "Sound effect",
        "script" => "Script",
        "actor" => "Actor",
        "scene" => "Scene",
        "stamps" => "Stamp set",
        k => k,
    }
}

/// What one of a heading's assets is called.
fn one(heading: &str) -> &str {
    match heading {
        "Characters" => "Character",
        "Enemies" => "Enemy",
        "Objects" => "Object",
        "Collectables" => "Collectable",
        "Effects" => "Effect",
        "Backgrounds" => "Background",
        "Stamps" => "Stamp set",
        "Scene templates" => "Scene template",
        "Actors" => "Actor",
        h => h,
    }
}

/// Lines of facts, small.
fn facts(ui: &mut Ui, lines: &[String]) {
    for l in lines {
        ui.label(RichText::new(l).size(theme::size::SMALL));
    }
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// A sprite's largest frame and its number of frames (each listed one).
fn sprite_size(v: &Value, pic: &images::Picture) -> (usize, usize, usize) {
    let (mut w, mut h, mut n) = (1, 1, 0);
    for a in v["animations"].as_object().into_iter().flat_map(|o| o.values()) {
        for set in a["facings"].as_object().into_iter().flat_map(|o| o.values()) {
            for f in set.as_array().into_iter().flatten() {
                let r = images::frame_rect(f, pic);
                (w, h, n) = (w.max(r.2), h.max(r.3), n + 1);
            }
        }
    }
    (w, h, n)
}

/// An asset's first picture, as pens (None if it can't be made).
fn picture(images: &mut Images, a: &Asset, v: &Value) -> Option<images::Converted> {
    let path = library::pictures(a).into_iter().next()?;
    Some(images.picture(&library::project_of(a), &path, v)).filter(|p| p.is_ok())
}

/// A picture `picture` made.
fn pens(c: &images::Converted) -> &images::Picture {
    c.as_ref().as_ref().expect("picture() keeps only pictures made")
}

/// A whole picture of the library (a background, a stamp) as a texture, and its size.
fn whole(ui: &Ui, images: &mut Images, a: &Asset, path: &str, v: &Value) -> Option<(TextureHandle, [usize; 2])> {
    whole_of(ui, images, &library::project_of(a), if a.mine { "mine" } else { "library" }, path, v)
}

/// A whole picture of project `p` as a texture keyed by `key` and its path, and its size.
pub(crate) fn whole_of(ui: &Ui, images: &mut Images, p: &crate::project::Project, key: &str, path: &str, v: &Value) -> Option<(TextureHandle, [usize; 2])> {
    let pic = images.picture(p, path, v);
    let pic = pic.as_ref().as_ref().ok()?;
    let (w, h) = (pic.pens.w, pic.pens.h);
    // The picture is made again when its file changes: its place says which one it is.
    let version = pic as *const images::Picture as usize;
    let t = images.texture(ui.ctx(), &format!("{key}:{path}"), version, || images::color_image(&pic.pens, (0, 0, w, h), false, false));
    Some((t, [w, h]))
}

/// The frame of a sprite's animation `anim` in facing `set`, `tick` ticks in.
#[allow(clippy::too_many_arguments)]
fn sprite_frame(ui: &Ui, images: &mut Images, a: &Asset, v: &Value, pic: &images::Picture, anim: &str, set: &str, tick: u64) -> Option<(TextureHandle, [usize; 2])> {
    frame_of(ui, images, &format!("library:{}", a.id), v, pic, anim, set, tick)
}

/// The frame of sprite `v`'s animation `anim` in facing `set`, `tick` ticks in, as a texture
/// keyed by `key`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn frame_of(ui: &Ui, images: &mut Images, key: &str, v: &Value, pic: &images::Picture, anim: &str, set: &str, tick: u64) -> Option<(TextureHandle, [usize; 2])> {
    let an = &v["animations"][anim];
    let frames = an["facings"][set].as_array().filter(|f| !f.is_empty())?;
    let durations: Vec<u8> = frames.iter().map(|f| f["duration"].as_u64().unwrap_or(1).clamp(1, 255) as u8).collect();
    let i = assets::frame_at(&durations, an["loop"].as_str().unwrap_or("loop"), tick);
    let rc = images::frame_rect(&frames[i], pic);
    let version = pic as *const images::Picture as usize;
    let t = images.texture(ui.ctx(), &format!("{key}:{anim}:{set}:{i}"), version, || images::color_image(&pic.pens, rc, false, true));
    Some((t, [rc.2, rc.3]))
}

/// The animation and facing a card shows: standing (`idle`, else the first), or moving
/// (`walk`, else the same) while the pointer is on it; facing down where it can.
pub(crate) fn card_pose(v: &Value, moving: bool) -> Option<(String, String)> {
    let anims = v["animations"].as_object()?;
    let pick = |n: &str| anims.contains_key(n).then(|| n.to_owned());
    let name = (if moving { pick("walk") } else { None }).or_else(|| pick("idle")).or_else(|| anims.keys().next().cloned())?;
    let sets = anims[&name]["facings"].as_object()?;
    let set = ["down", "all", "side", "left", "up"].into_iter().find(|s| sets.contains_key(*s)).map(str::to_owned).or_else(|| sets.keys().next().cloned())?;
    Some((name, set))
}

/// An asset's picture fitted in `rect`, at most `most` times its size: a sprite's frame
/// (playing at `tick`, else standing), a background, a scene's background, or a stamp set's
/// first stamps.
fn draw(ui: &Ui, images: &mut Images, st: &mut LibraryUi, a: &Asset, rect: Rect, tick: Option<u64>, most: f32) {
    paint_asset(ui, images, &mut |x| st.json(x), a, rect, tick, most);
}

/// What an asset needs of a kind: the one whose file has id `id` if it says, else the first.
pub(crate) fn need_of(a: &Asset, kind: &str, id: Option<&str>, json: &mut dyn FnMut(&Asset) -> Option<Value>) -> Option<Asset> {
    let all: Vec<Asset> = a.needs.iter().filter_map(|n| library::asset(n)).filter(|n| n.kind == kind).collect();
    all.iter().find(|n| id.is_some() && json(n).is_some_and(|v| v["id"].as_str() == id)).or(all.first()).cloned()
}

/// `paint_asset` for callers that keep their own JSON (`json` reads an asset's, cached): a
/// sprite's frame, a background, a scene's background with its actors standing on it, an
/// actor's sprite, a stamp set's first stamps, a note or a script's glyph.
pub(crate) fn paint_asset(ui: &Ui, images: &mut Images, json: &mut dyn FnMut(&Asset) -> Option<Value>, a: &Asset, rect: Rect, tick: Option<u64>, most: f32) {
    match a.kind.as_str() {
        "script" => {
            let font = egui::FontId::new(rect.height() * 0.5, egui::FontFamily::Name(theme::ICONS.into()));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icons::SCRIPT, font, images::shade(3));
        }
        "actor" => {
            let Some(v) = json(a) else { return };
            if let Some(sprite) = need_of(a, "sprite", v["actor"]["sprite"].as_str(), json) {
                paint_asset(ui, images, json, &sprite, rect, tick, most);
            }
        }
        "music" | "sound" => {
            let glyph = if a.kind == "music" { icons::MUSIC } else { icons::SPEAKER };
            let font = egui::FontId::new(rect.height() * 0.5, egui::FontFamily::Name(theme::ICONS.into()));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, glyph, font, images::shade(3));
        }
        "sprite" => {
            let Some(v) = json(a) else { return };
            let Some(pic) = picture(images, a, &v) else { return };
            let pic = pens(&pic);
            let Some((anim, set)) = card_pose(&v, tick.is_some()) else { return };
            if let Some((t, size)) = sprite_frame(ui, images, a, &v, pic, &anim, &set, tick.unwrap_or(0)) {
                paint_fit(ui, &t, size, rect, most);
            }
        }
        "background" | "scene" => {
            let scene = if a.kind == "scene" { json(a) } else { None };
            let bg = match &scene {
                Some(sv) => need_of(a, "background", sv["background"].as_str(), json),
                None => Some(a.clone()),
            };
            let Some(bg) = bg else { return };
            let Some(v) = json(&bg) else { return };
            let Some(path) = library::pictures(&bg).into_iter().next() else { return };
            let Some((t, size)) = whole(ui, images, &bg, &path, &v) else { return };
            let at = paint_fit(ui, &t, size, rect, most);
            // A scene's actors, standing where they are.
            let z = at.width() / size[0].max(1) as f32;
            for actor in scene.iter().flat_map(|sv| sv["actors"].as_object().into_iter().flatten().map(|(_, x)| x.clone()).collect::<Vec<_>>()) {
                let Some(sprite) = need_of(a, "sprite", actor["sprite"].as_str(), json) else { continue };
                let Some(sv) = json(&sprite) else { continue };
                let Some(pic) = picture(images, &sprite, &sv) else { continue };
                let Some((anim, set)) = card_pose(&sv, false) else { continue };
                if let Some((t, [w, h])) = sprite_frame(ui, images, &sprite, &sv, pens(&pic), &anim, &set, 0) {
                    let (x, y) = (actor["x"].as_f64().unwrap_or(0.0) as f32, actor["y"].as_f64().unwrap_or(0.0) as f32);
                    let r = Rect::from_min_size(at.min + vec2((x - w as f32 / 2.0) * z, (y - h as f32) * z), vec2(w as f32 * z, h as f32 * z));
                    ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
        }
        "stamps" => {
            let paths = library::pictures(a);
            let cell = rect.width().min(rect.height()) / 3.0;
            for (i, path) in paths.iter().take(9).enumerate() {
                let at = Rect::from_min_size(rect.min + vec2((i % 3) as f32 * cell, (i / 3) as f32 * cell), vec2(cell, cell));
                if let Some((t, size)) = whole(ui, images, a, path, &serde_json::json!({})) {
                    paint_fit(ui, &t, size, at.shrink(1.0), most);
                }
            }
        }
        _ => {}
    }
}

/// A texture centred in `rect` at the largest whole scale that fits (up to `most`), or
/// smaller than its size when even that doesn't.
pub(crate) fn paint_fit(ui: &Ui, t: &TextureHandle, size: [usize; 2], rect: Rect, most: f32) -> Rect {
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fit = (rect.width() / w).min(rect.height() / h);
    let z = if fit >= 1.0 { fit.floor().min(most) } else { fit };
    let at = Rect::from_center_size(rect.center(), vec2(w * z, h * z));
    ui.painter().image(t.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    at
}

/// A scene template's walls over its picture (drawn in `r`): solid cells
/// shaded red, one-way cells a line on top, ladders an H. The cells fill its width.
fn walls(ui: &Ui, scene: &Value, r: Rect) {
    let rows: Vec<&str> = scene["collision"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let across = rows.first().map_or(0, |s| s.chars().count());
    if across == 0 {
        return;
    }
    let cell = r.width() / across as f32;
    let red = Color32::from_rgba_unmultiplied(220, 40, 40, 110);
    let stroke = egui::Stroke::new(1.5, Color32::from_rgb(220, 40, 40));
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let at = Rect::from_min_size(r.min + vec2(x as f32 * cell, y as f32 * cell), vec2(cell, cell));
            match c {
                '#' => {
                    ui.painter().rect_filled(at, 0.0, red);
                }
                '-' => {
                    ui.painter().line_segment([at.left_top(), at.right_top()], stroke);
                }
                'H' => {
                    let font = egui::FontId::proportional(cell.max(6.0));
                    ui.painter().text(at.center(), egui::Align2::CENTER_CENTER, "H", font, stroke.color);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(st: &mut LibraryUi) -> Vec<String> {
        st.shown().into_iter().map(|a| a.id).collect()
    }

    /// The heading, a tag and the search each narrow the cards, and together.
    #[test]
    fn the_filters_narrow_the_cards() {
        let mut st = LibraryUi::default();
        let all = ids(&mut st);
        assert!(all.len() >= 50, "{}", all.len());
        st.heading = Some("Enemies");
        let enemies = ids(&mut st);
        assert!(enemies.contains(&"sprites/enemies/slime".to_owned()) && enemies.iter().all(|i| i.starts_with("sprites/enemies/")), "{enemies:?}");
        st.heading = None;
        st.search = "slime".into();
        let slimes = ids(&mut st);
        assert!(slimes.contains(&"sprites/enemies/slime".to_owned()) && slimes.contains(&"actors/patrolling_slime".to_owned()) && slimes.len() == 2, "{slimes:?}");
        st.search = "cave".into();
        let caves = ids(&mut st);
        assert!(caves.contains(&"backgrounds/cave".to_owned()) && caves.contains(&"scenes/cave".to_owned()), "{caves:?}");
        st.search.clear();
        st.tag = Some("platformer".into());
        let tagged = ids(&mut st);
        assert!(!tagged.is_empty() && tagged.len() < all.len());
        assert!(tagged.iter().all(|i| library::asset(i).unwrap().tags.contains(&"platformer".to_owned())));
    }

    /// Cards come in the order of their headings.
    #[test]
    fn cards_are_in_heading_order() {
        let mut st = LibraryUi::default();
        let order: Vec<usize> = st.shown().iter().map(|a| library::HEADINGS.iter().position(|h| *h == library::heading(a)).unwrap()).collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]));
        assert!(order.first().is_some_and(|&h| h <= 1), "My library's heading, or the first of the studio's");
        assert_eq!(order.last(), Some(&(library::HEADINGS.len() - 1)));
    }

    /// A card stands still, and walks while pointed at, facing down where it can.
    #[test]
    fn a_card_walks_when_pointed_at() {
        let hero = library::json(&library::asset("sprites/characters/hero").unwrap()).unwrap();
        assert_eq!(card_pose(&hero, false), Some(("idle".into(), "down".into())));
        assert_eq!(card_pose(&hero, true), Some(("walk".into(), "down".into())));
        let coin = library::json(&library::asset("sprites/collectables/coin").unwrap()).unwrap();
        let (_, set) = card_pose(&coin, true).unwrap();
        assert_eq!(set, "all");
    }
}
