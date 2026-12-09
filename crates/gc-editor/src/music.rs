//! Music (`music/*.json`) and sound effects (`sounds/*.json`): new files from a template, the
//! tracker's rows, instruments (the waveform and the volume envelope), the settings, and
//! recordings (WAV samples). Every function returns a new project or edits a file's value;
//! the files keep the format of schemas/music.schema.json.

use serde_json::{Map, Value, json};

use crate::events;
use crate::project::Project;
use gc_studio::sound::{CHANNELS, SAMPLE_HZ, period, wav_to_samples};

/// The channels' names, by number.
pub const CHANNEL_NAMES: [&str; CHANNELS] = ["Tone 1", "Tone 2", "Noise"];
/// Steps in a waveform, and its levels.
pub const WAVE_STEPS: usize = 32;
pub const WAVE_MIN: i8 = -8;
pub const WAVE_MAX: i8 = 7;
/// The loudest volume level, and the longest envelope.
pub const VOLUME_MAX: u8 = 31;
pub const ENVELOPE_MAX: usize = 64;

/// A music or sound effect file.
pub struct SoundFile {
    pub path: String,
    pub value: Value,
}

impl SoundFile {
    pub fn id(&self) -> &str {
        self.value["id"].as_str().unwrap_or("?")
    }
    pub fn name(&self) -> &str {
        self.value["name"].as_str().unwrap_or("?")
    }
    pub fn is_music(&self) -> bool {
        is_music(&self.value)
    }
}

pub fn is_music(v: &Value) -> bool {
    v["format"] == "gcs-music"
}

/// A recording: its WAV file.
pub fn sample_of(v: &Value) -> Option<&str> {
    v["sample"].as_str()
}

fn files(p: &Project, dir: &str) -> Vec<SoundFile> {
    p.files_in(dir)
        .into_iter()
        .filter(|f| f.ends_with(".json"))
        .filter_map(|path| Some(SoundFile { value: p.read_json(&path).filter(|v| v["id"].is_string())?, path }))
        .collect()
}

/// The music (true) or the sound effects (false).
pub fn all(p: &Project, music: bool) -> Vec<SoundFile> {
    files(p, if music { "music" } else { "sounds" })
}

pub fn find(p: &Project, id: &str) -> Option<SoundFile> {
    all(p, true).into_iter().chain(all(p, false)).find(|s| s.id() == id)
}

/// Apply `f` to the file's value and write it back.
pub fn update(p: &Project, id: &str, f: impl FnOnce(&mut Value)) -> Project {
    let Some(mut s) = find(p, id) else { return p.clone() };
    f(&mut s.value);
    p.with_json(&s.path, &s.value)
}

pub(crate) fn file_for(p: &Project, dir: &str, name: &str) -> String {
    let stem: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let stem = stem.trim_matches('_');
    let stem = if stem.is_empty() { "sound" } else { stem };
    (1..)
        .map(|n| if n == 1 { format!("{dir}/{stem}.json") } else { format!("{dir}/{stem}_{n}.json") })
        .find(|path| !p.files.contains_key(path))
        .unwrap()
}

/// New music: a lead over a bass line, 16 rows, looping.
pub fn add_music(p: &Project, name: &str) -> (Project, String) {
    let id = crate::model::new_id(p, "mu");
    let lead = ["C4 lead", "-", "E4", "-", "G4", "-", "E4", "-", "F4", "-", "A4", "-", "G4", "-", "off", "-"];
    let bass = ["C3 bass", "-", "-", "-", "C3", "-", "-", "-", "F2", "-", "-", "-", "G2", "-", "-", "-"];
    let v = json!({
        "format": "gcs-music",
        "version": 1,
        "id": id,
        "name": name,
        "ticksPerRow": 8,
        "loop": true,
        "instruments": {
            "lead": { "wave": preset("Square"), "volume": [24, 22, 20, 18, 16, 15, 14] },
            "bass": { "wave": preset("Triangle"), "volume": [26] }
        },
        "channels": [lead, bass]
    });
    (p.with_json(&file_for(p, "music", name), &v), id)
}

/// The sound effects + Sound starts from.
pub const SOUND_PRESETS: [&str; 6] = ["Blip", "Jump", "Coin", "Hit", "Explosion", "Menu"];

/// A new sound effect: a rising blip on the first tone channel.
pub fn add_sound(p: &Project, name: &str) -> (Project, String) {
    add_sound_preset(p, name, "Blip")
}

