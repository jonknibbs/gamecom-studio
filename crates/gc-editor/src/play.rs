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
}

impl Console {
    /// A console with the BIOS in `bios_dir` and `rom` in slot 1, powered on.
    pub fn new(bios_dir: &Path, rom: &[u8]) -> Result<Console, String> {
        let bios = gc_core::Bios::find_in_dir(bios_dir).map_err(|e| e.to_string())?;
        let mut sys = gc_core::System::new(bios);
        sys.insert_cart(0, gc_core::Cart::from_bytes(rom).map_err(|e| format!("{e:?}"))?);
        Ok(Console { sys, frames: 0, behind: 0.0, watch: vec![] })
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
        self.frames >= LAUNCHED
    }

    /// One frame of the boot-and-launch sequence.
    pub fn launch_step(&mut self) {
        match self.frames {
            MENU_FRAMES => self.sys.input_mut().set_stylus_pixel(CART_ICON.0, CART_ICON.1),
            f if f == MENU_FRAMES + TAP_FRAMES => self.sys.input_mut().stylus = None,
            _ => {}
        }
        self.frame();
    }

    pub fn frame(&mut self) {
        self.sys.run_frame();
        self.frames += 1;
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
