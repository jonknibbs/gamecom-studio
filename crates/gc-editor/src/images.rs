//! Pictures for the editor's views, converted by the compiler's own code
//! (`gc_studio::source_pens`), so the canvas shows the pens the cart will have.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use gc_studio::image::Pens;
use serde_json::Value;

use crate::project::Project;

/// The LCD's look for pens 0-3.
pub const LCD: [Color32; 4] = [
    Color32::from_rgb(0xdf, 0xff, 0x8f),
    Color32::from_rgb(0x6f, 0x8f, 0x4f),
    Color32::from_rgb(0x0f, 0x4f, 0x2f),
    Color32::from_rgb(0x00, 0x00, 0x00),
];

/// A picture, or why it couldn't be made.
pub type Converted = Arc<Result<Picture, String>>;

/// A converted image: pens, and for Aseprite files each frame's width and height.
pub struct Picture {
    pub pens: Pens,
    pub frame: Option<(usize, usize)>,
}

/// Converted images and their textures, kept while their file and import settings are the
/// same (files are shared between project values, so the pointer says it's unchanged).
#[derive(Default)]
pub struct Images {
    /// (path, import settings) -> (the file's pointer, its picture).
    pictures: HashMap<(String, String), (usize, Converted)>,
    textures: HashMap<String, (usize, TextureHandle)>,
}

impl Images {
    /// `path` converted with the import settings of `owner` (its background or sprite JSON).
    pub fn picture(&mut self, p: &Project, path: &str, owner: &Value) -> Arc<Result<Picture, String>> {
        let Some(data) = p.files.get(path) else { return Arc::new(Err(format!("{path} is missing"))) };
        let key = (path.to_owned(), owner["import"].to_string());
        let ptr = Arc::as_ptr(data) as usize;
        if let Some((at, pic)) = self.pictures.get(&key)
            && *at == ptr
        {
            return pic.clone();
        }
        let pic = Arc::new(convert(path, data, owner));
        self.pictures.insert(key, (ptr, pic.clone()));
        pic
    }

    /// A texture for pens (a background or a frame), made once per `key` and `version`.
    pub fn texture(&mut self, ctx: &egui::Context, key: &str, version: usize, make: impl FnOnce() -> ColorImage) -> TextureHandle {
        if let Some((v, t)) = self.textures.get(key)
            && *v == version
        {
            return t.clone();
        }
        let t = ctx.load_texture(key, make(), TextureOptions::NEAREST);
        self.textures.insert(key.to_owned(), (version, t.clone()));
        t
    }
}

fn convert(path: &str, data: &[u8], owner: &Value) -> Result<Picture, String> {
    let v = gc_studio::json::parse(&owner.to_string()).map_err(|e| e.to_string())?;
    let import = gc_studio::project::import(&gc_studio::project::N::root(&v))?;
    let (pens, fs) = gc_studio::source_pens(path, data, &import).map_err(|e| format!("{path}: {e}"))?;
    Ok(Picture { pens, frame: fs.map(|(w, h, _)| (w, h)) })
}

/// Pens (a rectangle of them, mirrored if asked) as an image; pen 0 see-through if `transparent`.
pub fn color_image(p: &Pens, r: (usize, usize, usize, usize), mirror: bool, transparent: bool) -> ColorImage {
    let (rx, ry, rw, rh) = r;
    let mut px = Vec::with_capacity(rw * rh);
    for y in 0..rh {
        for x in 0..rw {
            let sx = rx + if mirror { rw - 1 - x } else { x };
            let v = if sx < p.w && ry + y < p.h { p.at(sx, ry + y) } else { 0 };
            px.push(if transparent && v == 0 { Color32::TRANSPARENT } else { LCD[v as usize & 3] });
        }
    }
    ColorImage::new([rw, rh], px)
}

/// The frame a sprite stands in facing `dir` (animation `anim`, else `idle`, else the first),
/// as the compiler picks it: `all`, or `side` (mirrored for left unless there is `left`), with
/// `down` and `up` falling back to `side`. Returns the frame's JSON and whether it's mirrored.
pub fn standing_frame<'a>(sprite: &'a Value, dir: &str, anim: Option<&str>) -> Option<(&'a Value, bool)> {
    let anims = sprite["animations"].as_object()?;
    let a = anim.and_then(|n| anims.get(n)).or_else(|| anims.get("idle")).or_else(|| anims.values().next())?;
    let f = &a["facings"];
    let first = |k: &str| f[k].as_array().and_then(|v| v.first());
    let (frame, mirror) = if let Some(x) = first("all") {
        (x, false)
    } else if dir == "left" {
        first("left").map(|x| (x, false)).or_else(|| first("side").map(|x| (x, true)))?
    } else if dir != "right"
        && let Some(x) = first(dir)
    {
        (x, false)
    } else {
        (first("side")?, false)
    };
    Some((frame, mirror))
}

/// A frame's rectangle in its sprite's picture.
pub fn frame_rect(frame: &Value, pic: &Picture) -> (usize, usize, usize, usize) {
    let g = |k: &str| frame["rect"][k].as_u64().unwrap_or(0) as usize;
    match (frame["rect"].is_object(), pic.frame) {
        (true, _) => (g("x"), g("y"), g("w"), g("h")),
        (false, Some((w, h))) => (frame["sourceFrame"].as_u64().unwrap_or(0) as usize * w, 0, w, h),
        _ => (0, 0, 1, 1),
    }
}
