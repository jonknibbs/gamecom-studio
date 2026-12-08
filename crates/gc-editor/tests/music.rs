//! The Music and Sounds views, driven headlessly with egui_kittest: new music and sound
//! effects from the nav, typing rows into the tracker (with its checks and the keyboard),
//! drawing a waveform and a volume envelope, instruments, an effect's channel, and undo.
//! Screenshots go to the OS temp folder (gcstudio-music-*.png); the checks are on state.

use std::path::Path;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::music;
use serde_json::Value;

fn harness() -> Harness<'static, App> {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Harness::builder().with_size((1300.0, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(demo)))
}

/// One render at a time: on Windows without a GPU, wgpu runs on WARP (d3d10warp.dll), which
/// crashes when tests render side by side.
static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn shot(h: &mut Harness<App>, name: &str) {
    let _one = RENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(img) = h.render() {
        let _ = img.save(std::env::temp_dir().join(format!("gcstudio-music-{name}.png")));
    }
}

fn file(h: &Harness<App>, id: &str) -> Value {
    music::find(h.state().project(), id).expect("the file").value
}

/// Make new music or a sound effect from the nav, with the name the dialog suggests.
fn create(h: &mut Harness<App>, button: &str) {
    h.get_by_label(button).click();
    h.run();
    h.key_press(Key::Enter);
    h.run();
}

/// Show the tracker (the score is the first view).
fn tracker(h: &mut Harness<App>) {
    h.get_by_label("Tracker").click();
    h.run();
}

/// Select all in a field and type over it.
fn retype(h: &mut Harness<App>, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label(label).type_text(text);
    h.run();
}

