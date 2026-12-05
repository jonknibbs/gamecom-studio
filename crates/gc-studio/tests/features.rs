//! The compiler's features, built from projects in memory and run in the emulator under the
//! real BIOS (skipped when the BIOS isn't there), plus the errors it reports.

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

const ACTORS: u16 = 0xE100;

fn solid(w: usize, h: usize, pen: u8) -> Pens {
    Pens { w, h, px: vec![pen; w * h] }
}

/// A sheet of 8x8 frames side by side, frame n filled with pen 1 + n % 3 and a dot at
/// row n (so every frame differs).
fn sheet(n: usize) -> Pens {
    let mut p = Pens::new(8 * n, 8);
    for f in 0..n {
        for y in 0..8 {
            for x in 0..8 {
                p.px[y * p.w + 8 * f + x] = if y == f % 8 && x == 0 { 3 } else { 1 + (f % 3) as u8 };
            }
        }
    }
    p
}

fn frame(i: usize, ticks: u32) -> String {
    format!(r#"{{ "rect": {{ "x": {}, "y": 0, "w": 8, "h": 8 }}, "origin": {{ "x": 4, "y": 8 }}, "duration": {ticks} }}"#, 8 * i)
}

const PROJECT: &str = r#"{
  "format": "gcs-project", "version": 1,
  "cart": { "name": "FEATURES", "programId": "7A01" },
  "start": { "scene": "sc_main", "x": 30, "y": 100, "direction": "right" },
  "player": { "sprite": "sp_box", "speed": 1.5 },
  "variables": {
    "g_sum": { "name": "sum", "kind": "number" },
    "g_loop": { "name": "loop", "kind": "number" },
    "g_pa": { "name": "pa", "kind": "number" },
    "g_w": { "name": "w", "kind": "number" },
    "g_expr": { "name": "expr", "kind": "number" },
    "g_and": { "name": "and_", "kind": "number" },
    "g_or": { "name": "or_", "kind": "number" },
    "g_min": { "name": "min_", "kind": "number" },
    "g_rnd": { "name": "rnd", "kind": "number" },
    "g_c": { "name": "c", "kind": "number" },
    "g_init": { "name": "init", "kind": "number", "initial": -300 },
    "g_hp": { "name": "hp", "kind": "number" },
    "g_npc_ticks": { "name": "npc_ticks", "kind": "number" },
    "g_after_text": { "name": "after_text", "kind": "number" },
    "g_choice": { "name": "choice", "kind": "number", "initial": 9 },
    "g_after_c": { "name": "after_c", "kind": "number" },
    "g_npcx": { "name": "npcx", "kind": "number" },
    "g_dir": { "name": "dir", "kind": "number" },
    "g_vis": { "name": "vis", "kind": "number", "initial": 7 },
    "g_enter": { "name": "enter", "kind": "number" },
    "g_leave": { "name": "leave", "kind": "number" },
    "g_done": { "name": "done", "kind": "number" },
    "f_t": { "name": "t", "kind": "flag", "initial": true },
    "f_s": { "name": "s", "kind": "flag" }
  },
  "constants": { "c_k": { "name": "K", "value": 100 } }
}"#;

const SUM: &str = r#"{
  "format": "gcs-script", "version": 1, "id": "scr_sum", "name": "Sum",
  "params": [{ "id": "p_a", "name": "a" }, { "id": "p_b", "name": "b" }],
  "script": [
    { "id": "s1", "type": "var.set", "var": "g_sum", "value": { "op": "+", "args": [{ "var": "p_a" }, { "var": "p_b" }] } },
    { "id": "s2", "type": "control.loop", "count": { "var": "p_b" }, "body": [
      { "id": "s3", "type": "var.add", "var": "g_loop", "value": 1 }
    ] },
    { "id": "s4", "type": "var.set", "var": "p_a", "value": { "op": "*", "args": [{ "var": "p_a" }, 10] } },
    { "id": "s5", "type": "var.set", "var": "g_pa", "value": { "var": "p_a" } }
  ]
}"#;

