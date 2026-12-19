//! Pictures imported with the editor's operations end up on the console's screen as the
//! editor shows them: a background with its shades remapped, and an animated sprite cut from
//! a PNG sheet, standing on its origin.

use gc_editor::assets::{self, Kind};
use gc_editor::model::{add_actor, update_scene};
use gc_editor::play::{BiosChoice, Console};
use gc_editor::template::blank_project;
use gc_studio::image::{Import, Pens, decode_png, encode_png};
use serde_json::Value;

const W: usize = 200;

/// Stripes of all four pens, so a remap shows everywhere.
fn background() -> Pens {
    let mut p = Pens::new(200, 160);
    for y in 0..160 {
        for x in 0..200 {
            p.px[y * 200 + x] = ((x / 5 + y / 7) % 4) as u8;
        }
    }
    p
}

/// Two 8x12 frames side by side: a block of pen 3, then of pen 2, with see-through edges.
fn sheet() -> Pens {
    let mut p = Pens::new(16, 12);
    for (i, pen) in [3u8, 2].into_iter().enumerate() {
        for y in 2..12 {
            for x in 1..7 {
                p.px[y * 16 + i * 8 + x] = pen;
            }
        }
    }
    p
}

#[test]
fn imported_pictures_show_on_the_console_as_in_the_editor() {
    let p = blank_project("Pictures");
    let bg_png = encode_png(&background(), false);
    let (p, bg) = assets::import_background(&p, "stripes.png", &bg_png, &Value::Null).unwrap();
    // Reverse the shades: the darkest colour becomes pen 0 and so on.
    let mut cols = assets::colours(&decode_png(&bg_png).unwrap());
    let before = gc_studio::source_pens("x.png", &bg_png, &Import::default()).unwrap().0;
    let pen_of = |c: [u8; 3], img: &gc_studio::image::Rgba| {
        let i = img.px.iter().position(|q| [q[0], q[1], q[2]] == c).unwrap();
        before.px[i]
    };
    let img = decode_png(&bg_png).unwrap();
    cols.sort_by_key(|&c| pen_of(c, &img));
    let reversed: Vec<([u8; 3], u8)> = cols.iter().map(|&c| (c, 3 - pen_of(c, &img))).collect();
    let order = assets::colour_order(&reversed);
    let p = assets::update(&p, Kind::Background, &bg, |v| v["import"]["colourOrder"] = order.clone());
    let p = update_scene(&p, "sc_start", |s| {
        s["background"] = bg.clone().into();
        s["collision"] = serde_json::json!(vec![".".repeat(25); 20]);
    });

    let (p, sp) = assets::import_sprite(&p, "blocks.png", &encode_png(&sheet(), true), (8, 12), &Value::Null).unwrap();
    let (p, _) = add_actor(&p, "sc_start", &sp, 40, 60);

    // What the editor shows: the background as converted with its settings.
    let a = assets::find(&p, Kind::Background, &bg).unwrap();
    let v = gc_studio::json::parse(&a.v.to_string()).unwrap();
    let import = gc_studio::project::import(&gc_studio::project::N::root(&v)).unwrap();
    let shown = gc_studio::source_pens(a.source(), &p.files[a.source()], &import).unwrap().0;
    assert_eq!(shown.px[0], 3 - before.px[0], "remapped");

    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let bios = BiosChoice::find(None);
    let mut c = Console::new(&bios, &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    for _ in 0..10 {
        c.frame();
    }
    let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
    let fb = c.sys.framebuffer();
    // The background, away from the player (at 100, 86) and the actor.
    for y in 100..160 {
        for x in 0..W {
            assert_eq!(fb[y * W + x], pal[shown.at(x, y) as usize], "background pixel ({x},{y})");
        }
    }
    // The actor: origin (4, 12) at (40, 60), so the frame's top-left is (36, 48). Both
    // frames play, 8 ticks each; see-through pixels show the background.
    let frame_on_screen = |fb: &[u8], f: usize| {
        (0..12).all(|y| {
            (0..8).all(|x| {
                let pen = match sheet().at(f * 8 + x, y) {
                    0 => shown.at(36 + x, 48 + y),
                    v => v,
                };
                fb[(48 + y) * W + 36 + x] == pal[pen as usize]
            })
        })
    };
    let mut seen = [false; 2];
    for _ in 0..40 {
        c.frame();
        let fb = c.sys.framebuffer();
        let which: Vec<usize> = (0..2).filter(|&f| frame_on_screen(fb, f)).collect();
        assert_eq!(which.len(), 1, "one of the two frames, exactly, is on screen");
        seen[which[0]] = true;
    }
    assert_eq!(seen, [true, true], "the animation plays");
}

/// A 400x300 "photo": smooth gradients, a bright disc and a little noise, so it has far
/// more than 4 colours and the window's adjustments apply.
pub fn photo() -> gc_studio::image::Rgba {
    let (w, h) = (400usize, 300usize);
    let mut seed = 12345u32;
    let px = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let noise = (seed >> 16) % 20;
            let d = ((x - 260.0).powi(2) + (y - 120.0).powi(2)).sqrt();
            let disc = if d < 60.0 { 90.0 } else { 0.0 };
            let v = (x / w as f32 * 120.0 + y / h as f32 * 60.0 + disc + noise as f32).min(255.0) as u8;
            [v, (v as u16 * 9 / 10) as u8, (v as u16 * 7 / 10) as u8, 255]
        })
        .collect();
    gc_studio::image::Rgba { w, h, px }
}

#[test]
fn a_photo_shows_on_the_console_as_the_import_window_showed_it() {
    use gc_editor::import_ui::{ImportUi, Outcome, Target};
    let p = blank_project("Photo");
    let png = gc_studio::image::encode_rgba(&photo());
    let mut w = ImportUi::open(Kind::Background, Target::New, "C:/pics/forest.png", png, Default::default(), None).unwrap();
    // Cropped to the screen's shape: 375x300 from the middle, scaled to 200x160.
    assert_eq!(w.settings["crop"], serde_json::json!({ "x": 12, "y": 0, "w": 375, "h": 300 }));
    assert_eq!(w.settings["size"], serde_json::json!({ "w": 200, "h": 160 }));
    assert!(!w.few_colours());
    w.preset("photo");
    assert_eq!(w.settings["dither"], "diffusion");
    assert!(w.settings["levels"].is_array());
    let shown = w.pens().as_ref().clone().unwrap();
    assert!((0..4).all(|pen| shown.px.contains(&pen)), "every shade is used");
    let Outcome::Done(p, _, Some(bg)) = w.finish(&p).unwrap() else { panic!("not done") };
    let p = update_scene(&p, "sc_start", |s| {
        s["background"] = bg.clone().into();
        s["collision"] = serde_json::json!(vec![".".repeat(25); 20]);
    });

    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let bios = BiosChoice::find(None);
    let mut c = Console::new(&bios, &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    for _ in 0..10 {
        c.frame();
    }
    let pal = gc_core::system::lcd_palette(c.sys.peek(gc_core::regs::LCDC));
    let fb = c.sys.framebuffer();
    // Away from the player (at 100, 86).
    for y in 100..160 {
        for x in 0..W {
            assert_eq!(fb[y * W + x], pal[shown.at(x, y) as usize], "background pixel ({x},{y})");
        }
    }
}