/// Drag across a widget through `points` (0-1 within its rectangle).
fn drag(h: &mut Harness<App>, label: &str, points: &[(f32, f32)]) {
    let r = h.get_by_label(label).rect();
    let at = |&(x, y): &(f32, f32)| Pos2::new(r.left() + x * r.width(), r.top() + y * r.height());
    let first = at(&points[0]);
    h.event(Event::PointerMoved(first));
    h.event(Event::PointerButton { pos: first, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    for p in points {
        h.event(Event::PointerMoved(at(p)));
        h.run();
    }
    let last = at(points.last().unwrap());
    h.event(Event::PointerButton { pos: last, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

#[test]
fn rows_are_typed_into_the_tracker_and_checked() {
    let mut h = harness();
    h.run();
    create(&mut h, "New music");
    tracker(&mut h);
    assert_eq!(h.state().view(), "music:mu_1");
    assert!(h.state().project().files.contains_key("music/music_1.json"));
    shot(&mut h, "1-new");

    retype(&mut h, "Tone 1 row 1", "D4");
    assert_eq!(music::channels(&file(&h, "mu_1"))[0][1], "D4");

    // A mistake shows above the grid, as the compiler would put it.
    retype(&mut h, "Tone 2 row 2", "H4");
    assert!(h.query_by_label_contains("Tone 2, row 2: \"H4\" isn't a note").is_some());
    shot(&mut h, "2-mistake");
    retype(&mut h, "Tone 2 row 2", "G2");
    assert!(h.query_by_label_contains("Tone 2, row 2:").is_none());

    // Down from the last row adds one and goes there.
    retype(&mut h, "Tone 1 row 15", "C5");
    h.key_press(Key::ArrowDown);
    h.run();
    h.run();
    assert_eq!(music::row_count(&file(&h, "mu_1")), 17);
    assert!(h.get_by_label("Tone 1 row 16").is_focused(), "the keyboard follows");

    // Down from a middle row goes one row, Up one back.
    h.get_by_label("Tone 2 row 5").focus();
    h.run();
    h.key_press(Key::ArrowDown);
    h.run();
    h.run();
    assert!(h.get_by_label("Tone 2 row 6").is_focused());
    h.key_press(Key::ArrowUp);
    h.run();
    h.run();
    assert!(h.get_by_label("Tone 2 row 5").is_focused());
    assert_eq!(music::row_count(&file(&h, "mu_1")), 17, "no rows added");

    // A third channel, then undo back to the template's rows.
    h.get_by_label("+ Channel").click();
    h.run();
    assert_eq!(music::channels(&file(&h, "mu_1")).len(), 3);
    assert!(h.query_by_label("Noise row 0").is_some());
    for _ in 0..5 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run();
    }
    let v = file(&h, "mu_1");
    assert_eq!((music::row_count(&v), music::channels(&v).len()), (16, 2));
    assert_eq!(music::channels(&v)[0][1], "-");
}

#[test]
fn instruments_are_drawn_with_the_mouse() {
    let mut h = harness();
    h.run();
    create(&mut h, "New music");
    let before = music::wave(&file(&h, "mu_1"), "lead");

    // A stroke along the bottom of the waveform: every step it crosses goes to -8.
    drag(&mut h, "Waveform (draw on it)", &[(0.02, 0.99), (0.3, 0.99), (0.6, 0.99)]);
    let w = music::wave(&file(&h, "mu_1"), "lead");
    assert!(w[..19].iter().all(|&x| x == -8), "{w:?}");
    assert_eq!(w[25..], before[25..]);
    shot(&mut h, "3-wave");
    // ...and one undo takes the whole stroke back.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(music::wave(&file(&h, "mu_1"), "lead"), before);

    h.get_by_label("Triangle").click();
    h.run();
    assert_eq!(music::wave(&file(&h, "mu_1"), "lead"), music::preset("Triangle"));

    // The envelope: the top left to the bottom right is a fade.
    drag(&mut h, "Volume envelope (draw on it)", &[(0.01, 0.01), (0.99, 0.99)]);
    let vol = music::volume(&file(&h, "mu_1"), "lead");
    assert_eq!((vol[0], *vol.last().unwrap()), (31, 0), "{vol:?}");
    assert!(vol.windows(2).all(|p| p[0] >= p[1]), "falls: {vol:?}");

    // The bass is the other instrument; renaming it renames its rows.
    h.get_by_label("bass").click();
    h.run();
    retype(&mut h, "Instrument name", "tuba");
    h.key_press(Key::Enter);
    h.run();
    let v = file(&h, "mu_1");
    assert_eq!(music::instrument_ids(&v), ["lead", "tuba"]);
    assert_eq!(music::channels(&v)[1][0], "C3 tuba");
    // Leaving the field by picking another instrument renames too.
    retype(&mut h, "Instrument name", "horn");
    h.get_by_label("lead").click();
    h.run();
    assert_eq!(music::instrument_ids(&file(&h, "mu_1")), ["lead", "horn"]);
    shot(&mut h, "4-instruments");
    assert!(gc_studio::build(&h.state().project().mem_files()).is_ok());
}

/// A hand-edited file the build refuses (four channels, an instrument without levels) opens
/// and can be drawn on, rather than crashing the editor.
#[test]
fn a_file_the_build_refuses_still_opens() {
    let (p, id) = music::add_music(&gc_editor::template::blank_project("T"), "Odd");
    let p = music::update(&p, &id, |v| {
        v["channels"] = serde_json::json!([["C4 lead"], ["-"], ["-"], ["C4 lead"]]);
        v["instruments"]["lead"]["volume"] = serde_json::json!([]);
    });
    let dir = std::env::temp_dir().join("gcstudio-music-odd");
    let _ = std::fs::remove_dir_all(&dir);
    gc_editor::project::save_to_folder(&dir, &p, None).unwrap();
    let mut h = Harness::builder().with_size((1300.0, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)));
    h.run();
    h.get_by_label("Odd").click();
    h.run();
    tracker(&mut h);
    assert!(h.query_by_label("Channel 4 row 0").is_some());
    drag(&mut h, "Volume envelope (draw on it)", &[(0.5, 0.5)]);
    assert_eq!(music::volume(&file(&h, &id), "lead").len(), 1, "drawing starts a level");
    shot(&mut h, "6-odd");
}

#[test]
fn a_sound_effect_takes_a_channel() {
    let mut h = harness();
    h.run();
    create(&mut h, "New sound");
    tracker(&mut h);
    assert_eq!(h.state().view(), "sound:sf_1");
    assert!(h.query_by_label("Tone 1 row 0").is_some(), "one channel: the effect's");
    h.get_by_label("Channel").click();
    h.run();
    h.get_by_label("Noise").click();
    h.run();
    assert_eq!(file(&h, "sf_1")["channel"], 2);
    assert!(h.query_by_label("Noise row 0").is_some());
    assert!(h.query_by_label_contains("only the volume").is_some());
    shot(&mut h, "5-sound");

    // It's listed under Sounds; Delete removes it (nothing plays it).
    h.get_by_label("Delete sound").click();
    h.run();
    assert!(music::find(h.state().project(), "sf_1").is_none());
    assert_eq!(h.state().view(), "world");
}

/// Right-click a row number, Preview from here, and
/// the playhead marks the row playing, from that row on.
#[test]
fn preview_from_a_row_shows_the_playhead() {
    let mut h = harness();
    h.run();
    create(&mut h, "New music");
    tracker(&mut h);
    h.get_by_label(" 08").click_secondary();
    h.run();
    h.get_by_label("Preview from here").click();
    let mut rows = vec![];
    for _ in 0..400 {
        h.step();
        if let Some(r) = h.state().preview().and_then(|pv| pv.row())
            && rows.last() != Some(&r)
        {
            rows.push(r);
        }
        if rows.len() >= 3 {
            break;
        }
    }
    assert_eq!(rows, [8, 9, 10], "from row 8, a row at a time");
    h.step();
    let r = h.state().preview().and_then(|pv| pv.row()).unwrap();
    assert!(h.query_by_label(&format!("▶{r:02}")).is_some(), "the row playing is marked");
    shot(&mut h, "playhead");
    h.get_by_label("Stop").click();
    h.run();
    assert!(h.state().preview().is_none());
    assert!(h.query_by_label_contains("▶").is_none());
}


/// The piano: a key held down sounds A4 with the lead at once (the note starts the sound
/// sent to the speakers, which waits only 5 ms to play, ahead by at most 30 ms) at 440 Hz,
/// until it's let go; a quick click sounds a quarter of a second. Mute and solo: Preview
/// with the bass muted never plays the second tone channel; soloing the bass (unmuted) plays
/// only it; changing it while playing plays again.
#[test]
fn the_piano_sounds_at_once_and_mute_and_solo_shape_preview() {
    use gc_editor::synth::{LEAD, PRIME, RATE, measure_hz};
    let mut h = harness();
    h.state_mut().without_speakers(); // what's made is checked, not heard
    h.run();
    create(&mut h, "New music");
    assert_eq!(h.state().music_ui().unwrap().inst.as_deref(), Some("lead"));
    assert!(h.query_by_label_contains("Plays lead").is_some());
    let key = |h: &Harness<App>, m: u8| h.state().music_ui().unwrap().keys.iter().find(|k| k.0 == m).unwrap().1.center();

    let at = key(&h, 69);
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    assert_eq!(h.state().music_ui().unwrap().held, Some(69), "A4 held");
    let a = h.state().audition();
    assert!(a.synth.voices[0].on);
    assert_eq!(a.synth.voices[0].period, gc_studio::sound::period("A4").unwrap());
    let first = a.started.iter().position(|x| x.abs() > 0.001).expect("it sounds");
    assert!(first < RATE as usize / 1000, "from its first millisecond: sample {first}");
    assert!((PRIME + first) as f64 / RATE < 0.05 && LEAD as f64 / RATE <= 0.03);
    let hz = measure_hz(&a.started);
    assert!((hz - 440.0).abs() < 12.0, "A4 at {hz:.1} Hz");
    shot(&mut h, "piano-held");
    for _ in 0..4 {
        h.step();
    }
    assert!(h.state().audition().synth.voices[0].on, "held: still sounding");
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
    assert_eq!(h.state().music_ui().unwrap().held, None);
    assert!(!h.state().audition().synth.voices[0].on, "let go: silent");

    // A quick click: C4 for a quarter of a second.
    // (Time goes on a quarter of a second a step here, so it's over at once.)
    h.get_by_label("C4").click();
    h.step();
    h.step();
    assert_eq!(h.state().audition().synth.voices[0].period, gc_studio::sound::period("C4").unwrap());
    let hz = measure_hz(&h.state().audition().started);
    assert!((hz - 261.6).abs() < 12.0, "C4 at {hz:.1} Hz");
    assert_eq!(h.state().music_ui().unwrap().held, None);
    assert!(!h.state().audition().synth.sounding());

    // Mute the bass and preview: the second tone channel never plays.
    h.get_by_label("Mute Tone 2").click();
    h.run();
    assert_eq!(h.state().music_ui().unwrap().muted(), [false, true, false]);
    let seen = |h: &mut Harness<App>| {
        let mut bits = 0u8;
        let mut frames = 0;
        for _ in 0..600 {
            h.step();
            let Some(pv) = h.state().preview() else { continue };
            if pv.progress() < 1.0 {
                continue;
            }
            bits |= pv.console.sys.peek(gc_core::regs::SGC);
            frames += 1;
            if frames >= 30 {
                break;
            }
        }
        bits
    };
    h.get_by_label("Preview").click();
    let bits = seen(&mut h);
    assert_eq!(bits & 3, 1, "the lead only: {bits:08b}");
    shot(&mut h, "piano-lit");
    // Unmute it and solo it while playing: without a stop, the bass alone once the new
    // version takes over.
    h.get_by_label("Mute Tone 2").click();
    h.step();
    h.get_by_label("Solo Tone 2").click();
    h.step();
    assert_eq!(h.state().music_ui().unwrap().muted(), [true, false, true]);
    assert!(h.state().preview().is_some_and(|p| p.progress() >= 1.0), "it plays on");
    // (The solo came while the unmuted version started up: it follows that one.)
    let mut settled = 0;
    for _ in 0..1200 {
        h.step();
        settled = if h.state().preview().is_some_and(|p| !p.changing()) { settled + 1 } else { 0 };
        if settled == 5 {
            break;
        }
    }
    assert_eq!(settled, 5, "the new version took over");
    let bits = seen(&mut h);
    assert_eq!(bits & 3, 2, "the bass only: {bits:08b}");
    h.get_by_label("Stop").click();
    h.run();
}

/// Drag in the piano roll from row/key `a` to `b` (positions within cells: x 0-1).
fn roll_drag(h: &mut Harness<App>, a: (f32, u8), b: (f32, u8)) {
    let at = |h: &Harness<App>, (r, m): (f32, u8)| {
        let (o, w, kh) = h.state().music_ui().unwrap().roll_at.expect("the roll is showing");
        Pos2::new(o.x + r * w, o.y + ((gc_editor::music_ui::PIANO_HIGH - m) as f32 + 0.5) * kh)
    };
    let pa = at(h, a);
    h.event(Event::PointerMoved(pa));
    h.event(Event::PointerButton { pos: pa, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for k in 1..=5 {
        h.event(Event::PointerMoved(pa.lerp(at(h, b), k as f32 / 5.0)));
        h.step();
    }
    let pb = at(h, b);
    h.event(Event::PointerButton { pos: pb, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
}

/// A click in the middle of row `r` on key `m`.
fn roll_click(h: &mut Harness<App>, r: usize, m: u8) {
    roll_click_with(h, r, m, Modifiers::NONE);
}

fn roll_click_with(h: &mut Harness<App>, r: usize, m: u8, mods: Modifiers) {
    let (o, w, kh) = h.state().music_ui().unwrap().roll_at.expect("the roll is showing");
    let p = Pos2::new(o.x + (r as f32 + 0.5) * w, o.y + ((gc_editor::music_ui::PIANO_HIGH - m) as f32 + 0.5) * kh);
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: mods });
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: mods });
    h.step();
    h.step();
}

/// The piano roll: after the template's tune, C5, D5 and E5 are added by clicking (each two
/// rows, the rows growing), D5 is dragged later and up to F5, E5's end is dragged to make it
/// four rows long, and a note is deleted with a right-click; the tracker shows the same
/// rows, each change is one undo step, and it builds.
#[test]
fn a_tune_is_entered_moved_and_lengthened_in_the_piano_roll() {
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    h.get_by_label("Piano roll").click();
    h.run();
    assert!(h.query_by_label("Notes (the piano roll)").is_some());
    let lead = |h: &Harness<App>| music::channels(&file(h, "mu_1"))[0].clone();
    assert_eq!(lead(&h).len(), 16);

    roll_click(&mut h, 16, 72);
    roll_click(&mut h, 18, 74);
    roll_click(&mut h, 20, 76);
    assert_eq!(lead(&h)[14..], ["off", "-", "C5", "-", "D5", "-", "E5", "-"]);
    assert_eq!(music::channels(&file(&h, "mu_1"))[1].len(), 22, "every channel grows");
    assert_eq!(h.state().audition().synth.voices[0].period, gc_studio::sound::period("E5").unwrap(), "a note added sounds");
    shot(&mut h, "roll-entered");

    // D5 later and up, to F5 at row 24: grabbed by its first row, dropped on row 24.
    roll_drag(&mut h, (18.5, 74), (24.5, 77));
    assert_eq!(lead(&h)[16..], ["C5", "-", "off", "-", "E5", "-", "off", "-", "F5", "-"]);
    // E5 four rows long: its end dragged to row 23.
    roll_drag(&mut h, (21.9, 76), (23.5, 76));
    assert_eq!(lead(&h)[16..], ["C5", "-", "off", "-", "E5", "-", "-", "-", "F5", "-"]);
    shot(&mut h, "roll-moved");

    // The tracker shows the same rows.
    h.get_by_label("Tracker").click();
    h.run();
    for (r, want) in [(16, "C5"), (18, "off"), (20, "E5"), (23, "-"), (24, "F5")] {
        assert_eq!(h.get_by_label(&format!("Tone 1 row {r}")).value().as_deref(), Some(want), "row {r}");
    }
    // Each change was one step: undo the lengthening.
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(lead(&h)[20..24], ["E5", "-", "off", "-"]);
    h.get_by_label("Redo").click();
    h.run();

    // A right-click deletes C5.
    h.get_by_label("Piano roll").click();
    h.run();
    let (o, w, kh) = h.state().music_ui().unwrap().roll_at.unwrap();
    let p = Pos2::new(o.x + 16.5 * w, o.y + ((gc_editor::music_ui::PIANO_HIGH - 72) as f32 + 0.5) * kh);
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
    assert_eq!(lead(&h)[16..20], ["-", "-", "-", "-"]);
    let q = gc_editor::preview::preview_project(h.state().project(), "mu_1", 0).unwrap();
    gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
}

/// Snapping to beats: clicks start notes on the beat before them; two notes selected and one
/// dragged move together (six rows later snaps to two beats, up a tone); an end dragged
/// lengthens to the beat; one undo step each. Zoom makes the rows wider, by the buttons and
/// by Ctrl and the wheel.
#[test]
fn notes_snap_to_beats_move_together_and_the_roll_zooms() {
    use gc_editor::roll::channel_notes;
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    h.get_by_label("Piano roll").click();
    h.run();
    h.get_by_label("Snap to").click();
    h.run();
    h.get_by_label("Beats").click();
    h.run();
    let lead = |h: &Harness<App>| -> Vec<(usize, usize, u8)> { channel_notes(&file(h, "mu_1"), 0).iter().filter(|n| n.start >= 16).map(|n| (n.start, n.len, n.midi)).collect() };

    roll_click(&mut h, 17, 72);
    roll_click(&mut h, 22, 74);
    assert_eq!(lead(&h), [(16, 2, 72), (20, 2, 74)], "on the beats before the clicks");

    // Both selected, the first dragged six rows later and up a tone: row 22 snaps to 24, so
    // both go two beats later and two semitones up.
    roll_click(&mut h, 16, 72);
    roll_click_with(&mut h, 20, 74, Modifiers::SHIFT);
    roll_drag(&mut h, (16.5, 72), (22.5, 74));
    assert_eq!(lead(&h), [(24, 2, 74), (28, 2, 76)]);
    assert_eq!(h.state().music_ui().unwrap().score_sel.iter().filter(|q| q.0 == 0).map(|q| q.1).collect::<Vec<_>>(), [24, 28], "the selection moved with them");
    shot(&mut h, "roll-snapped");
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(lead(&h), [(16, 2, 72), (20, 2, 74)], "one undo step");
    h.get_by_label("Redo").click();
    h.run();

    // E5's end dragged to row 30: it ends on the beat, row 32.
    roll_drag(&mut h, (29.9, 76), (30.5, 76));
    assert_eq!(lead(&h), [(24, 2, 74), (28, 4, 76)]);

    // Zoom.
    let w = |h: &Harness<App>| h.state().music_ui().unwrap().roll_at.unwrap().1;
    assert_eq!(w(&h), 16.0);
    h.get_by_label("Zoom in").click();
    h.run();
    assert_eq!(w(&h), 24.0);
    let (o, _, kh) = h.state().music_ui().unwrap().roll_at.unwrap();
    h.event(Event::PointerMoved(Pos2::new(o.x + 40.0, o.y + 20.0 * kh)));
    h.event(Event::Zoom(0.5));
    h.run();
    assert_eq!(w(&h), 12.0, "Ctrl and the wheel");
    // Still snapping, at the new width.
    roll_click(&mut h, 34, 60);
    assert_eq!(lead(&h).last(), Some(&(32, 2, 60)));
}

/// The noteheads each stave of `v` should have: a note's parts, tied, each have one.
fn heads(v: &Value) -> Vec<usize> {
    let m = gc_editor::score::Meter::default();
    music::channels(v).iter().enumerate().map(|(c, rows)| gc_editor::score::staff(rows, &m, c == 2).syms.iter().filter(|s| s.note.is_some()).count()).collect()
}

/// The score: every example's music (and new music in the demo) draws, a notehead for each
/// part of each note on every stave; while Preview plays, the score follows the row playing.
#[test]
fn every_examples_music_draws_on_the_score() {
    for (ex, name, id) in [("demo", "Music 1", "mu_1"), ("platformer", "Over the Hills", "mu_hills"), ("scroller", "Long Walk", "mu_trail"), ("shmup", "Saucer Attack", "mu_saucers")] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(ex);
        let mut h = Harness::builder().with_size((1300.0, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir)));
        h.run();
        if ex == "demo" {
            create(&mut h, "New music");
        } else {
            h.get_by_label(name).click();
            h.run();
        }
        h.get_by_label("Score").click();
        h.run();
        assert!(h.query_by_label("The score").is_some(), "{ex}");
        let want = heads(&file(&h, id));
        assert!(want.iter().sum::<usize>() > 10, "{ex}: {want:?}");
        assert_eq!(h.state().music_ui().unwrap().score_drawn, want, "{ex}: every note drawn");
        shot(&mut h, &format!("score-{ex}"));
        if ex == "shmup" {
            h.get_by_label("Preview").click();
            let mut followed = vec![];
            for _ in 0..600 {
                h.step();
                if let Some(r) = h.state().music_ui().unwrap().score_follow
                    && followed.last() != Some(&r)
                {
                    followed.push(r);
                }
                if followed.len() >= 4 {
                    break;
                }
            }
            assert!(followed.len() >= 4 && followed.windows(2).all(|w| w[1] == w[0] + 1), "the score follows the rows: {followed:?}");
            shot(&mut h, "score-playing");
            h.get_by_label("Stop").click();
            h.run();
        }
    }
}

/// Lines that wrap: the platformer's tune is more than one line of the score; every line but
/// the last reaches across; a note on the second line is where its row says (left of where
/// the first line's rows end) and a click on it selects it; a narrower window has more lines.
#[test]
fn the_score_wraps_into_lines() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platformer");
    let open = |w: f32| {
        let mut h = Harness::builder().with_size((w, 860.0)).with_max_steps(16).wgpu().build_eframe(|_| App::new(Some(dir.clone())));
        h.run();
        h.get_by_label("Over the Hills").click();
        h.run();
        h.get_by_label("Score").click();
        h.run();
        h
    };
    let mut h = open(1300.0);
    let g = h.state().music_ui().unwrap().score_geom.clone().unwrap();
    let lines = g.line_end.len();
    assert!(lines >= 2, "{lines} lines");
    let ends = &g.line_end[..lines - 1];
    assert!(ends.iter().all(|e| (e - ends[0]).abs() < 1.0), "justified: {ends:?}");
    // The first note on the second line, on Tone 1.
    let v = file(&h, "mu_hills");
    let n = gc_editor::roll::channel_notes(&v, 0).into_iter().find(|n| g.line_of[n.start] == 1).expect("a note on the second line");
    assert!(g.x_of[n.start] < g.line_end[0], "it starts back at the left");
    let clef = gc_editor::score::staff(&music::channels(&v)[0], &gc_editor::score::Meter::of(&v), false).clef;
    let pos = gc_editor::score::place(n.midi, clef, gc_editor::score::key_of(&v)).0;
    click_score(&mut h, 0, n.start, pos, Modifiers::NONE);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, n.start)], "selected on the second line");
    shot(&mut h, "score-wrapped");
    let narrow = open(1000.0);
    assert!(narrow.state().music_ui().unwrap().score_geom.as_ref().unwrap().line_end.len() > lines, "more lines when narrower");
}

