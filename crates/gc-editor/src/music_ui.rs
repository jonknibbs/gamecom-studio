//! The Music and Sounds views: the settings, the tracker (a row of text per channel: `C4 lead`,
//! `C4`, `off` or `-`) with mute and solo, the instruments (the waveform and the volume
//! envelope, drawn with the mouse), recordings (WAV), Preview, the piano (a key sounds at
//! once with the instrument being edited, through `synth.rs`; while music plays, the keys
//! playing light up; a MIDI keyboard plays it too, `midi_in.rs`, and
//! the computer's keyboard, two letter rows as in trackers), and the piano roll (the same rows as notes, `roll.rs`: click to add,
//! drag to move, drag the end to lengthen, right-click to delete), and the score (the default
//! view, `score_ui.rs`: written with the keyboard, the mouse and the piano).

use egui::{Color32, Key, Pos2, Rect, RichText, Sense, Stroke, TextEdit, TextStyle, Ui, vec2};
use serde_json::Value;

use crate::history::History;
use crate::midi_in::{Choice, MidiIn, Msg};
use crate::music::{self, CHANNEL_NAMES, ENVELOPE_MAX, VOLUME_MAX, WAVE_MAX, WAVE_MIN, WAVE_STEPS};
use crate::project::Project;

/// What the view asks of the window.
pub enum Action {
    /// Hear it from this row; to the second (not included), looping, when given.
    Preview(usize, Option<usize>),
    Stop,
    /// The file was deleted: a note for the status line.
    Deleted(String),
}

/// How Preview is going, for the button.
#[derive(Clone, Copy, PartialEq)]
pub enum PreviewState {
    Off,
    Starting(f32),
    /// The row playing, while it plays rows.
    Playing(Option<usize>),
}

/// A piano key pressed or let go (the window sounds it).
#[derive(Clone, Debug, PartialEq)]
pub enum PianoEvent {
    On { ch: usize, midi: u8, period: u16, wave: [i8; 32], levels: Vec<u8> },
    Off { ch: usize },
}

/// The shortest a key sounds, however quick the click (seconds).
pub(crate) const MIN_NOTE: f64 = 0.25;

/// The piano's keys: C2 to C7.
pub const PIANO_LOW: u8 = 36;
pub const PIANO_HIGH: u8 = 96;
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// The channels' colours on the piano while music plays.
pub(crate) const CHANNEL_COLOURS: [Color32; 3] = [Color32::from_rgb(0x5a, 0xa8, 0xf0), Color32::from_rgb(0xf0, 0xa0, 0x40), Color32::from_rgb(0xb0, 0x90, 0xe0)];

/// A MIDI note's name: 60 is C4.
pub fn note_name(midi: u8) -> String {
    format!("{}{}", NAMES[midi as usize % 12], midi as i32 / 12 - 1)
}

/// A row's note as MIDI (`C4 lead`, `F#3`, `Bb5`), if it starts one.
pub fn note_midi(row: &str) -> Option<u8> {
    let word = row.split_whitespace().next()?;
    let mut c = word.chars();
    let base = match c.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = c.collect();
    let (shift, oct) = match rest.chars().next() {
        Some('#') => (1, &rest[1..]),
        Some('b') => (-1, &rest[1..]),
        _ => (0, rest.as_str()),
    };
    let midi = 12 * (oct.parse::<i32>().ok()? + 1) + base + shift;
    u8::try_from(midi).ok()
}

/// The note each channel is sounding at row `r`: the last note at or before it, unless an
/// `off` came after.
pub fn sounding_at(chans: &[Vec<String>], r: usize) -> Vec<Option<u8>> {
    chans
        .iter()
        .map(|rows| {
            let mut now = None;
            for row in rows.iter().take(r + 1) {
                let t = row.trim();
                if t == "off" {
                    now = None;
                } else if let Some(m) = note_midi(t) {
                    now = Some(m);
                }
            }
            now
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Canvas {
    Wave,
    Volume,
}

pub struct MusicUi {
    pub id: String,
    /// The instrument being edited.
    pub inst: Option<String>,
    /// Its name as typed, until it's used.
    rename: Option<String>,
    /// The cell to put the keyboard in next frame: (channel, row).
    focus: Option<(usize, usize)>,
    /// Drawing on a canvas: which, and the last step drawn (to fill gaps in a fast stroke).
    painting: Option<(Canvas, usize, i64)>,
    /// Counts strokes, so each is one undo step.
    stroke: u32,
    /// What went wrong last; it goes when the project next changes.
    pub problem: Option<String>,
    /// The project when `problem` was shown.
    seen: Option<Project>,
    /// The playing row last scrolled to.
    follow_row: Option<usize>,
    /// Channels muted and soloed for Preview (not saved).
    pub mute: [bool; 3],
    pub solo: [bool; 3],
    /// Mute or solo changed while playing: play again from the row playing.
    restart: bool,
    /// The channel the piano plays on.
    pub piano_ch: usize,
    /// Keys pressed and let go this frame (the window takes them).
    pub piano: Vec<PianoEvent>,
    /// The key held down, and when a clicked key (not held) lets go.
    pub held: Option<u8>,
    pub(crate) release_at: Option<f64>,
    /// When the held key was pressed (a key sounds for at least `MIN_NOTE`).
    pressed_at: f64,
    /// Where each key was drawn (for tests).
    pub keys: Vec<(u8, Rect)>,
    /// The keys held down on the MIDI keyboard (or the computer's), in the order pressed
    /// (the last sounds).
    pub midi_down: Vec<u8>,
    /// The computer's keyboard plays the piano (off: its letters are the score's).
    pub kb_piano: bool,
    /// Preview clicks on every beat.
    pub metronome: bool,
    /// Loop selection: Preview plays the selection's rows over and over (`loop_range`).
    pub looping: bool,
    /// Recording: while Preview plays, keys pressed on a MIDI keyboard (or the computer's, as
    /// a piano) are written on the piano's channel at the row playing, until let go.
    pub recording: bool,
    /// Recording has seen Preview start, so its stopping ends the take.
    rec_live: bool,
    /// Counts takes: each is one undo step.
    rec_take: u32,
    /// The key sounding in the take and the row it started on (a channel plays one note).
    rec_open: Option<(u8, usize)>,
    /// The last row playing seen while recording.
    pub rec_row: Option<usize>,
    /// Notes the take made this frame (start, length, pitch), for `show` to write.
    recorded: Vec<(usize, usize, u8)>,
    /// The rows the loop playing repeats (None when Preview plays straight through): when
    /// the selection's change, the loop starts again on them.
    looped: Option<(usize, usize)>,
    /// The octave its A key plays (C4: 4).
    pub kb_octave: u8,
    /// Its keys held, and the note each started (the octave may change while held).
    kb_down: Vec<(egui::Key, u8)>,
    /// The view of the rows: the tracker, the piano roll or the score.
    pub view: View,
    /// How many rows a note added in the roll lasts.
    pub roll_len: usize,
    /// What notes in the roll snap to (their starts and ends).
    pub roll_snap: Snap,
    /// How wide the roll draws a row, times `ROLL_W` (Ctrl and the wheel, or - and +).
    pub roll_zoom: f32,
    roll_drag: Option<RollDrag>,
    /// Where the roll was drawn: its top-left (row 0, the highest key), a row's width and a
    /// key's height (for tests).
    pub roll_at: Option<(Pos2, f32, f32)>,
    /// The playing row the score last followed.
    pub score_follow: Option<usize>,
    /// Noteheads the score drew, a count for each stave, and where it was drawn (for tests).
    pub score_drawn: Vec<usize>,
    pub score_at: Option<Rect>,
    /// Writing notes on the score (N): letters, clicks and the piano write at the cursor.
    pub writing: bool,
    /// The note value written (the palette).
    pub value: crate::score::Value,
    /// Where the next note goes: a stave (a channel of the file) and a row.
    pub cursor: (usize, usize),
    /// The notes selected on the score: (stave, the row each starts).
    pub score_sel: Vec<(usize, usize)>,
    /// The last note written or selected: (stave, row, length, pitch), for chords.
    pub(crate) last_note: Option<(usize, usize, usize, u8)>,
    /// Piano keys pressed this frame, for writing on the score.
    pub(crate) step_keys: Vec<u8>,
    /// The notes last copied from the score, as the clipboard's text.
    pub copied: Option<String>,
    /// Give the score the keyboard next frame (after a palette button).
    pub(crate) focus_score: bool,
    pub(crate) score_seen_cursor: Option<(usize, usize)>,
    /// Where the score was drawn (for the mouse and tests).
    pub score_geom: Option<crate::score_ui::Geom>,
    /// A note being dragged on the score.
    pub(crate) score_drag: Option<crate::score_ui::ScoreDrag>,
}

/// The views of the rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Tracker,
    Roll,
    Score,
}

/// A note being dragged in the roll: moved (grabbed this many rows in), or lengthened.
#[derive(Clone, Copy, PartialEq, Debug)]
enum RollDrag {
    Move { k: usize, grab: i64 },
    Resize { k: usize },
}

/// What the roll's notes snap to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Snap {
    Row,
    HalfBeat,
    Beat,
    Bar,
}

impl Snap {
    pub const ALL: [Snap; 4] = [Snap::Row, Snap::HalfBeat, Snap::Beat, Snap::Bar];

    pub fn name(self) -> &'static str {
        match self {
            Snap::Row => "Rows",
            Snap::HalfBeat => "Half beats",
            Snap::Beat => "Beats",
            Snap::Bar => "Bars",
        }
    }

    /// The rows between the places it snaps to, in this meter.
    pub fn rows(self, m: &crate::score::Meter) -> usize {
        match self {
            Snap::Row => 1,
            Snap::HalfBeat => (m.beat() / 2).max(1),
            Snap::Beat => m.beat(),
            Snap::Bar => m.bar(),
        }
    }
}

