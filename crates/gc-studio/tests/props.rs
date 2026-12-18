//! Props (phase 23, milestone 6): still props drawn into a baked background, shown on the
//! screen pixel for pixel, flipped and with their shades mapped; a prop's walls stopping the
//! player; an animated prop playing as an animated area; what they cost in image banks and
//! actor slots; and the errors. Run under the console's BIOS when its dumps are found, else
//! the open BIOS (`GCS_BIOS=open` for the open one).

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles};

/// A 16x16 picture of every pen, in 4x4 squares (pen 0 transparent), origin at its bottom
/// middle, its hitbox the bottom half.
fn tile() -> Pens {
    Pens { w: 16, h: 16, px: (0..256).map(|i| (((i % 16) / 4 + (i / 16) / 4) % 4) as u8).collect() }
}

/// A top-down scene on a plain background of pen 2 with `props` (a JSON array's items).
fn game(props: &str, scenes: usize) -> MemFiles {
    game2(props, (scenes == 2).then_some(props))
}

/// `game`, with a second scene on the same background with `b`'s props.
fn game2(props: &str, b: Option<&str>) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        br#"{ "format": "gcs-project", "version": 1, "cart": { "name": "PROPS", "programId": "0000" },
  "start": { "scene": "sc_a", "x": 100, "y": 150, "direction": "up" },
  "player": { "sprite": "sp_box", "speed": 1 } }"#,
    );
    for (id, props) in [("sc_a", Some(props)), ("sc_b", b)] {
        let Some(props) = props else { continue };
        let s = format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "{id}", "name": "{id}", "type": "topdown",
  "background": "bg_plain", "props": [ {props} ] }}"#
        );
        put(&format!("scenes/{id}.json"), s.as_bytes());
    }
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![2; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#,
    );
    put("sprites/tile.png", &encode_png(&tile(), true));
    put(
        "sprites/tile.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_tile", "name": "Tile", "source": "sprites/tile.png",
              "hitbox": { "x": -8, "y": -8, "w": 16, "h": 8 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 16, "h": 16 }, "origin": { "x": 8, "y": 16 }, "duration": 255 } ] } } } }"#,
    );
    // Two frames: all pen 1, then all pen 3.
    let mut blink = Pens::new(16, 8);
    for y in 0..8 {
        for x in 0..16 {
            blink.px[y * 16 + x] = if x < 8 { 1 } else { 3 };
        }
    }
    put("sprites/blink.png", &encode_png(&blink, true));
    put(
        "sprites/blink.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_blink", "name": "Blink", "source": "sprites/blink.png",
              "hitbox": { "x": -4, "y": -8, "w": 8, "h": 8 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 10 },
                { "rect": { "x": 8, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 10 } ] } } } }"#,
    );
    f
}

const STILL: &str = r#"
  { "id": "p_plain", "sprite": "sp_tile", "x": 60, "y": 40 },
  { "id": "p_flip", "sprite": "sp_tile", "x": 100, "y": 40, "flip": true },
  { "id": "p_shades", "sprite": "sp_tile", "x": 140, "y": 40, "shades": [3, 0, 1] },
  { "id": "p_wall", "sprite": "sp_tile", "x": 100, "y": 120, "walls": true }"#;

fn compiled(f: &MemFiles) -> Build {
    common::compiled(f)
}

/// The screen as pens (it holds LCD levels: back through the palette).
fn pens(sys: &gc_core::System) -> Vec<u8> {
    let pal = gc_core::system::lcd_palette(sys.peek(gc_core::regs::LCDC));
    sys.framebuffer().iter().map(|px| (0..4).find(|&p| pal[p as usize] == *px).expect("an LCD shade")).collect()
}

fn launch(b: &Build) -> gc_core::System {
    let mut sys = common::launch(&b.rom, |_| {});
    for _ in 0..120 {
        sys.run_frame();
    }
    sys
}

#[test]
fn still_props_are_on_the_screen_as_baked() {
    let b = compiled(&game(STILL, 1));
    let (id, baked) = &b.baked[0];
    assert_eq!(id, "sc_a");
    // Worked by hand: the plain tile's top-left square (pen 0) leaves the background, the next
    // (pen 1) is drawn; flipped, its top-right is pen 0; with shades 3, 0, 1 its pen 1 is 3.
    let at = |x: usize, y: usize| baked.px[y * 200 + x];
    assert_eq!((at(52, 24), at(56, 24), at(60, 24), at(64, 24)), (2, 1, 2, 3), "plain: 0 1 2 3 across");
    assert_eq!((at(92, 24), at(96, 24), at(100, 24)), (3, 2, 1), "flipped: 3 2 1 0 across");
    assert_eq!(at(104, 24), 2, "flipped: its pen 0 at the right");
    assert_eq!((at(136, 24), at(140, 24), at(144, 24)), (3, 0, 1), "shades: 1 2 3 drawn 3 0 1");
    // The screen shows the baked picture, everywhere but round the player.
    let sys = launch(&b);
    let fb = pens(&sys);
    let wrong: Vec<(usize, usize)> = (0..130).flat_map(|y| (0..200).map(move |x| (x, y))).filter(|&(x, y)| fb[y * 200 + x] != baked.px[y * 200 + x]).collect();
    assert!(wrong.is_empty(), "{} pixels differ, first {:?}", wrong.len(), wrong.first());
}

