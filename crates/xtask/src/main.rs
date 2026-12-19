//! The project's own jobs, run with `cargo run -p xtask -- JOB`.
//!
//! `dist`: the portable zip (`docs/release.md`). It builds `gcstudio` and `gcs` with the `dist`
//! profile and the book with mdBook, puts them in one folder with the examples, the licences
//! and a README, zips it as `target/zip/gc-complete-studio-VERSION-windows.zip`, then unzips that
//! copy and builds the demo with its own `gcs`, to show the zip needs nothing else.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The README in the zip; `{version}` becomes the version.
const README: &str = include_str!("../README-zip.txt");

fn main() {
    let job = std::env::args().nth(1).unwrap_or_default();
    let done = match job.as_str() {
        "dist" => dist(),
        _ => Err("usage: cargo run -p xtask -- dist".into()),
    };
    match done {
        Ok(zip) => println!("{}", zip.display()),
        Err(e) => {
            eprintln!("xtask: {e}");
            std::process::exit(1);
        }
    }
}

/// The checkout's top folder.
fn root() -> PathBuf {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    crate_dir.parent().and_then(Path::parent).unwrap_or(crate_dir).to_owned()
}

/// The zip's top folder (and its file's name, with `.zip`).
pub fn name() -> String {
    format!("gc-complete-studio-{VERSION}-windows")
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let what = format!("{cmd:?}");
    let status = cmd.status().map_err(|e| format!("{what}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what} failed ({status})")) }
}

fn dist() -> Result<PathBuf, String> {
    let root = root();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    run(Command::new(&cargo).current_dir(&root).args(["build", "--profile", "dist", "-p", "gc-editor", "-p", "gcs"]))?;
    run(Command::new("mdbook").current_dir(&root).args(["build", "site"])).map_err(|e| format!("{e}: the book needs mdBook (site/README.md)"))?;
    // The examples as git has them: nothing made on the side gets shipped.
    let status = Command::new("git").current_dir(&root).args(["status", "--porcelain", "--untracked-files=all", "--", "examples"]).output().map_err(|e| format!("git: {e}"))?;
    let status = String::from_utf8_lossy(&status.stdout);
    let untracked: Vec<&str> = status.lines().filter(|l| l.starts_with("??")).collect();
    if !untracked.is_empty() {
        return Err(format!("examples/ has files git doesn't know, which would be shipped:\n{}", untracked.join("\n")));
    }
    let bin = root.join("target/dist");
    let files = layout(&root, &bin)?;
    let out = root.join("target/zip");
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let zip = out.join(format!("{}.zip", name()));
    write_zip(&zip, &name(), &files)?;
    check(&zip, &out.join("check"))?;
    Ok(zip)
}

/// Where a file in the zip comes from: a file on disk, or text made here.
#[derive(Debug, PartialEq)]
pub enum Source {
    File(PathBuf),
    Text(String),
}

/// What goes in the zip, by its path inside it: the two programs from `bin`, the book, the
/// examples, the licences (the fonts', and the library's with its credits: the library itself
/// is built into the editor) and the README.
pub fn layout(root: &Path, bin: &Path) -> Result<Vec<(String, Source)>, String> {
    let mut files = vec![];
    for exe in ["gcstudio.exe", "gcs.exe"] {
        let f = bin.join(exe);
        if !f.is_file() {
            return Err(format!("{} isn't built", f.display()));
        }
        files.push((exe.to_owned(), Source::File(f)));
    }
    let book = root.join("site/book");
    if !book.join("index.html").is_file() {
        return Err(format!("the book isn't built in {}", book.display()));
    }
    tree(&book, "book", &mut files)?;
    tree(&root.join("examples"), "examples", &mut files)?;
    files.push(("LICENSE.txt".into(), Source::File(root.join("LICENSE"))));
    for l in ["Inter-OFL.txt", "Bravura-OFL.txt", "Phosphor-LICENSE.txt"] {
        files.push((format!("licences/{l}"), Source::File(root.join("crates/gc-editor/fonts").join(l))));
    }
    files.push(("licences/library-LICENSE.txt".into(), Source::File(root.join("library/LICENSE"))));
    files.push(("licences/library-CREDITS.md".into(), Source::File(root.join("library/CREDITS.md"))));
    files.push(("README.txt".into(), Source::Text(crlf(&README.replace("{version}", VERSION)))));
    Ok(files)
}

/// Windows' line ends, whatever the checkout's were.
fn crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Whether a file or folder of a project belongs in the zip: not what a build writes (`build/`,
/// `out/`, carts and binaries), nor hidden files.
pub fn keep(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !(name.starts_with('.') || lower == "build" || lower == "out" || lower.ends_with(".tgc") || lower.ends_with(".bin"))
}

/// Every file under `dir` that `keep` keeps, as `into/...`, in a steady order.
fn tree(dir: &Path, into: &str, out: &mut Vec<(String, Source)>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if !keep(&name) {
            continue;
        }
        let path = e.path();
        let inside = format!("{into}/{name}");
        if path.is_dir() {
            tree(&path, &inside, out)?;
        } else {
            out.push((inside, Source::File(path)));
        }
    }
    Ok(())
}

