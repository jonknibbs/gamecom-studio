//! Background layers (phase 29; `docs/studio.md`, Background layers): a background drawn as a
//! stack of pictures and stamp layers, bottom first, flattened into its `source` so the
//! compiler and every other tool read one picture as before.
//!
//! The flattening is kept in step by `settle`, which `History::apply` runs on every change:
//! when what a layered background shows changed (its JSON, a layer's picture, a stamp a stamp
//! layer places) and its `source` didn't, `source` is written again in the same undo step. A
//! `source` changed by itself (another program, an older editor) is left alone: `stale` finds
//! it, and the window asks what to do.
//!
//! A layer's pixels are pens 0-3, or `CLEAR` where it's see-through.

use gc_studio::image::Pens;
use serde_json::{Map, Value, json};

use crate::assets::{self, Asset, Kind};
use crate::project::Project;

/// A see-through pixel in a layer's pens.
pub const CLEAR: u8 = 4;

/// The id of the one layer a background without layers is shown as; the bottom layer keeps it
/// when the background gains layers.
pub const ONE: &str = "ly_picture";

/// The most layers a background has (the schema's limit).
pub const MAX: usize = 32;

/// A stamp placed on a stamp layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// The stamp's PNG in the game (`stamps/<name>.png`).
    pub stamp: String,
    pub x: i64,
    pub y: i64,
    pub flip: bool,
    pub variant: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// A picture: drawn (no import settings, a PNG of the four greys with see-through pixels),
    /// or imported (the original and its settings).
    Picture { path: String, import: Value },
    /// Stamps placed as items, in drawing order.
    Stamps(Vec<Placed>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub hidden: bool,
    pub locked: bool,
    pub content: Content,
}

impl Layer {
    pub fn is_stamps(&self) -> bool {
        matches!(self.content, Content::Stamps(_))
    }

    /// A picture layer turned into shades as it's imported: drawing on it turns it into its
    /// shades first.
    pub fn imported(&self) -> bool {
        // A drawn picture keeps only the colours it maps to the four shades.
        matches!(&self.content, Content::Picture { import, path } if import.as_object().is_some_and(|o| o.keys().any(|k| k != "colourOrder")) || !path.to_ascii_lowercase().ends_with(".png"))
    }

    pub fn picture(&self) -> Option<&str> {
        match &self.content {
            Content::Picture { path, .. } => Some(path),
            Content::Stamps(_) => None,
        }
    }

    pub fn items(&self) -> &[Placed] {
        match &self.content {
            Content::Stamps(s) => s,
            Content::Picture { .. } => &[],
        }
    }
}

/// Whether a background is drawn as layers (has `layers`).
pub fn is_layered(bg: &Value) -> bool {
    bg["layers"].as_array().is_some_and(|a| !a.is_empty())
}

/// A background's layers, bottom first; one without `layers` is its one picture.
pub fn list(bg: &Value) -> Vec<Layer> {
    match bg["layers"].as_array().filter(|a| !a.is_empty()) {
        Some(a) => a.iter().filter_map(parse).collect(),
        None => vec![Layer {
            id: ONE.into(),
            name: "Picture".into(),
            hidden: false,
            locked: false,
            content: Content::Picture { path: bg["source"].as_str().unwrap_or("").to_owned(), import: bg["import"].clone() },
        }],
    }
}

fn parse(v: &Value) -> Option<Layer> {
    let content = if let Some(items) = v["stamps"].as_array() {
        Content::Stamps(
            items
                .iter()
                .filter_map(|s| {
                    Some(Placed {
                        stamp: s["stamp"].as_str()?.to_owned(),
                        x: s["x"].as_i64()?,
                        y: s["y"].as_i64()?,
                        flip: s["flip"].as_bool().unwrap_or(false),
                        variant: s["variant"].as_u64().unwrap_or(0) as usize,
                    })
                })
                .collect(),
        )
    } else {
        Content::Picture { path: v["picture"].as_str()?.to_owned(), import: v["import"].clone() }
    };
    Some(Layer {
        id: v["id"].as_str()?.to_owned(),
        name: v["name"].as_str().unwrap_or("Layer").to_owned(),
        hidden: v["hidden"].as_bool().unwrap_or(false),
        locked: v["locked"].as_bool().unwrap_or(false),
        content,
    })
}

fn to_value(l: &Layer) -> Value {
    let mut o = Map::new();
    o.insert("id".into(), l.id.clone().into());
    o.insert("name".into(), l.name.clone().into());
    if l.hidden {
        o.insert("hidden".into(), true.into());
    }
    if l.locked {
        o.insert("locked".into(), true.into());
    }
    match &l.content {
        Content::Picture { path, import } => {
            o.insert("picture".into(), path.clone().into());
            if import.as_object().is_some_and(|i| !i.is_empty()) {
                o.insert("import".into(), import.clone());
            }
        }
        Content::Stamps(items) => {
            let items: Vec<Value> = items
                .iter()
                .map(|s| {
                    let mut i = Map::new();
                    i.insert("stamp".into(), s.stamp.clone().into());
                    i.insert("x".into(), s.x.into());
                    i.insert("y".into(), s.y.into());
                    if s.flip {
                        i.insert("flip".into(), true.into());
                    }
                    if s.variant > 0 {
                        i.insert("variant".into(), s.variant.into());
                    }
                    Value::Object(i)
                })
                .collect();
            o.insert("stamps".into(), items.into());
        }
    }
    Value::Object(o)
}

/// The stem of a background's JSON file: `backgrounds/house.json` is `house`.
fn stem(a: &Asset) -> String {
    a.path.rsplit('/').next().unwrap_or(&a.path).trim_end_matches(".json").to_owned()
}

/// Where a background's flattened picture goes once it has layers.
pub fn flat_path(a: &Asset) -> String {
    format!("backgrounds/{}.flat.png", stem(a))
}

/// Where a background's drawn layer `id` keeps its picture.
pub fn layer_path(a: &Asset, id: &str) -> String {
    format!("backgrounds/{}.layers/{id}.png", stem(a))
}

