//! Drawing the score (`score.rs`): a stave a channel, one long line that scrolls, painted with
//! the Bravura font (SMuFL glyphs, SIL Open Font License, `fonts/`): clefs, the time
//! signature, noteheads, stems, flags, beams within a beat, dots, ties, ledger lines and
//! sharps (in C major, once a bar). Notes take their instrument's colour, and are red where
//! the chip can't play them. The noise channel is one line, its instruments named as drums
//! (kick, snare...): each has a height on the line, the lowest-pitched lowest, and the names
//! above it say which, from the top. While Preview plays, a line marks the row playing and
//! the score follows it; with Loop selection on, the rows it repeats are shaded. Spacing
//! follows the notes' lengths, the same in every stave, so the beats line up.
//!
//! Writing (N): letters write notes at a cursor in the nearest octave, as long as the palette
//! says, Shift and a letter a note over the last on the other tone channel; a click writes
//! at the pointer's place, a piano key at the cursor. A note dragged moves (with the notes
//! selected, if it's one), up and down in pitch and across by the note value. Notes
//! selected by clicking move with
//! Up and Down and go with Delete; cut, copy and paste them (the system's clipboard, as
//! `roll::Clip`'s text, so they paste into other music), pasted at the cursor. The edits are
//! `roll.rs`'s, each one undo step. Ctrl+D (Duplicate bar) plays the bars holding the
//! selection, or the cursor, twice (`roll::duplicate`).

use egui::epaint::CubicBezierShape;
use egui::{Color32, FontFamily, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, vec2};
use serde_json::Value;

use crate::music::{self, CHANNEL_NAMES};
use crate::history::History;
use crate::music_ui::{BAR, CHANNEL_COLOURS, MIN_NOTE, MusicUi, edit, note_name, sound_key};
use crate::roll;
use crate::score::{self, Clef, Meter, Staff};

/// The music font's family name.
pub const FAMILY: &str = "Bravura";

/// Install the music font (once: again does nothing).
pub fn add_font(ctx: &egui::Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    ctx.add_font(FontInsert::new(
        FAMILY,
        egui::FontData::from_static(include_bytes!("../fonts/Bravura.otf")),
        vec![InsertFontFamily { family: FontFamily::Name(FAMILY.into()), priority: FontPriority::Highest }],
    ));
}

// SMuFL code points.
const G_CLEF: char = '\u{E050}';
const F_CLEF: char = '\u{E062}';
const PERCUSSION_CLEF: char = '\u{E069}';
const HEADS: [char; 3] = ['\u{E0A2}', '\u{E0A3}', '\u{E0A4}']; // whole, half, black
const X_HEADS: [char; 3] = ['\u{E0A7}', '\u{E0A8}', '\u{E0A9}'];
const FLAGS_UP: [char; 4] = ['\u{E240}', '\u{E242}', '\u{E244}', '\u{E246}'];
const FLAGS_DOWN: [char; 4] = ['\u{E241}', '\u{E243}', '\u{E245}', '\u{E247}'];
const RESTS: [char; 7] = ['\u{E4E3}', '\u{E4E4}', '\u{E4E5}', '\u{E4E6}', '\u{E4E7}', '\u{E4E8}', '\u{E4E9}'];
const SHARP: char = '\u{E262}';
const NATURAL: char = '\u{E261}';
const FLAT: char = '\u{E260}';
const DOT: char = '\u{E1E7}';
const TIME_DIGITS: u32 = 0xE080;

/// A staff space, in points.
const SP: f32 = 7.0;
const STAFF_COLOUR: Color32 = Color32::from_gray(110);
const SELECTED: Color32 = Color32::WHITE;
const OUT_OF_RANGE: Color32 = Color32::from_rgb(0xe8, 0x50, 0x50);
const INSTRUMENT_COLOURS: [Color32; 6] = [
    Color32::from_rgb(0x5a, 0xa8, 0xf0),
    Color32::from_rgb(0xf0, 0xa0, 0x40),
    Color32::from_rgb(0x7c, 0xd0, 0x8a),
    Color32::from_rgb(0xe0, 0x80, 0xc8),
    Color32::from_rgb(0xe8, 0xd8, 0x60),
    Color32::from_rgb(0x70, 0xd8, 0xd8),
];

struct Engraver<'a> {
    painter: &'a Painter,
}

impl Engraver<'_> {
    fn font() -> FontId {
        // SMuFL: an em is four staff spaces.
        FontId::new(SP * 4.0, FontFamily::Name(FAMILY.into()))
    }

    /// Draw `c` with its origin (on its baseline) at `p`; returns its width.
    fn glyph(&self, c: char, p: Pos2, colour: Color32) -> f32 {
        let g = self.painter.layout_no_wrap(c.to_string(), Self::font(), colour);
        let (base, w) = g.rows.first().and_then(|r| r.glyphs.first().map(|gl| (r.pos.y + gl.pos.y, gl.advance_width))).unwrap_or((0.0, 0.0));
        self.painter.galley(Pos2::new(p.x, p.y - base), g, colour);
        w
    }

    fn width(&self, c: char) -> f32 {
        let g = self.painter.layout_no_wrap(c.to_string(), Self::font(), Color32::WHITE);
        g.rows.first().and_then(|r| r.glyphs.first().map(|gl| gl.advance_width)).unwrap_or(SP)
    }
}

/// A channel's stave, ready to draw.
struct Laid {
    ch: usize,
    staff: Staff,
    /// Each symbol's sharp or natural, if it needs one.
    accidentals: Vec<Option<char>>,
    /// Groups of symbols (indices) beamed together.
    beams: Vec<Vec<usize>>,
    /// On the noise line, each instrument (drum) has a height, the lowest-pitched lowest.
    drums: Vec<(Option<String>, i32, u8)>,
    /// The key: sharps, or flats if negative.
    key: i32,
}

impl Laid {
    /// Where a note goes, in half-spaces above the bottom line.
    fn pos(&self, n: &crate::roll::Note) -> i32 {
        match self.staff.clef {
            Clef::Percussion => self.drums.iter().find(|d| d.0 == n.inst).map_or(4, |d| d.1),
            c => score::place(n.midi, c, self.key).0,
        }
    }
}

