//! Text at the top of the screen, choices of 3 and 4 options two to a line (the D-pad moving
//! across and down, B's cancel), and options picked with a tap. Runs under the open BIOS.

mod common;

use common::*;
use gc_core::button;

#[test]
fn text_shows_at_the_top_and_closes() {
    let b = compiled(&project(
        r#"{ "id": "t1", "type": "text.show", "position": "top", "pages": ["Up here", "Still up here"] },
           { "id": "t2", "type": "text.show", "pages": ["Down here"] },
           { "id": "t3", "type": "var.set", "var": "v_done", "value": 1 }"#,
    ));
    let mut r = Run::start(&b);
    r.shot("top");
    assert!(r.drawn(0..52), "the box is at the top");
    assert!(!r.drawn(52..160), "and only there");
    r.press(button::A);
    assert!(r.drawn(0..52) && !r.drawn(52..160), "the second page is at the top too");
    r.press(button::A);
    assert!(!r.drawn(0..108) && r.drawn(108..160), "TEXT is at the bottom, and the top box is gone");
    r.press(button::A);
    r.frames(4);
    assert!(!r.drawn(0..160), "closed");
    assert_eq!(r.var("v_done"), 1);
}

const FOUR: &str = r#""options": ["North", "East", "South", "West"]"#;

#[test]
fn three_and_four_options_two_to_a_line() {
    let b = compiled(&project(&format!(
        r#"{{ "id": "c1", "type": "text.choice", "var": "v_a", "prompt": "Which way?", {FOUR} }},
           {{ "id": "c2", "type": "text.choice", "var": "v_b", "prompt": "Again", {FOUR} }},
           {{ "id": "c3", "type": "text.choice", "var": "v_c", "options": ["One", "Two", "Three"] }},
           {{ "id": "c4", "type": "text.choice", "var": "v_d", "options": ["One", "Two", "Three"] }},
           {{ "id": "c5", "type": "text.choice", "var": "v_e", "prompt": "Quit?", {FOUR}, "cancel": 3 }},
           {{ "id": "c6", "type": "var.set", "var": "v_done", "value": 1 }}"#
    )));
    let mut r = Run::start(&b);
    assert!(r.drawn(108..160));
    r.shot("four");
    // Right, then down: the fourth. Left and up past the edges do nothing.
    r.press(button::LEFT);
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::DOWN);
    r.shot("four-west");
    assert_eq!(r.var("v_a"), -1, "still choosing");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 3, "East, then down to West");
    // Down, then left (nothing: already in the left column), up, right, down, left.
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::A);
    assert_eq!(r.var("v_b"), 2, "round the square to South");
    // Three: there is no fourth to go right to.
    r.press(button::DOWN);
    r.press(button::RIGHT);
    r.press(button::A);
    assert_eq!(r.var("v_c"), 2, "Three, and right from it does nothing");
    // Nor down from the second.
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::A);
    assert_eq!(r.var("v_d"), 1, "Two, and down from it does nothing");
    // B picks the cancel option.
    r.press(button::RIGHT);
    r.sys.input_mut().buttons = button::B;
    r.frames(3);
    r.sys.input_mut().buttons = 0;
    r.frames(6);
    assert_eq!(r.var("v_e"), 3, "B: the cancel option");
    assert_eq!(r.var("v_done"), 1);
    r.frames(4);
    assert!(!r.drawn(0..160), "the box is closed");
}