/// `r` to the nearest multiple of `g` (halves up).
pub fn snap_round(r: i64, g: usize) -> i64 {
    let g = g.max(1) as i64;
    (r + g / 2).div_euclid(g) * g
}

/// The roll's zoom: the narrowest and widest, times `ROLL_W`.
const ROLL_ZOOM: (f32, f32) = (0.25, 4.0);

/// The roll's sizes: a row's width, a key's height, the names' gutter.
const ROLL_W: f32 = 16.0;
const ROLL_H: f32 = 8.0;
const ROLL_GUTTER: f32 = 34.0;

impl MusicUi {
    /// Zoom the piano roll in (1) or out (-1) a step, or (0) back to 100%.
    pub fn zoom_roll(&mut self, by: i32) {
        self.roll_zoom = match by {
            0 => 1.0,
            b if b > 0 => (self.roll_zoom * 1.5).min(ROLL_ZOOM.1),
            _ => (self.roll_zoom / 1.5).max(ROLL_ZOOM.0),
        };
    }

    /// With Loop selection on, the rows Preview repeats, `from` to `to` (not included): from the first
    /// note selected (on the score or in the roll) to the end of the last, or, with none selected, the bar the
    /// cursor is in.
    pub fn loop_range(&self, v: &serde_json::Value) -> Option<(usize, usize)> {
        if !self.looping {
            return None;
        }
        let len = music::row_count(v);
        let notes: Vec<crate::roll::Note> = self
            .score_sel
            .iter()
            .filter_map(|&(s, r)| crate::roll::channel_notes(v, s).into_iter().find(|n| n.start == r))
            .collect();
        let (a, b) = match (notes.iter().map(|n| n.start).min(), notes.iter().map(|n| n.end()).max()) {
            (Some(a), Some(b)) => (a, b),
            _ => {
                let bar = crate::score::Meter::of(v).bar();
                let a = self.cursor.1 / bar * bar;
                (a, a + bar)
            }
        };
        let b = b.min(len);
        (a < b).then_some((a, b))
    }

    pub fn new(id: &str) -> Self {
        MusicUi {
            id: id.to_owned(),
            inst: None,
            rename: None,
            focus: None,
            painting: None,
            stroke: 0,
            problem: None,
            seen: None,
            follow_row: None,
            mute: [false; 3],
            solo: [false; 3],
            restart: false,
            piano_ch: 0,
            piano: vec![],
            held: None,
            midi_down: vec![],
            kb_piano: false,
            metronome: false,
            looping: false,
            recording: false,
            rec_live: false,
            rec_take: 0,
            rec_open: None,
            rec_row: None,
            recorded: vec![],
            looped: None,
            kb_octave: 4,
            kb_down: vec![],
            release_at: None,
            pressed_at: 0.0,
            keys: vec![],
            view: View::Score,
            roll_len: 2,
            roll_snap: Snap::Row,
            roll_zoom: 1.0,
            roll_drag: None,
            roll_at: None,
            score_follow: None,
            score_drawn: vec![],
            score_at: None,
            writing: false,
            value: crate::score::Value { base: 2, dotted: false },
            cursor: (0, 0),
            score_sel: vec![],
            last_note: None,
            step_keys: vec![],
            copied: None,
            focus_score: false,
            score_seen_cursor: None,
            score_geom: None,
            score_drag: None,
        }
    }

    /// End the key sounding in the take at row `r` (`end`: where the rows playing go back to
    /// the start), snapped to the roll's Snap in meter `m`: a note for `show` to write.
    fn rec_close(&mut self, r: usize, end: usize, m: &crate::score::Meter) {
        let Some((key, s)) = self.rec_open.take() else { return };
        // Let go after the rows went round (a loop): it lasts to where they went back.
        let len = if r >= s { r - s } else { end.saturating_sub(s) }.max(1);
        let g = self.roll_snap.rows(m);
        let a = snap_round(s as i64, g).max(0);
        let b = snap_round((s + len) as i64, g).max(a + g as i64);
        self.recorded.push((a as usize, (b - a) as usize, key));
    }

    /// The channels Preview leaves silent: those muted, and with any soloed, the others.
    pub fn muted(&self) -> [bool; 3] {
        let any = self.solo.iter().any(|&s| s);
        std::array::from_fn(|c| self.mute[c] || (any && !self.solo[c]))
    }
}

const WAVE_CELL: Vec2 = Vec2 { x: 10.0, y: 7.0 };
const VOLUME_W: f32 = 320.0;
const VOLUME_H: f32 = 96.0;
const BACKDROP: Color32 = Color32::from_rgb(0x1c, 0x22, 0x1e);
pub(crate) const BAR: Color32 = Color32::from_rgb(0x7c, 0xc4, 0x8a);
type Vec2 = egui::Vec2;

/// Edit the file and record it (one undo step per run of the same tag).
pub(crate) fn edit(h: &mut History, id: &str, tag: Option<&str>, f: impl FnOnce(&mut Value)) {
    let next = music::update(&h.present, id, f);
    h.apply(next, tag);
}

/// Pick a WAV file: its name and bytes.
fn pick_wav() -> Option<Result<(String, Vec<u8>), String>> {
    let path = rfd::FileDialog::new().set_title("A recording (WAV)").add_filter("WAV", &["wav"]).pick_file()?;
    let name = path.file_name().map_or("sample.wav".into(), |n| n.to_string_lossy().into_owned());
    Some(std::fs::read(&path).map(|d| (name, d)).map_err(|e| format!("Couldn't read {}: {e}", path.display())))
}

/// The width of Preview, and of Stop in its place.
const TRANSPORT_WIDTH: f32 = 92.0;

