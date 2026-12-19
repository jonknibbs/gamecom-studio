//! The Sprites and Backgrounds views: the picture as its file has it and as the cart will show
//! it, import settings, and for a sprite its animations, a timeline of frames, a preview at
//! true speed, and the picture to pick frames from.

use std::sync::Arc;

use egui::{Align2, Color32, ComboBox, DragValue, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui, pos2, vec2};
use serde_json::{Map, Value};

use crate::assets::{self, Kind, Layout};
use crate::history::History;
use crate::images::{Images, Picture, color_image};
use crate::import_ui::{Request, Target};
use crate::project::Project;
use crate::script_ui::{self, ScriptUi};

mod background;
mod timeline;
mod walking;
pub use background::{BackgroundUi, background};
use timeline::timeline;
use walking::walking;

pub const SHADES: [&str; 4] = ["Lightest (pen 0)", "Light (pen 1)", "Dark (pen 2)", "Darkest (pen 3)"];
/// Behind see-through pixels.
const BACKDROP: Color32 = Color32::from_rgb(0x3a, 0x40, 0x48);

fn uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

fn version(p: &Project, path: &str) -> usize {
    p.files.get(path).map_or(0, |d| Arc::as_ptr(d) as usize)
}

/// A picture's pens as a texture (pen 0 see-through if `transparent`).
fn pens_texture(ui: &Ui, images: &mut Images, p: &Project, owner: &Value, pic: &Picture, transparent: bool) -> TextureHandle {
    let path = owner["source"].as_str().unwrap_or("");
    let key = format!("pens:{path}:{}:{transparent}", owner["import"]);
    images.texture(ui.ctx(), &key, version(p, path), || color_image(&pic.pens, (0, 0, pic.pens.w, pic.pens.h), false, transparent))
}

/// A frame of a sprite as a texture (the same key the scene view uses), and its rectangle.
fn frame_texture(ui: &Ui, images: &mut Images, p: &Project, s: &Value, pic: &Picture, frame: &Value, mirror: bool) -> (TextureHandle, (usize, usize, usize, usize)) {
    let path = s["source"].as_str().unwrap_or("");
    let r = crate::images::frame_rect(frame, pic);
    let key = format!("frame:{path}:{r:?}:{mirror}:{}", s["import"]);
    (images.texture(ui.ctx(), &key, version(p, path), || color_image(&pic.pens, r, mirror, true)), r)
}

fn origin(f: &Value) -> (i64, i64) {
    (f["origin"]["x"].as_i64().unwrap_or(0), f["origin"]["y"].as_i64().unwrap_or(0))
}

fn drag_num(ui: &mut Ui, label: &str, v: i64, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
    let mut x = v;
    let l = ui.label(label).id;
    ui.add(DragValue::new(&mut x).range(range)).labelled_by(l).changed().then_some(x)
}

/// Pick a file, read it: (its name, its bytes).
pub fn pick_file(title: &str, exts: &[&str]) -> Option<Result<(String, Vec<u8>), String>> {
    let path = rfd::FileDialog::new().set_title(title).add_filter("Pictures", exts).pick_file()?;
    let name = path.file_name().map_or("picture".into(), |n| n.to_string_lossy().into_owned());
    Some(std::fs::read(&path).map(|d| (name, d)).map_err(|e| format!("Couldn't read {}: {e}", path.display())))
}

fn exts(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Sprite => &["png", "aseprite", "ase"],
        Kind::Background => &["png"],
    }
}

/// The name field, Replace picture..., opening it in another program, and the import
/// settings of a sprite or a background. A request to open the import window goes in
/// `open`, and one to open the picture elsewhere in `outside`.
#[allow(clippy::too_many_arguments)]
fn common(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, kind: Kind, v: &Value, problem: &mut Option<String>, open: &mut Option<Request>, outside: &mut bool) {
    let id = v["id"].as_str().unwrap_or("").to_owned();
    let title = match kind {
        Kind::Sprite => "Sprite",
        Kind::Background => "Background",
    };
    // A layered background's pictures are its layers': the Layers section replaces, adjusts
    // and opens the chosen one.
    let layered = kind == Kind::Background && crate::layers::is_layered(v);
    crate::theme::section(ui, title, true, |ui| {
        let mut name = v["name"].as_str().unwrap_or("").to_owned();
        let nr = crate::theme::row(ui, "Name", |ui| ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
        crate::keys::rename_target(&nr, 0);
        if nr.changed() {
            h.apply(assets::update(p, kind, &id, |v| v["name"] = name.clone().into()), Some(&format!("asset:{id}:name")));
        }
        if layered {
            ui.weak(format!("Its layers, flattened into {} each time they change.", v["source"].as_str().unwrap_or("?")));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("Picture: {}", v["source"].as_str().unwrap_or("?")));
            let hint = match kind {
                Kind::Sprite => "Pick a new version of the picture; the frames and settings stay",
                Kind::Background => "Pick a new picture; you can crop and adjust it before it replaces this one",
            };
            if ui.button("Replace picture...").on_hover_text(hint).clicked()
                && let Some(file) = pick_file("A new picture", exts(kind))
            {
                match (kind, file) {
                    (Kind::Background, Ok(f)) => *open = Some(Request { kind, target: Target::Replace(id.clone()), file: Some(f) }),
                    (_, file) => match file.and_then(|(name, data)| assets::replace_source(p, kind, &id, &name, &data)) {
                        Ok(np) => {
                            h.apply(np, None);
                            *problem = None;
                        }
                        Err(e) => *problem = Some(e),
                    },
                }
            }
        });
        let source = v["source"].as_str().unwrap_or("");
        ui.horizontal_wrapped(|ui| {
            if assets::is_aseprite(source) {
                if ui.button("Open in Aseprite").on_hover_text("Draw it in Aseprite: it reloads here each time Aseprite saves it").clicked() {
                    *outside = true;
                }
                if kind == Kind::Sprite
                    && ui
                        .button("Make it a studio sprite")
                        .on_hover_text("Draw it here from now on: its frames go into a PNG the editor lays out, and the animations stay. The Aseprite file is kept, unused")
                        .clicked()
                {
                    match crate::sprites::from_aseprite(p, &id) {
                        Ok(np) => {
                            h.apply(np, None);
                            *problem = None;
                        }
                        Err(e) => *problem = Some(e),
                    }
                }
            } else if ui.button("Open in another program").on_hover_text("Open the picture with the program your computer opens PNGs with: it reloads here each time that program saves it").clicked() {
                *outside = true;
            }
        });
    });
    if layered {
        return;
    }
    crate::theme::section(ui, "Shades", true, |ui| {
        import_settings(ui, h, p, images, kind, v);
        if !assets::is_aseprite(v["source"].as_str().unwrap_or(""))
            && ui
                .button("Adjust the picture...")
                .on_hover_text(match kind {
                    Kind::Background => "Its size and crop, and how its colours become the four shades, with a preview",
                    Kind::Sprite => "How its colours become the four shades, with a preview",
                })
                .clicked()
        {
            *open = Some(Request { kind, target: Target::Adjust(id), file: None });
        }
    });
}

