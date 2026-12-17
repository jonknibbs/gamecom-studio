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
            None => {}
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
