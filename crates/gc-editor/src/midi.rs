//! MIDI files in and out. Reading takes Standard MIDI Files of format 0 or 1 (ticks a quarter
//! note; SMPTE time isn't taken), with running status and note-ons of velocity 0 as
//! note-offs. Importing picks up to two melodic sources (a track's notes on one MIDI
//! channel) for Tone 1 and 2 and one for Noise (General MIDI drums by name: kick, snare, hat,
//! tom, crash, perc), quantises them to rows (4 a beat), takes the ticks a row nearest the
//! file's tempo, and lists what it changed: the tempo, chords cut to their highest note (drum
//! hits to the lowest, so the kick wins), notes moved by octaves into the chip's range, notes
//! shorter than a row made a row long. Exporting writes the rows back: a track a channel,
//! drums by their instrument's name.

use serde_json::{Value, json};

use crate::music;
use crate::music_ui::note_name;
use crate::roll::{self, Note};

/// A note in a MIDI file, in its ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MNote {
    pub start: u64,
    pub end: u64,
    pub key: u8,
    pub vel: u8,
    pub channel: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub name: Option<String>,
    pub notes: Vec<MNote>,
}

#[derive(Clone, Debug, Default)]
pub struct Smf {
    /// Ticks a quarter note.
    pub division: u16,
    pub tracks: Vec<Track>,
    /// Microseconds a quarter note, from the tick each starts.
    pub tempos: Vec<(u64, u32)>,
    /// Time signatures: (tick, beats, beat as a power of two).
    pub meters: Vec<(u64, u8, u8)>,
    /// Key signatures: (tick, sharps, or flats if negative).
    pub keys: Vec<(u64, i8)>,
}

