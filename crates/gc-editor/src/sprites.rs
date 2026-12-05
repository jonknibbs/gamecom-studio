//! Making sprites in the editor (`ux-plan.md` §3.4 and §3.5): New sprite (a size, a kind and
//! a template to draw over), and pictures whose layout the editor owns. A sprite with
//! `"layout": "frames"` keeps a grid of cells, a row per animation and facing and a frame
//! per cell, written again whenever its frames change, so people think about frames and the
//! PNG stays tidy for other tools. Imported pictures keep their layout until Tidy the
//! picture.

use gc_studio::image::{Pens, Rgba};
use serde_json::{Value, json};

use crate::assets::{self, Kind};
use crate::model;
use crate::paint::{self, Brush};
use crate::project::Project;

/// The sizes New sprite offers.
pub const SIZES: [(usize, usize); 5] = [(8, 8), (16, 16), (16, 24), (24, 32), (32, 32)];

/// The largest a new sprite's frame is each way.
pub const MAX_SIZE: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NewKind {
    /// `idle` and `walk`, facing down, up and right (mirrored for left).
    Character,
    /// One animation, one facing.
    Object,
    /// One small looping animation.
    Projectile,
}

pub const KINDS: [(NewKind, &str, &str); 3] = [
    (NewKind::Character, "Character", "idle and walk, facing down, up and right (mirrored for left): one idle frame and four walk frames each"),
    (NewKind::Object, "Object", "one animation, one frame, the same every way"),
    (NewKind::Projectile, "Projectile", "one small animation of two frames, looping"),
];

/// Whether the editor lays the sprite's picture out.
pub fn is_owned(s: &Value) -> bool {
    s["layout"] == "frames"
}

/// A new sprite: its frames blank (shade 0, see-through), or a mannequin in the light shade
/// to draw over (a Character). Returns its id.
pub fn new_sprite(p: &Project, name: &str, w: usize, h: usize, kind: NewKind, template: bool) -> Result<(Project, String), String> {
    if !(1..=MAX_SIZE).contains(&w) || !(1..=MAX_SIZE).contains(&h) {
        return Err(format!("A sprite is 1 to {MAX_SIZE} pixels each way ({w}x{h})."));
    }
    let (wi, hi) = (w as i64, h as i64);
    let feet = json!({ "x": wi / 2, "y": hi - 1 });
    let frame = |duration: u8, origin: &Value| json!({ "rect": { "x": 0, "y": 0, "w": w, "h": h }, "origin": origin, "duration": duration });
    let (animations, hitbox) = match kind {
        NewKind::Character => {
            let sets = |n: usize, d: u8| json!({ "down": vec![frame(d, &feet); n], "up": vec![frame(d, &feet); n], "side": vec![frame(d, &feet); n] });
            (
                json!({ "idle": { "facings": sets(1, 255) }, "walk": { "facings": sets(4, 8) } }),
                json!({ "x": -(wi / 4).max(1), "y": -(hi / 4).max(2), "w": (wi / 2).max(2), "h": (hi / 4).max(2) }),
            )
        }
        NewKind::Object => (json!({ "idle": { "facings": { "all": [frame(255, &feet)] } } }), json!({ "x": -(wi / 2), "y": -(hi - 1), "w": wi, "h": hi })),
        NewKind::Projectile => {
            let mid = json!({ "x": wi / 2, "y": hi / 2 });
            (json!({ "idle": { "facings": { "all": [frame(6, &mid), frame(6, &mid)] } } }), json!({ "x": -(wi / 2), "y": -(hi / 2), "w": wi, "h": hi }))
        }
    };
    let id = model::new_id(p, "sp");
    let name = if name.trim().is_empty() { "Sprite" } else { name.trim() };
    let stem = assets::identifier(name).to_lowercase();
    let (src, path) = (1..)
        .map(|k| if k == 1 { stem.clone() } else { format!("{stem}_{k}") })
        .map(|s| (format!("sprites/{s}.png"), format!("sprites/{s}.json")))
        .find(|(a, j)| !p.files.contains_key(a) && !p.files.contains_key(j))
        .unwrap();
    let mut v = json!({
        "format": "gcs-sprite", "version": 1, "id": id, "name": name, "source": src,
        "layout": "frames", "hitbox": hitbox, "animations": animations,
    });
    // Each frame's picture, in the layout's order.
    let mut cells = vec![];
    for (anim, set, i) in order(&v) {
        let mut f = Pens::new(w, h);
        if template && kind == NewKind::Character {
            mannequin(&mut f, &set, if anim == "walk" { i + 1 } else { 0 });
        }
        cells.push(f);
    }
    let pens = place_pens(&mut v, &cells, w, h);
    Ok((p.with_file(&src, Some(gc_studio::image::encode_png(&pens, true))).with_json(&path, &v), id))
}

/// Every frame of the sprite: (animation, facing set, index), animation by animation and set
/// by set, as the layout's rows are.
fn order(s: &Value) -> Vec<(String, String, usize)> {
    let mut out = vec![];
    for anim in assets::anim_names(s) {
        for set in assets::sets_of(&s["animations"][&anim]) {
            for i in 0..assets::frames(s, &anim, &set).len() {
                out.push((anim.clone(), set.clone(), i));
            }
        }
    }
    out
}

