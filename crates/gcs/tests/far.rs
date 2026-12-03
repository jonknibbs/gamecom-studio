//! `farcall`, `farmap` and macros, run under the real BIOS (skipped without it).
//! Two routines sit at the same address, 6000, in banks $26 and $27: only a farcall that
//! maps the right bank each time adds up to the right count. MMU3 must be back to the
//! caller's bank after both, and `farmap` must map a table at 8000 through MMU4.

const SOURCE: &str = r#"
        .title "FARTEST"
        .org $E000
count:     .ds 1
mmu_after: .ds 1
from_table: .ds 1
done:      .ds 1

        .macro bump var, n      ; var += n, through r0
        mov r0, \var
        add r0, #\n
        mov \var, r0
        .endm

        .bank $20
        .org $4020
entry:  cmp r2, #0
        br z, start
        ret
start:  di
        mov MMU3, #bank(keep)   ; the caller's own data bank, which farcall must restore
        clr r0
        mov count, r0
        mov done, r0
        farcall add_one
        farcall add_two
        farcall add_one
        bump count, 4
        mov r0, MMU3
        mov mmu_after, r0
        farmap table
        mov r0, table
        mov from_table, r0
        mov r0, #1
        mov done, r0
.idle:  br .idle

        .bank $21
        .org $6000
keep:   .db $AA

        .bank $26
        .org $6000
add_one: bump count, 1
        ret

        .bank $27
        .org $6000
add_two: bump count, 2
        ret

        .bank $28
        .org $8000
table:  .db $5A
"#;

#[test]
fn farcall_farmap_and_macros_run() {
    let no_files = |n: &str| Err(format!("no file {n}"));
    let out = gc_asm::assemble("far.s", SOURCE, &no_files).unwrap_or_else(|e| panic!("{e:?}"));
    let sym = |n: &str| out.symbols.iter().find(|(s, _)| s == n).unwrap().1.clone();
    assert_eq!((sym("add_one").value, sym("add_one").bank), (0x6000, Some(0x26)));
    assert_eq!((sym("add_two").value, sym("add_two").bank), (0x6000, Some(0x27)));
    let rom = gcs::build::cart(&out).unwrap();
    gc_pack::verify(&rom).unwrap();

    let Some(dir) = gc_core::bios::default_rom_dir().filter(|d| d.is_dir()) else { return };
    let Ok(bios) = gc_core::Bios::find_in_dir(&dir) else { return };
    let mut sys = gc_core::System::new(bios);
    sys.insert_cart(0, gc_core::Cart::from_bytes(&rom).unwrap());
    let frames = |sys: &mut gc_core::System, n| (0..n).for_each(|_| _ = sys.run_frame());
    frames(&mut sys, 700);
    sys.input_mut().set_stylus_pixel(30, 40); // the cart's icon in the BIOS menu
    frames(&mut sys, 30);
    sys.input_mut().stylus = None;
    frames(&mut sys, 400);

    let ram = |n: &str| sys.peek(sym(n).value as u16);
    assert_eq!(ram("done"), 1, "the cart didn't finish");
    assert_eq!(ram("count"), 1 + 2 + 1 + 4);
    assert_eq!(ram("mmu_after"), 0x21);
    assert_eq!(ram("from_table"), 0x5A);
    assert_eq!(sys.peek(gc_core::regs::MMU4), 0x28);
}
