//! Game settings (project.json): the cart's name, id and icon, where the game starts, the player's
//! speed, how a platformer's player jumps and falls, a shmup's shot, the kinds of collectable,
//! and the level list.

use egui::{ComboBox, DragValue, TextEdit, Ui};

use crate::history::History;
use crate::images::Images;
use crate::model::{self, DIRS, WAYS, project_json, scenes, sprites, update_project_json};

const SPEEDS: [f64; 8] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];

pub fn show(ui: &mut Ui, h: &mut History, images: &mut Images, su: &mut crate::script_ui::ScriptUi) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.set_max_width(640.0);
        settings(ui, h, images);
        section(ui, "Collectables", |ui| crate::collectables::settings(ui, h, su));
        section(ui, "Levels", |ui| levels(ui, h));
    });
}

/// A folding section of the settings, open at first.
fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::theme::section(ui, title, true, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        add(ui);
        ui.add_space(6.0);
    });
}

/// A speed: "1 pixel a tick", "1.5 pixels a tick".
fn per_tick(s: f64) -> String {
    format!("{s} {} a tick", if s == 1.0 { "pixel" } else { "pixels" })
}

/// A list to pick from, `shown` on it, its entries drawn by `add`.
fn combo(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, shown: impl Into<egui::WidgetText>, add: impl FnOnce(&mut Ui)) -> egui::Response {
    ComboBox::from_id_salt(id).width(200.0).truncate().selected_text(shown).show_ui(ui, add).response
}

/// A problem with the value in the row above.
fn problem(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(crate::theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
        crate::theme::message(ui, crate::theme::Tone::Error, text);
    });
}

