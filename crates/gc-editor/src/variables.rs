//! Variables: the game's numbers, flags and constants (project.json), the variables of a
//! scene or an actor (in the scene's inspector), and custom scripts with their parameters.
//! Scripts refer to all of these by id, so renaming changes nothing else; deleting one that
//! is used asks first and lists where.

use egui::{DragValue, RichText, TextEdit, Ui};
use serde_json::Value;

use crate::events;
use crate::expr::Place;
use crate::history::History;
use crate::model::{self, Owner, project_json};
use crate::script_ui::{self, ScriptUi, buffered, name_field};

/// "Used 2 times", with the places on hover.
fn used(ui: &mut Ui, uses: &[(String, String)]) {
    let text = match uses.len() {
        0 => RichText::new("unused").weak(),
        1 => RichText::new("used once"),
        n => RichText::new(format!("used {n} times")),
    };
    let r = ui.label(text);
    if !uses.is_empty() {
        r.on_hover_text(uses.iter().map(|u| u.0.as_str()).collect::<Vec<_>>().join("\n"));
    }
}

/// A Delete button that asks first when `id` is used. Returns true to delete.
pub fn delete_button(ui: &mut Ui, su: &mut ScriptUi, id: &str, uses: &[(String, String)]) -> bool {
    if su.confirm.as_deref() == Some(id) {
        let mut go = false;
        ui.vertical(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Used in {}; those events will need fixing:", crate::model::count(uses.len(), "place", "places")));
            for u in uses.iter().take(6) {
                ui.label(RichText::new(&u.0).small());
            }
            ui.horizontal(|ui| {
                if crate::theme::danger(ui, "Delete anyway").clicked() {
                    go = true;
                    su.confirm = None;
                }
                if ui.button("Keep it").clicked() {
                    su.confirm = None;
                }
            });
        });
        return go;
    }
    if ui.small_button("Delete").clicked() {
        if uses.is_empty() {
            return true;
        }
        su.confirm = Some(id.to_owned());
    }
    false
}

fn description(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str, v: &Value) {
    let key = format!("desc:{id}");
    let shown = v["description"].as_str().unwrap_or("").to_owned();
    let (r, changed) = buffered(ui, su, &key, &shown, |t| TextEdit::singleline(t).hint_text("what it's for").char_limit(256).desired_width(220.0));
    r.on_hover_text("Description");
    if let Some(t) = changed {
        let q = model::update_var(&h.present, id, |x| {
            if t.is_empty() {
                x.as_object_mut().unwrap().remove("description");
            } else {
                x["description"] = t.into();
            }
        });
        h.apply(q, Some(&key));
    }
}

/// The Variables view: the game's numbers, flags and constants.
/// Bits one saved variable takes: a flag 1, a number with a range what the range needs, else 16.
fn var_bits(v: &Value) -> usize {
    if v["kind"] == "flag" {
        return 1;
    }
    match (v["min"].as_i64(), v["max"].as_i64()) {
        (Some(lo), Some(hi)) => gc_studio::save_width(lo as i32, hi as i32) as usize,
        _ => 16,
    }
}

/// Bits the saved variables take.
pub fn save_bits(pj: &Value) -> usize {
    pj["variables"].as_object().into_iter().flatten().filter(|(_, v)| v["saved"] == true).map(|(_, v)| var_bits(v)).sum()
}

/// Bits the password's variables take.
pub fn password_bits(p: &crate::project::Project, pj: &Value) -> usize {
    model::password_vars(p).iter().filter_map(|id| pj["variables"].get(id)).map(var_bits).sum()
}

/// "saved", "password", and a number's range.
fn saving(ui: &mut Ui, h: &mut History, id: &str, v: &Value, flag: bool) {
    ui.vertical(|ui| {
        let mut saved = v["saved"] == true;
        if ui.checkbox(&mut saved, "saved").on_hover_text("Kept by the Save events, in the console's battery memory").changed() {
            h.apply(model::set_saved(&h.present, id, saved), None);
        }
        let mut pw = model::password_vars(&h.present).iter().any(|x| x == id);
        if ui.checkbox(&mut pw, "password").on_hover_text("Kept in the password the Password events show and read").changed() {
            h.apply(model::set_in_password(&h.present, id, pw), None);
        }
        if flag {
            return;
        }
        match (v["min"].as_i64(), v["max"].as_i64()) {
            (Some(lo), Some(hi)) => {
                ui.horizontal(|ui| {
                    let (mut a, mut b) = (lo, hi);
                    let l = ui.label("from").id;
                    let ra = ui.add(DragValue::new(&mut a).range(-32768..=32767)).labelled_by(l);
                    let l2 = ui.label("to").id;
                    let rb = ui.add(DragValue::new(&mut b).range(-32768..=32767)).labelled_by(l2);
                    if ra.changed() || rb.changed() {
                        h.apply(model::set_range(&h.present, id, Some((a, b))), Some(&format!("range:{id}")));
                    }
                    if crate::theme::icon_button(ui, crate::icons::CLOSE, "Any number").clicked() {
                        h.apply(model::set_range(&h.present, id, None), None);
                    }
                });
                if saved {
                    ui.label(RichText::new(format!("{} bits saved", var_bits(v))).small().weak());
                }
            }
            _ => {
                if ui.small_button("+ Range").on_hover_text("Keep it between two numbers: saved, it takes fewer bits").clicked() {
                    h.apply(model::set_range(&h.present, id, Some((0, 100))), None);
                }
            }
        }
    });
}

