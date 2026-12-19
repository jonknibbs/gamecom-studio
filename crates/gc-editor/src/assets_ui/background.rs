//! The Backgrounds view: the picture, its import settings, its scenes, and its animated
//! areas with their timelines.

use super::*;

pub struct BackgroundUi {
    pub id: String,
    problem: Option<String>,
    pub paint: crate::paint_ui::PaintUi,
    /// The import window to open (the app takes it).
    pub open_import: Option<Request>,
    /// Open the picture in another program (the app takes it).
    pub open_outside: bool,
    /// The scene whose walls are drawn over the picture.
    /// An animated area's frame being dragged in its timeline, and where its frames were
    /// drawn (for tests).
    area_drag: Option<usize>,
    pub area_tiles: Vec<Rect>,
    pub walls_of: Option<String>,
    /// The shade "Walls from the picture" makes walls of.
    pub wall_shade: u8,
    /// The animated area being drawn (its id), over the background.
    pub area: Option<String>,
    /// The area's canvas.
    pub area_paint: crate::paint_ui::PaintUi,
    /// The area's frame being drawn.
    pub frame: usize,
    /// The area plays beside its timeline.
    pub playing: bool,
    /// A layer being dragged in the Layers list (its place, bottom first), and where the
    /// rows were drawn (top first).
    layer_drag: Option<usize>,
    pub layer_rows: Vec<Rect>,
    /// The chosen layer's name as it's typed.
    layer_name: Option<(String, String)>,
}

impl BackgroundUi {
    pub fn new(id: &str) -> Self {
        BackgroundUi {
            id: id.to_owned(),
            problem: None,
            paint: Default::default(),
            open_import: None,
            open_outside: false,
            area_drag: None,
            area_tiles: vec![],
            walls_of: None,
            wall_shade: 3,
            area: None,
            area_paint: Default::default(),
            frame: 0,
            playing: true,
            layer_drag: None,
            layer_rows: vec![],
            layer_name: None,
        }
    }
}

