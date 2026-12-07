//! Music and sound effects: `music/*.json` and `sounds/*.json` into the sound driver's data
//! (engine/sound.s). Rows are text: `C4 lead` starts a note with an instrument, `C4` with the
//! channel's last one, `off` silences it, `-` or nothing holds what's playing.

use crate::project::{N, check_header};

/// The sound chip's clock: a channel steps once every n - 1 ticks of it, and a waveform has
/// 32 steps (the emulator's model, fitted to recordings; the FPGA core says n + 1).
pub const CLOCK: f64 = 5_000_000.0;
pub const STEPS: f64 = 32.0;
/// Channels: two wavetable channels, then noise.
pub const CHANNELS: usize = 3;
/// Samples play through the DAC at Timer0's rate: selection 1 (5 MHz / 1024), a count of 1
/// (engine/sound.s, SMP_*). Two 4-bit samples a byte.
pub const SAMPLE_HZ: f64 = CLOCK / 1024.0;
/// The longest sample, in bytes (a word in the engine): about 26 seconds.
pub const SAMPLE_MAX: usize = 65535;

pub struct Sound {
    pub file: String,
    pub id: String,
    /// Some(channel) for a sound effect; None for music.
    pub effect: Option<u8>,
    pub ticks_per_row: u8,
    pub looping: bool,
    pub instruments: Vec<Instrument>,
    /// A row list per channel (music), or the effect's one; None: the channel is unused.
    pub streams: Vec<Option<Vec<Row>>>,
    /// A sample effect: its WAV file, played through the DAC instead of the channels.
    pub sample: Option<String>,
}

pub struct Instrument {
    pub id: String,
    /// 32 steps, -8..7.
    pub wave: [i8; 32],
    /// Levels 0-31, a tick each; the last one holds.
    pub volume: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Hold,
    Off,
    /// A note's time constant, and the instrument it changes to (None: the last one).
    Note(u16, Option<String>),
}

/// The time constant for a note name such as `C4`, `F#3` or `Bb5` (A4 = 440 Hz).
pub fn period(note: &str) -> Result<u16, String> {
    let mut c = note.chars();
    let letter = c.next().ok_or("an empty note")?;
    let base = match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return Err(format!("\"{note}\" isn't a note (C4, F#3, Bb5)")),
    };
    let rest: String = c.collect();
    let (shift, octave) = match rest.chars().next() {
        Some('#') => (1, &rest[1..]),
        Some('b') => (-1, &rest[1..]),
        _ => (0, rest.as_str()),
    };
    let octave: i32 = octave.parse().map_err(|_| format!("\"{note}\" isn't a note (C4, F#3, Bb5)"))?;
    let midi = 12 * (octave + 1) + base + shift;
    let hz = 440.0 * 2f64.powf((midi - 69) as f64 / 12.0);
    let n = (CLOCK / (STEPS * hz)).round() + 1.0;
    if !(2.0..=4095.0).contains(&n) {
        return Err(format!("{note} is out of the sound chip's range (about C1 to C7 and beyond)"));
    }
    Ok(n as u16)
}

/// The frequency a time constant plays.
pub fn hz(period: u16) -> f64 {
    CLOCK / (STEPS * (period as f64 - 1.0))
}

fn rows(n: &N, instruments: &[Instrument]) -> Result<Vec<Row>, String> {
    let mut out = vec![];
    let mut current: Option<&str> = None;
    for r in n.arr()? {
        let text = r.str()?.trim();
        let mut words = text.split_whitespace();
        out.push(match words.next() {
            None | Some("-") => Row::Hold,
            Some("off") => Row::Off,
            Some(note) => {
                let p = period(note).map_err(|e| r.err(e))?;
                let inst = match words.next() {
                    Some(i) => {
                        if !instruments.iter().any(|x| x.id == i) {
                            return Err(r.err(format!("there is no instrument \"{i}\"")));
                        }
                        current = Some(i);
                        Some(i.to_owned())
                    }
                    None if current.is_none() => return Err(r.err(format!("\"{note}\" needs an instrument the first time (\"{note} lead\")"))),
                    None => None,
                };
                if words.next().is_some() {
                    return Err(r.err("a row is a note and an instrument, \"off\" or \"-\""));
                }
                Row::Note(p, inst)
            }
        });
    }
    Ok(out)
}

