//! Hearing a note at once (the piano, auditions): the sound chip's channels worked out in the
//! editor, without the emulator's CPU or a cart. `gc_core`'s `Audio` can't be stepped on its
//! own (its tick is the crate's), so this follows its rules (`gc-core/src/audio.rs`): a tone
//! channel steps through its 32-step wave once every n - 1 ticks of the 5 MHz clock (the
//! compiler's model, `gc_studio::sound::CLOCK`), the noise channel steps a 15-bit LFSR at that
//! rate (7 or -8), each adds step x level (0-31), and a 48 kHz sample is the mean over its
//! time, scaled as the chip scales it (32767 / 256). The levels follow the instrument's
//! envelope a tick at a time, as the engine's driver sets them. A test plays the same notes
//! through the emulator and compares them.

use gc_studio::sound::{CLOCK, STEPS};

pub const RATE: f64 = gc_core::audio::SAMPLE_RATE as f64;

/// One channel: what it plays, and where it is.
#[derive(Clone, Debug)]
pub struct Voice {
    pub wave: [i8; 32],
    /// The time constant (2-4095).
    pub period: u16,
    /// The envelope: a level a tick, the last held.
    pub levels: Vec<u8>,
    pub noise: bool,
    pub on: bool,
    /// Ticks since the note started.
    pub tick: usize,
    /// How far through the current step, 0-1.
    phase: f64,
    pos: u8,
    lfsr: u16,
}

impl Default for Voice {
    fn default() -> Self {
        Voice { wave: [0; 32], period: 2, levels: vec![0], noise: false, on: false, tick: 0, phase: 0.0, pos: 0, lfsr: 0x7FFF }
    }
}

impl Voice {
    pub fn level(&self) -> u8 {
        if !self.on {
            return 0;
        }
        self.levels.get(self.tick).or(self.levels.last()).copied().unwrap_or(0)
    }

    fn value(&self) -> i64 {
        if self.noise {
            if self.lfsr & 1 != 0 { 7 } else { -8 }
        } else {
            self.wave[self.pos as usize] as i64
        }
    }

    fn step(&mut self) {
        if self.noise {
            let feedback = (self.lfsr ^ (self.lfsr >> 1)) & 1;
            self.lfsr = (self.lfsr >> 1) | (feedback << 14);
        } else {
            self.pos = (self.pos + 1) & 31;
        }
    }
}

/// The three channels and the engine's tick.
#[derive(Clone, Debug)]
pub struct Synth {
    pub voices: [Voice; 3],
    /// Samples until the next tick.
    to_tick: f64,
    /// Ticks a second (the engine counts vblanks).
    pub tick_hz: f64,
}

impl Default for Synth {
    fn default() -> Self {
        Synth { voices: Default::default(), to_tick: RATE / crate::play::FPS, tick_hz: crate::play::FPS }
    }
}

impl Synth {
    /// Start a note on channel `ch` (2: noise) from the envelope's first level.
    pub fn note_on(&mut self, ch: usize, period: u16, wave: [i8; 32], levels: Vec<u8>) {
        let v = &mut self.voices[ch.min(2)];
        v.period = period.clamp(2, 4095);
        v.wave = wave;
        v.levels = if levels.is_empty() { vec![0] } else { levels };
        v.noise = ch == 2;
        v.on = true;
        v.tick = 0;
    }

    pub fn note_off(&mut self, ch: usize) {
        self.voices[ch.min(2)].on = false;
    }

    pub fn sounding(&self) -> bool {
        self.voices.iter().any(|v| v.level() > 0)
    }

    /// The next `n` samples, as the chip's speaker signal (i16 scale, before the host's
    /// output stage).
    pub fn render(&mut self, n: usize) -> Vec<i32> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let mut sum = 0.0;
            for v in self.voices.iter_mut() {
                let level = v.level() as f64;
                if !v.on {
                    continue;
                }
                // Steps this sample, the area under the steps.
                let rate = CLOCK / (v.period as f64 - 1.0) / RATE;
                let mut left = 1.0f64;
                let mut area = 0.0;
                while left > 0.0 {
                    let to_next = (1.0 - v.phase) / rate;
                    let dt = left.min(to_next);
                    area += v.value() as f64 * dt;
                    v.phase += dt * rate;
                    left -= dt;
                    if v.phase >= 1.0 - 1e-12 {
                        v.phase = 0.0;
                        v.step();
                    }
                }
                sum += area * level;
            }
            out.push((sum * 32767.0 / 256.0).round() as i32);
            self.to_tick -= 1.0;
            if self.to_tick <= 0.0 {
                self.to_tick += RATE / self.tick_hz;
                for v in self.voices.iter_mut().filter(|v| v.on) {
                    v.tick += 1;
                }
            }
        }
        out
    }
}

