# Getting started

## Getting the editor

There are no ready-made downloads yet. For now Game.com Studio is built from its source,
which needs [Rust](https://rustup.rs) and the companion Game.com emulator, whose folder must
sit next to the studio's:

```text
Game.com Recomp/emulator         the emulator
Game.com development tooling     Game.com Studio
```

Then, in the studio's folder:

```text
cargo run --release -p gc-editor
```

The first build takes a few minutes. After that the editor, **gcstudio**, opens in a moment.
It opens the last game you worked on, or a new one the first time.

To open a particular game folder, give it on the command line:

```text
cargo run --release -p gc-editor -- examples/demo
```

## The example games

The `examples` folder has a game of each kind to open, play and take apart:

| Folder | What |
|---|---|
| `examples/demo` | Two rooms, an old man to talk to, a door |
| `examples/platformer` | Two screens of running, jumping and climbing |
| `examples/shmup` | A shoot-'em-up screen with enemies flying in patterns |
| `examples/scroller` | A long trail that scrolls as you walk |
| `examples/quest` | A title card, a menu with New game and Continue, two levels with an intermission card between them, and an ending |

## Do I need the Game.com's BIOS?

No. Every Game.com has a built-in program, its BIOS, that starts the cartridge. Play uses
the studio's own small replacement, the **open BIOS**, so games start the moment you press
Play. The button at the top right says **BIOS: open**.

If you have copies (dumps) of your own console's BIOS, click that button and choose the
folder they're in. Play then starts your game the way the console does, from its menu, and
the button says **BIOS: yours**. That's worth doing now and then, because it's what players
of your game will see, but you never need to.

## Next

Make [your first game](tutorials/first-game.md).
