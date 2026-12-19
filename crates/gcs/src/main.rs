//! `gcs`: GC COMplete Studio command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  gcs cartinfo [ROM...]     header fields and both security checks
                            (default: every .tgc in $GC_ROM_DIR)
  gcs asm [--tiger] SRC [-o OUT]
                            assemble SRC into a cart (default: out/<name>.tgc), plus a
                            .sym file of labels beside it; --tiger reads Tiger's ASM8521
                            dialect, whose source writes its own header
  gcs img [-o OUT] [--png] PICTURE...
                            pack pictures (PNG, JPEG, Aseprite) into one image bank for an
                            assembly game: OUT (default out/img.bin, 16 KiB, to .incbin)
                            and OUT.s, constants for where each went; --png also writes
                            OUT.png to look at. PICTURE is FILE, FILE@WxH (a sheet cut into
                            frames) or NAME=FILE[@WxH]
  gcs hello [OUT]           write the phase 0 hello ROM (default: out/hello.tgc)
  gcs calib [OUT]           write the phase 2 calibration ROM (default: out/calib.tgc)
  gcs fetchcal [OUT]        write the fetch-timing ROM: does reading cart ROM cost the CPU
                            extra cycles? (default: out/fetchcal.tgc)
  gcs demo [OUT]            write the engine demo (default: out/demo.tgc)
  gcs bios [DIR]            write the open BIOS, open-internal.bin and open-kernel.bin
                            (default: out/bios/), for emulators to load in place of dumps
  gcs studio build DIR [-o OUT]
                            compile a studio project (default: DIR/build/<name>.tgc),
                            plus .sym, .map (JSON) and the generated .s beside it";

/// The folder `gcs cartinfo` checks when given no carts: `GC_ROM_DIR`, or in a development
/// checkout the `Roms` folder beside the emulator's, as gc-core looks for it. The carts there
/// are the user's own and are never shipped or committed.
pub fn default_roms_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("GC_ROM_DIR") {
        return Some(PathBuf::from(dir));
    }
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Game.com Recomp/Roms");
    dev.is_dir().then_some(dev)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("cartinfo") => cartinfo(&args[1..]),
        Some("asm") => asm(&args[1..]),
        Some("img") => img(&args[1..]),
        Some("hello") => rom(args.get(1).map_or("out/hello.tgc", String::as_str), gcs::hello::rom),
        Some("demo") => rom(args.get(1).map_or("out/demo.tgc", String::as_str), gcs::demo::rom),
        Some("studio") if args.get(1).map(String::as_str) == Some("build") => studio_build(&args[2..]),
        Some("bios") => bios(Path::new(args.get(1).map_or("out/bios", String::as_str))),
        Some("calib") => rom(args.get(1).map_or("out/calib.tgc", String::as_str), gcs::calib::rom),
        Some("fetchcal") => rom(args.get(1).map_or("out/fetchcal.tgc", String::as_str), gcs::fetchcal::rom),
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

fn bios(dir: &Path) -> ExitCode {
    let img = gc_studio::bios::images();
    for (name, data) in [("open-internal.bin", &img.internal), ("open-kernel.bin", &img.kernel)] {
        if let Err(e) = write(&dir.join(name), data) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn studio_build(args: &[String]) -> ExitCode {
    let (dir, out) = match args {
        [dir] => (dir, None),
        [dir, o, out] if o == "-o" => (dir, Some(out)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let dir = Path::new(dir);
    let name = std::fs::canonicalize(dir)
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "game".into());
    let out = out.map_or_else(|| dir.join("build").join(&name).with_extension("tgc"), PathBuf::from);
    let built = gc_studio::build(&gc_studio::DirFiles(dir.to_path_buf()));
    let b = match built {
        Ok(b) => b,
        Err(f) => {
            for w in &f.warnings {
                eprintln!("warning: {w}");
            }
            for e in &f.errors {
                eprintln!("error: {e}");
            }
            return ExitCode::FAILURE;
        }
    };
    for w in &b.warnings {
        eprintln!("warning: {w}");
    }
    let result = write(&out, &b.rom)
        .and_then(|()| write(&out.with_extension("sym"), b.sym.as_bytes()))
        .and_then(|()| write(&out.with_extension("map"), b.map.as_bytes()))
        .and_then(|()| write(&out.with_extension("s"), b.source.as_bytes()))
        .and_then(|()| {
            // Scenes with props: their backgrounds as the cart has them, for checking.
            let dir = out.parent().unwrap_or(Path::new(".")).join("baked");
            b.baked.iter().try_for_each(|(id, px)| write(&dir.join(format!("{id}.png")), &gc_studio::image::encode_png(px, false)))
        });
    match result {
        Ok(()) => {
            println!("{}", b.summary);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn img(args: &[String]) -> ExitCode {
    let (mut out, mut png, mut specs) = (PathBuf::from("out/img.bin"), false, vec![]);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => match it.next() {
                Some(o) => out = PathBuf::from(o),
                None => specs.clear(),
            },
            "--png" => png = true,
            _ => specs.push(a),
        }
    }
    if specs.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let pictures: Result<Vec<_>, String> = specs
        .iter()
        .map(|s| {
            let spec = gcs::img::Spec::parse(s)?;
            let data = std::fs::read(&spec.path).map_err(|e| format!("{}: {e}", spec.path))?;
            gcs::img::load(&spec, &data)
        })
        .collect();
    let result = pictures.and_then(|p| gcs::img::pack(&p)).and_then(|bank| {
        for w in &bank.warnings {
            eprintln!("warning: {w}");
        }
        write(&out, &bank.bin)?;
        write(&out.with_extension("s"), bank.constants.as_bytes())?;
        if png {
            write(&out.with_extension("png"), &gc_studio::image::encode_png(&bank.preview, false))?;
        }
        Ok(())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn asm(args: &[String]) -> ExitCode {
    let (tiger, args) = match args {
        [t, rest @ ..] if t == "--tiger" => (true, rest),
        _ => (false, args),
    };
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
    // Included files are found relative to the source file; Tiger sources name them
    // relative to the folder they're built from, often the source folder's parent.
    let dir = src.parent().unwrap_or(Path::new(""));
    let loader = |name: &str| {
        let up = dir.parent().filter(|_| tiger).map(|d| d.join(name));
        std::fs::read(dir.join(name)).or_else(|e| up.filter(|p| p.exists()).map_or(Err(e), std::fs::read)).map_err(|e| e.to_string())
    };
    let assemble = if tiger { gc_asm::assemble_tiger } else { gc_asm::assemble };
    let output = match assemble(&src.display().to_string(), &text, &loader) {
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
        let mut v: Vec<PathBuf> = default_roms_dir()
            .and_then(|d| std::fs::read_dir(d).ok())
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