/// The view of one music or sound effect file.
pub fn show(ui: &mut Ui, h: &mut History, st: &mut MusicUi, preview: PreviewState, midi: &mut MidiIn) -> Option<Action> {
    let p = h.present.clone();
    let s = music::find(&p, &st.id)?;
    let (id, v, is_music) = (st.id.clone(), s.value.clone(), s.is_music());
    let mut action = None;
    if st.seen.as_ref().is_some_and(|q| !q.same(&p)) {
        st.problem = None; // an edit since it was said
    }
    st.seen = Some(p.clone());

    ui.horizontal(|ui| {
        let ln = ui.label("Name").id;
        let mut name = s.name().to_owned();
        let nr = ui.text_edit_singleline(&mut name).labelled_by(ln);
        crate::keys::rename_target(&nr, 0);
        if nr.changed() {
            edit(h, &id, Some(&format!("music:{id}:name")), |v| v["name"] = name.clone().into());
        }
        // Preview and Stop: one width, so the buttons after them stay where they are.
        let transport = |ui: &mut Ui, glyph: &str, text: &str| crate::theme::icon_text_wide(ui, glyph, text, TRANSPORT_WIDTH);
        match preview {
            PreviewState::Off => {
                let tip = if is_music { "Hear it as the game will play it (it loops)" } else { "Hear it as the game will play it" };
                if crate::theme::hint(transport(ui, crate::icons::PLAY, "Preview"), tip).on_hover_text(tip).clicked() {
                    action = Some(match st.loop_range(&v).filter(|_| is_music) {
                        Some((a, b)) => Action::Preview(a, Some(b)),
                        None => Action::Preview(0, None),
                    });
                }
            }
            PreviewState::Starting(_) => {
                if transport(ui, crate::icons::STOP, "Stop").clicked() {
                    action = Some(Action::Stop);
                }
            }
            PreviewState::Playing(_) => {
                let tip = "Playing: your changes are heard as you make them";
                if crate::theme::hint(transport(ui, crate::icons::STOP, "Stop"), tip).on_hover_text(tip).clicked() {
                    action = Some(Action::Stop);
                }
            }
        }
        if is_music {
            use crate::theme::icon_toggle;
            if icon_toggle(ui, st.metronome, crate::icons::METRONOME, "Metronome", "Metronome: Preview clicks on every beat, higher on a bar's first (in the editor only: the game doesn't)").clicked() {
                st.metronome = !st.metronome;
            }
            if icon_toggle(ui, st.looping, crate::icons::REPEAT, "Loop selection", "Loop selection: Preview plays the notes selected (on the score or in the piano roll) over and over; with none selected, the bar the cursor is in").clicked() {
                st.looping = !st.looping;
                st.restart = true;
            }
            let rec = icon_toggle(ui, st.recording, crate::icons::RECORD, "Record", "Record: Preview plays, and what you play on a MIDI keyboard (or the keyboard as piano) is written on the piano's channel as you play it, snapped as the piano roll's Snap to says. Click again or Stop to end the take; Undo takes it all back");
            if rec.clicked() {
                st.recording = !st.recording;
                if st.recording {
                    (st.rec_take, st.rec_live, st.rec_open, st.rec_row) = (st.rec_take + 1, false, None, None);
                    if preview == PreviewState::Off {
                        action = Some(match st.loop_range(&v) {
                            Some((a, b)) => Action::Preview(a, Some(b)),
                            None => Action::Preview(0, None),
                        });
                    }
                } else if let Some(r) = st.rec_row {
                    let end = st.looped.map_or(music::row_count(&v), |l| l.1);
                    st.rec_close(r, end, &crate::score::Meter::of(&v));
                }
            }
        }
        if ui.button("Export MIDI...").on_hover_text("A MIDI file of it, for other music programs").clicked()
            && let Some(path) = rfd::FileDialog::new().set_title("Export MIDI").add_filter("MIDI", &["mid"]).set_file_name(format!("{name}.mid")).save_file()
            && let Err(e) = std::fs::write(&path, crate::midi::export(&v))
        {
            st.problem = Some(format!("Couldn't write {}: {e}", path.display()));
        }
        if crate::theme::danger(ui, if is_music { "Delete music" } else { "Delete sound" }).clicked() {
            match music::delete(&h.present, &id) {
                Ok(next) => {
                    h.apply(next, None);
                    action = Some(Action::Deleted(format!("{name} deleted.")));
                }
                Err(e) => st.problem = Some(e),
            }
        }
        // Starting the console: at the end of the row, so nothing before it moves.
        if let PreviewState::Starting(f) = preview {
            ui.add(egui::ProgressBar::new(f).text("Starting the console...").desired_width(160.0));
        }
    });
    if let Some(e) = &st.problem {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    if matches!(action, Some(Action::Deleted(_))) {
        return action;
    }

    // A recording.
    if let Some(wav) = music::sample_of(&v) {
        ui.horizontal(|ui| {
            ui.label(format!("A recording: {wav}"));
            match p.files.get(wav).map(|d| music::sample_seconds(d)) {
                Some(Ok(secs)) => {
                    ui.weak(format!("{secs:.1} seconds. The music is silent while it plays."));
                }
                Some(Err(e)) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                None => {
                    ui.colored_label(ui.visuals().error_fg_color, "The file is missing.");
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Replace recording...").clicked()
                && let Some(file) = pick_wav()
            {
                st.problem = file.and_then(|(name, data)| music::set_sample(&h.present, &id, &name, data)).map(|next| h.apply(next, None)).err();
            }
            if ui.button("Use notes instead").on_hover_text("Rows and instruments, played on a channel over the music").clicked() {
                h.apply(music::clear_sample(&h.present, &id), None);
            }
        });
        return action;
    }

    settings(ui, h, st, &id, &v, is_music);
    let noise = !is_music && v["channel"].as_i64() == Some(2);
    egui::Panel::right(egui::Id::unique(("music-instruments", &id))).resizable(false).exact_size(360.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| instruments(ui, h, st, &id, &v, noise));
    });
    let playing = match preview {
        PreviewState::Playing(r) => r,
        _ => None,
    };
    // The take: it goes live when Preview starts, and ends when Preview stops (a key still
    // held ends at the last row seen).
    if st.recording {
        match preview {
            PreviewState::Off if st.rec_live => {
                if let Some(r) = st.rec_row {
                    let end = st.looped.map_or(music::row_count(&v), |l| l.1);
                    st.rec_close(r, end, &crate::score::Meter::of(&v));
                }
                st.recording = false;
            }
            PreviewState::Starting(_) | PreviewState::Playing(_) => st.rec_live = true,
            PreviewState::Off => {}
        }
    }
    egui::Panel::bottom(egui::Id::unique(("music-piano", &id))).resizable(false).show(ui, |ui| piano(ui, st, &v, is_music, playing, midi));
    // What the take played: written on the piano's channel, the take one undo step.
    let tag = format!("music:{id}:record:{}", st.rec_take);
    let ch = st.piano_ch;
    for (a, len, m) in std::mem::take(&mut st.recorded) {
        match st.inst.clone() {
            Some(inst) => edit(h, &id, Some(&tag), |v| crate::roll::add(v, ch, a, len, m, Some(&inst))),
            None => st.problem = Some("Add an instrument first: a note needs one.".into()),
        }
    }
    ui.horizontal(|ui| {
        // A sound effect is short and on one channel: no score.
        if !is_music && st.view == View::Score {
            st.view = View::Roll;
        }
        let views = [
            (View::Score, "Score", "The rows as a score: a stave a channel"),
            (View::Roll, "Piano roll", "The rows as notes: time across, pitch up and down"),
            (View::Tracker, "Tracker", "The rows as text: exact, a row at a time"),
        ];
        crate::theme::segmented(ui, &mut st.view, &views[if is_music { 0 } else { 1 }..]);
        // Mute and solo, for Preview (not saved), in every view.
        if is_music {
            ui.separator();
            for (c, n) in CHANNEL_NAMES.iter().enumerate().take(music::channels(&v).len().min(3)) {
                ui.label(*n);
                let m = crate::theme::icon_toggle(ui, st.mute[c], if st.mute[c] { crate::icons::MUTE } else { crate::icons::SPEAKER }, &format!("Mute {n}"), &format!("Mute {n}: Preview leaves this channel silent"));
                if m.clicked() {
                    st.mute[c] = !st.mute[c];
                }
                let s = crate::theme::icon_toggle(ui, st.solo[c], crate::icons::HEADPHONES, &format!("Solo {n}"), &format!("Solo {n}: Preview plays only the channels soloed"));
                if s.clicked() {
                    st.solo[c] = !st.solo[c];
                }
                ui.add_space(8.0);
            }
        }
    });
    match st.view {
        View::Roll => roll_view(ui, h, st, &id, &v, is_music, playing),
        View::Score => crate::score_ui::view(ui, h, st, &id, &v, is_music, playing),
        View::Tracker => {
            if let Some(r) = tracker(ui, h, st, &id, &v, is_music, playing) {
                action = Some(Action::Preview(r, None));
            }
        }
    }
    let busy = matches!(preview, PreviewState::Playing(_) | PreviewState::Starting(_));
    let range = st.loop_range(&v).filter(|_| is_music);
    // A loop playing, and notes selected (or the cursor's bar) outside it: loop those instead.
    // Inside it the loop stays, so notes can be clicked, written and changed in it as it plays.
    let moved = st.looping
        && match (st.looped, range) {
            (Some((a, b)), Some((c, d))) => c < a || d > b,
            (Some(_), None) => true,
            (None, _) => false,
        };
    if (std::mem::take(&mut st.restart) || moved) && busy && action.is_none() {
        action = Some(match range {
            Some((a, b)) => Action::Preview(a, Some(b)),
            None => Action::Preview(playing.unwrap_or(0), None),
        });
    }
    if let Some(Action::Preview(a, to)) = action {
        st.looped = to.map(|b| (a, b));
    }
    action
}

fn settings(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, is_music: bool) {
    ui.horizontal_wrapped(|ui| {
        let l = ui.label("Ticks per row").id;
        let mut t = v["ticksPerRow"].as_i64().unwrap_or(6);
        if ui.add(egui::DragValue::new(&mut t).range(1..=255)).labelled_by(l).on_hover_text("A tick is 1/60 of a second").changed() {
            edit(h, id, Some(&format!("music:{id}:ticks")), |v| v["ticksPerRow"] = t.into());
        }
        let meter = crate::score::Meter::of(v);
        ui.weak(format!("{} ms a row; {:.0} beats a minute at {} rows a beat", t * 1000 / 60, 3600.0 / (t as f64 * meter.beat() as f64), meter.beat()));
        ui.separator();
        if is_music {
            let mut lp = v["loop"].as_bool().unwrap_or(true);
            if ui.checkbox(&mut lp, "Loop").on_hover_text("Play round and round, or stop after the last row").changed() {
                edit(h, id, None, |v| v["loop"] = lp.into());
            }
            // The meter and key: how the score, the roll's lines and the metronome count the
            // rows, and how the score writes the notes. The rows (and the game) don't change.
            ui.separator();
            let sig = |m: &crate::score::Meter| {
                let (n, d) = m.time_signature();
                format!("{n}/{d}")
            };
            let l = ui.label("Meter").id;
            egui::ComboBox::from_id_salt(("music-meter", id))
                .selected_text(sig(&meter))
                .show_ui(ui, |ui| {
                    for m in crate::score::Meter::CHOICES {
                        if ui.selectable_label(m == meter, sig(&m)).clicked() && m != meter {
                            edit(h, id, None, |v| v["meter"] = m.json());
                        }
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text("The beats in a bar and how long a beat is (a row is a sixteenth): the score's bars, the piano roll's lines and the metronome follow it");
            let key = crate::score::key_of(v);
            crate::theme::keep_together(ui, 330.0);
            let l = ui.label("Key").id;
            egui::ComboBox::from_id_salt(("music-key", id))
                .width(200.0)
                .selected_text(crate::score::key_name(key))
                .show_ui(ui, |ui| {
                    for k in -7..=7 {
                        if ui.selectable_label(k == key, crate::score::key_name(k)).clicked() && k != key {
                            edit(h, id, None, |v| v["key"] = k.into());
                        }
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text("The score's key signature: its notes get its sharps or flats, and letters you type are its notes");
        } else {
            let l = ui.label("Channel").id;
            let before = v["channel"].as_u64().unwrap_or(0).min(2) as usize;
            let mut ch = before;
            let r = egui::ComboBox::from_id_salt(("sound-channel", id)).selected_text(CHANNEL_NAMES[ch]).show_ui(ui, |ui| {
                for (i, n) in CHANNEL_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut ch, i, *n);
                }
            });
            r.response.labelled_by(l).on_hover_text("The channel this effect takes from the music while it plays");
            if ch != before {
                edit(h, id, None, |v| v["channel"] = ch.into());
            }
            if ui.button("Use a recording...").on_hover_text("A WAV file, played through the DAC instead").clicked()
                && let Some(file) = pick_wav()
            {
                match file.and_then(|(name, data)| music::set_sample(&h.present, id, &name, data)) {
                    Ok(next) => h.apply(next, None),
                    Err(e) => st.problem = Some(e),
                }
            }
        }
    });
}

fn cell_id(id: &str, ch: usize, row: usize) -> egui::Id {
    egui::Id::unique(("music-cell", id, ch, row))
}

/// The rows, with the one `playing` marked. Returns a row to preview from.
fn tracker(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, is_music: bool, playing: Option<usize>) -> Option<usize> {
    let mut preview_from = None;
    let chans = music::channels(v);
    let insts = music::instrument_ids(v);
    let rows = music::row_count(v);
    let errors: Vec<Vec<Option<String>>> = chans.iter().map(|c| music::check_rows(c, &insts)).collect();
    // (A hand-edited file may have more channels than the chip: the build says so.)
    let names: Vec<String> = if is_music {
        (0..chans.len()).map(|c| CHANNEL_NAMES.get(c).map_or(format!("Channel {}", c + 1), |n| n.to_string())).collect()
    } else {
        vec![CHANNEL_NAMES[v["channel"].as_u64().unwrap_or(0).min(2) as usize].to_owned()]
    };
    ui.horizontal(|ui| {
        if ui.button("+ 4 rows").clicked() {
            edit(h, id, None, |v| music::insert_rows(v, usize::MAX, 4));
        }
        if ui.button("+ 16 rows").clicked() {
            edit(h, id, None, |v| music::insert_rows(v, usize::MAX, 16));
        }
        if ui.add_enabled(rows > 1, egui::Button::new("Remove the last row")).clicked() {
            edit(h, id, None, |v| music::delete_row(v, rows - 1));
        }
        if is_music {
            ui.separator();
            if ui.add_enabled(chans.len() < CHANNEL_NAMES.len(), egui::Button::new("+ Channel")).clicked() {
                edit(h, id, None, music::add_channel);
            }
            if ui.add_enabled(chans.len() > 1, egui::Button::new("Remove the last channel")).clicked() {
                edit(h, id, None, music::remove_channel);
            }
        }
    });
    // How to fill a row: in the status bar while the pointer is on the rows (a cell's own
    // hint, drawn later, wins).
    crate::theme::hint_at(ui, ui.available_rect_before_wrap(), "A row: a note and an instrument (C4 lead), a note (C4), off, or - to hold. Down and Enter go to the next row; right-click a row number to preview from it, and more.");
    let first = errors.iter().enumerate().find_map(|(ch, e)| e.iter().enumerate().find_map(|(r, x)| x.as_ref().map(|x| (ch, r, x))));
    if let Some((ch, r, e)) = first {
        ui.colored_label(ui.visuals().error_fg_color, format!("{}, row {r}: {e}", names[ch]));
    }
    let err_colour = ui.visuals().error_fg_color;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new(("tracker", id)).striped(true).spacing(vec2(6.0, 2.0)).show(ui, |ui| {
            ui.label("");
            for n in &names {
                ui.strong(n);
            }
            ui.end_row();
            // One move a frame: the cell given the keyboard sees the same key press.
            let mut moved = false;
            for r in 0..rows {
                let here = playing == Some(r);
                let num = RichText::new(format!("{}{r:02}", if here { "▶" } else { " " })).monospace();
                let num = if here {
                    num.strong().color(BAR)
                } else if r % 4 == 0 {
                    num.strong()
                } else {
                    num.weak()
                };
                let resp = ui.add(egui::Label::new(num).sense(Sense::click())).on_hover_text("Right-click: preview from here, insert or delete a row");
                if here && st.follow_row != Some(r) {
                    // Keep the playing row in view, unless a cell is being typed in.
                    if !ui.memory(|m| m.focused().is_some()) {
                        resp.scroll_to_me(None);
                    }
                    st.follow_row = Some(r);
                }
                resp.context_menu(|ui| {
                    if ui.button("Preview from here").clicked() {
                        preview_from = Some(r);
                        ui.close();
                    }
                    if ui.button("Insert a row above").clicked() {
                        edit(h, id, None, |v| music::insert_rows(v, r, 1));
                        ui.close();
                    }
                    if ui.add_enabled(rows > 1, egui::Button::new("Delete this row")).clicked() {
                        edit(h, id, None, |v| music::delete_row(v, r));
                        ui.close();
                    }
                });
                for (ch, name) in names.iter().enumerate() {
                    let mut text = chans[ch].get(r).cloned().unwrap_or_default();
                    let err = errors[ch].get(r).cloned().flatten();
                    let mut te = TextEdit::singleline(&mut text).id(cell_id(id, ch, r)).desired_width(88.0).font(TextStyle::Monospace);
                    if err.is_some() {
                        te = te.text_color(err_colour);
                    }
                    let resp = ui.add_sized([96.0, 18.0], te).accessible_name(format!("{name} row {r}"));
                    let resp = match &err {
                        Some(e) => resp.on_hover_text(e),
                        None => resp,
                    };
                    if resp.changed() {
                        edit(h, id, Some(&format!("music:{id}:cell:{ch}:{r}")), |v| music::set_cell(v, ch, r, &text));
                    }
                    if st.focus == Some((ch, r)) {
                        resp.request_focus();
                        resp.scroll_to_me(None);
                        st.focus = None;
                    }
                    let (down, up) = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp)));
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if moved {
                    } else if (resp.has_focus() && down) || enter {
                        if r + 1 >= rows {
                            edit(h, id, None, |v| music::insert_rows(v, usize::MAX, 1));
                        }
                        st.focus = Some((ch, r + 1));
                        moved = true;
                    } else if resp.has_focus() && up && r > 0 {
                        st.focus = Some((ch, r - 1));
                        moved = true;
                    }
                }
                ui.end_row();
            }
        });
    });
    if playing.is_none() {
        st.follow_row = None;
    }
    preview_from
}

