//! Pictures for the editor's views, converted by the compiler's own code
//! (`gc_studio::source_pens`), so the canvas shows the pens the cart will have.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use gc_studio::image::{Pens, Rgba};
use serde_json::Value;

use crate::project::Project;

/// The LCD's look for pens 0-3.
pub const LCD: [Color32; 4] = [
    Color32::from_rgb(0xdf, 0xff, 0x8f),
    Color32::from_rgb(0x6f, 0x8f, 0x4f),
    Color32::from_rgb(0x0f, 0x4f, 0x2f),
    Color32::from_rgb(0x00, 0x00, 0x00),
];

/// The same pens as plain greys, for those who'd rather judge shades without the green.
pub const GREYS: [Color32; 4] = [
    Color32::from_rgb(0xff, 0xff, 0xff),
    Color32::from_rgb(0xaa, 0xaa, 0xaa),
    Color32::from_rgb(0x55, 0x55, 0x55),
    Color32::from_rgb(0x00, 0x00, 0x00),
];

static SHOW_GREYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Show pictures in greys rather than the LCD's colours (the editor's setting, for every view).
pub fn set_greys(on: bool) {
    SHOW_GREYS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn greys() -> bool {
    SHOW_GREYS.load(std::sync::atomic::Ordering::Relaxed)
}

/// How pen `v` (0-3) is shown: the LCD's colour, or a grey.
pub fn shade(v: u8) -> Color32 {
    if greys() { GREYS[v as usize & 3] } else { LCD[v as usize & 3] }
}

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
    originals: HashMap<String, (usize, Arc<Result<Rgba, String>>)>,
    /// A background layer's picture, as `layers::picture_pens` makes it, by (path, import
    /// settings).
    layers: HashMap<(String, String), Cached<Pens>>,
}

/// A picture made once and kept, with the project version it was made for.
type Cached<T> = (usize, Arc<Result<T, String>>);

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

    /// A background layer's picture as pens, see-through pixels `layers::CLEAR`.
    pub fn layer(&mut self, p: &Project, path: &str, import: &Value) -> Arc<Result<Pens, String>> {
        let ptr = p.files.get(path).map_or(0, |d| Arc::as_ptr(d) as usize);
        let key = (path.to_owned(), import.to_string());
        if let Some((at, pens)) = self.layers.get(&key)
            && *at == ptr
        {
            return pens.clone();
        }
        let pens = Arc::new(crate::layers::picture_pens(p, path, import));
        self.layers.insert(key, (ptr, pens.clone()));
        pens
    }

    /// `path` as its file has it, in colour (for "before" previews).
    pub fn original(&mut self, p: &Project, path: &str) -> Arc<Result<Rgba, String>> {
        let Some(data) = p.files.get(path) else { return Arc::new(Err(format!("{path} is missing"))) };
        let ptr = Arc::as_ptr(data) as usize;
        if let Some((at, img)) = self.originals.get(path)
            && *at == ptr
        {
            return img.clone();
        }
        let img = Arc::new(original(path, data));
        self.originals.insert(path.to_owned(), (ptr, img.clone()));
        img
    }

    /// A texture for pens (a background or a frame), made once per `key` and `version`.
    pub fn texture(&mut self, ctx: &egui::Context, key: &str, version: usize, make: impl FnOnce() -> ColorImage) -> TextureHandle {
        // Textures follow the greys setting: switching it makes them again.
        let version = version.wrapping_mul(2) | greys() as usize;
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

/// The import settings of a background's or sprite's JSON, as the compiler reads them.
pub fn import_of(owner: &Value) -> gc_studio::image::Import {
    gc_studio::json::parse(&owner.to_string())
        .ok()
        .and_then(|v| gc_studio::project::import(&gc_studio::project::N::root(&v)).ok())
        .unwrap_or_default()
}

/// A background's or sprite's picture as pens.
pub fn convert_pens(p: &Project, owner: &Value) -> Result<Pens, String> {
    let path = owner["source"].as_str().unwrap_or("");
    let data = p.files.get(path).ok_or_else(|| format!("{path} is missing"))?;
    convert(path, data, owner).map(|x| x.pens)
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
            px.push(if v == crate::layers::CLEAR || (transparent && v == 0) { Color32::TRANSPARENT } else { shade(v) });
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
    crate::assets::frame_rect(frame, pic.frame)
}

/// A picture as its file has it, in colour: a PNG, or an Aseprite file's frames side by side
/// (as `gc_studio::source_pens` lays them out).
fn original(path: &str, data: &[u8]) -> Result<Rgba, String> {
    if !crate::assets::is_aseprite(path) {
        return gc_studio::image::decode_image(data);
    }
    let ase = gc_studio::aseprite::decode(data)?;
    let n = ase.frames.len();
    let mut strip = Rgba { w: ase.w * n, h: ase.h, px: vec![[0; 4]; ase.w * n * ase.h] };
    for (i, f) in ase.frames.iter().enumerate() {
        for y in 0..ase.h {
            strip.px[y * strip.w + i * ase.w..][..ase.w].copy_from_slice(&f.px[y * ase.w..][..ase.w]);
        }
    }
    Ok(strip)
}

/// An RGBA picture as an image.
pub fn rgba_image(img: &Rgba) -> ColorImage {
    let px = img.px.iter().map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])).collect();
    ColorImage::new([img.w, img.h], px)
}

/// A number that changes when `p` does (a texture's version).
pub fn hash_pens(p: &Pens) -> usize {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.hash(&mut h);
    h.finish() as usize
}
