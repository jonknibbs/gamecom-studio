//! Stamps from the library (phase 23, milestone 5a): the Stamp tool's palette, every stamp to
//! hand by set. The game's own come first, then the studio library's sets, its objects (a
//! library sprite of the Objects kind with one frame: a tree, a bush, a rock), then My
//! library's. One from a library paints at once; the first stroke with it copies it into the
//! game's `stamps/` in the same undo step, so nothing has to be added first. A stamp's
//! see-through pixels (its PNG's alpha) leave the picture under them as it was.

use std::sync::Mutex;

use gc_studio::image::Pens;
use serde_json::Value;

use crate::library::{self, Asset};
use crate::project::Project;

/// A stamp to paint with.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// Its path in the game, where it is or will be: `stamps/grass.png`.
    pub path: String,
    pub name: String,
    pub pens: Pens,
    /// Which pixels it paints (false: see-through), row by row.
    pub mask: Vec<bool>,
    /// What the first stroke adds to the game (its PNG), when it isn't in the game yet.
    pub add: Option<Vec<u8>>,
}

impl Choice {
    /// Whether it's from a library and not in the game yet.
    pub fn from_library(&self) -> bool {
        self.add.is_some()
    }

    /// It mirrored left to right.
    pub fn flipped(&self) -> Choice {
        let (w, h) = (self.pens.w, self.pens.h);
        let mut c = self.clone();
        for y in 0..h {
            for x in 0..w {
                c.pens.px[y * w + x] = self.pens.px[y * w + w - 1 - x];
                c.mask[y * w + x] = self.mask[y * w + w - 1 - x];
            }
        }
        c
    }
}

/// A heading of the palette and its stamps.
#[derive(Clone, Debug)]
pub struct Set {
    pub heading: String,
    pub choices: Vec<Choice>,
}

/// A PNG's pens and which pixels it paints (alpha at least half).
pub fn decode(data: &[u8]) -> Option<(Pens, Vec<bool>)> {
    let img = gc_studio::image::decode_image(data).ok()?;
    let mask = img.px.iter().map(|p| p[3] >= 128).collect();
    let pens = gc_studio::image::to_pens(&img, &Default::default()).ok()?;
    Some((pens, mask))
}

/// A name from a file: `tall_grass.png` is "Tall grass".
fn name_of(file: &str) -> String {
    let stem = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".png").replace('_', " ");
    let mut c = stem.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The game's stamps.
pub fn in_game(p: &Project) -> Vec<Choice> {
    crate::assets::stamps(p)
        .into_iter()
        .filter_map(|s| {
            let (pens, mask) = decode(p.files.get(&s.path)?)?;
            Some(Choice { name: s.name, path: s.path, pens, mask, add: None })
        })
        .collect()
}

/// An object sprite's picture as a stamp: its one frame, pen 0 see-through. None for a
/// sprite with more than one frame (it does something: a chest that opens, a torch).
fn object(a: &Asset) -> Option<Choice> {
    let json = library::json(a)?;
    let frames: Vec<&Value> = json["animations"].as_object()?.values().flat_map(|an| an["facings"].as_object().into_iter().flat_map(|f| f.values())).flat_map(|l| l.as_array().into_iter().flatten()).collect();
    let [frame] = frames[..] else { return None };
    let (f, _) = a.files.iter().find(|(f, _)| f.ends_with(".png"))?;
    let img = gc_studio::image::decode_image(&library::bytes(a, f)?).ok()?;
    let (rx, ry, rw, rh) = crate::assets::frame_rect(frame, None);
    if rx + rw > img.w || ry + rh > img.h {
        return None;
    }
    let all = gc_studio::image::to_pens(&img, &Default::default()).ok()?;
    let pens = all.crop(rx, ry, rw, rh);
    let mask: Vec<bool> = (0..rh).flat_map(|y| (0..rw).map(move |x| (x, y))).map(|(x, y)| img.px[(ry + y) * img.w + rx + x][3] >= 128).collect();
    // Kept with its see-through pixels.
    let mut png = gc_studio::image::Rgba { w: rw, h: rh, px: vec![[0; 4]; rw * rh] };
    for (i, px) in png.px.iter_mut().enumerate() {
        *px = img.px[(ry + i / rw) * img.w + rx + i % rw];
        if !mask[i] {
            *px = [255, 255, 255, 0];
        }
    }
    let slug = a.local.rsplit('/').next().unwrap_or(&a.local);
    Some(Choice { path: format!("stamps/{slug}.png"), name: a.name.clone(), pens, mask, add: Some(gc_studio::image::encode_rgba(&png)) })
}

