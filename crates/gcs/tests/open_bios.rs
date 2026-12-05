//! The hand-written ROMs (hello, the calibration ROM, the engine demo and Starfall) under the
//! open BIOS (`bios/bios.s`): each draws the same screens as under the console's BIOS, counted
//! from the moment the cart is told to run (compared when the dumps are there). The
//! calibration ROM times itself by the BIOS clock's seconds, which tick at other moments under
//! each BIOS, so it is only run.

use gc_core::memory::BankSource;
use gc_core::{Bios, Cart, System, button};

fn open_bios() -> Bios {
    let img = gc_studio::bios::images();
    Bios::from_bytes(&img.internal, &img.kernel).unwrap()
}

fn starfall() -> Vec<u8> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/asm/starfall");
    let src = std::fs::read_to_string(dir.join("starfall.s")).unwrap();
    let load = |name: &str| std::fs::read(dir.join(name)).map_err(|e| e.to_string());
    let out = gc_asm::assemble("starfall.s", &src, &load).unwrap_or_else(|e| panic!("{e:?}"));
    gcs::build::cart(&out).unwrap()
}

/// Power on and run to the cart's entry with r2 = 0 (run), tapping the menu's Cartridge icon on
/// the way (the open BIOS has no menu and starts the cart at once).
fn to_run(bios: Bios, rom: &[u8]) -> System {
    let mut sys = System::new(bios);
    sys.insert_cart(0, Cart::from_bytes(rom).unwrap());
    loop {
        match sys.frame() {
            700 => sys.input_mut().set_stylus_pixel(30, 40),
            730 => sys.input_mut().stylus = None,
            f => assert!(f < 2000, "the cart never ran"),
        }
        sys.step();
        let cart = matches!(sys.bus().banks()[1].source, BankSource::Cart(_));
        if sys.cpu().pc == 0x4020 && cart && sys.cpu().r(2) == 0 {
            return sys;
        }
    }
}

/// Every 20th frame of 300, with some input.
fn play(sys: &mut System) -> Vec<Vec<u8>> {
    let mut shots = vec![];
    for f in 0..300 {
        sys.input_mut().buttons = match f {
            30..36 | 150..156 => button::A,
            60..120 => button::RIGHT,
            200..260 => button::LEFT,
            _ => 0,
        };
        sys.run_frame();
        if f % 20 == 19 {
            shots.push(sys.framebuffer().to_vec());
        }
    }
    shots
}

#[test]
fn hand_written_roms_run_the_same_under_the_open_bios() {
    let roms = [("hello", gcs::hello::rom()), ("calib", gcs::calib::rom()), ("demo", gcs::demo::rom()), ("starfall", starfall())];
    let real = gc_core::bios::default_rom_dir().and_then(|d| Bios::find_in_dir(&d).ok());
    for (name, rom) in &roms {
        let mut o = to_run(open_bios(), rom);
        if let Some(real) = real.as_ref().filter(|_| *name != "calib") {
            let mut a = to_run(real.clone(), rom);
            o.test_set_frame(a.frame());
            o.test_set_cycles(a.cycles());
            let (sa, so) = (play(&mut a), play(&mut o));
            for (i, (x, y)) in sa.iter().zip(&so).enumerate() {
                let diff = x.iter().zip(y).filter(|(p, q)| p != q).count();
                assert_eq!(diff, 0, "{name}: {diff} pixels differ {} frames after the run message", 20 * (i + 1));
            }
        } else {
            let shots = play(&mut o);
            let last = shots.last().unwrap();
            assert!(last.iter().any(|&p| p != last[0]), "{name}: it drew something");
        }
    }
}
