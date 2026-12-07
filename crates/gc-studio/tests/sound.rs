//! Sound: music on the tone and noise channels, an effect taking a channel over and giving it
//! back, stopping the music, and the pitch the emulator plays. Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::sound::period;
use gc_studio::{Build, MemFiles, build};

fn project(music: &str, init: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        br#"{ "format": "gcs-project", "version": 1, "cart": { "name": "SOUND", "programId": "0000" },
  "start": { "scene": "sc_main", "x": 100, "y": 100 }, "player": { "sprite": "sp_box", "speed": 1 } }"#,
    );
    put(
        "scenes/main.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_main", "name": "Main", "type": "topdown",
  "background": "bg_plain", "scripts": {{ "init": {init} }} }}"#
        )
        .as_bytes(),
    );
    put("music/theme.json", music.as_bytes());
    put(
        "sounds/blip.json",
        br#"{ "format": "gcs-sound", "version": 1, "id": "sf_blip", "name": "Blip", "channel": 0, "ticksPerRow": 3,
  "instruments": { "blip": { "wave": [-8,-7,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7,-8,-7,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7], "volume": [28] } },
  "rows": ["C6 blip", "G6"] }"#,
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
  "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 }, "animations": { "idle": { "facings": { "all": [
  { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#,
    );
    f
}

const SQUARE: &str = "[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8]";

fn theme() -> String {
    format!(
        r#"{{ "format": "gcs-music", "version": 1, "id": "mu_theme", "name": "Theme", "ticksPerRow": 4,
  "instruments": {{ "lead": {{ "wave": {SQUARE}, "volume": [31, 24, 16] }}, "hat": {{ "volume": [20, 0] }} }},
  "channels": [["A4 lead", "-", "E5", "off"], [], ["C6 hat"]] }}"#
    )
}

/// The waveform as it sits in wave RAM: 16 bytes, low nibble first.
fn packed(wave: &[i8]) -> Vec<u8> {
    wave.chunks(2).map(|p| (p[0] as u8 & 15) | (p[1] as u8 & 15) << 4).collect()
}

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

/// Power on and start the game (common::launch): under the console's BIOS it starts a few
/// hundred frames later, under the open BIOS at once.
fn launch(b: &Build) -> gc_core::System {
    let mut sys = common::launch(&b.rom, |_| {});
    sys.run_frame();
    sys
}

/// What the sound chip is doing in a frame.
#[derive(Debug, Clone, PartialEq)]
struct Chip {
    sgc: u8,
    p0: u16,
    l0: u8,
    p2: u16,
    l2: u8,
    wave0: Vec<u8>,
}

fn chip(sys: &gc_core::System) -> Chip {
    let w = |a: u16| u16::from_be_bytes([sys.peek(a) & 15, sys.peek(a + 1)]);
    Chip {
        sgc: sys.peek(0x40),
        p0: w(0x46),
        l0: sys.peek(0x42) & 31,
        p2: w(0x4C),
        l2: sys.peek(0x4A) & 31,
        wave0: (0x60..0x70).map(|a| sys.peek(a)).collect(),
    }
}

#[test]
fn music_an_effect_and_stopping() {
    let init = r#"[
      { "id": "e1", "type": "sound.music", "music": "mu_theme" },
      { "id": "e2", "type": "control.wait", "ticks": 60 },
      { "id": "e3", "type": "sound.effect", "sound": "sf_blip" },
      { "id": "e4", "type": "control.wait", "ticks": 60 },
      { "id": "e5", "type": "sound.stop_music" }
    ]"#;
    let b = compiled(&project(&theme(), init));
    let mut sys = launch(&b);
    let frames: Vec<Chip> = (0..800)
        .map(|_| {
            sys.run_frame();
            chip(&sys)
        })
        .collect();
    let (a4, e5, c6, g6) = (period("A4").unwrap(), period("E5").unwrap(), period("C6").unwrap(), period("G6").unwrap());
    let square = packed(&[7; 16].iter().chain(&[-8; 16]).copied().collect::<Vec<i8>>());
    let saw: Vec<i8> = (0..32).map(|i| (i % 16) as i8 - 8).collect();

    // The music: A4 with the lead's envelope, E5, a silent row, and round again.
    let first = frames.iter().position(|c| c.p0 == a4 && c.l0 == 31).expect("A4 at full volume");
    let levels: Vec<u8> = frames[first..first + 8].iter().map(|c| c.l0).collect();
    assert_eq!(&levels[..3], &[31, 24, 16], "the envelope, a level a tick");
    assert!(levels[3..].iter().all(|&l| l == 16), "the last level holds: {levels:?}");
    assert_eq!(frames[first].wave0, square, "the lead's waveform in wave RAM");
    assert_eq!(frames[first].sgc & 0x81, 0x81, "channel 0 on, and the master gate");
    let e = frames[first..].iter().position(|c| c.p0 == e5).expect("then E5") + first;
    assert!((7..=9).contains(&(e - first)), "two rows of four ticks later: {}", e - first);
    let off = frames[e..].iter().position(|c| c.l0 == 0).expect("then off") + e;
    assert_eq!(frames[off].sgc & 1, 0, "a silent channel is switched off");
    assert!(frames[off..].iter().any(|c| c.p0 == a4 && c.l0 == 31), "the music loops");

    // The noise channel: C6 with the hat's two-step envelope.
    let hat = frames.iter().position(|c| c.p2 == c6 && c.l2 == 20).expect("the hat");
    assert_eq!((frames[hat].sgc & 4, frames[hat + 1].l2), (4, 0));

    // The effect takes channel 0 with its own waveform, then gives it back.
    let fx = frames.iter().position(|c| c.p0 == c6).expect("the effect's C6");
    assert_eq!((frames[fx].l0, &frames[fx].wave0), (28, &packed(&saw)));
    assert!(frames[fx..fx + 8].iter().any(|c| c.p0 == g6), "then G6");
    let back = frames[fx..].iter().position(|c| c.p0 == a4 || c.p0 == e5).expect("the music again") + fx;
    assert!(back - fx <= 12, "back within two effect rows and a music row: {}", back - fx);
    let lead_again = frames[back..].iter().find(|c| c.p0 == a4 && c.l0 == 31).expect("a lead note");
    assert_eq!(lead_again.wave0, square, "the lead's waveform is put back");

    // Stopped: silence.
    assert_eq!(frames.last().unwrap().sgc, 0, "the music stopped");
}

