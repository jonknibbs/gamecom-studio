//! The pixel editor's canvas and tools, for a sprite's frame
//! or a background: zoom about the pointer, panning (the middle button, or Space and drag,
//! or the wheel when the picture is bigger than the view), textures in blocks so a large
//! background stays quick, stamps and pattern fills, and a scene's walls and the screens'
//! edges over a background; brushes of 1-3 pixels, dithering, mirrored drawing and the
//! pixel-perfect pencil. A stroke, a shape or a move is drawn on a working copy and saved
//! into the picture's PNG once, when the button is released: one undo step.

use egui::{Color32, ColorImage, ComboBox, DragValue, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, vec2};
use gc_studio::image::Pens;
use serde_json::Value;

use crate::assets::{self, Kind};
use crate::history::History;
use crate::images::Images;
use crate::paint::{self, Area, Brush, TOOLS, Tool};

pub struct PaintUi {
    /// Drawing (rather than placing the origin, or the before/after view).
    pub on: bool,
    pub tool: Tool,
    pub pen: u8,
    /// The second shade: X swaps it with the chosen one; dithering starts with it.
    pub alt: u8,
    /// Screen pixels per picture pixel (0: as large as fits).
    pub zoom: f32,
    /// Where the picture's top-left is from the view's top-left, in screen pixels, when it
    /// is bigger than the view.
    pub pan: Vec2,
    pub grid: bool,
    /// The tile grid's spacing in pixels (0: none).
    pub tiles: i64,
    /// The frames before and after, faintly (sprites).
    pub onion: bool,
    /// The selection, in picture pixels.
    pub sel: Option<Area>,
    /// The tallest the view may be (0: 420 pixels).
    pub max_h: f32,
    /// A scene's collision rows, drawn over a background.
    pub walls: Option<Vec<String>>,
    /// The scene whose walls those are, and whether it's a platformer (its one-way and
    /// ladder cells can be painted).
    pub walls_scene: Option<(String, bool)>,
    /// Stamping paints the stamp's walls into that scene too.
    pub stamp_walls: bool,
    /// The wall cells the stroke under way paints (column, row, cell).
    wall_marks: Vec<(usize, usize, char)>,
    /// Lines where screens (200x160) meet, over a background bigger than one.
    pub screens: bool,
    /// The stamp chosen: its path in the project.
    pub stamp: Option<String>,
    /// A stamp to save to My library (the caller takes it).
    pub save_stamp: Option<String>,
    /// The chosen stamp's name as it's being typed (its path, the text).
    pub stamp_name: Option<(String, String)>,
    /// The stamp palette's search.
    pub stamp_search: String,
    /// Stamps go on a grid of this many pixels (0: anywhere).
    pub stamp_snap: i64,
    /// Stamps are painted mirrored left to right.
    pub stamp_flip: bool,
    /// The variant painted (None: one chosen by the place).
    pub stamp_variant: Option<usize>,
    /// A library's stamp the stroke under way paints with, to bring into the game with it.
    bring: Option<crate::stamps::Choice>,
    /// The brush's size, 1-3 pixels.
    pub size: i64,
    /// The pattern brush's size, one of `stamps::BRUSH_SIZES`.
    pub pattern_size: i64,
    /// The terrain brush takes its terrain off instead of painting it.
    pub terrain_erase: bool,
    /// The New terrain dialog, while it's open.
    pub new_terrain: Option<NewTerrain>,
    /// The pencil and eraser leave no doubled corners on curves.
    pub perfect: bool,
    /// Rectangles and ellipses drawn filled.
    pub filled: bool,
    /// Drawing lays a checker of the chosen shade and this one.
    pub dither: Option<u8>,
    /// Drawing is mirrored about the middle, left to right and top to bottom.
    pub mirror: (bool, bool),
    /// Replace: the shade replaced (by the chosen one).
    pub replace_from: u8,
    /// Replace in the whole picture (every frame of a sprite).
    pub every_frame: bool,
    /// Pixels shown beneath the picture where it's see-through (shade 0): the background
    /// under an animated area. The size of the area drawn.
    pub backdrop: Option<Pens>,
    /// Offer "Animate this area" for a selection (backgrounds).
    pub can_animate: bool,
    /// The selection to make an animated area of (the caller takes it).
    pub animate: Option<Area>,
    /// Rectangles outlined and named over the picture: its animated areas.
    pub marks: Vec<(Area, String)>,
    /// A sprite frame's origin and hitbox, in picture pixels: drawn over it, and dragged with
    /// the Origin and hitbox tool.
    pub origin: Option<(i64, i64)>,
    pub hitbox: Option<Area>,
    /// Where they were dragged to (the caller takes them).
    pub new_origin: Option<(i64, i64)>,
    pub new_hitbox: Option<Area>,
    drag: Option<Drag>,
    strokes: u32,
    /// A stroke being drawn, shown until it's saved at the release.
    work: Option<Pens>,
    blocks: Vec<Block>,
    pub problem: Option<String>,
    /// Where the canvas was drawn: the picture's rectangle on screen (it may reach past the
    /// view), the zoom and the area's top-left (for tests).
    pub canvas: Option<(Rect, f32, (i64, i64))>,
    /// The layer drawn on, a background's (`layers.rs`): its id (None: the top one).
    pub layer: Option<String>,
    /// Fill, Pick and Make a stamp go by what's seen, every layer, not the layer alone.
    pub sample_all: bool,
    /// The layer drawn on shown alone, its see-through pixels showing the checker.
    pub alone: bool,
    /// What the eraser, Clear, Cut and moves leave: shade 0, or see-through on a layer above
    /// the bottom one.
    pub erase_pen: u8,
    /// Where drawing is saved: a background (its id) and its layer (None: the picture).
    target: Option<(String, String)>,
    /// What's under and over the layer drawn on, for the canvas, and a stamp layer's stamps
    /// drawn, kept while the project and the layer are the same (the project's files, the
    /// layer).
    stack: Option<(usize, String, Pens, Pens, Option<Pens>)>,
    /// A stamp layer's stamps, while one is the layer chosen (they're placed, not drawn), and
    /// its background and id.
    pub items: Option<Vec<crate::layers::Placed>>,
    items_layer: Option<(String, String)>,
    /// The stamp layer's stamp chosen: its place in the list.
    pub item: Option<usize>,
}

impl PaintUi {
    /// Zoom in (1) or out (-1) a step from the zoom shown, or (0) back to fitting the space.
    pub fn zoom_step(&mut self, by: i32) {
        if by == 0 {
            self.zoom = 0.0;
            self.pan = Vec2::ZERO;
            return;
        }
        let z = if self.zoom > 0.0 { self.zoom } else { self.canvas.map_or(4.0, |c| c.1) };
        self.zoom = match (by > 0, z >= 1.0) {
            (true, true) => (z.round() + 1.0).min(32.0),
            (true, false) => (z * 2.0).min(1.0),
            (false, true) if z > 1.0 => (z.ceil() - 1.0).max(1.0),
            (false, _) => (z / 2.0).max(0.25),
        };
    }

    /// How many drags have started on the canvas: undo tags that count them keep each drag
    /// one step.
    pub fn strokes(&self) -> u32 {
        self.strokes
    }

    /// What the tool lays down: the eraser lays shade 0, plainly.
    pub fn brush(&self) -> Brush {
        let eraser = self.tool == Tool::Eraser;
        Brush {
            pen: if eraser { self.erase_pen } else { self.pen },
            size: self.size,
            dither: if eraser { None } else { self.dither },
            mirror_x: self.mirror.0,
            mirror_y: self.mirror.1,
        }
    }
}

impl Default for PaintUi {
    fn default() -> Self {
        PaintUi {
            on: false,
            tool: Tool::Pencil,
            pen: 3,
            alt: 0,
            zoom: 0.0,
            pan: Vec2::ZERO,
            grid: true,
            tiles: 0,
            onion: false,
            sel: None,
            max_h: 0.0,
            walls: None,
            walls_scene: None,
            stamp_walls: true,
            wall_marks: vec![],
            screens: true,
            stamp: None,
            save_stamp: None,
            stamp_name: None,
            stamp_search: String::new(),
            stamp_snap: 0,
            stamp_flip: false,
            stamp_variant: None,
            bring: None,
            size: 1,
            pattern_size: 8,
            terrain_erase: false,
            new_terrain: None,
            perfect: true,
            filled: false,
            dither: None,
            mirror: (false, false),
            replace_from: 0,
            every_frame: false,
            backdrop: None,
            can_animate: false,
            animate: None,
            marks: vec![],
            origin: None,
            hitbox: None,
            new_origin: None,
            new_hitbox: None,
            drag: None,
            strokes: 0,
            work: None,
            blocks: vec![],
            problem: None,
            canvas: None,
            layer: None,
            sample_all: false,
            alone: false,
            erase_pen: 0,
            target: None,
            stack: None,
            items: None,
            items_layer: None,
            item: None,
        }
    }
}

/// Copy, cut or paste (Ctrl+C, X, V).
#[derive(Clone, Copy, PartialEq)]
enum ClipAct {
    Copy,
    Cut,
    Paste,
}

/// What a copy puts on the system clipboard; a paste of it pastes the pixels copied.
pub const CLIP_TEXT: &str = "GC COMplete Studio pixels";
const CLIP_ID: &str = "paint-clipboard";

/// A block of the picture's texture: its area and the pens it was made from.
struct Block {
    at: Area,
    pens: Vec<u8>,
    transparent: bool,
    greys: bool,
    tex: TextureHandle,
}

/// Blocks are this many pixels each way.
const BLOCK: i64 = 256;

enum Drag {
    /// A pencil or eraser stroke: its points, drawn again from `base` as it grows.
    Paint { pts: Vec<(i64, i64)>, base: Pens },
    Shape { from: (i64, i64), base: Pens },
    Select { from: (i64, i64) },
    Move { from: (i64, i64), base: Pens, lifted: Pens, sel: Area },
    Stamp { last: (i64, i64) },
    /// A pattern brush stroke: the last point painted.
    Pattern { last: (i64, i64) },
    /// A terrain brush stroke: the last point painted.
    Terrain { last: (i64, i64) },
    /// The origin, or the hitbox moved or (by its corner) resized.
    Origin,
    Hitbox { from: (i64, i64), start: Area, resize: bool },
    /// A stamp layer's stamp `k` dragged from `from`.
    Item { from: (i64, i64), k: usize },
    /// Moving the view.
    Pan,
    /// A press whose work is done (fill, pick): wait for the release.
    Done,
}

/// Another frame to show faintly: its area, and where its top-left goes relative to the
/// edited area's top-left (frames line up on their origins).
pub type Onion = (Area, (i64, i64));

fn save(h: &mut History, ps: &mut PaintUi, kind: Kind, id: &str, pens: &Pens, tag: Option<String>) {
    // A stamp layer's stamps are placed, never drawn: nothing to save.
    if ps.items.is_some() {
        return;
    }
    // A library's stamp painted with comes into the game in the same step.
    let mut base = match ps.bring.take() {
        Some(c) => crate::stamps::bring(&h.present, &c),
        None => h.present.clone(),
    };
    // And its walls into the scene shown, in the same step.
    let marks = std::mem::take(&mut ps.wall_marks);
    if let (false, Some((sid, _)), Some(rows)) = (marks.is_empty(), &ps.walls_scene, &ps.walls) {
        let painted = crate::stamps::paint_walls(rows, &marks);
        base = crate::model::update_scene(&base, sid, |s| s["collision"] = serde_json::json!(painted));
    }
    let saved = match &ps.target {
        Some((bg, layer)) => crate::layers::save_pens(&base, bg, layer, pens),
        None => paint::save(&base, kind, id, pens),
    };
    match saved {
        Ok(np) => {
            h.apply(np, tag.as_deref());
            ps.problem = None;
        }
        Err(e) => ps.problem = Some(e),
    }
}

fn pens_image(p: &Pens, a: Area, transparent: bool) -> ColorImage {
    crate::images::color_image(p, (a.0 as usize, a.1 as usize, a.2 as usize, a.3 as usize), false, transparent)
}

/// The pens of `a` in `p`, row by row.
fn region(p: &Pens, a: Area) -> Vec<u8> {
    let mut out = Vec::with_capacity((a.2 * a.3) as usize);
    for y in a.1..a.1 + a.3 {
        let i = y as usize * p.w + a.0 as usize;
        out.extend_from_slice(&p.px[i..i + a.2 as usize]);
    }
    out
}

fn same_region(p: &Pens, a: Area, pens: &[u8]) -> bool {
    (0..a.3).all(|r| {
        let i = (a.1 + r) as usize * p.w + a.0 as usize;
        p.px[i..i + a.2 as usize] == pens[(r * a.2) as usize..((r + 1) * a.2) as usize]
    })
}