/// Press a key (with modifiers) and let the window take it.
fn press(h: &mut Harness<App>, mods: Modifiers, keys: &[Key]) {
    for k in keys {
        h.key_press_modifiers(mods, *k);
        h.step();
    }
}

/// Click stave `s` at row `r`, place `pos` (half-spaces above its bottom line).
fn click_score(h: &mut Harness<App>, s: usize, r: usize, pos: i32, mods: Modifiers) {
    let p = h.state().music_ui().unwrap().score_geom.as_ref().expect("the score is showing").point(s, r, pos);
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: mods });
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: mods });
    h.step();
    h.step();
}

fn row(h: &Harness<App>, ch: usize, r: usize) -> String {
    music::channels(&file(h, "mu_1"))[ch].get(r).cloned().unwrap_or_default()
}

/// Writing on the score by keyboard: a melody (N, 3 for quarters, C D E F G and 0 a rest, Up
/// and Down a semitone) and a bass line (Alt+Down to its stave, which takes its instrument; Home, 2 for
/// halves, C G F G, each in the octave nearest the note before); Shift and a letter puts a
/// note over the last on the other tone channel, and says so when both are busy; notes
/// selected by clicking (Shift for a range) move an octave with Ctrl+Up and Ctrl+Down, and
/// Delete leaves a rest; the piano writes at the cursor. Preview plays both lines.
#[test]
fn a_melody_and_bass_are_written_on_the_score_by_keyboard_and_preview_plays_them() {
    use gc_editor::score::{Clef, position};
    let mut h = harness();
    h.run();
    create(&mut h, "New music");
    assert_eq!(h.state().music_ui().unwrap().view, gc_editor::music_ui::View::Score, "the score comes first");
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3, Key::C, Key::D, Key::E, Key::F, Key::G]);
    // The note just written is selected: Up and Down move it.
    press(&mut h, Modifiers::NONE, &[Key::ArrowUp]);
    assert_eq!(row(&h, 0, 16), "G#4");
    press(&mut h, Modifiers::NONE, &[Key::ArrowDown, Key::Num0]);
    let lead: Vec<String> = (0..24).map(|r| row(&h, 0, r)).collect();
    assert_eq!(lead, ["C4 lead", "-", "-", "-", "D4", "-", "-", "-", "E4", "-", "-", "-", "F4", "-", "-", "-", "G4", "-", "-", "-", "off", "-", "-", "-"]);
    shot(&mut h, "score-melody");

    press(&mut h, Modifiers::ALT, &[Key::ArrowDown]);
    assert_eq!(h.state().music_ui().unwrap().inst.as_deref(), Some("bass"), "the bass stave's instrument");
    press(&mut h, Modifiers::NONE, &[Key::Home, Key::Num2, Key::C, Key::G, Key::F, Key::G]);
    let bass: Vec<String> = (0..32).step_by(8).map(|r| row(&h, 1, r)).collect();
    assert_eq!(bass, ["C3 bass", "G2", "F2", "G2"]);
    assert!((1..8).all(|r| row(&h, 1, r) == "-"), "halves");

    // A chord: B2 over the last G2, on Tone 1 (free after the rest); then no room for another.
    press(&mut h, Modifiers::SHIFT, &[Key::B]);
    assert_eq!(row(&h, 0, 24).split_whitespace().next(), Some("B2"));
    press(&mut h, Modifiers::SHIFT, &[Key::D]);
    assert_eq!(h.state().music_ui().unwrap().problem.as_deref(), Some("Both tone channels are busy here."));

    // Select D4 to F4 and move them up an octave and back; delete E4 and undo it.
    press(&mut h, Modifiers::NONE, &[Key::Escape]);
    click_score(&mut h, 0, 4, position(62, Clef::Treble).0, Modifiers::NONE);
    click_score(&mut h, 0, 12, position(65, Clef::Treble).0, Modifiers::SHIFT);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 4), (0, 8), (0, 12)]);
    press(&mut h, Modifiers::COMMAND, &[Key::ArrowUp]);
    assert_eq!([row(&h, 0, 4), row(&h, 0, 8), row(&h, 0, 12), row(&h, 0, 0)], ["D5", "E5", "F5", "C4 lead"]);
    shot(&mut h, "score-selected");
    press(&mut h, Modifiers::COMMAND, &[Key::ArrowDown]);
    assert_eq!(row(&h, 0, 8), "E4");
    click_score(&mut h, 0, 8, position(64, Clef::Treble).0, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::Delete]);
    assert_eq!(row(&h, 0, 8), "off", "a rest");
    h.get_by_label("Undo").click();
    h.step();
    assert_eq!(row(&h, 0, 8), "E4");

    // The piano writes at the cursor: A4 after the end of the lead.
    click_score(&mut h, 0, 32, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N]);
    assert!(h.state().music_ui().unwrap().writing);
    h.state_mut().without_speakers();
    h.get_by_label("A4").click();
    h.step();
    h.step();
    assert_eq!(row(&h, 0, 32).split_whitespace().next(), Some("A4"));
    shot(&mut h, "score-written");

    // Preview plays the melody on the first tone channel and the bass on the second.
    let period = |n: &str| gc_studio::sound::period(n).unwrap();
    h.get_by_label("Preview").click();
    let (mut one, mut two): (Vec<u16>, Vec<u16>) = (vec![], vec![]);
    let want_one: Vec<u16> = ["C4", "D4", "E4", "F4", "G4"].map(period).to_vec();
    let want_two: Vec<u16> = ["C3", "G2", "F2", "G2"].map(period).to_vec();
    let has = |seen: &[u16], want: &[u16]| seen.windows(want.len()).any(|w| w == want);
    for _ in 0..2000 {
        h.step();
        let Some(pv) = h.state().preview() else { continue };
        if pv.progress() < 1.0 {
            continue;
        }
        let sys = &pv.console.sys;
        let t = |a: u16| ((sys.peek(a) as u16 & 15) << 8) | sys.peek(a + 1) as u16;
        let sgc = sys.peek(gc_core::regs::SGC);
        for (on, reg, seen) in [(sgc & 1 != 0, gc_core::regs::SG0TH, &mut one), (sgc & 2 != 0, gc_core::regs::SG1TH, &mut two)] {
            let p = t(reg);
            if on && seen.last() != Some(&p) {
                seen.push(p);
            }
        }
        if has(&one, &want_one) && has(&two, &want_two) {
            break;
        }
    }
    assert!(has(&one, &want_one), "the melody: {one:?}, want {want_one:?}");
    assert!(has(&two, &want_two), "the bass: {two:?}, want {want_two:?}");
    h.get_by_label("Stop").click();
    h.run();
}