/// `pens` (pens 0-3, `CLEAR` see-through) as a PNG of the four greys.
pub fn encode(pens: &Pens) -> Vec<u8> {
    let mask: Vec<bool> = pens.px.iter().map(|&v| v != CLEAR).collect();
    let opaque = Pens { w: pens.w, h: pens.h, px: pens.px.iter().map(|&v| if v == CLEAR { 0 } else { v & 3 }).collect() };
    crate::stamps::encode_masked(&opaque, &mask)
}

/// A picture as a layer's pens: converted as the compiler converts it, see-through where its
/// alpha is under a half (when it isn't cropped or scaled: an imported picture cropped or
/// scaled is opaque).
pub fn picture_pens(p: &Project, path: &str, import: &Value) -> Result<Pens, String> {
    let data = p.files.get(path).ok_or_else(|| format!("{path} is missing"))?;
    let imp = assets::import_settings(import);
    let (mut pens, _) = gc_studio::source_pens(path, data, &imp).map_err(|e| format!("{path}: {e}"))?;
    if !imp.reframes()
        && !assets::is_aseprite(path)
        && let Ok(img) = gc_studio::image::decode_image(data)
        && (img.w, img.h) == (pens.w, pens.h)
    {
        for (v, c) in pens.px.iter_mut().zip(&img.px) {
            if c[3] < 128 {
                *v = CLEAR;
            }
        }
    }
    Ok(pens)
}

/// The stamp at `path` as a stamp layer draws it: the game's (just its picture and variants),
/// else a library's.
fn stamp_choice(p: &Project, path: &str) -> Option<crate::stamps::Choice> {
    match p.files.get(path) {
        Some(data) => {
            let (pens, mask) = crate::stamps::decode(data)?;
            let variants = crate::stamps::variants_of(p, path);
            Some(crate::stamps::Choice { path: path.to_owned(), name: crate::stamps::name_of(path), pens, mask, add: None, walls: vec![], variants, terrain: false, ground: None })
        }
        None => crate::stamps::find(p, path),
    }
}

/// One placed stamp as it's drawn: its variant, mirrored if flipped.
pub fn placed_choice(p: &Project, s: &Placed) -> Option<crate::stamps::Choice> {
    let c = stamp_choice(p, &s.stamp)?;
    let one = c.piece(s.variant.min(c.variants.max(1) - 1));
    Some(if s.flip { one.flipped() } else { one })
}

/// A stamp layer's items drawn on a see-through picture `w` x `h`.
pub fn stamps_pens(p: &Project, items: &[Placed], w: usize, h: usize) -> Pens {
    let mut pens = Pens { w, h, px: vec![CLEAR; w * h] };
    let area = (0, 0, w as i64, h as i64);
    let mut cache: Vec<(String, Option<crate::stamps::Choice>)> = vec![];
    for s in items {
        let key = format!("{}:{}:{}", s.stamp, s.variant, s.flip);
        let c = match cache.iter().find(|(k, _)| *k == key) {
            Some((_, c)) => c.clone(),
            None => {
                let c = placed_choice(p, s);
                cache.push((key, c.clone()));
                c
            }
        };
        if let Some(c) = c {
            crate::stamps::paint(&mut pens, area, &c, (s.x, s.y));
        }
    }
    pens
}

/// `pens` made `w` x `h`: cut, or padded with see-through.
pub fn fit(pens: Pens, w: usize, h: usize) -> Pens {
    if (pens.w, pens.h) == (w, h) {
        return pens;
    }
    let mut out = Pens { w, h, px: vec![CLEAR; w * h] };
    for y in 0..h.min(pens.h) {
        for x in 0..w.min(pens.w) {
            out.px[y * w + x] = pens.px[y * pens.w + x];
        }
    }
    out
}

/// A layer's pens, `w` x `h`.
pub fn layer_pens(p: &Project, l: &Layer, w: usize, h: usize) -> Result<Pens, String> {
    match &l.content {
        Content::Picture { path, import } => Ok(fit(picture_pens(p, path, import)?, w, h)),
        Content::Stamps(items) => Ok(stamps_pens(p, items, w, h)),
    }
}

/// A layered background's size: its bottom picture layer's (else its flattened picture's).
pub fn size(p: &Project, bg: &Value) -> Result<(usize, usize), String> {
    for l in list(bg) {
        if let Content::Picture { path, import } = &l.content {
            let pens = picture_pens(p, path, import)?;
            return Ok((pens.w, pens.h));
        }
    }
    let src = bg["source"].as_str().unwrap_or("");
    let data = p.files.get(src).ok_or_else(|| format!("{src} is missing"))?;
    let pens = gc_studio::source_pens(src, data, &Default::default())?.0;
    Ok((pens.w, pens.h))
}

/// `top` laid over `under`: its see-through pixels leave `under` showing.
pub fn overlay(under: &mut Pens, top: &Pens) {
    for (u, &t) in under.px.iter_mut().zip(&top.px) {
        if t != CLEAR {
            *u = t;
        }
    }
}

/// See-through pixels shown as the lightest shade, as the cart shows them.
pub fn opaque(mut pens: Pens) -> Pens {
    for v in &mut pens.px {
        if *v == CLEAR {
            *v = 0;
        }
    }
    pens
}

/// The background as the cart shows it: its shown layers, each over the ones below; where
/// none paints, the lightest shade.
pub fn flatten(p: &Project, bg: &Value) -> Result<Pens, String> {
    let (w, h) = size(p, bg)?;
    let mut out = Pens { w, h, px: vec![CLEAR; w * h] };
    for l in list(bg).iter().filter(|l| !l.hidden) {
        overlay(&mut out, &layer_pens(p, l, w, h)?);
    }
    Ok(opaque(out))
}