/// A new sound effect from a preset (`SOUND_PRESETS`): its speed, channel, instrument and
/// notes. Hit and Explosion are on the noise channel.
pub fn add_sound_preset(p: &Project, name: &str, preset_name: &str) -> (Project, String) {
    let id = crate::model::new_id(p, "sf");
    let (ticks, channel, inst, wave, volume, rows): (u8, u8, &str, Option<&str>, Vec<u8>, Vec<&str>) = match preset_name {
        "Jump" => (2, 0, "jump", Some("Square"), vec![26, 24, 22, 20, 18, 14, 10, 6, 0], vec!["C4 jump", "D4", "E4", "G4", "C5", "E5"]),
        "Coin" => (4, 0, "coin", Some("Pulse"), vec![28, 26, 22, 18, 14, 10, 6, 3, 0], vec!["B5 coin", "E6", "-", "-"]),
        "Hit" => (2, 2, "hit", None, vec![31, 24, 16, 8, 0], vec!["A4 hit", "C3", "off"]),
        "Explosion" => (6, 2, "boom", None, vec![31, 30, 28, 26, 24, 22, 20, 18, 16, 14, 12, 10, 8, 6, 4, 2, 0], vec!["C2 boom", "-", "-", "-", "-", "-", "off"]),
        "Menu" => (3, 0, "menu", Some("Pulse"), vec![20, 16, 10, 0], vec!["E6 menu", "off"]),
        _ => (3, 0, "blip", Some("Square"), vec![28, 24, 20, 16, 12, 8, 4, 0], vec!["C5 blip", "G5", "C6"]),
    };
    let instrument = match wave {
        Some(w) => json!({ "wave": preset(w), "volume": volume }),
        None => json!({ "volume": volume }),
    };
    let v = json!({
        "format": "gcs-sound",
        "version": 1,
        "id": id,
        "name": name,
        "ticksPerRow": ticks,
        "channel": channel,
        "instruments": { inst: instrument },
        "rows": rows
    });
    (p.with_json(&file_for(p, "sounds", name), &v), id)
}

/// Where a music or sound effect is used: the events that play it, for people.
pub fn uses(p: &Project, id: &str) -> Vec<String> {
    let mut places: Vec<String> = vec![];
    for (place, _) in events::uses(p, id) {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    places
}

/// Remove a music or sound effect file (and its recording, if no other effect plays it).
/// Refused while an event plays it.
pub fn delete(p: &Project, id: &str) -> Result<Project, String> {
    let uses = uses(p, id);
    if !uses.is_empty() {
        return Err(format!("It's played by {}: change those first.", uses.join(", ")));
    }
    let Some(s) = find(p, id) else { return Ok(p.clone()) };
    let next = p.with_file(&s.path, None);
    Ok(match sample_of(&s.value) {
        Some(wav) if !all(&next, false).iter().any(|o| sample_of(&o.value) == Some(wav)) => next.with_file(wav, None),
        _ => next,
    })
}

// ---------------------------------------------------------------- rows

/// The rows of each channel: music's channels, or the effect's one.
pub fn channels(v: &Value) -> Vec<Vec<String>> {
    let rows = |r: &Value| r.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_owned()).collect::<Vec<_>>();
    if is_music(v) { v["channels"].as_array().into_iter().flatten().map(rows).collect() } else { vec![rows(&v["rows"])] }
}

/// Write the channels back, every one as long as the longest (holding).
pub fn set_channels(v: &mut Value, mut chans: Vec<Vec<String>>) {
    let len = chans.iter().map(Vec::len).max().unwrap_or(0);
    for c in &mut chans {
        c.resize(len, "-".into());
    }
    if is_music(v) {
        v["channels"] = json!(chans);
    } else {
        v["rows"] = json!(chans.into_iter().next().unwrap_or_default());
    }
}

pub fn row_count(v: &Value) -> usize {
    channels(v).iter().map(Vec::len).max().unwrap_or(0)
}

/// Change one cell's text, as typed.
pub fn set_cell(v: &mut Value, ch: usize, row: usize, text: &str) {
    let mut c = channels(v);
    if ch >= c.len() {
        return;
    }
    if c[ch].len() <= row {
        c[ch].resize(row + 1, "-".into());
    }
    c[ch][row] = text.to_owned();
    set_channels(v, c);
}

