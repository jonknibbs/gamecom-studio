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

    /// Say what the last changes brought off the shelf by naming it: scenes first, a name
    /// once (a scene and its background are often called the same).
    pub(super) fn tell_unshelved(&mut self) {
        let ids = std::mem::take(&mut self.history.unshelved);
        let mut items: Vec<crate::shelf::Item> = ids.iter().filter(|id| !crate::shelf::on_shelf(self.project(), id)).filter_map(|id| crate::shelf::item(self.project(), id)).collect();
        items.sort_by_key(|i| i.folder != "scenes");
        let mut names: Vec<String> = vec![];
        for i in items {
            if !names.contains(&i.name) {
                names.push(i.name);
            }
        }
        match names.as_slice() {
            [] => {}
            [one] => self.say(format!("{one} came off the shelf: it's in the game now.")),
            [first, rest @ ..] => self.say(format!("{first} and {} came off the shelf: they're in the game now.", crate::model::count(rest.len(), "other", "others"))),
        }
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
        self.library_add(id, LibThen::Shelf);
    }

    /// Add the library's asset `id` to the game, one undo step; a sprite with `scene` is
    /// placed there too as an actor, on free floor near the middle, and the scene opened
    /// with it chosen. An actor is placed in `scene`, else the scene open (or last open). A
    /// scene template is opened once added.
    pub fn add_from_library(&mut self, id: &str, scene: Option<String>) {
        let Some(a) = crate::library::asset(id) else { return };
        let then = match (a.kind.as_str(), scene) {
            ("actor", scene) => match scene.or_else(|| self.scene_ui.as_ref().map(|s| s.scene.clone())).filter(|s| model::scene_by_id(self.project(), s).is_some()) {
                Some(s) => LibThen::Place(s),
                None => return self.say_error(format!("Open a scene first: {} is placed in it.", a.name)),
            },
            ("sprite", Some(s)) => LibThen::Place(s),
            _ => LibThen::Game,
        };
        self.library_add(id, then);
    }

    /// Add a library asset: at once, or after the variables dialog when it uses any.
    pub(super) fn library_add(&mut self, key: &str, then: LibThen) {
        let Some(a) = crate::library::asset(key) else { return };
        let vars = crate::library::variables_of(key);
        if vars.is_empty() {
            return self.finish_library_add(key, then, &crate::library::Mapping::new());
        }
        let p = self.project();
        let mut rows: Vec<VarRow> = vec![];
        for v in vars {
            if let Some(r) = rows.iter_mut().find(|r| r.name == v.name && r.kind == v.kind) {
                r.ids.push(v.id);
                continue;
            }
            rows.push(VarRow {
                choice: crate::library::default_choice(p, &v),
                options: crate::library::game_vars(p, &v.kind),
                name: v.name,
                kind: v.kind,
                ids: vec![v.id],
            });
        }
        self.dialog = Some(Dialog::LibraryVars(Box::new(LibAdd { key: key.to_owned(), name: a.name, then, rows })));
    }

    /// Add a library asset with its variables matched by `mapping`, one undo step.
    pub fn finish_library_add(&mut self, key: &str, then: LibThen, mapping: &crate::library::Mapping) {
        let Some(a) = crate::library::asset(key) else { return };
        let p = self.project().clone();
        let done = match &then {
            LibThen::Shelf => crate::library::add_to_shelf_mapped(&p, key, mapping),
            LibThen::Place(sc) if a.kind == "actor" => crate::library::place_actor(&p, key, sc, model::free_spot(&p, sc), mapping),
            _ => crate::library::add_mapped(&p, key, mapping),
        };
        let (q, new, notes) = match done {
            Ok(done) => done,
            Err(e) => return self.say_error(format!("Couldn't add {}: {e}", a.name)),
        };
        let notes = notes.iter().map(|n| format!(" {n}")).collect::<String>();
        match then {
            LibThen::Shelf => {
                self.history.apply(q, None);
                self.say(format!("Put {} on the shelf: it costs nothing until it's added to the game.{notes}", a.name));
            }
            LibThen::Place(sc) => {
                let (q, actor) = if a.kind == "actor" {
                    (q, new)
                } else {
                    let (x, y) = model::free_spot(&q, &sc);
                    model::add_actor(&q, &sc, &new, x, y)
                };
                self.history.apply(q, None);
                self.go(View::Scene(sc.clone()));
                if let Some(st) = &mut self.scene_ui {
                    st.sel = Some(scene::Sel::Actor(actor));
                }
                let name = model::scene_by_id(self.project(), &sc).map(|s| s.name().to_owned()).unwrap_or_default();
                self.say(format!("Placed {} in {name}.{notes}", a.name));
            }
            LibThen::Open => {
                self.history.apply(q, None);
                if let Some(v) = self.view_of(&new) {
                    self.go(v);
                }
                self.say(format!("Added {} to the game.{notes}", a.name));
            }
            LibThen::Game => {
                self.history.apply(q, None);
                if a.kind == "scene" {
                    self.go(View::Scene(new));
                }
                self.say(format!("Added {} to the game.{notes}", a.name));
            }
        }
    }

    /// The scene open (or last open), if it's still there.
    fn open_scene_id(&self) -> Option<String> {
        self.scene_ui.as_ref().map(|s| s.scene.clone()).filter(|s| model::scene_by_id(self.project(), s).is_some())
    }

    /// Put a ready-made kit (Place an actor's) in the scene open, one undo step, the actor it
    /// adds selected.
    pub fn place_kit(&mut self, name: &str) {
        let Some(sc) = self.open_scene_id() else { return self.say_error("Open a scene first: an actor is placed in it.") };
        let before: Vec<String> = model::scene_by_id(self.project(), &sc).map(|s| s.scene["actors"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()).unwrap_or_default();
        let q = crate::scene::apply_kit(self.project(), &sc, name);
        self.history.apply(q, None);
        self.select_new_actor(&sc, &before);
        let scene = model::scene_by_id(self.project(), &sc).map(|s| s.name().to_owned()).unwrap_or_default();
        self.say(format!("Placed a {} in {scene}.", name.to_lowercase()));
    }

    /// Put a library character (a sprite's key) in the scene open, saying Hello!, one undo
    /// step: the game's copy of the sprite, or a new one.
    pub fn place_character(&mut self, key: &str) {
        let Some(a) = crate::library::asset(key) else { return };
        let Some(sc) = self.open_scene_id() else { return self.say_error(format!("Open a scene first: {} is placed in it.", a.name)) };
        let p = self.project().clone();
        let (q, sprite, _) = match crate::library::add_mapped(&p, key, &crate::library::Mapping::new()) {
            Ok(done) => done,
            Err(e) => return self.say_error(format!("Couldn't add {}: {e}", a.name)),
        };
        let (x, y) = model::free_spot(&q, &sc);
        let (q, actor) = model::add_actor(&q, &sc, &sprite, x, y);
        let q = model::set_speech(&q, &sc, &actor, "Hello!");
        self.history.apply(q, None);
        self.go(View::Scene(sc.clone()));
        if let Some(st) = &mut self.scene_ui {
            st.sel = Some(scene::Sel::Actor(actor));
        }
        let scene = model::scene_by_id(self.project(), &sc).map(|s| s.name().to_owned()).unwrap_or_default();
        self.say(format!("Placed {} in {scene}: they say Hello! when talked to. Change it in the inspector.", a.name));
    }

    /// Select the actor of `sc` that isn't among `before`, if one is new.
    fn select_new_actor(&mut self, sc: &str, before: &[String]) {
        let new = model::scene_by_id(self.project(), sc).and_then(|s| s.scene["actors"].as_object().and_then(|o| o.keys().find(|k| !before.contains(k)).cloned()));
        self.go(View::Scene(sc.to_owned()));
        if let (Some(st), Some(id)) = (&mut self.scene_ui, new) {
            st.sel = Some(scene::Sel::Actor(id));
        }
    }

    /// Save an actor of a scene to My library, with what it uses.
    pub fn save_actor_to_my_library(&mut self, scene: &str, actor: &str) {
        let name = model::scene_by_id(self.project(), scene).and_then(|s| s.scene["actors"][actor]["name"].as_str().map(str::to_owned)).unwrap_or_else(|| actor.to_owned());
        match crate::mylib::save_actor(self.project(), scene, actor) {
            Ok((q, key)) => {
                self.history.apply(q, None);
                let again = crate::library::asset(&key).is_some_and(|a| a.revision > 1);
                self.say_done(if again { format!("Saved {name} to My library again.") } else { format!("Saved {name} to My library, with its sprite and scripts: place it in any game of yours.") });
            }
            Err(e) => self.say_error(format!("Couldn't save {name} to My library. {e}")),
        }
    }
}
