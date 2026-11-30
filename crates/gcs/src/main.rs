//! `gcs`: Game.com studio command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  gcs cartinfo [ROM...]     header fields and both security checks
                            (default: every .tgc in the emulator's Roms/)
  gcs asm SRC [-o OUT]      assemble SRC into a cart (default: out/<name>.tgc), plus a
                            .sym file of labels beside it
  gcs hello [OUT]           write the phase 0 hello ROM (default: out/hello.tgc)
  gcs calib [OUT]           write the phase 2 calibration ROM (default: out/calib.tgc)
  gcs demo [OUT]            write the engine demo (default: out/demo.tgc)";

/// Commercial carts, used as default test input. Not shipped, not committed.
pub fn default_roms_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Game.com Recomp/Roms")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("cartinfo") => cartinfo(&args[1..]),
        Some("asm") => asm(&args[1..]),
        Some("hello") => rom(args.get(1).map_or("out/hello.tgc", String::as_str), gcs::hello::rom),
        Some("demo") => rom(args.get(1).map_or("out/demo.tgc", String::as_str), gcs::demo::rom),
        Some("calib") => rom(args.get(1).map_or("out/calib.tgc", String::as_str), gcs::calib::rom),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

/// Write one of the built-in ROMs.
fn rom(out: &str, build: fn() -> Vec<u8>) -> ExitCode {
    match write(Path::new(out), &build()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn asm(args: &[String]) -> ExitCode {
    let (src, out) = match args {
        [src] => (src, None),
        [src, o, out] if o == "-o" => (src, Some(out)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let src = Path::new(src);
    let out = out.map_or_else(
        || Path::new("out").join(src.file_stem().unwrap_or_default()).with_extension("tgc"),
        PathBuf::from,
    );
    let text = match std::fs::read_to_string(src) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {e}", src.display());
            return ExitCode::FAILURE;
        }
    };
    // Included files are found relative to the source file.
    let dir = src.parent().unwrap_or(Path::new(""));
    let loader = |name: &str| std::fs::read(dir.join(name)).map_err(|e| e.to_string());
    let output = match gc_asm::assemble(&src.display().to_string(), &text, &loader) {
        Ok(o) => o,
        Err(errors) => {
            for e in &errors {
                eprintln!("{e}");
            }
            return ExitCode::FAILURE;
        }
    };
    let result = gcs::build::cart(&output).and_then(|rom| {
        write(&out, &rom)?;
        write(&out.with_extension("sym"), gcs::build::symbol_file(&output).as_bytes())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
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