fn settings(ui: &mut Ui, h: &mut History, images: &mut Images) {
    use crate::theme::row;
    let p = h.present.clone();
    let j = project_json(&p);
    if !j["cart"].is_object() || !j["start"].is_object() || !j["player"].is_object() {
        crate::theme::message(ui, crate::theme::Tone::Error, "project.json is missing or damaged.");
        return;
    }
    ui.heading("Game settings");
    ui.add_space(4.0);
    section(ui, "The cart", |ui| {
        let mut name = j["cart"]["name"].as_str().unwrap_or("").to_owned();
        let r = row(ui, "Name on the cart", |ui| ui.add(TextEdit::singleline(&mut name).char_limit(9).desired_width(160.0)));
        if r.on_hover_text("The name in the cartridge, made capitals").changed() {
            let v = name.to_uppercase();
            h.apply(update_project_json(&p, |j| j["cart"]["name"] = v.into()), Some("settings:name"));
        }
        if !(1..=9).contains(&name.len()) || !name.bytes().all(|b| (32..127).contains(&b)) {
            problem(ui, "1 to 9 plain letters, digits or symbols");
        }
        // The id is given when a variable is first ticked saved: shown as what it means, with
        // Change for the rare game that needs a particular one (a sequel reading a save).
        let mut id = j["cart"]["programId"].as_str().unwrap_or("").to_owned();
        let ok = id.len() == 4 && id.bytes().all(|b| b.is_ascii_hexdigit());
        let editing_id = egui::Id::unique("settings-edit-program-id");
        let editing = !ok || ui.data(|d| d.get_temp::<bool>(editing_id).unwrap_or(false));
        let tip = "4 hex digits that tell this game's save from other games' on the console. 0000: the game doesn't save. Ticking saved on a variable gives the game one.";
        let r = row(ui, "Program id", |ui| {
            ui.horizontal(|ui| {
                let r = if editing {
                    ui.add(TextEdit::singleline(&mut id).char_limit(4).desired_width(60.0))
                } else {
                    let says = if id == "0000" { "0000: the game doesn't save".to_owned() } else { format!("{id}: its save on the console") };
                    ui.label(says)
                };
                if !editing && ui.small_button("Change").on_hover_text("Only for a game that must read another's save, such as a sequel").clicked() {
                    ui.data_mut(|d| d.insert_temp(editing_id, true));
                }
                r
            })
            .inner
        });
        if r.on_hover_text(tip).changed() {
            let v = id.to_uppercase();
            h.apply(update_project_json(&p, |j| j["cart"]["programId"] = v.into()), Some("settings:id"));
        }
        if !ok {
            problem(ui, "4 hex digits, like 7A01");
        }
        icon(ui, h, images);
    });

    section(ui, "Where it starts", |ui| {
        let start = j["start"]["scene"].as_str().unwrap_or("").to_owned();
        let all = scenes(&p);
        let shown = all.iter().find(|s| s.id() == start).map_or(start.clone(), |s| s.name().to_owned());
        row(ui, "Start in", |ui| {
            combo(ui, "start-scene", shown, |ui| {
                for s in &all {
                    if ui.selectable_label(s.id() == start, s.name()).clicked() {
                        let id = s.id().to_owned();
                        h.apply(update_project_json(&p, |j| j["start"]["scene"] = id.into()), None);
                    }
                }
            })
        });
        let (sw, sh) = crate::model::scene_by_id(&p, &start).map_or((200, 160), |s| crate::model::scene_size(&p, &s.scene));
        row(ui, "Starting point", |ui| {
            ui.horizontal(|ui| {
                for (k, max) in [("x", sw as i64 - 1), ("y", sh as i64 - 1)] {
                    let mut v = j["start"][k].as_i64().unwrap_or(0);
                    let l = ui.label(k).id;
                    if ui.add(DragValue::new(&mut v).range(0..=max)).labelled_by(l).changed() {
                        h.apply(update_project_json(&p, |j| j["start"][k] = v.into()), Some(&format!("settings:{k}")));
                    }
                }
            })
            .response
        });
        let dir = j["start"]["direction"].as_str().unwrap_or("down").to_owned();
        row(ui, "Facing", |ui| {
            combo(ui, "start-dir", &dir, |ui| {
                for d in DIRS {
                    if ui.selectable_label(d == dir, d).clicked() {
                        h.apply(update_project_json(&p, |j| j["start"]["direction"] = d.into()), None);
                    }
                }
            })
        })
        .on_hover_text("Which way the player faces as the game starts");
    });

    section(ui, "The player", |ui| {
        let all = sprites(&p);
        let cur = j["player"]["sprite"].as_str().unwrap_or("").to_owned();
        let shown = all.iter().find(|s| s["id"] == cur.as_str()).and_then(|s| s["name"].as_str()).unwrap_or(&cur).to_owned();
        row(ui, "Player's sprite", |ui| {
            combo(ui, "player-sprite", shown, |ui| {
                for s in all.iter().filter(|s| !crate::areas::is_area(s)) {
                    let id = s["id"].as_str().unwrap_or("").to_owned();
                    if ui.selectable_label(id == cur, s["name"].as_str().unwrap_or(&id)).clicked() {
                        h.apply(update_project_json(&p, |j| j["player"]["sprite"] = id.clone().into()), None);
                    }
                }
            })
        });
        let speed = j["player"]["speed"].as_f64().unwrap_or(1.0);
        row(ui, "Player speed", |ui| {
            combo(ui, "speed", per_tick(speed), |ui| {
                for s in SPEEDS {
                    if ui.selectable_label(s == speed, per_tick(s)).clicked() {
                        h.apply(update_project_json(&p, |j| j["player"]["speed"] = s.into()), None);
                    }
                }
            })
        })
        .on_hover_text("How fast the player walks (a tick is a step of the game, about 60 a second)");
    });

    // A platformer's jump (player.platform; defaults as gc_studio::project::Platform).
    if scenes(&p).iter().any(|s| s.scene["type"] == "platformer") {
        section(ui, "Jumping and running", |ui| platform(ui, h, &p, &j));
    }
    // A shmup's shot (player.shot; defaults as gc_studio::project's).
    if scenes(&p).iter().any(|s| s.scene["type"] == "shmup") {
        section(ui, "The player's shot", |ui| shot(ui, h, &p, &j));
    }
    // What the player carries (inventory; defaults as gc_studio::project::Inventory).
    if j["objects"].as_object().is_some_and(|o| !o.is_empty()) {
        section(ui, "Inventory", |ui| inventory(ui, h, &p, &j));
    }
}