fn lay(ch: usize, staff: Staff, m: &Meter, key: i32) -> Laid {
    let mut accidentals = vec![None; staff.syms.len()];
    // What each white-key step was last written as in the bar (at first, the key's).
    let mut in_bar: std::collections::HashMap<i32, i32> = Default::default();
    let mut bar = usize::MAX;
    for (k, y) in staff.syms.iter().enumerate() {
        if y.start / m.bar() != bar {
            bar = y.start / m.bar();
            in_bar.clear();
        }
        let Some(n) = y.note.map(|n| &staff.notes[n]) else { continue };
        if staff.clef == Clef::Percussion {
            continue;
        }
        let (step, alter) = score::spell(n.midi, key);
        let was = in_bar.get(&step).copied().unwrap_or_else(|| score::key_alter(step.rem_euclid(7) as usize, key));
        if !y.cont && alter != was {
            accidentals[k] = Some(match alter {
                1 => SHARP,
                -1 => FLAT,
                _ => NATURAL,
            });
        }
        in_bar.insert(step, alter);
    }
    // Notes of an eighth or shorter within one beat, with no rest between, share beams.
    let mut beams: Vec<Vec<usize>> = vec![];
    let mut group: Vec<usize> = vec![];
    let beat = m.beat();
    for (k, y) in staff.syms.iter().enumerate() {
        let beamable = y.note.is_some() && y.value.beams() > 0 && !y.bar_rest;
        let same_beat = group.first().is_some_and(|&g| staff.syms[g].start / beat == y.start / beat);
        if !(beamable && same_beat) && !group.is_empty() {
            if group.len() > 1 {
                beams.push(std::mem::take(&mut group));
            }
            group.clear();
        }
        if beamable && (y.start + y.len - 1) / beat == y.start / beat {
            group.push(k);
        }
    }
    if group.len() > 1 {
        beams.push(group);
    }
    // The drums by their mean pitch, spread over the line: one on it, two either side...
    let mut drums: Vec<(Option<String>, f32)> = vec![];
    for n in &staff.notes {
        if !drums.iter().any(|(i, _)| *i == n.inst) {
            let of: Vec<f32> = staff.notes.iter().filter(|m| m.inst == n.inst).map(|m| m.midi as f32).collect();
            drums.push((n.inst.clone(), of.iter().sum::<f32>() / of.len() as f32));
        }
    }
    drums.sort_by(|a, b| a.1.total_cmp(&b.1));
    let at: &[i32] = match drums.len() {
        1 => &[4],
        2 => &[2, 6],
        3 => &[2, 4, 6],
        _ => &[0, 2, 4, 6, 8],
    };
    let drums = drums.into_iter().enumerate().map(|(k, (i, mean))| (i, at[k % at.len()], mean.round() as u8)).collect();
    Laid { ch, staff, accidentals, beams, drums, key }
}

/// The colour for each instrument of the file, in name order.
fn instrument_colour(v: &Value, inst: Option<&str>) -> Color32 {
    let mut names: Vec<&String> = v["instruments"].as_object().map(|o| o.keys().collect()).unwrap_or_default();
    names.sort();
    let k = inst.and_then(|i| names.iter().position(|n| n.as_str() == i)).unwrap_or(0);
    INSTRUMENT_COLOURS[k % INSTRUMENT_COLOURS.len()]
}

/// Where the score was drawn, for the mouse (and tests): each row's x, each stave's place.
#[derive(Clone, Debug, Default)]
pub struct Geom {
    pub x_of: Vec<f32>,
    pub staves: Vec<StaveGeom>,
}

#[derive(Clone, Debug)]
pub struct StaveGeom {
    pub clef: Clef,
    pub top: f32,
    pub height: f32,
    /// The bottom line's y (for Noise, two half-spaces below its line).
    pub bottom: f32,
}

impl Geom {
    /// The row under `x` (in the room after the end too).
    pub fn row_at(&self, x: f32) -> usize {
        self.x_of.iter().rposition(|&rx| rx <= x).unwrap_or(0).min(self.x_of.len().saturating_sub(2))
    }

    pub fn stave_at(&self, y: f32) -> Option<usize> {
        self.staves.iter().position(|s| y >= s.top && y < s.top + s.height)
    }

    pub fn y(&self, s: usize, pos: i32) -> f32 {
        self.staves[s].bottom - pos as f32 * SP / 2.0
    }

    /// The nearest place on stave `s` to `y`, in half-spaces above the bottom line.
    pub fn pos_at(&self, s: usize, y: f32) -> i32 {
        ((self.staves[s].bottom - y) / (SP / 2.0)).round() as i32
    }

    /// Where to click for row `row` at place `pos` of stave `s` (over a notehead there).
    pub fn point(&self, s: usize, row: usize, pos: i32) -> Pos2 {
        Pos2::new(self.x_of[row] + SP, self.y(s, pos))
    }
}

/// A note being dragged: its stave, start and pitch, its notehead's place, and the row and
/// place it was grabbed at; the pitch last sounded.
#[derive(Clone, Copy, Debug)]
pub struct ScoreDrag {
    s: usize,
    start: usize,
    midi: u8,
    head: i32,
    row: usize,
    pos: i32,
    sounded: u8,
}

/// The note on stave `l` at `row` whose notehead is near place `pos`.
fn note_at(l: &Laid, row: usize, pos: i32) -> Option<&roll::Note> {
    l.staff.syms.iter().find(|y| y.start <= row && row < y.start + y.len).and_then(|y| y.note).map(|k| &l.staff.notes[k]).filter(|n| (l.pos(n) - pos).abs() <= 2)
}

/// What a key, a click or the piano asks of the score.
enum Act {
    /// Write the note a letter names at the cursor.
    Letter(char),
    /// Add the note a letter names above the last one, on the other tone channel.
    Chord(char),
    /// Write this note at the cursor (from the piano, or a click with the instrument given).
    Pitch(u8, Option<String>, bool),
    Rest,
    Transpose(i32),
    Delete,
    /// The selection to the clipboard (and, cutting, removed).
    Copy(bool),
    /// The clipboard's text, at the cursor.
    Paste(String),
    /// The bars holding the selection (or the cursor) again, after them.
    DuplicateBars,
    /// The selection played by this instrument.
    Instrument(String),
    /// The selection moved this many rows later and semitones up (not on Noise).
    Move(i64, i32),
}

/// The selection's notes, by stave.
fn by_stave(sel: &[(usize, usize)]) -> std::collections::BTreeMap<usize, Vec<usize>> {
    let mut out: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for &(s, r) in sel {
        out.entry(s).or_default().push(r);
    }
    out
}

