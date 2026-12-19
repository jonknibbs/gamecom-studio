//! The editor window: projects (new, open, save, undo), the views, Play, Export and build
//! problems.

use std::path::{Path, PathBuf};

use egui::{RichText, TextureOptions, Ui};

use crate::assets::Kind;
use crate::assets_ui::{BackgroundUi, SpriteUi};
use crate::audio::Output;
use crate::config::Config;
use crate::history::History;
use crate::images::Images;
use crate::import_ui::{ImportUi, Outcome, Request, Target};
use crate::music_ui::{MusicUi, PreviewState};
use crate::play::{BiosChoice, Console, KEYS, watch_list};
use crate::preview::Preview;
use crate::project::{Project, changed_paths, read_folder, save_to_folder};
use crate::scene::SceneUi;
use crate::script_ui::ScriptUi;
use crate::world::WorldUi;
use crate::{assets, assets_ui, model, music, music_ui, scene, settings, template, variables, world};

mod arrive;
pub use arrive::{Arrival, arrival, project_dir};
mod commands;
pub use commands::{Ask, AskKind, Asker};
mod dialogs;
mod feedback;
mod library_view;
mod look;
mod panels;
mod shell;
mod sidebar;
mod updates;
pub use shell::ICON_PNG;
mod work;
use panels::live_watch;

#[derive(Clone, PartialEq, Eq)]
enum View {
    Settings,
    World,
    Variables,
    /// The studio's library (phase 23).
    Library,
    Scene(String),
    /// A custom script, by id.
    Script(String),
    Sprite(String),
    Background(String),
    /// Music or a sound effect, by id.
    Music(String),
}

/// The New sprite dialog's choices.
#[derive(Clone)]
pub struct NewSprite {
    pub name: String,
    /// One of `sprites::SIZES`, or None: `w` and `h` as typed.
    pub size: Option<usize>,
    pub w: usize,
    pub h: usize,
    pub kind: crate::sprites::NewKind,
    pub template: bool,
}

impl NewSprite {
    fn new(name: &str) -> Self {
        NewSprite { name: name.to_owned(), size: Some(1), w: 16, h: 16, kind: crate::sprites::NewKind::Character, template: true }
    }
}

enum Dialog {
    NewProject(String, crate::starter::Starter),
    /// The new scene's name and background.
    /// Its name, picture, what it starts as, and (a title card) whether the game starts there.
    NewScene(String, Option<String>, template::Card, bool),
    NewScript(String),
    /// New music (true) or a new sound effect (false), its name, and (an effect) the preset.
    NewSound(bool, String, usize),
    /// Importing a MIDI file: the tracks for each channel, and what changes.
    ImportMidi(Box<MidiImport>),
    /// A new background: its name, its size in screens across and down, and its shade.
    NewBackground(String, usize, usize, u8),
    /// New sprite: its name, size, kind and whether to start from the mannequin.
    NewSprite(NewSprite),
    /// What was asked would lose unsaved work: Save, Don't save or Cancel first.
    Unsaved(Pending),
    /// A recovery copy of unsaved work, found as a project opened: Restore or Discard.
    Recover(Box<crate::recovery::Found>),
    /// About GC COMplete Studio: the version, the licences.
    About,
    /// The command palette (Ctrl+K).
    Palette(Box<commands::Palette>),
    /// The Keyboard shortcuts sheet.
    Shortcuts,
    /// A picture dropped on the window: import it as a sprite or a background (the likelier
    /// first).
    ImportAs(String, Vec<u8>, Kind),
    /// What's new in this version (once after an update; Help).
    WhatsNew,
    /// What a check for a newer version found (`app/updates.rs`).
    Update(crate::update::Found),
    /// Layered backgrounds whose flattened picture another program changed: keep the change
    /// as a layer, or put the layers' picture back.
    Stale(Vec<String>),
    /// The Actors' +: the libraries' actors, to place in the scene open.
    PlaceActor,
    /// A library asset that uses game variables, before it's added: each matched to one of
    /// the game's or made new.
    LibraryVars(Box<LibAdd>),
}

/// Where a library asset goes once its variables are chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibThen {
    Game,
    /// Into the game, and opened (from a New dialog).
    Open,
    Shelf,
    /// Placed in this scene (an actor, or a sprite as an actor).
    Place(String),
}

/// The variables dialog: the asset (its key and name), where it goes, and a row a variable.
pub struct LibAdd {
    key: String,
    name: String,
    then: LibThen,
    rows: Vec<VarRow>,
}

/// One of the asset's variables (by name and kind; the library's ids with them), the
/// choice, and the game's of the same kind to choose from.
struct VarRow {
    name: String,
    kind: String,
    ids: Vec<String>,
    choice: crate::library::Choice,
    options: Vec<(String, String)>,
}

/// What waits on the Unsaved changes dialog.
pub enum Pending {
    /// Open this project (from this folder; None: a new game).
    Replace(Project, Option<PathBuf>),
    /// Close the window.
    Close,
    /// Close the game: the start screen.
    Home,
}

/// A MIDI file being imported: its sources, the pick, the new music's name, the grid and drum
/// map, and the music it goes into (None: new music) and where.
pub struct MidiImport {
    smf: crate::midi::Smf,
    sources: Vec<crate::midi::Source>,
    pick: crate::midi::Pick,
    name: String,
    opts: crate::midi::Options,
    into: Option<String>,
    place: crate::midi::Place,
}

/// What a dialog's button does once the dialog is closed.
type Then = Box<dyn FnOnce(&mut App)>;

