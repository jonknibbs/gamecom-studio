//! `gcs img`: pictures into one image bank for a hand-written (assembly) game.
//!
//! Each picture (PNG, JPEG or Aseprite) is converted to the four pens as the studio converts
//! sprites (`gc_studio::source_pens`, default import settings), packed into a 256x256 sheet,
//! and written as the DMA's 16 KiB layout to `.incbin`. A constants file says where each one
//! went. A picture's frames (an Aseprite file's, or a PNG cut with `@WxH`) stay together as a
//! grid, so a frame's place is arithmetic on its number.

use gc_studio::aseprite;
use gc_studio::image::{self, Import, Pens, Sheet};
use gc_studio::pack::{Space, SHEET};

/// One picture to place: `FILE`, `FILE@WxH` or `NAME=FILE[@WxH]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub name: String,
    pub path: String,
    /// Cut the picture into frames of this size, row by row.
    pub frame: Option<(usize, usize)>,
}

impl Spec {
    pub fn parse(s: &str) -> Result<Spec, String> {
        let (name, rest) = match s.split_once('=') {
            Some((n, r)) if !n.is_empty() && !n.contains(['/', '\\']) => (Some(n), r),
            _ => (None, s),
        };
        let (path, frame) = match rest.rsplit_once('@') {
            Some((p, size))
                if size.split_once('x').is_some_and(|(w, h)| {
                    [w, h].iter().all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                }) =>
            {
                let (w, h) = size.split_once('x').unwrap();
                let parse = |v: &str| v.parse::<usize>().ok().filter(|&n| (1..=SHEET).contains(&n));
                match (parse(w), parse(h)) {
                    (Some(w), Some(h)) => (p, Some((w, h))),
                    _ => return Err(format!("{s}: the frame size must be WxH, each 1 to {SHEET}")),
                }
            }
            _ => (rest, None),
        };
        if path.is_empty() {
            return Err(format!("{s}: no file"));
        }
        let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let name = identifier(name.unwrap_or(&stem));
        if name.is_empty() {
            return Err(format!("{s}: no name (give one: NAME={path})"));
        }
        Ok(Spec { name, path: path.to_owned(), frame })
    }
}

/// `walk-left` -> `WALK_LEFT`; a name that starts with a digit gets a leading `_`.
fn identifier(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// A converted picture: its frames (all the same size) and Aseprite tags.
#[derive(Debug, Clone)]
pub struct Picture {
    pub name: String,
    pub file: String,
    pub frames: Vec<Pens>,
    /// Name, first frame, last frame.
    pub tags: Vec<(String, usize, usize)>,
    /// Distinct opaque colours in the source.
    pub colours: usize,
}

fn colours<'a>(frames: impl Iterator<Item = &'a image::Rgba>) -> usize {
    let mut seen = std::collections::HashSet::new();
    for f in frames {
        seen.extend(f.px.iter().filter(|p| p[3] >= 128).map(|p| [p[0], p[1], p[2]]));
    }
    seen.len()
}

/// Convert one picture's bytes as the spec says.
pub fn load(spec: &Spec, data: &[u8]) -> Result<Picture, String> {
    let err = |e: String| format!("{}: {e}", spec.path);
    let lower = spec.path.to_ascii_lowercase();
    let (pens, size) = gc_studio::source_pens(&lower, data, &Import::default()).map_err(err)?;
    let (frames, tags, colours) = if let Some((fw, fh, n)) = size {
        if spec.frame.is_some() {
            return Err(err("an Aseprite file has its own frames; leave out @WxH".into()));
        }
        let ase = aseprite::decode(data).map_err(err)?;
        let frames = (0..n).map(|i| pens.crop(i * fw, 0, fw, fh)).collect();
        (frames, ase.tags.clone(), colours(ase.frames.iter()))
    } else {
        let rgba = image::decode_image(data).map_err(err)?;
        let (fw, fh) = spec.frame.unwrap_or((pens.w, pens.h));
        if pens.w % fw != 0 || pens.h % fh != 0 {
            return Err(err(format!("{}x{} doesn't divide into {fw}x{fh} frames", pens.w, pens.h)));
        }
        let mut frames = vec![];
        for y in (0..pens.h).step_by(fh) {
            for x in (0..pens.w).step_by(fw) {
                frames.push(pens.crop(x, y, fw, fh));
            }
        }
        (frames, vec![], colours(std::iter::once(&rgba)))
    };
    let (w, h) = (frames[0].w, frames[0].h);
    if w > SHEET || h > SHEET {
        return Err(err(format!("a {w}x{h} frame is bigger than the {SHEET}x{SHEET} bank")));
    }
    Ok(Picture { name: spec.name.clone(), file: spec.path.clone(), frames, tags, colours })
}

/// Where a picture went: its grid's top left, frames per row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub x: usize,
    pub y: usize,
    pub cols: usize,
}

