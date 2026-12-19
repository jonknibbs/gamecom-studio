//! New game's starters (phase 23, milestone 4) built and played in the emulator: each starts
//! where it should, its player moves (or, point-and-click, its taps answer), and the screen
//! is saved to the temp folder (`gcs-starter-<name>.png`) for looking at.

use gc_editor::play::{BiosChoice, Console};
use gc_editor::starter::{STARTERS, Starter, new_game};

fn boot(s: Starter) -> (gc_studio::Build, Console) {
    let (_, name, _) = STARTERS.iter().find(|(x, ..)| *x == s).unwrap();
    let p = new_game(name, s);
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{name}: {:?}", f.errors));
    let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    frames(&mut c, 0, 60);
    (b, c)
}

fn frames(c: &mut Console, buttons: u16, n: u32) {
    c.sys.input_mut().buttons = buttons;
    for _ in 0..n {
        c.frame();
    }
    c.sys.input_mut().buttons = 0;
}

fn shot(c: &Console, name: &str) {
    let _ = std::fs::write(std::env::temp_dir().join(format!("gcs-starter-{name}.png")), c.screenshot());
}

/// The player's hitbox x and y (the low bytes).
fn at(c: &Console) -> (u8, u8) {
    (c.sys.peek(0xE102), c.sys.peek(0xE104))
}

#[test]
fn top_down_walks_from_the_middle_of_the_field() {
    let (_, mut c) = boot(Starter::TopDown);
    shot(&c, "top-down");
    assert_eq!(at(&c), (95, 122), "origin 100, 128: hitbox 5 left, 6 up");
    frames(&mut c, gc_core::button::LEFT, 20);
    assert!(at(&c).0 < 95, "walked left: {:?}", at(&c));
}

#[test]
fn platformer_lands_and_jumps() {
    let (_, mut c) = boot(Starter::Platformer);
    shot(&c, "platformer");
    let (_, y) = at(&c);
    assert_eq!(y, 82, "standing on the ledge (feet at 88)");
    frames(&mut c, gc_core::button::A, 10);
    assert!(at(&c).1 < y, "jumped: {:?}", at(&c));
}

#[test]
fn shmup_flies_and_fires() {
    let (_, mut c) = boot(Starter::Shmup);
    let before = c.sys.framebuffer_rgba();
    frames(&mut c, gc_core::button::A, 8);
    shot(&c, "shmup");
    assert_ne!(before, c.sys.framebuffer_rgba(), "a laser on its way");
    let (_, y0) = at(&c);
    frames(&mut c, gc_core::button::UP, 20);
    assert_ne!(at(&c).1, y0, "flew up");
}

#[test]
fn point_and_click_answers_a_tap() {
    let (b, mut c) = boot(Starter::PointClick);
    shot(&c, "point-and-click");
    let open = b.label("text_open").unwrap();
    assert_eq!(c.sys.peek(open), 0);
    // The villager, at 152, 104: touch cell (9, 5) is over its head.
    c.sys.input_mut().stylus = Some((9, 5));
    frames(&mut c, 0, 4);
    c.sys.input_mut().stylus = None;
    frames(&mut c, 0, 10);
    shot(&c, "point-and-click-talk");
    assert_ne!(c.sys.peek(open), 0, "the villager talks");
}
