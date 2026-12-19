//! Collectables (phase 16, milestone 8; docs/engine.md, Collectables): kinds of thing to
//! collect (a coin, a gem, a heart: project.json `collectables`), placed in scenes (a scene's
//! `collectables`). Each one placed stays taken once taken, across scenes and in the save,
//! unless its kind comes back each time its scene starts. A kind has a name, a sprite and an
//! On collect script; Game settings lists the kinds, and the canvas places them.

use egui::{ComboBox, DragValue, TextEdit, Ui};
use serde_json::{Value, json};

use crate::expr::Place;
use crate::history::History;
use crate::model::{self, project_json, update_project_json};
use crate::project::Project;
use crate::script_ui::{self, ScriptUi};

/// The library's collectables a kind can be made from: (its name, the library's sprite).
pub const LIBRARY: [(&str, &str); 7] = [
    ("Coin", "sprites/collectables/coin"),
    ("Gem", "sprites/collectables/gem"),
    ("Star", "sprites/collectables/star"),
    ("Heart", "sprites/collectables/heart"),
    ("Potion", "sprites/collectables/potion"),
    ("Power-up", "sprites/collectables/power_up"),
    ("Extra life", "sprites/collectables/extra_life"),
];

/// Every kind: (id, its value), by name.
pub fn kinds(p: &Project) -> Vec<(String, Value)> {
    let mut v: Vec<(String, Value)> = project_json(p)["collectables"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    v.sort_by_key(|(id, k)| k["name"].as_str().unwrap_or(id).to_lowercase());
    v
}

pub fn kind(p: &Project, id: &str) -> Option<Value> {
    project_json(p)["collectables"].get(id).cloned()
}

/// A kind's name, or `?id`.
pub fn kind_name(p: &Project, id: &str) -> String {
    kind(p, id).and_then(|k| k["name"].as_str().map(str::to_owned)).unwrap_or_else(|| format!("?{id}"))
}

/// Whether a kind comes back each time its scene starts (and so isn't saved).
pub fn comes_back(k: &Value) -> bool {
    k["comesBack"] == true
}

/// The collectables placed in a scene: (id, its value), by id.
pub fn placed(scene: &Value) -> Vec<(String, Value)> {
    scene["collectables"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

pub fn get(scene: &Value, id: &str) -> Option<Value> {
    scene["collectables"].get(id).cloned()
}

/// How many of kind `kind` are placed in the whole world.
pub fn total(p: &Project, kind: &str) -> usize {
    model::scenes(p).iter().map(|s| placed(&s.scene).iter().filter(|(_, c)| c["kind"] == kind).count()).sum()
}

/// What a scene holds, for the scene list and the world view: "3 Gems, 1 Coin", or None.
pub fn count_line(p: &Project, scene: &Value) -> Option<String> {
    let here = placed(scene);
    let parts: Vec<String> = kinds(p)
        .iter()
        .filter_map(|(id, k)| {
            let n = here.iter().filter(|(_, c)| c["kind"] == id.as_str()).count();
            let name = k["name"].as_str().unwrap_or(id);
            (n > 0).then(|| if n == 1 { format!("1 {name}") } else { format!("{n} {}", plural(name)) })
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// "Gem" to "Gems", "Extra life" to "Extra lives".
fn plural(name: &str) -> String {
    if let Some(s) = name.strip_suffix("fe") {
        format!("{s}ves")
    } else if name.ends_with('s') || name.ends_with('x') || name.ends_with("ch") || name.ends_with("sh") {
        format!("{name}es")
    } else {
        format!("{name}s")
    }
}

/// A kind changed that the save keeps, or might: a new layout, and a program id to save under.
fn saved_changed(j: &mut Value) {
    model::bump_layout(j);
    model::give_program_id(j);
}

/// A new kind, from the library's collectable `name` (LIBRARY; its sprite is added to the
/// game when it hasn't one of that name): (the project, its id). A kind named the same as one
/// the game has is numbered: Gem 2.
pub fn add_kind(p: &Project, name: &str) -> (Project, String) {
    let path = LIBRARY.iter().find(|l| l.0 == name).map_or(LIBRARY[0].1, |l| l.1);
    let (q, sprite) = crate::library::sprite(p, path, &[]);
    let id = model::new_id(&q, "k");
    let taken: Vec<String> = kinds(&q).into_iter().filter_map(|(_, k)| k["name"].as_str().map(str::to_owned)).collect();
    let name = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{name} {n}"))).find(|n| !taken.contains(n)).unwrap();
    let q = update_project_json(&q, |j| {
        if !j["collectables"].is_object() {
            j["collectables"] = json!({});
        }
        j["collectables"][&id] = json!({ "name": name, "sprite": sprite });
    });
    (q, id)
}

pub fn update_kind(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    update_project_json(p, |j| f(&mut j["collectables"][id]))
}

/// Tick or untick "comes back": the save changes either way.
pub fn set_comes_back(p: &Project, id: &str, on: bool) -> Project {
    update_project_json(p, |j| {
        if on {
            j["collectables"][id]["comesBack"] = true.into();
        } else {
            j["collectables"][id].as_object_mut().map(|o| o.remove("comesBack"));
        }
        saved_changed(j);
    })
}

/// The project without kind `id`, and without every one of it placed.
pub fn remove_kind(p: &Project, id: &str) -> Project {
    let mut q = p.clone();
    for s in model::scenes(p) {
        for (cid, _) in placed(&s.scene).into_iter().filter(|(_, c)| c["kind"] == id) {
            q = remove(&q, s.id(), &cid);
        }
    }
    update_project_json(&q, |j| {
        if let Some(o) = j["collectables"].as_object_mut() {
            o.remove(id);
            if o.is_empty() {
                j.as_object_mut().unwrap().remove("collectables");
            }
        }
        model::bump_layout(j);
    })
}

/// One of kind `kind` placed in scene `sid` at x, y: (the project, its id).
pub fn place(p: &Project, sid: &str, kind: &str, x: i64, y: i64) -> (Project, String) {
    let id = model::new_id(p, "c");
    let saved = self::kind(p, kind).is_some_and(|k| !comes_back(&k));
    let q = model::update_scene(p, sid, |s| {
        if !s["collectables"].is_object() {
            s["collectables"] = json!({});
        }
        s["collectables"][&id] = json!({ "kind": kind, "x": x, "y": y });
    });
    let q = if saved { update_project_json(&q, saved_changed) } else { q };
    (q, id)
}

pub fn update(p: &Project, sid: &str, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    model::update_scene(p, sid, |s| f(&mut s["collectables"][id]))
}

/// The project without collectable `id` of scene `sid` (and without the scene's
/// `collectables` once it is the last).
pub fn remove(p: &Project, sid: &str, id: &str) -> Project {
    let saved = model::scene_by_id(p, sid).and_then(|s| get(&s.scene, id)).and_then(|c| kind(p, c["kind"].as_str().unwrap_or(""))).is_some_and(|k| !comes_back(&k));
    let q = model::update_scene(p, sid, |s| {
        if let Some(o) = s["collectables"].as_object_mut() {
            o.remove(id);
            if o.is_empty() {
                s.as_object_mut().unwrap().remove("collectables");
            }
        }
    });
    if saved { update_project_json(&q, model::bump_layout) } else { q }
}

/// Where kind `id` is named: events counting it, testing it or resetting it.
pub fn uses(p: &Project, id: &str) -> Vec<(String, String)> {
    crate::events::uses(p, id)
}

/// What the placed inspector asks of the scene view.
pub enum Asked {
    Deleted,
}

/// The inspector of collectable `id` in scene `sid`: its kind and place, then the kind's own
/// settings, shared by every one of it.
pub fn inspector(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, sid: &str, id: &str) -> Option<Asked> {
    let p = h.present.clone();
    let c = model::scene_by_id(&p, sid).and_then(|s| get(&s.scene, id))?;
    let kid = c["kind"].as_str().unwrap_or("").to_owned();
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.heading("Collectable");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::theme::danger(ui, "Delete").on_hover_text("Delete this one (Delete); its kind stays").clicked() {
                h.apply(remove(&p, sid, id), None);
                asked = Some(Asked::Deleted);
            }
        });
    });
    if asked.is_some() {
        return asked;
    }
    let all = kinds(&p);
    let k = kind(&p, &kid);
    ui.weak(match &k {
        Some(k) if comes_back(k) => "Touching it collects it. It is back each time the scene starts.",
        _ => "Touching it collects it. It stays taken, in every scene and in the save.",
    });
    crate::theme::section(ui, "This one", true, |ui| {
        crate::theme::row(ui, "Kind", |ui| {
            ComboBox::from_id_salt("collectable-kind").selected_text(kind_name(&p, &kid)).show_ui(ui, |ui| {
                for (k2, v) in &all {
                    if ui.selectable_label(*k2 == kid, v["name"].as_str().unwrap_or(k2)).clicked() && *k2 != kid {
                        let to = k2.clone();
                        h.apply(update_project_json(&update(&p, sid, id, |c| c["kind"] = to.into()), model::bump_layout), None);
                    }
                }
                ui.separator();
                for (name, _) in LIBRARY {
                    if ui.selectable_label(false, format!("New kind: {name}")).clicked() {
                        let (q, k2) = add_kind(&p, name);
                        let q = update(&q, sid, id, |c| c["kind"] = k2.into());
                        h.apply(update_project_json(&q, model::bump_layout), None);
                    }
                }
            }).response
        });
        ui.horizontal(|ui| {
            ui.add_space(crate::theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
            for f in ["x", "y"] {
                let mut v = c[f].as_i64().unwrap_or(0);
                let l = ui.label(f).id;
                if ui.add(DragValue::new(&mut v).range(-64..=4095)).labelled_by(l).changed() {
                    h.apply(update(&p, sid, id, |c| c[f] = v.into()), Some(&format!("collectable:{id}:{f}")));
                }
            }
        });
    });
    if k.is_some() {
        let n = total(&p, &kid);
        crate::theme::section(ui, &format!("Every {} ({n} in the game)", kind_name(&p, &kid)), true, |ui| kind_editor(ui, h, su, &kid));
    }
    asked
}

/// A kind's settings: its name, sprite, whether it comes back, and its On collect script.
pub fn kind_editor(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str) {
    let p = h.present.clone();
    let Some(k) = kind(&p, id) else { return };
    ui.push_id(("kind", id), |ui| {
        let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| h.apply(update_kind(&p, id, |k| f(k)), Some(&format!("kind:{id}:{field}")));
        let mut name = k["name"].as_str().unwrap_or("").to_owned();
        if crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).char_limit(15).desired_width(f32::INFINITY))).changed() {
            set(h, "name", &|k| k["name"] = name.clone().into());
        }
        let sprites: Vec<Value> = model::sprites(&p).into_iter().filter(|s| !crate::areas::is_area(s)).collect();
        let cur = k["sprite"].as_str().unwrap_or("").to_owned();
        let shown = sprites.iter().find(|s| s["id"] == cur.as_str()).and_then(|s| s["name"].as_str()).unwrap_or(&cur).to_owned();
        crate::theme::row(ui, "Sprite", |ui| {
            ComboBox::from_id_salt("kind-sprite").selected_text(shown).show_ui(ui, |ui| {
                for s in &sprites {
                    let sid = s["id"].as_str().unwrap_or("").to_owned();
                    if ui.selectable_label(sid == cur, s["name"].as_str().unwrap_or(&sid)).clicked() {
                        set(h, "sprite", &|k| k["sprite"] = sid.clone().into());
                    }
                }
            }).response
        });
        let mut back = comes_back(&k);
        if ui
            .checkbox(&mut back, "Comes back each time its scene starts")
            .on_hover_text("Like coins: taken again on every visit, and not kept in the save. Unticked, each one stays taken for good, kept in the save.")
            .changed()
        {
            h.apply(set_comes_back(&p, id, back), None);
        }
        let name = k["name"].as_str().unwrap_or(id);
        ui.weak(format!("Text shows how many with {{${name}}} (taken), {{${name}.total}}, {{${name}.left}} and {{${name}.here}} (left in the scene)."));
        ui.label("On collect");
        script_ui::editor(ui, h, su, "project.json", &format!("/collectables/{id}/script"), &Place::default());
    });
}