pub fn show(ui: &mut Ui, h: &mut History, su: &mut ScriptUi) {
    let p = h.present.clone();
    let pj = project_json(&p);
    ui.heading("Variables");
    ui.weak("Scripts use these by name in expressions (gold - price * 2) and in text as {$gold}. Each scene and actor can have variables of its own: select it in its scene.");
    let bits = save_bits(&pj);
    if bits > 0 {
        let text = format!("Saved: {bits} of {} bits. A save keeps the ticked ones; a number with a range takes fewer bits.", gc_studio::SAVE_BITS);
        if bits > gc_studio::SAVE_BITS {
            crate::theme::message(ui, crate::theme::Tone::Error, text);
        } else {
            ui.weak(text);
        }
    }
    let pw_bits = password_bits(&p, &pj);
    if !model::password_vars(&p).is_empty() {
        use gc_studio::password::{MAX_BITS, chars_for, bytes_for};
        let text = format!(
            "Password: {} characters ({pw_bits} of {MAX_BITS} bits) for the ones ticked \"password\".",
            chars_for(bytes_for(pw_bits))
        );
        if pw_bits > MAX_BITS {
            crate::theme::message(ui, crate::theme::Tone::Error, text);
        } else {
            ui.weak(text);
        }
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        let all: Vec<(String, Value)> = pj["variables"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect();
        for flag in [false, true] {
            ui.add_space(6.0);
            crate::theme::section(ui, if flag { "Flags" } else { "Numbers" }, true, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(if flag { "+ Flag" } else { "+ Number" }).clicked() {
                        let (q, _) = model::add_global(&h.present, flag);
                        h.apply(q, None);
                    }
                    ui.weak(if flag { "On or off." } else { "Whole numbers from -32768 to 32767." });
                });
                let rows: Vec<&(String, Value)> = all.iter().filter(|(_, v)| (v["kind"] == "flag") == flag).collect();
                if rows.is_empty() {
                    ui.weak("None yet.");
                    return;
                }
                egui::Grid::new(if flag { "flags" } else { "numbers" }).num_columns(6).spacing([12.0, 6.0]).striped(true).show(ui, |ui| {
                    for (id, v) in rows {
                        ui.push_id(id, |ui| {
                            let name = v["name"].as_str().unwrap_or("").to_owned();
                            ui.vertical(|ui| {
                                name_field(ui, h, su, id, &name, "Name", 140.0, |p, t| model::update_var(p, id, |x| x["name"] = t.into()));
                                ui.label(RichText::new(format!("{{${name}}}")).small().weak()).on_hover_text(format!("In text, {{${name}}} shows its value (stored as {{${id}}})"));
                            });
                            if flag {
                                let mut on = v["initial"] == true;
                                if ui.checkbox(&mut on, "starts on").changed() {
                                    h.apply(model::update_var(&h.present, id, |x| x["initial"] = on.into()), None);
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    let l = ui.label("starts at").id;
                                    let mut n = v["initial"].as_i64().unwrap_or(0);
                                    if ui.add(DragValue::new(&mut n).range(-32768..=32767)).labelled_by(l).changed() {
                                        h.apply(model::update_var(&h.present, id, |x| x["initial"] = n.into()), Some(&format!("initial:{id}")));
                                    }
                                });
                            }
                            saving(ui, h, id, v, flag);
                            description(ui, h, su, id, v);
                            let uses = events::uses(&p, id);
                            used(ui, &uses);
                            if delete_button(ui, su, id, &uses) {
                                h.apply(model::delete_var(&h.present, id), None);
                            }
                        });
                        ui.end_row();
                    }
                });
            });
        }

        ui.add_space(6.0);
        crate::theme::section(ui, "Constants", true, |ui| {
            ui.horizontal(|ui| {
                if ui.button("+ Constant").clicked() {
                    let (q, _) = model::add_constant(&h.present);
                    h.apply(q, None);
                }
                ui.weak("Fixed numbers: they take no memory.");
            });
            let consts: Vec<(String, Value)> = pj["constants"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect();
            if consts.is_empty() {
                ui.weak("None yet.");
            }
            egui::Grid::new("constants").num_columns(5).spacing([12.0, 6.0]).striped(true).show(ui, |ui| {
                for (id, v) in &consts {
                    ui.push_id(id, |ui| {
                        let name = v["name"].as_str().unwrap_or("").to_owned();
                        name_field(ui, h, su, id, &name, "Name", 140.0, |p, t| model::update_var(p, id, |x| x["name"] = t.into()));
                        ui.horizontal(|ui| {
                            let l = ui.label("is").id;
                            let mut n = v["value"].as_i64().unwrap_or(0);
                            if ui.add(DragValue::new(&mut n).range(-32768..=32767)).labelled_by(l).changed() {
                                h.apply(model::update_var(&h.present, id, |x| x["value"] = n.into()), Some(&format!("value:{id}")));
                            }
                        });
                        description(ui, h, su, id, v);
                        let uses = events::uses(&p, id);
                        used(ui, &uses);
                        if delete_button(ui, su, id, &uses) {
                            h.apply(model::delete_var(&h.present, id), None);
                        }
                    });
                    ui.end_row();
                }
            });
        });
    });
}

