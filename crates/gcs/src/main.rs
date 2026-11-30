//! `gcs`: Game.com studio command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  gcs cartinfo [ROM...]     header fields and both security checks
                            (default: every .tgc in the emulator's Roms/)
  gcs hello [OUT]           write the phase 0 hello ROM (default: out/hello.tgc)";

/// Commercial carts, used as default test input. Not shipped, not committed.
pub fn default_roms_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Game.com Recomp/Roms")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("cartinfo") => cartinfo(&args[1..]),
        Some("hello") => hello(args.get(1).map_or("out/hello.tgc", String::as_str)),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn hello(out: &str) -> ExitCode {
    let out = Path::new(out);
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Err(e) = std::fs::create_dir_all(dir) {
            eprintln!("{}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
    }
    match std::fs::write(out, gcs::hello::rom()) {
        Ok(()) => {
            println!("wrote {}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", out.display());
            ExitCode::FAILURE
        }
    }
}

fn cartinfo(paths: &[String]) -> ExitCode {
    let paths: Vec<PathBuf> = if paths.is_empty() {
        let mut v: Vec<PathBuf> = std::fs::read_dir(default_roms_dir())
            .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        v.retain(|p| p.extension().is_some_and(|e| e == "tgc"));
        v.sort();
        v
    } else {
        paths.iter().map(PathBuf::from).collect()
    };
    let mut failures = 0;
    for p in &paths {
        let file = p.file_name().unwrap_or_default().to_string_lossy();
        let image = match std::fs::read(p) {
            Ok(b) => b,
            Err(e) => {
                println!("{file}: {e}");
                failures += 1;
                continue;
            }
        };
        match gc_pack::verify(&image) {
            Ok(loc) => {
                let h = &loc.header;
                println!(
                    "ok   {:<9} id {:04X} entry {:02X}:{:04X} flags {:02X} icon {:?} @{:X} {}K  {file}",
                    h.name_str(),
                    h.program_id,
                    h.entry_bank,
                    h.entry_addr,
                    h.flags,
                    h.icon,
                    loc.file_offset,
                    image.len() / 1024,
                );
            }
            Err(e) => {
                failures += 1;
                println!("FAIL {e}  {file}");
            }
        }
    }
    if failures > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
