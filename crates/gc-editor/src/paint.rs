//! The pixel editor (editor-plan.md §5.3): drawing on a picture's pens, and saving them
//! back into the project's PNG so other tools still open it.
//!
//! Every operation works inside an area of the picture (a sprite frame's rectangle, or a
//! whole background) and leaves the rest alone.

use gc_studio::image::{Pens, Rgba};
use serde_json::{Value, json};

use crate::assets::{self, Kind};
use crate::project::Project;

/// x, y, w, h in picture pixels.
pub type Area = (i64, i64, i64, i64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pencil,
    Line,
    Rect,
    Fill,
    Pick,
    Select,
}

/// Each tool, its name and its key.
pub const TOOLS: [(Tool, &str, egui::Key); 6] = [
    (Tool::Pencil, "Pencil", egui::Key::B),
    (Tool::Line, "Line", egui::Key::L),
    (Tool::Rect, "Rectangle", egui::Key::R),
    (Tool::Fill, "Fill", egui::Key::F),
    (Tool::Pick, "Pick a shade", egui::Key::I),
    (Tool::Select, "Select", egui::Key::S),
];

fn inside(p: &Pens, area: Area, x: i64, y: i64) -> bool {
    let (ax, ay, aw, ah) = area;
    x >= ax && y >= ay && x < ax + aw && y < ay + ah && x >= 0 && y >= 0 && (x as usize) < p.w && (y as usize) < p.h
}

pub fn get(p: &Pens, x: i64, y: i64) -> u8 {
    p.px[y as usize * p.w + x as usize]
}

/// Set one pixel, if it is in the area.
pub fn put(p: &mut Pens, area: Area, x: i64, y: i64, pen: u8) {
    if inside(p, area, x, y) {
        p.px[y as usize * p.w + x as usize] = pen;
    }
}

