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
/// Writes each frame's rect into `s` and returns the picture.
fn place<T: Clone + Default>(s: &mut Value, cells: &[Grid<T>], cw: usize, ch: usize) -> Grid<T>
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
    let cols = rows.iter().map(|r| r.2).max().unwrap_or(1).max(1);
    let mut out = Grid::<T>::blank(cols * cw, rows.len().max(1) * ch);
    let mut k = 0;
    for (row, (anim, set, n)) in rows.iter().enumerate() {
        for i in 0..*n {
            let c = &cells[k];
            out.blit(c, i * cw, row * ch);
            s["animations"][anim]["facings"][set][i]["rect"] = json!({ "x": i * cw, "y": row * ch, "w": c.w(), "h": c.h() });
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
    place(s, &g, cw, ch).into()
}

/// Write the sprite's picture again as the editor's grid, each frame its own cell (a frame
/// used twice gets a copy), and mark the layout as the editor's. Colours are kept as the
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
    let (mut cw, mut ch) = (1, 1);
    for (anim, set, i) in order(&v) {
        let (x, y, w, h) = assets::frame_rect(&v["animations"][&anim]["facings"][&set][i], None);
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
    let out = place(&mut v, &cells, cw, ch);
    v["layout"] = json!("frames");
    let rgba = Rgba { w: out.w, h: out.h, px: out.px };
    Ok(p.with_file(&src, Some(gc_studio::image::encode_rgba(&rgba))).with_json(&s.path, &v))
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
}
