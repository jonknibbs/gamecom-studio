//! Hearing music or a sound effect while editing it: a small cart (a new project's room, plus
//! the sound, played as the scene starts) in the emulator under Play's BIOS, its sound sent
//! to the speakers. It is the engine's own sound driver, so it sounds as the game will.

use gc_host::audio_output::OutputStage;
use serde_json::json;

use crate::audio::Output;
use crate::music;
use crate::play::{BiosChoice, Console};
use crate::project::Project;
use crate::template::blank_project;

/// The cart that plays `id` (music or a sound effect) from row `from` as it starts.
pub fn preview_project(p: &Project, id: &str, from: usize) -> Option<Project> {
    preview_project_muted(p, id, from, None, [false; 3])
}

/// The same, looping rows `from` to `to` (not included) when `to` is given, with the music's
/// `muted` channels silent: their rows emptied (an `off`, then holds), so they keep time and
/// the others play as they would.
pub fn preview_project_muted(p: &Project, id: &str, from: usize, to: Option<usize>, muted: [bool; 3]) -> Option<Project> {
    let mut s = music::find(p, id)?;
    match to {
        Some(to) => music::loop_rows(&mut s.value, from, to),
        None => music::start_at(&mut s.value, from),
    }
    if s.is_music()
        && let Some(chans) = s.value["channels"].as_array_mut()
    {
        for (c, rows) in chans.iter_mut().enumerate() {
            if muted.get(c).copied().unwrap_or(false)
                && let Some(r) = rows.as_array_mut()
            {
                for (k, x) in r.iter_mut().enumerate() {
                    *x = (if k == 0 { "off" } else { "-" }).into();
                }
            }
        }
    }
    let mut q = blank_project("Preview").with_file(&s.path, Some(serde_json::to_vec_pretty(&s.value).ok()?));
    if let Some(wav) = music::sample_of(&s.value) {
        q = q.with_file(wav, p.files.get(wav).map(|d| d.to_vec()));
    }
    let event = if s.is_music() {
        json!({ "id": "e_preview", "type": "sound.music", "music": id })
    } else {
        json!({ "id": "e_preview", "type": "sound.effect", "sound": id })
    };
    Some(crate::model::update_scene(&q, "sc_start", |sc| sc["scripts"] = json!({ "init": [event] })))
}

/// Where the playing row is: the player in RAM, and the rows its stream was built from.
struct Follow {
    /// The player's PL_PTR and PL_START (engine/sound.s), big-endian words.
    player: u16,
    rows: Vec<String>,
    /// The preview's row r is the file's row (from + r % span) % len: `span` is the rows it
    /// plays (all of them, or a loop's).
    from: usize,
    span: usize,
    len: usize,
}

/// engine/sound.s: a player's size; music on players 0-2, effects on 3-5.
const PL_SIZE: u16 = 16;

pub struct Preview {
    /// What's playing.
    pub id: String,
    follow: Option<Follow>,
    pub console: Console,
    stage: OutputStage,
    /// The last frame's sound (-1 to 1, 48 kHz), for meters and tests.
    pub last: Vec<f32>,
    /// Click on every beat (higher on a bar's first), heard in the editor only.
    pub metronome: bool,
    /// The music's meter (from when it started), for the clicks.
    pub meter: crate::score::Meter,
    /// The row after the last frame, and what's left of a click to mix in.
    last_row: Option<usize>,
    click: Vec<f32>,
    /// The rows clicked on during the last `advance` (and whether each was a bar's first).
    pub clicked: Vec<(usize, bool)>,
}

/// A metronome click: a short tone that dies away in a few milliseconds, higher for a bar's
/// first beat.
pub fn click(accent: bool) -> Vec<f32> {
    let rate = crate::audio::RATE;
    let hz = if accent { 2000.0 } else { 1200.0 };
    (0..(0.03 * rate) as usize).map(|k| {
        let t = k as f64 / rate;
        (0.3 * (-t / 0.006).exp() * (std::f64::consts::TAU * hz * t).sin()) as f32
    }).collect()
}

