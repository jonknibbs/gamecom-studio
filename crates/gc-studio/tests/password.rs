//! Passwords: password.show writes the same password as gc_studio::password, and typing it
//! on the entry screen's keyboard (the D-pad, A, B) loads its variables and takes the then
//! branch; a wrong one, or giving up, takes the else branch and changes nothing. Runs under
//! the real BIOS (skipped without it). A screenshot of the entry screen goes to the temp
//! folder (gcstudio-password.png).

use gc_core::button;
use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::password::{ALPHABET, decode, encode, grouped};
use gc_studio::{Build, MemFiles, build};

const ID: u16 = 0x7C01;
const VERSION: u8 = 2;

fn project(init: &str) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: Vec<u8>| {
        f.0.insert(path.to_owned(), data);
    };
    put(
        "project.json",
        format!(
            r#"{{
  "format": "gcs-project", "version": 1,
  "cart": {{ "name": "PASSWORDS", "programId": "{ID:04X}" }},
  "start": {{ "scene": "sc_main", "x": 100, "y": 60 }},
  "player": {{ "sprite": "sp_box", "speed": 1 }},
  "save": {{ "layoutVersion": {VERSION}, "password": ["v_level", "v_gold", "f_key"] }},
  "variables": {{
    "v_level": {{ "name": "level", "kind": "number", "min": 0, "max": 63 }},
    "v_gold": {{ "name": "gold", "kind": "number" }},
    "f_key": {{ "name": "key", "kind": "flag" }},
    "f_ok": {{ "name": "ok", "kind": "flag" }},
    "v_else": {{ "name": "else", "kind": "number" }}
  }}
}}"#
        )
        .into(),
    );
    put(
        "scenes/main.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_main", "name": "Main", "type": "topdown",
                 "background": "bg_plain", "scripts": {{ "init": {init} }} }}"#
        )
        .into(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#.to_vec(),
    );
    put("backgrounds/plain.png", encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#
            .to_vec(),
    );
    f
}

/// The entry screen, then a flag or a number to say which branch ran.
const ENTER: &str = r#"[
  { "id": "e1", "type": "password.enter",
    "then": [{ "id": "e2", "type": "flag.set", "flag": "f_ok", "value": true }],
    "else": [{ "id": "e3", "type": "var.set", "var": "v_else", "value": 1 }] }
]"#;

fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

struct Run {
    sys: gc_core::System,
    map: Value,
    sym: String,
}

impl Run {
    fn start(b: &Build) -> Option<Run> {
        let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
        let mut sys = gc_core::System::new(gc_core::Bios::find_in_dir(&dir).ok()?);
        sys.insert_cart(0, gc_core::Cart::from_bytes(&b.rom).unwrap());
        let mut run = Run { sys, map: gc_studio::json::parse(&b.map).unwrap(), sym: b.sym.clone() };
        run.frames(700, 0);
        run.sys.input_mut().set_stylus_pixel(30, 40);
        run.frames(30, 0);
        run.sys.input_mut().stylus = None;
        run.frames(400, 0);
        Some(run)
    }

    fn frames(&mut self, n: u32, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        for _ in 0..n {
            self.sys.run_frame();
        }
        self.sys.input_mut().buttons = 0;
    }

    fn press(&mut self, buttons: u16) {
        self.frames(2, buttons);
        self.frames(3, 0);
    }

    /// An engine label's address.
    fn label(&self, name: &str) -> u16 {
        let line = self.sym.lines().find(|l| l.ends_with(&format!(" {name}"))).unwrap_or_else(|| panic!("{name}"));
        u16::from_str_radix(&line[3..7], 16).unwrap()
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

    /// The string the text box was last given (pw_text).
    fn pw_text(&self) -> String {
        let a = self.label("pw_text");
        (0..96).map(|i| self.sys.peek(a + i)).take_while(|&b| b != 0).map(|b| b as char).collect()
    }

    /// Type characters on the keyboard: walk the selected key to each, then A.
    fn type_text(&mut self, text: &str, cur: &mut usize) {
        for c in text.bytes() {
            let k = ALPHABET.iter().position(|&a| a == c).unwrap();
            while *cur / 16 < k / 16 {
                self.press(button::DOWN);
                *cur += 16;
            }
            while *cur / 16 > k / 16 {
                self.press(button::UP);
                *cur -= 16;
            }
            while *cur % 16 < k % 16 {
                self.press(button::RIGHT);
                *cur += 1;
            }
            while *cur % 16 > k % 16 {
                self.press(button::LEFT);
                *cur -= 1;
            }
            self.press(button::A);
        }
    }

    /// The screen, its 4 shades as pens (for looking at).
    fn screenshot(&self, name: &str) {
        let rgba = self.sys.framebuffer_rgba();
        let mut shades: Vec<u8> = rgba.chunks(4).map(|p| p[0]).collect();
        shades.sort_unstable_by(|a, b| b.cmp(a));
        shades.dedup();
        let px = rgba.chunks(4).map(|p| shades.iter().position(|&s| s == p[0]).unwrap_or(0).min(3) as u8).collect();
        let _ = std::fs::write(std::env::temp_dir().join(name), encode_png(&Pens { w: 200, h: 160, px }, false));
    }
}

/// level 17 (6 bits: 0-63), gold -1234 (16), key on (1).
fn the_password() -> String {
    encode(ID, VERSION, &[(6, 17), (16, (-1234i16) as u16), (1, 1)])
}

#[test]
fn the_shown_password_is_the_one_the_compiler_makes() {
    let b = compiled(&project(
        r#"[
      { "id": "e1", "type": "var.set", "var": "v_level", "value": 17 },
      { "id": "e2", "type": "var.set", "var": "v_gold", "value": -1234 },
      { "id": "e3", "type": "flag.set", "flag": "f_key", "value": true },
      { "id": "e4", "type": "password.show" },
      { "id": "e5", "type": "flag.set", "flag": "f_ok", "value": true }
    ]"#,
    ));
    let Some(mut run) = Run::start(&b) else { return };
    let p = the_password();
    assert_eq!(p.len(), 7, "23 bits: 3 packed bytes and the checksum, 32 bits, 7 characters");
    assert_eq!(run.pw_text(), format!("YOUR PASSWORD:\n{}", grouped(&p)));
    assert_eq!(decode(ID, VERSION, &[6, 16, 1], &p), Some(vec![17, (-1234i16) as u16, 1]));
    assert!(!run.flag("f_ok"), "the script waits while it's shown");
    run.press(button::A);
    assert!(run.flag("f_ok"), "A closes it");
}