/// The piano's sound: the synth, sent to the speakers a little ahead of time. A key's note
/// replaces what's queued, so it starts at once: the output waits for only `PRIME` samples
/// (5 ms) before playing, and the synth runs at most `LEAD` (30 ms) ahead of it.
#[derive(Default)]
pub struct Audition {
    pub synth: Synth,
    stage: gc_host::audio_output::OutputStage,
    /// What was made this frame (-1 to 1), for meters and tests.
    pub last: Vec<f32>,
    /// What the last note started with (its first `LEAD`), for tests.
    pub started: Vec<f32>,
}

pub const PRIME: usize = RATE as usize / 200;
pub const LEAD: usize = RATE as usize * 3 / 100;

impl Audition {
    /// A key pressed or let go. A new note drops what's queued and starts now.
    pub fn event(&mut self, e: &crate::music_ui::PianoEvent, out: Option<&crate::audio::Output>) {
        use crate::music_ui::PianoEvent;
        match e {
            PianoEvent::On { ch, period, wave, levels, .. } => {
                self.synth.note_on(*ch, *period, *wave, levels.clone());
                if let Some(o) = out {
                    o.set_prime(Some(PRIME));
                    o.clear();
                }
                self.last.clear();
                self.fill(out, 0.0);
                self.started = self.last.clone();
            }
            PianoEvent::Off { ch } => self.synth.note_off(*ch),
        }
    }

    /// Play along with Preview: add what sounds to its samples, which go to the output with
    /// them (the two can't both fill it). What's made is added to `last`.
    pub fn mix(&mut self, into: &mut [f32]) {
        if !self.synth.sounding() {
            return;
        }
        let stage = &mut self.stage;
        let made: Vec<f32> = self.synth.render(into.len()).into_iter().map(|x| stage.process(x) / 32768.0).collect();
        for (s, m) in into.iter_mut().zip(&made) {
            *s += m;
        }
        self.last.extend(made);
    }

    /// Keep the output `LEAD` ahead while something sounds (without an output, make `dt`
    /// seconds' worth). What's made is added to `last`.
    pub fn fill(&mut self, out: Option<&crate::audio::Output>, dt: f64) {
        if !self.synth.sounding() {
            return;
        }
        let n = match out {
            Some(o) => LEAD.saturating_sub(o.queued()),
            None if dt == 0.0 => LEAD,
            None => (dt * RATE) as usize,
        };
        let stage = &mut self.stage;
        let made: Vec<f32> = self.synth.render(n).into_iter().map(|x| stage.process(x) / 32768.0).collect();
        if let Some(o) = out {
            o.push(&made);
        }
        self.last.extend(made);
    }
}

/// The frequency a tone channel plays at this time constant.
pub fn tone_hz(period: u16) -> f64 {
    CLOCK / (STEPS * (period as f64 - 1.0))
}

