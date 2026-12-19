//! New game's starters (phase 23, milestone 4): a game that begins from the studio's library
//! instead of one bare room. Each brings a scene template (its background and walls), a player
//! sprite set in Game settings, and the kits' enemy and collectable, so the game plays at
//! once; the rest of the library that suits the kind of game goes on the shelf, ready to add.
//! One room (`template::blank_project`) stays the first choice.

use serde_json::{Value, json};

use crate::library;
use crate::model;
use crate::project::Project;
use crate::template;

/// What New game starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starter {
    /// One walled room and the player: `template::blank_project`.
    Room,
    TopDown,
    Platformer,
    Shmup,
    PointClick,
}

/// The starters New game offers, in order: each one's name and what it brings.
pub const STARTERS: [(Starter, &str, &str); 5] = [
    (Starter::Room, "One room", "A walled room with a doorway and the player: the smallest game, to build up yourself."),
    (Starter::TopDown, "Top-down", "A grass field seen from above: a hero with a sword (B), a slime to fight and a coin to collect."),
    (Starter::Platformer, "Platformer", "A cave to run and jump through (A jumps): a hero, a slime to stomp on and a coin up on a ledge."),
    (Starter::Shmup, "Shmup", "A scrolling starfield: a ship that fires with A, a raider to shoot and a coin to collect."),
    (Starter::PointClick, "Point-and-click", "A room with no player, played with the stylus: a villager to tap and talk to, and a key to pick up."),
];

/// The library's tag for the kind of game: what goes on the shelf.
fn tag(s: Starter) -> &'static str {
    match s {
        Starter::Room => "",
        Starter::Platformer => "platformer",
        Starter::Shmup => "shmup",
        Starter::TopDown | Starter::PointClick => "top-down",
    }
}

/// A new game called `name`, begun from `starter`.
pub fn new_game(name: &str, starter: Starter) -> Project {
    let room = template::blank_project(name);
    if starter == Starter::Room {
        return room;
    }
    // The room's project.json and icon, without its room and sprites.
    let mut p = Project::new(name);
    for f in ["project.json", "icon.png"] {
        p = p.with_file(f, room.files.get(f).map(|b| b.to_vec()));
    }
    let p = match starter {
        Starter::TopDown => top_down(&p),
        Starter::Platformer => platformer(&p),
        Starter::Shmup => shmup(&p),
        Starter::PointClick => point_click(&p),
        Starter::Room => unreachable!(),
    };
    shelve_the_rest(&p, tag(starter))
}

fn add(p: &Project, key: &str) -> (Project, String) {
    library::add(p, key).unwrap_or_else(|e| panic!("the library's {key}: {e}"))
}

/// The library's scene `key` added and made the start, the player (the library's sprite
/// `hero`) at x, y facing `direction`.
fn start_in(p: &Project, key: &str, hero: &str, (x, y): (i64, i64), direction: &str) -> (Project, String) {
    let (q, scene) = add(p, key);
    let (q, sprite) = add(&q, hero);
    let q = model::update_project_json(&q, |j| {
        j["start"] = json!({ "scene": scene, "x": x, "y": y, "direction": direction });
        j["player"]["sprite"] = sprite.into();
    });
    (q, scene)
}

/// The grass field: the hero, a sword on B, a slime and a coin.
fn top_down(p: &Project) -> Project {
    let (q, sc) = start_in(p, "scenes/grass_field", "sprites/characters/hero", (100, 128), "down");
    let q = template::add_sword(&q, &sc);
    let q = template::add_enemy(&q, &sc, 40, 88);
    template::add_coin(&q, &sc, 160, 100)
}

/// The cave: the platformer hero (jumps with A), a slime to stomp on a ledge, a coin above.
fn platformer(p: &Project) -> Project {
    let (q, sc) = start_in(p, "scenes/cave", "sprites/characters/hero__platformer", (20, 88), "right");
    let q = model::update_project_json(&q, |j| {
        j["player"]["speed"] = json!(1.25);
        j["player"]["platform"] = json!({ "jumpHeight": 30, "gravity": 0.25, "maxFall": 4 });
    });
    let (q, slime) = template::add_enemy_of(&q, &sc, 168, 104, "sprites/enemies/slime");
    let q = model::update_scene(&q, &sc, |s| s["actors"][&slime]["stompable"] = true.into());
    template::add_coin(&q, &sc, 56, 50)
}