/// For a layered background: the layer chosen (the top one unless another was) and its pens,
/// with `ps` set to draw on it (or, for a stamp layer, to place its stamps). None for a sprite
/// or a background without layers.
fn layered(ps: &mut PaintUi, images: &mut Images, p: &crate::project::Project, kind: Kind, owner: &Value, (w, h): (usize, usize)) -> Option<(crate::layers::Layer, Pens)> {
    use crate::layers::{CLEAR, Content};
    ps.target = None;
    ps.items = None;
    ps.items_layer = None;
    ps.erase_pen = 0;
    if kind != Kind::Background || !crate::layers::is_layered(owner) {
        ps.stack = None;
        return None;
    }
    let list = crate::layers::list(owner);
    let k = ps.layer.as_ref().and_then(|l| list.iter().position(|x| &x.id == l)).unwrap_or(list.len() - 1);
    let l = list[k].clone();
    ps.layer = Some(l.id.clone());
    ps.erase_pen = if k == 0 { 0 } else { CLEAR };
    let key = std::sync::Arc::as_ptr(&p.files) as usize;
    if ps.stack.as_ref().is_none_or(|s| s.0 != key || s.1 != l.id) {
        if ps.stack.as_ref().is_some_and(|s| s.1 != l.id) {
            ps.item = None;
            ps.sel = None;
        }
        let items = l.is_stamps().then(|| crate::layers::stamps_pens(p, l.items(), w, h));
        ps.stack = crate::layers::stack(p, owner, &l.id).ok().map(|(b, a)| (key, l.id.clone(), b, a, items));
    }
    let pens = match &l.content {
        Content::Stamps(items) => {
            ps.items = Some(items.clone());
            ps.items_layer = Some((owner["id"].as_str().unwrap_or("").to_owned(), l.id.clone()));
            if ps.item.is_some_and(|i| i >= items.len()) {
                ps.item = None;
            }
            ps.stack.as_ref().and_then(|s| s.4.clone()).unwrap_or_else(|| crate::layers::stamps_pens(p, items, w, h))
        }
        Content::Picture { path, import } => {
            ps.target = Some((owner["id"].as_str().unwrap_or("").to_owned(), l.id.clone()));
            match images.layer(p, path, import).as_ref() {
                Ok(pens) => crate::layers::fit(pens.clone(), w, h),
                Err(_) => Pens { w, h, px: vec![CLEAR; w * h] },
            }
        }
    };
    Some((l, pens))
}

/// Whether layer `l` can't be drawn on (locked, or an imported picture), saying why above the
/// canvas with what changes it.
fn layer_locked(ui: &mut Ui, h: &mut History, ps: &mut PaintUi, p: &crate::project::Project, bg: &str, l: &crate::layers::Layer) -> bool {
    let warn = ui.visuals().warn_fg_color;
    if l.locked {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(warn, format!("{} is locked, so nothing draws on it.", l.name));
            if ui.button("Unlock").on_hover_text("Unlock the layer to draw on it").clicked()
                && let Ok(q) = crate::layers::set_locked(p, bg, &l.id, false)
            {
                h.apply(q, None);
            }
        });
        return true;
    }
    if l.imported() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(warn, format!("{} is an imported picture, turned into the four shades as it's imported. Drawing on it saves those shades as a picture of its own; the original stays in the project.", l.name));
            if ui.button("Turn it into shades").on_hover_text("Then draw on it; Adjust the picture... won't apply to it any more").clicked() {
                match crate::layers::make_drawn(p, bg, &l.id) {
                    Ok(q) => h.apply(q, None),
                    Err(e) => ps.problem = Some(e),
                }
            }
        });
        return true;
    }
    false
}

/// The tools, the shades and the view settings, then the canvas for `area` of the picture of
/// `owner` (a sprite's or background's JSON).
#[allow(clippy::too_many_arguments)]
pub fn editor(ui: &mut Ui, h: &mut History, images: &mut Images, ps: &mut PaintUi, kind: Kind, owner: &Value, area: Area, onions: &[Onion]) {
    let p = h.present.clone();
    let id = owner["id"].as_str().unwrap_or("").to_owned();
    let source = owner["source"].as_str().unwrap_or("").to_owned();
    let pic = images.picture(&p, &source, owner);
    let Ok(pic) = pic.as_ref() else { return };
    // A layered background draws on its chosen layer, the others shown round it.
    let layer = layered(ps, images, &p, kind, owner, (pic.pens.w, pic.pens.h));
    let pens = match &layer {
        Some((_, pens)) => pens.clone(),
        None => pic.pens.clone(),
    };
    let layer = layer.map(|(l, _)| l);
    let area = paint::clip(&pens, (0, 0, pens.w as i64, pens.h as i64), area);
    if ps.sel.is_some_and(|s| paint::clip(&pens, area, s) != s || s.2 == 0) {
        ps.sel = None;
    }
    let target = ps.sel.unwrap_or(area);
    let stamps = assets::stamps(&p);
    let stamp = ps.stamp.as_ref().and_then(|s| crate::stamps::find(&p, s));
    if stamp.is_none() {
        ps.stamp = None;
    }
    let stamp = stamp.map(|c| if ps.stamp_flip && !c.terrain { c.flipped() } else { c });
    if ps.stamp_variant.is_some_and(|k| stamp.as_ref().is_none_or(|c| k >= c.variants)) {
        ps.stamp_variant = None;
    }

    // A locked layer, or one imported (turned into shades as it's imported), isn't drawn on.
    let locked = match &layer {
        Some(l) => layer_locked(ui, h, ps, &p, &id, l),
        None => !paint::exact(&p, owner),
    };
    if locked && layer.is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, "This picture is turned into the four shades as it's imported, so drawing on it saves those shades in its place. The original picture is kept in the project beside it.");
            if ui.button("Turn it into shades").on_hover_text("Then draw on it; Adjust the picture... won't apply any more").clicked() {
                match assets::make_drawn(&p, kind, &id) {
                    Ok(np) => h.apply(np, None),
                    Err(e) => ps.problem = Some(e),
                }
            }
        });
    }

    // Keys, unless a text field, a menu or a dialog has them.
    let mut clip_act = None;
    if crate::theme::keys_free(ui.ctx()) {
        ui.input(|i| {
            for (k, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4].into_iter().enumerate() {
                if i.key_pressed(key) {
                    ps.pen = k as u8;
                }
            }
            // A press, not a held key's repeats (U and X go back and forth).
            let fresh = |key: egui::Key| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key));
            // A letter picks its tool; one with two (U) goes to the other the second time.
            let hits: Vec<Tool> = TOOLS.iter().filter(|(t, _, key, _)| fresh(*key) && i.modifiers.is_none() && (*t != Tool::Origin || ps.origin.is_some())).map(|t| t.0).collect();
            if let Some(&first) = hits.first() {
                ps.tool = match hits.iter().position(|t| *t == ps.tool) {
                    Some(k) => hits[(k + 1) % hits.len()],
                    None => first,
                };
            }
            if i.key_pressed(egui::Key::Escape) {
                ps.sel = None;
            }
            for e in &i.events {
                match e {
                    egui::Event::Copy => clip_act = Some(ClipAct::Copy),
                    egui::Event::Cut => clip_act = Some(ClipAct::Cut),
                    egui::Event::Paste(t) if t.starts_with(CLIP_TEXT) => clip_act = Some(ClipAct::Paste),
                    _ => {}
                }
            }
            if i.modifiers.shift_only() && fresh(crate::keys::paint::MIRROR) {
                ps.mirror.0 = !ps.mirror.0;
            }
            if i.modifiers.is_none() {
                if fresh(crate::keys::paint::DITHER) {
                    ps.dither = if ps.dither.is_some() { None } else { Some(second_shade(ps)) };
                }
                if fresh(crate::keys::paint::SWAP) {
                    std::mem::swap(&mut ps.pen, &mut ps.alt);
                }
                if ps.tool == Tool::PatternBrush {
                    // The pattern brush steps through its own sizes.
                    let sizes = crate::stamps::BRUSH_SIZES;
                    let k = sizes.iter().position(|&n| n == ps.pattern_size).unwrap_or(0);
                    if i.key_pressed(egui::Key::OpenBracket) {
                        ps.pattern_size = sizes[k.saturating_sub(1)];
                    }
                    if i.key_pressed(egui::Key::CloseBracket) {
                        ps.pattern_size = sizes[(k + 1).min(sizes.len() - 1)];
                    }
                } else {
                    if i.key_pressed(egui::Key::OpenBracket) {
                        ps.size = (ps.size - 1).max(1);
                    }
                    if i.key_pressed(egui::Key::CloseBracket) {
                        ps.size = (ps.size + 1).min(3);
                    }
                }
            }
        });
    }

    // What the eraser, Clear and moves leave; and what's seen, for tools that go by it.
    let empty = ps.erase_pen;
    let seen = || match &ps.stack {
        Some((_, _, below, above, _)) if layer.is_some() => crate::layers::compose(below, &pens, above),
        _ => pens.clone(),
    };
    let seen_now = (layer.is_some() && ps.sample_all).then(seen);
    // The chosen tool's options, then what acts on the selection, then the view, in one bar.
    let mut changed: Option<Pens> = None;
    let mut rotated: Option<Pens> = None;
    ui.horizontal_wrapped(|ui| {
        // Rows as tall as a stamp's picture in them, whatever the tool: the picture below
        // never moves as tools change.
        ui.spacing_mut().interact_size.y = 24.0;
        let tool_name = TOOLS.iter().find(|t| t.0 == ps.tool).map_or("", |t| t.1);
        ui.label(egui::RichText::new(tool_name).strong());
        ui.add_space(4.0);
        let lines = matches!(ps.tool, Tool::Pencil | Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse);
        if lines {
            ui.label(egui::RichText::new("Brush").color(crate::theme::palette(ui).weak));
            for n in 1..=3 {
                let r = ui.selectable_label(ps.size == n, format!("{n}")).on_hover_text("The brush's size in pixels (keys [ and ])");
                let name = format!("Brush size {n}");
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ps.size == n, &name));
                if r.clicked() {
                    ps.size = n;
                }
            }
        }
        if ps.tool == Tool::Terrain {
            for (erase, name, tip) in [(false, "Paint", "Paint the terrain: its edges and corners fit the cells round"), (true, "Erase", "Take the terrain off, putting its ground back")] {
                if ui.selectable_label(ps.terrain_erase == erase, name).on_hover_text(tip).clicked() {
                    ps.terrain_erase = erase;
                }
            }
        }
        if ps.tool == Tool::PatternBrush {
            ui.label(egui::RichText::new("Brush").color(crate::theme::palette(ui).weak));
            for n in crate::stamps::BRUSH_SIZES {
                let r = ui.selectable_label(ps.pattern_size == n, format!("{n}")).on_hover_text("The brush's size in pixels (keys [ and ]); the pattern lines up however big");
                let name = format!("Brush size {n}");
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ps.pattern_size == n, &name));
                if r.clicked() {
                    ps.pattern_size = n;
                }
            }
        }
        if matches!(ps.tool, Tool::Pencil | Tool::Eraser) {
            ui.checkbox(&mut ps.perfect, "Pixel-perfect").on_hover_text("The pencil and eraser leave no doubled corners on curves (a 1-pixel brush)");
        }
        if matches!(ps.tool, Tool::Rect | Tool::Ellipse) {
            ui.checkbox(&mut ps.filled, "Filled");
        }
        if layer.as_ref().is_some_and(|l| !l.is_stamps()) && matches!(ps.tool, Tool::Fill | Tool::Pick | Tool::Select) {
            ui.checkbox(&mut ps.sample_all, "Sample all layers").on_hover_text("Fill, Pick a shade and Make a stamp go by what's seen, every layer, instead of this layer alone");
        }
        if matches!(ps.tool, Tool::Pencil | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Fill) {
            let mut on = ps.dither.is_some();
            if ui.checkbox(&mut on, "Dither").on_hover_text("Lay a checker of the chosen shade and another: more tones from four shades (key D)").changed() {
                ps.dither = on.then_some(second_shade(ps));
            }
            if let Some(d) = &mut ps.dither {
                let l = ui.label("with").id;
                let mut k = *d as usize;
                ComboBox::from_id_salt(("dither", &id))
                    .selected_text(crate::script_ui::PENS[k])
                    .show_index(ui, &mut k, 4, |i| crate::script_ui::PENS[i])
                    .labelled_by(l);
                *d = k as u8;
            }
        }
        if lines || ps.tool == Tool::Fill {
            for (on, glyph, name) in [(&mut ps.mirror.0, crate::icons::FLIP, "Mirror left-right (Shift+M)"), (&mut ps.mirror.1, crate::icons::FLIP_VERTICAL, "Mirror top-bottom")] {
                let r = ui.add(egui::Button::selectable(*on, crate::theme::icon(glyph).size(crate::theme::size::ICON)));
                let label = name.trim_end_matches(" (Shift+M)");
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label));
                let tip = format!("{name}: draw on both sides of the middle");
                if crate::theme::hint(r, &tip).on_hover_text(&tip).clicked() {
                    *on = !*on;
                }
            }
        }
        if matches!(ps.tool, Tool::Stamp | Tool::Pattern | Tool::PatternBrush | Tool::Terrain) || !stamps.is_empty() && ps.stamp.is_some() {
            let selected = ps.sel.map(|s| paint::copy(&pens, s));
            stamp_options(ui, h, images, ps, &p, &stamps, stamp.as_ref(), kind == Kind::Background, selected.as_ref());
        }
        if ps.items.is_some() {
            item_options(ui, h, ps);
        } else {
            ui.separator();
            // What acts on the selection (or everything): the transforms in a menu.
            let what = if ps.sel.is_some() { "the selection" } else { "everything" };
            let mut act = |f: &dyn Fn(&mut Pens)| {
                let mut n = pens.clone();
                f(&mut n);
                changed = Some(n);
            };
            let stay = egui::containers::menu::MenuConfig::default().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            let m = egui::containers::menu::MenuButton::new((crate::theme::icon(crate::icons::TRANSFORM), "Transform")).config(stay).ui(ui, |ui| {
                ui.weak(format!("On {what}"));
                if ui.button("Flip left-right").clicked() {
                    act(&|n| paint::mirror(n, target, true));
                }
                if ui.button("Flip top-bottom").clicked() {
                    act(&|n| paint::mirror(n, target, false));
                }
                ui.horizontal(|ui| {
                    ui.label("Shift a pixel");
                    for (name, dx, dy, arrow) in [("Shift left", -1, 0, "←"), ("Shift right", 1, 0, "→"), ("Shift up", 0, -1, "↑"), ("Shift down", 0, 1, "↓")] {
                        let r = ui.button(arrow).on_hover_text(format!("{name}: what goes off one side comes in at the other"));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                        if r.clicked() {
                            act(&|n| paint::shift(n, target, dx, dy));
                        }
                    }
                });
                let square = target.2 == target.3;
                for (name, cw) in [("Rotate right", true), ("Rotate left", false)] {
                    let r = ui.add_enabled(ps.sel.is_some() || square, egui::Button::new(name)).on_hover_text(format!("A quarter turn of {what}")).on_disabled_hover_text("Select part of the picture to turn it");
                    if r.clicked() {
                        let mut n = pens.clone();
                        let s = paint::rotate(&mut n, area, target, cw, empty);
                        if ps.sel.is_some() {
                            ps.sel = (s.2 > 0 && s.3 > 0).then_some(s);
                        }
                        rotated = Some(n);
                    }
                }
                if ui.button("Outline").on_hover_text(format!("The chosen shade round what's drawn in {what} (anything not shade 0)")).clicked() {
                    act(&|n| paint::outline(n, area, target, ps.pen, empty));
                }
                ui.separator();
                // Buttons, not a drop-down: its list would lie outside the menu, which closes then.
                ui.horizontal(|ui| {
                    ui.label("Replace shade");
                    for (k, colour) in (0..4u8).map(crate::images::shade).enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(20.0, 18.0), Sense::click());
                        let name = format!("Replace shade {k}");
                        let on = ps.replace_from == k as u8;
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
                        ui.painter().rect_filled(r, 3.0, colour);
                        if on {
                            ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0, crate::theme::palette(ui).accent), StrokeKind::Outside);
                        }
                        if resp.on_hover_text(crate::script_ui::PENS[k]).clicked() {
                            ps.replace_from = k as u8;
                        }
                    }
                });
                let whole = (0, 0, pens.w as i64, pens.h as i64);
                let every = kind == Kind::Sprite && ps.every_frame && ps.sel.is_none();
                if ui.button("with the chosen one").on_hover_text(format!("In {}", if every { "every frame" } else { what })).clicked() {
                    let (from, to) = (ps.replace_from, ps.pen);
                    if every {
                        act(&|n| paint::replace(n, whole, whole, from, to));
                    } else {
                        act(&|n| paint::replace(n, area, target, from, to));
                    }
                }
                if kind == Kind::Sprite && ps.sel.is_none() {
                    ui.checkbox(&mut ps.every_frame, "in every frame");
                }
            });
            m.0.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Transform"));
            crate::theme::hint(m.0, "Flip, shift, turn, outline and replace shades: of the selection, or everything");
            if let Some(s) = ps.sel {
                let tip = if empty == crate::layers::CLEAR { "Make the selection see-through" } else { "Shade 0 in the selection" };
                if ui.button("Clear").on_hover_text(tip).clicked() {
                    act(&|n| paint::clear(n, area, target, empty));
                }
                if ps.can_animate && ui.button("Animate this area").on_hover_text("Make the selection an animated area: frames drawn over the background, played in the game (water, torches)").clicked() {
                    ps.animate = Some(s);
                }
                if ui.button("Make a stamp").on_hover_text("Keep the selection as a stamp, to draw with (Stamp) or fill with (Pattern fill)").clicked() {
                    // From the layer alone, or from what's seen.
                    let from = seen_now.as_ref().unwrap_or(&pens);
                    let (np, path) = assets::add_stamp(&p, &paint::copy(from, s));
                    h.apply(np, None);
                    ps.stamp = Some(path);
                    ps.tool = Tool::Stamp;
                }
                if ui.button("Copy").on_hover_text("Ctrl+C; paste it into any frame, sprite or background with Ctrl+V").clicked() {
                    clip_act = Some(ClipAct::Copy);
                }
                if ui.button("Deselect").on_hover_text("Esc").clicked() {
                    ps.sel = None;
                }
            }
            if ui.ctx().data(|d| d.get_temp::<Pens>(egui::Id::unique(CLIP_ID)).is_some()) && ui.button("Paste").on_hover_text("Ctrl+V: what was copied, at the top-left (or the selection's), selected to drag into place").clicked() {
                clip_act = Some(ClipAct::Paste);
            }
        }
        // The view, at the right (on a row of its own when there's no room).
        if ui.available_size_before_wrap().x < VIEW_BAR {
            ui.end_row();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            view_bar(ui, ps, kind, area, !onions.is_empty());
        });
    });
    if let Some(n) = changed.or(rotated)
        && !locked
    {
        save(h, ps, kind, &id, &n, None);
    }
    // Copy, cut and paste: the pixels are kept in the editor (for any frame, sprite or
    // background), and the system clipboard gets a line of text saying so, so that a picture
    // copied in another program afterwards is pasted as a picture (the import window), not this.
    let clip_id = egui::Id::unique(CLIP_ID);
    match clip_act {
        Some(ClipAct::Copy | ClipAct::Cut) if let Some(s) = ps.sel => {
            let c = paint::copy(&pens, s);
            ui.ctx().copy_text(format!("{CLIP_TEXT} {}x{}", c.w, c.h));
            ui.ctx().data_mut(|d| d.insert_temp(clip_id, c));
            if clip_act == Some(ClipAct::Cut) && !locked {
                let mut n = pens.clone();
                paint::clear(&mut n, area, s, empty);
                save(h, ps, kind, &id, &n, None);
            }
        }
        Some(ClipAct::Paste) if !locked => {
            if let Some(c) = ui.ctx().data(|d| d.get_temp::<Pens>(clip_id)) {
                // At the selection's top-left, else the top-left of the frame; selected, so it
                // can be dragged into place.
                let at = ps.sel.map_or((area.0, area.1), |s| (s.0, s.1));
                let mut n = pens.clone();
                paint::paste(&mut n, area, &c, at);
                save(h, ps, kind, &id, &n, None);
                let s = paint::clip(&pens, area, (at.0, at.1, c.w as i64, c.h as i64));
                ps.sel = (s.2 > 0 && s.3 > 0).then_some(s);
                ps.tool = Tool::Select;
            }
        }
        _ => {}
    }
    if let Some(m) = &ps.problem {
        crate::theme::message(ui, crate::theme::Tone::Error, m.clone());
    }

    // The tools and shades at the left, the picture beside them.
    ui.horizontal_top(|ui| {
        tool_palette(ui, ps);
        ui.add_space(4.0);
        // The picture fits beside the stamps' room whatever the tool, so choosing a stamp
        // tool never zooms it out under the pointer.
        let w = (ui.available_width() - STAMP_PALETTE_W - 12.0).max(120.0);
        ui.vertical(|ui| {
            ui.set_max_width(w);
            canvas(ui, h, images, ps, kind, &id, &pens, area, onions, locked, stamp.as_ref())
        });
        if matches!(ps.tool, Tool::Stamp | Tool::Pattern | Tool::PatternBrush | Tool::Terrain) {
            ui.add_space(8.0);
            stamp_palette(ui, images, ps, &p);
        }
    });
    new_terrain_dialog(ui, h, images, ps, &p);
}