/// The libraries' sets, studio's first: each stamp set, then the objects; then My
/// library's the same way.
fn library_sets() -> Vec<Set> {
    static CACHE: Mutex<Option<(usize, Vec<Set>)>> = Mutex::new(None);
    let g = library::generation();
    if let Some((at, sets)) = &*CACHE.lock().unwrap()
        && *at == g
    {
        return sets.clone();
    }
    let all = library::assets();
    let mut out = vec![];
    for mine in [false, true] {
        let from = if mine { "My library" } else { "Library" };
        for a in all.iter().filter(|a| a.mine == mine && a.kind == "stamps") {
            let choices = a
                .files
                .iter()
                .filter(|(f, _)| f.ends_with(".png"))
                .filter_map(|(f, to)| {
                    let data = library::bytes(a, f)?;
                    let (pens, mask) = decode(&data)?;
                    Some(Choice { path: to.clone(), name: name_of(f), pens, mask, add: Some(data) })
                })
                .collect();
            out.push(Set { heading: format!("{from} · {}", a.name), choices });
        }
        let objects: Vec<Choice> = all.iter().filter(|a| a.mine == mine && a.kind == "sprite" && a.category.as_deref() == Some("object")).filter_map(object).collect();
        if !objects.is_empty() {
            out.push(Set { heading: format!("{from} · Objects"), choices: objects });
        }
    }
    *CACHE.lock().unwrap() = Some((g, out.clone()));
    out
}

/// Every stamp to hand: the game's, then the libraries' the game hasn't got (by path), each
/// set under its heading; only those whose name or set has `search` in it (any case).
pub fn palette(p: &Project, search: &str) -> Vec<Set> {
    let s = search.trim().to_lowercase();
    let hit = |heading: &str, c: &Choice| s.is_empty() || c.name.to_lowercase().contains(&s) || heading.to_lowercase().contains(&s);
    let mut out = vec![Set { heading: "In the game".into(), choices: in_game(p) }];
    out.extend(library_sets().into_iter().map(|mut set| {
        set.choices.retain(|c| !p.files.contains_key(&c.path));
        set
    }));
    for set in &mut out {
        let h = set.heading.clone();
        set.choices.retain(|c| hit(&h, c));
    }
    out.retain(|set| !set.choices.is_empty());
    out
}

/// The stamp at `path`: the game's, or a library's the game hasn't got.
pub fn find(p: &Project, path: &str) -> Option<Choice> {
    if p.files.contains_key(path) {
        return in_game(p).into_iter().find(|c| c.path == path);
    }
    library_sets().into_iter().flat_map(|s| s.choices).find(|c| c.path == path)
}

/// `p` with the stamp in the game, if it came from a library: what the first stroke does.
pub fn bring(p: &Project, c: &Choice) -> Project {
    match &c.add {
        Some(data) if !p.files.contains_key(&c.path) => p.with_file(&c.path, Some(data.clone())),
        _ => p.clone(),
    }
}

/// Where a stamp's top-left goes for the pointer at `px`: centred on it, then onto the grid
/// of `snap` pixels (0: none).
pub fn place(px: (i64, i64), (w, h): (usize, usize), snap: i64) -> (i64, i64) {
    let (x, y) = (px.0 - w as i64 / 2, px.1 - h as i64 / 2);
    if snap <= 0 {
        return (x, y);
    }
    let g = |v: i64| (v + snap / 2).div_euclid(snap) * snap;
    (g(x), g(y))
}

