//! Phase 2 calibration ROM: `calib.s` plus its label screen and hex digit glyphs.
//!
//! It measures the CPU loop rate, vblank rate, Timer1 rates and DMA throughput against
//! the BIOS's RTC seconds and shows raw hex counts, so a photo of real hardware compares
//! directly with the same ROM in the emulator. See `docs/calibration.md`.

use crate::font::{Canvas, MID, SCREEN_W, glyph_columns};

pub const SOURCE: &str = include_str!("calib.s");

/// Where `calib.s` keeps the counts: 4 bytes per row, big-endian.
pub const RESULTS: u16 = 0xF000;

/// Row labels, in the order `calib.s` measures them (row 1 first).
pub const ROWS: [&str; 14] = [
    "CPU LOOPS/S",
    "VBLANKS/4S",
    "T1 SEL0 D=FF /S",
    "T1 SEL1 D=01 /S",
    "T1 SEL1 D=10 /S",
    "DMA ROM 8X8 /S",
    "DMA ROM 32X32",
    "DMA ROM 64X64",
    "DMA ROM 64X64 TRANSP",
    "DMA ROM 160X200",
    "DMA VRAM 160X200",
    "DMA KERNEL 64X64",
    "DMA EXT>VRAM 64X64",
    "DMA VRAM>EXT 64X64",
];

/// The label screen, in VRAM layout. Row r's text is at y = 8r; values go at x = 160.
pub fn background() -> Vec<u8> {
    let mut c = Canvas::default();
    c.text(2, 0, 1, "CALIBRATION V1   HEX");
    c.rect(0, 7, SCREEN_W, 1, MID);
    for (i, label) in ROWS.iter().enumerate() {
        c.text(2, 8 * (i + 1), 1, label);
    }
    c.text(2, 8 * 15, 1, "RTC SECONDS");
    c.rect(0, 8 * 16 + 2, SCREEN_W, 1, MID);
    c.text(2, 8 * 17, 1, "PHOTO THIS SCREEN.");
    c.text(2, 8 * 18, 1, "DONE WHEN SECONDS TICK.");
    c.to_vram()
}

/// Hex digits 0-F as VRAM columns, 16 bytes each (12 used).
pub fn hexfont() -> Vec<u8> {
    "0123456789ABCDEF"
        .chars()
        .flat_map(|c| {
            let mut g = glyph_columns(c).to_vec();
            g.resize(16, 0);
            g
        })
        .collect()
}

/// The finished 256 KiB cart image.
pub fn rom() -> Vec<u8> {
    let (bg, font) = (background(), hexfont());
    let files = |name: &str| match name {
        "background.bin" => Ok(bg.clone()),
        "hexfont.bin" => Ok(font.clone()),
        _ => Err("not found".to_owned()),
    };
    let out = gc_asm::assemble("calib.s", SOURCE, &files).expect("calib.s assembles");
    crate::build::cart(&out).expect("calibration ROM packs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_passes_both_security_checks() {
        let loc = gc_pack::verify(&rom()).unwrap();
        assert_eq!(loc.header.name_str(), "CALIB");
    }

    /// Frames until every row is measured: launch (~950) plus 14 measurements of 1-2 s
    /// (4-5 s for vblank), with margin.
    const FRAMES: u64 = 3600;

    fn run(dma_timing: bool) -> Option<Vec<u32>> {
        let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
        let bios = gc_core::Bios::find_in_dir(&dir).ok()?;
        let mut sys = gc_core::System::new(bios);
        sys.set_dma_timing(dma_timing);
        sys.insert_cart(0, gc_core::Cart::from_bytes(&rom()).unwrap());
        while sys.frame() < FRAMES {
            let f = sys.frame();
            sys.input_mut().stylus = None;
            if (700..730).contains(&f) {
                sys.input_mut().set_stylus_pixel(30, 40);
            }
            sys.run_frame();
        }
        let read = |a: u16| sys.peek(a) as u32;
        Some(
            (0..ROWS.len() as u16)
                .map(|i| {
                    let a = RESULTS + 4 * i;
                    read(a) << 24 | read(a + 1) << 16 | read(a + 2) << 8 | read(a + 3)
                })
                .collect(),
        )
    }

    /// The emulator's own numbers: the timer and vblank rows follow from its clock model
    /// (5 MHz peripheral clock, overflow every TM1D prescaled counts, 59.73 Hz refresh, the
    /// RTC second = 5.5296 M CPU cycles). The rest are printed for docs/calibration.md.
    #[test]
    fn measures_in_emulator() {
        let (instant, timed) = std::thread::scope(|s| {
            let timed = s.spawn(|| run(true));
            (run(false), timed.join().unwrap())
        });
        let (Some(instant), Some(timed)) = (instant, timed) else {
            eprintln!("skipped: no BIOS");
            return;
        };
        for (i, label) in ROWS.iter().enumerate() {
            println!("{label:22} {:>8} {:>8}", instant[i], timed[i]);
        }
        let near = |got: u32, want: f64, tol: f64| (got as f64 - want).abs() <= tol;
        assert!(near(instant[1], 4.0 * 59.73, 2.0), "vblanks/4s {}", instant[1]);
        assert!(near(instant[2], 5e6 / 255.0, 3.0), "T1 sel0 FF {}", instant[2]);
        assert!(near(instant[3], 5e6 / 1024.0, 3.0), "T1 sel1 01 {}", instant[3]);
        assert!(near(instant[4], 5e6 / 1024.0 / 16.0, 2.0), "T1 sel1 10 {}", instant[4]);
        assert!(instant.iter().all(|&n| n > 0), "a row measured nothing: {instant:?}");
        // DMA timing only slows transfers down.
        for i in 5..ROWS.len() {
            assert!(timed[i] <= instant[i], "{}: {} > {}", ROWS[i], timed[i], instant[i]);
        }
    }
}
