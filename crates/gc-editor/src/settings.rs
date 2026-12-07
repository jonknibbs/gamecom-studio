//! Game settings (project.json): the cart's name and id, where the game starts, the player's
//! speed, how a platformer's player jumps and falls, a shmup's shot, and the level list.

use egui::{ComboBox, DragValue, RichText, TextEdit, Ui};

use crate::history::History;
use crate::model::{self, DIRS, WAYS, project_json, scenes, sprites, update_project_json};

const SPEEDS: [f64; 8] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];

pub fn show(ui: &mut Ui, h: &mut History) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        settings(ui, h);
        ui.add_space(20.0);
        levels(ui, h);
    });
}

fn settings(ui: &mut Ui, h: &mut History) {
    let p = h.present.clone();
    let j = project_json(&p);
    if !j["cart"].is_object() || !j["start"].is_object() || !j["player"].is_object() {
        ui.colored_label(ui.visuals().error_fg_color, "project.json is missing or damaged.");
        return;
    }
    ui.heading("Game settings");
    ui.add_space(8.0);
    egui::Grid::new("settings").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
        let ln = ui.label("Name on the cart").id;
        let mut name = j["cart"]["name"].as_str().unwrap_or("").to_owned();
        ui.vertical(|ui| {
            if ui.add(TextEdit::singleline(&mut name).char_limit(9).desired_width(160.0)).labelled_by(ln).changed() {
                let v = name.to_uppercase();
                h.apply(update_project_json(&p, |j| j["cart"]["name"] = v.into()), Some("settings:name"));
            }
            if !(1..=9).contains(&name.len()) || !name.bytes().all(|b| (32..127).contains(&b)) {
                ui.colored_label(ui.visuals().error_fg_color, "1 to 9 plain letters, digits or symbols");
            }
        });
        ui.end_row();

        let li = ui.label("Program id").id;
        let mut id = j["cart"]["programId"].as_str().unwrap_or("").to_owned();
        ui.vertical(|ui| {
            if ui.add(TextEdit::singleline(&mut id).char_limit(4).desired_width(60.0)).labelled_by(li).changed() {
                let v = id.to_uppercase();
                h.apply(update_project_json(&p, |j| j["cart"]["programId"] = v.into()), Some("settings:id"));
            }
            let ok = id.len() == 4 && id.bytes().all(|b| b.is_ascii_hexdigit());
            if ok {
                ui.label(RichText::new("4 hex digits; 0000 means the game doesn't save").small().weak());
            } else {
                ui.colored_label(ui.visuals().error_fg_color, "4 hex digits, like 7A01");
            }
        });
        ui.end_row();

        let lc1 = ui.label("Start in").id;
        let start = j["start"]["scene"].as_str().unwrap_or("").to_owned();
        let all = scenes(&p);
        let shown = all.iter().find(|s| s.id() == start).map_or(start.clone(), |s| s.name().to_owned());
        let _ = ComboBox::from_id_salt("start-scene").selected_text(shown).show_ui(ui, |ui| {
            for s in &all {
                if ui.selectable_label(s.id() == start, s.name()).clicked() {
                    let id = s.id().to_owned();
                    h.apply(update_project_json(&p, |j| j["start"]["scene"] = id.into()), None);
                }
            }
        }).response.labelled_by(lc1);
        ui.end_row();

        ui.label("Starting point");
        let (sw, sh) = crate::model::scene_by_id(&p, &start).map_or((200, 160), |s| crate::model::scene_size(&p, &s.scene));
        ui.horizontal(|ui| {
            for (k, max) in [("x", sw as i64 - 1), ("y", sh as i64 - 1)] {
                let mut v = j["start"][k].as_i64().unwrap_or(0);
                let l = ui.label(k).id;
                if ui.add(DragValue::new(&mut v).range(0..=max)).labelled_by(l).changed() {
                    h.apply(update_project_json(&p, |j| j["start"][k] = v.into()), Some(&format!("settings:{k}")));
                }
            }
        });
        ui.end_row();

        let lc2 = ui.label("Facing at the start").id;
        let dir = j["start"]["direction"].as_str().unwrap_or("down").to_owned();
        let _ = ComboBox::from_id_salt("start-dir").selected_text(&dir).show_ui(ui, |ui| {
            for d in DIRS {
                if ui.selectable_label(d == dir, d).clicked() {
                    h.apply(update_project_json(&p, |j| j["start"]["direction"] = d.into()), None);
                }
            }
        }).response.labelled_by(lc2);
        ui.end_row();

        let lps = ui.label("Player's sprite").id;
        let all = sprites(&p);
        let cur = j["player"]["sprite"].as_str().unwrap_or("").to_owned();
        let shown = all.iter().find(|s| s["id"] == cur.as_str()).and_then(|s| s["name"].as_str()).unwrap_or(&cur).to_owned();
        let _ = ComboBox::from_id_salt("player-sprite").selected_text(shown).show_ui(ui, |ui| {
            for s in all.iter().filter(|s| !crate::areas::is_area(s)) {
                let id = s["id"].as_str().unwrap_or("").to_owned();
                if ui.selectable_label(id == cur, s["name"].as_str().unwrap_or(&id)).clicked() {
                    h.apply(update_project_json(&p, |j| j["player"]["sprite"] = id.clone().into()), None);
                }
            }
        }).response.labelled_by(lps);
        ui.end_row();

        let lc3 = ui.label("Player speed (pixels a tick)").id;
        let speed = j["player"]["speed"].as_f64().unwrap_or(1.0);
        let _ = ComboBox::from_id_salt("speed").selected_text(speed.to_string()).show_ui(ui, |ui| {
            for s in SPEEDS {
                if ui.selectable_label(s == speed, s.to_string()).clicked() {
                    h.apply(update_project_json(&p, |j| j["player"]["speed"] = s.into()), None);
                }
            }
        }).response.labelled_by(lc3);
        ui.end_row();

        // A platformer's jump (player.platform; defaults as gc_studio::project::Platform).
        if scenes(&p).iter().any(|s| s.scene["type"] == "platformer") {
            let pf = &j["player"]["platform"];
            let fields: [(&str, &str, f64, f64, f64, f64); 3] = [
                ("jumpHeight", "Jump height (pixels, A held)", 32.0, 1.0, 150.0, 1.0),
                ("gravity", "Gravity (pixels a tick, each tick)", 0.25, 0.01, 2.0, 0.01),
                ("maxFall", "Fastest fall (pixels a tick)", 4.0, 0.25, 8.0, 0.05),
            ];
            for (key, label, default, lo, hi, step) in fields {
                let l = ui.label(label).id;
                let mut v = pf[key].as_f64().unwrap_or(default);
                let mut drag = DragValue::new(&mut v).range(lo..=hi).speed(step);
                if key == "jumpHeight" {
                    drag = drag.fixed_decimals(0);
                } else {
                    drag = drag.max_decimals(2);
                }
                if ui.add(drag).labelled_by(l).changed() {
                    let v = if key == "jumpHeight" { serde_json::json!(v.round() as i64) } else { serde_json::json!((v * 100.0).round() / 100.0) };
                    h.apply(update_project_json(&p, |j| j["player"]["platform"][key] = v), Some(&format!("settings:{key}")));
                }
                ui.end_row();
            }
            // Running: a button held (player.platform.runButton) and its speed.
            let lr = ui.label("Run while holding").id;
            let run = pf["runButton"].as_str().unwrap_or("none").to_owned();
            let shown = |b: &str| if b == "none" { "nothing (no running)".to_owned() } else { b.to_uppercase() };
            let _ = ComboBox::from_id_salt("run-button").selected_text(shown(&run)).show_ui(ui, |ui| {
                for b in ["none", "b", "c", "d"] {
                    if ui.selectable_label(run == b, shown(b)).clicked() {
                        h.apply(
                            update_project_json(&p, |j| {
                                if b == "none" {
                                    if let Some(o) = j["player"]["platform"].as_object_mut() {
                                        o.remove("runButton");
                                    }
                                } else {
                                    j["player"]["platform"]["runButton"] = b.into();
                                }
                            }),
                            None,
                        );
                    }
                }
            }).response.labelled_by(lr).on_hover_text("Held, the player runs at the run speed, with its \"run\" animation (or its walk one). B also talks to the character the player faces.");
            ui.end_row();
            if run != "none" {
                let l = ui.label("Run speed (pixels a tick)").id;
                let mut v = pf["runSpeed"].as_f64().unwrap_or(2.0);
                if ui.add(DragValue::new(&mut v).range(0.25..=8.0).speed(0.05).max_decimals(2)).labelled_by(l).changed() {
                    let v = serde_json::json!((v * 100.0).round() / 100.0);
                    h.apply(update_project_json(&p, |j| j["player"]["platform"]["runSpeed"] = v), Some("settings:runSpeed"));
                }
                ui.end_row();
            }
        }

        // A shmup's shot (player.shot; defaults as gc_studio::project's).
        if scenes(&p).iter().any(|s| s.scene["type"] == "shmup") {
            let shot = &j["player"]["shot"];
            let ls = ui.label("Shot (A fires it)").id;
            let all = sprites(&p);
            let cur = shot["sprite"].as_str().map(str::to_owned);
            let name = |id: &str| all.iter().find(|s| s["id"] == id).and_then(|s| s["name"].as_str()).unwrap_or(id).to_owned();
            let _ = ComboBox::from_id_salt("shot-sprite").selected_text(cur.as_deref().map_or("none".into(), name)).show_ui(ui, |ui| {
                if ui.selectable_label(cur.is_none(), "none").clicked() {
                    h.apply(update_project_json(&p, |j| {
                        if let Some(o) = j["player"].as_object_mut() {
                            o.remove("shot");
                        }
                    }), None);
                }
                for s in &all {
                    let id = s["id"].as_str().unwrap_or("").to_owned();
                    if ui.selectable_label(cur.as_deref() == Some(id.as_str()), s["name"].as_str().unwrap_or(&id)).clicked() {
                        h.apply(update_project_json(&p, |j| {
                            if !j["player"]["shot"].is_object() {
                                j["player"]["shot"] = serde_json::json!({ "speed": 3, "cooldown": 12 });
                            }
                            j["player"]["shot"]["sprite"] = id.clone().into();
                        }), None);
                    }
                }
            }).response.labelled_by(ls);
            ui.end_row();
            if cur.is_some() {
                let lsp = ui.label("Shot speed (pixels a tick)").id;
                let old = shot["speed"].as_f64().unwrap_or(3.0);
                let mut v = old;
                let r = ui.add(DragValue::new(&mut v).range(0.0625..=8.0).speed(0.0625).max_decimals(4)).labelled_by(lsp);
                let v = ((v * 16.0).round() / 16.0).clamp(0.0625, 8.0);
                if let Some(s) = (r.changed() && v != old).then_some(v) {
                    h.apply(update_project_json(&p, |j| j["player"]["shot"]["speed"] = s.into()), Some("settings:shot-speed"));
                }
                ui.end_row();
                let ld = ui.label("Shot direction").id;
                let way = shot["direction"].as_str().unwrap_or("up").to_owned();
                let _ = ComboBox::from_id_salt("shot-dir").selected_text(way.replace('_', "-")).show_ui(ui, |ui| {
                    for w in WAYS {
                        if ui.selectable_label(w == way, w.replace('_', "-")).clicked() {
                            h.apply(update_project_json(&p, |j| j["player"]["shot"]["direction"] = w.into()), None);
                        }
                    }
                }).response.labelled_by(ld);
                ui.end_row();
                let lc = ui.label("Ticks between shots (A held)").id;
                let mut t = shot["cooldown"].as_i64().unwrap_or(12);
                if ui.add(DragValue::new(&mut t).range(1..=255)).labelled_by(lc).changed() {
                    h.apply(update_project_json(&p, |j| j["player"]["shot"]["cooldown"] = t.into()), Some("settings:cooldown"));
                }
                ui.end_row();
            }
        }
    });
}