/// What the New terrain dialog has chosen so far.
#[derive(Clone, Debug)]
pub struct NewTerrain {
    pub name: String,
    /// The pattern of its middle: a stamp's path.
    pub fill: Option<String>,
    pub edge: crate::stamps::Edge,
    /// Its cells: 8 or 16 pixels.
    pub cell: i64,
    pub ground: Option<String>,
    pub solid: bool,
}

impl NewTerrain {
    /// The dialog as it opens: the first ground to hand its middle and its ground.
    fn new(p: &crate::project::Project) -> NewTerrain {
        let grounds = ground_stamps(p);
        let grass = grounds.iter().find(|g| g.0 == "stamps/grass.png").or(grounds.first()).map(|g| g.0.clone());
        let fill = grounds.iter().find(|g| Some(&g.0) != grass.as_ref()).map(|g| g.0.clone());
        NewTerrain { name: String::new(), fill, edge: crate::stamps::Edge::Outlined, cell: 8, ground: grass, solid: false }
    }
}

/// The stamps that can be a terrain's middle or ground (every pixel painted, not a
/// terrain), the game's first: path and shown name.
fn ground_stamps(p: &crate::project::Project) -> Vec<(String, String)> {
    crate::stamps::palette(p, "").into_iter().flat_map(|s| s.choices).filter(crate::stamps::is_ground).map(|g| (g.path.clone(), if g.from_library() { format!("{}, in the library", g.name) } else { g.name.clone() })).collect()
}

