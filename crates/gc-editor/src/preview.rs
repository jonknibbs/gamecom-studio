//! Hearing music or a sound effect while editing it: a small cart (a new project's room, plus
//! the sound, played as the scene starts) in the emulator under the real BIOS, its sound sent
//! to the speakers. It is the engine's own sound driver, so it sounds as the game will.

use std::path::Path;

use gc_core::audio_output::OutputStage;
use serde_json::json;

use crate::audio::Output;
use crate::music;
use crate::play::Console;
use crate::project::Project;
use crate::template::blank_project;

/// The cart that plays `id` (music or a sound effect) as it starts.
pub fn preview_project(p: &Project, id: &str) -> Option<Project> {
    let s = music::find(p, id)?;
    let mut q = blank_project("Preview").with_file(&s.path, Some(p.files.get(&s.path)?.to_vec()));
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

pub struct Preview {
    /// What's playing.
    pub id: String,
    pub console: Console,
    stage: OutputStage,
    /// The last frame's sound (-1 to 1, 48 kHz), for meters and tests.
    pub last: Vec<f32>,
}

impl Preview {
    /// Build the preview cart for `id` and power the console on.
    pub fn new(bios_dir: &Path, p: &Project, id: &str) -> Result<Preview, String> {
        let q = preview_project(p, id).ok_or("it's gone")?;
        let b = gc_studio::build(&q.mem_files()).map_err(|f| f.errors.first().map_or("it doesn't build".into(), |e| e.to_string()))?;
        let mut console = Console::new(bios_dir, &b.rom)?;
        console.sys.audio_mut().set_capture(true);
        Ok(Preview { id: id.to_owned(), console, stage: OutputStage::default(), last: vec![] })
    }

    /// How far the console has got through starting the cart, 0-1; 1 once it plays.
    pub fn progress(&self) -> f32 {
        (self.console.frames as f32 / crate::play::LAUNCHED as f32).min(1.0)
    }

    /// Run `dt` seconds (the start as fast as it goes) and send the sound to `out`. The BIOS's
    /// own sounds while starting are dropped.
    pub fn advance(&mut self, dt: f64, out: Option<&Output>) {
        let launched = self.console.launched();
        self.console.advance(dt, 0);
        let audio = self.console.sys.audio_mut();
        if !launched {
            audio.clear_samples();
            return;
        }
        let stage = &mut self.stage;
        self.last = audio.drain_speaker_samples().map(|s| stage.process(s) / 32768.0).collect();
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
        let q = preview_project(&p, &mu).unwrap();
        assert!(gc_studio::build(&q.mem_files()).is_ok());
        assert_eq!(q.read_json("scenes/start.json").unwrap()["scripts"]["init"][0]["music"], mu.as_str());
        let (p, sf) = music::add_sound(&p, "Boom");
        let p = music::set_sample(&p, &sf, "boom.wav", gc_studio::sound::wav_16(8000, &[0; 800])).unwrap();
        let q = preview_project(&p, &sf).unwrap();
        assert!(q.files.contains_key("sounds/boom.wav"));
        assert!(gc_studio::build(&q.mem_files()).is_ok());
        assert!(preview_project(&p, "nope").is_none());
    }

    /// Under the real BIOS (skipped without it): the music sounds once the cart runs.
    #[test]
    fn music_is_heard() {
        let Some(bios) = crate::play::default_bios_dir() else { return };
        let (p, mu) = music::add_music(&blank_project("T"), "Theme");
        let mut pv = Preview::new(&bios, &p, &mu).unwrap();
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
}
