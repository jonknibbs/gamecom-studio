//! The editor window: projects (new, open, save, undo), the views, Play, Export and build
//! problems.

use std::path::PathBuf;

use egui::{Key, KeyboardShortcut, Modifiers, RichText, TextureOptions, Ui};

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

mod dialogs;
mod look;
mod panels;
mod work;
use panels::{budget_bar, live_watch};

#[derive(Clone, PartialEq, Eq)]
enum View {
    Settings,
    World,
    Variables,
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
    NewProject(String),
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
}

/// What waits on the Unsaved changes dialog.
pub enum Pending {
    /// Open this project (from this folder; None: a new game).
    Replace(Project, Option<PathBuf>),
    /// Close the window.
    Close,
}

/// A message at the bottom right that goes by itself, with Undo for what can be undone.
struct Toast {
    text: String,
    /// The project just after the change: Undo shows while it is still the present.
    undo: Option<Project>,
    /// When it was shown (egui time).
    at: f64,
}

/// Seconds a toast stays (longer while the pointer is on it).
const TOAST_SECONDS: f64 = 8.0;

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
    toast: Option<Toast>,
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
    /// The fonts and styles set up (once, on the first frame).
    styled: bool,
    /// The theme and UI size, applied on the next frame when `restyle` is set.
    look: (crate::theme::Choice, f32),
    restyle: bool,
    /// Whether the look is the person's own, loaded from and saved to the config (the
    /// gcstudio binary); tests have the dark theme at 100%, whatever the person chose.
    preferences: bool,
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
    note: String,
    /// The note and the project when it was first shown: the next change clears it.
    note_at: Option<(String, Project)>,
    /// The cart just exported, while its note shows: "Show in folder" opens its folder.
    exported: Option<std::path::PathBuf>,
    dialog: Option<Dialog>,
    /// The import window, while it's open.
    import: Option<ImportUi>,
}

impl App {
    /// Start importing a MIDI file: the dialog to pick its tracks, or why it can't be read.
    pub fn import_midi(&mut self, file: &str, bytes: &[u8]) {
        match crate::midi::read(bytes) {
            Ok(smf) => {
                let sources = crate::midi::sources(&smf);
                if sources.is_empty() {
                    self.note = format!("{file} has no notes.");
                    return;
                }
                let pick = crate::midi::default_pick(&sources);
                let stem = file.rsplit_once('.').map_or(file, |s| s.0).to_owned();
                self.dialog = Some(Dialog::ImportMidi(Box::new(MidiImport { smf, sources, pick, name: stem, opts: Default::default(), into: None, place: crate::midi::Place::Replace })));
            }
            Err(e) => self.note = format!("Couldn't import {file}: {e}."),
        }
    }

    pub fn new(open: Option<PathBuf>) -> Self {
        let config = Config::load();
        let blank = template::blank_project("My game");
        let mut app = App {
            history: History::new(blank.clone()),
            saved: None,
            base: Some(blank),
            recovery: None,
            closing: false,
            toast: None,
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
            styled: false,
            look: (crate::theme::Choice::Dark, 1.0),
            restyle: true,
            preferences: false,
            build: None,
            built: None,
            usage: None,
            seen: None,
            console: None,
            preview: None,
            audio: None,
            audition: Default::default(),
            speakers: true,
            midi: Default::default(),
            screen: None,
            screen_rect: None,
            config,
            stamps: Default::default(),
            watch: Default::default(),
            watching: None,
            launcher: Box::new(crate::outside::launch),
            note: "A new game: one room and the player. Press Play to try it.".into(),
            note_at: None,
            exported: None,
            dialog: None,
            import: None,
        };
        if let Some(dir) = open.or_else(|| app.config.last_project.clone()) {
            match read_folder(&dir) {
                Ok(p) => app.load(p, Some(dir)),
                Err(e) => app.note = e,
            }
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
            Ok(pv) => {
                self.console = None;
                if self.speakers && !matches!(&self.audio, Some(Ok(o)) if !o.failed()) {
                    self.audio = Some(Output::new());
                }
                match &self.audio {
                    Some(Err(e)) => self.note = format!("No sound: {e}."),
                    Some(Ok(o)) => o.set_prime(None),
                    None => {}
                }
                self.preview = Some(pv);
            }
            Err(e) => self.note = format!("Couldn't preview it: {e}."),
        }
    }

