//! The pixel editor's canvas and tools (editor-plan.md §5.3), for a sprite's frame or a
//! background. Drawing saves into the picture's PNG as it goes (`paint::save`); a stroke, a
//! shape or a move is one undo step.

use egui::{Color32, ColorImage, DragValue, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, vec2};
use gc_studio::image::Pens;
use serde_json::Value;

use crate::assets::Kind;
use crate::history::History;
use crate::images::{Images, LCD};
use crate::paint::{self, Area, TOOLS, Tool};

pub struct PaintUi {
    /// Drawing (rather than placing the origin, or the before/after view).
    pub on: bool,
    pub tool: Tool,
    pub pen: u8,
    /// Screen pixels per picture pixel (0: as large as fits).
    pub zoom: f32,
    pub grid: bool,
    /// The tile grid's spacing in pixels (0: none).
    pub tiles: i64,
    /// The frames before and after, faintly (sprites).
    pub onion: bool,
    /// The selection, in picture pixels.
    pub sel: Option<Area>,
    drag: Option<Drag>,
    strokes: u32,
    tex: Option<(Vec<u8>, Area, TextureHandle)>,
    pub problem: Option<String>,
    /// Where the canvas was drawn: its rectangle, the zoom and the area's top-left (for tests).
    pub canvas: Option<(Rect, f32, (i64, i64))>,
}

impl Default for PaintUi {
    fn default() -> Self {
        PaintUi {
            on: false,
            tool: Tool::Pencil,
            pen: 3,
            zoom: 0.0,
            grid: true,
            tiles: 0,
            onion: false,
            sel: None,
            drag: None,
            strokes: 0,
            tex: None,
            problem: None,
            canvas: None,
        }
    }
}

enum Drag {
    Paint { last: (i64, i64) },
    Shape { from: (i64, i64), base: Pens },
    Select { from: (i64, i64) },
    Move { from: (i64, i64), base: Pens, lifted: Pens, sel: Area },
    /// A press whose work is done (fill, pick): wait for the release.
    Done,
}

/// Another frame to show faintly: its area, and where its top-left goes relative to the
/// edited area's top-left (frames line up on their origins).
pub type Onion = (Area, (i64, i64));

