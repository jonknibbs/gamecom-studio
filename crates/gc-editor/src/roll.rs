//! The piano roll's notes: a channel's rows read as notes and written back. A row with a note
//! starts one; `-` and empty rows hold it; `off`, the next note or the end of the rows ends
//! it. Written back, a note is its row (the instrument named only where it changes, or where
//! the file named it), holds, and `off` after it unless another note starts there. The rows
//! stay the truth: the tracker shows what the roll wrote, and a test checks that reading and
//! writing builds the same cart.

use serde_json::Value;

use crate::music;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub start: usize,
    pub len: usize,
    pub midi: u8,
    /// The instrument it plays (the row's, or the one before it).
    pub inst: Option<String>,
    /// Its row names the instrument.
    pub named: bool,
}

impl Note {
    pub fn end(&self) -> usize {
        self.start + self.len
    }
}

/// A row's note and instrument, if it starts one.
fn parse(row: &str) -> Option<(u8, Option<String>)> {
    let mut w = row.split_whitespace();
    let midi = crate::music_ui::note_midi(w.next()?)?;
    Some((midi, w.next().map(str::to_owned)))
}

/// A channel's notes, in order.
pub fn notes(rows: &[String]) -> Vec<Note> {
    let mut out: Vec<Note> = vec![];
    let mut inst: Option<String> = None;
    let mut open = false;
    for (r, row) in rows.iter().enumerate() {
        let t = row.trim();
        if t == "off" {
            open = false;
        } else if let Some((midi, named)) = parse(t) {
            if named.is_some() {
                inst = named.clone();
            }
            out.push(Note { start: r, len: 1, midi, inst: inst.clone(), named: named.is_some() });
            open = true;
        } else if open && let Some(n) = out.last_mut() {
            n.len += 1;
        }
    }
    out
}

/// A channel's rows for these notes (sorted, not overlapping), at least `len` rows.
pub fn rows(notes: &[Note], len: usize) -> Vec<String> {
    let total = notes.iter().map(Note::end).max().unwrap_or(0).max(len);
    let mut out = vec!["-".to_owned(); total];
    let mut inst: Option<&str> = None;
    for (k, n) in notes.iter().enumerate() {
        let name = crate::music_ui::note_name(n.midi);
        let changes = n.inst.as_deref() != inst;
        out[n.start] = match &n.inst {
            Some(i) if n.named || changes => format!("{name} {i}"),
            _ => name,
        };
        if n.inst.is_some() {
            inst = n.inst.as_deref();
        }
        let next = notes.get(k + 1).map(|m| m.start);
        if n.end() < total && next != Some(n.end()) {
            out[n.end()] = "off".into();
        }
    }
    out
}

/// The notes of channel `ch` of a music or effect file.
pub fn channel_notes(v: &Value, ch: usize) -> Vec<Note> {
    music::channels(v).get(ch).map(|r| notes(r)).unwrap_or_default()
}

/// Write channel `ch`'s notes back (every channel kept as long as the longest).
fn write(v: &mut Value, ch: usize, notes: &[Note]) {
    let mut chans = music::channels(v);
    if ch >= chans.len() {
        return;
    }
    let len = chans.iter().map(Vec::len).max().unwrap_or(0);
    chans[ch] = rows(notes, len);
    music::set_channels(v, chans);
}

/// Put `n` in, making room: notes starting under it go, one running into it is cut short.
fn place(mut notes: Vec<Note>, n: Note) -> Vec<Note> {
    notes.retain(|m| !(m.start >= n.start && m.start < n.end()));
    for m in &mut notes {
        if m.start < n.start && m.end() > n.start {
            m.len = n.start - m.start;
        }
    }
    notes.push(n);
    notes.sort_by_key(|m| m.start);
    notes
}

