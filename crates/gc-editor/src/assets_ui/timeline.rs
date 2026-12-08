//! A sprite animation's timeline: its frames in a row, each as wide as it lasts, picked,
//! moved, copied and stretched with the pointer.

use super::*;

/// The set's frames in a row, each as wide as it lasts. Click to pick one (Shift or Ctrl:
/// several); drag one to move it, Alt-drag to copy it, Alt-Shift-drag for a linked copy (the
/// same picture, shown once: drawing on it draws on both); drag a frame's right edge to set
/// how long it (or every frame picked) lasts.
#[allow(clippy::too_many_arguments)]
pub(super) fn timeline(ui: &mut Ui, h: &mut History, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi, fr: &[Value]) {
    crate::theme::group_label(ui, "Frames");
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
                let resp = crate::theme::hint(resp, "Click to pick; drag to move, Alt-drag to copy, Alt-Shift-drag to link");
                // The right edge, on top: how long it lasts.
                let edge = Rect::from_min_max(pos2(rect.max.x - 7.0, rect.min.y), rect.max);
                let eresp = ui.interact(edge, egui::Id::unique(("frame-edge", &st.sprite, &st.anim, &st.set, i)), Sense::drag());
                let elabel = format!("Frame {} length", i + 1);
                eresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &elabel));
                let eresp = crate::theme::hint(eresp, "Drag the edge to make the frame last longer or shorter");
                if eresp.hovered() || eresp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                let painter = ui.painter_at(rect);
                let pal = crate::theme::palette(ui);
                let (fill, ink) = if picked { (pal.selection, pal.on_selection) } else { (pal.raised, pal.text) };
                painter.rect_filled(rect, 4.0, fill);
                let (t, rc) = frame_texture(ui, images, p, s, pic, f, false);
                let room = vec2(rect.width() - 8.0, 50.0);
                let k = (room.x / rc.2.max(1) as f32).min(room.y / rc.3.max(1) as f32).clamp(0.25, 4.0);
                let size = vec2(rc.2 as f32 * k, rc.3 as f32 * k);
                let at = Rect::from_center_size(pos2(rect.center().x, rect.min.y + 6.0 + 25.0), size);
                painter.rect_filled(at, 0.0, crate::images::shade(0));
                painter.image(t.id(), at, uv(), Color32::WHITE);
                painter.text(rect.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, format!("{}", i + 1), FontId::proportional(11.0), ink);
                painter.text(rect.right_bottom() + vec2(-9.0, -3.0), Align2::RIGHT_BOTTOM, format!("{d}t"), FontId::proportional(11.0), if picked { ink } else { pal.weak });
                if let Some(j) = links[i] {
                    let gold = pal.warning;
                    painter.text(rect.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, format!("= {}", j + 1), FontId::proportional(11.0), gold);
                    painter.line_segment([rect.left_bottom() + vec2(3.0, -1.5), rect.right_bottom() + vec2(-3.0, -1.5)], Stroke::new(2.0, gold));
                }
                painter.rect_filled(edge.shrink2(vec2(2.5, 18.0)), 1.0, if eresp.hovered() { pal.text } else { pal.border });
                if picked {
                    painter.rect_stroke(rect, 4.0, Stroke::new(1.5, pal.accent), StrokeKind::Inside);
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