/// How the picture becomes shades: a shade per colour for pictures of up to 4 colours, else
/// a summary of the adjustments (changed in the import window).
fn import_settings(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, kind: Kind, v: &Value) {
    let id = v["id"].as_str().unwrap_or("").to_owned();
    let path = v["source"].as_str().unwrap_or("").to_owned();
    let orig = images.original(p, &path);
    let Ok(orig) = orig.as_ref() else { return };
    let pic = images.picture(p, &path, v);
    let set = |h: &mut History, tag: Option<&str>, f: &dyn Fn(&mut Map<String, Value>)| {
        h.apply(
            assets::update(p, kind, &id, |v| {
                let mut m = v["import"].as_object().cloned().unwrap_or_default();
                f(&mut m);
                match v.as_object_mut() {
                    Some(o) if m.is_empty() => {
                        o.shift_remove("import");
                    }
                    _ => v["import"] = Value::Object(m),
                }
            }),
            tag,
        )
    };
    let colours = assets::colours(orig);
    if colours.len() <= 4 {
        let see = if kind == Kind::Sprite { " The lightest is see-through in sprites." } else { "" };
        ui.weak(format!("The picture has {}, and each becomes one shade.{see}", crate::model::count(colours.len(), "colour", "colours")));
        // Each colour's pen, read from the converted picture.
        let pens = pic.as_ref().as_ref().ok().map(|x| &x.pens);
        let pen_of = |c: [u8; 3]| {
            let i = orig.px.iter().position(|q| q[3] >= 128 && [q[0], q[1], q[2]] == c);
            i.and_then(|i| pens.map(|pp| pp.px[i])).unwrap_or(0)
        };
        // Lightest shade first; each row: the file's colour, an arrow, the console's shade.
        let mut now: Vec<([u8; 3], u8)> = colours.iter().map(|&c| (c, pen_of(c))).collect();
        now.sort_by_key(|&(_, pen)| pen);
        let border = crate::theme::palette(ui).border;
        let swatch = |ui: &mut Ui, colour: Color32, name: &str, tip: &str| {
            let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            ui.painter().rect_filled(r, 3.0, colour);
            ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(1.0, border), egui::StrokeKind::Inside);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
            resp.on_hover_text(tip)
        };
        egui::Grid::new(("shades", &id)).num_columns(4).min_col_width(0.0).show(ui, |ui| {
            for (i, &(c, pen)) in now.iter().enumerate() {
                let hex = assets::hex(c);
                let l = swatch(ui, Color32::from_rgb(c[0], c[1], c[2]), &hex, &format!("{hex}: the colour in the picture's file")).id;
                ui.label(egui::RichText::new("→").color(crate::theme::palette(ui).weak));
                swatch(ui, crate::images::shade(pen), SHADES[pen as usize & 3], "The shade it is on the Game.com");
                let _ = ComboBox::from_id_salt(("pen", &id, i))
                    .selected_text(SHADES[pen as usize & 3])
                    .show_ui(ui, |ui| {
                        for (k, name) in SHADES.iter().enumerate() {
                            if ui.selectable_label(k == pen as usize, *name).clicked() && k != pen as usize {
                                // Swap with the colour that had this shade.
                                let next: Vec<([u8; 3], u8)> = now
                                    .iter()
                                    .map(|&(o, op)| if o == c { (o, k as u8) } else if op == k as u8 { (o, pen) } else { (o, op) })
                                    .collect();
                                let order = assets::colour_order(&next);
                                set(h, None, &|m| {
                                    m.insert("colourOrder".into(), order.clone());
                                });
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
                ui.end_row();
            }
        });
        // Always there (greyed out while the shades go by brightness), so the first stroke,
        // which saves an order, doesn't move the picture under the pen.
        let custom = v["import"]["colourOrder"].is_array();
        if ui.add_enabled(custom, egui::Button::new("Shades by brightness")).on_hover_text("Lightest colour to the lightest shade").on_disabled_hover_text("The shades already go by brightness").clicked() {
            set(h, None, &|m| {
                m.remove("colourOrder");
            });
        }
        return;
    }
    let imp = assets::import_settings(&v["import"]);
    let mut parts = vec![];
    if imp.levels.is_some() {
        parts.push("shades placed by hand".to_owned());
    }
    if imp.dither != gc_studio::image::Dither::None {
        parts.push(format!("{:?} dithering", imp.dither).to_lowercase());
    }
    for (n, x, d) in [("brightness", imp.brightness, 0), ("contrast", imp.contrast, 0), ("gamma", imp.gamma, 100), ("sharpen", imp.sharpen, 0)] {
        if x != d {
            parts.push(format!("{n} {x}"));
        }
    }
    if imp.invert {
        parts.push("inverted".into());
    }
    ui.weak(if parts.is_empty() {
        "The picture has more than 4 colours: it becomes 4 shades by brightness.".to_owned()
    } else {
        format!("The picture has more than 4 colours: it becomes 4 shades ({}).", parts.join(", "))
    });
    let _ = (h, &pic, &id);
}

// ---------------------------------------------------------------- sprites

/// A hitbox drag: where it started (pixels from the origin), the hitbox then (w, h, x, y),
/// and whether it resizes.
type HitDrag = ((i64, i64), (i64, i64, i64, i64), bool);

pub struct SpriteUi {
    pub sprite: String,
    pub anim: String,
    pub set: String,
    pub frame: usize,
    /// The cell size for picking frames from a PNG sheet (None: the selected frame's size).
    pub grid: Option<(usize, usize)>,
    pub playing: bool,
    pub onion: bool,
    /// Show a right-facing set as the cart shows it facing left.
    pub mirror: bool,
    pub problem: Option<String>,
    /// Where the picture to pick frames from was drawn, and its zoom (for tests).
    pub sheet: Option<(Rect, f32)>,
    /// Where the selected frame was drawn in the frame view, and its zoom (for tests).
    pub frame_view: Option<(Rect, f32)>,
    pub paint: crate::paint_ui::PaintUi,
    /// The import window to open (the app takes it).
    pub open_import: Option<Request>,
    /// Frames selected with the selected one (Shift- or Ctrl-click), to time together.
    pub selected: std::collections::BTreeSet<usize>,
    /// A drag on the timeline.
    tl: Option<TimelineDrag>,
    /// Where each frame of the timeline was drawn (for tests).
    pub tiles: Vec<Rect>,
    /// Walking in a scene: the walker, the ticks it has had and the time they started from,
    /// and what it walks over (None: not chosen yet).
    pub walk: Option<crate::walk::Walker>,
    walk_clock: (f64, u64),
    pub walk_over: Option<crate::walk::Over>,
    /// Where the walking preview was drawn (for tests).
    pub walk_area: Option<Rect>,
    /// Walk it on the console: over this (the app takes it).
    pub walk_console: Option<crate::walk::Over>,
    /// Open the picture in another program (the app takes it).
    pub open_outside: bool,
    /// A drag of the hitbox in Animate: where it started (pixels from the origin), the hitbox
    /// then, and whether it resizes; and how many there have been (undo tags).
    hit_drag: Option<HitDrag>,
    hit_drags: u32,
}

/// What a drag on the timeline does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum TimelineDrag {
    /// Move the frame (a plain drag), copy it (Alt), or put a linked copy (Alt and Shift).
    Move(usize),
    Copy(usize),
    Link(usize),
    /// How long the frame lasts: its right edge dragged, from `start` ticks, by `dx` pixels.
    Length { frame: usize, start: i64, dx: f32 },
}

/// Timeline pixels a tick.
const TICK_W: f32 = 4.0;

impl SpriteUi {
    pub fn new(sprite: &str) -> Self {
        SpriteUi {
            sprite: sprite.to_owned(),
            anim: String::new(),
            set: String::new(),
            frame: 0,
            grid: None,
            playing: true,
            onion: false,
            mirror: false,
            problem: None,
            sheet: None,
            frame_view: None,
            paint: Default::default(),
            open_import: None,
            selected: Default::default(),
            tl: None,
            tiles: vec![],
            walk: None,
            walk_clock: (0.0, 0),
            walk_over: None,
            walk_area: None,
            walk_console: None,
            open_outside: false,
            hit_drag: None,
            hit_drags: 0,
        }
    }

    /// Keep the selection on things that exist.
    fn fix(&mut self, s: &Value) {
        let names = assets::anim_names(s);
        if !names.contains(&self.anim) {
            self.anim = names.first().cloned().unwrap_or_default();
            self.frame = 0;
        }
        let sets = assets::sets_of(&s["animations"][&self.anim]);
        if !sets.contains(&self.set) {
            self.set = sets.first().cloned().unwrap_or_default();
        }
        let n = assets::frames(s, &self.anim, &self.set).len();
        if self.frame >= n {
            self.frame = n.saturating_sub(1);
        }
        self.selected.retain(|&i| i < n);
    }
}

fn set_label(set: &str, left: bool) -> &'static str {
    match set {
        "all" => "Every direction",
        "down" => "Down",
        "up" => "Up",
        "side" if left => "Right",
        "side" => "Right (mirrored for left)",
        "left" => "Left",
        _ => "?",
    }
}

/// The Sprites view. Returns Some(note) when the sprite was deleted.
pub fn sprite(ui: &mut Ui, h: &mut History, images: &mut Images, st: &mut SpriteUi, su: &mut ScriptUi) -> Option<String> {
    let p = h.present.clone();
    let Some(a) = assets::find(&p, Kind::Sprite, &st.sprite) else {
        ui.label("This sprite is missing.");
        return None;
    };
    let s = a.v;
    st.fix(&s);
    let pic = images.picture(&p, s["source"].as_str().unwrap_or(""), &s);
    let mut closed = None;
    // The inspector takes about a third of the room, between 260 and 340 points wide.
    let wide = (ui.available_width() * 0.33).clamp(260.0, 340.0);
    let panel = egui::Panel::right("sprite-inspector").resizable(true).default_size(crate::panel_sizes::size(ui, "sprite-inspector", wide));
    let shown = panel.min_size(260.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            closed = inspector(ui, h, &p, images, &s, &pic, st);
        });
    });
    crate::panel_sizes::note(ui, "sprite-inspector", wide, &shown.response, false);
    egui::CentralPanel::default().show(ui, |ui| {
        // The frames, along the bottom: always in sight, whatever the picture's size. Drawn
        // from the sprite as the inspector left it this frame.
        let p = h.present.clone();
        let Some(s) = assets::find(&p, Kind::Sprite, &st.sprite).map(|a| a.v) else { return };
        if let Ok(pic) = pic.as_ref() {
            let fr = assets::frames(&s, &st.anim, &st.set);
            if !s["animations"][&st.anim].is_null() && !fr.is_empty() {
                egui::Panel::bottom("sprite-frames").resizable(false).show(ui, |ui| {
                    ui.add_space(4.0);
                    timeline(ui, h, &p, images, &s, pic, st, &fr);
                });
            }
        }
        // The strip may have changed the frames: the rest is drawn from the sprite as it is now.
        let p = h.present.clone();
        let Some(s) = assets::find(&p, Kind::Sprite, &st.sprite).map(|a| a.v) else { return };
        st.fix(&s);
        let pic = images.picture(&p, s["source"].as_str().unwrap_or(""), &s);
        egui::ScrollArea::vertical().id_salt("sprite-main").show(ui, |ui| match pic.as_ref() {
            Ok(pic) => main(ui, h, &p, images, &s, pic, st, su),
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        });
    });
    closed
}

