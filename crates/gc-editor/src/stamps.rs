//! Stamps from the library (phase 23, milestone 5a): the Stamp tool's palette, every stamp to
//! hand by set. The game's own come first, then the studio library's sets, its objects (a
//! library sprite of the Objects kind with one frame: a tree, a bush, a rock), then My
//! library's. One from a library paints at once; the first stroke with it copies it into the
//! game's `stamps/` in the same undo step, so nothing has to be added first. A stamp's
//! see-through pixels (its PNG's alpha) leave the picture under them as it was.
//!
//! A stamp can bring walls: a row of cells per 8 pixels of it, as a scene's collision writes
//! them (`#` solid, `-` one-way, `H` ladder), in `stamps/<name>.json` beside its picture (a
//! library set's in its `asset.json`, an object's from its sprite's hitbox). Stamping in a
//! background shown with a scene's walls paints them into that scene's collision too.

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
    /// The walls it brings, a row per 8 pixels (empty: none).
    pub walls: Vec<String>,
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
        c.walls = self.walls.iter().map(|r| r.chars().rev().collect()).collect();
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
            let walls = walls_of(p, &s.path);
            Some(Choice { name: s.name, path: s.path, pens, mask, add: None, walls })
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
    // Its walls: the cells its hitbox covers at least half of.
    let hb = &json["hitbox"];
    let g = |k: &str| hb[k].as_i64().unwrap_or(0) as i32;
    let origin = (frame["origin"]["x"].as_i64().unwrap_or(0) as i32, frame["origin"]["y"].as_i64().unwrap_or(0) as i32);
    let (cols, rows) = (rw.div_ceil(8), rh.div_ceil(8));
    let solid = if hb.is_object() { gc_studio::props::wall_cells((g("x"), g("y"), g("w"), g("h")), origin, false, cols, rows) } else { vec![] };
    let walls = if solid.is_empty() { vec![] } else { (0..rows).map(|r| (0..cols).map(|c| if solid.contains(&(c, r)) { '#' } else { '.' }).collect()).collect() };
    let slug = a.local.rsplit('/').next().unwrap_or(&a.local);
    Some(Choice { path: format!("stamps/{slug}.png"), name: a.name.clone(), pens, mask, add: Some(gc_studio::image::encode_rgba(&png)), walls })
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
            let said = library::project_of(a).read_json(&format!("{}/asset.json", a.local)).map_or(Value::Null, |v| v["stamps"].clone());
            let choices = a
                .files
                .iter()
                .filter(|(f, _)| f.ends_with(".png"))
                .filter_map(|(f, to)| {
                    let data = library::bytes(a, f)?;
                    let (pens, mask) = decode(&data)?;
                    Some(Choice { path: to.clone(), name: name_of(f), pens, mask, add: Some(data), walls: rows(&said[f.as_str()]["walls"]) })
                })
                .collect();
            out.push(Set { heading: format!("{from} · {}", a.name), choices });
        }
        // An object named as a set's stamp is (the Rock): `_object` after its name in the game.
        let taken: Vec<String> = all.iter().filter(|a| a.kind == "stamps").flat_map(|a| a.files.iter().map(|(_, to)| to.clone())).collect();
        let objects: Vec<Choice> = all
            .iter()
            .filter(|a| a.mine == mine && a.kind == "sprite" && a.category.as_deref() == Some("object"))
            .filter_map(object)
            .map(|mut c| {
                if taken.contains(&c.path) {
                    c.path = format!("{}_object.png", c.path.trim_end_matches(".png"));
                }
                c
            })
            .collect();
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

/// `p` with the stamp in the game, walls and all, if it came from a library: what the first
/// stroke does.
pub fn bring(p: &Project, c: &Choice) -> Project {
    match &c.add {
        Some(data) if !p.files.contains_key(&c.path) => set_walls(&p.with_file(&c.path, Some(data.clone())), &c.path, &c.walls),
        _ => p.clone(),
    }
}

