//! The Props tool's panel and a prop's inspector (phase 23, milestone 5; the operations are
//! in `props.rs`). With the Props tool on and nothing selected, the inspector is a picker of
//! pictures: the game's sprites, then the libraries' (My library's first); the one picked is
//! placed where the canvas is clicked, snapped to 8 pixels unless Snap is off. A prop's
//! inspector has its picture, still or animated, place, flip, walls, shades and order.

use std::collections::HashMap;

use egui::{ComboBox, Rect, Sense, Ui, vec2};
use serde_json::Value;

use crate::history::History;
use crate::images::{Images, color_image, frame_rect, standing_frame};
use crate::library::{self, Asset};
use crate::project::Project;
use crate::props::{self, Order};
use crate::theme;

/// The picture the Props tool places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// One of the game's sprites, by id.
    Game(String),
    /// A picture in a library, by key: added to the game when it's placed.
    Library(String),
}

/// What the Props tool keeps between frames.
pub struct PropsUi {
    pub pick: Option<Pick>,
    /// Snap to 8 pixels when placing and moving.
    pub snap: bool,
    jsons: HashMap<String, Option<Value>>,
    read_at: usize,
}

impl Default for PropsUi {
    fn default() -> Self {
        PropsUi { pick: None, snap: true, jsons: HashMap::new(), read_at: 0 }
    }
}

impl PropsUi {
    fn json(&mut self, a: &Asset) -> Option<Value> {
        if self.read_at != library::generation() {
            self.jsons.clear();
            self.read_at = library::generation();
        }
        self.jsons.entry(a.id.clone()).or_insert_with(|| library::json(a)).clone()
    }
}

/// The libraries' pictures a prop can be: objects first, then collectables, characters,
/// enemies and effects; My library's first in each.
fn library_pictures() -> Vec<Asset> {
    let rank = |a: &Asset| match a.category.as_deref() {
        Some("object") => 0,
        Some("collectable") => 1,
        Some("character") => 2,
        Some("enemy") => 3,
        _ => 4,
    };
    let mut all: Vec<Asset> = library::assets().into_iter().filter(|a| a.kind == "sprite").collect();
    all.sort_by_key(|a| (rank(a), !a.mine));
    all
}

const CARD: egui::Vec2 = vec2(56.0, 70.0);

/// The Props tool's panel: the pictures to place.
pub fn palette(ui: &mut Ui, images: &mut Images, p: &Project, sprites: &[Value], st: &mut PropsUi) {
    ui.heading("Props");
    ui.weak("Pick a picture, then click the scene to put it there. A prop is part of the background: still ones cost nothing while the game runs.");
    ui.checkbox(&mut st.snap, "Snap to 8 pixels").on_hover_text("Place and move props on the 8-pixel grid (hold Alt to move one freely)");
    let pal = theme::palette(ui);
    let card = |ui: &mut Ui, label: &str, picked: bool, paint: &mut dyn FnMut(&Ui, Rect, bool)| -> bool {
        let (rect, r) = ui.allocate_exact_size(CARD, Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, label));
        let fill = if picked { pal.accent.gamma_multiply(0.45) } else if r.hovered() { pal.hover } else { pal.field };
        ui.painter().rect_filled(rect, theme::RADIUS, fill);
        let pic = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(CARD.x - 8.0, CARD.y - 22.0));
        ui.painter().rect_filled(pic, 2.0, crate::images::shade(0));
        paint(ui, pic.shrink(2.0), r.hovered());
        let small = egui::FontId::proportional(theme::size::SMALL);
        let name: String = if label.chars().count() > 9 { format!("{}…", label.chars().take(8).collect::<String>()) } else { label.to_owned() };
        ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, name, small, pal.text);
        r.on_hover_text(format!("{label}: click, then click the scene")).clicked()
    };
    theme::section(ui, "In the game", true, |ui| {
        let mine: Vec<&Value> = sprites.iter().filter(|s| !crate::areas::is_area(s) && !crate::shelf::on_shelf(p, s["id"].as_str().unwrap_or(""))).collect();
        if mine.is_empty() {
            ui.weak("No sprites yet: pick one from the library below.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::space::XS, theme::space::XS);
            for s in mine {
                let id = s["id"].as_str().unwrap_or("").to_owned();
                let name = s["name"].as_str().unwrap_or(&id).to_owned();
                let picked = st.pick == Some(Pick::Game(id.clone()));
                let mut paint = |ui: &Ui, r: Rect, _: bool| paint_sprite(ui, images, p, s, r);
                if card(ui, &name, picked, &mut paint) {
                    st.pick = Some(Pick::Game(id));
                }
            }
        });
    });
    theme::section(ui, "From the library", true, |ui| {
        ui.weak("Placing one adds its sprite to the game.");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::space::XS, theme::space::XS);
            for a in library_pictures() {
                let picked = st.pick == Some(Pick::Library(a.id.clone()));
                let label = crate::picker::card_label(&a);
                let (rect, r) = ui.allocate_exact_size(CARD, Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label));
                let fill = if picked { pal.accent.gamma_multiply(0.45) } else if r.hovered() { pal.hover } else { pal.field };
                ui.painter().rect_filled(rect, theme::RADIUS, fill);
                let pic = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(CARD.x - 8.0, CARD.y - 22.0));
                ui.painter().rect_filled(pic, 2.0, crate::images::shade(0));
                let tick = r.hovered().then(|| {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                    crate::library_ui::ticks(ui)
                });
                crate::library_ui::paint_asset(ui, images, &mut |x| st.json(x), &a, pic.shrink(2.0), tick, 2.0);
                let small = egui::FontId::proportional(theme::size::SMALL);
                let name: String = if a.name.chars().count() > 9 { format!("{}…", a.name.chars().take(8).collect::<String>()) } else { a.name.clone() };
                ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, name, small, pal.text);
                if r.on_hover_text(format!("{label}: click, then click the scene")).clicked() {
                    st.pick = Some(Pick::Library(a.id.clone()));
                }
            }
        });
    });
}

