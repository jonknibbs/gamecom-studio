//! What the emulator-run studio tests share: small projects built in memory and a run under
//! the open BIOS.

#![allow(dead_code)]

use gc_core::{Bios, Cart, System};
use gc_studio::image::{Pens, encode_png};
use gc_studio::json::Value;
use gc_studio::{Build, MemFiles, build};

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


/// The BIOS the emulator tests boot: the console's, from the dumps ($GC_ROM_DIR, or the
/// emulator repo's Roms folder) when they're found, otherwise the studio's open BIOS, so the
/// tests run on every machine. `GCS_BIOS=open` picks the open BIOS even when the dumps are
/// there; `GCS_REQUIRE_ROMS=1` makes missing dumps a failure rather than a fallback.
pub fn bios() -> (Bios, bool) {
    if std::env::var_os("GCS_BIOS").is_some_and(|v| v == "open") {
        return (open_bios(), false);
    }
    match real_bios() {
        Some(b) => (b, true),
        None => (open_bios(), false),
    }
}

pub fn open_bios() -> Bios {
    let img = gc_studio::bios::images();
    Bios::from_bytes(&img.internal, &img.kernel).unwrap()
}

/// The console's BIOS from its dumps, if they're found. Missing, it's a failure under
/// `GCS_REQUIRE_ROMS=1`; otherwise a note on stderr, so a skip is never silent.
pub fn real_bios() -> Option<Bios> {
    let real = gc_core::bios::default_rom_dir().filter(|d| d.is_dir()).and_then(|d| Bios::find_in_dir(&d).ok());
    if real.is_none() {
        if std::env::var_os("GCS_REQUIRE_ROMS").is_some_and(|v| v == "1") {
            panic!("GCS_REQUIRE_ROMS=1, but no BIOS dumps were found (set GC_ROM_DIR)");
        }
        eprintln!("note: no BIOS dumps found (GC_ROM_DIR); using the open BIOS or skipping");
    }
    real
}

/// Power on with `rom` in the cartridge slot and run to the moment the game starts: the cart
/// entered at $4020 with r2 = 0 (run), so tests see the same game time under either BIOS.
/// Under the console's BIOS: wait for the menu, run `before_game`, and tap the Cartridge icon.
/// Under the open BIOS, which starts the game at once: run `before_game` first (the open BIOS
/// leaves battery RAM alone at boot).
pub fn launch(rom: &[u8], before_game: impl FnOnce(&mut System)) -> System {
    let (bios, real) = bios();
    let mut sys = System::new(bios);
    sys.insert_cart(0, Cart::from_bytes(rom).unwrap());
    if real {
        for _ in 0..700 {
            sys.run_frame();
        }
        before_game(&mut sys);
        sys.input_mut().set_stylus_pixel(30, 40);
        for _ in 0..30 {
            sys.run_frame();
        }
        sys.input_mut().stylus = None;
    } else {
        before_game(&mut sys);
    }
    let start = sys.frame();
    loop {
        sys.step();
        let cart = matches!(sys.bus().banks()[1].source, gc_core::memory::BankSource::Cart(_));
        if sys.cpu().pc == 0x4020 && cart && sys.cpu().r(2) == 0 {
            return sys;
        }
        assert!(sys.frame() < start + 2000, "the game never started");
    }
}