/// The New terrain dialog: a terrain made from a pattern and a rim, its pieces always lined
/// up (`stamps::make_terrain`), shown painted on its ground before it's made.
fn new_terrain_dialog(ui: &mut Ui, h: &mut History, images: &mut Images, ps: &mut PaintUi, p: &crate::project::Project) {
    let Some(mut nt) = ps.new_terrain.take() else { return };
    let grounds = ground_stamps(p);
    let shown = |g: Option<&str>| g.map_or("None".to_owned(), |g| grounds.iter().find(|(p, _)| p == g).map_or(g.to_owned(), |(_, n)| n.clone()));
    let mut open = true;
    egui::Modal::new(egui::Id::unique("new-terrain")).show(ui.ctx(), |ui| {
        ui.set_width(380.0);
        ui.heading("New terrain");
        ui.label("A path, water or anything with edges, for the terrain brush: pick its middle and its edge, and its corners are made to fit.");
        ui.add_space(6.0);
        egui::Grid::new("new-terrain-grid").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            let l = ui.label("Terrain name").id;
            let r = ui.add(egui::TextEdit::singleline(&mut nt.name).hint_text("Sand, a moat, a hedge").desired_width(200.0)).labelled_by(l);
            crate::theme::first_focus(&r);
            ui.end_row();
            let l = ui.label("Middle").id;
            ComboBox::from_id_salt("new-terrain-fill")
                .selected_text(shown(nt.fill.as_deref()))
                .width(200.0)
                .show_ui(ui, |ui| {
                    for (path, name) in &grounds {
                        ui.selectable_value(&mut nt.fill, Some(path.clone()), name);
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text("The pattern inside it: any stamp that paints every pixel");
            ui.end_row();
            let l = ui.label("Edge").id;
            ComboBox::from_id_salt("new-terrain-edge")
                .selected_text(nt.edge.name())
                .width(200.0)
                .show_ui(ui, |ui| {
                    for e in crate::stamps::Edge::ALL {
                        ui.selectable_value(&mut nt.edge, e, e.name()).on_hover_text(e.about());
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text(nt.edge.about());
            ui.end_row();
            let l = ui.label("Cells").id;
            ui.horizontal(|ui| {
                for n in [8, 16] {
                    ui.radio_value(&mut nt.cell, n, format!("{n} pixels"));
                }
            })
            .response
            .labelled_by(l)
            .on_hover_text("The grid the terrain brush paints on: 16 for wide paths and big ponds");
            ui.end_row();
            let l = ui.label("Ground").id;
            ComboBox::from_id_salt("new-terrain-ground")
                .selected_text(shown(nt.ground.as_deref()))
                .width(200.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut nt.ground, None, "None");
                    for (path, name) in &grounds {
                        ui.selectable_value(&mut nt.ground, Some(path.clone()), name);
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text("The ground it lies on: painted round its edges and where it's erased");
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut nt.solid, "Solid").on_hover_text("Each cell of it is a wall in the scene whose walls are shown, as water or rock is");
            ui.end_row();
        });
        // The preview: a shape painted with it on its ground, and its sheet.
        if let Some(fill) = nt.fill.as_deref().and_then(|f| crate::stamps::find(p, f)) {
            let (pens, mask) = crate::stamps::make_terrain(&fill, nt.edge, nt.cell);
            let t = crate::stamps::Choice { path: "new-terrain".into(), name: String::new(), pens, mask, add: None, walls: vec![], variants: 1, terrain: true, ground: None };
            let g = nt.ground.as_deref().and_then(|g| crate::stamps::find(p, g));
            let n = nt.cell;
            let (w, hgt) = (8 * n, 5 * n);
            let area = (0, 0, w, hgt);
            let mut pic = Pens::new(w as usize, hgt as usize);
            if let Some(g) = &g {
                crate::stamps::pattern_fill(&mut pic, area, (0, 0), g, None);
            }
            // A block, a path from it, and a ring round a hole: every piece of the sheet.
            let cells = [(1, 2), (2, 2), (1, 3), (2, 3), (3, 3), (4, 1), (5, 1), (6, 1), (4, 2), (6, 2), (4, 3), (5, 3), (6, 3)];
            crate::stamps::paint_terrain(&mut pic, area, &t, g.as_ref(), &cells, true);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let key = format!("{:?}{}{:?}{:?}", nt.fill, n, nt.edge, nt.ground);
                let hash = { use std::hash::{Hash, Hasher}; let mut s = std::collections::hash_map::DefaultHasher::new(); key.hash(&mut s); s.finish() as usize };
                let z = 192.0 / w as f32;
                let tex = images.texture(ui.ctx(), "new-terrain-preview", hash, || pens_image(&pic, area, false));
                ui.image((tex.id(), vec2(w as f32 * z, hgt as f32 * z))).on_hover_text("Painted with the terrain brush, on its ground");
                let sheet = images.texture(ui.ctx(), "new-terrain-sheet", hash, || choice_image(&t));
                let z = 120.0 / t.pens.w as f32;
                ui.image((sheet.id(), vec2(t.pens.w as f32 * z, t.pens.h as f32 * z))).on_hover_text("Its sheet: the corners, edges and middle, and the inner corners round a hole");
            });
        }
        let taken: Vec<String> = assets::stamps(p).into_iter().map(|s| s.name).collect();
        let ready = crate::theme::check_name(&nt.name, "stamp", taken.iter().map(String::as_str)).and_then(|()| nt.fill.as_ref().map(|_| ()).ok_or_else(|| "Choose a pattern for its middle.".to_owned()));
        match crate::theme::dialog_buttons(ui, "Make it", ready, &[], Some("Cancel")) {
            crate::theme::Pressed::Primary => match crate::stamps::add_terrain(p, &nt.name, nt.fill.as_deref().unwrap_or_default(), nt.edge, nt.cell, nt.ground.as_deref(), nt.solid) {
                Ok((q, path)) => {
                    h.apply(q, None);
                    ps.stamp = Some(path);
                    ps.tool = Tool::Terrain;
                    ps.problem = None;
                    open = false;
                }
                Err(e) => ps.problem = Some(e),
            },
            crate::theme::Pressed::Cancel => open = false,
            _ => {}
        }
    });
    if open {
        ps.new_terrain = Some(nt);
    }
}

/// The room the view's buttons take (`view_bar`), with some to spare.
const VIEW_BAR: f32 = 260.0;

/// The zoom as the bar shows it: whole numbers plainly, others to a place or two.
fn zoom_text(z: f32) -> String {
    if z >= 1.0 && (z - z.round()).abs() < 0.05 {
        format!("{:.0}x", z.round())
    } else if z >= 1.0 {
        format!("{z:.1}x")
    } else {
        format!("{z:.2}x")
    }
}

/// The second shade, for dithering: the one kept for X, unless it's the chosen one.
fn second_shade(ps: &PaintUi) -> u8 {
    if ps.alt != ps.pen {
        ps.alt
    } else if ps.pen == 0 {
        3
    } else {
        0
    }
}

/// The tools, as icons two to a row with their keys, and the four shades under them, two to
/// a row (a click chooses a shade, a right-click makes it the second shade; X swaps the two).
/// Two to a row keeps the column shorter than the canvas, so every shade is in sight.
/// A tool's name and key, as its hint gives them: "Stamp (T)", and for the second tool on a
/// key, "Terrain brush (T again)".
pub fn tool_tip(t: Tool) -> String {
    let Some(&(_, name, key, _)) = TOOLS.iter().find(|o| o.0 == t) else { return String::new() };
    let again = TOOLS.iter().take_while(|o| o.0 != t).any(|o| o.2 == key);
    if again { format!("{name} ({} again)", key.name()) } else { format!("{name} ({})", key.name()) }
}

fn tool_palette(ui: &mut Ui, ps: &mut PaintUi) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let tools: Vec<_> = TOOLS.iter().filter(|t| t.0 != Tool::Origin || ps.origin.is_some()).collect();
        for pair in tools.chunks(2) {
            ui.horizontal(|ui| {
                for &&(t, name, _, glyph) in pair {
                    let r = ui.add(egui::Button::selectable(ps.tool == t, crate::theme::icon(glyph).size(crate::theme::size::ICON)).min_size(vec2(30.0, 28.0)));
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ps.tool == t, name));
                    let tip = tool_tip(t);
                    if crate::theme::hint(r, &tip).on_hover_text(&tip).clicked() {
                        ps.tool = t;
                    }
                }
            });
        }
        ui.add_space(6.0);
        let accent = crate::theme::palette(ui).accent;
        let weak = crate::theme::palette(ui).weak;
        for row in [[0u8, 1], [2, 3]] {
            ui.horizontal(|ui| {
                for k in row {
                    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 22.0), Sense::click());
                    let name = format!("Shade {k}");
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ps.pen == k, &name));
                    let r = r.shrink(2.0);
                    ui.painter().rect_filled(r, 3.0, crate::images::shade(k));
                    if ps.pen == k {
                        ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0, accent), StrokeKind::Outside);
                    } else if ps.alt == k {
                        ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, weak), StrokeKind::Outside);
                    }
                    let tip = format!("{} (key {}). Right-click: the shade to dither with and to swap with (X)", pen_name(k), k + 1);
                    let resp = crate::theme::hint(resp, &tip).on_hover_text(&tip);
                    if resp.clicked() {
                        ps.pen = k;
                    }
                    if resp.secondary_clicked() {
                        ps.alt = k;
                    }
                }
            });
        }
        let r = ui.add(egui::Button::new(crate::theme::icon(crate::icons::SWAP).size(crate::theme::size::ICON)).frame_when_inactive(false).min_size(vec2(62.0, 24.0)));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Swap the shades"));
        if crate::theme::hint(r, "Swap the chosen shade and the second shade (X)").on_hover_text("Swap the chosen shade and the second shade (X)").clicked() {
            std::mem::swap(&mut ps.pen, &mut ps.alt);
        }
    });
}

/// How far stamp `s`, dragged from `from` to `now`, moves: on the snap's grid if there is one.
fn item_offset(s: &crate::layers::Placed, from: (i64, i64), now: (i64, i64), snap: i64) -> (i64, i64) {
    let (x, y) = (s.x + now.0 - from.0, s.y + now.1 - from.1);
    let (x, y) = if snap > 0 { ((x as f64 / snap as f64).round() as i64 * snap, (y as f64 / snap as f64).round() as i64 * snap) } else { (x, y) };
    (x - s.x, y - s.y)
}

/// The stamp of `items` under `at`, the top one (where it paints, not its see-through pixels).
pub fn item_at(p: &crate::project::Project, items: &[crate::layers::Placed], at: (i64, i64)) -> Option<usize> {
    items.iter().enumerate().rev().find(|(_, s)| {
        crate::layers::placed_choice(p, s).is_some_and(|c| {
            let (x, y) = (at.0 - s.x, at.1 - s.y);
            x >= 0 && y >= 0 && (x as usize) < c.pens.w && (y as usize) < c.pens.h && c.mask[y as usize * c.pens.w + x as usize]
        })
    }).map(|(k, _)| k)
}

/// `q` with the walls stamp `s` brings moved in the scene shown, from where it was to (dx, dy)
/// from there (an empty `items` change: put down, or taken away with `gone`).
fn move_item_walls(q: crate::project::Project, ps: &PaintUi, s: &crate::layers::Placed, d: Option<(i64, i64)>) -> crate::project::Project {
    let (true, Some((sid, platformer)), Some(rows)) = (ps.stamp_walls, &ps.walls_scene, &ps.walls) else { return q };
    let Some(c) = crate::layers::placed_choice(&q, s) else { return q };
    if c.walls.is_empty() && crate::stamps::walls_of(&q, &s.stamp).is_empty() {
        return q;
    }
    let c = crate::stamps::Choice { walls: if s.flip { crate::stamps::walls_of(&q, &s.stamp).iter().map(|r| r.chars().rev().collect()).collect() } else { crate::stamps::walls_of(&q, &s.stamp) }, ..c };
    let size = (rows.first().map_or(0, |r| r.len()), rows.len());
    let old: Vec<(usize, usize, char)> = crate::stamps::wall_marks(&c, (s.x, s.y), size, *platformer).into_iter().map(|(x, y, _)| (x, y, '.')).collect();
    let mut marks = old;
    if let Some((dx, dy)) = d {
        marks.extend(crate::stamps::wall_marks(&c, (s.x + dx, s.y + dy), size, *platformer));
    }
    let painted = crate::stamps::paint_walls(rows, &marks);
    crate::model::update_scene(&q, sid, |sc| sc["collision"] = serde_json::json!(painted))
}

/// A stamp layer on the canvas: Stamp places a stamp as an item (a library's comes into the
/// game with it), and any other tool picks the stamp under the pointer and drags it.
#[allow(clippy::too_many_arguments)]
fn items_canvas(h: &mut History, ps: &mut PaintUi, stamp: Option<&crate::stamps::Choice>, items: &[crate::layers::Placed], px: (i64, i64), resp: &egui::Response, released: bool, area: Area) {
    let Some((bg, lid)) = ps.items_layer.clone() else { return };
    let p = h.present.clone();
    let down = resp.is_pointer_button_down_on();
    if ps.tool == Tool::Stamp {
        if (resp.clicked() || down) && ps.drag.is_none() {
            ps.drag = Some(Drag::Done);
            let Some(st) = stamp else {
                ps.problem = Some("Choose a stamp first: pick one beside the picture.".into());
                return;
            };
            let at = crate::stamps::place(px, st.size(), ps.stamp_snap);
            let variant = ps.stamp_variant.unwrap_or_else(|| crate::stamps::variant_at(at, st.variants)).min(st.variants.max(1) - 1);
            let placed = crate::layers::Placed { stamp: st.path.clone(), x: at.0, y: at.1, flip: ps.stamp_flip && !st.terrain, variant };
            let mut list = items.to_vec();
            list.push(placed.clone());
            let base = crate::stamps::bring(&p, st);
            match crate::layers::set_items(&base, &bg, &lid, list) {
                Ok(q) => {
                    let q = move_item_walls(q, ps, &placed, Some((0, 0)));
                    h.apply(q, None);
                    ps.item = Some(items.len());
                    ps.problem = None;
                }
                Err(e) => ps.problem = Some(e),
            }
        }
        if released && !down {
            ps.drag = None;
        }
        return;
    }
    if down && ps.drag.is_none() {
        ps.strokes += 1;
        ps.item = item_at(&p, items, px);
        ps.drag = Some(match ps.item {
            Some(k) => Drag::Item { from: px, k },
            None => Drag::Done,
        });
        if ps.item.is_none() && ps.tool != Tool::Select {
            ps.problem = Some("This is a stamp layer: Stamp places stamps on it, and a click picks one up to move. To draw on it, Turn into pixels (in Layers).".into());
        }
    } else if down && let Some(Drag::Item { from, k }) = ps.drag {
        let (dx, dy) = item_offset(&items[k], from, px, ps.stamp_snap);
        let mut moved = items.to_vec();
        moved[k].x += dx;
        moved[k].y += dy;
        ps.work = Some(crate::layers::stamps_pens(&p, &moved, area.2 as usize, area.3 as usize));
    }
    if released && !down {
        if let Some(Drag::Item { from, k }) = ps.drag.take() {
            let (dx, dy) = item_offset(&items[k], from, px, ps.stamp_snap);
            if (dx, dy) != (0, 0) {
                let mut moved = items.to_vec();
                moved[k].x += dx;
                moved[k].y += dy;
                if let Ok(q) = crate::layers::set_items(&p, &bg, &lid, moved) {
                    h.apply(move_item_walls(q, ps, &items[k], Some((dx, dy))), None);
                }
            }
        }
        ps.work = None;
        ps.drag = None;
    }
}

/// What can be done to a stamp layer's stamp chosen: flip it, put it in front or behind,
/// copy it, delete it (also the Delete key; the arrows nudge it, Shift by 8).
fn item_options(ui: &mut Ui, h: &mut History, ps: &mut PaintUi) {
    let (Some(items), Some(k), Some((bg, lid))) = (ps.items.clone(), ps.item, ps.items_layer.clone()) else { return };
    let Some(s) = items.get(k).cloned() else { return };
    let p = h.present.clone();
    let set = |h: &mut History, ps: &mut PaintUi, list: Vec<crate::layers::Placed>, walls: Option<(i64, i64)>, item: Option<usize>| {
        if let Ok(q) = crate::layers::set_items(&p, &bg, &lid, list) {
            let q = match walls {
                Some(d) if d == (i64::MIN, i64::MIN) => move_item_walls(q, ps, &s, None),
                Some(d) => move_item_walls(q, ps, &s, Some(d)),
                None => q,
            };
            h.apply(q, None);
            ps.item = item;
        }
    };
    ui.separator();
    ui.label(egui::RichText::new(crate::stamps::name_of(&s.stamp)).strong());
    if ui.button("Flip").on_hover_text("Mirror it left to right").clicked() {
        let mut l = items.clone();
        l[k].flip = !l[k].flip;
        set(h, ps, l, None, Some(k));
    }
    if ui.add_enabled(k + 1 < items.len(), egui::Button::new("To front")).on_hover_text("Over the other stamps on this layer").clicked() {
        let mut l = items.clone();
        let it = l.remove(k);
        l.push(it);
        set(h, ps, l, None, Some(items.len() - 1));
    }
    if ui.add_enabled(k > 0, egui::Button::new("To back")).on_hover_text("Under the other stamps on this layer").clicked() {
        let mut l = items.clone();
        let it = l.remove(k);
        l.insert(0, it);
        set(h, ps, l, None, Some(0));
    }
    if ui.button("Copy").on_hover_text("Another of it beside this one").clicked() {
        let mut l = items.clone();
        l.push(crate::layers::Placed { x: s.x + 8, y: s.y + 8, ..s.clone() });
        set(h, ps, l, None, Some(items.len()));
    }
    let keys = crate::theme::keys_free(ui.ctx());
    let (del, nudge) = ui.input(|i| {
        let step = if i.modifiers.shift { 8 } else { 1 };
        let d = [(egui::Key::ArrowLeft, (-step, 0)), (egui::Key::ArrowRight, (step, 0)), (egui::Key::ArrowUp, (0, -step)), (egui::Key::ArrowDown, (0, step))].into_iter().find(|(key, _)| i.key_pressed(*key)).map(|(_, d)| d);
        (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace), d)
    });
    if crate::theme::danger(ui, "Delete").on_hover_text("Take it off the layer (Delete)").clicked() || (keys && del) {
        let mut l = items.clone();
        l.remove(k);
        set(h, ps, l, Some((i64::MIN, i64::MIN)), None);
    } else if keys && let Some((dx, dy)) = nudge {
        let mut l = items.clone();
        l[k].x += dx;
        l[k].y += dy;
        set(h, ps, l, Some((dx, dy)), Some(k));
    }
}

