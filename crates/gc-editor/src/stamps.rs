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
//!
//! A stamp can have variants (grass with its tufts in other places, stones): pictures of
//! one size side by side in its PNG, and `variants` (how many) beside its walls. Each stamp
//! painted is one of them, chosen by where it lands, so a field doesn't look tiled and the
//! ghost shows the one a click paints; a pattern fill chooses one a tile.
//!
//! The pattern brush paints a stamp as a ground pattern: each pixel under the brush takes
//! the pattern's pixel for its place, tiled from the picture's top-left (and the tile's
//! variant), so strokes line up with each other and with a pattern fill, seamlessly.
//!
//! A terrain (a path, water, a cave's edge) is a stamp marked `terrain`, its picture a sheet
//! of 5 by 3 cells of one size: a 3x3 block (the outer corners, the edges, the middle) and,
//! beside it, a 2x2 block of the inner corners round a hole. The terrain brush paints whole
//! cells on that grid, and every cell is drawn as four quarters, each picked by the three
//! cells beside that quarter: the middle, an edge, an outer or an inner corner. So any shape
//! works, a one-cell path and diagonals too, and painting a cell redraws its neighbours. A
//! terrain's `ground` (a stamp, as a pattern) fills its see-through pixels and the cells it's
//! erased from. Which cells are terrain is read from the picture (each quarter one of the
//! terrain's), so nothing more is kept: drawn over by hand, a cell isn't terrain any more.
//! A terrain's `walls` is one cell: the wall each cell painted gives the scene shown (a pond
//! or a rock face solid), and erasing it opens them again.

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
    /// The walls it brings, a row per 8 pixels of one variant (empty: none).
    pub walls: Vec<String>,
    /// How many pictures side by side in `pens`, at least 1.
    pub variants: usize,
    /// It's a terrain: each picture a sheet of 5 by 3 cells (`terrain_cell`).
    pub terrain: bool,
    /// A terrain's ground: the game path of the stamp painted round it.
    pub ground: Option<String>,
}

impl Choice {
    /// Whether it's from a library and not in the game yet.
    pub fn from_library(&self) -> bool {
        self.add.is_some()
    }

    /// The size of one of its pictures.
    pub fn size(&self) -> (usize, usize) {
        (self.pens.w / self.variants.max(1), self.pens.h)
    }

    /// Its variant `k`, alone.
    pub fn piece(&self, k: usize) -> Choice {
        let (w, h) = self.size();
        let x0 = (k % self.variants.max(1)) * w;
        let mask = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| self.mask[y * self.pens.w + x0 + x]).collect();
        Choice { pens: self.pens.crop(x0, 0, w, h), mask, variants: 1, ..self.clone() }
    }

    /// The variant painted with its top-left at `at`: `fixed`, or one chosen by the place.
    pub fn pick(&self, at: (i64, i64), fixed: Option<usize>) -> Choice {
        self.piece(fixed.unwrap_or_else(|| variant_at(at, self.variants)))
    }

    /// It mirrored left to right (each variant in its place).
    pub fn flipped(&self) -> Choice {
        let (w, h) = (self.pens.w, self.pens.h);
        let pw = self.size().0.max(1);
        let mut c = self.clone();
        for y in 0..h {
            for x in 0..w {
                let from = x / pw * pw + pw - 1 - x % pw;
                c.pens.px[y * w + x] = self.pens.px[y * w + from];
                c.mask[y * w + x] = self.mask[y * w + from];
            }
        }
        c.walls = self.walls.iter().map(|r| r.chars().rev().collect()).collect();
        c
    }
}

/// The variant (of `n`) a stamp with its top-left at `at` paints: the same place always the
/// same one, neighbours scattered.
pub fn variant_at(at: (i64, i64), n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    let mut h = (at.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (at.1 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h % n as u64) as usize
}

/// Pattern fill with a stamp: the area of one shade at `at` filled with it, tiled from the
/// picture's top-left, each tile a variant (`fixed`, or by its place).
pub fn pattern_fill(p: &mut Pens, area: crate::paint::Area, at: (i64, i64), c: &Choice, fixed: Option<usize>) {
    let (w, h) = c.size();
    if w == 0 || h == 0 {
        return;
    }
    let pieces: Vec<Choice> = (0..c.variants.max(1)).map(|k| c.piece(k)).collect();
    for (x, y) in crate::paint::fill_region(p, area, at) {
        let (tx, ty) = ((x / w) * w, (y / h) * h);
        let piece = &pieces[fixed.unwrap_or_else(|| variant_at((tx as i64, ty as i64), pieces.len())) % pieces.len()];
        p.px[y * p.w + x] = piece.pens.at(x % w, y % h);
    }
}

/// The pattern brush's sizes, in pixels.
pub const BRUSH_SIZES: [i64; 5] = [1, 2, 3, 8, 16];

/// The pixel of stamp `c`'s pattern at picture pixel (x, y): tiled from the picture's
/// top-left, the tile's variant (`fixed`, or by its place); None where it's see-through.
pub fn pattern_at(c: &Choice, (x, y): (i64, i64), fixed: Option<usize>) -> Option<u8> {
    let (w, h) = c.size();
    if w == 0 || h == 0 {
        return None;
    }
    let (w, h) = (w as i64, h as i64);
    let tile = (x.div_euclid(w) * w, y.div_euclid(h) * h);
    let k = fixed.unwrap_or_else(|| variant_at(tile, c.variants)) % c.variants.max(1);
    let i = y.rem_euclid(h) as usize * c.pens.w + k * w as usize + x.rem_euclid(w) as usize;
    c.mask[i].then(|| c.pens.px[i])
}

/// The pattern brush at (x, y): a square of `size` pixels centred on it, painted with the
/// pattern (its see-through pixels left as they were).
pub fn pattern_dab(p: &mut Pens, area: crate::paint::Area, c: &Choice, fixed: Option<usize>, (x, y): (i64, i64), size: i64) {
    let lo = -(size.max(1) - 1) / 2;
    for dy in lo..lo + size.max(1) {
        for dx in lo..lo + size.max(1) {
            if let Some(pen) = pattern_at(c, (x + dx, y + dy), fixed) {
                crate::paint::put(p, area, x + dx, y + dy, pen);
            }
        }
    }
}

/// The pattern brush along a stroke from `from` to `to` (every pixel between).
pub fn pattern_line(p: &mut Pens, area: crate::paint::Area, c: &Choice, fixed: Option<usize>, from: (i64, i64), to: (i64, i64), size: i64) {
    for pt in crate::paint::line_points(from, to) {
        pattern_dab(p, area, c, fixed, pt, size);
    }
}

/// A terrain's cell size, if `c` is one and its picture is a sheet of 5 by 3 square cells
/// of an even size.
pub fn terrain_cell(c: &Choice) -> Option<i64> {
    let (w, h) = c.size();
    let n = w / 5;
    (c.terrain && n >= 2 && n.is_multiple_of(2) && w == 5 * n && h == 3 * n).then_some(n as i64)
}

/// Whether a picture of `size` pixels can be a terrain's sheet.
pub fn terrain_sheet((w, h): (usize, usize)) -> bool {
    let n = w / 5;
    n >= 2 && n.is_multiple_of(2) && w == 5 * n && h == 3 * n
}

/// The cell of a terrain of cell size `n` the pixel is in.
pub fn terrain_at((x, y): (i64, i64), n: i64) -> (i64, i64) {
    (x.div_euclid(n), y.div_euclid(n))
}

/// Where in a terrain's sheet (one picture's) the quarter `q` (0 or 1 each way: which half
/// of the cell) comes from, given whether the cells beside it that way are terrain: across
/// (`hor`), up or down (`ver`) and on the diagonal (`dia`).
fn quarter_from(n: i64, (qx, qy): (i64, i64), hor: bool, ver: bool, dia: bool) -> (i64, i64) {
    let half = n / 2;
    let (dx, dy) = (qx * 2 - 1, qy * 2 - 1);
    let piece = |cx: i64, cy: i64| (cx * n + qx * half, cy * n + qy * half);
    match (hor, ver, dia) {
        (true, true, true) => piece(1, 1),
        // The inner corners: the quarter of the hole block on the hole's other side.
        (true, true, false) => (4 * n - qx * half, n - qy * half),
        (true, false, _) => piece(1, 1 + dy),
        (false, true, _) => piece(1 + dx, 1),
        (false, false, _) => piece(1 + dx, 1 + dy),
    }
}

/// The quarters a quarter can be: each place in a sheet it may come from.
fn quarter_choices(n: i64, q: (i64, i64)) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = [(true, true, true), (true, true, false), (true, false, false), (false, true, false), (false, false, false)].iter().map(|&(h, v, d)| quarter_from(n, q, h, v, d)).collect();
    out.dedup();
    out
}

