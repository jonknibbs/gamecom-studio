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

// ---------------------------------------------------------------- menus

use gc_core::button;

/// A menu, then its pick and engine.choice into v_a and v_b, then v_done = 1.
fn menu(fields: &str) -> String {
    format!(
        r#"{{ "id": "m1", "type": "menu", {fields}, "var": "v_a" }},
           {{ "id": "c1", "type": "var.set", "var": "v_b", "value": {{ "engine": "choice" }} }},
           {{ "id": "d1", "type": "var.set", "var": "v_done", "value": 1 }}"#
    )
}

/// The menu's text, row by row: each (column, row, text) printed in dark ink on white.
fn shows(r: &Run, cells: &[(usize, usize, &str)]) {
    let (white, black) = shades(r);
    for &(c, row, s) in cells {
        printed(r, s, c, row, black, Some(white)).unwrap_or_else(|e| panic!("{s:?} at {c}, {row}: {e}"));
    }
}

#[test]
fn a_menu_is_printed_moved_through_and_picked() {
    let b = compiled(&halves(&menu(r#""options": ["New game", "Continue", "Options"], "column": 10, "row": 3"#), false));
    let mut r = Run::start(&b);
    assert_eq!(r.var("v_done"), 0, "the script waits on the menu");
    r.shot("menu");
    shows(&r, &[(10, 3, ">"), (12, 3, "NEW GAME"), (12, 4, "CONTINUE"), (12, 5, "OPTIONS")]);
    r.press(button::UP); // no wrap: stays
    shows(&r, &[(10, 3, ">")]);
    r.press(button::DOWN);
    r.press(button::DOWN);
    r.press(button::DOWN); // past the last: stays
    shows(&r, &[(10, 3, " "), (10, 4, " "), (10, 5, ">")]);
    r.press(button::A);
    assert_eq!((r.var("v_a"), r.var("v_b"), r.var("v_done")), (2, 2, 1), "the pick, in the variable and engine.choice");
    r.frames(2);
    assert!(clean(&r, 30..80), "the menu's text is cleared once picked");
}

#[test]
fn a_menu_wraps_cancels_and_starts_where_asked() {
    let b = compiled(&halves(&menu(r#""options": ["One", "Two", "Three", "Four"], "row": 2, "start": 2, "wrap": true, "cancel": 3"#), false));
    let mut r = Run::start(&b);
    // Centred: "  THREE" is the widest, 7 wide, from (33 - 7) / 2 = 13.
    shows(&r, &[(13, 4, ">"), (15, 2, "ONE"), (15, 5, "FOUR")]);
    r.press(button::DOWN);
    r.press(button::DOWN); // from the last, round to the first
    shows(&r, &[(13, 2, ">")]);
    r.press(button::UP); // and back
    shows(&r, &[(13, 5, ">"), (13, 2, " ")]);
    r.press(button::B);
    assert_eq!((r.var("v_a"), r.var("v_done")), (3, 1), "B picks the cancel option");

    // No cancel: B does nothing.
    let b = compiled(&halves(&menu(r#""options": ["One", "Two"], "row": 2"#), false));
    let mut r = Run::start(&b);
    r.press(button::B);
    assert_eq!(r.var("v_done"), 0);
}

#[test]
fn hidden_options_close_up_and_keep_their_numbers() {
    // Continue only with a save: none at first. Then a save, and the same menu shows it.
    let mut f = halves(
        &format!(
            r#"{}, {{ "id": "s1", "type": "save.save" }}, {{ "id": "m2", "type": "menu", "options": [ "New game", {{ "text": "Continue", "if": {{ "engine": "saved" }} }}, "Options" ], "column": 2, "row": 6, "var": "v_c" }}"#,
            menu(r#""options": [ "New game", { "text": "Continue", "if": { "engine": "saved" } }, { "text": "Secret", "if": { "op": "==", "args": [{ "var": "v_d" }, 5] } }, "Options" ], "column": 2, "row": 1"#)
        ),
        false,
    );
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""programId": "0000""#, r#""programId": "0042""#).replace(r#""kind": "number", "initial": -1 },
    "v_e""#, r#""kind": "number", "initial": -1, "saved": true },
    "v_e""#);
    f.0.insert("project.json".into(), p.into_bytes());
    let mut r = Run::start(&compiled(&f));
    shows(&r, &[(2, 1, ">"), (4, 1, "NEW GAME"), (4, 2, "OPTIONS")]);
    assert!(clean(&r, 36..40), "nothing on row 3");
    r.press(button::DOWN);
    r.press(button::A);
    assert_eq!(r.var("v_a"), 3, "Options is still option 3");
    r.frames(10);
    shows(&r, &[(4, 6, "NEW GAME"), (4, 7, "CONTINUE"), (4, 8, "OPTIONS")]);
    r.press(button::DOWN);
    r.press(button::A);
    assert_eq!(r.var("v_c"), 1, "Continue, once there's a save");
    // engine.saved needs something saved.
    let e = errors_of(&halves(&menu(r#""options": ["a", { "text": "b", "if": { "engine": "saved" } }], "row": 0"#), false));
    assert!(e.contains("engine.saved: no variable is saved"), "{e}");
}

#[test]
fn two_columns_move_across_and_down() {
    // Two a row: A B / C D / E. The second column's cursor is 4 after the widest (5).
    let b = compiled(&halves(&menu(r#""options": ["Alpha", "Bravo", "Cat", "Dog", "Eel"], "column": 1, "row": 2, "columns": 2"#), false));
    let mut r = Run::start(&b);
    shows(&r, &[(1, 2, ">"), (3, 2, "ALPHA"), (12, 2, "BRAVO"), (3, 3, "CAT"), (12, 3, "DOG"), (3, 4, "EEL")]);
    r.press(button::RIGHT);
    shows(&r, &[(1, 2, " "), (10, 2, ">")]);
    r.press(button::RIGHT); // the edge
    r.press(button::DOWN);
    shows(&r, &[(10, 3, ">")]);
    r.press(button::DOWN); // no option under Dog
    shows(&r, &[(10, 3, ">")]);
    r.press(button::LEFT);
    r.press(button::DOWN);
    shows(&r, &[(1, 4, ">")]);
    r.press(button::A);
    assert_eq!(r.var("v_a"), 4);
}

#[test]
fn a_tap_picks_the_option_under_it() {
    // Two rows apart, every option has a touch row of its own: rows 2, 4, 6 are screen rows
    // 24-31, 48-55, 72-79, touch rows (16 pixels) 1, 3 and 4. The options reach from x 60
    // (the cursor) to 96-102; touch columns are 200 / 13 pixels, column 5 from x 77.
    for (touch, want) in [((5, 1), 0), ((6, 3), 1), ((5, 4), 2), ((7, 4), -1)] {
        let b = compiled(&halves(&menu(r#""options": ["Red", "Green", "Blue"], "column": 10, "row": 2, "spacing": 2"#), false));
        let mut r = Run::start(&b);
        shows(&r, &[(12, 2, "RED"), (12, 4, "GREEN"), (12, 6, "BLUE")]);
        r.tap(0, 9); // away from the options: nothing
        assert_eq!(r.var("v_done"), 0);
        r.tap(touch.0, touch.1);
        let done = if want < 0 { 0 } else { 1 }; // right of the text: nothing
        assert_eq!((r.var("v_a"), r.var("v_done")), (want, done), "a tap at {touch:?}");
    }
}

#[test]
fn an_actor_can_be_the_cursor() {
    // The box actor (hitbox 8x4, its frame 8x8 from 4 above it) is centred on the cursor's
    // cell: its hitbox at 6 x 3 + 1, 12 x row + 2, so its frame from x 19 and y 12 x row - 2.
    let b = compiled(&halves(&menu(r#""options": ["Yes", "No"], "column": 3, "row": 4, "cursor": "a_box""#), true));
    let mut r = Run::start(&b);
    let (white, _) = shades(&r);
    let boxed = |r: &Run, row: usize| {
        let fb = r.sys.framebuffer();
        (0..8).all(|y| (0..8).all(|x| fb[W * (12 * row - 2 + y) + 19 + x] != white))
    };
    r.frames(2);
    assert!(boxed(&r, 4), "the actor at the first option");
    r.press(button::DOWN);
    r.frames(2);
    assert!(boxed(&r, 5) && !boxed(&r, 4), "the actor moved to the second");
    r.shot("menu-actor");
    let (white, black) = shades(&r);
    printed(&r, "YES", 5, 4, black, Some(white)).unwrap();
    r.press(button::A);
    assert_eq!(r.var("v_a"), 1);
}

#[test]
fn the_compiler_checks_menus() {
    let err = |fields: &str| errors_of(&halves(&menu(fields), false));
    assert!(err(r#""options": ["One"], "row": 0"#).contains("a menu has 2 to 8 options"));
    assert!(err(r#""options": ["Long option here", "Two"], "row": 0, "column": 20"#).contains("goes past the right edge"));
    assert!(err(r#""options": ["A", "B", "C"], "row": 11, "spacing": 2"#).contains("the menu's last option would be on row 15"));
    assert!(err(r#""options": ["A {$v_a}", "B"], "row": 0"#).contains("without values"));
    assert!(err(r#""options": ["A", "B"], "row": 0, "cancel": 2"#).contains("cancel"));
    assert!(err(r#""options": ["A", "B"], "row": 0, "ink": "grey""#).contains("ink \"grey\" is dark or light"));
    assert_eq!(err(r#""options": ["A", "B", "C", "D", "E", "F", "G", "H"], "row": 5"#), "", "8 rows from 5 reach 12");
}

#[test]
fn buttons_wait_while_a_menu_is_open() {
    // B is attached to a script; the menu has no cancel. B does nothing until it's picked.
    let b = compiled(&halves(
        &format!(
            r#"{{ "id": "k1", "type": "input.attach", "button": "b", "script": [ {{ "id": "k2", "type": "var.set", "var": "v_e", "value": 7 }} ] }}, {}"#,
            menu(r#""options": ["One", "Two"], "row": 2"#)
        ),
        false,
    ));
    let mut r = Run::start(&b);
    r.press(button::B);
    assert_eq!((r.var("v_e"), r.var("v_done")), (-1, 0), "B runs nothing while the menu waits");
    r.press(button::A);
    assert_eq!(r.var("v_done"), 1);
    r.press(button::B);
    assert_eq!(r.var("v_e"), 7, "and its script once the menu is gone");
}

#[test]
fn the_editor_places_menus_as_the_console_does() {
    // menu_place is what the editor's canvas draws from: the positions the tests above
    // found on the screen.
    use gc_studio::script::menu_place;
    let m = menu_place(&["Alpha", "Bravo", "Cat", "Dog", "Eel"], Some(1), 2, true, 1).unwrap();
    assert_eq!([m.slot(0), m.slot(1), m.slot(3), m.slot(4)], [(1, 2), (10, 2), (10, 3), (1, 4)]);
    let m = menu_place(&["One", "Two", "Three", "Four"], None, 2, false, 1).unwrap();
    assert_eq!([m.slot(0), m.slot(3)], [(13, 2), (13, 5)]);
    let m = menu_place(&["Red", "Green", "Blue"], Some(10), 2, false, 2).unwrap();
    assert_eq!(m.slot(2), (10, 6));
}

#[test]
fn an_intermission_card_prints_the_level() {
    // One card is every level's: it prints the level, and A goes on to the next. After the
    // last, the start: this card again, at level 0.
    let mut f = halves(
        r#"{ "id": "p1", "type": "text.print", "text": "LEVEL {$engine.level}", "column": 2, "row": 5 },
           { "id": "w1", "type": "input.wait", "buttons": ["a"] },
           { "id": "n1", "type": "level.next" }"#,
        false,
    );
    let p = String::from_utf8(f.0["project.json"].clone())
        .unwrap()
        .replace(r#"  "variables""#, r#"  "levels": { "list": [ { "scene": "sc_main" }, { "scene": "sc_main" } ] }, "variables""#);
    f.0.insert("project.json".into(), p.into_bytes());
    let mut r = Run::start(&compiled(&f));
    let (white, black) = shades(&r);
    for level in [0, 1, 2, 0] {
        printed_both(&mut r, &format!("LEVEL {level}"), 2, 5, black, Some(white));
        r.press(gc_core::button::A);
        r.frames(10);
    }
    let e = errors_of(&project(r#"{ "id": "p1", "type": "text.print", "text": "{$engine.lives}", "row": 0 }"#));
    assert!(e.contains("the engine has no value \"lives\""), "{e}");
}

#[test]
fn a_pause_menu_holds_the_game_still_and_lets_it_go_on() {
    // A box flying right by itself, and a loop counting ticks into v_a with the box's x in
    // v_b. Pause opens a pause menu: nothing moves or counts until it closes.
    let mut f = halves(
        r#"{ "id": "a1", "type": "input.attach", "button": "pause", "script": [
              { "id": "m1", "type": "menu", "options": ["Resume", "Restart"], "column": 2, "row": 4, "pause": true, "cancel": 0, "var": "v_c" },
              { "id": "m2", "type": "var.add", "var": "v_d", "value": 1 } ] },
           { "id": "l1", "type": "control.loop", "body": [
              { "id": "l2", "type": "var.add", "var": "v_a", "value": 1 },
              { "id": "l3", "type": "var.set", "var": "v_b", "value": { "actor": "a_box", "prop": "x" } },
              { "id": "l4", "type": "control.wait", "ticks": 1 } ] }"#,
        true,
    );
    let s = String::from_utf8(f.0["scenes/sc_main.json"].clone())
        .unwrap()
        .replace(r#""x": 25, "y": 28 }"#, r#""x": 25, "y": 28, "direction": "right", "movement": { "type": "fly", "speed": 1 } }"#);
    f.0.insert("scenes/sc_main.json".into(), s.into_bytes());
    let mut r = Run::start(&compiled(&f));
    let (a, b) = (r.var("v_a"), r.var("v_b"));
    r.frames(10);
    assert!(r.var("v_a") > a && r.var("v_b") != b, "running: the loop counts and the box flies");

    r.press(button::PAUSE);
    shows(&r, &[(2, 4, ">"), (4, 4, "RESUME"), (4, 5, "RESTART")]);
    let held = (r.var("v_a"), r.var("v_b"), r.sys.framebuffer().to_vec());
    r.frames(40);
    assert_eq!((r.var("v_a"), r.var("v_b")), (held.0, held.1), "paused: no counting, no flying");
    assert!(r.sys.framebuffer() == held.2.as_slice(), "nothing on the screen moves");
    r.shot("pause-menu");

    // Pause again picks the cancel option, Resume: the game goes on, the menu's rows clean.
    r.press(button::PAUSE);
    assert_eq!((r.var("v_c"), r.var("v_d")), (0, 0), "Resume (v_d starts at -1)");
    r.frames(10);
    assert!(r.var("v_a") > held.0 && r.var("v_b") != held.1, "running again");
    assert!(clean(&r, 48..64), "what the menu covered is drawn again");

    // Pause, Down, A: Restart; B on a pause menu also resumes.
    r.press(button::PAUSE);
    r.press(button::DOWN);
    r.press(button::A);
    assert_eq!((r.var("v_c"), r.var("v_d")), (1, 1), "Restart picked");
    r.press(button::PAUSE);
    r.press(button::B);
    assert_eq!((r.var("v_c"), r.var("v_d")), (0, 2), "B: Resume");
}

#[test]
fn a_scene_shows_its_name_at_the_bottom_before_its_init() {
    // Cellar (6 characters) centred on row 12: columns 13-18, over the white half. The
    // init's first event prints X over its first letter: the name came first.
    let named = |show: &str, events: &str| {
        let mut f = halves(events, false);
        let s = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap().replace(r#""name": "sc_main", "type": "pointclick","#, &format!(r#""name": "Cellar", "type": "pointclick", "showName": {show},"#));
        f.0.insert("scenes/sc_main.json".into(), s.into_bytes());
        f
    };
    let b = compiled(&named("true", r#"{ "id": "p1", "type": "text.print", "text": "X", "column": 13, "row": 12 }"#));
    let mut r = Run::start(&b);
    let (_, black) = shades(&r);
    printed_both(&mut r, "XELLAR", 13, 12, black, None);

    // Elsewhere, in light ink, with no init of its own.
    let b = compiled(&named(r#"{ "row": 3, "ink": "light" }"#, ""));
    let r = Run::start(&b);
    // (pt_cells: 33 cells a row, the character's code, bit 7 the light ink.)
    let cells = b.label("pt_cells").unwrap() + 3 * 33;
    let row: Vec<u8> = (0..33).map(|c| r.sys.peek(cells + c)).collect();
    let (name, _) = gc_studio::script::layout_width("Cellar", 1, usize::MAX).unwrap();
    assert_eq!(row[13..19].iter().map(|c| c & 0x7F).collect::<Vec<_>>(), name, "row 3: {row:?}");
    assert!(row[13..19].iter().all(|c| c & 0x80 != 0), "in light ink");

    let e = errors_of(&named(r#"{ "ink": "grey" }"#, ""));
    assert!(e.contains("ink \"grey\" is dark or light"), "{e}");
    let mut f = named("true", "");
    let s = String::from_utf8(f.0["scenes/sc_main.json"].clone()).unwrap().replace(r#""name": "Cellar""#, r#""name": "A name far too long to fit on one line""#);
    f.0.insert("scenes/sc_main.json".into(), s.into_bytes());
    let e = errors_of(&f);
    assert!(e.contains("showName: the scene's name doesn't fit a line"), "{e}");
}