/// The level list: each level's scene and facing (where the player arrives is placed on the
/// scene), reordered by dragging its handle or with Up and Down; where the game goes after
/// the last; whether the save and the password keep the level.
fn levels(ui: &mut Ui, h: &mut History) {
    let p = h.present.clone();
    let j = project_json(&p);
    let list = model::levels(&p);
    let all = scenes(&p);
    let name = |id: &str| all.iter().find(|s| s.id() == id).map_or(format!("?{id}"), |s| s.name().to_owned());
    ui.heading("Levels");
    ui.weak("Go to the next level and Go to a level go through these in order, and engine.level is the level playing (1 for the first, 0 before any). Drag a level by its handle to move it. Where the player arrives is marked on each level's scene: drag it there.");
    ui.add_space(6.0);
    let mut moved: Option<(usize, usize)> = None;
    for (i, l) in list.iter().enumerate() {
        let scene = l["scene"].as_str().unwrap_or("").to_owned();
        let row = ui.horizontal(|ui| {
            ui.dnd_drag_source(ui.scope_id().with(("level-handle", i)), i, |ui| {
                ui.label(RichText::new("::").strong()).on_hover_text("Drag to move this level");
            });
            let ll = ui.label(format!("Level {}", i + 1)).id;
            let _ = ComboBox::from_id_salt(("level-scene", i)).selected_text(name(&scene)).show_ui(ui, |ui| {
                for s in &all {
                    if ui.selectable_label(s.id() == scene, s.name()).clicked() {
                        let (w, hh) = model::scene_size(&p, &s.scene);
                        let id = s.id().to_owned();
                        h.apply(model::update_level(&p, i, |l| {
                            l["scene"] = id.into();
                            l["x"] = (w as i64 / 2).into();
                            l["y"] = (hh as i64 / 2).into();
                        }), None);
                    }
                }
            }).response.labelled_by(ll);
            let players = all.iter().find(|s| s.id() == scene).is_some_and(|s| s.scene["type"] != "pointclick");
            if players {
                let dir = l["direction"].as_str().unwrap_or("").to_owned();
                let lf = ui.label("facing").id;
                let _ = ComboBox::from_id_salt(("level-dir", i)).width(80.0).selected_text(if dir.is_empty() { "as before" } else { &dir }).show_ui(ui, |ui| {
                    if ui.selectable_label(dir.is_empty(), "as before").clicked() {
                        h.apply(model::update_level(&p, i, |l| {
                            l.as_object_mut().unwrap().remove("direction");
                        }), None);
                    }
                    for d in DIRS {
                        if ui.selectable_label(d == dir, d).clicked() {
                            h.apply(model::update_level(&p, i, |l| l["direction"] = d.into()), None);
                        }
                    }
                }).response.labelled_by(lf);
                ui.weak(format!("at {}, {}", l["x"].as_i64().unwrap_or(0), l["y"].as_i64().unwrap_or(0)));
            } else {
                ui.weak("no player");
            }
            if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                moved = Some((i, i - 1));
            }
            if ui.add_enabled(i + 1 < list.len(), egui::Button::new("Down")).clicked() {
                moved = Some((i, i + 1));
            }
            if ui.button("Remove").clicked() {
                h.apply(model::remove_level(&p, i), None);
            }
        });
        // A handle dropped on a row puts its level there.
        if let Some(from) = row.response.dnd_release_payload::<usize>() {
            moved = Some((*from, i));
        }
        if row.response.dnd_hover_payload::<usize>().is_some() {
            let r = row.response.rect;
            ui.painter().hline(r.x_range(), r.top(), egui::Stroke::new(2.0, ui.visuals().selection.bg_fill));
        }
    }
    if let Some((from, to)) = moved.filter(|(a, b)| a != b) {
        h.apply(model::move_level(&p, from, to), None);
    }
    if list.is_empty() {
        ui.weak("No levels yet.");
    }
    if ui.button("+ Level").clicked() {
        // In the scene after the last level's in the world's order, or the first scene
        // that isn't the start.
        let start = j["start"]["scene"].as_str().unwrap_or("");
        let last = list.last().and_then(|l| l["scene"].as_str());
        let pick = last
            .and_then(|l| all.iter().position(|s| s.id() == l))
            .and_then(|k| all.get(k + 1))
            .or_else(|| all.iter().find(|s| s.id() != start && list.is_empty()))
            .or(all.first());
        if let Some(s) = pick {
            h.apply(model::add_level(&p, s.id()), None);
        }
    }
    ui.add_space(8.0);
    egui::Grid::new("levels-more").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
        let la = ui.label("After the last level").id;
        let after = j["levels"]["after"]["scene"].as_str().map(str::to_owned);
        let shown = after.as_deref().map_or("the start".to_owned(), name);
        let _ = ComboBox::from_id_salt("levels-after").selected_text(shown).show_ui(ui, |ui| {
            if ui.selectable_label(after.is_none(), "the start").clicked() {
                h.apply(model::set_levels_after(&p, None), None);
            }
            for s in &all {
                if ui.selectable_label(after.as_deref() == Some(s.id()), s.name()).clicked() {
                    h.apply(model::set_levels_after(&p, Some(s.id())), None);
                }
            }
        }).response.labelled_by(la);
        ui.end_row();
        ui.label("");
        ui.vertical(|ui| {
            for (key, label) in [("saved", "The save keeps the level"), ("password", "The password holds the level")] {
                let mut on = j["levels"][key] == true;
                if ui.checkbox(&mut on, label).changed() {
                    h.apply(model::set_level_kept(&p, key, on), None);
                }
            }
        });
        ui.end_row();
    });
}
