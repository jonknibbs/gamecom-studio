//! `examples/adventure`, the six-room adventure (phase 16, milestone 7), played through: the
//! potion picked up at home, the guard who won't let anyone by, the gem found in the forest
//! and traded with the villager for her key, the key opening the dungeon's chest (the star
//! inside), the potion helping the guard, and the star set above the castle's throne, which
//! ends the game. Then the stylus: the bag opened with a tap on the player, things picked up
//! and people talked to with a tap. Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_core::{System, button};

struct Game {
    sys: System,
    b: gc_studio::Build,
}

/// The objects, in project.json's order.
const POTION: u8 = 0;
const GEM: u8 = 1;
const KEY: u8 = 2;
const STAR: u8 = 3;

impl Game {
    fn start() -> Game {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/adventure");
        let b = gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert!(b.warnings.is_empty(), "every puzzle can be solved: {:?}", b.warnings);
        let mut sys = common::launch(&b.rom, |_| {});
        for _ in 0..60 {
            sys.run_frame();
        }
        let g = Game { sys, b };
        assert!(g.is_in("sc_home"));
        g
    }
    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }
    fn press(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        self.frames(3);
        self.sys.input_mut().buttons = 0;
        self.frames(20);
    }
    /// The stylus on touch cell `col`, `row` for a few frames, then lifted.
    fn tap(&mut self, col: u8, row: u8) {
        self.sys.input_mut().stylus = Some((col, row));
        self.frames(4);
        self.sys.input_mut().stylus = None;
        self.frames(20);
    }
    fn label(&self, name: &str) -> u16 {
        self.b.label(name).unwrap_or_else(|| panic!("{name}"))
    }
    fn byte(&self, name: &str) -> u8 {
        self.sys.peek(self.label(name))
    }
    /// The player's hitbox, top left.
    fn player(&self) -> (i32, i32) {
        (self.sys.peek(0xE102) as i32, self.sys.peek(0xE104) as i32)
    }
    fn is_in(&self, scene: &str) -> bool {
        let a = self.label("cur_scene");
        u16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)]) == self.label(&format!("g_sc_{scene}"))
    }
    fn shot(&self, name: &str) {
        let path = std::env::temp_dir().join(format!("gcs-adventure-{name}.png"));
        std::fs::write(path, gc_host::png::encode_rgba(200, 160, &self.sys.framebuffer_rgba())).unwrap();
    }
    fn text_open(&self) -> bool {
        self.byte("text_open") != 0
    }
    fn carried(&self) -> Vec<u8> {
        let list = self.label("inv_list");
        (0..self.byte("inv_n") as u16).map(|i| self.sys.peek(list + i)).collect()
    }
    /// Close the text box, page by page.
    fn read(&mut self) {
        for _ in 0..4 {
            if !self.text_open() {
                return;
            }
            self.press(button::A);
        }
        assert!(!self.text_open(), "the text box closes");
    }
    /// Hold `dir` until the player's hitbox reaches (or passes: a tick can move it 2 pixels)
    /// `to` on that axis, or it is stopped.
    fn walk(&mut self, dir: u16, to: i32) {
        let axis = |g: &Game| if dir & (button::LEFT | button::RIGHT) != 0 { g.player().0 } else { g.player().1 };
        let back = dir & (button::LEFT | button::UP) != 0;
        let (mut last, mut still) = (axis(self), 0);
        while (if back { axis(self) > to } else { axis(self) < to }) && still < 8 {
            self.sys.input_mut().buttons = dir;
            self.frames(1);
            let now = axis(self);
            still = if now == last { still + 1 } else { 0 };
            last = now;
        }
        self.sys.input_mut().buttons = 0;
        self.frames(4);
    }
    fn walk_x(&mut self, x: i32) {
        let dir = if x < self.player().0 { button::LEFT } else { button::RIGHT };
        self.walk(dir, x);
        assert!((self.player().0 - x).abs() <= 1, "walking {} to {x}: at {:?}", if dir == button::LEFT { "left" } else { "right" }, self.player());
    }
    fn walk_y(&mut self, y: i32) {
        let dir = if y < self.player().1 { button::UP } else { button::DOWN };
        self.walk(dir, y);
        assert!((self.player().1 - y).abs() <= 1, "walking {} to {y}: at {:?}", if dir == button::UP { "up" } else { "down" }, self.player());
    }
    /// Hold `dir` until the scene is `scene`, then let it fade in.
    fn leave(&mut self, dir: u16, scene: &str) {
        for _ in 0..300 {
            if self.is_in(scene) {
                break;
            }
            self.sys.input_mut().buttons = dir;
            self.frames(1);
        }
        self.sys.input_mut().buttons = 0;
        assert!(self.is_in(scene), "on to {scene}, from {:?}", self.player());
        self.frames(40);
    }
    /// Face `dir` without moving into what's there (a step that the solid thing stops).
    fn face(&mut self, dir: u16) {
        self.sys.input_mut().buttons = dir;
        self.frames(1);
        self.sys.input_mut().buttons = 0;
        self.frames(4);
    }
    /// B: the bag; the `n`th thing carried picked, and used where the player stands.
    fn use_nth(&mut self, n: usize) {
        self.press(button::B);
        assert_ne!(self.byte("menu_open"), 0, "B opens the bag");
        for _ in 0..n {
            self.press(button::DOWN);
        }
        self.press(button::A);
    }
}

