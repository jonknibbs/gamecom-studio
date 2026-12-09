# BOX: a game written in Cate

[Cate](https://github.com/inufuto/Cate) is inufuto's C-like language (MIT). Its compiler
`Cate85` targets the SM85 family, which includes the Game.com's SM8521, and its assembler and
linker are `Asm85` and `LinkBE` from [asm8](https://github.com/inufuto/asm8). Cate has no
Game.com support of its own: no cart header, no banks, no hardware routines. This example
shows the smallest way to add them. The game is in Cate, and a gc-asm file wraps it in a cart.

| File | What it is |
|-|-|
| `game.c` | The game: a frame, and a box the D-pad moves. Cate, built by Cate85 |
| `crt0.asm` | The first code in `game.bin`: it calls `Main`. Asm85 |
| `glue.asm` | The wrapper's routines, named for the linker: `ClearScreen`, `PutByte`, `ReadPad`, `WaitFrame`. Asm85 |
| `game.bin` | The game, built: code at 5000, variables from E000. Committed, so the cart builds without Cate |
| `cate.s` | The cart: header, launch, a 60 Hz tick from Timer1, the routines at 4100, then `game.bin`. gc-asm |

## Building

Cate85, Asm85 and LinkBE are Windows programs that need the .NET 8 runtime. Put them, with
`cate85.lib` from Cate's release, in a folder; then, in this one:

```
Cate85 game.c
Asm85 crt0.asm
Asm85 game.asm
Asm85 glue.asm
LinkBE game.bin 5000 E000 crt0.obj game.obj glue.obj <folder>/cate85.lib
gcs asm cate.s -o box.tgc
```

LinkBE's arguments are where the code goes (5000, in the bank the BIOS maps at 4000-5FFF)
and where the variables go (E000, the start of the game's RAM). It also writes
`game.symbols.txt`, which says where each function and variable ended up. `crt0.obj` must be
linked first, so that its call to `Main` is the code at 5000.

## How the two halves meet

- **Calls.** Cate passes byte arguments in r1, r3, r5 and r7 (words in rr0 and rr2) and
  returns a byte in r1 (a word in rr0). A function keeps every other register it uses, so the
  wrapper's routines do the same.
- **A jump table.** The routines start at fixed addresses (4100, 4104, 4108, 410C) and
  `glue.asm` names them with `equ`, so `game.bin` never needs rebuilding when `cate.s`
  changes.
- **RAM isn't cleared.** Cate's variables start with whatever was in RAM, so `Main` sets
  each one before using it. Initialisers on global variables would be lost: LinkBE writes
  only the code to `game.bin`.
- **One bank.** The game must fit in 5000-5FFF (`cate.s` stops the build if it doesn't).
  A bigger game would map more banks with the MMU registers (see `docs/assembly.md`, Banks
  and the MMU).
- **No multiply by a variable, no recursion.** Cate multiplies and divides only by
  constants and passes arguments in registers, not on the stack. The wrapper's `PutByte`
  uses the CPU's `mult` for `x * 40`.

`crates/gcs/tests/cate.rs` boots the cart in the emulator, checks the screen pixel for pixel
and moves the box with the D-pad. When `GCS_CATE` names the folder holding the four tools,
it also builds `game.c` again and checks the result is the committed `game.bin`.
