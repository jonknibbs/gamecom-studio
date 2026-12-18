//! Props (phase 23, milestone 6): pictures from a scene's sprites placed on its background.
//! A **still** prop (one frame, or a `frame` given) is drawn into a baked copy of the
//! background and costs nothing at run time; an **animated** one becomes one of the scene's
//! animated areas. A prop with `walls` makes the cells its hitbox covers solid. The format is
//! in `docs/studio.md`, Props.
//!
//! The drawing and the walls are here, apart from the build, so the editor's canvas draws a
//! prop exactly as the cart will show it.

use crate::image::Pens;
use crate::project::{Anim, N, Sprite};

/// A prop as a scene's `props` gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub id: String,
    pub sprite: String,
    pub animation: Option<String>,
    pub facing: Option<String>,
    pub frame: Option<usize>,
    pub x: i32,
    pub y: i32,
    pub flip: bool,
    pub walls: bool,
    /// The pens drawn for its pens 1, 2 and 3.
    pub shades: [u8; 3],
}

/// The pens a prop's pens 1-3 are drawn with unless `shades` says.
pub const SHADES: [u8; 3] = [1, 2, 3];

/// A scene's `props`.
pub fn parse(n: &N) -> Result<Vec<Prop>, String> {
    let Some(list) = n.get("props") else { return Ok(vec![]) };
    let mut out = vec![];
    for p in list.arr()? {
        let shades = match p.get("shades") {
            None => SHADES,
            Some(s) => {
                let a = s.arr()?;
                if a.len() != 3 {
                    return Err(s.err("shades are 3 pens: those drawn for the prop's pens 1, 2 and 3"));
                }
                let mut out = [0; 3];
                for (i, x) in a.iter().enumerate() {
                    out[i] = x.int_in(0, 3)? as u8;
                }
                out
            }
        };
        out.push(Prop {
            id: p.req("id")?.str()?.to_owned(),
            sprite: p.req("sprite")?.str()?.to_owned(),
            animation: p.opt_str("animation")?.map(str::to_owned),
            facing: p.opt_str("facing")?.map(str::to_owned),
            frame: p.opt_int_in("frame", 0, 255)?.map(|f| f as usize),
            x: p.req("x")?.int_in(-32768, 32767)? as i32,
            y: p.req("y")?.int_in(-32768, 32767)? as i32,
            flip: p.opt_bool("flip", false)?,
            walls: p.opt_bool("walls", false)?,
            shades,
        });
    }
    Ok(out)
}

/// The facing sets, in the order a prop takes the first its animation has.
pub const SETS: [&str; 5] = ["all", "down", "up", "side", "left"];

/// The animation and facing set a prop shows, from its sprite: its own, or `idle` (the
/// sprite's first animation without one) and the first set the animation has.
pub fn picture<'a>(prop: &Prop, s: &'a Sprite) -> Result<(&'a Anim, &'a str), String> {
    let anim = match &prop.animation {
        Some(a) => s.anims.iter().find(|x| x.name == *a).ok_or_else(|| format!("sprite \"{}\" has no animation \"{a}\"", s.id))?,
        None => s.anims.iter().find(|x| x.name == "idle").or(s.anims.first()).ok_or_else(|| format!("sprite \"{}\" has no animations", s.id))?,
    };
    let set = match &prop.facing {
        Some(f) => anim.facings.get_key_value(f.as_str()).map(|(k, _)| k.as_str()).ok_or_else(|| format!("animation \"{}\" has no facing \"{f}\"", anim.name))?,
        None => SETS.iter().find(|k| anim.facings.contains_key(**k)).copied().ok_or_else(|| format!("animation \"{}\" has no frames", anim.name))?,
    };
    if let Some(f) = prop.frame
        && f >= anim.facings[set].len()
    {
        return Err(format!("animation \"{}\" {set} has {} frames; there is no frame {f}", anim.name, anim.facings[set].len()));
    }
    Ok((anim, set))
}

/// Whether the prop plays its animation (an animated area) rather than standing still (drawn
/// into the background).
pub fn animated(prop: &Prop, anim: &Anim, set: &str) -> bool {
    prop.frame.is_none() && anim.facings[set].len() > 1
}

