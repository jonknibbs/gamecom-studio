//! Images: PNG decoding, conversion to the four pens, and image bank sheets.
//!
//! Pen 0 is the lightest. A source with at most 4 opaque colours maps each colour to a
//! pen exactly (by `colourOrder`, or by brightness); anything else is quantised by
//! luminance, optionally dithered. Transparent pixels (alpha below half) become pen 0,
//! which sprites draw as transparent (or the `fill` pen).
//!
//! Before that, a picture can be cropped and scaled (`crop`, `size`), and the luminance
//! adjusted (brightness, contrast, gamma, invert, sharpen) and cut into the four shades at
//! chosen `levels`. The editor's import window shows this same conversion.

/// An RGBA image.
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// Import settings (`imageImport` in the schemas).
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub dither: Dither,
    /// 0 to 100: how strongly dithering mixes shades.
    pub dither_strength: i32,
    /// -100 to 100.
    pub brightness: i32,
    /// -100 to 100.
    pub contrast: i32,
    /// Percent: 100 changes nothing, more lightens the middle tones.
    pub gamma: i32,
    pub invert: bool,
    /// 0 to 100.
    pub sharpen: i32,
    /// The lightness (0-255) where shades 3|2, 2|1 and 1|0 meet, ascending. None: evenly.
    pub levels: Option<[u8; 3]>,
    /// colour_order[i] becomes pen i.
    pub colour_order: Vec<[u8; 3]>,
    /// The part of the picture used: x, y, w, h in its pixels. It may reach past the
    /// picture's edges; what is outside becomes `fill`.
    pub crop: Option<(i32, i32, usize, usize)>,
    /// The size it is scaled to (else the crop's size).
    pub size: Option<(usize, usize)>,
    /// Scale by picking the nearest pixel (pixel art) rather than averaging (photos).
    pub nearest: bool,
    /// The pen for see-through pixels and anything outside the picture.
    pub fill: u8,
}

impl Default for Import {
    fn default() -> Self {
        Import {
            dither: Dither::None,
            dither_strength: 100,
            brightness: 0,
            contrast: 0,
            gamma: 100,
            invert: false,
            sharpen: 0,
            levels: None,
            colour_order: vec![],
            crop: None,
            size: None,
            nearest: false,
            fill: 0,
        }
    }
}

impl Import {
    /// Whether the picture is cropped or scaled.
    pub fn reframes(&self) -> bool {
        self.crop.is_some() || self.size.is_some()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Dither {
    #[default]
    None,
    Ordered,
    Diffusion,
    /// Atkinson's diffusion: spreads only part of the error, so lighter and with more contrast.
    Atkinson,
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

/// The largest picture read, each way.
pub const MAX_PICTURE: usize = 4096;

/// A PNG or JPEG picture (by its first bytes), at most `MAX_PICTURE` each way.
pub fn decode_image(data: &[u8]) -> Result<Rgba, String> {
    decode_image_max(data, MAX_PICTURE)
}

/// A PNG or JPEG picture, at most `max` pixels each way.
pub fn decode_image_max(data: &[u8], max: usize) -> Result<Rgba, String> {
    if data.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(data, max)
    } else {
        decode_png_max(data, max)
    }
}

/// Whether a file name is one of the pictures `decode_image` reads.
pub fn is_picture(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".png") || n.ends_with(".jpg") || n.ends_with(".jpeg")
}

fn decode_jpeg(data: &[u8], max: usize) -> Result<Rgba, String> {
    use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA).set_max_width(max).set_max_height(max);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(std::io::Cursor::new(data), opts);
    let buf = dec.decode().map_err(|e| format!("not a JPEG I can read: {e:?}"))?;
    let info = dec.info().ok_or("bad JPEG data")?;
    let (w, h) = (info.width as usize, info.height as usize);
    if buf.len() != w * h * 4 {
        return Err("bad JPEG data".into());
    }
    Ok(Rgba { w, h, px: buf.as_chunks::<4>().0.to_vec() })
}

pub fn decode_png(data: &[u8]) -> Result<Rgba, String> {
    decode_png_max(data, MAX_PICTURE)
}

