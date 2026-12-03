//! Images: PNG decoding, conversion to the four pens, and image bank sheets.
//!
//! Pen 0 is the lightest. A source with at most 4 opaque colours maps each colour to a
//! pen exactly (by `colourOrder`, or by brightness); anything else is quantised by
//! luminance, optionally dithered. Transparent pixels (alpha below half) become pen 0,
//! which sprites draw as transparent.

/// An RGBA image.
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// Import settings (`imageImport` in the schemas).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Import {
    pub dither: Dither,
    /// -100 to 100.
    pub brightness: i32,
    /// -100 to 100.
    pub contrast: i32,
    /// colour_order[i] becomes pen i.
    pub colour_order: Vec<[u8; 3]>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Dither {
    #[default]
    None,
    Ordered,
    Diffusion,
}

/// A pen image, `px[y * w + x]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pens {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Pens {
    pub fn new(w: usize, h: usize) -> Self {
        Pens { w, h, px: vec![0; w * h] }
    }

    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }

    /// The rectangle at x, y, w, h (which must lie inside).
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Pens {
        let mut out = Pens::new(w, h);
        for row in 0..h {
            out.px[row * w..(row + 1) * w].copy_from_slice(&self.px[(y + row) * self.w + x..][..w]);
        }
        out
    }

    /// The smallest rectangle holding every pixel that isn't pen 0, as x, y, w, h; None if
    /// there is none.
    pub fn bounds(&self) -> Option<(usize, usize, usize, usize)> {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.at(x, y) != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        (x0 != usize::MAX).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
    }
}

pub fn decode_png(data: &[u8]) -> Result<Rgba, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("not a PNG I can read: {e}"))?;
    let size = reader.output_buffer_size().ok_or("image too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("bad PNG data: {e}"))?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w > 4096 || h > 4096 {
        return Err(format!("{w}x{h} is too large"));
    }
    let buf = &buf[..info.buffer_size()];
    let px: Vec<[u8; 4]> = match info.color_type {
        png::ColorType::Rgba => buf.as_chunks::<4>().0.to_vec(),
        png::ColorType::Rgb => buf.as_chunks::<3>().0.iter().map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed PNG was not expanded".into()),
    };
    Ok(Rgba { w, h, px })
}

/// Encode pens as a greyscale PNG with alpha (pen 0 transparent if `transparent`).
pub fn encode_png(p: &Pens, transparent: bool) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, p.w as u32, p.h as u32);
        enc.set_color(png::ColorType::GrayscaleAlpha);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("PNG header");
        let data: Vec<u8> = p
            .px
            .iter()
            .flat_map(|&v| [GREYS[v as usize], if transparent && v == 0 { 0 } else { 255 }])
            .collect();
        w.write_image_data(&data).expect("PNG data");
    }
    out
}

/// Encode an RGBA image as a PNG.
pub fn encode_rgba(img: &Rgba) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.w as u32, img.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("PNG header");
        w.write_image_data(img.px.as_flattened()).expect("PNG data");
    }
    out
}

/// The grey each pen is drawn as in exported images.
pub const GREYS: [u8; 4] = [255, 170, 85, 0];

