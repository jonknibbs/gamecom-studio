//! A 5x7 font and a screen canvas for the studio's built-in ROMs (hello, calibration).
//! The glyphs are drawn here (clean-room).

pub const SCREEN_W: usize = 200;
pub const SCREEN_H: usize = 160;
/// One VRAM page's worth of screen: 200 columns of 40 bytes.
pub const SCREEN_BYTES: usize = SCREEN_W * SCREEN_H / 4;

/// Pixel values (2 bits). With every LCDC palette, 0 is the lightest pen and 3 the darkest.
pub const PAPER: u8 = 0;
pub const MID: u8 = 2;
pub const INK: u8 = 3;

#[rustfmt::skip]
const FONT: &[(char, [&str; 7])] = &[
    (' ', [".....", ".....", ".....", ".....", ".....", ".....", "....."]),
    ('!', ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."]),
    ('(', ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."]),
    (')', [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."]),
    ('+', [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."]),
    (',', [".....", ".....", ".....", ".....", ".##..", "..#..", ".#..."]),
    ('-', [".....", ".....", ".....", "#####", ".....", ".....", "....."]),
    ('.', [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."]),
    ('/', ["....#", "....#", "...#.", "..#..", ".#...", "#....", "#...."]),
    ('0', [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."]),
    ('1', ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."]),
    ('2', [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"]),
    ('3', ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."]),
    ('4', ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."]),
    ('5', ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."]),
    ('6', ["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."]),
    ('7', ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."]),
    ('8', [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."]),
    ('9', [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."]),
    (':', [".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."]),
    ('=', [".....", ".....", "#####", ".....", "#####", ".....", "....."]),
    ('>', [".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#..."]),
    ('?', [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."]),
    ('A', [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('B', ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."]),
    ('C', [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."]),
    ('D', ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."]),
    ('E', ["#####", "#....", "#....", "####.", "#....", "#....", "#####"]),
    ('F', ["#####", "#....", "#....", "####.", "#....", "#....", "#...."]),
    ('G', [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"]),
    ('H', ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('I', [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."]),
    ('J', ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."]),
    ('K', ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"]),
    ('L', ["#....", "#....", "#....", "#....", "#....", "#....", "#####"]),
    ('M', ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"]),
    ('N', ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"]),
    ('O', [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('P', ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]),
    ('Q', [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"]),
    ('R', ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"]),
    ('S', [".####", "#....", "#....", ".###.", "....#", "....#", "####."]),
    ('T', ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    ('U', ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('V', ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."]),
    ('W', ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#."]),
    ('X', ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"]),
    ('Y', ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."]),
    ('Z', ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"]),
];

/// The 7 rows of a glyph, `#` = ink.
pub fn glyph(ch: char) -> &'static [&'static str; 7] {
    &FONT
        .iter()
        .find(|(c, _)| *c == ch)
        .unwrap_or_else(|| panic!("no glyph for {ch:?}"))
        .1
}

/// Glyph advance at scale 1: 5 pixels plus a 1-pixel gap.
pub const ADVANCE: usize = 6;

/// A 200x160 screen of 2-bit pixel values.
pub struct Canvas(Box<[[u8; SCREEN_W]; SCREEN_H]>);

impl Default for Canvas {
    fn default() -> Self {
        Canvas(Box::new([[PAPER; SCREEN_W]; SCREEN_H]))
    }
}

impl Canvas {
    pub fn rect(&mut self, x0: usize, y0: usize, w: usize, h: usize, v: u8) {
        for row in &mut self.0[y0..y0 + h] {
            row[x0..x0 + w].fill(v);
        }
    }

    /// Text with its top-left corner at (x, y), each font pixel a `scale` x `scale` block.
    pub fn text(&mut self, x: usize, y: usize, scale: usize, s: &str) {
        for (i, ch) in s.chars().enumerate() {
            for (gy, line) in glyph(ch).iter().enumerate() {
                for (gx, px) in line.bytes().enumerate() {
                    if px == b'#' {
                        let x = x + (i * ADVANCE + gx) * scale;
                        self.rect(x, y + gy * scale, scale, scale, INK);
                    }
                }
            }
        }
    }

    /// Text centred horizontally.
    pub fn text_centred(&mut self, y: usize, scale: usize, s: &str) {
        let width = (s.chars().count() * ADVANCE - 1) * scale;
        self.text((SCREEN_W - width) / 2, y, scale, s);
    }

    /// VRAM layout: column x is 40 bytes at x*40, four pixels per byte, top pixel in the high bits.
    pub fn to_vram(&self) -> Vec<u8> {
        let mut out = vec![0u8; SCREEN_BYTES];
        for (y, row) in self.0.iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                out[x * 40 + y / 4] |= v << (6 - 2 * (y % 4));
            }
        }
        out
    }
}

/// A glyph as VRAM columns for code to copy: 6 columns (the last one blank) of 8 pixels,
/// 2 bytes each, top pixel in the high bits of the first byte.
pub fn glyph_columns(ch: char) -> [u8; 12] {
    let g = glyph(ch);
    let mut out = [0u8; 12];
    for col in 0..5 {
        for (row, line) in g.iter().enumerate() {
            if line.as_bytes()[col] == b'#' {
                out[col * 2 + row / 4] |= INK << (6 - 2 * (row % 4));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_are_5x7() {
        for (c, rows) in FONT {
            assert!(rows.iter().all(|r| r.len() == 5 && r.bytes().all(|b| b == b'.' || b == b'#')), "{c:?}");
        }
    }

    #[test]
    fn glyph_columns_match_the_canvas() {
        let mut c = Canvas::default();
        c.text(0, 0, 1, "7");
        let vram = c.to_vram();
        let cols = glyph_columns('7');
        for col in 0..6 {
            assert_eq!(&vram[col * 40..col * 40 + 2], &cols[col * 2..col * 2 + 2]);
        }
    }
}