fn instruments(n: &N) -> Result<Vec<Instrument>, String> {
    let mut out = vec![];
    for (id, i) in n.req("instruments")?.obj()? {
        // Without a waveform: a square wave, so a tone channel isn't silent.
        let mut wave: [i8; 32] = std::array::from_fn(|k| if k < 16 { 7 } else { -8 });
        if let Some(w) = i.get("wave") {
            let steps = w.arr()?;
            if steps.len() != 32 {
                return Err(w.err("a waveform has 32 steps"));
            }
            for (k, s) in steps.iter().enumerate() {
                wave[k] = s.int_in(-8, 7)? as i8;
            }
        }
        let v = i.req("volume")?;
        let volume: Vec<u8> = v.arr()?.iter().map(|x| x.int_in(0, 31).map(|l| l as u8)).collect::<Result<_, _>>()?;
        if volume.is_empty() || volume.len() > 64 {
            return Err(v.err("a volume envelope has 1 to 64 levels"));
        }
        out.push(Instrument { id: id.to_owned(), wave, volume });
    }
    Ok(out)
}

fn ticks(n: &N) -> Result<u8, String> {
    Ok(n.opt_int_in("ticksPerRow", 1, 255)?.unwrap_or(6) as u8)
}

/// A music file.
pub fn load_music(file: &str, n: &N) -> Result<Sound, String> {
    check_header(n, "gcs-music")?;
    let instruments = instruments(n)?;
    let ch = n.req("channels")?;
    let chans = ch.arr()?;
    if chans.is_empty() || chans.len() > CHANNELS {
        return Err(ch.err("music has 1 to 3 channels: two tone channels, then noise"));
    }
    let mut streams = vec![];
    for c in &chans {
        let r = rows(c, &instruments)?;
        streams.push(if r.iter().all(|r| *r == Row::Hold) { None } else { Some(r) });
    }
    // Channels loop together: the shorter ones hold to the longest's length.
    let len = streams.iter().flatten().map(Vec::len).max().unwrap_or(0);
    for s in streams.iter_mut().flatten() {
        s.resize(len, Row::Hold);
    }
    streams.resize_with(CHANNELS, || None);
    Ok(Sound {
        file: file.to_owned(),
        id: n.req("id")?.str()?.to_owned(),
        effect: None,
        ticks_per_row: ticks(n)?,
        looping: n.opt_bool("loop", true)?,
        instruments,
        streams,
        sample: None,
    })
}

/// A sound effect file.
pub fn load_effect(file: &str, n: &N) -> Result<Sound, String> {
    check_header(n, "gcs-sound")?;
    if let Some(s) = n.get("sample") {
        return Ok(Sound {
            file: file.to_owned(),
            id: n.req("id")?.str()?.to_owned(),
            effect: Some(0),
            ticks_per_row: 1,
            looping: false,
            instruments: vec![],
            streams: vec![],
            sample: Some(s.str()?.to_owned()),
        });
    }
    let instruments = instruments(n)?;
    let channel = n.opt_int_in("channel", 0, CHANNELS as i64 - 1)?.unwrap_or(0) as u8;
    Ok(Sound {
        file: file.to_owned(),
        id: n.req("id")?.str()?.to_owned(),
        effect: Some(channel),
        ticks_per_row: ticks(n)?,
        looping: false,
        streams: vec![Some(rows(&n.req("rows")?, &instruments)?)],
        instruments,
        sample: None,
    })
}

impl Sound {
    /// Its label: the operand of OP_MUSIC or OP_SFX, a far pointer (engine/ram.s, farptr) to
    /// its data at `{label}__d`.
    pub fn label(&self) -> String {
        match self.effect {
            None => format!("g_mu_{}", self.id),
            Some(_) => format!("g_sf_{}", self.id),
        }
    }

