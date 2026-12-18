//! The program's icon and version information in gcstudio.exe (Windows), the git commit
//! the editor was built from, for its About box (`GC_COMMIT`), and the studio's library
//! (`library/`) built into the program (`library.rs` in OUT_DIR, for `src/library.rs`).
//!
//! The resource is compiled with the toolchain's own compiler, run from the output folder
//! with relative names: windres hands its paths to the C preprocessor unquoted, and this
//! project's folder has spaces in it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs/heads");
    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".into());
    // Only a release build names its commit: test builds keep the About box's picture the same
    // from one commit to the next.
    let commit = if std::env::var("PROFILE").as_deref() == Ok("release") { commit } else { String::new() };
    println!("cargo:rustc-env=GC_COMMIT={commit}");

    if let Err(e) = library() {
        panic!("the library: {e}");
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Without a resource compiler the program still builds, with no icon of its own.
        if let Err(e) = resource() {
            println!("cargo:warning=no icon in the program: {e}");
        }
    }
}

/// Every file of the library's assets (not its sheets or tools), as `FILES`: each path from
/// `library/` and its bytes.
fn library() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library");
    let mut files = vec![];
    for dir in ["sprites", "backgrounds", "stamps", "scenes", "actors"] {
        let d = root.join(dir);
        println!("cargo:rerun-if-changed={}", d.display());
        walk(&d, &mut files).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    files.sort();
    let mut out = String::from("/// The library's files: each path from `library/`, and its bytes.\npub static FILES: &[(&str, &[u8])] = &[\n");
    for f in &files {
        let rel = f.strip_prefix(&root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        let abs = f.canonicalize().map_err(|e| e.to_string())?;
        out += &format!("    ({rel:?}, include_bytes!({:?})),\n", abs.to_string_lossy());
    }
    out += "];\n";
    let dest = PathBuf::from(std::env::var("OUT_DIR").map_err(|e| e.to_string())?).join("library.rs");
    std::fs::write(dest, out).map_err(|e| e.to_string())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            walk(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

fn resource() -> Result<(), String> {
    let out = PathBuf::from(std::env::var("OUT_DIR").map_err(|e| e.to_string())?);
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("icon.ico");
    let version = env!("CARGO_PKG_VERSION");
    let nums: Vec<u32> = version.split('.').map(|n| n.parse().unwrap_or(0)).chain([0, 0, 0]).take(4).collect();
    let v = format!("{},{},{},{}", nums[0], nums[1], nums[2], nums[3]);
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {v}
PRODUCTVERSION {v}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "ProductName", "GC COMplete Studio"
      VALUE "FileDescription", "GC COMplete Studio"
      VALUE "ProductVersion", "{version}"
      VALUE "FileVersion", "{version}"
      VALUE "LegalCopyright", "MIT licence"
      VALUE "OriginalFilename", "gcstudio.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        icon = icon.display().to_string().replace(std::path::MAIN_SEPARATOR, "/"),
    );
    std::fs::write(out.join("gcstudio.rc"), rc).map_err(|e| e.to_string())?;
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let (status, made) = if msvc {
        (Command::new("rc.exe").current_dir(&out).args(["/nologo", "/fo", "gcstudio.res", "gcstudio.rc"]).status(), "gcstudio.res")
    } else {
        let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".into());
        (Command::new(windres).current_dir(&out).args(["gcstudio.rc", "-O", "coff", "-o", "gcstudio-res.o"]).status(), "gcstudio-res.o")
    };
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bins={}", out.join(made).display());
            Ok(())
        }
        Ok(s) => Err(format!("the resource compiler failed ({s})")),
        Err(e) => Err(format!("no resource compiler: {e}")),
    }
}