/// The pitch measured from rising zero crossings of `s` (its mean taken away), in Hz.
pub fn measure_hz(s: &[f32]) -> f64 {
    let mean = s.iter().sum::<f32>() / s.len().max(1) as f32;
    let ups: Vec<usize> = s.windows(2).enumerate().filter(|(_, w)| w[0] - mean < 0.0 && w[1] - mean >= 0.0).map(|(i, _)| i).collect();
    if ups.len() < 2 {
        return 0.0;
    }
    (ups.len() - 1) as f64 * RATE / (ups[ups.len() - 1] - ups[0]) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> [i8; 32] {
        std::array::from_fn(|k| if k < 16 { 7 } else { -8 })
    }

    /// A4 with a plucked instrument: 440 Hz, and each tick as loud as its envelope level (a
    /// square wave of 7 and -8 at level l swings by 15 x l x 32767 / 256), the last held;
    /// silent after note off. Noise doesn't repeat as a tone does.
    #[test]
    fn a4_plays_at_440_hz_with_its_envelope() {
        let levels = vec![31, 24, 16, 8, 4];
        let mut s = Synth::default();
        let a4 = gc_studio::sound::period("A4").unwrap();
        s.note_on(0, a4, square(), levels.clone());
        let out: Vec<f32> = s.render(RATE as usize / 2).iter().map(|&x| x as f32).collect();
        let hz = measure_hz(&out[RATE as usize / 10..]);
        assert!((hz - 440.0).abs() < 1.0, "A4 at {hz:.2} Hz");
        assert!((tone_hz(a4) - 440.0).abs() < 1.0);
        // Each tick's swing, from the middle of the tick.
        let per = RATE / crate::play::FPS;
        for (t, &l) in levels.iter().chain([4, 4].iter()).enumerate() {
            let w = &out[(t as f64 * per) as usize + 20..((t + 1) as f64 * per) as usize - 20];
            let swing = w.iter().cloned().fold(f32::MIN, f32::max) - w.iter().cloned().fold(f32::MAX, f32::min);
            let want = 15.0 * l as f32 * 32767.0 / 256.0;
            assert!((swing - want).abs() < want * 0.08, "tick {t}: swing {swing}, level {l} wants {want}");
        }
        s.note_off(0);
        assert!(s.render(100).iter().all(|&x| x == 0));
        assert!(!s.sounding());
        // Other notes: an octave up doubles.
        let a5 = gc_studio::sound::period("A5").unwrap();
        s.note_on(1, a5, square(), vec![20]);
        let out: Vec<f32> = s.render(RATE as usize / 4).iter().map(|&x| x as f32).collect();
        assert!((measure_hz(&out) - 880.0).abs() < 4.0);
        s.note_off(1);
        s.note_on(2, 40, square(), vec![20]);
        let out = s.render(4800);
        assert!(out.iter().any(|&x| x > 0) && out.iter().any(|&x| x < 0), "noise");
    }

    /// The synth beside the emulator (a Preview cart playing the same rows under the open
    /// BIOS or the dumps): A4, C3 and E5 with a plucked square, at the same pitch, and the
    /// first note's first ticks as loud, both through the host's output stage.
    #[test]
    fn it_sounds_as_the_emulator_does() {
        use crate::play::{BiosChoice, FPS};
        use gc_host::audio_output::OutputStage;
        use serde_json::json;
        let levels = [31u8, 24, 16, 8, 4];
        // A second of silence first: Preview drops the sound while the console starts.
        let mut rows = vec!["off".to_owned()];
        rows.extend(std::iter::repeat_n("-".to_owned(), 29));
        for n in ["A4 lead", "C3", "E5"] {
            rows.push(n.to_owned());
            rows.extend(std::iter::repeat_n("-".to_owned(), 14));
        }
        rows.push("off".into());
        rows.extend(std::iter::repeat_n("-".to_owned(), 15));
        let (p, id) = crate::music::add_music(&crate::template::blank_project("T"), "Test");
        let p = crate::music::update(&p, &id, |v| {
            v["ticksPerRow"] = 2.into();
            v["loop"] = false.into();
            v["instruments"] = json!({ "lead": { "wave": square(), "volume": levels } });
            v["channels"] = json!([rows]);
        });
        let mut pv = crate::preview::Preview::new(&BiosChoice::find(None), &p, &id, 0).unwrap();
        while pv.progress() < 1.0 {
            pv.advance(0.0, None);
        }
        let mut emu = vec![];
        for _ in 0..(FPS * 3.0) as usize {
            pv.advance(1.0 / FPS, None);
            emu.extend(pv.last.iter().copied());
        }
        let on = emu.iter().position(|x| x.abs() > 0.01).expect("the emulator plays");
        let emu = &emu[on..];
        // The synth, the same notes for 30 ticks each.
        let mut s = Synth::default();
        let mut stage = OutputStage::default();
        let mut ours = vec![];
        let per = RATE / FPS;
        for n in ["A4", "C3", "E5"] {
            s.note_on(0, gc_studio::sound::period(n).unwrap(), square(), levels.to_vec());
            let k = (30.0 * per) as usize;
            ours.extend(s.render(k).into_iter().map(|x| stage.process(x) / 32768.0));
        }
        for (k, n) in ["A4", "C3", "E5"].iter().enumerate() {
            let at = |v: &[f32]| v[((k * 30 + 6) as f64 * per) as usize..((k * 30 + 28) as f64 * per) as usize].to_vec();
            let (e, o) = (measure_hz(&at(emu)), measure_hz(&at(&ours)));
            let want = tone_hz(gc_studio::sound::period(n).unwrap());
            assert!((e - want).abs() < want * 0.01 && (o - want).abs() < want * 0.01, "{n}: emulator {e:.1} Hz, synth {o:.1} Hz, {want:.1} wanted");
        }
        for t in 0..5 {
            let swing = |v: &[f32]| {
                let w = &v[(t as f64 * per) as usize + 30..((t + 1) as f64 * per) as usize - 30];
                w.iter().cloned().fold(f32::MIN, f32::max) - w.iter().cloned().fold(f32::MAX, f32::min)
            };
            let (e, o) = (swing(emu), swing(&ours));
            assert!((e - o).abs() < e.max(o) * 0.15, "tick {t}: emulator swing {e:.3}, synth {o:.3}");
        }
    }

}
