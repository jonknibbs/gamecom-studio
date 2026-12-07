//! Title cards, intermission cards and menus (phase 11): `text.print` and `text.clear`, text
//! drawn over the picture in a grid of cells and kept there. Checked on the screen, both
//! pages, under the open BIOS (common::Run).

mod common;

use common::*;
use gc_studio::MemFiles;
use gc_studio::engine::{PT_COL_W, PT_ROW_H};
use gc_studio::font::glyph_columns;
use gc_studio::image::{Pens, encode_png};

/// A one-scene project whose background is white left of x 120 and black right of it, with a
/// box actor (8x8, pen 1) at screen x 21-28, y 20-27 when `with_actor`.
fn halves(events: &str, with_actor: bool) -> MemFiles {
    let mut f = project(events);
    let px = (0..160).flat_map(|_| (0..200).map(|x| if x < 120 { 0 } else { 3 })).collect();
    f.0.insert("backgrounds/plain.png".into(), encode_png(&Pens { w: 200, h: 160, px }, false));
    if with_actor {
        let s = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap().replace(
            r#""scripts": { "init""#,
            r#""actors": { "a_box": { "name": "Box", "sprite": "sp_box", "x": 25, "y": 28 } }, "scripts": { "init""#,
        );
        f.0.insert("scenes/sc_main.json".into(), s.into_bytes());
    }
    f
}

/// The shades the screen shows for white and black (row 100: no text there in these tests,
/// nor the text box).
fn shades(r: &Run) -> (u8, u8) {
    let fb = r.sys.framebuffer();
    (fb[W * 100 + 50], fb[W * 100 + 150])
}

/// Whether `s` is printed with its first cell at column `col`, row `row`: every pixel of the
/// 6x8 cells shows the glyph's ink where the font has a pixel and `paper` where it doesn't
/// (`None`: whatever was there, so only the ink is checked).
fn printed(r: &Run, s: &str, col: usize, row: usize, ink: u8, paper: Option<u8>) -> Result<(), String> {
    let fb = r.sys.framebuffer();
    for (i, ch) in s.chars().enumerate() {
        let g = glyph_columns(ch);
        for cx in 0..PT_COL_W {
            for cy in 0..8 {
                let on = cx < 5 && (g[cx * 2 + cy / 4] >> (6 - 2 * (cy % 4))) & 3 != 0;
                let (x, y) = ((col + i) * PT_COL_W + cx, row * PT_ROW_H + cy);
                let got = fb[W * y + x];
                if on && got != ink {
                    return Err(format!("{ch:?} at ({x}, {y}): {got}, not the ink {ink}"));
                }
                if let Some(p) = paper.filter(|_| !on)
                    && got != p
                {
                    return Err(format!("{ch:?} at ({x}, {y}): {got}, not the picture's {p}"));
                }
            }
        }
    }
    Ok(())
}

/// The same on the next two frames, so on both pages.
fn printed_both(r: &mut Run, s: &str, col: usize, row: usize, ink: u8, paper: Option<u8>) {
    for page in 0..2 {
        r.frames(1);
        printed(r, s, col, row, ink, paper).unwrap_or_else(|e| panic!("frame {page}: {e}"));
    }
}

/// Whether screen rows `rows` show only the background (white left of 120, black right).
fn clean(r: &Run, rows: std::ops::Range<usize>) -> bool {
    let (white, black) = shades(r);
    let fb = r.sys.framebuffer();
    rows.flat_map(|y| (0..W).map(move |x| (x, y))).all(|(x, y)| fb[W * y + x] == if x < 120 { white } else { black })
}

#[test]
fn text_is_printed_where_asked_in_dark_and_light_ink() {
    let b = compiled(&halves(
        r#"{ "id": "p1", "type": "text.print", "text": "Hello!", "column": 1, "row": 2 },
           { "id": "p2", "type": "text.print", "text": "SCORE {$v_a}", "row": 0 },
           { "id": "p3", "type": "text.print", "text": "NIGHT", "column": 20, "row": 2, "ink": "light" },
           { "id": "p4", "type": "text.print", "text": "0123456789ABCDEFGHIJKLMNOPQRSTUVW", "column": 0, "row": 12 },
           { "id": "d1", "type": "var.set", "var": "v_done", "value": 1 }"#,
        false,
    ));
    let mut r = Run::start(&b);
    assert_eq!(r.var("v_done"), 1);
    let (white, black) = shades(&r);
    r.shot("print");
    // Lowercase prints as uppercase, as in the text box.
    printed_both(&mut r, "HELLO!", 1, 2, black, Some(white));
    // Centred: "SCORE -1" is 8 cells, from (33 - 8) / 2 = 12.
    printed_both(&mut r, "SCORE -1", 12, 0, black, Some(white));
    // Light ink on the black half.
    printed_both(&mut r, "NIGHT", 20, 2, white, Some(black));
    // All 33 cells of the bottom row (12: screen rows 144-151).
    printed_both(&mut r, "0123456789ABCDEFGHIJKLMNOPQRSTUVW", 0, 12, black, None);
    assert!(clean(&r, 32..144), "nothing else is drawn");
}