    /// Make sounds without sending them to the speakers, and open no MIDI keyboard (tests).
    pub fn without_speakers(&mut self) {
        self.speakers = false;
        self.audio = None;
        self.midi.off = true; // nor MIDI keyboards: tests send their keys with `midi()`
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
            let config = &self.config;
            pv.update(|| BiosChoice::find(config.bios_dir.clone()), &self.history.present, st.muted());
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
            Err(e) => self.note = format!("Couldn't import {file}: {e}"),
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
        let Some(a) = assets::find(self.project(), r.kind, match &r.target {
            Target::Adjust(id) | Target::Replace(id) => id,
            Target::New => return,
        }) else {
            return;
        };
        let mut settings = a.v["import"].as_object().cloned().unwrap_or_default();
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
                let src = a.source().to_owned();
                let Some(d) = self.project().files.get(&src) else { return };
                (src, d.to_vec(), None)
            }
        };
        match ImportUi::open(r.kind, r.target, &file, data, settings, want) {
            Ok(w) => self.import = Some(w),
            Err(e) => self.note = format!("Couldn't open {file}: {e}"),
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
                self.import = None;
                self.history.apply(np, None);
                self.note = note;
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
                self.history.apply(p, None);
                self.note = format!("Imported {file}.");
                self.go(match kind {
                    Kind::Sprite => View::Sprite(id),
                    Kind::Background => View::Background(id),
                });
            }
            Err(e) => self.note = format!("Couldn't import {file}: {e}"),
        }
    }

    fn pick_import(&mut self, kind: Kind) {
        let (title, exts): (&str, &[&str]) = match kind {
            Kind::Sprite => ("Import a sprite (PNG or Aseprite)", &["png", "aseprite", "ase"]),
            Kind::Background => ("Import a background (a PNG or JPEG)", &["png", "jpg", "jpeg"]),
        };
        match assets_ui::pick_file(title, exts) {
            Some(Ok((name, data))) => self.import(kind, &name, data),
            Some(Err(e)) => self.note = e,
            None => {}
        }
    }

    pub fn scene_ui(&self) -> Option<&SceneUi> {
        self.scene_ui.as_ref()
    }

    pub fn console(&self) -> Option<&Console> {
        self.console.as_ref()
    }

    /// What the budget bar shows: the last good build's usage.
    pub fn usage(&self) -> Option<&gc_studio::Usage> {
        self.usage.as_ref()
    }

    pub fn note(&self) -> &str {
        &self.note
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
            self.config.last_project = Some(d.clone());
            self.config.save();
        }
        self.dir = dir;
        self.toast = None;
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
        self.console = None;
        self.stop_preview();
        self.build = None;
        self.built = None;
        self.usage = None;
        self.note.clear();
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
        let Some(dir) = rfd::FileDialog::new().set_title("Open a project folder").pick_folder() else { return };
        match read_folder(&dir) {
            Ok(p) => self.replace(p, Some(dir)),
            Err(e) => self.note = e,
        }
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
        let Some(chosen) = rfd::FileDialog::new().set_title(title).pick_folder() else { return };
        match crate::project::target_folder(&chosen, &self.project().name) {
            Ok(d) => self.save_into(d, true),
            Err(e) => self.note = e,
        }
    }

    /// Write the project into `dir`: every file when it is a new folder (`whole`), otherwise
    /// only what changed since the last save.
    pub fn save_into(&mut self, dir: PathBuf, whole: bool) {
        let first = whole || self.dir.is_none();
        match save_to_folder(&dir, self.project(), if first { None } else { self.saved.as_ref() }) {
            Ok(n) => {
                self.note = if first { format!("Saved to {}.", dir.display()) } else { format!("Saved {}.", model::count(n, "file", "files")) };
                self.saved = Some(self.project().clone());
                self.stamps = crate::outside::Stamps::of(&dir, self.project());
                self.watching = None;
                self.config.last_project = Some(dir.clone());
                self.config.save();
                if let Some(r) = &mut self.recovery {
                    // The work is saved: its recovery copy goes, under the old key and the new.
                    crate::recovery::remove(&r.root, &r.key);
                    r.reset(Some(&dir));
                    crate::recovery::remove(&r.root, &r.key);
                }
                self.dir = Some(dir);
            }
            Err(e) => self.note = format!("Couldn't save: {e}"),
        }
    }

    fn compile(&mut self, p: &Project) -> Option<Vec<u8>> {
        let b = gc_studio::build(&p.mem_files());
        let rom = b.as_ref().ok().map(|b| b.rom.clone());
        if let Ok(b) = &b {
            self.usage = Some(b.usage);
        }
        self.build = Some(b);
        self.built = Some(p.clone());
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
            self.compile(&p);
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
            self.note = format!("Playing from {name} at {x}, {y}. Stop goes back to the scene; the game's start is unchanged.");
        }
    }

    /// Walk sprite `id` on the console: its small cart (`walk::cart`), played as Play is.
    pub fn walk_on_console(&mut self, id: &str, over: &crate::walk::Over) {
        match crate::walk::cart(self.project(), id, over) {
            Ok(q) => {
                self.play_project(&q);
                if self.console.is_some() {
                    self.note = "Walking the sprite on the console: the arrow keys walk it. Stop goes back to the sprite.".into();
                }
            }
            Err(e) => self.note = format!("Couldn't walk it on the console: {e}"),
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
                self.note = n.trim_start().to_owned();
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
        if was_saved {
            self.saved = Some(self.project().clone());
        }
        let names: Vec<&str> = changed.iter().map(|(k, _)| k.as_str()).collect();
        self.note = format!("Reloaded {}: another program saved it.", names.join(", "));
        if lost {
            self.note.push_str(" Your unsaved changes to it were replaced: Undo brings them back.");
        }
        if let Some(n) = bad_note {
            self.note.push_str(&n);
        }
    }

    /// Use this Aseprite (for tests: it isn't kept in the settings).
    pub fn use_aseprite(&mut self, path: PathBuf) {
        self.config.aseprite = Some(path);
    }

    /// Open a sprite's or background's picture in another program: Aseprite for Aseprite
    /// files, else the system's choice. The project must be saved, the picture too.
    pub fn open_outside(&mut self, kind: crate::assets::Kind, id: &str) {
        let Some(a) = crate::assets::find(self.project(), kind, id) else { return };
        let source = a.v["source"].as_str().unwrap_or("").to_owned();
        let Some(dir) = self.dir.clone() else {
            self.note = "Save the project first: the picture opens from its folder.".into();
            return;
        };
        if self.saved.as_ref().and_then(|s| s.files.get(&source)) != self.project().files.get(&source) {
            self.note = "Save first: the picture has changes that aren't saved yet.".into();
            return;
        }
        let program = if crate::assets::is_aseprite(&source) {
            match crate::outside::find_aseprite(self.config.aseprite.as_deref()) {
                Some(a) => Some(a),
                None => {
                    let Some(a) = rfd::FileDialog::new().set_title("Where is Aseprite?").pick_file() else {
                        self.note = "Aseprite wasn't found: choose where it is to open the picture in it.".into();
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
        self.note = match (self.launcher)(&l) {
            Ok(()) => format!("Opened {source}: it reloads here each time it's saved there."),
            Err(e) => format!("Couldn't open {source}: {e}"),
        };
    }

    fn play_project(&mut self, p: &Project) {
        self.stop_preview();
        let Some(rom) = self.compile(p) else { return };
        match Console::new(&self.bios(), &rom) {
            Ok(mut c) => {
                if let Some(Ok(b)) = &self.build {
                    c.watch = watch_list(&b.map, p);
                    c.playing = crate::play::playing(&b.map);
                    c.trace = crate::play::trace(&b.map);
                }
                self.console = Some(c);
            }
            Err(e) => self.note = format!("The emulator couldn't start: {e}. Choose the BIOS folder again (BIOS...)."),
        }
    }

    /// Export writes the cart to `build/<cart name>.tgc` in the project folder, as `gcs studio
    /// build` does. A project that hasn't been saved yet asks where to put it.
    pub fn export(&mut self) {
        let Some(rom) = self.compile(&self.project().clone()) else { return };
        let stem: String = self.project().cart_name().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let file = format!("{}.tgc", stem.trim_matches('-'));
        let path = match &self.dir {
            Some(dir) => dir.join("build").join(&file),
            None => {
                let Some(path) = rfd::FileDialog::new().set_file_name(&file).add_filter("Game.com cart", &["tgc"]).save_file() else {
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
                self.note = format!("Exported the cart: {}", path.display());
                self.exported = Some(path);
            }
            Err(e) => self.note = format!("Couldn't export: {e}"),
        }
    }

    /// A note stays until the project changes after it was shown (a step done, undone or
    /// reloaded), so it never describes a game that has moved on.
    fn age_note(&mut self) {
        match &self.note_at {
            Some((n, p)) if *n == self.note => {
                if !p.same(self.project()) {
                    self.note.clear();
                    self.note_at = None;
                }
            }
            _ => self.note_at = (!self.note.is_empty()).then(|| (self.note.clone(), self.project().clone())),
        }
        if self.note.is_empty() || !self.note.starts_with("Exported") {
            self.exported = None;
        }
    }

    /// The BIOS Play uses: the user's dumps when they've chosen or we found them, otherwise
    /// the studio's open BIOS.
    pub fn bios(&self) -> BiosChoice {
        BiosChoice::find(self.config.bios_dir.clone())
    }

    fn choose_bios(&mut self) {
        let Some(dir) = rfd::FileDialog::new().set_title("The folder with your BIOS dumps").pick_folder() else { return };
        match gc_core::Bios::find_paths_in_dir(&dir) {
            Ok(_) => {
                self.config.bios_dir = Some(dir);
                self.config.save();
                self.note = "BIOS found: Play starts games from your console's menu.".into();
            }
            Err(e) => self.note = format!("{e}: the folder needs the 4 KiB internal ROM and the 256 KiB external ROM."),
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

    fn shortcuts(&mut self, ui: &mut Ui) {
        let sc = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        if ui.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))) {
            self.step(ui, true);
        }
        if ui.input_mut(|i| i.consume_shortcut(&sc(Key::Z))) {
            self.step(ui, false);
        }
        if ui.input_mut(|i| i.consume_shortcut(&sc(Key::Y))) {
            self.step(ui, true);
        }
        // Shift+S first: Ctrl+S would match it too.
        if ui.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S))) {
            self.save_as();
        }
        if ui.input_mut(|i| i.consume_shortcut(&sc(Key::S))) {
            self.save();
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong("Game.com Studio");
            let title = format!("{}{}", self.project().name, if self.dirty() { " (unsaved)" } else { "" });
            ui.weak(title).on_hover_text(format!("The cart's name is {} (in Game settings).", self.project().cart_name()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.look_menu(ui);
                let (label, tip) = match self.bios() {
                    BiosChoice::Dumps(_) => ("BIOS: yours", "Play uses your console's BIOS dumps. Click to choose another folder."),
                    BiosChoice::Open => (
                        "BIOS: open",
                        "Play uses the studio's open BIOS, which starts games at once. Click to choose your console's BIOS dumps, to play as on the console, menu and all.",
                    ),
                };
                if ui.button(label).on_hover_text(tip).clicked() {
                    self.choose_bios();
                }
                let tip = if self.dir.is_some() { "Make the cart: build/ in the project folder" } else { "Make the cart (asks where to put it)" };
                if ui.button("Export").on_hover_text(tip).clicked() {
                    self.export();
                }
                if self.console.is_some() {
                    if crate::theme::icon_text(ui, crate::icons::STOP, "Stop").clicked() {
                        self.console = None;
                    }
                } else if crate::theme::primary_icon(ui, crate::icons::PLAY, "Play").on_hover_text("Play the game from its start").clicked() {
                    self.play();
                }
                ui.separator();
                if ui.add_enabled(!self.history.future.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Y").clicked() {
                    self.step(ui, true);
                }
                if ui.add_enabled(!self.history.past.is_empty(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
                    self.step(ui, false);
                }
                ui.separator();
                if ui.button("Save").on_hover_text("Ctrl+S").clicked() {
                    self.save();
                }
                if ui.button("Save as...").on_hover_text("Save a copy in another folder, and go on working there (Ctrl+Shift+S)").clicked() {
                    self.save_as();
                }
                if ui.button("Open...").clicked() {
                    self.open();
                }
                if ui.button("New").clicked() {
                    self.dialog = Some(Dialog::NewProject("My game".into()));
                }
            });
        });
    }

    fn nav(&mut self, ui: &mut Ui) {
        let mut go = None;
        if ui.selectable_label(self.view == View::Settings, "Game settings").clicked() {
            go = Some(View::Settings);
        }
        if ui.selectable_label(self.view == View::World, "World").clicked() {
            go = Some(View::World);
        }
        if ui.selectable_label(self.view == View::Variables, "Variables").clicked() {
            go = Some(View::Variables);
        }
        ui.add_space(8.0);
        ui.label(RichText::new("SCENES").small().weak());
        let start = model::project_json(self.project())["start"]["scene"].as_str().unwrap_or("").to_owned();
        let mut scenes = model::scenes(self.project());
        scenes.sort_by_key(|s| s.id() != start); // the start first, the rest as they are
        // While the game plays, the list marks the scene it is in rather than the one edited.
        let playing = self.playing_scene();
        for s in scenes {
            let v = View::Scene(s.id().to_owned());
            let here = self.console.is_some() && playing.as_deref() == Some(s.id());
            let r = if self.console.is_some() {
                let r = ui.selectable_label(here, if here { format!("{} (playing)", s.name()) } else { s.name().to_owned() });
                if here { r.on_hover_text("The game is in this scene. Click to edit it.") } else { r }
            } else {
                ui.selectable_label(self.view == v, s.name())
            };
            let r = if s.id() == start && !here { r.on_hover_text("The game starts in this scene") } else { r };
            if r.clicked() {
                go = Some(v);
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("SCRIPTS").small().weak());
            if ui.small_button("+ Script").on_hover_text("A script any other script can call").clicked() {
                let n = model::custom_scripts(self.project()).len() + 1;
                self.dialog = Some(Dialog::NewScript(format!("Script {n}")));
            }
        });
        for s in model::custom_scripts(self.project()) {
            let v = View::Script(s.id().to_owned());
            if ui.selectable_label(self.view == v, s.name()).clicked() {
                go = Some(v);
            }
        }
        for (is_music, title, button, hint) in [
            (true, "MUSIC", "+ Music", "A tune: rows of notes on up to three channels"),
            (false, "SOUNDS", "+ Sound", "A sound effect: notes on one channel, or a recording"),
        ] {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).small().weak());
                if ui.small_button(button).on_hover_text(hint).clicked() {
                    let n = music::all(self.project(), is_music).len() + 1;
                    let name = if is_music { format!("Music {n}") } else { format!("Sound {n}") };
                    self.dialog = Some(Dialog::NewSound(is_music, name, 0));
                }
            });
            for s in music::all(self.project(), is_music) {
                let v = View::Music(s.id().to_owned());
                if ui.selectable_label(self.view == v, s.name()).clicked() {
                    go = Some(v);
                }
            }
        }
        for (kind, title, button, hint) in [
            (Kind::Sprite, "SPRITES", "+ Sprite", "A new sprite to draw, or import a PNG sheet or an Aseprite file"),
            (Kind::Background, "BACKGROUNDS", "+ Background", "A new background to draw, or import a picture"),
        ] {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).small().weak());
                if ui.small_button(button).on_hover_text(hint).clicked() {
                    match kind {
                        Kind::Sprite => {
                            let n = assets::all(self.project(), Kind::Sprite).iter().filter(|a| !crate::areas::is_area(&a.v)).count() + 1;
                            self.dialog = Some(Dialog::NewSprite(NewSprite::new(&format!("Sprite {n}"))));
                        }
                        Kind::Background => {
                            let n = assets::all(self.project(), Kind::Background).len() + 1;
                            self.dialog = Some(Dialog::NewBackground(format!("Background {n}"), 1, 1, 0));
                        }
                    }
                }
            });
            // Animated areas are listed under their background, not with the sprites.
            for a in assets::all(self.project(), kind).into_iter().filter(|a| !crate::areas::is_area(&a.v)) {
                let v = match kind {
                    Kind::Sprite => View::Sprite(a.id().to_owned()),
                    Kind::Background => View::Background(a.id().to_owned()),
                };
                if ui.selectable_label(self.view == v, a.name()).clicked() {
                    go = Some(v);
                }
            }
        }
        ui.add_space(8.0);
        ui.collapsing("Files", |ui| {
            for f in self.project().files.keys() {
                ui.label(RichText::new(f).small().weak());
            }
        });
        if let Some(v) = go {
            self.go(v);
        }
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
        self.view = v;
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

    fn problems(&mut self, ui: &mut Ui) {
        if let Some(u) = &self.usage {
            budget_bar(ui, u, matches!(self.build, Some(Err(_))));
            ui.separator();
        }
        let err = ui.visuals().error_fg_color;
        let warn = ui.visuals().warn_fg_color;
        let mut go = None;
        match &self.build {
            Some(Ok(b)) => {
                ui.weak(&b.summary);
                for w in &b.warnings {
                    ui.colored_label(warn, w.to_string());
                }
            }
            Some(Err(f)) => {
                ui.colored_label(err, format!("{} the build:", model::count(f.errors.len(), "problem stops", "problems stop")));
                for e in &f.errors {
                    // Where it is, for people, with a link there; else the file and message.
                    match crate::events::locate(self.project(), &e.file, &e.message) {
                        Some(l) => {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                if ui.link(&l.place).on_hover_text("Go there").clicked() {
                                    go = Some(l.clone());
                                }
                                ui.colored_label(err, format!(": {}", l.message));
                            });
                        }
                        None => {
                            ui.colored_label(err, e.to_string());
                        }
                    }
                }
                for w in &f.warnings {
                    ui.colored_label(warn, w.to_string());
                }
            }
            None => {}
        }
        if let Some(l) = go {
            self.go_to_problem(l);
        }
        if let Some(path) = &self.exported {
            ui.horizontal(|ui| {
                ui.colored_label(crate::theme::palette(ui).success, &self.note);
                if ui.button("Show in folder").clicked()
                    && let Some(dir) = path.parent()
                {
                    let _ = (self.launcher)(&crate::outside::Launch { program: None, file: dir.to_owned() });
                }
            });
        } else if !self.note.is_empty() {
            ui.weak(&self.note);
        }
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
        c.advance(dt, buttons);
        egui::Panel::right("live-watch").resizable(true).default_size(220.0).show(ui, |ui| live_watch(ui, c, &p));
        let image = c.image();
        match &mut self.screen {
            Some(t) => t.set(image, TextureOptions::NEAREST),
            None => self.screen = Some(ui.ctx().load_texture("screen", image, TextureOptions::NEAREST)),
        }
        let launched = c.launched();
        let progress = c.progress();
        ui.vertical_centered(|ui| {
            let scale = ((ui.available_width() / 200.0).min((ui.available_height() - 40.0) / 160.0)).floor().clamp(1.0, 4.0);
            let tex = self.screen.as_ref().unwrap();
            let resp = ui.add(egui::Image::new((tex.id(), egui::vec2(200.0 * scale, 160.0 * scale))).sense(egui::Sense::drag()));
            self.screen_rect = Some((resp.rect, scale));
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
                ui.weak("Arrows: D-pad, Z: A, X: B, C: C, V: D, Enter: Pause, click: tap");
            } else {
                ui.add(egui::ProgressBar::new(progress).text("Starting the console...").desired_width(200.0 * scale));
            }
        });
        ui.ctx().request_repaint();
    }
}