const SCENE: &str = r#"{
  "format": "gcs-scene", "version": 1, "id": "sc_main", "name": "Main", "type": "topdown",
  "background": "bg_plain",
  "variables": { "sv_count": { "name": "count", "initial": 7 } },
  "actors": {
    "a_npc": {
      "name": "NPC", "sprite": "sp_box", "x": 100, "y": 40, "solid": false,
      "variables": { "av_hp": { "name": "hp", "initial": 5 } },
      "scripts": {
        "init": [{ "id": "n1", "type": "var.set", "var": "g_hp", "value": { "op": "*", "args": [{ "var": "av_hp" }, 2] } }],
        "update": [{ "id": "n2", "type": "var.add", "var": "g_npc_ticks", "value": 1 }]
      }
    }
  },
  "triggers": {
    "t_zone": {
      "name": "Zone", "rect": { "x": 100, "y": 80, "w": 20, "h": 40 },
      "scripts": {
        "enter": [{ "id": "z1", "type": "var.add", "var": "g_enter", "value": 1 }],
        "leave": [{ "id": "z2", "type": "var.add", "var": "g_leave", "value": 1 }]
      }
    }
  },
  "animatedAreas": { "aa_torch": { "name": "Torch", "x": 20, "y": 20, "sprite": "sp_torch", "animation": "burn" } },
  "scripts": {
    "update": [{ "id": "u1", "type": "var.add", "var": "sv_count", "value": 1 }],
    "init": [
      { "id": "i1", "type": "control.call", "script": "scr_sum", "args": [3, 4] },
      { "id": "i2", "type": "control.while", "condition": { "op": "<", "args": [{ "var": "g_w" }, 5] }, "body": [
        { "id": "i3", "type": "var.add", "var": "g_w", "value": 1 }
      ] },
      { "id": "i4", "type": "var.set", "var": "g_expr", "value":
        { "op": "%", "args": [{ "op": "-", "args": [{ "op": "*", "args": [{ "var": "g_w" }, 3] }, 1] }, 4] } },
      { "id": "i5", "type": "var.set", "var": "g_and", "value": { "op": "and", "args": [
        { "op": ">", "args": [{ "var": "g_w" }, 3] }, { "op": "==", "args": [{ "var": "g_sum" }, 7] } ] } },
      { "id": "i6", "type": "var.set", "var": "g_or", "value": { "op": "or", "args": [
        { "op": "<", "args": [{ "var": "g_w" }, 3] }, { "var": "g_w" } ] } },
      { "id": "i7", "type": "var.set", "var": "g_min", "value": { "op": "min", "args": [
        { "op": "abs", "args": [{ "op": "neg", "args": [{ "var": "g_w" }] }] }, { "var": "g_sum" } ] } },
      { "id": "i8", "type": "var.random", "var": "g_rnd", "min": 10, "max": 12 },
      { "id": "i9", "type": "flag.toggle", "flag": "f_t" },
      { "id": "i10", "type": "flag.set", "flag": "f_s", "value": true },
      { "id": "i11", "type": "var.set", "var": "g_c", "value": { "op": "+", "args": [{ "const": "c_k" }, { "var": "g_w" }] } },
      { "id": "i12", "type": "comment", "text": "not compiled" },
      { "id": "i13", "type": "var.set", "var": "g_w", "value": 99, "disabled": true },
      { "id": "i14", "type": "text.show", "pages": ["Sum {$g_sum}, count {$sv_count}."] },
      { "id": "i15", "type": "var.set", "var": "g_after_text", "value": 1 },
      { "id": "i16", "type": "text.choice", "var": "g_choice", "prompt": "Pick", "options": ["One", "Two"], "cancel": 1 },
      { "id": "i17", "type": "input.wait", "buttons": ["c"] },
      { "id": "i18", "type": "var.set", "var": "g_after_c", "value": 1 },
      { "id": "i19", "type": "actor.move_by", "actor": "a_npc", "dx": 10, "dy": 0 },
      { "id": "i20", "type": "var.set", "var": "g_npcx", "value": { "actor": "a_npc", "prop": "x" } },
      { "id": "i21", "type": "actor.face", "actor": "$player", "towards": "a_npc" },
      { "id": "i22", "type": "var.set", "var": "g_dir", "value": { "actor": "$player", "prop": "direction" } },
      { "id": "i23", "type": "actor.hide", "actor": "a_npc" },
      { "id": "i24", "type": "var.set", "var": "g_vis", "value": { "actor": "a_npc", "prop": "visible" } },
      { "id": "i25", "type": "actor.show", "actor": "a_npc" },
      { "id": "i26", "type": "control.wait_until", "condition": { "op": ">=", "args": [{ "var": "g_npc_ticks" }, 100] } },
      { "id": "i27", "type": "var.set", "var": "g_done", "value": 1 }
    ]
  }
}"#;

