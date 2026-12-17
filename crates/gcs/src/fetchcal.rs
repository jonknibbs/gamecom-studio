//! Fetch-timing ROM: `fetchcal.s` plus its label screen.
//!
//! It times the same small loops run from cart ROM and from ext RAM, and reading data from
//! cart ROM, kernel ROM, ext RAM and on-chip RAM, against the BIOS's RTC seconds, so a photo
//! of a real console shows whether reading cart ROM costs the CPU extra cycles. See
//! `docs/calibration.md`, "Fetch timing".

use crate::font::{Canvas, MID, SCREEN_W};

pub const SOURCE: &str = include_str!("fetchcal.s");

/// Where `fetchcal.s` keeps the counts: 4 bytes per row, big-endian.
pub const RESULTS: u16 = 0xF400;

/// Row labels, in the order `fetchcal.s` measures them (row 1 first).
pub const ROWS: [&str; 14] = [
    "LOOP       CODE CART",
    "16 NOP     CODE CART",
    "16 MOV #N  CODE CART",
    "16 MOVW #N CODE CART",
    "16 RD CART CODE CART",
    "16 RD KERN CODE CART",
    "16 RD XRAM CODE CART",
    "16 RD IRAM CODE CART",
    "LOOP       CODE XRAM",
    "16 NOP     CODE XRAM",
    "16 MOV #N  CODE XRAM",
    "16 MOVW #N CODE XRAM",
    "16 RD CART CODE XRAM",
    "16 RD XRAM CODE XRAM",
];

/// The label screen, in VRAM layout. Row r's text is at y = 8r; values go at x = 160.
pub fn background() -> Vec<u8> {
    let mut c = Canvas::default();
    c.text(2, 0, 1, "FETCH TIMING V1  HEX/S");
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

/// The finished 256 KiB cart image.
pub fn rom() -> Vec<u8> {
    let (bg, font) = (background(), crate::calib::hexfont());
    let files = |name: &str| match name {
        "background.bin" => Ok(bg.clone()),
        "hexfont.bin" => Ok(font.clone()),
        _ => Err("not found".to_owned()),
    };
    let out = gc_asm::assemble("fetchcal.s", SOURCE, &files).expect("fetchcal.s assembles");
    crate::build::cart(&out).expect("fetch-timing ROM packs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_passes_both_security_checks() {
        let loc = gc_pack::verify(&rom()).unwrap();
        assert_eq!(loc.header.name_str(), "FETCH");
    }

    /// Frames after the launch until every row is measured: 14 measurements of 1-2 s, with
    /// margin.
    const FRAMES: u64 = 2100;

    /// Launch (crate::test_boot::launch: the console's BIOS when its dumps are found, else
    /// the open one) and read the results.
    fn run() -> Vec<u32> {
        let mut sys = crate::test_boot::launch(&rom(), |_| {});
        for _ in 0..FRAMES {
            sys.run_frame();
        }
        let read = |a: u16| sys.peek(a) as u32;
        (0..ROWS.len() as u16)
            .map(|i| {
                let a = RESULTS + 4 * i;
                read(a) << 24 | read(a + 1) << 16 | read(a + 2) << 8 | read(a + 3)
            })
            .collect()
    }

    /// The emulator charges nothing for where a byte comes from, so each loop runs at the
    /// same rate from cart ROM and from ext RAM, and every data source reads at the same
    /// rate. The counts are printed for docs/calibration.md.
    #[test]
    fn measures_in_emulator() {
        let c = run();
        for (label, n) in ROWS.iter().zip(&c) {
            println!("{label:22} {n:>8}");
        }
        assert!(c.iter().all(|&n| n > 0), "a row measured nothing: {c:?}");
        // The sample second can start partway through a loop, so allow one iteration.
        let same = |a: usize, b: usize| c[a].abs_diff(c[b]) <= 1;
        for (cart, ram) in [(0, 8), (1, 9), (2, 10), (3, 11), (4, 12), (6, 13)] {
            assert!(same(cart, ram), "{} {} vs {} {}", ROWS[cart], c[cart], ROWS[ram], c[ram]);
        }
        for src in 5..8 {
            assert!(same(4, src), "{} {} vs {} {}", ROWS[4], c[4], ROWS[src], c[src]);
        }
        // Longer bodies run fewer times.
        assert!(c[0] > c[1] && c[1] > c[2] && c[2] > c[3], "{c:?}");
    }
}