/// The file beside a stamp's picture that says its walls.
pub fn beside(path: &str) -> String {
    format!("{}.json", path.trim_end_matches(".png"))
}

/// Rows of wall cells, from JSON (anything else: none).
fn rows(v: &Value) -> Vec<String> {
    v.as_array().map_or(vec![], |a| a.iter().filter_map(|r| r.as_str().map(str::to_owned)).collect())
}

/// The walls of the game's stamp at `path`.
pub fn walls_of(p: &Project, path: &str) -> Vec<String> {
    p.read_json(&beside(path)).map_or(vec![], |v| rows(&v["walls"]))
}

/// The game's stamp at `path` given `walls` (none, or all open: its file beside goes).
pub fn set_walls(p: &Project, path: &str, walls: &[String]) -> Project {
    if walls.iter().all(|r| r.chars().all(|c| c == '.')) {
        return if p.files.contains_key(&beside(path)) { p.with_file(&beside(path), None) } else { p.clone() };
    }
    p.with_json(&beside(path), &serde_json::json!({ "format": "gcs-stamp", "version": 1, "walls": walls }))
}

/// The blank walls a stamp of `w` by `h` pixels can have: a `.` for each of its cells.
pub fn open_walls((w, h): (usize, usize)) -> Vec<String> {
    vec![".".repeat(w.div_ceil(8).max(1)); h.div_ceil(8).max(1)]
}

/// A stamp's walls with the cell at (col, row) the next of open, solid, one-way and ladder
/// (solid and open only when not `platformer`).
pub fn cycle(walls: &[String], (w, h): (usize, usize), (col, row): (usize, usize), platformer: bool) -> Vec<String> {
    let mut out: Vec<Vec<char>> = if walls.is_empty() { open_walls((w, h)) } else { walls.to_vec() }.iter().map(|r| r.chars().collect()).collect();
    if let Some(c) = out.get_mut(row).and_then(|r| r.get_mut(col)) {
        *c = match (*c, platformer) {
            ('.', _) => '#',
            ('#', true) => '-',
            ('-', true) => 'H',
            _ => '.',
        };
    }
    out.into_iter().map(|r| r.into_iter().collect()).collect()
}

/// The scene cells (column, row, cell) a stamp's walls land on with its top-left at `at`:
/// each of its cells goes to the scene's cell its middle is in. One-way and ladder cells
/// only in a platformer.
pub fn wall_marks(c: &Choice, at: (i64, i64), (cols, rows): (usize, usize), platformer: bool) -> Vec<(usize, usize, char)> {
    let mut out = vec![];
    for (r, row) in c.walls.iter().enumerate() {
        for (k, ch) in row.chars().enumerate() {
            if ch == '.' || (!platformer && ch != '#') {
                continue;
            }
            let (x, y) = ((at.0 + k as i64 * 8 + 4).div_euclid(8), (at.1 + r as i64 * 8 + 4).div_euclid(8));
            if (0..cols as i64).contains(&x) && (0..rows as i64).contains(&y) {
                out.push((x as usize, y as usize, ch));
            }
        }
    }
    out
}