/// The Backgrounds view: the picture editor, with the background's settings beside it.
/// Returns Some(note) when the background was deleted.
pub fn background(ui: &mut Ui, h: &mut History, images: &mut Images, st: &mut BackgroundUi) -> Option<String> {
    let p = h.present.clone();
    let Some(a) = assets::find(&p, Kind::Background, &st.id) else {
        ui.label("This background is missing.");
        return None;
    };
    let mut out = None;
    let users: Vec<crate::model::SceneFile> = crate::model::scenes(&p).into_iter().filter(|s| s.scene["background"] == st.id.as_str()).collect();
    if st.walls_of.as_ref().is_some_and(|w| !users.iter().any(|s| s.id() == w)) {
        st.walls_of = None;
    }
    let wide = (ui.available_width() * 0.3).clamp(240.0, 300.0);
    egui::Panel::right(("bg-inspector", &st.id)).resizable(false).exact_size(wide).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // As the scene's inspectors: the heading with Delete at its right, then folding
            // sections.
            ui.horizontal(|ui| {
                ui.heading("Background");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::danger(ui, "Delete background").clicked() {
                        match assets::delete(&p, Kind::Background, &st.id) {
                            Ok(np) => {
                                h.apply(np, None);
                                out = Some("Background deleted.".into());
                            }
                            Err(e) => st.problem = Some(e),
                        }
                    }
                });
            });
            if out.is_some() {
                return;
            }
            // Under the heading, by Delete: a delete refused is said where it was clicked.
            if let Some(m) = &st.problem {
                ui.colored_label(ui.visuals().error_fg_color, m);
            }
            common(ui, h, &p, images, Kind::Background, &a.v, &mut st.problem, &mut st.open_import, &mut st.open_outside);
            // Drawing an animated area: its own frames, not the layers.
            if st.area.is_none() {
                layers_section(ui, h, &p, &a.v, st);
            }
            let (bw, bh) = crate::model::background_size(&p, &st.id);
            crate::theme::section(ui, "In the game", true, |ui| {
                ui.weak(format!("{bw}x{bh} pixels; {} bytes of ROM (2 bits a pixel).", bw * bh / 4));
                ui.weak(if users.is_empty() {
                    "No scene uses it yet: pick it in a scene's inspector.".into()
                } else {
                    format!("Used by: {}", users.iter().map(|s| s.name()).collect::<Vec<_>>().join(", "))
                });
            });
            if !users.is_empty() {
                crate::theme::section(ui, "Walls", true, |ui| {
                    let l = ui.label("Show the walls of").id;
                    let shown = st.walls_of.as_ref().and_then(|w| users.iter().find(|s| s.id() == w)).map_or("No scene".to_owned(), |s| s.name().to_owned());
                    ComboBox::from_id_salt(("walls-of", &st.id))
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut st.walls_of, None, "No scene");
                            for s in &users {
                                ui.selectable_value(&mut st.walls_of, Some(s.id().to_owned()), s.name());
                            }
                        })
                        .response
                        .labelled_by(l);
                    if let Some(sid) = st.walls_of.clone() {
                        ui.horizontal(|ui| {
                            let l = ui.label("Where it's").id;
                            ComboBox::from_id_salt(("wall-shade", &st.id))
                                .selected_text(SHADES[st.wall_shade as usize & 3])
                                .show_ui(ui, |ui| {
                                    for (k, n) in SHADES.iter().enumerate() {
                                        ui.selectable_value(&mut st.wall_shade, k as u8, *n);
                                    }
                                })
                                .response
                                .labelled_by(l);
                        });
                        if ui
                            .button("Walls from the picture")
                            .on_hover_text("Make each 8x8 cell that's at least half this shade a wall, and the rest open, in the scene shown")
                            .clicked()
                            && let Ok(pens) = crate::images::convert_pens(&p, &a.v)
                        {
                            let rows = crate::paint::walls_from_picture(&pens, st.wall_shade);
                            h.apply(crate::model::update_scene(&p, &sid, |s| s["collision"] = serde_json::json!(rows)), None);
                        }
                    }
                });
            }
            areas_section(ui, h, &p, &users, st);
        });
    });
    if out.is_some() {
        return out;
    }
    let p = h.present.clone();
    let a = assets::find(&p, Kind::Background, &st.id)?;
    st.paint.walls = st.walls_of.as_ref().and_then(|w| crate::model::scene_by_id(&p, w)).and_then(|s| {
        s.scene["collision"].as_array().map(|rows| rows.iter().map(|r| r.as_str().unwrap_or("").to_owned()).collect())
    });
    st.paint.walls_scene = st.walls_of.as_ref().and_then(|w| crate::model::scene_by_id(&p, w)).map(|s| (s.id().to_owned(), s.scene["type"] == "platformer"));
    let editing = st.area.as_ref().and_then(|id| crate::areas::of_background(&p, &st.id).into_iter().find(|a| &a.id == id));
    if st.area.is_some() && editing.is_none() {
        st.area = None;
    }
    if let Some(ar) = editing
        && let Some(sp) = assets::find(&p, Kind::Sprite, &ar.sprite)
    {
        area_editor(ui, h, images, &p, &sp.v, &ar, st);
        return None;
    }
    st.paint.max_h = (ui.available_height() - 110.0).max(200.0);
    st.paint.can_animate = true;
    st.paint.marks = crate::areas::of_background(&p, &st.id)
        .iter()
        .filter_map(|ar| {
            let sp = assets::find(&p, Kind::Sprite, &ar.sprite)?;
            let f = crate::areas::frames(&sp.v).into_iter().next()?;
            let (_, _, w, hh) = assets::frame_rect(&f, None);
            Some(((ar.x, ar.y, w as i64, hh as i64), ar.name.clone()))
        })
        .collect();
    let pic = images.picture(&p, a.source(), &a.v);
    match pic.as_ref() {
        Ok(pic) => {
            let area = (0, 0, pic.pens.w as i64, pic.pens.h as i64);
            crate::paint_ui::editor(ui, h, images, &mut st.paint, Kind::Background, &a.v, area, &[]);
        }
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
    if let Some(sel) = st.paint.animate.take() {
        match crate::areas::animate(&h.present.clone(), &st.id, sel) {
            Ok((np, id)) => {
                h.apply(np, None);
                st.area = Some(id);
                st.frame = 0;
                st.paint.sel = None;
                st.area_paint.tool = st.paint.tool;
                st.area_paint.pen = st.paint.pen;
            }
            Err(e) => st.paint.problem = Some(e),
        }
    }
    None
}

