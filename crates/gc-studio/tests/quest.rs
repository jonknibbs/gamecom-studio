//! `examples/quest`, the cards and levels example (phase 11, milestone 5), played through: the
//! title card, the menu, level 1 (paused and resumed), the intermission card, level 2, the
//! ending, and back to the menu, where Continue brings back the saved level. Runs under the console's BIOS when its
//! dumps are found, otherwise the open BIOS (common::launch).

mod common;

use gc_core::{System, button};

struct Game {
    sys: System,
    b: gc_studio::Build,
}

impl Game {
    fn start() -> Game {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quest");
        let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert!(b.warnings.is_empty(), "{:?}", b.warnings);
        let mut sys = common::launch(&b.rom, |_| {});
        // The save is the console's: start with none.
        for _ in 0..60 {
            sys.run_frame();
        }
        Game { sys, b }
    }
    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }
    fn hold(&mut self, buttons: u16, n: u32) {
        self.sys.input_mut().buttons = buttons;
        self.frames(n);
        self.sys.input_mut().buttons = 0;
        self.frames(6);
    }
    fn label(&self, name: &str) -> u16 {
        self.b.label(name).unwrap_or_else(|| panic!("{name}"))
    }
    fn level(&self) -> u8 {
        self.sys.peek(self.label("cur_level") + 1)
    }
    /// The printed text on a row.
    fn row(&self, row: u16) -> String {
        let a = self.label("pt_cells") + row * 33;
        (0..33).map(|i| self.sys.peek(a + i) & 0x7F).map(|c| if c == 0 { ' ' } else { c as char }).collect::<String>().trim().to_owned()
    }
    /// The player's hitbox, top left.
    fn player(&self) -> (i32, i32) {
        (self.sys.peek(0xE102) as i32, self.sys.peek(0xE104) as i32)
    }
    fn scene(&self) -> u16 {
        let a = self.label("cur_scene");
        u16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }
    fn is_in(&self, scene: &str) -> bool {
        self.scene() == self.label(&format!("g_sc_{scene}"))
    }
    fn text_open(&self) -> bool {
        self.sys.peek(self.label("text_open")) != 0
    }
}

#[test]
fn the_quest_plays_from_title_to_ending_and_continues() {
    let mut g = Game::start();
    assert!(g.is_in("sc_title"));
    assert_eq!(g.row(3), "THE GARDEN QUEST");
    let mut blink = std::collections::HashSet::new();
    for _ in 0..60 {
        g.frames(1);
        blink.insert(g.row(10));
    }
    assert!(blink.contains("PRESS A") && blink.contains(""), "PRESS A blinks: {blink:?}");

    // The menu: no save yet, so no Continue.
    g.hold(button::A, 3);
    g.frames(40);
    assert!(g.is_in("sc_menu"));
    assert_eq!((g.row(5), g.row(7)), ("> New game".into(), "Options".into()));

    // New game: level 1, the room, the player where the level says.
    g.hold(button::A, 3);
    g.frames(40);
    assert!(g.is_in("sc_room"));
    assert_eq!(g.level(), 1);
    let start = g.player();

    // Pause: the menu over the room, everything held; Pause again goes on.
    g.hold(button::PAUSE, 3);
    assert_eq!((g.row(4), g.row(6), g.row(8)), ("> Resume".into(), "Restart level".into(), "Quit to title".into()));
    g.hold(button::RIGHT, 30);
    assert_eq!(g.player(), start, "held still");
    g.hold(button::PAUSE, 3);
    assert_eq!(g.row(4), "", "resumed");

    // Through the door on the right: the intermission card, then level 2.
    let mut card = false;
    for _ in 0..400 {
        g.sys.input_mut().buttons = button::RIGHT;
        g.frames(1);
        if g.is_in("sc_card") {
            card = true;
            break;
        }
    }
    g.sys.input_mut().buttons = 0;
    assert!(card, "the door leads to the card (from {start:?} to {:?})", g.player());
    g.frames(30);
    assert_eq!((g.level(), g.row(5)), (1, "LEVEL 2".into()));
    g.frames(150);
    assert!(g.is_in("sc_garden"));
    assert_eq!(g.level(), 2);

    // Up level with the gardener, right into them, and A: they speak, then the game ends.
    for _ in 0..300 {
        let d = 58 - g.player().1;
        if d.abs() <= 1 {
            break;
        }
        g.sys.input_mut().buttons = if d > 0 { button::DOWN } else { button::UP };
        g.frames(1);
    }
    g.hold(button::RIGHT, 150);
    g.hold(button::A, 2);
    assert!(g.text_open(), "the gardener speaks");
    g.hold(button::A, 2);
    g.frames(40);
    assert!(g.is_in("sc_end"), "after the last level, the end");
    assert_eq!((g.level(), g.row(5)), (0, "THE END".into()));

    // A: the title, then the menu, now with Continue, which goes back to level 2.
    g.hold(button::A, 3);
    g.frames(40);
    assert!(g.is_in("sc_title"));
    g.hold(button::A, 3);
    g.frames(40);
    assert_eq!((g.row(5), g.row(7), g.row(9)), ("> New game".into(), "Continue".into(), "Options".into()));
    g.hold(button::DOWN, 3);
    g.hold(button::A, 3);
    g.frames(40);
    assert!(g.is_in("sc_garden"), "Continue: the saved level");
    assert_eq!(g.level(), 2);
}
