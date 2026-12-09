//! Animations scripts play (once, hold, `then`, release), frame events (a sound effect, a
//! signal, a palette flash), waiting for an animation or a signal, palette effects and the
//! animation-end script. Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

const ACTORS: u16 = 0xE100;
const EXT: u16 = 0x800;
const A_ANIM: u16 = 14;
const A_LOCKED: u16 = EXT;
const A_END: u16 = EXT + 1;
const A_PAL: u16 = EXT + 3;
const A_FLASH: u16 = EXT + 4;

/// Four 8x8 frames side by side: A all pen 2, B all pen 3, C pen 1 over pen 2, D all pen 1.
fn sheet() -> Pens {
    let mut p = Pens { w: 32, h: 8, px: vec![0; 32 * 8] };
    for y in 0..8 {
        for x in 0..32 {
            p.px[y * 32 + x] = match x / 8 {
                0 => 2,
                1 => 3,
                2 if y < 4 => 1,
                2 => 2,
                _ => 1,
            };
        }
    }
    p
}

fn frame(i: usize, ticks: u32, events: &str) -> String {
    format!(r#"{{ "rect": {{ "x": {}, "y": 0, "w": 8, "h": 8 }}, "origin": {{ "x": 4, "y": 8 }}, "duration": {ticks}, "events": [{events}] }}"#, 8 * i)
}

fn project(npc_init: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        br#"{ "format": "gcs-project", "version": 1, "cart": { "name": "ANIM", "programId": "0000" },
  "start": { "scene": "sc_main", "x": 100, "y": 100 }, "player": { "sprite": "sp_hero", "speed": 1 },
  "variables": {
    "v_swing": { "name": "swing", "kind": "number" },
    "v_posed": { "name": "posed", "kind": "number" },
    "v_rel": { "name": "rel", "kind": "number" },
    "v_done": { "name": "done", "kind": "number" },
    "v_ends": { "name": "ends", "kind": "number" }
  } }"#,
    );
    put(
        "scenes/main.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_main", "name": "Main", "type": "topdown",
  "background": "bg_plain",
  "actors": {{
    "a_npc": {{ "name": "NPC", "sprite": "sp_hero", "x": 40, "y": 40, "solid": false,
      "scripts": {{ "init": {npc_init},
        "animationEnd": [ {{ "id": "ae1", "type": "var.add", "var": "v_ends", "value": 1 }} ] }} }},
    "a_ghost": {{ "name": "Ghost", "sprite": "sp_hero", "x": 160, "y": 40, "solid": false,
      "palette": {{ "effect": "silhouette", "pen": 2 }} }}
  }} }}"#
        )
        .as_bytes(),
    );
    put(
        "sounds/blip.json",
        br#"{ "format": "gcs-sound", "version": 1, "id": "sf_blip", "name": "Blip", "channel": 0, "ticksPerRow": 30,
  "instruments": { "blip": { "wave": [7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8,-8], "volume": [28] } },
  "rows": ["C5 blip", "-"] }"#,
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/hero.png", &encode_png(&sheet(), true));
    let sprite = format!(
        r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_hero", "name": "Hero", "source": "sprites/hero.png",
  "hitbox": {{ "x": -4, "y": -4, "w": 8, "h": 4 }},
  "animations": {{
    "idle": {{ "facings": {{ "all": [{}] }} }},
    "attack": {{ "loop": "once", "then": "pose", "facings": {{ "all": [{}, {}] }} }},
    "pose": {{ "loop": "hold", "facings": {{ "all": [{}] }} }}
  }} }}"#,
        frame(3, 255, ""),
        frame(0, 6, r#"{ "type": "signal", "name": "swing" }, { "type": "sound", "sound": "sf_blip" }"#),
        frame(1, 6, r#"{ "type": "palette", "effect": { "effect": "flash", "pen": 1, "ticks": 3 } }"#),
        frame(2, 4, r#"{ "type": "signal", "name": "posed" }"#),
    );
    put("sprites/hero.json", sprite.as_bytes());
    f
}

const SCRIPT: &str = r#"[
  { "id": "n1", "type": "control.wait", "ticks": 20 },
  { "id": "n2", "type": "actor.set_animation", "actor": "$self", "animation": "attack" },
  { "id": "n3", "type": "actor.wait_signal", "actor": "$self", "signal": "swing" },
  { "id": "n4", "type": "var.set", "var": "v_swing", "value": { "engine": "tick" } },
  { "id": "n5", "type": "actor.wait_signal", "actor": "$self", "signal": "posed" },
  { "id": "n6", "type": "var.set", "var": "v_posed", "value": { "engine": "tick" } },
  { "id": "n7", "type": "control.wait", "ticks": 30 },
  { "id": "n8", "type": "actor.release_animation", "actor": "$self" },
  { "id": "n9", "type": "var.set", "var": "v_rel", "value": { "engine": "tick" } },
  { "id": "n10", "type": "actor.set_animation", "actor": "a_npc", "animation": "attack", "wait": true },
  { "id": "n11", "type": "var.set", "var": "v_done", "value": { "engine": "tick" } },
  { "id": "n12", "type": "actor.set_palette", "actor": "$self", "effect": { "effect": "remap", "map": [0, 3, 2, 1] } }
]"#;

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

