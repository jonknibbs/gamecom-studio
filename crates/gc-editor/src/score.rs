//! The score: a channel's rows as a stave. A note row and the rows holding it are one note,
//! `off` and empty rows are rests; each is cut at the bar lines and drawn as the note values
//! that add up to its length (tied), so any rows have a score. A bar with nothing in it is a
//! whole-bar rest. `rows_of` reads the score back, and a test checks that it gives the rows.
//! Drawing is `score_ui.rs`.

use crate::roll::{self, Note};

/// How rows make beats and bars. A row is a sixteenth at 4 rows a beat (a quarter); at 3 or 6
/// rows a beat, the beat is a dotted quarter (6/8, 12/8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meter {
    pub rows_per_beat: usize,
    pub beats_per_bar: usize,
}

impl Default for Meter {
    fn default() -> Self {
        Meter { rows_per_beat: 4, beats_per_bar: 4 }
    }
}

impl Meter {
    /// A music file's meter: its `meter` (`rowsPerBeat`, `beatsPerBar`), or 4 rows a beat
    /// and 4 beats a bar.
    pub fn of(v: &serde_json::Value) -> Meter {
        let d = Meter::default();
        let get = |k: &str, or: usize| v["meter"][k].as_u64().filter(|n| (1..=16).contains(n)).map_or(or, |n| n as usize);
        Meter { rows_per_beat: get("rowsPerBeat", d.rows_per_beat), beats_per_bar: get("beatsPerBar", d.beats_per_bar) }
    }

    pub fn beat(&self) -> usize {
        self.rows_per_beat.max(1)
    }

    pub fn bar(&self) -> usize {
        self.beat() * self.beats_per_bar.max(1)
    }

    /// A row is this fraction of a whole note (1/n).
    pub fn row_den(&self) -> usize {
        match self.rows_per_beat {
            1 => 4,
            2 | 3 => 8,
            8 | 12 => 32,
            _ => 16,
        }
    }

    pub fn compound(&self) -> bool {
        matches!(self.rows_per_beat, 3 | 6 | 12)
    }

    /// The time signature: beats over what a beat is (4/4, 12/8).
    pub fn time_signature(&self) -> (usize, usize) {
        let den = if self.compound() {
            8
        } else if matches!(self.rows_per_beat, 1 | 2 | 4 | 8) {
            4
        } else {
            16
        };
        (self.bar() * den / self.row_den(), den)
    }

    /// The shortest value: 0 a whole note, 1 a half... (a row).
    fn shortest(&self) -> u8 {
        self.row_den().trailing_zeros() as u8
    }
}

/// A note value: 0 whole, 1 half, 2 quarter, 3 eighth, 4 sixteenth, 5 thirty-second, perhaps
/// dotted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub base: u8,
    pub dotted: bool,
}

impl Value {
    /// How many rows it lasts, if it's a whole number of them.
    pub fn rows(&self, m: &Meter) -> Option<usize> {
        let den = m.row_den();
        if (1usize << self.base) > den {
            return None;
        }
        let u = den >> self.base;
        match self.dotted {
            false => Some(u),
            true if u >= 2 => Some(u + u / 2),
            true => None,
        }
    }

    /// Beams (or flags) it has: an eighth one, a sixteenth two.
    pub fn beams(&self) -> u8 {
        self.base.saturating_sub(2)
    }
}

/// A note or rest on the stave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sym {
    pub start: usize,
    pub len: usize,
    pub value: Value,
    /// The note it is part of (an index into `Staff::notes`); None for a rest.
    pub note: Option<usize>,
    /// Tied to the next one (the same note going on).
    pub tied: bool,
    /// Goes on from a tie (no new note sounds).
    pub cont: bool,
    /// A rest filling the bar (drawn as a whole rest whatever the bar's length).
    pub bar_rest: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    /// The noise channel: a line, notes by instrument (drum) name.
    Percussion,
}

/// A channel as a stave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staff {
    pub notes: Vec<Note>,
    pub syms: Vec<Sym>,
    pub clef: Clef,
}