/// Cut, copy and paste on the score: D4 to F4 selected and copied (the system's clipboard
/// gets them as text) and pasted later on the same stave and on the bass's, each paste one
/// undo step; C4 cut leaves a rest; text that isn't notes says so.
#[test]
fn notes_are_cut_copied_and_pasted_on_the_score() {
    use gc_editor::score::{Clef, position};
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3, Key::C, Key::D, Key::E, Key::F, Key::Escape]);
    click_score(&mut h, 0, 4, position(62, Clef::Treble).0, Modifiers::NONE);
    click_score(&mut h, 0, 12, position(65, Clef::Treble).0, Modifiers::SHIFT);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 4), (0, 8), (0, 12)]);
    h.event(Event::Copy);
    h.step();
    let text = h.state().music_ui().unwrap().copied.clone().expect("copied");
    assert!(text.contains("gcs-notes"), "{text}");
    let sent = h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if *t == text));
    assert!(sent, "to the system's clipboard");

    // Pasted at row 16: D4 E4 F4 again, selected, the cursor after them.
    click_score(&mut h, 0, 16, 4, Modifiers::NONE);
    h.event(Event::Paste(text.clone()));
    h.step();
    let lead: Vec<String> = (16..28).step_by(4).map(|r| row(&h, 0, r)).collect();
    assert_eq!(lead, ["D4", "E4", "F4"]);
    let st = h.state().music_ui().unwrap();
    assert_eq!((st.score_sel.clone(), st.cursor), (vec![(0, 16), (0, 20), (0, 24)], (0, 28)));
    h.step();
    shot(&mut h, "score-pasted");

    // On the bass's stave, over its tune: one undo step takes it back.
    let before = file(&h, "mu_1");
    click_score(&mut h, 1, 0, 4, Modifiers::NONE);
    h.event(Event::Paste(text));
    h.step();
    assert_eq!(row(&h, 1, 0), "D4 lead");
    assert_eq!(row(&h, 1, 8), "F4");
    h.get_by_label("Undo").click();
    h.step();
    assert_eq!(file(&h, "mu_1"), before);

    // C4 cut: a rest, and on the clipboard.
    click_score(&mut h, 0, 0, position(60, Clef::Treble).0, Modifiers::NONE);
    h.event(Event::Cut);
    h.step();
    assert_eq!(gc_editor::roll::channel_notes(&file(&h, "mu_1"), 0)[0].start, 4, "C4 is gone: D4 comes first");
    assert!(h.state().music_ui().unwrap().copied.as_deref().is_some_and(|t| t.contains("\"midi\":60")));

    h.event(Event::Paste("hello".into()));
    h.step();
    assert!(h.state().music_ui().unwrap().problem.as_deref().is_some_and(|p| p.contains("no notes")));
}