/// Draw a still prop's picture into `dst`: `frame` (pen 0 transparent) with its origin at
/// (x, y), mirrored about the origin when `flip`, its pens 1-3 drawn as `shades`.
pub fn draw(dst: &mut Pens, frame: &Pens, (ox, oy): (i32, i32), (x, y): (i32, i32), flip: bool, shades: [u8; 3]) {
    for fy in 0..frame.h {
        for fx in 0..frame.w {
            let pen = frame.px[fy * frame.w + fx];
            if pen == 0 {
                continue;
            }
            let dx = if flip { x + ox - fx as i32 - 1 } else { x - ox + fx as i32 };
            let dy = y - oy + fy as i32;
            if (0..dst.w as i32).contains(&dx) && (0..dst.h as i32).contains(&dy) {
                dst.px[dy as usize * dst.w + dx as usize] = shades[(pen - 1) as usize & 3].min(3);
            }
        }
    }
}

/// The screen rectangle a frame `w` by `h` with origin (ox, oy) covers at (x, y), flipped
/// or not: x, y, w, h.
pub fn frame_rect((w, h): (usize, usize), (ox, oy): (i32, i32), (x, y): (i32, i32), flip: bool) -> (i32, i32, i32, i32) {
    let left = if flip { x + ox - w as i32 } else { x - ox };
    (left, y - oy, w as i32, h as i32)
}

/// The cells (column, row) of a `cols` by `rows` grid of 8-pixel cells that a prop's hitbox
/// (x, y, w, h from its origin) covers at least half of along each axis, at (x, y), mirrored
/// when `flip`.
pub fn wall_cells((hx, hy, hw, hh): (i32, i32, i32, i32), (x, y): (i32, i32), flip: bool, cols: usize, rows: usize) -> Vec<(usize, usize)> {
    let hx = if flip { -(hx + hw) } else { hx };
    let (x0, y0, x1, y1) = (x + hx, y + hy, x + hx + hw, y + hy + hh);
    let half = |a0: i32, a1: i32, c: i32| (a1.min(c * 8 + 8) - a0.max(c * 8)) >= 4;
    let mut out = vec![];
    for r in (y0.div_euclid(8)).max(0)..=(y1.div_euclid(8)).min(rows as i32 - 1) {
        for c in (x0.div_euclid(8)).max(0)..=(x1.div_euclid(8)).min(cols as i32 - 1) {
            if half(x0, x1, c) && half(y0, y1, r) {
                out.push((c as usize, r as usize));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pens(w: usize, h: usize, px: &[u8]) -> Pens {
        Pens { w, h, px: px.to_vec() }
    }

    #[test]
    fn a_prop_is_drawn_at_its_origin_with_pen_0_left_alone() {
        let mut bg = pens(4, 2, &[3; 8]);
        // A 2x2 frame, origin at its bottom middle (1, 2): pens 0 1 / 2 3.
        let f = pens(2, 2, &[0, 1, 2, 3]);
        draw(&mut bg, &f, (1, 2), (2, 2), false, SHADES);
        assert_eq!(bg.px, [3, 3, 1, 3, 3, 2, 3, 3]);
        let mut bg = pens(4, 2, &[0; 8]);
        draw(&mut bg, &f, (1, 2), (2, 2), true, SHADES);
        assert_eq!(bg.px, [0, 1, 0, 0, 0, 3, 2, 0], "mirrored about the origin");
        let mut bg = pens(4, 2, &[0; 8]);
        draw(&mut bg, &f, (1, 2), (2, 2), false, [2, 3, 3]);
        assert_eq!(bg.px, [0, 0, 2, 0, 0, 3, 3, 0], "shades mapped");
        assert_eq!(frame_rect((2, 2), (1, 2), (2, 2), false), (1, 0, 2, 2));
        assert_eq!(frame_rect((3, 2), (1, 2), (2, 2), true), (0, 0, 3, 2));
    }

    #[test]
    fn walls_are_the_cells_a_hitbox_covers_half_of() {
        // A 16x8 hitbox from x 4: half of cell 0 (4-8), all of 1, half of 2 (16-20).
        assert_eq!(wall_cells((0, -8, 16, 8), (4, 16), false, 4, 4), vec![(0, 1), (1, 1), (2, 1)]);
        // From x 5: cell 0 only 3 pixels, cell 2 5 pixels.
        assert_eq!(wall_cells((0, -8, 16, 8), (5, 16), false, 4, 4), vec![(1, 1), (2, 1)]);
        // Mirrored about the origin: the hitbox 0..16 becomes -16..0.
        assert_eq!(wall_cells((0, -8, 16, 8), (24, 16), true, 4, 4), vec![(1, 1), (2, 1)]);
        // Off the grid: nothing.
        assert!(wall_cells((0, -8, 8, 8), (-40, 16), false, 4, 4).is_empty());
    }
}
