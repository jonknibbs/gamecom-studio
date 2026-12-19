//! The studio's library (library/, phase 23): its scene templates build into games with its
//! sprites, and their walls stop the player where the pictures show walls. Runs under the
//! console's BIOS when its dumps are found, otherwise the open BIOS (common::launch).

mod common;

use std::path::{Path, PathBuf};

use gc_core::button;
use gc_studio::{Build, MemFiles, build};

const PLAYER: u16 = 0xE100;
const X: u16 = PLAYER + 2;
const Y: u16 = PLAYER + 4;

fn library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The scene templates' names (their folders under library/scenes).
fn templates() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(library().join("scenes"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Copy a library asset's files into `f` where its asset.json puts them.
fn add(f: &mut MemFiles, asset: &str) {
    let dir = library().join(asset);
    let a: serde_json::Value = serde_json::from_slice(&read(&dir.join("asset.json"))).unwrap();
    for (file, to) in a["files"].as_object().unwrap() {
        f.0.insert(to.as_str().unwrap().to_owned(), read(&dir.join(file)));
    }
    for need in a["needs"].as_array().into_iter().flatten() {
        add(f, need.as_str().unwrap());
    }
}

/// A game of one library scene template, its player the library's hero (the platformer's
/// in a platformer), arriving at x, y.
fn game(name: &str, x: i32, y: i32) -> MemFiles {
    let mut f = MemFiles::default();
    add(&mut f, &format!("scenes/{name}"));
    let scene: serde_json::Value = serde_json::from_slice(&f.0[&format!("scenes/{name}.json")]).unwrap();
    let hero = match scene["type"].as_str().unwrap() {
        "platformer" => "hero__platformer",
        "shmup" => "raider",
        _ => "hero",
    };
    let category = if hero == "raider" { "enemies" } else { "characters" };
    add(&mut f, &format!("sprites/{category}/{hero}"));
    let project = format!(
        r#"{{ "format": "gcs-project", "version": 1,
  "cart": {{ "name": "LIBRARY", "programId": "0000" }},
  "start": {{ "scene": "sc_{name}", "x": {x}, "y": {y} }},
  "player": {{ "sprite": "sp_{hero}", "speed": 1 }} }}"#
    );
    f.0.insert("project.json".into(), project.into_bytes());
    f
}

fn compiled(f: &MemFiles) -> Build {
    build(f).unwrap_or_else(|e| panic!("{}", e.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

/// An open cell's middle, for a start the walls don't hold.
fn open_spot(name: &str) -> (i32, i32) {
    let path = library().join(format!("scenes/{name}/{name}.json"));
    let s: serde_json::Value = serde_json::from_slice(&read(&path)).unwrap();
    let rows: Vec<&str> = s["collision"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    for (y, row) in rows.iter().enumerate().skip(1) {
        for (x, c) in row.bytes().enumerate().skip(1) {
            let open = |dx: usize, dy: usize| rows.get(y - dy).and_then(|r| r.as_bytes().get(x - dx)).is_some_and(|c| *c == b'.');
            if c == b'.' && open(1, 0) && open(0, 1) && open(1, 1) {
                return (x as i32 * 8, y as i32 * 8 + 7);
            }
        }
    }
    panic!("{name} has no open spot");
}

#[test]
fn every_scene_template_builds_with_the_library_hero() {
    let names = templates();
    assert!(names.len() >= 8, "found only {} scene templates", names.len());
    for name in &names {
        let (x, y) = open_spot(name);
        compiled(&game(name, x, y));
    }
}

#[test]
fn the_house_walls_stop_the_hero() {
    // From the floor left of the table, up: the wall's bottom is y 40 (row 5 is the first
    // open row), and the hero's hitbox (6 pixels tall, its top 6 above the feet) stops there.
    let b = compiled(&game("house_inside", 60, 120));
    let mut sys = common::launch(&b.rom, |_| {});
    for _ in 0..30 {
        sys.run_frame();
    }
    let start = sys.peek(Y);
    sys.input_mut().buttons = button::UP;
    for _ in 0..200 {
        sys.run_frame();
    }
    sys.input_mut().buttons = 0;
    assert!(start > 100, "the hero starts low in the room (hitbox top {start})");
    assert_eq!(sys.peek(Y), 40, "the hero walks up to the wall and stops");
    // And left, along the floor, to the left wall (column 0 is wall, so x 8).
    sys.input_mut().buttons = button::LEFT;
    for _ in 0..200 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(X), 8, "the hero walks left to the wall and stops");
}

#[test]
fn the_table_in_the_house_is_a_wall() {
    // Under the table (columns 10-14, rows 9-10), up: it stops at the table's front, y 88.
    let b = compiled(&game("house_inside", 100, 120));
    let mut sys = common::launch(&b.rom, |_| {});
    sys.input_mut().buttons = button::UP;
    for _ in 0..200 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(Y), 88, "the hero stops at the table");
}

#[test]
fn the_cave_hero_lands_on_the_rock() {
    // Dropped above columns 2-3, clear of the plank at row 7: the rock under it is row 11
    // (y 88), so its hitbox (6 tall) comes to rest with its top at y 82, and stays.
    let b = compiled(&game("cave", 24, 40));
    let mut sys = common::launch(&b.rom, |_| {});
    for _ in 0..150 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(Y), 82, "the hero stands on the rock");
    for _ in 0..30 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(Y), 82, "and stays there");
}