#[test]
fn typing_the_password_loads_its_variables() {
    let b = compiled(&project(ENTER));
    let Some(mut run) = Run::start(&b) else { return };
    let p = the_password();
    let mut cur = 0;
    // A wrong character, rubbed out with B.
    run.type_text(&p[..3], &mut cur);
    run.type_text("Z", &mut cur);
    run.press(button::B);
    run.type_text(&p[3..], &mut cur);
    run.screenshot("gcstudio-password.png");
    let first_line = run.pw_text();
    assert!(first_line.starts_with("____ ___
"), "the screen's own text: {first_line:?}");
    assert_eq!((run.var("v_level"), run.flag("f_ok")), (0, false), "nothing until A checks it");
    run.press(button::A);
    assert_eq!((run.var("v_level"), run.var("v_gold"), run.flag("f_key")), (17, -1234, true));
    assert_eq!((run.flag("f_ok"), run.var("v_else")), (true, 0), "the then branch");
}

#[test]
fn a_wrong_password_or_giving_up_changes_nothing() {
    let b = compiled(&project(ENTER));
    let Some(mut run) = Run::start(&b) else { return };
    let p = the_password();
    let wrong: String = p.chars().take(6).chain(std::iter::once(if p.ends_with('A') { 'B' } else { 'A' })).collect();
    assert!(decode(ID, VERSION, &[6, 16, 1], &wrong).is_none());
    let mut cur = 0;
    run.type_text(&wrong, &mut cur);
    run.press(button::A);
    assert_eq!((run.var("v_level"), run.var("v_gold"), run.flag("f_key")), (0, 0, false));
    assert_eq!((run.flag("f_ok"), run.var("v_else")), (false, 1), "the else branch");

    // B with nothing typed gives up.
    let Some(mut run) = Run::start(&b) else { return };
    run.press(button::B);
    assert_eq!((run.flag("f_ok"), run.var("v_else")), (false, 1));
}

#[test]
fn password_mistakes_are_errors() {
    let mut f = project(r#"[{ "id": "e1", "type": "password.show" }]"#);
    let pj = String::from_utf8(f.0["project.json"].clone()).unwrap();
    f.0.insert("project.json".into(), pj.replace(r#""password": ["v_level", "v_gold", "f_key"]"#, r#""password": ["v_nope"]"#).into_bytes());
    let errs = build(&f).err().unwrap().errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n");
    assert!(errs.contains("no variable or flag \"v_nope\""), "{errs}");
    f.0.insert("project.json".into(), pj.replace(r#", "password": ["v_level", "v_gold", "f_key"]"#, "").into_bytes());
    let errs = build(&f).err().unwrap().errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n");
    assert!(errs.contains("the password holds no variables"), "{errs}");
    // Too many bits: six unranged numbers are 96.
    let many = (1..=6).map(|i| format!(r#""v_n{i}": {{ "name": "n{i}", "kind": "number" }}"#)).collect::<Vec<_>>().join(", ");
    let list = (1..=6).map(|i| format!(r#""v_n{i}""#)).collect::<Vec<_>>().join(", ");
    let big = pj.replace(r#""password": ["v_level", "v_gold", "f_key"]"#, &format!(r#""password": [{list}]"#)).replace(r#""variables": {"#, &format!(r#""variables": {{ {many},"#));
    f.0.insert("project.json".into(), big.into_bytes());
    let errs = build(&f).err().unwrap().errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n");
    assert!(errs.contains("96 bits"), "{errs}");
}
