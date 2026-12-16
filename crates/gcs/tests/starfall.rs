//! The assembly guide's example game (`examples/asm/starfall`, `docs/assembly.md`):
//! assembled with gc-asm, packed like `gcs asm` does, then played under the console's BIOS
//! when its dumps are found, otherwise the open BIOS (boot::launch). A bot catches stars,
//! the score counts in BCD, the stars speed up,
//! misses cost lives with a noise, the best score is saved to battery RAM and comes back
//! after a power cycle, and the touch screen steers the basket. Every frame checked is
//! compared pixel for pixel with the sprites RAM says were drawn on the shown page.

#[path = "../../gc-studio/tests/boot/mod.rs"]
mod boot;

use std::collections::HashMap;
use std::path::PathBuf;

use gc_core::bus::button;

const BATTERY: std::ops::Range<u16> = 0xFC60..0xFEE0;
const PROGRAM_ID: [u8; 2] = [0x53, 0x46];
/// File offset of the image bank (cart bank $24).
const SHEET: usize = (0x24 - 0x20) * 0x2000;
const OBJ_SIZE: u16 = 12;
const PLAYFIELD_H: usize = 140;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/asm/starfall")
}

struct Built {
    rom: Vec<u8>,
    sym: HashMap<String, u16>,
}

fn build() -> Built {
    let src = std::fs::read_to_string(dir().join("starfall.s")).unwrap();
    let load = |name: &str| std::fs::read(dir().join(name)).map_err(|e| e.to_string());
    let out = gc_asm::assemble("starfall.s", &src, &load).unwrap_or_else(|e| panic!("{e:?}"));
    let rom = gcs::build::cart(&out).unwrap();
    let sym = out.symbols.iter().map(|(n, s)| (n.clone(), s.value as u16)).collect();
    Built { rom, sym }
}

#[test]
fn assembles_and_passes_both_security_checks() {
    let b = build();
    let loc = gc_pack::verify(&b.rom).unwrap();
    assert_eq!(loc.header.name_str(), "STARFALL");
    assert_eq!(loc.header.program_id, 0x5346);
    assert_eq!((loc.header.entry_bank, loc.header.entry_addr), (0x20, 0x4020));
    assert_eq!(b.rom.len(), 256 * 1024);
}

struct Console {
    sys: gc_core::System,
    b: Built,
}

impl Console {
    /// Power on with `battery` in the battery RAM and launch the game (boot::launch).
    fn start(battery: &[u8]) -> Console {
        let b = build();
        let sys = boot::launch(&b.rom, |sys| {
            for (a, &v) in BATTERY.zip(battery) {
                sys.poke(a, v);
            }
        });
        let mut c = Console { sys, b };
        c.frames(400, 0);
        c
    }

    fn frames(&mut self, n: u32, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        for _ in 0..n {
            self.sys.run_frame();
        }
        self.sys.input_mut().buttons = 0;
    }

    fn press(&mut self, buttons: u16) {
        self.frames(2, buttons);
        self.frames(2, 0);
    }

    fn addr(&self, name: &str) -> u16 {
        *self.b.sym.get(name).unwrap_or_else(|| panic!("no symbol {name}"))
    }

    fn byte(&self, name: &str) -> u8 {
        self.sys.peek(self.addr(name))
    }