/// Add a note on channel `ch` with instrument `inst` (named in its row if the note before it
/// plays another).
pub fn add(v: &mut Value, ch: usize, start: usize, len: usize, midi: u8, inst: Option<&str>) {
    let notes = channel_notes(v, ch);
    let n = Note { start, len: len.max(1), midi, inst: inst.map(str::to_owned), named: false };
    write(v, ch, &place(notes, n));
}

/// Move note `k` of channel `ch` to row `start` and pitch `midi`, keeping its length.
pub fn move_note(v: &mut Value, ch: usize, k: usize, start: usize, midi: u8) {
    let mut notes = channel_notes(v, ch);
    if k >= notes.len() {
        return;
    }
    let mut n = notes.remove(k);
    (n.start, n.midi) = (start, midi);
    write(v, ch, &place(notes, n));
}

/// Make note `k` of channel `ch` last `len` rows (it cuts into what follows).
pub fn resize(v: &mut Value, ch: usize, k: usize, len: usize) {
    let mut notes = channel_notes(v, ch);
    if k >= notes.len() {
        return;
    }
    let mut n = notes.remove(k);
    n.len = len.max(1);
    write(v, ch, &place(notes, n));
}

pub fn delete(v: &mut Value, ch: usize, k: usize) {
    let mut notes = channel_notes(v, ch);
    if k < notes.len() {
        notes.remove(k);
        write(v, ch, &notes);
    }
}

/// Make rows `start..start + len` of channel `ch` a rest: notes starting there go, one
/// running into it is cut short, and the rows grow to reach its end.
pub fn clear(v: &mut Value, ch: usize, start: usize, len: usize) {
    let mut notes = channel_notes(v, ch);
    notes.retain(|m| !(m.start >= start && m.start < start + len));
    for m in &mut notes {
        if m.start < start && m.end() > start {
            m.len = start - m.start;
        }
    }
    let mut chans = music::channels(v);
    if ch >= chans.len() {
        return;
    }
    let total = chans.iter().map(Vec::len).max().unwrap_or(0).max(start + len);
    chans[ch] = rows(&notes, total);
    music::set_channels(v, chans);
}

/// No note of channel `ch` sounds in rows `start..start + len`.
pub fn free(v: &Value, ch: usize, start: usize, len: usize) -> bool {
    channel_notes(v, ch).iter().all(|n| n.end() <= start || n.start >= start + len)
}

/// Move the notes of channel `ch` starting at these rows up `by` semitones (down if
/// negative), within MIDI's range.
pub fn transpose(v: &mut Value, ch: usize, starts: &[usize], by: i32) {
    let mut notes = channel_notes(v, ch);
    for n in notes.iter_mut().filter(|n| starts.contains(&n.start)) {
        n.midi = (n.midi as i32 + by).clamp(0, 127) as u8;
    }
    write(v, ch, &notes);
}

/// Move the notes of channel `ch` starting at these rows `by` rows later (earlier if
/// negative, never before row 0) and `semis` semitones up, within MIDI's range. Where they
/// land, notes starting under them go and one running in is cut short. Gives where they now
/// start.
pub fn move_notes(v: &mut Value, ch: usize, starts: &[usize], by: i64, semis: i32) -> Vec<usize> {
    let (moved, mut rest): (Vec<Note>, Vec<Note>) = channel_notes(v, ch).into_iter().partition(|n| starts.contains(&n.start));
    let by = by.max(-(moved.iter().map(|n| n.start).min().unwrap_or(0) as i64));
    let mut at = vec![];
    for n in moved {
        let start = (n.start as i64 + by) as usize;
        at.push(start);
        rest = place(rest, Note { start, midi: (n.midi as i32 + semis).clamp(0, 127) as u8, ..n });
    }
    write(v, ch, &rest);
    at
}

/// Give the notes of channel `ch` starting at these rows instrument `inst`. The notes after
/// them keep theirs (named in their rows where it now changes).
pub fn set_instrument(v: &mut Value, ch: usize, starts: &[usize], inst: &str) {
    let mut notes = channel_notes(v, ch);
    for n in notes.iter_mut().filter(|n| starts.contains(&n.start)) {
        n.inst = Some(inst.to_owned());
    }
    write(v, ch, &notes);
}