/// Write `files` into a zip at `path`, each under the folder `top`.
pub fn write_zip(path: &Path, top: &str, files: &[(String, Source)]) -> Result<(), String> {
    let f = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(false);
    for (name, src) in files {
        let data = match src {
            Source::File(p) => fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?,
            Source::Text(t) => t.clone().into_bytes(),
        };
        z.start_file(format!("{top}/{name}"), opts).map_err(|e| e.to_string())?;
        z.write_all(&data).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Unzip `zip` into `dir` (emptied first).
pub fn unzip(zip: &Path, dir: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(dir);
    let f = fs::File::open(zip).map_err(|e| format!("{}: {e}", zip.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut entry = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else { return Err(format!("a bad name in the zip: {:?}", entry.name())) };
        let to = dir.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = to.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut data = vec![];
        entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
        fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

/// The zip on its own: unzipped away from the checkout, its `gcs` builds its demo.
fn check(zip: &Path, dir: &Path) -> Result<(), String> {
    unzip(zip, dir)?;
    let top = dir.join(name());
    let demo = top.join("examples/demo");
    run(Command::new(top.join("gcs.exe")).arg("studio").arg("build").arg(&demo).arg("-o").arg(dir.join("demo.tgc")))?;
    if !dir.join("demo.tgc").is_file() {
        return Err("the zip's gcs built no cart".into());
    }
    let _ = fs::remove_dir_all(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// What a build writes stays out; a project's own files go in.
    #[test]
    fn builds_and_hidden_files_stay_out() {
        for n in ["build", "Build", "out", "game.tgc", "open-kernel.bin", ".git", ".DS_Store"] {
            assert!(!keep(n), "{n}");
        }
        for n in ["project.json", "scenes", "hero.png", "starfall.s", "builder.json"] {
            assert!(keep(n), "{n}");
        }
    }

    /// The layout from a made-up checkout: the programs, the book, the examples without their
    /// builds, the licences and the README; written to a zip and read back the same.
    #[test]
    fn the_layout_zips_and_unzips() {
        let root = temp("root");
        let bin = root.join("target/dist");
        let put = |p: &str, data: &str| {
            let f = root.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, data).unwrap();
        };
        put("target/dist/gcstudio.exe", "editor");
        put("target/dist/gcs.exe", "cli");
        put("site/book/index.html", "<html>");
        put("site/book/guide/editor.html", "<html>editor");
        put("examples/demo/project.json", "{}");
        put("examples/demo/build/demo.tgc", "cart");
        put("examples/asm/starfall/starfall.s", "; a game");
        put("LICENSE", "MIT");
        for l in ["Inter-OFL.txt", "Bravura-OFL.txt", "Phosphor-LICENSE.txt"] {
            put(&format!("crates/gc-editor/fonts/{l}"), l);
        }
        put("library/LICENSE", "CC0");
        put("library/CREDITS.md", "# Credits");
        let files = layout(&root, &bin).unwrap();
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "gcstudio.exe",
                "gcs.exe",
                "book/guide/editor.html",
                "book/index.html",
                "examples/asm/starfall/starfall.s",
                "examples/demo/project.json",
                "LICENSE.txt",
                "licences/Inter-OFL.txt",
                "licences/Bravura-OFL.txt",
                "licences/Phosphor-LICENSE.txt",
                "licences/library-LICENSE.txt",
                "licences/library-CREDITS.md",
                "README.txt",
            ]
        );
        let zip = root.join("t.zip");
        write_zip(&zip, "top", &files).unwrap();
        let back = root.join("back");
        unzip(&zip, &back).unwrap();
        assert_eq!(fs::read_to_string(back.join("top/examples/demo/project.json")).unwrap(), "{}");
        assert_eq!(fs::read_to_string(back.join("top/gcstudio.exe")).unwrap(), "editor");
        let readme = fs::read_to_string(back.join("top/README.txt")).unwrap();
        assert!(readme.contains(VERSION) && readme.contains("\r\n") && !readme.contains("{version}"));
        assert!(!readme.contains("\r\r"), "line ends not doubled");
        assert!(!back.join("top/examples/demo/build").exists());
        // Missing programs say so.
        fs::remove_file(bin.join("gcs.exe")).unwrap();
        assert!(layout(&root, &bin).unwrap_err().contains("gcs.exe"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn line_ends_become_windows_ones_once() {
        assert_eq!(crlf("a\nb\r\nc"), "a\r\nb\r\nc");
    }

    /// The README the zip carries names the programs and the book as they're laid out.
    #[test]
    fn the_readme_matches_the_layout() {
        for s in ["gcstudio.exe", "gcs.exe", "book\\index.html", "examples", "licences"] {
            assert!(README.contains(s), "{s}");
        }
    }
}
