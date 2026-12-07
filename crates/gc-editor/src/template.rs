//! New projects: one walled room with a doorway and the player in it, the smallest project
//! that builds and plays. The sprites are the example's hero (the player) and old man, so a
//! new actor doesn't look like the player. And new scenes made as cards: a title card, an
//! intermission card and a menu screen, no-player scenes with their script ready to edit.

use gc_studio::image::{Pens, encode_png};
use serde_json::{Value, json};

use crate::model::{GRID_H, GRID_W, room_collision, room_wall};
use crate::project::Project;

const HERO_PNG: &[u8] = include_bytes!("../../../examples/demo/sprites/hero.png");
const HERO_JSON: &[u8] = include_bytes!("../../../examples/demo/sprites/hero.json");
const OLD_MAN_PNG: &[u8] = include_bytes!("../../../examples/demo/sprites/old_man.png");
const OLD_MAN_JSON: &[u8] = include_bytes!("../../../examples/demo/sprites/old_man.json");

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
                "cart": { "name": cart_name_for(name), "programId": "0000" },
                // The player's hitbox (6 high, above the feet) in line with the doorway's
                // rows (y 72-87), so walking right goes into the gap.
                "start": { "scene": "sc_start", "x": 100, "y": 86, "direction": "down" },
                "player": { "sprite": "sp_hero", "speed": 1 },
                "variables": {},
            }),
        )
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
}

pub const CARDS: [(Card, &str, &str); 4] = [
    (Card::Room, "Walk-around scene", "The player walks around it, seen from above (change its kind any time)."),
    (Card::Title, "Title card", "No player: the picture, the game's name, a blinking PRESS A, and A goes to the first level."),
    (Card::Intermission, "Intermission card", "No player: LEVEL and the number of the level coming, a wait, then on to it. Go to it at the end of each level."),
    (Card::Menu, "Menu screen", "No player: a menu of New game, Continue (when the game saves) and Options."),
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
    }
}

/// `n` event ids no file of `p` uses.
fn ids(p: &Project, prefix: &str, n: usize) -> Vec<String> {
    let text: String = p.files.iter().filter(|(k, _)| k.ends_with(".json")).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect();
    (1..).map(|k| format!("{prefix}_{k}")).filter(|id| !text.contains(&format!("\"{id}\""))).take(n).collect()
}

/// Events with an "id" of "" given fresh ids, in order, through any nested scripts.
fn number(p: &Project, events: &mut Value) {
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

/// The card's script (the scene's init) and scene variables.
fn card_script(p: &Project, card: Card) -> (Value, Value) {
    let j = crate::model::project_json(p);
    let saves = j["levels"]["saved"] == true || j["variables"].as_object().is_some_and(|o| o.values().any(|v| v["saved"] == true));
    match card {
        Card::Room => (json!([]), json!({})),
        Card::Title => (
            json!([
                { "id": "", "type": "text.print", "text": title_text(&j), "row": 3 },
                { "id": "", "type": "input.attach", "button": "a", "script": [
                    { "id": "", "type": "level.next", "transition": "fade" } ] },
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
    }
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
    }
}