/// Lay `cells` (one per frame, in `order`) out as the grid: a row per animation and set.
/// A frame linked to an earlier one (`links[k]`, an index in `order`) shares its cell and
/// takes none of its own. Writes each frame's rect into `s` and returns the picture.
fn place<T: Clone + Default>(s: &mut Value, cells: &[Grid<T>], links: &[Option<usize>], cw: usize, ch: usize) -> Grid<T>
where
    Grid<T>: Cells<T>,
{
    let rows: Vec<(String, String, usize)> = {
        let mut r: Vec<(String, String, usize)> = vec![];
        for (a, set, _) in order(s) {
            match r.last_mut() {
                Some(last) if last.0 == a && last.1 == set => last.2 += 1,
                _ => r.push((a, set, 1)),
            }
        }
        r
    };
    let mut k = 0;
    let mut cols = 1;
    for (_, _, n) in &rows {
        cols = cols.max((k..k + n).filter(|&j| links.get(j).copied().flatten().is_none()).count());
        k += n;
    }
    let mut out = Grid::<T>::blank(cols * cw, rows.len().max(1) * ch);
    let mut rects: Vec<Value> = vec![];
    let mut k = 0;
    for (row, (anim, set, n)) in rows.iter().enumerate() {
        let mut col = 0;
        for i in 0..*n {
            let rect = match links.get(k).copied().flatten() {
                Some(j) if j < rects.len() => rects[j].clone(),
                _ => {
                    let c = &cells[k];
                    out.blit(c, col * cw, row * ch);
                    col += 1;
                    json!({ "x": (col - 1) * cw, "y": row * ch, "w": c.w(), "h": c.h() })
                }
            };
            s["animations"][anim]["facings"][set][i]["rect"] = rect.clone();
            rects.push(rect);
            k += 1;
        }
    }
    out
}

/// A picture to lay out: pens (a new sprite) or colours (an existing picture, kept as it is).
type Grid<T> = GridOf<T>;

#[derive(Clone)]
pub struct GridOf<T> {
    w: usize,
    h: usize,
    px: Vec<T>,
}

pub trait Cells<T> {
    fn blank(w: usize, h: usize) -> Self;
    fn w(&self) -> usize;
    fn h(&self) -> usize;
    fn blit(&mut self, src: &Self, x: usize, y: usize);
}

impl<T: Clone + Default> Cells<T> for GridOf<T> {
    fn blank(w: usize, h: usize) -> Self {
        GridOf { w, h, px: vec![T::default(); w * h] }
    }
    fn w(&self) -> usize {
        self.w
    }
    fn h(&self) -> usize {
        self.h
    }
    fn blit(&mut self, src: &Self, x: usize, y: usize) {
        for sy in 0..src.h {
            for sx in 0..src.w {
                if x + sx < self.w && y + sy < self.h {
                    self.px[(y + sy) * self.w + x + sx] = src.px[sy * src.w + sx].clone();
                }
            }
        }
    }
}

impl GridOf<u8> {
    fn from_pens(p: &Pens) -> Self {
        GridOf { w: p.w, h: p.h, px: p.px.clone() }
    }
}

impl From<GridOf<u8>> for Pens {
    fn from(g: GridOf<u8>) -> Pens {
        Pens { w: g.w, h: g.h, px: g.px }
    }
}

fn place_pens(s: &mut Value, cells: &[Pens], cw: usize, ch: usize) -> Pens {
    let g: Vec<GridOf<u8>> = cells.iter().map(GridOf::from_pens).collect();
    place(s, &g, &vec![None; g.len()], cw, ch).into()
}

