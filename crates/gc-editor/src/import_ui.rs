//! The import window: a picture's size, crop and adjustments, with
//! how the cart will show it beside the picture as they change, before anything goes into
//! the project. Also opened from a picture's view to adjust it again or to replace it.
//!
//! The preview is converted by the compiler's own code (`gc_studio::image`), from the same
//! `import` settings the build reads, so the two can't disagree.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use egui::{Color32, ComboBox, CursorIcon, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use gc_studio::image::{self as img, Pens, Rgba};
use serde_json::{Map, Value, json};

use crate::assets::{self, Kind};
use crate::images::{self, Images};
use crate::project::Project;

/// What the window does when it's done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Add a new sprite or background.
    New,
    /// Change the import settings of this sprite or background.
    Adjust(String),
    /// Give this background a new picture (and settings).
    Replace(String),
    /// Add a picture to this background as a layer, over this layer (None: on top).
    Layer(String, Option<String>),
    /// Change the import settings of this background's layer.
    AdjustLayer(String, String),
    /// Give this background's layer a new picture (and settings).
    ReplaceLayer(String, String),
}

impl Target {
    /// The sprite or background it changes (None: a new one).
    pub fn asset(&self) -> Option<&str> {
        match self {
            Target::New => None,
            Target::Adjust(id) | Target::Replace(id) | Target::Layer(id, _) | Target::AdjustLayer(id, _) | Target::ReplaceLayer(id, _) => Some(id),
        }
    }
}

/// A request from a picture's view to open the window.
pub struct Request {
    pub kind: Kind,
    pub target: Target,
    /// The new picture's name and data (Replace).
    pub file: Option<(String, Vec<u8>)>,
}

/// How the picture fills the size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// Crop the picture to the size's shape (the crop can be moved and scaled).
    Crop,
    /// All of the picture, with bars of the fill shade.
    Bars,
    /// All of the picture, stretched to the size.
    Stretch,
}

/// The size a background is made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Screen,
    Own,
    Custom,
}

/// What the window ended with.
pub enum Outcome {
    Cancel,
    /// The new project, a note, and the sprite or background to open (a new one).
    Done(Project, String, Option<String>),
}

enum Drag {
    /// Moving the crop: the pointer's offset from its corner, in the picture's pixels.
    Move(Vec2),
    Resize,
}

/// Pictures bigger than this, each way, are shrunk to it as they come in.
const KEEP_MAX: usize = img::MAX_PICTURE;
/// Read at most this before shrinking.
const READ_MAX: usize = 16384;
/// The panels' size on screen.
const PANEL: Vec2 = vec2(400.0, 320.0);

pub struct ImportUi {
    pub kind: Kind,
    pub target: Target,
    pub file: String,
    data: Arc<Vec<u8>>,
    src: Arc<Rgba>,
    src_key: u64,
    /// The `import` settings being made.
    pub settings: Map<String, Value>,
    pub fit: Fit,
    pub size: Size,
    pub custom: (usize, usize),
    /// A sprite sheet's frame size.
    pub frame: (usize, usize),
    /// Show the picture and the result split, to compare.
    pub compare: bool,
    split: f32,
    pub note: Option<String>,
    pub problem: Option<String>,
    reframed: Option<(String, Arc<Rgba>)>,
    pens: Option<(String, Arc<Result<Pens, String>>)>,
    hist: Option<(String, Arc<[u32; 256]>)>,
    drag: Option<Drag>,
    level_drag: Option<usize>,
    /// Where the picture was drawn and its scale (for tests).
    pub source_view: Option<(Rect, f32)>,
}

