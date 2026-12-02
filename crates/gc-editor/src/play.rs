//! Play: the game in the emulator. Boots the BIOS, taps the Cartridge icon and waits for the
//! game as fast as it can, then runs at the LCD's rate with the keyboard and the mouse.

use std::path::{Path, PathBuf};

use gc_core::button;

/// Frames from power-on until the BIOS menu takes a tap, how long the tap is held, and the
/// frames until the launched cart runs (the tests use the same numbers).
pub const MENU_FRAMES: u32 = 700;
pub const TAP_FRAMES: u32 = 30;
pub const LAUNCH_FRAMES: u32 = 400;
pub const LAUNCHED: u32 = MENU_FRAMES + TAP_FRAMES + LAUNCH_FRAMES;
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
    bios_dir: PathBuf,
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
    /// A console with the BIOS in `bios_dir` and `rom` in slot 1, powered on; or at the BIOS
    /// menu, if a console with this BIOS got there before in this session.
    pub fn new(bios_dir: &Path, rom: &[u8]) -> Result<Console, String> {
        let mut c = Console::cold(bios_dir, rom)?;
        let warm = WARM.lock().unwrap();
        if let Some(w) = warm.as_ref().filter(|w| w.bios_dir == bios_dir)
            && let Ok(old) = gc_core::Cart::from_bytes(&w.rom)
        {
            let new = c.sys.eject_cart(0);
            c.sys.insert_cart(0, old);
            let loaded = c.sys.load_state(&w.state).is_ok();
            c.sys.insert_cart(0, new.expect("just inserted"));
            if loaded {
                c.frames = MENU_FRAMES;
            } else {
                c = Console::cold(bios_dir, rom)?;
            }
        }
        Ok(c)
    }

    /// A console powered on, without the kept menu state.
    pub fn cold(bios_dir: &Path, rom: &[u8]) -> Result<Console, String> {
        let bios = gc_core::Bios::find_in_dir(bios_dir).map_err(|e| e.to_string())?;
        let mut sys = gc_core::System::new(bios);
        sys.insert_cart(0, gc_core::Cart::from_bytes(rom).map_err(|e| format!("{e:?}"))?);
        Ok(Console { sys, frames: 0, behind: 0.0, watch: vec![], bios_dir: bios_dir.to_owned(), rom: rom.to_vec(), ticking: None })
    }

    /// Keep the state at the BIOS menu for the next console, unless one is kept for this BIOS.
    fn keep_warm(&self) {
        let mut w = WARM.lock().unwrap();
        if w.as_ref().is_none_or(|w| w.bios_dir != self.bios_dir) {
            *w = Some(Warm { bios_dir: self.bios_dir.clone(), rom: self.rom.clone(), state: self.sys.save_state() });
        }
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
        self.frames >= LAUNCHED || self.ticking.as_ref().is_some_and(|t| t.moves >= 3)
    }

    /// Count the cart as running once the engine's tick counter (at `addr`, from the build's
    /// symbols) moves, about 130 frames before the fixed count (Preview, to hear the start).
    pub fn start_when_ticking(&mut self, addr: u16) {
        self.ticking = Some(Ticking { addr, last: 0, moves: 0 });
    }

    /// One frame of the boot-and-launch sequence.
    pub fn launch_step(&mut self) {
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
        if self.frames > MENU_FRAMES + TAP_FRAMES && !self.launched()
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
        let Some(bios) = default_bios_dir() else { return };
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