pub struct App {
    history: History,
    /// The value last opened or saved (None: never saved).
    saved: Option<Project>,
    /// A game never saved, as it was made: changes since are work to save (None: all of it
    /// is, as for a recovered game).
    base: Option<Project>,
    /// Recovery copies of unsaved work (`recovery.rs`); off unless `enable_recovery` is
    /// called, as the gcstudio binary does, so tests don't write into the user's folders.
    recovery: Option<crate::recovery::Recovery>,
    /// The person chose to close the window (Don't save, or nothing unsaved).
    closing: bool,
    /// The messages at the bottom right (`app/feedback.rs`).
    notices: Vec<feedback::Notice>,
    /// The build running on its own thread, if one is.
    building: Option<feedback::Building>,
    /// Whether the problems panel shows.
    problems_open: bool,
    /// The status bar's hint: what the pointer was on in the last frame.
    hint: String,
    /// The start screen shows: no game is open (an untouched blank one waits behind it).
    home: bool,
    /// The window's title as last sent.
    title: String,
    /// The icon, once loaded as a texture.
    logo: Option<egui::TextureHandle>,
    /// This frame's time (egui seconds).
    now: f64,
    dir: Option<PathBuf>,
    view: View,
    images: Images,
    scene_ui: Option<SceneUi>,
    sprite_ui: Option<SpriteUi>,
    background_ui: Option<BackgroundUi>,
    music_ui: Option<MusicUi>,
    world_ui: WorldUi,
    scripts: ScriptUi,
    library_ui: crate::library_ui::LibraryUi,
    /// The fonts and styles set up (once, on the first frame).
    styled: bool,
    /// The theme and UI size, applied on the next frame when `restyle` is set.
    look: (crate::theme::Choice, f32),
    restyle: bool,
    /// Whether the look is the person's own, loaded from and saved to the config (the
    /// gcstudio binary); tests have the dark theme at 100%, whatever the person chose.
    preferences: bool,
    /// The start screen's pictures of recent games (their start scene), made once each.
    thumbs: std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>,
    build: Option<Result<gc_studio::Build, gc_studio::Failed>>,
    /// The project `build` was made from.
    built: Option<Project>,
    /// The last good build's usage, for the budget bar.
    usage: Option<gc_studio::Usage>,
    /// The project as last seen, and when it changed (seconds): builds wait for a pause.
    seen: Option<(Project, f64)>,
    console: Option<Console>,
    /// Music or a sound effect playing in the editor.
    preview: Option<Preview>,
    /// The speakers, opened the first time something is previewed.
    audio: Option<Result<Output, String>>,
    /// The piano's sound.
    audition: crate::synth::Audition,
    /// The MIDI keyboard that plays the piano.
    midi: crate::midi_in::MidiIn,
    /// Whether sound goes to the speakers (tests turn it off).
    speakers: bool,
    /// Play uses the open BIOS even when dumps are found (tests whose pictures show the BIOS).
    no_dumps: bool,
    /// Play's toolbar: the game's sound off, and lines between the screen's pixels.
    pub play_muted: bool,
    pub play_lcd: bool,
    /// What Play built and runs, for Restart (Play from here's or a sprite's walk, too).
    played: Option<Project>,
    /// Play's sound is queued at the speakers (cleared once Play stops).
    play_sounding: bool,
    screen: Option<egui::TextureHandle>,
    /// Where the game's screen was last drawn, and its scale (for tests).
    pub screen_rect: Option<(egui::Rect, f32)>,
    config: Config,
    /// The pictures on disk as last seen, the thread watching them, and the project it was
    /// last told about.
    stamps: crate::outside::Stamps,
    watch: crate::outside::Watch,
    watching: Option<Project>,
    /// Opens a picture in another program (tests put a recorder here).
    pub launcher: crate::outside::Launcher,
    /// Answers file dialogs: the OS's, or a test's (`commands.rs`).
    pub asker: Asker,
    /// The commands run, for tests.
    ran: Vec<crate::keys::Cmd>,
    /// The views shown lately, the latest first (Ctrl+Tab), and where Ctrl+Tab has got to.
    views: Vec<View>,
    cycling: Option<usize>,
    /// The name field F2 focuses, as the view registered it in the last frame.
    rename: Option<egui::Id>,
    /// The keyboard is moving the focus (Tab): the focus ring shows.
    tabbing: bool,
    /// The sidebar's filter and renaming (`app/sidebar.rs`).
    sidebar: sidebar::Sidebar,
    dialog: Option<Dialog>,
    /// The import window, while it's open.
    import: Option<ImportUi>,
    /// This window's entry among the editor's windows (one window a project).
    instance: Option<crate::instance::Instance>,
    /// What's new waits to be shown (after an update), once no other dialog is up.
    whats_new_due: bool,
    /// The check for a newer version under way, what asks GitHub (tests put a stand-in
    /// here), whether this run has thought about checking at start, and an answer waiting
    /// for another dialog to close (`app/updates.rs`).
    update: Option<crate::update::Check>,
    pub update_fetcher: crate::update::Fetcher,
    update_at_start: bool,
    update_found: Option<crate::update::Found>,
    /// Look for layered backgrounds changed elsewhere (after opening and reloading), once no
    /// dialog is up.
    stale_due: bool,
}

/// What an import says about where the picture went.
const ON_SHELF: &str = "It's on the shelf until something uses it.";

impl App {
    /// Start importing a MIDI file: the dialog to pick its tracks, or why it can't be read.
    pub fn import_midi(&mut self, file: &str, bytes: &[u8]) {
        match crate::midi::read(bytes) {
            Ok(smf) => {
                let sources = crate::midi::sources(&smf);
                if sources.is_empty() {
                    self.say_error(format!("{file} has no notes."));
                    return;
                }
                let pick = crate::midi::default_pick(&sources);
                let stem = file.rsplit_once('.').map_or(file, |s| s.0).to_owned();
                self.dialog = Some(Dialog::ImportMidi(Box::new(MidiImport { smf, sources, pick, name: stem, opts: Default::default(), into: None, place: crate::midi::Place::Replace })));
            }
            Err(e) => self.say_error(format!("Couldn't import {file}: {e}.")),
        }
    }

    pub fn new(open: Option<PathBuf>) -> Self {
        // The defaults: the binary's own config comes with `enable_preferences`, so tests
        // never see (or show in their pictures) the person's Recent list or folders.
        let config = Config::default();
        let blank = template::blank_project("My game");
        let mut app = App {
            history: History::new(blank.clone()),
            saved: None,
            base: Some(blank),
            recovery: None,
            closing: false,
            notices: vec![],
            building: None,
            problems_open: false,
            hint: String::new(),
            home: false,
            title: String::new(),
            logo: None,
            now: 0.0,
            dir: None,
            view: View::World,
            images: Images::default(),
            scene_ui: None,
            sprite_ui: None,
            background_ui: None,
            music_ui: None,
            world_ui: WorldUi::default(),
            scripts: ScriptUi::default(),
            library_ui: Default::default(),
            styled: false,
            look: (crate::theme::Choice::Dark, 1.0),
            restyle: true,
            preferences: false,
            thumbs: Default::default(),
            build: None,
            built: None,
            usage: None,
            seen: None,
            console: None,
            preview: None,
            audio: None,
            audition: Default::default(),
            speakers: true,
            no_dumps: false,
            play_muted: false,
            play_lcd: false,
            played: None,
            play_sounding: false,
            midi: Default::default(),
            screen: None,
            screen_rect: None,
            config,
            stamps: Default::default(),
            watch: Default::default(),
            watching: None,
            launcher: Box::new(crate::outside::launch),
            asker: Box::new(commands::ask_with_rfd),
            ran: vec![],
            views: vec![View::World],
            cycling: None,
            rename: None,
            tabbing: false,
            sidebar: Default::default(),
            dialog: None,
            import: None,
            instance: None,
            whats_new_due: false,
            update: None,
            update_fetcher: crate::update::github(),
            update_at_start: false,
            update_found: None,
            stale_due: false,
        };
        // A folder, or its project.json (Windows' Open with).
        match open.map(|o| project_dir(&o)) {
            Some(dir) => match read_folder(&dir) {
                Ok(p) => app.load(p, Some(dir)),
                Err(e) => {
                    app.say_error(e);
                    app.home = true;
                }
            },
            None => app.home = true,
        }
        app
    }

    pub fn project(&self) -> &Project {
        &self.history.present
    }

    /// The scene the game being played is in: the engine's `cur_scene` (a scene's entry in
    /// its tables, `g_sc_<id>`) looked up in the build's map. None when nothing plays.
    pub fn playing_scene(&self) -> Option<String> {
        let c = self.console.as_ref()?;
        let Some(Ok(b)) = &self.build else { return None };
        let at = b.label("cur_scene")?;
        let word = u16::from_be_bytes([c.sys.peek(at), c.sys.peek(at.wrapping_add(1))]);
        let map: serde_json::Value = serde_json::from_str(&b.map).ok()?;
        let entry = |v: &serde_json::Value| v.as_str().and_then(|s| s.split(':').nth(1)).and_then(|h| u16::from_str_radix(h, 16).ok());
        map["scenes"].as_object()?.iter().find(|(_, v)| entry(v) == Some(word)).map(|(id, _)| id.clone())
    }

    /// What the main area shows: "settings", "world", "variables", "scene:<id>" or
    /// "script:<id>" (for tests).
    pub fn view(&self) -> String {
        match &self.view {
            View::Settings => "settings".into(),
            View::World => "world".into(),
            View::Variables => "variables".into(),
            View::Library => "library".into(),
            View::Scene(id) => format!("scene:{id}"),
            View::Script(id) => format!("script:{id}"),
            View::Sprite(id) => format!("sprite:{id}"),
            View::Background(id) => format!("background:{id}"),
            View::Music(id) => match music::find(self.project(), id) {
                Some(s) if !s.is_music() => format!("sound:{id}"),
                _ => format!("music:{id}"),
            },
        }
    }

