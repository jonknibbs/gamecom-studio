//! Make it a prop and Make it an actor (phase 23, milestone 7) in the emulator: a scene's
//! actors (facing left, so mirrored; facing up with a palette remap) turned into props show
//! the same screen, pixel for pixel, with the actors' slots freed; turned back, the same
//! again. Screens go to the temp folder as `gcs-make-prop-*.png`.

use gc_editor::play::{BiosChoice, Console};
use gc_editor::project::Project;
use gc_editor::template::blank_project;
use gc_editor::{model, props};
use serde_json::{Value, json};

fn screen(p: &Project, name: &str) -> Vec<u8> {
    let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{name}: {:?}", f.errors));
    let mut c = Console::new(&BiosChoice::find(None), &b.rom).unwrap();
    while !c.launched() {
        c.launch_step();
    }
    for _ in 0..60 {
        c.frame();
    }
    let _ = std::fs::write(std::env::temp_dir().join(format!("gcs-make-prop-{name}.png")), c.screenshot());
    c.sys.framebuffer_rgba().to_vec()
}

fn actor(p: &Project, (x, y): (i64, i64), f: impl FnOnce(&mut Value)) -> (Project, String) {
    let (p, id) = model::add_actor(p, "sc_start", "sp_hero", x, y);
    let p = model::update_scene(&p, "sc_start", |s| f(&mut s["actors"][&id]));
    (p, id)
}

#[test]
fn actors_made_props_and_back_look_the_same() {
    let p = blank_project("T");
    let (p, left) = actor(&p, (40, 40), |a| a["direction"] = "left".into());
    let (p, up) = actor(&p, (60, 120), |a| {
        a["direction"] = "up".into();
        a["palette"] = json!({ "effect": "remap", "map": [0, 3, 1, 2] });
    });
    let (p, right) = actor(&p, (150, 50), |a| a["direction"] = "right".into());
    let actors = screen(&p, "actors");

    let (q, a) = props::from_actor(&p, "sc_start", &left).unwrap();
    let (q, b) = props::from_actor(&q, "sc_start", &up).unwrap();
    let (q, c) = props::from_actor(&q, "sc_start", &right).unwrap();
    let s = model::scene_by_id(&q, "sc_start").unwrap().scene;
    assert!(s["actors"].as_object().unwrap().is_empty(), "their slots freed");
    assert_eq!(props::animated_count(&q, &s), 0, "all three drawn into the background");
    assert!(actors == screen(&q, "props"), "the props show what the actors did");

    let (r, _) = props::to_actor(&q, "sc_start", &a).unwrap();
    let (r, _) = props::to_actor(&r, "sc_start", &b).unwrap();
    let (r, _) = props::to_actor(&r, "sc_start", &c).unwrap();
    assert!(actors == screen(&r, "back"), "actors again, as they were");
}