#[allow(clippy::too_many_arguments)]
fn main(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi, su: &mut ScriptUi) {
    let sid = st.sprite.clone();
    let err = ui.visuals().error_fg_color;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("ANIMATIONS").small().weak());
        for n in assets::anim_names(s) {
            if ui.selectable_label(st.anim == n, &n).clicked() {
                st.anim = n;
                st.frame = 0;
            }
        }
        if ui.button("+ Animation").clicked() {
            let name = (1..).map(|i| if i == 1 { "new".to_owned() } else { format!("new_{i}") }).find(|n| s["animations"].get(n).is_none()).unwrap();
            match assets::add_animation(p, &sid, &name) {
                Ok(np) => {
                    h.apply(crate::sprites::separate(&np, &sid, &name), None);
                    st.anim = name;
                    st.frame = 0;
                }
                Err(e) => st.problem = Some(e),
            }
        }
    });
    let anim = s["animations"][&st.anim].clone();
    if anim.is_null() {
        return;
    }
    let an = st.anim.clone();
    let mode = anim["loop"].as_str().unwrap_or("loop").to_owned();
    let (layout, left) = assets::layout_of(&anim);
    ui.horizontal_wrapped(|ui| {
        let key = format!("anim-name:{sid}");
        let l = ui.label("Animation name").id;
        let (r, changed) = script_ui::buffered(ui, su, &key, &an, |t| TextEdit::singleline(t).desired_width(110.0));
        r.labelled_by(l);
        if let Some(t) = changed {
            match assets::rename_animation(p, &sid, &an, &t) {
                Ok(np) => {
                    h.apply(np, Some(&key));
                    st.anim = t;
                    st.problem = None;
                }
                Err(e) => st.problem = Some(e),
            }
        }
        let lp = ui.label("Plays").id;
        let shown = assets::LOOPS.iter().find(|l| l.0 == mode).map_or("Loop", |l| l.1);
        let _ = ComboBox::from_id_salt("anim-loop")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (k, name) in assets::LOOPS {
                    if ui.selectable_label(k == mode, name).clicked() {
                        h.apply(assets::set_loop(p, &sid, &an, k), None);
                    }
                }
            })
            .response
            .labelled_by(lp);
        crate::theme::keep_together(ui, 290.0);
        let lf = ui.label("Facing").id;
        let shown = assets::LAYOUTS.iter().find(|l| l.0 == layout).map_or("", |l| l.1);
        let _ = ComboBox::from_id_salt("anim-layout")
            .selected_text(shown)
            .width(230.0)
            .show_ui(ui, |ui| {
                for (k, name) in assets::LAYOUTS {
                    if ui.selectable_label(k == layout, name).clicked() {
                        h.apply(crate::sprites::separate(&assets::set_layout(p, &sid, &an, k, left), &sid, &an), None);
                    }
                }
            })
            .response
            .labelled_by(lf);
        if layout != Layout::All {
            let mut l2 = left;
            if ui.checkbox(&mut l2, "Its own left frames").on_hover_text("For art that isn't symmetrical, such as a sword in one hand").changed() {
                h.apply(crate::sprites::separate(&assets::set_layout(p, &sid, &an, layout, l2), &sid, &an), None);
            }
        }
        if crate::theme::danger(ui, "Delete animation").clicked() {
            match assets::delete_animation(p, &sid, &an) {
                Ok(np) => h.apply(crate::sprites::tidy_if_owned(&np, &sid), None),
                Err(e) => st.problem = Some(e),
            }
        }
    });
    if mode == "once" {
        ui.horizontal(|ui| {
            let then = anim["then"].as_str().unwrap_or("").to_owned();
            let l = ui.label("Then").id;
            let _ = ComboBox::from_id_salt("anim-then")
                .selected_text(if then.is_empty() { "back to idle and walk" } else { then.as_str() })
                .show_ui(ui, |ui| {
                    if ui.selectable_label(then.is_empty(), "back to idle and walk").clicked() {
                        h.apply(assets::set_then(p, &sid, &an, None), None);
                    }
                    for n in assets::anim_names(s).into_iter().filter(|n| *n != an) {
                        if ui.selectable_label(n == then, &n).clicked() {
                            h.apply(assets::set_then(p, &sid, &an, Some(&n)), None);
                        }
                    }
                })
                .response
                .labelled_by(l);
        });
        ui.weak("Played by a script, it goes on to Then when it ends. As an actor's idle or walk, it stops on its last frame.");
    } else if mode == "hold" {
        ui.weak("It stops on its last frame until a script plays another, or Back to idle and walk.");
    }
    if an == "idle" || an == "walk" {
        ui.weak("Actors use \"idle\" standing still and \"walk\" while moving, by themselves.");
    }
    if let Some(m) = &st.problem {
        ui.colored_label(err, m);
    }

    let sets = assets::sets_of(&anim);
    let drawable = crate::paint::can_draw(s["source"].as_str().unwrap_or(""));
    ui.horizontal_wrapped(|ui| {
        for set in &sets {
            if ui.selectable_label(&st.set == set, set_label(set, left)).clicked() {
                st.set = set.clone();
                st.frame = 0;
            }
        }
        ui.separator();
        let r = ui.add_enabled(drawable, egui::Button::selectable(st.paint.on, "Draw"));
        let r = if drawable {
            r.on_hover_text("Draw on this frame, with the animation playing beside it: the picture is saved as you go")
        } else {
            r.on_disabled_hover_text("Its picture is an Aseprite file: draw in Aseprite")
        };
        if r.clicked() {
            st.paint.on = true;
        }
        if ui.selectable_label(!st.paint.on, "Animate").on_hover_text("The frames and the preview: set where each frame stands (its origin) and how long it lasts").clicked() {
            st.paint.on = false;
        }
    });
    // Facings from each other (pictures the editor lays out).
    if crate::sprites::is_owned(s) && layout != Layout::All {
        ui.horizontal_wrapped(|ui| {
            if !left
                && ui.button("Make left from right").on_hover_text("A left facing of its own: the right frames flipped, to change (for art that isn't symmetrical)").clicked()
            {
                match crate::sprites::make_left(p, &sid, &an) {
                    Ok(np) => {
                        h.apply(np, None);
                        st.set = "left".into();
                        st.frame = 0;
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
            let others: Vec<String> = sets.iter().filter(|x| **x != st.set).cloned().collect();
            if !others.is_empty() {
                let l = ui.label(format!("Start {} as a copy of", set_label(&st.set, left))).id;
                let mut pick: Option<String> = None;
                ComboBox::from_id_salt(("copy-facing", &sid, &an))
                    .selected_text("another facing")
                    .show_ui(ui, |ui| {
                        for o in &others {
                            if ui.selectable_label(false, set_label(o, left)).clicked() {
                                pick = Some(o.clone());
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
                if let Some(from) = pick {
                    match crate::sprites::copy_facing(p, &sid, &an, &from, &st.set) {
                        Ok(np) => {
                            h.apply(np, None);
                            st.frame = 0;
                        }
                        Err(e) => st.problem = Some(e),
                    }
                }
            }
        });
    }
    let fr = assets::frames(s, &an, &st.set);
    if fr.is_empty() {
        return;
    }
    ui.add_space(4.0);
    if st.paint.on && drawable {
        let f = &fr[st.frame];
        let r = crate::images::frame_rect(f, pic);
        let area = (r.0 as i64, r.1 as i64, r.2 as i64, r.3 as i64);
        let (ox, oy) = origin(f);
        let n = fr.len();
        let mut onions = vec![];
        for k in [(st.frame + n - 1) % n, (st.frame + 1) % n] {
            if k != st.frame && !(n == 2 && !onions.is_empty()) {
                let g = &fr[k];
                let r = crate::images::frame_rect(g, pic);
                let (gx, gy) = origin(g);
                onions.push(((r.0 as i64, r.1 as i64, r.2 as i64, r.3 as i64), (ox - gx, oy - gy)));
            }
        }
        // The origin and hitbox, in picture pixels, to drag with the Origin and hitbox tool.
        let (hx, hy, hw, hh) = {
            let g = |k: &str| s["hitbox"][k].as_i64().unwrap_or(0);
            (g("x"), g("y"), g("w"), g("h"))
        };
        let o = (area.0 + ox, area.1 + oy);
        st.paint.origin = Some(o);
        st.paint.hitbox = Some((o.0 + hx, o.1 + hy, hw, hh));
        // The preview beside the picture, or under it when there's no room.
        if ui.available_width() < NARROW {
            crate::paint_ui::editor(ui, h, images, &mut st.paint, Kind::Sprite, s, area, &onions);
            preview(ui, p, images, s, pic, st, &fr, &mode, layout, left);
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - PREVIEW_COLUMN).max(300.0));
                    crate::paint_ui::editor(ui, h, images, &mut st.paint, Kind::Sprite, s, area, &onions);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    preview(ui, p, images, s, pic, st, &fr, &mode, layout, left);
                });
            });
        }
    } else if ui.available_width() < NARROW {
        frame_view(ui, h, p, images, s, pic, st, &fr);
        preview(ui, p, images, s, pic, st, &fr, &mode, layout, left);
    } else {
        ui.horizontal_top(|ui| {
            frame_view(ui, h, p, images, s, pic, st, &fr);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                preview(ui, p, images, s, pic, st, &fr, &mode, layout, left);
            });
        });
    }
    // Dragged on the canvas: the frame's origin (the hitbox goes with it), or the hitbox.
    if let Some((x, y)) = st.paint.new_origin.take() {
        let r = crate::images::frame_rect(&fr[st.frame], pic);
        let (nx, ny) = (x - r.0 as i64, y - r.1 as i64);
        if (nx, ny) != origin(&fr[st.frame]) {
            let i = st.frame;
            let np = assets::update_frames(p, &st.sprite, &st.anim, &st.set, |v| v[i]["origin"] = serde_json::json!({ "x": nx, "y": ny }));
            h.apply(np, Some(&format!("origin:{}:{}:{}:{i}:{}", st.sprite, st.anim, st.set, st.paint.strokes())));
        }
    }
    if let Some((x, y, w, hh)) = st.paint.new_hitbox.take()
        && let Some(o) = st.paint.origin
    {
        let v = serde_json::json!({ "x": (x - o.0).clamp(-128, 127), "y": (y - o.1).clamp(-128, 127), "w": w, "h": hh });
        if s["hitbox"] != v {
            h.apply(assets::update(p, Kind::Sprite, &sid, |s| s["hitbox"] = v.clone()), Some(&format!("hitbox:{sid}:drag:{}", st.paint.strokes())));
        }
    }
    // The picture to pick frames from, unless the editor lays it out (its frames are the
    // timeline's). A frame just added shows next time.
    if !crate::sprites::is_owned(s) && st.frame < fr.len() {
        ui.add_space(8.0);
        sheet(ui, h, p, images, s, pic, st, &fr);
    }
}

