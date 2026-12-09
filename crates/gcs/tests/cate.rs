//! The Cate example (`examples/cate`): a game written in inufuto's Cate, compiled to
//! `game.bin` by Cate85, Asm85 and LinkBE, and put in a cart by `cate.s`. The committed
//! `game.bin` is assembled into the cart and played under the console's BIOS when its dumps
//! are found, otherwise the open BIOS (boot::launch): the screen must hold the frame and the
//! box, and the D-pad must move the box. When `GCS_CATE` names a folder holding Cate85.exe,
//! cate85.lib, Asm85.exe and LinkBE.exe (they need the .NET 8 runtime), `game.c` is built
//! again, and the result must be the committed `game.bin`.

#[path = "../../gc-studio/tests/boot/mod.rs"]
mod boot;

use std::path::{Path, PathBuf};

use gc_core::bus::button;

/// game.c's variables, where LinkBE put them (its `game.symbols.txt`).
const BOX_X: u16 = 0xE000;
const BOX_ROW: u16 = 0xE001;
const MOVES: u16 = 0xE002;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/cate")
}

fn cart() -> Vec<u8> {
    let src = std::fs::read_to_string(dir().join("cate.s")).unwrap();
    let load = |name: &str| std::fs::read(dir().join(name)).map_err(|e| e.to_string());
    let out = gc_asm::assemble("cate.s", &src, &load).unwrap_or_else(|e| panic!("{e:?}"));
    gcs::build::cart(&out).unwrap()
}

/// What the LCD should show: the frame, and the box at `x`, 4 x `row`.
fn check_screen(sys: &gc_core::System, x: usize, row: usize) {
    let pal = gc_core::system::lcd_palette(sys.peek(gc_core::regs::LCDC));
    let fb = sys.framebuffer();
    for py in 0..160 {
        for px in 0..200 {
            let frame = px == 0 || px == 199 || py == 0 || py == 159;
            let boxed = (x..x + 8).contains(&px) && (4 * row..4 * row + 8).contains(&py);
            let pen = if frame || boxed { 3 } else { 0 };
            assert_eq!(fb[py * 200 + px], pal[pen], "pixel ({px},{py}), the box at ({x},{row})");
        }
    }
}

fn frames(sys: &mut gc_core::System, n: u32, buttons: u16) {
    sys.input_mut().buttons = buttons;
    for _ in 0..n {
        sys.run_frame();
    }
    sys.input_mut().buttons = 0;
}

#[test]
fn the_cate_game_draws_and_moves_its_box() {
    let rom = cart();
    let loc = gc_pack::verify(&rom).unwrap();
    assert_eq!(loc.header.name_str(), "BOX");
    let mut sys = boot::launch(&rom, |_| {});
    frames(&mut sys, 30, 0);
    assert_eq!((sys.peek(BOX_X), sys.peek(BOX_ROW), sys.peek(MOVES)), (96, 19, 0));
    check_screen(&sys, 96, 19);

    frames(&mut sys, 20, button::RIGHT);
    let x = usize::from(sys.peek(BOX_X));
    assert!((110..=120).contains(&x), "the box should have moved about 20 pixels right, to {x}");
    assert_eq!(usize::from(sys.peek(MOVES)), x - 96);
    frames(&mut sys, 2, 0);
    check_screen(&sys, x, 19);

    // Up stops at row 1, under the frame's top line; Left at column 1, beside its edge.
    frames(&mut sys, 60, button::UP);
    frames(&mut sys, 150, button::LEFT);
    assert_eq!((sys.peek(BOX_X), sys.peek(BOX_ROW)), (1, 1));
    frames(&mut sys, 2, 0);
    check_screen(&sys, 1, 1);
    frames(&mut sys, 60, button::DOWN);
    assert_eq!(sys.peek(BOX_ROW), 37);
    frames(&mut sys, 2, 0);
    check_screen(&sys, 1, 37);
}

/// Runs a tool from the Cate folder in `work`, failing the test on a non-zero exit.
fn run(tool: &Path, work: &Path, args: &[&str]) {
    let out = std::process::Command::new(tool).args(args).current_dir(work).output().unwrap_or_else(|e| panic!("{}: {e}", tool.display()));
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{} {args:?} failed:\n{text}", tool.display());
}

#[test]
fn game_bin_is_what_cate_builds() {
    let Some(tools) = std::env::var_os("GCS_CATE").map(PathBuf::from) else {
        eprintln!("skipped: set GCS_CATE to a folder holding Cate85.exe, cate85.lib, Asm85.exe and LinkBE.exe");
        return;
    };
    let work = std::env::temp_dir().join(format!("gcs-cate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    for f in ["game.c", "crt0.asm", "glue.asm"] {
        std::fs::copy(dir().join(f), work.join(f)).unwrap();
    }
    run(&tools.join("Cate85.exe"), &work, &["game.c"]);
    for f in ["crt0.asm", "game.asm", "glue.asm"] {
        run(&tools.join("Asm85.exe"), &work, &[f]);
    }
    let lib = tools.join("cate85.lib");
    run(&tools.join("LinkBE.exe"), &work, &["game.bin", "5000", "E000", "crt0.obj", "game.obj", "glue.obj", lib.to_str().unwrap()]);
    let built = std::fs::read(work.join("game.bin")).unwrap();
    let symbols = std::fs::read_to_string(work.join("game.symbols.txt")).unwrap();
    let _ = std::fs::remove_dir_all(&work);
    for (name, at) in [("BOXX_", BOX_X), ("BOXROW_", BOX_ROW), ("MOVES_", MOVES)] {
        let line = symbols.lines().find(|l| l.split_whitespace().next() == Some(name)).unwrap_or_else(|| panic!("{name} isn't in the symbols:\n{symbols}"));
        assert_eq!(line.split_whitespace().nth(1), Some(format!("{at:04X}").as_str()), "{name}");
    }
    assert!(built == std::fs::read(dir().join("game.bin")).unwrap(), "game.c builds to a different game.bin: copy the new one into examples/cate");
}