/// The packed bank.
pub struct Bank {
    /// The DMA layout, 16 KiB.
    pub bin: Vec<u8>,
    /// The sheet as a picture, x across and y down as on screen.
    pub preview: Pens,
    /// Assembly constants (no bytes emitted).
    pub constants: String,
    pub warnings: Vec<String>,
    pub placed: Vec<Placed>,
}

/// Pack the pictures into one bank, largest first.
pub fn pack(pictures: &[Picture]) -> Result<Bank, String> {
    let mut warnings = vec![];
    let mut seen = std::collections::HashMap::new();
    for p in pictures {
        if let Some(other) = seen.insert(p.name.clone(), &p.file) {
            return Err(format!("two pictures are named {}: {other} and {} (rename one: NAME=FILE)", p.name, p.file));
        }
        if p.colours > 4 {
            warnings.push(format!("{}: {} colours, quantised by brightness (draw with 4 for exact pens)", p.file, p.colours));
        }
    }
    let grid = |p: &Picture| {
        let (w, h, n) = (p.frames[0].w, p.frames[0].h, p.frames.len());
        let cols = n.min(SHEET / w);
        (cols, cols * w, n.div_ceil(cols) * h)
    };
    let mut order: Vec<usize> = (0..pictures.len()).collect();
    order.sort_by_key(|&i| {
        let (_, w, h) = grid(&pictures[i]);
        (std::cmp::Reverse(w * h), i)
    });
    let mut space = Space::empty();
    let mut sheet = Sheet::default();
    let mut placed = vec![Placed { x: 0, y: 0, cols: 0 }; pictures.len()];
    for i in order {
        let p = &pictures[i];
        let (cols, gw, gh) = grid(p);
        if gh > SHEET {
            return Err(format!("{}: {} frames of {}x{} need {gw}x{gh}, more than one bank", p.file, p.frames.len(), p.frames[0].w, p.frames[0].h));
        }
        let Some((x, y)) = space.take(gw, gh) else {
            return Err(format!("{}: no room for {gw}x{gh}: the bank is full (split the pictures into two banks)", p.file));
        };
        for (f, frame) in p.frames.iter().enumerate() {
            sheet.put(x + f % cols * frame.w, y + f / cols * frame.h, frame);
        }
        placed[i] = Placed { x, y, cols };
    }
    let mut preview = Pens::new(SHEET, SHEET);
    for (x, line) in sheet.0.iter().enumerate() {
        for (y, &v) in line.iter().enumerate() {
            preview.px[y * SHEET + x] = v;
        }
    }
    Ok(Bank { bin: sheet.to_bank(), preview, constants: constants(pictures, &placed), warnings, placed })
}