#[test]
fn the_emulator_plays_the_right_pitch() {
    let held = format!(
        r#"{{ "format": "gcs-music", "version": 1, "id": "mu_theme", "name": "Held", "ticksPerRow": 255,
  "instruments": {{ "lead": {{ "wave": {SQUARE}, "volume": [31] }} }}, "channels": [["A4 lead"]] }}"#
    );
    let b = compiled(&project(&held, r#"[{ "id": "e1", "type": "sound.music", "music": "mu_theme" }]"#));
    let mut sys = launch(&b);
    for _ in 0..500 {
        sys.run_frame(); // the game starts and the note sounds
    }
    sys.audio_mut().set_capture(true);
    sys.audio_mut().clear_samples();
    for _ in 0..60 {
        sys.run_frame();
    }
    let s: Vec<i16> = sys.audio_mut().drain_samples().collect();
    let mean = s.iter().map(|&x| x as f64).sum::<f64>() / s.len() as f64;
    let rising = s.windows(2).filter(|w| (w[0] as f64) < mean && (w[1] as f64) >= mean).count();
    let hz = rising as f64 * 48_000.0 / s.len() as f64;
    assert!((hz - 440.0).abs() < 8.0, "A4 plays at {hz:.1} Hz");
}

#[test]
fn sound_mistakes_are_errors() {
    let errors = |music: &str| {
        build(&project(music, "[]")).err().map(|f| f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
    };
    let e = errors(&theme().replace(r#""E5""#, r#""E5 piano""#));
    assert!(e.contains("no instrument \"piano\""), "{e}");
    let e = errors(&theme().replace(r#""A4 lead""#, r#""A4""#));
    assert!(e.contains("needs an instrument the first time"), "{e}");
    let e = errors(&theme().replace(r#""E5""#, r#""C0""#));
    assert!(e.contains("out of the sound chip's range"), "{e}");
    let e = build(&project(&theme(), r#"[{ "id": "e1", "type": "sound.music", "music": "sf_blip" }]"#)).err().unwrap();
    assert!(e.errors.iter().any(|d| d.to_string().contains("is not music")), "{:?}", e.errors);
}

/// The pitch of a stretch of the emulator's output, by its rising crossings of the mean.
fn pitch(s: &[i16]) -> f64 {
    let mean = s.iter().map(|&x| x as f64).sum::<f64>() / s.len() as f64;
    let rising = s.windows(2).filter(|w| (w[0] as f64) < mean && (w[1] as f64) >= mean).count();
    rising as f64 * 48_000.0 / s.len() as f64
}

#[test]
fn a_sample_plays_through_the_dac_and_the_music_comes_back() {
    // Nine seconds of a 300 Hz square wave: 22 KiB of samples (8 KiB is 3.4 s, 16 KiB 6.7 s), so
    // it crosses memory banks and an image bank.
    let wave: Vec<i16> = (0..72_000).map(|i| if (i * 600 / 8000) % 2 == 0 { 20_000 } else { -20_000 }).collect();
    let mut f = project(
        &theme(),
        r#"[
      { "id": "e1", "type": "sound.music", "music": "mu_theme" },
      { "id": "e2", "type": "control.wait", "ticks": 30 },
      { "id": "e3", "type": "sound.effect", "sound": "sf_boom" }
    ]"#,
    );
    f.0.insert(
        "sounds/boom.json".into(),
        br#"{ "format": "gcs-sound", "version": 1, "id": "sf_boom", "name": "Boom", "sample": "sounds/boom.wav" }"#.to_vec(),
    );
    f.0.insert("sounds/boom.wav".into(), gc_studio::sound::wav_16(8000, &wave));
    let b = compiled(&f);
    assert!(b.usage.image_banks >= 3, "the sample has banks of its own: {:?}", b.usage);
    let mut sys = launch(&b);
    sys.audio_mut().set_capture(true);
    let mut sgc = vec![];
    let mut audio: Vec<Vec<i16>> = vec![];
    for _ in 0..1100 {
        sys.run_frame();
        sgc.push(sys.peek(0x40));
        audio.push(sys.audio_mut().drain_samples().collect());
    }
    // (The BIOS's launch sound uses the DAC too, so look after the music has started.)
    let music = sgc.iter().position(|&s| s & 0x81 == 0x81).expect("the music plays first");
    let start = sgc[music..].iter().position(|&s| s == 0x88).expect("the DAC takes the chip") + music;
    let len = sgc[start..].iter().position(|&s| s != 0x88).expect("the sample ends");
    let seconds = len as f64 / 59.73;
    assert!((seconds - 9.0).abs() < 0.3, "nine seconds of sample: {seconds:.2} s");
    for (what, from) in [("first bank", start + 30), ("second memory bank", start + 260), ("second image bank", start + len - 60)] {
        let s: Vec<i16> = audio[from..from + 30].concat();
        let hz = pitch(&s);
        assert!((hz - 300.0).abs() < 12.0, "{what}: {hz:.1} Hz");
    }
    let after = start + len + 20;
    assert!(sgc[after..].iter().any(|&s| s & 0x81 == 0x81), "the music comes back");
    assert_eq!(sys.peek(0x50) & 0x80, 0, "Timer0 stopped");
}

/// Songs are in data banks, behind far pointers, so a game's music no longer counts against
/// the engine's 16 KiB: three songs of about 5 KB each (more than the whole of the engine's
/// spare room) need three banks of their own, and one script plays each in turn, with an
/// effect between, going on after each MUSIC from its own bank.
#[test]
fn songs_play_from_data_banks_of_their_own() {
    let song = |id: &str, note: &str| {
        let rows: Vec<String> = (0..2500).map(|i| if i % 2 == 0 { format!("\"{note}\"") } else { "\"-\"".into() }).collect();
        format!(
            r#"{{ "format": "gcs-music", "version": 1, "id": "{id}", "name": "{id}", "ticksPerRow": 1,
  "instruments": {{ "lead": {{ "wave": {SQUARE}, "volume": [31] }} }},
  "channels": [["{note} lead", {}], [], []] }}"#,
            rows.join(", ")
        )
    };
    let init = r#"[
      { "id": "e1", "type": "sound.music", "music": "mu_a" },
      { "id": "e2", "type": "control.wait", "ticks": 30 },
      { "id": "e3", "type": "sound.effect", "sound": "sf_blip" },
      { "id": "e4", "type": "control.wait", "ticks": 30 },
      { "id": "e5", "type": "sound.music", "music": "mu_b" },
      { "id": "e6", "type": "control.wait", "ticks": 30 },
      { "id": "e7", "type": "sound.music", "music": "mu_c" }
    ]"#;
    let mut files = project(&song("mu_a", "A4"), init);
    files.0.insert("music/b.json".into(), song("mu_b", "C5").into_bytes());
    files.0.insert("music/c.json".into(), song("mu_c", "E5").into_bytes());
    let b = compiled(&files);
    let bank_of = |label: &str| {
        let line = b.sym.lines().find(|l| l.ends_with(&format!(" {label}"))).unwrap_or_else(|| panic!("no {label}"));
        line[..2].to_owned()
    };
    let banks: Vec<String> = ["mu_a", "mu_b", "mu_c"].iter().map(|m| bank_of(&format!("g_mu_{m}__d"))).collect();
    assert!(banks[0] != banks[1] && banks[1] != banks[2] && banks[0] != banks[2], "a bank each: {banks:?}");
    assert!(["g_mu_mu_a", "g_mu_mu_b", "g_mu_mu_c"].iter().all(|l| ["20", "21"].contains(&bank_of(l).as_str())), "the far pointers stay in the engine's banks");

    let mut sys = launch(&b);
    let frames: Vec<Chip> = (0..400)
        .map(|_| {
            sys.run_frame();
            chip(&sys)
        })
        .collect();
    let at = |p: u16, from: usize| frames[from..].iter().position(|c| c.p0 == p && c.l0 > 0).map(|i| i + from);
    let a = at(period("A4").unwrap(), 0).expect("the first song");
    let fx = at(period("C6").unwrap(), a).expect("the effect, after the first song started");
    let back = at(period("A4").unwrap(), fx).expect("the first song again, after the effect");
    let c5 = at(period("C5").unwrap(), back).expect("the second song: the script went on after MUSIC");
    let e5 = at(period("E5").unwrap(), c5).expect("the third song");
    assert!(frames[e5..].iter().all(|c| c.p0 != period("C5").unwrap()), "the third replaced the second");
}
