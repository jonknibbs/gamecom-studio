# The command line

`gcs` is the studio's command-line tool. Build it with the rest of the studio:

```text
cargo build --release
```

and run it as `target/release/gcs` (`gcs.exe` on Windows).

## Building a game

```text
gcs studio build examples/demo
gcs studio build my-game -o out/game.tgc
```

builds a game folder made with the editor into a cartridge image, the same as **Export**. By
default it goes to `build/<name>.tgc` inside the folder. Beside it go:

| File | What |
|---|---|
| `.tgc` | the cartridge image |
| `.sym` | every label in the game, as `bank:address name`, for debuggers |
| `.map` | JSON: where each variable, scene and event is in memory |
| `.s` | the assembly the compiler wrote, engine included, for reading and debugging |

Problems are listed with the file and the place in it, such as
`scenes/house.json: actors.a_old_man.scripts.interact[2]: "v_x" doesn't exist`, and the build
reports all it can find, not just the first. The build fails if there are any.

This makes the command line suit scripts and continuous integration: a game kept in git can
be built and checked on every change.

## Assembly

```text
gcs asm game.s -o out/game.tgc
```

assembles a program written by hand in SM8521 assembly, the Game.com's processor, into a
cartridge, with a `.sym` file beside it. The studio's repository has a guide to writing a
Game.com game this way, `docs/assembly.md`, which works through a small complete game,
`examples/asm/starfall`.

```text
gcs img -o out/sprites.bin art/marble.png ant=art/ant-walk.png@6x6 art/hero.aseprite
```

packs pictures (PNG, JPEG or Aseprite) into one image bank for such a game, converted to the
four shades as the editor converts sprites. It writes the bank (`sprites.bin`, to `.incbin`)
and `sprites.s`, constants for where each picture went, such as `MARBLE_X` and `MARBLE_W`.
`@WxH` cuts a sheet into frames, and an Aseprite file's frames and tags come with it; a
picture's frames stay together in rows. `--png` also writes the packed sheet as a picture.

## Other commands

| Command | What |
|---|---|
| `gcs cartinfo ROM...` | prints a cartridge's header and checks both of the console's security checks |
| `gcs bios [DIR]` | writes the open BIOS, `open-internal.bin` and `open-kernel.bin` (default `out/bios`), for emulators to load in place of the console's own |
| `gcs hello [OUT]` | writes a tiny test cartridge that shows a message |
| `gcs calib [OUT]` | writes a cartridge that measures the console's timing, for checking the emulator against hardware |
| `gcs demo [OUT]` | writes the engine's own demo |
