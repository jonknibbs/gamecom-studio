//! Looking for a newer version (`update.rs`): at start, at most once a day, unless it was
//! turned off; and from Help › Check for updates. A check at start says something only when
//! there's a newer version it hasn't offered before; one asked for always answers. An answer
//! waits for any other dialog to close.

use super::*;
use crate::update::{Check, DAY, Found};

impl App {
    /// Help › Check for updates: ask now, and say what was found.
    pub fn check_for_updates(&mut self, ctx: &egui::Context) {
        if self.update.as_ref().is_some_and(|c| c.manual) {
            return; // one asked for is under way
        }
        let ctx = ctx.clone();
        self.update = Some(Check::start(self.update_fetcher.clone(), true, move || ctx.request_repaint()));
        self.say("Checking for updates...");
    }

    /// Help › Check for updates at start.
    pub fn set_check_updates(&mut self, on: bool) {
        self.config.check_updates = on;
        self.config.save();
    }

    /// Whether a check at start is on (the config).
    pub fn checks_updates(&self) -> bool {
        self.config.check_updates
    }

    /// Each frame: start the check at start when it's due, take a check's answer, and show
    /// an answer once no other dialog is up.
    pub(super) fn updates(&mut self, ctx: &egui::Context) {
        if !self.update_at_start {
            self.update_at_start = true;
            self.check_at_start(ctx, crate::recovery::now());
        }
        if let Some(found) = self.update.as_ref().and_then(Check::poll) {
            let manual = self.update.take().is_some_and(|c| c.manual);
            self.take_update(found, manual);
        }
        if self.update_found.is_some() && self.dialog.is_none() && self.import.is_none() && !self.closing {
            self.dialog = self.update_found.take().map(Dialog::Update);
        }
    }

    /// The check at start, if it's due at `now`: the person's own config (not tests'), the
    /// check on, and a day since the last.
    fn check_at_start(&mut self, ctx: &egui::Context, now: u64) {
        if !self.preferences || !self.config.check_updates || now.saturating_sub(self.config.update_checked) < DAY {
            return;
        }
        self.config.update_checked = now;
        self.config.save();
        let ctx = ctx.clone();
        self.update = Some(Check::start(self.update_fetcher.clone(), false, move || ctx.request_repaint()));
    }

    /// What a check found: one asked for always answers (in the status bar when it's the
    /// latest); one at start only offers a newer version, and that version only once.
    fn take_update(&mut self, found: Found, manual: bool) {
        match &found {
            Found::Latest if manual => {
                self.say(format!("GC COMplete Studio {} is the latest version.", env!("CARGO_PKG_VERSION")));
                return;
            }
            Found::Newer(r) if !manual && self.config.update_offered.as_deref() == Some(r.version.as_str()) => return,
            Found::Newer(r) => {
                self.config.update_offered = Some(r.version.clone());
                self.config.save();
            }
            _ if !manual => return,
            _ => {}
        }
        self.update_found = Some(found);
    }

    /// Open a release's page in the browser.
    pub(super) fn open_release(&mut self, url: &str) {
        let l = crate::outside::Launch { program: None, file: url.into() };
        if let Err(e) = (self.launcher)(&l) {
            self.say_error(format!("Couldn't open the release's page: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::Release;

    fn answer(app: &mut App, ctx: &egui::Context) {
        for _ in 0..400 {
            app.updates(ctx);
            if app.update.is_none() {
                app.updates(ctx); // the answer, into a dialog
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the check never answered");
    }

    fn app_answering(json: &'static str) -> App {
        let mut app = App::new(None);
        app.update_fetcher = std::sync::Arc::new(move || Ok(json.to_owned()));
        app.update_at_start = true; // tests check by hand
        app
    }

    const NEWER: &str = r#"{"tag_name": "v99.0.0", "html_url": "https://github.com/jonknibbs/gc-complete-studio/releases/tag/v99.0.0"}"#;

    #[test]
    fn asked_for_it_answers_whatever_it_finds() {
        let ctx = egui::Context::default();
        let mut app = app_answering(NEWER);
        app.check_for_updates(&ctx);
        answer(&mut app, &ctx);
        assert!(matches!(&app.dialog, Some(Dialog::Update(Found::Newer(r))) if r.version == "99.0.0"));

        let mut app = app_answering(r#"{"tag_name": "v0.0.1"}"#);
        app.check_for_updates(&ctx);
        answer(&mut app, &ctx);
        assert!(app.dialog.is_none(), "the latest: said in the status bar");
        assert!(app.note().contains("is the latest version"), "{}", app.note());

        let mut app = App::new(None);
        app.update_at_start = true;
        app.update_fetcher = std::sync::Arc::new(|| Err("Could not resolve host".into()));
        app.check_for_updates(&ctx);
        answer(&mut app, &ctx);
        assert!(matches!(&app.dialog, Some(Dialog::Update(Found::Failed(e))) if e.contains("resolve")));
    }

    #[test]
    fn the_check_at_start_is_daily_quiet_and_offers_a_version_once() {
        let ctx = egui::Context::default();
        let file = std::env::temp_dir().join(format!("gcstudio-update-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut app = app_answering(NEWER);
        app.use_config(file.clone());
        // Tests' own configs never check (only the binary's).
        app.check_at_start(&ctx, 10 * DAY);
        assert!(app.update.is_none(), "not without the person's config");
        app.preferences = true;
        app.check_at_start(&ctx, 10 * DAY);
        assert!(app.update.is_some());
        answer(&mut app, &ctx);
        assert!(matches!(&app.dialog, Some(Dialog::Update(Found::Newer(_)))), "a newer version is offered");
        let c = Config::read(&file);
        assert_eq!((c.update_checked, c.update_offered.as_deref()), (10 * DAY, Some("99.0.0")));
        // Not again within a day; after it, the same version isn't offered twice.
        app.dialog = None;
        app.check_at_start(&ctx, 10 * DAY + DAY - 1);
        assert!(app.update.is_none(), "once a day");
        app.check_at_start(&ctx, 11 * DAY);
        answer(&mut app, &ctx);
        assert!(app.dialog.is_none(), "offered already");
        // Turned off: no check.
        app.set_check_updates(false);
        app.check_at_start(&ctx, 20 * DAY);
        assert!(app.update.is_none() && !Config::read(&file).check_updates);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_answer_waits_for_another_dialog() {
        let ctx = egui::Context::default();
        let mut app = app_answering(NEWER);
        app.dialog = Some(Dialog::About);
        app.check_for_updates(&ctx);
        answer(&mut app, &ctx);
        assert!(matches!(app.dialog, Some(Dialog::About)));
        app.dialog = None;
        app.updates(&ctx);
        assert!(matches!(&app.dialog, Some(Dialog::Update(Found::Newer(Release { version, .. }))) if version == "99.0.0"));
    }
}
