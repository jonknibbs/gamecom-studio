//! Phase 0 "hello" ROM: hand-assembled code plus a full-screen image, packed by `gc-pack`.
//!
//! The BIOS maps the entry bank (`20`, file offset 0 of a 256 KiB image) at MMU2 and calls
//! `4020` (see [`CODE`] for the message protocol). On the run message the code copies a 200x160 screen image (8000 bytes, in VRAM's column-major
//! layout) from ROM into both VRAM pages, so it shows whichever page the LCD is on, then
//! spins forever. It touches no BIOS state and no LCD registers. The font is drawn here
//! for this ROM (clean-room).

use gc_pack::{ChipSize, Header, Icon, flags};

pub const SCREEN_W: usize = 200;
pub const SCREEN_H: usize = 160;
/// One VRAM page's worth of screen: 200 columns of 40 bytes.
pub const SCREEN_BYTES: usize = SCREEN_W * SCREEN_H / 4;

/// CPU address of the entry point and of the screen image (both in the MMU2 window).
pub const ENTRY: u16 = 0x4020;
pub const IMAGE: u16 = 0x4060;
const IMAGE_END: u16 = IMAGE + SCREEN_BYTES as u16; // 5FA0, still inside 4000-5FFF

/// The program, assembled by hand. Registers: rr0 = source, rr2 / rr4 = the two pages.
/// Word-register fields index `B2W = [rr0, rr8, rr2, rr10, rr4, rr12, rr6, rr14]`.
///
/// The BIOS calls `4020` like a built-in app, with a message in r2: 3 (init) once at boot
/// and again at launch, then 0 (run) from the shell loop once the launch animation is over.
/// Every message except 0 must return, or the BIOS hangs.
#[rustfmt::skip]
pub const CODE: [u8; 29] = [
    0x50, 0x00, 0x02,       // 4020  cmp r2, #$00          ; message 0 = run
    0xDE, 0x17,             // 4023  br nz, $403C          ; anything else: return
    0x78, 0x40, 0x60,       // 4025  movw rr0, #$4060      ; screen image in ROM
    0x7A, 0xA0, 0x00,       // 4028  movw rr2, #$A000      ; VRAM page 0
    0x7C, 0xC0, 0x00,       // 402B  movw rr4, #$C000      ; VRAM page 1
    0x38, 0x70,             // 402E  mov r6, (rr0)+
    0x39, 0x72,             // 4030  mov (rr2)+, r6
    0x39, 0x74,             // 4032  mov (rr4)+, r6
    0x68, 0x00, 0x5F, 0xA0, // 4034  cmpw rr0, #$5FA0      ; end of image
    0xDE, 0xF4,             // 4038  br nz, $402E
    0xD8, 0xFE,             // 403A  br $403A              ; done: spin
    0xF8,                   // 403C  ret
];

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

pub fn header() -> Header {
    Header {
        unknown0: 0,
        entry_bank: 0x20,
        entry_addr: ENTRY,
        flags: flags::SLOT1 | flags::SLOT2,
        icon: Icon::None,
        name: *b"HELLO    ",
        // 0 = no save data.
        program_id: 0,
        checksum: 0, // set by pack
    }
}

/// The finished 256 KiB cart image.
pub fn rom() -> Vec<u8> {
    let image_at = (IMAGE - ENTRY) as usize;
    let mut body = vec![gc_pack::FILL; image_at];
    body[..CODE.len()].copy_from_slice(&CODE);
    body.extend(screen());
    debug_assert_eq!(ENTRY as usize + body.len(), IMAGE_END as usize);
    gc_pack::pack(&header(), &body, ChipSize::K256).expect("hello ROM packs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_core::cpu::{decode, disasm};

    /// The hand-assembled bytes decode to the intended program (gc-core is the oracle).
    #[test]
    fn code_disassembles_as_intended() {
        let rom = rom();
        let fetch = |a: u16| rom[(a - 0x4000) as usize];
        let mut pc = ENTRY;
        let mut lines = Vec::new();
        while pc < ENTRY + CODE.len() as u16 {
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
        assert_eq!(pc, ENTRY + CODE.len() as u16);
    }

    #[test]
    fn rom_passes_both_security_checks() {
        let rom = rom();
        let loc = gc_pack::verify(&rom).unwrap();
        assert_eq!(loc.header.name_str(), "HELLO");
        assert_eq!(&rom[0x20..0x20 + CODE.len()], &CODE);
        assert_eq!(&rom[0x60..0x60 + SCREEN_BYTES], &screen()[..]);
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