/// The background's layers in its inspector, top first: each shown or hidden, locked or not,
/// chosen to draw on, dragged to reorder; the chosen one renamed, copied, merged down,
/// deleted or moved; new layers, drawn, of stamps or imported.
fn layers_section(ui: &mut Ui, h: &mut History, p: &Project, v: &Value, st: &mut BackgroundUi) {
    use crate::layers;
    let id = st.id.clone();
    let list = layers::list(v);
    let chosen = st.paint.layer.clone().filter(|l| list.iter().any(|x| &x.id == l)).unwrap_or_else(|| list.last().map_or(String::new(), |l| l.id.clone()));
    let at = list.iter().position(|l| l.id == chosen).unwrap_or(0);
    let apply = |h: &mut History, st: &mut BackgroundUi, r: Result<Project, String>, then: Option<String>| match r {
        Ok(q) => {
            h.apply(q, None);
            if then.is_some() {
                st.paint.layer = then;
            }
            st.problem = None;
        }
        Err(e) => st.problem = Some(e),
    };
    crate::theme::section(ui, "Layers", true, |ui| {
        if !layers::is_layered(v) {
            ui.weak("One picture. Add a layer to draw paths, houses or trees above it, each kept apart so it can be moved or changed without touching the rest.");
        }
        let mut rows = vec![];
        for (k, l) in list.iter().enumerate().rev() {
            let r = ui.horizontal(|ui| {
                let grip = ui.add(egui::Label::new(crate::theme::icon(crate::icons::GRIP).color(crate::theme::palette(ui).weak)).sense(Sense::drag()));
                grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Drag {} to reorder", l.name)));
                if grip.drag_started() {
                    st.layer_drag = Some(k);
                }
                let (glyph, tip) = if l.hidden { (crate::icons::EYE_SLASH, format!("Show {}", l.name)) } else { (crate::icons::EYE, format!("Hide {}", l.name)) };
                if crate::theme::icon_button(ui, glyph, &tip).clicked() {
                    apply(h, st, layers::set_hidden(p, &id, &l.id, !l.hidden), None);
                }
                let (glyph, tip) = if l.locked { (crate::icons::LOCK, format!("Unlock {}", l.name)) } else { (crate::icons::LOCK_OPEN, format!("Lock {}", l.name)) };
                if crate::theme::icon_button(ui, glyph, &tip).clicked() {
                    apply(h, st, layers::set_locked(p, &id, &l.id, !l.locked), None);
                }
                let mut text = RichText::new(&l.name);
                if l.hidden {
                    text = text.weak();
                }
                let kind = if l.is_stamps() { "stamps" } else if l.imported() { "imported picture" } else { "" };
                let r = ui.selectable_label(l.id == chosen, text);
                let label = format!("Layer {}", l.name);
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, l.id == chosen, &label));
                if !kind.is_empty() {
                    ui.weak(kind);
                }
                if r.on_hover_text("Draw on this layer").clicked() {
                    st.paint.layer = Some(l.id.clone());
                    st.layer_name = None;
                    if l.is_stamps() && !matches!(st.paint.tool, crate::paint::Tool::Stamp | crate::paint::Tool::Select) {
                        st.paint.tool = crate::paint::Tool::Stamp;
                    }
                }
            });
            rows.push(r.response.rect);
        }
        // A row dragged: a line where it will go, and there when let go.
        if let Some(from) = st.layer_drag
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            // Rows are top first; places are bottom first.
            let above = rows.iter().position(|r| pos.y < r.center().y).unwrap_or(rows.len());
            let to = list.len() - above;
            let y = match (above.checked_sub(1).and_then(|k| rows.get(k)), rows.get(above)) {
                (Some(a), Some(b)) => (a.max.y + b.min.y) / 2.0,
                (None, Some(b)) => b.min.y,
                (Some(a), None) => a.max.y,
                (None, None) => 0.0,
            };
            if let Some(r) = rows.first() {
                ui.painter().line_segment([pos2(r.min.x, y), pos2(r.max.x, y)], Stroke::new(2.0, Color32::from_rgb(240, 120, 40)));
            }
            if ui.input(|i| i.pointer.any_released()) {
                st.layer_drag = None;
                let to = if to > from { to - 1 } else { to };
                if to != from {
                    let lid = list[from].id.clone();
                    apply(h, st, layers::move_to(p, &id, &lid, to), Some(lid));
                }
            }
        }
        st.layer_rows = rows;
        let Some(l) = list.get(at).cloned() else { return };
        // The chosen layer: its name, then what can be done to it.
        if layers::is_layered(v) {
            let l_id = crate::theme::row(ui, "Layer name", |ui| {
                let typed = st.layer_name.as_ref().filter(|(lid, _)| *lid == l.id).map_or(l.name.clone(), |(_, t)| t.clone());
                let mut name = typed;
                let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY));
                if r.changed() {
                    st.layer_name = Some((l.id.clone(), name.clone()));
                    if !name.trim().is_empty() {
                        apply(h, st, layers::rename(p, &id, &l.id, &name), None);
                    }
                }
                r
            });
            let _ = l_id;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Layer").on_hover_text("A new empty layer over this one, to draw on").clicked() {
                match layers::add(p, &id, Some(&l.id), false) {
                    Ok((q, n)) => apply(h, st, Ok(q), Some(n)),
                    Err(e) => st.problem = Some(e),
                }
            }
            if ui.button("+ Stamp layer").on_hover_text("A layer that keeps each stamp put on it, to move or delete any time").clicked() {
                match layers::add(p, &id, Some(&l.id), true) {
                    Ok((q, n)) => {
                        apply(h, st, Ok(q), Some(n));
                        st.paint.tool = crate::paint::Tool::Stamp;
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
            if ui.button("Import as a layer...").on_hover_text("A picture, adjusted in the import window, as a layer over this one").clicked()
                && let Some(file) = pick_file("A picture for a layer", exts(Kind::Background))
            {
                match file {
                    Ok(f) => st.open_import = Some(Request { kind: Kind::Background, target: Target::Layer(id.clone(), Some(l.id.clone())), file: Some(f) }),
                    Err(e) => st.problem = Some(e),
                }
            }
        });
        if !layers::is_layered(v) {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Duplicate").on_hover_text("A copy of this layer over it").clicked() {
                match layers::duplicate(p, &id, &l.id) {
                    Ok((q, n)) => apply(h, st, Ok(q), Some(n)),
                    Err(e) => st.problem = Some(e),
                }
            }
            if ui.add_enabled(at > 0, egui::Button::new("Merge down")).on_hover_text("Put this layer into the one below it, as one picture").clicked() {
                let below = list[at - 1].id.clone();
                apply(h, st, layers::merge_down(p, &id, &l.id), Some(below));
            }
            if ui.add_enabled(list.len() > 1, egui::Button::new(RichText::new("Delete layer").color(crate::theme::palette(ui).danger))).clicked() {
                let next = list.get(at + 1).or(at.checked_sub(1).and_then(|k| list.get(k))).map(|x| x.id.clone());
                apply(h, st, layers::delete(p, &id, &l.id), next);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Move layer").on_hover_text("Move everything on it; Shift moves 8 pixels");
            let step = if ui.input(|i| i.modifiers.shift) { 8 } else { 1 };
            for (name, dx, dy, arrow) in [("Move layer left", -1, 0, "←"), ("Move layer right", 1, 0, "→"), ("Move layer up", 0, -1, "↑"), ("Move layer down", 0, 1, "↓")] {
                let r = ui.add_enabled(!l.locked, egui::Button::new(arrow)).on_hover_text(format!("{name}: a pixel, or 8 with Shift"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !l.locked, name));
                if r.clicked() {
                    apply(h, st, layers::nudge(p, &id, &l.id, dx * step, dy * step), None);
                }
            }
        });
        if let Some(path) = l.picture() {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Replace picture...").on_hover_text("Pick a new picture for this layer; you can crop and adjust it first").clicked()
                    && let Some(file) = pick_file("A new picture for the layer", exts(Kind::Background))
                {
                    match file {
                        Ok(f) => st.open_import = Some(Request { kind: Kind::Background, target: Target::ReplaceLayer(id.clone(), l.id.clone()), file: Some(f) }),
                        Err(e) => st.problem = Some(e),
                    }
                }
                if ui.button("Adjust the picture...").on_hover_text("Its size and crop, and how its colours become the four shades").clicked() {
                    st.open_import = Some(Request { kind: Kind::Background, target: Target::AdjustLayer(id.clone(), l.id.clone()), file: None });
                }
                if ui.button("Open in another program").on_hover_text(format!("Open {path} with the program your computer opens PNGs with: it reloads here each time that program saves it")).clicked() {
                    st.open_outside = true;
                }
            });
        }
        if l.is_stamps() {
            ui.weak("Stamp places a stamp; click one to choose it, drag it to move it.");
            if ui.button("Turn into pixels").on_hover_text("Make it an ordinary layer of what its stamps draw, to draw on").clicked() {
                apply(h, st, layers::turn_into_pixels(p, &id, &l.id), None);
            }
        }
        ui.checkbox(&mut st.paint.alone, "Show this layer alone").on_hover_text("Hide the others while you look at this one; see-through parts show the checker");
    });
}