/// The value to write at `off` rows into the bar with `left` rows to go: the longest that
/// fits, starts on a multiple of its length (or a beat), and doesn't cross a beat unless it's
/// a beat or longer.
fn pick(off: usize, left: usize, m: &Meter) -> (Value, usize) {
    let beat = m.beat();
    for base in 0..=m.shortest() {
        let u = m.row_den() >> base;
        for dotted in [true, false] {
            let v = Value { base, dotted };
            let Some(r) = v.rows(m) else { continue };
            if r > left || !off.is_multiple_of(u.min(beat)) {
                continue;
            }
            if u < beat && off % beat + r > beat {
                continue;
            }
            return (v, r);
        }
    }
    (Value { base: m.shortest(), dotted: false }, 1)
}

/// The symbols for rows `s..e`: a note (`note`) or a rest, cut at bar lines.
fn span(out: &mut Vec<Sym>, s: usize, e: usize, m: &Meter, note: Option<usize>) {
    let bar = m.bar();
    let first = out.len();
    let mut p = s;
    while p < e {
        let bar_end = (p / bar + 1) * bar;
        let q = e.min(bar_end);
        if note.is_none() && p.is_multiple_of(bar) && q == bar_end {
            out.push(Sym { start: p, len: bar, value: Value { base: 0, dotted: false }, note, tied: false, cont: false, bar_rest: true });
            p = q;
            continue;
        }
        while p < q {
            let (value, r) = pick(p % bar, q - p, m);
            out.push(Sym { start: p, len: r, value, note, tied: false, cont: false, bar_rest: false });
            p += r;
        }
    }
    if note.is_some() {
        let n = out.len();
        for (k, s) in out[first..].iter_mut().enumerate() {
            s.tied = first + k + 1 < n;
            s.cont = k > 0;
        }
    }
}

/// Channel rows as a stave; `noise` for the noise channel.
pub fn staff(rows: &[String], m: &Meter, noise: bool) -> Staff {
    let notes = roll::notes(rows);
    let total = rows.len();
    let mut syms = vec![];
    let mut t = 0;
    for (k, n) in notes.iter().enumerate() {
        if n.start > t {
            span(&mut syms, t, n.start, m, None);
        }
        span(&mut syms, n.start, n.end().min(total), m, Some(k));
        t = n.end();
    }
    if t < total {
        span(&mut syms, t, total, m, None);
    }
    let clef = if noise {
        Clef::Percussion
    } else {
        let mean = notes.iter().map(|n| n.midi as f32).sum::<f32>() / notes.len().max(1) as f32;
        if notes.is_empty() || mean >= 57.0 { Clef::Treble } else { Clef::Bass }
    };
    Staff { notes, syms, clef }
}

/// The rows a stave says (`total` of them): its notes put together from their tied parts.
pub fn rows_of(st: &Staff, total: usize) -> Vec<String> {
    let mut notes: Vec<Note> = vec![];
    for s in &st.syms {
        let Some(k) = s.note else { continue };
        if s.cont
            && let Some(n) = notes.last_mut()
        {
            n.len += s.len;
        } else {
            notes.push(Note { start: s.start, len: s.len, ..st.notes[k].clone() });
        }
    }
    roll::rows(&notes, total)
}

/// Where a note goes: the white-key step (C4 is 28) and whether it's sharp (in C major).
pub fn step(midi: u8) -> (i32, bool) {
    const STEPS: [(i32, bool); 12] = [(0, false), (0, true), (1, false), (1, true), (2, false), (3, false), (3, true), (4, false), (4, true), (5, false), (5, true), (6, false)];
    let (s, sharp) = STEPS[midi as usize % 12];
    ((midi as i32 / 12 - 1) * 7 + s, sharp)
}