/// A scene's collision rows with `marks` painted in.
pub fn paint_walls(collision: &[String], marks: &[(usize, usize, char)]) -> Vec<String> {
    let mut g: Vec<Vec<char>> = collision.iter().map(|r| r.chars().collect()).collect();
    for &(x, y, ch) in marks {
        if let Some(c) = g.get_mut(y).and_then(|r| r.get_mut(x)) {
            *c = ch;
        }
    }
    g.into_iter().map(|r| r.into_iter().collect()).collect()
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
        // The Rock object isn't the Cave's rock stamp.
        let paths: Vec<&str> = sets.iter().flat_map(|s| &s.choices).map(|c| c.path.as_str()).collect();
        assert_eq!(paths.len(), paths.iter().collect::<std::collections::HashSet<_>>().len(), "{paths:?}");
        assert!(paths.contains(&"stamps/rock_object.png") && paths.contains(&"stamps/rock.png"));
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
    fn stamps_bring_their_walls() {
        let p = blank_project("T");
        let rock = find(&p, "stamps/rock.png").unwrap();
        assert_eq!(rock.walls, ["#"]);
        assert_eq!(find(&p, "stamps/plank.png").unwrap().walls, ["-"]);
        assert!(find(&p, "stamps/grass.png").unwrap().walls.is_empty());
        // An object's: the cells its hitbox covers, at its foot.
        let tree = find(&p, "stamps/tree.png").unwrap();
        assert!(tree.walls.last().unwrap().contains('#') && !tree.walls[0].contains('#'), "{:?}", tree.walls);

        // Brought in: beside its picture; renamed, they follow; all open, the file goes.
        let q = bring(&p, &rock);
        assert_eq!(walls_of(&q, "stamps/rock.png"), ["#"]);
        assert_eq!(q.read_json("stamps/rock.json").unwrap()["format"], "gcs-stamp");
        assert_eq!(find(&q, "stamps/rock.png").unwrap().walls, ["#"]);
        let (q, new) = crate::assets::rename_stamp(&q, "stamps/rock.png", "Boulder").unwrap();
        assert_eq!(walls_of(&q, &new), ["#"]);
        assert!(!q.files.contains_key("stamps/rock.json"));
        let q = set_walls(&q, &new, &cycle(&walls_of(&q, &new), (8, 8), (0, 0), false));
        assert!(!q.files.contains_key(&beside(&new)), "open: no file");
        assert!(!bring(&p, &find(&p, "stamps/grass.png").unwrap()).files.contains_key("stamps/grass.json"));

        // Cycling a cell: open, solid, one-way, ladder (the last two for platformers).
        let w = cycle(&[], (16, 8), (1, 0), true);
        assert_eq!(w, [".#"]);
        let w = cycle(&w, (16, 8), (1, 0), true);
        assert_eq!(w, [".-"]);
        assert_eq!(cycle(&cycle(&w, (16, 8), (1, 0), true), (16, 8), (1, 0), true), [".."]);
        assert_eq!(cycle(&[".#".into()], (16, 8), (1, 0), false), [".."]);
    }

    #[test]
    fn a_stamp_s_walls_land_on_the_scene_s_cells() {
        let c = Choice { path: "s".into(), name: "s".into(), pens: Pens::new(16, 16), mask: vec![true; 256], add: None, walls: vec!["#.".into(), "-H".into()] };
        // On the grid: cell for cell.
        assert_eq!(wall_marks(&c, (16, 8), (25, 20), true), [(2, 1, '#'), (2, 2, '-'), (3, 2, 'H')]);
        // Off it: the cell each cell's middle is in.
        assert_eq!(wall_marks(&c, (13, 11), (25, 20), true), [(2, 1, '#'), (2, 2, '-'), (3, 2, 'H')]);
        // Not a platformer: solid only. Off the scene: dropped.
        assert_eq!(wall_marks(&c, (16, 8), (25, 20), false), [(2, 1, '#')]);
        assert_eq!(wall_marks(&c, (-12, 8), (25, 20), true), [(0, 2, 'H')]);
        // Flipped, the walls too.
        assert_eq!(c.flipped().walls, [".#", "H-"]);
        let rows = vec!["....".to_owned(); 3];
        assert_eq!(paint_walls(&rows, &[(1, 0, '#'), (3, 2, 'H'), (9, 9, '#')]), [".#..", "....", "...H"]);
    }

    #[test]
    fn stamps_paint_their_own_pixels_snapped_and_flipped() {
        let mut c = Choice { path: "s".into(), name: "s".into(), pens: Pens::new(2, 1), mask: vec![true, false], add: None, walls: vec![] };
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
