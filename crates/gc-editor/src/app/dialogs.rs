//! The editor's dialogs (`Dialog`): a new project, scene, script, sound, background or
//! sprite, importing a MIDI file, asking before unsaved work is lost, and offering recovered
//! work back.

use super::*;
use crate::theme::Pressed;

impl App {
    pub(super) fn dialogs(&mut self, ui: &mut Ui) {
        match self.dialog {
            None => return,
            Some(Dialog::Palette(_)) => return self.palette_ui(ui),
            Some(Dialog::Shortcuts) => return self.shortcuts_ui(ui),
            _ => {}
        }
        let logo = self.logo(ui);
        // For the New dialogs' library cards: the song being heard, and the scene an actor
        // goes into.
        let playing = self.preview().map(|pv| pv.id.clone());
        let open = self.scene_ui.as_ref().and_then(|s| model::scene_by_id(&self.history.present, &s.scene));
        let open_scene = open.as_ref().map(|s| s.name().to_owned());
        // Its ready-made actors, each with why it's greyed: Place an actor's first section.
        let kits: Vec<(crate::scene::Kit, Option<&str>)> = match &open {
            Some(s) if s.scene["type"] != "pointclick" => crate::scene::actor_kits(s.scene["type"].as_str().unwrap_or("topdown")).into_iter().map(|k| {
                let has = crate::scene::kit_has(&self.history.present, &s.scene, k.name);
                (k, has)
            }).collect(),
            _ => vec![],
        };
        let Some(d) = &mut self.dialog else { return };
        // The music a MIDI file can go into.
        let musics: Vec<(String, String)> = match d {
            Dialog::ImportMidi(_) => music::all(&self.history.present, true).iter().map(|s| (s.id().to_owned(), s.name().to_owned())).collect(),
            _ => vec![],
        };
        let present = &self.history.present;
        let mut close = false;
        let mut action: Option<Then> = None;
        // The Unsaved changes dialog's answer: Save (true) or Don't save (false).
        let mut unsaved: Option<bool> = None;
        // The Recover dialog's: Restore (true) or Discard (false).
        let mut recover: Option<bool> = None;
        // A library card picked in a New dialog.
        let mut picked: Option<crate::picker::Action> = None;
        let images = &mut self.images;
        let cards = &mut self.sidebar.picker;
        let config = &mut self.config;
        egui::Modal::new(egui::Id::unique("dialog")).show(ui.ctx(), |ui| {
            ui.set_width(320.0);
            match d {
                Dialog::NewProject(name, starter) => {
                    ui.heading("New game");
                    let l = ui.label("What's your game called?").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    crate::theme::first_focus(&r);
                    ui.add_space(6.0);
                    ui.label("Start from:");
                    for (s, label, what) in crate::starter::STARTERS {
                        ui.radio_value(starter, s, label).on_hover_text(what);
                    }
                    if let Some((_, _, what)) = crate::starter::STARTERS.iter().find(|(s, ..)| s == starter) {
                        ui.weak(*what);
                    }
                    let ready = crate::theme::check_name(name, "game", []);
                    match crate::theme::dialog_buttons(ui, "Create", ready, &[], Some("Cancel")) {
                        Pressed::Primary => {
                            let name = name.trim().to_owned();
                            let starter = *starter;
                            action = Some(Box::new(move |app: &mut App| {
                                app.replace(crate::starter::new_game(&name, starter), None);
                                app.say(if starter == crate::starter::Starter::Room {
                                    "A new game: one room and the player. Press Play to try it, Save to keep it."
                                } else {
                                    "A new game from the library: press Play to try it. More of the library is on the shelf (marked in the lists), and each + has the rest."
                                });
                            }));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::NewScene(name, bg, card, start_here) => {
                    ui.heading("New scene");
                    ui.label("It starts as:");
                    for (c, label, what) in template::CARDS {
                        let before = *card;
                        if ui.radio_value(card, c, label).on_hover_text(what).changed() {
                            // A name nobody typed follows the kind: "Title" for a title card.
                            if name.starts_with("Scene ") || template::card_name(before) == name.as_str() {
                                *name = match c {
                                    template::Card::Room => name.clone(),
                                    _ => template::card_name(c).to_owned(),
                                };
                            }
                            // A card has no doorway: no turned room for it.
                            if c != template::Card::Room && bg.as_deref() == Some(model::ROOM_LEFT) {
                                *bg = None;
                            }
                        }
                    }
                    if let Some((_, _, what)) = template::CARDS.iter().find(|(c, ..)| c == card) {
                        ui.weak(*what);
                    }
                    if *card == template::Card::Title {
                        ui.checkbox(start_here, "The game starts here");
                    }
                    ui.add_space(6.0);
                    let l = ui.label("Its name:").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    crate::theme::first_focus(&r);
                    let mut choices = model::new_scene_backgrounds(&self.history.present);
                    if *card != template::Card::Room && choices.len() > 1 {
                        choices.retain(|(id, _)| id != model::ROOM_LEFT);
                    }
                    if bg.is_none() {
                        *bg = choices.first().map(|(id, _)| id.clone());
                    }
                    let lb = ui.label("Its picture:").id;
                    let shown = choices.iter().find(|(id, _)| Some(id) == bg.as_ref()).map_or("none".to_owned(), |(_, n)| n.clone());
                    egui::ComboBox::from_id_salt("new-scene-bg")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for (id, n) in &choices {
                                ui.selectable_value(bg, Some(id.clone()), n);
                            }
                        })
                        .response
                        .labelled_by(lb);
                    ui.weak("Change it, and draw on it, any time: Backgrounds, on the left.");
                    let taken = names(model::scenes(present), |s| s.name());
                    let ready = crate::theme::check_name(name, "scene", taken.iter().map(String::as_str));
                    match crate::theme::dialog_buttons(ui, "Create", ready, &[], Some("Cancel")) {
                        Pressed::Primary => {
                            let name = name.trim().to_owned();
                            let bg = bg.clone();
                            let (card, start_here) = (*card, *start_here);
                            action = Some(Box::new(move |app: &mut App| {
                                let (p, id) = template::add_card(app.project(), card, &name, bg.as_deref(), start_here);
                                app.history.apply(p, None);
                                app.go(View::Scene(id));
                            }));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::NewScript(name) => {
                    ui.heading("New script");
                    let l = ui.label("Its name:").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    crate::theme::first_focus(&r);
                    let taken = names(model::custom_scripts(present), |s| s.name());
                    let ready = crate::theme::check_name(name, "script", taken.iter().map(String::as_str));
                    match crate::theme::dialog_buttons(ui, "Create", ready, &[], Some("Cancel")) {
                        Pressed::Primary => {
                            let name = name.trim().to_owned();
                            action = Some(Box::new(move |app: &mut App| {
                                let (p, id) = model::add_custom_script(app.project(), &name);
                                app.history.apply(p, None);
                                app.go(View::Script(id));
                            }));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::NewSound(is_music, name, preset) => {
                    ui.heading(if *is_music { "New music" } else { "New sound effect" });
                    let l = ui.label("Its name:").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    crate::theme::first_focus(&r);
                    if !*is_music {
                        ui.label("Start from:");
                        ui.horizontal_wrapped(|ui| {
                            for (k, p) in music::SOUND_PRESETS.iter().enumerate() {
                                ui.selectable_value(preset, k, *p);
                            }
                        });
                    }
                    let what = if *is_music { "tune" } else { "sound effect" };
                    let taken = names(music::all(present, *is_music), |s| s.name());
                    let ready = crate::theme::check_name(name, what, taken.iter().map(String::as_str));
                    let others: &[&str] = if *is_music { &["From a MIDI file..."] } else { &[] };
                    match crate::theme::dialog_buttons(ui, "Create", ready, others, Some("Cancel")) {
                        Pressed::Primary => {
                            let (name, is_music, preset) = (name.trim().to_owned(), *is_music, music::SOUND_PRESETS[*preset]);
                            action = Some(Box::new(move |app: &mut App| {
                                let (p, id) = if is_music { music::add_music(app.project(), &name) } else { music::add_sound_preset(app.project(), &name, preset) };
                                app.history.apply(p, None);
                                app.go(View::Music(id));
                            }));
                        }
                        Pressed::Other(_) => {
                            if let Some(path) = rfd::FileDialog::new().set_title("A MIDI file").add_filter("MIDI", &["mid", "midi"]).pick_file() {
                                let file = path.file_name().map_or("tune.mid".into(), |n| n.to_string_lossy().into_owned());
                                match std::fs::read(&path) {
                                    Ok(bytes) => action = Some(Box::new(move |app: &mut App| app.import_midi(&file, &bytes))),
                                    Err(e) => {
                                        let note = format!("Couldn't read {file}: {e}");
                                        action = Some(Box::new(move |app: &mut App| app.say_error(note)));
                                    }
                                }
                            }
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::ImportMidi(m) => {
                    ui.set_width(460.0);
                    ui.heading("Import a MIDI file");
                    // New music, or into music that's there (replacing channels, or after it).
                    ui.horizontal(|ui| {
                        let l = ui.label("Into").id;
                        let shown = m.into.as_ref().and_then(|id| musics.iter().find(|(i, _)| i == id)).map_or("New music".to_owned(), |(_, n)| n.clone());
                        egui::ComboBox::from_id_salt("midi-into")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut m.into, None, "New music");
                                for (id, name) in &musics {
                                    ui.selectable_value(&mut m.into, Some(id.clone()), name);
                                }
                            })
                            .response
                            .labelled_by(l)
                            .on_hover_text("Make new music, or put the tune in music you have");
                    });
                    if m.into.is_some() {
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut m.place, crate::midi::Place::Replace, "Replace the channels picked");
                            ui.radio_value(&mut m.place, crate::midi::Place::After, "After the end");
                        });
                    } else {
                        let l = ui.label("The music's name:").id;
                        ui.text_edit_singleline(&mut m.name).labelled_by(l);
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let l = ui.label("Quantise to").id;
                        let shown = crate::midi::GRIDS.iter().find(|g| g.0 == m.opts.grid).map_or("", |g| g.1);
                        egui::ComboBox::from_id_salt("midi-grid")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for (g, name) in crate::midi::GRIDS {
                                    ui.selectable_value(&mut m.opts.grid, g, name);
                                }
                            })
                            .response
                            .labelled_by(l)
                            .on_hover_text("Notes start and end on the nearest of these: coarser tidies a tune played by hand");
                    });
                    let MidiImport { sources, pick, opts, .. } = &mut **m;
                    for (ch, slot) in [("Tone 1 plays", &mut pick.tone1), ("Tone 2 plays", &mut pick.tone2), ("Noise plays", &mut pick.noise)] {
                        ui.horizontal(|ui| {
                            let l = ui.label(ch).id;
                            let shown = slot.and_then(|k| sources.get(k)).map_or("Nothing".to_owned(), |s| s.describe());
                            egui::ComboBox::from_id_salt(("midi-pick", ch))
                                .selected_text(shown)
                                .width(300.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(slot, None, "Nothing");
                                    for (k, s) in sources.iter().enumerate() {
                                        ui.selectable_value(slot, Some(k), s.describe());
                                    }
                                })
                                .response
                                .labelled_by(l);
                        });
                    }
                    // The drum map: what each drum on Noise becomes.
                    if let Some(s) = pick.noise.and_then(|k| sources.get(k)).filter(|s| s.drums()) {
                        ui.add_space(4.0);
                        ui.label("The drums on Noise become:");
                        egui::Grid::new("midi-drums").num_columns(2).show(ui, |ui| {
                            for (key, hits) in crate::midi::drum_keys(s) {
                                let l = ui.label(format!("{}, {}", crate::midi::gm_drum_name(key), if hits == 1 { "1 hit".to_owned() } else { format!("{hits} hits") })).id;
                                let now = opts.drum(key);
                                let mut to = now.clone();
                                egui::ComboBox::from_id_salt(("midi-drum", key))
                                    .selected_text(to.clone().unwrap_or("Left out".into()))
                                    .show_ui(ui, |ui| {
                                        for (d, _) in crate::midi::DRUMS {
                                            ui.selectable_value(&mut to, Some(d.to_owned()), d);
                                        }
                                        ui.selectable_value(&mut to, None, "Left out");
                                    })
                                    .response
                                    .labelled_by(l);
                                if to != now {
                                    opts.set_drum(key, to);
                                }
                                ui.end_row();
                            }
                        });
                    }
                    let i = crate::midi::import_with(&m.smf, &m.sources, m.pick, &m.opts);
                    // Into music that's there: what it becomes, and what else changes.
                    let merged = m.into.as_ref().and_then(|id| music::find(present, id)).map(|s| crate::midi::merge(&s.value, &i, m.place));
                    let changes: Vec<&String> = i.changes.iter().chain(merged.iter().flat_map(|(_, c)| c)).collect();
                    ui.add_space(4.0);
                    if changes.is_empty() {
                        ui.label("It imports as it is.");
                    } else {
                        ui.label("What changes:");
                        for c in changes {
                            ui.label(format!("• {c}"));
                        }
                    }
                    let ready = if m.pick == crate::midi::Pick::default() {
                        Err("Pick what at least one channel plays.".to_owned())
                    } else if m.into.is_none() {
                        let taken = names(music::all(present, true), |s| s.name());
                        crate::theme::check_name(&m.name, "tune", taken.iter().map(String::as_str))
                    } else {
                        Ok(())
                    };
                    match crate::theme::dialog_buttons(ui, "Import", ready, &[], Some("Cancel")) {
                        Pressed::Primary => {
                            let name = m.name.trim().to_owned();
                            let into = m.into.clone().zip(merged.map(|(v, _)| v));
                            action = Some(Box::new(move |app: &mut App| {
                                let (p, id, v) = match into {
                                    Some((id, v)) => (app.project().clone(), id, v),
                                    None => {
                                        let (p, id) = music::add_music(app.project(), &name);
                                        let v = crate::midi::music_file(&id, &name, &i);
                                        (p, id, v)
                                    }
                                };
                                let p = music::update(&p, &id, |x| *x = v.clone());
                                app.history.apply(p, None);
                                app.go(View::Music(id));
                            }));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::NewBackground(name, across, down, fill) => {
                    ui.heading("New background");
                    let l = ui.label("Its name:").id;
                    let r = ui.text_edit_singleline(name).labelled_by(l);
                    crate::theme::first_focus(&r);
                    ui.horizontal(|ui| {
                        let la = ui.label("Screens across").id;
                        ui.add(egui::DragValue::new(across).range(1..=assets::MAX_SCREENS.0)).labelled_by(la);
                        let ld = ui.label("down").id;
                        ui.add(egui::DragValue::new(down).range(1..=assets::MAX_SCREENS.1)).labelled_by(ld);
                    });
                    ui.weak(if (*across, *down) == (1, 1) {
                        "200x160 pixels: one screen.".to_owned()
                    } else {
                        format!("{}x{} pixels: the scene scrolls.", *across * 200, *down * 160)
                    });
                    ui.horizontal(|ui| {
                        let l = ui.label("Filled with").id;
                        let mut f = *fill as usize;
                        egui::ComboBox::from_id_salt("new-bg-fill")
                            .selected_text(assets_ui::SHADES[f])
                            .show_ui(ui, |ui| {
                                for (k, n) in assets_ui::SHADES.iter().enumerate() {
                                    ui.selectable_value(&mut f, k, *n);
                                }
                            })
                            .response
                            .labelled_by(l);
                        *fill = f as u8;
                    });
                    let taken = names(assets::all(present, Kind::Background), |a| a.name());
                    let ready = crate::theme::check_name(name, "background", taken.iter().map(String::as_str));
                    match crate::theme::dialog_buttons(ui, "Create", ready, &["Import a picture instead..."], Some("Cancel")) {
                        Pressed::Primary => {
                            let (name, w, h, fill) = (name.trim().to_owned(), *across * 200, *down * 160, *fill);
                            action = Some(Box::new(move |app: &mut App| match assets::new_background(app.project(), &name, w, h, fill) {
                                Ok((p, id)) => {
                                    app.history.apply(p, None);
                                    app.say("A new background: draw on it, then pick it in a scene's inspector.");
                                    app.go(View::Background(id.clone()));
                                    // Ready to draw: the pencil and the darkest shade.
                                    let st = app.background_ui.get_or_insert_with(|| BackgroundUi::new(&id));
                                    st.paint.tool = crate::paint::Tool::Pencil;
                                    st.paint.pen = 3;
                                }
                                Err(e) => app.say_error(e),
                            }));
                        }
                        Pressed::Other(_) => {
                            action = Some(Box::new(|app: &mut App| {
                                app.dialog = None;
                                app.pick_import(Kind::Background);
                            }));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::NewSprite(f) => {
                    // Property rows, as in the inspectors: the labels in a column, the choices
                    // after them, what a choice means under it.
                    use crate::theme::{LABEL_WIDTH, row, segmented};
                    ui.set_width(480.0);
                    ui.heading("New sprite");
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let under = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
                        ui.horizontal(|ui| {
                            ui.add_space(LABEL_WIDTH + ui.spacing().item_spacing.x);
                            ui.vertical(|ui| add(ui));
                        });
                    };
                    let r = row(ui, "Name", |ui| ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(240.0)));
                    crate::theme::first_focus(&r);
                    let labels: Vec<String> = crate::sprites::SIZES.iter().map(|(w, h)| format!("{w}x{h}")).collect();
                    let mut sizes: Vec<(Option<usize>, &str, &str)> = labels.iter().enumerate().map(|(k, l)| (Some(k), l.as_str(), "")).collect();
                    sizes.push((None, "Other", "A size of your own, up to 64 each way"));
                    row(ui, "Size", |ui| {
                        let mut size = f.size;
                        if segmented(ui, &mut size, &sizes) {
                            f.size = size;
                            if let Some(k) = size {
                                (f.w, f.h) = crate::sprites::SIZES[k];
                            }
                        }
                        ui.label("") // (the row's response; segmented's buttons have their own names)
                    });
                    if f.size.is_none() {
                        under(ui, &mut |ui| {
                            ui.horizontal(|ui| {
                                let lw = ui.label("Width").id;
                                ui.add(egui::DragValue::new(&mut f.w).range(1..=crate::sprites::MAX_SIZE)).labelled_by(lw);
                                let lh = ui.label("height").id;
                                ui.add(egui::DragValue::new(&mut f.h).range(1..=crate::sprites::MAX_SIZE)).labelled_by(lh);
                            });
                        });
                    }
                    let kinds: Vec<(crate::sprites::NewKind, &str, &str)> = crate::sprites::KINDS.to_vec();
                    row(ui, "Kind", |ui| {
                        segmented(ui, &mut f.kind, &kinds);
                        ui.label("")
                    });
                    let about = crate::sprites::KINDS.iter().find(|k| k.0 == f.kind).map_or("", |k| k.2);
                    let character = f.kind == crate::sprites::NewKind::Character;
                    under(ui, &mut |ui| {
                        ui.set_max_width(480.0 - LABEL_WIDTH - 16.0);
                        ui.add(egui::Label::new(RichText::new(format!("{}.", capitalise(about))).color(crate::theme::palette(ui).weak)).wrap());
                        if character {
                            ui.checkbox(&mut f.template, "Start from a figure to draw over").on_hover_text("A plain figure in the light shade, walking, in each frame");
                        }
                    });
                    let taken = names(assets::all(present, Kind::Sprite), |a| a.name());
                    let ready = crate::theme::check_name(&f.name, "sprite", taken.iter().map(String::as_str));
                    match crate::theme::dialog_buttons(ui, "Create", ready, &["Import a picture instead..."], Some("Cancel")) {
                        Pressed::Primary => {
                            let mut f = f.clone();
                            f.name = f.name.trim().to_owned();
                            action = Some(Box::new(move |app: &mut App| match crate::sprites::new_sprite(app.project(), &f.name, f.w, f.h, f.kind, f.template) {
                                Ok((p, id)) => {
                                    app.history.apply(p, None);
                                    app.say("A new sprite: draw its frames, then give it to an actor or the player.");
                                    app.go(View::Sprite(id.clone()));
                                    // Ready to draw the first frame: the pencil and the darkest shade.
                                    let st = app.sprite_ui.get_or_insert_with(|| SpriteUi::new(&id));
                                    st.paint.on = true;
                                    st.paint.tool = crate::paint::Tool::Pencil;
                                    st.paint.pen = 3;
                                }
                                Err(e) => app.say_error(e),
                            }));
                        }
                        Pressed::Other(_) => {
                            action = Some(Box::new(|app: &mut App| {
                                app.dialog = None;
                                app.pick_import(Kind::Sprite);
                            }));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::LibraryVars(add) => {
                    ui.set_width(380.0);
                    ui.heading(format!("Add {}", add.name));
                    ui.label("It uses these. Use your game's own, or make new ones:");
                    ui.add_space(crate::theme::space::S);
                    egui::Grid::new("library-vars").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for (i, row) in add.rows.iter_mut().enumerate() {
                            let what = match row.kind.as_str() {
                                "flag" => "flag",
                                "constant" => "constant",
                                _ => "number",
                            };
                            ui.label(format!("{} ({what})", row.name));
                            let shown = |c: &crate::library::Choice| match c {
                                crate::library::Choice::New => format!("Make new: {}", row.name),
                                crate::library::Choice::Use(id) => format!("Use {}", row.options.iter().find(|(o, _)| o == id).map_or(id.as_str(), |(_, n)| n.as_str())),
                            };
                            let r = egui::ComboBox::from_id_salt(("library-var", i)).width(200.0).selected_text(shown(&row.choice)).show_ui(ui, |ui| {
                                let new = crate::library::Choice::New;
                                let text = shown(&new);
                                ui.selectable_value(&mut row.choice, new, text);
                                for (id, _) in row.options.clone() {
                                    let c = crate::library::Choice::Use(id);
                                    let text = shown(&c);
                                    ui.selectable_value(&mut row.choice, c, text);
                                }
                            });
                            let label = format!("{} becomes", row.name);
                            r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
                            ui.end_row();
                        }
                    });
                    match crate::theme::dialog_buttons(ui, "Add", Ok(()), &[], Some("Cancel")) {
                        Pressed::Primary => {
                            let mut mapping = crate::library::Mapping::new();
                            for row in &add.rows {
                                for id in &row.ids {
                                    mapping.insert(id.clone(), row.choice.clone());
                                }
                            }
                            let (key, then) = (add.key.clone(), add.then.clone());
                            action = Some(Box::new(move |app: &mut App| app.finish_library_add(&key, then, &mapping)));
                        }
                        Pressed::Cancel => close = true,
                        _ => {}
                    }
                }
                Dialog::About => {
                    ui.set_width(440.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new((logo.id(), egui::vec2(56.0, 56.0))));
                        ui.vertical(|ui| {
                            ui.heading("GC COMplete Studio");
                            ui.weak(match env!("GC_COMMIT") {
                                "" => format!("Version {}", env!("CARGO_PKG_VERSION")),
                                commit => format!("Version {} ({commit})", env!("CARGO_PKG_VERSION")),
                            });
                        });
                    });
                    ui.add_space(8.0);
                    ui.label("An open toolkit for making Game.com games: an assembler, a cart packer, an engine, and this editor.");
                    ui.add_space(8.0);
                    crate::theme::group_label(ui, "Licences");
                    ui.label("GC COMplete Studio: the MIT licence.");
                    ui.label("Inter, the text font: SIL Open Font License 1.1, The Inter Project Authors.");
                    ui.label("Phosphor, the icons: the MIT licence, Phosphor Icons.");
                    ui.label("Bravura, the music font: SIL Open Font License 1.1, Steinberg Media Technologies.");
                    ui.add_space(8.0);
                    ui.weak("Game.com is a trademark of Tiger Electronics, now owned by Hasbro. This project is not affiliated with, endorsed by or sponsored by either; the name only describes the hardware it targets.");
                    if crate::theme::dialog_buttons(ui, "Close", Ok(()), &[], None) != Pressed::Nothing {
                        close = true;
                    }
                }
                Dialog::Unsaved(pending) => {
                    ui.heading("Unsaved changes");
                    let what = match pending {
                        Pending::Close => "before closing",
                        Pending::Replace(..) | Pending::Home => "first",
                    };
                    let name = &present.name;
                    ui.label(format!("Save the changes to {name} {what}? If you don't, they will be lost."));
                    // Windows' order: Save (the default, Enter), Don't save, Cancel (Escape).
                    match crate::theme::dialog_buttons(ui, "Save", Ok(()), &["Don't save"], Some("Cancel")) {
                        Pressed::Primary => unsaved = Some(true),
                        Pressed::Other(_) => unsaved = Some(false),
                        Pressed::Cancel => close = true,
                        Pressed::Nothing => {}
                    }
                }
                Dialog::Palette(_) | Dialog::Shortcuts => {}
                Dialog::ImportAs(name, data, likely) => {
                    ui.heading(format!("Import {name}"));
                    ui.label("As a sprite (a character or thing that moves), or a background (a scene's picture)?");
                    let other = if *likely == Kind::Sprite { Kind::Background } else { Kind::Sprite };
                    let word = |k: Kind| if k == Kind::Sprite { "Sprite" } else { "Background" };
                    let pick = match crate::theme::dialog_buttons(ui, word(*likely), Ok(()), &[word(other)], Some("Cancel")) {
                        Pressed::Primary => Some(*likely),
                        Pressed::Other(_) => Some(other),
                        Pressed::Cancel => {
                            close = true;
                            None
                        }
                        Pressed::Nothing => None,
                    };
                    if let Some(kind) = pick {
                        let (name, data) = (name.clone(), std::mem::take(data));
                        action = Some(Box::new(move |app: &mut App| app.import(kind, &name, data)));
                    }
                }
                Dialog::WhatsNew => {
                    ui.set_width(460.0);
                    let version = env!("CARGO_PKG_VERSION");
                    ui.heading(format!("What's new in {version}"));
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for line in shell::whats_new(shell::CHANGELOG, version).unwrap_or("Nothing written down for this version.").lines() {
                            let line = line.trim_end();
                            if let Some(h) = line.strip_prefix("### ") {
                                ui.add_space(4.0);
                                crate::theme::group_label(ui, h);
                            } else if let Some(item) = line.strip_prefix("- ") {
                                ui.label(format!("•  {item}"));
                            } else if let Some(more) = line.strip_prefix("  ") {
                                ui.label(format!("    {}", more.trim()));
                            } else if !line.is_empty() {
                                ui.label(line);
                            }
                        }
                    });
                    if crate::theme::dialog_buttons(ui, "Close", Ok(()), &[], None) != Pressed::Nothing {
                        close = true;
                    }
                }
                Dialog::Update(found) => {
                    ui.set_width(420.0);
                    let running = env!("CARGO_PKG_VERSION");
                    match found {
                        crate::update::Found::Newer(r) => {
                            ui.heading(format!("GC COMplete Studio {} is out", r.version));
                            ui.label(format!("You have {running}. Its page has the zip to download and what's new. Unzip it in place of this one: your games and settings are kept."));
                            ui.add_space(crate::theme::space::S);
                            if ui.checkbox(&mut config.check_updates, "Check for updates at start").changed() {
                                config.save();
                            }
                            match crate::theme::dialog_buttons(ui, "Download page", Ok(()), &[], Some("Later")) {
                                Pressed::Primary => {
                                    let url = r.url.clone();
                                    action = Some(Box::new(move |app: &mut App| app.open_release(&url)));
                                }
                                Pressed::Cancel => close = true,
                                _ => {}
                            }
                        }
                        crate::update::Found::Latest => {
                            ui.heading("Up to date");
                            ui.label(format!("GC COMplete Studio {running} is the latest version."));
                            if crate::theme::dialog_buttons(ui, "Close", Ok(()), &[], None) != Pressed::Nothing {
                                close = true;
                            }
                        }
                        crate::update::Found::Failed(e) => {
                            ui.heading("Couldn't check for updates");
                            ui.label(e.as_str());
                            ui.weak("The releases are listed on GitHub too.");
                            match crate::theme::dialog_buttons(ui, "Close", Ok(()), &["Releases page"], None) {
                                Pressed::Other(_) => {
                                    action = Some(Box::new(|app: &mut App| app.open_release(crate::update::RELEASES)));
                                }
                                Pressed::Nothing => {}
                                _ => close = true,
                            }
                        }
                    }
                }
                Dialog::PlaceActor => {
                    ui.set_width(508.0);
                    ui.heading("Place an actor");
                    match &open_scene {
                        Some(name) => ui.label(format!("Click one to put it in {name}, with its sprite and scripts.")),
                        None => ui.label("Open a scene first: an actor is placed in the scene open."),
                    };
                    if !kits.is_empty() {
                        ui.add_space(crate::theme::space::S);
                        crate::theme::group_label(ui, "Ready-made");
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(crate::theme::space::XS, crate::theme::space::XS);
                            for (k, has) in &kits {
                                if ui.allocate_ui(egui::vec2(250.0, 38.0), |ui| crate::scene::kit_row(ui, k, *has)).inner.clicked() {
                                    picked = Some(crate::picker::Action::Kit(k.name.to_owned()));
                                }
                            }
                        });
                    }
                    ui.add_space(crate::theme::space::S);
                    crate::theme::group_label(ui, "From the library");
                    cards.skip = kits.iter().map(|(k, _)| k.name.to_owned()).collect();
                    if let Some(Some(a)) = crate::picker::grid(ui, images, cards, "actors", None) {
                        picked = Some(a);
                    }
                    cards.skip.clear();
                    ui.add_space(crate::theme::space::S);
                    crate::theme::group_label(ui, "Characters from the library");
                    if let Some(Some(a)) = crate::picker::grid(ui, images, cards, "characters", None) {
                        picked = Some(a);
                    }
                    if crate::theme::dialog_buttons(ui, "Close", Ok(()), &[], None) != Pressed::Nothing {
                        close = true;
                    }
                }
                Dialog::Stale(ids) => {
                    ui.set_width(420.0);
                    let names: Vec<String> = ids.iter().filter_map(|id| crate::assets::find(present, Kind::Background, id).map(|a| a.name().to_owned())).collect();
                    ui.heading("Changed in another program");
                    ui.label(format!(
                        "{} drawn in layers, and another program changed the picture made from them.",
                        if names.len() == 1 { format!("{} is", names[0]) } else { format!("{} are", names.join(", ")) }
                    ));
                    ui.label("Keep it as a layer puts the changed picture on top as a layer of its own, so nothing is lost. Use the layers puts back the picture the layers make.");
                    let ids = ids.clone();
                    match crate::theme::dialog_buttons(ui, "Keep it as a layer", Ok(()), &["Use the layers"], None) {
                        Pressed::Primary => action = Some(Box::new(move |app: &mut App| app.settle_stale(&ids, true))),
                        Pressed::Other(_) => action = Some(Box::new(move |app: &mut App| app.settle_stale(&ids, false))),
                        _ => {}
                    }
                }
                Dialog::Recover(f) => {
                    ui.heading("Recovered work");
                    let when = crate::recovery::ago(f.saved_at, crate::recovery::now());
                    let what = match &f.dir {
                        Some(d) => format!("to {} ({})", f.project.name, d.display()),
                        None => format!("to {}, a game that was never saved", f.project.name),
                    };
                    ui.label(format!("The editor closed without saving changes {what}. A copy was kept {when}. Restore it?"));
                    ui.label("Restore puts the changes back (Undo takes them off again); Discard throws the copy away.");
                    // No Cancel: the copy is kept or let go, so Escape does nothing here.
                    match crate::theme::dialog_buttons(ui, "Restore", Ok(()), &["Discard"], None) {
                        Pressed::Primary => recover = Some(true),
                        Pressed::Other(_) => recover = Some(false),
                        _ => {}
                    }
                }
            }
            // The New dialogs, and the Actors' +: the shelf's and the libraries' of that kind.
            let folder = match d {
                Dialog::NewScene(..) => Some("scenes"),
                Dialog::NewScript(_) => Some("scripts"),
                Dialog::NewSound(true, ..) => Some("music"),
                Dialog::NewSound(false, ..) => Some("sounds"),
                Dialog::NewSprite(_) => Some("sprites"),
                Dialog::NewBackground(..) => Some("backgrounds"),
                _ => None,
            };
            if let Some(folder) = folder {
                ui.add_space(crate::theme::space::S);
                ui.separator();
                crate::theme::group_label(ui, "Or start from the library");
                ui.weak("Click one to add a copy to the game and open it.");
                ui.add_space(crate::theme::space::XS);
                match crate::picker::grid(ui, images, cards, folder, playing.as_deref()) {
                    Some(Some(a)) => picked = Some(a),
                    Some(None) => {}
                    None => {
                        ui.weak("Nothing in the libraries yet. Save to My library (right-click one) to keep your own here.");
                    }
                }
            }
        });
        if let Some(a) = picked {
            use crate::picker::Action;
            // Hearing one keeps the dialog open; adding one closes it.
            if !matches!(a, Action::Audition(_) | Action::Stop) {
                self.dialog = None;
            }
            self.picked_in_new(a);
            return;
        }
        if let Some(a) = action {
            // Closed first: the action may open another dialog (New asking about unsaved work).
            self.dialog = None;
            a(self);
        } else if close {
            self.dialog = None;
        } else if let Some(save) = unsaved
            && let Some(Dialog::Unsaved(pending)) = self.dialog.take()
        {
            if save {
                self.save();
                if self.unsaved_work() {
                    return; // not saved (no folder picked, or it failed): nothing else happens
                }
            }
            self.proceed(ui, pending, save);
        } else if let Some(restore) = recover
            && let Some(Dialog::Recover(f)) = self.dialog.take()
        {
            if restore {
                self.restore(*f);
            } else {
                self.discard_recovery(&f);
            }
        }
    }
}

/// The names in use among `things`, for `theme::check_name`.
fn names<T>(things: Vec<T>, name: impl Fn(&T) -> &str) -> Vec<String> {
    things.iter().map(|t| name(t).to_owned()).collect()
}

/// `s` with a capital first letter.
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}
