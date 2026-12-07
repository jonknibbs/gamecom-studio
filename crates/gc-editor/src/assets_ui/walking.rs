//! A sprite walking in a scene, as the cart will move and animate it.

use super::*;

/// The facing's name (`DIR_*`).
pub(super) fn facing_name(dir: u8) -> &'static str {
    ["down", "up", "right", "left"].get(dir as usize).copied().unwrap_or("?")
}

/// The sprite walking with the arrow keys over a background, as the engine walks the player
/// (`walk.rs`): idle or walk and the facing as it picks them, at the game's speed, inside the
/// background's edges, the screen following it. And a button to walk it on the console.
pub(super) fn walking(ui: &mut Ui, p: &Project, images: &mut Images, s: &Value, pic: &Picture, st: &mut SpriteUi) {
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