/// Whether the picture's `half`-pixel quarter with its top-left at `at` is the sheet's at
/// `src` (in `t.pens`, its variant's): its painted pixels equal (and, with a ground, its
/// see-through ones the ground). And whether that quarter of the sheet paints anything.
fn quarter_is(p: &Pens, area: crate::paint::Area, t: &Choice, ground: Option<&Choice>, at: (i64, i64), half: i64, src: (i64, i64)) -> (bool, bool) {
    let mut paints = false;
    for y in 0..half {
        for x in 0..half {
            let (px, py) = (at.0 + x, at.1 + y);
            if !crate::paint::inside(p, area, px, py) {
                continue;
            }
            let i = (src.1 + y) as usize * t.pens.w + (src.0 + x) as usize;
            let want = if t.mask[i] {
                paints = true;
                Some(t.pens.px[i])
            } else {
                ground.and_then(|g| pattern_at(g, (px, py), None))
            };
            if want.is_some_and(|v| v != crate::paint::get(p, px, py)) {
                return (false, paints);
            }
        }
    }
    (true, paints)
}

/// Whether `cell` of the picture is terrain `t`: each of its quarters one the terrain draws
/// there, and something of the terrain's painted.
pub fn is_terrain(p: &Pens, area: crate::paint::Area, t: &Choice, ground: Option<&Choice>, cell: (i64, i64)) -> bool {
    let Some(n) = terrain_cell(t) else { return false };
    let k = variant_at((cell.0 * n, cell.1 * n), t.variants);
    let x0 = (k * t.size().0) as i64;
    let mut paints = false;
    for q in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let mut ok = false;
        let at = (cell.0 * n + q.0 * n / 2, cell.1 * n + q.1 * n / 2);
        for src in quarter_choices(n, q) {
            let (is, p2) = quarter_is(p, area, t, ground, at, n / 2, (x0 + src.0, src.1));
            if is {
                ok = true;
                paints |= p2;
            }
        }
        if !ok {
            return false;
        }
    }
    paints
}

/// Paint terrain `t` on `cells` (`on`), or take it off them (painting its ground there),
/// redrawing the cells round them to fit. Cells beyond the picture's edge count as the
/// cell beside them, so a path runs off the edge.
pub fn paint_terrain(p: &mut Pens, area: crate::paint::Area, t: &Choice, ground: Option<&Choice>, cells: &[(i64, i64)], on: bool) {
    let Some(n) = terrain_cell(t) else { return };
    let half = n / 2;
    let (w, _) = t.size();
    let (lo, hi) = ((area.0.div_euclid(n), area.1.div_euclid(n)), ((area.0 + area.2 - 1).div_euclid(n), (area.1 + area.3 - 1).div_euclid(n)));
    let clamp = |c: (i64, i64)| (c.0.clamp(lo.0, hi.0), c.1.clamp(lo.1, hi.1));
    let cells: Vec<(i64, i64)> = cells.iter().map(|&c| clamp(c)).collect();
    // Which cells are terrain, near enough to matter: read first, then changed.
    let mut known: std::collections::HashMap<(i64, i64), bool> = std::collections::HashMap::new();
    for &(cx, cy) in &cells {
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                let c = clamp((x, y));
                known.entry(c).or_insert_with(|| is_terrain(p, area, t, ground, c));
            }
        }
    }
    for &c in &cells {
        known.insert(c, on);
    }
    let is = |c: (i64, i64)| known.get(&clamp(c)).copied().unwrap_or(false);
    let mut redraw: Vec<(i64, i64)> = cells.iter().flat_map(|&(cx, cy)| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (cx + dx, cy + dy)))).map(clamp).collect();
    redraw.sort_unstable();
    redraw.dedup();
    for c in redraw {
        if !is(c) {
            // Taken off: the ground (left as it was without one).
            if cells.contains(&c)
                && let Some(g) = ground
            {
                for y in c.1 * n..(c.1 + 1) * n {
                    for x in c.0 * n..(c.0 + 1) * n {
                        if let Some(v) = pattern_at(g, (x, y), None) {
                            crate::paint::put(p, area, x, y, v);
                        }
                    }
                }
            }
            continue;
        }
        let k = variant_at((c.0 * n, c.1 * n), t.variants);
        for q in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (dx, dy) = (q.0 * 2 - 1, q.1 * 2 - 1);
            let src = quarter_from(n, q, is((c.0 + dx, c.1)), is((c.0, c.1 + dy)), is((c.0 + dx, c.1 + dy)));
            for y in 0..half {
                for x in 0..half {
                    let (px, py) = (c.0 * n + q.0 * half + x, c.1 * n + q.1 * half + y);
                    let i = (src.1 + y) as usize * t.pens.w + k * w + (src.0 + x) as usize;
                    let v = if t.mask[i] { Some(t.pens.px[i]) } else { ground.and_then(|g| pattern_at(g, (px, py), None)) };
                    if let Some(v) = v {
                        crate::paint::put(p, area, px, py, v);
                    }
                }
            }
        }
    }
}