fn varlen(b: &[u8], at: &mut usize) -> Result<u64, String> {
    let mut v = 0u64;
    for _ in 0..4 {
        let x = *b.get(*at).ok_or("the file ends in the middle of a number")?;
        *at += 1;
        v = (v << 7) | (x & 0x7f) as u64;
        if x & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err("a number is too long".into())
}

fn be(b: &[u8]) -> u32 {
    b.iter().fold(0, |a, &x| (a << 8) | x as u32)
}

/// Read a Standard MIDI File.
pub fn read(b: &[u8]) -> Result<Smf, String> {
    if b.len() < 14 || &b[0..4] != b"MThd" {
        return Err("it isn't a MIDI file".into());
    }
    let hlen = be(&b[4..8]) as usize;
    let format = be(&b[8..10]);
    let division = be(&b[12..14]) as u16;
    if format > 1 {
        return Err(format!("it's a format {format} MIDI file; formats 0 and 1 can be imported"));
    }
    if division & 0x8000 != 0 || division == 0 {
        return Err("its time is in SMPTE frames, not beats, which can't be imported".into());
    }
    let mut smf = Smf { division, ..Default::default() };
    let mut at = 8 + hlen;
    while at + 8 <= b.len() {
        let len = be(&b[at + 4..at + 8]) as usize;
        let body = b.get(at + 8..at + 8 + len).ok_or("a track runs past the end of the file")?;
        if &b[at..at + 4] == b"MTrk" {
            let t = read_track(body, &mut smf)?;
            smf.tracks.push(t);
        }
        at += 8 + len;
    }
    if smf.tracks.is_empty() {
        return Err("it has no tracks".into());
    }
    smf.tempos.sort();
    smf.meters.sort();
    smf.keys.sort();
    Ok(smf)
}

/// Notes sounding: (channel, key) and (start, velocity), oldest first.
type Sounding = Vec<((u8, u8), (u64, u8))>;

fn read_track(b: &[u8], smf: &mut Smf) -> Result<Track, String> {
    let mut t = Track::default();
    let (mut at, mut tick, mut status) = (0usize, 0u64, 0u8);
    let mut open: Sounding = vec![];
    let close = |t: &mut Track, open: &mut Sounding, ch: u8, key: u8, tick: u64| {
        if let Some(k) = open.iter().position(|(o, _)| *o == (ch, key)) {
            let (_, (start, vel)) = open.remove(k);
            t.notes.push(MNote { start, end: tick, key, vel, channel: ch });
        }
    };
    while at < b.len() {
        tick += varlen(b, &mut at)?;
        let first = *b.get(at).ok_or("the track ends after a time")?;
        if first & 0x80 != 0 {
            status = first;
            at += 1;
        } else if status == 0 {
            return Err("a track starts with running status".into());
        }
        let data = |at: &mut usize, n: usize| -> Result<Vec<u8>, String> {
            let d = b.get(*at..*at + n).ok_or("the track ends in the middle of an event")?.to_vec();
            *at += n;
            Ok(d)
        };
        match status {
            0xff => {
                let kind = data(&mut at, 1)?[0];
                let n = varlen(b, &mut at)? as usize;
                let d = data(&mut at, n)?;
                match kind {
                    0x03 if t.name.is_none() => t.name = Some(String::from_utf8_lossy(&d).trim().to_owned()),
                    0x51 if d.len() == 3 => smf.tempos.push((tick, be(&d))),
                    0x58 if d.len() >= 2 => smf.meters.push((tick, d[0], d[1])),
                    0x59 if !d.is_empty() => smf.keys.push((tick, d[0] as i8)),
                    0x2f => break,
                    _ => {}
                }
                status = 0; // meta events don't set running status
            }
            0xf0 | 0xf7 => {
                let n = varlen(b, &mut at)? as usize;
                data(&mut at, n)?;
                status = 0;
            }
            s => {
                let ch = s & 15;
                match s & 0xf0 {
                    0x80 => {
                        let d = data(&mut at, 2)?;
                        close(&mut t, &mut open, ch, d[0], tick);
                    }
                    0x90 => {
                        let d = data(&mut at, 2)?;
                        if d[1] == 0 {
                            close(&mut t, &mut open, ch, d[0], tick);
                        } else {
                            open.push(((ch, d[0]), (tick, d[1])));
                        }
                    }
                    0xa0 | 0xb0 | 0xe0 => {
                        data(&mut at, 2)?;
                    }
                    0xc0 | 0xd0 => {
                        data(&mut at, 1)?;
                    }
                    _ => return Err(format!("an unknown event {s:#04x}")),
                }
            }
        }
    }
    // Notes never let go end with the track.
    for ((ch, key), (start, vel)) in open {
        t.notes.push(MNote { start, end: tick.max(start), key, vel, channel: ch });
    }
    t.notes.sort_by_key(|n| (n.start, n.key));
    Ok(t)
}

/// Notes from one track on one MIDI channel: what can go to a channel of the music.
#[derive(Clone, Debug)]
pub struct Source {
    pub name: String,
    pub channel: u8,
    pub notes: Vec<MNote>,
}

impl Source {
    /// General MIDI's drums are on channel 10.
    pub fn drums(&self) -> bool {
        self.channel == 9
    }

    fn mean_key(&self) -> f32 {
        self.notes.iter().map(|n| n.key as f32).sum::<f32>() / self.notes.len().max(1) as f32
    }

    /// For a picker: its name, notes and range.
    pub fn describe(&self) -> String {
        let lo = self.notes.iter().map(|n| n.key).min().unwrap_or(0);
        let hi = self.notes.iter().map(|n| n.key).max().unwrap_or(0);
        if self.drums() {
            format!("{} (drums, {} hits)", self.name, self.notes.len())
        } else {
            format!("{} ({} notes, {} to {})", self.name, self.notes.len(), note_name(lo), note_name(hi))
        }
    }
}

/// The file's notes by track and channel.
pub fn sources(smf: &Smf) -> Vec<Source> {
    let mut out = vec![];
    for (k, t) in smf.tracks.iter().enumerate() {
        let mut chans: Vec<u8> = t.notes.iter().map(|n| n.channel).collect();
        chans.sort();
        chans.dedup();
        for &c in &chans {
            let base = t.name.clone().filter(|n| !n.is_empty()).unwrap_or(format!("Track {}", k + 1));
            let name = if chans.len() > 1 { format!("{base}, channel {}", c + 1) } else { base };
            out.push(Source { name, channel: c, notes: t.notes.iter().filter(|n| n.channel == c).cloned().collect() });
        }
    }
    out
}

/// Which source each channel of the music plays (indices into `sources`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    pub tone1: Option<usize>,
    pub tone2: Option<usize>,
    pub noise: Option<usize>,
}