    fn inst_label(&self, id: &str) -> String {
        format!("{}_i_{id}", self.label())
    }

    /// Its data, as assembly lines, from the label `{label}__d`, for a data bank (the engine
    /// reads it through MMU4). A sample's header says where its data went (the first memory
    /// bank, read from $8000 through MMU4) and its length in bytes.
    pub fn asm(&self, sample_at: Option<(u8, usize)>) -> Vec<String> {
        let me = self.label();
        let mut out = vec![format!("{me}__d:")];
        if let Some((bank, len)) = sample_at {
            out.push(format!("        .db 0, ${bank:02X}"));
            out.push(format!("        .dw $8000, {len}"));
            return out;
        }
        let stream = |c: usize| format!("{me}_s{c}");
        match self.effect {
            None => {
                out.push(format!("        .db {}", self.ticks_per_row));
                let words: Vec<String> =
                    self.streams.iter().enumerate().map(|(c, s)| if s.is_some() { stream(c) } else { "0".into() }).collect();
                out.push(format!("        .dw {}", words.join(", ")));
            }
            Some(ch) => out.push(format!("        .db {}, {ch}", self.ticks_per_row)),
        }
        for (c, s) in self.streams.iter().enumerate() {
            let Some(rows) = s else { continue };
            if self.effect.is_none() {
                out.push(format!("{}:", stream(c)));
            }
            for r in rows {
                match r {
                    Row::Hold => out.push("        .db S_HOLD".into()),
                    Row::Off => out.push("        .db S_OFF".into()),
                    Row::Note(p, inst) => {
                        if let Some(i) = inst {
                            out.push("        .db S_INST".into());
                            out.push(format!("        .dw {}", self.inst_label(i)));
                        }
                        out.push("        .db S_NOTE".into());
                        out.push(format!("        .dw ${p:04X}"));
                    }
                }
            }
            out.push(format!("        .db {}", if self.looping { "S_LOOP" } else { "S_STOP" }));
        }
        for i in &self.instruments {
            out.push(format!("{}:", self.inst_label(&i.id)));
            let packed: Vec<String> = i.wave.chunks(2).map(|p| format!("${:02X}", (p[0] as u8 & 15) | (p[1] as u8 & 15) << 4)).collect();
            out.push(format!("        .db {}", packed.join(", ")));
            let levels: Vec<String> = i.volume.iter().map(u8::to_string).collect();
            out.push(format!("        .db {}, {}", i.volume.len(), levels.join(", ")));
        }
        out
    }
}