struct Run {
    sys: gc_core::System,
    map: Value,
}

impl Run {
    /// Power on and start the game (common::launch); stop as the game starts.
    fn start(b: &Build) -> Run {
        let sys = common::launch(&b.rom, |_| {});
        let mut run = Run { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        // Until the game is running: the player is active.
        for _ in 0..1000 {
            if run.sys.peek(ACTORS) & 1 == 1 {
                return run;
            }
            run.sys.run_frame();
        }
        panic!("the game didn't start");
    }

    fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn npc(&self, field: u16) -> u8 {
        self.sys.peek(ACTORS + 32 + field)
    }

    /// A word field of the NPC (high byte first).
    fn npc_word(&self, field: u16) -> u16 {
        u16::from_be_bytes([self.npc(field), self.npc(field + 1)])
    }

    /// The pen on screen at (x, y).
    fn pen(&self, x: usize, y: usize) -> u8 {
        let pal = gc_core::system::lcd_palette(self.sys.peek(gc_core::regs::LCDC));
        let px = self.sys.framebuffer()[y * 200 + x];
        (0..4).find(|&p| pal[p as usize] == px).expect("an LCD shade")
    }
}

#[test]
fn scripts_play_animations_with_frame_events() {
    let b = compiled(&project(SCRIPT));
    let mut run = Run::start(&b);
    // The NPC's frame is 8x8 with its origin at the bottom middle: (36, 32)-(43, 39).
    let (nx, ny) = (40, 36);
    assert_eq!(run.pen(nx, ny), 1, "standing: frame D");
    assert_eq!(run.pen(160, ny), 2, "the ghost starts as a silhouette in pen 2");
    assert_eq!(run.sys.peek(0x40) & 1, 0, "silent");

    // Frame by frame until the script has played everything.
    let mut seen_attack_a = false;
    let mut flash_frames = 0;
    let mut b_after_flash = false;
    let mut held = false;
    let mut sound = false;
    for _ in 0..400 {
        run.sys.run_frame();
        let anim = run.npc(A_ANIM);
        let pen = run.pen(nx, ny);
        if run.sys.peek(0x40) & 1 != 0 {
            sound = true;
        }
        if anim >= 2 && pen == 2 && run.var("v_posed") == 0 {
            seen_attack_a = true;
        }
        if run.npc(A_FLASH) > 0 {
            flash_frames += 1;
            assert!(pen == 1 || pen == 2, "frame B flashes in pen 1 (pen {pen})");
        } else if flash_frames > 0 && pen == 3 {
            b_after_flash = true;
        }
        if run.var("v_posed") != 0 && run.var("v_rel") == 0 && run.npc(A_END) == 1 {
            held = true;
            assert_eq!(run.pen(nx, ny - 3), 1, "pose holds frame C: pen 1 on top");
            assert_eq!(run.pen(nx, ny + 2), 2, "and pen 2 below");
        }
        if run.var("v_done") != 0 {
            break;
        }
    }
    assert!(seen_attack_a, "the attack shows frame A");
    assert!(sound, "frame A plays the sound effect on channel 0");
    assert!((5..=7).contains(&flash_frames), "frame B flashes for 3 ticks, in each attack ({flash_frames} frames)");
    assert!(b_after_flash, "then frame B shows in its own pen 3");
    assert!(held, "pose is a hold animation: it stays on its frame");

    let (swing, posed, rel, done) = (run.var("v_swing"), run.var("v_posed"), run.var("v_rel"), run.var("v_done"));
    assert!(swing > 0, "the signal on the first frame is caught in the same tick");
    assert_eq!(posed - swing, 12, "attack's two 6-tick frames, then pose sends its signal");
    assert_eq!(done - rel, 12, "waiting for a once animation lasts until it goes on to the next");
    // attack ends (it goes on to pose) and pose ends (it holds): twice, then twice more.
    assert_eq!(run.var("v_ends"), 3, "the animation-end script runs as each once or hold animation ends");

    for _ in 0..30 {
        run.sys.run_frame();
    }
    assert_eq!(run.var("v_ends"), 4, "the second pose ends too");
    assert_eq!(run.npc(A_LOCKED), 1, "pose holds until released");
    assert_eq!(run.npc(A_PAL), 0b0110_1100, "remap [0, 3, 2, 1]");
    assert_eq!(run.pen(nx, ny - 3), 3, "pose's pen 1 drawn as pen 3");
    assert_eq!(run.pen(nx, ny + 2), 2, "pen 2 stays");
}

#[test]
fn releasing_goes_back_to_idle() {
    let b = compiled(&project(
        r#"[
      { "id": "n1", "type": "actor.set_animation", "actor": "$self", "animation": "pose" },
      { "id": "n2", "type": "control.wait", "ticks": 30 },
      { "id": "n3", "type": "actor.release_animation", "actor": "$self" },
      { "id": "n4", "type": "var.set", "var": "v_rel", "value": 1 }
    ]"#,
    ));
    let mut run = Run::start(&b);
    for _ in 0..20 {
        run.sys.run_frame();
    }
    assert_eq!((run.npc(A_LOCKED), run.npc(A_END)), (1, 1), "pose held");
    for _ in 0..30 {
        run.sys.run_frame();
    }
    assert_eq!(run.var("v_rel"), 1);
    assert_eq!((run.npc(A_ANIM), run.npc(A_LOCKED), run.npc(A_END)), (0, 0, 0), "back to idle");
    assert_eq!(run.pen(40, 36), 1, "frame D again");
}