    fn word(&self, name: &str) -> u16 {
        let a = self.addr(name);
        u16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    /// Field `off` of object `i` (0: the basket, 1-3: the stars).
    fn obj(&self, i: u16, off: u16) -> u8 {
        self.sys.peek(self.addr("objects") + i * OBJ_SIZE + off)
    }

    fn basket_x(&self) -> u8 {
        self.obj(0, 1)
    }

    fn battery(&self) -> Vec<u8> {
        BATTERY.map(|a| self.sys.peek(a)).collect()
    }

    /// The playfield on the LCD must be blank except for the sprites RAM says were drawn on
    /// the page being shown (no trails), and the rule above the HUD must be drawn.
    fn check_screen(&self) {
        let lcdc = self.sys.peek(gc_core::regs::LCDC);
        let page = u16::from(lcdc >> 6 & 1);
        let pal = gc_core::system::lcd_palette(lcdc);
        let mut want = vec![0u8; 200 * PLAYFIELD_H];
        for i in 0..4 {
            let r = 4 + 4 * page;
            let (x, y, w, h) = (self.obj(i, r), self.obj(i, r + 1), self.obj(i, r + 2), self.obj(i, r + 3));
            if w == 0 {
                continue;
            }
            let line0 = if w == 8 { 0 } else { 8 }; // the star or the basket
            for dx in 0..w as usize {
                for dy in 0..h as usize {
                    let byte = self.b.rom[SHEET + (line0 + dx) * 64 + dy / 4];
                    let pen = byte >> (6 - 2 * (dy % 4)) & 3;
                    if pen != 0 {
                        want[(y as usize + dy) * 200 + x as usize + dx] = pen;
                    }
                }
            }
        }
        let fb = self.sys.framebuffer();
        for y in 0..PLAYFIELD_H {
            for x in 0..200 {
                assert_eq!(fb[y * 200 + x], pal[want[y * 200 + x] as usize], "pixel ({x},{y})");
            }
        }
        assert!((0..200).all(|x| fb[142 * 200 + x] == pal[3]), "the rule above the HUD");
    }

    /// Steer the basket under the lowest falling star for one frame.
    fn bot_frame(&mut self) {
        let lowest = (1..4).filter(|&i| self.obj(i, 0) != 0).max_by_key(|&i| self.obj(i, 2));
        let buttons = match lowest {
            Some(i) => {
                let star = i32::from(self.obj(i, 1)) + 4;
                let basket = i32::from(self.basket_x()) + 12;
                match star - basket {
                    d if d > 2 => button::RIGHT,
                    d if d < -2 => button::LEFT,
                    _ => 0,
                }
            }
            None => 0,
        };
        self.frames(1, buttons);
    }
}

const ST_TITLE: u8 = 0;
const ST_PLAY: u8 = 1;
const ST_OVER: u8 = 2;
const SGC: u16 = 0x40;

#[test]
fn plays_saves_and_loads_the_best_score() {
    let mut c = Console::start(&[]);
    assert_eq!(c.byte("state"), ST_TITLE);
    assert_eq!(c.basket_x(), 88);
    c.check_screen();

    c.press(button::A);
    assert_eq!(c.byte("state"), ST_PLAY);
    assert_eq!((c.word("score"), c.byte("lives"), c.byte("speed")), (0, 3, 1));

    // The bot plays until it has 12: BCD carries into the tens and the stars speed up.
    let mut beeps = 0;
    let mut last = c.word("score");
    for _ in 0..20_000 {
        c.bot_frame();
        let score = c.word("score");
        if score != last {
            assert_eq!(c.sys.peek(SGC) & 0x81, 0x81, "a catch beeps on channel 0");
            beeps += 1;
            last = score;
            c.check_screen();
        }
        if score == 0x0012 {
            break;
        }
    }
    assert_eq!(c.word("score"), 0x0012, "BCD: twelve is $0012");
    assert_eq!(beeps, 12);
    assert_eq!(c.byte("speed"), 2);
    assert_ne!(c.byte("lives"), 0, "the bot is still playing");

    // Standing still at the left edge, the stars are missed: noise, then game over.
    let mut lives = c.byte("lives");
    for _ in 0..3000 {
        c.frames(1, 0);
        let now = c.byte("lives");
        if now != lives {
            assert_eq!(now, lives - 1);
            assert_ne!(c.sys.peek(SGC) & 0x04, 0, "a miss plays noise on channel 2");
            lives = now;
        }
        if c.byte("state") == ST_OVER {
            break;
        }
    }
    assert_eq!(c.byte("state"), ST_OVER);
    assert!(c.word("score") >= 0x0012);
    let score = c.word("score");
    assert_eq!(c.word("best"), score);
    c.frames(120, 0);
    c.check_screen();
    assert_eq!(c.sys.peek(SGC), 0, "the chip is off when nothing plays");

    // The BIOS's store and its signature (E000-F3FF, docs/assembly.md, RAM) are as the BIOS
    // left them after a game: empty and signed under the console's BIOS, zeros under the
    // open BIOS, which keeps none. A game in that RAM would break them, and the BIOS would
    // clear battery RAM at the next power-on.
    let store: Vec<u8> = (0xE000..0xF400).map(|a| c.sys.peek(a)).collect();
    let (head, sig) = (&store[..4], &store[0x13FC..]);
    assert!(
        (head == [0xF0, 0, 0, 0xFF] && sig == [0xAA; 4]) || (head == [0; 4] && sig == [0; 4]),
        "the BIOS's store: {head:02X?} .. {sig:02X?}"
    );
    assert!(store[4..0x13FC].iter().all(|&v| v == 0), "the BIOS's store holds data");

    // The record: the id, the BIOS's byte, then ours: 'S', the best score, the checksum.
    let battery = c.battery();
    let rec = battery.chunks(64).find(|r| r[..2] == PROGRAM_ID).expect("a record for our id");
    let [hi, lo] = score.to_be_bytes();
    assert_eq!(&rec[3..6], &[b'S', hi, lo]);
    assert_eq!(rec[6], (b'S'.wrapping_add(hi).wrapping_add(lo)) ^ 0xA5);

    // A new game that doesn't beat it leaves it alone; a power cycle brings it back.
    c.press(button::A);
    assert_eq!((c.byte("state"), c.word("score"), c.word("best")), (ST_PLAY, 0, score));
    let again = Console::start(&battery);
    assert_eq!(again.word("best"), score);
    again.check_screen();

    // A corrupt record reads as no save.
    let mut bad = battery.clone();
    let at = bad.chunks(64).position(|r| r[..2] == PROGRAM_ID).unwrap() * 64;
    bad[at + 4] ^= 1;
    let c = Console::start(&bad);
    assert_eq!(c.word("best"), 0);
}

#[test]
fn the_d_pad_and_the_stylus_move_the_basket() {
    let mut c = Console::start(&[]);
    let target = |col: u8| (i32::from(col) * 15 - 5).clamp(0, 176) as u8;

    c.sys.input_mut().set_stylus_pixel(100, 60);
    c.frames(3, 0);
    c.sys.input_mut().stylus = None;
    c.frames(3, 0);
    assert_eq!(c.byte("state"), ST_PLAY, "a tap starts a game");
    let lives = c.addr("lives");
    c.sys.poke(lives, 9); // so missed stars can't end the game during the test

    // The D-pad: 2 pixels a tick, held at both edges.
    c.frames(60, button::LEFT);
    assert_eq!(c.basket_x(), 0);
    c.frames(20, button::RIGHT);
    assert!((38..=42).contains(&c.basket_x()), "x {}", c.basket_x());
    c.frames(80, button::RIGHT);
    assert_eq!(c.basket_x(), 176);
    c.check_screen();
    c.sys.poke(lives, 9);

    c.sys.input_mut().set_stylus_pixel(190, 60);
    c.frames(60, 0);
    assert_eq!(c.byte("touch_col"), 12);
    assert_eq!(c.basket_x(), target(12));
    c.sys.input_mut().set_stylus_pixel(40, 100);
    c.frames(90, 0);
    c.sys.input_mut().stylus = None;
    assert_eq!(c.byte("touch_col"), 2);
    assert_eq!(c.basket_x(), target(2));
    c.frames(5, 0);
    assert_eq!(c.basket_x(), target(2), "it stays when the stylus lifts");
    c.check_screen();
}
