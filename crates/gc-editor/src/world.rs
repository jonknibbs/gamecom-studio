//! The world view: every scene at its place, with arrows from each door to where it leads,
//! the levels numbered on their scenes with arrows in their order, and the objects where
//! they start, with dashed arrows to what their Use tables use them on.
//! Drag a scene to move it (only the editor uses the layout), click it to open it.

use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::history::History;
use crate::images::{Images, color_image};
use crate::model::{Door, backgrounds, door_of, level_numbers, levels, project_json, scene_size, scenes, update_scene};

const SCALE: f32 = 0.5;

#[derive(Default)]
pub struct WorldUi {
    drag: Option<(String, Vec2, u32)>,
    strokes: u32,
}

/// What the user asked for.
pub enum Action {
    Open(String),
    NewScene,
}

pub fn show(ui: &mut Ui, h: &mut History, images: &mut Images, st: &mut WorldUi) -> Option<Action> {
    let p = h.present.clone();
    let mut action = None;
    ui.horizontal(|ui| {
        if ui.button("+ Scene").clicked() {
            action = Some(Action::NewScene);
        }
        ui.weak("Drag scenes to arrange them; click one to edit it. Arrows show where doors lead and the levels' order; dashed ones, what objects are used on.");
    });
    ui.add_space(6.0);
    let all = scenes(&p);
    let start = project_json(&p)["start"]["scene"].as_str().unwrap_or("").to_owned();
    let pos = |s: &serde_json::Value| vec2(s["world"]["x"].as_f64().unwrap_or(0.0) as f32, s["world"]["y"].as_f64().unwrap_or(0.0) as f32);
    let min = all.iter().map(|s| pos(&s.scene)).fold(Vec2::ZERO, |a, b| a.min(b));
    let max = all.iter().map(|s| pos(&s.scene)).fold(Vec2::ZERO, |a, b| a.max(b));
    // Room for the biggest scene past the furthest one.
    let biggest = all.iter().map(|s| {
        let (w, h) = scene_size(&p, &s.scene);
        vec2(w as f32, h as f32 + 20.0)
    });
    let biggest = biggest.fold(vec2(200.0, 180.0), |a, b| a.max(b));
    let size = (max - min + biggest) * SCALE + vec2(40.0, 40.0);
    egui::ScrollArea::both().show(ui, |ui| {
        let (resp, painter) = ui.allocate_painter(size, Sense::hover());
        let origin = resp.rect.min + vec2(20.0, 20.0);
        let at = |v: Vec2| origin + (v - min) * SCALE;
        let bgs = backgrounds(&p);
        let mut tiles: Vec<(String, Rect)> = vec![];
        for s in &all {
            let (w, h) = scene_size(&p, &s.scene);
            let r = Rect::from_min_size(at(pos(&s.scene)), vec2(w as f32, h as f32) * SCALE);
            tiles.push((s.id().to_owned(), r));
            let bg = bgs.iter().find(|b| b["id"] == s.scene["background"]);
            let tex = bg.and_then(|b| {
                let path = b["source"].as_str()?;
                let pic = images.picture(&p, path, b);
                let pic = pic.as_ref().as_ref().ok()?;
                let version = std::sync::Arc::as_ptr(p.files.get(path)?) as usize;
                Some(images.texture(ui.ctx(), &format!("bg:{path}"), version, || {
                    color_image(&pic.pens, (0, 0, pic.pens.w, pic.pens.h), false, false)
                }))
            });
            // A shelved scene is dimmed, and says so: it isn't in the game.
            let shelved = crate::shelf::on_shelf(&p, s.id());
            let tint = if shelved { Color32::from_gray(110) } else { Color32::WHITE };
            match tex {
                Some(t) => painter.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint),
                None => painter.rect_filled(r, 0.0, Color32::DARK_GRAY),
            };
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, ui.visuals().weak_text_color()), StrokeKind::Outside);
            let label = if s.id() == start {
                format!("{} (start)", s.name())
            } else if shelved {
                format!("{}\non the shelf", s.name())
            } else {
                s.name().to_owned()
            };
            // Its collectables, under its name.
            let label = match crate::collectables::count_line(&p, &s.scene) {
                Some(line) => format!("{label}\n{line}"),
                None => label,
            };
            // Wrapped to the tile: the scenes may sit close together.
            let colour = if shelved { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
            let galley = painter.layout(label, FontId::proportional(12.0), colour, r.width());
            painter.galley(r.left_bottom() + vec2(0.0, 2.0), galley, colour);
        }
        // Arrows: from each door's middle to where it arrives.
        let pal = crate::theme::palette(ui);
        let accent = pal.accent;
        for s in &all {
            for t in s.scene["triggers"].as_object().into_iter().flat_map(|o| o.values()) {
                let Door::To { scene, x, y } = door_of(t) else { continue };
                let Some(to) = all.iter().find(|o| o.id() == scene) else { continue };
                let g = |k: &str| t["rect"][k].as_f64().unwrap_or(0.0) as f32;
                let a: Pos2 = at(pos(&s.scene) + vec2(g("x") + g("w") / 2.0, g("y") + g("h") / 2.0));
                let b: Pos2 = at(pos(&to.scene) + vec2(x as f32, y as f32));
                painter.arrow(a, b - a, Stroke::new(2.0, accent));
            }
        }
        // The levels: their numbers on their scenes, and arrows from each to the next, then
        // from the last to where the game goes after it.
        let gold = pal.warning;
        let tile = |id: &str| tiles.iter().find(|(t, _)| t == id).map(|(_, r)| *r);
        let list = levels(&p);
        for (id, r) in &tiles {
            let nums = level_numbers(&p, id);
            if nums.is_empty() {
                continue;
            }
            let text = format!("{} {}", if nums.len() == 1 { "Level" } else { "Levels" }, nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", "));
            // A badge on the scene's picture: the console's darkest shade on its lightest, in
            // either theme.
            let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), crate::images::LCD[3]);
            let b = Rect::from_min_size(r.left_top() + vec2(3.0, 3.0), galley.size() + vec2(8.0, 2.0));
            painter.rect_filled(b, 3.0, crate::images::LCD[0]);
            painter.rect_stroke(b, 3.0, Stroke::new(1.0, gold), StrokeKind::Inside);
            painter.galley(b.min + vec2(4.0, 1.0), galley, crate::images::LCD[3]);
        }
        let after = project_json(&p)["levels"]["after"]["scene"].as_str().map_or(start.clone(), str::to_owned);
        let order: Vec<&str> = list.iter().filter_map(|l| l["scene"].as_str()).chain((!list.is_empty()).then_some(after.as_str())).collect();
        for (k, w) in order.windows(2).enumerate() {
            let (Some(a), Some(b)) = (tile(w[0]), tile(w[1])) else { continue };
            if a == b {
                continue;
            }
            // From edge to edge along the line between the centres; the last one fainter.
            let (ca, cb) = (a.center(), b.center());
            let d = (cb - ca).normalized();
            let edge = |r: Rect, d: Vec2| {
                let t = (r.width() / 2.0 / d.x.abs().max(1e-3)).min(r.height() / 2.0 / d.y.abs().max(1e-3));
                d * t
            };
            let (p0, p1) = (ca + edge(a, d), cb - edge(b, d));
            let last = k + 2 == order.len();
            let c = if last { gold.gamma_multiply(0.5) } else { gold };
            painter.arrow(p0, p1 - p0, Stroke::new(2.5, c));
        }
        // Objects: a marker where each starts, named, and a dashed arrow to each actor or
        // trigger its Use table names.
        let ink = pal.success;
        let spot = |sid: &str, x: f32, y: f32| all.iter().find(|s| s.id() == sid).map(|s| at(pos(&s.scene) + vec2(x, y)));
        let objects = crate::objects::all(&p);
        for (_, o) in &objects {
            let Some(from) = spot(o["scene"].as_str().unwrap_or(""), o["x"].as_f64().unwrap_or(0.0) as f32, o["y"].as_f64().unwrap_or(0.0) as f32) else { continue };
            for u in o["uses"].as_array().into_iter().flatten() {
                let Some(sid) = crate::objects::on_scene(&p, &u["on"]) else { continue };
                let Some(sc) = all.iter().find(|s| s.id() == sid) else { continue };
                let to = match (u["on"]["actor"].as_str(), u["on"]["trigger"].as_str()) {
                    (Some(a), _) => vec2(sc.scene["actors"][a]["x"].as_f64().unwrap_or(0.0) as f32, sc.scene["actors"][a]["y"].as_f64().unwrap_or(0.0) as f32),
                    (_, Some(t)) => {
                        let g = |k: &str| sc.scene["triggers"][t]["rect"][k].as_f64().unwrap_or(0.0) as f32;
                        vec2(g("x") + g("w") / 2.0, g("y") + g("h") / 2.0)
                    }
                    _ => continue,
                };
                let to = at(pos(&sc.scene) + to);
                let d = to - from;
                if d.length() < 4.0 {
                    continue;
                }
                let stroke = Stroke::new(1.5, ink);
                painter.extend(egui::Shape::dashed_line(&[from, to - d.normalized() * 6.0], stroke, 4.0, 3.0));
                painter.arrow(to - d.normalized() * 6.0, d.normalized() * 6.0, stroke);
            }
        }
        for (_, o) in &objects {
            let Some(c) = spot(o["scene"].as_str().unwrap_or(""), o["x"].as_f64().unwrap_or(0.0) as f32, o["y"].as_f64().unwrap_or(0.0) as f32) else { continue };
            painter.circle(c, 4.0, ink, Stroke::new(1.0, Color32::BLACK));
            let galley = painter.layout_no_wrap(o["name"].as_str().unwrap_or("").to_owned(), FontId::proportional(11.0), Color32::WHITE);
            let b = Rect::from_min_size(c + vec2(6.0, -galley.size().y / 2.0), galley.size() + vec2(4.0, 0.0));
            painter.rect_filled(b, 2.0, Color32::from_black_alpha(170));
            painter.galley(b.min + vec2(2.0, 0.0), galley, Color32::WHITE);
        }
        // Dragging and clicking the tiles.
        for (id, r) in &tiles {
            let tile = ui.interact(*r, ui.scope_id().with(("world-tile", id)), Sense::click_and_drag());
            let shelf = if crate::shelf::on_shelf(&p, id) { ", on the shelf: not in the game" } else { "" };
            let name = all.iter().find(|s| s.id() == id).map_or(id.clone(), |s| format!("Scene {}{shelf} (click to open, drag to move)", s.name()));
            tile.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            if tile.drag_started() {
                st.strokes += 1;
                st.drag = Some((id.clone(), Vec2::ZERO, st.strokes));
            }
            if tile.dragged()
                && let Some((did, acc, n)) = &mut st.drag
                && did == id
            {
                *acc += tile.drag_delta() / SCALE;
                let step = (*acc / 8.0).round() * 8.0;
                if step != Vec2::ZERO {
                    *acc -= step;
                    let tag = format!("world:{n}");
                    let next = update_scene(&h.present, id, |sc| {
                        let x = sc["world"]["x"].as_f64().unwrap_or(0.0) + step.x as f64;
                        let y = sc["world"]["y"].as_f64().unwrap_or(0.0) + step.y as f64;
                        sc["world"] = serde_json::json!({ "x": x as i64, "y": y as i64 });
                    });
                    h.apply(next, Some(&tag));
                }
            }
            if tile.drag_stopped() {
                st.drag = None;
            }
            if tile.clicked() {
                action = Some(Action::Open(id.clone()));
            }
        }
    });
    action
}
