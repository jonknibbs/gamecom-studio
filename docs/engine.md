# Engine v0 (phase 3)

The runtime every studio game shares, in SM8521 assembly (`engine/*.s`), assembled by gc-asm.
It implements `plan.md` §3.3 with the data model of the project files (`schemas/`). Phase 3 is
done when a hand-written bytecode demo (walk, talk to an NPC, change room) passes a scenario
check.

## Milestones

| # | What | State |
|---|---|---|
| 1 | Boot, Timer1 tick, input, double-buffered compositor, actors moved by the D-pad | done (`gcs demo`) |
| 2 | Sprites with animations and facings (mirrored blits), collision grid, flip-screen exits | done |
| 3 | VM: threads, ~25 opcodes, scene and actor scripts | done |
| 4 | Font and text box, "talk to NPC", change scene | done: the phase 3 demo |

## Boot and the BIOS

The BIOS calls `4020` with a message in r2: the engine returns for everything
except 0 (run), and never returns from run, except to go back to the BIOS's menu from the
store's warning (RAM, below). From the BIOS it keeps only:

- **Timer1** through the BIOS stub. The vector is `@$0102`, with the handler's bank in `$A6`.
  The stub sets `PS0=$38` and saves MMU2 in that bank's r14; the handler ends with
  `jmp $2142`. The engine's handler replaces the BIOS tick, so the BIOS's key repeat,
  software timers and auto power-off stop.
- **The clock timer**, untouched: the BIOS keeps its real-time clock.
- **Vblank:** the LCDC request (IR0 bit 0) is polled with LCDC masked, as in the
  calibration ROM.

## Timing