/// A scene's or an actor's own variables, for the inspector.
pub fn locals(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, owner: &Owner, vars: &Value, what: &str) {
    let p = h.present.clone();
    ui.horizontal(|ui| {
        ui.strong(format!("Variables of this {what}"));
        if ui.small_button("+ Variable").clicked() {
            match model::add_local(&h.present, owner) {
                Ok((q, _)) => h.apply(q, None),
                Err(e) => {
                    su.edits.insert(format!("locals:{what}"), e);
                }
            }
        }
    });
    if let Some(e) = su.edits.get(&format!("locals:{what}")) {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    let rows: Vec<(String, Value)> = vars.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect();
    if rows.is_empty() {
        ui.weak(if what == "scene" { "None. They start again each time the scene is entered." } else { "None (up to 4)." });
    }
    for (id, v) in &rows {
        ui.push_id(id, |ui| {
            ui.horizontal(|ui| {
                let name = v["name"].as_str().unwrap_or("").to_owned();
                name_field(ui, h, su, id, &name, "Name", 110.0, |p, t| model::update_var(p, id, |x| x["name"] = t.into()));
                let l = ui.label("starts at").id;
                let mut n = v["initial"].as_i64().unwrap_or(0);
                if ui.add(DragValue::new(&mut n).range(-32768..=32767)).labelled_by(l).changed() {
                    h.apply(model::update_var(&h.present, id, |x| x["initial"] = n.into()), Some(&format!("initial:{id}")));
                }
            });
            let uses = events::uses(&p, id);
            ui.horizontal(|ui| {
                used(ui, &uses);
                if delete_button(ui, su, id, &uses) {
                    su.edits.remove(&format!("locals:{what}"));
                    h.apply(model::delete_var(&h.present, id), None);
                }
            });
        });
    }
}

/// A custom script: its name, parameters and events. Returns true if it was deleted.
pub fn custom(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str) -> bool {
    let p = h.present.clone();
    let Some(s) = model::custom_scripts(&p).into_iter().find(|s| s.id() == id) else {
        ui.label("This script is missing.");
        return false;
    };
    let mut deleted = false;
    ui.horizontal(|ui| {
        ui.heading("Script");
        let key = format!("script-name:{id}");
        let l = ui.label("Name").id;
        let (r, changed) = buffered(ui, su, &key, s.name(), |t| TextEdit::singleline(t).char_limit(64).desired_width(200.0));
        crate::keys::rename_target(&r.labelled_by(l), 0);
        if let Some(t) = changed.filter(|t| !t.trim().is_empty()) {
            h.apply(model::update_custom_script(&h.present, id, |v| v["name"] = t.into()), Some(&key));
        }
        let uses = events::uses(&p, id);
        used(ui, &uses);
        if delete_button(ui, su, id, &uses) {
            h.apply(model::delete_custom_script(&h.present, id), None);
            deleted = true;
        }
    });
    if deleted {
        return true;
    }
    ui.weak("Any script can run this one with Control > Call a script, passing up to 4 numbers. Inside, each parameter is a variable.");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.strong("Parameters");
        let n = s.value["params"].as_array().map_or(0, |a| a.len());
        if ui.add_enabled(n < 4, egui::Button::new("+ Parameter").small()).clicked()
            && let Some((q, _)) = model::add_param(&h.present, id)
        {
            h.apply(q, None);
        }
    });
    for (i, prm) in s.value["params"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let pid = prm["id"].as_str().unwrap_or("").to_owned();
        ui.push_id(&pid, |ui| {
            ui.horizontal(|ui| {
                let set = |p: &crate::project::Project, t: &str| model::update_custom_script(p, id, |v| v["params"][i]["name"] = t.into());
                name_field(ui, h, su, &pid, prm["name"].as_str().unwrap_or(""), &format!("{}.", i + 1), 120.0, set);
                let uses = events::uses(&p, &pid);
                used(ui, &uses);
                if delete_button(ui, su, &pid, &uses) {
                    h.apply(
                        model::update_custom_script(&h.present, id, |v| {
                            v["params"].as_array_mut().map(|a| a.remove(i));
                        }),
                        None,
                    );
                }
            });
        });
    }
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let at = Place { custom: Some(id.to_owned()), ..Default::default() };
        script_ui::editor(ui, h, su, &s.path, "/script", &at);
    });
    false
}