/// The room the preview column takes beside the picture: the walking view (200 points), the
/// section's indent and the gap before it.
const PREVIEW_COLUMN: f32 = 248.0;

/// Narrower than this, a sprite's preview goes under the picture instead of beside it.
const NARROW: f32 = 560.0;

/// Each frame's (width, height) in this set, and the largest reach around the origin
/// (left, up, right, down), so frames of different sizes line up on their origins.
fn reach(fr: &[Value], pic: &Picture) -> (i64, i64, i64, i64) {
    let mut r = (0, 0, 1, 1);
    for f in fr {
        let (_, _, w, h) = crate::images::frame_rect(f, pic);
        let (ox, oy) = origin(f);
        r = (r.0.max(ox), r.1.max(oy), r.2.max(w as i64 - ox), r.3.max(h as i64 - oy));
    }
    r
}

/// The selected frame, large, with its origin and the hitbox; the frame before it faintly
/// (onion skin). A click puts the origin there.
#[allow(clippy::too_many_arguments)]
fn frame_view(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi, fr: &[Value]) {
    let (l, u, r, d) = reach(fr, pic);
    let (hx, hy, hw, hh) = {
        let g = |k: &str| s["hitbox"][k].as_i64().unwrap_or(0);
        (g("x"), g("y"), g("w"), g("h"))
    };
    let (l, u, r, d) = (l.max(-hx) + 2, u.max(-hy) + 2, r.max(hx + hw) + 2, d.max(hy + hh) + 2);
    let z = (240.0 / (l + r).max(u + d) as f32).floor().clamp(2.0, 12.0);
    let (area, _) = ui.allocate_exact_size(vec2((l + r) as f32 * z, (u + d) as f32 * z), Sense::hover());
    let resp = ui.interact(area, egui::Id::unique(("frame-view", &st.sprite)), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Frame (click to set the origin)"));
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, BACKDROP);
    // The origin, on screen (its pixel's top-left corner).
    let o = area.min + vec2(l as f32 * z, u as f32 * z);
    let place = |f: &Value, w: usize, h: usize| {
        let (ox, oy) = origin(f);
        Rect::from_min_size(o - vec2(ox as f32 * z, oy as f32 * z), vec2(w as f32 * z, h as f32 * z))
    };
    if st.onion && fr.len() > 1 {
        let prev = &fr[(st.frame + fr.len() - 1) % fr.len()];
        let (t, rc) = frame_texture(ui, images, p, s, pic, prev, false);
        painter.image(t.id(), place(prev, rc.2, rc.3), uv(), Color32::from_white_alpha(70));
    }
    let f = &fr[st.frame];
    let (t, rc) = frame_texture(ui, images, p, s, pic, f, false);
    let fr_rect = place(f, rc.2, rc.3);
    painter.image(t.id(), fr_rect, uv(), Color32::WHITE);
    painter.rect_stroke(fr_rect, 0.0, Stroke::new(1.0, Color32::from_gray(110)), StrokeKind::Outside);
    st.frame_view = Some((fr_rect, z));
    let hb = Rect::from_min_size(o + vec2(hx as f32 * z, hy as f32 * z), vec2(hw as f32 * z, hh as f32 * z));
    let yellow = Color32::from_rgb(240, 200, 40);
    painter.rect_stroke(hb, 0.0, Stroke::new(1.5, yellow), StrokeKind::Inside);
    // The corner handle that resizes it.
    painter.rect_filled(Rect::from_center_size(hb.max - vec2(z / 2.0, z / 2.0), vec2(z.max(6.0), z.max(6.0))), 1.0, yellow);
    let c = o + vec2(z / 2.0, z / 2.0);
    let red = Stroke::new(2.0, Color32::from_rgb(230, 60, 60));
    painter.line_segment([c - vec2(z * 1.5, 0.0), c + vec2(z * 1.5, 0.0)], red);
    painter.line_segment([c - vec2(0.0, z * 1.5), c + vec2(0.0, z * 1.5)], red);
    // The pixel under a point, from the origin.
    let cell = |pos: Pos2| (((pos.x - o.x) / z).floor() as i64, ((pos.y - o.y) / z).floor() as i64);
    // A drag that starts on the hitbox's corner resizes it, inside it moves it, and anywhere
    // else (or a click) moves the origin. Each drag is one undo step.
    if resp.drag_started()
        && let Some(start) = ui.input(|i| i.pointer.press_origin())
    {
        let (cx, cy) = cell(start);
        st.hit_drags += 1;
        st.hit_drag = if (cx - (hx + hw - 1)).abs() <= 1 && (cy - (hy + hh - 1)).abs() <= 1 {
            Some(((cx, cy), (hx, hy, hw, hh), true))
        } else if cx >= hx && cy >= hy && cx < hx + hw && cy < hy + hh && (cx, cy) != (0, 0) {
            Some(((cx, cy), (hx, hy, hw, hh), false))
        } else {
            None
        };
    }
    if let Some(((fx, fy), (sx, sy, sw, sh), resize)) = st.hit_drag
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let (cx, cy) = cell(pos);
        let (dx, dy) = (cx - fx, cy - fy);
        let (x, y, w, hh2) = if resize { (sx, sy, (sw + dx).clamp(1, 255), (sh + dy).clamp(1, 255)) } else { ((sx + dx).clamp(-128, 127), (sy + dy).clamp(-128, 127), sw, sh) };
        let v = serde_json::json!({ "x": x, "y": y, "w": w, "h": hh2 });
        if resp.dragged() && s["hitbox"] != v {
            let sid = st.sprite.clone();
            h.apply(assets::update(p, Kind::Sprite, &sid, |s| s["hitbox"] = v.clone()), Some(&format!("hitbox:{sid}:animate:{}", st.hit_drags)));
        }
        if resp.drag_stopped() {
            st.hit_drag = None;
        }
    } else if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let (ox, oy) = origin(f);
        let nx = ((pos.x - fr_rect.min.x) / z).floor() as i64;
        let ny = ((pos.y - fr_rect.min.y) / z).floor() as i64;
        if (nx, ny) != (ox, oy) {
            let i = st.frame;
            let np = assets::update_frames(p, &st.sprite, &st.anim, &st.set, |v| v[i]["origin"] = serde_json::json!({ "x": nx, "y": ny }));
            h.apply(np, Some(&format!("origin:{}:{}:{}:{i}", st.sprite, st.anim, st.set)));
        }
    }
}

