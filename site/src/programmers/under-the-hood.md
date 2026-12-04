# Under the hood

How a game made in the editor becomes something a Game.com runs. Each part has a fuller
design document in the studio's repository, named here.

## The pieces

| Piece | What it does | Repository |
|---|---|---|
| Assembler | SM8521 assembly to machine code, with banks and labels | `crates/gc-asm`, `docs/assembly.md` |
| Packer | writes the cartridge header and its security checks | `crates/gc-pack` |
| Engine | the program on every cartridge: draws, moves actors, runs scripts, plays sound | `engine/`, `docs/engine.md` |
| Compiler | a game folder to a cartridge: scripts to bytecode, pictures to banks | `crates/gc-studio`, `docs/studio.md` |
| Editor | this window | `crates/gc-editor`, `docs/editor.md` |
| Open BIOS | the console's start-up program, replaced | `bios/`, `docs/bios.md` |

All of it was written from scratch, from the console's documented and observed behaviour; none
of Tiger's code, graphics or fonts is in it.

## The engine

The engine is hand-written assembly, the same on every cartridge, with the game's own tables
and scripts added after it.

- **Ticks.** The game runs in ticks of 1/60 s, counted by the console's Timer1, not by how
  many instructions it has run. That keeps games at the same speed on the console and in
  emulators that don't time instructions exactly.
- **Scripts** are compiled to a small bytecode, run by a virtual machine in the engine. A
  stack machine: expressions push numbers and operators combine them.
- **Threads.** Every script that runs at once is a thread: an actor's **Every tick** script,
  a talk, a door. Up to 8 run at once, each with its own stack of 16 numbers, and each gives
  way to the others when it waits.
- **Drawing.** The background and the actors are drawn with the console's DMA, which copies
  rectangles of pixels, into two screen pages shown in turn. Each frame puts back the
  background behind where the actors were, then draws them where they are.
- **Banks.** The SM8521 sees 64 KiB at once; a cartridge holds up to 2 MiB. The engine and
  the game's tables live in two 8 KiB banks that are always mapped. Scripts, scenes and
  pictures go in other banks, mapped in when needed.
- **Sound.** A driver plays the music and sound effects on the console's sound chip each
  tick; recordings are played by its DAC.

## Writing your own events

The **VM bytecode** event inserts bytes into a script as they are. The opcodes are listed in
the repository's `engine/vm.s`. It's meant for trying out new engine features before they
have an event of their own.

## Writing a game in assembly

The studio's assembler can also build a game written entirely by hand, with no engine. The
repository's assembly guide, `docs/assembly.md`, works through one, Starfall (`examples/asm/starfall`), from
the cartridge header to sound.

## Testing

Everything above is tested by playing it. The test suite runs each example game in an
emulator and checks the screen and memory: that the player walks through doors, that saves
come back, that the two tutorials in this book work click by click, and that games play
pixel for pixel the same under the open BIOS as under the console's own.
