//! The world view: every scene at its place, with arrows from each door to where it leads.
//! Drag a scene to move it (only the editor uses the layout), click it to open it.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::history::History;
use crate::images::{Images, color_image};
use crate::model::{Door, backgrounds, door_of, project_json, scene_size, scenes, update_scene};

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
        ui.weak("Drag scenes to arrange them; click one to edit it. Arrows show where doors lead.");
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
            match tex {
                Some(t) => painter.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
                None => painter.rect_filled(r, 0.0, Color32::DARK_GRAY),
            };
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, ui.visuals().weak_text_color()), StrokeKind::Outside);
            let label = if s.id() == start { format!("{} (start)", s.name()) } else { s.name().to_owned() };
            painter.text(r.left_bottom() + vec2(0.0, 2.0), Align2::LEFT_TOP, label, FontId::proportional(12.0), ui.visuals().text_color());
        }
        // Arrows: from each door's middle to where it arrives.
        let accent = Color32::from_rgb(0x7f, 0xbf, 0x87);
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
        // Dragging and clicking the tiles.
        for (id, r) in &tiles {
            let tile = ui.interact(*r, ui.scope_id().with(("world-tile", id)), Sense::click_and_drag());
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
