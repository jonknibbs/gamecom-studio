//! The Play view's side panels: the live watch and the script trace.

use super::*;

/// The game's variables as they are now in the running game, then the scene playing's and its
/// actors'; a change is written into RAM. Then the script trace.
pub(super) fn live_watch(ui: &mut Ui, c: &mut Console, p: &Project) {
    ui.heading("Variables");
    if c.watch.is_empty() || !c.launched() {
        ui.weak(if c.watch.is_empty() { "The game has no variables." } else { "Shown once the game runs." });
    } else {
        ui.weak("Live: change one to try the game with it.");
        let here = c.scene_playing().map(str::to_owned);
        let game: Vec<_> = c.watch.iter().filter(|w| w.scene.is_none()).cloned().collect();
        let scene: Vec<_> = c.watch.iter().filter(|w| w.scene.is_some() && w.scene == here).cloned().collect();
        egui::ScrollArea::vertical().id_salt("watch-vars").max_height(ui.available_height() * 0.5).show(ui, |ui| {
            if game.is_empty() {
                ui.weak("The game has no variables of its own.");
            }
            watch_grid(ui, c, "watch", &game);
            if let Some(id) = &here {
                let name = crate::model::scene_by_id(p, id).map_or(id.clone(), |s| s.name().to_owned());
                ui.add_space(6.0);
                ui.strong(format!("In {name}"));
                if scene.is_empty() {
                    ui.weak("Its scene and its actors have no variables.");
                }
                watch_grid(ui, c, "watch-scene", &scene);
            }
        });
    }
    // Always here (its open state is kept by where it is), and from the first frame, so a
    // new Play catches the first scene's events.
    ui.separator();
    script_trace(ui, c, p);
}

/// The script trace: each event as it starts, newest first, with where it is; the same event
/// again and again in a row (a loop, Every tick) is one line with a count. On while open.
pub(super) fn script_trace(ui: &mut Ui, c: &mut Console, p: &Project) {
    let Some(t) = &mut c.trace else { return };
    let open = egui::CollapsingHeader::new("Script trace").id_salt("trace").show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.weak("Each event as it starts, newest first.");
            if ui.small_button("Clear").clicked() {
                t.log.clear();
            }
        });
        if t.log.is_empty() {
            ui.weak("Nothing yet.");
        }
        let mut lines: Vec<(&crate::play::Traced, usize)> = vec![];
        for l in t.log.iter().rev() {
            match lines.last_mut() {
                Some((last, n)) if last.thread == l.thread && last.events == l.events => *n += 1,
                _ => lines.push((l, 1)),
            }
        }
        egui::ScrollArea::vertical().id_salt("trace-lines").show(ui, |ui| {
            for (l, n) in lines.into_iter().take(100) {
                let id = trace_pick(p, &l.events);
                let (text, at) = t.text.entry(id.clone()).or_insert_with(|| match model::find_event(p, &id) {
                    Some((e, place, at)) => (crate::events::summary(&e, &crate::expr::Scope::new(p, &place), p), at),
                    None => (id.clone(), String::new()),
                });
                let count = if n > 1 { format!(" ×{n}") } else { String::new() };
                ui.label(format!("{text}{count}")).on_hover_text(format!("{at}\nframe {}, thread {}", l.frame, l.thread + 1));
                ui.weak(format!("   {at}"));
            }
        });
    });
    t.on = open.body_returned.is_some();
}

/// Of the events starting at one address, the one that runs: not a comment, and not a loop
/// (which starts where its first event does).
pub(super) fn trace_pick(p: &Project, ids: &[String]) -> String {
    if ids.len() == 1 {
        return ids[0].clone();
    }
    let kind = |id: &String| model::find_event(p, id).map(|(e, ..)| e["type"].as_str().unwrap_or("").to_owned()).unwrap_or_default();
    ids.iter().find(|id| !matches!(kind(id).as_str(), "comment" | "control.loop")).unwrap_or(&ids[0]).clone()
}

/// Variables to watch: a label (an actor's with its name before) and its value, to change.
pub(super) fn watch_grid(ui: &mut Ui, c: &mut Console, id: &str, list: &[crate::play::Watched]) {
    egui::Grid::new(id).num_columns(2).striped(true).show(ui, |ui| {
        for w in list {
            let v = c.read(w);
            let text = match &w.actor {
                Some(a) => format!("{a}: {}", w.name),
                None => w.name.clone(),
            };
            let l = ui.label(text).id;
            if w.bit.is_some() {
                let mut on = v != 0;
                if ui.checkbox(&mut on, "").labelled_by(l).changed() {
                    c.write(w, on as i32);
                }
            } else {
                let mut n = v;
                if ui.add(egui::DragValue::new(&mut n).range(-32768..=32767)).labelled_by(l).changed() {
                    c.write(w, n);
                }
            }
            ui.end_row();
        }
    });
}