/// What's under and over layer `id` as the canvas shows them (the layer itself drawn between):
/// the shown layers below flattened (opaque), and those above (see-through where none paints).
pub fn stack(p: &Project, bg: &Value, id: &str) -> Result<(Pens, Pens), String> {
    let (w, h) = size(p, bg)?;
    let layers = list(bg);
    let at = layers.iter().position(|l| l.id == id).ok_or("That layer is gone.")?;
    let mut below = Pens { w, h, px: vec![CLEAR; w * h] };
    let mut above = Pens { w, h, px: vec![CLEAR; w * h] };
    for (k, l) in layers.iter().enumerate().filter(|(k, l)| !l.hidden && *k != at) {
        overlay(if k < at { &mut below } else { &mut above }, &layer_pens(p, l, w, h)?);
    }
    Ok((opaque(below), above))
}

/// The canvas's picture: `layer` between what's below and above it.
pub fn compose(below: &Pens, layer: &Pens, above: &Pens) -> Pens {
    let mut out = below.clone();
    if (out.w, out.h) != (layer.w, layer.h) {
        return opaque(layer.clone());
    }
    overlay(&mut out, layer);
    overlay(&mut out, above);
    out
}

fn background(p: &Project, id: &str) -> Result<Asset, String> {
    assets::find(p, Kind::Background, id).ok_or_else(|| "That background is gone.".to_owned())
}

/// `q` (`before` with any files the change makes) with background `a`'s layers set to
/// `layers`, flattened. A background without layers gains them: its picture (and import
/// settings) become the bottom layer where it is, and `source` the flattened picture's path.
fn put(before: &Project, q: &Project, a: &Asset, layers: &[Layer]) -> Project {
    let mut v = a.v.clone();
    if !is_layered(&v) {
        v["source"] = flat_path(a).into();
        if let Some(o) = v.as_object_mut() {
            o.shift_remove("import");
        }
    }
    v["layers"] = layers.iter().map(to_value).collect::<Vec<_>>().into();
    settle_one(before, &q.with_json(&a.path, &v), &a.path)
}

/// A layer id not used in `layers`.
fn fresh_id(layers: &[Layer]) -> String {
    (1..).map(|n| format!("ly_{n}")).find(|id| !layers.iter().any(|l| &l.id == id)).unwrap()
}

/// A layer name not used in `layers`: "Layer 2".
fn fresh_name(layers: &[Layer], base: &str) -> String {
    (1..)
        .map(|n| if n == 1 && base != "Layer" { base.to_owned() } else { format!("{base} {}", n + if base == "Layer" { layers.len() } else { 0 }) })
        .find(|n| !layers.iter().any(|l| &l.name == n))
        .unwrap()
}

/// Give background `bg` layers, if it hasn't any: its picture becomes the bottom layer.
pub fn make_layered(p: &Project, bg: &str) -> Result<Project, String> {
    let a = background(p, bg)?;
    if is_layered(&a.v) {
        return Ok(p.clone());
    }
    Ok(put(p, p, &a, &list(&a.v)))
}

/// A new layer over layer `over` (None: on top), empty: a picture layer, or a stamp layer.
/// Returns its id.
pub fn add(p: &Project, bg: &str, over: Option<&str>, stamps: bool) -> Result<(Project, String), String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    if layers.len() >= MAX {
        return Err(format!("A background has at most {MAX} layers."));
    }
    let (w, h) = size(p, &a.v)?;
    let id = fresh_id(&layers);
    let name = fresh_name(&layers, if stamps { "Stamps" } else { "Layer" });
    let mut q = p.clone();
    let content = if stamps {
        Content::Stamps(vec![])
    } else {
        let path = layer_path(&a, &id);
        q = q.with_file(&path, Some(encode(&Pens { w, h, px: vec![CLEAR; w * h] })));
        Content::Picture { path, import: Value::Null }
    };
    let at = over.and_then(|o| layers.iter().position(|l| l.id == o)).map_or(layers.len(), |k| k + 1);
    layers.insert(at, Layer { id: id.clone(), name, hidden: false, locked: false, content });
    Ok((put(p, &q, &a, &layers), id))
}

/// A picture layer from an imported picture (`file`, `data`, import settings), over layer
/// `over` (None: on top). Returns its id.
pub fn add_imported(p: &Project, bg: &str, over: Option<&str>, file: &str, data: &[u8], settings: &Value) -> Result<(Project, String), String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    if layers.len() >= MAX {
        return Err(format!("A background has at most {MAX} layers."));
    }
    let id = fresh_id(&layers);
    let ext = assets::extension(file);
    let path = format!("backgrounds/{}.layers/{id}.{ext}", stem(&a));
    let q = p.with_file(&path, Some(data.to_vec()));
    picture_pens(&q, &path, settings)?;
    let name = fresh_name(&layers, &assets::name_from_file(file));
    let at = over.and_then(|o| layers.iter().position(|l| l.id == o)).map_or(layers.len(), |k| k + 1);
    layers.insert(at, Layer { id: id.clone(), name, hidden: false, locked: false, content: Content::Picture { path, import: settings.clone() } });
    Ok((put(p, &q, &a, &layers), id))
}

/// Layer `id`'s import settings changed (and, given `new` = (file name, data), its picture):
/// it becomes an imported layer. Scenes using the background have their walls fitted if its
/// size changes (the bottom layer's picture sets it).
pub fn set_import(p: &Project, bg: &str, id: &str, settings: &Value, new: Option<(&str, &[u8])>) -> Result<Project, String> {
    let a = background(p, bg)?;
    let before = crate::model::background_size(p, bg);
    let l = list(&a.v).into_iter().find(|l| l.id == id).ok_or("That layer is gone.")?;
    let old = l.picture().ok_or("A stamp layer has no picture to adjust.")?.to_owned();
    let mut q = p.clone();
    let path = match new {
        Some((file, data)) => {
            let path = format!("backgrounds/{}.layers/{id}.{}", stem(&a), assets::extension(file));
            if path != old && !used_elsewhere(p, &old, bg, id) {
                q = q.with_file(&old, None);
            }
            q = q.with_file(&path, Some(data.to_vec()));
            path
        }
        None => old,
    };
    picture_pens(&q, &path, settings)?;
    let q = update(&q, bg, id, |l| l.content = Content::Picture { path, import: settings.clone() })?;
    let (w, h) = crate::model::background_size(&q, bg);
    if !assets::background_size_ok(w, h) {
        return Err(format!("A background is 200x160 or bigger, up to 2040 each way, in multiples of 8 ({w}x{h})."));
    }
    let mut q = q;
    if (w, h) != before {
        for s in crate::model::scenes(&q) {
            if s.scene["background"] == bg {
                q = crate::model::update_scene(&q, s.id(), |sc| crate::model::fit_collision(sc, w / 8, h / 8));
            }
        }
    }
    Ok(q)
}