/// Seconds without an edit before the project is built again.
const IDLE_BUILD: f64 = 0.4;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if !self.styled {
            crate::theme::install(ui.ctx());
            self.styled = true;
        }
        crate::score_ui::add_font(ui.ctx()); // the music font, before any text is laid out
        self.keep_look(ui);
        self.now = ui.input(|i| i.time);
        self.check_close(ui);
        if self.dialog.is_none() && self.import.is_none() {
            self.shortcuts(ui);
            self.paste_picture(ui);
        }
        self.age_note();
        self.build_when_idle(ui);
        self.run_preview(ui);
        self.run_audition(ui);
        self.reload_pictures(ui);
        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("problems").resizable(true).max_size(200.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.problems(ui));
        });
        egui::Panel::left("nav").resizable(false).exact_size(200.0).show(ui, |ui| self.nav(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.console.is_some() {
                self.play_view(ui);
                return;
            }
            if !matches!(self.view, View::Music(_)) {
                self.midi.take(); // keys played away from the piano are dropped
            }
            match self.view.clone() {
                View::Settings => settings::show(ui, &mut self.history),
                View::Variables => variables::show(ui, &mut self.history, &mut self.scripts),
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
                    } else if std::mem::take(&mut st.open_outside) {
                        self.open_outside(crate::assets::Kind::Background, &id);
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
        self.toast(ui);
        self.keep_recovery(ui);
        // A deleted scene or script (or one gone after undo) sends the view back to the world.
        let gone = match &self.view {
            View::Scene(id) => model::scene_by_id(self.project(), id).is_none(),
            View::Script(id) => !model::custom_scripts(self.project()).iter().any(|s| s.id() == id),
            View::Sprite(id) => assets::find(self.project(), Kind::Sprite, id).is_none(),
            View::Background(id) => assets::find(self.project(), Kind::Background, id).is_none(),
            View::Music(id) => music::find(self.project(), id).is_none(),
            _ => false,
        };
        if gone {
            self.view = View::World;
            self.stop_preview(); // it may be of what's gone
        }
    }
}