#[test]
fn printed_text_stays_on_top_of_actors_and_clears() {
    // The box actor stands under "OVER" (cells 3-6 of row 2: x 18-41, y 24-31), then walks
    // off to the right; the text is there throughout, on top. Then row 2 is cleared, then
    // everything: the picture comes back.
    let b = compiled(&halves(
        r#"{ "id": "p1", "type": "text.print", "text": "OVER", "column": 3, "row": 2 },
           { "id": "p2", "type": "text.print", "text": "KEEP", "column": 3, "row": 5 },
           { "id": "d1", "type": "var.set", "var": "v_done", "value": 1 },
           { "id": "w1", "type": "input.wait", "buttons": ["a"] },
           { "id": "m1", "type": "actor.move_to", "actor": "a_box", "x": 70, "y": 28 },
           { "id": "d2", "type": "var.set", "var": "v_done", "value": 2 },
           { "id": "w2", "type": "input.wait", "buttons": ["a"] },
           { "id": "c1", "type": "text.clear", "from": 2, "to": 2 },
           { "id": "d3", "type": "var.set", "var": "v_done", "value": 3 },
           { "id": "w3", "type": "input.wait", "buttons": ["a"] },
           { "id": "c2", "type": "text.clear" },
           { "id": "d4", "type": "var.set", "var": "v_done", "value": 4 }"#,
        true,
    ));
    let mut r = Run::start(&b);
    let (white, black) = shades(&r);
    assert_eq!(r.var("v_done"), 1);
    let box_pen = r.sys.framebuffer()[W * 20 + 22];
    assert!(box_pen != white && box_pen != black, "the box shows beside the text");
    printed_both(&mut r, "OVER", 3, 2, black, None);
    r.shot("over-actor");
    // While it walks off, every frame shows the text whole.
    r.press(gc_core::button::A);
    for _ in 0..80 {
        r.frames(1);
        printed(&r, "OVER", 3, 2, black, None).unwrap_or_else(|e| panic!("while it walks: {e}"));
    }
    assert_eq!(r.var("v_done"), 2, "it got there");
    printed_both(&mut r, "OVER", 3, 2, black, Some(white));
    r.press(gc_core::button::A);
    r.frames(2);
    assert_eq!(r.var("v_done"), 3);
    assert!(clean(&r, 28..32), "row 2 cleared (below the box at 20-27)");
    printed_both(&mut r, "KEEP", 3, 5, black, Some(white));
    r.press(gc_core::button::A);
    r.frames(2);
    assert_eq!(r.var("v_done"), 4);
    assert!(clean(&r, 0..20) && clean(&r, 30..160), "all cleared (the box at 20-27 aside)");
}

#[test]
fn the_text_box_and_a_new_scene() {
    // Text in row 10 (screen 120-127) is under the text box; when the box closes it is drawn
    // again. A new scene starts with nothing printed.
    let b = compiled(&{
        let mut f = halves(
            r#"{ "id": "p1", "type": "text.print", "text": "UNDER THE BOX", "column": 2, "row": 10 },
               { "id": "t1", "type": "text.show", "pages": ["Hi"] },
               { "id": "d1", "type": "var.set", "var": "v_done", "value": 1 },
               { "id": "w1", "type": "input.wait", "buttons": ["a"] },
               { "id": "s1", "type": "scene.change", "scene": "sc_two" }"#,
            false,
        );
        let two = r#"{ "format": "gcs-scene", "version": 1, "id": "sc_two", "name": "Two", "type": "pointclick",
  "background": "bg_plain", "scripts": { "init": [ { "id": "d2", "type": "var.set", "var": "v_done", "value": 2 } ] } }"#;
        f.0.insert("scenes/sc_two.json".into(), two.as_bytes().to_vec());
        f
    });
    let mut r = Run::start(&b);
    let (white, black) = shades(&r);
    assert!(printed(&r, "UNDER THE BOX", 2, 10, black, Some(white)).is_err(), "the box covers it");
    r.press(gc_core::button::A); // closes the box
    assert_eq!(r.var("v_done"), 1);
    printed_both(&mut r, "UNDER THE BOX", 2, 10, black, Some(white));
    r.press(gc_core::button::A); // the next scene
    r.frames(4);
    assert_eq!(r.var("v_done"), 2);
    assert!(clean(&r, 0..160), "nothing printed in the new scene");
}

