//! Aseprite files (`.aseprite`, `.ase`): every frame flattened to RGBA.
//!
//! Follows the published file format (aseprite/docs/ase-file-specs.md): a 128-byte header,
//! then frames of chunks. Visible normal layers are composited bottom to top (alpha over,
//! with layer and cel opacity); hidden layers, layers in hidden groups and reference layers
//! are left out. RGBA, greyscale and indexed images are read; tilemap cels are not.

use crate::image::Rgba;

pub struct Ase {
    pub w: usize,
    pub h: usize,
    pub frames: Vec<Rgba>,
    /// Frame durations, in milliseconds.
    pub durations: Vec<u16>,
    /// Tags: name, first frame, last frame.
    pub tags: Vec<(String, usize, usize)>,
}

struct Rd<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> Rd<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let b = self.s.get(self.pos..self.pos + n).ok_or("the file ends early")?;
        self.pos += n;
        Ok(b)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        Ok(String::from_utf8_lossy(self.bytes(n)?).into_owned())
    }
}

struct Layer {
    visible: bool,
    level: u16,
    kind: u16,
    opacity: u8,
}

/// A cel: layer, position, opacity and its pixels as RGBA (w x h).
#[derive(Clone)]
struct Cel {
    layer: usize,
    x: i32,
    y: i32,
    opacity: u8,
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

pub fn decode(data: &[u8]) -> Result<Ase, String> {
    let mut r = Rd { s: data, pos: 0 };
    r.u32()?;
    if r.u16()? != 0xA5E0 {
        return Err("not an Aseprite file".into());
    }
    let nframes = r.u16()? as usize;
    let (w, h) = (r.u16()? as usize, r.u16()? as usize);
    let depth = r.u16()?;
    let flags = r.u32()?;
    r.bytes(10)?;
    let transparent = r.u8()?;
    r.bytes(128 - 29)?;
    if !matches!(depth, 8 | 16 | 32) {
        return Err(format!("unknown colour depth {depth}"));
    }
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err(format!("{w}x{h} is not a size I can read"));
    }
    let layer_opacity_valid = flags & 1 != 0;
    let mut layers: Vec<Layer> = vec![];
    let mut palette: Vec<[u8; 4]> = vec![[0, 0, 0, 255]; 256];
    let mut tags = vec![];
    let mut durations = vec![];
    // Cels of each frame, kept so linked cels can point back.
    let mut cels: Vec<Vec<Cel>> = vec![];
    for f in 0..nframes {
        let start = r.pos;
        let size = r.u32()? as usize;
        if r.u16()? != 0xF1FA {
            return Err(format!("frame {f}: bad frame header"));
        }
        let old_chunks = r.u16()? as usize;
        durations.push(r.u16()?);
        r.bytes(2)?;
        let new_chunks = r.u32()? as usize;
        let chunks = if new_chunks == 0 { old_chunks } else { new_chunks };
        let mut frame_cels = vec![];
        for _ in 0..chunks {
            let cstart = r.pos;
            let csize = r.u32()? as usize;
            let kind = r.u16()?;
            if csize < 6 || cstart + csize > data.len() {
                return Err(format!("frame {f}: bad chunk size"));
            }
            let mut c = Rd { s: &data[..cstart + csize], pos: r.pos };
            match kind {
                0x2004 => {
                    let lflags = c.u16()?;
                    let lkind = c.u16()?;
                    let level = c.u16()?;
                    c.bytes(6)?;
                    let opacity = c.u8()?;
                    layers.push(Layer {
                        visible: lflags & 1 != 0 && lflags & 64 == 0,
                        level,
                        kind: lkind,
                        opacity: if layer_opacity_valid { opacity } else { 255 },
                    });
                }
                0x2005 => {
                    let layer = c.u16()? as usize;
                    let (x, y) = (c.i16()? as i32, c.i16()? as i32);
                    let opacity = c.u8()?;
                    let ckind = c.u16()?;
                    c.bytes(7)?;
                    let cel = match ckind {
                        0 | 2 => {
                            let (cw, ch) = (c.u16()? as usize, c.u16()? as usize);
                            let rest = &data[c.pos..cstart + csize];
                            let raw = if ckind == 2 {
                                miniz_oxide::inflate::decompress_to_vec_zlib(rest)
                                    .map_err(|_| format!("frame {f}: bad compressed cel"))?
                            } else {
                                rest.to_vec()
                            };
                            let bpp = depth as usize / 8;
                            if raw.len() < cw * ch * bpp {
                                return Err(format!("frame {f}: a cel is short of pixels"));
                            }
                            let px = raw
                                .chunks_exact(bpp)
                                .take(cw * ch)
                                .map(|p| match depth {
                                    32 => [p[0], p[1], p[2], p[3]],
                                    16 => [p[0], p[0], p[0], p[1]],
                                    _ if p[0] == transparent => [0, 0, 0, 0],
                                    _ => palette[p[0] as usize],
                                })
                                .collect();
                            Some(Cel { layer, x, y, opacity, w: cw, h: ch, px })
                        }
                        1 => {
                            let link = c.u16()? as usize;
                            let linked = cels.get(link).and_then(|cs| cs.iter().find(|c: &&Cel| c.layer == layer));
                            linked.map(|l| Cel { x, y, opacity, ..l.clone() })
                        }
                        _ => return Err(format!("frame {f}: tilemap cels are not supported")),
                    };
                    frame_cels.extend(cel);
                }
                0x2019 => {
                    c.u32()?;
                    let (first, last) = (c.u32()? as usize, c.u32()? as usize);
                    c.bytes(8)?;
                    for entry in palette.iter_mut().take(last.min(255) + 1).skip(first) {
                        let fl = c.u16()?;
                        let b = c.bytes(4)?;
                        *entry = [b[0], b[1], b[2], b[3]];
                        if fl & 1 != 0 {
                            c.string()?;
                        }
                    }
                }
                0x0004 | 0x0011 => {
                    // Old palettes, used when there is no new one; colour ranges 0-255 or 0-63.
                    let scale = if kind == 0x0011 { 4 } else { 1 };
                    let mut i = 0usize;
                    for _ in 0..c.u16()? {
                        i += c.u8()? as usize;
                        let n = match c.u8()? {
                            0 => 256,
                            n => n as usize,
                        };
                        for _ in 0..n {
                            let b = c.bytes(3)?;
                            if i < 256 {
                                palette[i] = [b[0] * scale, b[1] * scale, b[2] * scale, 255];
                            }
                            i += 1;
                        }
                    }
                }
                0x2018 => {
                    let n = c.u16()?;
                    c.bytes(8)?;
                    for _ in 0..n {
                        let (from, to) = (c.u16()? as usize, c.u16()? as usize);
                        c.bytes(13)?;
                        tags.push((c.string()?, from, to));
                    }
                }
                _ => {}
            }
            r.pos = cstart + csize;
        }
        r.pos = start + size;
        cels.push(frame_cels);
    }
    // A layer shows if it and every group above it are visible.
    let mut shown = vec![false; layers.len()];
    let mut parents: Vec<bool> = vec![];
    for (i, l) in layers.iter().enumerate() {
        parents.truncate(l.level as usize);
        let v = l.visible && parents.iter().all(|&p| p);
        shown[i] = v && l.kind == 0;
        parents.push(v);
    }
    let frames = cels
        .iter()
        .map(|fc| {
            let mut out = Rgba { w, h, px: vec![[0, 0, 0, 0]; w * h] };
            let mut order: Vec<&Cel> = fc.iter().filter(|c| shown.get(c.layer).copied().unwrap_or(false)).collect();
            order.sort_by_key(|c| c.layer);
            for c in order {
                let k = c.opacity as u32 * layers[c.layer].opacity as u32 / 255;
                for cy in 0..c.h {
                    for cx in 0..c.w {
                        let (x, y) = (c.x + cx as i32, c.y + cy as i32);
                        if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                            continue;
                        }
                        let s = c.px[cy * c.w + cx];
                        let a = s[3] as u32 * k / 255;
                        let d = &mut out.px[y as usize * w + x as usize];
                        let da = d[3] as u32;
                        let oa = a + da * (255 - a) / 255;
                        if oa == 0 {
                            continue;
                        }
                        for i in 0..3 {
                            d[i] = ((s[i] as u32 * a + d[i] as u32 * da * (255 - a) / 255) / oa) as u8;
                        }
                        d[3] = oa as u8;
                    }
                }
            }
            out
        })
        .collect();
    Ok(Ase { w, h, frames, durations, tags })
}

