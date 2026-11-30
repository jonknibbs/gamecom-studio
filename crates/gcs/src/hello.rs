//! Phase 0 "hello" ROM: `hello.s` plus a full-screen image drawn here, assembled by gc-asm
//! and packed by gc-pack.
//!
//! On the BIOS's run message the code copies the 200x160 image (8000 bytes, in VRAM's
//! column-major layout) from ROM into both VRAM pages, so it shows whichever page the LCD
//! is on, then spins forever. It touches no BIOS state and no LCD registers. The font is
//! drawn here for this ROM (clean-room).

pub const SOURCE: &str = include_str!("hello.s");

pub const SCREEN_W: usize = 200;
pub const SCREEN_H: usize = 160;
/// One VRAM page's worth of screen: 200 columns of 40 bytes.
pub const SCREEN_BYTES: usize = SCREEN_W * SCREEN_H / 4;

/// Pixel values (2 bits). With every LCDC palette, 0 is the lightest pen and 3 the darkest.
const PAPER: u8 = 0;
const INK: u8 = 3;
const MID: u8 = 2;

/// 5x7 glyphs, drawn for this ROM.
#[rustfmt::skip]
const FONT: &[(char, [&str; 7])] = &[
    (' ', [".....", ".....", ".....", ".....", ".....", ".....", "....."]),
    ('!', ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."]),
    ('.', [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."]),
    ('A', [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('C', [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."]),
    ('D', ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."]),
    ('E', ["#####", "#....", "#....", "####.", "#....", "#....", "#####"]),
    ('G', [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"]),
    ('H', ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('I', [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."]),
    ('L', ["#....", "#....", "#....", "#....", "#....", "#....", "#####"]),
    ('M', ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"]),
    ('O', [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('S', [".####", "#....", "#....", ".###.", "....#", "....#", "####."]),
    ('T', ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    ('U', ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
];

struct Canvas([[u8; SCREEN_W]; SCREEN_H]);

impl Canvas {
    fn rect(&mut self, x0: usize, y0: usize, w: usize, h: usize, v: u8) {
        for row in &mut self.0[y0..y0 + h] {
            row[x0..x0 + w].fill(v);
        }
    }

    /// Text centred horizontally, each font pixel drawn as a `scale` x `scale` block.
    fn text(&mut self, y: usize, scale: usize, s: &str) {
        let advance = 6 * scale;
        let width = s.chars().count() * advance - scale;
        let x0 = (SCREEN_W - width) / 2;
        for (i, ch) in s.chars().enumerate() {
            let glyph = FONT
                .iter()
                .find(|(c, _)| *c == ch)
                .unwrap_or_else(|| panic!("no glyph for {ch:?}"))
                .1;
            for (gy, line) in glyph.iter().enumerate() {
                for (gx, px) in line.bytes().enumerate() {
                    if px == b'#' {
                        self.rect(x0 + i * advance + gx * scale, y + gy * scale, scale, scale, INK);
                    }
                }
            }
        }
    }

    /// VRAM layout: column x is 40 bytes at x*40, four pixels per byte, top pixel in the high bits.
    fn to_vram(&self) -> Vec<u8> {
        let mut out = vec![0u8; SCREEN_BYTES];
        for (y, row) in self.0.iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                out[x * 40 + y / 4] |= v << (6 - 2 * (y % 4));
            }
        }
        out
    }
}

/// The screen image in VRAM layout.
pub fn screen() -> Vec<u8> {
    let mut c = Canvas([[PAPER; SCREEN_W]; SCREEN_H]);
    // A two-pixel frame, inset four pixels.
    c.rect(4, 4, SCREEN_W - 8, 2, MID);
    c.rect(4, SCREEN_H - 6, SCREEN_W - 8, 2, MID);
    c.rect(4, 4, 2, SCREEN_H - 8, MID);
    c.rect(SCREEN_W - 6, 4, 2, SCREEN_H - 8, MID);
    c.text(40, 5, "HELLO!");
    c.text(100, 2, "GAME.COM STUDIO");
    c.to_vram()
}

/// The finished 256 KiB cart image.
pub fn rom() -> Vec<u8> {
    let screen = screen();
    let files = |name: &str| match name {
        "screen.bin" => Ok(screen.clone()),
        _ => Err("not found".to_owned()),
    };
    let out = gc_asm::assemble("hello.s", SOURCE, &files).expect("hello.s assembles");
    crate::build::cart(&out).expect("hello ROM packs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_core::cpu::{decode, disasm};

    /// The phase 0 code as first assembled by hand, checked against gc-core's decoder.
    #[rustfmt::skip]
    const HAND_ASSEMBLED: [u8; 29] = [
        0x50, 0x00, 0x02,       // 4020  cmp r2, #$00
        0xDE, 0x17,             // 4023  br nz, $403C
        0x78, 0x40, 0x60,       // 4025  movw rr0, #$4060
        0x7A, 0xA0, 0x00,       // 4028  movw rr2, #$A000
        0x7C, 0xC0, 0x00,       // 402B  movw rr4, #$C000
        0x38, 0x70,             // 402E  mov r6, (rr0)+
        0x39, 0x72,             // 4030  mov (rr2)+, r6
        0x39, 0x74,             // 4032  mov (rr4)+, r6
        0x68, 0x00, 0x5F, 0xA0, // 4034  cmpw rr0, #$5FA0
        0xDE, 0xF4,             // 4038  br nz, $402E
        0xD8, 0xFE,             // 403A  br $403A
        0xF8,                   // 403C  ret
    ];

    /// The source assembles to the hand-assembled bytes, which decode as intended.
    #[test]
    fn source_matches_hand_assembly() {
        let rom = rom();
        assert_eq!(&rom[0x20..0x20 + HAND_ASSEMBLED.len()], &HAND_ASSEMBLED);
        let fetch = |a: u16| rom[(a - 0x4000) as usize];
        let mut pc = 0x4020;
        let mut lines = Vec::new();
        while pc < 0x4020 + HAND_ASSEMBLED.len() as u16 {
            let i = decode(pc, fetch);
            lines.push(disasm(&i));
            pc = i.next_addr();
        }
        assert_eq!(
            lines,
            [
                "cmp r2, #$00",
                "br nz, $403C",
                "movw rr0, #$4060",
                "movw rr2, #$A000",
                "movw rr4, #$C000",
                "mov r6, (rr0)+",
                "mov (rr2)+, r6",
                "mov (rr4)+, r6",
                "cmpw rr0, #$5FA0",
                "br nz, $402E",
                "br $403A",
                "ret",
            ]
        );
    }

    #[test]
    fn rom_passes_both_security_checks() {
        let rom = rom();
        let loc = gc_pack::verify(&rom).unwrap();
        assert_eq!(loc.header.name_str(), "HELLO");
        assert_eq!((loc.header.entry_bank, loc.header.entry_addr), (0x20, 0x4020));
        assert_eq!(&rom[0x60..0x60 + SCREEN_BYTES], &screen()[..]);
        // Byte for byte the ROM that was packed by hand in phase 0.
        assert_eq!(gc_core::crc32::crc32(&rom), 0xAEC9_FDDA);
    }

    /// Boot the real BIOS, tap the cartridge icon, and check the screen shows our image.
    #[test]
    fn boots_in_emulator() {
        let Some(dir) = gc_core::bios::default_rom_dir().filter(|d| d.is_dir()) else {
            eprintln!("skipped: no ROM dir");
            return;
        };
        let Ok(bios) = gc_core::Bios::find_in_dir(&dir) else {
            eprintln!("skipped: no BIOS");
            return;
        };
        let mut sys = gc_core::System::new(bios);
        sys.insert_cart(0, gc_core::Cart::from_bytes(&rom()).unwrap());
        for frame in 0..1200 {
            sys.input_mut().stylus = None;
            if (700..730).contains(&frame) {
                sys.input_mut().set_stylus_pixel(30, 40);
            }
            sys.run_frame();
        }
        let pal = gc_core::system::lcd_palette(sys.peek(gc_core::regs::LCDC));
        let image = screen();
        let fb = sys.framebuffer();
        for x in 0..SCREEN_W {
            for y in 0..SCREEN_H {
                let v = (image[x * 40 + y / 4] >> (6 - 2 * (y % 4))) & 3;
                assert_eq!(fb[y * SCREEN_W + x], pal[v as usize], "pixel ({x},{y})");
            }
        }
    }
}
