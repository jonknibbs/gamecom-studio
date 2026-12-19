//! Feedback (phase 14, milestone 4): notices in place of the one-line note (passing ones in
//! the status bar, so they never cover a button; warnings and errors at the bottom right), the status bar (what is going on, the hint for what is
//! under the pointer, the budget meters), the problems panel, and building off the UI thread.

use super::*;
use crate::icons;
use crate::theme::{self, Tone};

/// Seconds a passing notice stays (held while the pointer is on it); one with Undo, longer.
const NOTICE_SECONDS: f64 = 4.0;
const UNDO_SECONDS: f64 = 8.0;
/// The most notices shown at once: the oldest go first.
const MOST_NOTICES: usize = 4;

/// What a notice's button does.
pub(super) enum Act {
    /// Undo, while the project is still as it was just after the change.
    Undo(Project),
    /// Open the folder a file is in (an exported cart).
    ShowInFolder(PathBuf),
    /// Choose the BIOS folder.
    ChooseBios,
}

/// A message. Information and done notices pass (after a few seconds, or
/// with the next change to the game); warnings and errors stay until they are closed.
pub(super) struct Notice {
    text: String,
    tone: Tone,
    act: Option<Act>,
    /// When it was shown, or last pointed at (egui seconds).
    at: f64,
    /// The project when it was first seen: a passing notice goes with the next change.
    seen: Option<Project>,
}

/// A build running on its own thread: the project it is of, and where its result comes.
pub(super) struct Building {
    project: Project,
    result: std::sync::mpsc::Receiver<Result<gc_studio::Build, gc_studio::Failed>>,
}

/// `hint` as it fits in `width`: whole, else its first sentences that fit (cut at ". "),
/// else as it is (the layout cuts it with "…").
fn fitting(ui: &Ui, hint: &str, font: &egui::FontId, width: f32) -> String {
    sentences_that_fit(hint, width, |t| ui.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE).size().x))
}

/// `text` whole if `w` of it is at most `width`, else its first sentences that are.
pub(crate) fn sentences_that_fit(text: &str, width: f32, w: impl Fn(&str) -> f32) -> String {
    if w(text) <= width {
        return text.to_owned();
    }
    let ends: Vec<usize> = text.match_indices(". ").map(|(i, _)| i + 1).collect();
    ends.iter().rev().map(|&e| &text[..e]).find(|t| w(t) <= width).unwrap_or(text).to_owned()
}

impl App {
    /// Show a notice (the same text again replaces the one showing).
    pub(super) fn tell(&mut self, tone: Tone, text: impl Into<String>, act: Option<Act>) {
        let text = text.into();
        self.notices.retain(|n| n.text != text);
        self.notices.push(Notice { text, tone, act, at: self.now, seen: None });
        while self.notices.len() > MOST_NOTICES {
            self.notices.remove(0);
        }
    }

    /// Information that passes.
    pub(super) fn say(&mut self, text: impl Into<String>) {
        self.tell(Tone::Info, text, None);
    }

    /// Something done (saved, exported, imported), which passes.
    pub(super) fn say_done(&mut self, text: impl Into<String>) {
        self.tell(Tone::Done, text, None);
    }

    /// Something that went wrong: it stays until closed.
    pub(super) fn say_error(&mut self, text: impl Into<String>) {
        self.tell(Tone::Error, text, None);
    }

    /// The newest notice's text, or "" (for tests).
    pub fn note(&self) -> &str {
        self.notices.last().map_or("", |n| n.text.as_str())
    }

    /// The notices showing, oldest first, with their tones (for tests).
    pub fn notices(&self) -> Vec<(Tone, &str)> {
        self.notices.iter().map(|n| (n.tone, n.text.as_str())).collect()
    }

    /// The newest notice with Undo, if one shows (for tests).
    pub fn toast_text(&self) -> Option<&str> {
        self.notices.iter().rev().find(|n| matches!(n.act, Some(Act::Undo(_)))).map(|n| n.text.as_str())
    }

