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
    let ln = ui.label("Name").id;
    let mut name = v["name"].as_str().unwrap_or("").to_owned();
    if ui.text_edit_singleline(&mut name).labelled_by(ln).changed() {
        h.apply(assets::update(p, kind, &id, |v| v["name"] = name.clone().into()), Some(&format!("asset:{id}:name")));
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
    ui.add_space(4.0);
    ui.strong("Shades");
    if colours.len() <= 4 {
        let see = if kind == Kind::Sprite { " The lightest is see-through in sprites." } else { "" };
        ui.weak(format!("The picture has {} colour(s), and each becomes one shade.{see}", colours.len()));
        // Each colour's pen, read from the converted picture.
        let pens = pic.as_ref().as_ref().ok().map(|x| &x.pens);
        let pen_of = |c: [u8; 3]| {
            let i = orig.px.iter().position(|q| q[3] >= 128 && [q[0], q[1], q[2]] == c);
            i.and_then(|i| pens.map(|pp| pp.px[i])).unwrap_or(0)
        };
        let now: Vec<([u8; 3], u8)> = colours.iter().map(|&c| (c, pen_of(c))).collect();
        egui::Grid::new(("shades", &id)).num_columns(3).show(ui, |ui| {
            for (i, &(c, pen)) in now.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                let l = ui.label(assets::hex(c)).id;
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
        if v["import"]["colourOrder"].is_array() && ui.button("Shades by brightness").on_hover_text("Lightest colour to the lightest shade").clicked() {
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

// ---------------------------------------------------------------- backgrounds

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
    egui::Panel::right(("bg-inspector", &st.id)).resizable(false).exact_size(300.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Background");
            common(ui, h, &p, images, Kind::Background, &a.v, &mut st.problem, &mut st.open_import, &mut st.open_outside);
            let (bw, bh) = crate::model::background_size(&p, &st.id);
            ui.add_space(6.0);
            ui.weak(format!("{bw}x{bh} pixels; {} bytes of ROM (2 bits a pixel).", bw * bh / 4));
            ui.weak(if users.is_empty() {
                "No scene uses it yet: pick it in a scene's inspector.".into()
            } else {
                format!("Used by: {}", users.iter().map(|s| s.name()).collect::<Vec<_>>().join(", "))
            });
            if !users.is_empty() {
                ui.add_space(6.0);
                ui.strong("Walls");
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
            }
            areas_section(ui, h, &p, &users, st);
            ui.add_space(8.0);
            if ui.button("Delete background").clicked() {
                match assets::delete(&p, Kind::Background, &st.id) {
                    Ok(np) => {
                        h.apply(np, None);
                        out = Some("Background deleted.".into());
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
            if let Some(m) = &st.problem {
                ui.colored_label(ui.visuals().error_fg_color, m);
            }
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

/// The background's animated areas in its inspector: each to draw, where it plays, what it
/// costs.
fn areas_section(ui: &mut Ui, h: &mut History, p: &Project, users: &[crate::model::SceneFile], st: &mut BackgroundUi) {
    use crate::areas;
    ui.add_space(6.0);
    ui.strong("Animated areas");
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
        if ui.button("Delete area").clicked() {
            h.apply(areas::delete(p, &st.id, &a.id), None);
            st.area = None;
        }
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
    egui::Panel::right("sprite-inspector").resizable(true).default_size(340.0).min_size(280.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            closed = inspector(ui, h, &p, images, &s, &pic, st);
        });
    });
    egui::CentralPanel::default().show(ui, |ui| {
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
        if ui.button("Delete animation").clicked() {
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
    ui.horizontal(|ui| {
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
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 200.0).max(300.0));
                crate::paint_ui::editor(ui, h, images, &mut st.paint, Kind::Sprite, s, area, &onions);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                preview(ui, p, images, s, pic, st, &fr, &mode, layout, left);
            });
        });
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
    ui.add_space(4.0);
    timeline(ui, h, p, images, s, pic, st, &fr);
    // The picture to pick frames from, unless the editor lays it out (its frames are the
    // timeline's). A frame just added shows next time.
    if !crate::sprites::is_owned(s) && st.frame < fr.len() {
        ui.add_space(8.0);
        sheet(ui, h, p, images, s, pic, st, &fr);
    }
}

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
    ui.add_space(8.0);
    walking(ui, p, images, s, pic, st);
}

/// The facing's name (`DIR_*`).
fn facing_name(dir: u8) -> &'static str {
    ["down", "up", "right", "left"].get(dir as usize).copied().unwrap_or("?")
}

/// The sprite walking with the arrow keys over a background, as the engine walks the player
/// (`walk.rs`): idle or walk and the facing as it picks them, at the game's speed, inside the
/// background's edges, the screen following it. And a button to walk it on the console.
fn walking(ui: &mut Ui, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi) {
    use crate::walk::{self, Over};
    ui.label(RichText::new("WALKING IN A SCENE").small().weak());
    let name_of = |v: &Value| v["name"].as_str().unwrap_or("?").to_owned();
    let backgrounds: Vec<(String, String)> = assets::all(p, Kind::Background).iter().map(|b| (b.id().to_owned(), name_of(&b.v))).collect();
    let scenes: Vec<(String, String)> = crate::model::scenes(p).iter().map(|sc| (sc.id().to_owned(), name_of(&sc.scene))).collect();
    if st.walk_over.as_ref().is_none_or(|o| match o {
        Over::Scene(id) => !scenes.iter().any(|s| &s.0 == id),
        Over::Background(id) => !backgrounds.iter().any(|b| &b.0 == id),
        Over::Plain => false,
    }) {
        // The start scene, at first (or one that's gone).
        let start = p.read_json("project.json").and_then(|j| j["start"]["scene"].as_str().map(str::to_owned));
        st.walk_over = Some(match start.filter(|sc| scenes.iter().any(|s| &s.0 == sc)).or_else(|| scenes.first().map(|s| s.0.clone())) {
            Some(sc) => Over::Scene(sc),
            None => backgrounds.first().map_or(Over::Plain, |b| Over::Background(b.0.clone())),
        });
        st.walk = None;
    }
    let over = st.walk_over.clone().unwrap_or(Over::Plain);
    ui.horizontal(|ui| {
        let l = ui.label("Over").id;
        let name = match &over {
            Over::Plain => "Nothing (plain)".to_owned(),
            Over::Background(id) => backgrounds.iter().find(|b| &b.0 == id).map_or("?".into(), |b| b.1.clone()),
            Over::Scene(id) => scenes.iter().find(|b| &b.0 == id).map_or("?".into(), |b| format!("{} (scene)", b.1)),
        };
        let mut pick = None;
        ComboBox::from_id_salt(("walk-bg", &st.sprite))
            .selected_text(name)
            .show_ui(ui, |ui| {
                if ui.selectable_label(over == Over::Plain, "Nothing (plain)").clicked() {
                    pick = Some(Over::Plain);
                }
                for (id, n) in &scenes {
                    let o = Over::Scene(id.clone());
                    if ui.selectable_label(over == o, format!("{n} (scene)")).on_hover_text("Its background and walls, moving as the scene's kind does (top-down, platformer or shmup)").clicked() {
                        pick = Some(o);
                    }
                }
                for (id, n) in &backgrounds {
                    let o = Over::Background(id.clone());
                    if ui.selectable_label(over == o, n).clicked() {
                        pick = Some(o);
                    }
                }
            })
            .response
            .labelled_by(l);
        if let Some(o) = pick {
            st.walk_over = Some(o);
            st.walk = None;
        }
    });
    let over = st.walk_over.clone().unwrap_or(Over::Plain);
    // The background's pens, and the world: its size, and a scene's walls and kind.
    let bg = over.background(p).and_then(|id| assets::find(p, Kind::Background, &id)).and_then(|b| {
        let path = b.v["source"].as_str().unwrap_or("").to_owned();
        let pic = images.picture(p, &path, &b.v);
        let pens = pic.as_ref().as_ref().ok()?.pens.clone();
        let key = format!("walk-bg:{path}:{}", b.v["import"]);
        let t = images.texture(ui.ctx(), &key, version(p, &path), || crate::images::color_image(&pens, (0, 0, pens.w, pens.h), false, false));
        Some((t, pens.w as i32, pens.h as i32))
    });
    let world = over.world(p, bg.as_ref().map_or(200, |b| b.1), bg.as_ref().map_or(160, |b| b.2));
    let scene = (world.w, world.h);
    let g = |k: &str| s["hitbox"][k].as_i64().unwrap_or(0) as i32;
    let (hx, hy, hw, hh) = (g("x"), g("y"), g("w"), g("h"));
    let now = ui.input(|i| i.time);
    let w = st.walk.get_or_insert_with(|| {
        let (x, y) = walk::start_in(s, &world);
        walk::Walker::new(s, x, y, walk::DIR_DOWN)
    });
    if st.walk_clock.0 == 0.0 || now < st.walk_clock.0 {
        st.walk_clock = (now, 0);
    }
    let speed = p.read_json("project.json").and_then(|j| j["player"]["speed"].as_f64()).map_or(256, |v| (v * 256.0) as u16);

    let (area, _) = ui.allocate_exact_size(vec2(200.0, 160.0), Sense::hover());
    let id = egui::Id::unique(("walk-preview", &st.sprite));
    let resp = ui.interact(area, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Walking preview (click it, then use the arrow keys)"));
    if resp.clicked() {
        resp.request_focus();
    }
    let focused = resp.has_focus();
    if focused {
        ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
    }
    let pad = if focused { ui.input(walk::pad_of) } else { 0 };
    // The ticks since it started, at the console's rate (a few at most after a stall).
    let due = ((now - st.walk_clock.0) * crate::play::FPS) as u64;
    let n = due.saturating_sub(st.walk_clock.1);
    for _ in 0..n.min(8) {
        w.tick(s, pad, speed, &world, (hw, hh));
    }
    st.walk_clock.1 = due;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    let w = *w;
    st.walk_area = Some(area);

    let painter = ui.painter_at(area);
    // The screen follows the sprite, inside the scene.
    let (ox, oy) = (w.x - hx, w.y - hy);
    let cam = ((ox - 100).clamp(0, scene.0 - 200), (oy - 80).clamp(0, scene.1 - 160));
    painter.rect_filled(area, 0.0, crate::images::shade(0));
    if let Some((t, bw, bh)) = &bg {
        let at = Rect::from_min_size(area.min - vec2(cam.0 as f32, cam.1 as f32), vec2(*bw as f32, *bh as f32));
        painter.image(t.id(), at, uv(), Color32::WHITE);
    }
    let shown = w.shown(s);
    if let Some(sh) = &shown
        && let Some(f) = s["animations"][&sh.anim]["facings"][sh.set].get(sh.frame)
    {
        let (t, rc) = frame_texture(ui, images, p, s, pic, f, sh.mirror);
        let (fx, fy) = origin(f);
        let x0 = if sh.mirror { fx - rc.2 as i64 } else { -fx };
        let o = area.min + vec2((ox - cam.0) as f32, (oy - cam.1) as f32);
        painter.image(t.id(), Rect::from_min_size(o + vec2(x0 as f32, -fy as f32), vec2(rc.2 as f32, rc.3 as f32)), uv(), Color32::WHITE);
    }
    if focused {
        painter.rect_stroke(area, 0.0, Stroke::new(1.5, ui.visuals().selection.stroke.color), StrokeKind::Inside);
    }
    let what = match &shown {
        Some(sh) => {
            let doing = match w.anim {
                walk::WALK => format!("Walking {}", facing_name(w.dir)),
                walk::JUMP => format!("Jumping, facing {}", facing_name(w.dir)),
                walk::FALL => format!("Falling, facing {}", facing_name(w.dir)),
                walk::CLIMB => "Climbing".to_owned(),
                _ => format!("Standing, facing {}", facing_name(w.dir)),
            };
            format!("{doing}: {}, frame {}{}", sh.anim, sh.frame + 1, if sh.mirror { " (mirrored)" } else { "" })
        }
        None => "It has nothing to show".into(),
    };
    ui.weak(what);
    if !focused {
        ui.weak(match world.moves {
            walk::Moves::TopDown => "Click it, then walk with the arrow keys.",
            walk::Moves::Platformer { run: 0, .. } => "Click it, then walk with the arrow keys and jump with Space (A); Up and Down climb ladders, and Down and Space drop through a one-way cell.",
            walk::Moves::Platformer { .. } => "Click it, then walk with the arrow keys and jump with Space (A); Up and Down climb ladders, Down and Space drop through a one-way cell, and Shift runs.",
            walk::Moves::Shmup => "Click it, then fly with the arrow keys (its shots aren't shown here).",
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(220.0);
        if ui.button("Back to the middle").clicked() {
            st.walk = None;
        }
        if ui.button("Walk it on the console").on_hover_text("A small cart with this sprite as the player over this background, in the emulator: the exact look").clicked() {
            st.walk_console = Some(over.clone());
        }
    });
}

/// The set's frames in a row, each as wide as it lasts. Click to pick one (Shift or Ctrl:
/// several); drag one to move it, Alt-drag to copy it, Alt-Shift-drag for a linked copy (the
/// same picture, shown once: drawing on it draws on both); drag a frame's right edge to set
/// how long it (or every frame picked) lasts.
#[allow(clippy::too_many_arguments)]
fn timeline(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi, fr: &[Value]) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("FRAMES").small().weak());
        ui.weak("Drag to move, Alt-drag to copy, Alt-Shift-drag to link; drag a right edge to make it last longer.");
    });
    let links = crate::sprites::links_of(fr);
    let mods = ui.input(|i| i.modifiers);
    let mut tiles = vec![];
    egui::ScrollArea::horizontal().id_salt("timeline").show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, f) in fr.iter().enumerate() {
                let mut d = f["duration"].as_i64().unwrap_or(1);
                // While its edge is dragged, a frame shows the length it will have.
                if let Some(TimelineDrag::Length { frame, start, dx }) = st.tl
                    && (frame == i || (st.selected.contains(&i) && (frame == st.frame || st.selected.contains(&frame))))
                {
                    d = (start + (dx / TICK_W).round() as i64).clamp(1, 255);
                }
                let w = (d as f32 * TICK_W).clamp(48.0, 200.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 76.0), Sense::click_and_drag());
                let label = format!("Frame {}", i + 1);
                let picked = i == st.frame || st.selected.contains(&i);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label));
                // The right edge, on top: how long it lasts.
                let edge = Rect::from_min_max(pos2(rect.max.x - 7.0, rect.min.y), rect.max);
                let eresp = ui.interact(edge, egui::Id::unique(("frame-edge", &st.sprite, &st.anim, &st.set, i)), Sense::drag());
                let elabel = format!("Frame {} length", i + 1);
                eresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &elabel));
                if eresp.hovered() || eresp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4.0, if picked { Color32::from_rgb(0x2c, 0x4a, 0x6e) } else { Color32::from_gray(45) });
                let (t, rc) = frame_texture(ui, images, p, s, pic, f, false);
                let room = vec2(rect.width() - 8.0, 50.0);
                let k = (room.x / rc.2.max(1) as f32).min(room.y / rc.3.max(1) as f32).clamp(0.25, 4.0);
                let size = vec2(rc.2 as f32 * k, rc.3 as f32 * k);
                let at = Rect::from_center_size(pos2(rect.center().x, rect.min.y + 6.0 + 25.0), size);
                painter.rect_filled(at, 0.0, crate::images::shade(0));
                painter.image(t.id(), at, uv(), Color32::WHITE);
                painter.text(rect.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, format!("{}", i + 1), FontId::proportional(11.0), Color32::WHITE);
                painter.text(rect.right_bottom() + vec2(-9.0, -3.0), Align2::RIGHT_BOTTOM, format!("{d}t"), FontId::proportional(11.0), Color32::LIGHT_GRAY);
                if let Some(j) = links[i] {
                    let gold = Color32::from_rgb(240, 180, 60);
                    painter.text(rect.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, format!("= {}", j + 1), FontId::proportional(11.0), gold);
                    painter.line_segment([rect.left_bottom() + vec2(3.0, -1.5), rect.right_bottom() + vec2(-3.0, -1.5)], Stroke::new(2.0, gold));
                }
                painter.rect_filled(edge.shrink2(vec2(2.5, 18.0)), 1.0, Color32::from_gray(if eresp.hovered() { 200 } else { 90 }));
                if picked {
                    painter.rect_stroke(rect, 4.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
                }
                let hint = match links[i] {
                    Some(j) => format!("{d} ticks ({} ms); linked to frame {}: the same picture", assets::ms_from_ticks(d), j + 1),
                    None => format!("{d} ticks ({} ms)", assets::ms_from_ticks(d)),
                };
                let resp = resp.on_hover_text(hint);
                if resp.clicked() {
                    if mods.shift || mods.command || mods.ctrl {
                        if i != st.frame && !st.selected.remove(&i) {
                            st.selected.insert(i);
                        }
                    } else {
                        st.selected.clear();
                        st.frame = i;
                    }
                }
                if eresp.drag_started() {
                    st.tl = Some(TimelineDrag::Length { frame: i, start: f["duration"].as_i64().unwrap_or(1), dx: 0.0 });
                } else if resp.drag_started() && st.tl.is_none() {
                    st.tl = Some(if mods.alt && mods.shift {
                        TimelineDrag::Link(i)
                    } else if mods.alt {
                        TimelineDrag::Copy(i)
                    } else {
                        TimelineDrag::Move(i)
                    });
                }
                if let Some(TimelineDrag::Length { frame, dx, .. }) = &mut st.tl
                    && *frame == i
                {
                    *dx += eresp.drag_delta().x;
                }
                tiles.push(rect);
            }
        });
    });
    // Where a dragged frame would land: before the first frame whose middle is right of the
    // pointer.
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let slot = |x: f32| tiles.iter().filter(|r| r.center().x < x).count();
    if let (Some(TimelineDrag::Move(_) | TimelineDrag::Copy(_) | TimelineDrag::Link(_)), Some(pos)) = (st.tl, pointer) {
        let k = slot(pos.x);
        let x = match (k.checked_sub(1).and_then(|j| tiles.get(j)), tiles.get(k)) {
            (Some(a), Some(b)) => (a.max.x + b.min.x) / 2.0,
            (Some(a), None) => a.max.x + 3.0,
            (None, Some(b)) => b.min.x - 3.0,
            (None, None) => 0.0,
        };
        if let Some(r) = tiles.first() {
            ui.painter().line_segment([pos2(x, r.min.y - 2.0), pos2(x, r.max.y + 2.0)], Stroke::new(3.0, Color32::from_rgb(240, 180, 60)));
        }
    }
    let released = ui.input(|i| i.pointer.any_released());
    if released && let Some(d) = st.tl.take() {
        let (sid, an, set) = (st.sprite.clone(), st.anim.clone(), st.set.clone());
        let k = pointer.map_or(0, |pos| slot(pos.x));
        match d {
            TimelineDrag::Move(from) => {
                let to = crate::sprites::landing(from, k);
                if to != from {
                    h.apply(crate::sprites::move_to(p, &sid, &an, &set, from, k), None);
                    st.frame = to;
                    st.selected.clear();
                }
            }
            TimelineDrag::Copy(from) | TimelineDrag::Link(from) => match crate::sprites::copy_to(p, &sid, &an, &set, from, k, matches!(d, TimelineDrag::Link(_))) {
                Ok(np) => {
                    h.apply(np, None);
                    st.frame = k;
                    st.selected.clear();
                }
                Err(e) => st.problem = Some(e),
            },
            TimelineDrag::Length { frame, start, dx } => {
                let ticks = (start + (dx / TICK_W).round() as i64).clamp(1, 255);
                let mut all: Vec<usize> = vec![frame];
                if frame == st.frame || st.selected.contains(&frame) {
                    all.push(st.frame);
                    all.extend(st.selected.iter().copied());
                }
                if ticks != start || all.len() > 1 {
                    h.apply(crate::sprites::set_durations(p, &sid, &an, &set, &all, ticks), None);
                }
            }
        }
    }
    st.tiles = tiles;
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
    ui.heading("Sprite");
    common(ui, h, p, images, Kind::Sprite, s, &mut st.problem, &mut st.open_import, &mut st.open_outside);
    ui.separator();
    ui.strong("Hitbox");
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
    ui.separator();
    if let Ok(pic) = pic.as_ref() {
        ui.weak(format!("About {} bytes of ROM.", assets::sprite_cost(s, &pic.pens, pic.frame)));
    }
    if !crate::sprites::is_owned(s)
        && crate::paint::can_draw(s["source"].as_str().unwrap_or(""))
        && ui.button("Tidy the picture").on_hover_text("Lay the picture out as a row for each animation and facing, a frame in each cell, and keep it that way as frames change. Every frame looks the same.").clicked()
    {
        match crate::sprites::relayout(p, &sid) {
            Ok(np) => h.apply(np, None),
            Err(e) => st.problem = Some(e),
        }
    }
    let uses = assets::sprite_uses(p, &sid);
    ui.weak(if uses.is_empty() { "Not used yet: give it to an actor in a scene.".into() } else { format!("Used by: {}", uses.join(", ")) });
    let mut out = None;
    if ui.button("Delete sprite").clicked() {
        match assets::delete(p, Kind::Sprite, &sid) {
            Ok(np) => {
                h.apply(np, None);
                out = Some("Sprite deleted.".into());
            }
            Err(e) => st.problem = Some(e),
        }
    }
    ui.separator();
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
    ui.strong(format!("Frame {} of {}", i + 1, fr.len()));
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