/// The animation at true speed, actual size and three times it.
#[allow(clippy::too_many_arguments)]
fn preview(ui: &mut Ui, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi, fr: &[Value], mode: &str, layout: Layout, left: bool) {
    // Folded away, it neither plays nor asks for frames.
    crate::theme::section_with_id(ui, egui::Id::unique(("sprite-preview", &st.sprite)), "Preview", true, |ui| {
        let durations: Vec<u8> = fr.iter().map(|f| f["duration"].as_u64().unwrap_or(1).clamp(1, 255) as u8).collect();
        let i = if st.playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
            assets::frame_at(&durations, mode, (ui.input(|i| i.time) * 60.0) as u64)
        } else {
            st.frame
        };
        let mirror = st.mirror && st.set == "side" && layout != Layout::All && !left;
        let (l, u, r, d) = reach(fr, pic);
        let (l, r) = if mirror { (r, l) } else { (l, r) };
        let f = &fr[i];
        let (t, rc) = frame_texture(ui, images, p, s, pic, f, mirror);
        let (ox, oy) = origin(f);
        ui.horizontal_top(|ui| {
            for z in [1.0f32, 3.0] {
                let (area, _) = ui.allocate_exact_size(vec2((l + r + 4) as f32 * z, (u + d + 4) as f32 * z), Sense::hover());
                ui.painter().rect_filled(area, 0.0, crate::images::shade(0));
                let o = area.min + vec2((l + 2) as f32 * z, (u + 2) as f32 * z);
                // A mirrored frame is reflected about the origin, as the cart draws it.
                let x0 = if mirror { ox - rc.2 as i64 } else { -ox };
                let at = Rect::from_min_size(o + vec2(x0 as f32 * z, -oy as f32 * z), vec2(rc.2 as f32 * z, rc.3 as f32 * z));
                ui.painter().image(t.id(), at, uv(), Color32::WHITE);
            }
        });
        let d = durations[i] as i64;
        ui.weak(format!("Frame {} of {}: {d} ticks ({} ms)", i + 1, fr.len(), assets::ms_from_ticks(d)));
        ui.checkbox(&mut st.playing, "Play");
        ui.checkbox(&mut st.onion, "Onion skin (the frame before, faintly)");
        if st.set == "side" && layout != Layout::All && !left {
            ui.checkbox(&mut st.mirror, "Show it facing left (mirrored)");
        }
    });
    let id = egui::Id::unique(("sprite-walking", &st.sprite));
    crate::theme::section_with_id(ui, id, "Walking in a scene", true, |ui| walking(ui, p, images, s, pic, st));
}


