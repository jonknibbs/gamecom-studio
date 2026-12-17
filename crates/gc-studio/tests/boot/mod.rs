//! Booting a cart in the emulator for tests: the console's BIOS when its dumps are found,
//! otherwise the studio's open BIOS, so the tests run on every machine. Shared by
//! gc-studio's tests (through common) and gcs's tests and unit tests (through `#[path]`).

#![allow(dead_code)]

use gc_core::{Bios, Cart, System};

/// The BIOS the emulator tests boot: the console's, from the dumps ($GC_ROM_DIR, or a
/// Roms folder beside the emulator's checkout) when they're found, otherwise the studio's open BIOS, so the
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
/// leaves battery RAM alone at boot, but for an empty store and its signature when it isn't
/// signed).
pub fn launch(rom: &[u8], before_game: impl FnOnce(&mut System)) -> System {
    let (bios, real) = bios();
    let mut sys = System::new(bios);
    sys.insert_cart(0, Cart::from_bytes(rom).unwrap());
    enter(sys, real, before_game)
}

/// Switch the console off and on again with its battery RAM kept, then launch the cart in
/// its slot again, as `launch`. The console's BIOS finds its signature and asks "DATA
/// FOUND.. PRESS A TO KEEP / PRESS B TO CLEAR": A is held to keep it. Under the open BIOS
/// nothing is asked.
pub fn power_cycle(mut sys: System, real: bool) -> System {
    sys.set_battery_ram(true);
    sys.power_on();
    if real {
        for f in 0..120 {
            sys.input_mut().buttons = if f >= 60 { gc_core::button::A } else { 0 };
            sys.run_frame();
        }
        sys.input_mut().buttons = 0;
    }
    enter(sys, real, |_| {})
}

fn enter(mut sys: System, real: bool, before_game: impl FnOnce(&mut System)) -> System {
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
        let cart = matches!(sys.bus().banks()[1].source, gc_core::bus::BankSource::Cart(_));
        if sys.cpu().pc == 0x4020 && cart && sys.cpu().r(2) == 0 {
            return sys;
        }
        assert!(sys.frame() < start + 2000, "the game never started");
    }
}