    pub fn music_ui(&self) -> Option<&MusicUi> {
        self.music_ui.as_ref()
    }

    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Hear music or a sound effect: its preview cart in the emulator, sent to the speakers.
    pub fn start_preview(&mut self, id: &str, from: usize, to: Option<usize>) {
        self.stop_preview();
        let muted = self.music_ui.as_ref().filter(|m| m.id == id).map_or([false; 3], |m| m.muted());
        match Preview::muted(&self.bios(), self.project(), id, from, to, muted) {
            Ok(pv) => self.play_preview(pv),
            Err(e) => self.say_error(format!("Couldn't preview it: {e}.")),
        }
    }

    /// Start a preview playing, its sound to the speakers.
    pub(crate) fn play_preview(&mut self, pv: Preview) {
        self.console = None;
        if self.speakers && !matches!(&self.audio, Some(Ok(o)) if !o.failed()) {
            self.audio = Some(Output::new());
        }
        match &self.audio {
            Some(Err(e)) => self.tell(crate::theme::Tone::Warning, format!("No sound: {e}."), None),
            Some(Ok(o)) => o.set_prime(None),
            None => {}
        }
        self.preview = Some(pv);
    }

    /// Make sounds without sending them to the speakers, and open no MIDI keyboard (tests).
    pub fn without_speakers(&mut self) {
        self.speakers = false;
        self.audio = None;
        self.midi.off = true; // nor MIDI keyboards: tests send their keys with `midi()`
    }

    /// Use the open BIOS even where dumps are found, so the toolbar and Play look the same on
    /// every machine (tests that compare pictures).
    pub fn without_dumps(&mut self) {
        self.no_dumps = true;
    }

    /// The MIDI keyboard (tests send keys with its `sender()`).
    pub fn midi(&mut self) -> &mut crate::midi_in::MidiIn {
        &mut self.midi
    }

    /// The piano's sound (for tests).
    pub fn audition(&self) -> &crate::synth::Audition {
        &self.audition
    }

    /// Sound the piano's keys pressed and let go (and the notes written, clicked and moved on
    /// the score and in the roll). While Preview plays they sound along with it, so notes can
    /// be played, written and changed as the music goes round.
    fn piano(&mut self, events: Vec<music_ui::PianoEvent>) {
        let along = self.preview.is_some();
        for e in &events {
            if along {
                match e {
                    music_ui::PianoEvent::On { ch, period, wave, levels, .. } => self.audition.synth.note_on(*ch, *period, *wave, levels.clone()),
                    music_ui::PianoEvent::Off { ch } => self.audition.synth.note_off(*ch),
                }
                continue;
            }
            if matches!(e, music_ui::PianoEvent::On { .. }) && self.speakers && !matches!(&self.audio, Some(Ok(o)) if !o.failed()) {
                self.audio = Some(Output::new());
            }
            self.audition.event(e, self.audio.as_ref().and_then(|a| a.as_ref().ok()));
        }
    }

