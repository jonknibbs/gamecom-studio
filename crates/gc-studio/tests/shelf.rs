//! The shelf (phase 23, milestone 3a; docs/studio.md, The shelf): assets whose files are in
//! the project but not in the game. The build drops them before anything else, so they are
//! neither checked nor built, and a reference to one is an error that says it is shelved.

mod common;

use common::{compiled, errors_of, project};
use gc_studio::MemFiles;

const SONG: &str = r#"{ "format": "gcs-music", "version": 1, "id": "mu_tune", "name": "Tune", "ticksPerRow": 6,
  "instruments": { "lead": { "wave": [-8, -8, -8, -8, -8, -8, -8, -8, -8, -8, -8, -8, -8, -8, -8, -8,
    7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7], "volume": [20] } },
  "channels": [["A4 lead", "C5", "E5", "-"]] }"#;

const SCRIPT: &str = r#"{ "format": "gcs-script", "version": 1, "id": "s_hello", "name": "hello",
  "script": [{ "id": "e_h1", "type": "var.set", "var": "v_a", "value": 1 }] }"#;

/// The one-scene project with a song, a script, and `shelf` holding `shelf`.
fn game(init: &str, shelf: &[&str]) -> MemFiles {
    let mut f = project(init);
    f.0.insert("music/tune.json".into(), SONG.as_bytes().to_vec());
    f.0.insert("scripts/hello.json".into(), SCRIPT.as_bytes().to_vec());
    let list = shelf.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ");
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap();
    let p = p.replacen(r#""player":"#, &format!(r#""shelf": [{list}], "player":"#), 1);
    f.0.insert("project.json".into(), p.into_bytes());
    f
}

#[test]
fn a_shelved_song_and_script_are_not_built() {
    let all = compiled(&game("", &[]));
    assert!(all.label("g_mu_mu_tune").is_some(), "the song is built while it's in the game");
    assert!(all.sym.contains("s_hello"), "the script is compiled while it's in the game");
    let shelved = compiled(&game("", &["mu_tune", "s_hello"]));
    assert!(shelved.label("g_mu_mu_tune").is_none(), "a shelved song isn't built");
    assert!(!shelved.sym.contains("s_hello"), "a shelved script isn't compiled");
}

#[test]
fn a_shelved_file_is_not_checked() {
    let mut f = game("", &["sp_broken"]);
    // Its picture is missing and its frame is nonsense: nothing reads it while it's shelved.
    f.0.insert(
        "sprites/broken.json".into(),
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_broken", "name": "Broken", "source": "sprites/missing.png",
              "animations": { "idle": { "facings": { "all": [ { "rect": { "x": 0, "y": 0, "w": 999, "h": 1 } } ] } } } }"#
            .to_vec(),
    );
    assert_eq!(errors_of(&f), "");
    let p = String::from_utf8(f.0["project.json"].clone()).unwrap().replace(r#""sp_broken""#, "");
    f.0.insert("project.json".into(), p.into_bytes());
    assert_ne!(errors_of(&f), "", "the same file is checked once it's in the game");
}

#[test]
fn using_a_shelved_asset_says_it_is_on_the_shelf() {
    let play = r#"{ "id": "e1", "type": "sound.music", "music": "mu_tune" }"#;
    let e = errors_of(&game(play, &["mu_tune"]));
    assert!(e.contains(r#""mu_tune" is on the shelf"#), "{e}");
    let call = r#"{ "id": "e1", "type": "control.call", "script": "s_hello" }"#;
    let e = errors_of(&game(call, &["s_hello"]));
    assert!(e.contains(r#""s_hello" is on the shelf"#), "{e}");
    // The player's sprite and the background, named by project.json and the scene.
    let e = errors_of(&game("", &["sp_box"]));
    assert!(e.contains(r#""sp_box" is on the shelf"#), "{e}");
    let e = errors_of(&game("", &["bg_plain"]));
    assert!(e.contains(r#""bg_plain" is on the shelf"#), "{e}");
    // A missing id that isn't shelved is still missing.
    let e = errors_of(&game(r#"{ "id": "e1", "type": "sound.music", "music": "mu_nothing" }"#, &["mu_tune"]));
    assert!(!e.contains("on the shelf"), "{e}");
}