/// The inventory: how many the player carries, what full hands do, its lines, and where its
/// menu is.
fn inventory(ui: &mut Ui, h: &mut History, p: &crate::project::Project, j: &serde_json::Value) {
    use crate::theme::row;
    use serde_json::json;
    let iv = &j["inventory"];
    let set = |h: &mut History, key: &str, v: Option<serde_json::Value>| {
        h.apply(
            update_project_json(p, |j| {
                if !j["inventory"].is_object() {
                    j["inventory"] = json!({});
                }
                match v {
                    Some(v) => j["inventory"][key] = v,
                    None => {
                        j["inventory"].as_object_mut().unwrap().remove(key);
                    }
                }
                if j["inventory"].as_object().is_some_and(|o| o.is_empty()) {
                    j.as_object_mut().unwrap().remove("inventory");
                }
            }),
            Some(&format!("settings:inventory:{key}")),
        );
    };
    let mut size = iv["size"].as_i64().unwrap_or(3);
    if row(ui, "Carries", |ui| ui.add(DragValue::new(&mut size).range(1..=8).suffix(" at most"))).on_hover_text("How many objects the player can carry at once").changed() {
        set(h, "size", Some(json!(size)));
    }
    let swap = iv["whenFull"] == "swap";
    let ways = [(false, "Leave it: the \"full\" line shows"), (true, "Swap: the inventory asks which to put down")];
    row(ui, "Hands full", |ui| {
        combo(ui, "inventory-full", ways[swap as usize].1.to_owned(), |ui| {
            for (s, label) in ways {
                if ui.selectable_label(swap == s, label).clicked() && swap != s {
                    set(h, "whenFull", s.then(|| json!("swap")));
                }
            }
        })
    })
    .on_hover_text("Picking an object up with full hands");
    for (key, label, default, tip) in [
        ("fullText", "\"Full\" line", "Your hands are full.", "Said when the player can't carry more"),
        ("noRoomText", "\"No room\" line", "There's no room to put it down.", "Said when an object can't be put down here"),
        ("useText", "\"Nothing happens\"", "That doesn't help.", "Said when an object is used where nothing in its Use table fits"),
    ] {
        let mut t = iv[key].as_str().unwrap_or(default).to_owned();
        if row(ui, label, |ui| ui.add(TextEdit::singleline(&mut t).desired_width(f32::INFINITY))).on_hover_text(tip).changed() {
            set(h, key, (t != default).then(|| json!(t)));
        }
    }
    // The bag's button in every scene: B (or C where B is taken), and the stylus.
    let missing: Vec<String> = scenes(p).iter().filter(|s| s.scene["type"] != "pointclick" && !crate::template::has_bag(p, &s.scene)).map(|s| s.name().to_owned()).collect();
    let key = crate::template::bag_button(p).to_uppercase();
    if missing.is_empty() {
        ui.weak(format!("{key} opens it in every scene, and a tap on the player."));
    } else if ui
        .button(format!("+ Open it with {key} in every scene"))
        .on_hover_text(format!("{key} opens the inventory, and the object picked is used where the player stands (the custom script Use something). With the stylus: a tap on the player opens it, a tap on something picks it up, talks or uses what's in hand. Not yet in: {}", missing.join(", ")))
        .clicked()
    {
        h.apply(crate::template::add_bag(p), None);
    }
    ui.weak("Its menu (Open the inventory) lists what's carried by name, in the order it was picked up:");
    let mut first = iv["row"].as_i64().unwrap_or(1);
    if row(ui, "First row", |ui| ui.add(DragValue::new(&mut first).range(0..=12))).on_hover_text("The text row (0-12, 12 pixels apart) of its first line").changed() {
        set(h, "row", Some(json!(first)));
    }
    let centred = !iv["column"].is_i64();
    let mut col = iv["column"].as_i64().unwrap_or(10);
    row(ui, "Column", |ui| {
        ui.horizontal(|ui| {
            let mut c = centred;
            if ui.checkbox(&mut c, "centred").changed() {
                set(h, "column", (!c).then(|| json!(col)));
            }
            if !centred && ui.add(DragValue::new(&mut col).range(0..=32)).changed() {
                set(h, "column", Some(json!(col)));
            }
        })
        .response
    });
    let mut two = iv["columns"] == 2;
    if ui.checkbox(&mut two, "Two columns").changed() {
        set(h, "columns", two.then(|| json!(2)));
    }
}