/// Change layer `id` of background `bg` with `f`.
pub fn update(p: &Project, bg: &str, id: &str, f: impl FnOnce(&mut Layer)) -> Result<Project, String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    let l = layers.iter_mut().find(|l| l.id == id).ok_or("That layer is gone.")?;
    f(l);
    Ok(put(p, p, &a, &layers))
}

pub fn rename(p: &Project, bg: &str, id: &str, name: &str) -> Result<Project, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A layer needs a name.".into());
    }
    update(p, bg, id, |l| l.name = name.to_owned())
}

pub fn set_hidden(p: &Project, bg: &str, id: &str, hidden: bool) -> Result<Project, String> {
    update(p, bg, id, |l| l.hidden = hidden)
}

pub fn set_locked(p: &Project, bg: &str, id: &str, locked: bool) -> Result<Project, String> {
    update(p, bg, id, |l| l.locked = locked)
}

/// Move layer `id` to place `to` (0: the bottom).
pub fn move_to(p: &Project, bg: &str, id: &str, to: usize) -> Result<Project, String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    let from = layers.iter().position(|l| l.id == id).ok_or("That layer is gone.")?;
    let l = layers.remove(from);
    layers.insert(to.min(layers.len()), l);
    Ok(put(p, p, &a, &layers))
}

/// A copy of layer `id` just above it. Returns the copy's id.
pub fn duplicate(p: &Project, bg: &str, id: &str) -> Result<(Project, String), String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    if layers.len() >= MAX {
        return Err(format!("A background has at most {MAX} layers."));
    }
    let at = layers.iter().position(|l| l.id == id).ok_or("That layer is gone.")?;
    let mut copy = layers[at].clone();
    copy.id = fresh_id(&layers);
    copy.name = fresh_name(&layers, &format!("{} copy", layers[at].name));
    let mut q = p.clone();
    if let Content::Picture { path, import } = &copy.content {
        // A copy is drawn: its own picture, as the original shows.
        let (w, h) = size(p, &a.v)?;
        let pens = fit(picture_pens(p, path, import)?, w, h);
        let new = layer_path(&a, &copy.id);
        q = q.with_file(&new, Some(encode(&pens)));
        copy.content = Content::Picture { path: new, import: Value::Null };
    }
    let new_id = copy.id.clone();
    layers.insert(at + 1, copy);
    Ok((put(p, &q, &a, &layers), new_id))
}

/// Whether any background or sprite but layer `own` of background `bg` uses file `path`.
fn used_elsewhere(p: &Project, path: &str, bg: &str, own: &str) -> bool {
    assets::all(p, Kind::Sprite).iter().any(|s| s.source() == path)
        || assets::all(p, Kind::Background).iter().any(|b| b.source() == path || list(&b.v).iter().any(|l| l.picture() == Some(path) && !(b.id() == bg && l.id == own)))
        || crate::model::project_json(p)["cart"]["icon"]["source"] == path
}

/// Delete layer `id` (not the last one), and its picture when nothing else uses it.
pub fn delete(p: &Project, bg: &str, id: &str) -> Result<Project, String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    if layers.len() <= 1 {
        return Err("A background keeps at least one layer.".into());
    }
    let at = layers.iter().position(|l| l.id == id).ok_or("That layer is gone.")?;
    let gone = layers.remove(at);
    let mut q = p.clone();
    if let Some(path) = gone.picture()
        && !used_elsewhere(p, path, bg, id)
    {
        q = q.with_file(path, None);
    }
    Ok(put(p, &q, &a, &layers))
}

/// Layer `id`'s pixels saved: a drawn picture at its own path (an imported one becomes drawn,
/// its original kept where it was; a drawn PNG elsewhere, as the bottom layer's first
/// picture is, moves to the layer's path).
pub fn save_pens(p: &Project, bg: &str, id: &str, pens: &Pens) -> Result<Project, String> {
    let a = background(p, bg)?;
    let mut layers = list(&a.v);
    let l = layers.iter_mut().find(|l| l.id == id).ok_or("That layer is gone.")?;
    let Content::Picture { path, .. } = &l.content else { return Err("This is a stamp layer: its stamps are placed, not drawn. Turn into pixels to draw on it.".into()) };
    let new = layer_path(&a, id);
    let mut q = p.clone();
    if *path != new && !l.imported() && !used_elsewhere(p, path, bg, id) {
        q = q.with_file(path, None);
    }
    q = q.with_file(&new, Some(encode(pens)));
    l.content = Content::Picture { path: new, import: Value::Null };
    Ok(put(p, &q, &a, &layers))
}

/// Layer `id` turned into its shades, so it can be drawn on.
pub fn make_drawn(p: &Project, bg: &str, id: &str) -> Result<Project, String> {
    let a = background(p, bg)?;
    let l = list(&a.v).into_iter().find(|l| l.id == id).ok_or("That layer is gone.")?;
    let (w, h) = size(p, &a.v)?;
    save_pens(p, bg, id, &layer_pens(p, &l, w, h)?)
}

/// A stamp layer's items set.
pub fn set_items(p: &Project, bg: &str, id: &str, items: Vec<Placed>) -> Result<Project, String> {
    update(p, bg, id, |l| {
        if l.is_stamps() {
            l.content = Content::Stamps(items);
        }
    })
}