/// Insert `n` holding rows before row `at` (at the end if past it), in every channel.
pub fn insert_rows(v: &mut Value, at: usize, n: usize) {
    let mut c = channels(v);
    let len = row_count(v);
    for ch in &mut c {
        ch.resize(len, "-".into());
        let at = at.min(len);
        ch.splice(at..at, std::iter::repeat_n("-".to_owned(), n));
    }
    set_channels(v, c);
}

/// Remove row `at` from every channel; the last row stays.
pub fn delete_row(v: &mut Value, at: usize) {
    if row_count(v) <= 1 {
        return;
    }
    let mut c = channels(v);
    for ch in &mut c {
        if at < ch.len() {
            ch.remove(at);
        }
    }
    set_channels(v, c);
}

/// Music: add a channel (up to three: two tone channels, then noise).
pub fn add_channel(v: &mut Value) {
    let mut c = channels(v);
    if is_music(v) && c.len() < CHANNELS {
        c.push(vec![]);
        set_channels(v, c);
    }
}

/// Music: remove the last channel; the first stays.
pub fn remove_channel(v: &mut Value) {
    let mut c = channels(v);
    if is_music(v) && c.len() > 1 {
        c.pop();
        set_channels(v, c);
    }
}

/// What's wrong with each row of one channel, as the compiler would say it (None: fine).
pub fn check_rows(rows: &[String], instruments: &[String]) -> Vec<Option<String>> {
    let mut current = false;
    rows.iter()
        .map(|text| {
            let mut words = text.split_whitespace();
            match words.next() {
                None | Some("-") | Some("off") => None,
                Some(note) => {
                    if let Err(e) = period(note) {
                        return Some(e);
                    }
                    match words.next() {
                        Some(i) if !instruments.iter().any(|x| x == i) => return Some(format!("there is no instrument \"{i}\"")),
                        Some(_) => current = true,
                        None if !current => return Some(format!("\"{note}\" needs an instrument the first time (\"{note} lead\")")),
                        None => {}
                    }
                    words.next().map(|_| "a row is a note and an instrument, \"off\" or \"-\"".to_owned())
                }
            }
        })
        .collect()
}

// ---------------------------------------------------------------- playing

fn is_hold(text: &str) -> bool {
    matches!(text.split_whitespace().next(), None | Some("-"))
}

/// Start the file at row `from`, for Preview: the rows before it go, or, for music that loops,
/// move to the end (so it loops as it would). In each channel the instrument in use carries
/// over, and a note still sounding at `from` starts again there. The result's row r is the
/// file's row (r + from) % its rows.
pub fn start_at(v: &mut Value, from: usize) {
    let len = row_count(v);
    if from == 0 || from >= len {
        return;
    }
    let looping = is_music(v) && v["loop"].as_bool().unwrap_or(true);
    let insts = instrument_ids(v);
    let mut chans = channels(v);
    for c in &mut chans {
        c.resize(len, "-".into());
        let (before, after) = c.split_at(from);
        let mut inst = None; // the last instrument named before `from`
        let mut sounding = None; // the note sounding at `from`
        for text in before {
            let mut w = text.split_whitespace();
            match w.next() {
                None | Some("-") => {}
                Some("off") => sounding = None,
                Some(note) => {
                    if let Some(i) = w.next().filter(|i| insts.iter().any(|x| x == i)) {
                        inst = Some(i.to_owned());
                    }
                    sounding = Some(note.to_owned());
                }
            }
        }
        let mut rows: Vec<String> = after.to_vec();
        if is_hold(&rows[0])
            && let Some(n) = sounding
        {
            rows[0] = n;
        }
        // The first note after `from` names the instrument, unless it names its own.
        if let (Some(i), Some(first)) = (inst, rows.iter_mut().find(|r| !is_hold(r) && r.trim() != "off"))
            && first.split_whitespace().nth(1).is_none()
        {
            *first = format!("{} {i}", first.trim());
        }
        if looping {
            rows.extend_from_slice(before);
        }
        *c = rows;
    }
    set_channels(v, chans);
}