    /// Keep the piano's note going for this frame.
    fn run_audition(&mut self, ui: &Ui) {
        if !self.audition.synth.sounding() || self.preview.is_some() {
            return; // Preview mixes it in
        }
        self.audition.last.clear();
        let dt = ui.input(|i| i.stable_dt) as f64;
        self.audition.fill(self.audio.as_ref().and_then(|a| a.as_ref().ok()), dt);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(10));
    }

    pub fn stop_preview(&mut self) {
        self.preview = None;
        if let Some(Ok(o)) = &self.audio {
            o.clear();
        }
    }

    /// Run the preview for this frame's time.
    fn run_preview(&mut self, ui: &Ui) {
        let Some(pv) = &mut self.preview else { return };
        pv.metronome = self.music_ui.as_ref().is_some_and(|s| s.metronome && s.id == pv.id);
        // Edits (and mutes) are heard as they're made.
        if let Some(st) = self.music_ui.as_ref().filter(|s| s.id == pv.id) {
            let (config, no_dumps) = (&self.config, self.no_dumps);
            pv.update(|| if no_dumps { BiosChoice::Open } else { BiosChoice::find(config.bios_dir.clone()) }, &self.history.present, st.muted());
        }
        let dt = ui.input(|i| i.stable_dt) as f64;
        pv.advance(dt, None);
        self.audition.last.clear();
        self.audition.mix(&mut pv.last);
        if let Some(Ok(o)) = &self.audio {
            o.push(&pv.last);
        }
        ui.ctx().request_repaint();
    }

    pub fn sprite_ui(&self) -> Option<&SpriteUi> {
        self.sprite_ui.as_ref()
    }

    pub fn background_ui(&self) -> Option<&BackgroundUi> {
        self.background_ui.as_ref()
    }

    /// Import a picture as a sprite or background, as if picked in the file dialog: an
    /// Aseprite sprite is added and opened; a PNG or JPEG opens the import window first.
    pub fn import(&mut self, kind: Kind, file: &str, data: Vec<u8>) {
        if kind == Kind::Sprite && assets::is_aseprite(file) {
            let done = assets::import_sprite(self.project(), file, &data, (0, 0), &serde_json::Value::Null);
            self.imported(kind, file, done);
            return;
        }
        match ImportUi::open(kind, Target::New, file, data, Default::default(), None) {
            Ok(w) => self.import = Some(w),
            Err(e) => self.say_error(format!("Couldn't import {file}: {e}")),
        }
    }

    /// The import window, while it's open.
    pub fn import_ui(&self) -> Option<&ImportUi> {
        self.import.as_ref()
    }

    pub fn import_ui_mut(&mut self) -> Option<&mut ImportUi> {
        self.import.as_mut()
    }

    /// Open the import window as a picture's view asked.
    pub fn open_import(&mut self, r: Request) {
        let Some(a) = r.target.asset().and_then(|id| assets::find(self.project(), r.kind, id)) else { return };
        // A layer's own picture and settings; a new layer starts from none.
        let layer = match &r.target {
            Target::AdjustLayer(_, l) | Target::ReplaceLayer(_, l) => crate::layers::list(&a.v).into_iter().find(|x| &x.id == l),
            _ => None,
        };
        let mut settings = match (&r.target, &layer) {
            (Target::Layer(..), _) => Default::default(),
            (_, Some(l)) => match &l.content {
                crate::layers::Content::Picture { import, .. } => import.as_object().cloned().unwrap_or_default(),
                crate::layers::Content::Stamps(_) => return,
            },
            _ => a.v["import"].as_object().cloned().unwrap_or_default(),
        };
        let (file, data, want) = match r.file {
            Some((f, d)) => {
                // A new picture: keep the adjustments and the background's size, not the crop.
                for k in ["crop", "colourOrder"] {
                    settings.remove(k);
                }
                let want = (r.kind == Kind::Background).then(|| model::background_size(self.project(), a.id()));
                (f, d, want)
            }
            None => {
                let src = layer.as_ref().and_then(|l| l.picture()).unwrap_or(a.source()).to_owned();
                let Some(d) = self.project().files.get(&src) else { return };
                (src, d.to_vec(), None)
            }
        };
        match ImportUi::open(r.kind, r.target, &file, data, settings, want) {
            Ok(w) => self.import = Some(w),
            Err(e) => self.say_error(format!("Couldn't open {file}: {e}")),
        }
    }

    fn import_window(&mut self, ui: &mut Ui) {
        let Some(w) = &mut self.import else { return };
        let p = self.history.present.clone();
        let mut done = None;
        egui::Modal::new(egui::Id::unique("import-window")).show(ui.ctx(), |ui| {
            ui.set_width(830.0);
            done = w.show(ui, &p, &mut self.images);
        });
        match done {
            Some(Outcome::Done(np, note, open)) => {
                let kind = w.kind;
                // A picture imported as a layer: that layer is chosen, to draw on.
                if let crate::import_ui::Target::Layer(bg, _) = &w.target
                    && let Some(st) = &mut self.background_ui
                {
                    let ids = |p: &Project| crate::assets::find(p, Kind::Background, bg).map(|a| crate::layers::list(&a.v).into_iter().map(|l| l.id).collect::<Vec<_>>()).unwrap_or_default();
                    let before = ids(&p);
                    st.paint.layer = ids(&np).into_iter().find(|i| !before.contains(i)).or(st.paint.layer.take());
                }
                self.import = None;
                // A new picture lands on the shelf: in the project, not yet in the game.
                let (np, note) = match &open {
                    Some(id) => (crate::shelf::put(&np, std::slice::from_ref(id)), format!("{note} {ON_SHELF}")),
                    None => (np, note),
                };
                self.history.apply(np, None);
                self.say_done(note);
                if let Some(id) = open {
                    self.go(match kind {
                        Kind::Sprite => View::Sprite(id),
                        Kind::Background => View::Background(id),
                    });
                }
            }
            Some(Outcome::Cancel) => self.import = None,
            None => {}
        }
    }

    /// A picture pasted (Ctrl+V with a picture on the clipboard) opens the import window:
    /// as a sprite in a sprite's view, else as a background.
    fn paste_picture(&mut self, ui: &Ui) {
        let pasted = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::PasteImage(img) => Some(img.clone()),
                _ => None,
            })
        });
        let Some(img) = pasted else { return };
        let rgba = gc_studio::image::Rgba { w: img.size[0], h: img.size[1], px: img.pixels.iter().map(|c| c.to_srgba_unmultiplied()).collect() };
        let kind = if matches!(self.view, View::Sprite(_)) { Kind::Sprite } else { Kind::Background };
        self.import(kind, "pasted picture.png", gc_studio::image::encode_rgba(&rgba));
    }

    fn imported(&mut self, kind: Kind, file: &str, done: Result<(Project, String), String>) {
        match done {
            Ok((p, id)) => {
                self.history.apply(crate::shelf::put(&p, std::slice::from_ref(&id)), None);
                self.say_done(format!("Imported {file}. {ON_SHELF}"));
                self.go(match kind {
                    Kind::Sprite => View::Sprite(id),
                    Kind::Background => View::Background(id),
                });
            }
            Err(e) => self.say_error(format!("Couldn't import {file}: {e}")),
        }
    }

    fn pick_import(&mut self, kind: Kind) {
        let (title, exts): (&str, &[&str]) = match kind {
            Kind::Sprite => ("Import a sprite (PNG or Aseprite)", &["png", "aseprite", "ase"]),
            Kind::Background => ("Import a background (a PNG or JPEG)", &["png", "jpg", "jpeg"]),
        };
        match assets_ui::pick_file(title, exts) {
            Some(Ok((name, data))) => self.import(kind, &name, data),
            Some(Err(e)) => self.say_error(e),
            None => {}
        }
    }

    pub fn scene_ui(&self) -> Option<&SceneUi> {
        self.scene_ui.as_ref()
    }

    /// The scene view's state, to select things in it (tests).
    pub fn scene_ui_mut(&mut self) -> Option<&mut SceneUi> {
        self.scene_ui.as_mut()
    }

    /// The scripts' state: the forms open, the clipboard (tests).
    pub fn script_ui(&self) -> &ScriptUi {
        &self.scripts
    }

    pub fn script_ui_mut(&mut self) -> &mut ScriptUi {
        &mut self.scripts
    }

    /// Make `p` the game, as one undo step (tests, and tools that change the project).
    pub fn apply(&mut self, p: Project) {
        self.history.apply(p, None);
    }

    pub fn console(&self) -> Option<&Console> {
        self.console.as_ref()
    }

    /// What the budget bar shows: the last good build's usage.
    pub fn usage(&self) -> Option<&gc_studio::Usage> {
        self.usage.as_ref()
    }

    fn dirty(&self) -> bool {
        match &self.saved {
            None => true,
            Some(s) => !s.same(self.project()) && !changed_paths(s, self.project()).is_empty(),
        }
    }

    /// Whether there is work that closing or replacing the project would lose: changes since
    /// the last save, or a new game changed since it was made.
    pub fn unsaved_work(&self) -> bool {
        match (&self.saved, &self.base) {
            (Some(_), _) => self.dirty(),
            (None, Some(b)) => !b.same(self.project()) && !changed_paths(b, self.project()).is_empty(),
            (None, None) => true,
        }
    }

    /// Replace the project; `dir` is where it lives (None: not saved yet).
    fn load(&mut self, p: Project, dir: Option<PathBuf>) {
        self.saved = dir.as_ref().map(|_| p.clone());
        self.base = Some(p.clone());
        self.stamps = dir.as_ref().map(|d| crate::outside::Stamps::of(d, &p)).unwrap_or_default();
        self.watching = None;
        self.history = History::new(p);
        if let Some(d) = &dir {
            self.config.remember(d, crate::recovery::now());
        }
        self.dir = dir;
        self.home = false;
        if let Some(r) = &mut self.recovery {
            r.reset(self.dir.as_deref());
            if self.dir.is_some() {
                self.offer_recovery(false);
            }
        }
        self.view = View::World;
        self.scene_ui = None;
        self.sprite_ui = None;
        self.background_ui = None;
        self.music_ui = None;
        self.import = None;
        self.scripts = ScriptUi::default();
        self.views = vec![View::World];
        self.sidebar = sidebar::Sidebar::default();
        self.cycling = None;
        self.console = None;
        self.stop_preview();
        self.build = None;
        self.built = None;
        self.usage = None;
        self.building = None;
        self.problems_open = false;
        self.notices.clear();
        self.stale_due = true;
    }

    /// Layered backgrounds whose flattened picture was changed outside: asked about once
    /// no other dialog is up.
    fn stale_check(&mut self) {
        if !self.stale_due || self.dialog.is_some() || self.import.is_some() || self.closing {
            return;
        }
        self.stale_due = false;
        let ids = crate::layers::stale(self.project());
        if !ids.is_empty() {
            self.dialog = Some(Dialog::Stale(ids));
        }
    }

    /// The Stale dialog's answer: each background's changed picture kept as a layer on top
    /// (true) or put back from its layers (false). One undo step.
    pub fn settle_stale(&mut self, ids: &[String], keep: bool) {
        let mut p = self.project().clone();
        for id in ids {
            let r = if keep { crate::layers::keep_source(&p, id).map(|(q, _)| q) } else { crate::layers::use_layers(&p, id) };
            match r {
                Ok(q) => p = q,
                Err(e) => self.say_error(e),
            }
        }
        self.history.apply(p, None);
    }

    /// Load, asking first if there is unsaved work.
    fn replace(&mut self, p: Project, dir: Option<PathBuf>) {
        if self.unsaved_work() {
            self.dialog = Some(Dialog::Unsaved(Pending::Replace(p, dir)));
        } else {
            self.load(p, dir);
        }
    }

    fn open(&mut self) {
        let Some(dir) = self.ask(AskKind::Folder, "Open a project folder", None, None) else { return };
        self.open_dir(&dir);
    }

    /// Save: into the project's folder, or (never saved) a folder the person picks.
    pub fn save(&mut self) {
        match self.dir.clone() {
            Some(d) => self.save_into(d, false),
            None => self.save_as(),
        }
    }

    /// Save a copy in another folder, which the project then lives in.
    pub fn save_as(&mut self) {
        let title = if self.dir.is_some() { "Save the project in another folder" } else { "Save the project in a folder" };
        let Some(chosen) = self.ask(AskKind::Folder, title, None, None) else { return };
        match crate::project::target_folder(&chosen, &self.project().name) {
            Ok(d) => self.save_into(d, true),
            Err(e) => self.say_error(e),
        }
    }

    /// Write the project into `dir`: every file when it is a new folder (`whole`), otherwise
    /// only what changed since the last save.
    pub fn save_into(&mut self, dir: PathBuf, whole: bool) {
        let first = whole || self.dir.is_none();
        match save_to_folder(&dir, self.project(), if first { None } else { self.saved.as_ref() }) {
            Ok(n) => {
                self.say_done(if first { format!("Saved to {}.", dir.display()) } else { format!("Saved {}.", model::count(n, "file", "files")) });
                self.saved = Some(self.project().clone());
                self.stamps = crate::outside::Stamps::of(&dir, self.project());
                self.watching = None;
                self.config.remember(&dir, crate::recovery::now());
                if let Some(r) = &mut self.recovery {
                    // The work is saved: its recovery copy goes, under the old key and the new.
                    crate::recovery::remove(&r.root, &r.key);
                    r.reset(Some(&dir));
                    crate::recovery::remove(&r.root, &r.key);
                }
                self.dir = Some(dir);
            }
            Err(e) => self.say_error(format!("Couldn't save: {e}")),
        }
    }

    /// Build `p` now (Play and Export need the cart at once); a background build of an
    /// older project is dropped.
    fn compile(&mut self, p: &Project) -> Option<Vec<u8>> {
        self.building = None;
        let b = gc_studio::build(&p.mem_files());
        let rom = b.as_ref().ok().map(|b| b.rom.clone());
        self.took_build(b, p);
        rom
    }

    /// Build again once the project has stayed the same for a moment, so the problems and the
    /// budget bar follow the edits. Not while playing: the game's own build stays shown.
    fn build_when_idle(&mut self, ui: &Ui) {
        if self.console.is_some() {
            return;
        }
        let now = ui.input(|i| i.time);
        let p = self.project().clone();
        let changed_at = match &self.seen {
            Some((q, t)) if q.same(&p) => *t,
            _ => {
                self.seen = Some((p.clone(), now));
                now
            }
        };
        if self.built.as_ref().is_some_and(|b| b.same(&p)) {
            return;
        }
        let wait = IDLE_BUILD - (now - changed_at);
        if wait <= 0.0 {
            self.build_in_background(ui.ctx(), &p);
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }

    fn play(&mut self) {
        self.play_project(&self.project().clone());
    }

    /// Play from here: the game from `scene`, the player standing at x, y.
    pub fn play_from(&mut self, scene: &str, x: i64, y: i64) {
        let values = self.scene_ui.as_ref().map(|s| s.start_with.clone()).unwrap_or_default();
        let p = model::with_starting_values(&model::play_from(self.project(), scene, x, y), scene, &values);
        self.play_project(&p);
        if self.console.is_some() {
            let name = model::scene_by_id(self.project(), scene).map(|s| s.name().to_owned()).unwrap_or_default();
            self.say(format!("Playing from {name} at {x}, {y}. Stop goes back to the scene; the game's start is unchanged."));
        }
    }

    /// Walk sprite `id` on the console: its small cart (`walk::cart`), played as Play is.
    pub fn walk_on_console(&mut self, id: &str, over: &crate::walk::Over) {
        match crate::walk::cart(self.project(), id, over) {
            Ok(q) => {
                self.play_project(&q);
                if self.console.is_some() {
                    self.say("Walking the sprite on the console: the arrow keys walk it. Stop goes back to the sprite.");
                }
            }
            Err(e) => self.say_error(format!("Couldn't walk it on the console: {e}")),
        }
    }

    /// Reload the pictures and JSON files another program has saved (the watching thread wakes the window
    /// when one changes). Each reload is a step Undo takes back.
    fn reload_pictures(&mut self, ui: &Ui) {
        self.watch.start(ui.ctx());
        if !self.watching.as_ref().is_some_and(|w| w.same(self.project())) {
            self.watch.set(self.dir.as_deref(), self.project(), &self.stamps);
            self.watching = Some(self.project().clone());
        }
        if !self.watch.take() {
            return;
        }
        let Some(dir) = self.dir.clone() else { return };
        // A JSON file that doesn't read (saved half-done, or broken) is left as it was until
        // it's saved again.
        let (changed, bad): (Vec<_>, Vec<_>) = self
            .stamps
            .changed(&dir, &self.history.present)
            .into_iter()
            .partition(|(k, d)| !k.to_lowercase().ends_with(".json") || serde_json::from_slice::<serde_json::Value>(d).is_ok());
        let bad: Vec<&str> = bad.iter().map(|(k, _)| k.as_str()).collect();
        let bad_note = (!bad.is_empty()).then(|| format!(" Not reloaded: {} (not JSON the editor can read; fix it and save again).", bad.join(", ")));
        if changed.is_empty() {
            if let Some(n) = bad_note {
                self.tell(crate::theme::Tone::Warning, n.trim_start(), None);
            }
            return;
        }
        let was_saved = self.saved.as_ref().is_some_and(|s| s.same(self.project()));
        let mut p = self.project().clone();
        let mut lost = false;
        for (path, data) in &changed {
            lost |= self.saved.as_ref().and_then(|s| s.files.get(path)) != p.files.get(path);
            p = p.with_file(path, Some(data.clone()));
            if let Some(s) = &self.saved
                && !was_saved
            {
                self.saved = Some(s.with_file(path, Some(data.clone())));
            }
        }
        self.history.apply(p, None);
        self.stale_due = true;
        if was_saved {
            self.saved = Some(self.project().clone());
        }
        let names: Vec<&str> = changed.iter().map(|(k, _)| k.as_str()).collect();
        let mut note = format!("Reloaded {}: another program saved it.", names.join(", "));
        if lost {
            note.push_str(" Your unsaved changes to it were replaced: Undo brings them back.");
        }
        match bad_note {
            Some(n) => {
                note.push_str(&n);
                self.tell(crate::theme::Tone::Warning, note, None);
            }
            None => self.say(note),
        }
    }

    /// Use this Aseprite (for tests: it isn't kept in the settings).
    pub fn use_aseprite(&mut self, path: PathBuf) {
        self.config.aseprite = Some(path);
    }

    /// Open a sprite's or background's picture in another program: Aseprite for Aseprite
    /// files, else the system's choice. The project must be saved, the picture too.
    pub fn open_outside(&mut self, kind: crate::assets::Kind, id: &str) {
        self.open_outside_file(kind, id, None);
    }

    /// Opens `file` (None: the asset's source) in another program.
    pub fn open_outside_file(&mut self, kind: crate::assets::Kind, id: &str, file: Option<String>) {
        let Some(a) = crate::assets::find(self.project(), kind, id) else { return };
        let source = file.unwrap_or_else(|| a.v["source"].as_str().unwrap_or("").to_owned());
        let Some(dir) = self.dir.clone() else {
            self.say_error("Save the project first: the picture opens from its folder.");
            return;
        };
        if self.saved.as_ref().and_then(|s| s.files.get(&source)) != self.project().files.get(&source) {
            self.say_error("Save first: the picture has changes that aren't saved yet.");
            return;
        }
        let program = if crate::assets::is_aseprite(&source) {
            match crate::outside::find_aseprite(self.config.aseprite.as_deref()) {
                Some(a) => Some(a),
                None => {
                    let Some(a) = self.ask(AskKind::OpenFile, "Where is Aseprite?", None, None) else {
                        self.say_error("Aseprite wasn't found: choose where it is to open the picture in it.");
                        return;
                    };
                    self.config.aseprite = Some(a.clone());
                    self.config.save();
                    Some(a)
                }
            }
        } else {
            None
        };
        let l = crate::outside::Launch { program, file: dir.join(&source) };
        match (self.launcher)(&l) {
            Ok(()) => self.say(format!("Opened {source}: it reloads here each time it's saved there.")),
            Err(e) => self.say_error(format!("Couldn't open {source}: {e}")),
        }
    }

    fn play_project(&mut self, p: &Project) {
        self.stop_preview();
        let Some(rom) = self.compile(p) else {
            self.build_stopped("Play");
            return;
        };
        match Console::new(&self.bios(), &rom) {
            Ok(mut c) => {
                c.hear();
                self.played = Some(p.clone());
                // The speakers, opened now (not each frame); without them the game plays silent.
                if self.speakers && !matches!(&self.audio, Some(Ok(o)) if !o.failed()) {
                    self.audio = Some(Output::new());
                    if let Some(Err(e)) = &self.audio {
                        self.tell(crate::theme::Tone::Warning, format!("No sound: {e}."), None);
                    }
                }
                self.quiet();
                if let Some(Ok(b)) = &self.build {
                    c.watch = watch_list(&b.map, p);
                    c.playing = crate::play::playing(&b.map);
                    c.trace = crate::play::trace(&b.map);
                }
                self.console = Some(c);
            }
            Err(e) => self.tell(crate::theme::Tone::Error, format!("The emulator couldn't start: {e}. Choose the BIOS folder again."), Some(feedback::Act::ChooseBios)),
        }
    }

    /// Export writes the cart to `build/<cart name>.tgc` in the project folder, as `gcs studio
    /// build` does. A project that hasn't been saved yet asks where to put it.
    pub fn export(&mut self) {
        let Some(rom) = self.compile(&self.project().clone()) else {
            self.build_stopped("the export");
            return;
        };
        let stem: String = self.project().cart_name().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let file = format!("{}.tgc", stem.trim_matches('-'));
        let path = match &self.dir {
            Some(dir) => dir.join("build").join(&file),
            None => {
                let Some(path) = self.ask(AskKind::SaveFile, "Export the cart", Some(file.clone()), Some(("Game.com cart", &["tgc"]))) else {
                    return;
                };
                path
            }
        };
        let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, rom));
        // One kind of separator: the system's.
        let path: std::path::PathBuf = path.components().collect();
        match written {
            Ok(()) => {
                let text = format!("Exported the cart: {}", path.display());
                self.tell(crate::theme::Tone::Done, text, Some(feedback::Act::ShowInFolder(path)));
            }
            Err(e) => self.say_error(format!("Couldn't export: {e}")),
        }
    }

    /// The BIOS Play uses: the user's dumps when they've chosen or we found them, otherwise
    /// the studio's open BIOS.
    pub fn bios(&self) -> BiosChoice {
        if self.no_dumps {
            return BiosChoice::Open;
        }
        BiosChoice::find(self.config.bios_dir.clone())
    }

    fn choose_bios(&mut self) {
        let Some(dir) = self.ask(AskKind::Folder, "The folder with your BIOS dumps", None, None) else { return };
        match gc_core::Bios::find_paths_in_dir(&dir) {
            Ok(_) => {
                self.config.bios_dir = Some(dir);
                self.config.save();
                self.say_done("BIOS found: Play starts games from your console's menu.");
            }
            Err(e) => self.say_error(format!("{e}: the folder needs the 4 KiB internal ROM and the 256 KiB external ROM.")),
        }
    }

    /// Undo or redo; text being typed is dropped so fields show the restored values.
    fn step(&mut self, ui: &Ui, redo: bool) {
        if redo {
            self.history.redo();
        } else {
            self.history.undo();
        }
        self.scripts.edits.clear();
        ui.memory_mut(|m| m.stop_text_input());
    }

    fn go(&mut self, v: View) {
        self.console = None;
        if self.view != v {
            self.stop_preview();
            self.audition = Default::default(); // a held key stops sounding
        }
        if let View::Music(id) = &v
            && self.music_ui.as_ref().is_none_or(|s| &s.id != id)
        {
            // The view of the rows (score, roll or tracker) stays as chosen, and so does the
            // keyboard as a piano, the metronome and Loop.
            let kept = self.music_ui.as_ref().map(|s| (s.view, s.kb_piano, s.kb_octave, s.metronome, s.looping));
            let mut st = MusicUi::new(id);
            if let Some((view, kb, octave, metronome, looping)) = kept {
                (st.view, st.kb_piano, st.kb_octave, st.metronome, st.looping) = (view, kb, octave, metronome, looping);
            }
            self.music_ui = Some(st);
        }
        if let View::Scene(id) = &v
            && self.scene_ui.as_ref().is_none_or(|s| &s.scene != id)
        {
            let keep = self.scene_ui.take().map(|s| s.start_with).unwrap_or_default();
            let mut st = SceneUi::new(id);
            st.start_with = keep;
            self.scene_ui = Some(st);
        }
        if let View::Sprite(id) = &v
            && self.sprite_ui.as_ref().is_none_or(|s| &s.sprite != id)
        {
            self.sprite_ui = Some(SpriteUi::new(id));
        }
        if let View::Background(id) = &v
            && self.background_ui.as_ref().is_none_or(|s| &s.id != id)
        {
            self.background_ui = Some(BackgroundUi::new(id));
        }
        self.note_view(&v);
        self.view = v;
    }

    /// Whether what view `v` shows is (still) in the project.
    fn exists(&self, v: &View) -> bool {
        let p = self.project();
        match v {
            View::Scene(id) => model::scene_by_id(p, id).is_some(),
            View::Script(id) => model::custom_scripts(p).iter().any(|s| s.id() == id),
            View::Sprite(id) => assets::find(p, Kind::Sprite, id).is_some(),
            View::Background(id) => assets::find(p, Kind::Background, id).is_some(),
            View::Music(id) => music::find(p, id).is_some(),
            View::Settings | View::World | View::Variables | View::Library => true,
        }
    }

    /// Opens where a build problem is: its scene or script, what owns the script, the
    /// script's slot and the events it is in.
    fn go_to_problem(&mut self, l: crate::events::Located) {
        if let Some(c) = &l.custom {
            self.go(View::Script(c.clone()));
        } else if let Some(sc) = &l.scene {
            self.go(View::Scene(sc.clone()));
            if let Some(st) = &mut self.scene_ui {
                st.sel = l.owner.as_ref().map(|(kind, id)| match kind.as_str() {
                    "actors" => scene::Sel::Actor(id.clone()),
                    "objects" => scene::Sel::Object(id.clone()),
                    "collectables" => scene::Sel::Collectable(id.clone()),
                    "triggers" => scene::Sel::Trigger(id.clone()),
                    _ => scene::Sel::Touch(id.clone()),
                });
            }
            if let (Some((owner, slot)), Some(path)) = (&l.slot, model::scene_by_id(self.project(), sc).map(|s| s.path)) {
                self.scripts.show_slot(&format!("{path}{owner}"), slot);
            }
        }
        self.scripts.open.extend(l.events.iter().filter(|e| !e.is_empty()).cloned());
        self.scripts.reveal = l.events.last().cloned();
    }

    fn play_view(&mut self, ui: &mut Ui) {
        let dt = ui.input(|i| i.stable_dt) as f64;
        let buttons = if ui.ctx().egui_wants_keyboard_input() {
            0
        } else {
            ui.input(|i| KEYS.iter().filter(|(k, _)| i.key_down(*k)).fold(0, |b, (_, bit)| b | bit))
        };
        let p = self.project().clone();
        let Some(c) = &mut self.console else { return };
        let launched = c.launched();
        let mut act = None;
        egui::Panel::top("play-tools").show(ui, |ui| {
            ui.horizontal(|ui| act = self::play_tools(ui, c, launched, &mut self.play_muted, &mut self.play_lcd));
        });
        match act {
            Some(PlayAct::Restart) => {
                if let Some(q) = self.played.clone() {
                    self.play_project(&q);
                }
            }
            Some(PlayAct::Screenshot) => self.save_screenshot(),
            Some(PlayAct::Step) => c.step(buttons),
            Some(PlayAct::Muted) => self.quiet(),
            None => {}
        }
        // (Restart may have failed to build: then it's the old console, still running.)
        let Some(c) = &mut self.console else { return };
        // The panel before the frame: it turns the script trace on, so a new Play's first
        // frames are traced too (under the open BIOS the game starts in the first frame).
        let watch = egui::Panel::right("live-watch").resizable(true).default_size(crate::panel_sizes::size(ui, "live-watch", 240.0));
        let shown = watch.min_size(180.0).max_size(480.0).show(ui, |ui| live_watch(ui, c, &p));
        crate::panel_sizes::note(ui, "live-watch", 240.0, &shown.response, false);
        c.advance(dt, buttons);
        // The game's sound, to the speakers unless muted (taken either way, so none piles up).
        let sound = c.sound();
        if !sound.is_empty()
            && !self.play_muted
            && let Some(Ok(o)) = &self.audio
        {
            o.push(&sound);
            self.play_sounding = true;
        }
        let image = c.image();
        match &mut self.screen {
            Some(t) => t.set(image, TextureOptions::NEAREST),
            None => self.screen = Some(ui.ctx().load_texture("screen", image, TextureOptions::NEAREST)),
        }
        let launched = c.launched();
        let progress = c.progress();
        let lcd = self.play_lcd;
        ui.vertical_centered(|ui| {
            // A whole number of the screen's own pixels to each of the game's, so every pixel
            // is the same size at any UI size; `scale` is that in points.
            use egui::emath::GuiRounding;
            let ppp = ui.pixels_per_point();
            let fits = ((ui.available_width() / 200.0).min((ui.available_height() - 40.0) / 160.0) * ppp).floor();
            let scale = fits.clamp(1.0, (4.0 * ppp).round()) / ppp;
            let (space, resp) = ui.allocate_exact_size(egui::vec2(200.0 * scale, 160.0 * scale), egui::Sense::drag());
            let rect = egui::Rect::from_min_size(space.min.round_to_pixels(ppp), space.size());
            let tex = self.screen.as_ref().unwrap();
            egui::Image::new((tex.id(), rect.size())).paint_at(ui, rect);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The console's screen (the mouse is the stylus)"));
            if lcd && scale * ppp >= 3.0 {
                lcd_grid(ui.painter(), rect, scale, ppp);
            }
            let resp = egui::Response { rect, ..resp };
            self.screen_rect = Some((rect, scale));
            // The mouse is the stylus.
            if let Some(c) = &mut self.console {
                match resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()) {
                    Some(pos) => {
                        let x = ((pos.x - resp.rect.min.x) / scale).clamp(0.0, 199.0) as u32;
                        let y = ((pos.y - resp.rect.min.y) / scale).clamp(0.0, 159.0) as u32;
                        c.sys.input_mut().set_stylus_pixel(x, y);
                    }
                    None if launched => c.sys.input_mut().stylus = None,
                    None => {}
                }
            }
            if launched {
                ui.weak("Arrows: D-pad, Z: A, X: B, C: C, V: D, Enter: the console's Pause, click: tap");
            } else {
                ui.add(egui::ProgressBar::new(progress).text("Starting the console...").desired_width(200.0 * scale));
            }
        });
        ui.ctx().request_repaint();
    }

    /// Clear Play's sound queued at the speakers.
    fn quiet(&mut self) {
        if let Some(Ok(o)) = &self.audio
            && self.play_sounding
        {
            o.clear();
        }
        self.play_sounding = false;
    }

    /// Save the game's screen as a PNG, where the user says.
    fn save_screenshot(&mut self) {
        let Some(png) = self.console.as_ref().map(Console::screenshot) else { return };
        let stem: String = self.project().cart_name().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let stem = Some(stem.trim_matches('-')).filter(|s| !s.is_empty()).unwrap_or("screenshot");
        let name = format!("{stem}-{}.png", self.console.as_ref().map_or(0, |c| c.frames));
        let Some(path) = self.ask(AskKind::SaveFile, "Save a screenshot", Some(name), Some(("PNG picture", &["png"]))) else { return };
        match std::fs::write(&path, png) {
            Ok(()) => {
                let text = format!("Saved the screenshot: {}", path.display());
                self.tell(crate::theme::Tone::Done, text, Some(feedback::Act::ShowInFolder(path)));
            }
            Err(e) => self.say_error(format!("Couldn't save the screenshot: {e}")),
        }
    }
}