/// Paint stamp `c` with its top-left at `at`, its see-through pixels left as they were.
pub fn paint(dst: &mut Pens, area: crate::paint::Area, c: &Choice, at: (i64, i64)) {
    for y in 0..c.pens.h {
        for x in 0..c.pens.w {
            if c.mask[y * c.pens.w + x] {
                crate::paint::put(dst, area, at.0 + x as i64, at.1 + y as i64, c.pens.px[y * c.pens.w + x]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    #[test]
    fn the_palette_has_the_game_s_then_the_library_s() {
        let p = blank_project("T");
        let sets = palette(&p, "");
        let headings: Vec<&str> = sets.iter().map(|s| s.heading.as_str()).collect();
        assert!(!headings.contains(&"In the game"), "a new game has no stamps: {headings:?}");
        assert!(headings.contains(&"Library · Outdoors"), "{headings:?}");
        let objects = sets.iter().find(|s| s.heading == "Library · Objects").expect("the objects");
        let names: Vec<&str> = objects.choices.iter().map(|c| c.name.as_str()).collect();
        for n in ["Tree", "Bush", "Rock", "Sign", "Crate", "Barrel"] {
            assert!(names.contains(&n), "{n}: {names:?}");
        }
        assert!(!names.contains(&"Chest") && !names.contains(&"Torch"), "those with more frames do something: {names:?}");
        // A tree is see-through round its edges.
        let tree = objects.choices.iter().find(|c| c.name == "Tree").unwrap();
        assert!(tree.mask.iter().any(|m| !m) && tree.mask.iter().any(|m| *m));

        // Brought into the game: listed there, no more under the library.
        let grass = find(&p, "stamps/grass.png").expect("the library's grass");
        let q = bring(&p, &grass);
        let sets = palette(&q, "");
        assert_eq!(sets[0].heading, "In the game");
        assert_eq!(sets[0].choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["grass"]);
        assert!(!sets.iter().skip(1).flat_map(|s| &s.choices).any(|c| c.path == "stamps/grass.png"));
        assert_eq!(find(&q, "stamps/grass.png").unwrap().pens, grass.pens);
        // The tree, brought in, keeps its see-through pixels.
        let q = bring(&q, tree);
        assert_eq!(find(&q, "stamps/tree.png").unwrap().mask, tree.mask);

        // A search: names and sets.
        let found = palette(&p, "TREE");
        assert_eq!(found.iter().flat_map(|s| &s.choices).map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Tree"]);
        assert!(palette(&p, "cave").iter().all(|s| s.heading.contains("Cave") || s.choices.iter().all(|c| c.name.to_lowercase().contains("cave"))));
    }

    #[test]
    fn stamps_paint_their_own_pixels_snapped_and_flipped() {
        let mut c = Choice { path: "s".into(), name: "s".into(), pens: Pens::new(2, 1), mask: vec![true, false], add: None };
        c.pens.px = vec![3, 2];
        let mut dst = Pens::new(4, 2);
        dst.px = vec![1; 8];
        paint(&mut dst, (0, 0, 4, 2), &c, (1, 1));
        assert_eq!(dst.px, [1, 1, 1, 1, 1, 3, 1, 1], "the see-through pixel leaves the picture");
        let f = c.flipped();
        assert_eq!((f.pens.px.clone(), f.mask.clone()), (vec![2, 3], vec![false, true]));
        assert_eq!(place((13, 13), (16, 16), 0), (5, 5));
        assert_eq!(place((13, 13), (16, 16), 8), (8, 8));
        assert_eq!(place((10, 3), (16, 16), 16), (0, 0));
        assert_eq!(place((-1, -1), (8, 8), 8), (-8, -8));
    }
}