/// Game settings' Collectables: each kind, and + Kind from the library's.
pub fn settings(ui: &mut Ui, h: &mut History, su: &mut ScriptUi) {
    let p = h.present.clone();
    ui.weak("Things to collect across the world. Place them in a scene with New collectable on its canvas.");
    for (id, k) in kinds(&p) {
        let n = total(&p, &id);
        let title = format!("{} ({n} placed)", k["name"].as_str().unwrap_or(&id));
        crate::theme::section_with_id(ui, egui::Id::unique(("kind-section", &id)), &title, false, |ui| {
            kind_editor(ui, h, su, &id);
            ui.add_space(4.0);
            let used = uses(&p, &id);
            if crate::variables::delete_button(ui, su, &id, &used) {
                h.apply(remove_kind(&p, &id), None);
            }
        });
    }
    let m = ui.menu_button("+ Kind", |ui| {
        for (name, _) in LIBRARY {
            if ui.button(name).clicked() {
                h.apply(add_kind(&p, name).0, None);
                ui.close();
            }
        }
    });
    m.response.on_hover_text("A new kind of collectable, from the library's");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_added_placed_counted_and_removed() {
        let p = crate::template::blank_project("Gems");
        let sid = model::scenes(&p)[0].id().to_owned();
        let (p, gem) = add_kind(&p, "Gem");
        let (p, gem2) = add_kind(&p, "Gem");
        assert_eq!((kind_name(&p, &gem), kind_name(&p, &gem2)), ("Gem".to_owned(), "Gem 2".to_owned()));
        assert!(model::sprites(&p).iter().filter(|s| s["name"] == "Gem").count() == 1, "one sprite for both");
        let v = |p: &Project| project_json(p)["save"]["layoutVersion"].as_u64();
        let before = v(&p);
        let (p, a) = place(&p, &sid, &gem, 40, 50);
        let (p, _) = place(&p, &sid, &gem, 60, 50);
        assert_ne!(v(&p), before, "a saved one changes the save's layout");
        assert_ne!(project_json(&p)["cart"]["programId"], "0000", "and gives the game a program id");
        let scene = |p: &Project| model::scene_by_id(p, &sid).unwrap().scene;
        assert_eq!(total(&p, &gem), 2);
        assert_eq!(count_line(&p, &scene(&p)).as_deref(), Some("2 Gems"));
        let p = update_kind(&p, &gem2, |k| k["name"] = "Extra life".into());
        let (p, _) = place(&p, &sid, &gem2, 80, 50);
        assert_eq!(count_line(&p, &scene(&p)).as_deref(), Some("1 Extra life, 2 Gems"));
        let q = remove(&p, &sid, &a);
        assert_eq!(total(&q, &gem), 1);
        let q = remove_kind(&p, &gem);
        assert_eq!((total(&q, &gem), placed(&scene(&q)).len()), (0, 1), "its placed ones go with it");
        let q = remove_kind(&q, &gem2);
        assert!(project_json(&q).get("collectables").is_none() && scene(&q).get("collectables").is_none(), "the last takes collectables with it");
        let q = set_comes_back(&p, &gem, true);
        assert!(comes_back(&kind(&q, &gem).unwrap()));
        assert!(!comes_back(&kind(&set_comes_back(&q, &gem, false), &gem).unwrap()));
    }
}