#[test]
fn the_compiler_checks_printed_text() {
    let e = |ev: &str| errors_of(&project(&format!(r#"{{ "id": "p1", "type": "text.print" {ev} }}"#)));
    assert!(e(r#", "text": "Hi", "row": 13"#).contains("row"), "{}", e(r#", "text": "Hi", "row": 13"#));
    assert!(e(r#", "text": "Hi", "row": 0, "column": 33"#).contains("column"));
    assert!(e(r#", "text": "Hi", "row": 0, "ink": "grey""#).contains("dark or light"));
    assert!(e(r#", "text": "Two\nlines", "row": 0"#).contains("one line"));
    assert!(e(r#", "text": "café", "row": 0"#).contains("font"));
    let wide = "0123456789ABCDEFGHIJKLMNOPQRSTUVW";
    assert!(e(&format!(r#", "text": "{wide}", "row": 0"#)).is_empty(), "33 fit");
    assert!(e(&format!(r#", "text": "{wide}X", "row": 0"#)).contains("34 columns"));
    assert!(e(&format!(r#", "text": "{}", "row": 0, "column": 30"#, "ABCD")).contains("3 fit from column 30"));
    // A value counts as 6: "SCORE " and a value are 12.
    assert!(e(r#", "text": "SCORE {$v_a}", "row": 0, "column": 21"#).is_empty());
    assert!(e(r#", "text": "SCORE {$v_a}", "row": 0, "column": 22"#).contains("12 columns"));
    let c = |ev: &str| errors_of(&project(&format!(r#"{{ "id": "c1", "type": "text.clear" {ev} }}"#)));
    assert!(c("").is_empty() && c(r#", "from": 3"#).is_empty());
    assert!(c(r#", "from": 5, "to": 4"#).contains("above the first"));
    assert!(c(r#", "to": 13"#).contains("to"));
}



#[test]
fn printing_over_text_replaces_only_the_cells_it_covers() {
    // "SCORE 9" over "SCORE 100" leaves "SCORE 900": clear the row first to start again.
    let b = compiled(&halves(
        r#"{ "id": "p1", "type": "text.print", "text": "SCORE 100", "column": 0, "row": 4 },
           { "id": "p2", "type": "text.print", "text": "SCORE 9", "column": 0, "row": 4 },
           { "id": "d1", "type": "var.set", "var": "v_done", "value": 1 },
           { "id": "w1", "type": "input.wait", "buttons": ["a"] },
           { "id": "c1", "type": "text.clear", "from": 4, "to": 4 },
           { "id": "p3", "type": "text.print", "text": "SCORE 9", "column": 0, "row": 4 },
           { "id": "d2", "type": "var.set", "var": "v_done", "value": 2 }"#,
        false,
    ));
    let mut r = Run::start(&b);
    let (white, black) = shades(&r);
    assert_eq!(r.var("v_done"), 1);
    printed_both(&mut r, "SCORE 900", 0, 4, black, Some(white));
    r.press(gc_core::button::A);
    r.frames(2);
    assert_eq!(r.var("v_done"), 2);
    printed_both(&mut r, "SCORE 9  ", 0, 4, black, Some(white));
}

#[test]
fn the_editor_shows_printed_text_as_the_console_prints_it() {
    // engine::printed is what the editor's scene canvas draws: the same cells, the same pixels.
    let cases = [("Press start!", None, 4), ("LV {$v_a}", Some(2), 7), ("x", None, 12)];
    let events: Vec<String> = cases
        .iter()
        .enumerate()
        .map(|(i, (t, c, row))| {
            let col = c.map_or(String::new(), |c| format!(r#", "column": {c}"#));
            format!(r#"{{ "id": "p{i}", "type": "text.print", "text": "{t}", "row": {row}{col} }}"#)
        })
        .collect();
    let mut r = Run::start(&compiled(&halves(&format!(r#"{}, {{ "id": "d1", "type": "var.set", "var": "v_done", "value": 1 }}"#, events.join(", ")), false)));
    assert_eq!(r.var("v_done"), 1);
    let (white, black) = shades(&r);
    r.frames(1);
    let fb = r.sys.framebuffer();
    for (t, c, row) in cases {
        // The preview shows a value as 0; on the console v_a is -1, so compare its text only.
        let (col, pens) = gc_studio::engine::printed(t, c).unwrap();
        let shown = if t.contains('{') { 3 * PT_COL_W } else { pens.w };
        let expect_col = match c {
            Some(c) => c,
            None => (gc_studio::engine::PT_COLS - t.len()) / 2,
        };
        assert_eq!(col, expect_col, "{t:?}'s first cell");
        for y in 0..8 {
            for x in 0..shown {
                let sx = col * PT_COL_W + x;
                let paper = if sx < 120 { white } else { black };
                let want = if pens.at(x, y) == 3 { black } else { paper };
                assert_eq!(fb[W * (row * PT_ROW_H + y) + sx], want, "{t:?} at ({x}, {y})");
            }
        }
    }
}
