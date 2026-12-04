//! The engine (`engine/*.s`), embedded so the compiler works from anywhere, plus the binary
//! assets its sources include. Formats: docs/engine.md.

/// Engine sources every game includes.
pub const SOURCES: &[(&str, &str)] = &[
    ("engine.s", include_str!("../../../engine/engine.s")),
    ("vm.s", include_str!("../../../engine/vm.s")),
    ("save.s", include_str!("../../../engine/save.s")),
    ("sound.s", include_str!("../../../engine/sound.s")),
    ("ram.s", include_str!("../../../engine/ram.s")),
    ("text.s", include_str!("../../../engine/text.s")),
];

/// Binary files the engine sources include: the font and the text box patterns.
pub fn assets() -> Vec<(&'static str, Vec<u8>)> {
    vec![("font.bin", crate::font::engine_font()), ("textbox.bin", textbox())]
}

/// RAM addresses (engine/ram.s).
pub mod ram {
    pub const ACTORS: u16 = 0xE100;
    pub const ACTOR_SIZE: u16 = 32;
    pub const MAX_ACTORS: usize = 16;
    pub const VARS: u16 = 0xE500;
    pub const MAX_VARS: usize = 256;
    pub const FLAGS: u16 = 0xE700;
    pub const MAX_FLAGS: usize = 1024;
    pub const MAX_THREADS: usize = 8;
    pub const STACK_DEPTH: usize = 16;
}

/// The text box (engine/text.s): rows 108-159, all 200 columns (rows 0-51 at the top).
pub const BOX_Y: usize = 108;
pub const BOX_H: usize = 52;
/// Lines and characters per line in the text box.
pub const TEXT_LINES: usize = 3;
pub const TEXT_COLS: usize = 31;
/// With 3 or 4 options a choice shows two a line, the second's cursor at this column.
pub const GRID_COL: usize = 16;

/// Pixel of the empty text box at screen column `x`, row `BOX_Y + r`: a 2-pixel frame
/// inset 2 pixels from the sides and the top, and 2 from the bottom edge.
pub fn textbox_pixel(x: usize, r: usize) -> u8 {
    let frame_rows = (2..BOX_H - 2).contains(&r);
    match x {
        0..=1 | 198..=199 => 0,
        2..=3 | 196..=197 => {
            if frame_rows {
                3
            } else {
                0
            }
        }
        _ => {
            if (2..4).contains(&r) || (BOX_H - 4..BOX_H - 2).contains(&r) {
                3
            } else {
                0
            }
        }
    }
}

/// The engine's box column patterns: blank, edge and inside (13 VRAM bytes each).
pub fn textbox() -> Vec<u8> {
    [0, 2, 10]
        .iter()
        .flat_map(|&x| {
            (0..BOX_H / 4).map(move |b| (0..4).fold(0u8, |acc, k| acc | textbox_pixel(x, 4 * b + k) << (6 - 2 * k)))
        })
        .collect()
}