/// The background's animated areas in its inspector: each to draw, where it plays, what it
/// costs.
fn areas_section(ui: &mut Ui, h: &mut History, p: &Project, users: &[crate::model::SceneFile], st: &mut BackgroundUi) {
    use crate::areas;
    crate::theme::section(ui, "Animated areas", true, |ui| {
        let list = areas::of_background(p, &st.id);
        if list.is_empty() {
            ui.weak("Select part of the picture, then Animate this area: water, torches, anything that moves.");
        }
        for a in &list {
            let where_ = match &a.scene {
                None => "every scene".to_owned(),
                Some(s) => crate::model::scene_by_id(p, s).map_or(s.clone(), |s| s.name().to_owned()),
            };
            let on = st.area.as_deref() == Some(a.id.as_str());
            let r = ui.selectable_label(on, &a.name).on_hover_text(format!("At {}, {}; plays in {where_}. Click to draw its frames.", a.x, a.y));
            if r.clicked() {
                st.area = if on { None } else { Some(a.id.clone()) };
                st.frame = 0;
            }
        }
        let Some(a) = st.area.as_ref().and_then(|id| list.iter().find(|a| &a.id == id)).cloned() else { return };
        let Some(sp) = assets::find(p, Kind::Sprite, &a.sprite) else { return };
        ui.add_space(4.0);
        let l = ui.label("Area name").id;
        let mut name = a.name.clone();
        if ui.text_edit_singleline(&mut name).labelled_by(l).changed() && !name.trim().is_empty() {
            h.apply(areas::rename(p, &st.id, &a.id, name.trim()), Some(&format!("area-name:{}", a.id)));
        }
        let l = ui.label("Plays in").id;
        let shown = match &a.scene {
            None => "Every scene using the background".to_owned(),
            Some(s) => users.iter().find(|u| u.id() == s).map_or(s.clone(), |u| format!("Only {}", u.name())),
        };
        let mut place = a.scene.clone();
        ComboBox::from_id_salt(("area-place", &a.id))
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut place, None, "Every scene using the background");
                for u in users {
                    ui.selectable_value(&mut place, Some(u.id().to_owned()), format!("Only {}", u.name()));
                }
            })
            .response
            .labelled_by(l);
        if place != a.scene {
            h.apply(areas::set_place(p, &st.id, &a.id, place.as_deref()), None);
        }
        let fr = areas::frames(&sp.v);
        let (_, _, w, hh) = fr.first().map_or((0, 0, 0, 0), |f| assets::frame_rect(f, None));
        let (bytes, rate) = areas::dma_cost(&sp.v);
        ui.weak(format!(
            "{w}x{hh} pixels, {} frame{}. It takes one of a scene's 16 actor slots. {}",
            fr.len(),
            if fr.len() == 1 { "" } else { "s" },
            if rate > 0.0 { format!("Each change of frame moves about {bytes} bytes by DMA, {rate:.1} times a second.") } else { "With one frame it doesn't change: add frames below.".to_owned() }
        ));
        ui.horizontal(|ui| {
            if ui.button("Back to the background").clicked() {
                st.area = None;
            }
            if crate::theme::danger(ui, "Delete area").clicked() {
                h.apply(areas::delete(p, &st.id, &a.id), None);
                st.area = None;
            }
        });
    });
}