#[test]
fn a_tap_picks_an_option() {
    let b = compiled(&project(&format!(
        r#"{{ "id": "c1", "type": "text.choice", "var": "v_a", "prompt": "Tap one", {FOUR} }},
           {{ "id": "c2", "type": "text.choice", "var": "v_b", "prompt": "Tap one", {FOUR} }},
           {{ "id": "c3", "type": "text.choice", "var": "v_c", "prompt": "Yes or no?", "options": ["Yes", "No"] }},
           {{ "id": "c4", "type": "text.choice", "var": "v_d", "prompt": "Yes or no?", "options": ["Yes", "No"] }},
           {{ "id": "c5", "type": "var.set", "var": "v_done", "value": 1 }}"#
    )));
    let mut r = Run::start(&b);
    // The prompt and the screen above the box pick nothing.
    r.tap(3, 7);
    r.tap(3, 2);
    assert_eq!(r.var("v_a"), -1, "taps off the options");
    // Options are on text lines 1 and 2: touch rows 8 and 9; columns from 7 are the right ones.
    r.tap(9, 9);
    assert_eq!(r.var("v_a"), 3, "bottom right: West");
    r.tap(2, 8);
    assert_eq!(r.var("v_b"), 0, "top left: North");
    r.tap(5, 9);
    assert_eq!(r.var("v_c"), 1, "the second line: No");
    r.tap(11, 8);
    assert_eq!(r.var("v_d"), 0, "the first line, anywhere across: Yes");
    assert_eq!(r.var("v_done"), 1);
}

