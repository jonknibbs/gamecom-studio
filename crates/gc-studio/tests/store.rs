//! The BIOS's store (phase 22): extended RAM is battery-backed, `E000-F3FB` is the BIOS's
//! own store and `F3FC-F3FF` its signature, and the console's BIOS keeps battery RAM at
//! power-on only while both are whole (docs/assembly.md, RAM). The engine's RAM is around
//! them (engine/ram.s), boot writes them as an empty, signed store, and with data in the
//! store at launch a screen asks first (text.s, store_check). Under the console's BIOS when
//! its dumps are found, otherwise the open BIOS. A power cycle keeping a save is in save.rs.

mod common;

use gc_core::{System, button};

const STORE: u16 = 0xE000;
const STORE_SIG: u16 = 0xF3FC;
/// A store holding an entry: the tag, a length, its bytes, then the chain's end.
const ENTRY: [u8; 9] = [0xF0, 0x00, 0x05, b'H', b'E', b'L', b'L', b'O', 0xFF];

fn store_head(sys: &System) -> [u8; 4] {
    std::array::from_fn(|i| sys.peek(STORE + i as u16))
}

fn store_sig(sys: &System) -> [u8; 4] {
    std::array::from_fn(|i| sys.peek(STORE_SIG + i as u16))
}

fn assert_empty_and_signed(sys: &System, what: &str) {
    assert_eq!(store_head(sys), [0xF0, 0, 0, 0xFF], "{what}: the store's empty entry");
    assert_eq!(store_sig(sys), [0xAA; 4], "{what}: the store's signature");
}

fn frames(sys: &mut System, n: u32) {
    for _ in 0..n {
        sys.run_frame();
    }
}

fn press(sys: &mut System, buttons: u16) {
    sys.input_mut().buttons = buttons;
    frames(sys, 4);
    sys.input_mut().buttons = 0;
    frames(sys, 6);
}

/// The engine's Timer1 handler is the one in the vector: the game has started.
fn engine_running(sys: &System, b: &gc_studio::Build) -> bool {
    let vector = u16::from_be_bytes([sys.peek(0x0102), sys.peek(0x0103)]);
    Some(vector) == b.label("tick_irq")
}

/// Every example project, played for a while with the buttons pressed, leaves the store
/// empty and signed, whichever BIOS ran it.
#[test]
fn every_example_leaves_the_store_whole() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut played = 0;
    for e in std::fs::read_dir(&root).unwrap() {
        let dir = e.unwrap().path();
        if !dir.join("project.json").is_file() {
            continue;
        }
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{name}: {:?}", f.errors));
        let mut sys = common::launch(&b.rom, |_| {});
        let presses = [button::A, button::RIGHT, button::A, button::DOWN, button::B, button::LEFT, button::A, button::UP];
        for (i, &p) in presses.iter().cycle().take(40).enumerate() {
            sys.input_mut().buttons = p;
            frames(&mut sys, 8);
            sys.input_mut().buttons = 0;
            frames(&mut sys, 8);
            assert!(engine_running(&sys, &b), "{name}: the game runs");
            if i % 8 == 0 {
                assert_empty_and_signed(&sys, &name);
            }
        }
        assert_empty_and_signed(&sys, &name);
        played += 1;
    }
    assert_eq!(played, 6, "the example projects");
}

fn with_entry(sys: &mut System) {
    for (i, &v) in ENTRY.iter().enumerate() {
        sys.poke(STORE + i as u16, v);
    }
    for i in 0..4 {
        sys.poke(STORE_SIG + i, 0xAA);
    }
}

fn store_kept(sys: &System) -> bool {
    (0..ENTRY.len()).all(|i| sys.peek(STORE + i as u16) == ENTRY[i]) && store_sig(sys) == [0xAA; 4]
}

/// With data in the store, the game shows the warning before writing any of its RAM: the
/// store is untouched until A, which empties it and plays.
#[test]
fn data_in_the_store_asks_first_and_a_plays() {
    let b = common::compiled(&common::project(""));
    let mut sys = common::launch(&b.rom, with_entry);
    frames(&mut sys, 60);
    assert!(!engine_running(&sys, &b), "the game waits");
    assert!(store_kept(&sys), "the store is untouched while the warning shows");
    // The warning's lines are drawn on page 0, which is shown.
    let fb = sys.framebuffer();
    let ink = |rows: std::ops::Range<usize>| rows.flat_map(|y| (0..common::W).map(move |x| (x, y))).any(|(x, y)| fb[y * common::W + x] != fb[0]);
    assert!(ink(28..36), "the warning's first line");
    assert!(ink(100..108), "its A line");
    assert!(!ink(140..160), "nothing under it");
    let path = std::env::temp_dir().join("gcs-store-warning.png");
    std::fs::write(path, gc_host::png::encode_rgba(200, 160, &sys.framebuffer_rgba())).unwrap();

    press(&mut sys, button::A);
    frames(&mut sys, 60);
    assert!(engine_running(&sys, &b), "A plays");
    assert_empty_and_signed(&sys, "after A");
}

/// B goes back to the BIOS's menu, leaving the store as it was.
#[test]
fn data_in_the_store_and_b_goes_back() {
    let b = common::compiled(&common::project(""));
    let mut sys = common::launch(&b.rom, with_entry);
    frames(&mut sys, 30);
    press(&mut sys, button::B);
    frames(&mut sys, 120);
    assert!(!engine_running(&sys, &b), "B doesn't play");
    assert!(store_kept(&sys), "B leaves the store as it was");
}

/// An empty store, or none (the open BIOS keeps none: no signature), asks nothing.
#[test]
fn an_empty_store_or_none_asks_nothing() {
    let b = common::compiled(&common::project(""));
    let empty = |sys: &mut System| {
        for (i, v) in [0xF0, 0, 0, 0xFF].into_iter().enumerate() {
            sys.poke(STORE + i as u16, v);
        }
        for i in 0..4 {
            sys.poke(STORE_SIG + i, 0xAA);
        }
    };
    let none = |sys: &mut System| {
        for a in STORE..STORE_SIG + 4 {
            sys.poke(a, 0);
        }
    };
    for (what, sys) in [("empty", common::launch(&b.rom, empty)), ("none", common::launch(&b.rom, none))] {
        let mut sys = sys;
        frames(&mut sys, 10);
        assert!(engine_running(&sys, &b), "{what}: the game plays at once");
        assert_empty_and_signed(&sys, what);
    }
}