/// Duplicating a bar: C4 selected and Ctrl+D plays the first bar twice on both staves (what
/// followed moves along, the bass's note held over the bar line cut there in the copy), one undo step; Duplicate bar with nothing selected does the
/// cursor's bar.
#[test]
fn a_bar_is_duplicated_on_the_score() {
    use gc_editor::score::{Clef, position};
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3, Key::C, Key::D, Key::E, Key::F, Key::G, Key::Escape]);
    let before = file(&h, "mu_1");
    let notes = |v: &Value, ch: usize| gc_editor::roll::channel_notes(v, ch).into_iter().map(|n| (n.start, n.len, n.midi)).collect::<Vec<_>>();
    // Bar 1 now: bar 0 again, and the old bar 1 (G4) at bar 2.
    let check = |h: &Harness<App>| {
        let after = file(h, "mu_1");
        for ch in 0..2 {
            let (old, new) = (notes(&before, ch), notes(&after, ch));
            let bar0: Vec<_> = old.iter().filter(|n| n.0 < 16).collect();
            let copy: Vec<_> = new.iter().filter(|n| (16..32).contains(&n.0)).map(|n| (n.0 - 16, n.1, n.2)).collect();
            let bar0: Vec<_> = bar0.into_iter().map(|n| (n.0, n.1.min(16 - n.0), n.2)).collect();
            assert_eq!(bar0, copy, "channel {ch}: bar 1 is bar 0 (a note held past it cut to it)");
            if ch == 1 {
                continue; // its last note is held into bar 1: it goes on after the copy
            }
            let later: Vec<_> = old.iter().filter(|n| n.0 >= 16).map(|n| (n.0 + 16, n.1, n.2)).collect();
            let moved: Vec<_> = new.iter().filter(|n| n.0 >= 32).copied().collect();
            assert_eq!(later, moved, "channel {ch}: what followed moved along a bar");
        }
        assert_eq!(row(h, 0, 32), "G4");
    };
    click_score(&mut h, 0, 0, position(60, Clef::Treble).0, Modifiers::NONE);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 0)]);
    press(&mut h, Modifiers::COMMAND, &[Key::D]);
    check(&h);
    assert_eq!(h.state().music_ui().unwrap().cursor, (0, 16), "the cursor at the copy");
    h.step();
    shot(&mut h, "score-duplicated");
    h.get_by_label("Undo").click();
    h.step();
    assert_eq!(file(&h, "mu_1"), before, "one undo step");

    // The button, nothing selected: the cursor's bar.
    click_score(&mut h, 0, 2, 12, Modifiers::NONE);
    assert!(h.state().music_ui().unwrap().score_sel.is_empty());
    h.get_by_label("Duplicate bar").click();
    h.step();
    check(&h);
}

/// The selection's instrument: D4 and E4 selected show "lead"; Plays: bass changes
/// them (F4 after them stays the lead), one undo step; every note (Ctrl+A) is Mixed.
#[test]
fn the_selection_changes_instrument() {
    use gc_editor::score::{Clef, position};
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3, Key::C, Key::D, Key::E, Key::F, Key::Escape]);
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Plays")).is_disabled(), "nothing selected");
    click_score(&mut h, 0, 4, position(62, Clef::Treble).0, Modifiers::NONE);
    click_score(&mut h, 0, 8, position(64, Clef::Treble).0, Modifiers::SHIFT);
    let combo = |h: &Harness<App>| h.get_by_label("Plays").value().unwrap_or_default();
    assert_eq!(combo(&h), "lead");
    let before = file(&h, "mu_1");
    h.get_by_label("Plays").click();
    h.run();
    h.get_all_by_label("bass").last().expect("the list").click(); // the chip on the right is "bass" too
    h.step();
    h.step();
    assert_eq!([row(&h, 0, 4), row(&h, 0, 8), row(&h, 0, 12)], ["D4 bass", "E4", "F4 lead"]);
    assert_eq!(combo(&h), "bass");
    shot(&mut h, "score-instrument");
    h.get_by_label("Undo").click();
    h.step();
    assert_eq!(file(&h, "mu_1"), before);
    // Every note, the bass's too: Mixed.
    click_score(&mut h, 0, 2, 12, Modifiers::NONE);
    press(&mut h, Modifiers::COMMAND, &[Key::A]);
    assert_eq!(combo(&h), "Mixed");
}

/// The meter and key, in the file: 3/4 makes a bar 12 rows (Loop selection's bar); in G major
/// F typed is F#, the top line clicked is F#5, and C# needs a sharp but F# doesn't (the
/// key has it); in F major Bb typed is the key's B, and C# is written Db. One undo step each.
#[test]
fn the_meter_and_key_are_the_files() {
    use gc_editor::music_ui::note_midi;
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    h.get_by_label("Meter").click();
    h.run();
    h.get_by_label("3/4").click();
    h.run();
    assert_eq!(file(&h, "mu_1")["meter"], serde_json::json!({ "rowsPerBeat": 4, "beatsPerBar": 3 }));
    h.get_by_label("Loop selection").click();
    h.run();
    let v = file(&h, "mu_1");
    assert_eq!(h.state().music_ui().unwrap().loop_range(&v), Some((0, 12)), "a bar of 3/4");

    h.get_by_label("Key").click();
    h.run();
    h.get_by_label("G major / E minor (1 sharp)").click();
    h.run();
    assert_eq!(file(&h, "mu_1")["key"], 1);
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    // E4, then F (the nearest F to it: F#4 in G major).
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3, Key::E, Key::F]);
    assert_eq!(note_midi(&row(&h, 0, 4)), Some(66), "F is F#4 in G major");
    // The top line, clicked while writing, at row 8.
    click_score(&mut h, 0, 8, 8, Modifiers::NONE);
    assert_eq!(note_midi(&row(&h, 0, 8)), Some(78), "the top line is F#5");
    shot(&mut h, "score-key");
    h.get_by_label("Undo").click();
    h.run();
    assert_ne!(note_midi(&row(&h, 0, 8)), Some(78), "one undo step");

    h.get_by_label("Key").click();
    h.run();
    h.get_by_label("F major / D minor (1 flat)").click();
    h.run();
    press(&mut h, Modifiers::NONE, &[Key::Home, Key::B]);
    assert_eq!(note_midi(&row(&h, 0, 0)), Some(58), "B is Bb in F major (Bb3, the nearest to middle C)");
    let v = file(&h, "mu_1");
    assert_eq!(gc_editor::score::spell(61, gc_editor::score::key_of(&v)), (29, -1), "C#4 is written Db4 here");
    shot(&mut h, "score-flat-key");
}