/// Whether a stamp is ground to paint a pattern with (grass, a path, a floor): not a
/// terrain, and every pixel painted.
pub fn is_ground(c: &Choice) -> bool {
    !c.terrain && c.mask.iter().all(|m| *m)
}

/// The wall a terrain gives each of its cells: its `walls`' one cell (`.`: none).
pub fn terrain_wall(t: &Choice) -> char {
    t.walls.first().and_then(|r| r.chars().next()).unwrap_or('.')
}

/// How a made terrain's rim looks (`make_terrain`): the library's own looks, so a user's
/// terrain sits beside them. Ring 0 is the rim's outermost pixel, then 1 and 2 inward; "up"
/// is where the ground is just above (a top edge).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Plain,
    Soft,
    Outlined,
    Ragged,
    Shore,
    Fringe,
    Leafy,
    Trimmed,
    Deep,
}

impl Edge {
    pub const ALL: [Edge; 9] = [Edge::Outlined, Edge::Soft, Edge::Plain, Edge::Ragged, Edge::Shore, Edge::Leafy, Edge::Fringe, Edge::Trimmed, Edge::Deep];

    pub fn name(self) -> &'static str {
        match self {
            Edge::Plain => "Plain",
            Edge::Soft => "Soft",
            Edge::Outlined => "Outlined",
            Edge::Ragged => "Ragged",
            Edge::Shore => "Shore",
            Edge::Fringe => "Fringe",
            Edge::Leafy => "Leafy",
            Edge::Trimmed => "Trimmed",
            Edge::Deep => "Deep",
        }
    }

    /// What it looks like, and what it suits.
    pub fn about(self) -> &'static str {
        match self {
            Edge::Plain => "No rim: the pattern itself, its corners rounded",
            Edge::Soft => "A dark line round it: a cobbled path, a field",
            Edge::Outlined => "Outlined in black, lit along its top: rock, a wall",
            Edge::Ragged => "Broken at the edge, the ground showing through: a dirt path, sand",
            Edge::Shore => "A black shore and a light bank: water",
            Edge::Leafy => "Leaves outlined, the top lit: a hedge, bushes",
            Edge::Fringe => "A fringe and a dark border: a rug",
            Edge::Trimmed => "A black border with a light trim: a carpet",
            Edge::Deep => "A black rim, and a wall going down below the top edge: a pit",
        }
    }

    /// The rim's pixel at `(x, y)` (in its cell) on ring `ring`: `None` the fill's,
    /// `Some(None)` see-through, `Some(Some(v))` shade `v`.
    fn pen(self, x: i64, y: i64, ring: usize, up: bool) -> Option<Option<u8>> {
        let s = |v: u8| Some(Some(v));
        match (self, ring) {
            (Edge::Soft, 0) => s(2),
            (Edge::Outlined, 0) | (Edge::Shore, 0) | (Edge::Trimmed, 0) | (Edge::Deep, 0) => s(3),
            (Edge::Outlined, 1) if up => s(if (x + y) % 4 == 1 { 2 } else { 1 }),
            (Edge::Ragged, 0) => if (x + y) % 3 == 0 { Some(None) } else { None },
            (Edge::Shore, 1) => s(if (x + 2 * y) % 3 != 0 { 1 } else { 2 }),
            (Edge::Fringe, 0) => if (x + y) % 2 != 0 { s(2) } else { Some(None) },
            (Edge::Fringe, 1) => s(3),
            (Edge::Leafy, 0) => if (x * 3 + y) % 5 == 0 { Some(None) } else { s(3) },
            (Edge::Leafy, 1) if up => s(if (x + y) % 2 != 0 { 1 } else { 2 }),
            (Edge::Trimmed, 1) => s(1),
            (Edge::Deep, 1) if up => s(if x % 4 == 0 { 3 } else { 1 }),
            (Edge::Deep, 2) if up => s(if x % 4 == 2 { 3 } else { 2 }),
            _ => None,
        }
    }
}

/// A terrain's sheet made from a pattern and a rim, as the library's are (`terrain_sheet` in
/// `library/tools/bg_art.py`), so its pieces always line up: 5 by 3 cells of `n` pixels, a
/// rounded patch on the left, the hole for the inner corners on the right, the patch the
/// same distance in from every cell's side. Inside, `fill`'s pattern (its see-through
/// pixels see-through); round it, the rim. Returns its pens and which pixels it paints.
pub fn make_terrain(fill: &Choice, edge: Edge, n: i64) -> (Pens, Vec<bool>) {
    let (w, h) = (5 * n, 3 * n);
    let reach = (n / 8).max(1);
    let round = 2 * reach;
    let mut inside = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            inside[(y * w + x) as usize] = if x < 3 * n {
                let (lo, hi) = (reach, 3 * n - reach - 1);
                let cx = x.clamp(lo + round, hi - round);
                let cy = y.clamp(lo + round, hi - round);
                (lo..=hi).contains(&x) && (lo..=hi).contains(&y) && (x - cx).pow(2) + (y - cy).pow(2) <= round * round + 1
            } else if y < 2 * n {
                let hx = x - 3 * n;
                !((n - reach..n + reach).contains(&hx) && (n - reach..n + reach).contains(&y))
            } else {
                false
            };
        }
    }
    let is_in = |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && inside[(y * w + x) as usize];
    // The ground round the patch, or in the hole (past the hole block's sides, terrain).
    let ground_at = |x: i64, y: i64, patch: bool| {
        if patch { !((0..3 * n).contains(&x) && (0..3 * n).contains(&y)) || !is_in(x, y) } else { (3 * n..5 * n).contains(&x) && (0..2 * n).contains(&y) && !is_in(x, y) }
    };
    let mut pens = Pens::new(w as usize, h as usize);
    let mut mask = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if !is_in(x, y) {
                continue;
            }
            let patch = x < 3 * n;
            let ring = (0..3).find(|&k: &i64| (-k - 1..=k + 1).any(|dx| (-k - 1..=k + 1).any(|dy| dx.abs().max(dy.abs()) == k + 1 && ground_at(x + dx, y + dy, patch))));
            let up = (1..=3).any(|k| ground_at(x, y - k, patch));
            let rim = ring.and_then(|r| edge.pen(x % n, y % n, r as usize, up));
            let v = match rim {
                Some(v) => v,
                None => pattern_at(fill, (x, y), None),
            };
            if let Some(v) = v {
                let i = (y * w + x) as usize;
                pens.px[i] = v;
                mask[i] = true;
            }
        }
    }
    (pens, mask)
}

/// A PNG of `pens`, see-through where `mask` is false.
pub fn encode_masked(pens: &Pens, mask: &[bool]) -> Vec<u8> {
    let px = pens.px.iter().zip(mask).map(|(&v, &on)| if on { let g = gc_studio::image::GREYS[v as usize]; [g, g, g, 255] } else { [255, 255, 255, 0] }).collect();
    gc_studio::image::encode_rgba(&gc_studio::image::Rgba { w: pens.w, h: pens.h, px })
}

