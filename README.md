# GC COMplete Studio

[![CI](https://github.com/jonknibbs/gc-complete-studio/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/jonknibbs/gc-complete-studio/actions/workflows/ci.yml?query=branch%3Amain)

Open tools for making homebrew games for the Tiger Game.com handheld. The goal is a
"GB Studio for the Game.com": draw scenes, place actors, wire up events, press Play, and export
a cartridge image that runs in emulators and, through a flash cart, on real hardware.

**Status:** version 0.1.0, the first release, is being prepared. It's pre-1.0, so the project
file format may still change between versions. Developed and tested on Windows; other platforms
are untested.

![The editor: a room with two characters, and the script that runs when the player talks to one](site/src/images/locked-02-if.png)

What's here:

- **`gc-pack`**: reads, writes and verifies the cartridge header, including both security
  checks the console makes.
- **`gc-asm`**: an SM8521 assembler. It is tested by reassembling the code of commercial carts
  and requiring identical bytes.
- **`gc-studio`**: the compiler. It turns a project (scenes, sprites, backgrounds and
  event scripts as JSON, art as PNG) into a cartridge image for the engine in `engine/`.
- **`gcstudio`** (`crates/gc-editor`): the editor. Scenes for walking around, platformers,
  shoot-'em-ups and point-and-click; actors, doors and event scripts with variables, saves and
  passwords; a pixel editor for sprites and backgrounds; music and sound effects on a score,
  piano roll or tracker; a starter library of original art (`library/`, CC0) to make a game
  from without drawing; Play in the built-in emulator with a live view of the game's variables,
  and Export. Play needs no BIOS dumps: it uses the studio's own
  open BIOS (`bios/`, [`docs/bios.md`](docs/bios.md)), or your dumps if it finds them.
- **`gcs`**: the command line.

```
gcs cartinfo [ROM...]     header fields and both security checks
gcs asm SRC [-o OUT]      assemble SRC into a cart image, plus a .sym file of labels
gcs img PICTURE...        pack pictures into an image bank, for assembly games
gcs hello [OUT]           write a small test ROM
gcs bios [DIR]            write the open BIOS, for emulators to load in place of dumps
gcs studio build DIR      compile a studio project, such as examples/demo
```

To write a game in assembly without the engine, read
[`docs/assembly.md`](docs/assembly.md): a guide built around a complete example game,
[`examples/asm/starfall`](examples/asm/starfall/starfall.s). For a game in Cate, a C-like
language, see [`examples/cate`](examples/cate/README.md).

The user guide, with tutorials, is [the book](https://jonknibbs.github.io/gc-complete-studio/),
built from [`site/`](site/README.md) (an mdBook: `mdbook build site --open` builds it and opens
`site/book/index.html` from disk).

The plan, including the editor, the engine and the project file formats, is in
[`docs/plan.md`](docs/plan.md). Project file
schemas are in [`schemas/`](schemas/).

## Building

Building needs [Rust](https://rustup.rs) 1.89 or newer.

```
cargo build --release
cargo test
cargo run -p xtask -- dist     # the portable zip: target/zip/gc-complete-studio-VERSION-windows.zip
```

The zip holds the editor, `gcs`, the book, the examples and the licences; it needs mdBook
for the book. [`docs/release.md`](docs/release.md) says how a release is made.

The emulator crates, `gc-core` and `gc-host`, come from
[COMplete](https://github.com/jonknibbs/COMplete), pinned to its `v0.2.0` tag; Cargo downloads
them on the first build. Tests that need commercial cartridge images or BIOS dumps read them
from the folder named by `GC_ROM_DIR`, and skip when they aren't present. None are included
here, and none will be.

To build against a local checkout of COMplete instead, so emulator changes show up at once, add
a `.cargo/config.toml` (it's gitignored):

```toml
[patch."https://github.com/jonknibbs/COMplete"]
gc-core = { path = "../COMplete/emulator/crates/gc-core" }
gc-host = { path = "../COMplete/emulator/crates/gc-host" }
```

With it, Cargo writes those two crates into `Cargo.lock` without their `source` lines; don't
commit that change. To move to a new emulator release, change the `tag` in `Cargo.toml`.

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md). Never attach ROMs, BIOS dumps or SDK files to an
issue or pull request.

## Clean-room policy

This project contains no code, graphics, fonts, BIOS data or development tools from Tiger
Electronics, and accepts no contributions that do. Hardware behaviour comes from public
documentation and from observing hardware and emulators. Facts needed so the console will
start a game, such as the header layout and the security-check table, are credited where they
are used.

## Licence

MIT. See [`LICENSE`](LICENSE). The editor bundles three fonts, unmodified: Inter (The Inter
Project Authors) and the Bravura music font (Steinberg Media Technologies GmbH) under the SIL
Open Font License, and Phosphor's icons (Phosphor Icons) under the MIT licence. See
[`crates/gc-editor/fonts/README.md`](crates/gc-editor/fonts/README.md) and the licence files
beside it.

## Trademarks

Game.com is a trademark of Tiger Electronics, now owned by Hasbro. This project is not
affiliated with, endorsed by or sponsored by Tiger Electronics or Hasbro. The name is used only
to describe the hardware these tools target.