/// The cartridge icon: the picture as the console will show it, Choose picture... and Remove.
fn icon(ui: &mut Ui, h: &mut History, images: &mut Images) {
    let p = h.present.clone();
    let icon = crate::cart_icon::icon(&p);
    // A failed Choose picture... stays said until the next choice; a problem with the
    // picture itself is read again each frame.
    let picked_id = egui::Id::unique("settings-icon-picked");
    let mut picked: Option<String> = ui.data(|d| d.get_temp(picked_id));
    let mut trouble: Option<String> = None;
    let tip = "The picture the console shows for this game when two cartridges are in: 64 by 64 pixels in the four shades. A picture of another size is cropped square and shrunk to fit.";
    crate::theme::row(ui, "Icon", |ui| {
        ui.horizontal(|ui| {
            match &icon {
                Some(i) => {
                    let src = i["source"].as_str().unwrap_or("").to_owned();
                    match images.picture(&p, &src, i).as_ref() {
                        Ok(pic) => {
                            let version = p.files.get(&src).map_or(0, |d| std::sync::Arc::as_ptr(d) as usize);
                            let key = format!("cart-icon:{src}:{}", i["import"]);
                            let pens = &pic.pens;
                            let tex = images.texture(ui.ctx(), &key, version, || crate::images::color_image(pens, (0, 0, pens.w, pens.h), false, false));
                            let size = egui::vec2(pens.w as f32, pens.h as f32) * 2.0;
                            let r = ui.add(egui::Image::new((tex.id(), size)));
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The cartridge icon"));
                            if (pens.w, pens.h) != (crate::cart_icon::SIZE, crate::cart_icon::SIZE) {
                                trouble = Some(format!("{src} is {}x{}; an icon is 64x64", pens.w, pens.h));
                            }
                        }
                        Err(e) => trouble = Some(format!("{src}: {e}")),
                    }
                }
                None => {
                    ui.weak("None: the console shows no picture for this game.");
                }
            }
            ui.vertical(|ui| {
                if ui.button("Choose picture...").on_hover_text("A PNG or JPEG: pixel art of 64 by 64 is used as it is").clicked() {
                    match crate::assets_ui::pick_file("The cartridge icon (64 by 64)", &["png", "jpg", "jpeg"]) {
                        Some(Ok((name, data))) => match crate::cart_icon::set(&p, &name, &data) {
                            Ok(q) => {
                                h.apply(q, None);
                                picked = None;
                            }
                            Err(e) => picked = Some(e),
                        },
                        Some(Err(e)) => picked = Some(e),
                        None => {}
                    }
                }
                if icon.is_some() && ui.button("Remove").on_hover_text("No icon for this game").clicked() {
                    h.apply(crate::cart_icon::remove(&p), None);
                    picked = None;
                }
            });
        })
        .response
    })
    .on_hover_text(tip);
    for t in picked.iter().chain(&trouble) {
        problem(ui, t);
    }
    ui.data_mut(|d| match picked {
        Some(t) => {
            d.insert_temp(picked_id, t);
        }
        None => d.remove::<String>(picked_id),
    });
}