/// A game sprite's standing frame, fitted in `r`.
fn paint_sprite(ui: &Ui, images: &mut Images, p: &Project, s: &Value, r: Rect) {
    let Some(path) = s["source"].as_str() else { return };
    let pic = images.picture(p, path, s);
    let Ok(pic) = pic.as_ref() else { return };
    let Some((frame, mirror)) = standing_frame(s, "down", None) else { return };
    let fr = frame_rect(frame, pic);
    let Some(data) = p.files.get(path) else { return };
    let key = format!("frame:{path}:{fr:?}:{mirror}:{}", s["import"]);
    let t = images.texture(ui.ctx(), &key, std::sync::Arc::as_ptr(data) as usize, || color_image(&pic.pens, fr, mirror, true));
    crate::library_ui::paint_fit(ui, &t, [fr.2, fr.3], r, 2.0);
}

/// What the scene's props cost, for its inspector: None when it has none.
pub fn cost(p: &Project, scene: &Value) -> Option<String> {
    let n = props::list(scene).len();
    if n == 0 {
        return None;
    }
    let animated = props::animated_count(p, scene);
    let banks = props::extra_banks(p, scene);
    let mut s = format!("{}: ", crate::model::count(n, "prop", "props"));
    s += &match banks {
        0 => "drawn into the background, no more image banks".to_owned(),
        b => format!("{} more for the background with them drawn in", crate::model::count(b, "image bank", "image banks")),
    };
    if animated > 0 {
        s += &format!("; {} animated, taking {}", animated, crate::model::count(animated, "actor slot", "actor slots"));
    }
    Some(s + ".")
}

/// The names of the four pens, lightest first.
const PENS: [&str; 4] = ["lightest", "light", "dark", "black"];

/// What the inspector asks the scene editor to do with the selection.
pub enum Then {
    /// Select this prop (a copy just made).
    Select(String),
    /// Nothing is selected (the prop was deleted).
    Deselect,
    /// Select this actor (the prop became one).
    Actor(String),
}