/// `p` with a new terrain made from `fill` (a stamp's path, the game's or a library's) and
/// `edge`, named `name`, on cells of `n` pixels, with `ground` (brought in if it's a
/// library's) and solid or not: one change, for one undo step. Returns its path.
pub fn add_terrain(p: &Project, name: &str, fill: &str, edge: Edge, n: i64, ground: Option<&str>, solid: bool) -> Result<(Project, String), String> {
    let f = find(p, fill).ok_or("Choose a pattern for its middle.")?;
    let (pens, mask) = make_terrain(&f, edge, n);
    let tmp = (1..).map(|k| format!("stamps/terrain_{k}.png")).find(|f| !p.files.contains_key(f)).unwrap();
    let q = p.with_file(&tmp, Some(encode_masked(&pens, &mask)));
    let (mut q, path) = crate::assets::rename_stamp(&q, &tmp, name)?;
    if let Some(g) = ground.filter(|g| !q.files.contains_key(*g))
        && let Some(gc) = find(&q, g)
    {
        q = bring(&q, &gc);
    }
    let q = set_terrain(&q, &path, true, ground);
    let q = if solid { set_walls(&q, &path, &["#".to_owned()]) } else { q };
    Ok((q, path))
}

/// The scene cells (column, row, cell) a terrain painted (`on`) or erased on `cells` marks:
/// the 8-pixel cells each covers, its wall or open. None for a terrain without walls (or
/// whose wall is one-way or a ladder, outside a platformer).
pub fn terrain_marks(t: &Choice, cells: &[(i64, i64)], on: bool, (cols, rows): (usize, usize), platformer: bool) -> Vec<(usize, usize, char)> {
    let wall = terrain_wall(t);
    let Some(n) = terrain_cell(t) else { return vec![] };
    if wall == '.' || (!platformer && wall != '#') || cols == 0 || rows == 0 {
        return vec![];
    }
    let k = (n / 8).max(1);
    let mut out = vec![];
    for &(cx, cy) in cells {
        // Clamped as `paint_terrain` clamps the cells it paints.
        let (cx, cy) = (cx.clamp(0, (cols as i64 - 1) / k), cy.clamp(0, (rows as i64 - 1) / k));
        for y in cy * k..(cy + 1) * k {
            for x in cx * k..(cx + 1) * k {
                if (x as usize) < cols && (y as usize) < rows {
                    out.push((x as usize, y as usize, if on { wall } else { '.' }));
                }
            }
        }
    }
    out
}

/// The cells a terrain brush stroke from `a` to `b` (pixels) passes through, in order.
pub fn terrain_line(a: (i64, i64), b: (i64, i64), n: i64) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = crate::paint::line_points(terrain_at(a, n), terrain_at(b, n));
    out.dedup();
    out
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

/// A name from a file: `tall_grass.png` is "Tall grass", `wall_top__stone.png` "Wall top
/// stone". The game's stamps and the libraries' are named alike.
pub fn name_of(file: &str) -> String {
    let stem = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".png").replace('_', " ");
    let stem = stem.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c = stem.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The game's stamps.
