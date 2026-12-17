//! What the emulator-run studio tests share: small projects built in memory and a run under
//! the open BIOS.

#![allow(dead_code)]

use gc_core::{Bios, Cart, System};
use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

#[path = "../boot/mod.rs"]
mod boot;
#[allow(unused_imports)]
pub use boot::{bios, launch, open_bios, power_cycle, real_bios};

pub const W: usize = 200;

/// A one-scene project (point and click, no player) whose init script is `events`.
pub fn project(events: &str) -> MemFiles {
    project_scenes(&[("sc_main", events)])
}

/// Point-and-click scenes, each with its init script; the first is the start.
pub fn project_scenes(scenes: &[(&str, &str)]) -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        r#"{
  "format": "gcs-project", "version": 1,
  "cart": { "name": "TEXT", "programId": "0000" },
  "start": { "scene": "START", "x": 100, "y": 80 },
  "player": { "sprite": "sp_box", "speed": 1 },
  "variables": {
    "v_a": { "name": "a", "kind": "number", "initial": -1 },
    "v_b": { "name": "b", "kind": "number", "initial": -1 },
    "v_c": { "name": "c", "kind": "number", "initial": -1 },
    "v_d": { "name": "d", "kind": "number", "initial": -1 },
    "v_e": { "name": "e", "kind": "number", "initial": -1 },
    "v_done": { "name": "done", "kind": "number" }
  }
}"#
        .replace("START", scenes[0].0)
        .as_bytes(),
    );
    for (id, events) in scenes {
        let scene = r#"{ "format": "gcs-scene", "version": 1, "id": "ID", "name": "ID", "type": "pointclick",
  "background": "bg_plain", "scripts": { "init": [ EVENTS ] } }"#
            .replace("ID", id)
            .replace("EVENTS", events);
        put(&format!("scenes/{id}.json"), scene.as_bytes());
    }
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 8, h: 8, px: vec![1; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
              "hitbox": { "x": -4, "y": -4, "w": 8, "h": 4 },
              "animations": { "idle": { "facings": { "all": [
                { "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 4, "y": 8 }, "duration": 255 } ] } } } }"#,
    );
    f
}

pub fn compiled(files: &MemFiles) -> Build {
    build(files).unwrap_or_else(|f| panic!("{}", f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")))
}

pub fn errors_of(files: &MemFiles) -> String {
    match build(files) {
        Ok(_) => String::new(),
        Err(f) => f.errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"),
    }
}

pub struct Run {
    pub sys: System,
    pub map: Value,
}

impl Run {
    pub fn start(b: &Build) -> Run {
        let img = gc_studio::bios::images();
        let mut sys = System::new(Bios::from_bytes(&img.internal, &img.kernel).unwrap());
        sys.insert_cart(0, Cart::from_bytes(&b.rom).unwrap());
        let mut r = Run { sys, map: gc_studio::json::parse(&b.map).unwrap() };
        r.frames(90);
        r
    }

    pub fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.sys.run_frame();
        }
    }

    pub fn press(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        self.frames(3);
        self.sys.input_mut().buttons = 0;
        self.frames(6);
    }

    pub fn tap(&mut self, col: u8, row: u8) {
        self.sys.input_mut().stylus = Some((col, row));
        self.frames(4);
        self.sys.input_mut().stylus = None;
        self.frames(6);
    }

    /// Save the screen as a PNG in the temp folder, for looking at.
    pub fn shot(&self, name: &str) {
        let path = std::env::temp_dir().join(format!("gcs-text-{name}.png"));
        std::fs::write(path, gc_host::png::encode_rgba(200, 160, &self.sys.framebuffer_rgba())).unwrap();
    }

    pub fn var(&self, id: &str) -> i16 {
        let v = self.map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([self.sys.peek(a), self.sys.peek(a + 1)])
    }

    /// Whether anything but the plain background shows in screen rows `rows`.
    pub fn drawn(&self, rows: std::ops::Range<usize>) -> bool {
        let fb = self.sys.framebuffer();
        let bg = fb[W * 80 + 100];
        rows.flat_map(|y| (0..W).map(move |x| (x, y))).any(|(x, y)| fb[y * W + x] != bg)
    }
}