/// Only rows `from` to `to` (not included), looping, for Preview's Loop: `start_at`, so the
/// instrument and a note sounding at `from` carry over, cut after `to`. A channel with notes
/// that starts on a hold with nothing sounding starts with `off`, so its last note doesn't
/// ring on into the loop's start. The result's row r is the file's row `from + r`.
pub fn loop_rows(v: &mut Value, from: usize, to: usize) {
    let len = row_count(v);
    let to = to.min(len);
    if from >= to {
        return;
    }
    start_at(v, from);
    let mut chans = channels(v);
    for c in &mut chans {
        c.resize(len, "-".into());
        c.truncate(to - from);
        if is_hold(&c[0]) && c.iter().any(|r| !is_hold(r) && r.trim() != "off") {
            c[0] = "off".into();
        }
    }
    set_channels(v, chans);
    if is_music(v) {
        v["loop"] = true.into();
    }
}

/// Bytes each row takes in the compiled stream (gc_studio::sound: a hold or `off` one, a note
/// three, and three more when it names an instrument).
fn row_bytes(text: &str) -> usize {
    let mut w = text.split_whitespace();
    match w.next() {
        None | Some("-") | Some("off") => 1,
        Some(_) => 3 + if w.next().is_some() { 3 } else { 0 },
    }
}

/// The channel whose player Preview follows: the first the compiler keeps (one not all holds).
pub fn followed_channel(v: &Value) -> Option<usize> {
    channels(v).iter().position(|c| !c.iter().all(|r| is_hold(r)))
}

/// The row playing, from how far the player's pointer is into the channel's stream (the
/// player points at the next row). None before the first row.
pub fn row_at(rows: &[String], offset: usize) -> Option<usize> {
    let mut end = 0;
    let mut playing = None;
    for (r, text) in rows.iter().enumerate() {
        end += row_bytes(text);
        if end > offset {
            break;
        }
        playing = Some(r);
    }
    playing
}

// ---------------------------------------------------------------- instruments

pub fn instrument_ids(v: &Value) -> Vec<String> {
    v["instruments"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// The waveform presets, by name.
pub const PRESETS: [&str; 5] = ["Square", "Pulse", "Triangle", "Saw", "Sine"];

pub fn preset(name: &str) -> Vec<i8> {
    let lo = WAVE_MIN as f64;
    let span = (WAVE_MAX - WAVE_MIN) as f64;
    (0..WAVE_STEPS)
        .map(|k| {
            let t = k as f64 / WAVE_STEPS as f64;
            let x = match name {
                "Pulse" => (t < 0.25) as u8 as f64,
                "Triangle" => 1.0 - (2.0 * t - 1.0).abs(),
                "Saw" => t,
                "Sine" => 0.5 - 0.5 * (2.0 * std::f64::consts::PI * t).cos(),
                _ => (t < 0.5) as u8 as f64,
            };
            (lo + (x * span).round()) as i8
        })
        .collect()
}

/// An instrument's waveform (a square wave when the file has none, as the compiler does).
pub fn wave(v: &Value, inst: &str) -> Vec<i8> {
    match v["instruments"][inst]["wave"].as_array() {
        Some(w) if w.len() == WAVE_STEPS => w.iter().map(|x| x.as_i64().unwrap_or(0).clamp(WAVE_MIN as i64, WAVE_MAX as i64) as i8).collect(),
        _ => preset("Square"),
    }
}

pub fn set_wave(v: &mut Value, inst: &str, w: &[i8]) {
    if v["instruments"][inst].is_object() {
        v["instruments"][inst]["wave"] = json!(w);
    }
}

pub fn volume(v: &Value, inst: &str) -> Vec<u8> {
    v["instruments"][inst]["volume"]
        .as_array()
        .map(|a| a.iter().map(|x| x.as_i64().unwrap_or(0).clamp(0, VOLUME_MAX as i64) as u8).collect())
        .unwrap_or_default()
}

pub fn set_volume(v: &mut Value, inst: &str, levels: &[u8]) {
    if v["instruments"][inst].is_object() && !levels.is_empty() {
        v["instruments"][inst]["volume"] = json!(&levels[..levels.len().min(ENVELOPE_MAX)]);
    }
}

/// An envelope `len` ticks long: the old levels, the last one held on.
pub fn resize_envelope(levels: &[u8], len: usize) -> Vec<u8> {
    let last = levels.last().copied().unwrap_or(VOLUME_MAX);
    let mut out: Vec<u8> = levels.iter().copied().take(len).collect();
    out.resize(len.clamp(1, ENVELOPE_MAX), last);
    out
}

/// Whether `name` can name an instrument: a word, not `off`, not another instrument's.
pub fn check_instrument_name(v: &Value, old: Option<&str>, name: &str) -> Result<(), String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("An instrument's name is one word: letters, digits and _.".into());
    }
    if name == "off" || period(name).is_ok() {
        return Err(format!("\"{name}\" would read as a note or \"off\" in a row."));
    }
    if Some(name) != old && instrument_ids(v).iter().any(|i| i == name) {
        return Err(format!("There's already an instrument called \"{name}\"."));
    }
    Ok(())
}