/// Half-spaces above the stave's bottom line (a line every two), and whether it's sharp.
pub fn position(midi: u8, clef: Clef) -> (i32, bool) {
    let (s, sharp) = step(midi);
    let bottom = match clef {
        Clef::Treble => 30,     // E4
        Clef::Bass => 18,       // G2
        Clef::Percussion => 32, // the line (pos 4) stands for B4: unused, notes sit on it
    };
    (s - bottom, sharp)
}

/// The semitone of a note letter above C.
fn letter_semitone(letter: char) -> Option<i32> {
    Some(match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    })
}

/// The note `letter` names closest to `near` (as a score program picks the octave; a tie
/// goes down).
pub fn letter_pitch(letter: char, near: u8) -> Option<u8> {
    let s = letter_semitone(letter)?;
    (0..11).map(|o| o * 12 + s).filter(|m| (0..=127).contains(m)).min_by_key(|&m| ((m - near as i32).abs(), m)).map(|m| m as u8)
}

/// The note `letter` names just above `below` (a note added over another).
pub fn letter_above(letter: char, below: u8) -> Option<u8> {
    let s = letter_semitone(letter)?;
    (0..11).map(|o| o * 12 + s).find(|&m| m > below as i32 && m <= 127).map(|m| m as u8)
}

/// The natural note at `pos` half-spaces above the bottom line.
pub fn pitch_at(pos: i32, clef: Clef) -> u8 {
    let bottom = match clef {
        Clef::Treble => 30,
        Clef::Bass => 18,
        Clef::Percussion => 32,
    };
    let s = pos + bottom;
    const WHITE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    ((s.div_euclid(7) + 1) * 12 + WHITE[s.rem_euclid(7) as usize]).clamp(0, 127) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music;
    use crate::template::blank_project;

    fn s(rows: &[&str]) -> Vec<String> {
        rows.iter().map(|r| r.to_string()).collect()
    }

    /// The stave covers every row once, in order, never across a bar line; each part lasts
    /// what its value says (a bar rest its bar); a note's parts are tied one to the next; and
    /// read back it gives the rows as the roll writes them.
    fn round_trip(rows: &[String], m: &Meter) {
        let st = staff(rows, m, false);
        let mut t = 0;
        for (k, y) in st.syms.iter().enumerate() {
            assert_eq!(y.start, t, "{rows:?}: contiguous at {k}");
            assert!(y.len > 0);
            assert_eq!(y.start / m.bar(), (y.start + y.len - 1) / m.bar(), "{rows:?}: {y:?} crosses a bar line");
            if y.bar_rest {
                assert_eq!((y.start % m.bar(), y.len, y.note), (0, m.bar(), None));
            } else {
                assert_eq!(y.value.rows(m), Some(y.len), "{rows:?}: {y:?}");
            }
            if y.tied {
                let next = &st.syms[k + 1];
                assert!(next.cont && next.note == y.note, "{rows:?}: {y:?} ties to {next:?}");
            }
            t += y.len;
        }
        assert_eq!(t, rows.len());
        let want = roll::rows(&roll::notes(rows), rows.len());
        assert_eq!(rows_of(&st, rows.len()), want, "{rows:?}");
    }

    /// Rows to the score and back, for the templates, odd rows, every example's music, and a
    /// thousand made-up channels in four meters.
    #[test]
    fn rows_to_score_and_back() {
        let m = Meter::default();
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let v = music::find(&p, &mu).unwrap().value;
        for ch in music::channels(&v) {
            round_trip(&ch, &m);
        }
        round_trip(&s(&["-", "", "C4 lead", "", "D4 bass", "-", "off", "off", "E4", "F4 lead", "-", "", "G4", "-", "-", "-", "-", "-", "-", "-", "-", "-", "A4"]), &m);
        round_trip(&s(&[]), &m);
        round_trip(&s(&["off"; 40]), &m);
        for ex in ["demo", "platformer", "scroller", "shmup"] {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(ex);
            let p = crate::project::read_folder(&dir).unwrap();
            let tunes: Vec<_> = p.files.keys().filter(|k| k.starts_with("music/") || k.starts_with("sounds/")).cloned().collect();
            assert!(!tunes.is_empty() || ex == "demo", "{ex} has music");
            for path in tunes {
                let v = p.read_json(&path).unwrap();
                for ch in music::channels(&v) {
                    round_trip(&ch, &m);
                }
            }
        }
        let mut seed = 12345u32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % n
        };
        let meters = [m, Meter { rows_per_beat: 3, beats_per_bar: 4 }, Meter { rows_per_beat: 2, beats_per_bar: 3 }, Meter { rows_per_beat: 6, beats_per_bar: 2 }];
        for k in 0..1000 {
            let len = rnd(70) as usize;
            let rows: Vec<String> = (0..len)
                .map(|_| match rnd(10) {
                    0..=2 => format!("{} lead", crate::music_ui::note_name(40 + rnd(40) as u8)),
                    3 => "off".into(),
                    4 => String::new(),
                    _ => "-".into(),
                })
                .collect();
            round_trip(&rows, &meters[k % meters.len()]);
        }
    }

    #[test]
    fn values_clefs_and_places() {
        let m = Meter::default();
        assert_eq!(m.time_signature(), (4, 4));
        assert_eq!(Meter { rows_per_beat: 3, beats_per_bar: 4 }.time_signature(), (12, 8));
        assert_eq!(Meter { rows_per_beat: 4, beats_per_bar: 3 }.time_signature(), (3, 4));
        // A five-row note from the bar's start: a quarter tied to a sixteenth. Then a rest
        // to the end of the bar, a whole-bar rest, and a dotted half across the next.
        let rows = s(&["C4 lead", "-", "-", "-", "-", "off", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-"]);
        let mut rows = rows;
        rows.extend(s(&["off"; 16]));
        rows.extend(s(&["G4", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-", "off", "-", "-", "-"]));
        let st = staff(&rows, &m, false);
        let got: Vec<(usize, u8, bool, bool, bool)> = st.syms.iter().map(|y| (y.len, y.value.base, y.value.dotted, y.note.is_some(), y.tied)).collect();
        assert_eq!(&got[..2], &[(4, 2, false, true, true), (1, 4, false, true, false)]);
        assert!(st.syms.iter().any(|y| y.bar_rest && y.start == 16));
        assert!(st.syms.iter().any(|y| y.start == 32 && y.len == 12 && y.value == Value { base: 1, dotted: true }));
        assert_eq!(st.clef, Clef::Treble);
        assert_eq!(staff(&s(&["C3 bass", "-", "G2"]), &m, false).clef, Clef::Bass);
        assert_eq!(staff(&s(&["C4 kick"]), &m, true).clef, Clef::Percussion);
        // Middle C: a ledger line below the treble stave, above the bass. F#5 the top line.
        assert_eq!(position(60, Clef::Treble), (-2, false));
        assert_eq!(position(60, Clef::Bass), (10, false));
        assert_eq!(position(78, Clef::Treble), (8, true));
        assert_eq!(step(61), (28, true));
    }

    /// Letters take the octave nearest the note before; Shift's chord note goes above; a
    /// place on the stave is its natural note.
    #[test]
    fn pitches_from_letters_and_places() {
        assert_eq!(letter_pitch('D', 60), Some(62));
        assert_eq!(letter_pitch('B', 60), Some(59));
        assert_eq!(letter_pitch('G', 48), Some(43), "G below C3, not above");
        assert_eq!(letter_pitch('F', 59), Some(53), "a tie (a tritone) goes down");
        assert_eq!(letter_pitch('H', 60), None);
        assert_eq!(letter_above('E', 60), Some(64));
        assert_eq!(letter_above('C', 60), Some(72));
        for m in [36u8, 43, 48, 55, 60, 64, 71, 77, 84, 96] {
            for clef in [Clef::Treble, Clef::Bass] {
                assert_eq!(pitch_at(position(m, clef).0, clef), m, "{m} {clef:?}");
            }
        }
        assert_eq!(pitch_at(position(61, Clef::Treble).0, Clef::Treble), 60, "C# sits on C's place");
    }
}
