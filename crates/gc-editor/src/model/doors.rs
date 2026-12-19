//! Doors: triggers that change scene, where the player arrives, and finding free room.

use super::*;

/// What a trigger does when entered, as the editor can show it.
#[derive(Debug, PartialEq, Eq)]
pub enum Door {
    /// No enter script: free to become a door.
    None,
    /// A plain door: its enter script is one scene change.
    To { scene: String, x: i64, y: i64 },
    /// A script of its own, with this many events.
    Script(usize),
}

pub fn door_of(trigger: &Value) -> Door {
    let Some(enter) = trigger["scripts"]["enter"].as_array().filter(|a| !a.is_empty()) else { return Door::None };
    match &enter[..] {
        [e] if e["type"] == "scene.change" => Door::To {
            scene: e["scene"].as_str().unwrap_or("").to_owned(),
            x: e["x"].as_i64().unwrap_or(100),
            y: e["y"].as_i64().unwrap_or(80),
        },
        _ => Door::Script(enter.len()),
    }
}

/// Make a trigger a door to `to` (scene, arrival x, y), or clear its enter script.
/// A trigger keeps the name it was given; a default one ("Trigger 2") or one this named
/// ("Door to Shop") follows where the door leads.
pub fn set_door(p: &Project, scene: &str, trigger: &str, to: Option<(&str, i64, i64)>) -> Project {
    let event = new_id(p, "e");
    let names: Vec<String> = scenes(p).iter().map(|s| format!("Door to {}", s.name())).collect();
    let to_name = to.and_then(|(t, ..)| scene_by_id(p, t)).map(|s| format!("Door to {}", s.name()));
    update_scene(p, scene, |s| {
        let t = &mut s["triggers"][trigger];
        let name = t["name"].as_str().unwrap_or("");
        let default = name.strip_prefix("Trigger ").is_some_and(|n| n.parse::<u32>().is_ok()) || name.is_empty();
        if default || names.iter().any(|n| n == name) {
            match &to_name {
                Some(n) => t["name"] = n.clone().into(),
                None if !default => t["name"] = "Trigger".into(),
                None => {}
            }
        }
        let id = t["scripts"]["enter"][0]["id"].as_str().map_or(event, str::to_owned);
        if !t["scripts"].is_object() {
            t["scripts"] = json!({});
        }
        match to {
            Some((scene, x, y)) => {
                t["scripts"]["enter"] =
                    json!([{ "id": id, "type": "scene.change", "scene": scene, "x": x, "y": y, "transition": "none" }])
            }
            None => {
                t["scripts"].as_object_mut().unwrap().remove("enter");
            }
        }
    })
}

/// A door that leads into a scene: where it is and where the player arrives.
#[derive(Debug, PartialEq, Eq)]
pub struct Arrival {
    pub from: String,
    pub from_name: String,
    pub trigger: String,
    pub x: i64,
    pub y: i64,
}