/// The file's row playing now in `c`, if it's playing rows.
fn row_of(c: &Console, f: Option<&Follow>) -> Option<usize> {
    let f = f?;
    if !c.launched() {
        return None;
    }
    let word = |a: u16| u16::from_be_bytes([c.sys.peek(a), c.sys.peek(a + 1)]);
    let (ptr, start) = (word(f.player), word(f.player + 2));
    if ptr == 0 || ptr < start {
        return None;
    }
    let r = music::row_at(&f.rows, (ptr - start) as usize)?;
    Some((f.from + r % f.span.max(1)) % f.len.max(1))
}

impl Preview {
    /// Build the preview cart for `id`, from row `from`, and power the console on.
    pub fn new(bios: &BiosChoice, p: &Project, id: &str, from: usize) -> Result<Preview, String> {
        Preview::muted(bios, p, id, from, None, [false; 3])
    }

    /// The same, looping rows `from` to `to` when `to` is given, with the music's `muted`
    /// channels silent.
    pub fn muted(bios: &BiosChoice, p: &Project, id: &str, from: usize, to: Option<usize>, muted: [bool; 3]) -> Result<Preview, String> {
        let q = preview_project_muted(p, id, from, to, muted).ok_or("it's gone")?;
        let b = gc_studio::build(&q.mem_files()).map_err(|f| f.errors.first().map_or("it doesn't build".into(), |e| e.to_string()))?;
        let mut console = Console::new(bios, &b.rom)?;
        console.sys.audio_mut().set_capture(true);
        if let Some(t) = crate::play::symbol(&b.sym, "tick_count") {
            console.start_when_ticking(t);
        }
        let s = music::find(&q, id).ok_or("it's gone")?;
        let follow = (|| {
            if music::sample_of(&s.value).is_some() {
                return None;
            }
            let (index, ch) = if s.is_music() {
                let c = music::followed_channel(&s.value)?;
                (c, c)
            } else {
                (3 + s.value["channel"].as_u64().unwrap_or(0).min(2) as usize, 0)
            };
            let player = crate::play::symbol(&b.sym, "players")? + PL_SIZE * index as u16;
            let len = music::row_count(&music::find(p, id)?.value);
            let span = music::row_count(&s.value);
            Some(Follow { player, rows: music::channels(&s.value).swap_remove(ch), from, span, len })
        })();
        Ok(Preview { id: id.to_owned(), follow, console, stage: OutputStage::default(), last: vec![], metronome: false, meter: crate::score::Meter::of(&s.value), last_row: None, click: vec![], clicked: vec![] })
    }

    /// The file's row playing now, if it's playing rows.
    pub fn row(&self) -> Option<usize> {
        row_of(&self.console, self.follow.as_ref())
    }

    /// How far the console has got through starting the cart, 0-1; 1 once it plays.
    pub fn progress(&self) -> f32 {
        self.console.progress()
    }

