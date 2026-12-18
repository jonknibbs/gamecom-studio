//! The Library view in the window (`library_ui.rs`): what its buttons do to the game.

use super::*;

impl App {
    /// The Library view, and its Add to game and Add and place.
    pub(super) fn library_view(&mut self, ui: &mut Ui) {
        // A sprite is placed in the scene last open, if it's still there.
        let place = self.scene_ui.as_ref().and_then(|s| model::scene_by_id(self.project(), &s.scene)).map(|s| (s.id().to_owned(), s.name().to_owned()));
        self.library_ui.playing = self.preview.as_ref().map(|pv| pv.id.clone());
        let banks = self.usage.as_ref().map(|u| (u.image_banks, u.image_bank_limit));
        let act = crate::library_ui::show(ui, &mut self.images, &mut self.library_ui, place.as_ref().map(|(i, n)| (i.as_str(), n.as_str())), banks);
        match act {
            Some(crate::library_ui::Action::Add(id)) => self.add_from_library(&id, None),
            Some(crate::library_ui::Action::Place(id)) => self.add_from_library(&id, place.map(|p| p.0)),
            Some(crate::library_ui::Action::Shelve(id)) => self.shelve_from_library(&id),
            Some(crate::library_ui::Action::Audition(key)) => self.audition_library(&key),
            Some(crate::library_ui::Action::Stop) => self.stop_preview(),
            Some(crate::library_ui::Action::ChooseFolder) => self.choose_my_library(),
            Some(crate::library_ui::Action::OpenFolder) => {
                if let Some(dir) = crate::library::my_library_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(e) = (self.launcher)(&crate::outside::Launch { program: None, file: dir }) {
                        self.say_error(format!("Couldn't show the folder: {e}"));
                    }
                }
            }
            None => {}
        }
    }

    /// Take a shelved asset off the shelf into the game (with the shelved assets it uses),
    /// one undo step.
    pub fn add_to_game(&mut self, id: &str) {
        let name = crate::shelf::item(self.project(), id).map_or(id.to_owned(), |i| i.name);
        let q = crate::shelf::add_to_game(self.project(), id);
        self.history.apply(q, None);
        self.say(format!("Added {name} to the game."));
    }

    /// Put an asset of the game on the shelf, one undo step; refused, saying what uses it,
    /// while something does.
    pub fn take_out_of_game(&mut self, id: &str) {
        let name = crate::shelf::item(self.project(), id).map_or(id.to_owned(), |i| i.name);
        match crate::shelf::take_out(self.project(), id) {
            Ok(q) => {
                self.history.apply(q, None);
                self.say(format!("Put {name} on the shelf: its files are kept, and it costs nothing until it's added again."));
            }
            Err(e) => self.say_error(format!("Couldn't take {name} out of the game. {e}")),
        }
    }

    /// Choose My library's folder (kept in the config), and read it.
    pub fn choose_my_library(&mut self) {
        let Some(dir) = self.ask(AskKind::Folder, "My library's folder", None, None) else { return };
        self.use_my_library(dir.clone());
        self.config.library_dir = Some(dir);
        self.config.save();
        self.say_done("My library's folder chosen: its assets are in the Library view and the carousels.");
    }

    /// Make `dir` My library (tests; the config's choice).
    pub fn use_my_library(&mut self, dir: std::path::PathBuf) {
        crate::library::set_my_library(Some(dir));
    }

    /// Save a sprite, background, song or sound to My library, its copy then up to date (one
    /// undo step for the copy's `from`).
    pub fn save_to_my_library(&mut self, id: &str) {
        let name = crate::shelf::item(self.project(), id).map_or(id.to_owned(), |i| i.name);
        match crate::mylib::save(self.project(), id) {
            Ok((q, key)) => {
                self.history.apply(q, None);
                let again = crate::library::asset(&key).is_some_and(|a| a.revision > 1);
                self.say_done(if again { format!("Saved {name} to My library again: games with older copies can update them.") } else { format!("Saved {name} to My library: every game of yours can use it now.") });
            }
            Err(e) => self.say_error(format!("Couldn't save {name} to My library. {e}")),
        }
    }

    /// Save a stamp to My library's stamp set.
    pub fn save_stamp_to_my_library(&mut self, path: &str) {
        match crate::mylib::save_stamp(self.project(), path) {
            Ok(name) => self.say_done(format!("Saved the stamp {name} to My library.")),
            Err(e) => self.say_error(format!("Couldn't save the stamp. {e}")),
        }
    }

    /// Replace a copy with its library's newer revision, one undo step.
    pub fn update_from_library(&mut self, id: &str) {
        let name = crate::shelf::item(self.project(), id).map_or(id.to_owned(), |i| i.name);
        match crate::mylib::update(self.project(), id) {
            Ok(q) => {
                self.history.apply(q, None);
                self.say(format!("Updated {name} from its library."));
            }
            Err(e) => self.say_error(format!("Couldn't update {name}. {e}")),
        }
    }

    /// Hear a library's song or sound before it's added: a copy in a cart of its own, the
    /// project unchanged. The preview is known by the asset's key, for its card's Stop.
    pub fn audition_library(&mut self, key: &str) {
        let (q, id) = match crate::library::add(self.project(), key) {
            Ok(done) => done,
            Err(e) => return self.say_error(format!("Couldn't play it: {e}")),
        };
        self.stop_preview();
        match crate::preview::Preview::muted(&self.bios(), &q, &id, 0, None, [false; 3]) {
            Ok(mut pv) => {
                pv.id = key.to_owned();
                self.play_preview(pv);
            }
            Err(e) => self.say_error(format!("Couldn't play it: {e}.")),
        }
    }

    /// Copy the library's asset `id` into the project on the shelf, one undo step.
    pub fn shelve_from_library(&mut self, id: &str) {
        let Some(a) = crate::library::asset(id) else { return };
        match crate::library::add_to_shelf(self.project(), id) {
            Ok((q, _)) => {
                self.history.apply(q, None);
                self.say(format!("Put {} on the shelf: it costs nothing until it's added to the game.", a.name));
            }
            Err(e) => self.say_error(format!("Couldn't add {}: {e}", a.name)),
        }
    }

    /// Add the library's asset `id` to the game, one undo step; a sprite with `scene` is
    /// placed there too as an actor, in the middle of its first screen, and the scene opened
    /// with it chosen. A scene template is opened once added.
    pub fn add_from_library(&mut self, id: &str, scene: Option<String>) {
        let Some(a) = crate::library::asset(id) else { return };
        let (q, new) = match crate::library::add(self.project(), id) {
            Ok(done) => done,
            Err(e) => {
                self.say_error(format!("Couldn't add {}: {e}", a.name));
                return;
            }
        };
        match scene {
            Some(sc) if a.kind == "sprite" => {
                let (q, actor) = model::add_actor(&q, &sc, &new, 100, 88);
                self.history.apply(q, None);
                self.go(View::Scene(sc.clone()));
                if let Some(st) = &mut self.scene_ui {
                    st.sel = Some(scene::Sel::Actor(actor));
                }
                let name = model::scene_by_id(self.project(), &sc).map(|s| s.name().to_owned()).unwrap_or_default();
                self.say(format!("Placed {} in {name}.", a.name));
            }
            _ => {
                self.history.apply(q, None);
                if a.kind == "scene" {
                    self.go(View::Scene(new));
                }
                self.say(format!("Added {} to the game.", a.name));
            }
        }
    }
}