/// Writing, for tests: an RGBA file with one layer per entry of `layers` (name, visible)
/// and, per frame, a compressed cel per layer (x, y, w, h, pixels), or a link to frame n.
/// Frames last 100 ms; `tags` are (name, first frame, last frame).
#[doc(hidden)]
pub mod write {
    pub enum CelSpec {
        Image(i16, i16, u16, u16, Vec<[u8; 4]>),
        Link(u16),
    }

    fn chunk(kind: u16, body: &[u8]) -> Vec<u8> {
        let mut c = ((body.len() + 6) as u32).to_le_bytes().to_vec();
        c.extend(kind.to_le_bytes());
        c.extend(body);
        c
    }

    pub fn file(w: u16, h: u16, layers: &[(&str, bool)], frames: &[Vec<Option<CelSpec>>], tags: &[(&str, u16, u16)]) -> Vec<u8> {
        let mut body = vec![];
        for (fi, cels) in frames.iter().enumerate() {
            let mut chunks = vec![];
            if fi == 0 {
                for (name, visible) in layers {
                    let mut l = vec![];
                    l.extend((*visible as u16 | 2).to_le_bytes());
                    l.extend([0u8; 10]);
                    l.push(255);
                    l.extend([0u8; 3]);
                    l.extend((name.len() as u16).to_le_bytes());
                    l.extend(name.bytes());
                    chunks.push(chunk(0x2004, &l));
                }
                if !tags.is_empty() {
                    let mut t = (tags.len() as u16).to_le_bytes().to_vec();
                    t.extend([0u8; 8]);
                    for (name, from, to) in tags {
                        t.extend(from.to_le_bytes());
                        t.extend(to.to_le_bytes());
                        t.extend([0u8; 13]);
                        t.extend((name.len() as u16).to_le_bytes());
                        t.extend(name.bytes());
                    }
                    chunks.push(chunk(0x2018, &t));
                }
            }
            for (li, cel) in cels.iter().enumerate() {
                let Some(cel) = cel else { continue };
                let mut c = (li as u16).to_le_bytes().to_vec();
                match cel {
                    CelSpec::Image(x, y, cw, ch, px) => {
                        c.extend(x.to_le_bytes());
                        c.extend(y.to_le_bytes());
                        c.push(255);
                        c.extend(2u16.to_le_bytes());
                        c.extend([0u8; 7]);
                        c.extend(cw.to_le_bytes());
                        c.extend(ch.to_le_bytes());
                        let raw: Vec<u8> = px.iter().flatten().copied().collect();
                        c.extend(miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
                    }
                    CelSpec::Link(n) => {
                        c.extend([0u8; 4]);
                        c.push(255);
                        c.extend(1u16.to_le_bytes());
                        c.extend([0u8; 7]);
                        c.extend(n.to_le_bytes());
                    }
                }
                chunks.push(chunk(0x2005, &c));
            }
            let inner: Vec<u8> = chunks.concat();
            let mut fr = ((inner.len() + 16) as u32).to_le_bytes().to_vec();
            fr.extend(0xF1FAu16.to_le_bytes());
            fr.extend((chunks.len() as u16).to_le_bytes());
            fr.extend(100u16.to_le_bytes());
            fr.extend([0u8; 2]);
            fr.extend((chunks.len() as u32).to_le_bytes());
            fr.extend(inner);
            body.extend(fr);
        }
        let mut head = ((128 + body.len()) as u32).to_le_bytes().to_vec();
        head.extend(0xA5E0u16.to_le_bytes());
        head.extend((frames.len() as u16).to_le_bytes());
        head.extend(w.to_le_bytes());
        head.extend(h.to_le_bytes());
        head.extend(32u16.to_le_bytes());
        head.extend(1u32.to_le_bytes());
        head.resize(128, 0);
        head.extend(body);
        head
    }
}

#[cfg(test)]
mod tests {
    use super::write::*;
    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn flattens_layers_and_follows_links() {
        let f = file(
            4,
            3,
            &[("back", true), ("hidden", false), ("front", true)],
            &[
                vec![
                    Some(CelSpec::Image(0, 0, 4, 3, vec![RED; 12])),
                    Some(CelSpec::Image(0, 0, 4, 3, vec![[0, 255, 0, 255]; 12])),
                    Some(CelSpec::Image(1, 1, 2, 1, vec![BLUE, [0, 0, 0, 0]])),
                ],
                vec![Some(CelSpec::Link(0)), None, None],
            ],
            &[("walk", 0, 1)],
        );
        let a = decode(&f).unwrap();
        assert_eq!((a.w, a.h, a.frames.len()), (4, 3, 2));
        let p = &a.frames[0].px;
        assert_eq!(p[0], RED, "the hidden layer is left out");
        assert_eq!(p[5], BLUE, "the front layer covers the back");
        assert_eq!(p[6], RED, "where the front cel is transparent");
        assert!(a.frames[1].px.iter().all(|&c| c == RED), "frame 1 links to frame 0's back cel");
        assert_eq!(a.tags, [("walk".to_owned(), 0, 1)]);
        assert_eq!(a.durations, [100, 100]);
        assert!(decode(b"not one").is_err());
        assert!(decode(&f[..200]).is_err());
    }
}
