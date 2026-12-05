//! Play: the game in the emulator, under the user's BIOS dumps or the studio's open BIOS
//! (`bios/bios.s`). Under the dumps it boots, taps the Cartridge icon and waits for the game as
//! fast as it can; the open BIOS starts the game at once. Then it runs at the LCD's rate with
//! the keyboard and the mouse.

use std::path::PathBuf;

use gc_core::button;

/// Frames from power-on until the BIOS menu takes a tap, how long the tap is held, and the
/// frames until the launched cart runs (the tests use the same numbers).
pub const MENU_FRAMES: u32 = 700;
pub const TAP_FRAMES: u32 = 30;
pub const LAUNCH_FRAMES: u32 = 400;
pub const LAUNCHED: u32 = MENU_FRAMES + TAP_FRAMES + LAUNCH_FRAMES;
/// Under the open BIOS, which runs the cart at once: frames for the engine to set its first
/// scene up, and how long to wait for a watched tick counter to move.
pub const OPEN_LAUNCHED: u32 = 30;
const OPEN_TICK_WAIT: u32 = 120;
/// Where the BIOS menu's Cartridge icon is.
const CART_ICON: (u32, u32) = (30, 40);
/// The emulator's frame rate.
pub const FPS: f64 = 59.73;

/// Keys for the console's buttons: arrows, Z (A), X (B), C, V (D), Enter (Pause).
pub const KEYS: [(egui::Key, u16); 9] = [
    (egui::Key::ArrowUp, button::UP),
    (egui::Key::ArrowDown, button::DOWN),
    (egui::Key::ArrowLeft, button::LEFT),
    (egui::Key::ArrowRight, button::RIGHT),
    (egui::Key::Z, button::A),
    (egui::Key::X, button::B),
    (egui::Key::C, button::C),
    (egui::Key::V, button::D),
    (egui::Key::Enter, button::PAUSE),
];

/// The folder holding the user's BIOS dumps; where to look first.
pub fn default_bios_dir() -> Option<PathBuf> {
    gc_core::bios::default_rom_dir().filter(|d| gc_core::Bios::find_paths_in_dir(d).is_ok())
}

/// The BIOS a console boots.
#[derive(Clone, Debug, PartialEq)]
pub enum BiosChoice {
    /// The user's dumps, in this folder: the console's own menu starts the game.
    Dumps(PathBuf),
    /// The studio's open BIOS: no menu, the game starts at once. Nothing to find or choose.
    Open,
}

impl BiosChoice {
    /// The dumps in `dir`, or where gc-core looks first; the open BIOS without them.
    pub fn find(dir: Option<PathBuf>) -> BiosChoice {
        dir.or_else(default_bios_dir).map_or(BiosChoice::Open, BiosChoice::Dumps)
    }

    fn load(&self) -> Result<gc_core::Bios, String> {
        match self {
            BiosChoice::Dumps(dir) => gc_core::Bios::find_in_dir(dir).map_err(|e| e.to_string()),
            BiosChoice::Open => {
                let img = gc_studio::bios::images();
                gc_core::Bios::from_bytes(&img.internal, &img.kernel).map_err(|e| e.to_string())
            }
        }
    }
}

/// A variable the live watch shows: where the build put it in RAM.
#[derive(Clone, Debug, PartialEq)]
pub struct Watched {
    pub id: String,
    pub name: String,
    pub addr: u16,
    /// A flag's bit in its byte; None for a number (a big-endian 16-bit word).
    pub bit: Option<u8>,
}

/// The game's variables from a build's map, by name.
pub fn watch_list(map: &str) -> Vec<Watched> {
    let map: serde_json::Value = serde_json::from_str(map).unwrap_or_default();
    let mut out: Vec<Watched> = map["variables"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, v)| {
            Some(Watched {
                id: id.clone(),
                name: v["name"].as_str().unwrap_or(id).to_owned(),
                addr: u16::from_str_radix(v["address"].as_str()?, 16).ok()?,
                bit: if v["kind"] == "flag" { Some(v["bit"].as_u64()? as u8) } else { None },
            })
        })
        .collect();
    out.sort_by_key(|w| w.name.to_lowercase());
    out
}

pub struct Console {
    pub sys: gc_core::System,
    pub frames: u32,
    /// Real time not yet run, in frames.
    behind: f64,
    /// The variables shown while the game plays.
    pub watch: Vec<Watched>,
    bios: BiosChoice,
    rom: Vec<u8>,
    /// The engine's tick counter, when the cart counts as running once it moves.
    ticking: Option<Ticking>,
}

