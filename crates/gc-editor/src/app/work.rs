//! Not losing work (`docs/polish-plan.md` §4): asking before the window closes with unsaved
//! work, recovery copies written while working and offered back, and the toast that undoes a
//! deletion.

use super::*;
use crate::recovery::{self, Latest, Recovery};

impl App {
    /// Keep recovery copies under `root`, written `after` seconds after a change (the
    /// gcstudio binary: `recovery::default_root()` and `recovery::AFTER`), and offer one
    /// found for the project now open.
    pub fn enable_recovery(&mut self, root: PathBuf, after: f64) {
        self.recovery = Some(Recovery::new(root, self.dir.as_deref(), after));
        self.offer_recovery(true);
    }

    /// Whether the person chose to close the window (for tests).
    pub fn closing(&self) -> bool {
        self.closing
    }

    /// Offer the recovery copy of the project open, if there is one; at start, a new game's
    /// too (it has no folder to be opened from).
    pub(super) fn offer_recovery(&mut self, at_start: bool) {
        let Some(r) = &self.recovery else { return };
        if self.dialog.is_some() {
            return;
        }
        let found = recovery::find(&r.root, &r.key).filter(|f| f.dir == r.dir);
        let found = found.or_else(|| if at_start && r.key != "new" { recovery::find(&r.root, "new").filter(|f| f.dir.is_none()) } else { None });
        if let Some(f) = found {
            self.dialog = Some(Dialog::Recover(Box::new(f)));
        }
    }

    /// Restore a recovery copy: a saved project's as an undoable change on top of it, a new
    /// game's in place of the project (asked about first if that has unsaved work).
    pub(super) fn restore(&mut self, f: recovery::Found) {
        let when = recovery::ago(f.saved_at, recovery::now());
        match &f.dir {
            Some(_) => {
                let mut p = f.project;
                p.name = self.project().name.clone();
                self.history.apply(p, None);
            }
            None => {
                self.load(f.project, None);
                self.base = None; // all of it is work to save
            }
        }
        self.note = format!("Restored the unsaved work from {when}. Save to keep it.");
    }

    /// Throw a recovery copy away (Discard on the Recover dialog).
    pub(super) fn discard_recovery(&mut self, f: &recovery::Found) {
        if let Some(r) = &self.recovery {
            recovery::remove(&r.root, &recovery::key(f.dir.as_deref()));
        }
    }

    /// The window's close button: with unsaved work, cancel the close and ask.
    pub(super) fn check_close(&mut self, ui: &Ui) {
        if self.closing || !ui.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.unsaved_work() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.import = None;
            self.dialog = Some(Dialog::Unsaved(Pending::Close));
        } else {
            self.closing = true;
            self.config.save(); // the window's place and size, for next time
        }
    }

    /// Go on with what waited on the Unsaved changes dialog.
    pub(super) fn proceed(&mut self, ui: &Ui, pending: Pending, keep: bool) {
        if !keep && let Some(r) = &mut self.recovery {
            // Don't save: the work is let go, its recovery copy with it.
            recovery::remove(&r.root, &r.key);
            r.written = None;
        }
        match pending {
            Pending::Replace(p, dir) => self.load(p, dir),
            Pending::Close => {
                self.closing = true;
                recovery::set_latest(None);
                self.config.save(); // the window's place and size, for next time
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Pending::Home => self.go_home(),
        }
    }

    /// Keep the recovery copy in step: written once the project has differed from it for a
    /// moment, removed when nothing is left unsaved. Also keeps the latest project for a
    /// crash to write.
    pub(super) fn keep_recovery(&mut self, ui: &Ui) {
        // A copy being offered isn't written over; nor is one let go as the window closes.
        if self.recovery.is_none() || self.closing || matches!(self.dialog, Some(Dialog::Recover(_))) {
            return;
        }
        let unsaved = self.unsaved_work();
        let p = self.project().clone();
        let r = self.recovery.as_mut().unwrap();
        if !unsaved {
            if r.written.take().is_some() {
                recovery::remove(&r.root, &r.key);
            }
            r.since = None;
            recovery::set_latest(None);
            return;
        }
        recovery::set_latest(Some(Latest { root: r.root.clone(), key: r.key.clone(), dir: r.dir.clone(), project: p.clone() }));
        if r.written.as_ref().is_some_and(|w| w.same(&p)) {
            r.since = None;
            return;
        }
        let since = *r.since.get_or_insert(self.now);
        let wait = r.after - (self.now - since);
        if wait > 0.0 {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        match recovery::write(&r.root, &r.key, r.dir.as_deref(), &p, r.written.as_ref()) {
            Ok(()) => r.written = Some(p),
            // Tried again after the next change; a full write then, as the copy may be torn.
            Err(e) => {
                r.written = None;
                self.note = format!("Couldn't keep a recovery copy: {e}");
            }
        }
        r.since = None;
    }

    /// A scene, script, sprite, background, music or sound was deleted (it was `was` in the
    /// project before): say so, with Undo.
    pub(super) fn deleted(&mut self, was: &View) {
        let before = self.history.past.last();
        let named = before.and_then(|p| match was {
            View::Scene(id) => model::scene_by_id(p, id).map(|s| ("scene", s.name().to_owned())),
            View::Script(id) => model::custom_scripts(p).into_iter().find(|s| s.id() == id).map(|s| ("script", s.name().to_owned())),
            View::Sprite(id) => assets::find(p, Kind::Sprite, id).map(|a| ("sprite", a.name().to_owned())),
            View::Background(id) => assets::find(p, Kind::Background, id).map(|a| ("background", a.name().to_owned())),
            View::Music(id) => music::find(p, id).map(|s| (if s.is_music() { "music" } else { "sound" }, s.name().to_owned())),
            _ => None,
        });
        let text = match named {
            Some((kind, name)) => format!("Deleted the {kind} {name}."),
            None => "Deleted.".to_owned(),
        };
        self.note.clear();
        self.toast = Some(Toast { text, undo: Some(self.project().clone()), at: self.now });
        self.go(View::World);
    }

    /// The toast, at the bottom right over the main area, while it lasts.
    pub(super) fn toast(&mut self, ui: &mut Ui) {
        let Some(t) = &self.toast else { return };
        let can_undo = t.undo.as_ref().is_some_and(|u| u.same(self.project()));
        let text = t.text.clone();
        let mut undo = false;
        let mut close = false;
        let shown = egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -72.0])
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(&text);
                        if can_undo && ui.button("Undo").on_hover_text("Ctrl+Z").clicked() {
                            undo = true;
                        }
                        if ui.small_button("×").on_hover_text("Close").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if undo {
            self.step(ui, false);
        }
        let t = self.toast.as_mut().unwrap();
        if shown.response.contains_pointer() {
            t.at = self.now; // held while the pointer is on it
        }
        let left = TOAST_SECONDS - (self.now - t.at);
        if undo || close || left <= 0.0 {
            self.toast = None;
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }

    /// The toast's text, if one shows (for tests).
    pub fn toast_text(&self) -> Option<&str> {
        self.toast.as_ref().map(|t| t.text.as_str())
    }
}