fn save(h: &mut History, ps: &mut PaintUi, kind: Kind, id: &str, pens: &Pens, tag: Option<String>) {
    match paint::save(&h.present, kind, id, pens) {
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

/// The tools, the shades and the view settings, then the canvas for `area` of the picture of
/// `owner` (a sprite's or background's JSON).
pub fn editor(ui: &mut Ui, h: &mut History, images: &mut Images, ps: &mut PaintUi, kind: Kind, owner: &Value, area: Area, onions: &[Onion]) {
    let p = h.present.clone();
    let id = owner["id"].as_str().unwrap_or("").to_owned();
    let source = owner["source"].as_str().unwrap_or("").to_owned();
    let pic = images.picture(&p, &source, owner);
    let Ok(pic) = pic.as_ref() else { return };
    let pens = pic.pens.clone();
    let area = paint::clip(&pens, (0, 0, pens.w as i64, pens.h as i64), area);
    if ps.sel.is_some_and(|s| paint::clip(&pens, area, s) != s || s.2 == 0) {
        ps.sel = None;
    }
    let target = ps.sel.unwrap_or(area);

    // Keys, unless a text field is being typed in.
    if !ui.ctx().egui_wants_keyboard_input() {
        ui.input(|i| {
            for (k, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4].into_iter().enumerate() {
                if i.key_pressed(key) {
                    ps.pen = k as u8;
                }
            }
            for (t, _, key) in TOOLS {
                if i.key_pressed(key) && i.modifiers.is_none() {
                    ps.tool = t;
                }
            }
            if i.key_pressed(egui::Key::Escape) {
                ps.sel = None;
            }
        });
    }

    ui.horizontal_wrapped(|ui| {
        for (t, name, key) in TOOLS {
            if ui.selectable_label(ps.tool == t, name).on_hover_text(format!("Key {}", key.name())).clicked() {
                ps.tool = t;
            }
        }
        ui.separator();
        for (k, colour) in LCD.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
            let name = format!("Shade {}", k);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ps.pen == k as u8, &name));
            ui.painter().rect_filled(r, 3.0, *colour);
            if ps.pen == k as u8 {
                ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0, Color32::from_rgb(240, 120, 40)), StrokeKind::Outside);
            }
            if resp.on_hover_text(format!("{} (key {})", crate::script_ui::PENS[k], k + 1)).clicked() {
                ps.pen = k as u8;
            }
        }
        if kind == Kind::Sprite {
            ui.weak("shade 0 is see-through");
        }
    });
    let mut changed: Option<Pens> = None;
    ui.horizontal_wrapped(|ui| {
        let what = if ps.sel.is_some() { "the selection" } else { "everything" };
        let mut act = |f: &dyn Fn(&mut Pens)| {
            let mut n = pens.clone();
            f(&mut n);
            changed = Some(n);
        };
        if ui.button("Flip left-right").on_hover_text(format!("Mirror {what}")).clicked() {
            act(&|n| paint::mirror(n, target, true));
        }
        if ui.button("Flip top-bottom").on_hover_text(format!("Mirror {what}")).clicked() {
            act(&|n| paint::mirror(n, target, false));
        }
        ui.label("Shift");
        for (name, dx, dy) in [("Shift left", -1, 0), ("Shift right", 1, 0), ("Shift up", 0, -1), ("Shift down", 0, 1)] {
            let short = name.trim_start_matches("Shift ");
            let r = ui.button(short).on_hover_text(format!("Move {what} a pixel; what goes off one side comes in at the other"));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            if r.clicked() {
                act(&|n| paint::shift(n, target, dx, dy));
            }
        }
        if ps.sel.is_some() {
            if ui.button("Clear").on_hover_text("Shade 0 in the selection").clicked() {
                act(&|n| paint::clear(n, area, target, 0));
            }
            if ui.button("Deselect").clicked() {
                ps.sel = None;
            }
        }
    });
    if let Some(n) = changed {
        save(h, ps, kind, &id, &n, None);
    }
    ui.horizontal_wrapped(|ui| {
        let fit = ((ui.available_width() - 8.0) / area.2.max(1) as f32).min(420.0 / area.3.max(1) as f32).floor().clamp(1.0, 24.0);
        let mut z = if ps.zoom > 0.0 { ps.zoom } else { fit };
        let l = ui.label("Zoom").id;
        if ui.add(DragValue::new(&mut z).range(1.0..=32.0).speed(0.1)).labelled_by(l).changed() {
            ps.zoom = z.round();
        }
        if ps.zoom > 0.0 && ui.button("Fit").clicked() {
            ps.zoom = 0.0;
        }
        ui.checkbox(&mut ps.grid, "Pixel grid");
        let l = ui.label("Tile grid every").id;
        ui.add(DragValue::new(&mut ps.tiles).range(0..=64).suffix(" px")).labelled_by(l);
        if !onions.is_empty() {
            ui.checkbox(&mut ps.onion, "Onion skin (the frames before and after)");
        }
    });
    if let Some(m) = &ps.problem {
        ui.colored_label(ui.visuals().error_fg_color, m);
    }

    // The canvas.
    let z = if ps.zoom > 0.0 {
        ps.zoom
    } else {
        ((ui.available_width() - 8.0) / area.2.max(1) as f32).min(420.0 / area.3.max(1) as f32).floor().clamp(1.0, 24.0)
    };
    // A fixed id: the first save can add a button above (Shades by brightness), and a drag
    // must survive that.
    let (rect, _) = ui.allocate_exact_size(vec2(area.2 as f32 * z, area.3 as f32 * z), Sense::hover());
    let resp = ui.interact(rect, egui::Id::unique(("paint-canvas", &id)), Sense::click_and_drag());
    let tool_name = TOOLS.iter().find(|t| t.0 == ps.tool).map_or("", |t| t.1);
    let label = format!("Drawing ({tool_name})");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &label));
    ps.canvas = Some((rect, z, (area.0, area.1)));
    let painter = ui.painter_at(rect);
    let region: Vec<u8> = (area.1..area.1 + area.3).flat_map(|y| (area.0..area.0 + area.2).map(move |x| (x, y))).map(|(x, y)| paint::get(&pens, x, y)).collect();
    let stale = !matches!(&ps.tex, Some((r, a, _)) if *r == region && *a == area);
    if stale {
        let img = pens_image(&pens, area, false);
        match &mut ps.tex {
            Some((r, a, t)) => {
                t.set(img, TextureOptions::NEAREST);
                *r = region;
                *a = area;
            }
            None => ps.tex = Some((region, area, ui.ctx().load_texture(format!("paint:{id}"), img, TextureOptions::NEAREST))),
        }
    }
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if let Some((_, _, t)) = &ps.tex {
        painter.image(t.id(), rect, uv, Color32::WHITE);
    }
    if ps.onion {
        for (k, (oa, (dx, dy))) in onions.iter().enumerate() {
            let img = pens_image(&pens, *oa, true);
            let t = ui.ctx().load_texture(format!("onion:{id}:{k}"), img, TextureOptions::NEAREST);
            let at = Rect::from_min_size(rect.min + vec2(*dx as f32 * z, *dy as f32 * z), vec2(oa.2 as f32 * z, oa.3 as f32 * z));
            let tint = if k == 0 { Color32::from_rgba_unmultiplied(255, 120, 120, 70) } else { Color32::from_rgba_unmultiplied(120, 160, 255, 70) };
            painter.image(t.id(), at, uv, tint);
        }
    }
    if ps.grid && z >= 6.0 {
        let s = Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 40));
        for x in 1..area.2 {
            let sx = rect.min.x + x as f32 * z;
            painter.line_segment([Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)], s);
        }
        for y in 1..area.3 {
            let sy = rect.min.y + y as f32 * z;
            painter.line_segment([Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)], s);
        }
    }
    if ps.tiles > 0 {
        let s = Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 60, 160, 160));
        for x in (ps.tiles..area.2).step_by(ps.tiles as usize) {
            let sx = rect.min.x + x as f32 * z;
            painter.line_segment([Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)], s);
        }
        for y in (ps.tiles..area.3).step_by(ps.tiles as usize) {
            let sy = rect.min.y + y as f32 * z;
            painter.line_segment([Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)], s);
        }
    }
    if let Some(s) = ps.sel {
        let r = Rect::from_min_size(rect.min + vec2((s.0 - area.0) as f32 * z, (s.1 - area.1) as f32 * z), vec2(s.2 as f32 * z, s.3 as f32 * z));
        painter.rect_stroke(r, 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    }

    // Drawing with the pointer.
    let at = |pos: Pos2| (area.0 + ((pos.x - rect.min.x) / z).floor() as i64, area.1 + ((pos.y - rect.min.y) / z).floor() as i64);
    let Some(px) = resp.interact_pointer_pos().or(resp.hover_pos()).map(at) else {
        if ui.input(|i| i.pointer.any_released()) {
            ps.drag = None;
        }
        return;
    };
    let pen = ps.pen;
    let tag = |ps: &PaintUi| Some(format!("paint:{id}:{}", ps.strokes));
    if resp.clicked() && ps.drag.is_none() {
        // A press and release in one frame.
        let mut n = pens.clone();
        match ps.tool {
            Tool::Pencil | Tool::Line | Tool::Rect => paint::put(&mut n, area, px.0, px.1, pen),
            Tool::Fill => paint::fill(&mut n, area, px, pen),
            Tool::Pick => ps.pen = paint::get(&pens, px.0, px.1),
            Tool::Select => ps.sel = None,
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
        ps.drag = Some(match ps.tool {
            Tool::Pencil => {
                paint::put(&mut n, area, px.0, px.1, pen);
                Drag::Paint { last: px }
            }
            Tool::Line | Tool::Rect => {
                paint::put(&mut n, area, px.0, px.1, pen);
                Drag::Shape { from: px, base: pens.clone() }
            }
            Tool::Fill => {
                paint::fill(&mut n, area, px, pen);
                Drag::Done
            }
            Tool::Pick => {
                ps.pen = paint::get(&pens, px.0, px.1);
                Drag::Done
            }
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
                        paint::clear(&mut base, area, s, 0);
                    }
                    Drag::Move { from: px, base, lifted, sel: s }
                }
                _ => {
                    ps.sel = None;
                    Drag::Select { from: px }
                }
            },
        });
        if n != pens {
            let t = tag(ps);
            save(h, ps, kind, &id, &n, t);
        }
    } else if down && let Some(d) = &mut ps.drag {
        let mut work: Option<Pens> = None;
        match d {
            Drag::Paint { last } => {
                if *last != px {
                    let mut n = pens.clone();
                    paint::line(&mut n, area, *last, px, pen);
                    *last = px;
                    work = Some(n);
                }
            }
            Drag::Shape { from, base } => {
                let mut n = base.clone();
                if ps.tool == Tool::Line {
                    paint::line(&mut n, area, *from, px, pen);
                } else {
                    paint::rect(&mut n, area, *from, px, pen);
                }
                work = Some(n);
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
                work = Some(n);
            }
            Drag::Done => {}
        }
        if let Some(n) = work
            && n != pens
        {
            let t = tag(ps);
            save(h, ps, kind, &id, &n, t);
        }
    }
    if !down && ui.input(|i| i.pointer.any_released()) {
        ps.drag = None;
    }
}