Logic runs on a **60 Hz tick from Timer1**: selection 1,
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
  lines of 64 bytes: 256x256 pixels. A background is in **blocks** of 256x256, an image bank
  each, row by row (the scene's data lists their banks); a one-screen background is one
  block, lines 0-199 and bytes 0-39, and the rest of a block's bank holds sprite frames.
- **The camera** (`cam_x`, `cam_y`: the world pixel at the screen's top-left) centres the
  player's hitbox, kept inside the scene; it stays put while the text box is open or with no
  player (a one-screen scene's camera is always 0, 0).
- **Each frame**, on the back page: if the page was last drawn with another camera, the whole
  background is drawn again (`bg_blit`: a block's column is the world x's high byte and the
  x in it the low byte, the same down, so a screen takes at most four blits) and what the
  actors drew there is forgotten; else every rectangle an actor covered the last time this
  page was drawn (two frames ago) is restored, with an opaque blit. Then every visible actor
  is drawn with a transparent blit (pen 0 is transparent), **cut at the screen's edges** (a
  mirrored frame's source is cut from its far end). Each actor keeps its last drawn
  rectangle per page. While the camera moves, every frame redraws the screen: in the
  emulator's DMA model that still takes under a frame (`tests/scrolling.rs`: 300 pictures in
  300 frames, scrolling a 2040-pixel scene); hardware numbers wait for the calibration ROM.
- **Screen effects** (`scr_fx`, `pal_fx`). The LCD has no palette, brightness or scroll
  register to use: LCDC bits 5-4 move only the two middle greys, and bit 7 (display off)
  stops vblank on the FPGA core. So every effect is a redraw. Every pen map the engine draws
  with (the background's and each actor's DMPL) goes through `scr_fx`: 0 leaves it, 1-3 makes
  every shade that much darker (3 is black), `FX_WHITE` makes it all white.
  - A **scene change's transition** (TRANS before SCENEV sets `next_fx`). A fade draws both
    pages one shade darker every `FADE_FRAMES` (4) vblanks to black, cuts, runs the new
    scene's first tick while the screen is still black (so it fades in already set up), then
    steps back the same way: about 20 frames. A flash draws the screen white for
    `FLASH_FRAMES` (8) vblanks, then cuts. The game's logic waits meanwhile, and
    `done_ticks` starts again after.
  - A **shake** (SHAKE: `shake_t` ticks, `shake_s` pixels; the compiler follows it with a
    WAIT as long). Each frame while it lasts and the text box is shut, `render` draws the
    background as it is, then again with the camera moved by +/- the strength (bit 0 of the
    ticks left picks the way across, bit 1 the way down) over the part of the screen the
    world covers, so the edge it uncovers shows the background unmoved; then the actors,
    moved the same. Both pages are drawn in full while it shakes, and once more after.
  `crates/gc-studio/tests/screen.rs` checks them on the screen a frame at a time: a fade's
  shades in order there and back, a flash's white, a cut that changes no shade, and a shake
  moving the background and an actor together by the strength both ways, then back.
- **DMA call.** As the BIOS blit routine does: mask every interrupt but DMA, write DMC,
  `halt`, clear the DMA request, restore the masks.
- **Positions** are 16-bit world pixels: an actor's low bytes stay at `A_X` and `A_Y` (with a
  fraction after each) and the high bytes are `A_XH`, `A_YH`. Collision, talking, hits,
  triggers and moves test rectangles through the **box** (`box_x`, `box_y`, `box_w`,
  `box_h` in RAM; `box_vs`, `box_grid`, `box_overlaps`).

## Input

The engine reads the pad itself. It writes P1=`FF`, P2=`7F`, then reads P0 (U D L R Menu
Pause Sound A, active low) and P1 bits 0-1 (B C). It then writes P2=`FF` and reads P0 bits
0-1 (Power D). `joy` has the same bit layout as `gc_core::button`, and `joy_new` holds the
buttons pressed since the last tick.

**Touch.** The stylus selects a cell on a 13x10 grid (columns about 15 pixels wide, rows
16; the emulator's mapping, still tentative). `read_touch` scans it every tick: a column is
selected by clearing its bit (2-14) in the `P2:P1` input mux, then its rows read active low,
0-7 on P0 and 8-9 on P1 bits 0-1; afterwards the mux goes back to `FFFF`, P2 first (a column
left selected makes the next pad read return its rows: a phantom B or C, and a dead D-pad,
while the stylus is held). A touch is reported as a button of its own, `pad2` bit 7
(`PAD2_TAP`), so a new tap shows in `pad2_new` and a script waiting for buttons can wait for
it too; the cell goes in `touch_col` and `touch_row` and stays there after the stylus lifts.
On a new tap, unless the text box is open or the player is locked, `check_tap` starts the
tap script of the touch region holding the cell or, outside every region, the scene's touch
script (owned by the scene). Holding the stylus down is one tap. Letting it go sets
`pad2_new` bit 6 (`PAD2_UP`, never in `pad2`) for a tick, and `check_tap` then starts the
let-go script of the region holding the cell last touched, or the scene's (phase 16,
milestone 5, below).

## RAM (extended RAM, `E004-F3FB`)

All of extended RAM is battery-backed, and `E000-F3FB` is the BIOS's own store (the phone
book's, it seems), signed `AA AA AA AA` at `F3FC`. At power-on the console's BIOS keeps
battery RAM only while the store's chain and its signature are whole; otherwise it clears
all of it, every game's save records too (`docs/assembly.md`, RAM). So the engine's RAM is
around them (phase 22, 2026-12-17):

- It never writes `E000-E003` or `F3FC-F3FF` but to keep them an empty, signed store: boot
  writes `F0 00 00 FF` at `STORE` and `AA AA AA AA` at `STORE_SIG` after its clear.
- **Data in the store at launch.** Before boot writes any RAM, `store_check` (`text.s`, run
  from the text bank) looks at the store. Signed and holding anything but the empty entry,
  it shows a warning on page 0, drawn by the CPU in the engine's font with registers and the
  stack only: the console has phone book or other data in its memory, and playing erases
  it. A plays, and boot empties the store; B returns from the entry to the BIOS's menu, with
  MMU3 as the BIOS left it. Either waits for the button to be let go. Unsigned (nothing to
  keep), or empty, it asks nothing. As Ants vs Marbles' `store_check`.
- The engine takes 4,243 bytes, `E004-F1FF` (the objects since phase 16). `F200-F3FB` (508 bytes) is unused, and
  `F400-F7FF` (1 KiB) is left to the game: phase 15's user RAM.

`crates/gc-studio/tests/store.rs` plays every example and checks the store stays whole,
shows the warning with A and B, and checks an empty store or none asks nothing, under
either BIOS; `save.rs`'s `a_save_lasts_a_power_cycle` power-cycles the console with its
battery RAM kept and loads the save; `layout.rs` checks every block is inside `E004-F3FB`.

| Address | What |
|---|---|
| `E004-E0FD` | engine globals (`engine/ram.s`) |
| `E100-E2FF` | 16 actors x 32 bytes |
| `E300-E44F` | 8 script threads x 42 bytes (the last two: the bank its script is in) |
| `E4FE-E4FF` | `cur_level`, the level playing (Levels, below): just below the variables, so a save or password reaches it as variable `$FFFF` |
| `E500-E6FF` | 256 global variables (words) |
| `E700-E77F` | 1024 flags |
| `E900-EAFF` | the actors' other fields: 16 x 32 bytes, `A_EXT` (`$800`) on from each actor's record |
| `EB00-EEFF` | the scene's data, copied from its bank as the scene starts (at most `SCENE_MAX`, 1024 bytes) |
| `EF00-F0DE` | printed text: 13 x 33 cells (`pt_cells`), then the rows to draw again and to wipe on each page, the rows holding text and the line being written (Printed text, below) |
| `F0DF-F0FD` | the open menu: `menu_open`, MENU's operands, and each slot's option and text length (Menus, below) |
| `F0FE-F1FF` | `cur_room` and the objects' places, 4 bytes each (Objects, below) |

Actor layout, offsets in `ram.s`:

| Off | Size | Field |
|---|---|---|
| 0 | 1 | flags: bit 0 active, 1 visible, 2 player-controlled, 3 solid, 4 walking for a script, 5 gravity (a platformer's player, and its actors that walk by themselves), 6 a shmup's player, 7 the script's walk stops at walls (`F_COLLIDE`) |
| 1 | 1 | sprite id |
| 2 | 2 | x of the hitbox's top-left: the pixel's low byte (the high byte is `A_XH`), then a fraction |
| 4 | 2 | y, the same (`A_YH`) |
| 6 | 4 | rectangle last drawn on page 0: x, y, w, h (w=0: none) |
| 10 | 4 | rectangle last drawn on page 1 |
| 14 | 1 | animation id (0 idle, 1 walk) |
| 15 | 1 | facing: 0 down, 1 up, 2 right, 3 left |
| 16 | 1 | animation step |
| 17 | 1 | ticks left on the step |
| 18 | 2 | frame being shown (index into `frames`) |
| 20 | 2 | talk script (0: none) |
| 22 | 2 | target of a scripted walk: x, y (low bytes; `A_TXH`, `A_TYH`) |
| 24 | 8 | 4 actor variables (words) |

The other fields (`A_EXT` + offset, so the same register reaches them):

| Off | Size | Field |
|---|---|---|
| 0 | 1 | non-zero: a script set the animation; idle and walk leave it alone |
| 1 | 1 | non-zero: the once or hold animation has ended |
| 2 | 1 | the signal its animation sent this tick (0: none) |
| 3 | 1 | DMPL it is drawn with (0: 1:1) |
| 4 | 1 | ticks of flash left |
| 5 | 1 | DMPL while flashing |
| 6 | 2 | its animation-end script (0: none) |
| 8 | 2 | gravity: its speed down, 8.8 signed (the fraction of its y is the y field's low byte) |
| 10 | 1 | gravity: non-zero while it stands on something |
| 11 | 1 | gravity: non-zero while it is on a ladder |
| 12 | 1 | its movement type (`MOVE_*`; 0: only scripts move it) |
| 13 | 2 | its speed, 8.8 pixels a tick, for its movement and scripted walks (0: walks go a pixel a tick) |
| 15 | 1 | the fraction of a pixel it has yet to move |
| 16 | 1 | its collision group (`GROUP_*`, one bit; 0: none) |
| 17 | 1 | the groups whose touch starts its hit script |
| 18 | 2 | its hit script (0: none) |
| 20 | 2 | bit *n*: actor *n* of those groups touched it last tick |
| 22 | 1 | a projectile's ticks left (0: no limit); a zigzag's sway in pixels |
| 23 | 1 | wander: ticks until it chooses again |
| 24 | 1 | the way it walks by itself (`$FF`: it stands); a projectile's way (`DIR_*`, the diagonals 4-7 too); a zigzag's sway (bit 0: the negative way) |
| 25, 26 | 1 each | the high bytes of its x and y (16-bit world pixels) |
| 27, 28 | 1 each | the high bytes of a scripted walk's target |
| 29 | 2 | platformers: its stomped script (0: it can't be stomped; phase 13) |
| 31 | 1 | 1: drawn mirrored (`A_MIRROR`) |

## Data (ROM)

The phase 4 compiler (`docs/studio.md`) emits these formats from project files. The demo's
data is hand-written in `engine/demo.s`, with images and grids made by
`crates/gcs/src/demo.rs`. All words are big-endian.

**Banks.** The engine and the game's tables (sprites, animations, frames, frame events,
variables' initial values, and a far pointer per song and effect) are in banks `$20`-`$21`, mapped at MMU2 and
MMU3. The text box's code and font (`text.s`) are in the **text bank**, a memory bank of their
own assembled at `$6000`, with the menus (`menu.s`) after it: the
`tx_` routines in `engine.s` map it at MMU3 in place of bank
`$21`, call into it and map `$21` back. The save and password code (`save.s`, Saves below) has
the **save bank**, a third such bank, with the game's save and password tables after it; it
reaches the text box through the same `tx_` routines, whose `farcall` maps the text bank and
then the save bank back. MMU3 because MMU4 is unsafe for code (the BIOS's
interrupt code maps its own banks there, Sound below) and the interrupt stubs leave MMU3
alone. So the `tx_` routines, and every engine routine the text code calls (`vm_pop`,
`vm_push`, `udiv`, `bg_blit`, and what they call), must sit below `$6000`: they are grouped
right after the `tx_` routines, up to `text_deps_end`, so the engine's growth can't push
them up. The text bank reads no tables in bank `$21` (`bit_masks`, which `save.s` reads, sits before
`text_deps_end` too); `the_text_bank_reaches_only_what_stays_mapped` (`tests/text.rs`) checks every
call out of `text.s` and `save.s`, and every engine label they name, against the build, and that both interrupt handlers (`tick_irq`, and
`smp_irq`, which lives in `engine.s` for this) sit below `$6000`. The compiler gives the text bank a new image bank's first memory
bank after the pictures and recordings, the **motion bank** the other half, and the save bank
the first half of the next image bank, whose other half goes to the data banks; `demo.s` and
`vmtest.s` put them in `$2A`, `$2B` and `$2C`. `the_text_and_save_banks_reach_only_what_stays_mapped`
(`tests/text.rs`) checks every call and label out of `text.s`, `menu.s` and `save.s` against
the build. Since phase 13's milestone 5 (2026-12-07) the text bank has its whole 8 KiB (3,383
bytes used); the save bank's code is held to 3,584 bytes (2,475 used since phase 16's objects;
5,376 before them) so the largest tables, the objects' too, fit
after it.

The motion bank (`motion.s`, since phase 11's milestone 0, 2026-12-07) holds platformer
players and actors that move themselves (Platformers and Actors that move themselves, below):
about 2.2 KB that runs every tick. It runs at MMU3 like the text bank, entered through
`move_actor`, `move_platform` and `launch` beside the `tx_` routines. Unlike the text code
it needs the engine's collision tests, animations and the sprite tables in bank `$21`, so it
calls the engine only through `m_` wrappers there (`engine_call`), each of which maps `$21`
back at MMU3 around the call and the motion bank after: `push`, `mov` and `pop` of MMU3 change
no register or flag, so a wrapper is transparent, at a few instructions a call. The wrappers
make it safe wherever the engine routine or the table it reads sits.
`the_motion_bank_reaches_the_engine_only_through_its_wrappers` (`tests/layout.rs`) checks
that every call out of `motion.s` goes to a wrapper below `$6000` and that it names no label
of the engine's banks, and holds it to a budget of 4,096 bytes; `scrolling_keeps_up_in_the_emulator`
still runs a tick per tick. The engine is 8,898 bytes after milestone 0 (12,134 before), held
to 10,240 by `tests/layout.rs`, so a game has at least 6 KB of the 16 KB for its tables.

The sound driver (`sound.s`, Sound below) followed it into the motion bank in phase 12's
milestone 1 (2026-12-07): about 680 bytes that touch only RAM, the sound chip and the data
banks, entered through `sound_tick`, `op_music` and `sfx_play`. Those read the song's or
effect's far pointer in the engine's banks (`far_at`) before they map the motion bank, so the
driver calls nothing in the engine and names no engine table (the same layout test checks
it). The engine went from 9,402 bytes to 8,779, and the motion bank from 2,197 to 2,858.
After phase 13's stomping and moving platforms (both in the motion bank, which reaches
`thread_start` through `m_thread_start`) they are 8,797 and 3,462. With sprites holding only
their own animations and frame indices as words (2026-12-09) the engine is 8,831 bytes
(`the_engine_stays_inside_its_budget`).

Scripts, their strings, scene data, collision grids, and songs and effects are in **data banks**:
8 KiB memory banks the engine maps at MMU4 and reads at `8000-9FFF`. Each script and scene is
referred to by its **far pointer**, three bytes (the memory bank, then the address; `farptr`
in `ram.s`), so every script reference in the formats below is the address of a far pointer.
Scenes' and custom scripts' far pointers are in the engine's banks. A scene's own scripts'
are at the end of its data, so they are in `scene_ram` while the scene runs: as a scene
starts, every thread, actor and button script of the one before is forgotten, so nothing
can start them once another scene's data is there. A scene costs the engine's banks three
bytes however many scripts it has. A thread keeps its script's bank and `vm_run` maps it; CALL takes
a far pointer and saves the caller's bank with the return address. A scene's data is copied
into RAM as it starts; its collision grid stays in its bank, mapped at MMU4 at the start of
each tick's logic (scripts run after, each mapping its own bank). In the emulator
nothing but the sample interrupt (which puts it back) changes MMU4 while a game runs: a
probe set it and ran 600 frames, through ten clock-timer interrupts, and it kept its value
(2026-12-03). The engine maps it again before every read regardless.

A game file includes `engine.s` and provides `start_scene` (the first scene's far pointer), `sprites` (a word table),
`frames`, `var_init` with `VAR_INIT_LEN` (bytes copied over `vars` and on into `flags` at
boot: the initial values) and `PLAYER_SPEED` (pixels a tick, 8.8 fixed point; the fraction
carries over from tick to tick), and for platformers `GRAVITY`, `JUMP_VY`, `MAX_FALL` and
`ANIM_JUMP`, `ANIM_FALL`, `ANIM_CLIMB` (Platformers, below; a game without platformers gives
them any value), and `SHOT_SPRITE`, `SHOT_DIR`, `SHOT_SPEED`, `SHOT_GROUP`, `SHOT_COOLDOWN`
(Shmups, below; `SHOT_SPRITE` `$FF`: no shot).

- **Scene** (in a data bank): its size (word: the bytes after it); its width and height in
  pixels (words, multiples of 8, from 200x160 up to 2040x2040); its index (byte: the room
  objects name, phase 16); its background's blocks across
  (byte), then their image banks (DMBR) row by row; collision grid (far pointer); init script
  (word, 0: none); triggers (count, at most 16, then 12 bytes each: x, y, w, h (words), enter
  script word, leave script word, 0: none); actors (count, then flags, sprite, x and y (words),
  facing and talk script word each); then touch: the scene's touch and let-go scripts (words, 0: none) and touch regions (count, at
most 32, then 8 bytes each: column, row, columns, rows, tap script word, let-go script word); then the far
pointers of its own scripts, which those words (and its scripts) point at in `scene_ram`. Actor 0 is the
player; a point-and-click scene's player record is inactive (flags 0), so nothing moves,
draws, talks or steps on triggers as the player. When the player's hitbox comes to overlap a trigger, its
  enter script starts (owned by the scene); when it stops overlapping, its leave script
  does. The triggers the player is in when a scene starts don't fire. A door is a trigger
  whose enter script changes scene.
- **Collision grid:** a cell for each 8x8 pixels of the scene (25x20 for one screen), one byte
  each, row by row, at most 8 KiB: 0 open, 1 solid, 2 one-way and 3 ladder (both open except
  to a platformer's player).
- **Sprite:** hitbox width and height, the hitbox's offset from the actor's origin (x, y,
  signed), entry count, then per entry an animation number and four animation pointers:
  down, up, right, left. Animation 0 is the one the actor stands with, always the first
  entry, and 1 the one it walks with; the compiler numbers the ones scripts play from 2, the
  same in every sprite. An animation a sprite has no entry for plays its first, so the
  compiler leaves out every entry that would be the same as the standing one. Actors are stored by their hitbox's
  top-left; scripts place and read them by their origin (the opcodes ending in V, and AGET),
  using that offset. The demo's sprites have offset 0, 0.
- **Animation:** flags (`AF_MIRROR` 1, `AF_ONCE` 2, `AF_HOLD` 4, `AF_EVENTS` 8), step count
  (at most 255), the animation a once animation goes on to (`$FF`: none), then frame index
  (word, high byte first) and duration in ticks per step; with `AF_EVENTS`, a byte per step after the steps: its
  frame events (0: none, *n*: entry *n* - 1 of the game's `frame_events` word table). A
  left-facing animation is the right-facing one with the mirror flag, drawn with DMC bit 4
  (source lines read backwards).
- **Frame events:** a list of `FE_SOUND` + effect (word), `FE_SIGNAL` + signal (byte) and
  `FE_PALETTE` + DMPL + ticks, ending with `FE_END` (0).
- **Frame (8 bytes):** image bank, sheet x, sheet y, w, h, dx, dy (signed offset from the
  hitbox's top-left to the frame's top-left), padding. What falls off the screen is cut.

**Packing constraint:** the security check 2 byte has to stay unused. For program id *p*, row
`checksum(p) & 15` of the table names three file offsets (all below `0x8C00`). At least one
of them must hold no code or data. For id 0 those offsets are `08A7`, `5673` and `6B41`, so the
demo keeps banks `$22`-`$23` empty. The compiler leaves out of its image banks the bank pair
holding the row's highest offset above `0x4000`; every row but row 10 has one, and row 10's
offsets are all in bank `$21`, which is free unless the code and data fill it.

## Milestone 2 (2026-12-01)

The player walks with an idle and a two-frame walk animation in four facings; left is the
right side mirrored by the DMA. Solid grid cells and solid actors (the old man, who blinks)
block it. A door on the right of the room leads to a garden, and its gate leads back. The tests
check walking speed, the animation frames, mirroring, the walls, the old man, both scene
changes and the arrival points. Each check also compares the screen pixel for pixel with the
composite worked out from RAM.

## Scripts (`engine/vm.s`)

Up to 8 threads run bytecode, each with a PC, a 16-word stack and a wait state. Every tick,
after the actors have moved, each thread whose wait is over runs until it yields: a wait, a
scripted walk, a scene change, `stop`, or 100 instructions. Values are 16-bit.

- **Starting scripts.** A scene's init script starts when the scene does (owner: none).
  Pressing A (B in a platformer, where A jumps) while facing an actor with a talk script
  starts that script, owned by the actor, unless it is already running. Triggers start their scripts (above). A scene change ends
  every thread and unlocks the player.
- **The stack** holds 16 words. PICK and PUT reach entries below the top, which is how the
  compiler keeps script parameters and loop counters there.
- **Locking.** LOCK records which thread locked the player; when that thread stops, the
  player is unlocked.
- **Actor operands** are scene actor indexes (0 = the player) or `SELF` ($FF): the owner,
  or the player for scene scripts. Scene scripts' actor variables are the player's.
- **Scripted walks** move at the actor's speed (ASPEED, AMOVET), or a pixel a tick if it
  has none, x first, with the walk animation. They go through everything, unless AMOVEV
  asks them to collide (`F_COLLIDE`): then each pixel goes through `try_move`, as the
  player's do, with the player counted as solid too, and the walk ends where it is blocked
  (the actor facing the way it tried, idle, and a waiting thread going on). Blocked across,
  it doesn't go on down. A walk for an inactive actor (the absent player of a point-and-click scene) does
  nothing and doesn't wait, and without a player, A talks to no one.

| Op | Name | Operands | Effect |
|---|---|---|---|
| 0 | STOP | | end the thread |
| 1, 2 | PUSH, PUSHB | word, byte | push a constant |
| 3, 4 | LOAD, STORE | var | push / pop a global variable |
| 5, 6 | LOADL, STOREL | n | the owner's actor variable n (0-3) |
| 7, 8 | FLAG, SETFLAG | flag (word) | push 0/1; pop and set or clear |
| 9 | ALU | op | pop b, a; push a op b: add sub mul div mod and or xor, eq ne lt le gt ge (signed, 1/0), min max; not neg abs are unary. div truncates towards 0 and mod takes the dividend's sign; x/0 = 0, x%0 = x |
| 10-12 | JMP, JZ, JNZ | address | jump; pop and jump if zero / not zero |
| 13, 14 | CALL, RET | far pointer | the return address and the caller's bank go on the thread's stack (two entries); RET takes them back |
| 15, 16 | WAIT, WAITV | ticks (word) / pop | wait that many ticks (0: until the next tick) |
| 17 | WAITBTN | pad mask, pad2 mask | wait for one of those buttons to be pressed |
| 18, 19 | LOCK, UNLOCK | | stop / restore D-pad control of the player (also restored when the locking thread stops) |
| 20 | AMOVE | actor, x, y | walk there; the thread waits until it arrives |
| 21 | APOS | actor, x, y | put it there |
| 22 | AFACE | actor, facing | |
| 23, 24 | ASHOW, AHIDE | actor | visibility (a hidden actor still blocks) |
| 25 | SCENE | scene (word), x, y | change scene; the player arrives at x, y (hitbox), keeping its facing |
| 26 | RND | | pop n, push 0 .. n-1 |
| 27, 28 | DUP, DROP | | |
| 29 | START | address | start another thread with the same owner |
| 30 | TEXT | string | show it in the text box; wait for A; close it |
| 31 | CHOICE | string, cancel | prompt line plus 1-2 option lines; Up/Down/A or a tap; push the option's index. B picks the cancel index ($FF: B does nothing) |
| 32, 33 | PICK, PUT | n | push a copy of the entry n below the top / pop, then store in the entry n below the top |
| 34 | AGET | actor, property | push its origin x (0), origin y (1), facing (2), or 1 if visible (3) |
| 35 | AMOVEV | actor, how | pop y, x (origin): walk there; bit 0 of how: the thread waits until it arrives; bit 1: stop at walls and solid actors (Scripted walks, above) |
| 36 | APOSV | actor | pop y, x (origin): put it there |
| 37 | AFACEA | actor, other | face the other actor: sideways if it is further across than up or down |
| 38 | STARTA | actor, address | start a thread owned by that actor |
| 39 | SCENEV | scene (word), facing | pop y, x (the player's origin): change scene, facing that way ($FF: keep it) |
| 40 | SAVE | table (word) | write the saved variables into the BIOS record (below) |
| 41 | LOADSAVE | table | if the record holds a save: read them back, push 1; else change nothing, push 0 |
| 42 | HASSAVE | table | push 1 if the record holds a save, else 0 |
| 43 | ERASE | table | clear the version and checksum: no save until the next SAVE |
| 44 | ENGINE | value | push an engine value: 0 the last touch column, 1 its row, 2 ticks since power-on, 3 the scene playing (its word, as SCENEV names it, kept in `cur_scene` by `scene_start`), 4 the option last picked in a choice, B's cancel too (`last_choice`, kept across scenes; 0 before any), 5 the level playing (`cur_level`, kept across scenes; 0 before any), 6 the room (Objects, below), 7 1 while the stylus is held, 8 what the last TAP found (`tap_res`, Touch in Objects, below) |
| 45 | MUSIC | song (word) | play it from the start on channels 0-2 (0: stop the music) |
| 46 | SFX | effect (word) | play it on its channel, over the music |
| 47 | PWSHOW | table (word), bytes, chars | show the password in the text box; wait for A (Passwords, below) |
| 48 | PWENTER | table, bytes, chars | the entry screen; push 1 if a password was entered (its variables loaded), else 0 |
| 49 | AANIM | actor, animation, wait | play it from its first step; idle and walk leave it alone until it ends or ARELEASE. wait = 1: until it is over (Animations, below) |
| 50 | ARELEASE | actor | back to idle and walk |
| 51 | APAL | actor, DMPL, ticks | draw it with that pen map: from now on (ticks 0), or as a flash for that many ticks |
| 52 | AWAITSIG | actor, signal | wait until its animation shows a frame that sends the signal |
| 53 | AEND | actor, script (word) | its animation-end script (the compiler's scene init sets it) |
| 54 | AMOVET | actor, type, speed (word), width | how it moves itself (`MOVE_*`), how fast (8.8) and a zigzag's sway (Actors that move themselves, below) |
| 55 | ASPEED | actor, speed (word) | its speed, 8.8; for the player, how fast the D-pad walks it (kept across scenes) |
| 56 | AHIT | actor, group, hit-by, script (word), stomped script (word) | its collision group, the groups whose touch starts its hit script, the script, and the script the player landing on it starts (0: none; Hits, Platformers' Stomping, below) |
| 57 | ALAUNCH | actor, sprite, way, speed (word), group, lifetime | a projectile from the actor's centre, the way it faces (way `$FF`) or the given way, diagonals included (`launch`) |
| 58 | AREMOVE | actor | it stops being active and its threads end (not the player) |
| 59 | TEXTTOP | string | as TEXT, in a box at the top of the screen (Text, below) |
| 60 | CHOICEG | string, cancel, count | as CHOICE with 3-4 options, two to a line |
| 61 | NUMBER | string, least (word), most (word) | pop the starting value; a number entry under the prompt; push the number picked (Text, below) |
| 62 | ATTACH | slot, pad mask, pad2 mask, script (word) | from now on a press of the button starts the script, owned by this thread's owner (Input, above) |
| 63 | DETACH | slot | the button starts nothing |
| 64 | TRANS | transition | the next scene change fades (`FX_FADE`) or flashes (`FX_FLASH`) (Drawing, above) |
| 65 | SHAKE | ticks, pixels | the screen shakes that long, by that much; doesn't wait (Drawing, above) |
| 66 | PRINT | string (word), column (`$FF`: centred), row, ink | pop the string's values; write it in the printed text's cells (Printed text, below) |
| 67 | CLEARTXT | first, last | empty the printed text's rows from first to last |
| 68 | MENU | actor, count, column, column 2, row, flags, start, cancel, dx, dy, a string (word) per option | pop the options shown (bit n: option n); a menu in printed text; the thread waits; push the option picked (Menus, below) |
| 69 | LEVEL | | pop n; queue level n's scene, where the player arrives and its facing, from `g_levels`, and n becomes `cur_level`; 0 or past the last level: the scene after the levels, and `cur_level` 0 (Levels, below) |

Scripts live in data banks (Banks, above); jumps stay in the script's bank, and CALL crosses
banks. `engine/vmtest.s` runs every opcode, and `vm_ops_compute` checks the results.
`crates/gc-studio/tests/banking.rs` runs a game with six scripts of about 6 KB each (more
than twice the engine's banks), a custom script with parameters calling another across
banks, text from a far bank, and a second scene whose grid replaces the first in RAM.

## Animations (`engine/engine.s`)

Every tick each active actor clears its signal, counts down its flash, moves, then steps its
animation. A step's frame events happen when the step starts: as an animation starts or
restarts (a new animation, a new facing, a scene's start), as it moves on a step, and as a
loop comes round. `FE_SOUND` plays the effect as SFX does, `FE_SIGNAL` sets the actor's
signal for the rest of the tick, and `FE_PALETTE` does what APAL does.

- **Loop modes.** A loop animation goes round. When a once or hold animation's last step is
  over, the actor stays on that step (its "ended" field) and its animation-end script starts,
  owned by the actor. Then a once animation a script set goes on to its next animation (still
  set by the script), or with none back to idle and walk. As the standing or walking
  animation, once acts as hold.
- **Scripts' animations.** AANIM sets the animation and the "set by a script" field, so the
  player's D-pad and scripted walks change neither the animation nor the facing while it
  plays (the player still moves). AFACE still turns it, from its first step. ARELEASE clears
  the field and goes back to animation 0. A thread waiting in AANIM (`TS_ANIM`) goes on when
  the actor plays another animation, its animation ends, or it is released. AANIM and
  AWAITSIG don't wait for an inactive actor (the absent player of a point-and-click scene).
- **Signals.** AWAITSIG first checks the signal sent this tick, so a script that plays an
  animation whose first frame sends a signal and then waits for it goes straight on. Otherwise
  it waits (`TS_SIGNAL`): actors animate before threads run, so a waiting thread sees the
  signal in the tick its frame starts.
- **Palettes.** The DMA maps each source pen through DMPL (2 bits a pen, pen 0 lowest), and
  a transparent blit skips source pen 0 before the map, so sprites stay see-through whatever
  the effect. Flash and silhouette draw pens 1-3 in one pen; remap draws each as another.
  `render` draws an actor with its flash DMPL while the flash lasts, else its own, else
  `PALETTE`.

`crates/gc-studio/tests/animation.rs` plays an attack (once, going on to a hold pose)
whose first frame sends a signal and plays a sound effect and whose second flashes: the
script catches the first signal in the tick it is sent and the pose's signal 12 ticks later,
the screen shows each frame and the flash for 3 ticks, the chip plays the effect, the
animation-end script runs as each ends, waiting for the attack lasts its 12 ticks, a release
goes back to idle, and a remapped and a silhouetted actor are drawn in their pens.

**Buttons with scripts** (`check_keys`, each tick after the touch check). ATTACH puts a script
in one of nine slots (up, down, left, right, A, B, C, D, Pause: `keys`, 5 bytes each: the
masks, the script's far pointer and the owner); a scene start clears them all, and DETACH one.
A button newly pressed starts its slot's script, owned by whatever owned the thread that
attached it, unless the text box is open or the player is locked (so the A that closes a text
box starts nothing), or the thread it started last is still running: `thread_start` clears a
thread's `T_KEY` and `check_keys` sets it to the slot + 1. With no thread free, nothing
starts. A still talks and jumps as usual. `crates/gc-studio/tests/buttons.rs` plays it under
the open BIOS: A each press, B not again while its script waits, nothing while a text box is
open, a script that detaches its own button, and a scene change taking every one away.

## Platformers (phase 7, `engine/motion.s`)

A platformer scene's player has the gravity flag, and `move_platform` moves it in place of
the top-down walk. Everything counts in ticks, as the rest of the engine does.

- **Walking.** Left and Right walk at `PLAYER_SPEED`; Up and Down do nothing off a ladder.
  The player faces right or left (it turns to the right if it came in facing up or down).
- **Running** (phase 12). With the run button held (`RUN_MASK`, its bit in `pad2`: B, C or D;
  0, the default, none), Left and Right move it at `RUN_SPEED` instead, carrying the fraction
  in the same `speed_acc`, and it plays `ANIM_RUN`. Not on a ladder: it climbs at
  `PLAYER_SPEED`. `plat_run` keeps the button for the tick (0 while locked). The compiler
  numbers `run` with the other animations only when the game has a run button (else
  `ANIM_RUN` is `ANIM_WALK`), and a sprite without `run` runs with its `walk`. B still talks
  when it is the run button.
- **Jumping.** A on the ground sets the speed down to `JUMP_VY` (8.8, negative). Each tick the
  speed gains `GRAVITY`, up to `MAX_FALL`, then the y (8.8, the fraction in the y field's low
  byte) gains the speed, and the player moves a pixel at a time towards the new row, stopped
  by solid cells, solid actors and the screen's edges. Letting go of A while rising halves the
  speed up each tick, so a tap jumps lower. The compiler works out `JUMP_VY` from the jump
  height in pixels by running the same sums (`Platform::jump_speed`).
- **Landing.** Falling onto the top of a one-way cell or of a ladder (a ladder cell with no
  ladder above it) stops the player there; from below and from the sides it passes through
  them. While it stands on something (any of these, or the bottom of the screen) its speed
  and fraction stay 0.
- **Dropping through** (phase 12). Down and A, standing on a one-way cell, move the player a
  pixel down into it instead of jumping: its feet are no longer on a cell's top, so it doesn't
  land there, and gravity takes it. If something solid is under it too (a wall cell or an
  actor beside the platform's end), it stays. A ladder's top isn't dropped through: Down
  climbs down it first, as before. On solid ground Down and A jumps.
- **Ladders.** Up with a ladder cell in the player's centre column, anywhere over its hitbox,
  or Down with one there or right below its feet, starts climbing: no gravity, Up and Down
  move it at `PLAYER_SPEED`, and Left and Right still walk. It stops climbing when no ladder
  is left beside it or just below its feet (at the top it then lands on the ladder's top),
  when it reaches solid ground going down, or when A jumps it off.
- **Animations.** Climbing plays `ANIM_CLIMB` facing up (a sprite can draw the player's
  back), in the air `ANIM_JUMP` while rising and `ANIM_FALL` after, on the ground idle or
  walk; all through `auto_anim`, so a script's animation still wins. The compiler numbers
  `jump`, `fall` and `climb` with the scripts' animations when a project has a platformer; a
  sprite without `fall` falls with its `jump`, and one without either uses idle.
- **Locked.** While the player is locked or the text box is open the buttons count as up:
  it doesn't walk or jump, and a jump in progress is cut short, but gravity goes on. B talks,
  as A does in top-down scenes.
- **Stomping** (phase 13). Each pixel the player falls, `stomp` looks for an active, visible
  actor with a stomped script (`A_STOMP`, set by AHIT) whose hitbox's top is the row just
  below the player's feet and across from them. Found, its stomped script starts, owned by
  it; the player bounces (its speed down set to `JUMP_VY`, so holding A bounces higher) and
  that pixel isn't moved. Both actors' `A_TOUCH` bits for each other are set, as if they had
  touched last tick, so the landing is no hit either way; from the side it is a hit as
  usual. `A_STOMP` stays: every landing is a stomp, so an actor that isn't removed can be
  bounced on again. The compiler gives a `stompable` actor without a `stomped` script one
  that removes it.
- **Moving platforms** (phase 13). `MOVE_PLATFORM` (`move_ride`) moves an actor its speed's
  pixels a tick the way it faces, through walls and actors, turning back (its facing, `A_DIR`,
  flipped) every `A_LIFE` pixels (counted in `A_MTIMER`). Before each pixel `rider`
  checks whether the player stands on it (a platformer's player, on the ground, not
  climbing, its feet just above the platform's top and across from it); a rider is carried
  the same pixel through `try_move`, first when going up so the platform never moves into
  it, and `ride` says so for the tick (1 on it, 2 carried). A player in the platform's way
  is pushed a pixel, walls stopping it. The compiler makes such an actor solid and puts its
  `range` (48 pixels when left out) in `A_LIFE`.

Actors that move themselves fall the same way (`fall`), below.

`crates/gc-studio/tests/platformer.rs` drops through a platform (and not through a ladder's
top, or with Down alone), runs with and without a run animation, and checks a run button
does nothing when the game has none, bounces off a stompable actor (removed, or its script
run on each landing) and is hit walking into one, and rides a platform across, up and down
and is pushed by one; the editor's walking preview runs the same moves and
`it_jumps_falls_and_climbs_as_the_engine_does` compares it with the engine tick by tick.

`crates/gc-studio/tests/platformer.rs` plays a level under the BIOS: standing still on the
floor, walking, a held jump rising exactly its height and a tap jumping lower, the jump and
fall animations, jumping up through a one-way platform and landing on it, walking off its
end and dropping onto it from above, a ladder climbed (hanging still with no gravity), stood
on at the top, climbed down to the floor and jumped off halfway, a ceiling stopping a jump,
and B talking while A jumps. `the_example_plays` runs `examples/platformer` through: up a step,
up the ladder, talking to the old man on the ledge (A closes the box without jumping), and
into the cave.

## Actors that move themselves (phase 7, `engine/motion.s`)

The scene's init script gives an actor a movement type and a speed (AMOVET); `move_actor`
moves it each tick it isn't walking for a script, `speed` pixels (8.8, the fraction carried
over in its own field), a pixel at a time through `try_move`, so walls, solid actors and the
screen's edges stop it. Nothing moves by itself while the text box is open. Walking picks the
walk animation and standing the idle one, through `auto_anim`, so a script's animation wins.

| Type | Moves |
|---|---|
| wander (1) | every 32-95 ticks it chooses: stand (half the time) or walk one of the four ways; stopped by something, it stands until it chooses again |
| follow (2) | a pixel towards the player each step, across and up or down (hitbox centres), facing the way the player is further; it stands while it touches the player, or with no player |
| patrol (3) | the way it faces; stopped, it turns back (down/up, right/left) and stops for the tick |
| projectile (4) | its way (a facing or a diagonal), through actors; removed when its lifetime (ticks) runs out or anything else stops it |
| fly (5) | the way it faces, through walls and actors; past an edge of the screen it comes back in at the other side |
| zigzag (6) | as fly, and a pixel across its way each step, turning back every *width* pixels |

In a platformer the compiler gives actors that wander, follow or patrol `F_GRAVITY`: they fall as the
player does (`fall`, without jumps or ladders), walk only right and left, and show `ANIM_FALL`
in the air. A patrol standing on a cell's top also turns back where the cell under its leading
edge after the step is open: at a ledge.

**Speed.** ASPEED sets an actor's speed, used by its movement and its scripted walks. For the
player it sets `player_speed`, which the D-pad walk uses: `PLAYER_SPEED` at power-on, kept
across scenes.

## Hits

Each actor has a collision group (one bit: `GROUP_PLAYER`, which scene start gives the player,
or `GROUP_1`-`GROUP_3`), the groups that hit it, and a hit script (AHIT). After the actors move
each tick, `check_hits` takes every active, visible actor with groups to be hit by, and finds
the active, visible actors of those groups that touch it: overlap its hitbox grown by a pixel
each way, so a solid actor the player walks into touches it too. Those that touch it now but
didn't last tick (a bit per actor) start its hit script once, owned by it, and every projectile
among them is removed. Touching for a while is one hit; a hidden or removed actor starts again.

**Projectiles** (ALAUNCH) take the first inactive actor slot after the player (none free:
nothing happens), cleared but for the rectangles it last drew, which are restored as usual.
They start with their hitbox centred on the launcher's, standing (idle) in their facing, and
no actor counts as already touching them. **AREMOVE** makes an actor inactive and ends the
threads it owns, closing the text box if one of them has it open and unlocking the player if
one locked it; a thread that removes its own actor ends there. The player is never removed.

`crates/gc-studio/tests/actors.rs` plays them under the BIOS: a patrol going edge to edge at two
pixels a tick and turning at walls, a follower that walks up to the player and stops touching
it, then follows again, a wanderer that roams a walled pen, a ghost passing through the player
(a hit per pass) and a solid crate the player walks onto (a hit per touch), bullets launched with
B that fly through an actor not hit by their group, hit a target that removes itself, and stop
at a wall, a turret whose bullets hit the player's hit script every 40 ticks, a lifetime, a
platformer patrol that falls onto a platform and walks it end to end without falling off, and
`set_speed` for the player and for a scripted walk. `examples/platformer`'s cave has a slug
that patrols the floor and sends the hero back to the entrance.

## Shmups (phase 7, `engine/engine.s`)

A shmup scene's player has `F_SHMUP`. It moves eight ways with the D-pad as a top-down player
does, but never turns: it keeps the facing it came in with, and plays walk while it moves. `fire`
launches the project's shot while A is held, one at once and then every `SHOT_COOLDOWN` ticks,
not while the player is locked or the text box is open: `SHOT_SPRITE` flying `SHOT_DIR` (a
facing or a diagonal, `DIR_DOWN_LEFT` 4 to `DIR_UP_RIGHT` 7) at `SHOT_SPEED`, in `SHOT_GROUP`,
through the same `launch` as ALAUNCH. B talks, as in platformers.

Enemies are actors with the fly and zigzag patterns (above), hit scripts and scripts that launch
their own projectiles; a projectile going a diagonal faces down or up. Each tick's logic
(every actor's movement, then `check_hits`) has to fit in the tick: `tests/shmup.rs`'s
`the_example_plays` fires for 1200 frames with all 15 actor slots in use at its busiest and
checks the logic ran a tick per tick.

`crates/gc-studio/tests/shmup.rs` plays: the ship flying eight ways at its speed keeping its
facing and kept on screen, a shot from its middle, a shot every 10 ticks while A is held, shots
hitting an enemy in their group and not a hidden one, a zigzag swaying 16 pixels down the screen
and back in at the top, a fly crossing the screen through a wall and wrapping, a diagonal
projectile, and the compiler's checks. `examples/shmup` (Saucers) has zigzagging saucers and a
dart that drop bombs, a score and lives.

## Scrolling (phase 7)

Any scene can be larger than the screen: it takes its background's size (Drawing, above), and
everything in it lives in 16-bit world pixels: actors, triggers, walls, scripted moves,
projectiles (which leave at the scene's edges), and fly and zigzag actors (which wrap round
them). Touch stays in screen cells. Scripts give and get world positions (APOSV, AMOVEV,
SCENEV, AGET; APOS, AMOVE and SCENE take bytes, for the first 256 pixels).

`crates/gc-studio/tests/scrolling.rs` compares the whole screen with the background at the
camera plus the actors: the camera following the player across a 600x160 scene and stopping
at its ends, a wall at x 480, the view across the corner of four blocks in a 520x520 scene,
an actor cut at the screen's left edge, talking to an actor and a trigger past x 512, and how
fast it draws while scrolling. `examples/scroller` is an 800x160 platformer trail.

## Saves (`engine/save.s`)

In the save bank (Banks, above) since phase 13's milestone 5 (2026-12-07; the text bank before
that, since phase 11's milestone 0), with the save and password tables the compiler writes
after it: about 1.4 KB the engine's 16 KB no longer holds. The text box it opens is reached
through `tx_show_text`, `tx_put_char` and `tx_close_text`. The opcodes (`op_save` to `op_pwenter`) and `pw_tick` are stubs beside the `tx_`
routines that call `sv_save` to `sv_pw_tick` there and go on with the script themselves
(`vm_next`, `push_next`, `text_wait`). The BIOS's service `4C` is called from the save bank at
MMU3, as it was from bank `$21` before: the save tests pass under both BIOSes.

The BIOS keeps one 64-byte record per program id in battery RAM (`FC60-FEDF`, 10 records:
the id, a byte the BIOS takes from the caller's r2, then 61 data bytes). SAVE calls service
`4C` (the id in rr0, r2 = 0; the VM's registers are pushed around the call), which finds or
makes the record, moves it to the front (the BIOS keeps the records most recently used
first) and returns the address of its data; a new record's data is left partly as it was.
LOADSAVE, HASSAVE and ERASE look for the record themselves and never make
one, so a game that only checks for a save doesn't push another game's record out of the 10.
The engine's layout of the data:

| Byte | |
|---|---|
| 0 | the layout version (1-255; 0: no save) |
| 1 | checksum: the program id's two bytes, the version and the 59 packed bytes added up, XOR `$A5` |
| 2-60 | the saved variables, packed low bit first: a flag 1 bit, a number its width |

A record is a save only if both the version and the checksum match, so a new record, an
erased one or one saved by an older layout reads as no save. The table the compiler writes
(`g_save`): the program id (word), the layout version, the entry count, then per variable
its width (bit 7: a flag), its index or flag number (word) and its minimum (word; numbers are
stored minus it, so a number in 0..255 takes 8 bits). A number outside its declared range is
saved cut to the width.

`crates/gc-studio/tests/save.rs` plays one game over three power-ups with the battery RAM
carried over: the values come back, a new layout version reads as no save, and so do an
erased record and one with a changed byte. A second game with another id (whose bytes add up
to the same) starts with no save on the first game's battery, and the first keeps its save;
checking, loading and erasing make no record; and the stack the BIOS call uses is measured:
about 18 bytes below the main loop's (from `03FB` to `03E9`), with 40 to spare. The save
opcodes need the BIOS, so `engine/vmtest.s` doesn't run them; this test does.

**Passwords** (`engine/save.s`, after the save opcodes). The variables listed in
project.json's `save.password`, as a string to write down. The compiler writes their table
(`g_pass`) in the save table's format and passes the length: bytes (a checksum, then the
variables packed as a save packs them, at least one byte) and characters (5 bits each). The
checksum is the program id's two bytes, the layout version and the packed bytes added up,
XOR `$5A`; the packed bytes are then XORed with a stream from it (k = 5k + `$3B`), so one
changed value changes the whole password. Every 5 bits, low bit first, is a character of
`ABCDEFGHJKLMNPQRSTUVWXYZ23456789` (no I, O, 0 or 1). At most 20 characters: 88 bits of
variables. `crates/gc-studio/src/password.rs` is the same scheme in Rust.

- PWSHOW packs the variables into `pw_buf` and shows `YOUR PASSWORD:` with the code in fours
  below it; A closes the box, as TEXT.
- PWENTER shows a `_` for each character on the first line and a keyboard on the next two
  (16 keys a line, the selected key drawn inverted: `text_inv` makes `put_char` XOR the glyph).
  The thread waits in `TS_PASSWORD`; each tick `pw_tick` moves the selected key with the
  D-pad, A types it, B rubs out the last character. Once every character is typed, A turns
  them back into bytes, undoes the stream and checks the checksum: right, the variables are
  loaded and 1 is pushed; wrong, nothing changes and 0 is pushed. B with nothing typed gives
  up (0).

Touch doesn't type: the text box's lines (12 pixels apart) don't line up with the touch
grid's 16-pixel rows. `crates/gc-studio/tests/password.rs` checks, under the BIOS, that the
shown password is the Rust encoder's, that typing it (with a mistake rubbed out) loads the
variables and takes the then branch, and that a wrong one or giving up takes the else branch.

## Sound (`engine/sound.s`)

The chip has two wavetable channels (SG0, SG1: 32 steps of 4 bits, low nibble first in
`60-6F` / `70-7F`) and a noise channel (SG2), each with a level (0-31) and a 12-bit time
constant n: a tone is 5 MHz / (32 x (n - 1)) Hz in the emulator's model, fitted to recordings
(the FPGA core says n + 1; the compiler's note table can be recalibrated). There are no
envelopes or note lengths in hardware, so the driver steps once a tick from `update` and
sets every channel's level, period and enable bit (SGC, with the master gate b7) itself. The
engine writes SGC = 0 at boot: the BIOS leaves sound as it was.

Six players: music on channels 0-2 and an effect per channel. A channel plays its effect
while one runs, else its music, which keeps time underneath. A channel's wave RAM is
rewritten only when its instrument changes, and its time constant only when that changes,
with the channel switched off meanwhile (whether writes while playing are safe on hardware
is unknown, and between the TH and TL writes the value is half old, half new). On the noise
channel a note's time constant sets the noise's rate: the name picks a timbre, not a pitch.
`engine/vmtest.s` doesn't run MUSIC and SFX (they need song data); `tests/sound.rs` does.

Songs and effects, each with its instruments, are in data banks (Banks, above) since phase
11's milestone 0 (2026-12-07): a short tune took 535-600 bytes of the engine's 16 KB, so a
game's music would have filled it. MUSIC, SFX and frame events take the address of a far
pointer; each player keeps its stream's bank (`PL_BANK`), and the driver maps it at MMU4 to
read a row or an instrument, putting MMU4 back after (`sd_tick`, `sd_music` and `sd_sfx` push
and pop it, so the script's bank is mapped again when MUSIC or SFX goes on). The driver's code
is in the motion bank (Banks, above). The driver steps
from `update`, not an interrupt, so it reads MMU4 as scripts do. `songs_play_from_data_banks_of_their_own`
(`tests/sound.rs`) plays three 5 KB songs from three banks from one script.

Data (the compiler's, from `music/*.json` and `sounds/*.json`): music is ticks per row and a
stream word per channel; an effect is ticks per row, its channel and its stream. A stream is
one command per row: `S_HOLD`, `S_OFF`, `S_NOTE` + time constant, `S_INST` + instrument (then
another command in the same row), `S_LOOP` (back to the start) or `S_STOP`. An instrument is
its 16 wave bytes, then the envelope's length and levels, a tick each, the last held.

**Samples.** A sample effect plays through the DAC (SGDA), which works only with SGC = `$88`,
every channel off: the music goes silent, keeps time, and comes back after. Timer0 (the
BIOS's link-port clock, stopped at boot) interrupts once a sample: selection 1, count 1, so
5 MHz / 1024, 4.88 kHz in the emulator's model. The data is 4 bits a sample, two a byte,
high nibble first, in whole image banks of their own, consecutive, read from `$8000`
through MMU4. The output ramps up to `$80` first and back to 0 after (a pop would mark both
ends otherwise). Two things found in the emulator under the real BIOS:

- Timer0's stub calls the RAM vector on the running register bank and returns itself, so
  the handler pushes what it uses and ends with `ret`. (Timer1's stub switches to bank `$38`
  and keeps MMU2 in that bank's r14 for the `jmp $2142` tail: that tail is wrong here.)
- The BIOS's interrupt code maps its own banks into MMU4 (the Timer0 path sets 3, the clock
  handler others) and doesn't put it back, so the handler maps the sample's bank for each
  read and restores MMU4 after.

An interrupt costs about 225-350 cycles of the 1,130 between them: a playing sample takes a
fifth to a third of the CPU. A DMA blit masks the timer, so samples wait out each blit.
A sample started over one still playing ramps on from the level the first left.

The sample rate comes from Timer0, not vblank or Timer1: the one exception to the timing
rule, as a hardware timer is still not an instruction count. To check on a game.flash cart:

- Timer0 at a count of 1. If the timers count TMxD+1, the rate halves and samples play an
  octave low and twice as long (Timer1's count of 81 would be only 1% out, so the tick
  calibration doesn't settle it). `SAMPLE_HZ` (`crates/gc-studio/src/sound.rs`) and
  `SMP_SELECT`/`SMP_LIMIT` (`engine/sound.s`) change together.
- DMA stalls: only one Timer0 request waits out a blit, so a scene change (two full-screen
  blits) or a text box stretches a playing sample. Cut big blits into strips if it shows.
- The CPU cost above, measured by the emulator's cycle model only.
- `tick_irq` and `smp_irq` must stay below `$6000`: the BIOS stubs map only MMU2.

`crates/gc-studio/tests/sound.rs` records the chip every frame while a game plays music, an
effect over it and then stops: the notes, the envelope a level a tick, the wave RAM changing
to the effect's instrument and back, the music going on underneath, and silence. It also
measures the emulator's output: A4 plays at 440 Hz. A nine-second 300 Hz sample (22 KiB,
so it crosses memory banks and an image bank) takes the chip from the music, plays for nine
seconds at 300 Hz in every bank, and gives the chip back; Timer0 stops.

## Text (`engine/text.s`)

In the text bank (Banks, above): about 1.6 KB of code, the font and the box's patterns that
the engine's 16 KB no longer holds.

The text box covers rows 108-159 on both VRAM pages. The CPU draws it from 13-byte column
patterns, and the characters from the engine font: the studio's 5x7 font, ASCII 32-95, 12
bytes a glyph. Lowercase is drawn as uppercase and anything else as `?`. A string is bytes
ending in 0, byte 10 starts a new line, and byte 1 prints a value popped from the thread's
stack, in decimal (the first byte 1 pops first). There are 3 lines of 31 characters, and more
is cut off; wrapping is the compiler's job.

While the box is open, the player can't move or talk. Actors whose old or new rectangle
reaches into the box are left as they are, and all others go on being drawn, so the NPC
above it keeps blinking. Closing the box restores rows 108-159 from the background on both
pages, and the held-back actors are drawn again on the next frames.

**At the top.** TEXTTOP draws the box over rows 0-51 instead (`tb_top`, set by `box_at`, is
the box's first row and `tb_base` its first character's VRAM cell; `show_text` puts the box
back at the bottom). Closing it restores those rows, actors reaching into them are held back
in the same way, and a full redraw while it is open draws the rows below it.

**Choices.** A choice's first line is the prompt. CHOICE's next one or two lines are options,
one a line, written with two leading spaces; the engine puts the `>` cursor in column 0.
CHOICEG's 3 or 4 options are two a line, the second at column 16 (`GRID_COL`): Up and Down
move a line, Left and Right across, and an option the D-pad would reach past the last stays
put. The compiler pads them, so an option is up to 13 characters there and 29 with two.
Whatever picks the option (A, B's cancel or a tap) also puts it in `last_choice`, which
ENGINE 4 reads.

**Numbers.** NUMBER shows its prompt (up to 2 lines) and `< n >` on the line after it. It
starts at the value it pops (the variable's, which the compiler loads), kept between the
least and the most. Up and Down change it by 1 and Right and Left by 10, kept in range
(past -32768 or 32767 too); a direction held for 20 ticks repeats every 4. A pushes it and
closes the box; the thread waits in `TS_NUMBER`. `num_val`, `num_min` and `num_max` are kept
biased (xor `$8000`) so unsigned compares order them. Touch doesn't change it yet.

**Tapping an option.** A new tap while a choice waits picks the option under it
(`choice_at_touch`): the text line holding the middle of the touch row (lines are 12 pixels
and rows 16, so the bottom row, past the last line, counts as the last line), and for two a
line, touch columns 0-6 the left option and 7-12 the right. The prompt, the screen outside the
box and an empty place do nothing. `crates/gc-studio/tests/text.rs` plays all of it under the
open BIOS: the top box (both pages, then the bottom one), the D-pad round four options and
against the edges of three, B's cancel, taps on both layouts, and numbers (steps of 1 and
10, both ends of a range, a negative range, the 16-bit limits and a held direction).

## Printed text (phase 11, `engine/text.s`)

PRINT and CLEARTXT run in the text bank, reached through stubs (`op_print`, `op_cleartxt`).
Printed text is a grid of 13 rows 12 pixels apart (the text box's line spacing) and 33 cells 6
pixels wide, in RAM at `EF00` (`pt_cells`): a cell holds its character, bit 7 set for light
ink, 0 when empty. PRINT formats its string with its values into `pt_buf`, cut at the row's
end, and copies it into the cells from its column, or from `(33 - length) / 2` when centred.
Cells past its end keep what they had. The cells stay until CLEARTXT empties their rows or a
new scene starts (`scene_start` clears them).

The screen is drawn from the cells, after the actors, so text is always on top:

- **Which rows.** `pt_mark` marks the rows of text that a restored or drawn rectangle reaches
  in `pt_rows`, for the page being drawn; a full redraw marks every row. Only rows that hold
  text (`pt_live`) are drawn. With nothing printed (`pt_used` 0), none of this runs.
- **The letters.** `print_draw` draws each non-empty cell of a marked row as a transparent
  DMA blit from a font sheet the compiler puts in an image bank (`PT_FONT_BANK`, `PT_FONT_X`,
  `PT_FONT_Y`: characters 32-95 in two rows of 32, 6x8 cells, ink pen 3), so only the
  glyph's own pixels change; VRAM can't be read back to mix them in. The pen map draws the
  ink black or, for light ink, white (`PALETTE_LIGHT`), through the screen effect like
  everything else, so text fades with the screen.
- **Changing text.** When PRINT changes a cell, or CLEARTXT empties a row that held text,
  the row is wiped on both pages (`wipe_row`, `pt_wipe`). Before the actors are drawn,
  `pt_restore` copies the background back over the 8 pixel rows of each wiped row and marks
  the row. The actors are drawn over it as on every frame, then the row's text. Printing the
  same text again changes no cell and costs nothing, so a score printed every few ticks is
  cheap: the shmup keeps up with its score printed every 30 ticks
  (`crates/gc-studio/tests/shmup.rs`).
- **The text box.** Rows under the open box aren't drawn. Closing the box marks every row
  on both pages, so the text under it comes back. This is not a full redraw: the next box
  may open at once, and a full redraw with the box open loses an actor that stands half
  under it.

`crates/gc-studio/tests/cards.rs` checks all of this on the screen, on both pages: both inks,
centring, a value, a full row, text over a moving actor, clearing a row and then all rows,
printing over text, the text box and a new scene. The editor's preview
(`gc_studio::engine::printed`) is checked against the console's pixels.

## Menus (phase 11, `engine/menu.s`)

MENU's code is in the text bank, after the font. Its stub (`op_menu`) reads the cursor actor
operand, which needs `vm_actor` for `$self`, then calls `mn_show` there. The thread then
waits in `TS_MENU`, and the scheduler calls `menu_tick` each tick (`ui_tick`). There is one
menu at a time; its state is in RAM at `F0DF`.

- **The options shown.** The compiler pushes a mask: the options without a condition, plus,
  for each condition that holds, its option's bit. MENU pops it. The options shown take the
  *slots* in order: down one column, or along two side by side, row by row (`MN_TWO`), with
  lines one or two rows apart (`MN_STEP2`). Hidden options close up, and each keeps its
  number: `mn_opt` is each slot's option. The cursor starts at the slot of option `start`,
  or the first.
- **Drawing.** The options are printed text (Printed text, above), written with `pt_write`
  like PRINT: the cursor's cell, a space, then the text from column `mn_col`, or `mn_col2` for
  the second column. The compiler puts the second column four cells after the widest option.
  The cursor is a `>` in the cursor's cell. With `MN_SPRITE` it is an actor instead: its
  hitbox is put at 6 x column + dx and 12 x row + dy, from the camera, where the compiler
  works out dx and dy to centre the hitbox on the cell (5 across, 4 down).
- **Input.** Up and Down move a line, and Left and Right move across two columns. With
  `MN_WRAP`, going past the last line goes round to the same column's first, and back. A
  picks; B picks `mn_cancel` unless it is `$FF`. A tap picks the slot under the touched cell:
  the printed row holding the cell's middle, else its top, else its bottom, where the cell
  (about 15 pixels across, `touch_x`) reaches the slot's cursor or text. With two columns,
  the cell's middle picks the column. Touch rows are 16 pixels and printed rows 12, so with
  lines one row apart some options can't be tapped; two rows apart, every one can.
- **The pick.** It empties the menu's cells, clears `menu_open`, and puts the option in
  `last_choice` (engine.choice) and on the stack. With no option shown, the menu picks `$FF`
  at once.
- **While it waits.** `menu_open` stops the player walking, firing and jumping, talking, taps
  on the scene and attached buttons, as the text box does. Actors that move themselves keep
  moving, so a title screen stays alive. A new scene, or the end of the menu's thread
  (`end_owned`), clears `menu_open`.
- **A pause menu** (`MN_PAUSE`, the event's `pause`) sets `menu_open` to 2. Then `update`
  skips the actors (their moves, scripted walks, animations and flashes), hits, triggers,
  talking, taps and attached buttons, and `run_threads` runs only threads waiting on a menu,
  so every other wait holds where it was; sound and the tick count go on. Pause, like B,
  picks the cancel option, so Pause opens the menu (through ATTACH) and Pause closes it.
  When it closes, the printed text's wipe draws back what it covered. A pause menu clears
  the printed text in its own cells, so a score on the same rows must be printed again.
  `cards.rs` checks a pause (a flying actor and a counting loop held, the screen unchanged,
  then running again); `tests/quest.rs` pauses under either BIOS. It cost the engine 26
  bytes and the text bank 12.

`engine.saved` (for a Continue option) compiles to HASSAVE with the save table, so it needs
a saved variable. `crates/gc-studio/tests/cards.rs` plays menus under the open BIOS: moving
and picking, wrap, the start, B's cancel, hidden options (a Continue shown once there's a
save), two columns, taps (and a tap beside the text), an actor as the cursor, and buttons
waiting while a menu is open. It also checks the compiler's errors, and that the editor's
layout (`gc_studio::script::menu_place`) matches the screen.

## Levels (phase 11)

`levels` in project.json lists the levels in order: each a scene and where the player arrives
(its sprite's origin; left out only in a point-and-click scene) facing which way (left out:
as it faced). `levels.after` is where the game goes after the last; left out, the start. The
compiler writes `g_levels` with the engine's tables: the count, then 7 bytes an entry (the
scene's word, the player's hitbox x and y, a facing or `$FF`), entry 0 being the scene after
the levels. LEVEL (in the engine, about 60 bytes) pops n, takes entry n, or 0 when n is 0 or
past the count, queues it as SCENEV does, sets `cur_level` and yields; the scene change ends
every thread, as any does.

- `level.next` compiles to `ENGINE ENGINE_LEVEL; PUSHB 1; ALU ADD; [TRANS fx]; LEVEL`, so it
  begins at level 1 when none is playing, and after the last level goes to `levels.after`
  with `cur_level` 0 again: a title card there starts the levels over.
- `level.go` is its expression, then the same. `engine.level` reads `cur_level` (ENGINE 5).
- `cur_level` sits at `E4FE`, the word below `vars`, so it is variable `$FFFF` to `var_at`.
  `levels.saved` puts it first in the save table and `levels.password` first in the password
  table, in the bits 0 to the number of levels need, with no engine code of their own.
  Scene changes leave it alone; the engine clears it at power-on.

`crates/gc-studio/tests/levels.rs` plays a list through to its end and round again (a scene
used for two levels, a top-down level placing and turning the player), `level.go` from a
variable, to 0 and past the end, and the level kept in a save and in the password; it also
checks the compiler's errors. `tests/layout.rs` checks that `cur_level` is the word below
`vars`.

## Objects (phase 16, milestone 0: the design, 2026-12-19)

An adventure's items (the bone, the bucket, the key) are **objects**: things that stay where
they were left. Today an actor belongs to its scene and is rebuilt from the scene's data
each time the scene starts, so a key picked up comes back when its room is entered again
(the Key kit's). Milestone 0 decides how objects persist, how many fit, what the save keeps,
and the genre's jump. Measured on 2026-12-19: the engine 8,873 of its 10,240 bytes,
the motion bank 3,462 of 4,096, the text bank 3,673 of 8,192, the save bank 1,411 of 5,376
(`tests/layout.rs`'s budgets).

**(a) Who keeps them: an object table in RAM, read by the engine.** The other choice was the
compiler alone: each object a few hidden global variables, and every scene's On enter script
placing an actor for each object that is there. It needs no engine code, but it doesn't
work. An object can be dropped in any room, so every room would need an actor of its own for
every object that can be carried, and 20 objects don't fit 16 slots. The engine has no
opcode that changes an actor's sprite, so one pool of actors can't stand in for them either.
It would also take three of the 256 global variables per object and a block of script per
object per scene. So:

- `objects` in RAM (`F100-F1FF`, after the menu's, with `cur_room` and `ob_left` before
  it), 4 bytes each (`OB_*`): the room (a scene's index, byte; `OB_CARRIED` `$FF`,
  `OB_GONE` `$FE` out of the world), the cell across and the cell down (bytes: 8x8 cells,
  so up to 2,048 pixels each way, the largest scene), and the actor slot it has in the room
  playing (`$FF`: none). At most 64 objects (`OBJ_MAX`): 256 bytes.
- The compiler writes each object's fixed part in the save bank, after the save and
  password tables (`g_obj`: a count, then 5 bytes an object, `GO_*`: sprite, actor flags,
  the home room and cells; milestone 3's Use tables are compiled scripts instead, Using objects below). A scene's data gains its index
  (a byte after its height), which `scene_start` keeps in `cur_room` (`engine.room`), so the
  engine knows the room without searching for its far pointer.
- Boot copies each object's home into the table, and so does a new event, `object.reset`
  (all of them home, for a game's New game or a Game over that starts again). A load
  overwrites them from the save (c).
- `scene_start`, after the scene's own actors, gives each object in this room a free slot,
  **from slot 15 down**, so the scene's own actors keep the numbers the compiler gave them.
  It fills the record from `g_obj` and the cells (x and y = cells x 8), runs `restart_anim`,
  and writes the slot into the table. A slot reused keeps the rectangles it was last drawn
  in (`A_RECT0`, `A_RECT1`), so the renderer still restores what was under them. The code
  is in the save bank (`save.s`, `ob_*` and `iv_*`, about 1,210 bytes with milestones 2's
  inventory and 3's use), entered through stubs beside the save opcodes (`obj_reset`, `obj_spawn`,
  `op_objat` and the rest); it reaches the engine through the motion bank's `m_` wrappers.
  The engine grew 198 bytes, to 9,071 (milestones 1-3).
- An event that names an object (move it, show its animation) acts on the slot in the
  table. The compiler wraps each such event in "if it is in this room", so the VM's actor
  operand stays a slot number (0-15, `SELF`) and `vm_actor` is unchanged.

**(b) How many.** The table allows 64 objects in a world; the build refuses more. A room
holds 16 actors: the player, the scene's own actors and animated areas, and the objects in
it. The examples' rooms use 1 to 5 slots, so about 10 are left. The rules:

- The build refuses a scene whose own actors, areas and the objects that start there come
  to more than 16 (the check `compile.rs` makes today, with the objects added).
- Dropping is refused when the room has no free slot ("There's no room to put it down."),
  so the player can't fill a room past 16.
- `object.move` into a room that turns out to be full leaves the object in the table,
  unseen until a slot is free. The build warns wherever it can count that a room could
  overflow.
- Projectiles take free slots too (ALAUNCH). The editor warns when a room with launchers
  has fewer than 2 slots free with every object that can reach it.

**(c) The save.** The BIOS keeps 64 bytes per program id, 59 of them for the engine's
packed values (Saves, above). Objects are packed into those 59 bytes as variables are, each
field cut to its width:

- the room: enough bits for every scene, plus carried and out of the world (6 rooms: 3
  bits);
- the cells across and down: enough bits for the largest scene's grid (one screen,
  25 x 20: 5 + 5 bits).

That is 13 bits for an object in a world of single screens. Only objects that can move need
saving: one nothing ever picks up or moves is left out. The save table gains an entry kind
for this: bit 6 of the width means "a byte at this RAM address" in place of a variable
index. That is about 10 bytes in the save bank.

Collectables (milestone 8) are flags: one of the 1,024 for each collectable placed, 1 bit
each in the save. Each scene's On enter removes the ones already taken, a few bytes of
script each, with no engine code. That's a hidden flag per collectable, so their count is
bounded by the save, not by RAM.

| A world of single screens | Bits |
|---|---|
| 20 objects that move, 13 bits each | 260 |
| 100 collectables | 100 |
| the game's own saved variables (lives, energy, score: 8 + 8 + 16) | 32 |
| in all, of 472 | 392 (49 bytes) |

So a typical adventure fits with room to spare, and the build's existing "the save is too
big" error counts objects and collectables with the variables, naming what takes the most.
Two BIOS records (a second program id) would double the room, but the 10 records are shared
by every game on the console, so not unless a game needs it. Passwords stay for variables
only: an adventure's world is too many bits to write down.

**Built (milestone 1, 2026-12-19).** The opcodes (`vm.s`, all in the save bank):

| Opcode | |
|---|---|
| `OBJAT` object, room, cell x, cell y | the object goes there; its actor, if it had one, is removed (ending the threads it owned), and it gets one if that's the scene playing. Room `OB_GONE`: out of the world (`object.remove`) |
| `OBJWHERE` object | push its room |
| `OBJNEAR` object, pixels | push 1 if it has an actor whose hitbox, grown by that many pixels, overlaps the player's, else 0 |
| `OBJRESET` | every object back at its home, the scene playing's actors with them |

An object whose home `scene` is `nowhere` (milestone 7) has `OB_GONE` as its room in
`g_obj`: it starts out of the world, and OBJRESET puts it back there, until something gives
it (`object.carry`, a use's swap, `object.move`). No engine code was needed for it.

`ENGINE_ROOM` (6) is `cur_room`. The compiler turns `{ "object", "in": scene }` into
OBJWHERE and an `==` with the scene's index (`here`: `engine.room`; `carried`: `$FF`;
`nowhere`: `OB_GONE`). LOADSAVE puts the objects' actors where the save says (it removes
them, then spawns the room's again). A save entry with bit 6 of its width is a byte at the
address in the entry's word, sign-extended with bit 5 too: an object's room is saved as
-2 to the scenes' count less 1, its cells unsigned, each in the bits its range needs. Only
objects that an `object.move` or `object.remove` names are saved (and `saved` isn't
false). `crates/gc-studio/tests/objects.rs` plays them under both BIOSes: moved to another
scene and found there, the conditions, moved within the scene playing (drawn there at
once), out of the world and reset, and kept in the save through a power cycle.

**The inventory (milestone 2, 2026-12-19).** `inventory` in project.json: `size` (1-8, 3),
`whenFull` (`leave`, saying `fullText`, or `swap`), `noRoomText`, and where its menu goes
(`row`, `column`, `columns`). An object with `carry` (the default) gets a pick-up script
(`g_pick_<id>`, compiled from ordinary events) as its actor's talk script, so the talk button
(A, or B in a platformer, facing it within 4 pixels) picks it up: into the hands, or with
them full, `fullText`, or the inventory's menu to choose what to put down in its place.
The objects carried are also listed in `inv_list` in the order they were picked up (rebuilt
in the table's order after a load). Moving an object's actor away no longer ends the
threads it owned: they go on, owned by the scene, so a pick-up script runs to its end.

| Opcode | |
|---|---|
| `OBJDROP` object (`$FF`: the one last used) | the object goes where the player stands in the scene playing: its x the player's, its hitbox's bottom on the player's, each to the nearest cell. Push 1, or 0 when no slot is free (it stays where it was) |
| `INVMENU` actor, column, column 2, row, flags, cancel | `iv_menu` writes MENU's operands for the objects carried into `inv_ops`, their names into `inv_text` (the menu reads strings where they are, and the save bank isn't mapped while the text bank runs), pushes the mask and points the PC there; `op_invmenu` shows it as MENU does and puts the PC back. Push the option picked (`$FE`: B; `$FF`: nothing carried) |
| `INVPICK` | pop the pick: `inv_used` is that object, or `$FF` |
| `INV` what | push 0 the objects carried (`engine.carried`), 1 the one last used |

The events: `object.carry`, `object.drop` (an object, or `$used`; no slot free shows
`noRoomText`), `inventory.open` (`cancel`, true when left out), and the condition
`{ "object", "used": true }`. The menu shows names only: the objects' pictures beside them
wait for the editor's milestone (6). An object's name in the menu is at most 15 characters
(`INV_NAME`). `g_obj` grows to 10 bytes an object (`GO_TALK`, `GO_NAME`, `GO_H`), and the
names follow it. `tests/objects.rs` picks an object up with A, leaves one and swaps one with
full hands, picks one to put down from the menu and cancels it, finds no room to put one
down, and loads what was carried from the save, under both BIOSes.

**Using objects (milestone 3, 2026-12-19).** An object's `uses` in project.json is a list of
entries, each `on` an actor (`{ "actor" }`), a trigger (`{ "trigger" }`) or `anywhere`, with
a `script` and `then`: `keep` (the default), `take` (the object goes out of the world) or
`{ "swap": object }` (taken, and the other carried in its place). The event `object.use` (an
object, or `$used`, the one picked in the inventory) runs the first entry that fits; when
none does, the inventory's `useText` ("That doesn't help."). The compiler makes it of
ordinary script, so the table costs no RAM and no engine data: each entry's script is a
custom script (`_use_<object>_<n>`, its scene the target's), and each object's table is
`_use_<object>`, called by `object.use`. For each entry, the room is checked first
(`engine.room` against the target's scene), then one new opcode:

| Opcode | |
|---|---|
| `USEON` kind, n | push 1 if it fits, else 0. Kind 0, an actor slot: the actor is active and its hitbox overlaps the player's moved 4 pixels the way the player faces (the talk button's reach). Kind 1, a trigger: the player is in trigger n (`trig_in`) |

then OBJAT the object to `OB_GONE` (take, swap) and the other to `OB_CARRIED` (swap), then
CALL the entry's script. Taken first (milestone 7): a script that changes scene ends there,
so with the take after it, an ending's object was never used up. `$used` calls `_use_any`, which compares `INV 1` with each object
and calls its table, so nothing happens when nothing was picked (B in the menu). An object
used, taken or swapped for is saved as a moved one. Talking characters take and give
objects with what is there: `{ "object", "in": "carried" }` in their talk script, then
`object.remove` or `object.carry`. `tests/objects.rs` uses the bucket on a fire (a trigger)
and swaps it for a cake while the dog (an actor) is behind the player, finds that the bone
fits nothing facing away and the dog's entry facing it, uses the object picked in the
inventory, and checks the compiler's errors, under both BIOSes.

**(d) The genre's jump.** A choice of a platformer scene, `jump: "fixed"`:

- A held when A is pressed jumps with the way Left or Right was held, or straight up.
  Nothing steers it until it lands.
- Letting go of A doesn't cut it short: every jump is as high as the jump height.
- Walking off a ledge falls straight down.
- Hitting a wall stops the jump's way across but not its fall.
- It plays the `roll` animation if the sprite has one, else `jump`.

In `move_platform` the way is kept at the jump (a RAM byte) and used in place of the pad's
Left and Right while in the air, and the cut is skipped. That is about 40 bytes in the motion
bank, which has 634 to spare. The editor's walking preview gets the same rule, and
`it_jumps_falls_and_climbs_as_the_engine_does` gains a fixed-arc run.

**Built (milestone 4, 2026-12-19)**, for the whole game rather than a scene, as the jump's
height and gravity are: `player.platform.jump: "fixed"`. `plat_jump` (RAM) holds bit 7 in a
jump and the way it keeps (`PAD_LEFT`, `PAD_RIGHT`); on the ground or a ladder it is cleared,
and `scene_start` clears it (the player stands still at an exit). A step across that
`try_move` refuses (`wall_stop`) drops the way. The facing follows the way it moves
(`plat_dirs`) in both kinds of jump. The motion bank assembles the code only with
`JUMP_FIXED` (`.if`), so a steered game's is as it was but for one branch made long: 3 bytes
(3,465 of 4,096), and the engine 4 (9,075). `ANIM_ROLL` is the `roll` animation (the jump one
without). `tests/platformer.rs` plays the whole height from a tap, the way kept with Right let
go, no steering, falling straight off a ledge and stopping at a wall's face; the editor's
`a_fixed_jump_keeps_its_way_as_the_engine_does` compares the preview with the engine tick by
tick.

The rest of the genre's platforming is made of what is there, in the editor's kits: a
**Hazard** puts the player back where it came into the room (or at a checkpoint), as a pit
does, and **Energy** is the other choice to lives; a scene's `showName` prints the room's name
at the bottom. The energy bar waits for phase 27's HUD (it is a number until then), and the
world's collectables counted on the screen for milestone 8.

**Touch (milestone 5, 2026-12-19).** First the stylus held and let go: `read_input` sets
`PAD2_UP` in `pad2_new` the tick bit 7 of `pad2` goes from set to clear, and `check_tap`
starts the let-go script of the region holding the last cell, or the scene's (`release` in
the scene's and the regions' `scripts`), as it starts the tap ones. `engine.touch_held`
(ENGINE 7) reads `pad2` bit 7, and `input.wait` with `"release": true` waits for the let-go
(`PAD2_UP` in WAITBTN's second mask). Then the adventure's tap, one event for a scene's touch
script, `inventory.tap`, made of ordinary script around two new opcodes:

| Opcode | |
|---|---|
| `TAP` (79) | `ob_tap` (save bank): the touch cell as a box in the world (`tp_x`, a cell 15 by 16 pixels, moved by the camera); of the active, visible actors whose hitboxes overlap it, the one whose hitbox's middle is nearest the cell's. `tap_res` = 0 none (or no player), 1 the player, 2 another actor (its slot in `tap_actor`) that the player reaches once it faces it (USEON's reach, `ob_reach`), 3 one it doesn't. For an actor the player turns to face it: the way across or, further up or down outside a platformer, the way up or down |
| `TALK` (80) | the actor `tap_actor` starts its talk script, owned by it, as the talk button does (not while one of its scripts runs). An object's talk script is its pick-up, so tapping an object in reach picks it up |

`inventory.tap` is `TAP`, then by `engine.tap` (ENGINE 8) and the object in hand (`INV 1`):
the player with nothing in hand opens the inventory (`inventory.open`, its menu taken with a
tap as any menu is), and with one in hand puts it down (`object.drop $used`); an actor in
reach is talked to with nothing in hand, else the object in hand is used on it (`object.use
$used`, which turns the player to it first); anywhere else, the object in hand is used
there. A use or a put-down empties the hand (`INVPICK $FF`). So the inventory is the menu a
tap on the player pulls up, not a strip of its own on the screen. `ob_tap` keeps `r5`, the
count `run_threads` is in. The save bank grew by 365 bytes (2,992), the engine by the two
stubs and the let-go. `tests/touch.rs` holds and lets go in regions and outside them;
`tests/objects.rs` opens the inventory with a tap on the player, uses the bone on the dog
with a tap on it, uses an object where nothing fits, puts one down with a tap on the player,
and talks to the dog with a tap, under both BIOSes.

## Collectables (phase 16, milestone 8, 2026-12-19)

Coins, gems and hearts counted across the world, in every kind of scene. Milestone 0 (c)
gave each a flag in the save; that is how they are built, by the compiler alone, with no
engine code (`docs/studio.md`, Collectables). Each one placed is an actor of its scene (not
solid, hit by the player: AHIT runs its hit script) with a flag, and each kind a count, both
ordinary variables, saved unless the kind comes back. Each scene's init begins by removing
the ones already taken (`actor.remove`, so the slot is free), or, for a kind that comes back,
by clearing their flags. A collectable's hit script hides it at once, so it can't be taken
twice in a tick, sets its flag, counts it, calls its kind's On collect and removes it. The
counts the expression `{ "collectable" }` asks for are sums of the flags (`here` in a script
that isn't a scene's: a sum for each scene with collectables, picked by `engine.room`).

The cost: a flag (of 1024) for each one placed, the kind's count, a few events in its scene's
init, and an actor slot while its scene plays, taken or not until the init removes it. A save
of only collectables holds about 460 (472 bits, less the counts' bits).
`crates/gc-studio/tests/collectables.rs` takes them in top-down, platformer and shmup scenes,
leaves and comes back (a gem stays taken, a coin is back), keeps them through a save and a
power cycle, counts them, tests all taken in the scene and the world, resets them, and checks
the compiler's errors, under both BIOSes.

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

## Milestone 3 (2026-12-01)

The VM above. In the demo, the room's init script counts visits, and from the third visit
it places the old man by the rug. His talk script locks the player, walks him aside and back,
counts the talk in a variable and sets a flag. The tests check every opcode (`vmtest.s`), the
lock, the walk, the variable and flag, and the visit count, plus the screen pixel for pixel.
The engine, the VM and the demo's data take 4.1 KB of bank `$20`.

## Milestone 4 (2026-12-01): the phase 3 demo

The text box and choices above. The old man greets you, asks whether he should step aside
and answers either way. The tests check, pixel for pixel, each box, each cursor position
(including Up on the first option and Down on the last), the redraw after closing, an actor
half under the box (`vmtest.s`), clipping to 3 lines of 31 characters, and the lowercase and
unknown-character mapping. `phase3_demo_walk_talk_change_room` is phase 3's "done when": walk
to the NPC, talk to him, answer, walk through the door to the garden and back, with the
screen checked along the way.

## Phase 4 additions (2026-12-01)

The compiler needed a few things the phase 3 demo didn't: triggers with enter and leave
scripts in place of exits, initial values, the player's speed, sprite origins, opcodes 32-39,
two-mask WAITBTN, a cancel index for CHOICE, values in text, min, max and abs, signed
division, lock ownership, and WAIT 0. `vmtest.s` tests each of them (`vm_ops_compute`, and the
values text box in `text_is_cut_to_three_lines_of_31_and_mapped_to_the_font`), and the demo
uses triggers for its doors.