/// Write the sprite's picture again as the editor's grid, a cell for each frame (frames
/// that share a place in the picture are linked, and keep sharing one), and mark the layout
/// as the editor's. Colours are kept as the
/// picture has them. A picture that's cropped or scaled is turned into its shades first.
pub fn relayout(p: &Project, id: &str) -> Result<Project, String> {
    let s = assets::find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    if assets::is_aseprite(s.source()) {
        return Err("Its picture is an Aseprite file: lay it out in Aseprite.".into());
    }
    let p = if crate::images::import_of(&s.v).reframes() { assets::make_drawn(p, Kind::Sprite, id)? } else { p.clone() };
    let s = assets::find(&p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    let src = s.source().to_owned();
    let img = gc_studio::image::decode_png(p.files.get(&src).ok_or("The picture is missing.")?)?;
    let mut v = s.v.clone();
    let mut cells = vec![];
    let mut links = vec![];
    let mut seen: Vec<(usize, usize, usize, usize)> = vec![];
    let (mut cw, mut ch) = (1, 1);
    for (anim, set, i) in order(&v) {
        let (x, y, w, h) = assets::frame_rect(&v["animations"][&anim]["facings"][&set][i], None);
        links.push(seen.iter().position(|r| *r == (x, y, w, h)));
        seen.push((x, y, w, h));
        let mut c = GridOf::<[u8; 4]>::blank(w, h);
        for yy in 0..h {
            for xx in 0..w {
                if x + xx < img.w && y + yy < img.h {
                    c.px[yy * w + xx] = img.px[(y + yy) * img.w + x + xx];
                }
            }
        }
        cw = cw.max(w);
        ch = ch.max(h);
        cells.push(c);
    }
    let out = place(&mut v, &cells, &links, cw, ch);
    v["layout"] = json!("frames");
    let rgba = Rgba { w: out.w, h: out.h, px: out.px };
    Ok(p.with_file(&src, Some(gc_studio::image::encode_rgba(&rgba))).with_json(&s.path, &v))
}

/// Make an Aseprite sprite a studio sprite: its frames, converted to shades as the build
/// converts them, in a PNG beside it that the editor lays out; the animations, origins,
/// durations and frame events kept. The Aseprite file stays in the folder, unused.
pub fn from_aseprite(p: &Project, id: &str) -> Result<Project, String> {
    let s = assets::find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    let src = s.source().to_owned();
    if !assets::is_aseprite(&src) {
        return Err("Its picture is already a PNG.".into());
    }
    let data = p.files.get(&src).ok_or("The Aseprite file is missing.")?;
    let (pens, size) = gc_studio::source_pens(&src, data, &crate::images::import_of(&s.v))?;
    let (w, h, n) = size.ok_or("It isn't an Aseprite file.")?;
    let stem = src.rsplit_once('.').map_or(src.as_str(), |(a, _)| a).to_owned();
    let png = (1..).map(|k| if k == 1 { format!("{stem}.png") } else { format!("{stem}_{k}.png") }).find(|f| !p.files.contains_key(f)).unwrap();
    let mut v = s.v.clone();
    for a in v["animations"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        for set in a["facings"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
            for f in set.as_array_mut().into_iter().flatten() {
                let k = f["sourceFrame"].as_u64().unwrap_or(0) as usize;
                if k >= n {
                    return Err(format!("A frame shows Aseprite frame {}, and the file has {n}.", k + 1));
                }
                let mut o = serde_json::Map::new();
                o.insert("rect".into(), json!({ "x": k * w, "y": 0, "w": w, "h": h }));
                for (key, val) in f.as_object().into_iter().flatten() {
                    if key != "sourceFrame" {
                        o.insert(key.clone(), val.clone());
                    }
                }
                *f = Value::Object(o);
            }
        }
    }
    v["source"] = png.clone().into();
    if let Some(o) = v.as_object_mut() {
        o.shift_remove("import");
    }
    let q = p.with_file(&png, Some(gc_studio::image::encode_png(&pens, true))).with_json(&s.path, &v);
    relayout(&q, id)
}

/// Change a set's frames, then lay the picture out again if the editor owns it.
pub fn edit_frames(p: &Project, id: &str, anim: &str, set: &str, f: impl FnOnce(&mut Vec<Value>)) -> Project {
    let np = assets::update_frames(p, id, anim, set, f);
    tidy_if_owned(&np, id)
}

/// Lay the picture out again if the editor owns it (after any change to the frames).
pub fn tidy_if_owned(p: &Project, id: &str) -> Project {
    match assets::find(p, Kind::Sprite, id) {
        Some(s) if is_owned(&s.v) => relayout(p, id).unwrap_or_else(|_| p.clone()),
        _ => p.clone(),
    }
}

/// Add a frame after frame `after`: a copy of it, or blank (shade 0). In a picture the editor
/// owns, it gets its own cell; otherwise a copy shares the frame's place in the picture.
pub fn add_frame(p: &Project, id: &str, anim: &str, set: &str, after: usize, copy: bool) -> Result<Project, String> {
    let s = assets::find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    let fr = assets::frames(&s.v, anim, set);
    let f = fr.get(after).ok_or("No such frame.")?.clone();
    if fr.len() >= assets::MAX_FRAMES {
        return Err(format!("An animation has at most {} frames.", assets::MAX_FRAMES));
    }
    if !is_owned(&s.v) {
        if !copy {
            return Err("A blank frame needs room in the picture: Tidy the picture first.".into());
        }
        return Ok(assets::update_frames(p, id, anim, set, |v| v.insert(after + 1, f)));
    }
    // A new column to the right holds the new frame's pixels until the layout is redone.
    let src = s.source().to_owned();
    let img = gc_studio::image::decode_png(p.files.get(&src).ok_or("The picture is missing.")?)?;
    let (fx, fy, fw, fh) = assets::frame_rect(&f, None);
    let (w, h) = (img.w + fw, img.h.max(fh));
    let mut out = Rgba { w, h, px: vec![[0, 0, 0, 0]; w * h] };
    for y in 0..img.h {
        for x in 0..img.w {
            out.px[y * w + x] = img.px[y * img.w + x];
        }
    }
    if copy {
        for y in 0..fh {
            for x in 0..fw {
                if fx + x < img.w && fy + y < img.h {
                    out.px[y * w + img.w + x] = img.px[(fy + y) * img.w + fx + x];
                }
            }
        }
    }
    let mut nf = f.clone();
    nf["rect"] = json!({ "x": img.w, "y": 0, "w": fw, "h": fh });
    if let Some(o) = nf.as_object_mut() {
        o.remove("events");
    }
    let p = p.with_file(&src, Some(gc_studio::image::encode_rgba(&out)));
    let p = assets::update_frames(&p, id, anim, set, |v| v.insert(after + 1, nf));
    relayout(&p, id)
}

/// For each frame of a set, the earlier frame of the set it's linked to (shares its place in
/// the picture with), if any.
pub fn links(s: &Value, anim: &str, set: &str) -> Vec<Option<usize>> {
    links_of(&assets::frames(s, anim, set))
}

/// The same, for a set's frames.
pub fn links_of(fr: &[Value]) -> Vec<Option<usize>> {
    let r: Vec<_> = fr.iter().map(|f| assets::frame_rect(f, None)).collect();
    (0..fr.len()).map(|i| (0..i).find(|&j| r[j] == r[i])).collect()
}

/// Copy a rect of the sprite's picture (or blank, or flipped left to right) into a new
/// column on its right; returns the project and the new rect. The layout is redone after.
fn fresh_cell(p: &Project, id: &str, rect: (usize, usize, usize, usize), fill: Fill) -> Result<(Project, Value), String> {
    let s = assets::find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    let src = s.source().to_owned();
    let img = gc_studio::image::decode_png(p.files.get(&src).ok_or("The picture is missing.")?)?;
    let (fx, fy, fw, fh) = rect;
    let (w, h) = (img.w + fw, img.h.max(fh));
    let mut out = Rgba { w, h, px: vec![[0, 0, 0, 0]; w * h] };
    for y in 0..img.h {
        for x in 0..img.w {
            out.px[y * w + x] = img.px[y * img.w + x];
        }
    }
    if fill != Fill::Blank {
        for y in 0..fh {
            for x in 0..fw {
                let sx = if fill == Fill::Flipped { fx + fw - 1 - x } else { fx + x };
                if sx < img.w && fy + y < img.h {
                    out.px[y * w + img.w + x] = img.px[(fy + y) * img.w + sx];
                }
            }
        }
    }
    Ok((p.with_file(&src, Some(gc_studio::image::encode_rgba(&out))), json!({ "x": img.w, "y": 0, "w": fw, "h": fh })))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    Blank,
    Copy,
    Flipped,
}

fn owned(p: &Project, id: &str) -> Result<Value, String> {
    let s = assets::find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    if !is_owned(&s.v) {
        return Err("Tidy the picture first, so the editor can give frames their own place in it.".into());
    }
    Ok(s.v)
}

/// Give frame `i` its own cell, a copy of the one it shares (owned pictures).
pub fn unlink(p: &Project, id: &str, anim: &str, set: &str, i: usize) -> Result<Project, String> {
    let s = owned(p, id)?;
    let f = assets::frames(&s, anim, set).get(i).cloned().ok_or("No such frame.")?;
    let (p, rect) = fresh_cell(p, id, assets::frame_rect(&f, None), Fill::Copy)?;
    relayout(&assets::update_frames(&p, id, anim, set, |v| v[i]["rect"] = rect), id)
}

/// Give every frame of an animation that shares its place in the picture with a frame of
/// another animation or facing its own copy (after a new animation or facing is made from
/// existing frames). Links within one facing stay.
pub fn separate(p: &Project, id: &str, anim: &str) -> Project {
    let Ok(s) = owned(p, id) else { return p.clone() };
    let mut p = p.clone();
    for set in assets::sets_of(&s["animations"][anim]) {
        let n = assets::frames(&s, anim, &set).len();
        for i in 0..n {
            let Some(cur) = assets::find(&p, Kind::Sprite, id) else { return p };
            let r = assets::frame_rect(&assets::frames(&cur.v, anim, &set)[i], None);
            let shared = order(&cur.v).iter().any(|(a, st, j)| (a != anim || st != &set) && assets::frame_rect(&cur.v["animations"][a]["facings"][st][*j], None) == r);
            let earlier_here = links(&cur.v, anim, &set)[i].is_some();
            if shared && !earlier_here {
                // The first frame of this facing's group: give it a copy, and its links follow.
                let followers: Vec<usize> = (i + 1..n).filter(|&k| assets::frame_rect(&assets::frames(&cur.v, anim, &set)[k], None) == r).collect();
                if let Ok((np, rect)) = fresh_cell(&p, id, r, Fill::Copy) {
                    p = assets::update_frames(&np, id, anim, &set, |v| {
                        for k in std::iter::once(i).chain(followers) {
                            v[k]["rect"] = rect.clone();
                        }
                    });
                }
            }
        }
    }
    relayout(&p, id).unwrap_or(p)
}

/// Move frame `from` to before position `to` (0..=the number of frames).
pub fn move_to(p: &Project, id: &str, anim: &str, set: &str, from: usize, to: usize) -> Project {
    edit_frames(p, id, anim, set, |v| {
        if from < v.len() && to <= v.len() {
            let f = v.remove(from);
            v.insert(if to > from { to - 1 } else { to }, f);
        }
    })
}

/// Where frame `from` ends up when moved before `to`.
pub fn landing(from: usize, to: usize) -> usize {
    if to > from { to - 1 } else { to }
}

/// Put a copy of frame `from` before position `to`: linked (sharing its place in the
/// picture, so drawing on one draws on both) or its own copy (owned pictures; elsewhere a
/// copy is linked).
pub fn copy_to(p: &Project, id: &str, anim: &str, set: &str, from: usize, to: usize, linked: bool) -> Result<Project, String> {
    let s = assets::find(p, Kind::Sprite, id).ok_or("The sprite is gone.")?;
    let fr = assets::frames(&s.v, anim, set);
    let mut f = fr.get(from).cloned().ok_or("No such frame.")?;
    if fr.len() >= assets::MAX_FRAMES {
        return Err(format!("An animation has at most {} frames.", assets::MAX_FRAMES));
    }
    let to = to.min(fr.len());
    if linked || !is_owned(&s.v) {
        return Ok(edit_frames(p, id, anim, set, |v| v.insert(to, f)));
    }
    let (p, rect) = fresh_cell(p, id, assets::frame_rect(&f, None), Fill::Copy)?;
    f["rect"] = rect;
    if let Some(o) = f.as_object_mut() {
        o.remove("events");
    }
    relayout(&assets::update_frames(&p, id, anim, set, |v| v.insert(to, f)), id)
}

/// Set how long each of these frames lasts.
pub fn set_durations(p: &Project, id: &str, anim: &str, set: &str, frames: &[usize], ticks: i64) -> Project {
    assets::update_frames(p, id, anim, set, |v| {
        for &i in frames {
            if let Some(f) = v.get_mut(i) {
                f["duration"] = json!(ticks.clamp(1, 255));
            }
        }
    })
}

/// Make an animation's left facing from its right: each frame flipped, as its own copy to
/// change (for art that isn't symmetrical).
pub fn make_left(p: &Project, id: &str, anim: &str) -> Result<Project, String> {
    let s = owned(p, id)?;
    let side = assets::frames(&s, anim, "side");
    if side.is_empty() {
        return Err("It needs a right facing first: choose Down, up and right or Right in Facing.".into());
    }
    let mut p = p.clone();
    let mut left = vec![];
    for f in &side {
        let r = assets::frame_rect(f, None);
        let (np, rect) = fresh_cell(&p, id, r, Fill::Flipped)?;
        p = np;
        let mut g = f.clone();
        g["rect"] = rect;
        let ox = g["origin"]["x"].as_i64().unwrap_or(0);
        g["origin"]["x"] = json!(r.2 as i64 - 1 - ox);
        left.push(g);
    }
    let p = assets::update(&p, Kind::Sprite, id, |s| s["animations"][anim]["facings"]["left"] = Value::Array(left));
    relayout(&p, id)
}

/// Start a facing as a copy of another's frames (each its own copy to change).
pub fn copy_facing(p: &Project, id: &str, anim: &str, from: &str, to: &str) -> Result<Project, String> {
    let s = owned(p, id)?;
    let src = assets::frames(&s, anim, from);
    if src.is_empty() || from == to {
        return Ok(p.clone());
    }
    let mut p = p.clone();
    let mut out = vec![];
    let ls = links(&s, anim, from);
    for (k, f) in src.iter().enumerate() {
        let mut g = f.clone();
        match ls[k] {
            // Links within the facing stay links in the copy.
            Some(j) => g["rect"] = out.get(j).map_or(Value::Null, |o: &Value| o["rect"].clone()),
            None => {
                let (np, rect) = fresh_cell(&p, id, assets::frame_rect(f, None), Fill::Copy)?;
                p = np;
                g["rect"] = rect;
            }
        }
        out.push(g);
    }
    let p = assets::update(&p, Kind::Sprite, id, |s| s["animations"][anim]["facings"][to] = Value::Array(out));
    relayout(&p, id)
}

/// A plain figure in the light shade, for a frame of a Character facing `set` (down, up or
/// side): `step` 0 stands, 1-4 are the steps of a walk. Drawn from shapes, to draw over.
pub fn mannequin(p: &mut Pens, set: &str, step: usize) {
    let (w, h) = (p.w as i64, p.h as i64);
    let all = (0, 0, w, h);
    let b = Brush::of(1);
    let fx = |f: f32| ((w as f32 - 1.0) * f).round() as i64;
    let fy = |f: f32| ((h as f32 - 1.0) * f).round() as i64;
    // Head, body.
    paint::draw(p, all, &paint::ellipse_points((fx(0.3), 0), (fx(0.7), fy(0.3)), true), &b);
    paint::draw(p, all, &paint::rect_points((fx(0.34), fy(0.32)), (fx(0.66), fy(0.66)), true), &b);
    // How far the feet are from standing: the steps go out, together, out the other way and
    // together again.
    let swing = [0.0, 1.0, 0.0, -1.0, 0.0][step.min(4)];
    let hip = fy(0.66);
    if set == "side" {
        let s = (w as f32 * 0.18 * swing).round() as i64;
        paint::draw(p, all, &paint::line_points((fx(0.5), hip), (fx(0.5) + s, h - 1)), &b);
        paint::draw(p, all, &paint::line_points((fx(0.5), hip), (fx(0.5) - s, h - 1)), &b);
        paint::draw(p, all, &paint::line_points((fx(0.5), fy(0.38)), (fx(0.5) - s, fy(0.6))), &b);
        // An eye at the front.
        paint::put(p, all, fx(0.62), fy(0.14), 2);
    } else {
        // Seen from the front or back, a step lifts one foot.
        let lift = (h as f32 * 0.08).round().max(1.0) as i64;
        let (ll, rl) = if swing > 0.0 { (lift, 0) } else if swing < 0.0 { (0, lift) } else { (0, 0) };
        paint::draw(p, all, &paint::line_points((fx(0.42), hip), (fx(0.38), h - 1 - ll)), &b);
        paint::draw(p, all, &paint::line_points((fx(0.58), hip), (fx(0.62), h - 1 - rl)), &b);
        paint::draw(p, all, &paint::line_points((fx(0.33), fy(0.36)), (fx(0.2), fy(0.6) - rl)), &b);
        paint::draw(p, all, &paint::line_points((fx(0.67), fy(0.36)), (fx(0.8), fy(0.6) - ll)), &b);
        if set == "down" {
            paint::put(p, all, fx(0.42), fy(0.14), 2);
            paint::put(p, all, fx(0.58), fy(0.14), 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    fn build(p: &Project) {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()));
    }

    #[test]
    fn a_new_character_is_laid_out_by_the_editor() {
        let p = example();
        assert!(new_sprite(&p, "Huge", 65, 16, NewKind::Object, false).is_err());
        let (p, id) = new_sprite(&p, "Knight", 16, 24, NewKind::Character, true).unwrap();
        let s = assets::find(&p, Kind::Sprite, &id).unwrap();
        assert!(is_owned(&s.v));
        assert_eq!(assets::anim_names(&s.v), ["idle", "walk"]);
        for a in ["idle", "walk"] {
            assert_eq!(assets::sets_of(&s.v["animations"][a]), ["down", "up", "side"]);
        }
        // Rows: idle down, up, side (one frame each), then walk down, up, side (four each).
        let pens = crate::images::convert_pens(&p, &s.v).unwrap();
        assert_eq!((pens.w, pens.h), (64, 144));
        assert_eq!(s.v["animations"]["walk"]["facings"]["up"][2]["rect"], json!({ "x": 32, "y": 96, "w": 16, "h": 24 }));
        assert_eq!(s.v["animations"]["idle"]["facings"]["down"][0]["origin"], json!({ "x": 8, "y": 23 }));
        // The mannequin: in the light shade, its walk's steps differ, and nothing past a row's frames.
        let cell = |a: &str, set: &str, i: usize| {
            let (x, y, w, h) = assets::frame_rect(&s.v["animations"][a]["facings"][set][i], None);
            pens.crop(x, y, w, h)
        };
        assert!(cell("idle", "down", 0).px.contains(&1));
        assert_ne!(cell("walk", "side", 0), cell("walk", "side", 1));
        assert_ne!(cell("walk", "side", 0), cell("walk", "side", 2), "a step out each way");
        assert_eq!(cell("walk", "side", 1), cell("walk", "side", 3), "standing between them");
        assert!(pens.crop(16, 0, 48, 24).px.iter().all(|&v| v == 0), "idle has one frame a row");
        build(&p);

        // A frame added after the first walk-down frame: its own cell, and the rows follow.
        let p = add_frame(&p, &id, "walk", "down", 0, true).unwrap();
        let s = assets::find(&p, Kind::Sprite, &id).unwrap();
        let fr = assets::frames(&s.v, "walk", "down");
        assert_eq!(fr.len(), 5);
        assert_eq!(fr[1]["rect"], json!({ "x": 16, "y": 72, "w": 16, "h": 24 }));
        let pens2 = crate::images::convert_pens(&p, &s.v).unwrap();
        assert_eq!(pens2.w, 80);
        assert_eq!(pens2.crop(16, 72, 16, 24), pens2.crop(0, 72, 16, 24), "a copy");
        assert_eq!(pens2.crop(0, 96, 64, 48), pens.crop(0, 96, 64, 48), "the rows below kept");
        // A blank one, then one deleted: the picture shrinks back.
        let p = add_frame(&p, &id, "idle", "side", 0, false).unwrap();
        let s = assets::find(&p, Kind::Sprite, &id).unwrap();
        let blank = assets::frame_rect(&assets::frames(&s.v, "idle", "side")[1], None);
        let pens3 = crate::images::convert_pens(&p, &s.v).unwrap();
        assert!(pens3.crop(blank.0, blank.1, blank.2, blank.3).px.iter().all(|&v| v == 0));
        let p = edit_frames(&p, &id, "walk", "down", |v| {
            v.remove(1);
        });
        let p = edit_frames(&p, &id, "idle", "side", |v| {
            v.remove(1);
        });
        let s = assets::find(&p, Kind::Sprite, &id).unwrap();
        assert_eq!(crate::images::convert_pens(&p, &s.v).unwrap(), pens, "back as it was");
        build(&p);
    }

    #[test]
    fn objects_projectiles_and_tidying_an_imported_picture() {
        let p = example();
        let (p, obj) = new_sprite(&p, "Chest", 16, 16, NewKind::Object, false).unwrap();
        let s = assets::find(&p, Kind::Sprite, &obj).unwrap();
        assert_eq!(assets::sets_of(&s.v["animations"]["idle"]), ["all"]);
        assert_eq!(s.v["hitbox"], json!({ "x": -8, "y": -15, "w": 16, "h": 16 }));
        let (p, shot) = new_sprite(&p, "Spark", 8, 8, NewKind::Projectile, true).unwrap();
        let s = assets::find(&p, Kind::Sprite, &shot).unwrap();
        assert_eq!(assets::frames(&s.v, "idle", "all").len(), 2);
        assert!(crate::images::convert_pens(&p, &s.v).unwrap().px.iter().all(|&v| v == 0), "the template is for characters");

        // The example's hero, imported as a sheet: its frames keep their pixels when tidied,
        // and a frame used twice gets its own copy.
        let hero = "sp_hero";
        let before = assets::find(&p, Kind::Sprite, hero).unwrap();
        let pens = crate::images::convert_pens(&p, &before.v).unwrap();
        let look = |p: &Project, s: &Value| -> Vec<Pens> {
            let pens = crate::images::convert_pens(p, s).unwrap();
            order(s)
                .iter()
                .map(|(a, set, i)| {
                    let r = assets::frame_rect(&s["animations"][a]["facings"][set][*i], None);
                    pens.crop(r.0, r.1, r.2, r.3)
                })
                .collect()
        };
        let was = look(&p, &before.v);
        let p = relayout(&p, hero).unwrap();
        let after = assets::find(&p, Kind::Sprite, hero).unwrap();
        assert!(is_owned(&after.v));
        assert_eq!(look(&p, &after.v), was, "every frame looks the same");
        assert_ne!(crate::images::convert_pens(&p, &after.v).unwrap(), pens, "laid out again");
        build(&p);
    }

    /// The pens of each frame of a set.
    fn looks(p: &Project, id: &str, anim: &str, set: &str) -> Vec<Pens> {
        let s = assets::find(p, Kind::Sprite, id).unwrap().v;
        let pens = crate::images::convert_pens(p, &s).unwrap();
        assets::frames(&s, anim, set)
            .iter()
            .map(|f| {
                let r = assets::frame_rect(f, None);
                pens.crop(r.0, r.1, r.2, r.3)
            })
            .collect()
    }

    #[test]
    fn frames_are_moved_copied_linked_and_timed() {
        let (p, id) = new_sprite(&example(), "Bat", 8, 8, NewKind::Character, true).unwrap();
        let walk = looks(&p, &id, "walk", "side");
        // Moved: the first to the end, then back.
        let q = move_to(&p, &id, "walk", "side", 0, 4);
        assert_eq!(looks(&q, &id, "walk", "side"), [walk[1].clone(), walk[2].clone(), walk[3].clone(), walk[0].clone()]);
        assert_eq!(landing(0, 4), 3);
        let q = move_to(&q, &id, "walk", "side", 3, 0);
        assert_eq!(looks(&q, &id, "walk", "side"), walk);
        // A linked copy of the second frame at the end shares its cell; drawing on it draws
        // on both. An unlinked copy doesn't.
        let q = copy_to(&p, &id, "walk", "side", 1, 4, true).unwrap();
        let s = assets::find(&q, Kind::Sprite, &id).unwrap().v;
        assert_eq!(links(&s, "walk", "side"), [None, None, None, None, Some(1)]);
        let width = |q: &Project| crate::images::convert_pens(q, &assets::find(q, Kind::Sprite, &id).unwrap().v).unwrap().w;
        assert_eq!(width(&q), width(&p), "no new cell");
        let r = assets::frame_rect(&assets::frames(&s, "walk", "side")[4], None);
        let mut pens = crate::images::convert_pens(&q, &s).unwrap();
        pens.px[r.1 * pens.w + r.0] = 3;
        let q = crate::paint::save(&q, Kind::Sprite, &id, &pens).unwrap();
        let l = looks(&q, &id, "walk", "side");
        assert_eq!((l[1].at(0, 0), l[4].at(0, 0)), (3, 3));
        // Still linked after the layout is redone (a frame moved), and unlinked on request.
        let q = move_to(&q, &id, "walk", "side", 0, 2);
        let s = assets::find(&q, Kind::Sprite, &id).unwrap().v;
        assert_eq!(links(&s, "walk", "side"), [None, None, None, None, Some(0)]);
        let q = unlink(&q, &id, "walk", "side", 4).unwrap();
        assert_eq!(links(&assets::find(&q, Kind::Sprite, &id).unwrap().v, "walk", "side"), [None; 5]);
        let c = copy_to(&p, &id, "walk", "side", 0, 1, false).unwrap();
        assert_eq!(links(&assets::find(&c, Kind::Sprite, &id).unwrap().v, "walk", "side"), [None; 5]);
        assert_eq!(width(&c), width(&p) + 8, "a cell of its own");
        // Several frames timed at once.
        let q = set_durations(&p, &id, "walk", "side", &[0, 2], 20);
        let d: Vec<_> = assets::frames(&assets::find(&q, Kind::Sprite, &id).unwrap().v, "walk", "side").iter().map(|f| f["duration"].as_i64().unwrap()).collect();
        assert_eq!(d, [20, 8, 20, 8]);
        build(&q);
    }

    #[test]
    fn facings_are_made_from_each_other() {
        let (p, id) = new_sprite(&example(), "Bat", 8, 8, NewKind::Character, true).unwrap();
        let side = looks(&p, &id, "walk", "side");
        // Left from right: each frame flipped, its origin too, each its own copy.
        let q = make_left(&p, &id, "walk").unwrap();
        let s = assets::find(&q, Kind::Sprite, &id).unwrap().v;
        assert_eq!(assets::sets_of(&s["animations"]["walk"]), ["down", "up", "side", "left"]);
        let left = looks(&q, &id, "walk", "left");
        for (l, r) in left.iter().zip(&side) {
            let mut flipped = r.clone();
            crate::paint::mirror(&mut flipped, (0, 0, 8, 8), true);
            assert_eq!(*l, flipped);
        }
        assert_eq!(assets::frames(&s, "walk", "left")[0]["origin"], json!({ "x": 3, "y": 7 }), "4 from the left is 3 from the right");
        build(&q);
        // Up started as a copy of down: the same pictures, in cells of their own.
        let q = copy_facing(&p, &id, "walk", "down", "up").unwrap();
        assert_eq!(looks(&q, &id, "walk", "up"), looks(&p, &id, "walk", "down"));
        let s = assets::find(&q, Kind::Sprite, &id).unwrap().v;
        let rd = assets::frame_rect(&assets::frames(&s, "walk", "down")[0], None);
        let ru = assets::frame_rect(&assets::frames(&s, "walk", "up")[0], None);
        assert_ne!(rd, ru);
        // A new facing made by Facing shares nothing with the frames it came from.
        let q = separate(&crate::assets::set_layout(&p, &id, "idle", crate::assets::Layout::Side, true), &id, "idle");
        let s = assets::find(&q, Kind::Sprite, &id).unwrap().v;
        let rs = assets::frame_rect(&assets::frames(&s, "idle", "side")[0], None);
        let rl = assets::frame_rect(&assets::frames(&s, "idle", "left")[0], None);
        assert_ne!(rs, rl);
        assert_eq!(looks(&q, &id, "idle", "left"), looks(&q, &id, "idle", "side"));
        // Pictures the editor doesn't own are refused.
        assert!(make_left(&example(), "sp_hero", "walk").is_err());
    }

    /// An Aseprite sprite made a studio sprite: a PNG the editor lays out, each frame the
    /// same pens as the Aseprite frame it showed, origins, durations and events kept, and
    /// the cart the same on screen (the same frame pixels).
    #[test]
    fn an_aseprite_sprite_becomes_a_studio_sprite() {
        use gc_studio::aseprite::write::{CelSpec, file};
        let cel = |i: usize| {
            let px: Vec<[u8; 4]> = (0..48).map(|k| if (k + i).is_multiple_of(3) { [0, 0, 0, 255] } else if k.is_multiple_of(5) { [128, 128, 128, 255] } else { [0, 0, 0, 0] }).collect();
            vec![Some(CelSpec::Image(1, 1, 6, 8, px))]
        };
        let data = file(8, 10, &[("art", true)], &(0..4).map(cel).collect::<Vec<_>>(), &[("walk", 0, 3)]);
        let p = crate::template::blank_project("T");
        let (p, id) = assets::import_sprite(&p, "bat.aseprite", &data, (0, 0), &Value::Null).unwrap();
        let p = assets::update(&p, Kind::Sprite, &id, |s| {
            s["animations"]["walk"]["facings"]["all"][2]["events"] = json!([{ "type": "signal", "name": "flap" }]);
        });
        let before = assets::find(&p, Kind::Sprite, &id).unwrap().v;
        let (old, _) = gc_studio::source_pens("bat.aseprite", &data, &Default::default()).unwrap();
        let q = from_aseprite(&p, &id).unwrap();
        let s = assets::find(&q, Kind::Sprite, &id).unwrap().v;
        assert_eq!(s["source"], "sprites/bat.png");
        assert!(is_owned(&s));
        assert!(q.files.contains_key("sprites/bat.aseprite"), "the Aseprite file stays");
        let pens = crate::images::convert_pens(&q, &s).unwrap();
        for anim in assets::anim_names(&before) {
            for set in assets::sets_of(&before["animations"][&anim]) {
                let (a, b) = (assets::frames(&before, &anim, &set), assets::frames(&s, &anim, &set));
                assert_eq!(a.len(), b.len());
                for (fa, fb) in a.iter().zip(&b) {
                    let k = fa["sourceFrame"].as_u64().unwrap() as usize;
                    let (x, y, w, h) = assets::frame_rect(fb, None);
                    assert_eq!(pens.crop(x, y, w, h), old.crop(k * 8, 0, 8, 10), "{anim} {set}");
                    assert_eq!((&fa["origin"], &fa["duration"], &fa["events"]), (&fb["origin"], &fb["duration"], &fb["events"]));
                    assert!(fb.get("sourceFrame").is_none());
                }
            }
        }
        let (q, _) = model::add_actor(&q, "sc_start", &id, 60, 60);
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert!(from_aseprite(&q, &id).unwrap_err().contains("PNG"));
    }

}