/// A stamp layer made an ordinary picture layer of what its stamps draw.
pub fn turn_into_pixels(p: &Project, bg: &str, id: &str) -> Result<Project, String> {
    let a = background(p, bg)?;
    let l = list(&a.v).into_iter().find(|l| l.id == id).ok_or("That layer is gone.")?;
    let (w, h) = size(p, &a.v)?;
    let pens = layer_pens(p, &l, w, h)?;
    let q = update(p, bg, id, |l| l.content = Content::Picture { path: String::new(), import: Value::Null })?;
    save_pens(&q, bg, id, &pens)
}

/// Merge layer `id` into the one below it, which becomes a drawn picture of both (the merged
/// layer's see-through pixels leave it as it was).
pub fn merge_down(p: &Project, bg: &str, id: &str) -> Result<Project, String> {
    let a = background(p, bg)?;
    let layers = list(&a.v);
    let at = layers.iter().position(|l| l.id == id).ok_or("That layer is gone.")?;
    if at == 0 {
        return Err("The bottom layer has nothing below it to merge into.".into());
    }
    let (w, h) = size(p, &a.v)?;
    let lower = &layers[at - 1];
    let mut pens = layer_pens(p, lower, w, h)?;
    overlay(&mut pens, &layer_pens(p, &layers[at], w, h)?);
    let lower_id = lower.id.clone();
    let q = delete(p, bg, id)?;
    let q = if lower.is_stamps() { update(&q, bg, &lower_id, |l| l.content = Content::Picture { path: String::new(), import: Value::Null })? } else { q };
    save_pens(&q, bg, &lower_id, &pens)
}

/// The whole of layer `id` moved by (dx, dy): a picture's pixels pushed off an edge are lost,
/// see-through coming in; a stamp layer's stamps all move.
pub fn nudge(p: &Project, bg: &str, id: &str, dx: i64, dy: i64) -> Result<Project, String> {
    let a = background(p, bg)?;
    let l = list(&a.v).into_iter().find(|l| l.id == id).ok_or("That layer is gone.")?;
    match &l.content {
        Content::Stamps(items) => set_items(p, bg, id, items.iter().map(|s| Placed { x: s.x + dx, y: s.y + dy, ..s.clone() }).collect()),
        Content::Picture { .. } => {
            let (w, h) = size(p, &a.v)?;
            let pens = layer_pens(p, &l, w, h)?;
            let mut out = Pens { w, h, px: vec![CLEAR; w * h] };
            for y in 0..h as i64 {
                for x in 0..w as i64 {
                    let (sx, sy) = (x - dx, y - dy);
                    if sx >= 0 && sy >= 0 && sx < w as i64 && sy < h as i64 {
                        out.px[(y * w as i64 + x) as usize] = pens.px[(sy * w as i64 + sx) as usize];
                    }
                }
            }
            save_pens(p, bg, id, &out)
        }
    }
}

/// The files a layered background's layers keep (its pictures, and its flattened picture).
pub fn files_of(bg: &Value) -> Vec<String> {
    if !is_layered(bg) {
        return vec![];
    }
    let mut out: Vec<String> = list(bg).iter().filter_map(|l| l.picture().map(str::to_owned)).collect();
    if let Some(s) = bg["source"].as_str() {
        out.push(s.to_owned());
    }
    out
}

/// A layered background's JSON `v` (from `from`) given its own copies of its files in `to`,
/// as the background whose JSON is `backgrounds/<new_stem>.json`. Returns the new JSON.
pub fn copy_files(from: &Project, v: &Value, to: Project, new_stem: &str) -> (Project, Value) {
    if !is_layered(v) {
        return (to, v.clone());
    }
    let a = Asset { path: format!("backgrounds/{new_stem}.json"), v: v.clone() };
    let mut q = to;
    let mut layers = list(v);
    for l in &mut layers {
        if let Content::Picture { path, import } = &l.content
            && let Some(data) = from.files.get(path.as_str())
        {
            let new = format!("backgrounds/{new_stem}.layers/{}.{}", l.id, assets::extension(path));
            q = q.with_file(&new, Some(data.to_vec()));
            l.content = Content::Picture { path: new, import: import.clone() };
        }
    }
    let mut nv = v.clone();
    let flat = flat_path(&a);
    if let Some(data) = v["source"].as_str().and_then(|s| from.files.get(s)) {
        q = q.with_file(&flat, Some(data.to_vec()));
    }
    nv["source"] = flat.into();
    nv["layers"] = layers.iter().map(to_value).collect::<Vec<_>>().into();
    (q, nv)
}

/// A layered background `v` (in `from`) taken into `to` as `backgrounds/<stem>.json`, from a
/// library: `copy_files`, and the stamps its stamp layers place (with their walls), unless
/// `to` has them already.
pub fn take_files(from: &Project, v: &Value, to: Project, stem: &str) -> (Project, Value) {
    let (mut q, nv) = copy_files(from, v, to, stem);
    for s in stamps_used(v) {
        if q.files.contains_key(&s) {
            continue;
        }
        for f in [s.clone(), crate::stamps::beside(&s)] {
            if let Some(data) = from.files.get(&f) {
                q = q.with_file(&f, Some(data.to_vec()));
            }
        }
    }
    (q, nv)
}

/// A layered background `v` (in `p`) as a library folder's files: each (its name in the
/// folder, where it goes in a project, its bytes), its pictures under `stem`, with the stamps
/// its stamp layers place; and its JSON pointing at those places. A library folder has no
/// folders in it, so a layer is `<stem>.<id>.png` there and a stamp `stamp.<name>.png`.
pub fn library_files(p: &Project, v: &Value, stem: &str) -> (Vec<(String, String, Vec<u8>)>, Value) {
    let (q, nv) = take_files(p, v, Project::default(), stem);
    let layers = format!("backgrounds/{stem}.layers/");
    let name = |to: &str| match (to.strip_prefix(&layers), to.strip_prefix("stamps/")) {
        (Some(f), _) => format!("{stem}.{f}"),
        (_, Some(f)) => format!("stamp.{}", f.replace('/', ".")),
        _ => to.rsplit('/').next().unwrap_or(to).to_owned(),
    };
    let out = q.files.iter().map(|(to, data)| (name(to), to.clone(), data.to_vec())).collect();
    (out, nv)
}