fn errors_of(files: &MemFiles) -> String {
    match build(files) {
        Ok(_) => String::new(),
        Err(f) => f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"),
    }
}

#[test]
fn animation_mistakes_are_errors() {
    let e = errors_of(&project(
        r#"[{ "id": "x1", "type": "actor.set_animation", "actor": "$self", "animation": "dance" }]"#,
    ));
    assert!(e.contains("sprite \"sp_hero\" has no animation \"dance\""), "{e}");
    let e = errors_of(&project(r#"[{ "id": "x1", "type": "actor.wait_signal", "actor": "$self", "signal": "boom" }]"#));
    assert!(e.contains("no animation frame sends the signal \"boom\""), "{e}");
    let mut f = project("[]");
    let s = String::from_utf8(f.0["sprites/hero.json"].clone()).unwrap().replace("\"sf_blip\"", "\"sf_none\"");
    f.0.insert("sprites/hero.json".into(), s.into_bytes());
    let e = errors_of(&f);
    assert!(e.contains("\"sf_none\", which is not a sound effect"), "{e}");
    let mut f = project("[]");
    let s = String::from_utf8(f.0["sprites/hero.json"].clone()).unwrap().replace(r#""loop": "hold""#, r#""loop": "hold", "then": "idle""#);
    f.0.insert("sprites/hero.json".into(), s.into_bytes());
    let e = errors_of(&f);
    assert!(e.contains("only a once animation goes on to another"), "{e}");
}

/// Each sprite record's entries (gc-studio's generated source): their animation numbers.
fn sprite_entries(b: &Build) -> Vec<Vec<u8>> {
    let lines: Vec<&str> = b.source.lines().collect();
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        let Some(rest) = l.strip_prefix("g_spr_").and_then(|r| r.split_once(": .db ")).map(|(_, r)| r) else {
            continue;
        };
        let n: usize = rest.rsplit(", ").next().unwrap().trim().parse().unwrap();
        // Then per entry: `.db number`, `.dw` four pointers.
        out.push((0..n).map(|e| lines[i + 1 + 2 * e].trim().strip_prefix(".db ").unwrap().parse().unwrap()).collect());
    }
    out
}

#[test]
fn a_sprite_stores_only_the_animations_it_has() {
    // A rock with only idle, in a game whose scripts play attack and pose (numbered 2, 3).
    let mut f = project(SCRIPT);
    let scene = String::from_utf8(f.0["scenes/main.json"].clone()).unwrap().replace(
        r#""a_ghost":"#,
        r#""a_rock": { "name": "Rock", "sprite": "sp_rock", "x": 100, "y": 40, "solid": false },
    "a_ghost":"#,
    );
    f.0.insert("scenes/main.json".into(), scene.into_bytes());
    f.0.insert(
        "sprites/rock.json".into(),
        format!(
            r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_rock", "name": "Rock", "source": "sprites/hero.png",
  "hitbox": {{ "x": -4, "y": -4, "w": 8, "h": 4 }}, "animations": {{ "idle": {{ "facings": {{ "all": [{}] }} }} }} }}"#,
            frame(1, 255, "")
        )
        .into_bytes(),
    );
    let b = compiled(&f);
    // The hero (the player's and the NPC's) has no walk animation: it walks with idle, which
    // the engine plays for a number the sprite has no entry for.
    assert_eq!(sprite_entries(&b), [vec![0, 2, 3], vec![0]], "{}", b.source);
}

