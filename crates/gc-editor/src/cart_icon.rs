//! The cartridge icon (`cart.icon` in project.json): the 64x64 picture the console shows when
//! two cartridges are in. A picture of another size is cropped to a square in its middle and
//! scaled to 64x64 by its import settings, so any picture will do.

use serde_json::{Value, json};

use crate::assets::{self, Kind};
use crate::model::{project_json, update_project_json};
use crate::project::Project;

/// The icon's size in pixels, each way.
pub const SIZE: usize = 64;

/// The icon's settings (`source` and `import`), if the game has one.
pub fn icon(p: &Project) -> Option<Value> {
    let i = project_json(p)["cart"]["icon"].clone();
    i["source"].is_string().then_some(i)
}

/// Whether a sprite or background uses `path` as its picture.
fn used_by_assets(p: &Project, path: &str) -> bool {
    [Kind::Sprite, Kind::Background].iter().any(|&k| assets::all(p, k).iter().any(|a| a.source() == path))
}

/// The import settings that make a `w` x `h` picture 64x64: none for one that is, else the
/// square in its middle, scaled by the nearest pixel for pixel art (4 colours or fewer).
fn fit(w: usize, h: usize, pixel_art: bool) -> Option<Value> {
    if (w, h) == (SIZE, SIZE) {
        return None;
    }
    let side = w.min(h);
    let (x, y) = ((w - side) / 2, (h - side) / 2);
    let mut i = json!({ "size": { "w": SIZE, "h": SIZE }, "scale": if pixel_art { "nearest" } else { "smooth" } });
    if w != h {
        i["crop"] = json!({ "x": x, "y": y, "w": side, "h": side });
    }
    Some(i)
}

/// The game with picture `name` (its file's bytes `data`) as its icon, in the game's folder as
/// icon.png (or .jpg), the old icon's file gone unless something else uses it.
pub fn set(p: &Project, name: &str, data: &[u8]) -> Result<Project, String> {
    let img = gc_studio::image::decode_image(data).map_err(|e| format!("{name} isn't a picture the studio can read: {e}"))?;
    let ext = match name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) {
        Some(e) if e == "jpg" || e == "jpeg" => "jpg",
        _ => "png",
    };
    let old = icon(p).and_then(|i| i["source"].as_str().map(str::to_owned));
    // icon.png, unless a sprite or background has that name: icon 2.png, ...
    let path = (1..)
        .map(|n| if n == 1 { format!("icon.{ext}") } else { format!("icon {n}.{ext}") })
        .find(|f| !used_by_assets(p, f))
        .unwrap();
    let mut q = p.clone();
    if let Some(old) = old.filter(|o| *o != path && !used_by_assets(p, o)) {
        q = q.with_file(&old, None);
    }
    let q = q.with_file(&path, Some(data.to_vec()));
    let import = fit(img.w, img.h, assets::colours(&img).len() <= 4);
    Ok(update_project_json(&q, |j| {
        let mut i = json!({ "source": path });
        if let Some(im) = import {
            i["import"] = im;
        }
        j["cart"]["icon"] = i;
    }))
}

/// The game without an icon, its file gone unless something else uses it.
pub fn remove(p: &Project) -> Project {
    let Some(i) = icon(p) else { return p.clone() };
    let src = i["source"].as_str().unwrap_or("").to_owned();
    let q = update_project_json(p, |j| {
        if let Some(c) = j["cart"].as_object_mut() {
            c.shift_remove("icon");
        }
    });
    if used_by_assets(&q, &src) { q } else { q.with_file(&src, None) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_studio::image::{Pens, encode_png, encode_rgba};

    fn picture(w: usize, h: usize) -> Vec<u8> {
        let mut p = Pens::new(w, h);
        for (i, px) in p.px.iter_mut().enumerate() {
            *px = (i % 4) as u8;
        }
        encode_png(&p, false)
    }

    fn builds(p: &Project) -> gc_studio::Build {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors))
    }

    #[test]
    fn a_new_game_has_an_icon_and_it_builds_into_the_header() {
        let p = crate::template::blank_project("Icon test");
        let i = icon(&p).expect("a default icon");
        assert!(p.files.contains_key(i["source"].as_str().unwrap()));
        let b = builds(&p);
        let h = gc_pack::find_header(&b.rom).unwrap().header;
        assert_ne!(h.icon, gc_pack::Icon::None, "the header points at an icon");
    }

    #[test]
    fn a_64_picture_is_used_as_it_is() {
        let p = remove(&crate::template::blank_project("T"));
        assert!(icon(&p).is_none());
        assert!(!p.files.contains_key("icon.png"), "its file went with it");
        let p = set(&p, "mine.png", &picture(64, 64)).unwrap();
        assert_eq!(icon(&p).unwrap(), json!({ "source": "icon.png" }));
        builds(&p);
    }

    #[test]
    fn another_size_is_cropped_square_and_scaled() {
        let p = set(&crate::template::blank_project("T"), "wide.png", &picture(200, 100)).unwrap();
        let i = icon(&p).unwrap();
        assert_eq!(i["import"], json!({ "size": { "w": 64, "h": 64 }, "scale": "nearest", "crop": { "x": 50, "y": 0, "w": 100, "h": 100 } }));
        builds(&p);
        // A photo (many colours) is scaled smoothly.
        let rgba = gc_studio::image::Rgba { w: 32, h: 32, px: (0..1024).map(|i| [(i % 256) as u8, (i / 4 % 256) as u8, 9, 255]).collect() };
        let p = set(&p, "photo.png", &encode_rgba(&rgba)).unwrap();
        assert_eq!(icon(&p).unwrap()["import"]["scale"], "smooth");
        builds(&p);
    }

    #[test]
    fn a_shared_picture_stays_and_a_name_in_use_is_not_taken() {
        // A sprite whose picture is icon.png: the icon goes to icon 2.png, and removing it
        // leaves the sprite's.
        let p = crate::template::blank_project("T");
        let p = remove(&p);
        let p = assets::update(&p, Kind::Sprite, "sp_hero", |v| v["source"] = "icon.png".into());
        let p = p.with_file("icon.png", Some(picture(16, 16)));
        let q = set(&p, "x.png", &picture(64, 64)).unwrap();
        assert_eq!(icon(&q).unwrap()["source"], "icon 2.png");
        assert_eq!(q.files["icon.png"].as_slice(), picture(16, 16).as_slice(), "the sprite's picture is kept");
        let r = remove(&q);
        assert!(!r.files.contains_key("icon 2.png") && r.files.contains_key("icon.png"));
    }

    #[test]
    fn a_file_that_isnt_a_picture_is_refused() {
        let e = set(&crate::template::blank_project("T"), "notes.png", b"hello").unwrap_err();
        assert!(e.contains("notes.png"), "{e}");
    }
}