/// A WAV file (PCM, 8 or 16 bits, any rate and channel count) as the engine's sample data:
/// mono, at SAMPLE_HZ, 4 bits a sample (0-15, 8 the middle), two a byte, high nibble first.
pub fn wav_to_samples(data: &[u8]) -> Result<Vec<u8>, String> {
    let le16 = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let le32 = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut fmt, mut pcm) = (None, None);
    let mut at = 12;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let len = le32(&data[at + 4..]) as usize;
        let body = &data[at + 8..(at + 8 + len).min(data.len())];
        match id {
            b"fmt " if body.len() >= 16 => {
                // WAVE_FORMAT_EXTENSIBLE: the real format is the sub-format GUID's first word.
                let kind = match le16(body) {
                    0xFFFE if body.len() >= 26 => le16(&body[24..]),
                    k => k,
                };
                fmt = Some((kind, le16(&body[2..]), le32(&body[4..]), le16(&body[14..])))
            }
            b"data" => pcm = Some(body),
            _ => {}
        }
        at += 8 + len + (len & 1);
    }
    let (Some((kind, channels, rate, bits)), Some(pcm)) = (fmt, pcm) else {
        return Err("a WAV file needs fmt and data chunks".into());
    };
    if kind != 1 || !(bits == 8 || bits == 16) || channels == 0 || rate == 0 {
        return Err(format!("only plain PCM WAV files of 8 or 16 bits (this is format {kind}, {bits} bits)"));
    }
    let width = bits as usize / 8 * channels as usize;
    let mono: Vec<f64> = pcm
        .chunks_exact(width)
        .map(|frame| {
            let sum: f64 = (0..channels as usize)
                .map(|c| match bits {
                    8 => (frame[c] as f64 - 128.0) / 128.0,
                    _ => i16::from_le_bytes([frame[2 * c], frame[2 * c + 1]]) as f64 / 32768.0,
                })
                .sum();
            sum / channels as f64
        })
        .collect();
    if mono.is_empty() {
        return Err("the WAV file has no sound in it".into());
    }
    // Resample (linear), then 4 bits.
    let n = ((mono.len() as f64) * SAMPLE_HZ / rate as f64).round().max(1.0) as usize;
    let step = rate as f64 / SAMPLE_HZ;
    let nibbles: Vec<u8> = (0..n)
        .map(|i| {
            let t = i as f64 * step;
            let k = (t as usize).min(mono.len() - 1);
            let f = t - k as f64;
            let x = mono[k] * (1.0 - f) + mono.get(k + 1).copied().unwrap_or(mono[k]) * f;
            ((x * 0.5 + 0.5) * 15.0).round().clamp(0.0, 15.0) as u8
        })
        .collect();
    let packed: Vec<u8> = nibbles.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(8)).collect();
    if packed.len() > SAMPLE_MAX {
        let most = SAMPLE_MAX as f64 * 2.0 / SAMPLE_HZ;
        return Err(format!("{:.1} seconds is too long: a sample lasts {most:.0} seconds at most", n as f64 / SAMPLE_HZ));
    }
    Ok(packed)
}

/// A WAV file of 16-bit mono samples (for tests and examples).
pub fn wav_16(rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_len = 2 * samples.len() as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(2 * rate).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_files_become_4_bit_samples() {
        // A second of full-scale square wave at 8 kHz: about SAMPLE_HZ nibbles, each 0 or 15.
        let sq: Vec<i16> = (0..8000).map(|i| if i / 20 % 2 == 0 { 32767 } else { -32768 }).collect();
        let s = wav_to_samples(&wav_16(8000, &sq)).unwrap();
        assert!((s.len() as f64 * 2.0 - SAMPLE_HZ).abs() < 2.0, "{}", s.len());
        let ends = s.iter().flat_map(|b| [b >> 4, b & 15]).filter(|&n| n == 0 || n == 15).count();
        assert!(ends as f64 > 0.8 * 2.0 * s.len() as f64, "mostly at the ends: {ends}");
        // Silence is the middle.
        assert!(wav_to_samples(&wav_16(22050, &[0; 2205])).unwrap().iter().all(|&b| b == 0x88));
        assert!(wav_to_samples(b"RIFF....WAVX").is_err());
        // The extensible header some tools write for plain PCM.
        let mut ext = wav_16(8000, &[0; 800]);
        ext[16..20].copy_from_slice(&40u32.to_le_bytes());
        ext[20..22].copy_from_slice(&0xFFFEu16.to_le_bytes());
        let mut tail = vec![22, 0, 16, 0, 4, 0, 0, 0, 1, 0];
        tail.extend_from_slice(&[0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71]);
        ext.splice(36..36, tail);
        assert_eq!(wav_to_samples(&ext).unwrap().len(), 244);
    }

    #[test]
    fn notes_and_their_periods() {
        // A4 is 440 Hz: 5 MHz / 32 / 440 = 355.1, plus 1.
        assert_eq!(period("A4"), Ok(356));
        assert!((hz(period("A4").unwrap()) - 440.0).abs() < 1.5);
        assert_eq!(period("A5"), Ok(179));
        assert_eq!(period("C#4"), period("Db4"));
        assert!(period("C4").unwrap() > period("C5").unwrap());
        assert!(period("H4").is_err() && period("C").is_err() && period("C0").is_err());
    }
}
