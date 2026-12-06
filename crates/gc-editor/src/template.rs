//! New projects: one walled room with a doorway and the player in it, the smallest project
//! that builds and plays. The sprites are the example's hero (the player) and old man, so a
//! new actor doesn't look like the player.

use gc_studio::image::{Pens, encode_png};
use serde_json::json;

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
}