/// Delete the notes of channel `ch` starting at these rows.
pub fn delete_at(v: &mut Value, ch: usize, starts: &[usize]) {
    let mut notes = channel_notes(v, ch);
    notes.retain(|n| !starts.contains(&n.start));
    write(v, ch, &notes);
}

/// Play rows `start..start + len` twice: a copy of them goes in straight after, on every
/// channel, and what came after moves along. A note running into them from before starts
/// again at the copy's start (the copy is what they sound like), cut to their end; one held
/// past their end goes on after the copy, starting again there.
pub fn duplicate(v: &mut Value, start: usize, len: usize) {
    if len == 0 {
        return;
    }
    let end = start + len;
    let mut chans = music::channels(v);
    let total = chans.iter().map(Vec::len).max().unwrap_or(0).max(end) + len;
    for ch in &mut chans {
        let mut out = vec![];
        for n in notes(ch) {
            // What it plays within the rows, copied after them.
            let (a, b) = (n.start.max(start), n.end().min(end));
            if a < b {
                out.push(Note { start: a + len, len: b - a, named: false, ..n.clone() });
            }
            if n.end() <= end {
                out.push(n);
            } else if n.start >= end {
                out.push(Note { start: n.start + len, ..n });
            } else {
                out.push(Note { len: end - n.start, ..n.clone() });
                out.push(Note { start: end + len, len: n.end() - end, named: false, ..n });
            }
        }
        out.sort_by_key(|n| n.start);
        *ch = rows(&out, total);
    }
    music::set_channels(v, chans);
}

/// Notes copied: each with its channel counted from the first channel copied and its start
/// from the first note, and the rows from the first note to the end of the last (pasting
/// makes them a rest first, so the gaps between the notes come too).
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub rows: usize,
    pub notes: Vec<(usize, Note)>,
}

/// What the clipboard's text says it is.
const CLIP_FORMAT: &str = "gcs-notes";

impl Clip {
    /// The notes of `v` starting at these rows, by channel; None if there are none.
    pub fn copy(v: &Value, sel: &std::collections::BTreeMap<usize, Vec<usize>>) -> Option<Clip> {
        let picked: Vec<(usize, Note)> =
            sel.iter().flat_map(|(ch, starts)| channel_notes(v, *ch).into_iter().filter(|n| starts.contains(&n.start)).map(|n| (*ch, n))).collect();
        let ch0 = picked.iter().map(|p| p.0).min()?;
        let row0 = picked.iter().map(|p| p.1.start).min()?;
        let end = picked.iter().map(|p| p.1.end()).max()?;
        let notes = picked.into_iter().map(|(ch, n)| (ch - ch0, Note { start: n.start - row0, named: false, ..n })).collect();
        Some(Clip { rows: end - row0, notes })
    }

    /// As text for the system clipboard (JSON), so it pastes into other music too.
    pub fn text(&self) -> String {
        let notes: Vec<Value> = self
            .notes
            .iter()
            .map(|(ch, n)| serde_json::json!({ "channel": ch, "start": n.start, "len": n.len, "midi": n.midi, "instrument": n.inst }))
            .collect();
        serde_json::json!({ "format": CLIP_FORMAT, "rows": self.rows, "notes": notes }).to_string()
    }

    /// Back from the clipboard's text: None if it isn't notes.
    pub fn from_text(t: &str) -> Option<Clip> {
        let v: Value = serde_json::from_str(t.trim()).ok()?;
        if v["format"] != CLIP_FORMAT {
            return None;
        }
        let mut notes = vec![];
        for n in v["notes"].as_array()? {
            let u = |k: &str| n[k].as_u64().map(|x| x as usize);
            let midi = u("midi").filter(|m| *m < 128)? as u8;
            let note = Note { start: u("start")?, len: u("len")?.max(1), midi, inst: n["instrument"].as_str().map(str::to_owned), named: false };
            notes.push((u("channel")?, note));
        }
        let rows = notes.iter().map(|(_, n)| n.end()).max().unwrap_or(0).max(v["rows"].as_u64().unwrap_or(0) as usize);
        (!notes.is_empty()).then_some(Clip { rows, notes })
    }

