# Contributing to GC COMplete Studio

Thanks for helping. Bug reports, ideas, example games, documentation fixes and code are all
welcome. Please read the clean-room rules below first: they are the one thing this project
can't bend on.

## Never share ROMs, BIOS dumps or SDK files

Don't attach, link to or paste any of these in an issue, a pull request or a discussion:

- cartridge images (`.tgc`, `.bin`) of commercial games, or parts of them;
- the console's BIOS dumps (internal or kernel ROM), or parts of them;
- Tiger's development tools or anything they produced, including the leaked SDK;
- disassembly of a commercial cart or of the BIOS.

They are copyrighted, and having them in the repo or its issues could get the project taken
down. Describe what you saw instead: the game's name, what it does, what the emulator or
console shows. Anything posted like this will be deleted.

Your own work is fine: a studio project folder (zipped), a cart you built with the studio, a
screenshot of the editor or of your game.

## The clean-room rules for code and assets

This project contains no code, graphics, fonts, BIOS data or tools from Tiger Electronics, and
can't accept contributions that do.

- Learn how the hardware behaves from public documentation, from experiments on a console or
  in an emulator, and from emulator sources with an open licence. Then write it in your own
  words and code.
- Don't copy code, tables or text from the BIOS, commercial games, Tiger's SDK or its manuals.
- Art, fonts and sounds must be your own, or under a licence that allows them here (say which
  in the pull request, and add the licence file).
- Facts the console needs to start a game, such as the header layout and the security-check
  bytes, are the exception; they're credited where they're used.

## Building and testing

You need [Rust](https://rustup.rs) 1.89 or newer. The emulator crates come from
[COMplete](https://github.com/jonknibbs/COMplete) and are downloaded on the first build.

```text
cargo build --release
cargo nextest run --workspace     # every test, in parallel (cargo install cargo-nextest --locked)
cargo test                        # the same, slower
cargo run --release -p gc-editor -- examples/demo   # the editor, on an example game
```

Tests that run games in the emulator use the studio's own open BIOS when no BIOS dumps are
found, so you don't need dumps to run the test suite. Tests that need commercial carts skip
when they aren't present. If you have dumps of your own, set `GC_ROM_DIR` to their folder;
never commit them.

## Pull requests

- **One change per pull request**, with a short description of what it does and why.
- **CI runs on every pull request**: clippy with warnings as errors, then every test, on
  Linux under the open BIOS. Run `cargo clippy --workspace --all-targets -- -D warnings` before
  you push to catch the first part.
- **Tests come with the change.** A new feature gets tests; engine and compiler changes get a
  test that builds a cart and runs it in the emulator, as the existing tests in
  `crates/gc-studio/tests` do.
- **Don't run `cargo fmt`.** The code isn't rustfmt-formatted, and reformatting buries the real
  change. Match the style of the file you're editing.
- **Screenshots in the tests.** The editor's look tests compare against the images in
  `crates/gc-editor/tests/snapshots`. If your change is meant to alter the look, run the tests
  with `UPDATE_SNAPSHOTS=1`, check the new images and commit them. The images are compared on Windows,
  where they were taken; CI on Linux draws the views but doesn't compare their pixels. The book's tutorial
  pictures are retaken as described in [`site/README.md`](site/README.md).
- **User-facing changes** go in [`CHANGELOG.md`](CHANGELOG.md), under the unreleased version.
  The editor shows that section in Help, What's new.
- **Docs**: the user guide is the book in `site/`; how the parts work is in `docs/`
  (`studio.md`, `engine.md`, `editor.md`, `bios.md`, `assembly.md`).

By contributing, you agree that your contribution is licensed under the project's
[MIT licence](LICENSE).
