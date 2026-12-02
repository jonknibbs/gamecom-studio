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
    })
}

/// A sound effect file.
pub fn load_effect(file: &str, n: &N) -> Result<Sound, String> {
    check_header(n, "gcs-sound")?;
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
    })
}

impl Sound {
    /// Its label: the operand of OP_MUSIC or OP_SFX.
    pub fn label(&self) -> String {
        match self.effect {
            None => format!("g_mu_{}", self.id),
            Some(_) => format!("g_sf_{}", self.id),
        }
    }

    fn inst_label(&self, id: &str) -> String {
        format!("{}_i_{id}", self.label())
    }

    /// Its data, as assembly lines.
    pub fn asm(&self) -> Vec<String> {
        let me = self.label();
        let mut out = vec![format!("{me}:")];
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

#[cfg(test)]
mod tests {
    use super::*;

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