struct Ticking {
    addr: u16,
    last: u16,
    /// Frames in a row it counted up (by one or two: a tick a frame, near enough).
    moves: u8,
}

/// A label's address in a build's symbols (`BB:AAAA name` lines).
pub fn symbol(sym: &str, name: &str) -> Option<u16> {
    sym.lines().find_map(|l| {
        let (at, n) = l.split_once(' ')?;
        (n == name).then(|| u16::from_str_radix(at.get(3..)?, 16).ok()).flatten()
    })
}

/// The console at the BIOS menu, ready for the tap: the first 700 frames are the same whatever
/// the cart, so they run once a session. The BIOS reads the cart when it's launched, so a later
/// console loads this state and swaps its own cart in.
struct Warm {
    bios_dir: PathBuf,
    /// The cart in the slot when the state was saved (loading checks it).
    rom: Vec<u8>,
    state: Vec<u8>,
}

static WARM: std::sync::Mutex<Option<Warm>> = std::sync::Mutex::new(None);

impl Console {
    /// A console with `bios` and `rom` in slot 1, powered on; or, under dumps, at the BIOS
    /// menu, if a console with these dumps got there before in this session.
    pub fn new(bios: &BiosChoice, rom: &[u8]) -> Result<Console, String> {
        let mut c = Console::cold(bios, rom)?;
        let BiosChoice::Dumps(bios_dir) = bios else { return Ok(c) };
        let warm = WARM.lock().unwrap();
        if let Some(w) = warm.as_ref().filter(|w| &w.bios_dir == bios_dir)
            && let Ok(old) = gc_core::Cart::from_bytes(&w.rom)
        {
            let new = c.sys.eject_cart(0);
            c.sys.insert_cart(0, old);
            let loaded = c.sys.load_state(&w.state).is_ok();
            c.sys.insert_cart(0, new.expect("just inserted"));
            if loaded {
                c.frames = MENU_FRAMES;
            } else {
                c = Console::cold(bios, rom)?;
            }
        }
        Ok(c)
    }

    /// A console powered on, without the kept menu state.
    pub fn cold(bios: &BiosChoice, rom: &[u8]) -> Result<Console, String> {
        let mut sys = gc_core::System::new(bios.load()?);
        sys.insert_cart(0, gc_core::Cart::from_bytes(rom).map_err(|e| format!("{e:?}"))?);
        Ok(Console { sys, frames: 0, behind: 0.0, watch: vec![], bios: bios.clone(), rom: rom.to_vec(), ticking: None })
    }

    /// Keep the state at the BIOS menu for the next console, unless one is kept for these dumps.
    fn keep_warm(&self) {
        let BiosChoice::Dumps(dir) = &self.bios else { return };
        let mut w = WARM.lock().unwrap();
        if w.as_ref().is_none_or(|w| &w.bios_dir != dir) {
            *w = Some(Warm { bios_dir: dir.clone(), rom: self.rom.clone(), state: self.sys.save_state() });
        }
    }

    /// Frames from power-on until the game counts as running, if its tick counter (when
    /// watched) hasn't said so first.
    fn launch_frames(&self) -> u32 {
        match self.bios {
            BiosChoice::Dumps(_) => LAUNCHED,
            BiosChoice::Open if self.ticking.is_some() => OPEN_TICK_WAIT,
            BiosChoice::Open => OPEN_LAUNCHED,
        }
    }

    /// How far the console has got through starting the cart, 0-1; 1 once it plays.
    pub fn progress(&self) -> f32 {
        if self.launched() { 1.0 } else { (self.frames as f32 / self.launch_frames() as f32).min(0.99) }
    }

    /// A variable's value in the running game: a number, or 0 or 1 for a flag.
    pub fn read(&self, w: &Watched) -> i32 {
        match w.bit {
            Some(b) => (self.sys.peek(w.addr) >> b & 1) as i32,
            None => i16::from_be_bytes([self.sys.peek(w.addr), self.sys.peek(w.addr.wrapping_add(1))]) as i32,
        }
    }

    /// Change a variable in the running game (numbers are clamped to 16 bits).
    pub fn write(&mut self, w: &Watched, v: i32) {
        match w.bit {
            Some(b) => {
                let byte = self.sys.peek(w.addr);
                self.sys.poke(w.addr, if v != 0 { byte | 1 << b } else { byte & !(1 << b) });
            }
            None => {
                let [hi, lo] = (v.clamp(-32768, 32767) as i16).to_be_bytes();
                self.sys.poke(w.addr, hi);
                self.sys.poke(w.addr.wrapping_add(1), lo);
            }
        }
    }

