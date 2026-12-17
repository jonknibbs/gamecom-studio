//! Every commercial cart must pass both security checks, which pins down the
//! header layout and the check-2 address space (offsets from the header).
//! Reads the carts in `GC_ROM_DIR` (the developer's own dumps, never committed), or the
//! emulator checkout's `Roms` folder beside this repo; skips when neither is there.

use std::path::{Path, PathBuf};

#[test]
fn all_commercial_carts_verify() {
    let dir = match std::env::var_os("GC_ROM_DIR") {
        Some(d) => PathBuf::from(d),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Game.com Recomp/Roms"),
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("skipped: no {}", dir.display());
        return;
    };
    let mut checked = 0;
    let mut failures = Vec::new();
    for p in entries.filter_map(|e| e.ok().map(|e| e.path())) {
        if p.extension().is_none_or(|e| e != "tgc") {
            continue;
        }
        let image = std::fs::read(&p).unwrap();
        checked += 1;
        match gc_pack::verify(&image) {
            Ok(loc) => {
                // Re-encoding the parsed header must reproduce the bytes exactly.
                let raw = &image[loc.file_offset..loc.file_offset + gc_pack::HEADER_LEN];
                assert_eq!(&loc.header.to_bytes()[..0x1D], &raw[..0x1D], "{}", p.display());
            }
            Err(e) => failures.push(format!("{}: {e}", p.display())),
        }
    }
    assert!(checked >= 22, "only {checked} carts found");
    assert!(failures.is_empty(), "{failures:#?}");
}