/// The stamps a background's stamp layers place.
pub fn stamps_used(bg: &Value) -> Vec<String> {
    let mut out: Vec<String> = list(bg).iter().flat_map(|l| l.items().iter().map(|s| s.stamp.clone())).collect();
    out.sort();
    out.dedup();
    out
}

/// The backgrounds whose stamp layers place stamp `path`, by name.
pub fn stamp_users(p: &Project, path: &str) -> Vec<String> {
    assets::all(p, Kind::Background).iter().filter(|b| stamps_used(&b.v).iter().any(|s| s == path)).map(|b| b.name().to_owned()).collect()
}

/// Stamp `old` renamed `new` in every stamp layer.
pub fn rename_stamp(p: &Project, old: &str, new: &str) -> Project {
    let mut q = p.clone();
    for b in assets::all(p, Kind::Background) {
        if !stamps_used(&b.v).iter().any(|s| s == old) {
            continue;
        }
        let layers: Vec<Layer> = list(&b.v)
            .into_iter()
            .map(|mut l| {
                if let Content::Stamps(items) = &mut l.content {
                    for s in items.iter_mut().filter(|s| s.stamp == old) {
                        s.stamp = new.to_owned();
                    }
                }
                l
            })
            .collect();
        let mut v = b.v.clone();
        v["layers"] = layers.iter().map(to_value).collect::<Vec<_>>().into();
        q = q.with_json(&b.path, &v);
    }
    q
}

/// What a layered background's flattening depends on: its JSON, its layers' pictures and the
/// stamps (and their variants) its stamp layers place, as pointers (files are shared between
/// project values, so an unchanged file has the same one).
fn inputs(p: &Project, v: &Value) -> Vec<(String, usize)> {
    let mut paths: Vec<String> = list(v).iter().filter_map(|l| l.picture().map(str::to_owned)).collect();
    for s in stamps_used(v) {
        paths.push(crate::stamps::beside(&s));
        paths.push(s);
    }
    let mut out: Vec<(String, usize)> = paths.into_iter().map(|f| {
        let ptr = p.files.get(&f).map_or(0, |d| std::sync::Arc::as_ptr(d) as usize);
        (f, ptr)
    }).collect();
    out.push((v["layers"].to_string(), 0));
    out
}

/// Background `path`'s flattening written into its `source` if what it shows changed between
/// `before` and `after` and its `source` didn't (or is missing).
fn settle_one(before: &Project, after: &Project, path: &str) -> Project {
    let Some(v) = after.read_json(path) else { return after.clone() };
    if !is_layered(&v) {
        return after.clone();
    }
    let Some(src) = v["source"].as_str() else { return after.clone() };
    let old = before.read_json(path);
    let missing = !after.files.contains_key(src);
    let same_source = old.as_ref().is_some_and(|o| o["source"] == v["source"]) && before.files.get(src).map(|d| std::sync::Arc::as_ptr(d)) == after.files.get(src).map(|d| std::sync::Arc::as_ptr(d));
    let changed = old.as_ref().is_none_or(|o| inputs(before, o) != inputs(after, &v));
    if !missing && !(changed && same_source) {
        return after.clone();
    }
    match flatten(after, &v) {
        Ok(pens) => {
            let data = gc_studio::image::encode_png(&pens, false);
            if after.files.get(src).is_some_and(|d| d.as_slice() == data.as_slice()) {
                after.clone()
            } else {
                after.with_file(src, Some(data))
            }
        }
        Err(_) => after.clone(),
    }
}

/// `after` with every layered background's flattening in step with its layers (see the top of
/// the module). Cheap when no layered background changed.
pub fn settle(before: &Project, after: &Project) -> Project {
    let mut q = after.clone();
    for path in after.files_in("backgrounds").into_iter().filter(|f| f.ends_with(".json")) {
        let same_json = before.files.get(&path).map(|d| std::sync::Arc::as_ptr(d)) == after.files.get(&path).map(|d| std::sync::Arc::as_ptr(d));
        let Some(v) = q.read_json(&path) else { continue };
        if !is_layered(&v) {
            continue;
        }
        // An unchanged JSON whose files are all the same pointers can't need anything.
        if same_json && before.read_json(&path).is_some_and(|o| inputs(before, &o) == inputs(after, &v)) && after.files.contains_key(v["source"].as_str().unwrap_or("")) {
            continue;
        }
        q = settle_one(before, &q, &path);
    }
    q
}

/// The layered backgrounds whose `source` isn't their layers' flattening (changed elsewhere):
/// their ids.
pub fn stale(p: &Project) -> Vec<String> {
    assets::all(p, Kind::Background)
        .into_iter()
        .filter(|b| is_layered(&b.v))
        .filter(|b| {
            let src = b.source();
            let Some(data) = p.files.get(src) else { return false };
            let Ok((now, _)) = gc_studio::source_pens(src, data, &Default::default()) else { return false };
            flatten(p, &b.v).is_ok_and(|f| f != now)
        })
        .map(|b| b.id().to_owned())
        .collect()
}

/// A stale background's `source` kept: added as a layer on top, opaque, so the layers show
/// what it shows. Returns the layer's id.
pub fn keep_source(p: &Project, bg: &str) -> Result<(Project, String), String> {
    let a = background(p, bg)?;
    let src = a.source().to_owned();
    let data = p.files.get(&src).ok_or("Its picture is missing.")?;
    let pens = gc_studio::source_pens(&src, data, &Default::default())?.0;
    let mut layers = list(&a.v);
    let id = fresh_id(&layers);
    let path = layer_path(&a, &id);
    let q = p.with_file(&path, Some(encode(&pens)));
    let name = fresh_name(&layers, "Changed elsewhere");
    layers.push(Layer { id: id.clone(), name, hidden: false, locked: false, content: Content::Picture { path, import: Value::Null } });
    Ok((put(p, &q, &a, &layers), id))
}

