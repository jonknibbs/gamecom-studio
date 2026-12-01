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

pub struct Console {
    pub sys: gc_core::System,
    pub frames: u32,
    /// Real time not yet run, in frames.
    behind: f64,
}

impl Console {
    /// A console with the BIOS in `bios_dir` and `rom` in slot 1, powered on.
    pub fn new(bios_dir: &Path, rom: &[u8]) -> Result<Console, String> {
        let bios = gc_core::Bios::find_in_dir(bios_dir).map_err(|e| e.to_string())?;
        let mut sys = gc_core::System::new(bios);
        sys.insert_cart(0, gc_core::Cart::from_bytes(rom).map_err(|e| format!("{e:?}"))?);
        Ok(Console { sys, frames: 0, behind: 0.0 })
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