    /// Paste at row `row` of channel `ch` (the first channel copied goes there, the others
    /// below it): the rows it covers on each of those channels become a rest, then take its
    /// notes. An instrument the file doesn't have becomes `fallback` (the one being edited). Gives where each note
    /// now starts (channel, row), or why it can't.
    pub fn paste(&self, v: &mut Value, ch: usize, row: usize, fallback: Option<&str>) -> Result<Vec<(usize, usize)>, String> {
        let chans = music::channels(v).len();
        let span = self.notes.iter().map(|n| n.0).max().unwrap_or(0) + 1;
        if ch + span > chans {
            return Err(format!("What's copied takes {span} staves: there aren't that many from this one down."));
        }
        let have = music::instrument_ids(v);
        let inst = |i: &Option<String>| match i {
            Some(i) if have.contains(i) => Ok(i.clone()),
            _ => fallback.map(str::to_owned).ok_or_else(|| match i {
                Some(i) if !have.is_empty() => format!("There's no instrument \"{i}\" here: pick one to paste with."),
                _ => "Add an instrument first: a note needs one.".to_owned(),
            }),
        };
        let insts = self.notes.iter().map(|(_, n)| inst(&n.inst)).collect::<Result<Vec<_>, _>>()?;
        let mut used: Vec<usize> = self.notes.iter().map(|n| n.0).collect();
        used.sort_unstable();
        used.dedup();
        for c in used {
            clear(v, ch + c, row, self.rows);
        }
        let mut at = vec![];
        for ((c, n), i) in self.notes.iter().zip(insts) {
            add(v, ch + c, row + n.start, n.len, n.midi, Some(&i));
            at.push((ch + c, row + n.start));
        }
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;
    use serde_json::json;

    fn s(rows: &[&str]) -> Vec<String> {
        rows.iter().map(|r| r.to_string()).collect()
    }

    /// What each channel plays on each row, as the compiler reads the rows: silent, or a
    /// time constant and instrument, and whether the note starts there.
    fn played(v: &Value) -> Vec<Vec<Option<(u16, String, bool)>>> {
        use gc_studio::sound::Row;
        let text = serde_json::to_string(v).unwrap();
        let j = gc_studio::json::parse(&text).unwrap();
        let n = gc_studio::project::N::root(&j);
        let snd = if music::is_music(v) { gc_studio::sound::load_music("m.json", &n) } else { gc_studio::sound::load_effect("s.json", &n) }.unwrap();
        snd.streams
            .iter()
            .map(|st| {
                let (mut now, mut inst) = (None::<u16>, String::new());
                st.iter()
                    .flatten()
                    .map(|r| match r {
                        Row::Off => {
                            now = None;
                            None
                        }
                        Row::Hold => now.map(|p| (p, inst.clone(), false)),
                        Row::Note(p, i) => {
                            if let Some(i) = i {
                                inst = i.clone();
                            }
                            now = Some(*p);
                            Some((*p, inst.clone(), true))
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// Read as notes and written back, every channel plays the same, row by row: the
    /// templates and rows with instruments changing, empty rows, offs twice, holds before the
    /// first note, a note on the last row, and one note straight after another.
    #[test]
    fn rows_read_as_notes_play_the_same() {
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let (p, sf) = music::add_sound(&p, "Blip");
        let odd = json!([
            ["-", "", "C4 lead", "", "D4 bass", "-", "off", "off", "E4", "F4 lead", "-", "", "G4"],
            ["off", "C3 bass", "C#3", "Db3 lead", "-", "-", "-", "-", "off", "-", "B2", "", "-"],
        ]);
        let p = music::update(&p, &mu, |v| v["channels"] = odd.clone());
        for id in [&mu, &sf] {
            let v = music::find(&p, id).unwrap().value;
            let n = music::channels(&v).len();
            let len = music::row_count(&v);
            let mut w = v.clone();
            let chans: Vec<Vec<String>> = (0..n).map(|c| rows(&channel_notes(&v, c), len)).collect();
            music::set_channels(&mut w, chans);
            assert_eq!(played(&v), played(&w), "{id} plays the same");
            if id == &mu {
                assert_eq!(music::channels(&w)[0], s(&["-", "-", "C4 lead", "-", "D4 bass", "-", "off", "-", "E4", "F4 lead", "-", "-", "G4"]));
                assert_eq!(music::channels(&w)[1], s(&["-", "C3 bass", "C#3", "C#3 lead", "-", "-", "-", "-", "off", "-", "B2", "-", "-"]));
            }
            let q = music::update(&p, id, |x| *x = w.clone());
            let pq = crate::preview::preview_project(&q, id, 0).unwrap();
            gc_studio::build(&pq.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        }
    }

    /// Copied, a selection keeps its gaps and its channels; as text it comes back the same;
    /// pasted, the rows it covers are cleared first, a note running into them is cut short,
    /// instruments the file doesn't have become the fallback, and too few staves below, a
    /// file with no instruments or text that isn't notes are refused, changing nothing.
    #[test]
    fn notes_are_copied_and_pasted() {
        use std::collections::BTreeMap;
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let mut v = music::find(&p, &mu).unwrap().value;
        music::set_channels(
            &mut v,
            vec![
                s(&["C4 lead", "-", "D4", "-", "off", "-", "E4", "-", "off", "", "", "", "", "", "", ""]),
                s(&["", "", "G2 bass", "-", "-", "-", "off", "", "", "", "", "", "", "", "", ""]),
            ],
        );
        // D4, E4 and the bass's G2: the rest between them comes too.
        let sel: BTreeMap<usize, Vec<usize>> = [(0, vec![2, 6]), (1, vec![2])].into();
        let clip = Clip::copy(&v, &sel).unwrap();
        assert_eq!(clip.rows, 6);
        let got: Vec<(usize, usize, usize, u8)> = clip.notes.iter().map(|(c, n)| (*c, n.start, n.len, n.midi)).collect();
        assert_eq!(got, [(0, 0, 2, 62), (0, 4, 2, 64), (1, 0, 4, 43)]);
        assert_eq!(Clip::from_text(&clip.text()), Some(clip.clone()));
        assert_eq!(Clip::copy(&v, &BTreeMap::new()), None);
        assert_eq!(Clip::copy(&v, &[(0, vec![1])].into()), None, "no note starts there");

        // At row 9: C4 ran to row 1, and the rows 9-14 are D4, a rest, E4 on Tone 1; G2 on Tone 2.
        let mut w = v.clone();
        assert_eq!(clip.paste(&mut w, 0, 9, None), Ok(vec![(0, 9), (0, 13), (1, 9)]));
        let c = music::channels(&w);
        assert_eq!(c[0][8..16], s(&["off", "D4", "-", "off", "-", "E4", "-", "off"]));
        assert_eq!(c[1][8..14], s(&["-", "G2", "-", "-", "-", "off"]));
        assert_eq!(channel_notes(&w, 0)[..3], channel_notes(&v, 0)[..], "what was there stays");
        // Over a note: it's cut short where the paste starts.
        let one = Clip::copy(&v, &[(0, vec![6])].into()).unwrap();
        let mut w = v.clone();
        one.paste(&mut w, 0, 1, None).unwrap();
        assert_eq!(music::channels(&w)[0][..5], s(&["C4 lead", "E4", "-", "off", "-"]));
        // Into a file whose instruments are called something else: the fallback.
        let mut other = v.clone();
        music::rename_instrument(&mut other, "lead", "flute").unwrap();
        let mut w = other.clone();
        let only_e = Clip::copy(&v, &[(0, vec![6])].into()).unwrap();
        assert!(only_e.paste(&mut w, 0, 14, None).unwrap_err().contains("no instrument \"lead\""));
        only_e.paste(&mut w, 1, 0, Some("bass")).unwrap();
        assert_eq!(music::channels(&w)[1][0], "E4 bass");
        // Refused, changing nothing.
        let mut w = v.clone();
        assert!(clip.paste(&mut w, 1, 0, None).unwrap_err().contains("2 staves"));
        assert_eq!(w, v);
        assert_eq!(Clip::from_text("C4 lead"), None);
        assert_eq!(Clip::from_text(r#"{"format":"gcs-notes","notes":[]}"#), None);
    }

    /// A bar played twice: the copy goes in after it on both channels and the rest moves
    /// along; a note held into the bar starts again at the copy, one held out of it goes on
    /// after the copy; it plays as the bar then the bar again, and still builds.
    #[test]
    fn a_bar_is_duplicated() {
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let mut v = music::find(&p, &mu).unwrap().value;
        music::set_channels(
            &mut v,
            vec![
                s(&["C4 lead", "-", "D4", "-", "E4", "-", "F4", "-", "G4", "off"]),
                s(&["C3 bass", "-", "-", "-", "-", "-", "G2", "-", "-", "-"]),
            ],
        );
        // Rows 2-5: D4 E4 on the lead; the bass's C3 held into them, G2 starting after.
        let mut w = v.clone();
        duplicate(&mut w, 2, 4);
        let c = music::channels(&w);
        assert_eq!(c[0], s(&["C4 lead", "-", "D4", "-", "E4", "-", "D4", "-", "E4", "-", "F4", "-", "G4", "off"]));
        assert_eq!(c[1], s(&["C3 bass", "-", "-", "-", "-", "-", "C3", "-", "-", "-", "G2", "-", "-", "-"]));
        // Rows 5-6, E4's end and F4's start: E4 F4 again, then the rest of F4 after the copy.
        let mut w = v.clone();
        duplicate(&mut w, 5, 2);
        assert_eq!(music::channels(&w)[0], s(&["C4 lead", "-", "D4", "-", "E4", "-", "F4", "E4", "F4", "F4", "G4", "off"]));
        // Past the end: the rows grow.
        let mut w = v.clone();
        duplicate(&mut w, 8, 4);
        assert_eq!(music::channels(&w)[0], s(&["C4 lead", "-", "D4", "-", "E4", "-", "F4", "-", "G4", "off", "-", "-", "G4", "off", "-", "-"]));
        let q = music::update(&p, &mu, |x| *x = w.clone());
        let pq = crate::preview::preview_project(&q, &mu, 0).unwrap();
        gc_studio::build(&pq.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    /// D4 and E4 given the bass: the rows name it at D4, and F4 after them stays the lead
    /// (named again there); then E4 alone back to the lead: named, and D4 stays the bass.
    /// D4 and E4 moved a beat later and up a tone: E4 F#4 where E4 and F4 were (F4 goes),
    /// and D4's rows a rest; moved back before row 0 they stop at it; out of the rows, the
    /// rows grow.
    #[test]
    fn notes_are_moved_in_time_and_pitch() {
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let mut v = music::find(&p, &mu).unwrap().value;
        music::set_channels(&mut v, vec![s(&["C4 lead", "-", "D4", "-", "E4", "-", "F4", "-", "off"])]);
        let mut w = v.clone();
        assert_eq!(move_notes(&mut w, 0, &[2, 4], 2, 2), [4, 6]);
        assert_eq!(music::channels(&w)[0], s(&["C4 lead", "-", "off", "-", "E4", "-", "F#4", "-", "off"]));
        let mut w = v.clone();
        assert_eq!(move_notes(&mut w, 0, &[2, 4], -5, 0), [0, 2], "stops at row 0");
        assert_eq!(music::channels(&w)[0][..5], s(&["D4 lead", "-", "E4", "-", "off"]), "C4 under D4 goes");
        let mut w = v.clone();
        assert_eq!(move_notes(&mut w, 0, &[6], 4, -12), [10]);
        assert_eq!(music::channels(&w)[0][6..], s(&["off", "-", "-", "-", "F3", "-"]));
    }

    #[test]
    fn notes_change_instrument() {
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let mut v = music::find(&p, &mu).unwrap().value;
        music::set_channels(&mut v, vec![s(&["C4 lead", "D4", "E4", "F4", "off"]), s(&["", "", "", "", ""])]);
        set_instrument(&mut v, 0, &[1, 2], "bass");
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "D4 bass", "E4", "F4 lead", "off"]));
        set_instrument(&mut v, 0, &[2], "lead");
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "D4 bass", "E4 lead", "F4 lead", "off"]), "F4 keeps its name (the file named it)");
        let insts: Vec<_> = channel_notes(&v, 0).into_iter().map(|n| n.inst.unwrap()).collect();
        assert_eq!(insts, ["lead", "bass", "lead", "lead"]);
    }

    #[test]
    fn notes_are_added_moved_lengthened_and_deleted() {
        let mut v = json!({ "format": "gcs-music", "channels": [["C4 lead", "-", "-", "-", "E4", "-", "off", "-"]] });
        assert_eq!(channel_notes(&v, 0), vec![
            Note { start: 0, len: 4, midi: 60, inst: Some("lead".into()), named: true },
            Note { start: 4, len: 2, midi: 64, inst: Some("lead".into()), named: false },
        ]);
        // Over the first note's end: it's cut short.
        add(&mut v, 0, 2, 1, 62, Some("lead"));
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "-", "D4", "off", "E4", "-", "off", "-"]));
        // Past the end, with another instrument: the rows grow, and it's named.
        add(&mut v, 0, 9, 2, 67, Some("bass"));
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "-", "D4", "off", "E4", "-", "off", "-", "-", "G4 bass", "-"]));
        // E4 up to F4 and later; then lengthened over the G.
        move_note(&mut v, 0, 2, 6, 65);
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "-", "D4", "off", "-", "-", "F4", "-", "off", "G4 bass", "-"]));
        resize(&mut v, 0, 2, 5);
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "-", "D4", "off", "-", "-", "F4", "-", "-", "-", "-"]));
        delete(&mut v, 0, 1);
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "-", "off", "-", "-", "-", "F4", "-", "-", "-", "-"]));
    }

    #[test]
    fn rests_chords_room_transposing_and_deleting_by_row() {
        let mut v = json!({ "format": "gcs-music", "channels": [["C4 lead", "-", "-", "-", "E4", "-", "G4", "-"], ["C3 bass", "-", "-", "-"]] });
        // A rest over the C's end and the E: the C is cut short, the E goes.
        clear(&mut v, 0, 2, 4);
        assert_eq!(music::channels(&v)[0], s(&["C4 lead", "-", "off", "-", "-", "-", "G4", "-"]));
        // A rest past the end makes the rows longer (the bass, as long as the lead, held C3 to
        // row 8: the rest cuts it short).
        clear(&mut v, 1, 6, 4);
        assert_eq!(music::channels(&v)[1], s(&["C3 bass", "-", "-", "-", "-", "-", "off", "-", "-", "-"]));
        assert!(free(&v, 0, 2, 4) && !free(&v, 0, 1, 2) && !free(&v, 0, 7, 3) && free(&v, 1, 6, 4) && !free(&v, 1, 4, 3));
        transpose(&mut v, 0, &[0, 6], 12);
        assert_eq!(music::channels(&v)[0], s(&["C5 lead", "-", "off", "-", "-", "-", "G5", "-", "-", "-"]));
        transpose(&mut v, 0, &[6], -1);
        delete_at(&mut v, 0, &[0]);
        assert_eq!(music::channels(&v)[0], s(&["-", "-", "-", "-", "-", "-", "F#5 lead", "-", "-", "-"]));
    }
}
