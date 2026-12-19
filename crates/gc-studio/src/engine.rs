//! The engine (`engine/*.s`), embedded so the compiler works from anywhere, plus the binary
//! assets its sources include. Formats: docs/engine.md.

/// Engine sources every game includes.
pub const SOURCES: &[(&str, &str)] = &[
    ("engine.s", include_str!("../../../engine/engine.s")),
    ("vm.s", include_str!("../../../engine/vm.s")),
    ("save.s", include_str!("../../../engine/save.s")),
    ("menu.s", include_str!("../../../engine/menu.s")),
    ("sound.s", include_str!("../../../engine/sound.s")),
    ("ram.s", include_str!("../../../engine/ram.s")),
    ("text.s", include_str!("../../../engine/text.s")),
    ("motion.s", include_str!("../../../engine/motion.s")),
];

/// Binary files the engine sources include: the font and the text box patterns.
pub fn assets() -> Vec<(&'static str, Vec<u8>)> {
    vec![("font.bin", crate::font::engine_font()), ("textbox.bin", textbox())]
}

/// RAM addresses (engine/ram.s).
pub mod ram {
    pub const ACTORS: u16 = 0xE100;
    pub const ACTOR_SIZE: u16 = 32;
    /// An actor's 4 variables (words) in its record.
    pub const A_VARS: u16 = 24;
    pub const MAX_ACTORS: usize = 16;
    pub const VARS: u16 = 0xE500;
    pub const MAX_VARS: usize = 256;
    pub const FLAGS: u16 = 0xE700;
    pub const MAX_FLAGS: usize = 1024;
    pub const MAX_THREADS: usize = 8;
    /// A thread's record: its size, its owner (actor index, $FF the scene) and its bank.
    pub const THREAD_SIZE: u16 = 42;
    pub const T_OWNER: u16 = 1;
    pub const T_BANK: u16 = 40;
    pub const STACK_DEPTH: usize = 16;
    /// Objects (docs/engine.md, Objects): the most a world has, and a place's bytes.
    pub const OBJ_MAX: usize = 64;
    pub const OBJ_SIZE: u16 = 4;
    /// An object's room when it is out of the world.
    pub const OB_GONE: u8 = 0xFE;
}

/// The text box (engine/text.s): rows 108-159, all 200 columns (rows 0-51 at the top).
pub const BOX_Y: usize = 108;
pub const BOX_H: usize = 52;
/// Lines and characters per line in the text box.
pub const TEXT_LINES: usize = 3;
pub const TEXT_COLS: usize = 31;
/// With 3 or 4 options a choice shows two a line, the second's cursor at this column.
pub const GRID_COL: usize = 16;
/// Printed text (text.print, engine/text.s PRINT): columns 6 pixels apart and rows 12 apart,
/// over the whole screen.
pub const PT_COLS: usize = 33;
pub const PT_ROWS: usize = 13;
pub const PT_COL_W: usize = 6;
pub const PT_ROW_H: usize = 12;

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

/// Where the text box's first character is drawn, in the box (engine/text.s, TEXT_X and
/// TEXT_Y - BOX_Y), and the rows from one line to the next.
pub const TEXT_X: usize = 8;
pub const TEXT_TOP: usize = 8;
pub const LINE_H: usize = 12;

/// Printed text (`text.print`) as the engine draws it: its first cell column and a strip of
/// `PT_COL_W` pixels a character by 8 rows, ink pen 3 on pen 0. A value (`{$id}`) shows as 0,
/// and centred text (`column` None) is placed as the engine places it, `(PT_COLS - len) / 2`.
/// The error is the compiler's when the text isn't one line the font has.
pub fn printed(text: &str, column: Option<usize>) -> Result<(usize, crate::image::Pens), String> {
    let (bytes, _) = crate::script::layout_width(text, 1, usize::MAX)?;
    let n = bytes.len().min(PT_COLS);
    let col = column.unwrap_or((PT_COLS - n) / 2).min(PT_COLS);
    let n = n.min(PT_COLS - col);
    let w = (n * PT_COL_W).max(1);
    let mut p = crate::image::Pens::new(w, 8);
    for (i, &b) in bytes.iter().take(n).enumerate() {
        let ch = if b == 1 { '0' } else { crate::font::engine_char(b as char) };
        for (gy, row) in crate::font::glyph(ch).iter().enumerate() {
            for (gx, px) in row.bytes().enumerate() {
                if px == b'#' {
                    p.px[gy * w + i * PT_COL_W + gx] = 3;
                }
            }
        }
    }
    Ok((col, p))
}

/// A page of text as the engine draws it in the text box: 200 x `BOX_H` pens, laid out by
/// `script::layout` (its error if the page doesn't fit), lowercase drawn as capitals. A value
/// (`{$id}`) shows as 0. The editor shows this under what an actor says.
pub fn textbox_page(text: &str) -> Result<crate::image::Pens, String> {
    let (bytes, _) = crate::script::layout(text, TEXT_LINES)?;
    let mut p = crate::image::Pens::new(200, BOX_H);
    for r in 0..BOX_H {
        for x in 0..200 {
            p.px[r * 200 + x] = textbox_pixel(x, r);
        }
    }
    for (line, l) in bytes.split(|&b| b == b'\n').enumerate() {
        let chars = l.iter().map(|&b| if b == 1 { '0' } else { crate::font::engine_char(b as char) });
        for (col, ch) in chars.enumerate() {
            for (gy, row) in crate::font::glyph(ch).iter().enumerate() {
                for (gx, px) in row.bytes().enumerate() {
                    if px == b'#' {
                        p.px[(TEXT_TOP + line * LINE_H + gy) * 200 + TEXT_X + col * crate::font::ADVANCE + gx] = crate::font::INK;
                    }
                }
            }
        }
    }
    Ok(p)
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