/// The whole picture, with the set's frames outlined: a click adds the cell under the pointer
/// (or the Aseprite frame) after the selected frame.
#[allow(clippy::too_many_arguments)]
fn sheet(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi, fr: &[Value]) {
    let ase = pic.frame;
    let sel = &fr[st.frame];
    let (_, _, sw, sh) = crate::images::frame_rect(sel, pic);
    let (gw, gh) = ase.unwrap_or(st.grid.unwrap_or((sw, sh)));
    ui.horizontal(|ui| {
        ui.label(RichText::new("THE PICTURE").small().weak());
        ui.weak(if ase.is_some() { "Click a frame to add it after the selected one." } else { "Click a cell to add it as a frame after the selected one." });
        if ase.is_none() {
            let (mut w, mut hh) = (gw as i64, gh as i64);
            let a = drag_num(ui, "Cell width", w, 1..=pic.pens.w as i64);
            let b = drag_num(ui, "height", hh, 1..=pic.pens.h as i64);
            if let Some(v) = a {
                w = v;
            }
            if let Some(v) = b {
                hh = v;
            }
            if a.is_some() || b.is_some() {
                st.grid = Some((w as usize, hh as usize));
            }
        }
    });
    let (gw, gh) = (gw.max(1), gh.max(1));
    let (pw, ph) = (pic.pens.w as f32, pic.pens.h as f32);
    let z = ((ui.available_width() - 8.0) / pw).floor().clamp(1.0, 6.0).min((480.0 / ph).floor().max(1.0));
    let (area, _) = ui.allocate_exact_size(vec2(pw * z, ph * z), Sense::hover());
    let resp = ui.interact(area, egui::Id::unique(("sheet", &st.sprite)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The picture (click to add a frame)"));
    st.sheet = Some((area, z));
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, BACKDROP);
    let t = pens_texture(ui, images, p, s, pic, true);
    painter.image(t.id(), area, uv(), Color32::WHITE);
    let grid = Stroke::new(1.0, Color32::from_white_alpha(40));
    for cx in 1..(pic.pens.w / gw + 1) {
        let x = area.min.x + (cx * gw) as f32 * z;
        painter.line_segment([pos2(x, area.min.y), pos2(x, area.max.y)], grid);
    }
    for cy in 1..(pic.pens.h / gh + 1) {
        let y = area.min.y + (cy * gh) as f32 * z;
        painter.line_segment([pos2(area.min.x, y), pos2(area.max.x, y)], grid);
    }
    let to_rect = |r: (usize, usize, usize, usize)| Rect::from_min_size(area.min + vec2(r.0 as f32 * z, r.1 as f32 * z), vec2(r.2 as f32 * z, r.3 as f32 * z));
    for (i, f) in fr.iter().enumerate() {
        let rr = to_rect(crate::images::frame_rect(f, pic));
        let stroke = if i == st.frame { Stroke::new(2.0, Color32::WHITE) } else { Stroke::new(1.0, Color32::from_rgb(240, 200, 40)) };
        painter.rect_stroke(rr, 0.0, stroke, StrokeKind::Inside);
        painter.text(rr.min + vec2(2.0, 1.0), Align2::LEFT_TOP, format!("{}", i + 1), FontId::proportional(11.0), stroke.color);
    }
    let cell = |pos: Pos2| {
        let x = ((pos.x - area.min.x) / z).floor().max(0.0) as usize / gw;
        let y = ((pos.y - area.min.y) / z).floor().max(0.0) as usize / gh;
        (x, y)
    };
    if let Some(pos) = resp.hover_pos() {
        let (cx, cy) = cell(pos);
        painter.rect_filled(to_rect((cx * gw, cy * gh, gw, gh)), 0.0, Color32::from_white_alpha(30));
    }
    if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let (cx, cy) = cell(pos);
        let mut nf = sel.clone();
        match ase {
            Some((w, _)) => {
                if cx < pic.pens.w / w {
                    nf["sourceFrame"] = cx.into();
                }
            }
            None => {
                if (cx + 1) * gw <= pic.pens.w && (cy + 1) * gh <= pic.pens.h {
                    nf["rect"] = serde_json::json!({ "x": cx * gw, "y": cy * gh, "w": gw, "h": gh });
                    if (gw, gh) != (sw, sh) {
                        nf["origin"] = serde_json::json!({ "x": gw / 2, "y": gh });
                    }
                }
            }
        }
        let at = st.frame + 1;
        let np = assets::update_frames(p, &st.sprite, &st.anim, &st.set, |v| v.insert(at, nf));
        if np.same(p) {
            st.problem = Some(format!("A set has at most {} frames.", assets::MAX_FRAMES));
        } else {
            h.apply(np, None);
            st.frame = at;
        }
    }
}