/// An animated area's frame drawn over the background, then its timeline.
fn area_editor(ui: &mut Ui, h: &mut History, images: &mut Images, p: &Project, sprite: &Value, ar: &crate::areas::AreaRef, st: &mut BackgroundUi) {
    use crate::areas;
    let fr = areas::frames(sprite);
    if fr.is_empty() {
        return;
    }
    st.frame = st.frame.min(fr.len() - 1);
    let (fx, fy, fw, fh) = assets::frame_rect(&fr[st.frame], None);
    ui.horizontal(|ui| {
        ui.strong(&ar.name);
        ui.weak(format!("frame {} of {}, drawn over the background (shade 0 shows it through)", st.frame + 1, fr.len()));
    });
    st.area_paint.backdrop = areas::backdrop(p, &st.id, ar, fw, fh);
    st.area_paint.max_h = (ui.available_height() - 230.0).max(160.0);
    let onions: Vec<crate::paint_ui::Onion> = if st.frame > 0 {
        let (px, py, pw, ph) = assets::frame_rect(&fr[st.frame - 1], None);
        vec![((px as i64, py as i64, pw as i64, ph as i64), (0, 0))]
    } else {
        vec![]
    };
    crate::paint_ui::editor(ui, h, images, &mut st.area_paint, Kind::Sprite, sprite, (fx as i64, fy as i64, fw as i64, fh as i64), &onions);
    area_timeline(ui, h, images, sprite, ar, st);
}