/// Drag on the score from (stave, row, place) to (row, place), in steps (a screenshot
/// before letting go if `mid` names it).
fn score_drag(h: &mut Harness<App>, s: usize, from: (usize, i32), to: (usize, i32), mid: Option<&str>) {
    let g = h.state().music_ui().unwrap().score_geom.clone().expect("the score is showing");
    let (a, b) = (g.point(s, from.0, from.1), g.point(s, to.0, to.1));
    h.event(Event::PointerMoved(a));
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for k in 1..=6 {
        h.event(Event::PointerMoved(a + (b - a) * (k as f32 / 6.0)));
        h.step();
    }
    if let Some(name) = mid {
        h.step();
        shot(h, name);
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
}

/// Dragging notes on the score: D4 dragged a beat right and a place up lands as E4 where E4
/// was (the rows it left a rest), sounding as it goes; C4 and that E4 selected and C4 dragged
/// seven places down move both an octave down; one undo step each.
#[test]
fn notes_are_dragged_on_the_score() {
    use gc_editor::score::{Clef, position};
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3, Key::C, Key::D, Key::E, Key::F, Key::Escape]);
    let lead = |h: &Harness<App>| gc_editor::roll::channel_notes(&file(h, "mu_1"), 0).into_iter().map(|n| (n.start, n.len, n.midi)).collect::<Vec<_>>();
    let d4 = position(62, Clef::Treble).0;
    score_drag(&mut h, 0, (4, d4), (8, d4 + 1), None);
    assert_eq!(lead(&h), [(0, 4, 60), (8, 4, 64), (12, 4, 65)]);
    assert_eq!(h.state().audition().synth.voices[0].period, gc_studio::sound::period("E4").unwrap(), "heard as it moved");
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 8)], "the note moved is selected");
    let one = file(&h, "mu_1");

    click_score(&mut h, 0, 0, position(60, Clef::Treble).0, Modifiers::NONE);
    click_score(&mut h, 0, 8, position(64, Clef::Treble).0, Modifiers::SHIFT);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 0), (0, 8)]);
    let c4 = position(60, Clef::Treble).0;
    score_drag(&mut h, 0, (0, c4), (0, c4 - 7), Some("score-dragging"));
    assert_eq!(lead(&h), [(0, 4, 48), (8, 4, 52), (12, 4, 65)]);
    shot(&mut h, "score-dragged");
    h.get_by_label("Undo").click();
    h.step();
    assert_eq!(file(&h, "mu_1"), one, "one undo step");
}

/// The metronome: Metronome on, Preview clicks on the beats (a bar's first higher); off
/// while it plays, it stops clicking.
#[test]
fn the_metronome_clicks_while_preview_plays() {
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    h.get_by_label("Metronome").click();
    h.get_by_label("Preview").click();
    let mut clicks: Vec<(usize, bool)> = vec![];
    for _ in 0..3000 {
        h.step();
        if let Some(pv) = h.state().preview() {
            clicks.extend(&pv.clicked);
        }
        if clicks.len() >= 3 {
            break;
        }
    }
    assert_eq!(clicks[..3], [(0, true), (4, false), (8, false)]);
    h.get_by_label("Metronome").click();
    let mut after = 0;
    for _ in 0..120 {
        h.step();
        after += h.state().preview().map_or(0, |pv| pv.clicked.len());
    }
    assert_eq!(after, 0, "off: no clicks");
    assert!(h.state().preview().unwrap().row().is_some(), "still playing");
    h.get_by_label("Stop").click();
    h.run();
}

/// Loop selection: G4 and E4 selected (rows 4-7 of the new tune), on, Preview plays only those rows
/// over and over; F4 selected instead while it plays, it loops F4's rows; off, it plays on
/// through the rest.
#[test]
fn loop_plays_the_selection_over_and_over() {
    use gc_editor::score::{Clef, position};
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    click_score(&mut h, 0, 4, position(67, Clef::Treble).0, Modifiers::NONE);
    click_score(&mut h, 0, 6, position(64, Clef::Treble).0, Modifiers::SHIFT);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 4), (0, 6)]);
    h.get_by_label("Loop selection").click();
    h.step();
    assert_eq!(h.state().music_ui().unwrap().loop_range(&file(&h, "mu_1")), Some((4, 8)));
    h.get_by_label("Preview").click();
    let mut seen: Vec<usize> = vec![];
    for _ in 0..3000 {
        h.step();
        if let Some(r) = h.state().preview().and_then(|pv| pv.row())
            && seen.last() != Some(&r)
        {
            seen.push(r);
        }
        if seen.len() >= 9 {
            break;
        }
    }
    assert_eq!(seen, [4, 5, 6, 7, 4, 5, 6, 7, 4], "only the selection's rows, again and again");
    shot(&mut h, "music-loop");
    // G4 alone selected (inside the loop) and moved up a semitone while it plays: the loop
    // stays on rows 4-7, and the new version, with G#4, takes over without a stop.
    click_score(&mut h, 0, 4, position(67, Clef::Treble).0, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::ArrowUp]);
    assert_eq!(row(&h, 0, 4), "G#4");
    let mut inside: Vec<usize> = vec![];
    let mut swapped = false;
    for _ in 0..3000 {
        h.step();
        let Some(pv) = h.state().preview() else { break };
        assert!(pv.progress() >= 1.0, "it plays on: no start again");
        swapped |= pv.changing();
        if let Some(r) = pv.row()
            && inside.last() != Some(&r)
        {
            inside.push(r);
        }
        if swapped && !pv.changing() && inside.len() >= 9 {
            break;
        }
    }
    assert!(swapped && !h.state().preview().unwrap().changing(), "the edit taken over");
    assert!(inside.iter().all(|r| (4..8).contains(r)), "the loop stays: {inside:?}");
    for w in inside.windows(2) {
        assert_eq!(w[1], if w[0] == 7 { 4 } else { w[0] + 1 }, "on a row at a time: {inside:?}");
    }
    // F4 (rows 8-9) selected instead, while it plays: the loop starts again on its rows.
    click_score(&mut h, 0, 8, position(65, Clef::Treble).0, Modifiers::NONE);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 8)]);
    let mut moved: Vec<usize> = vec![];
    for _ in 0..3000 {
        h.step();
        if let Some(r) = h.state().preview().and_then(|pv| pv.row())
            && moved.last() != Some(&r)
        {
            moved.push(r);
        }
        if moved.len() >= 5 {
            break;
        }
    }
    assert_eq!(moved, [8, 9, 8, 9, 8], "the new selection's rows, again and again");
    h.get_by_label("Loop selection").click();
    let mut after: Vec<usize> = vec![];
    for _ in 0..3000 {
        h.step();
        if let Some(r) = h.state().preview().and_then(|pv| pv.row())
            && after.last() != Some(&r)
        {
            after.push(r);
        }
        if after.contains(&11) {
            break;
        }
    }
    assert!(after.contains(&10) && after.contains(&11), "off: it plays on past the selection: {after:?}");
    h.get_by_label("Stop").click();
    h.run();
}

