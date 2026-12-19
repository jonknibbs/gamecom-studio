//! The open BIOS (phase 8, `bios/bios.s`): studio games run under it with no BIOS dumps
//! present, and play as they do under the console's BIOS (compared when the dumps are there).

mod common;

use common::{open_bios, real_bios};
use gc_core::bus::BankSource;
use gc_core::{Bios, Cart, System, button};

fn example(name: &str) -> gc_studio::Build {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
    gc_studio::build(&gc_studio::DirFiles(dir)).unwrap_or_else(|f| panic!("{name}: {:?}", f.errors))
}

const EXAMPLES: [&str; 6] = ["demo", "platformer", "shmup", "scroller", "quest", "adventure"];

/// Power on with `rom` in slot 1 and run to the moment the cart is entered with r2 = 0 (run),
/// tapping the menu's Cartridge icon on the way (the open BIOS has no menu and ignores it).
/// Returns the frame it got there.
fn to_run(bios: Bios, rom: &[u8]) -> (System, u64) {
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
            let f = sys.frame();
            return (sys, f);
        }
    }
}

/// The frames after the run message, with some input on the way.
fn play(sys: &mut System) -> Vec<Vec<u8>> {
    let mut shots = vec![];
    for f in 0..400 {
        sys.input_mut().buttons = match f {
            60..120 => button::RIGHT,
            120..126 | 200..206 => button::A,
            140..190 => button::DOWN | button::LEFT,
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
fn every_example_runs_with_no_bios_dumps() {
    for name in EXAMPLES {
        let b = example(name);
        let (mut sys, at) = to_run(open_bios(), &b.rom);
        assert_eq!(at, 0, "{name}: the open BIOS runs the cart at once");
        let ticks = b.label("ticks").unwrap();
        let before = sys.peek(ticks);
        for _ in 0..60 {
            sys.run_frame();
        }
        let moved = sys.peek(ticks).wrapping_sub(before);
        assert!((55..=65).contains(&moved), "{name}: the engine's tick ran {moved} times in 60 frames");
        assert_eq!(sys.frame_owner(), gc_core::presentation::FrameOwner::Cartridge, "{name}");
        assert!(sys.framebuffer().iter().any(|&p| p != sys.framebuffer()[0]), "{name}: it drew something");
    }
}

#[test]
fn examples_play_the_same_under_both_bioses() {
    let Some(real) = real_bios() else { return };
    let mut real = Some(real);
    for name in EXAMPLES {
        let b = example(name);
        let bios = real.take().unwrap_or_else(|| real_bios().unwrap());
        let (mut a, _) = to_run(bios, &b.rom);
        let (mut o, _) = to_run(open_bios(), &b.rom);
        // The open BIOS gets there sooner: start it from the same frame and cycle, so the
        // engine's tick falls at the same points in each frame.
        o.test_set_frame(a.frame());
        o.test_set_cycles(a.cycles());
        let (sa, so) = (play(&mut a), play(&mut o));
        assert!(sa.windows(2).filter(|w| w[0] != w[1]).count() > 5, "{name}: the game moved");
        for (i, (x, y)) in sa.iter().zip(&so).enumerate() {
            let diff = x.iter().zip(y).filter(|(p, q)| p != q).count();
            assert_eq!(diff, 0, "{name}: {diff} pixels differ {} frames after the run message", 20 * (i + 1));
        }
    }
}

/// A cart that calls service $4C for the ids in its table (r2 = $40 + the call's index) and
/// stores what came back: the address (word) and carry (byte), at E000 + 3 per call.
fn record_cart(ids: &[u16]) -> Vec<u8> {
    let table: Vec<String> = ids.iter().map(|i| format!("${i:04X}")).collect();
    let src = format!(
        r#"
        .title "RECORDS"
COUNT = {}
        .org $E000
results: .ds 3 * COUNT
done:    .ds 1
        .org $4020
entry:  cmp r2, #0
        br z, start
        ret
start:  di
        movw rr8, #ids
        movw rr10, #results
        mov r5, #0
.next:  movw rr0, @rr8
        addw rr8, #2
        mov r2, r5
        add r2, #$40
        pushw rr8
        pushw rr10
        push r5
        call .svc
        pop r5
        popw rr10
        popw rr8
        clr r3
        br nc, .nc
        mov r3, #1
.nc:    mov (rr10)+, r0
        mov (rr10)+, r1
        mov (rr10)+, r3
        inc r5
        cmp r5, #COUNT
        br nz, .next
        mov r0, #1
        mov done, r0
.idle:  br .idle
.svc:   pushw rr6
        mov r7, #$4C
        jmp $20F1
ids:    .dw {}
"#,
        ids.len(),
        table.join(", ")
    );
    let no_files = |n: &str| Err(format!("no file {n}"));
    let out = gc_asm::assemble("records.s", &src, &no_files).unwrap_or_else(|e| panic!("{e:?}"));
    gc_studio::cart::cart(&out).unwrap()
}

/// Run the record cart; the results as (address, carry) per call, and the battery RAM's records.
fn records(bios: Bios, ids: &[u16]) -> (Vec<(u16, bool)>, Vec<u8>) {
    let (mut sys, _) = to_run(bios, &record_cart(ids));
    for _ in 0..10 {
        sys.run_frame();
    }
    let n = ids.len() as u16;
    assert_eq!(sys.peek(0xE000 + 3 * n), 1, "the cart finished");
    let res = (0..n)
        .map(|i| {
            let a = 0xE000 + 3 * i;
            (u16::from_be_bytes([sys.peek(a), sys.peek(a + 1)]), sys.peek(a + 2) == 1)
        })
        .collect();
    (res, (0xFC60..0xFEE0).map(|a| sys.peek(a)).collect())
}

/// The first three bytes (id and the caller's r2) of each record.
fn headers(ram: &[u8]) -> Vec<[u8; 3]> {
    ram.chunks(64).map(|r| [r[0], r[1], r[2]]).collect()
}

#[test]
fn save_records_as_the_console_keeps_them() {
    // Make three records, then find the middle one again: the records are kept most recently
    // used first, and the data always comes back at FC63.
    let ids = [0x1234, 0x5678, 0x9ABC, 0x5678];
    let (res, ram) = records(open_bios(), &ids);
    assert_eq!(res, [(0xFC63, true), (0xFC63, true), (0xFC63, true), (0xFC63, false)]);
    let h = headers(&ram);
    assert_eq!(h[..4], [[0x56, 0x78, 0x41], [0x9A, 0xBC, 0x42], [0x12, 0x34, 0x40], [0, 0, 0]]);
    assert!(ram[64 + 3..128].iter().all(|&b| b == 0xFF), "a new record's data is all FF");

    // The same under the console's BIOS, when it's there (its battery RAM starts empty too).
    // It leaves a new record's data partly as it was, which the engine's checksum covers.
    if let Some(real) = real_bios() {
        let (real_res, real_ram) = records(real, &ids);
        assert_eq!(real_res, res);
        assert_eq!(headers(&real_ram), h);
    }

    // When all ten are taken, an eleventh game pushes the least recently used one out.
    let ids: Vec<u16> = (1..=11).collect();
    let (res, ram) = records(open_bios(), &ids);
    assert!(res.iter().all(|&r| r == (0xFC63, true)));
    let h = headers(&ram);
    assert_eq!(h[0], [0x00, 0x0B, 0x4A]);
    assert_eq!(h[9], [0x00, 0x02, 0x41], "id 1 is gone");
}

#[test]
fn the_clock_counts_seconds_into_days_months_and_years() {
    // Start the clock a second before midnight on 28 February 2004 (a leap year) and on
    // 31 December, and let one second pass.
    for (start, after) in [([4, 2, 28, 23, 59, 59], [4, 2, 29, 0, 0, 0]), ([5, 12, 31, 23, 59, 59], [6, 1, 1, 0, 0, 0])] {
        let (mut sys, _) = to_run(open_bios(), &example("demo").rom);
        for (i, v) in start.iter().enumerate() {
            sys.poke(0x0124 + i as u16, *v);
        }
        for _ in 0..62 {
            sys.run_frame();
        }
        let now: Vec<u8> = (0x0124..0x012A).map(|a| sys.peek(a)).collect();
        assert_eq!(now, after);
    }
}


/// At power-on the open BIOS writes an empty, signed store (`E000`, `F3FC`) when battery RAM
/// isn't signed, as the console's BIOS does at a cold boot, so the two start alike; a signed
/// store is left as it is, and so are the save records.
#[test]
fn power_on_writes_an_empty_signed_store() {
    let store = |sys: &System| -> Vec<u8> { (0xE000..0xE004).chain(0xF3FC..0xF400).map(|a| sys.peek(a)).collect() };
    let empty = [0xF0, 0, 0, 0xFF, 0xAA, 0xAA, 0xAA, 0xAA];

    let mut sys = System::new(open_bios());
    sys.poke(0xFC60, 0x5A);
    for _ in 0..10 {
        sys.run_frame();
    }
    assert_eq!(store(&sys), empty, "unsigned: an empty store, signed");
    assert_eq!(sys.peek(0xFC60), 0x5A, "the save records are left alone");

    let mut sys = System::new(open_bios());
    let held = [0xF0, 0x00, 0x01, 0x42, 0xFF];
    for (i, &v) in held.iter().enumerate() {
        sys.poke(0xE000 + i as u16, v);
    }
    for a in 0xF3FC..0xF400 {
        sys.poke(a, 0xAA);
    }
    for _ in 0..10 {
        sys.run_frame();
    }
    let kept: Vec<u8> = (0xE000..0xE005).map(|a| sys.peek(a)).collect();
    assert_eq!(kept, held, "signed: the store is kept");

    // The console's BIOS, at a cold boot, leaves the same at its menu.
    if let Some(real) = real_bios() {
        let mut sys = System::new(real);
        for _ in 0..700 {
            sys.run_frame();
        }
        assert_eq!(store(&sys), empty, "the console's BIOS's store at a cold boot");
    }
}
