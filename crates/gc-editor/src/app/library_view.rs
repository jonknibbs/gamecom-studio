//! The Library view in the window (`library_ui.rs`): what its buttons do to the game.

use super::*;

impl App {
    /// The Library view, and its Add to game and Add and place.
    pub(super) fn library_view(&mut self, ui: &mut Ui) {
        // A sprite is placed in the scene last open, if it's still there.
        let place = self.scene_ui.as_ref().and_then(|s| model::scene_by_id(self.project(), &s.scene)).map(|s| (s.id().to_owned(), s.name().to_owned()));
        let banks = self.usage.as_ref().map(|u| (u.image_banks, u.image_bank_limit));
        let act = crate::library_ui::show(ui, &mut self.images, &mut self.library_ui, place.as_ref().map(|(i, n)| (i.as_str(), n.as_str())), banks);
        match act {
            Some(crate::library_ui::Action::Add(id)) => self.add_from_library(&id, None),
            Some(crate::library_ui::Action::Place(id)) => self.add_from_library(&id, place.map(|p| p.0)),
            Some(crate::library_ui::Action::Shelve(id)) => self.shelve_from_library(&id),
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