    /// Run `dt` seconds (the start as fast as it goes) and send the sound to `out`. The BIOS's
    /// own sounds while starting are dropped. With the metronome on, a frame whose row is a
    /// new beat (the score's meter) gets a click from its first sample: the rows change on the
    /// engine's ticks, so the clicks keep time with the notes.
    pub fn advance(&mut self, dt: f64, out: Option<&Output>) {
        if !self.console.launched() {
            self.console.advance(dt, 0);
            self.console.sys.audio_mut().clear_samples();
            return;
        }
        let meter = self.meter;
        let Preview { console, stage, follow, metronome, last_row, click: left, clicked, .. } = self;
        let mut sound = vec![];
        clicked.clear();
        console.advance_with(dt, 0, |c| {
            let mut frame: Vec<f32> = c.sys.audio_mut().drain_speaker_samples().map(|s| stage.process(s) / 32768.0).collect();
            let row = row_of(c, follow.as_ref());
            if *metronome
                && row != *last_row
                && let Some(r) = row.filter(|r| r % meter.beat() == 0)
            {
                let accent = r % meter.bar() == 0;
                *left = click(accent);
                clicked.push((r, accent));
            }
            *last_row = row;
            let n = left.len().min(frame.len());
            for (s, c) in frame.iter_mut().zip(left.drain(..n)) {
                *s += c;
            }
            sound.extend(frame);
        });
        self.last = sound;
        if let Some(o) = out {
            o.push(&self.last);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_cart_plays_the_sound_as_it_starts() {
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let q = preview_project(&p, &mu, 0).unwrap();
        assert!(gc_studio::build(&q.mem_files()).is_ok());
        assert_eq!(q.read_json("scenes/start.json").unwrap()["scripts"]["init"][0]["music"], mu.as_str());
        let (p, sf) = music::add_sound(&p, "Boom");
        let p = music::set_sample(&p, &sf, "boom.wav", gc_studio::sound::wav_16(8000, &[0; 800])).unwrap();
        let q = preview_project(&p, &sf, 0).unwrap();
        assert!(q.files.contains_key("sounds/boom.wav"));
        assert!(gc_studio::build(&q.mem_files()).is_ok());
        assert!(preview_project(&p, "nope", 0).is_none());
    }

    /// The music sounds once the cart runs.
    #[test]
    fn music_is_heard() {
        let bios = BiosChoice::find(None);
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let mut pv = Preview::new(&bios, &p, &mu, 0).unwrap();
        while pv.progress() < 1.0 {
            pv.advance(0.0, None);
            assert!(pv.last.is_empty(), "nothing while starting");
        }
        let mut loudest = 0f32;
        for _ in 0..60 {
            pv.advance(1.0 / crate::play::FPS, None);
            loudest = pv.last.iter().fold(loudest, |m, x| m.max(x.abs()));
        }
        assert!(loudest > 0.05, "the music is heard: {loudest}");
        assert_eq!(pv.console.sys.peek(0x40) & 0x81, 0x81, "the chip on, tone 1 playing (SGC)");
    }

    /// The metronome: the same music played twice, with it and without, differs only by the
    /// clicks, on every beat (rows 0, 4, 8...; a bar's first higher), each from the first
    /// sample of the frame its row starts in, and again as the music loops.
    #[test]
    fn the_metronome_clicks_on_the_beats() {
        let bios = BiosChoice::find(None);
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let v = music::find(&p, &mu).unwrap().value;
        let ticks = v["ticksPerRow"].as_u64().unwrap() as usize;
        let rows = music::row_count(&v);
        let mut on = Preview::new(&bios, &p, &mu, 0).unwrap();
        let mut off = Preview::new(&bios, &p, &mu, 0).unwrap();
        on.metronome = true;
        while on.progress() < 1.0 || off.progress() < 1.0 {
            on.advance(0.0, None);
            off.advance(0.0, None);
        }
        let (mut clicks, mut left) = (vec![], 0usize);
        for _ in 0..(rows + 5) * ticks {
            on.advance(1.0 / crate::play::FPS, None);
            off.advance(1.0 / crate::play::FPS, None);
            assert_eq!(on.last.len(), off.last.len());
            let diff: Vec<f32> = on.last.iter().zip(&off.last).map(|(a, b)| a - b).collect();
            match on.clicked.as_slice() {
                [] => {
                    // Nothing new: only what's left of the last click.
                    assert!(diff[left.min(diff.len())..].iter().all(|d| d.abs() < 1e-6), "no click here");
                }
                [(r, accent)] => {
                    let want = click(*accent);
                    for (k, d) in diff.iter().enumerate().take(want.len()) {
                        assert!((d - want[k]).abs() < 1e-5, "row {r}: the click from the frame's first sample");
                    }
                    clicks.push((*r, *accent));
                    left = want.len();
                }
                more => panic!("two clicks in a frame: {more:?}"),
            }
            left = left.saturating_sub(on.last.len());
        }
        let want: Vec<(usize, bool)> = (0..rows).step_by(4).chain([0]).map(|r| (r, r % 16 == 0)).collect();
        assert_eq!(clicks[..want.len()], want[..], "every beat, the bar's first higher, and again from the top");
    }

    /// Looping rows 4-7: the playhead goes 4, 5, 6, 7 and back to 4, three times over, and
    /// never leaves them.
    #[test]
    fn a_loop_plays_only_its_rows() {
        let bios = BiosChoice::find(None);
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let ticks = music::find(&p, &mu).unwrap().value["ticksPerRow"].as_u64().unwrap() as usize;
        let mut pv = Preview::muted(&bios, &p, &mu, 4, Some(8), [false; 3]).unwrap();
        while !pv.console.launched() {
            pv.console.launch_step();
        }
        let mut seen: Vec<usize> = vec![];
        for _ in 0..12 * ticks + 2 {
            pv.console.frame();
            if let Some(r) = pv.row()
                && seen.last() != Some(&r)
            {
                seen.push(r);
            }
        }
        assert_eq!(seen[..12], [4, 5, 6, 7, 4, 5, 6, 7, 4, 5, 6, 7], "only rows 4-7, over and over");
        assert!(seen.iter().all(|r| (4..8).contains(r)), "never outside the loop: {seen:?}");
    }

    /// From row 4, the playhead starts at 4, moves on a row every
    /// ticksPerRow ticks, and wraps to row 0 after the last, as the music loops. An effect's
    /// playhead ends with it.
    #[test]
    fn the_playhead_follows_the_driver() {
        let bios = BiosChoice::find(None);
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let ticks = music::find(&p, &mu).unwrap().value["ticksPerRow"].as_u64().unwrap() as usize;
        let rows = music::row_count(&music::find(&p, &mu).unwrap().value);
        let mut pv = Preview::new(&bios, &p, &mu, 4).unwrap();
        while !pv.console.launched() {
            pv.console.launch_step();
        }
        let mut seen: Vec<usize> = vec![];
        for _ in 0..(rows + 2) * ticks {
            pv.console.frame();
            if let Some(r) = pv.row()
                && seen.last() != Some(&r)
            {
                seen.push(r);
            }
        }
        let want: Vec<usize> = (4..rows).chain(0..=4).collect();
        assert_eq!(seen[..want.len()], want[..], "rows in order from 4, wrapping");

        let (p, sf) = music::add_sound(&p, "Blip");
        let mut pv = Preview::new(&bios, &p, &sf, 0).unwrap();
        while !pv.console.launched() {
            pv.console.launch_step();
        }
        let mut seen = vec![];
        for _ in 0..600 {
            pv.console.frame();
            seen.push(pv.row());
        }
        assert_eq!(seen.first(), Some(&Some(0)), "the effect starts as the cart does");
        assert_eq!(seen.last(), Some(&None), "and ends");
    }

    /// Muting the bass: its rows are emptied in the cart (keeping their number), and on the
    /// console the second tone channel never plays while the lead does; soloing it instead
    /// (the lead muted) the other way round.
    #[test]
    fn a_muted_channel_is_silent() {
        let bios = BiosChoice::find(None);
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let q = preview_project_muted(&p, &mu, 0, None, [false, true, false]).unwrap();
        let v = music::find(&q, &mu).unwrap().value;
        let (lead, bass) = (music::channels(&v)[0].clone(), music::channels(&v)[1].clone());
        assert_eq!(lead, music::channels(&music::find(&p, &mu).unwrap().value)[0]);
        assert_eq!(bass.len(), lead.len());
        assert!(bass[0] == "off" && bass[1..].iter().all(|r| r == "-"));
        for (muted, on, off) in [([false, true, false], 0x01, 0x02), ([true, false, false], 0x02, 0x01)] {
            let mut pv = Preview::muted(&bios, &p, &mu, 0, None, muted).unwrap();
            while !pv.console.launched() {
                pv.console.launch_step();
            }
            let mut seen = 0u8;
            for _ in 0..240 {
                pv.console.frame();
                seen |= pv.console.sys.peek(gc_core::regs::SGC);
            }
            assert_eq!(seen & (on | off), on, "muted {muted:?}: SGC bits seen {seen:08b}");
        }
    }

}