/// Where the pointer is on a canvas while the button is down on it, starting a new stroke
/// (one undo step) when it goes down.
fn stroke_at(st: &mut MusicUi, resp: &egui::Response, which: Canvas) -> Option<Pos2> {
    let down = resp.is_pointer_button_down_on();
    if !down {
        if st.painting.is_some_and(|(c, ..)| c == which) {
            st.painting = None;
        }
        return None;
    }
    if !st.painting.is_some_and(|(c, ..)| c == which) {
        st.stroke += 1;
    }
    resp.interact_pointer_pos()
}

/// Set step `k` to `level`, and the steps between it and the last one drawn in this stroke.
fn draw_line(st: &mut MusicUi, which: Canvas, k: usize, level: i64, values: &mut [i64]) {
    let (k0, l0) = match st.painting {
        Some((c, k0, l0)) if c == which => (k0, l0),
        _ => (k, level),
    };
    let (a, b) = (k0.min(k), k0.max(k));
    for (j, x) in values.iter_mut().enumerate().take(b + 1).skip(a) {
        *x = if b == a { level } else { l0 + ((level - l0) as f64 * (j as f64 - k0 as f64) / (k as f64 - k0 as f64)).round() as i64 };
    }
    st.painting = Some((which, k, level));
}

/// Use the instrument name being typed, if it changed (renaming the rows that name it).
fn commit_rename(h: &mut History, st: &mut MusicUi, id: &str) {
    let (Some(old), Some(new)) = (st.inst.clone(), st.rename.take()) else { return };
    if old == new {
        return;
    }
    let mut result = Ok(());
    edit(h, id, None, |v| result = music::rename_instrument(v, &old, &new));
    match result {
        Ok(()) => st.inst = Some(new),
        Err(e) => st.problem = Some(e),
    }
}