/// Pick a shade: the layer's (its see-through pixels pick nothing), or what's seen.
fn pick(ps: &mut PaintUi, pens: &Pens, seen: &Pens, px: (i64, i64)) {
    let v = paint::get(if ps.sample_all { seen } else { pens }, px.0, px.1);
    if v != crate::layers::CLEAR {
        ps.pen = v;
    }
}

/// A pen's name for its tooltip: "Pen 0, the lightest".
fn pen_name(k: u8) -> String {
    let what = ["the lightest", "light", "dark", "the darkest"][k as usize & 3];
    format!("Pen {k}, {what}")
}

/// The zoom (out, the zoom shown, in, fit), the pixel grid, and the rest of the view in a
/// menu. Laid out right to left.
fn view_bar(ui: &mut Ui, ps: &mut PaintUi, kind: Kind, area: Area, onions: bool) {
    let stay = egui::containers::menu::MenuConfig::default().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let m = egui::containers::menu::MenuButton::new(crate::theme::icon(crate::icons::DOTS).size(crate::theme::size::ICON)).config(stay).ui(ui, |ui| {
        let mut lcd = !crate::images::greys();
        if ui.checkbox(&mut lcd, "LCD colours").on_hover_text("Show the shades in the green of the console's screen, or untick for greys (every picture in the editor)").changed() {
            crate::images::set_greys(!lcd);
        }
        ui.horizontal(|ui| {
            let l = ui.label("Tile grid every").id;
            ui.add(DragValue::new(&mut ps.tiles).range(0..=64).suffix(" px")).labelled_by(l);
        });
        if kind == Kind::Background && (area.2 > 200 || area.3 > 160) {
            ui.checkbox(&mut ps.screens, "Screens").on_hover_text("Lines where one screen (200x160) ends and the next starts");
        }
        if onions {
            ui.checkbox(&mut ps.onion, "Onion skin (the frames before and after)");
        }
    });
    m.0.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "View options"));
    crate::theme::hint(m.0, "View options: LCD colours, the tile grid, onion skin");
    let r = ui.add(egui::Button::selectable(ps.grid, crate::theme::icon(crate::icons::GRID).size(crate::theme::size::ICON)));
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, ps.grid, "Pixel grid"));
    if crate::theme::hint(r, "Pixel grid (zoomed in far enough)").on_hover_text("Pixel grid").clicked() {
        ps.grid = !ps.grid;
    }
    ui.add_space(6.0);
    if crate::theme::icon_button(ui, crate::icons::FIT, "Fit to the window (Ctrl+0)").clicked() {
        ps.zoom_step(0);
    }
    if crate::theme::icon_button(ui, crate::icons::ZOOM_IN, "Zoom in (Ctrl+=, or Ctrl and the wheel)").clicked() {
        ps.zoom_step(1);
    }
    let z = if ps.zoom > 0.0 { Some(ps.zoom) } else { ps.canvas.map(|c| c.1) };
    let shown = z.map_or("Fit".to_owned(), zoom_text);
    let r = ui.add_sized(vec2(38.0, ui.spacing().interact_size.y), egui::Label::new(egui::RichText::new(shown.clone()).color(crate::theme::palette(ui).weak)));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Zoom {shown}")));
    if crate::theme::icon_button(ui, crate::icons::ZOOM_OUT, "Zoom out (Ctrl+-)").clicked() {
        ps.zoom_step(-1);
    }
}

/// The stamp chosen, its picture, snap and flip, and for one of the game's, its name
/// (renamed as typed), Save to My library and Delete stamp.
#[allow(clippy::too_many_arguments)]
fn stamp_options(ui: &mut Ui, h: &mut History, images: &mut Images, ps: &mut PaintUi, p: &crate::project::Project, stamps: &[assets::Stamp], stamp: Option<&crate::stamps::Choice>, background: bool, selected: Option<&Pens>) {
    match stamp {
        Some(c) => {
            let one = c.piece(ps.stamp_variant.unwrap_or(0));
            let t = images.texture(ui.ctx(), &format!("stamp:{}", c.path), choice_hash(&one), || choice_image(&one));
            let z = (24.0 / one.pens.w.max(one.pens.h) as f32).clamp(1.0, 4.0);
            ui.image((t.id(), vec2(one.pens.w as f32 * z, one.pens.h as f32 * z)));
            if c.from_library() {
                ui.label(format!("{}, from the library", c.name)).on_hover_text("Painting with it copies it into the game's stamps");
            }
        }
        None => {
            ui.weak("Pick a stamp beside the picture").on_hover_text("Or select part of the picture and Make a stamp");
        }
    }
    if let Some(c) = stamp {
        terrain_options(ui, h, ps, p, c, background);
    }
    if ps.tool == Tool::Terrain {
        // The rest is for stamps: a terrain paints on its own grid, its pieces as they are.
        // The game's own terrain's name, Save and Delete wait in a menu, out of the way.
        if stamp.is_some_and(|c| !c.from_library()) {
            let m = ui.menu_button(crate::theme::icon(crate::icons::DOTS), |ui| {
                ui.set_min_width(220.0);
                ui.vertical(|ui| game_stamp_options(ui, h, ps, p, stamps, stamp));
            });
            m.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "More for this terrain"));
            crate::theme::hint(m.response, "More for this terrain: its name, Save to My library, Delete");
        }
        return;
    }
    // (Patterns line up with the picture's top-left anyway.)
    if !matches!(ps.tool, Tool::Pattern | Tool::PatternBrush) {
        let l = ui.label("Snap").id;
        let shown = |v: i64| if v == 0 { "Off".to_owned() } else { format!("{v} pixels") };
        ComboBox::from_id_salt("stamp-snap")
            .selected_text(shown(ps.stamp_snap))
            .show_ui(ui, |ui| {
                for v in [0, 8, 16] {
                    ui.selectable_value(&mut ps.stamp_snap, v, shown(v));
                }
            })
            .response
            .labelled_by(l)
            .on_hover_text("Put stamps on a grid of 8 or 16 pixels, for tiles that line up");
    }
    let r = ui.add(egui::Button::selectable(ps.stamp_flip, crate::theme::icon(crate::icons::FLIP).size(crate::theme::size::ICON)));
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, ps.stamp_flip, "Flip the stamp"));
    if r.on_hover_text("Flip the stamp: paint it mirrored left to right").clicked() {
        ps.stamp_flip = !ps.stamp_flip;
    }
    if let Some(c) = stamp {
        stamp_variants(ui, h, ps, p, c, selected);
        stamp_walls(ui, h, images, ps, p, c, background);
    }
    game_stamp_options(ui, h, ps, p, stamps, stamp);
}

/// A terrain's options, or the switch that makes one of the game's stamps a terrain (when
/// its picture is a sheet of 5 by 3 cells): ticked, the terrain brush takes it up.
fn terrain_options(ui: &mut Ui, h: &mut History, ps: &mut PaintUi, p: &crate::project::Project, c: &crate::stamps::Choice, background: bool) {
    let mine = !c.from_library();
    if mine && crate::stamps::terrain_sheet(c.size()) {
        let mut on = c.terrain;
        if ui.checkbox(&mut on, "Terrain").on_hover_text("Paint it with the terrain brush: its picture is a sheet of 5 by 3 cells, the corners, edges and middle on the left, the inner corners round a hole on the right").changed() {
            h.apply(crate::stamps::set_terrain(p, &c.path, on, c.ground.as_deref()), None);
            ps.tool = if on { Tool::Terrain } else { Tool::Stamp };
        }
    }
    if !c.terrain || ps.tool != Tool::Terrain {
        return;
    }
    // Its walls: solid or not, for the game's own; painted into the scene shown.
    let wall = crate::stamps::terrain_wall(c);
    if mine {
        let mut solid = wall != '.';
        if ui.checkbox(&mut solid, "Solid").on_hover_text("Each cell of it is a wall in the scene whose walls are shown, as water or rock is").changed() {
            let walls: Vec<String> = if solid { vec!["#".into()] } else { vec![] };
            h.apply(crate::stamps::set_walls(p, &c.path, &walls), None);
        }
    }
    if wall != '.' {
        walls_into(ui, ps, p, background);
    }
    // Its ground: one of the stamps to hand that isn't a terrain and paints every pixel, its
    // own set's first.
    let mut sets = crate::stamps::palette(p, "");
    if let Some(k) = sets.iter().position(|s| s.choices.iter().any(|x| x.path == c.path)) {
        let own = sets.remove(k);
        sets.insert(0, own);
    }
    let grounds: Vec<(String, String)> = sets.into_iter().flat_map(|s| s.choices).filter(crate::stamps::is_ground).map(|g| (g.path.clone(), if g.from_library() { format!("{}, in the library", g.name) } else { g.name.clone() })).collect();
    let shown = |g: Option<&str>| g.map_or("None".to_owned(), |g| grounds.iter().find(|(p, _)| p == g).map_or_else(|| crate::stamps::find(p, g).map_or(g.to_owned(), |c| c.name), |(_, n)| n.clone()));
    if !mine {
        ui.label(format!("Ground: {}", shown(c.ground.as_deref()))).on_hover_text("The ground it lies on: painted round its edges and where it's erased");
        return;
    }
    let l = ui.label("Ground").id;
    let mut picked = c.ground.clone();
    ComboBox::from_id_salt("terrain-ground")
        .selected_text(shown(picked.as_deref()))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut picked, None, "None");
            for (path, name) in &grounds {
                ui.selectable_value(&mut picked, Some(path.clone()), name);
            }
        })
        .response
        .labelled_by(l)
        .on_hover_text("The ground it lies on: painted round its edges and where it's erased");
    if picked != c.ground {
        h.apply(crate::stamps::set_terrain(p, &c.path, true, picked.as_deref()), None);
    }
}

/// For one of the game's stamps: its name (renamed as typed), Save to My library and Delete
/// stamp.
fn game_stamp_options(ui: &mut Ui, h: &mut History, ps: &mut PaintUi, p: &crate::project::Project, stamps: &[assets::Stamp], stamp: Option<&crate::stamps::Choice>) {
    // The game's own: its name, renamed when typed (as the field is left or Enter pressed).
    let Some(path) = ps.stamp.clone().filter(|_| stamp.is_some_and(|c| !c.from_library())) else { return };
    let shown = stamps.iter().find(|t| t.path == path).map_or(String::new(), |t| t.name.clone());
    if ps.stamp_name.as_ref().is_none_or(|(p, _)| p != &path) {
        ps.stamp_name = Some((path.clone(), shown.clone()));
    }
    let l = ui.label("Stamp name").id;
    let text = &mut ps.stamp_name.as_mut().unwrap().1;
    let r = ui.add(egui::TextEdit::singleline(text).desired_width(110.0)).labelled_by(l);
    if r.lost_focus() && *text != shown {
        match assets::rename_stamp(p, &path, text) {
            Ok((np, new)) => {
                h.apply(np, None);
                ps.stamp = Some(new);
                ps.problem = None;
            }
            Err(e) => {
                ps.problem = Some(e);
                ps.stamp_name = None;
            }
        }
    }
    if ui.button("Save to My library").on_hover_text("Keep a copy in My library's stamps, for every game of yours").clicked() {
        ps.save_stamp = Some(path.clone());
    }
    let users = crate::layers::stamp_users(p, &path);
    if !users.is_empty() {
        ui.weak(format!("Placed on the stamp layers of {}: take it off them to delete it.", users.join(", ")));
    } else if crate::theme::danger(ui, if ps.tool == Tool::Terrain { "Delete terrain" } else { "Delete stamp" }).clicked() {
        h.apply(p.with_file(&path, None).with_file(&crate::stamps::beside(&path), None), None);
        ps.stamp = None;
    }
}

