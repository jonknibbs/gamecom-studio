//! New projects: one walled room with a doorway and the player in it, the smallest project
//! that builds and plays. The sprites are the example's hero (the player) and old man, so a
//! new actor doesn't look like the player; the cartridge icon is the hero, big. And new scenes made as cards: a title card, an
//! intermission card and a menu screen, no-player scenes with their script ready to edit.

use gc_studio::image::{Pens, encode_png};
use serde_json::{Value, json};

use crate::model::{GRID_H, GRID_W, room_collision, room_wall};
use crate::project::Project;

const HERO_PNG: &[u8] = include_bytes!("../../../examples/demo/sprites/hero.png");
const HERO_JSON: &[u8] = include_bytes!("../../../examples/demo/sprites/hero.json");
const OLD_MAN_PNG: &[u8] = include_bytes!("../../../examples/demo/sprites/old_man.png");
const OLD_MAN_JSON: &[u8] = include_bytes!("../../../examples/demo/sprites/old_man.json");
/// The cartridge icon a new game starts with: the hero, big (Game settings changes it).
const ICON_PNG: &[u8] = include_bytes!("../../../examples/demo/icon.png");

/// A cart name from a game's name: up to 9 plain characters, upper case, whole words if it can.
pub fn cart_name_for(name: &str) -> String {
    let all: String = name.to_uppercase().chars().filter(|c| (' '..='~').contains(c)).collect();
    let all = all.trim();
    let mut s: String = all.chars().take(9).collect();
    if all.len() > 9 && all.as_bytes()[9] != b' ' && s.contains(' ') {
        s.truncate(s.rfind(' ').unwrap());
    }
    let s = s.trim().to_owned();
    if s.is_empty() { "GAME".into() } else { s }
}

/// The room: brick walls in pens 2 and 3, a floor of pen 0 with pen 1 studs.
pub fn room_pens() -> Pens {
    let mut p = Pens::new(200, 160);
    for y in 0..160 {
        for x in 0..200 {
            p.px[y * 200 + x] = if room_wall(x / 8, y / 8) {
                if y % 4 == 0 || (x + 4 * (y / 4 % 2)) % 8 == 0 { 3 } else { 2 }
            } else {
                (x % 16 == 8 && y % 16 == 8) as u8
            };
        }
    }
    p
}

/// A new project called `name`.
pub fn blank_project(name: &str) -> Project {
    let _ = (GRID_W, GRID_H);
    Project::new(name)
        .with_json(
            "project.json",
            &json!({
                "format": "gcs-project",
                "version": 1,
                "cart": { "name": cart_name_for(name), "programId": "0000", "icon": { "source": "icon.png" } },
                // The player's hitbox (6 high, above the feet) in line with the doorway's
                // rows (y 72-87), so walking right goes into the gap.
                "start": { "scene": "sc_start", "x": 100, "y": 86, "direction": "down" },
                "player": { "sprite": "sp_hero", "speed": 1 },
                "variables": {},
            }),
        )
        .with_file("icon.png", Some(ICON_PNG.to_vec()))
        .with_file("backgrounds/room.png", Some(encode_png(&room_pens(), false)))
        .with_json(
            "backgrounds/room.json",
            &json!({ "format": "gcs-background", "version": 1, "id": "bg_room", "name": "Room", "source": "backgrounds/room.png" }),
        )
        .with_json(
            "scenes/start.json",
            &json!({
                "format": "gcs-scene",
                "version": 1,
                "id": "sc_start",
                "name": "Start",
                "type": "topdown",
                "world": { "x": 0, "y": 0 },
                "background": "bg_room",
                "collision": room_collision(),
            }),
        )
        .with_file("sprites/hero.png", Some(HERO_PNG.to_vec()))
        .with_file("sprites/hero.json", Some(HERO_JSON.to_vec()))
        .with_file("sprites/old_man.png", Some(OLD_MAN_PNG.to_vec()))
        .with_file("sprites/old_man.json", Some(OLD_MAN_JSON.to_vec()))
}

/// What a new scene starts as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// A top-down room, nothing in it.
    Room,
    /// A picture, the game's name, a blinking PRESS A, and A to the first level.
    Title,
    /// LEVEL n (the level coming), a wait, then the next level.
    Intermission,
    /// New game, Continue (when the game saves) and Options.
    Menu,
    /// GAME OVER, a wait, the lives back to full, then the start.
    GameOver,
}

pub const CARDS: [(Card, &str, &str); 5] = [
    (Card::Room, "Walk-around scene", "The player walks around it, seen from above (change its kind any time)."),
    (Card::Title, "Title card", "No player: the picture, the game's name, a blinking PRESS A, and A goes to the first level."),
    (Card::Intermission, "Intermission card", "No player: LEVEL and the number of the level coming, a wait, then on to it. Go to it at the end of each level."),
    (Card::Menu, "Menu screen", "No player: a menu of New game, Continue (when the game saves) and Options."),
    (Card::GameOver, "Game over card", "No player: GAME OVER, a wait, then back to the start, with the lives or energy back to full if the game has them."),
];

/// The game's name for its title card: the cart's name, which the font always has.
fn title_text(j: &Value) -> String {
    let name = j["cart"]["name"].as_str().unwrap_or("").trim();
    if name.is_empty() { "MY GAME".into() } else { name.to_owned() }
}

/// A card's name for a new scene.
pub fn card_name(card: Card) -> &'static str {
    match card {
        Card::Room => "Room",
        Card::Title => "Title",
        Card::Intermission => "Intermission",
        Card::Menu => "Menu",
        Card::GameOver => "Game over",
    }
}

/// `n` event ids no file of `p` uses.
fn ids(p: &Project, prefix: &str, n: usize) -> Vec<String> {
    let text: String = p.files.iter().filter(|(k, _)| k.ends_with(".json")).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect();
    (1..).map(|k| format!("{prefix}_{k}")).filter(|id| !text.contains(&format!("\"{id}\""))).take(n).collect()
}

