//! Sources in Tiger's ASM8521 dialect (`gc_asm::tiger`): assembled with
//! `gc_asm::assemble_tiger`, packed like `gcs asm --tiger` does (the source's own header,
//! with the checksum and security bytes recomputed), then run under the console's BIOS when
//! its dumps are found, otherwise the open BIOS (boot::launch).

#[path = "../../gc-studio/tests/boot/mod.rs"]
mod boot;

use std::path::{Path, PathBuf};

/// A small program the way Tiger-dialect sources are written: header first, `program` and
/// `data` sections, `equ`, labels without colons, `h`-suffixed hex.
const SOURCE: &str = "\
\t\ttitle\tTiny
\t\ttype\t8521
\t\torg\t4000h
\t\tprogram
\t\tdb\t08h
\t\tdb\t20h
\t\tdw\tEntryPoint
\t\tdb\t00000011b
\t\tdm\t'TigerDMGC'
\t\tdb\t0,0,0\t\t; no icon
\t\tdm\t'TINY     '
\t\tdw\t1234h
\t\tdb\t0\t\t; checksum: recomputed
\t\tdb\t0
\t\tdw\t0
EntryPoint:
\t\tcmp\tr2,#0
\t\tbr\teq,Run
\t\tret
Run
\t\tmov\tMarker,#MAGIC
\t\tmovw\trr4,#Table
\t\tmov\tr0,(rr4)+
\t\tmov\tr1,[rr4]
\t\tmov\tCopy,r0
\t\tmov\tCopy+1,r1
Spin\tbr\tSpin
Table\tdb\t'h','i'
\t\tdata
\t\torg\t0C0h
Marker\tdefs\t1
Copy\tdefs\t2
\t\tif\tCopy .gt. 0FFh
\t\terror\tout of zero page
\t\tendif
MAGIC\tequ\t5Ah
\t\tend
";

#[test]
fn a_tiger_program_writes_its_own_header_and_runs() {
    let out = gc_asm::assemble_tiger("tiny.asm", SOURCE, &|n: &str| Err(format!("no file {n}"))).unwrap_or_else(|e| panic!("{e:?}"));
    let rom = gcs::build::cart(&out).unwrap();
    let loc = gc_pack::verify(&rom).unwrap();
    assert_eq!(loc.header.name_str(), "TINY");
    assert_eq!(loc.header.program_id, 0x1234);
    assert_eq!((loc.header.entry_bank, loc.header.entry_addr), (0x20, 0x4020));
    let mut sys = boot::launch(&rom, |_| {});
    for _ in 0..5 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(0xC0), 0x5A);
    assert_eq!([sys.peek(0xC1), sys.peek(0xC2)], *b"hi");
}

/// Tpot's MIT-licensed homebrew Tetris, when `GCS_TIGER_TETRIS` names its `assembler`
/// folder (the one holding `source/MAIN.ASM`). Packed as its own build does: a 1 MiB cart,
/// each `source/gfx/bankNN.BIN` at file offset `NN * 0x4000`. Writes the cart to the temp
/// folder as `tiger-tetris.tgc`.
#[test]
fn homebrew_tetris_assembles_and_draws() {
    let Some(dir) = std::env::var_os("GCS_TIGER_TETRIS").map(PathBuf::from) else {
        assert!(std::env::var_os("GCS_REQUIRE_ROMS").is_none(), "GCS_REQUIRE_ROMS is set, but GCS_TIGER_TETRIS isn't");
        eprintln!("skipped: set GCS_TIGER_TETRIS to the Tetris source's assembler folder");
        return;
    };
    let rom = tetris(&dir);
    std::fs::write(std::env::temp_dir().join("tiger-tetris.tgc"), &rom).unwrap();
    let loc = gc_pack::verify(&rom).unwrap();
    assert_eq!(loc.header.name_str(), "TetrisTGM");
    let mut sys = boot::launch(&rom, |_| {});
    for _ in 0..300 {
        sys.run_frame();
    }
    let fb = sys.framebuffer();
    assert!(fb.iter().any(|&p| p != fb[0]), "the screen is blank");
}

fn tetris(dir: &Path) -> Vec<u8> {
    let text = std::fs::read_to_string(dir.join("source/MAIN.ASM")).unwrap();
    let load = |n: &str| std::fs::read(dir.join(n)).map_err(|e| e.to_string());
    let mut out = gc_asm::assemble_tiger("source/MAIN.ASM", &text, &load).unwrap_or_else(|e| panic!("{e:?}"));
    const MIB: usize = 0x10_0000;
    out.cart.chip = Some(MIB);
    // The header is at file offset 0x40000 in a 1 MiB cart; the image is header-relative.
    for entry in std::fs::read_dir(dir.join("source/gfx")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().to_ascii_lowercase();
        let Some(Ok(nn)) = name.strip_prefix("bank").map(str::parse::<usize>) else { continue };
        let bytes = std::fs::read(&path).unwrap();
        let at = nn * 0x4000 - 0x40000;
        if out.image.len() < at + bytes.len() {
            out.image.resize(at + bytes.len(), 0);
            out.used.resize(at + bytes.len(), false);
        }
        out.image[at..at + bytes.len()].copy_from_slice(&bytes);
        out.used[at..at + bytes.len()].fill(true);
    }
    gcs::build::cart(&out).unwrap()
}

#[test]
fn a_header_entering_another_bank_is_refused() {
    let src = SOURCE.replacen("\t\tdb\t20h\n", "\t\tdb\t80h\n", 1);
    let out = gc_asm::assemble_tiger("tiny.asm", &src, &|n: &str| Err(format!("no file {n}"))).unwrap();
    assert_eq!(gcs::build::cart(&out).unwrap_err(), "entry bank $80: a cart built here starts in bank $20, with its header");
}