/// The two highest melodic sources on the tone channels (the higher on Tone 1), the drums on
/// Noise.
pub fn default_pick(src: &[Source]) -> Pick {
    let mut melodic: Vec<usize> = (0..src.len()).filter(|&k| !src[k].drums()).collect();
    melodic.sort_by(|&a, &b| src[b].mean_key().total_cmp(&src[a].mean_key()));
    let mut two: Vec<usize> = melodic.into_iter().take(2).collect();
    two.sort_by(|&a, &b| src[b].mean_key().total_cmp(&src[a].mean_key()));
    Pick { tone1: two.first().copied(), tone2: two.get(1).copied(), noise: (0..src.len()).find(|&k| src[k].drums()) }
}

/// A General MIDI drum as the noise instrument it becomes, and the note played.
fn drum(key: u8) -> (&'static str, u8) {
    match key {
        35 | 36 => ("kick", 36),
        37..=40 => ("snare", 69),
        42 | 44 | 46 => ("hat", 96),
        49 | 52 | 55 | 57 => ("crash", 93),
        41 | 43 | 45 | 47 | 48 | 50 => ("tom", 52),
        _ => ("perc", 72),
    }
}

/// The noise instrument named `name` as a General MIDI drum.
fn drum_key(name: &str) -> u8 {
    let n = name.to_lowercase();
    if n.contains("kick") || n.contains("bass") {
        36
    } else if n.contains("snare") {
        38
    } else if n.contains("hat") {
        42
    } else if n.contains("crash") || n.contains("cymbal") {
        49
    } else if n.contains("tom") {
        45
    } else {
        39
    }
}

/// The notes the sound chip can play.
fn chip_range() -> (u8, u8) {
    let ok: Vec<u8> = (0..=127u8).filter(|&m| gc_studio::sound::period(&note_name(m)).is_ok()).collect();
    (ok[0], *ok.last().unwrap())
}

/// What an import makes, and what it changed on the way.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub ticks_per_row: u8,
    pub channels: Vec<Vec<String>>,
    pub instruments: Value,
    /// The file's first time signature, if the editor offers it; its first key signature.
    pub meter: Option<crate::score::Meter>,
    pub key: i32,
    pub changes: Vec<String>,
}