/// A line from a to b, both ends drawn.
pub fn line(p: &mut Pens, area: Area, a: (i64, i64), b: (i64, i64), pen: u8) {
    let (mut x, mut y) = a;
    let (dx, dy) = ((b.0 - x).abs(), -(b.1 - y).abs());
    let (sx, sy) = ((b.0 - x).signum(), (b.1 - y).signum());
    let mut err = dx + dy;
    loop {
        put(p, area, x, y, pen);
        if (x, y) == b {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// The rectangle with corners a and b (in either order).
pub fn corners(a: (i64, i64), b: (i64, i64)) -> Area {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)
}

/// A rectangle's outline, corners a and b.
pub fn rect(p: &mut Pens, area: Area, a: (i64, i64), b: (i64, i64), pen: u8) {
    let (x0, y0, w, h) = corners(a, b);
    let (x1, y1) = (x0 + w - 1, y0 + h - 1);
    line(p, area, (x0, y0), (x1, y0), pen);
    line(p, area, (x0, y1), (x1, y1), pen);
    line(p, area, (x0, y0), (x0, y1), pen);
    line(p, area, (x1, y0), (x1, y1), pen);
}

/// Fill the run of same-pen pixels around `at` (sideways and up and down, not diagonally).
pub fn fill(p: &mut Pens, area: Area, at: (i64, i64), pen: u8) {
    if !inside(p, area, at.0, at.1) {
        return;
    }
    let from = get(p, at.0, at.1);
    if from == pen {
        return;
    }
    let mut todo = vec![at];
    while let Some((x, y)) = todo.pop() {
        if !inside(p, area, x, y) || get(p, x, y) != from {
            continue;
        }
        put(p, area, x, y, pen);
        todo.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
}

/// The part of `sel` inside both the area and the picture.
pub fn clip(p: &Pens, area: Area, sel: Area) -> Area {
    let x0 = sel.0.max(area.0).max(0);
    let y0 = sel.1.max(area.1).max(0);
    let x1 = (sel.0 + sel.2).min(area.0 + area.2).min(p.w as i64);
    let y1 = (sel.1 + sel.3).min(area.1 + area.3).min(p.h as i64);
    (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

/// A copy of the pixels in `sel`.
pub fn copy(p: &Pens, sel: Area) -> Pens {
    p.crop(sel.0 as usize, sel.1 as usize, sel.2 as usize, sel.3 as usize)
}

/// Draw `src` with its top-left at `at`, clipped to the area.
pub fn paste(p: &mut Pens, area: Area, src: &Pens, at: (i64, i64)) {
    for y in 0..src.h {
        for x in 0..src.w {
            put(p, area, at.0 + x as i64, at.1 + y as i64, src.px[y * src.w + x]);
        }
    }
}

/// Set every pixel of `sel` to `pen`.
pub fn clear(p: &mut Pens, area: Area, sel: Area, pen: u8) {
    for y in sel.1..sel.1 + sel.3 {
        for x in sel.0..sel.0 + sel.2 {
            put(p, area, x, y, pen);
        }
    }
}

/// Mirror the pixels of `sel`: left to right, or top to bottom.
pub fn mirror(p: &mut Pens, sel: Area, left_right: bool) {
    let c = copy(p, sel);
    for y in 0..c.h {
        for x in 0..c.w {
            let (sx, sy) = if left_right { (c.w - 1 - x, y) } else { (x, c.h - 1 - y) };
            p.px[(sel.1 as usize + y) * p.w + sel.0 as usize + x] = c.px[sy * c.w + sx];
        }
    }
}

/// Move the pixels of `sel` by (dx, dy), those pushed off one side coming in at the other.
pub fn shift(p: &mut Pens, sel: Area, dx: i64, dy: i64) {
    let c = copy(p, sel);
    let (w, h) = (c.w as i64, c.h as i64);
    if w == 0 || h == 0 {
        return;
    }
    for y in 0..h {
        for x in 0..w {
            let (tx, ty) = ((x + dx).rem_euclid(w), (y + dy).rem_euclid(h));
            p.px[(sel.1 + ty) as usize * p.w + (sel.0 + tx) as usize] = c.px[(y * w + x) as usize];
        }
    }
}

/// Whether drawing can save into this picture: a PNG (Aseprite files are drawn in Aseprite).
pub fn can_draw(source: &str) -> bool {
    !assets::is_aseprite(source)
}

/// Save drawn pens into the picture's PNG. Each pen keeps the colour the picture had for it
/// (pens it had none for get a grey), the import settings pin the four colours to their pens,
/// and a picture of more colours becomes one of four. In a sprite, pen 0 is see-through if
/// the picture had see-through pixels, else its colour. A cropped or scaled picture, or a
/// JPEG, becomes a PNG of the drawn pens with no import settings but the colours.
pub fn save(p: &Project, kind: Kind, id: &str, pens: &Pens) -> Result<Project, String> {
    let a = assets::find(p, kind, id).ok_or("It's gone.")?;
    let source = a.source().to_owned();
    if !can_draw(&source) {
        return Err("Drawing saves PNG pictures; this one is an Aseprite file.".into());
    }
    let data = p.files.get(&source).ok_or_else(|| format!("{source} is missing"))?;
    let orig = gc_studio::image::decode_image(data)?;
    let import = crate::images::import_of(&a.v);
    let now = gc_studio::image::to_pens(&orig, &import)?;
    if (now.w, now.h) != (pens.w, pens.h) {
        return Err("The picture changed size.".into());
    }
    // Each pen's colour, as the picture has it now, when it maps colours to pens exactly
    // (and pixel for pixel: not cropped or scaled).
    let exact = (assets::colours(&orig).len() <= 4 || !import.colour_order.is_empty()) && !import.reframes();
    let mut colour: [Option<[u8; 3]>; 4] = [None; 4];
    if exact {
        for (c, &pen) in orig.px.iter().zip(&now.px) {
            if c[3] >= 128 && colour[pen as usize & 3].is_none() {
                colour[pen as usize & 3] = Some([c[0], c[1], c[2]]);
            }
        }
    }
    let mut used: Vec<[u8; 3]> = colour.iter().flatten().copied().collect();
    let colour: Vec<[u8; 3]> = (0..4)
        .map(|pen| {
            colour[pen].unwrap_or_else(|| {
                let mut g = gc_studio::image::GREYS[pen];
                while used.contains(&[g, g, g]) {
                    g = g.wrapping_add(if g < 128 { 1 } else { 255 });
                }
                used.push([g, g, g]);
                [g, g, g]
            })
        })
        .collect();
    let see_through = kind == Kind::Sprite && !import.reframes() && orig.px.iter().any(|c| c[3] < 128);
    let px = pens
        .px
        .iter()
        .map(|&pen| {
            let c = colour[pen as usize & 3];
            [c[0], c[1], c[2], if pen == 0 && see_through { 0 } else { 255 }]
        })
        .collect();
    let png = gc_studio::image::encode_rgba(&Rgba { w: pens.w, h: pens.h, px });
    let order: Vec<Value> = colour.iter().map(|&c| assets::hex(c).into()).collect();
    // Only the colours stay: the shades are drawn now, at the picture's size.
    let settings = json!({ "colourOrder": order });
    if source.to_ascii_lowercase().ends_with(".png") {
        let next = p.with_file(&source, Some(png));
        Ok(assets::update(&next, kind, id, |v| v["import"] = settings))
    } else {
        assets::set_import(p, kind, id, &settings, Some(("drawn.png", &png)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::example;

    fn pens(rows: &[&str]) -> Pens {
        let mut p = Pens::new(rows[0].len(), rows.len());
        for (y, r) in rows.iter().enumerate() {
            for (x, c) in r.bytes().enumerate() {
                p.px[y * p.w + x] = c - b'0';
            }
        }
        p
    }

    fn rows(p: &Pens) -> Vec<String> {
        p.px.chunks(p.w).map(|r| r.iter().map(|v| (b'0' + v) as char).collect()).collect()
    }

    const ALL: Area = (0, 0, 100, 100);

    #[test]
    fn drawing_on_a_scaled_jpeg_makes_it_a_png() {
        let p = crate::template::blank_project("T");
        let jpg = include_bytes!("../../gc-studio/testdata/two-tone.jpg");
        let s = json!({ "size": { "w": 200, "h": 160 }, "dither": "ordered" });
        let (p, id) = assets::import_background(&p, "two.jpg", jpg, &s).unwrap();
        let mut pens = crate::images::convert_pens(&p, &assets::find(&p, Kind::Background, &id).unwrap().v).unwrap();
        pens.px[0] = 1;
        let q = save(&p, Kind::Background, &id, &pens).unwrap();
        let a = assets::find(&q, Kind::Background, &id).unwrap();
        assert!(a.source().ends_with(".png"), "{}", a.source());
        assert!(!q.files.contains_key("backgrounds/two.jpg"));
        assert_eq!(a.v["import"].as_object().unwrap().keys().collect::<Vec<_>>(), ["colourOrder"]);
        assert_eq!(crate::images::convert_pens(&q, &a.v).unwrap(), pens, "drawn as it was shown");
    }

    #[test]
    fn lines_rectangles_and_fills() {
        let mut p = Pens::new(5, 4);
        line(&mut p, ALL, (0, 0), (4, 2), 3);
        assert_eq!(rows(&p), ["30000", "03300", "00033", "00000"]);
        let mut p = Pens::new(5, 4);
        rect(&mut p, ALL, (3, 2), (0, 0), 2);
        assert_eq!(rows(&p), ["22220", "20020", "22220", "00000"]);
        fill(&mut p, ALL, (1, 1), 1);
        assert_eq!(rows(&p), ["22220", "21120", "22220", "00000"], "inside only");
        fill(&mut p, ALL, (4, 3), 3);
        assert_eq!(rows(&p), ["22223", "21123", "22223", "33333"], "around the outside");
        // Nothing goes outside the area.
        let mut p = Pens::new(4, 2);
        line(&mut p, (1, 0, 2, 2), (0, 0), (3, 0), 1);
        fill(&mut p, (1, 0, 2, 2), (1, 1), 2);
        assert_eq!(rows(&p), ["0110", "0220"]);
    }

    #[test]
    fn mirrors_shifts_and_moves() {
        let mut p = pens(&["1200", "3000", "0000"]);
        mirror(&mut p, (0, 0, 2, 2), true);
        assert_eq!(rows(&p), ["2100", "0300", "0000"]);
        mirror(&mut p, (0, 0, 2, 2), false);
        assert_eq!(rows(&p), ["0300", "2100", "0000"]);
        shift(&mut p, (0, 0, 4, 3), 1, 0);
        assert_eq!(rows(&p), ["0030", "0210", "0000"]);
        shift(&mut p, (0, 0, 4, 3), -2, 1);
        assert_eq!(rows(&p), ["0000", "3000", "1002"], "what goes off one side comes in at the other");
        // A selection moved: lifted, the hole cleared, put down elsewhere.
        let mut p = pens(&["1100", "1100", "0000"]);
        let sel = clip(&p, ALL, (0, 0, 2, 2));
        let c = copy(&p, sel);
        clear(&mut p, ALL, sel, 0);
        paste(&mut p, ALL, &c, (2, 1));
        assert_eq!(rows(&p), ["0000", "0011", "0011"]);
        assert_eq!(clip(&p, (0, 0, 3, 3), (2, 2, 5, 5)), (2, 2, 1, 1));
    }

    #[test]
    fn saving_keeps_the_pictures_colours() {
        let p = example();
        let hero = assets::find(&p, Kind::Sprite, "sp_hero").unwrap();
        let data = p.files[hero.source()].clone();
        let orig = gc_studio::image::decode_png(&data).unwrap();
        let before = crate::images::import_of(&hero.v);
        let mut pens = gc_studio::image::to_pens(&orig, &before).unwrap();
        line(&mut pens, (0, 0, 16, 16), (0, 0), (15, 0), 3);
        put(&mut pens, (0, 0, 16, 16), 5, 5, 0);
        let q = save(&p, Kind::Sprite, "sp_hero", &pens).unwrap();
        let after = assets::find(&q, Kind::Sprite, "sp_hero").unwrap();
        let img = gc_studio::image::decode_png(&q.files[after.source()]).unwrap();
        let back = gc_studio::image::to_pens(&img, &crate::images::import_of(&after.v)).unwrap();
        assert_eq!(back, pens, "the saved picture converts back to what was drawn");
        let had: Vec<[u8; 3]> = assets::colours(&orig);
        assert!(assets::colours(&img).iter().all(|c| had.contains(c) || c[0] == c[1] && c[1] == c[2]), "its own colours, or greys");
        assert_eq!(img.px[5 * img.w + 5][3], 0, "pen 0 is see-through in a sprite that had see-through pixels");
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        // A picture of many colours becomes one of four.
        let grad = Rgba { w: 200, h: 160, px: (0..200 * 160).map(|i| [(i % 200) as u8, (i / 200) as u8, 90, 255]).collect() };
        let (q, id) = assets::import_background(&p, "grad.png", &gc_studio::image::encode_rgba(&grad), &Value::Null).unwrap();
        let bg = assets::find(&q, Kind::Background, &id).unwrap();
        let mut pens = crate::images::convert_pens(&q, &bg.v).unwrap();
        rect(&mut pens, (0, 0, 200, 160), (10, 10), (50, 40), 3);
        let r = save(&q, Kind::Background, &id, &pens).unwrap();
        let bg = assets::find(&r, Kind::Background, &id).unwrap();
        assert_eq!(crate::images::convert_pens(&r, &bg.v).unwrap(), pens, "the same pens, now exactly");
        assert!(bg.v["import"]["colourOrder"].as_array().is_some_and(|o| o.len() == 4));
        // An Aseprite sprite is drawn in Aseprite.
        assert!(!can_draw("sprites/x.aseprite"));
    }
}