    /// Passing notices go after their time, or once the game has changed since they were
    /// first seen (so none describes a game that has moved on); Undo's stays its time.
    pub(super) fn age_notices(&mut self) {
        let present = self.project().clone();
        let now = self.now;
        self.notices.retain_mut(|n| {
            if matches!(n.tone, Tone::Warning | Tone::Error) {
                return true;
            }
            let undo = matches!(n.act, Some(Act::Undo(_)));
            let seen = n.seen.get_or_insert_with(|| present.clone());
            let moved_on = !undo && !seen.same(&present);
            !moved_on && now - n.at < if undo { UNDO_SECONDS } else { NOTICE_SECONDS }
        });
    }

    /// The notices, newest at the bottom, over the bottom right of the window.
    pub(super) fn notices_ui(&mut self, ui: &mut Ui) {
        if self.notices.is_empty() {
            return;
        }
        let present = self.project().clone();
        let mut close = None;
        let mut act = None;
        let mut held = vec![];
        let above = if self.home { theme::space::L } else { 26.0 + theme::space::L };
        // Out of the start screen, passing notices are in the status bar (`status_notice`).
        let floats = |n: &Notice| self.home || matches!(n.tone, Tone::Warning | Tone::Error);
        // Each in an area of its own, fitting its text, stacked up from the bottom right.
        let p = theme::palette(ui);
        let mut up = above;
        for (k, n) in self.notices.iter().enumerate().rev().filter(|(_, n)| floats(n)) {
            let (glyph, colour) = match n.tone {
                Tone::Info => (icons::INFO, p.weak),
                Tone::Done => (icons::DONE, p.success),
                Tone::Warning => (icons::WARNING, p.warning),
                Tone::Error => (icons::ERROR, p.danger),
            };
            let shown = egui::Area::new(egui::Id::unique(("notice", &n.text)))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-theme::space::L, -up])
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::icon(glyph).color(colour));
                            ui.scope(|ui| {
                                ui.set_max_width(360.0);
                                ui.add(egui::Label::new(&n.text).wrap());
                            });
                            let button = match &n.act {
                                Some(Act::Undo(u)) if u.same(&present) => Some("Undo"),
                                Some(Act::ShowInFolder(_)) => Some("Show in folder"),
                                Some(Act::ChooseBios) => Some("BIOS..."),
                                _ => None,
                            };
                            if let Some(b) = button
                                && ui.button(b).clicked()
                            {
                                act = Some(k);
                            }
                            if theme::icon_button(ui, icons::CLOSE, "Close the message").clicked() {
                                close = Some(k);
                            }
                        });
                    });
                });
            if shown.response.contains_pointer() {
                held.push(k);
            }
            up += shown.response.rect.height() + theme::space::S;
        }
        for k in held {
            self.notices[k].at = self.now;
        }
        if let Some(k) = act {
            self.act_on(ui, k);
        } else if let Some(k) = close {
            self.notices.remove(k);
        }
        // Wake for the next one to pass.
        let left = self
            .notices
            .iter()
            .filter(|n| matches!(n.tone, Tone::Info | Tone::Done))
            .map(|n| if matches!(n.act, Some(Act::Undo(_))) { UNDO_SECONDS } else { NOTICE_SECONDS } - (self.now - n.at))
            .fold(f64::INFINITY, f64::min);
        if left.is_finite() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.05)));
        }
    }

    /// A notice's button: take it away and do what it says.
    fn act_on(&mut self, ui: &mut Ui, k: usize) {
        {
            let n = self.notices.remove(k);
            match n.act {
                Some(Act::Undo(_)) => self.step(ui, false),
                Some(Act::ShowInFolder(file)) => {
                    if let Some(dir) = file.parent()
                        && let Err(e) = (self.launcher)(&crate::outside::Launch { program: None, file: dir.to_owned() })
                    {
                        self.say_error(format!("Couldn't open the folder: {e}"));
                    }
                }
                Some(Act::ChooseBios) => self.choose_bios(),
                None => {}
            }
        }
    }

    /// The newest passing notice, in the status bar where the hint goes: its icon, its text,
    /// its button and a close button. Held while the pointer is on it. Whether one showed.
    fn status_notice(&mut self, ui: &mut Ui) -> bool {
        let Some(k) = self.notices.iter().rposition(|n| matches!(n.tone, Tone::Info | Tone::Done)) else { return false };
        let p = theme::palette(ui);
        let present = self.project().clone();
        let n = &self.notices[k];
        let (glyph, colour) = if n.tone == Tone::Done { (icons::DONE, p.success) } else { (icons::INFO, p.weak) };
        let button = match &n.act {
            Some(Act::Undo(u)) if u.same(&present) => Some("Undo"),
            Some(Act::ShowInFolder(_)) => Some("Show in folder"),
            Some(Act::ChooseBios) => Some("BIOS..."),
            _ => None,
        };
        let text = n.text.clone();
        let (mut act, mut close) = (false, false);
        // Left to right in the room left: the text (cut to leave room), its button, close.
        let r = ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.label(theme::icon(glyph).color(colour));
            let room = (ui.available_width() - 130.0).max(40.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(RichText::new(&text).size(theme::size::SMALL)).truncate()).on_hover_text(&text);
            });
            if let Some(b) = button
                && ui.small_button(b).clicked()
            {
                act = true;
            }
            if theme::icon_button(ui, icons::CLOSE, "Close the message").clicked() {
                close = true;
            }
        });
        if r.response.contains_pointer() {
            self.notices[k].at = self.now;
        }
        if act {
            self.act_on(ui, k);
        } else if close {
            self.notices.remove(k);
        }
        true
    }

    // -----------------------------------------------------------------------------------
    // Building.

    /// Start building `p` on a thread of its own (one at a time: a change made meanwhile is
    /// built once this one is in).
    pub(super) fn build_in_background(&mut self, ctx: &egui::Context, p: &Project) {
        if self.building.is_some() {
            return;
        }
        let files = p.mem_files();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(gc_studio::build(&files));
            ctx.request_repaint(); // the window takes it on its next frame
        });
        self.building = Some(Building { project: p.clone(), result: rx });
    }

    /// Take the background build's result when it is in.
    pub(super) fn collect_build(&mut self) {
        let Some(b) = &self.building else { return };
        match b.result.try_recv() {
            Ok(r) => {
                let b = self.building.take().unwrap();
                self.took_build(r, &b.project);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.building = None,
        }
    }

    /// A build's result, for the status bar, the meters and the problems panel.
    pub(super) fn took_build(&mut self, b: Result<gc_studio::Build, gc_studio::Failed>, p: &Project) {
        if let Ok(b) = &b {
            self.usage = Some(b.usage);
        }
        self.build = Some(b);
        self.built = Some(p.clone());
    }

    /// Whether a build is under way (for tests).
    pub fn building(&self) -> bool {
        self.building.is_some()
    }

    /// Whether the last build is of the game as it is now, and none is under way (for tests).
    pub fn up_to_date(&self) -> bool {
        self.building.is_none() && self.built.as_ref().is_some_and(|b| b.same(self.project()))
    }

    /// The last build's result: the cart, or what stopped it (for tests).
    pub fn build_result(&self) -> Option<&Result<gc_studio::Build, gc_studio::Failed>> {
        self.build.as_ref()
    }

    /// Whether the problems panel is open (for tests).
    pub fn problems_open(&self) -> bool {
        self.problems_open
    }

    /// The status bar's hint (for tests).
    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// The build stopped: say so, with the problems open.
    pub(super) fn build_stopped(&mut self, what: &str) {
        if let Some(Err(f)) = &self.build {
            let n = f.errors.len();
            self.problems_open = true;
            self.tell(Tone::Error, format!("{} {what}: see the problems below.", model::count(n, "problem stops", "problems stop")), None);
        }
    }

    // -----------------------------------------------------------------------------------
    // The status bar and the problems panel.

    /// The status bar: what is going on (or the problems' count, which opens them), the hint
    /// for what is under the pointer, and how full the cart is.
    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui);
        ui.horizontal_centered(|ui| {
            // What is going on.
            if let Some(c) = &self.console {
                if c.launched() && c.paused {
                    ui.label(theme::icon(icons::PAUSE).color(p.weak));
                    ui.label("Paused");
                } else if c.launched() {
                    ui.label(theme::icon(icons::PLAY).color(p.success));
                    ui.label("Playing");
                } else {
                    theme::spinner(ui);
                    ui.label("Starting the console...");
                }
            } else if self.building.is_some() {
                theme::spinner(ui);
                ui.label("Building...");
            } else {
                let (glyph, colour, text, tip) = match &self.build {
                    Some(Err(f)) => (icons::ERROR, p.danger, model::count(f.errors.len(), "problem", "problems"), "The build stopped: show the problems".to_owned()),
                    Some(Ok(b)) if !b.warnings.is_empty() => (icons::WARNING, p.warning, model::count(b.warnings.len(), "warning", "warnings"), b.summary.clone()),
                    Some(Ok(b)) => (icons::DONE, p.success, "Ready".to_owned(), b.summary.clone()),
                    None => (icons::INFO, p.weak, "Not built yet".to_owned(), String::new()),
                };
                let b = ui.add(egui::Button::new((theme::icon(glyph).color(colour), RichText::new(&text).color(colour))).frame_when_inactive(false));
                let b = theme::hint(b, if self.problems_open { "Hide the problems" } else { "Show the problems and what the build made" });
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
                let b = if tip.is_empty() { b } else { b.on_hover_text(tip) };
                if b.clicked() {
                    self.problems_open = !self.problems_open;
                }
            }
            ui.separator();
            let hint = self.hint.clone();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(u) = &self.usage {
                    // Their percentages too when there's room, so the hint isn't squeezed out.
                    let numbers = ui.available_width() >= 900.0;
                    meters(ui, u, matches!(self.build, Some(Err(_))), numbers);
                }
                // A passing notice, or else the hint.
                if self.status_notice(ui) {
                    return;
                }
                // Painted, not a label: it repeats a name the thing under the pointer has
                // already (its tooltip, its accessible name).
                let rect = ui.available_rect_before_wrap();
                let font = egui::FontId::proportional(theme::size::SMALL);
                let hint = fitting(ui, &hint, &font, rect.width());
                let mut job = egui::text::LayoutJob::simple_singleline(hint, font, p.weak);
                job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
                let galley = ui.painter().layout_job(job);
                let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, p.weak);
            });
        });
    }

    /// The problems panel: what stops the build, each linked to its place, the warnings, and
    /// what the last build made.
    pub(super) fn problems_panel(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui);
        let mut go = None;
        let mut add = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Problems").family(egui::FontFamily::Name(theme::SEMIBOLD.into())));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_button(ui, icons::CLOSE, "Close the problems").clicked() {
                    self.problems_open = false;
                }
            });
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            match &self.build {
                Some(Ok(b)) => {
                    if b.warnings.is_empty() {
                        theme::message(ui, Tone::Done, "No problems.");
                    }
                    for w in &b.warnings {
                        theme::message(ui, Tone::Warning, w.to_string());
                    }
                    ui.label(RichText::new(&b.summary).color(p.weak));
                }
                Some(Err(f)) => {
                    ui.label(RichText::new(format!("{} the build:", model::count(f.errors.len(), "problem stops", "problems stop"))).color(p.danger));
                    for e in &f.errors {
                        // Where it is, for people, with a link there; else the file and message.
                        match crate::events::locate(self.project(), &e.file, &e.message) {
                            Some(l) => {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.label(theme::icon(icons::ERROR).color(p.danger));
                                    ui.add_space(theme::space::XS);
                                    if ui.link(&l.place).on_hover_text("Go there").clicked() {
                                        go = Some(l.clone());
                                    }
                                    ui.colored_label(p.danger, format!(": {}", l.message));
                                });
                            }
                            None => {
                                // A shelved asset is named for people, not by its id.
                                let text = match crate::shelf::named_by(&e.message).and_then(|id| crate::shelf::item(self.project(), id)) {
                                    Some(i) => format!("{}: {} is on the shelf", e.file, i.name),
                                    None => e.to_string(),
                                };
                                theme::message(ui, Tone::Error, text);
                            }
                        }
                        // Something on the shelf in use: its fix adds it to the game.
                        if let Some(id) = crate::shelf::named_by(&e.message) {
                            let name = crate::shelf::item(self.project(), id).map_or(id.to_owned(), |i| i.name);
                            if theme::icon_text(ui, icons::PLUS, &format!("Add {name} to game")).on_hover_text("Take it off the shelf (Undo puts it back)").clicked() {
                                add = Some(id.to_owned());
                            }
                        }
                    }
                    for w in &f.warnings {
                        theme::message(ui, Tone::Warning, w.to_string());
                    }
                }
                None => {
                    ui.label(RichText::new("The game is built a moment after each change.").color(p.weak));
                }
            }
        });
        if let Some(l) = go {
            self.go_to_problem(l);
        }
        if let Some(id) = add {
            self.add_to_game(&id);
        }
    }
}