/// A stale background's `source` written over with its layers' flattening.
pub fn use_layers(p: &Project, bg: &str) -> Result<Project, String> {
    let a = background(p, bg)?;
    let pens = flatten(p, &a.v)?;
    Ok(p.with_file(a.source(), Some(gc_studio::image::encode_png(&pens, false))))
}

/// A background's JSON for tests and the library: `layers` as values.
pub fn layers_value(layers: &[Layer]) -> Value {
    json!(layers.iter().map(to_value).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;

    /// A game with a 200x160 background of grass (pen 1) and a stamp, "tree".
    fn game() -> (Project, String) {
        let p = crate::template::blank_project("Layers");
        let (p, id) = assets::new_background(&p, "Field", 200, 160, 1).unwrap();
        let mut tree = Pens::new(4, 4);
        tree.px.fill(3);
        let mask = vec![true; 16];
        let p = p.with_file("stamps/tree.png", Some(crate::stamps::encode_masked(&tree, &mask)));
        (p, id)
    }

    fn bg(p: &Project, id: &str) -> Value {
        assets::find(p, Kind::Background, id).unwrap().v
    }

    fn source_pens(p: &Project, id: &str) -> Pens {
        crate::images::convert_pens(p, &bg(p, id)).unwrap()
    }

    #[test]
    fn a_background_without_layers_is_one_and_unchanged() {
        let (p, id) = game();
        let v = bg(&p, &id);
        assert!(!is_layered(&v));
        let l = list(&v);
        assert_eq!((l.len(), l[0].id.as_str()), (1, ONE));
        assert_eq!(flatten(&p, &v).unwrap(), source_pens(&p, &id));
        // Settled with no change, nothing changes.
        assert!(settle(&p, &p).same(&p));
    }

    #[test]
    fn a_layer_drawn_on_shows_over_the_ground_and_is_flattened_in_the_same_step() {
        let (p, id) = game();
        let before = bg(&p, &id)["source"].as_str().unwrap().to_owned();
        let mut h = History::new(p.clone());
        let (q, house) = add(&h.present, &id, None, false).unwrap();
        h.apply(q, None);
        let v = bg(&h.present, &id);
        assert!(is_layered(&v));
        assert_eq!(list(&v)[0].picture(), Some(before.as_str()), "the picture is the bottom layer, where it was");
        assert_eq!(v["source"], "backgrounds/field.flat.png");
        assert!(h.present.files.contains_key("backgrounds/field.flat.png"), "flattened in the same step");
        assert_eq!(source_pens(&h.present, &id), source_pens(&p, &id), "an empty layer changes nothing seen");
        // Draw a house on the new layer.
        let (w, hh) = (200, 160);
        let mut pens = Pens { w, h: hh, px: vec![CLEAR; w * hh] };
        for y in 10..20 {
            for x in 30..50 {
                pens.px[y * w + x] = 3;
            }
        }
        h.apply(save_pens(&h.present, &id, &house, &pens).unwrap(), None);
        let flat = source_pens(&h.present, &id);
        assert_eq!((flat.at(35, 15), flat.at(5, 5)), (3, 1), "the house over the grass");
        // Moved: the grass is whole where it stood.
        h.apply(nudge(&h.present, &id, &house, 40, 0).unwrap(), None);
        let flat = source_pens(&h.present, &id);
        assert_eq!((flat.at(35, 15), flat.at(75, 15)), (1, 3), "grass where it stood, the house moved");
        // Hidden: left out.
        h.apply(set_hidden(&h.present, &id, &house, true).unwrap(), None);
        assert_eq!(source_pens(&h.present, &id).at(75, 15), 1);
        // Undo steps back through each, the flattening with them.
        h.undo();
        assert_eq!(source_pens(&h.present, &id).at(75, 15), 3);
        h.undo();
        assert_eq!(source_pens(&h.present, &id).at(35, 15), 3);
    }

    #[test]
    fn layers_are_added_copied_merged_moved_and_deleted() {
        let (p, id) = game();
        let (p, a) = add(&p, &id, None, false).unwrap();
        let (p, b) = add(&p, &id, Some(ONE), false).unwrap();
        let names = |p: &Project| list(&bg(p, &id)).iter().map(|l| l.id.clone()).collect::<Vec<_>>();
        assert_eq!(names(&p), [ONE, &b, &a], "added over the one chosen");
        let p = move_to(&p, &id, &b, 2).unwrap();
        assert_eq!(names(&p), [ONE, &a, &b]);
        let p = rename(&p, &id, &b, "Houses").unwrap();
        assert!(rename(&p, &id, &b, "  ").is_err());
        let mut pens = Pens { w: 200, h: 160, px: vec![CLEAR; 200 * 160] };
        pens.px[0] = 2;
        let p = save_pens(&p, &id, &b, &pens).unwrap();
        let (p, c) = duplicate(&p, &id, &b).unwrap();
        assert_eq!(list(&bg(&p, &id))[3].name, "Houses copy");
        assert_eq!(layer_pens(&p, &list(&bg(&p, &id))[3], 200, 160).unwrap(), pens, "a copy shows the same");
        let p = merge_down(&p, &id, &c).unwrap();
        assert_eq!(names(&p), [ONE, &a, &b]);
        let p = merge_down(&p, &id, &b).unwrap();
        assert_eq!(names(&p), [ONE, &a]);
        assert_eq!(source_pens(&p, &id).at(0, 0), 2, "merged, it shows as before");
        assert!(merge_down(&p, &id, ONE).is_err());
        let path = list(&bg(&p, &id))[1].picture().unwrap().to_owned();
        let p = delete(&p, &id, &a).unwrap();
        assert!(!p.files.contains_key(&path), "its picture goes with it");
        assert!(delete(&p, &id, ONE).is_err(), "the last layer stays");
        assert_eq!(source_pens(&p, &id).at(0, 0), 1);
    }

    #[test]
    fn stamp_layers_draw_their_stamps_and_follow_a_stamp_changed() {
        let (p, id) = game();
        let (p, s) = add(&p, &id, None, true).unwrap();
        let items = vec![Placed { stamp: "stamps/tree.png".into(), x: 10, y: 10, flip: false, variant: 0 }, Placed { stamp: "stamps/tree.png".into(), x: 100, y: 50, flip: true, variant: 0 }];
        let mut h = History::new(p);
        h.apply(set_items(&h.present, &id, &s, items).unwrap(), None);
        let flat = source_pens(&h.present, &id);
        assert_eq!((flat.at(11, 11), flat.at(101, 51), flat.at(50, 50)), (3, 3, 1));
        // The stamp redrawn: every placed copy follows, in the same step.
        let mut tree = Pens::new(4, 4);
        tree.px.fill(2);
        let q = h.present.with_file("stamps/tree.png", Some(crate::stamps::encode_masked(&tree, &[true; 16])));
        h.apply(q, None);
        assert_eq!(source_pens(&h.present, &id).at(101, 51), 2);
        assert_eq!(stamp_users(&h.present, "stamps/tree.png"), ["Field"]);
        // Renamed, the layers follow.
        let q = rename_stamp(&h.present, "stamps/tree.png", "stamps/oak.png");
        assert_eq!(stamps_used(&bg(&q, &id)), ["stamps/oak.png"]);
        // Into pixels: the same picture, drawn.
        let q = turn_into_pixels(&h.present, &id, &s).unwrap();
        assert!(!list(&bg(&q, &id))[1].is_stamps());
        assert_eq!(source_pens(&q, &id), source_pens(&h.present, &id));
    }

    #[test]
    fn a_source_changed_elsewhere_is_found_and_kept_or_written_over() {
        let (p, id) = game();
        let (p, _) = add(&p, &id, None, false).unwrap();
        assert!(stale(&p).is_empty());
        let src = bg(&p, &id)["source"].as_str().unwrap().to_owned();
        let mut other = Pens::new(200, 160);
        other.px.fill(2);
        // Saved by another program: settle leaves it alone.
        let changed = settle(&p, &p.with_file(&src, Some(gc_studio::image::encode_png(&other, false))));
        assert_eq!(stale(&changed), [id.clone()]);
        let (kept, _) = keep_source(&changed, &id).unwrap();
        assert!(stale(&kept).is_empty());
        assert_eq!(source_pens(&kept, &id).at(0, 0), 2, "kept as a layer on top");
        let back = use_layers(&changed, &id).unwrap();
        assert!(stale(&back).is_empty());
        assert_eq!(source_pens(&back, &id).at(0, 0), 1, "the layers' picture again");
    }

    #[test]
    fn a_layer_saved_by_another_program_is_flattened() {
        let (p, id) = game();
        let (p, a) = add(&p, &id, None, false).unwrap();
        let path = list(&bg(&p, &id))[1].picture().unwrap().to_owned();
        let mut pens = Pens { w: 200, h: 160, px: vec![CLEAR; 200 * 160] };
        pens.px[200 * 5 + 5] = 3;
        let q = settle(&p, &p.with_file(&path, Some(encode(&pens))));
        assert_eq!(source_pens(&q, &id).at(5, 5), 3, "{a} reloaded and flattened");
    }

    #[test]
    fn a_copy_has_its_own_files() {
        let (p, id) = game();
        let (p, _) = add(&p, &id, None, false).unwrap();
        let v = bg(&p, &id);
        let (q, nv) = copy_files(&p, &v, p.clone(), "field_2");
        assert_eq!(nv["source"], "backgrounds/field_2.flat.png");
        for f in files_of(&nv) {
            assert!(q.files.contains_key(&f), "{f}");
            assert!(f.starts_with("backgrounds/field_2"), "{f}");
        }
    }

    /// A game whose background has a drawn layer (a line along row 20) and a stamp layer
    /// (a tree at 50, 50).
    fn layered() -> (Project, String) {
        let (p, id) = game();
        let (p, l) = add(&p, &id, None, false).unwrap();
        let mut pens = Pens { w: 200, h: 160, px: vec![CLEAR; 200 * 160] };
        for x in 0..200 {
            pens.px[20 * 200 + x] = 2;
        }
        let p = save_pens(&p, &id, &l, &pens).unwrap();
        let (p, s) = add(&p, &id, None, true).unwrap();
        let p = set_items(&p, &id, &s, vec![Placed { stamp: "stamps/tree.png".into(), x: 50, y: 50, flip: false, variant: 0 }]).unwrap();
        (settle(&Project::default(), &p), id)
    }

    #[test]
    fn a_layered_background_copied_or_deleted_keeps_the_other_whole() {
        let (p, id) = layered();
        let (q, copy) = crate::duplicate::picture(&p, Kind::Background, &id).unwrap();
        let (a, b) = (files_of(&bg(&q, &id)), files_of(&bg(&q, &copy)));
        assert!(a.iter().all(|f| !b.contains(f)), "its own files: {a:?} {b:?}");
        assert!(b.iter().all(|f| q.files.contains_key(f)), "{b:?}");
        assert_eq!(source_pens(&q, &copy), source_pens(&q, &id));
        assert!(stale(&q).is_empty());
        gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        // The first deleted: its files go, the copy's stay.
        let r = assets::delete(&q, Kind::Background, &id).unwrap();
        assert!(a.iter().all(|f| !r.files.contains_key(f)), "{a:?}");
        assert!(b.iter().all(|f| r.files.contains_key(f)), "{b:?}");
        // The stamp it places can't be lost under it: renamed, its items follow.
        assert_eq!(stamp_users(&r, "stamps/tree.png").len(), 1);
        let (r, new) = assets::rename_stamp(&r, "stamps/tree.png", "Oak").unwrap();
        assert_eq!(stamps_used(&bg(&r, &copy)), [new]);
        assert_eq!(source_pens(&r, &copy), source_pens(&q, &copy));
    }
}