fn hash_of(x: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

/// Settings that only matter to a picture of more than 4 colours.
const ADJUSTMENTS: [&str; 8] = ["dither", "ditherStrength", "brightness", "contrast", "gamma", "invert", "sharpen", "levels"];

impl ImportUi {
    /// Open the window on a picture. `settings` start it (an `import` object); `want` is a
    /// size to keep (a replaced background's).
    pub fn open(
        kind: Kind,
        target: Target,
        file: &str,
        data: Vec<u8>,
        settings: Map<String, Value>,
        want: Option<(usize, usize)>,
    ) -> Result<Self, String> {
        if !img::is_picture(file) {
            return Err(match kind {
                Kind::Background => "A background is a PNG or JPEG picture.".into(),
                Kind::Sprite => "A sprite is a PNG or an Aseprite file (.aseprite, .ase).".into(),
            });
        }
        if kind == Kind::Sprite && !file.to_ascii_lowercase().ends_with(".png") {
            return Err("A sprite is a PNG or an Aseprite file (.aseprite, .ase).".into());
        }
        let mut src = img::decode_image_max(&data, READ_MAX)?;
        let mut data = data;
        let mut file = file.to_owned();
        let mut note = None;
        if src.w > KEEP_MAX || src.h > KEEP_MAX {
            let k = KEEP_MAX as f64 / src.w.max(src.h) as f64;
            let size = (((src.w as f64 * k) as usize).max(1), ((src.h as f64 * k) as usize).max(1));
            note = Some(format!("The picture is {}x{}; it's kept at {}x{}, the most a picture can be.", src.w, src.h, size.0, size.1));
            src = img::reframe(&src, &img::Import { size: Some(size), ..Default::default() });
            data = img::encode_rgba(&src);
            let stem = file.rsplit_once('.').map_or(file.as_str(), |(s, _)| s).to_owned();
            file = format!("{stem}.png");
        }
        let few = assets::colours(&src).len() <= 4;
        let mut w = ImportUi {
            kind,
            target,
            file,
            src_key: hash_of(&data),
            data: Arc::new(data),
            src: Arc::new(src),
            settings,
            fit: Fit::Crop,
            size: Size::Screen,
            custom: (200, 160),
            frame: (16, 16),
            compare: false,
            split: 0.5,
            note,
            problem: None,
            reframed: None,
            pens: None,
            hist: None,
            drag: None,
            level_drag: None,
            source_view: None,
        };
        let (sw, sh) = (w.src.w, w.src.h);
        if kind == Kind::Sprite {
            w.frame = assets::guess_frame(sw, sh);
            w.settings.remove("crop");
            w.settings.remove("size");
            return Ok(w);
        }
        let new = w.settings.is_empty();
        if new && few {
            // Pixel art: keep its pixels sharp when scaled.
            w.settings.insert("scale".into(), "nearest".into());
        }
        if new && !few {
            // A photo or a drawing: shades spread over its brightness, so it never comes out
            // as one or two flat shades.
            w.auto_levels();
        }
        let imp = w.import();
        let now = want.unwrap_or_else(|| img::reframed_size(sw, sh, &imp));
        w.custom = now;
        w.size = if now == (200, 160) {
            Size::Screen
        } else if Some(now) == w.own_size() {
            Size::Own
        } else {
            Size::Custom
        };
        if new && want.is_none() {
            w.size = if w.own_size() == Some((sw, sh)) { Size::Own } else { Size::Screen };
        }
        w.fit = match imp.crop {
            Some((x, y, cw, ch)) if x < 0 || y < 0 || x as usize + cw > sw || y as usize + ch > sh => Fit::Bars,
            Some(_) => Fit::Crop,
            None if imp.size.is_some_and(|(tw, th)| tw * sh != th * sw) => Fit::Stretch,
            None => Fit::Crop,
        };
        let keep = !new && want.is_none();
        w.apply_frame(!keep);
        Ok(w)
    }

    /// The picture's own size for a background: rounded to 8, if it can be one.
    pub fn own_size(&self) -> Option<(usize, usize)> {
        let r = |v: usize| (v + 4) / 8 * 8;
        let s = (r(self.src.w), r(self.src.h));
        assets::background_size_ok(s.0, s.1).then_some(s)
    }

    /// The size the picture becomes.
    pub fn target_size(&self) -> (usize, usize) {
        if self.kind == Kind::Sprite {
            return (self.src.w, self.src.h);
        }
        match self.size {
            Size::Screen => (200, 160),
            Size::Own => self.own_size().unwrap_or((200, 160)),
            Size::Custom => self.custom,
        }
    }

    /// The settings as the compiler reads them.
    pub fn import(&self) -> img::Import {
        assets::import_settings(&Value::Object(self.settings.clone()))
    }

    fn crop(&self) -> (i32, i32, usize, usize) {
        self.import().crop.unwrap_or((0, 0, self.src.w, self.src.h))
    }

    fn set_crop(&mut self, c: (i32, i32, usize, usize)) {
        let (sw, sh) = (self.src.w, self.src.h);
        if c == (0, 0, sw, sh) {
            self.settings.remove("crop");
        } else {
            self.settings.insert("crop".into(), json!({ "x": c.0, "y": c.1, "w": c.2, "h": c.3 }));
        }
    }

    /// Set the crop and size from the fit and the size (`reset`: the crop afresh, else the
    /// one there is, kept to the size's shape and inside the picture).
    pub fn apply_frame(&mut self, reset: bool) {
        if self.kind == Kind::Sprite {
            return;
        }
        let (tw, th) = self.target_size();
        let (sw, sh) = (self.src.w, self.src.h);
        match self.fit {
            Fit::Crop => {
                let c = if reset || !self.settings.contains_key("crop") {
                    let (cw, ch) = if sw * th >= sh * tw { (sh * tw / th, sh) } else { (sw, sw * th / tw) };
                    (((sw - cw) / 2) as i32, ((sh - ch) / 2) as i32, cw.max(1), ch.max(1))
                } else {
                    let (x, y, cw, _) = self.crop();
                    self.fitted(x, y, cw)
                };
                self.set_crop(c);
            }
            Fit::Bars => {
                let s = (tw as f64 / sw as f64).min(th as f64 / sh as f64);
                let (cw, ch) = ((tw as f64 / s).round() as usize, (th as f64 / s).round() as usize);
                self.set_crop(((sw as i32 - cw as i32) / 2, (sh as i32 - ch as i32) / 2, cw.max(1), ch.max(1)));
            }
            Fit::Stretch => {
                self.settings.remove("crop");
            }
        }
        if (tw, th) == (sw, sh) && !self.settings.contains_key("crop") {
            self.settings.remove("size");
        } else {
            self.settings.insert("size".into(), json!({ "w": tw, "h": th }));
        }
    }

    /// A crop at x, y about `cw` wide, in the size's shape, inside the picture.
    fn fitted(&self, x: i32, y: i32, cw: usize) -> (i32, i32, usize, usize) {
        let (tw, th) = self.target_size();
        let (sw, sh) = (self.src.w, self.src.h);
        let most = sw.min(sh * tw / th).max(1);
        let cw = cw.clamp(8.min(most), most);
        let ch = (cw * th / tw).clamp(1, sh);
        let x = x.clamp(0, (sw - cw) as i32);
        let y = y.clamp(0, (sh - ch) as i32);
        (x, y, cw, ch)
    }

    fn set(&mut self, key: &str, v: Value, default: Value) {
        if v == default {
            self.settings.remove(key);
        } else {
            self.settings.insert(key.into(), v);
        }
    }

    /// The picture cropped and scaled.
    pub fn reframed(&mut self) -> Arc<Rgba> {
        let s = &self.settings;
        let key = format!("{}{}{}", s.get("crop").unwrap_or(&Value::Null), s.get("size").unwrap_or(&Value::Null), s.get("scale").unwrap_or(&Value::Null));
        if let Some((k, r)) = &self.reframed
            && *k == key
        {
            return r.clone();
        }
        let imp = self.import();
        let r = if imp.reframes() { Arc::new(img::reframe(&self.src, &imp)) } else { self.src.clone() };
        self.reframed = Some((key, r.clone()));
        r
    }

    /// The result: the cart's pens.
    pub fn pens(&mut self) -> Arc<Result<Pens, String>> {
        let key = Value::Object(self.settings.clone()).to_string();
        if let Some((k, p)) = &self.pens
            && *k == key
        {
            return p.clone();
        }
        let r = self.reframed();
        let p = Arc::new(img::convert(&r, &self.import()));
        self.pens = Some((key, p.clone()));
        p
    }

    /// How much of the picture has each lightness, after the adjustments.
    fn histogram(&mut self) -> Arc<[u32; 256]> {
        let mut m = self.settings.clone();
        for k in ["levels", "dither", "ditherStrength"] {
            m.remove(k);
        }
        let key = Value::Object(m).to_string();
        if let Some((k, h)) = &self.hist
            && *k == key
        {
            return h.clone();
        }
        let r = self.reframed();
        let h = Arc::new(img::histogram(&r, &self.import()));
        self.hist = Some((key, h.clone()));
        h
    }

    /// Whether the picture (as cropped and scaled) has 4 colours or fewer, so each colour
    /// becomes a shade and the adjustments don't apply.
    pub fn few_colours(&mut self) -> bool {
        assets::colours(&self.reframed()).len() <= 4
    }

    /// Spread the shades evenly over the picture.
    pub fn auto_levels(&mut self) {
        let l = img::auto_levels(&self.histogram());
        self.settings.insert("levels".into(), json!(l));
    }

    /// A starting point: "photo", "drawing" or "pixel art".
    pub fn preset(&mut self, name: &str) {
        for k in ADJUSTMENTS {
            self.settings.remove(k);
        }
        match name {
            "photo" => {
                self.settings.remove("scale");
                self.settings.insert("dither".into(), "diffusion".into());
                self.settings.insert("sharpen".into(), 30.into());
                self.auto_levels();
            }
            "drawing" => {
                self.settings.remove("scale");
                self.auto_levels();
            }
            _ => {
                self.settings.insert("scale".into(), "nearest".into());
            }
        }
    }

    /// Whether the result can be made, or why not.
    fn ready(&mut self) -> Result<(), String> {
        if let Err(e) = self.pens().as_ref() {
            return Err(e.clone());
        }
        match self.kind {
            Kind::Background => {
                let (w, h) = self.target_size();
                if !assets::background_size_ok(w, h) {
                    return Err(format!("A background is 200x160 or bigger, up to 2040 each way, in multiples of 8 ({w}x{h})."));
                }
            }
            Kind::Sprite if self.target == Target::New => {
                let pens = self.pens();
                let Ok(p) = pens.as_ref() else { return Ok(()) };
                let (fw, fh) = self.frame;
                if fw == 0 || fh == 0 || fw > p.w || fh > p.h {
                    return Err(format!("Frames of {fw}x{fh} don't fit in this {}x{} picture.", p.w, p.h));
                }
                if assets::drawn_cells(p, fw, fh).is_empty() {
                    return Err("Nothing is drawn in it: every pixel is see-through or the lightest shade.".into());
                }
            }
            Kind::Sprite => {}
        }
        Ok(())
    }

    /// Make the change in `p`.
    pub fn finish(&mut self, p: &Project) -> Result<Outcome, String> {
        self.ready()?;
        let s = Value::Object(self.settings.clone());
        let name = self.file.rsplit(['/', '\\']).next().unwrap_or(&self.file).to_owned();
        Ok(match &self.target {
            Target::New => {
                let (np, id) = match self.kind {
                    Kind::Background => assets::import_background(p, &self.file, &self.data, &s)?,
                    Kind::Sprite => assets::import_sprite(p, &self.file, &self.data, self.frame, &s)?,
                };
                Outcome::Done(np, format!("Imported {name}."), Some(id))
            }
            Target::Adjust(id) => Outcome::Done(assets::set_import(p, self.kind, id, &s, None)?, "Picture adjusted.".into(), None),
            Target::Replace(id) => {
                Outcome::Done(assets::set_import(p, self.kind, id, &s, Some((&self.file, &self.data)))?, format!("Picture replaced with {name}."), None)
            }
            Target::Layer(bg, over) => Outcome::Done(crate::layers::add_imported(p, bg, over.as_deref(), &self.file, &self.data, &s)?.0, format!("Added {name} as a layer."), None),
            Target::AdjustLayer(bg, layer) => Outcome::Done(crate::layers::set_import(p, bg, layer, &s, None)?, "Layer adjusted.".into(), None),
            Target::ReplaceLayer(bg, layer) => {
                Outcome::Done(crate::layers::set_import(p, bg, layer, &s, Some((&self.file, &self.data)))?, format!("Layer's picture replaced with {name}."), None)
            }
        })
    }

    /// The window's contents. Some when it's done.
    pub fn show(&mut self, ui: &mut Ui, p: &Project, images: &mut Images) -> Option<Outcome> {
        let mut out = None;
        ui.heading(match (&self.target, self.kind) {
            (Target::New, Kind::Background) => "Import a background",
            (Target::New, Kind::Sprite) => "Import a sprite",
            (Target::Adjust(_), _) => "Adjust the picture",
            (Target::Replace(_), _) => "Replace the picture",
            (Target::Layer(..), _) => "Import as a layer",
            (Target::AdjustLayer(..), _) => "Adjust the layer's picture",
            (Target::ReplaceLayer(..), _) => "Replace the layer's picture",
        });
        let name = self.file.rsplit(['/', '\\']).next().unwrap_or(&self.file).to_owned();
        ui.weak(format!("{name}: {}x{} pixels", self.src.w, self.src.h));
        if let Some(n) = &self.note {
            ui.weak(n);
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                crate::theme::group_label(ui, "The picture");
                if self.fit == Fit::Crop && self.kind == Kind::Background {
                    ui.weak("Drag the frame to move it, its corner to size it.");
                }
                self.source_panel(ui, images);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    crate::theme::group_label(ui, "On the Game.com");
                    ui.checkbox(&mut self.compare, "Compare").on_hover_text("Split the view: the picture on the left, the Game.com's shades on the right");
                });
                self.result_panel(ui, images);
            });
        });
        ui.add_space(6.0);
        // A fixed height, so the buttons below don't move as settings come and go.
        egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(300.0).auto_shrink([false, false]).show(ui, |ui| {
            self.controls(ui);
        });
        ui.separator();
        let ready = self.ready();
        if let Some(e) = &self.problem {
            crate::theme::message(ui, crate::theme::Tone::Error, e.as_str());
        }
        let label = if self.target == Target::New { "Import" } else { "Done" };
        match crate::theme::dialog_buttons(ui, label, ready, &[], Some("Cancel")) {
            crate::theme::Pressed::Primary => match self.finish(p) {
                Ok(o) => out = Some(o),
                Err(e) => self.problem = Some(e),
            },
            crate::theme::Pressed::Cancel => out = Some(Outcome::Cancel),
            _ => {}
        }
        out
    }

    /// The picture, with the crop drawn over it (and moved and sized by dragging).
    fn source_panel(&mut self, ui: &mut Ui, images: &mut Images) {
        let (sw, sh) = (self.src.w as f32, self.src.h as f32);
        let z = (PANEL.x / sw).min(PANEL.y / sh).min(4.0);
        let (r, resp) = ui.allocate_exact_size(PANEL, Sense::drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The picture (drag the crop)"));
        let at = Rect::from_center_size(r.center(), vec2(sw * z, sh * z));
        self.source_view = Some((at, z));
        let src = self.src.clone();
        let t = images.texture(ui.ctx(), "import:source", self.src_key as usize, || images::rgba_image(&src));
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 0.0, Color32::from_gray(30));
        painter.image(t.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        if self.kind == Kind::Sprite || self.fit == Fit::Stretch {
            return;
        }
        let (x, y, cw, ch) = self.crop();
        let to_screen = |px: f32, py: f32| pos2(at.min.x + px * z, at.min.y + py * z);
        let c = Rect::from_min_max(to_screen(x as f32, y as f32), to_screen((x + cw as i32) as f32, (y + ch as i32) as f32));
        // Dim what's left out.
        let dim = Color32::from_black_alpha(150);
        for d in [
            Rect::from_min_max(at.min, pos2(at.max.x, c.min.y)),
            Rect::from_min_max(pos2(at.min.x, c.max.y), at.max),
            Rect::from_min_max(pos2(at.min.x, c.min.y.max(at.min.y)), pos2(c.min.x, c.max.y.min(at.max.y))),
            Rect::from_min_max(pos2(c.max.x, c.min.y.max(at.min.y)), pos2(at.max.x, c.max.y.min(at.max.y))),
        ] {
            if d.is_positive() {
                painter.rect_filled(d.intersect(at), 0.0, dim);
            }
        }
        painter.rect_stroke(c, 0.0, Stroke::new(2.0, Color32::YELLOW), egui::StrokeKind::Middle);
        if self.fit != Fit::Crop {
            return;
        }
        let corner = Rect::from_center_size(c.max, vec2(10.0, 10.0));
        painter.rect_filled(corner, 1.0, Color32::YELLOW);
        let to_src = |p: Pos2| vec2((p.x - at.min.x) / z, (p.y - at.min.y) / z);
        if let Some(pos) = resp.hover_pos() {
            if corner.expand(4.0).contains(pos) {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
            } else if c.contains(pos) {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.drag = if corner.expand(4.0).contains(pos) {
                Some(Drag::Resize)
            } else if c.contains(pos) {
                Some(Drag::Move(to_src(pos) - vec2(x as f32, y as f32)))
            } else {
                None
            };
        }
        if resp.dragged()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let s = to_src(pos);
            let next = match self.drag {
                Some(Drag::Move(off)) => Some(self.fitted((s.x - off.x).round() as i32, (s.y - off.y).round() as i32, cw)),
                Some(Drag::Resize) => {
                    let (tw, th) = self.target_size();
                    // The larger of the two ways the pointer asks for, in the size's shape.
                    let want = (s.x - x as f32).max((s.y - y as f32) * tw as f32 / th as f32).round().max(1.0) as usize;
                    let (sw, sh) = (self.src.w, self.src.h);
                    let most = (sw - x as usize).min((sh - y as usize) * tw / th).max(1);
                    let cw = want.clamp(8.min(most), most);
                    Some((x, y, cw, (cw * th / tw).max(1)))
                }
                None => None,
            };
            if let Some(n) = next {
                self.set_crop(n);
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
    }

    /// The result, in the console's shades; split with the picture to compare.
    fn result_panel(&mut self, ui: &mut Ui, images: &mut Images) {
        let pens = self.pens();
        let (r, resp) = ui.allocate_exact_size(PANEL, if self.compare { Sense::drag() } else { Sense::hover() });
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 0.0, Color32::from_gray(30));
        let p = match pens.as_ref() {
            Ok(p) => p,
            Err(e) => {
                painter.text(r.center(), egui::Align2::CENTER_CENTER, e, egui::FontId::proportional(13.0), ui.visuals().error_fg_color);
                return;
            }
        };
        let (w, h) = (p.w as f32, p.h as f32);
        let mut z = (PANEL.x / w).min(PANEL.y / h).min(4.0);
        if z >= 1.0 {
            z = z.floor();
        }
        let at = Rect::from_center_size(r.center(), vec2(w * z, h * z));
        let key = hash_of(&Value::Object(self.settings.clone()).to_string()) ^ self.src_key;
        let transparent = self.kind == Kind::Sprite;
        let t = images.texture(ui.ctx(), "import:result", key as usize, || images::color_image(p, (0, 0, p.w, p.h), false, transparent));
        if transparent {
            painter.rect_filled(at, 0.0, Color32::from_gray(90));
        }
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(t.id(), at, full, Color32::WHITE);
        if self.compare {
            if resp.dragged()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                self.split = ((pos.x - at.min.x) / at.width()).clamp(0.0, 1.0);
            }
            let reframed = self.reframed();
            let rk = hash_of(&(self.settings.get("crop").map(|v| v.to_string()), self.settings.get("size").map(|v| v.to_string()), self.settings.get("scale").map(|v| v.to_string()))) ^ self.src_key;
            let t2 = images.texture(ui.ctx(), "import:reframed", rk as usize, || images::rgba_image(&reframed));
            let sx = at.min.x + at.width() * self.split;
            painter.image(t2.id(), Rect::from_min_max(at.min, pos2(sx, at.max.y)), Rect::from_min_max(pos2(0.0, 0.0), pos2(self.split, 1.0)), Color32::WHITE);
            painter.line_segment([pos2(sx, at.min.y), pos2(sx, at.max.y)], Stroke::new(2.0, Color32::WHITE));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        if self.kind == Kind::Background {
            self.size_controls(ui);
        }
        if self.kind == Kind::Sprite && self.target == Target::New {
            self.frame_controls(ui);
        }
        ui.add_space(4.0);
        if self.few_colours() {
            let n = assets::colours(&self.reframed()).len();
            let see = if self.kind == Kind::Sprite { " The lightest is see-through in sprites." } else { "" };
            ui.weak(format!(
                "The picture has {}, and each becomes one shade (change which in the picture's view).{see} The shade and dithering settings are for pictures of more colours.",
                crate::model::count(n, "colour", "colours")
            ));
            return;
        }
        self.shade_controls(ui);
    }

    fn size_controls(&mut self, ui: &mut Ui) {
        egui::Grid::new("import-size").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            let l = ui.label("Size").id;
            let own = self.own_size();
            let names = |s: Size, own: Option<(usize, usize)>| match s {
                Size::Screen => "One screen (200x160)".to_owned(),
                Size::Own => match own {
                    Some((w, h)) => format!("Its own size ({w}x{h})"),
                    None => "Its own size (too small)".to_owned(),
                },
                Size::Custom => "Another size (scrolls)".to_owned(),
            };
            let mut size = self.size;
            ComboBox::from_id_salt("import-size-kind")
                .selected_text(names(size, own))
                .show_ui(ui, |ui| {
                    for s in [Size::Screen, Size::Own, Size::Custom] {
                        let ok = s != Size::Own || own.is_some();
                        ui.add_enabled_ui(ok, |ui| ui.selectable_value(&mut size, s, names(s, own)));
                    }
                })
                .response
                .labelled_by(l);
            if size != self.size {
                if size == Size::Custom {
                    self.custom = self.target_size();
                }
                self.size = size;
                self.apply_frame(true);
            }
            ui.end_row();
            if self.size == Size::Custom {
                ui.label("");
                ui.horizontal(|ui| {
                    let (mut w, mut h) = self.custom;
                    let lw = ui.label("Width").id;
                    let a = ui.add(egui::DragValue::new(&mut w).range(200..=gc_studio::MAX_SCENE).speed(8)).labelled_by(lw);
                    let lh = ui.label("Height").id;
                    let b = ui.add(egui::DragValue::new(&mut h).range(160..=gc_studio::MAX_SCENE).speed(8)).labelled_by(lh);
                    ui.weak("(multiples of 8)");
                    if a.changed() || b.changed() {
                        self.custom = ((w + 4) / 8 * 8, (h + 4) / 8 * 8);
                        self.apply_frame(true);
                    }
                });
                ui.end_row();
            }
            let l = ui.label("Fit").id;
            let mut fit = self.fit;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut fit, Fit::Crop, "Crop to fill").on_hover_text("Use part of the picture, in the screen's shape");
                ui.selectable_value(&mut fit, Fit::Bars, "Fit with bars").on_hover_text("All of the picture, with bars of a shade round it");
                ui.selectable_value(&mut fit, Fit::Stretch, "Stretch").on_hover_text("All of the picture, stretched to the size");
            })
            .response
            .labelled_by(l);
            if fit != self.fit {
                self.fit = fit;
                self.apply_frame(true);
            }
            ui.end_row();
            let imp = self.import();
            let has_alpha = self.src.px.iter().any(|c| c[3] < 128);
            if self.fit == Fit::Bars || has_alpha {
                let l = ui.label("Bars and see-through").id;
                let mut fill = imp.fill as usize;
                ComboBox::from_id_salt("import-fill")
                    .selected_text(crate::assets_ui::SHADES[fill])
                    .show_ui(ui, |ui| {
                        for (k, n) in crate::assets_ui::SHADES.iter().enumerate() {
                            ui.selectable_value(&mut fill, k, *n);
                        }
                    })
                    .response
                    .labelled_by(l);
                if fill != imp.fill as usize {
                    self.set("fill", fill.into(), 0.into());
                }
                ui.end_row();
            }
            if imp.reframes() {
                let l = ui.label("Scaling").id;
                let mut nearest = imp.nearest;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut nearest, false, "Smooth (photos)");
                    ui.selectable_value(&mut nearest, true, "Sharp pixels (pixel art)");
                })
                .response
                .labelled_by(l);
                if nearest != imp.nearest {
                    self.set("scale", if nearest { "nearest" } else { "smooth" }.into(), "smooth".into());
                }
                ui.end_row();
            }
        });
    }

    fn frame_controls(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("How big is each frame?");
            let (sw, sh) = (self.src.w, self.src.h);
            let lw = ui.label("Width").id;
            ui.add(egui::DragValue::new(&mut self.frame.0).range(1..=sw)).labelled_by(lw);
            let lh = ui.label("Height").id;
            ui.add(egui::DragValue::new(&mut self.frame.1).range(1..=sh)).labelled_by(lh);
        });
        let pens = self.pens();
        if let Ok(p) = pens.as_ref() {
            let n = assets::drawn_cells(p, self.frame.0, self.frame.1).len();
            ui.weak(format!("{n} frame(s) have something drawn in them. They play in order as \"idle\"; make other animations from them in the sprite's view."));
        }
    }

    fn shade_controls(&mut self, ui: &mut Ui) {
        let imp = self.import();
        ui.horizontal(|ui| {
            ui.strong("Starting points:");
            if ui.button("Photo").on_hover_text("Scattered dithering, a little sharpening, shades spread over the picture").clicked() {
                self.preset("photo");
            }
            if ui.button("Drawing").on_hover_text("No dithering, shades spread over the picture").clicked() {
                self.preset("drawing");
            }
            if ui.button("Pixel art").on_hover_text("Sharp pixels and no changes").clicked() {
                self.preset("pixel art");
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.strong("Shades");
            ui.weak("Drag the marks to choose where each shade starts.");
        });
        ui.horizontal(|ui| {
            let hist = self.histogram();
            let levels = imp.levels.unwrap_or([43, 128, 213]);
            if let Some(l) = self.levels_widget(ui, &hist, levels) {
                self.settings.insert("levels".into(), json!(l));
            }
            ui.vertical(|ui| {
                if ui.button("Auto").on_hover_text("Give each shade about a quarter of the picture").clicked() {
                    self.auto_levels();
                }
                if ui.button("Even").on_hover_text("Shades at even steps of brightness").clicked() {
                    self.settings.remove("levels");
                }
            });
        });
        egui::Grid::new("import-adjust").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            for (key, label, lo, hi, def, suffix) in [
                ("brightness", "Brightness", -100, 100, 0, ""),
                ("contrast", "Contrast", -100, 100, 0, ""),
                ("gamma", "Gamma", 10, 400, 100, "%"),
                ("sharpen", "Sharpen", 0, 100, 0, ""),
            ] {
                let l = ui.label(label).id;
                let mut x = self.settings.get(key).and_then(|v| v.as_i64()).unwrap_or(def);
                if ui.add(egui::Slider::new(&mut x, lo..=hi).suffix(suffix)).labelled_by(l).changed() {
                    self.set(key, x.into(), def.into());
                }
                ui.end_row();
            }
            ui.label("");
            let mut inv = imp.invert;
            if ui.checkbox(&mut inv, "Invert").on_hover_text("Dark becomes light").changed() {
                self.set("invert", inv.into(), false.into());
            }
            ui.end_row();
            let l = ui.label("Dithering").id;
            let names = [("none", "None"), ("ordered", "Ordered (a regular pattern)"), ("diffusion", "Diffusion (scattered dots)"), ("atkinson", "Atkinson (lighter, more contrast)")];
            let cur = self.settings.get("dither").and_then(|v| v.as_str()).unwrap_or("none").to_owned();
            let mut pick = cur.clone();
            ComboBox::from_id_salt("import-dither")
                .selected_text(names.iter().find(|n| n.0 == cur).map_or("None", |n| n.1))
                .show_ui(ui, |ui| {
                    for (k, n) in names {
                        ui.selectable_value(&mut pick, k.to_owned(), n);
                    }
                })
                .response
                .labelled_by(l);
            if pick != cur {
                self.set("dither", pick.clone().into(), "none".into());
            }
            ui.end_row();
            if pick != "none" {
                let l = ui.label("Dithering strength").id;
                let mut x = self.settings.get("ditherStrength").and_then(|v| v.as_i64()).unwrap_or(100);
                if ui.add(egui::Slider::new(&mut x, 0..=100)).labelled_by(l).changed() {
                    self.set("ditherStrength", x.into(), 100.into());
                }
                ui.end_row();
            }
        });
        if ADJUSTMENTS.iter().any(|k| self.settings.contains_key(*k)) && ui.button("Reset the shades").clicked() {
            for k in ADJUSTMENTS {
                self.settings.remove(k);
            }
        }
    }

    /// The histogram with the three marks where shades meet. Some when a mark moved.
    fn levels_widget(&mut self, ui: &mut Ui, hist: &[u32; 256], levels: [u8; 3]) -> Option<[u8; 3]> {
        let size = vec2(384.0, 72.0);
        let (r, resp) = ui.allocate_exact_size(size, Sense::drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "The shades' levels"));
        let resp = resp.on_hover_text("The picture's pixels by brightness, dark on the left. The marks are where one shade ends and the next starts.");
        let painter = ui.painter_at(r);
        let x_of = |v: f32| r.min.x + v / 255.0 * r.width();
        let v_of = |x: f32| ((x - r.min.x) / r.width() * 255.0).round().clamp(0.0, 255.0);
        // Bands in each shade, darkest on the left.
        let edges = [0.0, levels[0] as f32, levels[1] as f32, levels[2] as f32, 255.0];
        for i in 0..4 {
            let band = Rect::from_min_max(pos2(x_of(edges[i]), r.min.y), pos2(x_of(edges[i + 1]), r.max.y));
            painter.rect_filled(band, 0.0, images::shade(3 - i as u8).gamma_multiply(0.55));
        }
        let most = hist.iter().copied().max().unwrap_or(0).max(1) as f32;
        for (v, &n) in hist.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let hgt = (n as f32 / most).sqrt() * (r.height() - 12.0);
            let x = x_of(v as f32 + 0.5);
            painter.line_segment([pos2(x, r.max.y - 12.0), pos2(x, r.max.y - 12.0 - hgt)], Stroke::new(1.5, Color32::from_gray(230)));
        }
        for (i, &l) in levels.iter().enumerate() {
            let x = x_of(l as f32);
            let active = self.level_drag == Some(i);
            let c = if active { Color32::YELLOW } else { Color32::WHITE };
            painter.line_segment([pos2(x, r.min.y), pos2(x, r.max.y - 12.0)], Stroke::new(1.5, c));
            painter.add(egui::Shape::convex_polygon(vec![pos2(x, r.max.y - 12.0), pos2(x - 6.0, r.max.y), pos2(x + 6.0, r.max.y)], c, Stroke::NONE));
        }
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let v = v_of(pos.x);
            self.level_drag = (0..3).min_by_key(|&i| ((levels[i] as f32 - v).abs() * 10.0) as i32);
        }
        let mut out = None;
        if resp.dragged()
            && let (Some(i), Some(pos)) = (self.level_drag, resp.interact_pointer_pos())
        {
            let lo = if i == 0 { 0 } else { levels[i - 1] as i32 + 1 };
            let hi = if i == 2 { 255 } else { levels[i + 1] as i32 - 1 };
            let v = (v_of(pos.x) as i32).clamp(lo, hi.max(lo)) as u8;
            if v != levels[i] {
                let mut l = levels;
                l[i] = v;
                out = Some(l);
            }
        }
        if resp.drag_stopped() {
            self.level_drag = None;
        }
        out
    }
}