/// A MIDI time signature (beats, the beat as a power of two) as a meter the editor offers,
/// a row a sixteenth: 3/4 is 3 beats of 4 rows, 6/8 2 beats of 6.
pub fn meter_of(n: u8, d: u8) -> Option<crate::score::Meter> {
    use crate::score::Meter;
    let m = match d {
        2 => Meter { rows_per_beat: 4, beats_per_bar: n as usize },
        3 if n % 3 == 0 => Meter { rows_per_beat: 6, beats_per_bar: n as usize / 3 },
        _ => return None,
    };
    Meter::CHOICES.contains(&m).then_some(m)
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Make music from the sources picked.
pub fn import(smf: &Smf, src: &[Source], pick: Pick) -> Import {
    let mut changes = vec![];
    // The tempo: whole ticks (1/60 s) a row, at 4 rows a beat.
    let tempo = smf.tempos.first().map_or(500_000, |t| t.1);
    let ticks = ((tempo as f64 / 1e6 / 4.0 * 60.0).round() as i64).clamp(1, 255) as u8;
    let bpm = |us: f64| 60e6 / us;
    let (file_bpm, our_bpm) = (bpm(tempo as f64), 3600.0 / (ticks as f64 * 4.0));
    if (file_bpm - our_bpm).abs() > 0.05 {
        changes.push(format!("Plays at {} beats a minute ({} in the file): a row is a whole number of ticks ({ticks}).", short(our_bpm), short(file_bpm)));
    }
    let distinct_tempos = {
        let mut t: Vec<u32> = smf.tempos.iter().map(|t| t.1).collect();
        t.dedup();
        t.len()
    };
    if distinct_tempos > 1 {
        changes.push(format!("The tempo changes {} in the file; the tune keeps the first.", plural(distinct_tempos - 1, "time", "times")));
    }
    // The meter and key: the first of each (a row stays a sixteenth).
    let meter = smf.meters.first().and_then(|&(_, n, d)| {
        let m = meter_of(n, d);
        if m.is_none() {
            changes.push(format!("The file is in {n}/{}; the score shows it in 4/4 (the rows are the same).", 1u32 << d));
        }
        m
    });
    let mut sigs: Vec<(u8, u8)> = smf.meters.iter().map(|m| (m.1, m.2)).collect();
    sigs.dedup();
    if sigs.len() > 1 {
        changes.push("The meter changes in the file; the score keeps the first.".into());
    }
    let key = smf.keys.first().map_or(0, |k| (k.1 as i32).clamp(-7, 7));
    let mut keys: Vec<i8> = smf.keys.iter().map(|k| k.1).collect();
    keys.dedup();
    if keys.len() > 1 {
        changes.push("The key changes in the file; the score keeps the first.".into());
    }
    let per_row = smf.division as f64 / 4.0;
    let row = |t: u64| (t as f64 / per_row).round() as usize;
    let (lo, hi) = chip_range();
    let (mut chords, mut short_notes, mut moved, mut hits) = (0, 0, 0, 0);
    let mut tracks: Vec<Vec<Note>> = vec![];
    let picks = [(pick.tone1, "lead"), (pick.tone2, "bass"), (pick.noise, "")];
    let used = picks.iter().rposition(|p| p.0.is_some()).map_or(0, |k| k + 1);
    for (k, &(p, inst)) in picks[..used].iter().enumerate() {
        let Some(s) = p.and_then(|k| src.get(k)) else {
            tracks.push(vec![]);
            continue;
        };
        let noise = k == 2;
        let drums = noise && s.drums();
        // One note a row: the highest (for drums the lowest key, so the kick wins).
        let mut ns: Vec<(usize, usize, u8)> = s.notes.iter().map(|n| (row(n.start), row(n.end), n.key)).collect();
        ns.sort_by_key(|&(r, _, k)| (r, if drums { k as i32 } else { -(k as i32) }));
        let before = ns.len();
        ns.dedup_by_key(|n| n.0);
        if drums {
            hits += before - ns.len();
        } else {
            chords += before - ns.len();
        }
        let mut notes: Vec<Note> = vec![];
        for (k, &(start, end, key)) in ns.iter().enumerate() {
            let mut len = end.saturating_sub(start);
            if len == 0 {
                len = 1;
                short_notes += 1;
            }
            if let Some(&(next, _, _)) = ns.get(k + 1) {
                len = len.min(next - start);
            }
            let (midi, inst) = if drums {
                let (name, m) = drum(key);
                (m, name.to_owned())
            } else {
                let mut m = key;
                if !(lo..=hi).contains(&m) {
                    while m < lo {
                        m += 12;
                    }
                    while m > hi {
                        m -= 12;
                    }
                    moved += 1;
                }
                (m, if noise { "noise".to_owned() } else { inst.to_owned() })
            };
            notes.push(Note { start, len, midi, inst: Some(inst), named: false });
        }
        tracks.push(notes);
    }
    if chords > 0 {
        changes.push(format!("{} cut to the highest note (a channel plays one note at a time).", plural(chords, "note of a chord", "notes of chords")));
    }
    if hits > 0 {
        changes.push(format!("{} at the same time as another left out (the lowest drum plays).", plural(hits, "drum hit", "drum hits")));
    }
    if moved > 0 {
        changes.push(format!("{} moved by octaves into the sound chip's range ({} and up).", plural(moved, "note", "notes"), note_name(lo)));
    }
    if short_notes > 0 {
        changes.push(format!("{} shorter than a row made a row long.", plural(short_notes, "note", "notes")));
    }
    let end = tracks.iter().flatten().map(Note::end).max().unwrap_or(0);
    let total = end.div_ceil(16).max(1) * 16;
    let channels: Vec<Vec<String>> = tracks.iter().map(|t| roll::rows(t, total)).collect();
    // The instruments the channels use.
    let mut instruments = serde_json::Map::new();
    for n in tracks.iter().flatten() {
        let i = n.inst.clone().unwrap_or_default();
        if instruments.contains_key(&i) {
            continue;
        }
        let v = match i.as_str() {
            "lead" => json!({ "wave": music::preset("Square"), "volume": [24, 22, 20, 18, 16, 15, 14] }),
            "bass" => json!({ "wave": music::preset("Triangle"), "volume": [26] }),
            "kick" => json!({ "volume": [28, 20, 12, 6, 0] }),
            "snare" => json!({ "volume": [24, 18, 12, 8, 4, 0] }),
            "hat" => json!({ "volume": [14, 6, 0] }),
            "crash" => json!({ "volume": [22, 20, 18, 16, 14, 12, 10, 8, 6, 4, 2, 0] }),
            _ => json!({ "volume": [22, 16, 10, 4, 0] }),
        };
        instruments.insert(i, v);
    }
    Import { ticks_per_row: ticks, channels, instruments: Value::Object(instruments), meter, key, changes }
}

/// A number with one decimal, if it has one.
fn short(x: f64) -> String {
    let r = (x * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}") }
}

/// The music file an import makes.
pub fn music_file(id: &str, name: &str, i: &Import) -> Value {
    let mut v = json!({
        "format": "gcs-music",
        "version": 1,
        "id": id,
        "name": name,
        "ticksPerRow": i.ticks_per_row,
        "loop": true,
        "instruments": i.instruments,
        "channels": i.channels,
    });
    if let Some(m) = i.meter.filter(|m| *m != crate::score::Meter::default()) {
        v["meter"] = m.json();
    }
    if i.key != 0 {
        v["key"] = i.key.into();
    }
    v
}

fn put_varlen(out: &mut Vec<u8>, mut v: u64) {
    let mut bytes = vec![(v & 0x7f) as u8];
    v >>= 7;
    while v > 0 {
        bytes.push(0x80 | (v & 0x7f) as u8);
        v >>= 7;
    }
    out.extend(bytes.iter().rev());
}

fn track_chunk(events: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let mut body = vec![];
    let mut last = 0;
    for (t, e) in events {
        put_varlen(&mut body, t - last);
        body.extend(e);
        last = *t;
    }
    put_varlen(&mut body, 0);
    body.extend([0xff, 0x2f, 0x00]);
    let mut out = b"MTrk".to_vec();
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

fn meta(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut e = vec![0xff, kind];
    put_varlen(&mut e, data.len() as u64);
    e.extend(data);
    e
}

/// A music or sound effect file as a MIDI file (format 1, 96 ticks a beat, a track a channel).
pub fn export(v: &Value) -> Vec<u8> {
    const DIVISION: u64 = 96;
    let per_row = DIVISION / 4;
    let ticks = v["ticksPerRow"].as_u64().unwrap_or(6).max(1);
    let tempo = ((ticks * 4) as f64 / 60.0 * 1e6).round() as u32;
    let name = v["name"].as_str().unwrap_or("Music");
    // The meter (as a time signature, the beat a power of two) and the key.
    let (num, den) = crate::score::Meter::of(v).time_signature();
    let key = crate::score::key_of(v) as i8 as u8;
    let mut head = vec![
        (0, meta(0x03, name.as_bytes())),
        (0, meta(0x51, &tempo.to_be_bytes()[1..])),
        (0, meta(0x58, &[num as u8, den.trailing_zeros() as u8, 24, 8])),
        (0, meta(0x59, &[key, 0])),
    ];
    let mut tracks = vec![track_chunk(&std::mem::take(&mut head))];
    let effect_ch = v["channel"].as_u64().unwrap_or(0) as usize;
    for (c, rows) in music::channels(v).iter().enumerate() {
        let ch = if music::is_music(v) { c } else { effect_ch };
        let midi_ch = if ch == 2 { 9 } else { ch as u8 };
        let mut events: Vec<(u64, Vec<u8>)> = vec![(0, meta(0x03, music::CHANNEL_NAMES.get(ch).unwrap_or(&"Channel").as_bytes()))];
        if midi_ch != 9 {
            events.push((0, vec![0xc0 | midi_ch, if ch == 0 { 80 } else { 38 }]));
        }
        for n in roll::notes(rows) {
            let key = if midi_ch == 9 { drum_key(n.inst.as_deref().unwrap_or("")) } else { n.midi };
            events.push((n.start as u64 * per_row, vec![0x90 | midi_ch, key, 100]));
            events.push((n.end() as u64 * per_row, vec![0x80 | midi_ch, key, 0]));
        }
        // Offs before ons at the same tick.
        events.sort_by_key(|(t, e)| (*t, e[0] & 0xf0 != 0x80));
        tracks.push(track_chunk(&events));
    }
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend((DIVISION as u16).to_be_bytes());
    for t in tracks {
        out.extend(t);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    /// A clean-room MIDI file, written here byte by byte: format 1, 480 ticks a beat.
    /// The conductor track: 120 beats a minute, then a change to 100, in 3/4. A melody on
    /// channel 1: C5 a beat, the chord E5 and G5, D5 a 64th long, F5 (with running status,
    /// note-ons of velocity 0 as offs, and a controller). A bass on channel 2 starting on C1,
    /// below the chip's range. Drums on channel 10: a kick with a hat at the same time, then a
    /// snare.
    pub fn clean_room_file() -> Vec<u8> {
        fn trk(body: &[u8]) -> Vec<u8> {
            let mut t = b"MTrk".to_vec();
            t.extend((body.len() as u32).to_be_bytes());
            t.extend(body);
            t
        }
        let mut f = b"MThd\0\0\0\x06\0\x01\0\x04\x01\xe0".to_vec(); // format 1, 4 tracks, 480
        f.extend(trk(&[
            0x00, 0xff, 0x03, 0x09, b'C', b'o', b'n', b'd', b'u', b'c', b't', b'o', b'r', //
            0x00, 0xff, 0x51, 0x03, 0x07, 0xa1, 0x20, // 500,000 us a beat: 120
            0x00, 0xff, 0x58, 0x04, 0x03, 0x02, 0x18, 0x08, // 3/4
            0x8f, 0x00, 0xff, 0x51, 0x03, 0x09, 0x27, 0xc0, // at 1920: 600,000 us: 100
            0x00, 0xff, 0x2f, 0x00,
        ]));
        f.extend(trk(&[
            0x00, 0xff, 0x03, 0x06, b'M', b'e', b'l', b'o', b'd', b'y', //
            0x00, 0x90, 72, 100, // C5 on
            0x83, 0x60, 72, 0, // at 480 (running status): C5 off by velocity 0
            0x00, 76, 90, // E5 on
            0x00, 79, 90, // G5 on: a chord
            0x83, 0x60, 0x80, 76, 0, // at 960: E5 off
            0x00, 79, 0, // G5 off (running status 0x80)
            0x00, 0x90, 74, 80, // D5 on
            0x1e, 74, 0, // 30 ticks later (a 64th, a quarter of a row): off
            0x83, 0x42, 0xb0, 7, 100, // at 1440, a controller (skipped)
            0x00, 0x90, 77, 80, // F5 at 1440
            0x83, 0x60, 77, 0, // off at 1920
            0x00, 0xff, 0x2f, 0x00,
        ]));
        f.extend(trk(&[
            0x00, 0xff, 0x03, 0x04, b'B', b'a', b's', b's', //
            0x00, 0xc1, 38, // a program change
            0x00, 0x91, 24, 100, // C1, below the chip
            0x87, 0x40, 0x81, 24, 0, // at 960: off
            0x00, 0x91, 43, 100, // G2
            0x87, 0x40, 43, 0, // at 1920 (running status 0x91, velocity 0)
            0x00, 0xff, 0x2f, 0x00,
        ]));
        f.extend(trk(&[
            0x00, 0xff, 0x03, 0x05, b'D', b'r', b'u', b'm', b's', //
            0x00, 0x99, 36, 110, // kick
            0x00, 42, 80, // a closed hat at the same time
            0x78, 36, 0, // off 120 later
            0x00, 42, 0,
            0x86, 0x48, 38, 110, // at 960: snare
            0x78, 38, 0,
            0x00, 0xff, 0x2f, 0x00,
        ]));
        f
    }

    #[test]
    fn a_clean_room_file_imports_with_the_changes_listed() {
        let smf = read(&clean_room_file()).unwrap();
        assert_eq!(smf.division, 480);
        assert_eq!(smf.tempos, [(0, 500_000), (1920, 600_000)]);
        let src = sources(&smf);
        let names: Vec<&str> = src.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Melody", "Bass", "Drums"]);
        assert_eq!(src[0].notes.len(), 5);
        assert!(src[2].drums());
        let pick = default_pick(&src);
        assert_eq!(pick, Pick { tone1: Some(0), tone2: Some(1), noise: Some(2) });
        let i = import(&smf, &src, pick);
        assert_eq!(i.ticks_per_row, 8);
        assert_eq!(
            i.changes,
            [
                "Plays at 112.5 beats a minute (120 in the file): a row is a whole number of ticks (8).",
                "The tempo changes 1 time in the file; the tune keeps the first.",
                "1 note of a chord cut to the highest note (a channel plays one note at a time).",
                "1 drum hit at the same time as another left out (the lowest drum plays).",
                "1 note moved by octaves into the sound chip's range (D#1 and up).",
                "1 note shorter than a row made a row long.",
            ]
        );
        // A row is 120 ticks: C5 a beat; G5 (the chord's top) a beat; D5 a row; F5 at 12.
        let s = |r: &[&str]| r.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(i.channels[0], s(&["C5 lead", "-", "-", "-", "G5", "-", "-", "-", "D5", "off", "-", "-", "F5", "-", "-", "-"]));
        assert_eq!(i.channels[1], s(&["C2 bass", "-", "-", "-", "-", "-", "-", "-", "G2", "-", "-", "-", "-", "-", "-", "-"]));
        assert_eq!(i.channels[2], s(&["C2 kick", "off", "-", "-", "-", "-", "-", "-", "A4 snare", "off", "-", "-", "-", "-", "-", "-"]));
        assert_eq!(i.instruments.as_object().unwrap().keys().cloned().collect::<Vec<_>>(), ["lead", "bass", "kick", "snare"]);
        // In 3/4, which the music keeps (the key is C, which it needn't say).
        assert_eq!(i.meter, Some(crate::score::Meter { rows_per_beat: 4, beats_per_bar: 3 }));
        // It builds.
        let (p, mu) = music::add_music(&blank_project("T"), "Song");
        let v = music_file(&mu, "Song", &i);
        assert_eq!(v["meter"], serde_json::json!({ "rowsPerBeat": 4, "beatsPerBar": 3 }));
        assert!(v.get("key").is_none());
        let p = music::update(&p, &mu, |x| *x = v.clone());
        let pq = crate::preview::preview_project(&p, &mu, 0).unwrap();
        gc_studio::build(&pq.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        // Picking nothing for Tone 2 leaves it silent; the bass alone on Tone 1.
        let i = import(&smf, &src, Pick { tone1: Some(1), tone2: None, noise: None });
        assert_eq!(i.channels.len(), 1);
        assert_eq!(i.channels[0][0], "C2 lead");
        let i = import(&smf, &src, Pick { tone1: Some(0), tone2: None, noise: Some(2) });
        assert!(i.channels[1].iter().all(|r| r == "-"), "Tone 2 empty, Noise after it");
    }

    /// Exported and imported again, music comes back row for row, with its meter and key:
    /// the template, the template in 6/8 in Eb, and an example's tune with drums.
    #[test]
    fn exported_music_imports_the_same() {
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let hills = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platformer");
        let hp = crate::project::read_folder(&hills).unwrap();
        let mut eb = music::find(&p, &mu).unwrap().value;
        eb["meter"] = serde_json::json!({ "rowsPerBeat": 6, "beatsPerBar": 2 });
        eb["key"] = (-3).into();
        for v in [music::find(&p, &mu).unwrap().value, eb, hp.read_json("music/hills.json").unwrap()] {
            let smf = read(&export(&v)).unwrap();
            let src = sources(&smf);
            let i = import(&smf, &src, default_pick(&src));
            assert_eq!(i.ticks_per_row as u64, v["ticksPerRow"].as_u64().unwrap());
            assert_eq!(i.changes, Vec::<String>::new(), "nothing to change");
            assert_eq!(i.meter, Some(crate::score::Meter::of(&v)), "{} meter", v["name"]);
            assert_eq!(i.key, crate::score::key_of(&v));
            for (c, rows) in music::channels(&v).iter().enumerate() {
                let want = roll::rows(&roll::notes(rows), rows.len());
                assert_eq!(i.channels[c], want, "{} channel {c}", v["name"]);
            }
        }
    }

    #[test]
    fn time_signatures_become_meters() {
        use crate::score::Meter;
        assert_eq!(meter_of(4, 2), Some(Meter { rows_per_beat: 4, beats_per_bar: 4 }));
        assert_eq!(meter_of(12, 3), Some(Meter { rows_per_beat: 6, beats_per_bar: 4 }));
        assert_eq!([meter_of(7, 3), meter_of(2, 1), meter_of(11, 2)], [None, None, None]);
    }

    /// `testdata/clean-room.mid` (which the window's test imports) is the file written here.
    #[test]
    fn the_test_file_is_this_one() {
        assert_eq!(include_bytes!("../testdata/clean-room.mid").as_slice(), clean_room_file().as_slice());
    }

    #[test]
    fn broken_files_say_why() {
        assert!(read(b"RIFF....").unwrap_err().contains("isn't a MIDI file"));
        let mut f = clean_room_file();
        f[12] = 0xe7; // SMPTE
        assert!(read(&f).unwrap_err().contains("SMPTE"));
        let f = clean_room_file();
        assert!(read(&f[..f.len() - 10]).is_err(), "cut short");
    }
}
