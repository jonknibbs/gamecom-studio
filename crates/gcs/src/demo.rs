//! Engine v0 demo (`gcs demo`): the engine in `engine/`, one room, a player and an NPC.
//! The art is drawn here (clean-room) until the phase 4 compiler imports PNGs.

use crate::font::{SCREEN_H, SCREEN_W};

/// Engine and demo sources, embedded so `gcs` works from anywhere.
pub const FILES: &[(&str, &str)] = &[
    ("demo.s", include_str!("../../../engine/demo.s")),
    ("engine.s", include_str!("../../../engine/engine.s")),
    ("ram.s", include_str!("../../../engine/ram.s")),
];

/// Sprite frames in the room's image bank, at these sheet positions (screen terms).
pub const HERO_AT: (usize, usize) = (0, 160);
pub const OLD_MAN_AT: (usize, usize) = (16, 160);

#[rustfmt::skip]
pub const HERO: [&str; 16] = [
    ".....333333.....",
    "....32222223....",
    "....32322323....",
    "....32222223....",
    ".....322223.....",
    "......3333......",
    "....33111133....",
    "...3111111113...",
    "...3131111313...",
    "...3131111313...",
    "....31111113....",
    ".....311113.....",
    ".....33..33.....",
    ".....32..23.....",
    ".....32..23.....",
    "....333..333....",
];

#[rustfmt::skip]
pub const OLD_MAN: [&str; 16] = [
    "......3333......",
    ".....322223.....",
    "....32222223....",
    "....32322323....",
    "....32222223....",
    "....31111113....",
    ".....311113.....",
    "......3113......",
    "....33222233....",
    "...3222222223...",
    "...3232222323...",
    "...3232222323...",
    "....32222223....",
    "....32222223....",
    "....32222223....",
    "....33333333....",
];

/// A 256x256 image bank in screen terms: `px[x][y]`, x = DMA line.
pub struct Sheet(Box<[[u8; 256]; 256]>);

impl Sheet {
    fn new() -> Self {
        Sheet(Box::new([[0; 256]; 256]))
    }

    fn put(&mut self, x: usize, y: usize, art: &[&str]) {
        for (dy, row) in art.iter().enumerate() {
            for (dx, c) in row.bytes().enumerate() {
                self.0[x + dx][y + dy] = if c == b'.' { 0 } else { c - b'0' };
            }
        }
    }

    /// DMA layout: line x is 64 bytes at x*64, four pixels a byte, first pixel high.
    pub fn to_bank(&self) -> Vec<u8> {
        let mut out = vec![0u8; 0x4000];
        for (x, line) in self.0.iter().enumerate() {
            for (y, &v) in line.iter().enumerate() {
                out[x * 64 + y / 4] |= v << (6 - 2 * (y % 4));
            }
        }
        out
    }
}

/// The room background, as pixel values `[x][y]`.
pub fn room() -> Vec<[u8; SCREEN_H]> {
    let mut px = vec![[0u8; SCREEN_H]; SCREEN_W];
    for (x, col) in px.iter_mut().enumerate() {
        for (y, p) in col.iter_mut().enumerate() {
            let wall = !(8..SCREEN_W - 8).contains(&x) || !(8..SCREEN_H - 8).contains(&y);
            let door = x >= SCREEN_W - 8 && (64..96).contains(&y);
            *p = if wall && !door {
                // bricks: mortar lines every 4 rows, joints every 8 columns, offset by row
                if y % 4 == 0 || (x + 4 * (y / 4 % 2)) % 8 == 0 { 3 } else { 2 }
            } else if (60..100).contains(&x) && (100..130).contains(&y) {
                if (x + y) % 2 == 0 { 1 } else { 0 } // a rug
            } else if x % 16 == 0 && y % 16 == 0 {
                1 // floor studs
            } else {
                0
            };
        }
    }
    px
}

/// The room's image bank: background, then the sprite frames.
pub fn room_bank() -> Sheet {
    let mut s = Sheet::new();
    for (x, col) in room().iter().enumerate() {
        s.0[x][..SCREEN_H].copy_from_slice(col);
    }
    s.put(HERO_AT.0, HERO_AT.1, &HERO);
    s.put(OLD_MAN_AT.0, OLD_MAN_AT.1, &OLD_MAN);
    s
}