/// What Play's toolbar was asked for, beyond what it changes itself.
enum PlayAct {
    Restart,
    Step,
    Screenshot,
    /// Mute turned on: what's queued at the speakers goes.
    Muted,
}

/// Play's toolbar: pause, a frame at a time, start again, a screenshot, the sound and the LCD
/// grid.
fn play_tools(ui: &mut Ui, c: &mut Console, launched: bool, muted: &mut bool, lcd: &mut bool) -> Option<PlayAct> {
    use crate::theme::{icon_button, icon_button_tip, icon_toggle};
    // The game's keys (Enter is its Pause) mustn't press a button clicked before: none keeps
    // the keyboard.
    let done = |r: egui::Response| {
        if r.has_focus() {
            r.surrender_focus();
        }
        r.clicked()
    };
    let mut act = None;
    let paused = c.paused && launched;
    ui.add_enabled_ui(launched, |ui| {
        // Paused, the button says how to go on.
        let r = if paused {
            icon_toggle(ui, true, crate::icons::PLAY, "Resume", "Resume: play on from this frame")
        } else {
            icon_toggle(ui, false, crate::icons::PAUSE, "Pause", "Pause: hold the game still, to look at it or step it a frame at a time")
        };
        if done(r) {
            c.paused = !paused;
        }
    });
    ui.add_enabled_ui(paused, |ui| {
        if done(icon_button_tip(ui, crate::icons::STEP, "Step a frame", "Step a frame: play one frame and hold still again").on_disabled_hover_text("Step a frame: pause first")) {
            act = Some(PlayAct::Step);
        }
    });
    if done(icon_button_tip(ui, crate::icons::RESTART, "Restart", "Restart: build the game again and start it from the beginning")) {
        act = Some(PlayAct::Restart);
    }
    ui.separator();
    ui.add_enabled_ui(launched, |ui| {
        if done(icon_button(ui, crate::icons::CAMERA, "Save a screenshot")) {
            act = Some(PlayAct::Screenshot);
        }
    });
    if done(icon_toggle(ui, *muted, if *muted { crate::icons::MUTE } else { crate::icons::SPEAKER }, "Mute", if *muted { "Muted: click to hear the game again" } else { "Mute: the game plays without sound" })) {
        *muted = !*muted;
        if *muted {
            act = Some(PlayAct::Muted);
        }
    }
    if done(icon_toggle(ui, *lcd, crate::icons::GRID, "LCD grid", "LCD grid: thin lines between the pixels, as on the console's screen (at 3x and over)")) {
        *lcd = !*lcd;
    }
    if paused {
        ui.separator();
        ui.weak(format!("Paused at frame {}", c.frames));
    }
    act
}