/// Loop selection in the piano roll: G4 clicked and E4 Shift-clicked select them (outlined,
/// the score's selection too), and Preview loops rows 4-7; F4 clicked instead while it plays
/// moves the loop to rows 8-9; F4 Shift-clicked again leaves nothing selected, so the bar the
/// cursor is in loops.
#[test]
fn loop_plays_the_selection_in_the_piano_roll() {
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    h.get_by_label("Piano roll").click();
    h.run();
    roll_click(&mut h, 4, 67);
    roll_click_with(&mut h, 6, 64, Modifiers::SHIFT);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 4), (0, 6)]);
    let before = file(&h, "mu_1");
    h.get_by_label("Loop selection").click();
    h.get_by_label("Preview").click();
    let rows_seen = |h: &mut Harness<App>, n: usize| {
        let mut seen: Vec<usize> = vec![];
        for _ in 0..3000 {
            h.step();
            if let Some(r) = h.state().preview().and_then(|pv| pv.row())
                && seen.last() != Some(&r)
            {
                seen.push(r);
            }
            if seen.len() >= n {
                break;
            }
        }
        seen
    };
    assert_eq!(rows_seen(&mut h, 9), [4, 5, 6, 7, 4, 5, 6, 7, 4], "the notes selected in the roll, over and over");
    shot(&mut h, "roll-loop");
    roll_click(&mut h, 8, 65);
    assert_eq!(h.state().music_ui().unwrap().score_sel, [(0, 8)]);
    assert_eq!(rows_seen(&mut h, 5), [8, 9, 8, 9, 8], "F4 selected instead: its rows");
    assert_eq!(file(&h, "mu_1"), before, "selecting changes no notes");
    // Shift-click F4 again: nothing selected, so the cursor's bar (rows 0-15, F4's) loops.
    roll_click_with(&mut h, 8, 65, Modifiers::SHIFT);
    assert!(h.state().music_ui().unwrap().score_sel.is_empty());
    assert_eq!(h.state().music_ui().unwrap().loop_range(&file(&h, "mu_1")), Some((0, 16)));
    h.get_by_label("Stop").click();
    h.run();
}

/// A key of the computer's keyboard pressed or let go.
fn key(h: &mut Harness<App>, key: Key, pressed: bool) {
    h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    h.step();
}

/// The keyboard as a piano (Keyboard as piano): A sounds C4 while held, W over it C#4 and back
/// to C4 when W lets go; X and Z move the octave; writing on the score, A S D write C4 D4 E4
/// and C (not a piano key) writes nothing; a tracker cell typed in keeps its letters; off,
/// the letters write notes again.
#[test]
fn the_keyboard_plays_the_piano_and_writes_on_the_score() {
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    let period = |n: &str| gc_studio::sound::period(n).unwrap();
    let sounding = |h: &Harness<App>| {
        let v = &h.state().audition().synth.voices[0];
        (h.state().music_ui().unwrap().held, v.on.then_some(v.period))
    };
    key(&mut h, Key::A, true);
    assert_eq!(sounding(&h).0, None, "off by default");
    key(&mut h, Key::A, false);
    h.get_by_label("Keyboard as piano").click();
    h.step();
    assert!(h.query_by_label("A is C4").is_some());
    key(&mut h, Key::A, true);
    assert_eq!(sounding(&h), (Some(60), Some(period("C4"))));
    key(&mut h, Key::W, true);
    assert_eq!(sounding(&h), (Some(61), Some(period("C#4"))));
    h.step();
    shot(&mut h, "keyboard-piano");
    key(&mut h, Key::W, false);
    assert_eq!(sounding(&h), (Some(60), Some(period("C4"))), "back to the key still held");
    key(&mut h, Key::A, false);
    h.step();
    assert_eq!(sounding(&h), (None, None));
    key(&mut h, Key::X, true);
    key(&mut h, Key::X, false);
    key(&mut h, Key::Semicolon, true);
    assert_eq!(sounding(&h).0, Some(88), "; is E an octave and a half up: E6 from C5");
    key(&mut h, Key::Semicolon, false);
    key(&mut h, Key::Z, true);
    key(&mut h, Key::Z, false);
    assert!(h.query_by_label("A is C4").is_some());

    // Writing: the keys write at the cursor.
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3]);
    let was = row(&h, 0, 12);
    for k in [Key::A, Key::S, Key::C, Key::D] {
        key(&mut h, k, true);
        key(&mut h, k, false);
    }
    h.step();
    let lead: Vec<String> = (0..12).step_by(4).map(|r| row(&h, 0, r)).collect();
    assert_eq!(lead, ["C4 lead", "D4", "E4"]);
    assert_eq!(row(&h, 0, 12), was, "C wrote nothing");

    // A tracker cell being typed in keeps the keys.
    press(&mut h, Modifiers::NONE, &[Key::Escape]);
    tracker(&mut h);
    h.get_by_label("Tone 1 row 1").focus();
    h.run();
    key(&mut h, Key::D, true);
    assert_eq!(sounding(&h).0, None, "typing, not playing");
    key(&mut h, Key::D, false);

    // Off: the letters are the score's again.
    h.get_by_label("Keyboard as piano").click();
    h.get_by_label("Score").click();
    h.step();
    click_score(&mut h, 0, 12, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::F]);
    assert_eq!(row(&h, 0, 12), "F4");
}

/// Recording in time: Record starts Preview; a key pressed while it plays is written at the
/// row playing and lasts until it's let go; a key pressed while another is held ends that
/// one there (legato); Stop ends the take, and one Undo takes the take back.
#[test]
fn a_midi_keyboard_records_in_time() {
    use gc_editor::midi_in::Msg;
    use gc_editor::music_ui::note_midi;
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    let before = file(&h, "mu_1");
    let tx = h.state_mut().midi().sender();
    h.get_by_label("Record").click();
    h.step();
    // The row playing, once Preview plays; then wait for it to get to `r`.
    let row_now = |h: &Harness<App>| h.state().music_ui().unwrap().rec_row;
    let wait_for = |h: &mut Harness<App>, r: usize| {
        for _ in 0..1200 {
            if row_now(h).is_some_and(|n| n >= r) {
                return row_now(h).unwrap();
            }
            h.step();
        }
        panic!("Preview never got to row {r}: {:?}", row_now(h));
    };
    let send = |h: &mut Harness<App>, m: Msg| {
        tx.send(m).unwrap();
        h.step();
    };
    let r1 = wait_for(&mut h, 1);
    send(&mut h, Msg::On(72));
    h.step();
    // The key sounds along with Preview, which keeps playing.
    assert!(h.state().audition().synth.voices[0].on && !h.state().audition().last.is_empty(), "the key is mixed into Preview");
    let r2 = wait_for(&mut h, r1 + 3);
    send(&mut h, Msg::Off(72));
    // Legato: E5 pressed while D5 is held ends D5 there.
    let r3 = wait_for(&mut h, r2 + 1);
    send(&mut h, Msg::On(74));
    let r4 = wait_for(&mut h, r3 + 2);
    send(&mut h, Msg::On(76));
    let r5 = wait_for(&mut h, r4 + 2);
    send(&mut h, Msg::Off(76));
    send(&mut h, Msg::Off(74));
    h.get_by_label("Stop").click();
    h.run();
    assert!(!h.state().music_ui().unwrap().recording, "Stop ends the take");
    let notes: Vec<(usize, usize, u8)> = gc_editor::roll::channel_notes(&file(&h, "mu_1"), 0).iter().filter(|n| n.start >= r1 && n.midi >= 72).map(|n| (n.start, n.len, n.midi)).take(3).collect();
    // (The new music's own notes are in octave 4; what was played is in octave 5.)
    // Within a row of where it was played (a message lands on the next frame).
    let near = |got: usize, want: usize| got.abs_diff(want) <= 1;
    assert_eq!(notes.iter().map(|n| n.2).collect::<Vec<_>>(), [72, 74, 76], "{notes:?}");
    assert!(near(notes[0].0, r1) && near(notes[0].0 + notes[0].1, r2), "C5 from {r1} to {r2}: {notes:?}");
    assert!(near(notes[1].0, r3) && near(notes[1].0 + notes[1].1, r4), "D5 from {r3} to {r4}: {notes:?}");
    assert!(near(notes[2].0, r4) && near(notes[2].0 + notes[2].1, r5), "E5 from {r4} to {r5}: {notes:?}");
    assert_eq!(note_midi(&row(&h, 0, notes[0].0)), Some(72));
    shot(&mut h, "recorded");
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(file(&h, "mu_1"), before, "one undo step");
}