fn sprite(id: &str, anims: &str) -> String {
    format!(
        r#"{{ "format": "gcs-sprite", "version": 1, "id": "{id}", "name": "{id}", "source": "sprites/sheet.png",
            "hitbox": {{ "x": -4, "y": -4, "w": 8, "h": 4 }}, "animations": {{ {anims} }} }}"#
    )
}

fn project() -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    put("project.json", PROJECT.into());
    put("scripts/sum.json", SUM.into());
    put("scenes/main.json", SCENE.into());
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#
            .to_vec(),
    );
    put("backgrounds/plain.png", encode_png(&solid(200, 160, 0), false));
    put("sprites/sheet.png", encode_png(&sheet(6), true));
    put(
        "sprites/box.json",
        sprite(
            "sp_box",
            &format!(
                r#""idle": {{ "facings": {{ "side": [{}], "left": [{}] }} }},
                   "walk": {{ "facings": {{ "side": [{}, {}] }} }}"#,
                frame(0, 255),
                frame(1, 255),
                frame(0, 8),
                frame(2, 8)
            ),
        )
        .into(),
    );
    put(
        "sprites/torch.json",
        sprite("sp_torch", &format!(r#""burn": {{ "loop": "pingpong", "facings": {{ "all": [{}, {}, {}] }} }}"#, frame(3, 2), frame(4, 2), frame(5, 2)))
            .into(),
    );
    f
}

fn compiled(files: &MemFiles) -> Build {
    match build(files) {
        Ok(b) => b,
        Err(f) => panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")),
    }
}

struct Run {
    sys: gc_core::System,
    map: Value,
}

impl Run {
    fn start(b: &Build) -> Option<Run> {
        let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
        let mut sys = gc_core::System::new(gc_core::Bios::find_in_dir(&dir).ok()?);
        sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
        let mut run = Run { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        run.frames(700, 0);
        run.sys.input_mut().set_stylus_pixel(30, 40);
        run.frames(30, 0);
        run.sys.input_mut().stylus = None;
        run.frames(400, 0);
        Some(run)
    }

    fn frames(&mut self, n: u64, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        for _ in 0..n {
            self.sys.run_frame();
        }
        self.sys.input_mut().buttons = 0;
    }

    fn press(&mut self, buttons: u16) {
        self.frames(2, buttons);
        self.frames(4, 0);
    }

    fn addr(&self, id: &str) -> u16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap_or_else(|| panic!("{id} in the map"));
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        u16::from_str_radix(a, 16).unwrap()
    }

    fn var(&self, id: &str) -> i16 {
        let a = self.addr(id);
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    fn flag(&self, id: &str) -> bool {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Num(bit)) = v.get("bit") else { panic!() };
        self.sys.peek(self.addr(id)) >> *bit as u8 & 1 != 0
    }

    fn actor(&self, i: u16, field: u16) -> u8 {
        self.sys.peek(ACTORS + 32 * i + field)
    }
}

#[test]
fn feature_project_runs() {
    let b = compiled(&project());
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let Some(mut run) = Run::start(&b) else { return };
    // The init script stops at the text box; everything before it has run.
    assert_eq!((run.var("g_sum"), run.var("g_loop"), run.var("g_pa")), (7, 4, 30), "call with parameters, loop, PUT");
    assert_eq!(run.var("g_w"), 5, "while; the disabled event didn't run");
    assert_eq!((run.var("g_expr"), run.var("g_and"), run.var("g_or"), run.var("g_min")), (2, 1, 1, 5));
    assert!((10..=12).contains(&run.var("g_rnd")));
    assert_eq!(run.var("g_c"), 105, "a constant");
    assert_eq!(run.var("g_init"), -300, "an initial value");
    assert!(!run.flag("f_t") && run.flag("f_s"), "toggled from true, set");
    assert_eq!(run.var("g_hp"), 10, "the actor's init script, with its variable's initial value");
    assert!(run.var("sv_count") > 7, "the scene's update script, from the scene variable's initial value");
    assert!(run.var("g_npc_ticks") > 0, "the actor's update script");
    assert_eq!(run.var("g_after_text"), 0, "waiting for the text box");
    // The animated area cycles 3, 4, 5, 4 (ping-pong), as actor 2.
    let mut seen = vec![];
    for _ in 0..12 {
        run.frames(1, 0);
        let f = run.actor(2, 18);
        if seen.last() != Some(&f) {
            seen.push(f);
        }
    }
    let at = seen.iter().position(|&f| f == seen[0]).unwrap();
    assert!(seen.len() >= 5, "{seen:?}");
    let cycle: Vec<u8> = seen[at..at + 4].to_vec();
    assert!(cycle[1] == cycle[3] && cycle[0] != cycle[2] && cycle[1] != cycle[2], "ping-pong: a b c b: {seen:?}");

    run.press(button::A);
    assert_eq!(run.var("g_after_text"), 1);
    assert_eq!(run.var("g_choice"), 9, "waiting for the choice");
    run.press(button::B);
    assert_eq!(run.var("g_choice"), 1, "B picks the cancel option");
    run.press(button::A);
    assert_eq!(run.var("g_after_c"), 0, "waiting for C, not A");
    run.press(button::C);
    assert_eq!(run.var("g_after_c"), 1);
    run.frames(30, 0);
    assert_eq!(run.var("g_npcx"), 110, "moved by 10, waiting until it got there");
    assert_eq!(run.var("g_dir"), 2, "the player faces right, towards the NPC");
    assert_eq!(run.var("g_vis"), 0, "hidden, then shown again");
    assert_eq!(run.actor(1, 0) & 2, 2);
    run.frames(120, 0);
    assert_eq!(run.var("g_done"), 1, "wait_until");

    // Speed 1.5: about 90 pixels in 60 ticks. The zone (x 100-119) is entered and left.
    let x0 = run.actor(0, 2) as i32;
    run.frames(60, button::RIGHT);
    let moved = run.actor(0, 2) as i32 - x0;
    assert!((87..=93).contains(&moved), "moved {moved}");
    assert_eq!((run.var("g_enter"), run.var("g_leave")), (1, 0), "in the zone");
    run.frames(20, button::RIGHT);
    assert_eq!((run.var("g_enter"), run.var("g_leave")), (1, 1), "out of it");
    // Facing left uses the sprite's own left frames (frame 1), not mirrored.
    run.frames(10, button::LEFT);
    run.frames(2, 0);
    assert_eq!((run.actor(0, 19), run.actor(0, 18)), (0, 1));
}

/// A sprite drawn in Aseprite compiles to the same cart as the same frames in a PNG sheet.
#[test]
fn aseprite_sprites_compile_like_png_sheets() {
    use gc_studio::aseprite::write::{CelSpec, file};
    let png = project();
    let sheet = sheet(6);
    let frames: Vec<Vec<Option<CelSpec>>> = (3..6)
        .map(|f| {
            let cut = sheet.crop(8 * f, 0, 8, 8);
            let px = cut.px.iter().map(|&p| {
                let g = gc_studio::image::GREYS[p as usize];
                [g, g, g, if p == 0 { 0 } else { 255 }]
            });
            vec![Some(CelSpec::Image(0, 0, 8, 8, px.collect()))]
        })
        .collect();
    let mut ase = with(
        "sprites/torch.json",
        r#""source": "sprites/sheet.png""#,
        r#""source": "sprites/torch.aseprite""#,
    );
    let json = String::from_utf8(ase.0["sprites/torch.json"].clone()).unwrap();
    let mut json = json;
    for (i, f) in [3, 4, 5].iter().enumerate() {
        json = json.replace(&format!(r#""rect": {{ "x": {}, "y": 0, "w": 8, "h": 8 }}"#, 8 * f), &format!(r#""sourceFrame": {i}"#));
    }
    ase.0.insert("sprites/torch.json".into(), json.into_bytes());
    ase.0.insert("sprites/torch.aseprite".into(), file(8, 8, &[("art", true)], &frames, &[("burn", 0, 2)]));
    let (a, b) = (compiled(&png), compiled(&ase));
    assert!(a.rom == b.rom, "same cart");
    let bad = with("sprites/torch.json", r#""source": "sprites/sheet.png""#, r#""source": "sprites/torch.aseprite""#);
    assert!(errors_of(&bad).contains("\"sourceFrame\" with an Aseprite source"), "{}", errors_of(&bad));
}

fn errors_of(files: &MemFiles) -> String {
    match build(files) {
        Ok(_) => String::new(),
        Err(f) => f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"),
    }
}

/// The feature project with one file's text changed.
fn with(path: &str, from: &str, to: &str) -> MemFiles {
    let mut f = project();
    let text = String::from_utf8(f.0[path].clone()).unwrap();
    assert!(text.contains(from), "{from}");
    f.0.insert(path.to_owned(), text.replacen(from, to, 1).into_bytes());
    f
}

#[test]
fn reports_errors() {
    let cases = [
        ("scenes/main.json", r#""var": "g_w", "value": 1 }"#, r#""var": "g_nope", "value": 1 }"#, "\"g_nope\" doesn't exist"),
        ("scenes/main.json", r#""type": "comment""#, r#""type": "scene.shake""#, "\"ticks\" is missing"),
        ("scenes/main.json", "Sum {$g_sum}, count {$sv_count}.", r"1\n2\n3\n4", "4 lines"),
        ("scenes/main.json", r#""args": [3, 4]"#, r#""args": [3, 4, 5]"#, "takes 2 arguments"),
        ("scenes/main.json", r#""type": "topdown""#, r#""type": "racing""#, "not supported"),
        ("scenes/main.json", r#""var": "g_choice""#, r#""var": "f_s""#, "is a flag"),
        ("scripts/sum.json", r#""var": "g_loop""#, r#""var": "av_hp""#, "can only be used in the scripts of actor \"a_npc\""),
        (
            "scripts/sum.json",
            r#"{ "id": "s5""#,
            r#"{ "id": "s6", "type": "control.call", "script": "scr_sum", "args": [1, 2] }, { "id": "s5""#,
            "calls itself",
        ),
        ("scenes/main.json", r#""id": "i2""#, r#""id": "i1""#, "used twice"),
        ("project.json", r#""programId": "7A01""#, r#""programId": "7A0""#, "4 hex digits"),
        ("project.json", r#""g_sum": {"#, r#""sc_main": {"#, "used for two things"),
        ("scenes/main.json", r#""x": 100, "y": 40"#, r#""x": 100, "y": 400"#, "off the scene"),
        ("scenes/main.json", r#""background": "bg_plain""#, r#""background": "bg_none""#, "no background"),
        ("sprites/torch.json", r#""loop": "pingpong""#, r#""loop": "sometimes""#, "unknown loop mode"),
        ("scenes/main.json", r#""name": "Main""#, r#""name": "Main",,"#, "line 2"),
    ];
    for (path, from, to, want) in cases {
        let e = errors_of(&with(path, from, to));
        assert!(e.contains(want), "changing {from} to {to}: expected \"{want}\", got: {e}");
    }
    // Deep expressions run out of stack.
    let mut deep = String::from("1");
    for _ in 0..20 {
        deep = format!(r#"{{ "op": "+", "args": [{{ "var": "g_w" }}, {deep}] }}"#);
    }
    let e = errors_of(&with("scenes/main.json", r#""args": [{ "const": "c_k" }, { "var": "g_w" }]"#, &format!(r#""args": [{deep}, 1]"#)));
    assert!(e.contains("needs 21 stack entries; a script thread has 16"), "{e}");
}

#[test]
fn image_banks_skip_the_security_check_byte() {
    // Program id 0000 puts a security check byte in memory bank $23 (image bank $11), so the
    // first background goes to image bank $12.
    let f = with("project.json", r#""programId": "7A01""#, r#""programId": "0000""#);
    let b = compiled(&f);
    assert!(b.source.contains(".bank $24") && !b.source.contains(".bank $22"), "{}", b.source);
    gc_pack::verify(&b.rom).unwrap();
}

#[test]
fn usage_counts_what_the_game_takes() {
    let b = compiled(&project());
    let u = b.usage;
    assert_eq!((u.variables, u.variable_limit), (23, 256), "22 numbers and the scene's 1");
    assert_eq!((u.flags, u.flag_limit), (2, 1024));
    assert!(b.summary.contains(&format!("engine and tables {} of {} bytes", u.code, u.code_limit)), "{}", b.summary);
    assert!(b.summary.contains(&format!("{} of {} cart banks", u.image_banks, u.image_bank_limit)), "{}", b.summary);
    // Image banks $11-$7F, less the one holding a security check byte ($11 for program id
    // 0000, a later one for 7A01).
    assert_eq!(u.image_bank_limit, 110);
    let f = with("project.json", r#""programId": "7A01""#, r#""programId": "0000""#);
    assert_eq!(compiled(&f).usage.image_bank_limit, 110);
}

#[test]
fn a_backgrounds_animated_areas_play_in_every_scene_using_it() {
    // The torch moved from the scene to its background, and a second scene on that background.
    let mut f = with("scenes/main.json", r#""animatedAreas": { "aa_torch": { "name": "Torch", "x": 20, "y": 20, "sprite": "sp_torch", "animation": "burn" } },"#, "");
    f.0.insert(
        "backgrounds/plain.json".into(),
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png",
              "animatedAreas": { "aa_torch": { "name": "Torch", "x": 20, "y": 20, "sprite": "sp_torch", "animation": "burn" } } }"#
            .to_vec(),
    );
    f.0.insert(
        "scenes/other.json".into(),
        br#"{ "format": "gcs-scene", "version": 1, "id": "sc_other", "name": "Other", "type": "topdown", "background": "bg_plain",
              "animatedAreas": { "aa_lamp": { "name": "Lamp", "x": 60, "y": 20, "sprite": "sp_torch", "animation": "burn" } } }"#
            .to_vec(),
    );
    let mut r = gc_studio::project::Report { errors: vec![], warnings: vec![] };
    let p = gc_studio::project::load(&f, &mut r).expect("loads");
    assert!(r.errors.is_empty(), "{:?}", r.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    let ids = |id: &str| p.scenes.iter().find(|s| s.id == id).unwrap().areas.iter().map(|a| (a.id.clone(), a.shared)).collect::<Vec<_>>();
    assert_eq!(ids("sc_main"), [("aa_torch".to_owned(), true)]);
    assert_eq!(ids("sc_other"), [("aa_torch".to_owned(), true), ("aa_lamp".to_owned(), false)], "the background's first");
    // The shared id is one name, not one a scene; it builds.
    compiled(&f);
    // An id used by a background's area and a scene's is still caught.
    let clash = String::from_utf8(f.0["scenes/other.json"].clone()).unwrap().replace("aa_lamp", "aa_torch");
    f.0.insert("scenes/other.json".into(), clash.into_bytes());
    assert!(errors_of(&f).contains("\"aa_torch\" is used for two things"), "{}", errors_of(&f));
}