#[test]
fn the_adventure_plays_through_with_buttons() {
    let mut g = Game::start();

    // Home: grandpa's hint, then the potion by the bed, picked up with A facing it.
    g.walk_x(147);
    g.walk_y(90);
    g.face(button::RIGHT);
    g.press(button::A);
    assert!(g.text_open(), "grandpa talks");
    g.read();
    g.walk_x(33);
    g.walk_y(126);
    g.face(button::LEFT);
    g.press(button::A);
    assert_eq!(g.carried(), [POTION], "the potion picked up");

    // Out of the door, into the village. The guard stands in the way north.
    g.walk_x(91);
    g.leave(button::DOWN, "sc_village");
    assert_eq!(g.player().0, 39, "outside the door");
    g.walk_x(103);
    g.walk(button::UP, 0);
    assert!(g.player().1 > 56, "the guard is in the way: {:?}", g.player());
    g.press(button::A);
    assert!(g.text_open(), "the guard talks");
    g.read();

    // South to the forest, where the gem is.
    g.walk_y(70);
    g.walk_x(74);
    g.leave(button::DOWN, "sc_forest");
    g.walk_y(104);
    g.walk_x(99);
    g.face(button::DOWN);
    g.press(button::A);
    assert_eq!(g.carried(), [POTION, GEM], "the gem picked up");

    // Back to the village, and east to the fields: the gem for the villager's key.
    g.walk_x(83);
    g.leave(button::UP, "sc_village");
    g.walk_x(74);
    g.walk_y(86);
    g.leave(button::RIGHT, "sc_fields");
    g.walk_x(105);
    g.walk_y(114);
    g.face(button::RIGHT);
    g.use_nth(1);
    assert!(g.text_open(), "the villager thanks you");
    g.read();
    assert_eq!(g.carried(), [POTION, KEY], "the gem swapped for the key");

    // East to the dungeon: the key opens the chest, and the star is inside.
    g.walk_y(86);
    g.leave(button::RIGHT, "sc_dungeon");
    g.walk_x(95);
    g.walk_y(121);
    g.face(button::DOWN);
    g.use_nth(1);
    g.read();
    g.shot("dungeon");
    assert_eq!(g.carried(), [POTION, STAR], "the key used up, the star carried");

    // Back to the village: the potion for the guard, who steps aside.
    g.walk_y(78);
    g.leave(button::LEFT, "sc_fields");
    g.leave(button::LEFT, "sc_village");
    g.walk_x(103);
    g.walk(button::UP, 0);
    g.use_nth(0);
    g.read();
    g.frames(60);
    assert_eq!(g.carried(), [STAR]);

    // North to the castle (round the well's corner), and the star above the throne: the end.
    g.walk_x(106);
    g.leave(button::UP, "sc_castle");
    g.walk_y(50);
    g.shot("castle");
    g.use_nth(0);
    g.read();
    g.frames(60);
    g.shot("end");
    assert!(g.is_in("sc_end"), "the star back: the end");
    assert_eq!(g.carried(), [], "the star was taken as it was used, though its script changed scene");
}

#[test]
fn the_stylus_plays_it_too() {
    let mut g = Game::start();
    // Home: walk up to the potion, then a tap on it picks it up.
    g.walk_x(33);
    g.walk_y(126);
    g.face(button::LEFT);
    let cell = |(x, y): (i32, i32)| ((x / 15) as u8, (y / 16) as u8);
    g.tap(cell((27, 131)).0, cell((27, 131)).1);
    eprintln!("tap_res {} player {:?}", g.byte("tap_res"), g.player());
    assert_eq!(g.carried(), [POTION], "a tap on the potion in reach picks it up");

    // A tap on the player: the bag; A takes the potion in hand.
    let me = g.player();
    g.tap(cell((me.0 + 5, me.1 + 3)).0, cell((me.0 + 5, me.1 + 3)).1);
    assert_ne!(g.byte("menu_open"), 0, "the bag");
    g.press(button::A);
    assert_eq!(g.byte("inv_used"), POTION, "the potion in hand");
    // A tap on grandpa across the room: too far to use it on him; the hand empties.
    g.walk_x(147);
    g.walk_y(90);
    g.tap(cell((164, 92)).0, cell((164, 92)).1);
    assert!(g.text_open(), "grandpa, in reach: the potion doesn't help him");
    g.read();
    assert_eq!(g.carried(), [POTION]);
    // With nothing in hand, a tap on him: he talks.
    g.tap(cell((164, 92)).0, cell((164, 92)).1);
    assert!(g.text_open(), "grandpa talks");
    g.read();
}