/// How full each of the cart's limited spaces is, from the last build that worked: small
/// bars, each with its figures and what it counts in its tooltip.
fn meters(ui: &mut Ui, u: &gc_studio::Usage, stale: bool, numbers: bool) {
    let p = theme::palette(ui);
    let kib = |b: usize| format!("{:.1}", b as f64 / 1024.0);
    // The engine is most of Code in every game: the colour warns by the game's own share.
    let game_share = u.code.saturating_sub(u.engine) as f32 / u.code_limit.saturating_sub(u.engine).max(1) as f32;
    let code_hint = format!(
        "The engine and the game's tables (sprites, animations, frames) share 16 KiB. The engine takes {} KiB of it in every game, so a new game starts most of the way along: your game has {} KiB left. Scripts, scenes, music and sounds have banks of their own.",
        kib(u.engine),
        kib(u.code_limit.saturating_sub(u.code)),
    );
    let share = |a: usize, b: usize| a as f32 / b.max(1) as f32;
    let meters = [
        ("Code", share(u.code, u.code_limit), game_share, format!("{} / {} KiB", kib(u.code), kib(u.code_limit)), code_hint),
        (
            "Banks",
            share(u.image_banks, u.image_bank_limit),
            share(u.image_banks, u.image_bank_limit),
            format!("{} / {}", u.image_banks, u.image_bank_limit),
            "The cart's 16 KiB banks: backgrounds and sprite frames (each background takes most of one), sound recordings, and the scripts and scenes (two 8 KiB banks to one).".to_owned(),
        ),
        (
            "Numbers",
            share(u.variables, u.variable_limit),
            share(u.variables, u.variable_limit),
            format!("{} / {}", u.variables, u.variable_limit),
            "Number variables: the game's, plus the most any one scene has.".to_owned(),
        ),
        ("Flags", share(u.flags, u.flag_limit), share(u.flags, u.flag_limit), format!("{} / {}", u.flags, u.flag_limit), "On/off variables.".to_owned()),
        (
            "Save data",
            share(u.save_bits, u.save_bit_limit),
            share(u.save_bits, u.save_bit_limit),
            format!("{} / {} bits", u.save_bits, u.save_bit_limit),
            "The variables ticked \"saved\": a flag takes 1 bit, a number 16, or fewer with a range.".to_owned(),
        ),
    ];
    // Right to left: the last meter first.
    for (name, full, warn, text, about) in meters.into_iter().rev() {
        let colour = if warn >= 0.9 {
            p.danger
        } else if warn >= 0.75 {
            p.warning
        } else {
            p.selection
        };
        let tip = format!("{name}: {text}{}\n\n{about}", if stale { " (from the last build that worked)" } else { "" });
        // How full, as a number too (right to left: it comes after the bar).
        if numbers {
            let pct = ui.label(RichText::new(format!("{}%", (full * 100.0).round() as i32)).color(p.weak).size(theme::size::SMALL));
            theme::hint(pct.on_hover_text(&tip), &format!("{name}: {text}"));
        }
        let bar = ui.add(egui::ProgressBar::new(full).fill(colour).desired_width(56.0).desired_height(8.0).corner_radius(4.0));
        let l = ui.label(RichText::new(name).color(p.weak).size(theme::size::SMALL));
        let bar = bar.labelled_by(l.id);
        theme::hint(bar.on_hover_text(&tip), &format!("{name}: {text}"));
        theme::hint(l.on_hover_text(&tip), &format!("{name}: {text}"));
        ui.add_space(theme::space::S);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_hint_keeps_the_whole_sentences_that_fit() {
        let w = |t: &str| t.len() as f32;
        let hint = "Drag a rectangle. Something happens. For a door, pick where.";
        assert_eq!(super::sentences_that_fit(hint, 100.0, w), hint);
        assert_eq!(super::sentences_that_fit(hint, 40.0, w), "Drag a rectangle. Something happens.");
        assert_eq!(super::sentences_that_fit(hint, 20.0, w), "Drag a rectangle.");
        assert_eq!(super::sentences_that_fit(hint, 5.0, w), hint, "none fits: the layout cuts it");
    }
}