#[test]
fn a_prop_with_walls_stops_the_player() {
    let walk = |props: &str| {
        let b = compiled(&game(props, 1));
        let mut sys = launch(&b);
        sys.input_mut().buttons = gc_core::button::UP;
        for _ in 0..120 {
            sys.run_frame();
        }
        sys.peek(0xE104) // the player's hitbox top
    };
    // Its walls are the cells of its hitbox, x 92-108 by y 112-120: the player stops below.
    assert_eq!(walk(STILL), 120, "stopped under the prop");
    assert!(walk(&STILL.replace(r#", "walls": true"#, "")) < 100, "without walls it walks on");
}

#[test]
fn an_animated_prop_plays() {
    let props = r#"{ "id": "p_blink", "sprite": "sp_blink", "x": 20, "y": 100 }"#;
    let b = compiled(&game(props, 1));
    assert!(b.baked.is_empty(), "an animated prop isn't drawn into the background");
    let mut sys = launch(&b);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        sys.run_frame();
        seen.insert(pens(&sys)[96 * 200 + 20]);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![1, 3], "both frames shown");
}

#[test]
fn still_props_cost_a_bank_and_no_slots() {
    let none = compiled(&game("", 2));
    let one = compiled(&game(STILL, 1));
    let two = compiled(&game(STILL, 2));
    let mixed = compiled(&game2(STILL, Some("")));
    // A background that only scenes with props use isn't built as it is: the baked copy
    // takes its place. One used both ways costs a bank more.
    assert_eq!(one.usage.image_banks, compiled(&game("", 1)).usage.image_banks, "the baked copy in place of the background");
    assert_eq!(two.usage.image_banks, none.usage.image_banks, "two scenes with the same props share it");
    assert_eq!(mixed.usage.image_banks, none.usage.image_banks + 1, "the background and its baked copy");
    assert_eq!(one.baked.len(), 1);
    assert_eq!(two.baked.len(), 2);
    // No actor slots: as many actor records as without.
    assert_eq!(one.source.matches("F_ACTIVE").count(), compiled(&game("", 1)).source.matches("F_ACTIVE").count());
}

#[test]
fn bad_props_are_errors() {
    let err = |p: &str| common::errors_of(&game(p, 1));
    assert!(err(r#"{ "id": "p", "sprite": "sp_none", "x": 10, "y": 10 }"#).contains("prop \"p\": there is no sprite \"sp_none\""));
    assert!(err(r#"{ "id": "p", "sprite": "sp_tile", "x": 300, "y": 10 }"#).contains("prop \"p\" is off the scene"));
    assert!(err(r#"{ "id": "p", "sprite": "sp_tile", "x": 10, "y": 10, "frame": 1 }"#).contains("there is no frame 1"));
    assert!(err(r#"{ "id": "p", "sprite": "sp_tile", "x": 10, "y": 10, "animation": "walk" }"#).contains("no animation \"walk\""));
    assert!(err(r#"{ "id": "p", "sprite": "sp_blink", "x": 10, "y": 10, "flip": true }"#).contains("is animated"));
    assert!(err(r#"{ "id": "p", "sprite": "sp_tile", "x": 10, "y": 10, "shades": [1, 2] }"#).contains("shades are 3 pens"));
    // Animated props take actor slots: the player and 15 of them fill the 16.
    let many = |n: usize| (0..n).map(|i| format!(r#"{{ "id": "p{i}", "sprite": "sp_blink", "x": {}, "y": 20 }}"#, 10 + i * 10)).collect::<Vec<_>>().join(",");
    assert_eq!(err(&many(15)), "");
    assert!(err(&many(16)).contains("the player, actors and animated areas take more than 16 slots"), "{}", err(&many(16)));
    // A frame of an animation is still, flipped or not.
    assert_eq!(err(r#"{ "id": "p", "sprite": "sp_blink", "x": 10, "y": 20, "frame": 1, "flip": true }"#), "");
}