fn instruments(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, noise: bool) {
    ui.horizontal(|ui| {
        ui.heading("Instruments");
        if ui.small_button("+ Instrument").clicked() {
            commit_rename(h, st, id);
            let mut name = None;
            edit(h, id, None, |v| name = Some(music::add_instrument(v)));
            st.inst = name;
        }
    });
    let ids = music::instrument_ids(v);
    if !st.inst.as_ref().is_some_and(|i| ids.contains(i)) {
        st.inst = ids.first().cloned();
        st.rename = None;
    }
    ui.horizontal_wrapped(|ui| {
        for i in &ids {
            let uses = music::instrument_uses(v, i);
            if ui.selectable_label(st.inst.as_ref() == Some(i), i).on_hover_text(format!("Named in {uses} row(s)")).clicked() {
                commit_rename(h, st, id); // leaving the name field this way still renames
                st.inst = Some(i.clone());
            }
        }
    });
    let Some(inst) = st.inst.clone() else {
        ui.weak("No instruments yet: a note needs one.");
        return;
    };
    ui.separator();

    // Its name: used when the field is left, renaming the rows that name it too.
    ui.horizontal(|ui| {
        let l = ui.label("Instrument name").id;
        let buf = st.rename.get_or_insert_with(|| inst.clone());
        let r = ui.add(TextEdit::singleline(buf).desired_width(96.0)).labelled_by(l);
        let typed = buf.clone();
        if r.lost_focus() {
            commit_rename(h, st, id);
        } else if !r.has_focus() {
            st.rename = None;
        } else if let Err(e) = music::check_instrument_name(v, Some(&inst), &typed) {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if crate::theme::danger(ui, "Delete instrument").on_hover_text("Only when no row names it").clicked() {
            let mut result = Ok(());
            edit(h, id, None, |v| result = music::delete_instrument(v, &inst));
            st.problem = result.err();
        }
    });

    // The waveform: 32 steps, -8 to 7, a bar from the middle each.
    ui.strong("Waveform");
    if noise {
        ui.weak("(The noise channel plays only the volume.)");
    }
    let wave = music::wave(v, &inst);
    let levels = (WAVE_MAX - WAVE_MIN + 1) as f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(WAVE_STEPS as f32 * WAVE_CELL.x, levels * WAVE_CELL.y), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Waveform (draw on it)"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BACKDROP);
    let row_top = |l: i64| rect.top() + (WAVE_MAX as i64 - l) as f32 * WAVE_CELL.y;
    let mid = row_top(-1);
    for (k, &l) in wave.iter().enumerate() {
        let x = rect.left() + k as f32 * WAVE_CELL.x;
        let (top, bottom) = if l >= 0 { (row_top(l as i64), mid) } else { (mid, row_top(l as i64) + WAVE_CELL.y) };
        painter.rect_filled(Rect::from_min_max(Pos2::new(x + 1.0, top), Pos2::new(x + WAVE_CELL.x - 1.0, bottom)), 0.0, BAR);
    }
    painter.line_segment([Pos2::new(rect.left(), mid), Pos2::new(rect.right(), mid)], Stroke::new(1.0, Color32::from_gray(90)));
    if let Some(pos) = stroke_at(st, &resp, Canvas::Wave) {
        let k = (((pos.x - rect.left()) / WAVE_CELL.x).floor() as i64).clamp(0, WAVE_STEPS as i64 - 1) as usize;
        let l = (WAVE_MAX as i64 - ((pos.y - rect.top()) / WAVE_CELL.y).floor() as i64).clamp(WAVE_MIN as i64, WAVE_MAX as i64);
        let mut values: Vec<i64> = wave.iter().map(|&x| x as i64).collect();
        draw_line(st, Canvas::Wave, k, l, &mut values);
        let w: Vec<i8> = values.iter().map(|&x| x as i8).collect();
        edit(h, id, Some(&format!("music:{id}:wave:{inst}:{}", st.stroke)), |v| music::set_wave(v, &inst, &w));
    }
    ui.horizontal(|ui| {
        for name in music::PRESETS {
            if ui.small_button(name).clicked() {
                edit(h, id, None, |v| music::set_wave(v, &inst, &music::preset(name)));
            }
        }
    });

    // The volume envelope: a level a tick, the last held.
    ui.add_space(6.0);
    // (A hand-edited file may have no levels: the build says so; drawing starts one.)
    let vol = Some(music::volume(v, &inst)).filter(|l| !l.is_empty()).unwrap_or(vec![VOLUME_MAX]);
    ui.horizontal(|ui| {
        ui.strong("Volume");
        let l = ui.label("Length (ticks)").id;
        let mut n = vol.len();
        if ui.add(egui::DragValue::new(&mut n).range(1..=ENVELOPE_MAX)).labelled_by(l).on_hover_text("How many ticks (1/60 s) it changes for").changed() {
            edit(h, id, Some(&format!("music:{id}:vlen:{inst}")), |v| music::set_volume(v, &inst, &music::resize_envelope(&music::volume(v, &inst), n)));
        }
    });
    let (rect, resp) = ui.allocate_exact_size(vec2(VOLUME_W, VOLUME_H), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Volume envelope (draw on it)"));
    let resp = resp.on_hover_text("The level a tick from the note's start; the last one holds until the next note");
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BACKDROP);
    let col = VOLUME_W / vol.len().max(1) as f32;
    for (k, &l) in vol.iter().enumerate() {
        let top = rect.bottom() - VOLUME_H * l as f32 / VOLUME_MAX as f32;
        let x = rect.left() + k as f32 * col;
        painter.rect_filled(Rect::from_min_max(Pos2::new(x + 1.0, top), Pos2::new(x + col - 1.0, rect.bottom())), 0.0, BAR);
    }
    if let Some(pos) = stroke_at(st, &resp, Canvas::Volume) {
        let k = (((pos.x - rect.left()) / col).floor() as i64).clamp(0, vol.len() as i64 - 1) as usize;
        let l = ((VOLUME_MAX as f32 * (rect.bottom() - pos.y) / VOLUME_H).round() as i64).clamp(0, VOLUME_MAX as i64);
        let mut values: Vec<i64> = vol.iter().map(|&x| x as i64).collect();
        draw_line(st, Canvas::Volume, k, l, &mut values);
        let levels: Vec<u8> = values.iter().map(|&x| x as u8).collect();
        edit(h, id, Some(&format!("music:{id}:volume:{inst}:{}", st.stroke)), |v| music::set_volume(v, &inst, &levels));
    }
    ui.horizontal(|ui| {
        let presets: [(&str, Vec<u8>); 4] = [
            ("Steady", vec![24]),
            ("Fade", (0..12).map(|k| 24 - 2 * k).collect()),
            ("Pluck", vec![31, 24, 18, 13, 9, 6, 4, 2, 1, 0]),
            ("Swell", (1..=8).map(|k| 3 * k).collect()),
        ];
        for (name, levels) in presets {
            if ui.small_button(name).clicked() {
                edit(h, id, None, |v| music::set_volume(v, &inst, &levels));
            }
        }
    });
}

/// Sound key `m` with the instrument being edited on the piano's channel (until let go).
pub(crate) fn sound_key(st: &mut MusicUi, v: &Value, m: u8, now: f64) {
    let (Some(i), Ok(period)) = (st.inst.clone(), gc_studio::sound::period(&note_name(m))) else { return };
    let mut wave = [0i8; 32];
    for (k, w) in music::wave(v, &i).into_iter().take(32).enumerate() {
        wave[k] = w;
    }
    st.piano.push(PianoEvent::On { ch: st.piano_ch, midi: m, period, wave, levels: music::volume(v, &i) });
    st.held = Some(m);
    st.pressed_at = now;
}

/// The computer's keys that play the piano, from C up: the home row the white keys, the row
/// above the black ones, an octave and a half.
const KB_KEYS: [(egui::Key, &str); 17] = {
    use egui::Key::*;
    [
        (A, "A"),
        (W, "W"),
        (S, "S"),
        (E, "E"),
        (D, "D"),
        (F, "F"),
        (T, "T"),
        (G, "G"),
        (Y, "Y"),
        (H, "H"),
        (U, "U"),
        (J, "J"),
        (K, "K"),
        (O, "O"),
        (L, "L"),
        (P, "P"),
        (Semicolon, ";"),
    ]
};

/// The note A plays in octave `o`.
fn kb_base(o: u8) -> u8 {
    12 * (o + 1)
}

/// The computer's keyboard as the piano's keys (when it's on, and no text field has the
/// keyboard): its piano keys taken from the input, pressed and let go as MIDI keys are; Z and
/// X move the octave (C2 to C6 for A, so every key is on the piano). Keys with Ctrl, Alt or
/// Shift are left alone (Shift and a letter is the score's chord). Turned off or the window
/// left, keys held are let go.
fn keyboard_keys(ui: &mut Ui, st: &mut MusicUi) -> Vec<Msg> {
    let mut out = vec![];
    let let_go = |st: &mut MusicUi, out: &mut Vec<Msg>| out.extend(st.kb_down.drain(..).map(|(_, m)| Msg::Off(m)));
    if !st.kb_piano {
        let_go(st, &mut out);
        return out;
    }
    let ctx = ui.ctx().clone();
    let typing = ctx.memory(|m| m.focused()).is_some_and(|id| egui::text_edit::TextEditState::load(&ctx, id).is_some());
    ui.input_mut(|i| {
        i.events.retain(|e| match e {
            egui::Event::WindowFocused(false) => {
                let_go(st, &mut out);
                true
            }
            egui::Event::Key { key, pressed, repeat, modifiers, .. } if !typing && !(modifiers.ctrl || modifiers.alt || modifiers.command || modifiers.mac_cmd || modifiers.shift) => {
                if let Some(semi) = KB_KEYS.iter().position(|k| k.0 == *key) {
                    if *pressed && !*repeat && !st.kb_down.iter().any(|d| d.0 == *key) {
                        let m = kb_base(st.kb_octave) + semi as u8;
                        st.kb_down.push((*key, m));
                        out.push(Msg::On(m));
                    } else if !*pressed && let Some(p) = st.kb_down.iter().position(|d| d.0 == *key) {
                        out.push(Msg::Off(st.kb_down.remove(p).1));
                    }
                    false
                } else if matches!(key, egui::Key::Z | egui::Key::X) {
                    if *pressed && !*repeat {
                        st.kb_octave = if *key == egui::Key::Z { st.kb_octave.saturating_sub(1).max(2) } else { (st.kb_octave + 1).min(6) };
                    }
                    false
                } else {
                    true
                }
            }
            _ => true,
        })
    });
    out
}

/// The MIDI keyboard to play the piano with: the first one found (looked for again while
/// none is plugged in), one by name, or none.
fn midi_keyboard(ui: &mut Ui, midi: &mut MidiIn) {
    let now = ui.input(|i| i.time);
    midi.keep(ui.ctx(), now);
    let l = ui.weak("MIDI keyboard").id;
    let shown = match (&midi.choice, midi.connected()) {
        (Choice::Off, _) => "None".to_owned(),
        (_, Some(n)) => n.to_owned(),
        (Choice::Port(p), None) => format!("{p} (not found)"),
        (Choice::First, None) => "None found".to_owned(),
    };
    let mut pick = None;
    let r = egui::ComboBox::from_id_salt("midi-keyboard").selected_text(shown).show_ui(ui, |ui| {
        if ui.selectable_label(midi.choice == Choice::First, "The first one found").clicked() {
            pick = Some(Choice::First);
        }
        for p in midi.ports.clone() {
            if ui.selectable_label(midi.choice == Choice::Port(p.clone()), &p).clicked() {
                pick = Some(Choice::Port(p));
            }
        }
        if ui.selectable_label(midi.choice == Choice::Off, "None").clicked() {
            pick = Some(Choice::Off);
        }
    });
    r.response.labelled_by(l).on_hover_text(match &midi.error {
        Some(e) => format!("Couldn't open it: {e}"),
        None => "A MIDI keyboard plays the piano, and writes notes on the score while writing (N)".to_owned(),
    });
    if let Some(c) = pick {
        midi.choose(c, ui.ctx());
    }
}

/// The piano, C2 to C7: a key held sounds the instrument being edited on the chosen channel
/// until it's let go (a click sounds it for a moment); keys the chip can't reach are greyed.
/// While music plays, the keys each channel is playing light in its colour.
fn piano(ui: &mut Ui, st: &mut MusicUi, v: &Value, is_music: bool, playing: Option<usize>, midi: &mut MidiIn) {
    let inst = st.inst.clone();
    let channels = if is_music { 3 } else { 1 };
    let fixed = (!is_music).then(|| v["channel"].as_u64().unwrap_or(0).min(2) as usize);
    if let Some(c) = fixed {
        st.piano_ch = c;
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("PIANO").small().weak());
        let l = match &inst {
            Some(i) => ui.weak(format!("Plays {i}, the instrument being edited, on")),
            None => ui.weak("Add an instrument to play it on"),
        }
        .id;
        if fixed.is_none() {
            egui::ComboBox::from_id_salt("piano-channel")
                .selected_text(CHANNEL_NAMES[st.piano_ch])
                .show_ui(ui, |ui| {
                    for (c, n) in CHANNEL_NAMES.iter().enumerate().take(channels) {
                        ui.selectable_value(&mut st.piano_ch, c, *n);
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text("The channel the piano sounds on (Noise plays a timbre, not a pitch)");
        } else {
            ui.weak(CHANNEL_NAMES[st.piano_ch]);
        }
    });
    // What else plays it: a MIDI keyboard, and the computer's.
    ui.horizontal(|ui| {
        midi_keyboard(ui, midi);
        ui.add_space(12.0);
        ui.toggle_value(&mut st.kb_piano, "Keyboard as piano").on_hover_text(
            "The computer's keyboard plays the piano: A S D F G H J K L ; the white keys, W E T Y U O P the black ones, Z and X an octave down and up. Off, the letters are the score's",
        );
        if st.kb_piano {
            ui.weak(format!("A is C{}", st.kb_octave));
        }
    });
    // What each channel plays now (not the ones Preview leaves silent).
    let muted = st.muted();
    let lit: Vec<Option<u8>> = playing
        .map(|r| sounding_at(&music::channels(v), r).into_iter().enumerate().map(|(c, n)| n.filter(|_| !(is_music && muted.get(c) == Some(&true)))).collect())
        .unwrap_or_default();
    let white_w = 16.0;
    let whites = (PIANO_LOW..=PIANO_HIGH).filter(|m| !NAMES[*m as usize % 12].contains('#')).count();
    let (area, _) = ui.allocate_exact_size(vec2(whites as f32 * white_w, 64.0), Sense::hover());
    // Keys and where they are: the white ones first, the black ones over them.
    let mut keys: Vec<(u8, Rect, bool)> = vec![];
    let mut x = area.left();
    for m in PIANO_LOW..=PIANO_HIGH {
        if NAMES[m as usize % 12].contains('#') {
            keys.push((m, Rect::from_min_size(Pos2::new(x - 5.0, area.top()), vec2(10.0, 40.0)), true));
        } else {
            keys.push((m, Rect::from_min_size(Pos2::new(x, area.top()), vec2(white_w, 64.0)), false));
            x += white_w;
        }
    }
    keys.sort_by_key(|k| k.2);
    let now = ui.input(|i| i.time);
    let mut down: Option<u8> = None;
    let mut clicked: Option<u8> = None;
    let painter = ui.painter_at(area.expand(1.0));
    st.keys.clear();
    for (m, r, black) in &keys {
        let name = note_name(*m);
        let period = gc_studio::sound::period(&name).ok();
        let usable = period.is_some() && inst.is_some();
        let resp = ui.interact(*r, egui::Id::unique(("piano-key", *m)), if usable { Sense::click_and_drag() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, usable, &name));
        if resp.is_pointer_button_down_on() {
            down = Some(*m);
        }
        if resp.clicked() {
            clicked = Some(*m);
        }
        let mut fill = if *black { Color32::from_gray(20) } else { Color32::from_gray(235) };
        if period.is_none() {
            fill = if *black { Color32::from_gray(70) } else { Color32::from_gray(140) };
        }
        if let Some(c) = lit.iter().position(|n| *n == Some(*m)) {
            fill = CHANNEL_COLOURS[c];
        }
        if st.held == Some(*m) {
            fill = CHANNEL_COLOURS[st.piano_ch].gamma_multiply(0.8);
        }
        painter.rect_filled(*r, 2.0, fill);
        painter.rect_stroke(*r, 2.0, Stroke::new(1.0, Color32::from_gray(60)), egui::StrokeKind::Inside);
        if *m % 12 == 0 {
            painter.text(r.center_bottom() - vec2(0.0, 4.0), egui::Align2::CENTER_BOTTOM, &name, egui::FontId::proportional(9.0), Color32::from_gray(80));
        }
        // The computer's key that plays it.
        if st.kb_piano
            && let Some(k) = (*m as usize).checked_sub(kb_base(st.kb_octave) as usize).and_then(|i| KB_KEYS.get(i))
        {
            let (y, colour) = if *black { (r.bottom() - 3.0, Color32::from_gray(200)) } else { (r.bottom() - 16.0, Color32::from_rgb(0x2a, 0x6a, 0xb0)) };
            painter.text(Pos2::new(r.center().x, y), egui::Align2::CENTER_BOTTOM, k.1, egui::FontId::proportional(9.0), colour);
        }
        st.keys.push((*m, *r));
    }
    // A key pressed sounds; on the score, writing (not recording), it's also written at the
    // cursor.
    let start = |st: &mut MusicUi, m: u8| {
        sound_key(st, v, m, now);
        if st.writing && st.view == View::Score && !st.recording {
            st.step_keys.push(m);
        }
    };
    // Recording: the row playing, the meter for Snap, and where the rows go round.
    let rec = playing.filter(|_| st.recording && is_music);
    if rec.is_some() {
        st.rec_row = rec;
    }
    let meter = crate::score::Meter::of(v);
    let rec_end = st.looped.map_or(music::row_count(v), |l| l.1);
    // The MIDI keyboard: the last key held sounds (the channel plays one note), and goes back
    // to one still held when it's let go. Each key pressed is written, as from the piano.
    let mut msgs = midi.take();
    msgs.extend(keyboard_keys(ui, st));
    if !msgs.is_empty() {
        ui.ctx().request_repaint(); // the keys were drawn before these
    }
    for msg in msgs {
        match msg {
            Msg::On(m) => {
                st.midi_down.retain(|k| *k != m);
                st.midi_down.push(m);
                if gc_studio::sound::period(&note_name(m)).is_ok() {
                    start(st, m);
                    st.release_at = None;
                    // Recording: the key before ends here, this one starts.
                    if let Some(r) = rec {
                        st.rec_close(r, rec_end, &meter);
                        st.rec_open = Some((m, r));
                    }
                }
            }
            Msg::Off(m) => {
                st.midi_down.retain(|k| *k != m);
                // Recording: let go, it ends; a key still held sounds again from here.
                if let Some(r) = rec
                    && st.rec_open.is_some_and(|o| o.0 == m)
                {
                    st.rec_close(r, rec_end, &meter);
                    if let Some(&k) = st.midi_down.last().filter(|k| gc_studio::sound::period(&note_name(**k)).is_ok()) {
                        st.rec_open = Some((k, r));
                    }
                }
                if st.held == Some(m) {
                    match st.midi_down.last() {
                        Some(&k) if gc_studio::sound::period(&note_name(k)).is_ok() => sound_key(st, v, k, now),
                        _ => st.release_at = Some(now.max(st.pressed_at + MIN_NOTE)),
                    }
                }
            }
        }
    }
    // Held with the pointer: from the press to the release, but at least MIN_NOTE.
    let mut let_go = false;
    match (down, st.held) {
        (Some(m), Some(h)) if m == h => st.release_at = None,
        (Some(m), _) => {
            start(st, m);
            st.release_at = None;
        }
        (None, Some(h)) if st.release_at.is_none() && !st.midi_down.contains(&h) => {
            st.release_at = Some(st.pressed_at + MIN_NOTE);
            let_go = true;
        }
        _ => {}
    }
    // Clicked without a press (the keyboard, a screen reader): a moment's note.
    if let Some(m) = clicked
        && down.is_none()
        && !let_go
        && st.held != Some(m)
    {
        start(st, m);
        st.release_at = Some(now + MIN_NOTE);
    }
    if let Some(t) = st.release_at {
        if now >= t {
            st.piano.push(PianoEvent::Off { ch: st.piano_ch });
            st.held = None;
            st.release_at = None;
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(t - now));
        }
    }
    ui.add_space(4.0);
}

/// The piano roll: time across (a column a row), pitch up and down (C2 to C7), each channel's
/// notes in its colour. The piano's channel is the one edited (the others are shown faintly):
/// click an empty place to add a note there (as long as `roll_len`, the instrument being
/// edited), drag a note to move it, drag its right end to lengthen or shorten it, right-click
/// it to delete it. Each is one undo step, and a note added or moved sounds.
fn roll_view(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, is_music: bool, playing: Option<usize>) {
    let chans = music::channels(v);
    let ch = if is_music { st.piano_ch.min(chans.len().saturating_sub(1)) } else { 0 };
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("Editing {} (choose the channel beside the piano).", if is_music { CHANNEL_NAMES[ch] } else { "the effect" }));
        let l = ui.label("New notes last").id;
        ui.add(egui::DragValue::new(&mut st.roll_len).range(1..=64).suffix(" rows")).labelled_by(l);
        ui.separator();
        let l = ui.label("Snap to").id;
        egui::ComboBox::from_id_salt(("roll-snap", id))
            .selected_text(st.roll_snap.name())
            .show_ui(ui, |ui| {
                for s in Snap::ALL {
                    ui.selectable_value(&mut st.roll_snap, s, s.name());
                }
            })
            .response
            .labelled_by(l)
            .on_hover_text("Where notes start and end when you add, move or lengthen them");
        ui.separator();
        ui.horizontal(|ui| {
            if crate::theme::icon_button_tip(ui, crate::icons::ZOOM_OUT, "Zoom out", "Zoom out: narrower (Ctrl and the mouse wheel)").clicked() {
                st.roll_zoom = (st.roll_zoom / 1.5).max(ROLL_ZOOM.0);
            }
            ui.weak(format!("{:.0}%", st.roll_zoom * 100.0));
            if crate::theme::icon_button_tip(ui, crate::icons::ZOOM_IN, "Zoom in", "Zoom in: wider (Ctrl and the mouse wheel)").clicked() {
                st.roll_zoom = (st.roll_zoom * 1.5).min(ROLL_ZOOM.1);
            }
        });
    });
    let meter = crate::score::Meter::of(v);
    let grid_rows = st.roll_snap.rows(&meter);
    let roll_w = ROLL_W * st.roll_zoom;
    if st.inst.is_none() {
        ui.colored_label(ui.visuals().error_fg_color, "Add an instrument first: a note needs one.");
    }
    let rows = music::row_count(v).max(1);
    let shown = rows + 16; // room to add notes after the end
    let keys = (PIANO_HIGH - PIANO_LOW + 1) as usize;
    let now = ui.input(|i| i.time);
    egui::ScrollArea::both().auto_shrink(false).id_salt(("roll", id)).show(ui, |ui| {
        let size = vec2(ROLL_GUTTER + shown as f32 * roll_w, keys as f32 * ROLL_H);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let grid = Rect::from_min_max(Pos2::new(area.left() + ROLL_GUTTER, area.top()), area.max);
        let resp = ui.interact(grid, egui::Id::unique(("roll-grid", id)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Notes (the piano roll)"));
        let resp = crate::theme::hint(resp, "Click to add a note, click a note to select it (Shift for more), drag it to move it (the selection moves together), drag its end to make it longer, right-click it to delete it.");
        st.roll_at = Some((grid.min, roll_w, ROLL_H));
        // Ctrl and the wheel zoom (from the next frame).
        let zd = ui.input(|i| i.zoom_delta());
        if resp.hovered() && zd != 1.0 {
            st.roll_zoom = (st.roll_zoom * zd).clamp(ROLL_ZOOM.0, ROLL_ZOOM.1);
            ui.ctx().request_repaint();
        }
        let painter = ui.painter_at(area);
        let y_of = |m: u8| grid.top() + (PIANO_HIGH - m) as f32 * ROLL_H;
        let x_of = |r: usize| grid.left() + r as f32 * roll_w;
        let at = |p: Pos2| -> (i64, u8) {
            let r = ((p.x - grid.left()) / roll_w).floor() as i64;
            let k = ((p.y - grid.top()) / ROLL_H).floor().clamp(0.0, keys as f32 - 1.0) as u8;
            (r, PIANO_HIGH - k)
        };
        // The keys' rows and the beats.
        painter.rect_filled(area, 0.0, BACKDROP);
        for m in PIANO_LOW..=PIANO_HIGH {
            let y = y_of(m);
            let black = NAMES[m as usize % 12].contains('#');
            if black {
                painter.rect_filled(Rect::from_min_size(Pos2::new(grid.left(), y), vec2(grid.width(), ROLL_H)), 0.0, Color32::from_rgb(0x16, 0x1b, 0x18));
            }
            if m % 12 == 0 {
                painter.line_segment([Pos2::new(grid.left(), y + ROLL_H), Pos2::new(grid.right(), y + ROLL_H)], Stroke::new(1.0, Color32::from_gray(60)));
                painter.text(Pos2::new(area.left() + 2.0, y + ROLL_H / 2.0), egui::Align2::LEFT_CENTER, note_name(m), egui::FontId::proportional(10.0), Color32::from_gray(150));
            }
        }
        for r in 0..=shown {
            let strong = r % meter.bar() == 0;
            if r % meter.beat() == 0 {
                let c = if strong { Color32::from_gray(80) } else { Color32::from_gray(48) };
                painter.line_segment([Pos2::new(x_of(r), grid.top()), Pos2::new(x_of(r), grid.bottom())], Stroke::new(1.0, c));
            }
        }
        painter.rect_filled(Rect::from_min_max(Pos2::new(x_of(rows), grid.top()), grid.max), 0.0, Color32::from_black_alpha(70));
        // Loop selection: the rows Preview repeats, shaded.
        if let Some((a, b)) = st.loop_range(v).filter(|_| is_music) {
            painter.rect_filled(Rect::from_min_max(Pos2::new(x_of(a), grid.top()), Pos2::new(x_of(b), grid.bottom())), 0.0, BAR.gamma_multiply(0.12));
        }
        // The notes: the other channels faintly, then the one edited.
        let note_rect = |n: &crate::roll::Note| {
            Rect::from_min_size(Pos2::new(x_of(n.start), y_of(n.midi)), vec2(n.len as f32 * roll_w, ROLL_H)).shrink2(vec2(0.5, 0.5))
        };
        for (c, rws) in chans.iter().enumerate() {
            if c == ch {
                continue;
            }
            for n in crate::roll::notes(rws) {
                painter.rect_filled(note_rect(&n), 2.0, CHANNEL_COLOURS[c.min(2)].gamma_multiply(0.35));
            }
        }
        let notes = crate::roll::channel_notes(v, ch);
        let colour = CHANNEL_COLOURS[if is_music { ch.min(2) } else { 0 }];
        let hit = |p: Pos2| notes.iter().position(|n| note_rect(n).contains(p));
        for (k, n) in notes.iter().enumerate() {
            let r = note_rect(n);
            let dragged = matches!(st.roll_drag, Some(RollDrag::Move { k: j, .. } | RollDrag::Resize { k: j }) if j == k);
            painter.rect_filled(r, 2.0, if dragged { colour.gamma_multiply(0.4) } else { colour });
            if st.score_sel.contains(&(ch, n.start)) {
                painter.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
            }
            if n.named
                && let Some(i) = &n.inst
                && r.width() > 24.0
            {
                painter.text(r.left_center() + vec2(3.0, 0.0), egui::Align2::LEFT_CENTER, i, egui::FontId::proportional(8.0), Color32::BLACK);
            }
            painter.rect_filled(Rect::from_min_max(Pos2::new(r.right() - 3.0, r.top() + 1.0), Pos2::new(r.right() - 1.0, r.bottom() - 1.0)), 0.0, Color32::from_black_alpha(90));
        }
        if let Some(r) = playing {
            painter.line_segment([Pos2::new(x_of(r) + roll_w / 2.0, grid.top()), Pos2::new(x_of(r) + roll_w / 2.0, grid.bottom())], Stroke::new(2.0, BAR));
        }

        // Dragging: where it would go, shown as it moves; done on release.
        let pos = resp.interact_pointer_pos().or(resp.hover_pos());
        // Where the button went down: by the time it counts as a drag the pointer has moved.
        if resp.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
            && let Some(k) = hit(p)
        {
            let r = note_rect(&notes[k]);
            st.roll_drag = Some(if p.x > r.right() - 5.0 {
                RollDrag::Resize { k }
            } else {
                RollDrag::Move { k, grab: at(p).0 - notes[k].start as i64 }
            });
        }
        // A note dragged takes the notes selected with it (on this channel), if it's one of them.
        let group = |k: usize| -> Vec<usize> {
            let s = notes[k].start;
            if st.score_sel.contains(&(ch, s)) { st.score_sel.iter().filter(|q| q.0 == ch).map(|q| q.1).collect() } else { vec![s] }
        };
        // Where the dragged note goes (its start snapped), or its new length (its end snapped).
        let target = |d: RollDrag, p: Pos2| -> Option<crate::roll::Note> {
            let (r, m) = at(p);
            match d {
                RollDrag::Move { k, grab } => notes.get(k).map(|n| crate::roll::Note { start: snap_round(r - grab, grid_rows).max(0) as usize, midi: m, ..n.clone() }),
                RollDrag::Resize { k } => notes.get(k).map(|n| {
                    let end = if grid_rows > 1 { snap_round(r + 1, grid_rows) } else { r + 1 };
                    crate::roll::Note { len: (end - n.start as i64).max(1) as usize, ..n.clone() }
                }),
            }
        };
        if let (Some(d), Some(p)) = (st.roll_drag, pos)
            && let Some(n) = target(d, p)
        {
            let outline = |r: Rect| {
                painter.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
            };
            match d {
                RollDrag::Move { k, .. } => {
                    let (by, semis) = (n.start as i64 - notes[k].start as i64, n.midi as i32 - notes[k].midi as i32);
                    let g = group(k);
                    let by = by.max(-(g.iter().copied().min().unwrap_or(0) as i64));
                    for m in notes.iter().filter(|m| g.contains(&m.start)) {
                        outline(note_rect(&crate::roll::Note { start: (m.start as i64 + by) as usize, midi: (m.midi as i32 + semis).clamp(0, 127) as u8, ..m.clone() }));
                    }
                }
                RollDrag::Resize { .. } => outline(note_rect(&n)),
            }
        }
        if resp.drag_stopped()
            && let Some(d) = st.roll_drag.take()
            && let Some(p) = pos
            && let Some(n) = target(d, p)
        {
            match d {
                RollDrag::Move { k, .. } => {
                    if (n.start, n.midi) != (notes[k].start, notes[k].midi) {
                        let g = group(k);
                        let (by, semis) = (n.start as i64 - notes[k].start as i64, n.midi as i32 - notes[k].midi as i32);
                        let mut moved = vec![];
                        edit(h, id, None, |v| moved = crate::roll::move_notes(v, ch, &g, by, semis));
                        // The selection moves with them (the same selection as the score's).
                        if st.score_sel.contains(&(ch, notes[k].start)) {
                            st.score_sel.retain(|q| q.0 != ch);
                            st.score_sel.extend(moved.iter().map(|&r| (ch, r)));
                        }
                        sound_key(st, v, n.midi, now);
                        st.release_at = Some(now + MIN_NOTE);
                    }
                }
                RollDrag::Resize { k } => {
                    if n.len != notes[k].len {
                        edit(h, id, None, |v| crate::roll::resize(v, ch, k, n.len));
                    }
                }
            }
        }
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let shift = ui.input(|i| i.modifiers.shift || i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { modifiers, .. } if modifiers.shift)));
            match hit(p) {
                Some(k) => {
                    // Select it (Shift: add it or take it away), the score's selection too.
                    let q = (ch, notes[k].start);
                    if !shift {
                        st.score_sel = vec![q];
                    } else if let Some(j) = st.score_sel.iter().position(|x| *x == q) {
                        st.score_sel.remove(j);
                    } else {
                        st.score_sel.push(q);
                    }
                    st.cursor = q;
                    sound_key(st, v, notes[k].midi, now);
                    st.release_at = Some(now + MIN_NOTE);
                }
                None => {
                    let (r, m) = at(p);
                    // A click starts the note at the place it snaps to at or before it.
                    let r = r.div_euclid(grid_rows as i64) * grid_rows as i64;
                    if r >= 0 {
                        st.score_sel.clear();
                        st.cursor = (ch, r as usize);
                    }
                    if r >= 0
                        && let Some(inst) = st.inst.clone()
                    {
                        let len = st.roll_len;
                        edit(h, id, None, |v| crate::roll::add(v, ch, r as usize, len, m, Some(&inst)));
                        sound_key(st, v, m, now);
                        st.release_at = Some(now + MIN_NOTE);
                    }
                }
            }
        }
        if resp.secondary_clicked()
            && let Some(p) = resp.interact_pointer_pos()
            && let Some(k) = hit(p)
        {
            edit(h, id, None, |v| crate::roll::delete(v, ch, k));
            st.score_sel.retain(|q| *q != (ch, notes[k].start));
        }
        if let Some(p) = resp.hover_pos()
            && st.roll_drag.is_none()
        {
            let over = hit(p).map(|k| note_rect(&notes[k]));
            if over.is_some_and(|r| p.x > r.right() - 5.0) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else if over.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_mutes_and_what_sounds() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(70), "A#4");
        assert_eq!([note_midi("C4 lead"), note_midi("A4"), note_midi("F#3"), note_midi("Bb5"), note_midi("off"), note_midi("-")], [Some(60), Some(69), Some(54), Some(82), None, None]);
        let chans: Vec<Vec<String>> = [vec!["C4 lead", "-", "E4", "off", "-"], vec!["C3 bass", "", "-", "-", "G2"]].iter().map(|c| c.iter().map(|s| s.to_string()).collect()).collect();
        assert_eq!(sounding_at(&chans, 1), [Some(60), Some(48)]);
        assert_eq!(sounding_at(&chans, 2), [Some(64), Some(48)]);
        assert_eq!(sounding_at(&chans, 4), [None, Some(43)]);
        let mut st = MusicUi::new("m");
        st.mute[1] = true;
        assert_eq!(st.muted(), [false, true, false]);
        st.solo[0] = true;
        assert_eq!(st.muted(), [false, true, true], "soloing the first leaves only it");
        st.solo[1] = true;
        assert_eq!(st.muted(), [false, true, true], "muted wins");
        for m in PIANO_LOW..=PIANO_HIGH {
            assert!(gc_studio::sound::period(&note_name(m)).is_ok(), "{} is on the chip", note_name(m));
        }
    }
}