/// Thin dark lines between the screen's pixels, as the console's LCD has: a screen pixel
/// wide, at the left and top of each of the game's (`scale` points each, `ppp` pixels a
/// point).
fn lcd_grid(painter: &egui::Painter, rect: egui::Rect, scale: f32, ppp: f32) {
    let colour = egui::Color32::from_black_alpha(40);
    let line = 1.0 / ppp;
    for x in 1..200 {
        let at = rect.left() + x as f32 * scale;
        painter.rect_filled(egui::Rect::from_x_y_ranges(at..=at + line, rect.y_range()), 0.0, colour);
    }
    for y in 1..160 {
        let at = rect.top() + y as f32 * scale;
        painter.rect_filled(egui::Rect::from_x_y_ranges(rect.x_range(), at..=at + line), 0.0, colour);
    }
}

/// Seconds without an edit before the project is built again.
const IDLE_BUILD: f64 = 0.4;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if !self.styled {
            crate::theme::install(ui.ctx());
            crate::panel_sizes::load(ui.ctx(), &self.config.panels);
            self.styled = true;
        }
        crate::score_ui::add_font(ui.ctx()); // the music font, before any text is laid out
        self.keep_look(ui);
        self.now = ui.input(|i| i.time);
        self.check_close(ui);
        self.rename = crate::keys::take_rename_target(ui.ctx());
        if self.dialog.is_none() && self.import.is_none() {
            self.shortcuts(ui);
            if !self.home {
                self.paste_picture(ui);
            }
        }
        self.drops(ui);
        self.tell_instance();
        self.tell_unshelved();
        self.show_whats_new();
        self.updates(ui.ctx());
        self.age_notices();
        let hint = crate::theme::take_hint(ui.ctx());
        if hint != self.hint {
            self.hint = hint;
            ui.ctx().request_repaint(); // once: the pointer has moved off what set it
        }
        if !self.home {
            self.collect_build();
            self.build_when_idle(ui);
        }
        if self.console.is_none() && self.play_sounding {
            self.quiet(); // Play stopped: not a moment more of its sound
        }
        self.run_preview(ui);
        self.run_audition(ui);
        self.reload_pictures(ui);
        self.stale_check();
        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        self.track_window(ui);
        if self.home {
            egui::CentralPanel::default().show(ui, |ui| self.home_screen(ui));
            self.dialogs(ui);
            self.notices_ui(ui);
            self.keep_title(ui);
            self.focus_ring(ui);
            return;
        }
        egui::Panel::bottom("status").exact_size(26.0).show(ui, |ui| self.status_bar(ui));
        if self.problems_open {
            let problems = egui::Panel::bottom("problems").resizable(true).default_size(crate::panel_sizes::size(ui, "problems", 150.0));
            let shown = problems.min_size(70.0).max_size(400.0).show(ui, |ui| self.problems_panel(ui));
            crate::panel_sizes::note(ui, "problems", 150.0, &shown.response, true);
        }
        let nav = egui::Panel::left("nav").resizable(true).default_size(crate::panel_sizes::size(ui, "nav", 210.0));
        let shown = nav.min_size(160.0).max_size(360.0).show(ui, |ui| self.nav(ui));
        crate::panel_sizes::note(ui, "nav", 210.0, &shown.response, false);
        egui::CentralPanel::default().show(ui, |ui| {
            if self.console.is_some() {
                self.play_view(ui);
                return;
            }
            if !matches!(self.view, View::Music(_)) {
                self.midi.take(); // keys played away from the piano are dropped
            }
            match self.view.clone() {
                View::Settings => settings::show(ui, &mut self.history, &mut self.images, &mut self.scripts),
                View::Variables => variables::show(ui, &mut self.history, &mut self.scripts),
                View::Library => self.library_view(ui),
                View::Script(id) => {
                    if variables::custom(ui, &mut self.history, &mut self.scripts, &id) {
                        self.deleted(&View::Script(id));
                    }
                }
                View::World => match world::show(ui, &mut self.history, &mut self.images, &mut self.world_ui) {
                    Some(world::Action::Open(id)) => self.go(View::Scene(id)),
                    Some(world::Action::NewScene) => {
                        let n = model::scenes(self.project()).len() + 1;
                        self.dialog = Some(Dialog::NewScene(format!("Scene {n}"), None, template::Card::Room, true));
                    }
                    None => {}
                },
                View::Sprite(id) => {
                    let st = self.sprite_ui.get_or_insert_with(|| SpriteUi::new(&id));
                    if assets_ui::sprite(ui, &mut self.history, &mut self.images, st, &mut self.scripts).is_some() {
                        self.deleted(&View::Sprite(id));
                    } else if let Some(r) = st.open_import.take() {
                        self.open_import(r);
                    } else if let Some(path) = st.paint.save_stamp.take() {
                        self.save_stamp_to_my_library(&path);
                    } else if let Some(bg) = st.walk_console.take() {
                        self.walk_on_console(&id, &bg);
                    } else if std::mem::take(&mut st.open_outside) {
                        self.open_outside(crate::assets::Kind::Sprite, &id);
                    }
                }
                View::Background(id) => {
                    let st = self.background_ui.get_or_insert_with(|| BackgroundUi::new(&id));
                    if assets_ui::background(ui, &mut self.history, &mut self.images, st).is_some() {
                        self.deleted(&View::Background(id));
                    } else if let Some(r) = st.open_import.take() {
                        self.open_import(r);
                    } else if let Some(path) = st.paint.save_stamp.take() {
                        self.save_stamp_to_my_library(&path);
                    } else if std::mem::take(&mut st.open_outside) {
                        // A layered background opens its chosen layer's picture.
                        let layer = st.paint.layer.clone();
                        let file = crate::assets::find(self.project(), crate::assets::Kind::Background, &id).and_then(|a| {
                            let list = crate::layers::list(&a.v);
                            let l = layer.and_then(|l| list.iter().find(|x| x.id == l).cloned()).or_else(|| list.last().cloned());
                            crate::layers::is_layered(&a.v).then(|| l.and_then(|l| l.picture().map(str::to_owned))).flatten()
                        });
                        self.open_outside_file(crate::assets::Kind::Background, &id, file);
                    }
                }
                View::Music(id) => {
                    let state = match &self.preview {
                        Some(pv) if pv.id == id && pv.progress() < 1.0 => PreviewState::Starting(pv.progress()),
                        Some(pv) if pv.id == id => PreviewState::Playing(pv.row()),
                        _ => PreviewState::Off,
                    };
                    let st = self.music_ui.get_or_insert_with(|| MusicUi::new(&id));
                    let shown = music_ui::show(ui, &mut self.history, st, state, &mut self.midi);
                    let keys = std::mem::take(&mut st.piano);
                    self.piano(keys);
                    match shown {
                        Some(music_ui::Action::Preview(from, to)) => self.start_preview(&id, from, to),
                        Some(music_ui::Action::Stop) => self.stop_preview(),
                        Some(music_ui::Action::Deleted(_)) => self.deleted(&View::Music(id)),
                        None => {}
                    }
                }
                View::Scene(id) => {
                    let st = self.scene_ui.get_or_insert_with(|| SceneUi::new(&id));
                    let note = scene::show(ui, &mut self.history, &mut self.images, st, &mut self.scripts);
                    let from = st.play_from.take();
                    if let Some((to, object)) = st.follow.take() {
                        self.go(View::Scene(to));
                        if let Some(st) = &mut self.scene_ui {
                            st.sel = Some(scene::Sel::Object(object));
                        }
                        return;
                    }
                    let st = self.scene_ui.as_mut().unwrap();
                    if let Some(actor) = st.save_actor.take() {
                        self.save_actor_to_my_library(&id, &actor);
                    }
                    if note.is_some() {
                        self.deleted(&View::Scene(id));
                    } else if let Some((x, y)) = from {
                        self.play_from(&id, x, y);
                    }
                }
            }
        });
        self.dialogs(ui);
        self.import_window(ui);
        self.notices_ui(ui);
        self.keep_recovery(ui);
        self.keep_title(ui);
        self.focus_ring(ui);
        crate::script_ui::end_drag(ui.ctx());
        // A deleted scene or script (or one gone after undo) sends the view back to the world.
        if !self.exists(&self.view.clone()) {
            self.view = View::World;
            self.stop_preview(); // it may be of what's gone
        }
    }
}