/// The cursor moves to stave `l`: the piano plays its channel, and notes written there take
/// the instrument in use at `row` (the last note's there, else its first).
fn to_stave(st: &mut MusicUi, l: &Laid, row: usize, is_music: bool) {
    if is_music {
        st.piano_ch = l.ch;
    }
    let notes = &l.staff.notes;
    if let Some(i) = notes.iter().rev().find(|n| n.start <= row).or(notes.first()).and_then(|n| n.inst.clone()) {
        st.inst = Some(i);
    }
}

/// Do `act` on the file. `laid` is the score as drawn this frame.
#[allow(clippy::too_many_arguments)]
fn apply(act: Act, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, laid: &[Laid], is_music: bool, m: &Meter, now: f64) {
    let len = st.value.rows(m).unwrap_or(1);
    let (s, row) = st.cursor;
    let Some(l) = laid.get(s) else { return };
    let inst = st.inst.clone();
    let sound = |st: &mut MusicUi, ch: usize, midi: u8| {
        st.piano_ch = ch;
        sound_key(st, v, midi, now);
        st.release_at = Some(now + MIN_NOTE);
    };
    let write = |h: &mut History, st: &mut MusicUi, midi: u8, inst: Option<String>, audition: bool| {
        let Some(inst) = inst else {
            st.problem = Some("Add an instrument first: a note needs one.".into());
            return;
        };
        edit(h, id, None, |v| roll::add(v, s, row, len, midi, Some(&inst)));
        st.last_note = Some((s, row, len, midi));
        st.score_sel = vec![(s, row)];
        st.cursor.1 = row + len;
        if audition {
            sound(st, l.ch, midi);
        }
    };
    match act {
        Act::Letter(c) => {
            // The octave nearest the note before, or the middle of the stave.
            let near = l.staff.notes.iter().rev().find(|n| n.start < row).map_or(
                match l.staff.clef {
                    Clef::Bass => 48,
                    _ => 60,
                },
                |n| n.midi,
            );
            if let Some(midi) = score::letter_pitch(c, near, l.key) {
                write(h, st, midi, inst, true);
            }
        }
        Act::Pitch(midi, i, audition) => write(h, st, midi, i.or(inst), audition),
        Act::Chord(c) => {
            let Some((ls, start, n, below)) = st.last_note else {
                st.problem = Some("Write a note first, then Shift and a letter adds one over it.".into());
                return;
            };
            let other = match (is_music, laid.get(ls).map(|l| l.ch)) {
                (false, _) => return st.problem = Some("A sound effect plays one note at a time.".into()),
                (true, Some(0)) => 1,
                (true, Some(1)) => 0,
                _ => return st.problem = Some("Chords are for the two tone channels.".into()),
            };
            if other >= laid.len() {
                st.problem = Some("Add the second tone channel (+ Channel) to write chords.".into());
                return;
            }
            let (Some(midi), Some(inst)) = (score::letter_above(c, below, l.key), inst) else { return };
            if !roll::free(v, other, start, n) {
                st.problem = Some("Both tone channels are busy here.".into());
                return;
            }
            edit(h, id, None, |v| roll::add(v, other, start, n, midi, Some(&inst)));
            st.last_note = Some((other, start, n, midi));
            st.score_sel.push((other, start));
            sound(st, other, midi);
        }
        Act::Rest => {
            edit(h, id, None, |v| roll::clear(v, s, row, len));
            st.cursor.1 = row + len;
            st.score_sel.clear();
            st.last_note = None;
        }
        Act::Transpose(by) => {
            if st.score_sel.is_empty() {
                return;
            }
            let groups = by_stave(&st.score_sel);
            edit(h, id, None, |v| {
                for (s, starts) in &groups {
                    roll::transpose(v, *s, starts, by);
                }
            });
            if let Some(last) = &mut st.last_note
                && st.score_sel.contains(&(last.0, last.1))
            {
                last.3 = (last.3 as i32 + by).clamp(0, 127) as u8;
            }
            // Hear the first: its new pitch.
            let (s0, r0) = st.score_sel[0];
            if let Some(n) = laid.get(s0).and_then(|l| l.staff.notes.iter().find(|n| n.start == r0)) {
                let ch = laid[s0].ch;
                sound(st, ch, (n.midi as i32 + by).clamp(0, 127) as u8);
            }
        }
        Act::Delete => {
            let groups = by_stave(&st.score_sel);
            if groups.is_empty() {
                return;
            }
            edit(h, id, None, |v| {
                for (s, starts) in &groups {
                    roll::delete_at(v, *s, starts);
                }
            });
            st.score_sel.clear();
            st.last_note = None;
        }
        Act::Copy(cut) => {
            let groups = by_stave(&st.score_sel);
            let Some(clip) = roll::Clip::copy(v, &groups) else { return };
            st.copied = Some(clip.text());
            if cut {
                edit(h, id, None, |v| {
                    for (s, starts) in &groups {
                        roll::delete_at(v, *s, starts);
                    }
                });
                st.score_sel.clear();
                st.last_note = None;
            }
        }
        Act::Move(by, semis) => {
            let groups = by_stave(&st.score_sel);
            let first = st.score_sel.iter().map(|p| p.1).min().unwrap_or(0) as i64;
            let by = by.max(-first);
            let mut sel = vec![];
            edit(h, id, None, |v| {
                sel.clear();
                for (s, starts) in &groups {
                    let up = if laid.get(*s).is_some_and(|l| l.staff.clef == Clef::Percussion) { 0 } else { semis };
                    sel.extend(roll::move_notes(v, *s, starts, by, up).into_iter().map(|r| (*s, r)));
                }
            });
            st.score_sel = sel;
            st.last_note = None;
            if let Some(&(s, r)) = st.score_sel.iter().min_by_key(|p| p.1) {
                st.cursor = (s, r);
            }
        }
        Act::Instrument(i) => {
            let groups = by_stave(&st.score_sel);
            edit(h, id, None, |v| {
                for (s, starts) in &groups {
                    roll::set_instrument(v, *s, starts, &i);
                }
            });
        }
        Act::DuplicateBars => {
            let bar = m.bar();
            let starts: Vec<usize> = if st.score_sel.is_empty() { vec![row] } else { st.score_sel.iter().map(|p| p.1).collect() };
            let (Some(first), Some(last)) = (starts.iter().min().map(|r| r / bar), starts.iter().max().map(|r| r / bar)) else { return };
            let n = (last - first + 1) * bar;
            edit(h, id, None, |v| roll::duplicate(v, first * bar, n));
            st.score_sel.clear();
            st.last_note = None;
            st.cursor.1 = (last + 1) * bar;
        }
        Act::Paste(text) => {
            let Some(clip) = roll::Clip::from_text(&text) else {
                st.problem = Some("The clipboard holds no notes: select some and copy them (Ctrl+C) first.".into());
                return;
            };
            let mut probe = v.clone();
            match clip.paste(&mut probe, s, row, inst.as_deref()) {
                Err(e) => st.problem = Some(e),
                Ok(at) => {
                    edit(h, id, None, |v| {
                        let _ = clip.paste(v, s, row, inst.as_deref());
                    });
                    st.score_sel = at;
                    st.cursor.1 = row + clip.rows;
                    st.last_note = None;
                }
            }
        }
    }
}

