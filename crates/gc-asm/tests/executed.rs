//! gc-asm against the code the commercial carts actually run.
//!
//! Each cart boots under the real BIOS, is launched from the menu and is played by a
//! fixed button schedule. Every instruction executed is recorded once, by where its bytes
//! live (internal ROM, kernel offset, cart file offset or RAM), decoded under the mapping
//! in force when it ran, and must reassemble to identical bytes. Unlike the static walk
//! this reaches every bank and interrupt handlers.

use std::collections::BTreeMap;
use std::path::Path;

use gc_core::cpu::{Instr, decode, disasm};
use gc_core::memory::BankSource;
use gc_core::{Bios, Cart, System, button};

mod common;

/// Frames to run each cart. It is launched at frame 700 and running from about 950.
const FRAMES: u64 = 4000;
/// Buttons pressed in turn once the cart runs, each for 8 frames every 40. Pause twice so
/// the game is not left paused; Menu and Power are left out (they leave the cart).
const SCHEDULE: [u16; 14] = [
    button::A,
    button::A,
    button::RIGHT,
    button::UP,
    button::A,
    button::LEFT,
    button::DOWN,
    button::B,
    button::PAUSE,
    button::PAUSE,
    button::C,
    button::D,
    button::RIGHT | button::A,
    button::B,
];

/// Where an instruction's bytes live.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Loc {
    Internal(u16),
    Kernel(u32),
    /// Cart (by name) and file offset.
    Cart(String, usize),
    /// RAM code belongs to the cart that put it there.
    Ram(String, u16),
}

fn input(sys: &mut System, frame: u64) {
    let input = sys.input_mut();
    input.buttons = 0;
    input.stylus = None;
    if (700..730).contains(&frame) {
        input.set_stylus_pixel(30, 40); // the BIOS menu's cartridge icon
    } else if frame >= 1000 {
        let t = frame - 1000;
        if t % 40 < 8 {
            input.buttons = SCHEDULE[(t / 40) as usize % SCHEDULE.len()];
        }
        // Touch-driven carts: tap around the screen every 7 s.
        if t % 420 >= 200 && t % 420 < 208 {
            let k = (t / 420) as u32;
            input.set_stylus_pixel(20 + (k * 47) % 160, 20 + (k * 31) % 120);
        }
    }
}

/// Run one cart and return each executed instruction once.
fn run(bios: Bios, name: &str, file: &[u8]) -> BTreeMap<Loc, Instr> {
    let mut sys = System::new(bios);
    sys.insert_cart(0, Cart::from_bytes(file).expect("cart loads"));
    let mut seen_kernel = vec![false; 0x4_0000];
    let mut seen_cart = vec![false; file.len()];
    let mut seen_ram = vec![false; 0x1_0000];
    let mut seen_internal = vec![false; 0x1000];
    let mut out = BTreeMap::new();
    let mut frame = sys.frame();
    input(&mut sys, frame);
    while sys.frame() < FRAMES {
        if sys.frame() != frame {
            frame = sys.frame();
            input(&mut sys, frame);
        }
        let pc = sys.cpu().pc;
        let loc = match pc {
            0x1000..=0x1FFF => {
                let o = (pc - 0x1000) as usize;
                (!seen_internal[o]).then(|| {
                    seen_internal[o] = true;
                    Loc::Internal(pc)
                })
            }
            0x2000..=0x9FFF => {
                let bank = sys.bus().banks()[((pc - 0x2000) >> 13) as usize];
                let index = bank.offset as usize + (pc & 0x1FFF) as usize;
                match bank.source {
                    BankSource::Kernel => (!seen_kernel[index]).then(|| {
                        seen_kernel[index] = true;
                        Loc::Kernel(index as u32)
                    }),
                    BankSource::Cart(slot) => {
                        let cart = sys.bus().carts()[slot].as_ref().expect("mapped cart");
                        cart.file_offset(index).and_then(|o| {
                            (!seen_cart[o]).then(|| {
                                seen_cart[o] = true;
                                Loc::Cart(name.to_owned(), o)
                            })
                        })
                    }
                }
            }
            _ => (!seen_ram[pc as usize]).then(|| {
                seen_ram[pc as usize] = true;
                Loc::Ram(name.to_owned(), pc)
            }),
        };
        // Decode before stepping, under the mapping the instruction runs with.
        let instr = loc.as_ref().map(|_| decode(pc, |a| sys.peek(a)));
        let info = sys.step();
        // An interrupt taken first means `pc` did not run this step; it will be seen again.
        if let (Some(loc), Some(instr)) = (loc, instr) {
            if !info.halted && info.took_interrupt.is_none() {
                out.insert(loc, instr);
            } else {
                match loc {
                    Loc::Internal(a) => seen_internal[(a - 0x1000) as usize] = false,
                    Loc::Kernel(o) => seen_kernel[o as usize] = false,
                    Loc::Cart(_, o) => seen_cart[o] = false,
                    Loc::Ram(_, a) => seen_ram[a as usize] = false,
                }
            }
        }
    }
    out
}

#[test]
fn executed_code_reassembles_identically() {
    let Some(dir) = common::rom_dir() else {
        eprintln!("skipped: no ROM dir");
        return;
    };
    let Ok(bios) = Bios::find_in_dir(&dir) else {
        eprintln!("skipped: no BIOS");
        return;
    };
    let mut carts: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "tgc"))
        .collect();
    carts.sort();

    let short = |p: &Path| p.file_stem().unwrap().to_string_lossy().chars().take(24).collect::<String>();
    let runs: Vec<(String, BTreeMap<Loc, Instr>)> = std::thread::scope(|s| {
        let handles: Vec<_> = carts
            .iter()
            .map(|path| {
                let bios = bios.clone();
                let name = short(path);
                s.spawn(move || {
                    let file = std::fs::read(path).unwrap();
                    let code = run(bios, &name, &file);
                    (name, code)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    // The BIOS runs in every cart's run; count each location once overall.
    let mut all: BTreeMap<Loc, Instr> = BTreeMap::new();
    for (name, code) in &runs {
        let own = code.keys().filter(|l| matches!(l, Loc::Cart(..) | Loc::Ram(..))).count();
        let ram = code.keys().filter(|l| matches!(l, Loc::Ram(..))).count();
        println!("{name:24} {own:6} cart instructions ({ram} in RAM)");
        all.extend(code.iter().map(|(l, i)| (l.clone(), *i)));
    }
    let bios_count = all.keys().filter(|l| matches!(l, Loc::Internal(_) | Loc::Kernel(_))).count();
    println!("{:24} {bios_count:6} BIOS instructions", "BIOS (internal + kernel)");

    let mut tally = common::Tally::new();
    for (loc, i) in &all {
        let text = disasm(i);
        if text.starts_with("db ") || text.contains('?') {
            continue; // an opcode the CPU treats as unknown; nothing to reassemble
        }
        let source = match loc {
            Loc::Internal(_) => "internal".to_owned(),
            Loc::Kernel(o) => format!("kernel {o:05X}"),
            Loc::Cart(n, o) => format!("{n} {o:06X}"),
            Loc::Ram(n, _) => format!("{n} RAM"),
        };
        tally.check(i, &source);
    }
    tally.report("executed code");
}