/// Events with an "id" of "" given fresh ids, in order, through any nested scripts.
pub(crate) fn number(p: &Project, events: &mut Value) {
    fn blanks(v: &Value) -> usize {
        match v {
            Value::Object(o) => (o.get("id").is_some_and(|i| i == "") as usize) + o.iter().filter(|(k, _)| *k != "id").map(|(_, x)| blanks(x)).sum::<usize>(),
            Value::Array(a) => a.iter().map(blanks).sum(),
            _ => 0,
        }
    }
    fn fill(v: &mut Value, ids: &mut std::vec::IntoIter<String>) {
        match v {
            Value::Object(o) => {
                if o.get("id").is_some_and(|i| i == "") {
                    o.insert("id".into(), ids.next().unwrap_or_default().into());
                }
                for (k, x) in o.iter_mut() {
                    if k != "id" {
                        fill(x, ids);
                    }
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| fill(x, ids)),
            _ => {}
        }
    }
    let mut fresh = ids(p, "e", blanks(events)).into_iter();
    fill(events, &mut fresh);
}

/// Going to the start: its scene, where the player starts and its facing.
fn to_start(j: &Value) -> Value {
    let dir = j["start"]["direction"].as_str().unwrap_or("down").to_owned();
    json!({ "id": "", "type": "scene.change", "scene": j["start"]["scene"].clone(), "x": j["start"]["x"].clone(), "y": j["start"]["y"].clone(), "direction": dir, "transition": "fade" })
}

/// The card's script (the scene's init) and scene variables.
fn card_script(p: &Project, card: Card) -> (Value, Value) {
    let j = crate::model::project_json(p);
    let saves = j["levels"]["saved"] == true || j["variables"].as_object().is_some_and(|o| o.values().any(|v| v["saved"] == true));
    match card {
        Card::Room => (json!([]), json!({})),
        Card::Title => (
            json!([
                { "id": "", "type": "text.print", "text": title_text(&j), "row": 3 },
                // Level 1, not the next: after Quit to title or Game over a level is
                // still the engine's.
                { "id": "", "type": "input.attach", "button": "a", "script": [
                    { "id": "", "type": "level.go", "level": 1, "transition": "fade" } ] },
                { "id": "", "type": "control.loop", "body": [
                    { "id": "", "type": "text.print", "text": "PRESS A", "row": 10 },
                    { "id": "", "type": "control.wait", "ticks": 40 },
                    { "id": "", "type": "text.clear", "from": 10, "to": 10 },
                    { "id": "", "type": "control.wait", "ticks": 20 } ] }
            ]),
            json!({}),
        ),
        Card::Intermission => {
            let v = ids(p, "v", 1).remove(0);
            (
                json!([
                    { "id": "", "type": "var.set", "var": v, "value": { "op": "+", "args": [{ "engine": "level" }, 1] } },
                    { "id": "", "type": "text.print", "text": format!("LEVEL {{${v}}}"), "row": 5 },
                    { "id": "", "type": "control.wait", "ticks": 120 },
                    { "id": "", "type": "level.next", "transition": "fade" }
                ]),
                json!({ v: { "name": "coming" } }),
            )
        }
        Card::Menu => {
            let mut options = vec![json!({ "text": "New game" })];
            if saves {
                options.push(json!({ "text": "Continue", "if": { "engine": "saved" } }));
            }
            options.push(json!({ "text": "Options" }));
            let choice = |n: usize| json!({ "op": "==", "args": [{ "engine": "choice" }, n] });
            let new_game = json!([{ "id": "", "type": "level.go", "level": 1, "transition": "fade" }]);
            let options_ = json!([{ "id": "", "type": "text.show", "pages": ["There are no options yet."] }]);
            let pick = if saves {
                json!({ "id": "", "type": "control.if", "condition": choice(0), "then": new_game, "else": [
                    { "id": "", "type": "control.if", "condition": choice(1), "then": [
                        { "id": "", "type": "save.load" },
                        { "id": "", "type": "level.go", "level": { "engine": "level" }, "transition": "fade" }
                    ], "else": options_ } ] })
            } else {
                json!({ "id": "", "type": "control.if", "condition": choice(0), "then": new_game, "else": options_ })
            };
            (
                json!([{ "id": "", "type": "control.loop", "body": [
                    { "id": "", "type": "menu", "options": options, "row": 6, "spacing": 2, "wrap": true },
                    pick
                ] }]),
                json!({}),
            )
        }
        Card::GameOver => {
            let mut init = vec![
                json!({ "id": "", "type": "text.print", "text": "GAME OVER", "row": 5 }),
                json!({ "id": "", "type": "control.wait", "ticks": 150 }),
            ];
            for (v, full) in lives_var(p).into_iter().chain(energy_var(p)) {
                init.push(json!({ "id": "", "type": "var.set", "var": v, "value": full }));
            }
            init.push(to_start(&j));
            (Value::Array(init), json!({}))
        }
    }
}

/// The global number variable named `name`, and its initial value.
fn global(p: &Project, name: &str) -> Option<(String, i64)> {
    let j = crate::model::project_json(p);
    j["variables"].as_object()?.iter().find(|(_, v)| v["name"] == name && v["kind"] != "flag").map(|(id, v)| (id.clone(), v["initial"].as_i64().unwrap_or(0)))
}

/// The global number variable named `name` (made, starting at `initial`, if there is none;
/// under another name if something else has that one).
fn global_or_new(p: &Project, name: &str, initial: i64, what: &str) -> (Project, String) {
    if let Some((v, _)) = global(p, name) {
        return (p.clone(), v);
    }
    let v = ids(p, "v", 1).remove(0);
    let named = if crate::model::check_name(p, &v, name).is_ok() { name.to_owned() } else { crate::model::unique_name(p, name) };
    let q = crate::model::update_project_json(p, |j| {
        j["variables"][&v] = json!({ "name": named, "kind": "number", "initial": initial, "description": what });
    });
    (q, v)
}

/// The custom script named `name` (made with `body`, numbered, if there is none).
fn custom_or_new(p: &Project, name: &str, body: impl FnOnce(&Project) -> Value) -> (Project, String) {
    if let Some(s) = crate::model::custom_scripts(p).into_iter().find(|s| s.name() == name) {
        return (p.clone(), s.id().to_owned());
    }
    let mut script = body(p);
    number(p, &mut script);
    let (q, id) = crate::model::add_custom_script(p, name);
    (crate::model::update_custom_script(&q, &id, |s| s["script"] = script), id)
}

/// Events numbered, added to scene `id`'s script `slot`: at its start, or its end.
fn add_events(p: &Project, id: &str, slot: &str, mut events: Vec<Value>, first: bool) -> Project {
    let mut list = Value::Array(std::mem::take(&mut events));
    number(p, &mut list);
    crate::model::update_scene(p, id, |s| {
        if !s["scripts"][slot].is_array() {
            s["scripts"][slot] = json!([]);
        }
        let a = s["scripts"][slot].as_array_mut().unwrap();
        let new = list.as_array().unwrap().clone();
        if first {
            a.splice(0..0, new);
        } else {
            a.extend(new);
        }
    })
}

/// Whether scene `id`'s script `slot` already sets or uses variable `v`.
fn uses(p: &Project, id: &str, slot: &str, v: &str) -> bool {
    crate::model::scene_by_id(p, id).is_some_and(|s| s.scene["scripts"][slot].to_string().contains(&format!("\"{v}\"")))
}

/// The start scene, when it has no player (a title card or a menu): where a new game begins,
/// so it puts back what a game counts (`v` to `value`) as it starts.
fn reset_at_start(p: &Project, v: &str, value: i64) -> Project {
    let j = crate::model::project_json(p);
    let start = j["start"]["scene"].as_str().unwrap_or("").to_owned();
    match crate::model::scene_by_id(p, &start) {
        Some(s) if s.scene["type"] == "pointclick" && !uses(p, &start, "init", v) => {
            add_events(p, &start, "init", vec![json!({ "id": "", "type": "var.set", "var": v, "value": value })], true)
        }
        _ => p.clone(),
    }
}

/// The game's lives: the global number variable named `lives`, and its initial value.
pub fn lives_var(p: &Project) -> Option<(String, i64)> {
    global(p, "lives")
}

/// "LIVES n" at the top left.
fn lives_print(lives: &str) -> Value {
    json!({ "id": "", "type": "text.print", "text": format!("LIVES {{${lives}}}"), "row": 0, "column": 0 })
}

/// Whether the scene's player-hit script takes a life.
pub fn has_lives(p: &Project, scene: &Value) -> bool {
    let text = scene["scripts"]["playerHit"].to_string();
    crate::model::custom_scripts(p).iter().any(|s| s.name() == LOSE_A_LIFE && text.contains(&format!("\"script\":\"{}\"", s.id())))
}

pub const LOSE_A_LIFE: &str = "Lose a life";

/// The game's lives, made if it has none: `lives` (3), `hurt` (1 for a second after a life is
/// lost, when nothing takes another), the Game over card, and the custom script Lose a life,
/// which takes one (unless hurt), prints it, flashes the player, and at none goes to the
/// card. A start with no player puts the lives back. Returns the script's id.
fn lives_kit(p: &Project, bg: Option<&str>) -> (Project, String, String, String) {
    let (q, lives) = global_or_new(p, "lives", 3, "Lives left: at none, the game is over.");
    let (q, hurt) = global_or_new(&q, "hurt", 0, "1 for a second after a life is lost: nothing takes another meanwhile.");
    let (mut q, over) = match crate::model::scenes(&q).iter().find(|s| s.name() == "Game over") {
        Some(s) => (q.clone(), s.id().to_owned()),
        None => add_card(&q, Card::GameOver, "Game over", bg, false),
    };
    q = reset_at_start(&q, &lives, lives_var(&q).map_or(3, |l| l.1));
    let var = |v: &str| json!({ "var": v });
    let (lives2, hurt2, over2) = (lives.clone(), hurt.clone(), over.clone());
    let (q, script) = custom_or_new(&q, LOSE_A_LIFE, move |_| {
        json!([{ "id": "", "type": "control.if", "condition": { "op": "==", "args": [var(&hurt2), 0] }, "then": [
            { "id": "", "type": "var.set", "var": hurt2, "value": 1 },
            { "id": "", "type": "var.add", "var": lives2, "value": -1 },
            lives_print(&lives2),
            { "id": "", "type": "actor.set_palette", "actor": "$player", "effect": { "effect": "flash", "pen": 0, "ticks": 60 } },
            { "id": "", "type": "control.if", "condition": { "op": "<=", "args": [var(&lives2), 0] },
              "then": [{ "id": "", "type": "scene.change", "scene": over2, "transition": "fade" }],
              "else": [
                { "id": "", "type": "control.wait", "ticks": 60 },
                { "id": "", "type": "var.set", "var": hurt2, "value": 0 } ] }
        ] }])
    });
    (q, script, lives, hurt)
}

/// Lives for scene `id` (`lives_kit`): it prints LIVES n at the top left as it starts (and
/// nothing hurts the player yet), and a hit (When the player is hit) calls Lose a life.
pub fn add_lives(p: &Project, id: &str) -> Project {
    let Some(scene) = crate::model::scene_by_id(p, id) else { return p.clone() };
    let (q, script, lives, hurt) = lives_kit(p, scene.scene["background"].as_str());
    let q = add_events(&q, id, "init", vec![lives_print(&lives), json!({ "id": "", "type": "var.set", "var": hurt, "value": 0 })], true);
    add_events(&q, id, "playerHit", vec![json!({ "id": "", "type": "control.call", "script": script })], false)
}

/// Where the player comes back after a pit: `respawn_x` and `respawn_y`, set to where the
/// player is as scene `id` starts (unless its init does already) and by each checkpoint.
fn respawn_kit(p: &Project, id: &str) -> (Project, String, String) {
    let (q, rx) = global_or_new(p, "respawn_x", 0, "Where the player comes back after a pit: set as the scene starts and at checkpoints.");
    let (q, ry) = global_or_new(&q, "respawn_y", 0, "The same, down.");
    let q = if uses(&q, id, "init", &rx) {
        q
    } else {
        add_events(&q, id, "init", here(&rx, &ry), false)
    };
    (q, rx, ry)
}

/// `rx`, `ry` = where the player is.
fn here(rx: &str, ry: &str) -> Vec<Value> {
    vec![
        json!({ "id": "", "type": "var.set", "var": rx, "value": { "actor": "$player", "prop": "x" } }),
        json!({ "id": "", "type": "var.set", "var": ry, "value": { "actor": "$player", "prop": "y" } }),
    ]
}

/// Whether scene `id` has a trigger named `name`.
fn has_trigger(scene: &Value, name: &str) -> bool {
    scene["triggers"].as_object().is_some_and(|t| t.values().any(|t| t["name"] == name))
}

/// A pit along the bottom of scene `id` (a platformer): a trigger the width of the scene over
/// its last row of cells. Falling into it puts the player back where it came in or at the
/// last checkpoint, and, in a game with lives, takes one (even while hurt).
pub fn add_pit(p: &Project, id: &str) -> Project {
    let Some(scene) = crate::model::scene_by_id(p, id) else { return p.clone() };
    let (w, h) = crate::model::scene_size(p, &scene.scene);
    let (q, rx, ry) = respawn_kit(p, id);
    let (q, tid) = crate::model::add_trigger(&q, id, 0, h as i64 - 8, w as i64, 8);
    let mut enter = Value::Array(put_back(&q, &rx, &ry));
    number(&q, &mut enter);
    crate::model::update_scene(&q, id, |s| {
        s["triggers"][&tid]["name"] = "Pit".into();
        s["triggers"][&tid]["scripts"] = json!({ "enter": enter });
    })
}

/// What a pit or a hazard does: the player back at `rx`, `ry` (where it came into the scene,
/// or the last checkpoint), then, in a game with lives, Lose a life, or with energy, Lose
/// energy (even while hurt).
fn put_back(p: &Project, rx: &str, ry: &str) -> Vec<Value> {
    let mut v = vec![json!({ "id": "", "type": "actor.set_position", "actor": "$player", "x": { "var": rx }, "y": { "var": ry } })];
    let loss = if lives_var(p).is_some() { LOSE_A_LIFE } else { LOSE_ENERGY };
    if let Some((hurt, _)) = global(p, "hurt")
        && let Some(lose) = crate::model::custom_scripts(p).into_iter().find(|s| s.name() == loss)
    {
        v.push(json!({ "id": "", "type": "var.set", "var": hurt, "value": 0 }));
        v.push(json!({ "id": "", "type": "control.call", "script": lose.id() }));
    }
    v
}

/// A hazard in scene `id` at x, y (a 16x8 trigger, to drag and size over spikes, fire or
/// water): touching it puts the player back where it came into the scene or at the last
/// checkpoint, and takes a life, or energy, in a game that counts them.
pub fn add_hazard(p: &Project, id: &str, x: i64, y: i64) -> Project {
    let (q, rx, ry) = respawn_kit(p, id);
    let (q, tid) = crate::model::add_trigger(&q, id, x, y, 16, 8);
    let n = crate::model::scene_by_id(&q, id).map_or(0, |s| s.scene["triggers"].as_object().map_or(0, |t| t.values().filter(|t| t["name"].as_str().is_some_and(|n| n.starts_with("Hazard"))).count()));
    let mut enter = Value::Array(put_back(&q, &rx, &ry));
    number(&q, &mut enter);
    crate::model::update_scene(&q, id, |s| {
        s["triggers"][&tid]["name"] = if n == 0 { "Hazard".into() } else { format!("Hazard {}", n + 1).into() };
        s["triggers"][&tid]["scripts"] = json!({ "enter": enter });
    })
}

pub const LOSE_ENERGY: &str = "Lose energy";
/// The energy a hit takes, of `ENERGY_FULL`.
pub const ENERGY_HIT: i64 = 25;
pub const ENERGY_FULL: i64 = 100;

/// The game's energy: the global number variable named `energy`, and its initial value.
pub fn energy_var(p: &Project) -> Option<(String, i64)> {
    global(p, "energy")
}

/// "ENERGY n" at the top left.
fn energy_print(energy: &str) -> Value {
    json!({ "id": "", "type": "text.print", "text": format!("ENERGY {{${energy}}}  "), "row": 0, "column": 0 })
}

/// Whether the scene's player-hit script takes energy.
pub fn has_energy(p: &Project, scene: &Value) -> bool {
    let text = scene["scripts"]["playerHit"].to_string();
    crate::model::custom_scripts(p).iter().any(|s| s.name() == LOSE_ENERGY && text.contains(&format!("\"script\":\"{}\"", s.id())))
}

/// The game's energy, the other choice to lives, made if it has none: `energy` (100), `hurt`,
/// the Game over card, and the custom script Lose energy, which takes 25 (unless hurt),
/// prints it, flashes the player, and at none goes to the card. A start with no player puts
/// the energy back. Returns the script's id.
fn energy_kit(p: &Project, bg: Option<&str>) -> (Project, String, String, String) {
    let (q, energy) = global_or_new(p, "energy", ENERGY_FULL, "Energy left: each hit takes some, and at none the game is over.");
    let (q, hurt) = global_or_new(&q, "hurt", 0, "1 for a second after a hit: nothing hurts the player again meanwhile.");
    let (mut q, over) = match crate::model::scenes(&q).iter().find(|s| s.name() == "Game over") {
        Some(s) => (q.clone(), s.id().to_owned()),
        None => add_card(&q, Card::GameOver, "Game over", bg, false),
    };
    q = reset_at_start(&q, &energy, energy_var(&q).map_or(ENERGY_FULL, |e| e.1));
    let var = |v: &str| json!({ "var": v });
    let (energy2, hurt2, over2) = (energy.clone(), hurt.clone(), over.clone());
    let (q, script) = custom_or_new(&q, LOSE_ENERGY, move |_| {
        json!([{ "id": "", "type": "control.if", "condition": { "op": "==", "args": [var(&hurt2), 0] }, "then": [
            { "id": "", "type": "var.set", "var": hurt2, "value": 1 },
            { "id": "", "type": "var.add", "var": energy2, "value": -ENERGY_HIT },
            { "id": "", "type": "control.if", "condition": { "op": "<", "args": [var(&energy2), 0] },
              "then": [{ "id": "", "type": "var.set", "var": energy2, "value": 0 }] },
            energy_print(&energy2),
            { "id": "", "type": "actor.set_palette", "actor": "$player", "effect": { "effect": "flash", "pen": 0, "ticks": 60 } },
            { "id": "", "type": "control.if", "condition": { "op": "<=", "args": [var(&energy2), 0] },
              "then": [{ "id": "", "type": "scene.change", "scene": over2, "transition": "fade" }],
              "else": [
                { "id": "", "type": "control.wait", "ticks": 60 },
                { "id": "", "type": "var.set", "var": hurt2, "value": 0 } ] }
        ] }])
    });
    (q, script, energy, hurt)
}

/// Energy for scene `id` (`energy_kit`): it prints ENERGY n at the top left as it starts (and
/// nothing hurts the player yet), and a hit (When the player is hit) calls Lose energy.
pub fn add_energy(p: &Project, id: &str) -> Project {
    let Some(scene) = crate::model::scene_by_id(p, id) else { return p.clone() };
    let (q, script, energy, hurt) = energy_kit(p, scene.scene["background"].as_str());
    let q = add_events(&q, id, "init", vec![energy_print(&energy), json!({ "id": "", "type": "var.set", "var": hurt, "value": 0 })], true);
    add_events(&q, id, "playerHit", vec![json!({ "id": "", "type": "control.call", "script": script })], false)
}

/// A character in scene `id` at x, y who says hello when talked to: the first sprite that
/// isn't the player's (or the player's, when it's the only one). None with no sprite.
pub fn add_character(p: &Project, id: &str, x: i64, y: i64) -> Option<(Project, String)> {
    let player = crate::model::project_json(p)["player"]["sprite"].as_str().unwrap_or("").to_owned();
    let sprites: Vec<String> = crate::model::sprites(p).iter().filter(|s| !crate::areas::is_area(s)).filter_map(|s| s["id"].as_str().map(str::to_owned)).collect();
    let sprite = sprites.iter().find(|s| **s != player).or(sprites.first())?;
    let (q, aid) = crate::model::add_actor(p, id, sprite, x, y);
    Some((crate::model::set_speech(&q, id, &aid, "Hello!"), aid))
}

/// A door in scene `id` at x, y (a 16x24 trigger) leading to the first other scene, the
/// player arriving where a door there would put it; with no other scene, a door to nowhere
/// yet, named Door, for its inspector to point somewhere. Returns the trigger's id.
pub fn add_door(p: &Project, id: &str, x: i64, y: i64) -> (Project, String) {
    let (q, tid) = crate::model::add_trigger(p, id, x, y, 16, 24);
    let to = crate::model::scenes(&q).into_iter().find(|s| s.id() != id);
    let q = match to {
        Some(s) => {
            let (ax, ay) = crate::model::default_arrival(&q, id, &tid, s.id());
            crate::model::set_door(&q, id, &tid, Some((s.id(), ax, ay)))
        }
        None => crate::model::update_scene(&q, id, |s| s["triggers"][&tid]["name"] = "Door".into()),
    };
    (q, tid)
}

/// Whether the scene has a pit (`add_pit`'s trigger).
pub fn has_pit(scene: &Value) -> bool {
    has_trigger(scene, "Pit")
}

/// A checkpoint in scene `id` at x, y (a 16x24 trigger): entering it makes where the player is
/// the place it comes back to after a pit.
pub fn add_checkpoint(p: &Project, id: &str, x: i64, y: i64) -> Project {
    let (q, rx, ry) = respawn_kit(p, id);
    let (q, tid) = crate::model::add_trigger(&q, id, x, y, 16, 24);
    let n = crate::model::scene_by_id(&q, id).map_or(0, |s| s.scene["triggers"].as_object().map_or(0, |t| t.values().filter(|t| t["name"].as_str().is_some_and(|n| n.starts_with("Checkpoint"))).count()));
    let mut enter = Value::Array(here(&rx, &ry));
    number(&q, &mut enter);
    crate::model::update_scene(&q, id, |s| {
        s["triggers"][&tid]["name"] = if n == 0 { "Checkpoint".into() } else { format!("Checkpoint {}", n + 1).into() };
        s["triggers"][&tid]["scripts"] = json!({ "enter": enter });
    })
}

/// The Coin sprite: the library's spinning coin.
fn coin_sprite(p: &Project) -> (Project, String) {
    crate::library::sprite(p, "sprites/collectables/coin", &[])
}

/// A coin in scene `id` at x, y. The game gets `coins` (0) and the custom script Collect a
/// coin, which counts it, prints COINS n at the top right, and every 100 gives a life (in a
/// game with lives); the scene prints the count as it starts. The coin is touched by the
/// player (not solid): it calls the script and goes.
pub fn add_coin(p: &Project, id: &str, x: i64, y: i64) -> Project {
    let (q, sprite) = coin_sprite(p);
    let (q, coins) = global_or_new(&q, "coins", 0, "Coins collected; every 100 is a life.");
    let q = reset_at_start(&q, &coins, 0);
    let print = json!({ "id": "", "type": "text.print", "text": format!("COINS {{${coins}}}"), "row": 0, "column": 21 });
    let lives = lives_var(&q).map(|l| l.0);
    let (c2, p2) = (coins.clone(), print.clone());
    let (q, script) = custom_or_new(&q, "Collect a coin", move |_| {
        let mut body = vec![json!({ "id": "", "type": "var.add", "var": c2, "value": 1 }), p2];
        if let Some(l) = lives {
            body.push(json!({ "id": "", "type": "control.if",
                "condition": { "op": "==", "args": [{ "op": "%", "args": [{ "var": c2 }, 100] }, 0] },
                "then": [
                    { "id": "", "type": "var.add", "var": l, "value": 1 },
                    lives_print(&l) ] }));
        }
        Value::Array(body)
    });
    let printed = crate::model::scene_by_id(&q, id).is_some_and(|s| s.scene["scripts"]["init"].to_string().contains(&format!("{{${coins}}}")));
    let q = if printed { q } else { add_events(&q, id, "init", vec![print], true) };
    let (q, aid) = crate::model::add_actor(&q, id, &sprite, x, y);
    let mut hit = json!([
        { "id": "", "type": "control.call", "script": script },
        { "id": "", "type": "actor.remove", "actor": "$self" }
    ]);
    number(&q, &mut hit);
    let n = crate::model::scene_by_id(&q, id).map_or(1, |s| s.scene["actors"].as_object().map_or(1, |a| a.values().filter(|a| a["sprite"] == sprite.as_str()).count()));
    crate::model::update_scene(&q, id, |s| {
        let a = &mut s["actors"][&aid];
        a["name"] = if n <= 1 { "Coin".into() } else { format!("Coin {n}").into() };
        a["solid"] = false.into();
        a["hitBy"] = json!(["player"]);
        a["scripts"] = json!({ "hit": hit });
    })
}

/// "Name", or "Name n" for the nth actor of `sprite` in scene `id`.
fn numbered(p: &Project, id: &str, sprite: &str, name: &str) -> String {
    let n = crate::model::scene_by_id(p, id).map_or(1, |s| s.scene["actors"].as_object().map_or(1, |a| a.values().filter(|a| a["sprite"] == sprite).count()));
    if n <= 1 { name.to_owned() } else { format!("{name} {n}") }
}

/// The player is hit by enemies (group 2) only: not by its own sword (group 1).
fn hit_by_enemies(p: &Project, id: &str) -> Project {
    crate::model::update_scene(p, id, |s| s["playerHitBy"] = json!(["2"]))
}

pub const SWING: &str = "Swing the sword";

/// Whether the scene's init attaches the sword.
pub fn has_sword(p: &Project, scene: &Value) -> bool {
    let text = scene["scripts"]["init"].to_string();
    crate::model::custom_scripts(p).iter().any(|s| s.name() == SWING && text.contains(&format!("\"script\":\"{}\"", s.id())))
}

/// A sword for scene `id`: B calls the script Swing the sword, which sends a slash (the Sword
/// sprite, made if the game has none) the way the player faces, fast and for 8 ticks, in
/// group 1. Enemies are hit by group 1; the player is hit by group 2 only.
pub fn add_sword(p: &Project, id: &str) -> Project {
    let (q, sprite) = crate::library::sprite(p, "sprites/effects/slash", &["Sword"]);
    let (q, script) = custom_or_new(&q, SWING, move |_| {
        json!([{ "id": "", "type": "actor.launch", "actor": "$player", "sprite": sprite, "speed": 3, "group": "1", "lifetime": 8 }])
    });
    let q = hit_by_enemies(&q, id);
    add_events(&q, id, "init", vec![json!({ "id": "", "type": "input.attach", "button": "b", "script": [{ "id": "", "type": "control.call", "script": script }] })], false)
}

/// An enemy in scene `id` at x, y: a Slime (made if the game has none) that wanders, in group
/// 2, with its own `health` (3). The sword's slash (group 1) takes one and flashes it; at none
/// it is removed. Touching the player is a hit (When the player is hit), which takes a life:
/// the scene gets lives if it has none.
pub fn add_enemy(p: &Project, id: &str, x: i64, y: i64) -> Project {
    add_enemy_of(p, id, x, y, "sprites/enemies/slime").0
}

/// `add_enemy` with the library's sprite `key` (made if the game has none). Also returns the
/// actor's id.
pub fn add_enemy_of(p: &Project, id: &str, x: i64, y: i64, key: &str) -> (Project, String) {
    let (q, sprite) = crate::library::sprite(p, key, &[]);
    let q = match crate::model::scene_by_id(&q, id) {
        Some(s) if !has_lives(&q, &s.scene) => add_lives(&q, id),
        _ => q,
    };
    let q = hit_by_enemies(&q, id);
    let (q, aid) = crate::model::add_actor(&q, id, &sprite, x, y);
    let health = ids(&q, "v", 1).remove(0);
    let name = crate::model::unique_name(&q, "health");
    let mut hit = json!([
        { "id": "", "type": "var.add", "var": health, "value": -1 },
        { "id": "", "type": "actor.set_palette", "actor": "$self", "effect": { "effect": "flash", "pen": 0, "ticks": 16 } },
        { "id": "", "type": "control.if", "condition": { "op": "<=", "args": [{ "var": health }, 0] },
          "then": [{ "id": "", "type": "actor.remove", "actor": "$self" }] }
    ]);
    number(&q, &mut hit);
    let actor_name = numbered(&q, id, &sprite, "Enemy");
    let q = crate::model::update_scene(&q, id, |s| {
        let a = &mut s["actors"][&aid];
        a["name"] = actor_name.into();
        crate::model::set_movement(a, "wander");
        a["collisionGroup"] = "2".into();
        a["hitBy"] = json!(["1"]);
        a["variables"] = json!({ health.clone(): { "name": name, "initial": 3 } });
        a["scripts"] = json!({ "hit": hit });
    });
    (q, aid)
}

/// The game's keys: `keys` (0), and "KEYS n" printed on the second row as scene `id` starts.
pub(crate) fn keys_kit(p: &Project, id: &str) -> (Project, String, Value) {
    let (q, keys) = global_or_new(p, "keys", 0, "Keys carried; each opens a locked door.");
    let q = reset_at_start(&q, &keys, 0);
    let print = json!({ "id": "", "type": "text.print", "text": format!("KEYS {{${keys}}}"), "row": 1, "column": 0 });
    let printed = crate::model::scene_by_id(&q, id).is_some_and(|s| s.scene["scripts"]["init"].to_string().contains(&format!("{{${keys}}}")));
    let q = if printed { q } else { add_events(&q, id, "init", vec![print.clone()], false) };
    (q, keys, print)
}

/// A key in scene `id` at x, y (the Key sprite, made if the game has none): touching it adds
/// one to `keys`, prints it, and the key goes.
pub fn add_key(p: &Project, id: &str, x: i64, y: i64) -> Project {
    let (q, sprite) = crate::library::sprite(p, "sprites/collectables/key", &[]);
    let (q, keys, print) = keys_kit(&q, id);
    let (q, aid) = crate::model::add_actor(&q, id, &sprite, x, y);
    let mut hit = json!([
        { "id": "", "type": "var.add", "var": keys, "value": 1 },
        print,
        { "id": "", "type": "actor.remove", "actor": "$self" }
    ]);
    number(&q, &mut hit);
    let name = numbered(&q, id, &sprite, "Key");
    crate::model::update_scene(&q, id, |s| {
        let a = &mut s["actors"][&aid];
        a["name"] = name.into();
        a["solid"] = false.into();
        a["hitBy"] = json!(["player"]);
        a["scripts"] = json!({ "hit": hit });
    })
}

/// A locked door in scene `id` at x, y (the Locked door sprite, solid): the player walking
/// into it with a key uses the key and the door goes; without one, it says so.
pub fn add_locked_door(p: &Project, id: &str, x: i64, y: i64) -> Project {
    let (q, sprite) = crate::library::sprite(p, "sprites/objects/door", &["Locked door"]);
    let (q, keys, print) = keys_kit(&q, id);
    let (q, aid) = crate::model::add_actor(&q, id, &sprite, x, y);
    let mut hit = json!([{ "id": "", "type": "control.if", "condition": { "op": ">", "args": [{ "var": keys }, 0] },
        "then": [
            { "id": "", "type": "var.add", "var": keys, "value": -1 },
            print,
            { "id": "", "type": "actor.remove", "actor": "$self" } ],
        "else": [{ "id": "", "type": "text.show", "pages": ["LOCKED. FIND A KEY."] }] }]);
    number(&q, &mut hit);
    let name = numbered(&q, id, &sprite, "Locked door");
    crate::model::update_scene(&q, id, |s| {
        let a = &mut s["actors"][&aid];
        a["name"] = name.into();
        a["solid"] = true.into();
        a["hitBy"] = json!(["player"]);
        a["scripts"] = json!({ "hit": hit });
    })
}

/// A heart in scene `id` at x, y (the Heart sprite): touching it gives back a life, up to
/// the lives the game starts with, and the heart goes. The scene gets lives if it has none.
pub fn add_heart(p: &Project, id: &str, x: i64, y: i64) -> Project {
    let (q, sprite) = crate::library::sprite(p, "sprites/collectables/heart", &[]);
    let q = match crate::model::scene_by_id(&q, id) {
        Some(s) if !has_lives(&q, &s.scene) => add_lives(&q, id),
        _ => q,
    };
    let Some((lives, full)) = lives_var(&q) else { return q };
    let (q, aid) = crate::model::add_actor(&q, id, &sprite, x, y);
    let mut hit = json!([
        { "id": "", "type": "control.if", "condition": { "op": "<", "args": [{ "var": lives }, full] },
          "then": [{ "id": "", "type": "var.add", "var": lives, "value": 1 }, lives_print(&lives)] },
        { "id": "", "type": "actor.remove", "actor": "$self" }
    ]);
    number(&q, &mut hit);
    let name = numbered(&q, id, &sprite, "Heart");
    crate::model::update_scene(&q, id, |s| {
        let a = &mut s["actors"][&aid];
        a["name"] = name.into();
        a["solid"] = false.into();
        a["hitBy"] = json!(["player"]);
        a["scripts"] = json!({ "hit": hit });
    })
}

pub const USE_SOMETHING: &str = "Use something";

/// The button that opens the bag: B, which nothing else uses in a top-down game (A talks), or
/// C when a scene is a platformer (B talks there) or B swings a sword.
pub fn bag_button(p: &Project) -> &'static str {
    let scenes = crate::model::scenes(p);
    let b_taken = scenes.iter().any(|s| s.scene["type"] == "platformer" || has_sword(p, &s.scene));
    if b_taken { "c" } else { "b" }
}