/// The score of `v`: the palette, the staves with the row `playing` marked, and writing on
/// them with the keyboard, the mouse and the piano.
pub fn view(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, is_music: bool, playing: Option<usize>) {
    let m = Meter::of(v);
    let key_sig = score::key_of(v);
    let mut acts: Vec<Act> = vec![];
    // The palette.
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(st.writing, "Write notes").on_hover_text("N: letters, clicks and the piano write notes at the cursor").clicked() {
            st.writing = !st.writing;
            st.focus_score = true;
        }
        ui.separator();
        for (base, name) in [(0u8, "Whole"), (1, "Half"), (2, "Quarter"), (3, "Eighth"), (4, "16th")] {
            if ui.selectable_label(st.value.base == base, name).on_hover_text(format!("{}: a {} note", base + 1, name.to_lowercase())).clicked() {
                st.value.base = base;
                st.focus_score = true;
            }
        }
        if ui.selectable_label(st.value.dotted, "Dotted").on_hover_text(".: half as long again").clicked() {
            st.value.dotted = !st.value.dotted;
            st.focus_score = true;
        }
        if ui.button("Rest").on_hover_text("0: a rest at the cursor").clicked() {
            acts.push(Act::Rest);
            st.focus_score = true;
        }
        ui.separator();
        if ui
            .button("Duplicate bar")
            .on_hover_text("Ctrl+D: the bar the cursor is in (or the bars holding the notes selected) again, straight after; what follows moves along")
            .clicked()
        {
            acts.push(Act::DuplicateBars);
            st.focus_score = true;
        }
        // The selection's instrument: the one its notes play (Mixed if not all the same).
        // Always there (greyed with nothing selected), so the score doesn't jump.
        ui.separator();
        let mut now: Vec<Option<String>> = by_stave(&st.score_sel)
            .iter()
            .flat_map(|(s, starts)| roll::channel_notes(v, *s).into_iter().filter(|n| starts.contains(&n.start)).map(|n| n.inst).collect::<Vec<_>>())
            .collect();
        now.sort();
        now.dedup();
        let shown = match now.as_slice() {
            [] => "-".to_owned(),
            [Some(i)] => i.clone(),
            _ => "Mixed".to_owned(),
        };
        ui.horizontal(|ui| {
            if st.score_sel.is_empty() {
                ui.disable();
            }
            let l = ui.label("Plays").id;
            egui::ComboBox::from_id_salt("score-selection-instrument")
                .width(56.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for i in music::instrument_ids(v) {
                        if ui.selectable_label(now == [Some(i.clone())], &i).clicked() {
                            acts.push(Act::Instrument(i));
                            st.focus_score = true;
                        }
                    }
                })
                .response
                .labelled_by(l)
                .on_hover_text("The instrument the notes selected play (the notes after them keep theirs)")
                .on_disabled_hover_text("Select notes to change their instrument");
        });
    });
    if st.value.rows(&m).is_none() {
        st.value.dotted = false;
    }
    ui.weak(if st.writing && st.kb_piano {
        "Writing: the keyboard plays the piano, and each key is written at the cursor (A is C; Z and X an octave). 1-5 the length, . dotted, 0 a rest, Up and Down a semitone (Ctrl an octave), Alt+Up and Alt+Down the stave above or below, Ctrl+D the bar twice. Esc stops."
    } else if st.writing {
        "Writing: A-G write a note at the cursor (Shift adds one over it on the other tone channel), 1-5 the length, . dotted, 0 a rest, Up and Down a semitone (Ctrl an octave), Alt+Up and Alt+Down the stave above or below, Ctrl+D the bar twice. Esc stops."
    } else {
        "Click the score, then N to write notes. Click a note to select it (Shift for more, Ctrl+A for all): Up and Down move it a semitone (Ctrl an octave), Delete removes it, Ctrl+X, C and V cut, copy and paste (at the cursor), Ctrl+D plays its bars twice; Plays changes its instrument."
    });

    let chans = music::channels(v);
    let total = chans.iter().map(Vec::len).max().unwrap_or(0);
    let effect_ch = v["channel"].as_u64().unwrap_or(0) as usize;
    let laid: Vec<Laid> = chans
        .iter()
        .enumerate()
        .map(|(c, rows)| {
            let ch = if is_music { c } else { effect_ch.min(2) };
            lay(ch, score::staff(rows, &m, ch == 2), &m, key_sig)
        })
        .collect();
    if laid.is_empty() {
        return;
    }
    st.cursor.0 = st.cursor.0.min(laid.len() - 1);

    // Spacing: each row gets the room the longest-living symbol over it needs, per row; and
    // a bar after the end to write into.
    let shown = total + m.bar();
    let mut row_w = vec![SP * 0.9; shown];
    for r in &mut row_w[total..] {
        *r = SP * 1.6;
    }
    for l in &laid {
        for (k, y) in l.staff.syms.iter().enumerate() {
            let mut w = if y.bar_rest { SP * 6.0 } else { SP * (2.2 + 1.4 * (y.len as f32).log2()) };
            if y.value.dotted {
                w += SP * 0.6;
            }
            if l.accidentals[k].is_some() {
                w += SP * 1.1;
            }
            let per = w / y.len as f32;
            for r in &mut row_w[y.start..y.start + y.len] {
                *r = r.max(per);
            }
        }
    }
    let bar_gap = SP * 1.2;
    // Room for the key signature, between the clef and the time signature.
    let key_w = key_sig.unsigned_abs() as f32 * SP * 1.0;
    let start_x = SP * 9.0 + key_w;
    let mut x_of = Vec::with_capacity(shown + 1);
    let mut x = start_x;
    for (r, w) in row_w.iter().enumerate() {
        if r > 0 && r % m.bar() == 0 {
            x += bar_gap;
        }
        x_of.push(x);
        x += w;
    }
    x_of.push(x);
    let end_x = x_of[total] + SP;
    let heights: Vec<f32> = laid.iter().map(|l| if l.staff.clef == Clef::Percussion { SP * 12.0 } else { SP * 16.0 }).collect();

    let follow = playing.filter(|_| playing != st.score_follow);
    st.score_follow = playing;
    st.score_drawn.clear();
    let now = ui.input(|i| i.time);
    egui::ScrollArea::both().auto_shrink(false).id_salt(("score", id)).show(ui, |ui| {
        let size = vec2(x_of[shown] + SP * 2.0, heights.iter().sum::<f32>() + SP * 2.0);
        // A fixed id, so the score keeps the keyboard as messages above it come and go.
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let resp = ui.interact(area, egui::Id::unique(("score-canvas", id)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The score"));
        st.score_at = Some(area);
        let x0 = area.left();
        let mut top = area.top() + SP;
        let staves: Vec<StaveGeom> = laid
            .iter()
            .zip(&heights)
            .map(|(l, h)| {
                let g = StaveGeom { clef: l.staff.clef, top, height: *h, bottom: top + if l.staff.clef == Clef::Percussion { SP * 9.0 } else { SP * 11.0 } };
                top += h;
                g
            })
            .collect();
        let geom = Geom { x_of: x_of.iter().map(|x| x0 + x).collect(), staves };

        // The keyboard, while the score has it; writing, it keeps it unless a field is typed in.
        let typing = ui.ctx().egui_wants_keyboard_input() && !resp.has_focus();
        if std::mem::take(&mut st.focus_score) || resp.clicked() || (st.writing && !typing && !resp.has_focus()) {
            resp.request_focus();
        }
        if resp.has_focus() {
            ui.memory_mut(|mem| mem.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, tab: false, escape: true }));
            let len = st.value.rows(&m).unwrap_or(1);
            let writing = st.writing;
            let mut cursor = st.cursor;
            let mut select_all = false;
            ui.input_mut(|i| {
                use egui::{Key, Modifiers};
                for (key, c) in [(Key::A, 'A'), (Key::B, 'B'), (Key::C, 'C'), (Key::D, 'D'), (Key::E, 'E'), (Key::F, 'F'), (Key::G, 'G')] {
                    if i.consume_key(Modifiers::SHIFT, key) {
                        acts.push(Act::Chord(c));
                    } else if writing && !st.kb_piano && i.consume_key(Modifiers::NONE, key) {
                        acts.push(Act::Letter(c));
                    }
                }
                if i.consume_key(Modifiers::NONE, Key::N) {
                    st.writing = !st.writing;
                }
                for (key, base) in [(Key::Num1, 0), (Key::Num2, 1), (Key::Num3, 2), (Key::Num4, 3), (Key::Num5, 4)] {
                    if i.consume_key(Modifiers::NONE, key) {
                        st.value.base = base;
                    }
                }
                if i.consume_key(Modifiers::NONE, Key::Period) {
                    st.value.dotted = !st.value.dotted;
                }
                if writing && i.consume_key(Modifiers::NONE, Key::Num0) {
                    acts.push(Act::Rest);
                }
                for (key, dir) in [(Key::ArrowUp, 1i32), (Key::ArrowDown, -1)] {
                    if i.consume_key(Modifiers::ALT, key) {
                        cursor.0 = (cursor.0 as i32 - dir).clamp(0, laid.len() as i32 - 1) as usize;
                    } else if i.consume_key(Modifiers::COMMAND, key) {
                        acts.push(Act::Transpose(12 * dir));
                    } else if i.consume_key(Modifiers::NONE, key) {
                        acts.push(Act::Transpose(dir));
                    }
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                    cursor.1 = cursor.1.saturating_sub(len);
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                    cursor.1 = (cursor.1 + len).min(shown - 1);
                }
                if i.consume_key(Modifiers::NONE, Key::Home) {
                    cursor.1 = 0;
                }
                if i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace) {
                    acts.push(Act::Delete);
                }
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    st.writing = false;
                    st.score_sel.clear();
                }
                if i.consume_key(Modifiers::COMMAND, Key::A) {
                    select_all = true;
                }
                if i.consume_key(Modifiers::COMMAND, Key::D) {
                    acts.push(Act::DuplicateBars);
                }
                // Cut, copy and paste come as events of their own (the system's clipboard).
                i.events.retain(|e| {
                    match e {
                        egui::Event::Copy => acts.push(Act::Copy(false)),
                        egui::Event::Cut => acts.push(Act::Copy(true)),
                        egui::Event::Paste(t) => acts.push(Act::Paste(t.clone())),
                        _ => return true,
                    }
                    false
                });
            });
            if cursor != st.cursor {
                if cursor.0 != st.cursor.0 {
                    to_stave(st, &laid[cursor.0], cursor.1, is_music);
                }
                st.cursor = cursor;
            }
            if select_all {
                st.score_sel = laid.iter().enumerate().flat_map(|(s, l)| l.staff.notes.iter().map(move |n| (s, n.start))).collect();
            }
        }
        // The mouse: writing, a note at the pointer's place, snapped to the length; else a
        // click on a note selects it (Shift: all on the stave from the first selected), and
        // elsewhere puts the cursor there.
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
            && let Some(s) = geom.stave_at(p.y)
        {
            let l = &laid[s];
            let was = st.cursor.0;
            let row = geom.row_at(p.x);
            let pos = geom.pos_at(s, p.y);
            if st.writing {
                let unit = (m.row_den() >> st.value.base).max(1);
                st.cursor = (s, row - row % unit);
                let (midi, inst) = if l.staff.clef == Clef::Percussion {
                    match l.drums.iter().min_by_key(|d| (d.1 - pos).abs()) {
                        Some(d) => (d.2, d.0.clone()),
                        None => (60, None),
                    }
                } else {
                    (score::pitch_in(pos, l.staff.clef, l.key), None)
                };
                acts.push(Act::Pitch(midi, inst, true));
            } else {
                match note_at(l, row, pos) {
                    Some(n) => {
                        // Shift held, or on the click itself.
                        let shift = ui.input(|i| i.modifiers.shift || i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { modifiers, .. } if modifiers.shift)));
                        let anchor = st.score_sel.iter().find(|(ss, _)| *ss == s).map(|a| a.1);
                        match (shift, anchor) {
                            (true, Some(a)) => {
                                let (lo, hi) = (a.min(n.start), a.max(n.start));
                                st.score_sel.retain(|(ss, _)| *ss != s);
                                st.score_sel.extend(l.staff.notes.iter().filter(|m| m.start >= lo && m.start <= hi).map(|m| (s, m.start)));
                            }
                            _ => st.score_sel = vec![(s, n.start)],
                        }
                        st.last_note = Some((s, n.start, n.len, n.midi));
                        st.cursor = (s, n.start);
                    }
                    None => {
                        st.cursor = (s, row);
                        st.score_sel.clear();
                    }
                }
            }
            if s != was {
                to_stave(st, l, st.cursor.1, is_music);
            }
        }
        // Dragging a note (and the notes selected with it): up and down by the stave's places
        // (a natural note; on Noise, not at all), left and right by the palette's note value.
        // Where they'd go is drawn as they move; they move on release, as one undo step.
        if resp.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
            && let Some(s) = geom.stave_at(p.y)
            && let Some(n) = note_at(&laid[s], geom.row_at(p.x), geom.pos_at(s, p.y))
        {
            if !st.score_sel.contains(&(s, n.start)) {
                st.score_sel = vec![(s, n.start)];
            }
            st.score_drag = Some(ScoreDrag { s, start: n.start, midi: n.midi, head: laid[s].pos(n), row: geom.row_at(p.x), pos: geom.pos_at(s, p.y), sounded: n.midi });
        }
        let unit = (m.row_den() >> st.value.base).max(1) as i64;
        let moved = |d: &ScoreDrag, p: Pos2| -> (i64, i32) {
            let by = geom.row_at(p.x) as i64 - d.row as i64;
            let by = (by as f64 / unit as f64).round() as i64 * unit;
            let dp = geom.pos_at(d.s, p.y) - d.pos;
            let clef = laid[d.s].staff.clef;
            let semis = if dp == 0 || clef == Clef::Percussion { 0 } else { score::pitch_in(d.head + dp, clef, laid[d.s].key) as i32 - d.midi as i32 };
            (by.max(-(d.start as i64)), semis)
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut ghosts: Vec<(usize, usize, u8)> = vec![];
        if let (Some(d), Some(p)) = (st.score_drag, pointer) {
            let (by, semis) = moved(&d, p);
            let first = st.score_sel.iter().map(|q| q.1).min().unwrap_or(0) as i64;
            let by = by.max(-first);
            for &(s, r) in &st.score_sel {
                if let Some(n) = laid[s].staff.notes.iter().find(|n| n.start == r) {
                    let up = if laid[s].staff.clef == Clef::Percussion { 0 } else { semis };
                    ghosts.push((s, (r as i64 + by) as usize, (n.midi as i32 + up).clamp(0, 127) as u8));
                }
            }
            // Hear the grabbed note as its pitch changes.
            let now_midi = (d.midi as i32 + semis).clamp(0, 127) as u8;
            if now_midi != d.sounded && laid[d.s].staff.clef != Clef::Percussion {
                sound(st, laid[d.s].ch, now_midi, v, now);
                if let Some(dd) = &mut st.score_drag {
                    dd.sounded = now_midi;
                }
            }
            if resp.drag_stopped() {
                st.score_drag = None;
                if (by, semis) != (0, 0) {
                    acts.push(Act::Move(by, semis));
                }
            }
        } else if resp.drag_stopped() {
            st.score_drag = None;
        }
        // The piano, writing: each key pressed is written at the cursor (it has sounded).
        for midi in std::mem::take(&mut st.step_keys) {
            if st.writing {
                acts.push(Act::Pitch(midi, None, false));
            }
        }
        // What's copied goes to the system's clipboard (each time, the same notes too).
        let before = st.copied.take();
        if !acts.is_empty() {
            ui.ctx().request_repaint(); // this frame drew the notes before the edit
        }
        for act in acts {
            apply(act, h, st, id, v, &laid, is_music, &m, now);
        }
        match &st.copied {
            Some(t) => ui.ctx().copy_text(t.clone()),
            None => st.copied = before,
        }

        let painter = ui.painter_at(area);
        let e = Engraver { painter: &painter };
        let head_w = e.width(HEADS[2]);
        let mut first_line = f32::MAX;
        let mut last_line = 0.0f32;
        let sel = st.score_sel.clone();
        for (si, l) in laid.iter().enumerate() {
            let perc = l.staff.clef == Clef::Percussion;
            let top = geom.staves[si].top;
            let y = |pos: i32| geom.y(si, pos);
            // The cursor: where the next note goes, as long as it would be.
            if si == st.cursor.0 && (st.writing || resp.has_focus()) {
                let r0 = st.cursor.1.min(shown - 1);
                let r1 = (r0 + st.value.rows(&m).unwrap_or(1)).min(shown);
                let fill = if st.writing { Color32::from_rgba_unmultiplied(0x5a, 0xa8, 0xf0, 60) } else { Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 20) };
                let r = Rect::from_min_max(Pos2::new(x0 + x_of[r0], y(10)), Pos2::new(x0 + x_of[r1].max(x_of[r0] + SP), y(-2)));
                painter.rect_filled(r, 2.0, fill);
            }
            // The channel's name, its instruments in their colours.
            let mut lx = x0 + SP;
            let name = match CHANNEL_NAMES.get(l.ch) {
                _ if !is_music => "Sound effect".to_owned(),
                Some(n) => (*n).to_owned(),
                None => format!("Channel {}", l.ch + 1),
            };
            let g = painter.layout_no_wrap(name, FontId::proportional(12.0), CHANNEL_COLOURS[l.ch.min(2)]);
            let gw = g.size().x;
            painter.galley(Pos2::new(lx, top), g, CHANNEL_COLOURS[l.ch.min(2)]);
            lx += gw + 8.0;
            let mut seen: Vec<&str> = vec![];
            let mut named: Vec<&str> = l.staff.notes.iter().filter_map(|n| n.inst.as_deref()).collect();
            if perc {
                // Drums from the top of the line down, as they sit on it.
                named.sort_by_key(|i| -l.drums.iter().find(|d| d.0.as_deref() == Some(*i)).map_or(4, |d| d.1));
            }
            for i in named {
                if !seen.contains(&i) {
                    seen.push(i);
                    let c = instrument_colour(v, Some(i));
                    let g = painter.layout_no_wrap(i.to_owned(), FontId::proportional(11.0), c);
                    let gw = g.size().x;
                    painter.galley(Pos2::new(lx, top + 1.0), g, c);
                    lx += gw + 6.0;
                }
            }
            // The lines (on past the end, to write into), the clef and the time signature.
            let lines: &[i32] = if perc { &[4] } else { &[0, 2, 4, 6, 8] };
            for &p in lines {
                painter.line_segment([Pos2::new(x0 + SP, y(p)), Pos2::new(x0 + end_x, y(p))], Stroke::new(1.0, STAFF_COLOUR));
                painter.line_segment([Pos2::new(x0 + end_x, y(p)), Pos2::new(x0 + x_of[shown], y(p))], Stroke::new(1.0, STAFF_COLOUR.gamma_multiply(0.35)));
            }
            first_line = first_line.min(y(*lines.last().unwrap()));
            last_line = last_line.max(y(lines[0]));
            let (clef, at) = match l.staff.clef {
                Clef::Treble => (G_CLEF, 2),
                Clef::Bass => (F_CLEF, 6),
                Clef::Percussion => (PERCUSSION_CLEF, 4),
            };
            e.glyph(clef, Pos2::new(x0 + SP * 1.6, y(at)), Color32::from_gray(200));
            // The key signature: its sharps (F C G D A E B) or flats (B E A D G C F) on their
            // lines and spaces, a third lower in the bass clef.
            if !perc {
                let shift = if l.staff.clef == Clef::Bass { -2 } else { 0 };
                let (glyph, places): (char, [i32; 7]) = if key_sig > 0 { (SHARP, [8, 5, 9, 6, 3, 7, 4]) } else { (FLAT, [4, 7, 3, 6, 2, 5, 1]) };
                for (k, p) in places.iter().take(key_sig.unsigned_abs() as usize).enumerate() {
                    e.glyph(glyph, Pos2::new(x0 + SP * (4.6 + k as f32), y(p + shift)), Color32::from_gray(200));
                }
            }
            let (num, den) = m.time_signature();
            for (n, pos) in [(num, 6), (den, 2)] {
                let digits: Vec<char> = n.to_string().chars().map(|d| char::from_u32(TIME_DIGITS + d.to_digit(10).unwrap_or(0)).unwrap_or(' ')).collect();
                let w: f32 = digits.iter().map(|&d| e.width(d)).sum();
                let mut dx = x0 + SP * 6.2 + key_w - w / 2.0;
                for d in digits {
                    dx += e.glyph(d, Pos2::new(dx, y(pos)), Color32::from_gray(200));
                }
            }
            // Bar lines, and the end.
            for r in (m.bar()..total).step_by(m.bar()) {
                let bx = x0 + x_of[r] - bar_gap / 2.0;
                painter.line_segment([Pos2::new(bx, y(*lines.last().unwrap())), Pos2::new(bx, y(lines[0]))], Stroke::new(1.0, STAFF_COLOUR));
            }
            let ex = x0 + end_x;
            let (yt, yb) = (y(*lines.last().unwrap()) - if perc { SP } else { 0.0 }, y(lines[0]) + if perc { SP } else { 0.0 });
            painter.line_segment([Pos2::new(ex - SP * 0.6, yt), Pos2::new(ex - SP * 0.6, yb)], Stroke::new(1.0, STAFF_COLOUR));
            painter.rect_filled(Rect::from_min_max(Pos2::new(ex - SP * 0.35, yt), Pos2::new(ex, yb)), 0.0, STAFF_COLOUR);

            // Where each symbol's head goes, and how it's drawn.
            let head_x = |k: usize| {
                let y = &l.staff.syms[k];
                x0 + x_of[y.start] + SP * 0.4 + if l.accidentals[k].is_some() { SP * 1.1 } else { 0.0 }
            };
            let colour_of = |k: usize| {
                let n = &l.staff.notes[l.staff.syms[k].note.unwrap_or(0)];
                if gc_studio::sound::period(&note_name(n.midi)).is_err() { OUT_OF_RANGE } else { instrument_colour(v, n.inst.as_deref()) }
            };
            let beamed: std::collections::HashSet<usize> = l.beams.iter().flatten().copied().collect();
            let mut drawn = 0;
            for (k, s) in l.staff.syms.iter().enumerate() {
                let hx = head_x(k);
                let Some(ni) = s.note else {
                    // A rest: a bar's rest hangs in the middle of the bar.
                    let grey = Color32::from_gray(150);
                    if s.bar_rest {
                        let mid = x0 + (x_of[s.start] + x_of[s.start + s.len]) / 2.0;
                        let w = e.width(RESTS[0]);
                        e.glyph(RESTS[0], Pos2::new(mid - w / 2.0, y(6)), grey);
                    } else {
                        let g = RESTS[(s.value.base as usize).min(RESTS.len() - 1)];
                        let w = e.glyph(g, Pos2::new(hx, y(if s.value.base == 0 { 6 } else { 4 })), grey);
                        if s.value.dotted {
                            e.glyph(DOT, Pos2::new(hx + w + SP * 0.3, y(5)), grey);
                        }
                    }
                    continue;
                };
                let n = &l.staff.notes[ni];
                let pos = l.pos(n);
                let colour = if sel.contains(&(si, n.start)) { SELECTED } else { colour_of(k) };
                let heads = if perc { &X_HEADS } else { &HEADS };
                let head = heads[(s.value.base as usize).min(2)];
                e.glyph(head, Pos2::new(hx, y(pos)), colour);
                drawn += 1;
                // Ledger lines.
                let mut lp = -2;
                while lp >= pos && !perc {
                    painter.line_segment([Pos2::new(hx - SP * 0.4, y(lp)), Pos2::new(hx + head_w + SP * 0.4, y(lp))], Stroke::new(1.0, STAFF_COLOUR));
                    lp -= 2;
                }
                let mut lp = 10;
                while lp <= pos && !perc {
                    painter.line_segment([Pos2::new(hx - SP * 0.4, y(lp)), Pos2::new(hx + head_w + SP * 0.4, y(lp))], Stroke::new(1.0, STAFF_COLOUR));
                    lp += 2;
                }
                if let Some(a) = l.accidentals[k] {
                    e.glyph(a, Pos2::new(hx - SP * 1.1, y(pos)), colour);
                }
                if s.value.dotted {
                    e.glyph(DOT, Pos2::new(hx + head_w + SP * 0.35, y(pos + if pos % 2 == 0 { 1 } else { 0 })), colour);
                }
                // Stem and flag, for those not beamed.
                let up = perc || pos < 4;
                if s.value.base >= 1 && !beamed.contains(&k) {
                    let (sx, y0, y1) = if up { (hx + head_w - 0.6, y(pos) - SP * 0.2, y(pos) - SP * 3.5) } else { (hx + 0.6, y(pos) + SP * 0.2, y(pos) + SP * 3.5) };
                    painter.line_segment([Pos2::new(sx, y0), Pos2::new(sx, y1)], Stroke::new(1.1, colour));
                    let b = s.value.beams() as usize;
                    if b > 0 {
                        let f = if up { FLAGS_UP } else { FLAGS_DOWN }[(b - 1).min(3)];
                        e.glyph(f, Pos2::new(sx - 0.6, y1), colour);
                    }
                }
                // A tie to the next part, on the side away from the stem.
                if s.tied && k + 1 < l.staff.syms.len() {
                    let nx = head_x(k + 1);
                    let side = if up { 1.0 } else { -1.0 };
                    let yy = y(pos) + side * SP * 0.6;
                    let (a, b) = (Pos2::new(hx + head_w * 0.8, yy), Pos2::new(nx + head_w * 0.2, yy));
                    let bend = side * SP * 0.9;
                    let curve = CubicBezierShape::from_points_stroke(
                        [a, Pos2::new(a.x + (b.x - a.x) * 0.25, yy + bend), Pos2::new(a.x + (b.x - a.x) * 0.75, yy + bend), b],
                        false,
                        Color32::TRANSPARENT,
                        Stroke::new(1.4, colour),
                    );
                    painter.add(curve);
                }
            }
            // Beams: flat, beyond the furthest note; a level more for each halving.
            for g in &l.beams {
                let ps: Vec<i32> = g.iter().map(|&k| l.pos(&l.staff.notes[l.staff.syms[k].note.unwrap_or(0)])).collect();
                let up = perc || ps.iter().sum::<i32>() < 4 * ps.len() as i32;
                let beam_y = if up { ps.iter().map(|&p| y(p)).fold(f32::MAX, f32::min) - SP * 3.5 } else { ps.iter().map(|&p| y(p)).fold(f32::MIN, f32::max) + SP * 3.5 };
                let stem_x: Vec<f32> = g.iter().map(|&k| if up { head_x(k) + head_w - 0.6 } else { head_x(k) + 0.6 }).collect();
                for (j, &k) in g.iter().enumerate() {
                    let yp = y(ps[j]);
                    painter.line_segment([Pos2::new(stem_x[j], yp + if up { -SP * 0.2 } else { SP * 0.2 }), Pos2::new(stem_x[j], beam_y)], Stroke::new(1.1, colour_of(k)));
                }
                let colour = colour_of(g[0]);
                let levels = g.iter().map(|&k| l.staff.syms[k].value.beams()).max().unwrap_or(1);
                for level in 1..=levels {
                    let off = (level - 1) as f32 * SP * 0.75;
                    let (ya, yb) = if up { (beam_y + off, beam_y + off + SP * 0.5) } else { (beam_y - off - SP * 0.5, beam_y - off) };
                    let has = |j: usize| l.staff.syms[g[j]].value.beams() >= level;
                    for j in 0..g.len() {
                        if !has(j) {
                            continue;
                        }
                        if j + 1 < g.len() && has(j + 1) {
                            painter.rect_filled(Rect::from_min_max(Pos2::new(stem_x[j], ya), Pos2::new(stem_x[j + 1], yb)), 0.0, colour);
                        } else if j == 0 || !has(j - 1) {
                            // Alone at this level: a stub towards its neighbour.
                            let (a, b) = if j + 1 < g.len() { (stem_x[j], stem_x[j] + SP) } else { (stem_x[j] - SP, stem_x[j]) };
                            painter.rect_filled(Rect::from_min_max(Pos2::new(a, ya), Pos2::new(b, yb)), 0.0, colour);
                        }
                    }
                }
            }
            st.score_drawn.push(drawn);
        }
        // Loop selection: the rows Preview repeats, shaded.
        if let Some((a, b)) = st.loop_range(v).filter(|_| is_music)
            && a < x_of.len()
        {
            let (xa, xb) = (x0 + x_of[a], x0 + x_of[b.min(x_of.len() - 1)]);
            let band = Rect::from_min_max(Pos2::new(xa, first_line - SP * 3.0), Pos2::new(xb, last_line + SP * 3.0));
            painter.rect_filled(band, 2.0, BAR.gamma_multiply(0.12));
        }
        // The row playing.
        if let Some(r) = playing.filter(|&r| r < total) {
            let px = area.left() + x_of[r] + SP * 0.4 + head_w / 2.0;
            let line = Rect::from_min_max(Pos2::new(px - 1.0, first_line - SP * 3.0), Pos2::new(px + 1.0, last_line + SP * 3.0));
            painter.rect_filled(line, 0.0, BAR);
            if follow.is_some() {
                ui.scroll_to_rect(line.expand2(vec2(SP * 20.0, 0.0)), Some(egui::Align::Center));
            }
        }
        // Keep the cursor in view as it moves.
        if st.score_seen_cursor != Some(st.cursor) {
            st.score_seen_cursor = Some(st.cursor);
            let r = st.cursor.1.min(shown - 1);
            let s = &geom.staves[st.cursor.0];
            ui.scroll_to_rect(Rect::from_min_max(Pos2::new(x0 + x_of[r], s.top), Pos2::new(x0 + x_of[r + 1], s.top + s.height)), None);
        }
        // Where the notes dragged would go: hollow noteheads.
        for (s, r, midi) in ghosts {
            let pos = if laid[s].staff.clef == Clef::Percussion { laid[s].staff.notes.iter().find(|n| n.midi == midi).map_or(4, |n| laid[s].pos(n)) } else { score::place(midi, laid[s].staff.clef, laid[s].key).0 };
            let x = geom.x_of[r.min(geom.x_of.len() - 1)] + SP * 0.4 + head_w / 2.0;
            painter.circle_stroke(Pos2::new(x, geom.y(s, pos)), SP * 0.55, Stroke::new(1.5, Color32::WHITE));
        }
        st.score_geom = Some(geom);
    });
}

/// Sound `midi` on channel `ch` for a moment (a note moved or written).
fn sound(st: &mut MusicUi, ch: usize, midi: u8, v: &Value, now: f64) {
    st.piano_ch = ch;
    sound_key(st, v, midi, now);
    st.release_at = Some(now + MIN_NOTE);
}