/// Add an instrument (a square wave, a short fade); its name.
pub fn add_instrument(v: &mut Value) -> String {
    let ids = instrument_ids(v);
    let name = (1..).map(|n| format!("inst{n}")).find(|n| !ids.contains(n)).unwrap();
    if !v["instruments"].is_object() {
        v["instruments"] = json!({});
    }
    v["instruments"][&name] = json!({ "wave": preset("Square"), "volume": [24, 20, 16, 12] });
    name
}

/// Rename an instrument, and the rows that use it, keeping its place in the list.
pub fn rename_instrument(v: &mut Value, old: &str, new: &str) -> Result<(), String> {
    if old == new {
        return Ok(());
    }
    check_instrument_name(v, Some(old), new)?;
    let Some(insts) = v["instruments"].as_object() else { return Ok(()) };
    let renamed: Map<String, Value> = insts.iter().map(|(k, x)| (if k == old { new.to_owned() } else { k.clone() }, x.clone())).collect();
    v["instruments"] = Value::Object(renamed);
    let chans = channels(v)
        .into_iter()
        .map(|rows| {
            rows.into_iter()
                .map(|r| {
                    let w: Vec<&str> = r.split_whitespace().collect();
                    if w.len() == 2 && w[1] == old { format!("{} {new}", w[0]) } else { r }
                })
                .collect()
        })
        .collect();
    set_channels(v, chans);
    Ok(())
}

/// Rows that name an instrument.
pub fn instrument_uses(v: &Value, inst: &str) -> usize {
    channels(v).iter().flatten().filter(|r| r.split_whitespace().nth(1) == Some(inst)).count()
}

/// Remove an instrument no row names.
pub fn delete_instrument(v: &mut Value, inst: &str) -> Result<(), String> {
    let n = instrument_uses(v, inst);
    if n > 0 {
        return Err(format!("{n} row(s) play \"{inst}\": change them first."));
    }
    if let Some(o) = v["instruments"].as_object_mut() {
        o.remove(inst);
    }
    Ok(())
}

// ---------------------------------------------------------------- recordings

/// How long a recording plays, in seconds, or why it can't be one.
pub fn sample_seconds(wav: &[u8]) -> Result<f64, String> {
    wav_to_samples(wav).map(|s| s.len() as f64 * 2.0 / SAMPLE_HZ)
}

/// Make a sound effect a recording of `file` (a WAV file's name and bytes), kept next to it
/// in sounds/. Its notes and instruments go.
pub fn set_sample(p: &Project, id: &str, file: &str, data: Vec<u8>) -> Result<Project, String> {
    sample_seconds(&data)?;
    let Some(s) = find(p, id) else { return Ok(p.clone()) };
    if s.is_music() {
        return Err("Only a sound effect can be a recording.".into());
    }
    let stem: String = file.trim_end_matches(".wav").trim_end_matches(".WAV").to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let stem = stem.trim_matches('_');
    let stem = if stem.is_empty() { "sample" } else { stem };
    let old = sample_of(&s.value).map(str::to_owned);
    let path = (1..)
        .map(|n| if n == 1 { format!("sounds/{stem}.wav") } else { format!("sounds/{stem}_{n}.wav") })
        .find(|path| Some(path) == old.as_ref() || !p.files.contains_key(path))
        .unwrap();
    let mut next = p.clone();
    if let Some(o) = &old
        && *o != path
        && !all(p, false).iter().any(|x| x.id() != id && sample_of(&x.value) == Some(o))
    {
        next = next.with_file(o, None);
    }
    let next = next.with_file(&path, Some(data));
    Ok(update(&next, id, |v| {
        if let Some(o) = v.as_object_mut() {
            for k in ["instruments", "rows", "channel", "ticksPerRow"] {
                o.remove(k);
            }
            o.insert("sample".into(), path.clone().into());
        }
    }))
}