/// The chosen stamp's variants: which is painted (any, chosen by the place, or one), and for
/// the game's stamps, the selection added as one or the one chosen removed.
fn stamp_variants(ui: &mut Ui, h: &mut History, ps: &mut PaintUi, p: &crate::project::Project, c: &crate::stamps::Choice, selected: Option<&Pens>) {
    if c.variants > 1 {
        let l = ui.label("Variant").id;
        let shown = |v: Option<usize>| v.map_or(format!("Any of {}", c.variants), |k| format!("{}", k + 1));
        ComboBox::from_id_salt("stamp-variant")
            .selected_text(shown(ps.stamp_variant))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut ps.stamp_variant, None, shown(None));
                for k in 0..c.variants {
                    ui.selectable_value(&mut ps.stamp_variant, Some(k), shown(Some(k)));
                }
            })
            .response
            .labelled_by(l)
            .on_hover_text("Any: each stamp is one of its pictures, chosen by where it lands, so a field doesn't look tiled");
    }
    if c.from_library() {
        return;
    }
    if let Some(k) = ps.stamp_variant
        && crate::theme::danger(ui, "Remove this variant").clicked()
        && let Some(q) = crate::stamps::remove_variant(p, &c.path, k)
    {
        h.apply(q, None);
        ps.stamp_variant = None;
    }
    if let Some(sel) = selected
        && (sel.w, sel.h) == c.size()
        && ui.button("Add as a variant").on_hover_text("Keep the selection as another picture of this stamp: stamps then paint one or the other").clicked()
        && let Some(q) = crate::stamps::add_variant(p, &c.path, sel)
    {
        h.apply(q, None);
    }
}

/// The chosen stamp's walls: the **Stamp walls** menu (its cells, a click changing one, for the
/// game's stamps), and whether stamping paints them into the scene shown over the picture.
fn stamp_walls(ui: &mut Ui, h: &mut History, images: &mut Images, ps: &mut PaintUi, p: &crate::project::Project, c: &crate::stamps::Choice, background: bool) {
    let has = c.walls.iter().any(|r| r.chars().any(|ch| ch != '.'));
    let stay = egui::containers::menu::MenuConfig::default().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let m = egui::containers::menu::MenuButton::new("Stamp walls").config(stay).ui(ui, |ui| {
        // The game's own, as stored (the flip is only how it's painted).
        let base = crate::stamps::find(p, &c.path).unwrap_or_else(|| c.clone()).piece(0);
        let walls = if base.walls.is_empty() { crate::stamps::open_walls((base.pens.w, base.pens.h)) } else { base.walls.clone() };
        let editable = !base.from_library();
        // One-way and ladder cells only matter in a game with a platformer.
        let platformer = crate::model::scenes(p).iter().any(|s| s.scene["type"] == "platformer");
        ui.label(match (editable, platformer) {
            (false, _) => "Draw with it once to change its walls.",
            (true, true) => "Click a cell: open, solid, one-way (-), ladder (H; one-way and ladders in platformers).",
            (true, false) => "Click a cell: open or solid.",
        });
        let cell = 24.0;
        let size = vec2(walls[0].len() as f32 * cell, walls.len() as f32 * cell);
        // In a row: a menu's own layout would stretch it to the menu's width.
        let (rect, resp) = ui.horizontal(|ui| ui.allocate_exact_size(size, Sense::click())).inner;
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The stamp's walls"));
        let z = cell / 8.0;
        let t = images.texture(ui.ctx(), &format!("stamp-walls:{}", base.path), choice_hash(&base), || choice_image(&base));
        ui.painter().rect_filled(rect, 0.0, crate::images::shade(0));
        ui.painter().image(t.id(), Rect::from_min_size(rect.min, vec2(base.pens.w as f32 * z, base.pens.h as f32 * z)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        for (r, row) in walls.iter().enumerate() {
            for (k, ch) in row.chars().enumerate() {
                let cr = Rect::from_min_size(rect.min + vec2(k as f32 * cell, r as f32 * cell), vec2(cell, cell));
                ui.painter().rect_stroke(cr, 0.0, Stroke::new(1.0, Color32::from_white_alpha(60)), StrokeKind::Inside);
                if ch != '.' {
                    ui.painter().rect_filled(cr, 0.0, Color32::from_rgba_unmultiplied(220, 40, 40, 90));
                    ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::monospace(14.0), Color32::WHITE);
                }
            }
        }
        if editable
            && resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let at = (((pos.x - rect.min.x) / cell) as usize, ((pos.y - rect.min.y) / cell) as usize);
            let next = crate::stamps::cycle(&walls, (base.pens.w, base.pens.h), at, platformer);
            h.apply(crate::stamps::set_walls(p, &base.path, &next), None);
        }
    });
    m.0.on_hover_text("The walls the stamp brings: stamped in a background shown with a scene's walls, it paints them into that scene");
    if has {
        walls_into(ui, ps, p, background);
    }
}

/// Whether painting with a stamp or terrain paints its walls into the scene shown.
fn walls_into(ui: &mut Ui, ps: &mut PaintUi, p: &crate::project::Project, background: bool) {
    match &ps.walls_scene {
        Some((sid, _)) => {
            let name = crate::model::scene_by_id(p, sid).map_or(sid.clone(), |s| s.name().to_owned());
            ui.checkbox(&mut ps.stamp_walls, format!("Paint its walls into {name}")).on_hover_text("Stamping it paints its walls into the scene's walls too, in the same undo step");
        }
        None if background => {
            ui.weak("Show a scene's walls (beside) to paint its walls too.");
        }
        None => {}
    }
}

/// How wide the stamp palette is.
const STAMP_PALETTE_W: f32 = 156.0;
/// A stamp's card in the palette.
const STAMP_CARD: Vec2 = vec2(48.0, 48.0);

/// A stamp's picture, its see-through pixels clear.
fn choice_image(c: &crate::stamps::Choice) -> ColorImage {
    let mut img = pens_image(&c.pens, (0, 0, c.pens.w as i64, c.pens.h as i64), false);
    for (px, &on) in img.pixels.iter_mut().zip(&c.mask) {
        if !on {
            *px = Color32::TRANSPARENT;
        }
    }
    img
}

fn choice_hash(c: &crate::stamps::Choice) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::images::hash_pens(&c.pens).hash(&mut h);
    c.mask.hash(&mut h);
    h.finish() as usize
}

/// The Stamp tool's palette: every stamp to hand by set (`stamps::palette`), with a search.
/// A click chooses one; a library's is copied into the game by the first stroke with it.
fn stamp_palette(ui: &mut Ui, images: &mut Images, ps: &mut PaintUi, p: &crate::project::Project) {
    ui.vertical(|ui| {
        ui.set_width(STAMP_PALETTE_W);
        let terrains = ps.tool == Tool::Terrain;
        ui.strong(if terrains { "Terrains" } else { "Stamps" });
        let r = ui.add(egui::TextEdit::singleline(&mut ps.stamp_search).hint_text("Search").desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the stamps"));
        let pal = crate::theme::palette(ui);
        // The terrain brush's terrains; the other tools' stamps.
        let mut sets = crate::stamps::palette(p, &ps.stamp_search);
        let patterns = matches!(ps.tool, Tool::Pattern | Tool::PatternBrush);
        for set in &mut sets {
            set.choices.retain(|c| c.terrain == terrains);
            // The pattern tools' grounds first: those that paint every pixel.
            if patterns {
                set.choices.sort_by_key(|c| !crate::stamps::is_ground(c));
            }
        }
        sets.retain(|s| !s.choices.is_empty());
        if patterns {
            // And the sets with grounds before those without (the objects).
            sets.sort_by_key(|s| !s.choices.iter().any(crate::stamps::is_ground));
        }
        if terrains && ui.button("New terrain...").on_hover_text("Make a terrain from a pattern and an edge: its corners are made to fit").clicked() {
            ps.new_terrain = Some(NewTerrain::new(p));
        }
        if sets.is_empty() {
            ui.weak(if terrains && ps.stamp_search.trim().is_empty() { "No terrains yet. New terrain... makes one, or a stamp drawn as a sheet of 5 by 3 cells can be one: tick Terrain beside it." } else { "No stamp has that name." });
        }
        egui::ScrollArea::vertical().id_salt("stamp-palette").max_height(ui.available_height().clamp(200.0, 600.0)).show(ui, |ui| {
            for set in &sets {
                crate::theme::group_label(ui, &set.heading);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(crate::theme::space::XS, crate::theme::space::XS);
                    for c in &set.choices {
                        let picked = ps.stamp.as_deref() == Some(c.path.as_str());
                        let label = if c.from_library() { format!("{}, in the library", c.name) } else { c.name.clone() };
                        let (rect, r) = ui.allocate_exact_size(STAMP_CARD, Sense::click());
                        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label));
                        let fill = if picked { pal.accent.gamma_multiply(0.45) } else if r.hovered() { pal.hover } else { pal.field };
                        ui.painter().rect_filled(rect, crate::theme::RADIUS, fill);
                        let pic = rect.shrink(4.0);
                        ui.painter().rect_filled(pic, 2.0, crate::images::shade(0));
                        let shown = c.piece(0);
                        let c = &shown;
                        let t = images.texture(ui.ctx(), &format!("stamp-card:{}", c.path), choice_hash(c), || choice_image(c));
                        let z = (pic.width() / c.pens.w.max(c.pens.h) as f32).min(4.0);
                        let z = if z >= 1.0 { z.floor() } else { z };
                        let size = vec2(c.pens.w as f32 * z, c.pens.h as f32 * z);
                        ui.painter().image(t.id(), Rect::from_center_size(pic.center(), size), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        let variants = set.choices.iter().find(|x| x.path == c.path).map_or(1, |x| x.variants);
                        if variants > 1 {
                            let small = egui::FontId::proportional(crate::theme::size::SMALL);
                            // On a badge: the picture's ground is light.
                            let galley = ui.painter().layout_no_wrap(format!("×{variants}"), small, pal.text);
                            let badge = Rect::from_min_size(rect.right_bottom() - galley.size() - vec2(5.0, 3.0), galley.size() + vec2(4.0, 2.0));
                            ui.painter().rect_filled(badge, 3.0, pal.field);
                            ui.painter().galley(badge.min + vec2(2.0, 1.0), galley, pal.text);
                        }
                        let tip = if c.from_library() { format!("{label} ({}x{}): painting with it copies it into the game", c.pens.w, c.pens.h) } else { format!("{label} ({}x{})", c.pens.w, c.pens.h) };
                        if r.on_hover_text(tip).clicked() {
                            ps.stamp = Some(c.path.clone());
                            ps.problem = None;
                        }
                    }
                });
            }
        });
    });
}

/// The zoom that fits `area` in `width` (less a margin) by `max_h`: whole numbers from 1 up.
fn fit_zoom(width: f32, max_h: f32, area: Area) -> f32 {
    let f = ((width - 24.0) / area.2.max(1) as f32).min(max_h / area.3.max(1) as f32);
    if f >= 1.0 { f.floor().min(24.0) } else { f.max(0.1) }
}