/// A MIDI keyboard (its messages sent from the test; no device is opened): a key sounds while
/// it's held, of two held the last sounds, and letting it go goes back to the first; writing
/// on the score, each key is written at the cursor, and one the chip can't play is not. Keys
/// played away from the music are dropped.
#[test]
fn a_midi_keyboard_plays_the_piano_and_writes_on_the_score() {
    use gc_editor::midi_in::Msg;
    let mut h = harness();
    h.state_mut().without_speakers();
    h.run();
    create(&mut h, "New music");
    assert!(h.query_by_label("MIDI keyboard").is_some());
    let tx = h.state_mut().midi().sender();
    let period = |n: &str| gc_studio::sound::period(n).unwrap();
    let send = |h: &mut Harness<App>, m: Msg| {
        tx.send(m).unwrap();
        h.step();
    };
    let sounding = |h: &Harness<App>| {
        let v = &h.state().audition().synth.voices[0];
        (h.state().music_ui().unwrap().held, v.on.then_some(v.period))
    };
    send(&mut h, Msg::On(69));
    assert_eq!(sounding(&h), (Some(69), Some(period("A4"))));
    send(&mut h, Msg::On(72));
    assert_eq!(sounding(&h), (Some(72), Some(period("C5"))), "the last key held");
    send(&mut h, Msg::Off(72));
    assert_eq!(sounding(&h), (Some(69), Some(period("A4"))), "back to the key still held");
    for _ in 0..4 {
        h.step();
    }
    assert_eq!(sounding(&h), (Some(69), Some(period("A4"))), "held: still sounding");
    send(&mut h, Msg::Off(69));
    h.step();
    assert_eq!(sounding(&h), (None, None), "let go: silent");
    assert!(h.state().music_ui().unwrap().midi_down.is_empty());

    // Writing on the score: quarters, C4 D4 E4, with C0 (too low for the chip) between.
    click_score(&mut h, 0, 0, 4, Modifiers::NONE);
    press(&mut h, Modifiers::NONE, &[Key::N, Key::Num3]);
    for m in [60, 62, 12, 64] {
        send(&mut h, Msg::On(m));
        send(&mut h, Msg::Off(m));
    }
    h.step();
    let lead: Vec<String> = (0..12).map(|r| row(&h, 0, r)).collect();
    assert_eq!(lead, ["C4 lead", "-", "-", "-", "D4", "-", "-", "-", "E4", "-", "-", "-"]);
    assert!(!row(&h, 0, 12).starts_with('C'), "C0 isn't written: {}", row(&h, 0, 12));
    shot(&mut h, "midi-written");

    // Away from the music, keys are dropped (and not written when it's back).
    h.get_by_label("Variables").click();
    h.step();
    send(&mut h, Msg::On(67));
    send(&mut h, Msg::Off(67));
    assert!(h.state_mut().midi().take().is_empty());
}

/// MIDI import: the clean-room test file (`testdata/clean-room.mid`, written byte by byte in
/// `src/midi.rs`) opens the import window with its tracks picked (the melody on Tone 1, the
/// bass on Tone 2, the drums on Noise) and every change listed; picking nothing for Tone 2
/// takes its change off the list; Import makes the music, in 3/4 as the file is. A file that
/// isn't MIDI says so.
/// Sound effect presets: + Sound, Explosion, on the noise channel, in the piano roll.
#[test]
fn a_midi_file_imports_with_the_changes_listed_and_presets_start_sounds() {
    let mut h = harness();
    h.run();
    h.state_mut().import_midi("clean-room.mid", include_bytes!("../testdata/clean-room.mid"));
    h.run();
    assert!(h.query_by_label("Import a MIDI file").is_some());
    for change in [
        "Plays at 112.5 beats a minute (120 in the file)",
        "The tempo changes 1 time in the file",
        "1 note of a chord cut to the highest note",
        "1 drum hit at the same time as another left out",
        "1 note moved by octaves into the sound chip's range",
        "1 note shorter than a row made a row long",
    ] {
        assert!(h.query_by_label_contains(change).is_some(), "listed: {change}");
    }
    shot(&mut h, "midi-import");
    let picked = |h: &Harness<App>, ch: &str| h.get_by_label(ch).value().unwrap_or_default();
    assert_eq!(picked(&h, "Tone 1 plays"), "Melody (5 notes, C5 to G5)");
    assert_eq!(picked(&h, "Tone 2 plays"), "Bass (2 notes, C1 to G2)");
    assert_eq!(picked(&h, "Noise plays"), "Drums (drums, 3 hits)");
    h.get_by_label("Tone 2 plays").click();
    h.run();
    h.get_by_label("Nothing").click();
    h.run();
    assert!(h.query_by_label_contains("moved by octaves").is_none(), "the bass's change goes with it");
    h.get_by_label("Tone 2 plays").click();
    h.run();
    h.get_by_label("Bass (2 notes, C1 to G2)").click();
    h.run();
    assert!(h.query_by_label_contains("moved by octaves").is_some());
    h.get_by_label("Import").click();
    h.run();
    let s = h.state().music_ui().expect("the new music is open");
    assert_eq!(s.view, gc_editor::music_ui::View::Score);
    let id = s.id.clone();
    let v = file(&h, &id);
    assert_eq!(v["name"], "clean-room");
    assert_eq!(v["ticksPerRow"], 8);
    assert_eq!(v["meter"]["beatsPerBar"], 3, "in 3/4, as the file is");
    assert_eq!(music::channels(&v)[0][..5], ["C5 lead", "-", "-", "-", "G5"]);
    assert_eq!(music::channels(&v)[2][8], "A4 snare");
    if let Err(f) = gc_studio::build(&h.state().project().mem_files()) {
        panic!("it builds: {:?}", f.errors);
    }

    // Again, into that music after its end, on beats, with the hi-hat left out.
    h.state_mut().import_midi("clean-room.mid", include_bytes!("../testdata/clean-room.mid"));
    h.run();
    h.get_by_label("Into").click();
    h.run();
    h.get_all_by_label("clean-room").last().expect("in the list").click();
    h.run();
    h.get_by_label("After the end").click();
    h.run();
    h.get_by_label("Quantise to").click();
    h.run();
    h.get_by_label("Beats (4 rows)").click();
    h.run();
    h.get_by_label("Closed Hi-Hat (42), 1 hit").click();
    h.run();
    h.get_by_label("Left out").click();
    h.run();
    shot(&mut h, "midi-into");
    for change in ["1 drum hit left out (the drum map leaves them out)", "shorter than a beat made a beat long", "The music's own instruments play the notes for"] {
        assert!(h.query_by_label_contains(change).is_some(), "listed: {change}");
    }
    h.get_by_label("Import").click();
    h.run();
    let v = file(&h, &id);
    let c = music::channels(&v);
    assert!(c.iter().all(|ch| ch.len() == 32), "after the end: twice as long");
    assert_eq!(c[0][..5], ["C5 lead", "-", "-", "-", "G5"], "what was there stays");
    let notes: Vec<(usize, u8)> = gc_editor::roll::notes(&c[0]).iter().filter(|n| n.start >= 16).map(|n| (n.start, n.midi)).collect();
    assert_eq!(notes, [(16, 72), (20, 79), (24, 74), (28, 77)], "on the beats");
    assert_eq!(gc_editor::roll::notes(&c[2]).iter().filter(|n| n.start >= 16).map(|n| n.inst.clone().unwrap()).collect::<Vec<_>>(), ["kick", "snare"], "no hat");
    h.get_by_label("Undo").click();
    h.run();
    assert_eq!(music::channels(&file(&h, &id))[0].len(), 16, "one undo step");

    h.state_mut().import_midi("notes.txt", b"just some text");
    h.run();
    assert_eq!(h.state().note(), "Couldn't import notes.txt: it isn't a MIDI file.");

    h.get_by_label("New sound").click();
    h.run();
    h.get_by_label("Explosion").click();
    h.run();
    h.get_by_label("Create").click();
    h.run();
    let s = h.state().music_ui().unwrap();
    assert_eq!(s.view, gc_editor::music_ui::View::Roll, "an effect opens in the piano roll");
    let v = file(&h, &s.id.clone());
    assert_eq!((v["channel"].as_u64(), v["rows"][0].as_str()), (Some(2), Some("C2 boom")));
    assert!(h.query_by_label("Score").is_none(), "no score for an effect");
    shot(&mut h, "sound-preset");
}