/// The finished cart image.
pub fn rom() -> Vec<u8> {
    let bank = room_bank().to_bank();
    let files = |name: &str| match FILES.iter().find(|(n, _)| *n == name) {
        Some((_, text)) => Ok(text.as_bytes().to_vec()),
        None if name == "room.bin" => Ok(bank.clone()),
        None => Err("not found".to_owned()),
    };
    let out = gc_asm::assemble("demo.s", FILES[0].1, &files)
        .unwrap_or_else(|e| panic!("demo.s: {}", e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    crate::build::cart(&out).expect("demo ROM packs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_core::button;

    const ACTORS: u16 = 0xE100;
    const ACTOR_SIZE: u16 = 32;

    struct Run {
        sys: gc_core::System,
    }

    impl Run {
        /// Boot the BIOS, launch the demo from the menu and run until it is drawing.
        fn start() -> Option<Run> {
            let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
            let bios = gc_core::Bios::find_in_dir(&dir).ok()?;
            let mut sys = gc_core::System::new(bios);
            sys.insert_cart(0, gc_core::Cart::from_bytes(&rom()).unwrap());
            let mut run = Run { sys };
            run.frames(700, 0);
            run.sys.input_mut().set_stylus_pixel(30, 40);
            run.frames(30, 0);
            run.sys.input_mut().stylus = None;
            run.frames(400, 0);
            Some(run)
        }

        fn frames(&mut self, n: u64, buttons: u16) {
            self.sys.input_mut().buttons = buttons;
            for _ in 0..n {
                self.sys.run_frame();
            }
            self.sys.input_mut().buttons = 0;
        }

        /// Pixel position of actor `i`.
        fn pos(&self, i: u16) -> (usize, usize) {
            let a = ACTORS + i * ACTOR_SIZE;
            (self.sys.peek(a + 2) as usize, self.sys.peek(a + 4) as usize)
        }

        /// The screen must be the room with both actors drawn where RAM says they are.
        fn check_screen(&mut self) {
            self.frames(6, 0); // let both pages catch up
            let mut want = room();
            for (i, art) in [(0, &HERO), (1, &OLD_MAN)] {
                let (x, y) = self.pos(i);
                for (dy, row) in art.iter().enumerate() {
                    for (dx, c) in row.bytes().enumerate() {
                        if c != b'.' {
                            want[x + dx][y + dy] = c - b'0';
                        }
                    }
                }
            }
            let pal = gc_core::system::lcd_palette(self.sys.peek(gc_core::regs::LCDC));
            let fb = self.sys.framebuffer();
            for (x, col) in want.iter().enumerate() {
                for (y, &v) in col.iter().enumerate() {
                    assert_eq!(fb[y * SCREEN_W + x], pal[v as usize], "pixel ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn demo_packs() {
        let loc = gc_pack::verify(&rom()).unwrap();
        assert_eq!(loc.header.name_str(), "DEMO");
    }

    #[test]
    fn draws_the_room_and_actors() {
        let Some(mut run) = Run::start() else { return };
        assert_eq!(run.pos(0), (40, 72));
        assert_eq!(run.pos(1), (140, 56));
        run.check_screen();
    }

    #[test]
    fn the_pad_moves_the_player_at_60_pixels_a_second() {
        let Some(mut run) = Run::start() else { return };
        // 120 frames at 59.73 Hz is 2.01 s: 121 ticks of the 60.3 Hz Timer1 tick.
        run.frames(120, button::RIGHT);
        let (x, y) = run.pos(0);
        assert!((158..=164).contains(&x), "x = {x}");
        assert_eq!(y, 72);
        run.check_screen();
        run.frames(60, button::UP | button::LEFT);
        let (x2, y2) = run.pos(0);
        assert!((58..=62).contains(&(x - x2)) && (10..=14).contains(&y2), "({x2}, {y2})");
        run.check_screen();
        // Held against the edges, the player stays on screen.
        run.frames(400, button::RIGHT | button::DOWN);
        assert_eq!(run.pos(0), (SCREEN_W - 16, SCREEN_H - 16));
        run.check_screen();
        assert_eq!(run.pos(1), (140, 56), "the NPC never moves");
    }
}