fn constants(pictures: &[Picture], placed: &[Placed]) -> String {
    let files: Vec<&str> = pictures.iter().map(|p| p.file.as_str()).collect();
    let mut o = format!(
        ";; Generated by `gcs img` from {}. Do not edit.\n\
         ;; One 256x256 image bank (16 KiB); .incbin the .bin at the start of an even cart bank.\n\
         ;; X is the bank line (DMY1, screen x), Y the pixel along it (DMX1, screen y).\n\
         ;; A picture with frames: frame i is at X + (i % COLS) * W, Y + (i / COLS) * H.\n",
        files.join(", ")
    );
    let mut line = |name: String, v: usize, note: &str| {
        let l = format!("{name:<24} = {v}");
        o.push_str(&if note.is_empty() { format!("{l}\n") } else { format!("{l:<34} ; {note}\n") });
    };
    for (p, at) in pictures.iter().zip(placed) {
        let (w, h, n) = (p.frames[0].w, p.frames[0].h, p.frames.len());
        line(format!("{}_X", p.name), at.x, &p.file);
        line(format!("{}_Y", p.name), at.y, "");
        line(format!("{}_W", p.name), w, "");
        line(format!("{}_H", p.name), h, "");
        if n > 1 {
            line(format!("{}_FRAMES", p.name), n, "");
            line(format!("{}_COLS", p.name), at.cols, "");
            for i in 0..n {
                line(format!("{}_{i}_X", p.name), at.x + i % at.cols * w, "");
                line(format!("{}_{i}_Y", p.name), at.y + i / at.cols * h, "");
            }
        }
        for (tag, from, to) in &p.tags {
            line(format!("{}_{}", p.name, identifier(tag)), *from, "tag: first frame");
            line(format!("{}_{}_LAST", p.name, identifier(tag)), *to, "");
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_studio::aseprite::write::{file, CelSpec};

    fn png(w: usize, h: usize, f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let mut p = Pens::new(w, h);
        for y in 0..h {
            for x in 0..w {
                p.px[y * w + x] = f(x, y);
            }
        }
        image::encode_png(&p, false)
    }

    fn picture(spec: &str, data: &[u8]) -> Picture {
        load(&Spec::parse(spec).unwrap(), data).unwrap()
    }

    #[test]
    fn specs() {
        let s = Spec::parse("art/walk-left.png").unwrap();
        assert_eq!((s.name.as_str(), s.path.as_str(), s.frame), ("WALK_LEFT", "art/walk-left.png", None));
        let s = Spec::parse("ant=art/a.png@16x8").unwrap();
        assert_eq!((s.name.as_str(), s.path.as_str(), s.frame), ("ANT", "art/a.png", Some((16, 8))));
        assert_eq!(Spec::parse("art/3d.png").unwrap().name, "_3D");
        assert_eq!(Spec::parse("me@home/x.png").unwrap().path, "me@home/x.png", "an @ that isn't a size");
        assert!(Spec::parse("a.png@0x8").is_err());
        assert!(Spec::parse("a.png@300x8").is_err());
        assert!(Spec::parse("N=").is_err());
    }

    #[test]
    fn one_picture_in_dma_layout() {
        // 4 wide, 2 high: pens 0 1 2 3 on the top row, 3 on the bottom.
        let p = picture("a.png", &png(4, 2, |x, y| if y == 0 { x as u8 } else { 3 }));
        let bank = pack(&[p]).unwrap();
        assert_eq!(bank.bin.len(), 0x4000);
        // Line x (screen column) is 64 bytes at x * 64, four pixels a byte, top pixel high.
        for x in 0..4 {
            assert_eq!(bank.bin[x * 64], (x as u8) << 6 | 3 << 4, "column {x}");
        }
        assert_eq!(bank.bin[4 * 64], 0);
        assert_eq!((bank.preview.at(2, 0), bank.preview.at(2, 1)), (2, 3));
        assert!(bank.constants.contains("A_X                      = 0"), "{}", bank.constants);
        assert!(bank.constants.contains("A_W                      = 4"));
        assert!(!bank.constants.contains("A_FRAMES"));
        assert!(bank.warnings.is_empty());
    }

    #[test]
    fn png_frames_stay_together() {
        // 8x8 cut into four 4x4 frames, each filled with its own pen.
        let p = picture("ant=a.png@4x4", &png(8, 8, |x, y| (y / 4 * 2 + x / 4) as u8));
        assert_eq!(p.frames.len(), 4);
        let big = picture("big.png", &png(200, 100, |_, _| 1));
        let bank = pack(&[p, big]).unwrap();
        // The bigger picture goes first, then the frames as one 16x4 row.
        assert_eq!(bank.placed[1], Placed { x: 0, y: 0, cols: 1 });
        let at = bank.placed[0];
        assert_eq!(at.cols, 4);
        for i in 0..4 {
            assert_eq!(bank.preview.at(at.x + i * 4 + 1, at.y + 1), i as u8, "frame {i}");
        }
        assert!(bank.constants.contains("ANT_FRAMES"));
        assert!(bank.constants.contains(&format!("ANT_3_X                  = {}", at.x + 12)));
        assert!(load(&Spec::parse("a.png@3x4").unwrap(), &png(8, 8, |_, _| 0)).unwrap_err().contains("divide"));
    }

    #[test]
    fn aseprite_frames_and_tags() {
        let cel = |c: [u8; 4]| Some(CelSpec::Image(0, 0, 2, 2, vec![c; 4]));
        let data = file(2, 2, &[("ink", true)], &[vec![cel([0, 0, 0, 255])], vec![cel([255, 255, 255, 255])]], &[("walk", 0, 1)]);
        let p = picture("hero.aseprite", &data);
        assert_eq!(p.frames.len(), 2);
        assert_eq!((p.frames[0].at(0, 0), p.frames[1].at(0, 0)), (3, 0));
        let bank = pack(&[p]).unwrap();
        assert!(bank.constants.contains("HERO_WALK                = 0"), "{}", bank.constants);
        assert!(bank.constants.contains("HERO_WALK_LAST           = 1"));
        assert!(load(&Spec::parse("hero.aseprite@2x2").unwrap(), &data).is_err());
    }

    #[test]
    fn warnings_and_errors() {
        // A photo-like ramp: more than 4 colours.
        let ramp = image::encode_rgba(&image::Rgba { w: 8, h: 1, px: (0..8).map(|i| [i * 30, i * 30, i * 30, 255]).collect() });
        let bank = pack(&[picture("ramp.png", &ramp)]).unwrap();
        assert!(bank.warnings[0].contains("8 colours"), "{:?}", bank.warnings);
        let a = picture("x/a.png", &png(2, 2, |_, _| 1));
        let b = picture("y/a.png", &png(2, 2, |_, _| 1));
        assert!(pack(&[a, b]).err().unwrap().contains("two pictures are named A"));
        let full: Vec<Picture> = (0..5).map(|i| picture(&format!("p{i}=p.png"), &png(128, 128, |_, _| 1))).collect();
        assert!(pack(&full).err().unwrap().contains("bank is full"));
    }
}
