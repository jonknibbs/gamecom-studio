# Getting started

## Getting the editor

GC COMplete Studio for Windows comes as a zip, `gc-complete-studio-VERSION-windows.zip`. There's
nothing to install: unzip it anywhere, open the folder and run **gcstudio.exe**. Keep the
folder together, because the editor reads this book from it (F1). To remove it, delete the
folder.

The program isn't signed, so the first time Windows may say it protected your PC. Click
**More info**, then **Run anyway**.

### From the source

GC COMplete Studio can also be built from its source, which needs [Rust](https://rustup.rs).
The first build also downloads the emulator it uses,
[COMplete](https://github.com/jonknibbs/COMplete). In the studio's folder:

```text
cargo run --release -p gc-editor
```

The first build takes a few minutes. After that the editor, **gcstudio**, opens in a moment,
on the start screen.

To open a particular game, give its folder (or its `project.json`) on the command line:

```text
cargo run --release -p gc-editor -- examples/demo
```

## The example games

The `examples` folder (in the zip, and in the source) has a game of each kind to open, play and take apart:

| Folder | What |
|---|---|
| `examples/demo` | Two rooms, an old man to talk to, a door |
| `examples/platformer` | Two screens of running, jumping and climbing |
| `examples/shmup` | A shoot-'em-up screen with enemies flying in patterns |
| `examples/scroller` | A long trail that scrolls as you walk |
| `examples/quest` | A title card, a menu with New game and Continue, two levels with an intermission card between them, and an ending |
| `examples/adventure` | Six rooms to explore, things to pick up and use, and people who want them: an adventure played with buttons or the stylus |

## Do I need the Game.com's BIOS?

No. Every Game.com has a built-in program, its BIOS, that starts the cartridge. Play uses
the studio's own small replacement, the **open BIOS**, so games start the moment you press
Play. The button at the top right says **BIOS: open**.

If you have copies (dumps) of your own console's BIOS, click that button and choose the
folder they're in. Play then starts your game the way the console does, from its menu, and
the button says **BIOS: your dumps**. That's worth doing now and then, because it's what players
of your game will see, but you never need to.

## Next

Make [your first game](tutorials/first-game.md).
