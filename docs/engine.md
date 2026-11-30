# Engine v0 (phase 3)

The runtime every studio game shares, in SM8521 assembly (`engine/*.s`), assembled by gc-asm.
It implements `plan.md` §3.3 with the data model fixed in `editor-plan.md` §3-§6. Phase 3 is
done when a hand-written bytecode demo (walk, talk to an NPC, change room) passes a scenario
check.

## Milestones

| # | What | State |
|---|---|---|
| 1 | Boot, Timer1 tick, input, double-buffered compositor, actors moved by the D-pad | done (`gcs demo`) |
| 2 | Sprites with animations and facings (mirrored blits), collision grid, flip-screen exits | |
| 3 | VM: threads, ~25 opcodes, scene and actor scripts | |
| 4 | Font and text box, "talk to NPC", change scene | the phase 3 demo |

## Boot and the BIOS

The BIOS calls `4020` with a message in r2 (`CONTEXT.md`): the engine returns for everything
except 0 (run), and never returns from run. From the BIOS it keeps only:

- **Timer1** through the BIOS stub. The vector is `@$0102`, with the handler's bank in `$A6`.
  The stub sets `PS0=$38` and saves MMU2 in that bank's r14; the handler ends with
  `jmp $2142`. The engine's handler replaces the BIOS tick, so the BIOS's key repeat,
  software timers and auto power-off stop.
- **The clock timer**, untouched: the BIOS keeps its real-time clock.
- **Vblank:** the LCDC request (IR0 bit 0) is polled with LCDC masked, as in the
  calibration ROM.

## Timing

Logic runs on a **60 Hz tick from Timer1** (decided in `editor-plan.md` §6.4): selection 1,
TM1D=81, which gives 60.3 Hz in the emulator's clock model. Phase 2 will correct it for
hardware. The handler only counts ticks. The main loop runs the logic once per tick that
passed (up to 4, so a slow frame doesn't change game speed), draws once, then flips pages at
vblank. If no vblank arrives within 2 ticks, it flips anyway, so the engine can't hang if the
hardware's LCDC request differs.

## Drawing

VRAM has two pages. The LCD shows one (LCDC bit 6) while the engine draws on the other, then
they swap. All drawing is DMA from ROM image banks.

- **Coordinates.** VRAM line *n* is screen column *n*, so a DMA rectangle's "x" is screen y
  and its "y" is screen x. `gfx.s` takes screen coordinates and swaps them.
- **Image banks.** A 16 KiB image bank (DMBR *n* = cart memory banks 2*n* and 2*n*+1) is 256
  lines of 64 bytes. A background takes lines 0-199 and bytes 0-39 (screen 200x160). The
  remaining 96x200 strip and lines 200-255 hold sprite frames.
- **Each frame**, on the back page: first restore every rectangle an actor covered the last
  time this page was drawn (two frames ago) from the background, with an opaque blit. Then
  draw every visible actor with a transparent blit (pen 0 is transparent). Each actor keeps
  its last drawn rectangle per page.
- **DMA call.** As the BIOS blit routine does: mask every interrupt but DMA, write DMC,
  `halt`, clear the DMA request, restore the masks.
- Actors are kept fully on screen; flip-screen scenes never scroll.

## Input

The engine reads the pad itself. It writes P1=`FF`, P2=`7F`, then reads P0 (U D L R Menu
Pause Sound A, active low) and P1 bits 0-1 (B C). It then writes P2=`FF` and reads P0 bits
0-1 (Power D). `joy` has the same bit layout as `gc_core::button`, and `joy_new` holds the
buttons pressed since the last tick.

## RAM (extended RAM, `E000-F7FF`)

| Address | What |
|---|---|
| `E000-E0FF` | engine globals (`engine/ram.s`) |
| `E100-E2FF` | 16 actors x 32 bytes |
| later | VM threads, variables, flags, scene variables |

Actor layout, offsets in `ram.s` (milestone 1 uses the first fields):

| Off | Size | Field |
|---|---|---|
| 0 | 1 | flags: bit 0 active, bit 1 visible, bit 2 player-controlled |
| 1 | 1 | sprite frame index (milestone 1); animation state later |
| 2 | 2 | x, 8.8 fixed point (pixel in the high byte) |
| 4 | 2 | y, 8.8 |
| 6 | 4 | rectangle last drawn on page 0: x, y, w, h (w=0: none) |
| 10 | 4 | rectangle last drawn on page 1 |
| 14 | 18 | animation, facing, script thread, 4 actor variables (later) |

## Data (ROM)

Until the phase 4 compiler exists, the demo's data is hand-written in `engine/demo.s`, with
images drawn by `crates/gcs/src/demo.rs`. A frame record is 5 bytes: image bank, sheet x,
sheet y, width and height, all in screen terms.

## Milestone 1 (2026-11-30)

`gcs demo` builds `engine/demo.s`: one room, a player moved by the D-pad and a standing NPC.
The tests in `crates/gcs/src/demo.rs` boot it under the real BIOS and launch it from the
menu. They check that the player moves 60 pixels a second and stops at the screen edges, and
that the displayed frame matches, pixel for pixel, the room with both sprites composited where
RAM says they are. That shows the dirty-rectangle restore leaves no trails on either page.

Open points for hardware:

- **Page flips.** If the LCD latches the page select (LCDC bit 6) only at the start of a
  refresh, drawing on the page that was just hidden could tear. The emulator renders whole
  frames at vblank, so it can't show this.
- **Tick rate.** `TICK_LIMIT` (Timer1 selection 1, 81) comes from the emulator's clock model;
  the calibration ROM will correct it.