/// The doors (plain ones, from any scene) that lead into `scene`.
pub fn arrivals(p: &Project, scene: &str) -> Vec<Arrival> {
    let mut out = vec![];
    for s in scenes(p) {
        for (id, t) in s.scene["triggers"].as_object().into_iter().flatten() {
            if let Door::To { scene: to, x, y } = door_of(t)
                && to == scene
            {
                out.push(Arrival { from: s.id().to_owned(), from_name: s.name().to_owned(), trigger: id.clone(), x, y });
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn opposite(self) -> Edge {
        match self {
            Edge::Left => Edge::Right,
            Edge::Right => Edge::Left,
            Edge::Top => Edge::Bottom,
            Edge::Bottom => Edge::Top,
        }
    }
}

type Rect = (i64, i64, i64, i64);

fn rect_of(t: &Value) -> Rect {
    let g = |k: &str| t["rect"][k].as_i64().unwrap_or(0);
    (g("x"), g("y"), g("w").max(1), g("h").max(1))
}

/// The scene edge nearest a rectangle.
fn nearest_edge((x, y, w, h): Rect, (sw, sh): (i64, i64)) -> Edge {
    [(x, Edge::Left), (sw - x - w, Edge::Right), (y, Edge::Top), (sh - y - h, Edge::Bottom)]
        .into_iter()
        .min_by_key(|&(d, _)| d)
        .unwrap()
        .1
}

/// Where the player stands just inside an opening `r` on edge `e`: 16 pixels clear of it,
/// across it at `along` (the player's feet y for side walls, x for the top and bottom) kept
/// within it, so the hitbox (6 high, above the feet) fits the opening.
fn inside((x, y, w, h): Rect, e: Edge, along: i64) -> (i64, i64) {
    let feet = along.clamp(y + 7, (y + h - 2).max(y + 7));
    let mid = along.clamp(x + 6, (x + w - 6).max(x + 6));
    match e {
        Edge::Left => (x + w + 16, feet),
        Edge::Right => (x - 16, feet),
        Edge::Top => (mid, y + h + 16),
        Edge::Bottom => (mid, y - 16),
    }
}

/// The open cells of `scene`'s edge `e`, as pixel rectangles a run each.
fn openings(scene: &Value, (sw, sh): (i64, i64), e: Edge) -> Vec<Rect> {
    let (cols, rows) = (sw / 8, sh / 8);
    type CellAt = Box<dyn Fn(i64) -> (i64, i64)>;
    let (n, cell_at): (i64, CellAt) = match e {
        Edge::Left => (rows, Box::new(|i| (0, i))),
        Edge::Right => (rows, Box::new(move |i| (cols - 1, i))),
        Edge::Top => (cols, Box::new(|i| (i, 0))),
        Edge::Bottom => (cols, Box::new(move |i| (i, rows - 1))),
    };
    let mut runs: Vec<(i64, i64)> = vec![];
    for i in 0..n {
        let (cx, cy) = cell_at(i);
        if is_solid(scene, cx as usize, cy as usize) {
            continue;
        }
        match runs.last_mut() {
            Some((_, end)) if *end == i => *end = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    runs.into_iter()
        .map(|(a, b)| {
            let ((x0, y0), (x1, y1)) = (cell_at(a), cell_at(b - 1));
            (x0 * 8, y0 * 8, (x1 - x0 + 1) * 8, (y1 - y0 + 1) * 8)
        })
        .collect()
}

/// The player's hitbox (about 10 across, 6 high above the feet) at x, y is clear of walls and
/// inside the scene.
fn clear_at(scene: &Value, (sw, sh): (i64, i64), x: i64, y: i64) -> bool {
    x - 5 >= 0 && x + 5 < sw && y - 6 >= 0 && y <= sh && [x - 5, x + 5].iter().all(|&px| [y - 1, y - 6].iter().all(|&py| !is_solid(scene, px as usize / 8, py as usize / 8)))
}

/// Where a door from trigger `trigger` in scene `from` brings the player into scene `to`, as
/// a door is first made: just inside `to`'s door back to `from` if it has one; otherwise just
/// inside the opening in the wall facing the door (the left wall for a door on the right),
/// else in another wall (a room whose doorway is at the bottom), never one a trigger covers;
/// or by the facing wall if there's none. Never in the middle, where the player could walk
/// straight back through a door.
pub fn default_arrival(p: &Project, from: &str, trigger: &str, to: &str) -> (i64, i64) {
    let (Some(f), Some(t)) = (scene_by_id(p, from), scene_by_id(p, to)) else { return (100, 80) };
    let size = |s: &Value| {
        let (w, h) = scene_size(p, s);
        (w as i64, h as i64)
    };
    let (fsize, tsize) = (size(&f.scene), size(&t.scene));
    let src = rect_of(&f.scene["triggers"][trigger]);
    let src_edge = nearest_edge(src, fsize);
    let (feet, mid) = (inside(src, Edge::Left, src.1 + src.3 - 2).1, src.0 + src.2 / 2);
    let along = |e: Edge| if matches!(e, Edge::Left | Edge::Right) { feet } else { mid };
    let fits = |(x, y): (i64, i64)| clear_at(&t.scene, tsize, x, y);

    let back = t.scene["triggers"].as_object().into_iter().flatten().find(|(id, tr)| {
        !(to == from && id.as_str() == trigger) && matches!(door_of(tr), Door::To { scene, .. } if scene == from)
    });
    if let Some((_, tr)) = back {
        let r = rect_of(tr);
        let e = nearest_edge(r, tsize);
        let spot = inside(r, e, along(e));
        if fits(spot) {
            return spot;
        }
    }
    let e = src_edge.opposite();
    let a = along(e);
    // The opening in the wall facing the door first, then one in another wall (a room with
    // its doorway at the bottom, entered from the side), before none at all.
    let others = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom].into_iter().filter(|&o| o != e);
    let triggers: Vec<Rect> = t.scene["triggers"].as_object().into_iter().flatten().filter(|(id, _)| !(to == from && id.as_str() == trigger)).map(|(_, tr)| rect_of(tr)).collect();
    let overlap = |a: Rect, b: Rect| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
    for e in std::iter::once(e).chain(others) {
        let a = along(e);
        let dist = |r: &Rect| if matches!(e, Edge::Left | Edge::Right) { (r.1 + r.3 / 2 - a).abs() } else { (r.0 + r.2 / 2 - a).abs() };
        // Each opening with the cell inside it, where a door drawn over it reaches
        // (`scene::reach_in`), so the player arrives where a door drawn there later would
        // leave it.
        let mut runs: Vec<Rect> = openings(&t.scene, tsize, e)
            .into_iter()
            .map(|(x, y, w, h)| match e {
                Edge::Left => (x, y, w + 8, h),
                Edge::Right => (x - 8, y, w + 8, h),
                Edge::Top => (x, y, w, h + 8),
                Edge::Bottom => (x, y - 8, w, h + 8),
            })
            // Not one a trigger covers: arriving there would set it off.
            .filter(|r| !triggers.iter().any(|t| overlap(*r, *t)))
            .collect();
        runs.sort_by_key(dist);
        if let Some(spot) = runs.iter().map(|r| inside(*r, e, a)).find(|&s| fits(s)) {
            return spot;
        }
    }
    // No opening: by the wall, past its first cell.
    let (tw, th) = tsize;
    let spot = match e {
        Edge::Left => (24, a.clamp(8, th - 2)),
        Edge::Right => (tw - 24, a.clamp(8, th - 2)),
        Edge::Top => (a.clamp(8, tw - 8), 24),
        Edge::Bottom => (a.clamp(8, tw - 8), th - 16),
    };
    if fits(spot) { spot } else { free_spot(p, to) }
}

/// Where a new actor goes in `scene`: the floor spot nearest the middle that is clear of
/// walls and at least 28 pixels from the start, the arrival points and the other actors (room
/// for a 16-pixel sprite and the start's tag between them).
pub fn free_spot(p: &Project, scene: &str) -> (i64, i64) {
    let Some(sf) = scene_by_id(p, scene) else { return (100, 80) };
    let s = &sf.scene;
    let pj = project_json(p);
    let mut taken: Vec<(i64, i64)> = arrivals(p, scene).iter().map(|a| (a.x, a.y)).collect();
    if pj["start"]["scene"] == scene {
        taken.push((pj["start"]["x"].as_i64().unwrap_or(0), pj["start"]["y"].as_i64().unwrap_or(0)));
    }
    // Actors, and the collectables and objects here.
    let objects = crate::objects::in_scene(p, scene).into_iter().map(|o| o.1);
    let placed = crate::collectables::placed(s).into_iter().map(|c| c.1);
    for a in s["actors"].as_object().into_iter().flatten().map(|(_, a)| a.clone()).chain(objects).chain(placed) {
        taken.push((a["x"].as_i64().unwrap_or(0), a["y"].as_i64().unwrap_or(0)));
    }
    // Clear across the sprite's width, from its head to a sprite's height below its feet:
    // where the player stands to talk to it.
    let floor = |x: i64, y: i64| [x - 6, x + 5].iter().all(|&px| ((y - 12) / 8..=(y + 14) / 8).all(|cy| !is_solid(s, px as usize / 8, cy as usize)));
    let mut spots: Vec<(i64, i64)> = (2..24).flat_map(|cx| (3..20).map(move |cy| (cx * 8 + 4, cy * 8))).collect();
    spots.sort_by_key(|&(x, y)| ((x - 100).pow(2) + (y - 80).pow(2), x, y));
    spots
        .into_iter()
        .find(|&(x, y)| floor(x, y) && taken.iter().all(|&(tx, ty)| (tx - x).abs().max((ty - y).abs()) >= 28))
        .unwrap_or((100, 80))
}