/// Whether the scene's init attaches a button to the custom script Use something.
pub fn has_bag(p: &Project, scene: &Value) -> bool {
    let text = scene["scripts"]["init"].to_string();
    crate::model::custom_scripts(p).iter().any(|s| s.name() == USE_SOMETHING && text.contains(&format!("\"script\":\"{}\"", s.id())))
}

/// The bag in every scene with a player (not a point-and-click one): its init attaches the
/// bag's button (`bag_button`) to the custom script Use something, made if the game has none
/// (Open the inventory, then Use the object picked, where the player stands), and its touch
/// script, when it has none, is the adventure's tap. Scenes that have it are left as they are.
pub fn add_bag(p: &Project) -> Project {
    let button = bag_button(p);
    let (mut q, script) = custom_or_new(p, USE_SOMETHING, |_| {
        json!([{ "id": "", "type": "inventory.open" }, { "id": "", "type": "object.use", "object": "$used" }])
    });
    for s in crate::model::scenes(&q.clone()) {
        if s.scene["type"] == "pointclick" || has_bag(&q, &s.scene) {
            continue;
        }
        q = add_events(&q, s.id(), "init", vec![json!({ "id": "", "type": "input.attach", "button": button, "script": [{ "id": "", "type": "control.call", "script": script }] })], false);
        if s.scene["scripts"]["touch"].as_array().is_none_or(|a| a.is_empty()) {
            q = add_events(&q, s.id(), "touch", vec![json!({ "id": "", "type": "inventory.tap" })], false);
        }
    }
    q
}