#[test]
fn the_compiler_checks_choices_and_positions() {
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["One", "Two", "Three", "Four", "Five"] }"#));
    assert!(e.contains("2 to 4 options"), "{e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["A long option", "Two", "Three"] }"#));
    assert!(e.is_empty(), "13 characters fit: {e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["A longer option", "Two", "Three"] }"#));
    assert!(e.contains("1 to 13 characters") && e.contains("two share a line"), "{e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["A longer option is fine", "with two"] }"#));
    assert!(e.is_empty(), "{e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "options": ["One", "Two", "Three"], "cancel": 3 }"#));
    assert!(e.contains("cancel"), "a cancel past the last option: {e}");
    let e = errors_of(&project(r#"{ "id": "c1", "type": "text.choice", "var": "v_a", "prompt": "Two lines of prompt is one more than a choice of three has room for", "options": ["One", "Two", "Three"] }"#));
    assert!(e.contains("1 fit"), "the prompt has one line: {e}");
    let e = errors_of(&project(r#"{ "id": "t1", "type": "text.show", "position": "middle", "pages": ["Hi"] }"#));
    assert!(e.contains("top or bottom"), "{e}");
}

/// The text bank (engine/text.s, with save.s and menu.s) runs at 6000 in place of bank $21, so the engine
/// reaches it only through the tx_ and op_ routines before tx_end, which must sit below
/// $6000, and it may only call engine routines, or read engine tables, below $6000 too: those
/// it uses, and all they call, are grouped before text_deps_end. Every call or jump out of
/// the bank, and every label of the engine's banks it names, is checked against the build.
#[test]
fn the_text_and_save_banks_reach_only_what_stays_mapped() {
    let b = compiled(&project(r#"{ "id": "t1", "type": "text.show", "pages": ["Hi"] }"#));
    let at = |name: &str| -> Option<(String, u16)> {
        let line = b.sym.lines().find(|l| l.split_once(' ').is_some_and(|(_, n)| n == name))?;
        let (bank, addr) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
        Some((bank.to_owned(), u16::from_str_radix(addr, 16).ok()?))
    };
    let at = |name: &str| at(name).unwrap_or_else(|| panic!("no {name}"));
    let text_bank = at("show_text").0;
    let save_bank = at("sv_save").0;
    let motion_bank = at("mo_move_actor").0;
    assert!(at("show_text").1 >= 0x6000 && at("sv_save").1 >= 0x6000, "the text and save banks run at 6000");
    assert!(text_bank != save_bank && save_bank != motion_bank, "three banks: {text_bank} {save_bank} {motion_bank}");
    for name in ["mn_show", "print_draw"] {
        assert_eq!(at(name).0, text_bank, "{name} is in the text bank");
    }
    for name in ["sv_pw_tick", "g_save", "g_pass"] {
        assert_eq!(at(name).0, save_bank, "{name} is in the save bank");
    }
    assert!(at("tx_end").1 < 0x6000, "the tx_ routines are below 6000: {:04X}", at("tx_end").1);
    for stub in ["op_save", "op_pwenter", "pw_tick", "tx_put_char", "tx_show_text", "tx_close_text"] {
        assert!(at(stub).1 < at("tx_end").1, "{stub} is with the tx_ routines");
    }
    let deps_end = at("text_deps_end").1;
    assert!(at("text_deps_end").0 != text_bank && deps_end <= 0x6000, "what the overlay banks call is below 6000: it ends at {deps_end:04X}");
    for irq in ["tick_irq", "smp_irq"] {
        let (bank, addr) = at(irq);
        assert!(bank != text_bank && addr < 0x6000, "{irq} at {bank}:{addr:04X}: the BIOS stubs map only MMU2, and MMU3 may hold another bank");
    }
    let source = |f: &str| gc_studio::engine::SOURCES.iter().find(|(n, _)| *n == f).unwrap().1;
    // Each bank's files: their own labels are mapped with them; anything else they call or name
    // must be in the engine's banks below text_deps_end, never in another bank at 6000.
    let (mut outside, mut tables) = (0, 0);
    for files in [vec![source("text.s"), source("menu.s")], vec![source("save.s")]] {
        let own: Vec<&str> = files
            .iter()
            .flat_map(|src| src.lines())
            .filter_map(|l| l.split_once(':').or_else(|| l.split_once(" = ")).map(|(n, _)| n.trim()))
            .filter(|n| !n.is_empty() && !n.starts_with(';') && !n.starts_with('.') && !n.contains(' '))
            .collect(); // labels and constants (SVC_GATE, the BIOS's gate, is always mapped)
        for l in files.iter().flat_map(|src| src.lines()) {
            let l = l.split(';').next().unwrap();
            let l = l.split_once(':').filter(|(n, _)| !n.contains(' ')).map_or(l, |(_, rest)| rest).trim();
            if l.starts_with('.') {
                continue;
            }
            if let Some(target) = l.strip_prefix("call ").or_else(|| l.strip_prefix("jmp ")).map(|t| t.rsplit(',').next().unwrap().trim()) {
                if target.starts_with('.') || own.contains(&target) {
                    continue;
                }
                let (bank, addr) = at(target);
                assert!(![&text_bank, &save_bank, &motion_bank].contains(&&bank) && addr < 0x6000, "an overlay bank calls {target} at {bank}:{addr:04X}, which isn't mapped while it is");
                assert!(addr < deps_end, "an overlay bank calls {target}, which belongs before text_deps_end with what it calls");
                outside += 1;
                continue;
            }
            // Labels named as operands (#bit_masks): a table in the engine's banks must stay mapped.
            for word in l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).skip(1) {
                if word.is_empty() || own.contains(&word) || word.starts_with(|c: char| c.is_ascii_digit()) {
                    continue;
                }
                let Some(line) = b.sym.lines().find(|s| s.split_once(' ').is_some_and(|(_, n)| n == word)) else { continue };
                let bank = line.split_once(':').unwrap().0;
                if bank == "--" {
                    continue; // RAM
                }
                let (bank, addr) = at(word);
                if bank == save_bank && word == "g_obj" {
                    continue; // the objects' table, written after save.s in its own bank
                }
                assert!(bank != text_bank && bank != save_bank && addr < deps_end, "an overlay bank reads {word} at {bank}:{addr:04X}, which belongs before text_deps_end");
                tables += 1;
            }
        }
    }
    assert!(outside >= 8, "the check sees the overlay banks' calls out ({outside})");
    assert!(tables >= 1, "the check sees the tables the overlay banks read ({tables})");
}

#[test]
fn a_number_is_entered_with_the_d_pad() {
    let b = compiled(&project(
        r#"{ "id": "n0", "type": "var.set", "var": "v_a", "value": 5 },
           { "id": "n1", "type": "text.number", "var": "v_a", "prompt": "How many apples? {$v_c}", "min": 0, "max": 99 },
           { "id": "n2", "type": "text.number", "var": "v_b", "prompt": "Below zero", "min": -50, "max": -10 },
           { "id": "n3", "type": "var.set", "var": "v_c", "value": 32767 },
           { "id": "n4", "type": "text.number", "var": "v_c", "min": -32768, "max": 32767 },
           { "id": "n5", "type": "var.set", "var": "v_d", "value": -32768 },
           { "id": "n6", "type": "text.number", "var": "v_d", "min": -32768, "max": 32767 },
           { "id": "n7", "type": "var.set", "var": "v_done", "value": 1 }"#,
    ));
    let mut r = Run::start(&b);
    assert!(r.drawn(108..160) && !r.drawn(0..108), "in the box at the bottom");
    r.shot("number");
    // It starts at the variable's value: 5. Up 1, Right 10, Down 1, Left 10, kept at 0 or more.
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::DOWN);
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::LEFT);
    assert_eq!(r.var("v_a"), 5, "nothing is stored until A");
    r.press(button::A);
    assert_eq!(r.var("v_a"), 0, "5 + 1 + 10 - 2 - 20, kept at the least, 0");
    // Starting at 0, outside -50..-10: it starts at -10. Down to -11, Left to -21.
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.shot("number-negative");
    r.press(button::A);
    assert_eq!(r.var("v_b"), -21);
    // The biggest number: Up and Right keep it there. Then the smallest.
    r.press(button::UP);
    r.press(button::RIGHT);
    r.press(button::A);
    assert_eq!(r.var("v_c"), 32767);
    r.press(button::DOWN);
    r.press(button::LEFT);
    r.press(button::A);
    assert_eq!(r.var("v_d"), -32768);
    assert_eq!(r.var("v_done"), 1);
    r.frames(4);
    assert!(!r.drawn(0..160), "closed");
}

#[test]
fn a_held_direction_repeats() {
    let b = compiled(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "min": 0, "max": 500 }"#));
    let mut r = Run::start(&b);
    // v_a starts at -1, so the entry starts at 0. Right held: 10 at once, then after 20 ticks
    // every 4: 10 at 0, 20, 24, 28 and 32 ticks: 50 after 34 ticks.
    r.sys.input_mut().buttons = button::RIGHT;
    r.frames(34);
    r.sys.input_mut().buttons = 0;
    r.frames(3);
    r.press(button::A);
    let v = r.var("v_a");
    assert!((40..=60).contains(&v), "about 50 after a little over half a second: {v}");
    assert_eq!(v % 10, 0);
}

#[test]
fn the_compiler_checks_numbers() {
    let e = errors_of(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "min": 10, "max": 9 }"#));
    assert!(e.contains("less than the least"), "{e}");
    let e = errors_of(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "prompt": "A prompt that runs on for long enough to need three lines of the text box, which is too many here", "min": 0, "max": 9 }"#));
    assert!(e.contains("2 fit"), "the prompt has two lines: {e}");
    let e = errors_of(&project(r#"{ "id": "n1", "type": "text.number", "var": "v_a", "min": 0, "max": 40000 }"#));
    assert!(e.contains("outside"), "{e}");
}

#[test]
fn the_editors_text_box_preview_is_what_the_engine_draws() {
    // Mixed case, punctuation and a line that wraps: the preview in the editor
    // (`engine::textbox_page`) must match the screen pixel for pixel.
    let page = "Welcome to my shop! Have a look around, take your time.";
    let b = compiled(&project(&format!(r#"{{ "id": "t1", "type": "text.show", "pages": ["{page}"] }}"#)));
    let mut r = Run::start(&b);
    r.frames(2);
    let want = gc_studio::engine::textbox_page(page).unwrap();
    // The screen holds LCD levels: back to pens through the palette.
    let pal = gc_core::system::lcd_palette(r.sys.peek(gc_core::regs::LCDC));
    let pen = |x: usize, y: usize| (0..4).find(|&p| pal[p as usize] == r.sys.framebuffer()[y * W + x]).expect("an LCD shade");
    let at = gc_studio::engine::BOX_Y;
    let differ = (0..want.h).flat_map(|y| (0..200).map(move |x| (x, y))).filter(|&(x, y)| pen(x, at + y) != want.at(x, y)).count();
    if differ > 0 {
        r.shot("preview-mismatch");
    }
    assert_eq!(differ, 0, "pixels that differ from the preview");
}
