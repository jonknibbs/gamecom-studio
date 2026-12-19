//! A two-room game made only with the editor's operations, as a new user would make it (New,
//! add a scene, a door in the doorway, someone who speaks), must build and play.

use gc_editor::model::{add_actor, add_scene, add_trigger, play_from, project_json, set_door, set_speech};
use gc_editor::play::{BiosChoice, Console};
use gc_editor::template::blank_project;

#[test]
fn a_two_room_game_made_in_the_editor_builds_and_plays() {
    let p = blank_project("Two rooms");
    let (p, garden) = add_scene(&p, "Garden");
    let (p, door) = add_trigger(&p, "sc_start", 196, 72, 4, 16); // the right wall's gap
    let p = set_door(&p, "sc_start", &door, Some((&garden, 30, 84)));
    let (p, npc) = add_actor(&p, &garden, "sp_hero", 70, 84);
    let p = set_speech(&p, &garden, &npc, "Welcome to the garden!");
    assert_eq!(project_json(&p)["start"]["scene"], "sc_start");
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    assert!(b.summary.contains("2 scenes"), "{}", b.summary);

    let bios = BiosChoice::find(None);
    let mut c = Console::new(&bios, &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    let x = |c: &Console| c.sys.peek(0xE102); // the player's hitbox x
    let hold = |c: &mut Console, buttons: u16, frames: u32| {
        c.sys.input_mut().buttons = buttons;
        for _ in 0..frames {
            c.frame();
        }
        c.sys.input_mut().buttons = 0;
        for _ in 0..4 {
            c.frame();
        }
    };
    // The player starts in line with the doorway (y 72-87); up a little first anyway.
    hold(&mut c, gc_core::button::UP, 6);
    c.sys.input_mut().buttons = gc_core::button::RIGHT;
    let mut through = false;
    for _ in 0..300 {
        let before = x(&c);
        c.frame();
        if x(&c) + 50 < before {
            through = true; // back at the arrival point
            break;
        }
    }
    assert!(through, "through the door");
    assert_eq!(x(&c), 25, "arrived at 30 (origin), hitbox 5 to the left");
    hold(&mut c, gc_core::button::RIGHT, 120); // on, into the NPC
    assert_eq!(c.sys.peek(b.label("text_open").unwrap()), 0, "no text yet");
    hold(&mut c, gc_core::button::A, 2);
    assert_ne!(c.sys.peek(b.label("text_open").unwrap()), 0, "the text box is open");
}

#[test]
fn play_from_here_starts_in_the_scene_being_edited() {
    let p = blank_project("Two rooms");
    let (p, garden) = add_scene(&p, "Garden");
    let (p, npc) = add_actor(&p, &garden, "sp_hero", 70, 84);
    let p = set_speech(&p, &garden, &npc, "Welcome to the garden!");
    let here = play_from(&p, &garden, 50, 84);
    assert_eq!(project_json(&p)["start"]["scene"], "sc_start", "the project keeps its start");
    let b = gc_studio::build(&here.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));

    let bios = BiosChoice::find(None);
    let mut c = Console::new(&bios, &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    assert_eq!(c.sys.peek(0xE102), 45, "origin 50, hitbox 5 to the left");
    // Only the garden has someone to talk to: walk right into them and press A.
    c.sys.input_mut().buttons = gc_core::button::RIGHT;
    for _ in 0..60 {
        c.frame();
    }
    c.sys.input_mut().buttons = gc_core::button::A;
    for _ in 0..2 {
        c.frame();
    }
    c.sys.input_mut().buttons = 0;
    for _ in 0..4 {
        c.frame();
    }
    assert_ne!(c.sys.peek(b.label("text_open").unwrap()), 0, "the garden's text box is open");
}

/// Walk right until the player is back at the far side (through a door), or give up.
fn walks_through(c: &mut Console) -> bool {
    c.sys.input_mut().buttons = gc_core::button::RIGHT;
    for _ in 0..300 {
        let before = c.sys.peek(0xE102);
        c.frame();
        if c.sys.peek(0xE102) + 50 < before {
            return true;
        }
    }
    false
}

#[test]
fn a_door_drawn_over_the_doorway_is_reached_walking_straight_in() {
    // What a new user draws: just the gap in the right wall. The scene editor reaches it one
    // cell into the room, so the player touches it at the face of the wall.
    let rect = gc_editor::scene::reach_in((193, 73, 7, 15));
    assert_eq!(rect, (184, 73, 16, 15));
    let p = blank_project("Door");
    let (p, shop) = add_scene(&p, "Shop");
    let (p, door) = add_trigger(&p, "sc_start", rect.0, rect.1, rect.2, rect.3);
    let p = set_door(&p, "sc_start", &door, Some((&shop, 30, 84)));
    let bios = BiosChoice::find(None);
    // From the new game's start, and from a start whose feet (y 84-89) overlap the wall below
    // the gap, where the player stops at the wall's face.
    for p in [p.clone(), play_from(&p, "sc_start", 100, 90)] {
        let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let mut c = Console::new(&bios, &b.rom).unwrap();
        while !c.launched() {
            c.launch_step();
        }
        assert!(walks_through(&mut c), "through the door");
    }
}

#[test]
fn doors_both_ways_arrive_beside_each_other_and_never_loop() {
    // A new room has its doorway on the left; doors drawn in both doorways, with the arrival
    // points the editor gives them. Holding Right goes through once and stays in the shop;
    // holding Left comes back once and stays in the start room.
    use gc_editor::model::default_arrival;
    use gc_editor::scene::reach_in;
    let p = blank_project("Doors");
    let (p, shop) = add_scene(&p, "Shop");
    let r = reach_in((193, 73, 7, 15));
    let (p, door) = add_trigger(&p, "sc_start", r.0, r.1, r.2, r.3);
    let (x, y) = default_arrival(&p, "sc_start", &door, &shop);
    let p = set_door(&p, "sc_start", &door, Some((&shop, x, y)));
    let r = reach_in((0, 73, 7, 15));
    let (p, back) = add_trigger(&p, &shop, r.0, r.1, r.2, r.3);
    let (bx, by) = default_arrival(&p, &shop, &back, "sc_start");
    let p = set_door(&p, &shop, &back, Some(("sc_start", bx, by)));
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));

    let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    let at = b.label("cur_scene").unwrap();
    let scene = |c: &Console| (c.sys.peek(at), c.sys.peek(at + 1)); // a word: the scene's
    let px = |c: &Console| c.sys.peek(0xE102) as i64 + 5; // the player's x (origin)
    let start = scene(&c);
    let hold = |c: &mut Console, button: u16, frames: u32| {
        let mut changes = 0;
        c.sys.input_mut().buttons = button;
        for _ in 0..frames {
            let s = scene(c);
            c.frame();
            changes += (scene(c) != s) as u32;
        }
        c.sys.input_mut().buttons = 0;
        c.frame();
        changes
    };
    assert_eq!(hold(&mut c, gc_core::button::RIGHT, 300), 1, "through the door once");
    assert_ne!(scene(&c), start, "in the shop");
    assert!(px(&c) > x, "walked on from the arrival point, away from the door back");
    assert_eq!(hold(&mut c, gc_core::button::LEFT, 400), 1, "back through the shop's door once");
    assert_eq!(scene(&c), start, "in the start room");
    assert!(px(&c) < bx, "walked on from the arrival point, away from the door");
}