/// Whether the scene's init attaches the Pause button.
pub fn has_pause_menu(scene: &Value) -> bool {
    scene["scripts"]["init"].as_array().is_some_and(|a| a.iter().any(|e| e["type"] == "input.attach" && e["button"] == "pause"))
}

/// The pause menu, added to the end of scene `id`'s init: Pause opens a menu that holds the
/// game still, with Resume (B and Pause too), Restart level (when the game has levels: the
/// level playing again) and Quit to title (the start).
pub fn add_pause_menu(p: &Project, id: &str) -> Project {
    let j = crate::model::project_json(p);
    let levels = !crate::model::levels(p).is_empty();
    let start = j["start"]["scene"].as_str().unwrap_or("").to_owned();
    let mut options = vec![json!({ "text": "Resume" })];
    let mut picks = vec![];
    if levels {
        options.push(json!({ "text": "Restart level" }));
        picks.push(json!([{ "id": "", "type": "level.go", "level": { "engine": "level" }, "transition": "fade" }]));
    }
    options.push(json!({ "text": "Quit to title" }));
    let (x, y) = (j["start"]["x"].clone(), j["start"]["y"].clone());
    let dir = j["start"]["direction"].as_str().unwrap_or("down").to_owned();
    picks.push(json!([{ "id": "", "type": "scene.change", "scene": start, "x": x, "y": y, "direction": dir, "transition": "fade" }]));
    let mut script = vec![json!({ "id": "", "type": "menu", "options": options, "row": 4, "spacing": 2, "wrap": true, "cancel": 0, "pause": true })];
    for (k, then) in picks.into_iter().enumerate() {
        script.push(json!({ "id": "", "type": "control.if", "condition": { "op": "==", "args": [{ "engine": "choice" }, k + 1] }, "then": then }));
    }
    let mut ev = json!({ "id": "", "type": "input.attach", "button": "pause", "script": script });
    number(p, &mut ev);
    crate::model::update_scene(p, id, |s| {
        if !s["scripts"]["init"].is_array() {
            s["scripts"]["init"] = json!([]);
        }
        s["scripts"]["init"].as_array_mut().unwrap().push(ev);
    })
}