/// A platformer's jump and fall, and running.
fn platform(ui: &mut Ui, h: &mut History, p: &crate::project::Project, j: &serde_json::Value) {
    use crate::theme::row;
    let pf = &j["player"]["platform"];
    // Key, label, unit, tip, default, least, most, drag step.
    type Field<'a> = (&'a str, &'a str, &'a str, &'a str, f64, f64, f64, f64);
    let fields: [Field; 3] = [
        ("jumpHeight", "Jump height", " px", "How many pixels a full jump (A held) rises", 32.0, 1.0, 150.0, 1.0),
        ("gravity", "Gravity", " px a tick", "How much faster the player falls each tick, in pixels a tick", 0.25, 0.01, 2.0, 0.01),
        ("maxFall", "Fastest fall", " px a tick", "The most pixels a tick the player falls", 4.0, 0.25, 8.0, 0.05),
    ];
    for (key, label, unit, tip, default, lo, hi, step) in fields {
        let mut v = pf[key].as_f64().unwrap_or(default);
        let mut drag = DragValue::new(&mut v).range(lo..=hi).speed(step).suffix(unit);
        if key == "jumpHeight" {
            drag = drag.fixed_decimals(0);
        } else {
            drag = drag.max_decimals(2);
        }
        if row(ui, label, |ui| ui.add(drag)).on_hover_text(tip).changed() {
            let v = if key == "jumpHeight" { serde_json::json!(v.round() as i64) } else { serde_json::json!((v * 100.0).round() / 100.0) };
            h.apply(update_project_json(p, |j| j["player"]["platform"][key] = v), Some(&format!("settings:{key}")));
        }
    }
    // The jump: steered (left out) or fixed (player.platform.jump).
    let fixed = pf["jump"] == "fixed";
    let jumps = [(false, "Steered: Left and Right steer it, a tap jumps lower"), (true, "Fixed: the way it starts, the whole height, rolling")];
    row(ui, "Jump", |ui| {
        combo(ui, "jump-kind", jumps[fixed as usize].1.to_owned(), |ui| {
            for (f, label) in jumps {
                if ui.selectable_label(fixed == f, label).clicked() && fixed != f {
                    h.apply(
                        update_project_json(p, |j| {
                            if f {
                                j["player"]["platform"]["jump"] = "fixed".into();
                            } else if let Some(o) = j["player"]["platform"].as_object_mut() {
                                o.remove("jump");
                            }
                        }),
                        None,
                    );
                }
            }
        })
    })
    .on_hover_text("Fixed, as in an arcade adventure: a jump goes the way Left or Right was held as it started (or straight up), always the whole height, with the \"roll\" animation (or the jump one); a wall stops it going across, and walking off a ledge falls straight down.");
    // Running: a button held (player.platform.runButton) and its speed.
    let run = pf["runButton"].as_str().unwrap_or("none").to_owned();
    let shown = |b: &str| if b == "none" { "nothing (no running)".to_owned() } else { b.to_uppercase() };
    row(ui, "Run while holding", |ui| {
        combo(ui, "run-button", shown(&run), |ui| {
            for b in ["none", "b", "c", "d"] {
                if ui.selectable_label(run == b, shown(b)).clicked() {
                    h.apply(
                        update_project_json(p, |j| {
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
        })
    })
    .on_hover_text("Held, the player runs at the run speed, with its \"run\" animation (or its walk one). B also talks to the character the player faces.");
    if run != "none" {
        let mut v = pf["runSpeed"].as_f64().unwrap_or(2.0);
        let r = row(ui, "Run speed", |ui| ui.add(DragValue::new(&mut v).range(0.25..=8.0).speed(0.05).max_decimals(2).suffix(" px a tick")));
        if r.on_hover_text("How fast the player runs, in pixels a tick").changed() {
            let v = serde_json::json!((v * 100.0).round() / 100.0);
            h.apply(update_project_json(p, |j| j["player"]["platform"]["runSpeed"] = v), Some("settings:runSpeed"));
        }
    }
}

/// A shoot-'em-up's shot: its sprite, speed, direction and how often a held A fires.
fn shot(ui: &mut Ui, h: &mut History, p: &crate::project::Project, j: &serde_json::Value) {
    use crate::theme::row;
    let shot = &j["player"]["shot"];
    let all = sprites(p);
    let cur = shot["sprite"].as_str().map(str::to_owned);
    let name = |id: &str| all.iter().find(|s| s["id"] == id).and_then(|s| s["name"].as_str()).unwrap_or(id).to_owned();
    row(ui, "Shot", |ui| {
        combo(ui, "shot-sprite", cur.as_deref().map_or("none".into(), name), |ui| {
            if ui.selectable_label(cur.is_none(), "none").clicked() {
                h.apply(update_project_json(p, |j| {
                    if let Some(o) = j["player"].as_object_mut() {
                        o.remove("shot");
                    }
                }), None);
            }
            for s in &all {
                let id = s["id"].as_str().unwrap_or("").to_owned();
                if ui.selectable_label(cur.as_deref() == Some(id.as_str()), s["name"].as_str().unwrap_or(&id)).clicked() {
                    h.apply(update_project_json(p, |j| {
                        if !j["player"]["shot"].is_object() {
                            j["player"]["shot"] = serde_json::json!({ "speed": 3, "cooldown": 12 });
                        }
                        j["player"]["shot"]["sprite"] = id.clone().into();
                    }), None);
                }
            }
        })
    })
    .on_hover_text("The sprite of the player's shot: A fires it");
    if cur.is_none() {
        return;
    }
    let old = shot["speed"].as_f64().unwrap_or(3.0);
    let mut v = old;
    let r = row(ui, "Shot speed", |ui| ui.add(DragValue::new(&mut v).range(0.0625..=8.0).speed(0.0625).max_decimals(4).suffix(" px a tick")));
    let v = ((v * 16.0).round() / 16.0).clamp(0.0625, 8.0);
    if let Some(s) = (r.changed() && v != old).then_some(v) {
        h.apply(update_project_json(p, |j| j["player"]["shot"]["speed"] = s.into()), Some("settings:shot-speed"));
    }
    let way = shot["direction"].as_str().unwrap_or("up").to_owned();
    row(ui, "Shot direction", |ui| {
        combo(ui, "shot-dir", way.replace('_', "-"), |ui| {
            for w in WAYS {
                if ui.selectable_label(w == way, w.replace('_', "-")).clicked() {
                    h.apply(update_project_json(p, |j| j["player"]["shot"]["direction"] = w.into()), None);
                }
            }
        })
    });
    let mut t = shot["cooldown"].as_i64().unwrap_or(12);
    let r = row(ui, "Between shots", |ui| ui.add(DragValue::new(&mut t).range(1..=255).suffix(" ticks")));
    if r.on_hover_text("How often a held A fires, in ticks").changed() {
        h.apply(update_project_json(p, |j| j["player"]["shot"]["cooldown"] = t.into()), Some("settings:cooldown"));
    }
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
    ui.weak("Go to the next level and Go to a level go through these in order. Scripts can tell which level is playing from the engine value level (1 for the first, 0 before any). Where the player arrives is marked on each level's scene: drag it there.");
    let mut moved: Option<(usize, usize)> = None;
    for (i, l) in list.iter().enumerate() {
        let scene = l["scene"].as_str().unwrap_or("").to_owned();
        let row = ui.horizontal(|ui| {
            ui.dnd_drag_source(ui.scope_id().with(("level-handle", i)), i, |ui| {
                let r = ui.label(crate::theme::icon(crate::icons::GRIP).color(crate::theme::palette(ui).weak));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Move this level"));
                r.on_hover_text("Drag to move this level");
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
    let after = j["levels"]["after"]["scene"].as_str().map(str::to_owned);
    let shown = after.as_deref().map_or("the start".to_owned(), name);
    crate::theme::row(ui, "After the last level", |ui| {
        combo(ui, "levels-after", shown, |ui| {
            if ui.selectable_label(after.is_none(), "the start").clicked() {
                h.apply(model::set_levels_after(&p, None), None);
            }
            for s in &all {
                if ui.selectable_label(after.as_deref() == Some(s.id()), s.name()).clicked() {
                    h.apply(model::set_levels_after(&p, Some(s.id())), None);
                }
            }
        })
    })
    .on_hover_text("Where Go to the next level goes after the last level: the start, or a scene you pick (an ending)");
    for (key, label) in [("saved", "The save keeps the level"), ("password", "The password holds the level")] {
        let mut on = j["levels"][key] == true;
        ui.horizontal(|ui| {
            ui.add_space(crate::theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
            if ui.checkbox(&mut on, label).changed() {
                h.apply(model::set_level_kept(&p, key, on), None);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_speed_reads_right() {
        assert_eq!(super::per_tick(1.0), "1 pixel a tick");
        assert_eq!(super::per_tick(1.5), "1.5 pixels a tick");
        assert_eq!(super::per_tick(0.5), "0.5 pixels a tick");
    }
}