fn luma(c: [u8; 4]) -> f64 {
    0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Convert an image to pens.
pub fn to_pens(img: &Rgba, import: &Import) -> Result<Pens, String> {
    let opaque = |c: &[u8; 4]| c[3] >= 128;
    let mut colours: Vec<[u8; 3]> = Vec::new();
    for c in img.px.iter().filter(|c| opaque(c)) {
        let rgb = [c[0], c[1], c[2]];
        if !colours.contains(&rgb) {
            colours.push(rgb);
            if colours.len() > 4 {
                break;
            }
        }
    }
    let mut out = Pens::new(img.w, img.h);
    if !import.colour_order.is_empty() {
        for (i, c) in img.px.iter().enumerate() {
            if opaque(c) {
                let rgb = [c[0], c[1], c[2]];
                let pen = import
                    .colour_order
                    .iter()
                    .position(|&o| o == rgb)
                    .ok_or_else(|| format!("colour {} is not in colourOrder", hex(rgb)))?;
                out.px[i] = pen as u8;
            }
        }
        return Ok(out);
    }
    if colours.len() <= 4 {
        let map = exact_map(&colours);
        for (i, c) in img.px.iter().enumerate() {
            if opaque(c) {
                let rgb = [c[0], c[1], c[2]];
                out.px[i] = map[colours.iter().position(|&o| o == rgb).unwrap()];
            }
        }
        return Ok(out);
    }
    quantise(img, import, &mut out);
    Ok(out)
}

/// Pens for up to 4 colours: each takes the pen nearest its brightness, unless two would
/// share one; then they are ranked from light to dark.
fn exact_map(colours: &[[u8; 3]]) -> Vec<u8> {
    let lum: Vec<f64> = colours.iter().map(|c| luma([c[0], c[1], c[2], 255])).collect();
    let nearest: Vec<u8> = lum.iter().map(|&l| (3.0 - l / 85.0).round().clamp(0.0, 3.0) as u8).collect();
    let distinct = nearest.iter().enumerate().all(|(i, p)| !nearest[..i].contains(p));
    if distinct {
        return nearest;
    }
    let mut order: Vec<usize> = (0..colours.len()).collect();
    order.sort_by(|&a, &b| lum[b].total_cmp(&lum[a]));
    let spread: &[u8] = match colours.len() {
        2 => &[0, 3],
        3 => &[0, 2, 3],
        _ => &[0, 1, 2, 3],
    };
    let mut map = vec![0; colours.len()];
    for (rank, &i) in order.iter().enumerate() {
        map[i] = spread[rank];
    }
    map
}

const BAYER4: [[f64; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];

/// Luminance to pens, with brightness, contrast and dithering. Transparent pixels stay 0.
fn quantise(img: &Rgba, import: &Import, out: &mut Pens) {
    let b = import.brightness as f64 * 2.55;
    let k = ((100 + import.contrast) as f64 / 100.0).powi(2);
    // Darkness from 0 (white) to 3 (black), as a float.
    let mut level: Vec<f64> =
        img.px.iter().map(|&c| (3.0 - ((luma(c) + b - 128.0) * k + 128.0).clamp(0.0, 255.0) / 85.0).clamp(0.0, 3.0)).collect();
    for y in 0..img.h {
        for x in 0..img.w {
            let i = y * img.w + x;
            if img.px[i][3] < 128 {
                continue;
            }
            let v = level[i];
            let pen = match import.dither {
                Dither::None => v.round(),
                Dither::Ordered => (v + (BAYER4[y % 4][x % 4] + 0.5) / 16.0 - 0.5).round(),
                Dither::Diffusion => {
                    let p = v.round().clamp(0.0, 3.0);
                    let e = v - p;
                    let mut spread = |dx: isize, dy: usize, f: f64| {
                        let (nx, ny) = (x as isize + dx, y + dy);
                        if nx >= 0 && (nx as usize) < img.w && ny < img.h {
                            level[ny * img.w + nx as usize] += e * f;
                        }
                    };
                    spread(1, 0, 7.0 / 16.0);
                    spread(-1, 1, 3.0 / 16.0);
                    spread(0, 1, 5.0 / 16.0);
                    spread(1, 1, 1.0 / 16.0);
                    p
                }
            };
            out.px[i] = pen.clamp(0.0, 3.0) as u8;
        }
    }
}

/// A 256x256 image bank: `px[x][y]` in screen terms, where x is the DMA line.
#[derive(Clone)]
pub struct Sheet(pub Box<[[u8; 256]; 256]>);

impl Default for Sheet {
    fn default() -> Self {
        Sheet(Box::new([[0; 256]; 256]))
    }
}

impl Sheet {
    pub fn put(&mut self, x: usize, y: usize, p: &Pens) {
        for row in 0..p.h {
            for col in 0..p.w {
                self.0[x + col][y + row] = p.at(col, row);
            }
        }
    }

    /// DMA layout: line x is 64 bytes at x * 64, four pixels a byte, first pixel high.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Rgba {
        Rgba { w, h, px: (0..w * h).map(|i| f(i % w, i / w)).collect() }
    }

    #[test]
    fn png_round_trip() {
        let mut p = Pens::new(5, 3);
        for (i, v) in p.px.iter_mut().enumerate() {
            *v = (i % 4) as u8;
        }
        let img = decode_png(&encode_png(&p, true)).unwrap();
        assert_eq!(img.px[0][3], 0, "pen 0 transparent");
        assert_eq!(to_pens(&img, &Import::default()).unwrap(), p);
        let img = decode_png(&encode_png(&p, false)).unwrap();
        assert_eq!(to_pens(&img, &Import::default()).unwrap(), p);
    }

    #[test]
    fn few_colours_map_exactly() {
        // Black and white: the nearest pens, 3 and 0.
        let img = rgba(2, 1, |x, _| if x == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        assert_eq!(to_pens(&img, &Import::default()).unwrap().px, [3, 0]);
        // Two dark colours both nearest pen 3: ranked, the lighter one gets 0.
        let img = rgba(2, 1, |x, _| if x == 0 { [0, 0, 0, 255] } else { [20, 20, 20, 255] });
        assert_eq!(to_pens(&img, &Import::default()).unwrap().px, [3, 0]);
        // colourOrder decides.
        let import = Import { colour_order: vec![[0, 0, 0], [255, 0, 0]], ..Default::default() };
        let img = rgba(2, 1, |x, _| if x == 0 { [0, 0, 0, 255] } else { [255, 0, 0, 255] });
        assert_eq!(to_pens(&img, &import).unwrap().px, [0, 1]);
        let img = rgba(1, 1, |_, _| [1, 2, 3, 255]);
        assert!(to_pens(&img, &import).unwrap_err().contains("#010203"));
    }

    #[test]
    fn many_colours_quantise_and_dither() {
        let ramp = rgba(256, 4, |x, _| [x as u8, x as u8, x as u8, 255]);
        let plain = to_pens(&ramp, &Import::default()).unwrap();
        assert_eq!((plain.at(0, 0), plain.at(255, 0), plain.at(128, 0)), (3, 0, 1));
        for dither in [Dither::Ordered, Dither::Diffusion] {
            let d = to_pens(&ramp, &Import { dither, ..Default::default() }).unwrap();
            // Mid-grey between pens 1 and 2 comes out as a mix of both.
            let mix: Vec<u8> = (0..4).flat_map(|y| (124..132).map(move |x| (x, y))).map(|(x, y)| d.at(x, y)).collect();
            assert!(mix.contains(&1) && mix.contains(&2), "{dither:?}: {mix:?}");
        }
        let bright = to_pens(&ramp, &Import { brightness: 50, ..Default::default() }).unwrap();
        assert_eq!(bright.at(128, 0), 0);
        let transparent = rgba(5, 1, |x, _| [x as u8 * 50, 0, 0, if x == 2 { 0 } else { 255 }]);
        assert_eq!(to_pens(&transparent, &Import::default()).unwrap().at(2, 0), 0);
    }

    #[test]
    fn bounds_and_crop() {
        let mut p = Pens::new(6, 5);
        p.px[2 * 6 + 1] = 2;
        p.px[3 * 6 + 4] = 1;
        assert_eq!(p.bounds(), Some((1, 2, 4, 2)));
        assert_eq!(p.crop(1, 2, 4, 2).px, [2, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(Pens::new(3, 3).bounds(), None);
    }
}
