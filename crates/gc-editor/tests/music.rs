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
    Harness::builder().with_size((1300.0, 860.0)).wgpu().build_eframe(|_| App::new(Some(demo)))
}

fn shot(h: &mut Harness<App>, name: &str) {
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
    create(&mut h, "+ Music");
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
    create(&mut h, "+ Music");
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
    let mut h = Harness::builder().with_size((1300.0, 860.0)).wgpu().build_eframe(|_| App::new(Some(dir)));
    h.run();
    h.get_by_label("Odd").click();
    h.run();
    assert!(h.query_by_label("Channel 4 row 0").is_some());
    drag(&mut h, "Volume envelope (draw on it)", &[(0.5, 0.5)]);
    assert_eq!(music::volume(&file(&h, &id), "lead").len(), 1, "drawing starts a level");
    shot(&mut h, "6-odd");
}

#[test]
fn a_sound_effect_takes_a_channel() {
    let mut h = harness();
    h.run();
    create(&mut h, "+ Sound");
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

/// Under the real BIOS (skipped without it): right-click a row number, Preview from here, and
/// the playhead marks the row playing, from that row on.
#[test]
fn preview_from_a_row_shows_the_playhead() {
    if gc_editor::play::default_bios_dir().is_none() {
        return;
    }
    let mut h = harness();
    h.run();
    create(&mut h, "+ Music");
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