    pub fn launched(&self) -> bool {
        self.frames >= self.launch_frames() || self.ticking.as_ref().is_some_and(|t| t.moves >= 3)
    }

    /// Count the cart as running once the engine's tick counter (at `addr`, from the build's
    /// symbols) moves, about 130 frames before the fixed count (Preview, to hear the start).
    pub fn start_when_ticking(&mut self, addr: u16) {
        self.ticking = Some(Ticking { addr, last: 0, moves: 0 });
    }

    /// One frame of the boot-and-launch sequence.
    pub fn launch_step(&mut self) {
        if self.bios == BiosChoice::Open {
            return self.frame();
        }
        match self.frames {
            MENU_FRAMES => {
                self.keep_warm();
                self.sys.input_mut().set_stylus_pixel(CART_ICON.0, CART_ICON.1);
            }
            f if f == MENU_FRAMES + TAP_FRAMES => self.sys.input_mut().stylus = None,
            _ => {}
        }
        self.frame();
    }

    pub fn frame(&mut self) {
        self.sys.run_frame();
        self.frames += 1;
        let tapped = self.bios == BiosChoice::Open || self.frames > MENU_FRAMES + TAP_FRAMES;
        if tapped && !self.launched()
            && let Some(t) = &mut self.ticking
        {
            let now = u16::from_be_bytes([self.sys.peek(t.addr), self.sys.peek(t.addr.wrapping_add(1))]);
            t.moves = if (1..=2).contains(&now.wrapping_sub(t.last)) { t.moves + 1 } else { 0 };
            t.last = now;
        }
    }

    /// Advance by `dt` seconds of real time: the launch sequence as fast as it goes (in
    /// slices, so the window stays responsive), then the game at the LCD's rate.
    pub fn advance(&mut self, dt: f64, buttons: u16) {
        self.advance_with(dt, buttons, |_| {});
    }

    /// `advance`, calling `each` after every frame once the cart runs (Preview reads the
    /// row playing and the sound frame by frame).
    pub fn advance_with(&mut self, dt: f64, buttons: u16, mut each: impl FnMut(&mut Console)) {
        if !self.launched() {
            for _ in 0..120 {
                if self.launched() {
                    break;
                }
                self.launch_step();
            }
            return;
        }
        self.behind = (self.behind + dt * FPS).min(4.0); // after a stall, don't race to catch up
        self.sys.input_mut().buttons = buttons;
        while self.behind >= 1.0 {
            self.frame();
            self.behind -= 1.0;
            each(self);
        }
    }

    pub fn image(&self) -> egui::ColorImage {
        egui::ColorImage::from_rgba_unmultiplied([200, 160], &self.sys.framebuffer_rgba())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(mut c: Console, frames: u32) -> Console {
        while !c.launched() {
            c.launch_step();
        }
        for _ in 0..frames {
            c.frame();
        }
        c
    }

    /// Under the real BIOS (skipped without it): a console started from the kept menu state,
    /// kept with another cart in the slot, plays its own cart as one powered on does.
    #[test]
    fn a_warm_console_launches_its_own_cart() {
        let Some(bios) = default_bios_dir().map(BiosChoice::Dumps) else { return };
        let rom = |name: &str| {
            let p = crate::template::blank_project(name);
            gc_studio::build(&p.mem_files()).map_err(|f| f.errors[0].to_string()).unwrap().rom
        };
        let (a, b) = (rom("First"), rom("Second"));
        assert_ne!(a, b);
        launch(Console::cold(&bios, &a).unwrap(), 0).keep_warm(); // a no-op if a test got there first
        let cold = launch(Console::cold(&bios, &b).unwrap(), 60);
        let warm = Console::new(&bios, &b).unwrap();
        assert_eq!(warm.frames, MENU_FRAMES, "started at the menu");
        let warm = launch(warm, 60);
        assert_eq!(warm.sys.framebuffer_rgba(), cold.sys.framebuffer_rgba());
        assert_eq!(warm.sys.peek(0xE500), cold.sys.peek(0xE500));
    }

    #[test]
    fn the_watch_list_comes_from_the_map_by_name() {
        let map = r#"{"variables": {
            "v_talks": {"name": "talks", "kind": "number", "address": "E502"},
            "v_met": {"name": "Met", "kind": "flag", "address": "E700", "bit": 3}
        }, "scenes": {}}"#;
        let w = watch_list(map);
        assert_eq!(w.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["Met", "talks"]);
        assert_eq!((w[0].addr, w[0].bit), (0xE700, Some(3)));
        assert_eq!((w[1].addr, w[1].bit), (0xE502, None));
        assert!(watch_list("not json").is_empty());
    }
}