/// Make a recording a sound effect of notes again (a blip), dropping the WAV file if no
/// other effect plays it.
pub fn clear_sample(p: &Project, id: &str) -> Project {
    let Some(s) = find(p, id) else { return p.clone() };
    let Some(wav) = sample_of(&s.value).map(str::to_owned) else { return p.clone() };
    let (blank, _) = add_sound(&Project::new(""), "x");
    let b = blank.read_json("sounds/x.json").unwrap_or_default();
    let next = update(p, id, |v| {
        if let Some(o) = v.as_object_mut() {
            o.remove("sample");
            for k in ["ticksPerRow", "channel", "instruments", "rows"] {
                o.insert(k.into(), b[k].clone());
            }
        }
    });
    if all(&next, false).iter().any(|x| sample_of(&x.value) == Some(&wav)) { next } else { next.with_file(&wav, None) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    fn built(p: &Project) {
        if let Err(f) = gc_studio::build(&p.mem_files()) {
            panic!("{:?}", f.errors);
        }
    }

    fn music(rows: &[&[&str]], looping: bool) -> Value {
        let (p, id) = add_music(&blank_project("T"), "M");
        let mut v = find(&p, &id).unwrap().value;
        v["loop"] = looping.into();
        v["channels"] = json!(rows);
        v
    }

    #[test]
    fn starting_at_a_row_keeps_the_instrument_and_the_sounding_note() {
        let mut v = music(&[&["C4 lead", "D4", "-", "E4", "off"], &["C2 bass", "-", "-", "-", "G2"]], true);
        start_at(&mut v, 2);
        assert_eq!(
            channels(&v),
            [vec!["D4 lead", "E4", "off", "C4 lead", "D4"], vec!["C2 bass", "-", "G2", "C2 bass", "-"]],
            "the held notes start again with their instruments, and the rows before go to the end"
        );
        let mut v = music(&[&["C4 lead", "-", "off", "-", "E4"]], false);
        start_at(&mut v, 3);
        assert_eq!(channels(&v), [vec!["-", "E4 lead"]], "no loop: the rows before go; an off note stays off");
        let mut v = music(&[&["C4 lead", "D4"]], true);
        let before = v.clone();
        start_at(&mut v, 0);
        start_at(&mut v, 9);
        assert_eq!(v, before, "row 0, or past the end: as it is");
    }

    #[test]
    fn looping_rows_keeps_only_them_and_loops() {
        let mut v = music(&[&["C4 lead", "D4", "-", "E4", "off", "F4"], &["C2 bass", "-", "-", "-", "G2", "-"], &["-", "-", "-", "-", "-", "-"]], false);
        loop_rows(&mut v, 2, 5);
        assert_eq!(
            channels(&v),
            [vec!["D4 lead", "E4", "off"], vec!["C2 bass", "-", "G2"], vec!["-", "-", "-"]],
            "rows 2-4, the held notes started again with their instruments; an empty channel stays empty"
        );
        assert_eq!(v["loop"], true, "it loops, though the file doesn't");
        let mut v = music(&[&["C4 lead", "off", "-", "E4", "-"]], true);
        loop_rows(&mut v, 2, 5);
        assert_eq!(channels(&v), [vec!["off", "E4 lead", "-"]], "nothing sounding at the start: off, so E4 doesn't ring into it");
        let mut v = music(&[&["C4 lead", "D4"]], true);
        loop_rows(&mut v, 0, 9);
        assert_eq!(channels(&v), [vec!["C4 lead", "D4"]], "past the end: to the end");
        let before = v.clone();
        loop_rows(&mut v, 1, 1);
        assert_eq!(v, before, "no rows: as it is");
    }

    /// The row mapping matches the compiler's stream: every prefix of rows, compiled, is as
    /// long as row_at says.
    #[test]
    fn the_playing_row_follows_the_stream() {
        let rows: Vec<String> = ["C4 lead", "-", "D4", "off", "", "E4 bass"].map(String::from).to_vec();
        assert_eq!(row_at(&rows, 0), None, "not started");
        let offsets: Vec<usize> = rows.iter().scan(0, |a, r| {
            *a += row_bytes(r);
            Some(*a)
        }).collect();
        assert_eq!(offsets, [6, 7, 10, 11, 12, 18]);
        for (r, &o) in offsets.iter().enumerate() {
            assert_eq!(row_at(&rows, o), Some(r), "after reading row {r}");
        }
        // Check the byte counts against the compiler's assembly for these rows.
        let mut v = music(&[&["C4 lead", "-", "D4", "off", "", "E4 bass"]], true);
        v["instruments"]["bass"] = v["instruments"]["lead"].clone();
        let file = serde_json::to_string(&v).unwrap();
        let n = gc_studio::json::parse(&file).unwrap();
        let s = gc_studio::sound::load_music("m.json", &gc_studio::project::N::root(&n)).unwrap();
        let asm = s.asm(None);
        let bytes: usize = asm
            .iter()
            .skip_while(|l| !l.ends_with("_s0:"))
            .skip(1)
            .take_while(|l| !l.contains("S_LOOP"))
            .map(|l| if l.contains(".dw") { 2 } else { 1 })
            .sum();
        assert_eq!(bytes, 18);
        assert_eq!(followed_channel(&music(&[&["-", ""], &["off"]], true)), Some(1));
    }

    #[test]
    fn new_music_and_sounds_build() {
        let p = blank_project("T");
        let (p, mu) = add_music(&p, "Theme");
        let (p, sf) = add_sound(&p, "Jump!");
        assert!(p.files.contains_key("music/theme.json") && p.files.contains_key("sounds/jump.json"));
        assert_eq!((mu.as_str(), sf.as_str()), ("mu_1", "sf_1"));
        assert_eq!(all(&p, true).len(), 1);
        assert!(find(&p, &sf).is_some_and(|s| !s.is_music()));
        built(&p);
        let (p, _) = add_music(&p, "Theme");
        assert!(p.files.contains_key("music/theme_2.json"), "a second file of the same name");
    }

    #[test]
    fn rows_are_edited_in_every_channel() {
        let (p, id) = add_music(&blank_project("T"), "M");
        let mut v = find(&p, &id).unwrap().value;
        assert_eq!(row_count(&v), 16);
        insert_rows(&mut v, 0, 2);
        assert_eq!(channels(&v)[0][..3], ["-", "-", "C4 lead"]);
        assert_eq!(channels(&v)[1][2], "C3 bass");
        delete_row(&mut v, 0);
        insert_rows(&mut v, 99, 1);
        assert_eq!(row_count(&v), 18);
        set_cell(&mut v, 1, 17, "G2");
        assert_eq!(channels(&v)[1][17], "G2");
        add_channel(&mut v);
        add_channel(&mut v);
        assert_eq!(channels(&v).len(), 3, "three at most");
        set_cell(&mut v, 2, 0, "C6 lead");
        assert_eq!(channels(&v)[2].len(), 18, "a new channel is as long as the others");
        remove_channel(&mut v);
        assert_eq!(channels(&v).len(), 2);
        let p = p.with_json("music/m.json", &v);
        built(&p);
        for _ in 0..30 {
            delete_row(&mut v, 0);
        }
        assert_eq!(row_count(&v), 1, "the last row stays");
    }

    #[test]
    fn rows_are_checked_as_the_compiler_does() {
        let insts = vec!["lead".to_owned()];
        let rows: Vec<String> = ["C4", "C4 lead", "D4", "-", "", "off", "H4", "E4 drum", "E4 lead x", "C0 lead"].map(String::from).to_vec();
        let e = check_rows(&rows, &insts);
        assert!(e[0].as_deref().unwrap().contains("needs an instrument"));
        assert!(e[1..6].iter().all(Option::is_none), "{e:?}");
        assert!(e[6].as_deref().unwrap().contains("isn't a note"));
        assert!(e[7].as_deref().unwrap().contains("no instrument \"drum\""));
        assert!(e[8].is_some());
        assert!(e[9].as_deref().unwrap().contains("out of the sound chip's range"));
        // The compiler agrees on a bad file.
        let (p, id) = add_music(&blank_project("T"), "M");
        let p = update(&p, &id, |v| set_cell(v, 0, 3, "H4"));
        assert!(gc_studio::build(&p.mem_files()).is_err());
    }

    #[test]
    fn instruments_are_added_renamed_and_deleted() {
        let (p, id) = add_music(&blank_project("T"), "M");
        let mut v = find(&p, &id).unwrap().value;
        assert_eq!(instrument_ids(&v), ["lead", "bass"]);
        assert!(rename_instrument(&mut v, "lead", "bass").is_err());
        assert!(rename_instrument(&mut v, "lead", "C4").is_err(), "a note");
        assert!(rename_instrument(&mut v, "lead", "two words").is_err());
        rename_instrument(&mut v, "lead", "flute").unwrap();
        assert_eq!(instrument_ids(&v), ["flute", "bass"], "keeps its place");
        assert_eq!(channels(&v)[0][0], "C4 flute");
        assert_eq!(instrument_uses(&v, "flute"), 1);
        assert!(delete_instrument(&mut v, "flute").is_err());
        let n = add_instrument(&mut v);
        assert_eq!(n, "inst1");
        set_wave(&mut v, &n, &preset("Saw"));
        assert_eq!(wave(&v, &n)[0], WAVE_MIN);
        assert_eq!(*wave(&v, &n).last().unwrap(), 7);
        let longer = resize_envelope(&volume(&v, &n), 6);
        set_volume(&mut v, &n, &longer);
        assert_eq!(volume(&v, &n), [24, 20, 16, 12, 12, 12]);
        delete_instrument(&mut v, &n).unwrap();
        assert_eq!(instrument_ids(&v), ["flute", "bass"]);
        built(&p.with_json("music/m.json", &v));
    }

    #[test]
    fn presets_span_the_levels() {
        for name in PRESETS {
            let w = preset(name);
            assert_eq!(w.len(), WAVE_STEPS);
            assert_eq!((*w.iter().min().unwrap(), *w.iter().max().unwrap()), (WAVE_MIN, WAVE_MAX), "{name}");
        }
    }

    #[test]
    fn a_sound_effect_becomes_a_recording_and_back() {
        let (p, id) = add_sound(&blank_project("T"), "Boom");
        let wav = gc_studio::sound::wav_16(8000, &[0; 8000]);
        assert!((sample_seconds(&wav).unwrap() - 1.0).abs() < 0.01);
        assert!(set_sample(&p, &id, "boom.wav", b"nope".to_vec()).is_err());
        let p = set_sample(&p, &id, "Boom!.wav", wav.clone()).unwrap();
        let v = find(&p, &id).unwrap().value;
        assert_eq!(sample_of(&v), Some("sounds/boom.wav"));
        assert!(v.get("rows").is_none() && v.get("instruments").is_none());
        assert!(p.files.contains_key("sounds/boom.wav"));
        built(&p);
        // Another file replaces it in place.
        let p = set_sample(&p, &id, "boom.wav", wav.clone()).unwrap();
        assert_eq!(p.files_in("sounds").len(), 2);
        let back = clear_sample(&p, &id);
        assert!(!back.files.contains_key("sounds/boom.wav"));
        assert_eq!(channels(&find(&back, &id).unwrap().value)[0][0], "C5 blip");
        built(&back);
        // Music can't be one.
        let (p, mu) = add_music(&p, "M");
        assert!(set_sample(&p, &mu, "boom.wav", wav).is_err());
    }

    #[test]
    fn deleting_is_refused_while_an_event_plays_it() {
        let (p, id) = add_sound(&blank_project("T"), "Boom");
        let p = set_sample(&p, &id, "boom.wav", gc_studio::sound::wav_16(8000, &[0; 800])).unwrap();
        let played = crate::model::update_scene(&p, "sc_start", |s| {
            s["scripts"] = json!({ "init": [{ "id": "e_1", "type": "sound.effect", "sound": id }] });
        });
        assert!(delete(&played, &id).unwrap_err().contains("Start"));
        let gone = delete(&p, &id).unwrap();
        assert!(find(&gone, &id).is_none());
        assert!(!gone.files.contains_key("sounds/boom.wav"), "the recording goes with it");
    }

    /// Every preset is a sound effect the build takes, on its channel, played in a scene.
    #[test]
    fn every_preset_builds() {
        let mut p = blank_project("T");
        for name in SOUND_PRESETS {
            let (q, id) = add_sound_preset(&p, name, name);
            let v = find(&q, &id).unwrap().value;
            assert!(!is_music(&v) && !channels(&v)[0].is_empty(), "{name}");
            let noisy = matches!(name, "Hit" | "Explosion");
            assert_eq!(v["channel"].as_u64() == Some(2), noisy, "{name} is on the noise channel");
            let pq = crate::preview::preview_project(&q, &id, 0).unwrap();
            built(&pq);
            p = q;
        }
        assert_eq!(all(&p, false).len(), SOUND_PRESETS.len());
    }
}