/// An area's frames: pick one to draw, add, remove, reorder, how long each lasts, and the
/// area playing over its background.
fn area_timeline(ui: &mut Ui, h: &mut History, images: &mut Images, sprite: &Value, ar: &crate::areas::AreaRef, st: &mut BackgroundUi) {
    use crate::areas;
    let p = &h.present.clone();
    let Some(sprite) = assets::find(p, Kind::Sprite, sprite["id"].as_str().unwrap_or("")).map(|s| s.v) else { return };
    let fr = areas::frames(&sprite);
    let id = sprite["id"].as_str().unwrap_or("").to_owned();
    let src = sprite["source"].as_str().unwrap_or("").to_owned();
    let pic = images.picture(p, &src, &sprite);
    let Ok(pic) = pic.as_ref() else { return };
    let pens = pic.pens.clone();
    st.frame = st.frame.min(fr.len().saturating_sub(1));
    let backdrop = {
        let (_, _, w, hh) = assets::frame_rect(&fr[0], None);
        areas::backdrop(p, &st.id, ar, w, hh)
    };
    let bd_tex = backdrop.as_ref().map(|b| images.texture(ui.ctx(), &format!("area-backdrop:{}", ar.id), crate::images::hash_pens(b), || color_image(b, (0, 0, b.w, b.h), false, false)));
    // A frame over its background, fitted to `room`.
    let thumb = |ui: &mut Ui, images: &mut Images, painter: &egui::Painter, f: &Value, room: Rect| {
        let r = assets::frame_rect(f, None);
        let k = (room.width() / r.2.max(1) as f32).min(room.height() / r.3.max(1) as f32).clamp(0.25, 8.0);
        let at = Rect::from_center_size(room.center(), vec2(r.2 as f32 * k, r.3 as f32 * k));
        if let Some(t) = &bd_tex {
            painter.image(t.id(), at, uv(), Color32::WHITE);
        }
        let key = format!("areaframe:{src}:{r:?}");
        let t = images.texture(ui.ctx(), &key, version(p, &src), || color_image(&pens, r, false, true));
        painter.image(t.id(), at, uv(), Color32::WHITE);
    };
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("FRAMES").small().weak());
        ui.weak("Click one to draw it, drag one to move it; each is as wide as it lasts.");
    });
    ui.horizontal(|ui| {
        egui::ScrollArea::horizontal().id_salt(("area-frames", &ar.id)).max_width((ui.available_width() - 150.0).max(200.0)).show(ui, |ui| {
            let mut tiles = vec![];
            ui.horizontal(|ui| {
                for (i, f) in fr.iter().enumerate() {
                    let d = f["duration"].as_i64().unwrap_or(1);
                    let w = (d as f32 * 3.0).clamp(56.0, 180.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, 70.0), Sense::click_and_drag());
                    let label = format!("Area frame {}", i + 1);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == st.frame, &label));
                    tiles.push(rect);
                    if resp.drag_started() {
                        st.area_drag = Some(i);
                    }
                    let label = format!("Frame {}", i + 1);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == st.frame, &label));
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 4.0, if i == st.frame { Color32::from_rgb(0x2c, 0x4a, 0x6e) } else { Color32::from_gray(45) });
                    thumb(ui, images, &painter, f, Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(w - 8.0, 46.0)));
                    painter.text(rect.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, format!("{}", i + 1), FontId::proportional(11.0), Color32::WHITE);
                    painter.text(rect.right_bottom() + vec2(-4.0, -3.0), Align2::RIGHT_BOTTOM, format!("{d}t"), FontId::proportional(11.0), Color32::LIGHT_GRAY);
                    if i == st.frame {
                        painter.rect_stroke(rect, 4.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
                    }
                    if resp.on_hover_text(format!("{d} ticks ({} ms)", assets::ms_from_ticks(d))).clicked() {
                        st.frame = i;
                    }
                }
                // A frame dragged: a line where it will go, and there when let go.
                if let Some(from) = st.area_drag
                    && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                {
                    let to = tiles.iter().position(|r| pos.x < r.center().x).unwrap_or(tiles.len());
                    // Between two frames, or just inside the first's or the last's edge (the scroll area clips past them).
                    let x = match (to.checked_sub(1).and_then(|k| tiles.get(k)), tiles.get(to)) {
                        (Some(a), Some(b)) => (a.max.x + b.min.x) / 2.0,
                        (None, Some(b)) => b.min.x + 1.0,
                        (Some(a), None) => a.max.x - 1.0,
                        (None, None) => 0.0,
                    };
                    if let Some(r) = tiles.first() {
                        ui.painter().line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(2.0, Color32::from_rgb(240, 120, 40)));
                    }
                    if ui.input(|i| i.pointer.any_released()) {
                        st.area_drag = None;
                        if to != from && to != from + 1 {
                            h.apply(areas::move_to(p, &id, from, to), None);
                            st.frame = crate::sprites::landing(from, to);
                        }
                    }
                }
                st.area_tiles = tiles;
            });
        });
        // The area playing at true speed, over its background.
        ui.vertical(|ui| {
            ui.checkbox(&mut st.playing, "Play");
            let (rect, _) = ui.allocate_exact_size(vec2(120.0, 60.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 2.0, BACKDROP);
            let shown = if st.playing {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                areas::frame_at(&sprite, (ui.input(|i| i.time) * 60.0) as u64).map_or(st.frame, |(i, _)| i)
            } else {
                st.frame
            };
            thumb(ui, images, &painter, &fr[shown], rect);
        });
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Frame").on_hover_text("A copy of this frame, after it").clicked() {
            match areas::add_frame(p, &id, st.frame) {
                Ok(np) => {
                    h.apply(np, None);
                    st.frame += 1;
                }
                Err(e) => st.area_paint.problem = Some(e),
            }
        }
        if ui.add_enabled(fr.len() > 1, egui::Button::new("Delete frame")).clicked() {
            h.apply(areas::delete_frame(p, &id, st.frame), None);
            st.frame = st.frame.saturating_sub(1);
        }
        if ui.add_enabled(st.frame > 0, egui::Button::new("Earlier")).on_hover_text("Swap it with the frame before").clicked() {
            h.apply(areas::move_frame(p, &id, st.frame, false), None);
            st.frame -= 1;
        }
        if ui.add_enabled(st.frame + 1 < fr.len(), egui::Button::new("Later")).on_hover_text("Swap it with the frame after").clicked() {
            h.apply(areas::move_frame(p, &id, st.frame, true), None);
            st.frame += 1;
        }
        // Just added or removed: the next frame shows it.
        let Some(f) = fr.get(st.frame) else { return };
        let l = ui.label("Lasts").id;
        let mut d = f["duration"].as_i64().unwrap_or(1);
        if ui.add(DragValue::new(&mut d).range(1..=255).suffix(" ticks")).labelled_by(l).changed() {
            h.apply(areas::set_duration(p, &id, st.frame, d), Some(&format!("area-duration:{id}:{}", st.frame)));
        }
        ui.weak(format!("({} ms; 60 ticks a second)", assets::ms_from_ticks(d)));
    });
}