/// A copy of actor `aid` in scene `id`, 16 pixels right of it: its scripts with fresh event
/// ids, its variables with fresh ids and names. Returns the copy's id.
pub fn duplicate_actor(p: &Project, id: &str, aid: &str) -> Option<(Project, String)> {
    let scene = crate::model::scene_by_id(p, id)?;
    let a = scene.scene["actors"].get(aid)?.clone();
    let new = crate::model::new_id(p, "a");
    // Its variables: fresh ids (wherever its scripts name them) and names.
    let mut text = a.to_string();
    let vars: Vec<(String, String)> = a["variables"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v["name"].as_str().unwrap_or("").to_owned())).collect()).unwrap_or_default();
    let fresh = ids(p, "v", vars.len());
    let mut names: Vec<(String, String)> = vec![];
    for ((old, name), id2) in vars.iter().zip(&fresh) {
        text = text.replace(&format!("\"{old}\""), &format!("\"{id2}\"")).replace(&format!("{{${old}}}"), &format!("{{${id2}}}"));
        let base = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_');
        let base = if base.is_empty() { "v" } else { base };
        let named = (2..)
            .map(|n| format!("{base}_{n}"))
            .find(|n| crate::model::check_name(p, id2, n).is_ok() && !names.iter().any(|(_, m)| m == n))
            .unwrap();
        names.push((id2.clone(), named));
    }
    let mut copy: Value = serde_json::from_str(&text).ok()?;
    for (id2, named) in &names {
        copy["variables"][id2]["name"] = named.clone().into();
    }
    // Fresh event ids.
    fn blank(v: &mut Value) {
        match v {
            Value::Object(o) => {
                if o.get("type").is_some() && o.contains_key("id") {
                    o.insert("id".into(), "".into());
                }
                o.values_mut().for_each(blank);
            }
            Value::Array(a) => a.iter_mut().for_each(blank),
            _ => {}
        }
    }
    blank(&mut copy["scripts"]);
    number(p, &mut copy["scripts"]);
    copy["x"] = (a["x"].as_i64().unwrap_or(0) + 16).into();
    let name = a["name"].as_str().unwrap_or("Actor");
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let taken: Vec<String> = scene.scene["actors"].as_object().map(|o| o.values().filter_map(|x| x["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default();
    copy["name"] = (2..).map(|n| format!("{base} {n}")).find(|n| !taken.contains(n)).unwrap().into();
    let q = crate::model::update_scene(p, id, |s| s["actors"][&new] = copy);
    Some((q, new))
}

/// A new scene made as `card` on background `bg`, right of the others in the world view.
/// A card has no player (point and click) and its script ready; a title card can be where
/// the game starts.
pub fn add_card(p: &Project, card: Card, name: &str, bg: Option<&str>, start_here: bool) -> (Project, String) {
    let (q, id) = crate::model::add_scene_on(p, name, bg);
    if card == Card::Room {
        return (q, id);
    }
    let (mut init, vars) = card_script(&q, card);
    number(&q, &mut init);
    let q = crate::model::update_scene(&q, &id, |s| {
        s["type"] = "pointclick".into();
        s["scripts"] = json!({ "init": init });
        if vars.as_object().is_some_and(|o| !o.is_empty()) {
            s["variables"] = vars;
        }
    });
    let q = if start_here && card == Card::Title {
        crate::model::update_project_json(&q, |j| j["start"]["scene"] = id.clone().into())
    } else {
        q
    };
    (q, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_carts() {
        assert_eq!(cart_name_for("My great game"), "MY GREAT");
        assert_eq!(cart_name_for("Smoke test"), "SMOKE");
        assert_eq!(cart_name_for("Adventureland"), "ADVENTURE");
        assert_eq!(cart_name_for("café"), "CAF");
        assert_eq!(cart_name_for("  "), "GAME");
    }

    #[test]
    fn a_blank_project_builds() {
        let b = gc_studio::build(&blank_project("Test game").mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert!(b.summary.starts_with("TEST GAME: 1 scene,"), "{}", b.summary);
    }

    /// The game running under the open BIOS, and its symbols.
    struct Game {
        sys: gc_core::System,
        sym: String,
    }

    impl Game {
        fn start(p: &Project) -> Game {
            let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
            let img = gc_studio::bios::images();
            let mut sys = gc_core::System::new(gc_core::Bios::from_bytes(&img.internal, &img.kernel).unwrap());
            sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
            let mut g = Game { sys, sym: b.sym };
            g.frames(90);
            g
        }
        fn frames(&mut self, n: u32) {
            (0..n).for_each(|_| {
                self.sys.run_frame();
            });
        }
        fn press_a(&mut self) {
            self.sys.input_mut().buttons = gc_core::button::A;
            self.frames(3);
            self.sys.input_mut().buttons = 0;
            self.frames(60);
        }
        fn label(&self, name: &str) -> u16 {
            let line = self.sym.lines().find(|l| l.ends_with(&format!(" {name}"))).unwrap_or_else(|| panic!("{name}"));
            u16::from_str_radix(&line[3..7], 16).unwrap()
        }
        fn level(&self) -> u8 {
            self.sys.peek(self.label("cur_level") + 1)
        }
        /// The printed text on a row, as written.
        fn row(&self, row: u16) -> String {
            let a = self.label("pt_cells") + row * 33;
            (0..33).map(|i| self.sys.peek(a + i) & 0x7F).map(|c| if c == 0 { ' ' } else { c as char }).collect::<String>().trim().to_owned()
        }
    }

    fn with_levels(p: &Project, scenes: &[&str]) -> Project {
        scenes.iter().fold(p.clone(), |q, s| crate::model::add_level(&q, s))
    }

    #[test]
    fn a_title_card_blinks_and_a_goes_to_the_first_level() {
        let (p, title) = add_card(&blank_project("T"), Card::Title, "Title", None, true);
        assert_eq!(crate::model::project_json(&p)["start"]["scene"], title.as_str(), "the game starts there");
        let p = with_levels(&p, &["sc_start"]);
        let mut g = Game::start(&p);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..60 {
            g.frames(1);
            seen.insert(g.row(10));
        }
        assert!(seen.contains("PRESS A") && seen.contains(""), "it blinks: {seen:?}");
        assert_eq!(g.level(), 0);
        g.press_a();
        assert_eq!(g.level(), 1, "A: the first level");
    }

    #[test]
    fn an_intermission_card_shows_the_level_coming_and_goes_on() {
        // The card as every level, so it is seen between them: LEVEL 2 while level 1 plays.
        let (p, card) = add_card(&blank_project("T"), Card::Intermission, "Card", None, false);
        let (p, title) = add_card(&p, Card::Title, "Title", None, true);
        let p = with_levels(&p, &[&card, &card]);
        let mut g = Game::start(&p);
        g.press_a();
        assert_eq!((g.level(), g.row(5)), (1, "LEVEL 2".into()));
        g.frames(140);
        assert_eq!((g.level(), g.row(5)), (2, "LEVEL 3".into()));
        g.frames(140);
        assert_eq!(g.level(), 0, "after the last, the start: the title ({title})");
    }

    #[test]
    fn a_menu_screen_starts_a_new_game_and_continues_a_saved_one() {
        let (p, _) = add_card(&blank_project("T"), Card::Menu, "Menu", None, false);
        let menu = crate::model::scenes(&p).iter().find(|s| s.name() == "Menu").unwrap().id().to_owned();
        let p = crate::model::update_project_json(&p, |j| j["start"]["scene"] = menu.clone().into());
        let p = with_levels(&p, &["sc_start", "sc_start"]);
        // Without saves: New game and Options.
        let mut g = Game::start(&p);
        assert_eq!((g.row(6), g.row(8)), ("> New game".into(), "Options".into()));
        g.press_a();
        assert_eq!(g.level(), 1, "New game: level 1");
        // A game that keeps the level in its save offers Continue, once there is a save.
        let p = crate::model::set_level_kept(&p, "saved", true);
        let (p, _) = add_card(&p, Card::Menu, "Menu 2", None, false);
        let menu2 = crate::model::scenes(&p).iter().find(|s| s.name() == "Menu 2").unwrap().id().to_owned();
        let p = crate::model::update_project_json(&p, |j| j["start"]["scene"] = menu2.clone().into());
        let opts = &crate::model::scene_by_id(&p, &menu2).unwrap().scene["scripts"]["init"][0]["body"][0]["options"];
        assert_eq!(opts[1], json!({ "text": "Continue", "if": { "engine": "saved" } }));
        // Each level saves, and A goes on; after the last, back to the menu.
        let p = crate::model::update_scene(&p, "sc_start", |s| {
            s["scripts"] = json!({ "init": [
                { "id": "x_1", "type": "save.save" },
                { "id": "x_2", "type": "input.wait", "buttons": ["a"] },
                { "id": "x_3", "type": "level.next" } ] });
        });
        let mut g = Game::start(&p);
        assert_eq!((g.row(6), g.row(8)), ("> New game".into(), "Options".into()), "no save yet: no Continue");
        g.press_a(); // New game: level 1, saved
        g.press_a(); // level 2, saved
        assert_eq!(g.level(), 2);
        g.press_a(); // past the last: the menu
        assert_eq!(g.level(), 0);
        assert_eq!((g.row(6), g.row(8), g.row(10)), ("> New game".into(), "Continue".into(), "Options".into()));
        g.sys.input_mut().buttons = gc_core::button::DOWN;
        g.frames(3);
        g.sys.input_mut().buttons = 0;
        g.frames(6);
        g.press_a();
        assert_eq!(g.level(), 2, "Continue: the saved level");
    }

    #[test]
    fn every_card_builds_without_levels() {
        for (card, ..) in CARDS {
            let (p, _) = add_card(&blank_project("T"), card, "New", None, true);
            let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{card:?}: {:?}", f.errors));
            let levelled = matches!(card, Card::Title | Card::Intermission | Card::Menu);
            assert_eq!(b.warnings.iter().any(|w| w.message.contains("no levels yet")), levelled, "{card:?}: {:?}", b.warnings);
        }
    }

    /// The bag kit: B opens the inventory in every scene with a player (C once B is taken), a
    /// tap on the player too; added once. Played: B, then A on the key, uses it there.
    #[test]
    fn the_bag_opens_with_a_button_in_every_scene() {
        let (p, _) = add_card(&blank_project("T"), Card::Title, "Title", None, false);
        let (p, key) = crate::objects::add(&p, "sc_start", 40, 40);
        let (p, used) = crate::model::add_global(&p, false);
        let p = crate::objects::update(&p, &key, |o| {
            o["uses"] = json!([{ "on": "anywhere", "script": [{ "id": "e_u1", "type": "var.set", "var": used, "value": 1 }] }]);
        });
        let p = add_events(&p, "sc_start", "init", vec![json!({ "id": "", "type": "object.carry", "object": key })], false);
        assert_eq!(bag_button(&p), "b");
        let q = add_bag(&p);
        let room = crate::model::scene_by_id(&q, "sc_start").unwrap().scene;
        assert!(has_bag(&q, &room));
        assert_eq!(room["scripts"]["init"][1]["button"], "b");
        assert_eq!(room["scripts"]["touch"][0]["type"], "inventory.tap");
        let title = crate::model::scenes(&q).into_iter().find(|s| s.name() == "Title").unwrap();
        assert!(title.scene["scripts"]["touch"].is_null() && !has_bag(&q, &title.scene), "a card has no player");
        assert_eq!(add_bag(&q).files, q.files, "once");
        let b = gc_studio::build(&q.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let map = gc_studio::json::parse(&b.map).unwrap();
        let mut g = Game::start(&q);
        g.press_a(); // the title
        let press = |g: &mut Game, b: u16| {
            g.sys.input_mut().buttons = b;
            g.frames(3);
            g.sys.input_mut().buttons = 0;
            g.frames(20);
        };
        press(&mut g, gc_core::button::B);
        press(&mut g, gc_core::button::A);
        let Some(gc_studio::json::Value::Str(a)) = map.get("variables").and_then(|v| v.get(&used)).and_then(|v| v.get("address")) else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        assert_eq!(g.sys.peek(a + 1), 1, "B, then A on the key: used");
        // With a platformer scene, B talks: C opens it.
        let (p2, sc) = crate::model::add_scene(&p, "Cliffs");
        let p2 = crate::model::update_scene(&p2, &sc, |s| s["type"] = "platformer".into());
        assert_eq!(bag_button(&p2), "c");
    }

    #[test]
    fn the_pause_menu_resumes_restarts_and_quits() {
        let (p, title) = add_card(&blank_project("T"), Card::Title, "Title", None, true);
        let p = with_levels(&p, &["sc_start"]);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(!has_pause_menu(&room));
        let p = add_pause_menu(&p, "sc_start");
        assert!(has_pause_menu(&crate::model::scene_by_id(&p, "sc_start").unwrap().scene));
        let mut g = Game::start(&p);
        g.press_a(); // level 1
        assert_eq!(g.level(), 1);
        let press = |g: &mut Game, b: u16| {
            g.sys.input_mut().buttons = b;
            g.frames(3);
            g.sys.input_mut().buttons = 0;
            g.frames(8);
        };
        // Pause: the menu; the player can't walk.
        press(&mut g, gc_core::button::PAUSE);
        assert_eq!((g.row(4), g.row(6), g.row(8)), ("> Resume".into(), "Restart level".into(), "Quit to title".into()));
        let at = (g.sys.peek(0xE102), g.sys.peek(0xE104));
        g.sys.input_mut().buttons = gc_core::button::LEFT;
        g.frames(20);
        g.sys.input_mut().buttons = 0;
        assert_eq!((g.sys.peek(0xE102), g.sys.peek(0xE104)), at, "held still");
        press(&mut g, gc_core::button::PAUSE); // Resume
        assert_eq!(g.row(4), "", "closed");
        g.sys.input_mut().buttons = gc_core::button::LEFT;
        g.frames(20);
        g.sys.input_mut().buttons = 0;
        assert!(g.sys.peek(0xE102) < at.0, "walking again");
        // Restart level: back where level 1 begins.
        press(&mut g, gc_core::button::PAUSE);
        press(&mut g, gc_core::button::DOWN);
        press(&mut g, gc_core::button::A);
        g.frames(60);
        assert_eq!((g.level(), g.sys.peek(0xE102), g.sys.peek(0xE104)), (1, at.0, at.1), "restarted");
        // Quit to title: the start, the title card.
        press(&mut g, gc_core::button::PAUSE);
        press(&mut g, gc_core::button::UP); // wraps round to the last
        press(&mut g, gc_core::button::A);
        g.frames(60);
        assert_eq!(g.row(3), "T", "the title ({title}), with the game's name");
        g.press_a();
        assert_eq!(g.level(), 1, "A on the title: level 1 again, not the next");
    }
    /// Lives: a ghost at the level's arrival shows itself twice, 5 ticks apart, every 115
    /// ticks; the first touch of each pair takes a life, the second comes while the player is
    /// hurt. At none, the Game over card, then the title, and a new game has all three again.
    #[test]
    fn lives_are_lost_to_hits_and_the_game_ends_at_none() {
        let (p, title) = add_card(&blank_project("T"), Card::Title, "Title", None, true);
        let p = with_levels(&p, &["sc_start"]);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(!has_lives(&p, &room));
        let p = add_lives(&p, "sc_start");
        let (lives, full) = lives_var(&p).expect("a lives variable");
        assert_eq!(full, 3);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(has_lives(&p, &room), "the template is seen");
        assert_eq!(room["scripts"]["init"][0]["text"], format!("LIVES {{${lives}}}"));
        let over = crate::model::scenes(&p).into_iter().find(|s| s.name() == "Game over").expect("a Game over card");
        assert_eq!(over.scene["type"], "pointclick");
        let title_init = &crate::model::scene_by_id(&p, &title).unwrap().scene["scripts"]["init"];
        assert_eq!((title_init[0]["type"].as_str(), title_init[0]["var"].as_str()), (Some("var.set"), Some(lives.as_str())), "the title puts the lives back");
        // A second time changes nothing: the lives and the card are the game's.
        let again = add_lives(&p, &title);
        assert_eq!(crate::model::scenes(&again).iter().filter(|s| s.name() == "Game over").count(), 1);
        assert_eq!(crate::model::project_json(&again)["variables"].as_object().unwrap().len(), crate::model::project_json(&p)["variables"].as_object().unwrap().len());

        let arrival = crate::model::project_json(&p)["levels"]["list"][0].clone();
        let p = crate::model::update_scene(&p, "sc_start", |s| {
            s["actors"]["a_ghost"] = json!({ "name": "Ghost", "sprite": "sp_old_man", "x": arrival["x"], "y": arrival["y"],
                "solid": false, "visible": false, "collisionGroup": "1" });
            let pulse = json!([
                { "id": "g_1", "type": "control.wait", "ticks": 100 },
                { "id": "g_2", "type": "actor.show", "actor": "a_ghost" },
                { "id": "g_3", "type": "control.wait", "ticks": 5 },
                { "id": "g_4", "type": "actor.hide", "actor": "a_ghost" },
                { "id": "g_5", "type": "control.wait", "ticks": 5 },
                { "id": "g_6", "type": "actor.show", "actor": "a_ghost" },
                { "id": "g_7", "type": "control.wait", "ticks": 5 },
                { "id": "g_8", "type": "actor.hide", "actor": "a_ghost" } ]);
            s["scripts"]["init"].as_array_mut().unwrap().push(json!({ "id": "g_0", "type": "control.loop", "body": pulse }));
        });
        let mut g = Game::start(&p);
        g.press_a(); // level 1, at about tick 60
        assert_eq!((g.level(), g.row(0)), (1, "LIVES 3".into()));
        g.frames(70);
        assert_eq!(g.row(0), "LIVES 2", "one life for two touches");
        g.frames(115);
        assert_eq!(g.row(0), "LIVES 1");
        g.frames(115);
        assert_eq!(g.row(5), "GAME OVER");
        g.frames(200);
        assert_eq!(g.row(3), "T", "back to the title");
        g.press_a();
        assert_eq!((g.level(), g.row(0)), (1, "LIVES 3".into()), "a new game with all three");
    }

    /// The start room as a platformer: open, but for a ledge (x 64-119) under the player's
    /// start; right of it, a drop to the bottom of the scene.
    fn ledge(p: &Project) -> Project {
        crate::model::update_scene(p, "sc_start", |s| {
            s["type"] = "platformer".into();
            s["collision"] = json!((0..GRID_H).map(|cy| (0..GRID_W).map(|cx| if cy == 11 && (8..15).contains(&cx) { '#' } else { '.' }).collect::<String>()).collect::<Vec<_>>());
        })
    }

    impl Game {
        fn xy(&self) -> (u8, u8) {
            (self.sys.peek(0xE102), self.sys.peek(0xE104))
        }
        fn hold(&mut self, b: u16, n: u32) {
            self.sys.input_mut().buttons = b;
            self.frames(n);
            self.sys.input_mut().buttons = 0;
        }
    }

    /// Off the ledge into the pit: back where the scene began; past a checkpoint first, back
    /// there instead. With lives, a fall takes one.
    #[test]
    fn a_pit_puts_the_player_back_at_the_start_or_the_last_checkpoint() {
        let p = ledge(&blank_project("T"));
        assert!(!has_pit(&crate::model::scene_by_id(&p, "sc_start").unwrap().scene));
        let p = add_pit(&p, "sc_start");
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(has_pit(&room));
        let mut g = Game::start(&p);
        let start = g.xy();
        g.hold(gc_core::button::RIGHT, 40);
        g.frames(60);
        assert_eq!(g.xy(), start, "fell in, came back");

        // A checkpoint on the ledge's right end: walked through on the way.
        let p = add_checkpoint(&p, "sc_start", 116, 64);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        let names: Vec<_> = room["triggers"].as_object().unwrap().values().map(|t| t["name"].as_str().unwrap().to_owned()).collect();
        assert!(names.contains(&"Checkpoint".to_owned()) && names.contains(&"Pit".to_owned()), "{names:?}");
        assert_eq!(room["scripts"]["init"].as_array().unwrap().len(), 2, "the respawn point is set once as the scene starts");
        let mut g = Game::start(&p);
        g.hold(gc_core::button::RIGHT, 40);
        g.frames(60);
        let (x, y) = g.xy();
        assert!(x > start.0 + 4 && y == start.1, "back at the checkpoint, not the start: {x}, {y}");

        // With lives: each fall takes one.
        let p = add_pit(&add_lives(&ledge(&blank_project("T")), "sc_start"), "sc_start");
        let mut g = Game::start(&p);
        assert_eq!(g.row(0), "LIVES 3");
        g.hold(gc_core::button::RIGHT, 40);
        g.frames(60);
        assert_eq!((g.xy(), g.row(0)), (start, "LIVES 2".into()));
        g.frames(60);
        g.hold(gc_core::button::RIGHT, 40);
        g.frames(60);
        assert_eq!(g.row(0), "LIVES 1", "the next fall too, though it came soon after");
    }

    /// A hazard on the ledge, in the player's way: touching it puts the player back where the
    /// scene began. With energy, each touch takes 25 of 100, and at none, the Game over card.
    /// A game has lives or energy: the kits say so.
    #[test]
    fn a_hazard_puts_the_player_back_and_takes_energy() {
        let p = ledge(&blank_project("T"));
        let start = Game::start(&p).xy();
        // 16 wide, tall enough to meet the player wherever its origin is.
        let hazard = |p: &Project| {
            let q = add_hazard(p, "sc_start", start.0 as i64 + 16, start.1 as i64 - 24);
            let room = crate::model::scene_by_id(&q, "sc_start").unwrap().scene;
            let (tid, t) = room["triggers"].as_object().unwrap().iter().find(|(_, t)| t["name"] == "Hazard").map(|(k, t)| (k.clone(), t.clone())).expect("a Hazard trigger");
            assert_eq!((t["rect"]["w"].as_i64(), t["rect"]["h"].as_i64()), (Some(16), Some(8)));
            crate::model::update_scene(&q, "sc_start", |s| s["triggers"][&tid]["rect"]["h"] = 48.into())
        };
        // Right until it is put back (it had walked away from the start), then let go.
        let into = |g: &mut Game| {
            let mut away = false;
            for _ in 0..60 {
                g.hold(gc_core::button::RIGHT, 1);
                away |= g.xy().0 > start.0;
                // (Back where it stood as the scene began, a little above the ledge.)
                if away && g.xy().0 == start.0 {
                    return true;
                }
            }
            false
        };
        let p1 = hazard(&p);
        let mut g = Game::start(&p1);
        assert!(into(&mut g), "touched it, came back");
        // A second one is Hazard 2.
        let p2 = add_hazard(&p1, "sc_start", 0, 0);
        let room = crate::model::scene_by_id(&p2, "sc_start").unwrap().scene;
        assert!(room["triggers"].as_object().unwrap().values().any(|t| t["name"] == "Hazard 2"));

        let p = add_energy(&p, "sc_start");
        let (energy, full) = energy_var(&p).expect("an energy variable");
        assert_eq!(full, 100);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(has_energy(&p, &room) && !has_lives(&p, &room));
        assert_eq!(room["scripts"]["init"][0]["text"], format!("ENERGY {{${energy}}}  "));
        assert!(crate::scene::kit_has(&p, &room, "Lives").is_some_and(|m| m.contains("energy instead")));
        assert!(crate::scene::kit_has(&p, &room, "Energy").is_some(), "the scene has it");
        let lives = add_lives(&ledge(&blank_project("T")), "sc_start");
        assert!(crate::scene::kit_has(&lives, &crate::model::scene_by_id(&lives, "sc_start").unwrap().scene, "Energy").is_some_and(|m| m.contains("lives instead")));

        let p = hazard(&p);
        let mut g = Game::start(&p);
        assert_eq!(g.row(0), "ENERGY 100");
        for left in [75, 50, 25] {
            assert!(into(&mut g));
            g.frames(2);
            assert_eq!(g.row(0), format!("ENERGY {left}"));
            g.frames(70);
        }
        assert!(into(&mut g));
        g.frames(100);
        assert_eq!(g.row(5), "GAME OVER", "row 0: {}", g.row(0));
        g.frames(200);
        assert_eq!(g.row(0), "ENERGY 100", "back at the start with all of it");
    }

    /// Two coins, the second a duplicate of the first, in the player's way: each counts once
    /// and goes; at 100, a life.
    #[test]
    fn coins_count_and_every_hundred_is_a_life() {
        let p = add_coin(&blank_project("T"), "sc_start", 124, 86);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        let coin = room["actors"].as_object().unwrap().iter().find(|(_, a)| a["name"] == "Coin").unwrap().0.clone();
        let (p, copy) = duplicate_actor(&p, "sc_start", &coin).unwrap();
        let a = &crate::model::scene_by_id(&p, "sc_start").unwrap().scene["actors"][&copy];
        assert_eq!((a["name"].as_str(), a["x"].as_i64()), (Some("Coin 2"), Some(140)));
        let mut g = Game::start(&p);
        assert_eq!(g.row(0), "COINS 0");
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(10);
        assert_eq!(g.row(0), "COINS 1");
        g.hold(gc_core::button::RIGHT, 20);
        g.frames(10);
        assert_eq!(g.row(0), "COINS 2");
        g.hold(gc_core::button::LEFT, 50);
        g.frames(10);
        assert_eq!(g.row(0), "COINS 2", "each went");

        // With lives, from 99: the next is a life.
        let p = add_lives(&blank_project("T"), "sc_start");
        let p = add_coin(&p, "sc_start", 124, 86);
        let (coins, _) = global(&p, "coins").unwrap();
        let p = crate::model::update_project_json(&p, |j| j["variables"][&coins]["initial"] = 99.into());
        let mut g = Game::start(&p);
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(10);
        let top = g.row(0);
        assert!(top.starts_with("LIVES 4") && top.ends_with("COINS 100"), "{top}");
    }

    impl Game {
        /// Actor k's flags (bit 0: active).
        fn actor_flags(&self, k: u16) -> u8 {
            self.sys.peek(self.label("actors") + 32 * k)
        }
        fn tap(&mut self, b: u16) {
            self.hold(b, 3);
            self.frames(20);
        }
    }

    /// The first actor named `name` in the start room.
    fn actor_named(p: &Project, name: &str) -> String {
        let room = crate::model::scene_by_id(p, "sc_start").unwrap().scene;
        room["actors"].as_object().unwrap().iter().find(|(_, a)| a["name"] == name).unwrap().0.clone()
    }

    /// The sword's slash takes an enemy's health, one a swing, and at none it goes; its touch
    /// takes one of the player's lives, which the enemy brought.
    #[test]
    fn the_sword_slays_an_enemy_in_three_hits_and_enemies_hurt() {
        let p = add_sword(&blank_project("T"), "sc_start");
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(has_sword(&p, &room));
        assert_eq!(room["playerHitBy"], json!(["2"]), "not by its own sword");
        let p = add_enemy(&p, "sc_start", 130, 86);
        let room = crate::model::scene_by_id(&p, "sc_start").unwrap().scene;
        assert!(has_lives(&p, &room), "an enemy brings lives");
        let enemy = actor_named(&p, "Enemy");
        assert_eq!(room["actors"][&enemy]["movement"]["type"], "wander");
        // Held still for the test, a little right of the player.
        let still = crate::model::update_scene(&p, "sc_start", |s| crate::model::set_movement(&mut s["actors"][&enemy], "static"));
        let mut g = Game::start(&still);
        assert_eq!(g.row(0), "LIVES 3");
        g.hold(gc_core::button::RIGHT, 1); // face it
        g.frames(10);
        assert_eq!(g.actor_flags(1) & 1, 1, "the enemy is there");
        g.tap(gc_core::button::B);
        g.tap(gc_core::button::B);
        assert_eq!(g.actor_flags(1) & 1, 1, "two hits: one health left");
        g.tap(gc_core::button::B);
        assert_eq!(g.actor_flags(1) & 1, 0, "the third takes the last");
        assert_eq!(g.row(0), "LIVES 3", "the sword never hurt the player");

        // Walking into it: a life.
        let mut g = Game::start(&still);
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(5);
        assert_eq!(g.row(0), "LIVES 2");
    }

    /// A key is counted; a locked door takes one and opens. Without a key the door says so
    /// and stays.
    #[test]
    fn a_key_opens_a_locked_door() {
        let p = add_key(&blank_project("T"), "sc_start", 124, 84);
        let p = add_locked_door(&p, "sc_start", 150, 86);
        let mut g = Game::start(&p);
        assert_eq!(g.row(1), "KEYS 0");
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(5);
        assert_eq!(g.row(1), "KEYS 1");
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(5);
        assert_eq!(g.row(1), "KEYS 0", "the key used");
        assert_eq!(g.actor_flags(2) & 1, 0, "the door opened");

        let p = add_locked_door(&blank_project("T"), "sc_start", 130, 86);
        let mut g = Game::start(&p);
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(5);
        assert_ne!(g.sys.peek(g.label("text_open")), 0, "it says it's locked");
        assert_eq!(g.actor_flags(1) & 1, 1, "and stays");
    }

    /// A heart gives back a life, up to as many as the game starts with.
    #[test]
    fn a_heart_gives_back_a_life_up_to_full() {
        let p = add_heart(&blank_project("T"), "sc_start", 124, 84);
        let p = add_heart(&p, "sc_start", 150, 84);
        assert!(!actor_named(&p, "Heart 2").is_empty());
        let (lives, full) = lives_var(&p).unwrap();
        assert_eq!(full, 3);
        // Two lives left as the scene starts.
        let p = add_events(&p, "sc_start", "init", vec![json!({ "id": "", "type": "var.set", "var": lives, "value": 2 })], true);
        let mut g = Game::start(&p);
        assert_eq!(g.row(0), "LIVES 2");
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(5);
        assert_eq!(g.row(0), "LIVES 3");
        g.hold(gc_core::button::RIGHT, 30);
        g.frames(5);
        assert_eq!(g.row(0), "LIVES 3", "no more than full");
        assert_eq!(g.actor_flags(2) & 1, 0, "the second heart went too");
    }

    /// The plain kits: a character who says hello, and a door to the first other scene (or to
    /// nowhere yet, named Door, in a game of one scene).
    #[test]
    fn a_character_and_doors() {
        let p = blank_project("T");
        let (p, aid) = add_character(&p, "sc_start", 60, 60).unwrap();
        let a = crate::model::scene_by_id(&p, "sc_start").unwrap().scene["actors"][&aid].clone();
        assert_ne!(a["sprite"], crate::model::project_json(&p)["player"]["sprite"], "not the player's sprite");
        assert!(matches!(crate::model::speech_of(&a), crate::model::Speech::Says(s) if s == "Hello!"));

        let (p, alone) = add_door(&p, "sc_start", 100, 40);
        let t = crate::model::scene_by_id(&p, "sc_start").unwrap().scene["triggers"][&alone].clone();
        assert_eq!(t["name"], "Door");
        assert!(t["scripts"]["enter"].is_null(), "nowhere to go yet");

        let (p, cave) = crate::model::add_scene(&p, "Cave");
        let (p, door) = add_door(&p, "sc_start", 120, 40);
        let t = crate::model::scene_by_id(&p, "sc_start").unwrap().scene["triggers"][&door].clone();
        assert_eq!(t["name"], "Door to Cave");
        assert_eq!(t["scripts"]["enter"][0]["scene"], cave.as_str());
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

    #[test]
    fn a_duplicate_has_its_own_ids_and_variable_names() {
        let p = crate::model::update_scene(&blank_project("T"), "sc_start", |s| {
            s["actors"]["a_1"] = json!({ "name": "Guard 1", "sprite": "sp_old_man", "x": 40, "y": 40,
                "variables": { "v_steps": { "name": "steps", "kind": "number", "initial": 0 } },
                "scripts": { "interact": [{ "id": "e_1", "type": "var.add", "var": "v_steps", "value": 1 },
                    { "id": "e_2", "type": "text.print", "text": "STEPS {$v_steps}", "row": 5 }] } });
        });
        let (p, a2) = duplicate_actor(&p, "sc_start", "a_1").unwrap();
        let (p, a3) = duplicate_actor(&p, "sc_start", "a_1").unwrap();
        let actors = crate::model::scene_by_id(&p, "sc_start").unwrap().scene["actors"].clone();
        let (c2, c3) = (&actors[&a2], &actors[&a3]);
        assert_eq!((c2["name"].as_str(), c3["name"].as_str()), (Some("Guard 2"), Some("Guard 3")));
        let v2 = c2["variables"].as_object().unwrap().iter().next().unwrap();
        let v3 = c3["variables"].as_object().unwrap().iter().next().unwrap();
        assert!(v2.0 != "v_steps" && v3.0 != "v_steps" && v2.0 != v3.0);
        assert_eq!((v2.1["name"].as_str(), v3.1["name"].as_str()), (Some("steps_2"), Some("steps_3")));
        assert_eq!(c2["scripts"]["interact"][0]["var"], v2.0.as_str(), "its script names its own");
        assert_eq!(c2["scripts"]["interact"][1]["text"], format!("STEPS {{${}}}", v2.0), "and its text prints its own");
        assert!(c2["scripts"]["interact"][0]["id"] != "e_1" && c2["scripts"]["interact"][0]["id"] != c3["scripts"]["interact"][0]["id"]);
        assert!(crate::model::project_json(&p)["constants"].is_null(), "nothing added to the project");
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    }

}
