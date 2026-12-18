# Making a release

GC COMplete Studio ships as a portable zip for Windows: no installer, no code signing and no update
check (decided 2026-12-08).

## The zip

```
cargo run -p xtask -- dist
```

`crates/xtask` (`dist`):

1. builds `gcstudio` and `gcs` with the `dist` profile (release, debug info stripped, names
   kept for crash reports' backtraces);
2. builds the book with mdBook (`site/book`);
3. writes `target/zip/gc-complete-studio-VERSION-windows.zip`, with one folder holding
   `gcstudio.exe`, `gcs.exe`, `book/`, `examples/` (without their `build/` folders and
   carts), `licences/` (the fonts', and the library's licence and credits: the library itself is
   built into `gcstudio.exe`), `LICENSE.txt` and `README.txt` (`crates/xtask/README-zip.txt`,
   with Windows line ends);
4. unzips it away from the checkout and builds `examples/demo` with the zip's own `gcs`, so a
   zip that needs anything from the checkout fails here.

Both programs need only Windows' own DLLs (the Universal C Runtime is part of Windows 10 and
later). The engine, the open BIOS, the fonts and the icon are built into them. The editor
finds the book in `book/` beside it (`App::book`).

## Steps

1. Put the version in `Cargo.toml` (`[workspace.package] version`).
2. Write its section at the top of `CHANGELOG.md`: `## VERSION (date)`. The editor's What's
   new shows that section, once, to anyone whose last run was another version.
   (`app/shell.rs`, `whats_new`; a test fails if this version has no section.)
3. `cargo nextest run --workspace`, with and without the BIOS dumps.
4. `cargo run -p xtask -- dist`.
5. On a clean Windows machine (or a fresh user account): unzip it, run `gcstudio.exe`
   (SmartScreen: More info, Run anyway), open `examples/demo` with File, Open and with Open
   with on its `project.json`, Play it, Export it, open the book with F1. Delete the folder to
   remove it; the settings are in `%APPDATA%\gcstudio`.
6. Tag the commit `vVERSION`.

## What the editor does outside its window

- `gcstudio [PROJECT]` opens a project folder or its `project.json` (Windows' Open with).
- One window a project (`src/instance.rs`): each window keeps files named by its process id in
  `%APPDATA%\gcstudio\instances`, holding `ID.lock` locked while it runs. Opening a project that
  another window has open writes `ID.raise`, which that window's thread sees within a quarter
  of a second and comes forward. A lock nobody holds is a window that's gone, and its files are
  cleared. Files only: no sockets.
- Files dropped on the window (`app/arrive.rs`): a project opens, a picture opens the import
  window (sprite or background, asked when the view doesn't say), a MIDI file its import.