fn decode_png_max(data: &[u8], max: usize) -> Result<Rgba, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("not a PNG I can read: {e}"))?;
    let size = reader.output_buffer_size().ok_or("image too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("bad PNG data: {e}"))?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w > max || h > max {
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

/// Convert an image to pens: cropped and scaled (`reframe`), then `convert`ed.
pub fn to_pens(img: &Rgba, import: &Import) -> Result<Pens, String> {
    if import.reframes() {
        convert(&reframe(img, import), import)
    } else {
        convert(img, import)
    }
}

/// The size `reframe` gives.
pub fn reframed_size(w: usize, h: usize, import: &Import) -> (usize, usize) {
    let (_, _, cw, ch) = import.crop.unwrap_or((0, 0, w, h));
    import.size.unwrap_or((cw, ch))
}

/// The picture cropped and scaled as the import settings say: averaging the pixels each
/// output pixel covers, or picking the nearest. Outside the picture is see-through.
pub fn reframe(img: &Rgba, import: &Import) -> Rgba {
    let (cx, cy, cw, ch) = import.crop.unwrap_or((0, 0, img.w, img.h));
    let (w, h) = reframed_size(img.w, img.h, import);
    let (w, h) = (w.max(1), h.max(1));
    let (cw, ch) = (cw.max(1), ch.max(1));
    let at = |x: i64, y: i64| -> [u8; 4] {
        if x < 0 || y < 0 || x >= img.w as i64 || y >= img.h as i64 { [0; 4] } else { img.px[y as usize * img.w + x as usize] }
    };
    let mut px = Vec::with_capacity(w * h);
    for oy in 0..h {
        // The source rows this output row covers, [y0, y1).
        let y0 = cy as i64 + (oy * ch / h) as i64;
        let y1 = (cy as i64 + ((oy + 1) * ch).div_ceil(h) as i64).max(y0 + 1);
        for ox in 0..w {
            let x0 = cx as i64 + (ox * cw / w) as i64;
            let x1 = (cx as i64 + ((ox + 1) * cw).div_ceil(w) as i64).max(x0 + 1);
            if import.nearest {
                let sx = cx as i64 + ((2 * ox + 1) * cw / (2 * w)) as i64;
                let sy = cy as i64 + ((2 * oy + 1) * ch / (2 * h)) as i64;
                px.push(at(sx, sy));
                continue;
            }
            // Colours weighted by alpha, so see-through pixels don't darken the edges.
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for y in y0..y1 {
                for x in x0..x1 {
                    let c = at(x, y);
                    let ca = c[3] as u64;
                    r += c[0] as u64 * ca;
                    g += c[1] as u64 * ca;
                    b += c[2] as u64 * ca;
                    a += ca;
                    n += 1;
                }
            }
            px.push(match a {
                0 => [0; 4],
                a => [(r / a) as u8, (g / a) as u8, (b / a) as u8, (a / n) as u8],
            });
        }
    }
    Rgba { w, h, px }
}

/// Convert an image to pens as it is (no cropping or scaling).
pub fn convert(img: &Rgba, import: &Import) -> Result<Pens, String> {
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
    out.px.fill(import.fill & 3);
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

/// Each pixel's lightness (0 black to 255 white) after brightness, contrast, gamma, invert
/// and sharpen: what `levels` cuts into shades.
pub fn lightness(img: &Rgba, import: &Import) -> Vec<f64> {
    let b = import.brightness as f64 * 2.55;
    let k = ((100 + import.contrast) as f64 / 100.0).powi(2);
    let g = 100.0 / import.gamma.max(1) as f64;
    let mut l: Vec<f64> = img
        .px
        .iter()
        .map(|&c| {
            let v = ((luma(c) + b - 128.0) * k + 128.0).clamp(0.0, 255.0);
            let v = 255.0 * (v / 255.0).powf(g);
            if import.invert { 255.0 - v } else { v }
        })
        .collect();
    if import.sharpen > 0 && img.w > 2 && img.h > 2 {
        // Unsharp mask: push each pixel away from the average of it and its 8 neighbours.
        let amount = import.sharpen as f64 / 100.0 * 2.0;
        let src = l.clone();
        for y in 1..img.h - 1 {
            for x in 1..img.w - 1 {
                let mut sum = 0.0;
                for dy in 0..3 {
                    sum += src[(y + dy - 1) * img.w + x - 1..][..3].iter().sum::<f64>();
                }
                let i = y * img.w + x;
                l[i] = (src[i] + amount * (src[i] - sum / 9.0)).clamp(0.0, 255.0);
            }
        }
    }
    l
}

/// How many opaque pixels have each lightness (`lightness`, rounded).
pub fn histogram(img: &Rgba, import: &Import) -> [u32; 256] {
    let mut out = [0; 256];
    for (c, l) in img.px.iter().zip(lightness(img, import)) {
        if c[3] >= 128 {
            out[l.round().clamp(0.0, 255.0) as usize] += 1;
        }
    }
    out
}

/// Levels that give each shade about a quarter of the picture.
pub fn auto_levels(hist: &[u32; 256]) -> [u8; 3] {
    let total: u64 = hist.iter().map(|&n| n as u64).sum();
    if total == 0 {
        return [43, 128, 213];
    }
    let mut out = [0u8; 3];
    let mut seen = 0u64;
    let mut q = 0;
    for (v, &n) in hist.iter().enumerate() {
        seen += n as u64;
        while q < 3 && seen * 4 >= total * (q as u64 + 1) {
            out[q] = v as u8;
            q += 1;
        }
    }
    // Inside 1-254, so black and white stay the darkest and lightest shades, and apart, so
    // every shade can appear.
    out[0] = out[0].clamp(1, 252);
    out[1] = out[1].clamp(out[0] + 1, 253);
    out[2] = out[2].clamp(out[1] + 1, 254);
    out
}

/// Darkness from 0 (white) to 3 (black), as a float: a straight line through the levels,
/// where each meets the middle of two shades. With no levels it is 3 - lightness / 85.
fn darkness(l: f64, levels: Option<[u8; 3]>) -> f64 {
    let Some([a, b, c]) = levels else { return (3.0 - l / 85.0).clamp(0.0, 3.0) };
    let knots = [(0.0, 3.0), (a as f64, 2.5), (b as f64, 1.5), (c as f64, 0.5), (255.0, 0.0)];
    for w in knots.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if l <= x1 {
            return if x1 > x0 { y0 + (y1 - y0) * (l - x0) / (x1 - x0) } else { y1 };
        }
    }
    0.0
}

/// Luminance to pens, with the adjustments, levels and dithering. Transparent pixels get
/// the fill pen.
fn quantise(img: &Rgba, import: &Import, out: &mut Pens) {
    let mut level: Vec<f64> = lightness(img, import).into_iter().map(|l| darkness(l, import.levels)).collect();
    let s = import.dither_strength.clamp(0, 100) as f64 / 100.0;
    for y in 0..img.h {
        for x in 0..img.w {
            let i = y * img.w + x;
            if img.px[i][3] < 128 {
                continue;
            }
            let v = level[i];
            let pen = match import.dither {
                Dither::None => v.round(),
                Dither::Ordered => (v + s * ((BAYER4[y % 4][x % 4] + 0.5) / 16.0 - 0.5)).round(),
                Dither::Atkinson => {
                    let p = v.round().clamp(0.0, 3.0);
                    let e = (v - p) * s / 8.0;
                    for (dx, dy) in [(1isize, 0usize), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)] {
                        let (nx, ny) = (x as isize + dx, y + dy);
                        if nx >= 0 && (nx as usize) < img.w && ny < img.h {
                            level[ny * img.w + nx as usize] += e;
                        }
                    }
                    p
                }
                Dither::Diffusion => {
                    let p = v.round().clamp(0.0, 3.0);
                    let e = (v - p) * s;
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
    fn jpeg_decodes() {
        // 16x8: black on the left half, white on the right (made with PIL, quality 95).
        let img = decode_image(include_bytes!("../testdata/two-tone.jpg")).unwrap();
        assert_eq!((img.w, img.h), (16, 8));
        let p = to_pens(&img, &Import::default()).unwrap();
        assert_eq!((p.at(1, 4), p.at(14, 4)), (3, 0));
        assert!(decode_image_max(include_bytes!("../testdata/two-tone.jpg"), 8).is_err(), "over the limit");
        assert!(is_picture("a.JPG") && is_picture("b.png") && !is_picture("c.gif"));
    }

    #[test]
    fn reframe_crops_scales_and_fills() {
        // A 4x2 picture: columns 0-1 black, 2-3 white.
        let img = rgba(4, 2, |x, _| if x < 2 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        // Crop the right half and scale it to 4x4: all white.
        let i = Import { crop: Some((2, 0, 2, 2)), size: Some((4, 4)), nearest: true, ..Default::default() };
        assert_eq!(to_pens(&img, &i).unwrap().px, vec![0; 16]);
        // Halve it smoothly: the middle pixel averages black and white, a mid shade.
        let i = Import { size: Some((2, 1)), ..Default::default() };
        let r = reframe(&img, &i);
        assert_eq!((r.w, r.h), (2, 1));
        assert_eq!((r.px[0][0], r.px[1][0]), (0, 255));
        let i = Import { crop: Some((1, 0, 2, 2)), size: Some((1, 1)), ..Default::default() };
        assert_eq!(reframe(&img, &i).px[0][0], 127);
        // Past the edges is see-through, and becomes the fill pen.
        let i = Import { crop: Some((-2, 0, 8, 2)), fill: 2, nearest: true, ..Default::default() };
        let p = to_pens(&img, &i).unwrap();
        assert_eq!(p.w, 8);
        assert_eq!(&p.px[..8], &[2, 2, 3, 3, 0, 0, 2, 2]);
        assert_eq!(reframed_size(4, 2, &i), (8, 2));
    }

    #[test]
    fn levels_gamma_invert_and_sharpen() {
        let ramp = rgba(256, 1, |x, _| [x as u8, x as u8, x as u8, 255]);
        let plain = to_pens(&ramp, &Import::default()).unwrap();
        // Whole-number levels at the even split (42.5, 127.5, 212.5) differ by a pixel at each.
        let even = to_pens(&ramp, &Import { levels: Some([43, 128, 213]), ..Default::default() }).unwrap();
        let diff = plain.px.iter().zip(&even.px).filter(|(a, b)| a != b).count();
        assert!(diff <= 3, "{diff} pixels differ");
        // Levels moved up: 150 is now shade 2 (it was 1).
        let l = Import { levels: Some([90, 200, 240]), ..Default::default() };
        let p = to_pens(&ramp, &l).unwrap();
        assert_eq!((p.at(80, 0), p.at(150, 0), p.at(220, 0), p.at(250, 0)), (3, 2, 1, 0));
        // Invert swaps dark and light.
        let p = to_pens(&ramp, &Import { invert: true, ..Default::default() }).unwrap();
        assert_eq!((p.at(0, 0), p.at(255, 0)), (0, 3));
        // Gamma above 100 lightens the middle.
        let p = to_pens(&ramp, &Import { gamma: 300, ..Default::default() }).unwrap();
        assert!(p.at(100, 0) < plain.at(100, 0));
        // Sharpen pushes the two sides of an edge apart.
        let edge = rgba(6, 3, |x, _| if x < 3 { [100, 100, 100, 255] } else { [160, 160, 160, 255] });
        let l = lightness(&edge, &Import { sharpen: 100, ..Default::default() });
        assert!(l[6 + 2] < 100.0 && l[6 + 3] > 160.0, "{l:?}");
    }

    #[test]
    fn dither_strength_and_atkinson() {
        let ramp = rgba(256, 4, |x, _| [x as u8, x as u8, x as u8, 255]);
        let plain = to_pens(&ramp, &Import::default()).unwrap();
        for dither in [Dither::Ordered, Dither::Diffusion, Dither::Atkinson] {
            let none = to_pens(&ramp, &Import { dither, dither_strength: 0, ..Default::default() }).unwrap();
            assert_eq!(none, plain, "{dither:?} at strength 0 doesn't dither");
        }
        let a = to_pens(&ramp, &Import { dither: Dither::Atkinson, ..Default::default() }).unwrap();
        let mix: Vec<u8> = (0..4).flat_map(|y| (110..146).map(move |x| (x, y))).map(|(x, y)| a.at(x, y)).collect();
        assert!(mix.contains(&1) && mix.contains(&2), "{mix:?}");
    }

    #[test]
    fn auto_levels_split_into_quarters() {
        let ramp = rgba(256, 1, |x, _| [x as u8, x as u8, x as u8, 255]);
        let h = histogram(&ramp, &Import::default());
        assert_eq!(h.iter().sum::<u32>(), 256);
        let l = auto_levels(&h);
        assert!(l.iter().zip([63, 127, 191]).all(|(&a, b)| (a as i32 - b).abs() <= 1), "{l:?}");
        // A dark picture gets low levels, so it still uses all four shades.
        let dark = rgba(64, 1, |x, _| [x as u8, x as u8, x as u8, 255]);
        let i = Import { levels: Some(auto_levels(&histogram(&dark, &Import::default()))), ..Default::default() };
        let p = to_pens(&dark, &i).unwrap();
        assert!((0..4).all(|pen| p.px.contains(&pen)), "{:?}", p.px);
        assert_eq!(auto_levels(&[0; 256]), [43, 128, 213]);
        // Black and white only: they stay the darkest and lightest shades.
        let two = rgba(2, 1, |x, _| if x == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        let mut h = histogram(&two, &Import::default());
        h[0] = 500;
        h[255] = 500;
        let l = auto_levels(&h);
        assert!(l[0] >= 1 && l[2] <= 254, "{l:?}");
        let i = Import { levels: Some(l), ..Default::default() };
        let many = rgba(4, 1, |x, _| [[0, 0, 0, 255], [255, 255, 255, 255], [1, 0, 0, 255], [0, 1, 0, 255]][x]);
        let p = convert(&many, &i).unwrap();
        assert_eq!((p.at(0, 0), p.at(1, 0)), (3, 0));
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