/// The view, and the picture in it: zoomed, panned, drawn on.
#[allow(clippy::too_many_arguments)]
fn canvas(ui: &mut Ui, h: &mut History, images: &mut Images, ps: &mut PaintUi, kind: Kind, id: &str, pens: &Pens, area: Area, onions: &[Onion], locked: bool, stamp: Option<&crate::stamps::Choice>) {
    let id = id.to_owned();
    let pens = pens.clone();
    let fit = |ui: &Ui, ps: &PaintUi| fit_zoom(ui.available_width(), if ps.max_h > 0.0 { ps.max_h } else { 420.0 }, area);
    // The view, and the picture in it.
    let mut z = if ps.zoom > 0.0 { ps.zoom } else { fit(ui, ps) };
    let max_h = if ps.max_h > 0.0 { ps.max_h } else { 420.0 };
    let full = vec2(area.2 as f32 * z, area.3 as f32 * z);
    // Kept clear of a panel beside it, whose frame reaches a little past its size.
    let view_size = vec2(full.x.min((ui.available_width() - 24.0).max(64.0)), full.y.min(max_h));
    // A fixed id: the first save can add a button above (Shades by brightness), and a drag
    // must survive that.
    let (view, _) = ui.allocate_exact_size(view_size, Sense::hover());
    let resp = ui.interact(view, egui::Id::unique(("paint-canvas", &id)), Sense::click_and_drag());
    let tool_name = TOOLS.iter().find(|t| t.0 == ps.tool).map_or("", |t| t.1);
    let label = format!("Drawing ({tool_name})");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &label));

    // Zoom about the pointer (Ctrl and the wheel, or a pinch); the wheel pans a picture
    // bigger than the view.
    let clamp_pan = |pan: Vec2, full: Vec2| vec2(pan.x.clamp((view.width() - full.x).min(0.0), 0.0), pan.y.clamp((view.height() - full.y).min(0.0), 0.0));
    if let Some(hover) = resp.hover_pos() {
        let zd = ui.input(|i| i.zoom_delta());
        if zd != 1.0 {
            let nz = (z * zd).clamp(0.25, 32.0);
            let rel = hover - view.min - ps.pan;
            ps.pan = hover - view.min - rel * (nz / z);
            z = nz;
            ps.zoom = nz;
        }
        let full = vec2(area.2 as f32 * z, area.3 as f32 * z);
        if full.x > view.width() || full.y > view.height() {
            let d = ui.input(|i| i.smooth_scroll_delta);
            if d != Vec2::ZERO {
                ps.pan += d;
                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            }
        }
    }
    let full = vec2(area.2 as f32 * z, area.3 as f32 * z);
    ps.pan = clamp_pan(ps.pan, full);
    let rect = Rect::from_min_size(view.min + ps.pan, full);
    ps.canvas = Some((rect, z, (area.0, area.1)));
    let painter = ui.painter_at(view);
    let shown = ps.work.clone().unwrap_or_else(|| pens.clone());
    // A layer between the ones below and above it, as the cart shows them; or alone, over
    // a checker where it's see-through.
    let layered = ps.target.is_some() || ps.items.is_some();
    let seen = match &ps.stack {
        Some((_, _, below, above, _)) if layered => std::borrow::Cow::Owned(crate::layers::compose(below, &pens, above)),
        _ => std::borrow::Cow::Borrowed(&pens),
    };
    let shown = match &ps.stack {
        Some(_) if layered && ps.alone => {
            painter.rect_filled(rect.intersect(view), 0.0, Color32::from_rgb(0x3a, 0x40, 0x48));
            shown
        }
        Some((_, _, below, above, _)) if layered => crate::layers::compose(below, &shown, above),
        _ => shown,
    };

    // What shows through shade 0: an animated area's background.
    let transparent = ps.backdrop.is_some();
    let greys = crate::images::greys();
    if let Some(b) = &ps.backdrop {
        let t = images.texture(ui.ctx(), &format!("backdrop:{id}"), crate::images::hash_pens(b), || pens_image(b, (0, 0, b.w as i64, b.h as i64), false));
        painter.image(t.id(), Rect::from_min_size(rect.min, vec2(b.w as f32 * z, b.h as f32 * z)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    // The picture, a block at a time: only blocks that changed are made again.
    if ps.blocks.first().is_some_and(|b| b.at.0 < area.0 || b.at.1 < area.1) || ps.blocks.iter().any(|b| b.at.0 + b.at.2 > area.0 + area.2 || b.at.1 + b.at.3 > area.1 + area.3) {
        ps.blocks.clear();
    }
    let mut k = 0;
    for by in (0..area.3).step_by(BLOCK as usize) {
        for bx in (0..area.2).step_by(BLOCK as usize) {
            let at = (area.0 + bx, area.1 + by, BLOCK.min(area.2 - bx), BLOCK.min(area.3 - by));
            let on = Rect::from_min_size(rect.min + vec2(bx as f32 * z, by as f32 * z), vec2(at.2 as f32 * z, at.3 as f32 * z));
            if k >= ps.blocks.len() {
                let tex = ui.ctx().load_texture(format!("paint:{id}:{k}"), pens_image(&shown, at, transparent), TextureOptions::NEAREST);
                ps.blocks.push(Block { at, pens: region(&shown, at), transparent, greys, tex });
            } else if ps.blocks[k].at != at || ps.blocks[k].transparent != transparent || ps.blocks[k].greys != greys || !same_region(&shown, at, &ps.blocks[k].pens) {
                let b = &mut ps.blocks[k];
                b.tex.set(pens_image(&shown, at, transparent), TextureOptions::NEAREST);
                b.pens = region(&shown, at);
                b.at = at;
                b.transparent = transparent;
                b.greys = greys;
            }
            if on.intersects(view) {
                painter.image(ps.blocks[k].tex.id(), on, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            k += 1;
        }
    }
    ps.blocks.truncate(k);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if ps.onion {
        for (k, (oa, (dx, dy))) in onions.iter().enumerate() {
            let img = pens_image(&pens, *oa, true);
            let t = ui.ctx().load_texture(format!("onion:{id}:{k}"), img, TextureOptions::NEAREST);
            let at = Rect::from_min_size(rect.min + vec2(*dx as f32 * z, *dy as f32 * z), vec2(oa.2 as f32 * z, oa.3 as f32 * z));
            let tint = if k == 0 { Color32::from_rgba_unmultiplied(255, 120, 120, 70) } else { Color32::from_rgba_unmultiplied(120, 160, 255, 70) };
            painter.image(t.id(), at, uv, tint);
        }
    }
    // Lines every `step` pixels, only where they're in view.
    let lines = |step: i64, stroke: Stroke, dashed: bool| {
        if step <= 0 {
            return;
        }
        let x0 = (((view.min.x - rect.min.x) / z).floor() as i64 / step).max(1) * step;
        let x1 = (((view.max.x - rect.min.x) / z).ceil() as i64).min(area.2);
        let mut x = x0;
        while x < x1 {
            let sx = rect.min.x + x as f32 * z;
            let (a, b) = (Pos2::new(sx, view.min.y.max(rect.min.y)), Pos2::new(sx, view.max.y.min(rect.max.y)));
            if dashed {
                painter.extend(Shape::dashed_line(&[a, b], stroke, 6.0, 4.0));
            } else {
                painter.line_segment([a, b], stroke);
            }
            x += step;
        }
        let y0 = (((view.min.y - rect.min.y) / z).floor() as i64 / step).max(1) * step;
        let y1 = (((view.max.y - rect.min.y) / z).ceil() as i64).min(area.3);
        let mut y = y0;
        while y < y1 {
            let sy = rect.min.y + y as f32 * z;
            let (a, b) = (Pos2::new(view.min.x.max(rect.min.x), sy), Pos2::new(view.max.x.min(rect.max.x), sy));
            if dashed {
                painter.extend(Shape::dashed_line(&[a, b], stroke, 6.0, 4.0));
            } else {
                painter.line_segment([a, b], stroke);
            }
            y += step;
        }
    };
    if ps.grid && z >= 6.0 {
        lines(1, Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 40)), false);
    }
    if ps.tiles > 0 {
        lines(ps.tiles, Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 60, 160, 160)), false);
    }
    if let Some(rows) = &ps.walls {
        let rows = &crate::stamps::paint_walls(rows, &ps.wall_marks);
        if z >= 2.0 {
            lines(8, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)), false);
        }
        for (cy, row) in rows.iter().enumerate() {
            for (cx, c) in row.bytes().enumerate() {
                if c != b'.' {
                    let r = Rect::from_min_size(rect.min + vec2((cx as i64 * 8 - area.0) as f32 * z, (cy as i64 * 8 - area.1) as f32 * z), vec2(8.0 * z, 8.0 * z));
                    if r.intersects(view) {
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(220, 40, 40, 70));
                    }
                }
            }
        }
    }
    if kind == Kind::Background && ps.screens {
        // Each screen's edge, if there is more than one.
        let stroke = Stroke::new(1.5, Color32::from_rgba_unmultiplied(255, 220, 0, 200));
        for x in (200..area.2).step_by(200) {
            let sx = rect.min.x + x as f32 * z;
            painter.extend(Shape::dashed_line(&[Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)], stroke, 6.0, 4.0));
        }
        for y in (160..area.3).step_by(160) {
            let sy = rect.min.y + y as f32 * z;
            painter.extend(Shape::dashed_line(&[Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)], stroke, 6.0, 4.0));
        }
    }
    // Animated areas, outlined and named.
    for (m, name) in &ps.marks {
        let r = Rect::from_min_size(rect.min + vec2((m.0 - area.0) as f32 * z, (m.1 - area.1) as f32 * z), vec2(m.2 as f32 * z, m.3 as f32 * z));
        if r.intersects(view) {
            let c = Color32::from_rgb(120, 230, 160);
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(Shape::dashed_line(&pts, Stroke::new(1.5, c), 4.0, 3.0));
            painter.text(r.left_top() + vec2(2.0, 1.0), egui::Align2::LEFT_TOP, name, egui::FontId::proportional(11.0), c);
        }
    }
    // The mirror's axes.
    let axis = Stroke::new(1.5, Color32::from_rgba_unmultiplied(60, 200, 255, 220));
    if ps.mirror.0 {
        let sx = rect.min.x + area.2 as f32 * z / 2.0;
        painter.line_segment([Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)], axis);
    }
    if ps.mirror.1 {
        let sy = rect.min.y + area.3 as f32 * z / 2.0;
        painter.line_segment([Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)], axis);
    }
    // A sprite's hitbox (yellow, its corner a handle) and origin (a red cross).
    let px_rect = |a: Area| Rect::from_min_size(rect.min + vec2((a.0 - area.0) as f32 * z, (a.1 - area.1) as f32 * z), vec2(a.2 as f32 * z, a.3 as f32 * z));
    let strong = ps.tool == Tool::Origin;
    if let Some(hb) = ps.new_hitbox.or(ps.hitbox) {
        let r = px_rect(hb);
        let c = Color32::from_rgba_unmultiplied(240, 200, 40, if strong { 255 } else { 140 });
        painter.rect_stroke(r, 0.0, Stroke::new(1.5, c), StrokeKind::Inside);
        if strong {
            painter.rect_filled(Rect::from_center_size(r.max - vec2(z / 2.0, z / 2.0), vec2(z.max(6.0), z.max(6.0))), 1.0, c);
        }
    }
    if let Some(o) = ps.new_origin.or(ps.origin) {
        let c = px_rect((o.0, o.1, 1, 1)).center();
        let red = Stroke::new(2.0, Color32::from_rgba_unmultiplied(230, 60, 60, if strong { 255 } else { 150 }));
        let k = (z * 1.5).max(6.0);
        painter.line_segment([c - vec2(k, 0.0), c + vec2(k, 0.0)], red);
        painter.line_segment([c - vec2(0.0, k), c + vec2(0.0, k)], red);
    }
    if let Some(s) = ps.sel {
        let r = Rect::from_min_size(rect.min + vec2((s.0 - area.0) as f32 * z, (s.1 - area.1) as f32 * z), vec2(s.2 as f32 * z, s.3 as f32 * z));
        painter.rect_stroke(r, 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    }
    // A stamp layer's stamp chosen (where it's being dragged to, while it is).
    if let (Some(items), Some(k)) = (&ps.items, ps.item)
        && let Some(s) = items.get(k)
        && let Some(c) = crate::layers::placed_choice(&h.present, s)
    {
        let (dx, dy) = match (&ps.drag, resp.interact_pointer_pos()) {
            (Some(Drag::Item { from, .. }), Some(pos)) => {
                let now = (area.0 + ((pos.x - rect.min.x) / z).floor() as i64, area.1 + ((pos.y - rect.min.y) / z).floor() as i64);
                item_offset(s, *from, now, ps.stamp_snap)
            }
            _ => (0, 0),
        };
        let r = Rect::from_min_size(rect.min + vec2((s.x + dx - area.0) as f32 * z, (s.y + dy - area.1) as f32 * z), vec2(c.pens.w as f32 * z, c.pens.h as f32 * z));
        painter.rect_stroke(r, 0.0, Stroke::new(2.0, Color32::from_rgb(60, 200, 255)), StrokeKind::Outside);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    }

    // The pointer.
    let at = |pos: Pos2| (area.0 + ((pos.x - rect.min.x) / z).floor() as i64, area.1 + ((pos.y - rect.min.y) / z).floor() as i64);
    let snap = ps.stamp_snap;
    let stamp_at = |px: (i64, i64), st: &crate::stamps::Choice| crate::stamps::place(px, st.size(), snap);
    let variant = ps.stamp_variant;
    // Where the stamp would go, faintly.
    if ps.tool == Tool::Stamp
        && !locked
        && let (Some(st), Some(hp)) = (&stamp, resp.hover_pos())
    {
        let (sx, sy) = stamp_at(at(hp), st);
        // The very variant a click there paints.
        let st = &st.pick((sx, sy), variant);
        let t = images.texture(ui.ctx(), "stamp:ghost", choice_hash(st), || choice_image(st));
        let r = Rect::from_min_size(rect.min + vec2((sx - area.0) as f32 * z, (sy - area.1) as f32 * z), vec2(st.pens.w as f32 * z, st.pens.h as f32 * z));
        painter.image(t.id(), r, uv, Color32::from_white_alpha(150));
    }
    // The pattern brush's square.
    if ps.tool == Tool::PatternBrush
        && !locked
        && let Some(hp) = resp.hover_pos()
    {
        let (x, y) = at(hp);
        let n = ps.pattern_size;
        let lo = -(n - 1) / 2;
        let r = Rect::from_min_size(rect.min + vec2((x + lo - area.0) as f32 * z, (y + lo - area.1) as f32 * z), vec2(n as f32 * z, n as f32 * z));
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Outside);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    }
    let pattern_size = ps.pattern_size;
    // The terrain brush's terrain (a stamp that's one), its ground, and its cell under the
    // pointer outlined.
    let terrain = stamp.filter(|_| ps.tool == Tool::Terrain).filter(|c| crate::stamps::terrain_cell(c).is_some());
    let ground = terrain.and_then(|c| c.ground.as_deref()).and_then(|g| crate::stamps::find(&h.present, g));
    let erase = ps.terrain_erase;
    if let Some(t) = terrain
        && !locked
        && let Some(hp) = resp.hover_pos()
    {
        let n = crate::stamps::terrain_cell(t).unwrap_or(8);
        let (cx, cy) = crate::stamps::terrain_at(at(hp), n);
        let r = Rect::from_min_size(rect.min + vec2((cx * n - area.0) as f32 * z, (cy * n - area.1) as f32 * z), vec2(n as f32 * z, n as f32 * z));
        let c = if erase { Color32::from_rgb(230, 60, 60) } else { Color32::WHITE };
        painter.rect_stroke(r, 0.0, Stroke::new(1.5, c), StrokeKind::Outside);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    }
    // What a terrain stroke from `a` to `b` paints, or why it can't.
    let terrain_stroke = |n: &mut Pens, a: (i64, i64), b: (i64, i64)| -> Result<Vec<(i64, i64)>, &'static str> {
        let Some(t) = terrain else { return Err("Choose a terrain first: pick one beside the picture.") };
        if erase && ground.is_none() {
            return Err("This terrain has no ground to put back where it's erased: choose one under Ground.");
        }
        let cells = crate::stamps::terrain_line(a, b, crate::stamps::terrain_cell(t).unwrap_or(8));
        crate::stamps::paint_terrain(n, area, t, ground.as_ref(), &cells, !erase);
        Ok(cells)
    };
    // A terrain's ground comes into the game with it too.
    let needs_bring = stamp.is_some_and(|c| c.from_library() || c.ground.as_deref().is_some_and(|g| ps.tool == Tool::Terrain && !h.present.files.contains_key(g)));
    let released = ui.input(|i| i.pointer.any_released());
    let finish = |h: &mut History, ps: &mut PaintUi| {
        ps.drag = None;
        if let Some(w) = ps.work.take()
            && w != pens
        {
            let t = Some(format!("paint:{id}:{}", ps.strokes));
            save(h, ps, kind, &id, &w, t);
        }
    };
    // Panning: the middle button, or Space with the left.
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    if resp.dragged_by(PointerButton::Middle) || (space && resp.dragged_by(PointerButton::Primary)) || matches!(ps.drag, Some(Drag::Pan)) {
        if resp.dragged() {
            ps.drag = Some(Drag::Pan);
            ps.pan = clamp_pan(ps.pan + resp.drag_delta(), full);
        }
        if released {
            ps.drag = None;
        }
        return;
    }
    let Some(px) = resp.interact_pointer_pos().or(resp.hover_pos()).map(at) else {
        if released {
            finish(h, ps);
        }
        return;
    };
    if locked {
        return;
    }
    if let Some(items) = ps.items.clone() {
        items_canvas(h, ps, stamp, &items, px, &resp, released, area);
        return;
    }
    let brush = ps.brush();
    let need_stamp = |ps: &mut PaintUi| {
        ps.problem = Some("Choose a stamp first: pick one beside the picture, or select part of a picture, then Make a stamp.".into());
    };
    // A library's stamp painted with is brought into the game with the stroke.
    let bring = |ps: &mut PaintUi| ps.bring = stamp.filter(|_| needs_bring).cloned();
    // The stamp's walls where it lands, for the scene shown.
    let mark = |ps: &mut PaintUi, st: &crate::stamps::Choice, at: (i64, i64)| {
        if let (true, Some((_, platformer)), Some(rows)) = (ps.stamp_walls, &ps.walls_scene, &ps.walls) {
            let size = (rows.first().map_or(0, |r| r.len()), rows.len());
            let m = crate::stamps::wall_marks(st, at, size, *platformer);
            ps.wall_marks.extend(m);
        }
    };
    // A terrain's walls on the cells it's painted on (or open where it's erased).
    let terrain_mark = |ps: &mut PaintUi, cells: &[(i64, i64)]| {
        if let (true, Some((_, platformer)), Some(rows), Some(t)) = (ps.stamp_walls, &ps.walls_scene, &ps.walls, terrain) {
            let m = crate::stamps::terrain_marks(t, cells, !erase, (rows.first().map_or(0, |r| r.len()), rows.len()), *platformer);
            ps.wall_marks.extend(m);
        }
    };
    if resp.clicked() && ps.drag.is_none() {
        // A press and release in one frame.
        let mut n = pens.clone();
        ps.bring = None;
        ps.wall_marks.clear();
        match ps.tool {
            Tool::Pencil | Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse => paint::dab(&mut n, area, &brush, px.0, px.1),
            Tool::Fill if ps.sample_all && layered => paint::fill_brush_by(&mut n, &seen, area, px, &brush),
            Tool::Fill => paint::fill_brush(&mut n, area, px, &brush),
            Tool::Pick => pick(ps, &pens, &seen, px),
            Tool::Select => ps.sel = None,
            Tool::Origin => ps.new_origin = Some(px),
            Tool::Stamp => match &stamp {
                Some(st) => {
                    let at = stamp_at(px, st);
                    let one = st.pick(at, variant);
                    crate::stamps::paint(&mut n, area, &one, at);
                    bring(ps);
                    mark(ps, &one, at);
                }
                None => need_stamp(ps),
            },
            Tool::Pattern => match &stamp {
                Some(st) => {
                    crate::stamps::pattern_fill(&mut n, area, px, st, variant);
                    bring(ps);
                }
                None => need_stamp(ps),
            },
            Tool::PatternBrush => match &stamp {
                Some(st) => {
                    crate::stamps::pattern_dab(&mut n, area, st, variant, px, pattern_size);
                    bring(ps);
                }
                None => need_stamp(ps),
            },
            Tool::Terrain => match terrain_stroke(&mut n, px, px) {
                Ok(cells) => {
                    bring(ps);
                    terrain_mark(ps, &cells);
                }
                Err(e) => ps.problem = Some(e.into()),
            },
        }
        if n != pens {
            save(h, ps, kind, &id, &n, None);
        }
        return;
    }
    let down = resp.is_pointer_button_down_on();
    if down && ps.drag.is_none() {
        ps.strokes += 1;
        let mut n = pens.clone();
        ps.bring = None;
        ps.wall_marks.clear();
        let mut now: Option<Pens> = None;
        ps.drag = Some(match ps.tool {
            Tool::Pencil | Tool::Eraser => {
                paint::dab(&mut n, area, &brush, px.0, px.1);
                Drag::Paint { pts: vec![px], base: pens.clone() }
            }
            Tool::Line | Tool::Rect | Tool::Ellipse => {
                paint::dab(&mut n, area, &brush, px.0, px.1);
                Drag::Shape { from: px, base: pens.clone() }
            }
            Tool::Fill => {
                if ps.sample_all && layered {
                    paint::fill_brush_by(&mut n, &seen, area, px, &brush);
                } else {
                    paint::fill_brush(&mut n, area, px, &brush);
                }
                now = Some(n.clone());
                Drag::Done
            }
            Tool::Pattern => {
                match &stamp {
                    Some(st) => {
                        crate::stamps::pattern_fill(&mut n, area, px, st, variant);
                        bring(ps);
                    }
                    None => need_stamp(ps),
                }
                now = Some(n.clone());
                Drag::Done
            }
            Tool::Stamp => {
                match &stamp {
                    Some(st) => {
                        let at = stamp_at(px, st);
                        let one = st.pick(at, variant);
                        crate::stamps::paint(&mut n, area, &one, at);
                        bring(ps);
                        mark(ps, &one, at);
                    }
                    None => need_stamp(ps),
                }
                Drag::Stamp { last: px }
            }
            Tool::PatternBrush => {
                match &stamp {
                    Some(st) => {
                        crate::stamps::pattern_dab(&mut n, area, st, variant, px, pattern_size);
                        bring(ps);
                    }
                    None => need_stamp(ps),
                }
                Drag::Pattern { last: px }
            }
            Tool::Terrain => {
                match terrain_stroke(&mut n, px, px) {
                    Ok(cells) => {
                        bring(ps);
                        terrain_mark(ps, &cells);
                    }
                    Err(e) => ps.problem = Some(e.into()),
                }
                Drag::Terrain { last: px }
            }
            Tool::Pick => {
                pick(ps, &pens, &seen, px);
                Drag::Done
            }
            Tool::Origin => match ps.hitbox {
                // The hitbox's corner resizes it; inside it moves it; anywhere else is the origin.
                Some(hb) if (px.0 - (hb.0 + hb.2 - 1)).abs() <= 1 && (px.1 - (hb.1 + hb.3 - 1)).abs() <= 1 => Drag::Hitbox { from: px, start: hb, resize: true },
                Some(hb) if px.0 >= hb.0 && px.1 >= hb.1 && px.0 < hb.0 + hb.2 && px.1 < hb.1 + hb.3 && Some(px) != ps.origin => Drag::Hitbox { from: px, start: hb, resize: false },
                _ => {
                    ps.new_origin = Some(px);
                    Drag::Origin
                }
            },
            Tool::Select => match ps.sel {
                Some(s) if px.0 >= s.0 && px.1 >= s.1 && px.0 < s.0 + s.2 && px.1 < s.1 + s.3 => {
                    // Lift it; a Ctrl-drag copies, leaving it where it was.
                    let lifted = paint::copy(&pens, s);
                    let mut base = pens.clone();
                    let copying = ui.input(|i| {
                        i.modifiers.command
                            || i.modifiers.ctrl
                            || i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { pressed: true, modifiers, .. } if modifiers.command || modifiers.ctrl))
                    });
                    if !copying {
                        paint::clear(&mut base, area, s, ps.erase_pen);
                    }
                    Drag::Move { from: px, base, lifted, sel: s }
                }
                _ => {
                    ps.sel = None;
                    Drag::Select { from: px }
                }
            },
        });
        match now {
            // Fills are saved at once.
            Some(n) if n != pens => save(h, ps, kind, &id, &n, None),
            Some(_) => {}
            None if n != pens => ps.work = Some(n),
            None => {}
        }
    } else if down && let Some(d) = &mut ps.drag {
        let base = ps.work.clone().unwrap_or_else(|| pens.clone());
        match d {
            Drag::Paint { pts, base } => {
                let last = *pts.last().unwrap_or(&px);
                if last != px {
                    pts.extend(paint::line_points(last, px).into_iter().skip(1));
                    let mut n = base.clone();
                    paint::stroke(&mut n, area, pts, &brush, ps.perfect && brush.size == 1);
                    ps.work = Some(n);
                }
            }
            Drag::Stamp { last } => {
                if *last != px
                    && let Some(st) = &stamp
                {
                    let mut n = base;
                    let at = stamp_at(px, st);
                    let one = st.pick(at, variant);
                    crate::stamps::paint(&mut n, area, &one, at);
                    // (`mark`, field by field: the drag holds `ps.drag`.)
                    if let (true, Some((_, platformer)), Some(rows)) = (ps.stamp_walls, &ps.walls_scene, &ps.walls) {
                        let m = crate::stamps::wall_marks(&one, at, (rows.first().map_or(0, |r| r.len()), rows.len()), *platformer);
                        ps.wall_marks.extend(m);
                    }
                    *last = px;
                    ps.work = Some(n);
                }
            }
            Drag::Pattern { last } => {
                if *last != px
                    && let Some(st) = &stamp
                {
                    let mut n = base;
                    crate::stamps::pattern_line(&mut n, area, st, variant, *last, px, pattern_size);
                    *last = px;
                    ps.work = Some(n);
                }
            }
            Drag::Terrain { last } => {
                let mut n = base;
                if *last != px
                    && let Ok(cells) = terrain_stroke(&mut n, *last, px)
                {
                    // (`terrain_mark`, field by field: the drag holds `ps.drag`.)
                    if let (true, Some((_, platformer)), Some(rows), Some(t)) = (ps.stamp_walls, &ps.walls_scene, &ps.walls, terrain) {
                        let m = crate::stamps::terrain_marks(t, &cells, !erase, (rows.first().map_or(0, |r| r.len()), rows.len()), *platformer);
                        ps.wall_marks.extend(m);
                    }
                    *last = px;
                    ps.work = Some(n);
                }
            }
            Drag::Shape { from, base } => {
                let mut n = base.clone();
                let pts = match ps.tool {
                    Tool::Line => paint::line_points(*from, px),
                    Tool::Ellipse => paint::ellipse_points(*from, px, ps.filled),
                    _ => paint::rect_points(*from, px, ps.filled),
                };
                paint::draw(&mut n, area, &pts, &brush);
                ps.work = Some(n);
            }
            Drag::Select { from } => {
                let s = paint::clip(&pens, area, paint::corners(*from, px));
                ps.sel = (s.2 > 0 && s.3 > 0).then_some(s);
            }
            Drag::Move { from, base, lifted, sel } => {
                let (nx, ny) = (sel.0 + px.0 - from.0, sel.1 + px.1 - from.1);
                let mut n = base.clone();
                paint::paste(&mut n, area, lifted, (nx, ny));
                ps.sel = Some(paint::clip(&pens, area, (nx, ny, sel.2, sel.3)));
                ps.work = Some(n);
            }
            Drag::Origin => ps.new_origin = Some(px),
            Drag::Hitbox { from, start, resize } => {
                let (dx, dy) = (px.0 - from.0, px.1 - from.1);
                ps.new_hitbox = Some(if *resize { (start.0, start.1, (start.2 + dx).clamp(1, 255), (start.3 + dy).clamp(1, 255)) } else { (start.0 + dx, start.1 + dy, start.2, start.3) });
            }
            Drag::Pan | Drag::Done | Drag::Item { .. } => {}
        }
    }
    if !down && released {
        finish(h, ps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_go_by_whole_numbers_and_halves() {
        let mut ps = PaintUi::default();
        for (from, by, to) in [(4.0, 1, 5.0), (4.0, -1, 3.0), (1.3, -1, 1.0), (1.0, -1, 0.5), (0.5, 1, 1.0), (1.3, 1, 2.0), (0.25, -1, 0.25)] {
            ps.zoom = from;
            ps.zoom_step(by);
            assert_eq!(ps.zoom, to, "{from} by {by}");
        }
        ps.zoom_step(0);
        assert_eq!(ps.zoom, 0.0, "fit");
    }

    #[test]
    fn a_second_tool_on_a_key_says_again() {
        assert_eq!((tool_tip(Tool::Stamp), tool_tip(Tool::Terrain)), ("Stamp (T)".to_owned(), "Terrain brush (T again)".to_owned()));
        assert_eq!((tool_tip(Tool::Pattern), tool_tip(Tool::PatternBrush)), ("Pattern fill (P)".to_owned(), "Pattern brush (P again)".to_owned()));
    }

    #[test]
        fn the_zoom_shows_rounded() {
        assert_eq!([zoom_text(4.0), zoom_text(4.4), zoom_text(3.21547), zoom_text(0.5), zoom_text(0.333)], ["4x", "4.4x", "3.2x", "0.50x", "0.33x"]);
    }
}