pub fn in_game(p: &Project) -> Vec<Choice> {
    crate::assets::stamps(p)
        .into_iter()
        .filter_map(|s| {
            let (pens, mask) = decode(p.files.get(&s.path)?)?;
            let meta = p.read_json(&beside(&s.path)).unwrap_or(Value::Null);
            let variants = variants_in(&meta, pens.w);
            let (terrain, ground) = (meta["terrain"].as_bool() == Some(true), meta["ground"].as_str().map(str::to_owned));
            Some(Choice { name: s.name, path: s.path, pens, mask, add: None, walls: rows(&meta["walls"]), variants, terrain, ground })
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
    Some(Choice { path: format!("stamps/{slug}.png"), name: a.name.clone(), pens, mask, add: Some(gc_studio::image::encode_rgba(&png)), walls, variants: 1, terrain: false, ground: None })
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
                    let meta = &said[f.as_str()];
                    let variants = variants_in(meta, pens.w);
                    // A terrain's ground is named by its file in the set.
                    let ground = meta["ground"].as_str().and_then(|g| a.files.iter().find(|(f, _)| f == g)).map(|(_, to)| to.clone());
                    Some(Choice { path: to.clone(), name: name_of(f), pens, mask, add: Some(data), walls: rows(&meta["walls"]), variants, terrain: meta["terrain"].as_bool() == Some(true), ground })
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
    let mut q = match &c.add {
        Some(data) if !p.files.contains_key(&c.path) => {
            let q = write_meta(&p.with_file(&c.path, Some(data.clone())), &c.path, &c.walls, c.variants);
            if c.terrain { set_terrain(&q, &c.path, true, c.ground.as_deref()) } else { q }
        }
        _ => p.clone(),
    };
    // A terrain's ground comes with it.
    if let Some(g) = c.ground.as_deref().filter(|g| !q.files.contains_key(*g))
        && let Some(gc) = find(&q, g)
    {
        q = bring(&q, &gc);
    }
    q
}

/// The file beside a stamp's picture that says its walls.
pub fn beside(path: &str) -> String {
    format!("{}.json", path.trim_end_matches(".png"))
}

/// Rows of wall cells, from JSON (anything else: none).
fn rows(v: &Value) -> Vec<String> {
    v.as_array().map_or(vec![], |a| a.iter().filter_map(|r| r.as_str().map(str::to_owned)).collect())
}

/// How many variants a stamp's `variants` says, if its picture's width divides by it (else 1).
fn variants_in(meta: &Value, w: usize) -> usize {
    match meta["variants"].as_u64() {
        Some(n) if n >= 2 && w.is_multiple_of(n as usize) => n as usize,
        _ => 1,
    }
}

/// The walls of the game's stamp at `path`.
pub fn walls_of(p: &Project, path: &str) -> Vec<String> {
    p.read_json(&beside(path)).map_or(vec![], |v| rows(&v["walls"]))
}

/// How many variants the game's stamp at `path` has.
pub fn variants_of(p: &Project, path: &str) -> usize {
    p.read_json(&beside(path)).map_or(1, |v| v["variants"].as_u64().unwrap_or(1).max(1) as usize)
}

/// The file beside the game's stamp at `path`: its walls and variants (when it has none of
/// either, the file goes).
fn write_meta(p: &Project, path: &str, walls: &[String], variants: usize) -> Project {
    let open = walls.iter().all(|r| r.chars().all(|c| c == '.'));
    // A terrain stays one.
    let was = p.read_json(&beside(path)).unwrap_or(Value::Null);
    let terrain = was["terrain"].as_bool() == Some(true);
    if open && variants <= 1 && !terrain {
        return if p.files.contains_key(&beside(path)) { p.with_file(&beside(path), None) } else { p.clone() };
    }
    let mut v = serde_json::json!({ "format": "gcs-stamp", "version": 1 });
    if terrain {
        v["terrain"] = true.into();
        if let Some(g) = was["ground"].as_str() {
            v["ground"] = g.into();
        }
    }
    if !open {
        v["walls"] = serde_json::json!(walls);
    }
    if variants > 1 {
        v["variants"] = variants.into();
    }
    p.with_json(&beside(path), &v)
}

/// The game's stamp at `path` made a terrain (with its ground, a game stamp's path), or
/// not one.
pub fn set_terrain(p: &Project, path: &str, terrain: bool, ground: Option<&str>) -> Project {
    let mut v = p.read_json(&beside(path)).unwrap_or_else(|| serde_json::json!({ "format": "gcs-stamp", "version": 1 }));
    let o = v.as_object_mut().expect("a stamp's file is an object");
    o.remove("terrain");
    o.remove("ground");
    if terrain {
        o.insert("terrain".into(), true.into());
        if let Some(g) = ground {
            o.insert("ground".into(), g.into());
        }
    }
    let q = p.with_json(&beside(path), &v);
    // Tidied: nothing to say, no file.
    write_meta(&q, path, &walls_of(&q, path), variants_of(&q, path))
}

/// The game's stamp at `path` given `walls` (none, or all open: none).
pub fn set_walls(p: &Project, path: &str, walls: &[String]) -> Project {
    write_meta(p, path, walls, variants_of(p, path))
}

/// The game's stamp at `path` with `pens` (its size, every pixel painted) added as a variant.
/// None when the sizes differ.
pub fn add_variant(p: &Project, path: &str, pens: &Pens) -> Option<Project> {
    let c = in_game(p).into_iter().find(|c| c.path == path)?;
    if (pens.w, pens.h) != c.size() {
        return None;
    }
    let mut img = gc_studio::image::decode_image(p.files.get(path)?).ok()?;
    let (w, h) = (img.w, img.h);
    let grey = |v: u8| [[255, 255, 255, 255], [170, 170, 170, 255], [85, 85, 85, 255], [0, 0, 0, 255]][v as usize & 3];
    let mut px = Vec::with_capacity((w + pens.w) * h);
    for y in 0..h {
        px.extend_from_slice(&img.px[y * w..(y + 1) * w]);
        px.extend((0..pens.w).map(|x| grey(pens.at(x, y))));
    }
    img = gc_studio::image::Rgba { w: w + pens.w, h, px };
    let q = p.with_file(path, Some(gc_studio::image::encode_rgba(&img)));
    Some(write_meta(&q, path, &c.walls, c.variants + 1))
}

/// The game's stamp at `path` without its variant `k` (the last one stays).
pub fn remove_variant(p: &Project, path: &str, k: usize) -> Option<Project> {
    let c = in_game(p).into_iter().find(|c| c.path == path)?;
    if c.variants <= 1 || k >= c.variants {
        return None;
    }
    let img = gc_studio::image::decode_image(p.files.get(path)?).ok()?;
    let (pw, h) = c.size();
    let w = img.w - pw;
    let px = (0..h).flat_map(|y| (0..img.w).filter(move |x| x / pw != k).map(move |x| (x, y))).map(|(x, y)| img.px[y * img.w + x]).collect();
    let q = p.with_file(path, Some(gc_studio::image::encode_rgba(&gc_studio::image::Rgba { w, h, px })));
    Some(write_meta(&q, path, &c.walls, c.variants - 1))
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
    fn stamps_are_named_alike_wherever_they_are() {
        assert_eq!(name_of("stamps/big_tree.png"), "Big tree");
        assert_eq!(name_of("wall_top__stone.png"), "Wall top stone");
        assert_eq!(name_of("stamps/Brick_wall.png"), "Brick wall");
    }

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
        assert_eq!((grass.variants, grass.size()), (3, (8, 8)), "three pictures of grass");
        let q = bring(&p, &grass);
        assert_eq!(variants_of(&q, "stamps/grass.png"), 3, "brought with its variants");
        let sets = palette(&q, "");
        assert_eq!(sets[0].heading, "In the game");
        assert_eq!(sets[0].choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Grass"]);
        assert!(!sets.iter().skip(1).flat_map(|s| &s.choices).any(|c| c.path == "stamps/grass.png"));
        assert_eq!(find(&q, "stamps/grass.png").unwrap().pens, grass.pens);
        // The tree, brought in, keeps its see-through pixels.
        let q = bring(&q, tree);
        assert_eq!(find(&q, "stamps/tree.png").unwrap().mask, tree.mask);

        // A search: names and sets.
        let found = palette(&p, "TREE");
        assert_eq!(found.iter().flat_map(|s| &s.choices).map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Small tree", "Big tree", "Tree"]);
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
        assert!(!bring(&p, &find(&p, "stamps/carpet.png").unwrap()).files.contains_key("stamps/carpet.json"), "no walls or variants: no file");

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
        let c = Choice { path: "s".into(), name: "s".into(), pens: Pens::new(16, 16), mask: vec![true; 256], add: None, walls: vec!["#.".into(), "-H".into()], variants: 1, terrain: false, ground: None };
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

    /// A 2x1 stamp of `n` variants, variant k all pen k + 1 (but its right pixel see-through).
    fn strip(n: usize) -> Choice {
        let mut pens = Pens::new(2 * n, 1);
        pens.px = (0..2 * n).map(|x| (x / 2 + 1) as u8).collect();
        Choice { path: "s".into(), name: "s".into(), pens, mask: (0..2 * n).map(|x| x % 2 == 0).collect(), add: None, walls: vec![], variants: n, terrain: false, ground: None }
    }

    #[test]
    fn a_stamp_s_variants_are_chosen_by_place() {
        let c = strip(3);
        assert_eq!(c.size(), (2, 1));
        assert_eq!((c.piece(2).pens.px.clone(), c.piece(2).mask.clone(), c.piece(2).variants), (vec![3, 3], vec![true, false], 1));
        // The same place, the same one; over a field, every one.
        let seen: std::collections::HashSet<usize> = (0..10).flat_map(|y| (0..10).map(move |x| variant_at((x * 8, y * 8), 3))).collect();
        assert_eq!(seen.len(), 3);
        assert!((0..50).all(|i| variant_at((i, 7), 3) == variant_at((i, 7), 3) && variant_at((i, 7), 3) < 3));
        assert_eq!(c.pick((5, 5), Some(1)).pens.px, [2, 2]);
        assert_eq!(c.pick((5, 5), None).pens.px[0] as usize, variant_at((5, 5), 3) + 1);
        // Flipped, each in its place.
        let f = c.flipped();
        assert_eq!((f.pens.px.clone(), f.mask.clone()), (vec![1, 1, 2, 2, 3, 3], vec![false, true, false, true, false, true]));
        // Pattern fill: a tile each, each a variant, both of two used.
        let mut dst = Pens::new(40, 40);
        pattern_fill(&mut dst, (0, 0, 40, 40), (3, 3), &strip(2), None);
        let tiles: std::collections::HashSet<u8> = (0..40).step_by(1).flat_map(|y| (0..40).step_by(2).map(move |x| (x, y))).map(|(x, y)| dst.at(x, y)).collect();
        assert_eq!(tiles, [1, 2].into());
        assert!((0..40).all(|y| (0..40).step_by(2).all(|x| dst.at(x, y) == dst.at(x + 1, y))), "a tile is one variant");
        let mut one = Pens::new(8, 8);
        pattern_fill(&mut one, (0, 0, 8, 8), (0, 0), &strip(2), Some(1));
        assert!(one.px.iter().all(|&v| v == 2));
    }

    #[test]
    fn the_pattern_brush_keeps_the_pattern_seamless() {
        // A 4x2 checker of shades 1 and 2, two variants: the second all 3s.
        let mut pens = Pens::new(8, 2);
        pens.px = vec![1, 2, 1, 2, 3, 3, 3, 3, 2, 1, 2, 1, 3, 3, 3, 3];
        let c = Choice { path: "s".into(), name: "s".into(), pens, mask: vec![true; 16], add: None, walls: vec![], variants: 2, terrain: false, ground: None };
        // One variant: every pixel is the pattern's for its place, however it was painted.
        let mut a = Pens::new(24, 12);
        pattern_line(&mut a, (0, 0, 24, 12), &c, Some(0), (2, 3), (20, 8), 3);
        pattern_dab(&mut a, (0, 0, 24, 12), &c, Some(0), (5, 9), 8);
        let painted: Vec<(usize, usize)> = (0..12).flat_map(|y| (0..24).map(move |x| (x, y))).filter(|&(x, y)| a.at(x, y) != 0).collect();
        assert!(painted.len() > 60);
        for &(x, y) in &painted {
            assert_eq!(Some(a.at(x, y)), pattern_at(&c, (x as i64, y as i64), Some(0)), "{x}, {y}");
            assert_eq!(a.at(x, y), if (x + y) % 2 == 0 { 1 } else { 2 });
        }
        // The same as a pattern fill there.
        let mut f = Pens::new(24, 12);
        pattern_fill(&mut f, (0, 0, 24, 12), (0, 0), &c, None);
        let mut b = Pens::new(24, 12);
        pattern_dab(&mut b, (0, 0, 24, 12), &c, None, (11, 5), 16);
        assert!((0..12).all(|y| (4..20).all(|x| b.at(x, y) == f.at(x, y))), "the brush and the fill agree, variants and all");
        // Sizes: 1 is a pixel, 2 and 3 round it, 16 a block.
        let mut one = Pens::new(24, 12);
        pattern_dab(&mut one, (0, 0, 24, 12), &c, Some(1), (5, 5), 1);
        assert_eq!(one.px.iter().filter(|&&v| v != 0).count(), 1);
        // See-through pixels leave the picture.
        let mut holey = c.clone();
        holey.mask = vec![false; 16];
        let mut d = Pens::new(4, 4);
        d.px = vec![2; 16];
        pattern_dab(&mut d, (0, 0, 4, 4), &holey, None, (1, 1), 3);
        assert!(d.px.iter().all(|&v| v == 2));
    }

    /// A terrain of 8-pixel cells: the 3x3 block a square bordered in shade 3 and filled with
    /// 2, two pixels in from its edge; the hole block a bordered hole in the middle. Its
    /// outside see-through. And a ground of shade 1.
    fn terrain() -> (Choice, Choice) {
        let mut pens = Pens::new(40, 24);
        let mut mask = vec![false; 40 * 24];
        for y in 0..24 {
            for x in 0..40 {
                let v = if x < 24 {
                    let inside = (2..22).contains(&x) && (2..22).contains(&y);
                    inside.then_some(if x == 2 || x == 21 || y == 2 || y == 21 { 3 } else { 2 })
                } else if y < 16 {
                    let (hx, hy) = (x - 24, y);
                    let hole = (6..10).contains(&hx) && (6..10).contains(&hy);
                    let rim = (5..11).contains(&hx) && (5..11).contains(&hy);
                    (!hole).then_some(if rim { 3 } else { 2 })
                } else {
                    None
                };
                if let Some(v) = v {
                    pens.px[y * 40 + x] = v;
                    mask[y * 40 + x] = true;
                }
            }
        }
        let t = Choice { path: "stamps/path.png".into(), name: "path".into(), pens, mask, add: None, walls: vec![], variants: 1, terrain: true, ground: Some("stamps/g.png".into()) };
        let mut g = Pens::new(8, 8);
        g.px = vec![1; 64];
        let ground = Choice { path: "stamps/g.png".into(), name: "g".into(), pens: g, mask: vec![true; 64], add: None, walls: vec![], variants: 1, terrain: false, ground: None };
        (t, ground)
    }

    /// The 8x8 pixels of cell (cx, cy).
    fn cell(p: &Pens, (cx, cy): (usize, usize)) -> Pens {
        p.crop(cx * 8, cy * 8, 8, 8)
    }

    /// The sheet's quarter at `src`, painted on the ground.
    fn sheet_quarter(t: &Choice, src: (usize, usize)) -> Vec<u8> {
        (0..4).flat_map(|y| (0..4).map(move |x| (x, y))).map(|(x, y)| (src.0 + x, src.1 + y)).map(|(x, y)| if t.mask[y * 40 + x] { t.pens.at(x, y) } else { 1 }).collect()
    }

    fn picture_quarter(p: &Pens, at: (usize, usize)) -> Vec<u8> {
        (0..4).flat_map(|y| (0..4).map(move |x| (x, y))).map(|(x, y)| p.at(at.0 + x, at.1 + y)).collect()
    }

    #[test]
    fn terrains_fit_their_pieces_to_the_cells_round() {
        let (t, g) = terrain();
        assert_eq!(terrain_cell(&t), Some(8));
        assert!(terrain_sheet((40, 24)) && terrain_sheet((80, 48)) && !terrain_sheet((40, 16)) && !terrain_sheet((8, 8)));
        let area = (0, 0, 64, 48);
        let mut p = Pens::new(64, 48);
        p.px = vec![1; 64 * 48];
        // A 3x3 block at cells (2..5, 1..4): its middle is the sheet's middle, its corners
        // the outer corners, its sides the edges.
        let block: Vec<(i64, i64)> = (1..4).flat_map(|y| (2..5).map(move |x| (x, y))).collect();
        paint_terrain(&mut p, area, &t, Some(&g), &block, true);
        assert_eq!(cell(&p, (3, 2)), t.pens.crop(8, 8, 8, 8), "the middle");
        assert_eq!(picture_quarter(&p, (16, 8)), sheet_quarter(&t, (0, 0)), "the top-left corner's outer quarter");
        assert_eq!(picture_quarter(&p, (24, 8)), sheet_quarter(&t, (8, 0)), "the top edge");
        // Every cell of it reads back as terrain, and none round it.
        for y in 0..6 {
            for x in 0..8 {
                assert_eq!(is_terrain(&p, area, &t, Some(&g), (x, y)), block.contains(&(x, y)), "cell {x}, {y}");
            }
        }

        // The middle taken off: the ground, and its neighbours' inner sides edges now.
        paint_terrain(&mut p, area, &t, Some(&g), &[(3, 2)], false);
        assert!(cell(&p, (3, 2)).px.iter().all(|&v| v == 1), "the ground");
        assert!(!is_terrain(&p, area, &t, Some(&g), (3, 2)) && is_terrain(&p, area, &t, Some(&g), (3, 1)));
        // The cell above: its bottom quarters are the bottom edge.
        assert_eq!(picture_quarter(&p, (24, 12)), sheet_quarter(&t, (8, 20)));

        // An L: its corner cell's inside quarter is an inner corner.
        let mut l = Pens::new(64, 48);
        l.px = vec![1; 64 * 48];
        paint_terrain(&mut l, area, &t, Some(&g), &[(1, 1), (2, 1), (1, 2)], true);
        assert_eq!(picture_quarter(&l, (12, 12)), sheet_quarter(&t, (28, 4)), "the inner corner, round the hole");

        // The order cells are painted in makes no difference: strokes meet seamlessly.
        let shape = [(1, 1), (2, 1), (3, 1), (3, 2), (3, 3), (4, 3), (1, 2), (5, 4), (4, 4)];
        let mut a = Pens::new(64, 48);
        a.px = vec![1; 64 * 48];
        paint_terrain(&mut a, area, &t, Some(&g), &shape, true);
        let mut b = Pens::new(64, 48);
        b.px = vec![1; 64 * 48];
        for c in shape.iter().rev() {
            paint_terrain(&mut b, area, &t, Some(&g), &[*c], true);
        }
        assert_eq!(a, b);
        // And taking a cell off, then putting it back, is where it began.
        paint_terrain(&mut b, area, &t, Some(&g), &[(3, 2)], false);
        paint_terrain(&mut b, area, &t, Some(&g), &[(3, 2)], true);
        assert_eq!(a, b);

        // A path to the picture's edge runs off it: no end there.
        let mut e = Pens::new(64, 48);
        e.px = vec![1; 64 * 48];
        paint_terrain(&mut e, area, &t, Some(&g), &[(0, 2), (1, 2)], true);
        assert_eq!(picture_quarter(&e, (0, 16)), sheet_quarter(&t, (8, 0)), "the top edge, not a corner");
        // A stroke's cells.
        assert_eq!(terrain_line((3, 3), (20, 3), 8), [(0, 0), (1, 0), (2, 0)]);
    }

    #[test]
    fn the_library_s_terrains_paint_and_read_back() {
        let p = blank_project("T");
        for (path, ground) in [
            ("stamps/dirt_path.png", "stamps/grass.png"),
            ("stamps/pond.png", "stamps/grass.png"),
            ("stamps/cobbled_path.png", "stamps/grass.png"),
            ("stamps/hedge.png", "stamps/grass.png"),
            ("stamps/ploughed_field.png", "stamps/grass.png"),
            ("stamps/rock_face.png", "stamps/cave_back.png"),
            ("stamps/pit.png", "stamps/stone_floor.png"),
            ("stamps/rug.png", "stamps/wood_floor.png"),
            ("stamps/runner.png", "stamps/checked_floor.png"),
        ] {
            let t = find(&p, path).unwrap_or_else(|| panic!("{path} in the library"));
            assert_eq!((t.terrain, terrain_cell(&t), t.ground.as_deref()), (true, Some(8), Some(ground)), "{path}");
            let g = find(&p, ground).unwrap();
            // A shape with corners, a junction, a hole and a lone cell, on its ground.
            let shape = ["##########", "#..#......", "#..####.#.", "####..#...", "...####...", "......#..#"];
            let cells: Vec<(i64, i64)> = shape.iter().enumerate().flat_map(|(y, r)| r.chars().enumerate().filter(|c| c.1 == '#').map(move |(x, _)| (x as i64 + 1, y as i64 + 1))).collect();
            let area = (0, 0, 96, 64);
            let mut pic = Pens::new(96, 64);
            pattern_fill(&mut pic, area, (0, 0), &g, None);
            paint_terrain(&mut pic, area, &t, Some(&g), &cells, true);
            for y in 0..8 {
                for x in 0..12 {
                    assert_eq!(is_terrain(&pic, area, &t, Some(&g), (x, y)), cells.contains(&(x, y)), "{path}: cell {x}, {y}");
                }
            }
        }
        // The pond, the rock face, the hedge and the pit are solid; paths and floors aren't.
        assert_eq!(terrain_wall(&find(&p, "stamps/pond.png").unwrap()), '#');
        assert_eq!(terrain_wall(&find(&p, "stamps/rock_face.png").unwrap()), '#');
        assert_eq!(terrain_wall(&find(&p, "stamps/hedge.png").unwrap()), '#');
        assert_eq!(terrain_wall(&find(&p, "stamps/pit.png").unwrap()), '#');
        for open in ["dirt_path", "cobbled_path", "ploughed_field", "rug", "runner"] {
            assert_eq!(terrain_wall(&find(&p, &format!("stamps/{open}.png")).unwrap()), '.', "{open}");
        }
        // Brought in with its ground.
        let q = bring(&p, &find(&p, "stamps/pond.png").unwrap());
        assert_eq!(walls_of(&q, "stamps/pond.png"), ["#"], "and its walls");
        assert!(find(&q, "stamps/pond.png").unwrap().terrain && q.files.contains_key("stamps/grass.png"));
        // Only the terrain brush offers them: the palette's terrains are these.
        let terrains: Vec<String> = palette(&p, "").into_iter().flat_map(|s| s.choices).filter(|c| c.terrain).map(|c| c.name).collect();
        assert_eq!(terrains, ["Runner", "Rock face", "Pit", "Rug", "Dirt path", "Pond", "Cobbled path", "Hedge", "Ploughed field"]);
    }

    #[test]
    fn a_made_terrain_matches_the_library_s() {
        // The library's terrains whose middle is one of its stamps, made again here.
        let p = blank_project("T");
        for (path, fill, edge) in [("stamps/pond.png", "stamps/water.png", Edge::Shore), ("stamps/rock_face.png", "stamps/rock.png", Edge::Outlined), ("stamps/runner.png", "stamps/carpet.png", Edge::Trimmed)] {
            let lib = find(&p, path).unwrap();
            let (pens, mask) = make_terrain(&find(&p, fill).unwrap(), edge, 8);
            assert_eq!(mask, lib.mask, "{path}: where it paints");
            for (i, on) in mask.iter().enumerate() {
                if *on {
                    assert_eq!(pens.px[i], lib.pens.px[i], "{path}: pixel {i}");
                }
            }
        }
    }

    #[test]
    fn every_made_terrain_paints_and_reads_back() {
        let p = blank_project("T");
        let shape = ["##########", "#..#......", "#..####.#.", "####..#...", "...####...", "......#..#"];
        let cells: Vec<(i64, i64)> = shape.iter().enumerate().flat_map(|(y, r)| r.chars().enumerate().filter(|c| c.1 == '#').map(move |(x, _)| (x as i64 + 1, y as i64 + 1))).collect();
        for n in [8, 16] {
            for edge in Edge::ALL {
                let (q, path) = add_terrain(&p, &format!("Made {} {n}", edge.name()), "stamps/flowers.png", edge, n, Some("stamps/grass.png"), edge == Edge::Deep).unwrap();
                let t = find(&q, &path).unwrap();
                assert_eq!((t.terrain, terrain_cell(&t), t.ground.as_deref()), (true, Some(n), Some("stamps/grass.png")), "{path}");
                assert!(q.files.contains_key("stamps/grass.png"), "its ground came with it");
                assert_eq!(terrain_wall(&t), if edge == Edge::Deep { '#' } else { '.' });
                let g = find(&q, "stamps/grass.png").unwrap();
                let area = (0, 0, 12 * n, 8 * n);
                let mut pic = Pens::new(12 * n as usize, 8 * n as usize);
                pattern_fill(&mut pic, area, (0, 0), &g, None);
                paint_terrain(&mut pic, area, &t, Some(&g), &cells, true);
                for y in 0..8 {
                    for x in 0..12 {
                        assert_eq!(is_terrain(&pic, area, &t, Some(&g), (x, y)), cells.contains(&(x, y)), "{path}: cell {x}, {y}");
                    }
                }
            }
        }
        // A name that's taken is refused; one with no letters too.
        let (q, _) = add_terrain(&p, "Sand", "stamps/path.png", Edge::Ragged, 8, None, false).unwrap();
        assert!(add_terrain(&q, "sand", "stamps/path.png", Edge::Ragged, 8, None, false).is_err());
        assert!(add_terrain(&p, " - ", "stamps/path.png", Edge::Ragged, 8, None, false).is_err());
        assert!(add_terrain(&p, "Sand", "stamps/nothing.png", Edge::Ragged, 8, None, false).is_err());
    }

    #[test]
    fn a_terrain_s_walls_land_on_its_cells() {
        let (mut t, _) = terrain();
        assert!(terrain_marks(&t, &[(1, 1)], true, (25, 20), false).is_empty(), "no walls, no marks");
        t.walls = vec!["#".into()];
        assert_eq!(terrain_marks(&t, &[(1, 1), (2, 1)], true, (25, 20), false), [(1, 1, '#'), (2, 1, '#')]);
        assert_eq!(terrain_marks(&t, &[(1, 1)], false, (25, 20), false), [(1, 1, '.')], "erased: open");
        // Beyond the scene: its edge cell, as the picture's.
        assert_eq!(terrain_marks(&t, &[(-3, 30)], true, (25, 20), false), [(0, 19, '#')]);
        // A one-way terrain only in a platformer.
        t.walls = vec!["-".into()];
        assert!(terrain_marks(&t, &[(1, 1)], true, (25, 20), false).is_empty());
        assert_eq!(terrain_marks(&t, &[(1, 1)], true, (25, 20), true), [(1, 1, '-')]);
        // 16-pixel cells cover four.
        let mut big = t.clone();
        big.pens = Pens::new(80, 48);
        big.mask = vec![true; 80 * 48];
        big.walls = vec!["#".into()];
        assert_eq!(terrain_marks(&big, &[(1, 0)], true, (25, 20), false), [(2, 0, '#'), (3, 0, '#'), (2, 1, '#'), (3, 1, '#')]);
    }

    #[test]
    fn a_terrain_brings_its_ground() {
        let (t, _) = terrain();
        let p = blank_project("T");
        // The game's path made a terrain, its ground the library's grass.
        let mut png = gc_studio::image::Rgba { w: 40, h: 24, px: vec![[0; 4]; 40 * 24] };
        for (i, px) in png.px.iter_mut().enumerate() {
            *px = if t.mask[i] { [0, 0, 0, 255] } else { [255, 255, 255, 0] };
        }
        let q = p.with_file("stamps/road.png", Some(gc_studio::image::encode_rgba(&png)));
        let q = set_terrain(&q, "stamps/road.png", true, Some("stamps/grass.png"));
        let road = find(&q, "stamps/road.png").unwrap();
        assert!(road.terrain && terrain_cell(&road) == Some(8));
        assert_eq!(road.ground.as_deref(), Some("stamps/grass.png"));
        // Walls kept it a terrain; not one, no file.
        let q2 = set_walls(&q, "stamps/road.png", &["#....".into()]);
        assert!(find(&q2, "stamps/road.png").unwrap().terrain);
        assert!(!set_terrain(&q, "stamps/road.png", false, None).files.contains_key("stamps/road.json"));
        // As if from a library: bringing it brings the grass, its variants and all.
        let lib = Choice { add: q.files.get("stamps/road.png").map(|d| d.to_vec()), path: "stamps/lane.png".into(), ..road };
        let r = bring(&p, &lib);
        assert!(find(&r, "stamps/lane.png").unwrap().terrain);
        assert_eq!(variants_of(&r, "stamps/grass.png"), 3, "the grass came too");
    }

    #[test]
    fn variants_are_added_and_removed() {
        let p = blank_project("T");
        let mut grey = Pens::new(8, 8);
        grey.px = vec![1; 64];
        let (p, path) = crate::assets::add_stamp(&p, &grey);
        let p = set_walls(&p, &path, &["#".to_owned()]);
        let mut dark = Pens::new(8, 8);
        dark.px = vec![3; 64];
        assert!(add_variant(&p, &path, &Pens::new(16, 8)).is_none(), "another size");
        let q = add_variant(&p, &path, &dark).unwrap();
        let c = find(&q, &path).unwrap();
        assert_eq!((c.variants, c.size(), c.walls.clone()), (2, (8, 8), vec!["#".to_owned()]));
        assert_eq!((c.piece(0).pens, c.piece(1).pens), (grey.clone(), dark.clone()));
        // Renamed: still two.
        let (r, new) = crate::assets::rename_stamp(&q, &path, "Tiles").unwrap();
        assert_eq!(find(&r, &new).unwrap().variants, 2);
        // The first taken away: the dark one alone, its file beside it for the walls only.
        let q = remove_variant(&q, &path, 0).unwrap();
        let c = find(&q, &path).unwrap();
        assert_eq!((c.variants, c.pens.clone()), (1, dark));
        assert!(remove_variant(&q, &path, 0).is_none(), "the last stays");
        assert_eq!(q.read_json(&beside(&path)).unwrap().get("variants"), None);
        let q = set_walls(&q, &path, &[]);
        assert!(!q.files.contains_key(&beside(&path)));
    }

    #[test]
    fn stamps_paint_their_own_pixels_snapped_and_flipped() {
        let mut c = Choice { path: "s".into(), name: "s".into(), pens: Pens::new(2, 1), mask: vec![true, false], add: None, walls: vec![], variants: 1, terrain: false, ground: None };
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