/// The sprite's settings, and the selected frame's.
fn inspector(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, s: &Value, pic: &Arc<Result<Picture, String>>, st: &mut SpriteUi) -> Option<String> {
    let sid = st.sprite.clone();
    // As the scene's inspectors: the heading with Delete at its right, then folding sections.
    let mut out = None;
    ui.horizontal(|ui| {
        ui.heading("Sprite");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::theme::danger(ui, "Delete sprite").clicked() {
                match assets::delete(p, Kind::Sprite, &sid) {
                    Ok(np) => {
                        h.apply(np, None);
                        out = Some("Sprite deleted.".into());
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
        });
    });
    if out.is_some() {
        return out;
    }
    common(ui, h, p, images, Kind::Sprite, s, &mut st.problem, &mut st.open_import, &mut st.open_outside);
    crate::theme::section(ui, "Hitbox", true, |ui| {
        ui.weak("Where it bumps into things, measured from its origin (the red cross, usually the feet). The same for every frame.");
        let g = |k: &str| s["hitbox"][k].as_i64().unwrap_or(0);
        for row in [[("x", -128, 127), ("y", -128, 127)], [("w", 1, 255), ("h", 1, 255)]] {
            ui.horizontal(|ui| {
                for (k, lo, hi) in row {
                    if let Some(v) = drag_num(ui, k, g(k), lo..=hi) {
                        h.apply(assets::update(p, Kind::Sprite, &sid, |s| s["hitbox"][k] = v.into()), Some(&format!("hitbox:{sid}:{k}")));
                    }
                }
            });
        }
    });
    crate::theme::section(ui, "In the game", true, |ui| {
        if let Ok(pic) = pic.as_ref() {
            ui.weak(format!("About {} bytes of ROM.", assets::sprite_cost(s, &pic.pens, pic.frame)));
        }
        let uses = assets::sprite_uses(p, &sid);
        ui.weak(if uses.is_empty() { "Not used yet: give it to an actor in a scene.".into() } else { format!("Used by: {}", uses.join(", ")) });
        if !crate::sprites::is_owned(s)
            && crate::paint::can_draw(s["source"].as_str().unwrap_or(""))
            && ui.button("Tidy the picture").on_hover_text("Lay the picture out as a row for each animation and facing, a frame in each cell, and keep it that way as frames change. Every frame looks the same.").clicked()
        {
            match crate::sprites::relayout(p, &sid) {
                Ok(np) => h.apply(np, None),
                Err(e) => st.problem = Some(e),
            }
        }
    });
    let fr = assets::frames(s, &st.anim, &st.set);
    let Some(f) = fr.get(st.frame) else { return out };
    let i = st.frame;
    let (an, set) = (st.anim.clone(), st.set.clone());
    let edit = |h: &mut History, tag: Option<String>, g: &dyn Fn(&mut Vec<Value>)| {
        h.apply(assets::update_frames(p, &sid, &an, &set, |v| g(v)), tag.as_deref());
    };
    // Changes to the frames' order or number lay out a picture the editor owns again.
    let reorder = |h: &mut History, g: &dyn Fn(&mut Vec<Value>)| {
        h.apply(crate::sprites::edit_frames(p, &sid, &an, &set, |v| g(v)), None);
    };
    let owned = crate::sprites::is_owned(s);
    // One id whatever its title, so it stays folded from frame to frame.
    crate::theme::section_with_id(ui, egui::Id::unique(("sprite-frame", &sid)), &format!("Frame {} of {}", i + 1, fr.len()), true, |ui| {
        let tag = |k: &str| Some(format!("frame:{sid}:{an}:{set}:{i}:{k}"));
        let d = f["duration"].as_i64().unwrap_or(1);
        ui.horizontal(|ui| {
            if let Some(v) = drag_num(ui, "Lasts (ticks)", d, 1..=255) {
                edit(h, tag("duration"), &|fr| fr[i]["duration"] = v.into());
            }
            ui.weak(format!("{} ms", assets::ms_from_ticks(d)));
        });
        let (ox, oy) = origin(f);
        ui.horizontal(|ui| {
            ui.label("Origin");
            if let Some(v) = drag_num(ui, "x", ox, -64..=255) {
                edit(h, tag("ox"), &|fr| fr[i]["origin"]["x"] = v.into());
            }
            if let Some(v) = drag_num(ui, "y", oy, -64..=255) {
                edit(h, tag("oy"), &|fr| fr[i]["origin"]["y"] = v.into());
            }
        });
        if ui.button("Same origin for every frame").on_hover_text("Give this origin to every frame of the sprite").clicked() {
            h.apply(assets::set_all_origins(p, &sid, ox, oy), None);
        }
        if let Some(j) = crate::sprites::links_of(&fr).get(i).copied().flatten() {
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!("Linked to frame {}: the same picture, so drawing on one draws on both.", j + 1));
                if owned && ui.button("Unlink").on_hover_text("Give it a copy of the picture of its own").clicked() {
                    match crate::sprites::unlink(p, &sid, &an, &set, i) {
                        Ok(np) => h.apply(np, None),
                        Err(e) => st.problem = Some(e),
                    }
                }
            });
        }
        if owned {
            ui.weak("The editor lays out its picture: a row for each animation and facing.");
        } else if f["rect"].is_object() {
            let r = |k: &str| f["rect"][k].as_i64().unwrap_or(0);
            ui.label("Where it is in the picture");
            for row in [["x", "y"], ["w", "h"]] {
                ui.horizontal(|ui| {
                    for k in row {
                        let lo = if k == "w" || k == "h" { 1 } else { 0 };
                        if let Some(v) = drag_num(ui, k, r(k), lo..=1024) {
                            edit(h, tag(&format!("rect{k}")), &|fr| fr[i]["rect"][k] = v.into());
                        }
                    }
                });
            }
        } else if let Ok(pic) = pic.as_ref() {
            let count = pic.frame.map_or(1, |(w, _)| pic.pens.w / w.max(1)) as i64;
            if let Some(v) = drag_num(ui, "Aseprite frame", f["sourceFrame"].as_i64().unwrap_or(0), 0..=count - 1) {
                edit(h, tag("source"), &|fr| fr[i]["sourceFrame"] = v.into());
            }
        }
        frame_events(ui, h, p, f, &|h: &mut History, tag: Option<String>, g: &dyn Fn(&mut Value)| {
            edit(h, tag, &|fr| g(&mut fr[i]))
        }, &tag("events").unwrap());
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(i > 0, egui::Button::new("Move earlier")).clicked() {
                reorder(h, &|fr| fr.swap(i, i - 1));
                st.frame = i - 1;
            }
            if ui.add_enabled(i + 1 < fr.len(), egui::Button::new("Move later")).clicked() {
                reorder(h, &|fr| fr.swap(i, i + 1));
                st.frame = i + 1;
            }
            let room = fr.len() < assets::MAX_FRAMES;
            let hint = if owned { "A copy of this frame after it, to draw on" } else { "This frame again after it (the same place in the picture)" };
            if ui.add_enabled(room, egui::Button::new("Duplicate")).on_hover_text(hint).clicked() {
                match crate::sprites::add_frame(p, &sid, &an, &set, i, true) {
                    Ok(np) => {
                        h.apply(np, None);
                        st.frame = i + 1;
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
            if owned && ui.add_enabled(room, egui::Button::new("+ Frame")).on_hover_text("A blank frame after this one").clicked() {
                match crate::sprites::add_frame(p, &sid, &an, &set, i, false) {
                    Ok(np) => {
                        h.apply(np, None);
                        st.frame = i + 1;
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
            if ui.add_enabled(fr.len() > 1, egui::Button::new("Delete frame")).clicked() {
                reorder(h, &|fr| {
                    fr.remove(i);
                });
            }
        });
    });
    out
}

/// What happens when this frame shows: play a sound effect, send a signal scripts can wait
/// for, or change the actor's shades.
/// An edit to the asset, under an undo tag: what [`frame_events`] is given.
type AssetEdit<'a> = dyn Fn(&mut History, Option<String>, &dyn Fn(&mut Value)) + 'a;

fn frame_events(ui: &mut Ui, h: &mut History, p: &Project, f: &Value, edit: &AssetEdit, tag: &str) {
    ui.add_space(4.0);
    ui.label("When this frame shows");
    let evs = f["events"].as_array().cloned().unwrap_or_default();
    let set_events = |h: &mut History, t: Option<String>, list: Vec<Value>| {
        edit(h, t, &|fr| {
            if list.is_empty() {
                if let Some(o) = fr.as_object_mut() {
                    o.remove("events");
                }
            } else {
                fr["events"] = Value::Array(list.clone());
            }
        })
    };
    let effects = crate::model::sound_effects(p);
    for (k, e) in evs.iter().enumerate() {
        ui.push_id(("fev", k), |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    match e["type"].as_str().unwrap_or("") {
                        "sound" => {
                            let cur = e["sound"].as_str().unwrap_or("").to_owned();
                            let name = effects.iter().find(|m| m["id"] == cur).and_then(|m| m["name"].as_str()).unwrap_or("(choose)").to_owned();
                            let l = ui.label("Play").id;
                            let _ = ComboBox::from_id_salt("sound")
                                .selected_text(name)
                                .show_ui(ui, |ui| {
                                    for m in &effects {
                                        let id = m["id"].as_str().unwrap_or("");
                                        if ui.selectable_label(id == cur, m["name"].as_str().unwrap_or(id)).clicked() {
                                            let mut l = evs.clone();
                                            l[k]["sound"] = id.into();
                                            set_events(h, None, l);
                                        }
                                    }
                                })
                                .response
                                .labelled_by(l);
                        }
                        "signal" => {
                            let mut name = e["name"].as_str().unwrap_or("").to_owned();
                            let l = ui.label("Send the signal").id;
                            if ui.add(TextEdit::singleline(&mut name).desired_width(120.0)).labelled_by(l).changed() {
                                let mut l = evs.clone();
                                l[k]["name"] = assets::identifier(&name).into();
                                set_events(h, Some(format!("{tag}:{k}")), l);
                            }
                        }
                        _ => {
                            ui.label("Change shades:");
                            ui.weak(crate::events::palette_summary(&e["effect"]));
                        }
                    }
                    if ui.small_button("Remove").clicked() {
                        let mut l = evs.clone();
                        l.remove(k);
                        set_events(h, None, l);
                    }
                });
                if e["type"] == "palette"
                    && let Some(v) = script_ui::palette_form(ui, "pal", &e["effect"])
                {
                    let mut l = evs.clone();
                    l[k]["effect"] = v;
                    set_events(h, Some(format!("{tag}:{k}:pal")), l);
                }
            });
        });
    }
    ui.horizontal_wrapped(|ui| {
        let add = |h: &mut History, e: Value| {
            let mut l = evs.clone();
            l.push(e);
            set_events(h, None, l);
        };
        if ui.button("+ Sound").on_hover_text("Play a sound effect when this frame shows").clicked() {
            let first = effects.first().and_then(|m| m["id"].as_str()).unwrap_or("").to_owned();
            add(h, serde_json::json!({ "type": "sound", "sound": first }));
        }
        if ui.button("+ Signal").on_hover_text("Scripts waiting for this signal (Wait for an animation's signal) go on").clicked() {
            add(h, serde_json::json!({ "type": "signal", "name": "hit" }));
        }
        if ui.button("+ Shades").on_hover_text("Flash, a silhouette or other shades, from this frame").clicked() {
            add(h, serde_json::json!({ "type": "palette", "effect": { "effect": "flash", "pen": 0, "ticks": 8 } }));
        }
    });
}