/// A prop's inspector.
pub fn inspector(ui: &mut Ui, h: &mut History, p: &Project, sid: &str, scene: &Value, id: &str) -> Option<Then> {
    let prop = props::get(scene, id)?;
    let sprites = &crate::model::sprites(p)[..];
    let size = crate::model::scene_size(p, scene);
    let size = (size.0 as i64, size.1 as i64);
    let mut then = None;
    let tag = |field: &str| format!("prop:{id}:{field}");
    ui.horizontal(|ui| {
        ui.heading("Prop");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::danger(ui, "Delete prop").clicked() {
                h.apply(props::remove(p, sid, id), None);
                then = Some(Then::Deselect);
            }
            let mut tip = "An actor in its place, to give it a script. It takes one of the scene's 16 actor slots.".to_owned();
            for c in props::actor_changes(p, &prop) {
                tip += &format!(" Then {c}.");
            }
            if ui.button("Make it an actor").on_hover_text(tip).clicked()
                && let Some((q, new)) = props::to_actor(p, sid, id)
            {
                h.apply(q, None);
                then = Some(Then::Actor(new));
            }
            if ui.button("Duplicate").on_hover_text("A copy, 8 pixels right and down, just in front of it (Ctrl+D).").clicked()
                && let Some((q, new)) = props::duplicate(p, sid, id)
            {
                h.apply(q, None);
                then = Some(Then::Select(new));
            }
        });
    });
    let sprite_id = prop["sprite"].as_str().unwrap_or("").to_owned();
    let sprite = sprites.iter().find(|s| s["id"] == sprite_id.as_str()).cloned();
    let animated = sprite.as_ref().is_some_and(|s| props::animated(s, &prop));
    theme::section(ui, "Prop", true, |ui| {
        let name_of = |id: &str| sprites.iter().find(|s| s["id"] == id).and_then(|s| s["name"].as_str()).unwrap_or(id).to_owned();
        theme::row(ui, "Picture", |ui| {
            ComboBox::from_id_salt(("prop-sprite", id))
                .selected_text(name_of(&sprite_id))
                .show_ui(ui, |ui| {
                    for s in sprites.iter().filter(|s| !crate::areas::is_area(s)) {
                        let sid2 = s["id"].as_str().unwrap_or("");
                        if ui.selectable_label(sid2 == sprite_id, s["name"].as_str().unwrap_or(sid2)).clicked() && sid2 != sprite_id {
                            // Another sprite: its own picture, from its first frame.
                            h.apply(
                                props::update(p, sid, id, |v| {
                                    v["sprite"] = sid2.into();
                                    if let Some(o) = v.as_object_mut() {
                                        o.remove("animation");
                                        o.remove("facing");
                                        o.remove("frame");
                                    }
                                }),
                                None,
                            );
                        }
                    }
                })
                .response
        });
        let Some(s) = &sprite else { return };
        let Some((anim, set, frames)) = props::picture(s, &prop) else { return };
        let anims: Vec<String> = s["animations"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        if anims.len() > 1 {
            theme::row(ui, "Animation", |ui| {
                ComboBox::from_id_salt(("prop-anim", id))
                    .selected_text(&anim)
                    .show_ui(ui, |ui| {
                        for n in &anims {
                            if ui.selectable_label(*n == anim, n).clicked() && *n != anim {
                                h.apply(
                                    props::update(p, sid, id, |v| {
                                        v["animation"] = n.clone().into();
                                        if let Some(o) = v.as_object_mut() {
                                            o.remove("facing");
                                            o.remove("frame");
                                        }
                                    }),
                                    None,
                                );
                            }
                        }
                    })
                    .response
            });
        }
        let sets: Vec<String> = s["animations"][&anim]["facings"].as_object().map(|o| gc_studio::props::SETS.iter().filter(|k| o.contains_key(**k)).map(|k| k.to_string()).collect()).unwrap_or_default();
        if sets.len() > 1 && !animated {
            theme::row(ui, "Facing", |ui| {
                ComboBox::from_id_salt(("prop-facing", id))
                    .selected_text(&set)
                    .show_ui(ui, |ui| {
                        for n in &sets {
                            if ui.selectable_label(*n == set, n).clicked() && *n != set {
                                h.apply(
                                    props::update(p, sid, id, |v| {
                                        v["facing"] = n.clone().into();
                                        v.as_object_mut().map(|o| o.remove("frame"));
                                    }),
                                    None,
                                );
                            }
                        }
                    })
                    .response
            });
        }
        if frames.len() > 1 {
            ui.horizontal(|ui| {
                if ui.radio(!animated, "Still").on_hover_text("One frame, drawn into the background: it costs nothing while the game runs").clicked() && animated {
                    h.apply(props::set_frame(p, sid, id, Some(0)), None);
                }
                if ui.radio(animated, "Animated").on_hover_text("Plays its animation: an animated area, which takes one of the scene's 16 actor slots").clicked() && !animated {
                    let q = props::set_flag(p, sid, id, "flip", false);
                    let q = props::set_shades(&q, sid, id, gc_studio::props::SHADES);
                    let q = props::update(&q, sid, id, |v| {
                        v.as_object_mut().map(|o| o.remove("facing"));
                    });
                    h.apply(props::set_frame(&q, sid, id, None), None);
                }
            });
            if animated {
                ui.weak("It plays its animation, facing down, as an animated area: it takes one of the scene's 16 actor slots.");
            } else {
                let mut f = prop["frame"].as_u64().unwrap_or(0) as usize + 1;
                let r = theme::row(ui, "Frame", |ui| ui.add(egui::DragValue::new(&mut f).range(1..=frames.len())));
                if r.changed() {
                    h.apply(props::set_frame(p, sid, id, Some(f - 1)), Some(&tag("frame")));
                }
            }
        } else {
            ui.weak("A still picture, drawn into the background: it costs nothing while the game runs.");
        }
    });
    theme::section(ui, "Place", true, |ui| {
        let (x, y) = props::at(&prop);
        ui.horizontal(|ui| {
            let l = ui.label("x").id;
            let mut nx = x;
            if ui.add(egui::DragValue::new(&mut nx).range(-64..=size.0 + 64)).labelled_by(l).changed() {
                h.apply(props::move_to(p, sid, id, (nx, y)), Some(&tag("x")));
            }
            let l = ui.label("y").id;
            let mut ny = y;
            if ui.add(egui::DragValue::new(&mut ny).range(-64..=size.1 + 64)).labelled_by(l).changed() {
                h.apply(props::move_to(p, sid, id, (x, ny)), Some(&tag("y")));
            }
        });
        let mut flip = prop["flip"] == true;
        let r = ui.add_enabled(!animated, egui::Checkbox::new(&mut flip, "Flip")).on_hover_text("Mirrored left to right about its origin").on_disabled_hover_text("An animated prop plays as its sprite is drawn");
        if r.changed() {
            h.apply(props::set_flag(p, sid, id, "flip", flip), None);
        }
        let mut walls = prop["walls"] == true;
        if ui.checkbox(&mut walls, "Adds walls").on_hover_text("The cells its hitbox covers become walls, as if painted: moving it moves them").changed() {
            h.apply(props::set_flag(p, sid, id, "walls", walls), None);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Order");
            for (to, text, tip) in [
                (Order::Back, "To back", "Under the other props"),
                (Order::Backward, "Back", "Back one: under the prop below it"),
                (Order::Forward, "Forward", "Forward one: over the prop above it"),
                (Order::Front, "To front", "Over the other props"),
            ] {
                if ui.button(text).on_hover_text(tip).clicked() {
                    h.apply(props::reorder(p, sid, id, to), None);
                }
            }
        });
    });
    if !animated {
        theme::section(ui, "Shades", true, |ui| {
            let s = props::shades(&prop);
            ui.horizontal(|ui| {
                if ui.button("Lighter").on_hover_text("Every shade one lighter").clicked() {
                    h.apply(props::set_shades(p, sid, id, props::shift(s, -1)), None);
                }
                if ui.button("Darker").on_hover_text("Every shade one darker").clicked() {
                    h.apply(props::set_shades(p, sid, id, props::shift(s, 1)), None);
                }
                if ui.add_enabled(s != gc_studio::props::SHADES, egui::Button::new("As drawn")).clicked() {
                    h.apply(props::set_shades(p, sid, id, gc_studio::props::SHADES), None);
                }
            });
            for i in 0..3 {
                theme::row(ui, &format!("Its {}", PENS[i + 1]), |ui| {
                    ComboBox::from_id_salt(("prop-shade", id, i))
                        .selected_text(PENS[s[i] as usize])
                        .show_ui(ui, |ui| {
                            for (v, n) in PENS.iter().enumerate() {
                                if ui.selectable_label(s[i] as usize == v, *n).clicked() {
                                    let mut t = s;
                                    t[i] = v as u8;
                                    h.apply(props::set_shades(p, sid, id, t), None);
                                }
                            }
                        })
                        .response
                });
            }
            ui.weak("Its see-through pixels stay see-through.");
        });
    }
    then
}