#[test]
fn an_animation_the_sprite_lacks_plays_its_standing_one() {
    // The hero has no walk animation: walking, the NPC shows its standing frame.
    let b = compiled(&project(r#"[{ "id": "m1", "type": "actor.move_by", "actor": "$self", "dx": 60, "dy": 0 }]"#));
    let a_frame = b.constant("A_FRAME").unwrap() as u16;
    let mut run = Run::start(&b);
    let standing = run.npc_word(a_frame);
    let mut walked = 0;
    for _ in 0..60 {
        run.sys.run_frame();
        if run.npc(A_ANIM) == 1 {
            walked += 1;
            assert_eq!(run.npc_word(a_frame), standing, "walking shows the standing frame");
        }
    }
    assert!(walked > 10, "the NPC walked ({walked} frames)");
}

#[test]
fn frames_past_256_are_shown_and_drawn() {
    // The NPC's sprite has 257 distinct frames, each a different size of frame D or a
    // different origin: one for idle, one for walk and 255 steps of pose (the most an
    // animation has). The pose (hold) ends on the only one that is all of frame D with its
    // origin at (3, 8), past frame 255: a byte would have taken it for another, a different
    // size or place. (The hero's frames have origin (4, 8).)
    let mut shapes = vec![];
    for w in 1..=8 {
        for h in 1..=8 {
            for ox in 0..=w {
                for oy in 0..=h {
                    if w < 8 || h < 8 || oy < 8 || ox > 4 {
                        shapes.push((w, h, ox, oy));
                    }
                }
            }
        }
    }
    let step = |(w, h, ox, oy): (i32, i32, i32, i32)| {
        format!(r#"{{ "rect": {{ "x": 24, "y": 0, "w": {w}, "h": {h} }}, "origin": {{ "x": {ox}, "y": {oy} }}, "duration": 1 }}"#)
    };
    let steps = |r: std::ops::Range<usize>| r.map(|i| step(shapes[i])).collect::<Vec<_>>().join(", ");
    // Its last step sends a signal: its frame events are past 3 + 3 x 255 bytes of the record.
    let last = step((8, 8, 3, 8)).replace(r#""duration": 1"#, r#""duration": 1, "events": [{ "type": "signal", "name": "posed" }]"#);
    let pose = format!("{}, {last}", steps(2..256));
    let sprite = format!(
        r#"{{ "format": "gcs-sprite", "version": 1, "id": "sp_far", "name": "Far", "source": "sprites/hero.png",
  "hitbox": {{ "x": -4, "y": -4, "w": 8, "h": 4 }},
  "animations": {{
    "idle": {{ "facings": {{ "all": [{}] }} }},
    "walk": {{ "facings": {{ "all": [{}] }} }},
    "pose": {{ "loop": "hold", "facings": {{ "all": [{pose}] }} }}
  }} }}"#,
        steps(0..1),
        steps(1..2),
    );
    let mut f = project(
        r#"[ { "id": "p1", "type": "actor.set_animation", "actor": "$self", "animation": "pose" },
  { "id": "p2", "type": "actor.wait_signal", "actor": "$self", "signal": "posed" },
  { "id": "p3", "type": "var.set", "var": "v_done", "value": 1 } ]"#,
    );
    let scene = String::from_utf8(f.0["scenes/main.json"].clone()).unwrap().replacen(r#""sprite": "sp_hero""#, r#""sprite": "sp_far""#, 1);
    f.0.insert("scenes/main.json".into(), scene.into_bytes());
    f.0.insert("sprites/far.json".into(), sprite.into_bytes());
    let b = compiled(&f);
    assert!(b.summary.contains("sprite frames"), "{}", b.summary);
    let a_frame = b.constant("A_FRAME").unwrap() as u16;
    let mut run = Run::start(&b);
    for _ in 0..300 {
        if run.var("v_done") == 1 {
            break;
        }
        run.sys.run_frame();
    }
    assert_eq!(run.var("v_done"), 1, "the pose played to its end and its last step sent its signal");
    run.sys.run_frame();
    run.sys.run_frame();
    let shown = run.npc_word(a_frame);
    assert!(shown > 255, "the held frame's index is past a byte ({shown})");
    // Drawn as the whole of frame D: 8x8 in pen 1, its origin (3, 8) at (40, 40).
    for (x, y) in [(37, 32), (44, 32), (37, 39), (44, 39), (40, 36)] {
        assert_eq!(run.pen(x, y), 1, "({x}, {y}) is in the frame");
    }
    for (x, y) in [(36, 36), (45, 36), (40, 31), (40, 40)] {
        assert_eq!(run.pen(x, y), 0, "({x}, {y}) is outside it");
    }
}

#[test]
fn an_animation_has_at_most_255_steps() {
    let steps = |n: usize| vec![frame(3, 1, ""); n].join(", ");
    let with = |n: usize, mode: &str| {
        let mut f = project("[]");
        let sprite = String::from_utf8(f.0["sprites/hero.json"].clone()).unwrap();
        let idle = format!(r#""idle": {{ "facings": {{ "all": [{}] }} }}"#, frame(3, 255, ""));
        assert!(sprite.contains(&idle));
        f.0.insert("sprites/hero.json".into(), sprite.replace(&idle, &format!(r#""idle": {{ "loop": "{mode}", "facings": {{ "all": [{}] }} }}"#, steps(n))).into_bytes());
        f
    };
    compiled(&with(255, "loop"));
    let e = errors_of(&with(256, "loop"));
    assert!(e.contains("more than 255 steps"), "{e}");
    // Ping-pong plays the middle frames again on the way back: 128 frames are 254 steps.
    compiled(&with(128, "pingpong"));
    let e = errors_of(&with(129, "pingpong"));
    assert!(e.contains("more than 255 steps") && e.contains("ping-pong"), "{e}");
}

/// The test project with the hero's sprite given `n` more animations, `z000` on, each a step of
/// frame A, B or C with its own length (so none is stored once for two), and the NPC's init
/// script playing them all in order, then setting `v_done`.
fn with_named(n: usize) -> MemFiles {
    let plays: Vec<String> = (0..n)
        .map(|k| format!(r#"{{ "id": "p{k}", "type": "actor.set_animation", "actor": "$self", "animation": "z{k:03}" }}"#))
        .collect();
    let done = r#"{ "id": "pd", "type": "var.set", "var": "v_done", "value": 1 }"#;
    let mut f = project(&format!("[{}, {done}]", plays.join(", ")));
    let sprite = String::from_utf8(f.0["sprites/hero.json"].clone()).unwrap();
    let anims: Vec<String> = (0..n)
        .map(|k| format!(r#""z{k:03}": {{ "loop": "hold", "facings": {{ "all": [{}] }} }}"#, frame(k % 3, (k + 1) as u32, "")))
        .collect();
    let sprite = sprite.replacen(r#""animations": {"#, &format!(r#""animations": {{ {},"#, anims.join(", ")), 1);
    f.0.insert("sprites/hero.json".into(), sprite.into_bytes());
    f
}

#[test]
fn scripts_play_up_to_253_named_animations() {
    let b = compiled(&with_named(253)); // (attack and pose: no script here plays them)
    let mut run = Run::start(&b);
    for _ in 0..600 {
        if run.var("v_done") == 1 {
            break;
        }
        run.sys.run_frame();
    }
    assert_eq!(run.var("v_done"), 1, "the script played them all");
    run.sys.run_frame();
    run.sys.run_frame();
    // Names are numbered in order from 2: z000 to z252, the last played, which is 254 and
    // shows frame A (252 % 3 = 0), all pen 2.
    assert_eq!(run.npc(A_ANIM), 254, "the last animation's number");
    assert_eq!(run.pen(40, 36), 2, "z252 shows frame A");
    let e = errors_of(&with_named(254));
    assert!(e.contains("254 different animations") && e.contains("room for 253"), "{e}");
}