/// The starfield: the ship, firing lasers up with A; a raider zigzagging down; a coin.
fn shmup(p: &Project) -> Project {
    let (q, sc) = start_in(p, "scenes/starfield", "sprites/characters/ship", (100, 296), "up");
    let (q, laser) = add(&q, "sprites/effects/laser");
    let q = model::update_project_json(&q, |j| {
        j["player"]["speed"] = json!(1.5);
        j["player"]["shot"] = json!({ "sprite": laser, "speed": 3, "direction": "up", "cooldown": 10 });
    });
    let (q, raider) = template::add_enemy_of(&q, &sc, 100, 200, "sprites/enemies/raider");
    let q = model::update_scene(&q, &sc, |s| {
        let a = &mut s["actors"][&raider];
        a["direction"] = "down".into();
        a["solid"] = false.into();
        a["movement"] = json!({ "type": "zigzag", "speed": 0.5, "width": 32 });
    });
    let q = template::add_coin(&q, &sc, 60, 250);
    light_ink(&q)
}

/// Every printed line in light ink, to show on a dark picture (the starfield).
fn light_ink(p: &Project) -> Project {
    fn walk(v: &mut Value) {
        match v {
            Value::Object(o) => {
                if o.get("type").and_then(Value::as_str) == Some("text.print") {
                    o.insert("ink".into(), "light".into());
                }
                o.values_mut().for_each(walk);
            }
            Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    let mut q = p.clone();
    let files = model::scenes(p).into_iter().map(|s| (s.path, s.scene)).chain(model::custom_scripts(p).into_iter().map(|s| (s.path, s.value)));
    for (path, mut v) in files {
        walk(&mut v);
        q = q.with_json(&path, &v);
    }
    q
}

/// The house, as a point-and-click scene: a villager who talks when tapped, and a key that a
/// tap picks up (counted in `keys`). It has no player, but the game keeps the hero as its
/// player's sprite, for scenes that do.
fn point_click(p: &Project) -> Project {
    let (q, sc) = start_in(p, "scenes/house_inside", "sprites/characters/hero", (100, 80), "down");
    let q = model::update_scene(&q, &sc, |s| s["type"] = "pointclick".into());
    let (q, villager) = add(&q, "sprites/characters/villager");
    let (q, who) = model::add_actor(&q, &sc, &villager, 152, 104);
    let (q, key) = add(&q, "sprites/collectables/key");
    let (q, thing) = model::add_actor(&q, &sc, &key, 56, 128);
    let (q, keys, print) = template::keys_kit(&q, &sc);
    // A touch region over each (its cells from the sprite's 16x16 above its feet).
    let over = |q: &Project, x: i64, y: i64| model::add_touch_region(q, &sc, model::touch_cell(x - 8, y - 16), model::touch_cell(x + 7, y - 1));
    let (q, t_who) = over(&q, 152, 104);
    let (q, t_key) = over(&q, 56, 128);
    let mut talk = json!([{ "id": "", "type": "text.show", "pages": ["Hello! Tap things to\nlook at them.", "I dropped a key\nsomewhere in here."] }]);
    template::number(&q, &mut talk);
    let q = model::update_scene(&q, &sc, |s| {
        s["actors"][&who]["name"] = "Villager".into();
        s["touchRegions"][&t_who]["name"] = "Villager".into();
        s["touchRegions"][&t_who]["scripts"] = json!({ "tap": talk });
    });
    let mut take = json!([{ "id": "", "type": "control.if", "condition": { "actor": thing, "prop": "visible" },
        "then": [
            { "id": "", "type": "actor.hide", "actor": thing },
            { "id": "", "type": "var.add", "var": keys, "value": 1 },
            print,
            { "id": "", "type": "text.show", "pages": ["You found a key!"] } ] }]);
    template::number(&q, &mut take);
    model::update_scene(&q, &sc, |s| {
        s["actors"][&thing]["name"] = "Key".into();
        s["actors"][&thing]["solid"] = false.into();
        s["touchRegions"][&t_key]["name"] = "Key".into();
        s["touchRegions"][&t_key]["scripts"] = json!({ "tap": take });
    })
}

/// The studio library's characters, enemies, collectables and scene templates tagged `tag`
/// that the game hasn't got, onto the shelf.
fn shelve_the_rest(p: &Project, tag: &str) -> Project {
    let mut q = p.clone();
    for a in library::assets() {
        let wanted = matches!((a.kind.as_str(), a.category.as_deref()), ("sprite", Some("character" | "enemy" | "collectable")) | ("scene", _));
        if a.mine || !wanted || !a.tags.iter().any(|t| t == tag) || library::has_copy(&q, &a.id) || named_in(&q, &a.name) {
            continue;
        }
        q = library::add_to_shelf(&q, &a.id).unwrap_or_else(|e| panic!("the library's {}: {e}", a.id)).0;
    }
    q
}

/// Whether the game has a sprite named `name` (a kit's copy of the same art).
fn named_in(p: &Project, name: &str) -> bool {
    model::sprites(p).iter().any(|s| s["name"] == name)
}

/// The game's player sprite's name, for saying what a starter brought.
pub fn player_name(p: &Project) -> Option<String> {
    let id = model::project_json(p)["player"]["sprite"].as_str()?.to_owned();
    model::sprites(p).into_iter().find(|s| s["id"] == id.as_str()).and_then(|s: Value| s["name"].as_str().map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(p: &Project) -> gc_studio::Build {
        gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors))
    }

    #[test]
    fn every_starter_builds() {
        for (s, name, _) in STARTERS {
            let p = new_game(name, s);
            let b = build(&p);
            assert!(b.summary.contains("scene"), "{name}: {}", b.summary);
        }
    }

    #[test]
    fn one_room_is_the_blank_project() {
        assert_eq!(new_game("G", Starter::Room).files, template::blank_project("G").files);
    }

    #[test]
    fn a_starter_brings_its_kind_of_game() {
        let p = new_game("G", Starter::Platformer);
        let j = model::project_json(&p);
        let start = model::scene_by_id(&p, j["start"]["scene"].as_str().unwrap()).unwrap();
        assert_eq!(start.scene["type"], "platformer");
        assert_eq!(player_name(&p).as_deref(), Some("Hero (platformer)"));
        assert!(j["player"]["platform"].is_object());
        let actors: Vec<&str> = start.scene["actors"].as_object().unwrap().values().map(|a| a["name"].as_str().unwrap()).collect();
        assert!(actors.contains(&"Enemy"), "{actors:?}");
        assert_eq!(crate::collectables::count_line(&p, &start.scene).as_deref(), Some("1 Coin"));
        assert!(start.scene.to_string().contains("\"stompable\":true"));

        let p = new_game("G", Starter::Shmup);
        assert_eq!(player_name(&p).as_deref(), Some("Ship"));
        assert!(model::project_json(&p)["player"]["shot"]["sprite"].is_string());
        let all: String = model::scenes(&p).iter().map(|s| s.scene.to_string()).collect();
        assert!(all.contains("text.print") && !all.contains("\"dark\""), "light ink on the stars");

        let p = new_game("G", Starter::PointClick);
        let j = model::project_json(&p);
        let start = model::scene_by_id(&p, j["start"]["scene"].as_str().unwrap()).unwrap();
        assert_eq!(start.scene["type"], "pointclick");
        assert_eq!(start.scene["touchRegions"].as_object().unwrap().len(), 2);
    }

    #[test]
    fn the_rest_of_its_kind_is_on_the_shelf() {
        let p = new_game("G", Starter::TopDown);
        let shelf = crate::shelf::list(&p);
        let names: Vec<String> = crate::shelf::items(&p).into_iter().filter(|i| shelf.contains(&i.id)).map(|i| i.name).collect();
        for n in ["Old man", "Bat", "Gem", "Village", "Dungeon room"] {
            assert!(names.iter().any(|x| x == n), "{n} not on the shelf: {names:?}");
        }
        for n in ["Raider", "Ship", "Cave", "Hero", "Slime", "Coin", "Grass field"] {
            assert!(!names.iter().any(|x| x == n), "{n} on the shelf: {names:?}");
        }
        // In the game: the start, its background, the player, the kits' sprites.
        let game: Vec<String> = crate::shelf::items(&p).into_iter().filter(|i| !shelf.contains(&i.id)).map(|i| i.name).collect();
        for n in ["Grass field", "Hero", "Slime", "Coin", "Slash"] {
            assert!(game.iter().any(|x| x == n), "{n} not in the game: {game:?}");
        }
    }
}
