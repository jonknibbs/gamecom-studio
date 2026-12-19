# Homebrew studio plan ("GB Studio for the Game.com")

Goal: let someone with no assembly knowledge build a Game.com game by drawing
scenes, placing actors and wiring up events, then press Play to run it in an
embedded emulator and Export to get a `.tgc` that runs in emulators and, through
a flash cart, on real hardware.

## Status (2026-12-18)

Phases 0-4 and 6 are done in the emulator. Phase 5 needs one more check by a person.
Phase 7 is done in the emulator (scrolling waits on hardware DMA numbers). Phase 8 is done but
its installers, which were dropped for a portable zip (phase 14, milestone 9): the open BIOS,
so Play works with no BIOS files, and the docs site (`site/`). Phase 9, the engine's "not yet"
list, is done, so every schema event and option builds and plays. Phase 10, the music
composer, the sprite editor and backgrounds, is done; its done-when waits for a person.
Phases 11 (title cards, intermission cards, menus, levels and a pause menu), 12 (room in the
engine, a fuller platformer and lives) and 13 (platformer pieces, debugging, Tiger syntax,
housekeeping, the top-down kit and CI) are done; the standalone release of the assembler and
calibration ROM is still to come. Phase 14, a commercial-quality editor, is done but a
person's sign-off and the portable zip's check on a clean machine. Hardware runs for 0-2 are
waiting for a game.flash cart. Phases 15-21 are planned (2026-12-13 and 2026-12-16): assembly
in the studio, adventures with items and puzzles, touch-heavy games (tower defence), grid
puzzles, turn-based RPGs, virtual pets and rhythm games. Phase 22, the engine's RAM around
the BIOS's store, is done (2026-12-17): a studio game no longer wipes the console's battery RAM.
Phase 23, a starter library for new users (assets to browse and add, props drawn into the
background, example backgrounds), is done (2026-12-18). Phase 24, particle effects
(bursts, emitters and weather drawn by the engine, designed in the editor), is planned
(2026-12-17). Phase 26,
link play and online play over the link port, is planned too (2026-12-17), and so is phase 27,
a HUD (text, values, bars and icons that keep themselves up to date, 2026-12-18), and phase
28, drawing walls faster (shapes, copy and paste, wall stamps, and the wall grid over a
background while it's drawn). 0.2.0 was released on 2026-12-19, with phase 23. Next, in
this order (decided 2026-12-19): phase 29 (background layers), phase 16 (adventures: items
and puzzles across a world) and phase 27 (a HUD). Phase 29, background layers, is done (2026-12-19).

| # | Phase | State |
|---|---|---|
| 0 | Header tools, hello ROM | Done: `gc-pack` checks pass on all 24 cart files; `gcs hello` boots from the BIOS menu. Left: a hardware run |
| 1 | `gc-asm` | Done: `gcs asm`; round trip over the whole encoding space, the reachable code and the 62,667 instructions the carts execute. Macros, `farcall` and `farmap`. Left: a hardware run |
| 2 | Calibration ROM | Built: `gcs calib` and `gcs fetchcal` (cart-ROM fetch timing; `docs/calibration.md`). Left: the hardware photos; `calib`'s sets the DMA budget |
| 3 | Engine v0 | Done in the emulator: `gcs demo` walks, talks (text box, choices) and changes room (`docs/engine.md`) |
| 4 | `gc-studio` compiler | Done: `gcs studio build` (`docs/studio.md`); `examples/demo` compiles into a cart that plays like the phase 3 demo. PNG and Aseprite import, the cart icon. The WAV converter moved to phase 6 with the sound driver |
| 5 | Editor MVP | Built (`docs/editor.md`): the native editor `gcstudio` (egui), milestones 1-6: Play, Play from here, live watch, Export, the world view, the scene editor, events and variables, assets, the budget bar. Left: someone new making a two-room game without docs |
| 6 | Sound, touch scenes, save/load | Done (`docs/engine.md`): saves (BIOS service `4C`, packed saved variables, the save events, the editor's Save data meter) and passwords; touch (the 13x10 grid each tick, touch regions with tap scripts, point-and-click scenes, the Touch tool); sound (the music driver, its file formats, the sound events, samples through the DAC, and the music editor with Preview); animations (once, hold and `then`, scripts' animations, frame events, signals, palette effects, the animation-end script); and the editor's pixel editor (`docs/editor.md`, milestones 7-9) |
| 7 | Platformer, shmup, scrolling | Done in the emulator (milestones in §4): platformer scenes, actors that move themselves and hit things, shmup scenes, data banks and scrolling (`docs/engine.md`; `examples/platformer`, `examples/shmup`, `examples/scroller`). Left: hardware DMA numbers for scrolling |
| 8 | Open BIOS, desktop app, docs | Done but the installers, dropped for a portable zip (milestones in §4): the open BIOS (`bios/`, `docs/bios.md`); Play uses it when no dumps are found, and its "done when" holds. The docs site and tutorials (`site/`). Installers dropped for a portable zip (2026-12-08; phase 14, milestone 9) |
| 9 | The engine's "not yet" list | Done (2026-12-05; milestones in §4): what the schemas describe and the build refused. Milestones 1-6 are done: text at the top and 3-4 options (tapped too), number entry, button scripts, scene transitions and shakes, scripted moves that stop at walls, the engine values `scene` and `choice`. Every schema event and option builds and plays |
| 10 | The music composer, the sprite editor and backgrounds | All 14 milestones are done: the backgrounds (import window, workspace, drawing tools, animated areas), the sprite workspace, its timeline and its walking preview, pictures from other programs, the piano with mute and solo, the piano roll, the score (read and written), MIDI files and sound effect presets, and a MIDI keyboard. Left: its done-when, a check by a person |
| 11 | Title cards, intermission cards and menus | Done (2026-12-07; §4): room in the engine (saves, passwords, songs and movement moved out), text printed on the screen, menus, the level list, the editor's cards and Levels, `examples/quest`, the tutorial "A title screen and levels", and a pause menu over a running level |
| 12 | Room in the engine; a fuller platformer; lives | Done (2026-12-07; §4): the sound driver moved into the motion bank (engine 9,402 to 8,779 bytes), dropping through one-way cells and a run button, and **+ Lives** with a Game over card |
| 13 | Platformer pieces, debugging, programmers' tools, housekeeping | Done (2026-12-09; §4): platformer pieces (stomping, moving platforms, coins, pits, checkpoints), debugging (scene and actor variables in the watch, starting values, a script trace), Tiger syntax, a save bank, the biggest code split, a newcomer's check and the top-down kit, the newcomer's snags, and CI. Left: the standalone release of the assembler and calibration ROM |
| 14 | A commercial-quality editor | Done (2026-12-08; §4): never losing work, the design system (`theme.rs`, dark and light), the shell (menus, start screen, recent projects), feedback (notices, the problems panel, the status bar), the keyboard (one shortcut table, Go to anything), the per-view passes, and the portable zip (`docs/release.md`). Left: a person's sign-off and the zip on a clean machine |
| 15 | Assembly in the studio | Planned (2026-12-16; §4): hand-written assembly in studio games (a user bank, a Call routine event, hooks) and assembly projects in the editor (a code view, breakpoints on lines, the editor's assets as labels, its music through the engine's sound driver, tests as panels); the tools for assembly games folded in |
| 16 | Adventures: items and puzzles across a world | In progress (2026-12-19, branch `phase-16-adventures`: milestones 0-8 done; planned 2026-12-13; §4): objects that stay where they were left in every room, an inventory, using an item on something, the genre's platforming, touch for the inventory (the stylus held and let go), and collectables counted across the world in every kind of scene |
| 17 | Touch-heavy games: tower defence | Planned (2026-12-13; §4): dragging the stylus; a board scene with its own native loop for many enemies, towers and shots; waves, an item bar and a currency. The yardstick is the Ants vs Marbles port |
| 18 | Grid puzzles | Planned (2026-12-13; §4): picross, Lights Out, sliding blocks, Sokoban and match-3 on phase 17's board, with cell rules, undo and levels |
| 19 | Turn-based RPGs | Planned (2026-12-13; §4): stats and level-ups, the battle screen, enemies and encounters, magic, shops and the status screen, on phase 16's items |
| 20 | Virtual pets | Planned (2026-12-13; §4): the BIOS's real-time clock in the engine, needs that change over real hours, times of day, a pet template |
| 21 | Rhythm games | Planned (2026-12-13; §4): charts of notes timed to the music driver, hits judged in ticks, the score, a chart view beside the piano roll |
| 22 | The engine's RAM around the BIOS's store | Done (2026-12-17; §4): the engine's RAM in `E004-F3FB`, boot keeps the store empty and signed, a warning before erasing data in it, the open BIOS signs it too; a save lasts a power cycle under the console's BIOS |
| 23 | A starter library for new users | Done (2026-12-18; §4): `library/`, original CC0 art (characters, enemies, objects, collectables, backgrounds, stamp sets with variants and terrains, scene templates, ready-made actors); the Library view; the shelf (`shelf` in project.json: imported assets cost nothing until added to the game); **My library**, shared by all of a user's projects, carrying a script's, actor's or scene's needs and variables; New game's starters; props drawn into the background at build, with no actor slot or RAM; the stamp palette, pattern brush and terrain brush, with stamps' walls. A first-time tester made and played a two-room game from the library alone, without drawing a pixel or reading the docs |
| 24 | Particle effects | Planned (2026-12-17; §4): a particle pool in the engine's spare RAM, drawn with the DMA blitter and restored like actors; bursts (a hit, an explosion, a coin's sparkle), emitters (fire, smoke, a fountain, a trail behind an actor) and weather (rain, snow, dust) from events and scene settings; a Particles editor with a live preview that matches the console, presets, and particle effects in the libraries |
| 25 | A VS Code extension | Planned (2026-12-17; §4): highlighting for gc-asm's and Tiger's syntax, build and run tasks, `gcs lsp` (problems as you type, go to definition, hover with bytes and cycles) and `gcs dap` (F5 plays the cart in COMplete and stops on a line of the source, bank-aware, with steps, registers and memory), sharing phase 15's code view and breakpoints |
| 26 | Link play and online play | Planned (2026-12-17; §4): two-player studio games over the Compete.com cable in lockstep (and over the network between two COMplete windows), and online play through a gateway on the link port (COMplete's, or an ESP32 adapter on a real console): score tables, echoes of other players, phrase chat and turn-based games against a server in this repo; Play two and Play online in the editor, offline with a local server |
| 27 | A HUD | Planned (2026-12-18; §4): a heads-up display laid out in the editor, for the game or a scene: text, numbers, bars (a variable out of its maximum, so health becomes a bar) and icons repeated (hearts for lives), each tied to a variable and redrawn by the engine when it changes, with no script; a band the camera doesn't scroll, or over the scene; shown, hidden and changed from events |
| 28 | Drawing walls faster | Planned (2026-12-18; §4): the Walls tool gains shapes (rectangle, line, fill, brush sizes), a selection to copy, cut, paste, move and flip, within a scene and between scenes, and wall stamps (saved shapes, with presets); the background view shows the 8-pixel wall grid and a scene's walls by kind while the picture is drawn, and can paint the walls there |
| 29 | Background layers | Done (2026-12-19; §4): a background drawn as layers (the ground, then paths, buildings, scenery), each its own picture with see-through pixels, so drawing, stamping, erasing or moving on one never touches the others; layers shown and hidden, locked, reordered, renamed, merged; stamp layers that keep each stamp placed as an item to move or remove later; the build flattens them, so the cart and its cost don't change |

## 1. What exists today

| Piece | State | Use to us |
|---|---|---|
| [Tpot-SSL/GameComHDK](https://github.com/Tpot-SSL/GameComHDK) (MIT, last push 2018) | Image converters (C#) plus Tiger's own leaked DOS tools (`ASM8521.EXE`, `LINK8521.EXE`, `HEX8521.EXE`, `CHECKSUM.EXE`) run under DOSBox | Proves homebrew works. The toolchain is proprietary and we cannot ship it |
| [inufuto/asm8 + Cate](https://github.com/inufuto/Cate) (MIT, active 2026) | An SM85 assembler and linker, plus a C-like compiler. About 20 Game.com games are in `Cate_examples/gamecom` | Proves a high-level language works on this CPU. Windows .exe only, so it can't run in a browser editor. A cross-check for gc-asm |
| [Kitrinx/GameCom-Assembler](https://github.com/Kitrinx/GameCom-Assembler) (GPLv3, Oct 2026) | An assembler, a linker and `gamecom-romtool`. Reads Tiger SDK syntax | An open assembler already exists. GPL, so we don't link it. A cross-check for gc-asm and gc-pack |
| [as85](https://www.kodewerx.org/wiki/As85) | Old hobby assembler. Its own notes say its addressing-mode encoding is not settled | Reference only |
| [simontime/gcdocs](https://github.com/simontime/gcdocs/blob/main/cart.md) + [gcimagetool](https://github.com/simontime/gcimagetool) | Full cart header, both security checks, icon RLE format | This is everything the ROM packer needs (section 3.2) |
| [zwenergy/game.flash](https://github.com/zwenergy/game.flash) (GPL-3, active 2026) | Open 2 MiB flash cart plus an Arduino Mega flasher | The path to real hardware. Buy or build one early |
| Homebrew demos (Tetris_GameCOM, GameCOM-FMV, about 25 on a community Discord) | Hand-written assembly | Test ROMs for us, and a sign of who our users are |
| [COMplete](https://github.com/jonknibbs/COMplete), the emulator | Accurate emulator, disassembler (`gc-core/src/cpu/disasm.rs`), a BIOS map with all 133 system calls (`docs/bios-map.md`), a scenario test harness, real-hardware reference videos | The foundation. Nobody else has the emulator, the BIOS knowledge and the test harness together |

The [GB Studio](https://gbstudio.dev/docs/) model we are copying: a hand-written
engine (C and assembly on GBDK-2020) plus a bytecode VM (GBVM). The editor
compiles each visual event into VM instructions, packs assets into banks and
links them with the prebuilt engine. Users never touch the engine.

## 2. Hardware constraints that shape the design

These differ from the Game Boy enough that we can't copy GB Studio's engine
design:

- **No tiles, no sprites, no hardware scroll.** The display is a 200x160,
  2bpp framebuffer in two 8 KiB VRAM pages (column-major, 4 pixels per byte).
  Everything on screen is drawn by the **DMA blitter**, which copies rectangles
  from cart ROM, kernel ROM, extended RAM or VRAM into VRAM, with transparency
  and palette remapping. VRAM is write-only to the CPU.
  → The engine is a software compositor built on DMA: double buffering with
  the two pages, a background restored from ROM under each moving actor, and
  actors blitted with transparency.
- **The cost of DMA is still uncertain.** Our model charges about 1 cycle per
  pixel (fitted to Batman and Robin). A full-screen redraw is about 32,000
  pixels, roughly a third to a half of a frame. Flip-screen scenes plus
  dirty rectangles are safe. Smooth full-screen scrolling at 30 fps needs a
  hardware measurement before we promise it (see phase 2). In the emulator's model the
  engine redraws the whole screen every frame while scrolling (2026-12-03,
  `tests/scrolling.rs`).
- **RAM is tiny.** On-chip RAM is 1 KiB (registers, I/O and the BIOS's state
  at `0080-03FF`). Extended RAM is 8 KiB at `E000-FFFF`, and the BIOS keeps
  battery-backed data at `F800-FFFF`. That leaves the engine about 6 KiB for
  VM state, actors, variables and the dirty-rectangle list.
- **ROM is plentiful.** Up to about 1.75 MiB, in 8 KiB banks mapped through
  four MMU windows (`2000-9FFF`). Assets and scripts live in ROM and are paged
  in.
- **Saving is limited.** The BIOS save mechanism (service `4C`) is one 64-byte
  record per game id, in 10 slots of console battery RAM shared by every game.
  "Save game" means a small set of variables, not a snapshot.
- **Input** is a D-pad, A/B/C/D, Menu/Pause/Sound, and a **touch screen**
  (13x10 grid of cells). Touch fits point-and-click and menu-driven games
  well, which the GB Studio model doesn't cover.
- **Sound**: two 32-step 4-bit wavetable channels, one noise channel, and a
  4-bit DAC for samples and speech.
- **CPU**: SM8521 at about 5 MHz. It has a register file in RAM, 16-bit ops,
  mul/div and rich addressing modes, which makes it pleasant for a VM
  interpreter.

## 3. Architecture

```
 Editor (gcstudio) ─project.json + PNG/WAV/tracker files──►  gc-studio compiler (Rust)
     ▲                                                          │  events → VM bytecode
     │ Play                                                     │  images → 2bpp image banks
     │                                                          │  music  → driver data
 gc-core emulator ◄─────────── .tgc ◄── gc-pack (header, checks, banks) ◄── engine.bin (gc-asm)
```

### 3.1 `gc-asm`: an open SM8521 assembler and linker (Rust)

- Built from the same opcode tables as our disassembler, so encoding and
  decoding can't drift apart.
- **Verification for free:** disassemble every reachable instruction in the 22
  commercial carts and the kernel, reassemble, and require identical bytes.
  This is the test as85 never had.
- Features: labels, expressions, macros, includes, sections with a bank and
  address (`.bank $21`, `.org $4000`), far-call and far-data helpers, and a
  symbol file our debugger can load.
- Accepting Tiger's `ASM8521` syntax as an alternative would let existing
  homebrew build without DOSBox. Worth it if cheap, and it brings in the
  current community.
- Ships as a crate plus a `gcs asm` command. It is useful on its own, and
  is the first thing worth releasing to the community.

### 3.2 `gc-pack`: ROM builder

Writes the header from gcdocs: entry bank and address (`4020`), slot flags,
`TigerDMGC`, icon (64x64, uncompressed or RLE), a 9-character name, the
program id, and the checksum (the id bytes summed, XOR `A5`). It then fills
the three ROM bytes picked by `checksum & 0xF` so they sum to `5A`, and pads
to a real chip size (256 KiB, 512 KiB, 1 MiB, or 2 MiB with the leading
256 KiB gap). First step: make our `cart.rs` parse all of these fields, and
check them against all 22 carts.

### 3.3 Engine runtime ("gcvm"), in SM8521 assembly

A prebuilt binary that every exported game shares. Only the data banks
differ between games.

- **Boot:** the standard cart entry (BIOS calls `4020` with message r2), and
  exit through service `6E`.
- **Uses little of the BIOS.** It drives DMA, LCD, sound and input registers
  itself. From the BIOS it uses only the entry, exit, IRQ-vector and IRQ-tail
  conventions (`0100-010F`, `jmp $2142`), and the high-score save call. Why:
  (a) timing is under our control and doesn't depend on the BIOS blit routine
  masking interrupts; (b) a small **open replacement BIOS** can then boot
  studio-made games in the embedded emulator, so users don't need a BIOS
  dump (section 3.6). It also needs its own font, which avoids Tiger assets.
- **Frame loop:** read input → run VM threads → move actors and collide →
  redraw dirty rectangles on the back page → flip pages on vblank → step the
  sound driver from Timer1.
- **VM:** a stack-based bytecode in the style of GBVM, with several
  cooperative threads (one per actor script plus the scene script). Opcodes
  cover variables and flags, arithmetic, compare and jump, actor
  move/animate/face, show text and choices, change scene, wait for frames or
  input, play music or a sound effect, touch regions, save and load.
  Variables live in extended RAM.
- **Scene types**, added in stages: top-down adventure (flip-screen first),
  point-and-click/menu (touch-driven), then platformer and shmup.
- **Drawing:** backgrounds are full-screen images in ROM image banks
  (256x256 2bpp pages, the format the DMA reads directly). Actors are
  animation frames in the same banks, with transparency. Restoring a dirty
  rectangle is one DMA from the scene's ROM background.

### 3.4 `gc-studio` compiler (Rust)

- Project format: a folder with `project.json`, scenes, actors, scripts and
  plain asset files (PNG, WAV, tracker). It diffs well in git, like GB
  Studio's.
- Converters: PNG → 4-level 2bpp, rotated and flipped to Game.com layout,
  packed into image banks (port of gcimagetool's logic). Colours are
  quantised to the 4 pens, with a preview of the LCD colours. WAV → 4-bit DAC
  samples. A simple tracker format → wavetable instruments and patterns for
  the sound driver.
- Events → bytecode, banked with far jumps. It reports errors per event
  ("scene 'Cave' uses 7.1 KiB of variables; limit 6 KiB").
- The output is engine.bin + data banks → `gc-pack` → `.tgc`, plus a symbol
  map so the debugger can show VM state.
- Same crate behind `gcs studio build <project>` and the editor.

### 3.5 Editor

Decided 2026-12-01: a **native Rust app** with egui (`crates/gc-editor`, the
`gcstudio` binary), calling the compiler and `gc-core` directly. A web app
(React, with both compiled to WASM) was built first and replaced: one
language, projects as plain folders, and a native emulator outweighed "nothing
to install" (`docs/editor.md`). egui also builds for the web, and `gc-core` and
`gc-studio` build for wasm32 unchanged, so a browser version stays possible.

The UI follows GB Studio closely, because it works: a world map of scenes, a
scene canvas with actors and triggers, an event list (dropdown events, not
free text), sprite and background managers, a music editor, and a Play
button that runs the embedded emulator. Game.com additions: touch-region
triggers drawn on the scene, and a live "DMA budget" bar per scene.

### 3.6 Open BIOS (for the emulator only)

Done on 2026-12-04: `bios/bios.s`, described in `docs/bios.md`.

`bios-map.md` §7 already lists what a replacement needs. Studio games need
only a subset: the boot handshake, the cart launch through `@$017A`, the IRQ
dispatch and tail, the vblank and timer tick, `6E` and `4C`. Shipping that
subset with the studio lets Play work out of the box. Real hardware keeps
its real BIOS, so the engine must also be tested against the Tiger BIOS (our
normal emulator config).

## 4. Phases

Each phase ends with something usable, so the project helps the community
before the editor exists.

| # | Deliverable | Done when |
|---|---|---|
| 0 | Header fields in `cart.rs`, a `gcs cartinfo` report, and a hand-assembled "hello" ROM | All 22 carts pass both security checks; the hello ROM boots in our emulator |
| 1 | `gc-asm` + `gc-pack` + `gcs asm` | Round-trip test across all carts and the kernel passes; a hello-world written in source boots in our emulator, and on hardware through game.flash |
| 2 | Hardware calibration ROMs (DMA throughput by size and source, timer clock, vblank rate) | Measured on hardware and fed back into the emulator. This settles the DMA budget the engine is designed around, and makes the emulator more accurate |
| 3 | Engine v0: boot, double-buffered compositor, actors, input, VM with about 25 opcodes, font and text box, one flip-screen top-down scene type | A hand-written bytecode demo (walk, talk to an NPC, change room) passes a `tests/scenarios` check |
| 4 | `gc-studio` compiler + `gcs studio build`, an example project, image and sample converters | The example project builds into a `.tgc` that matches a blessed scenario |
| 5 | Editor MVP (native, egui): scenes, actors, events, Play in the built-in emulator, Export | Someone new makes a two-room game without reading any docs |
| 6 | Sound driver + tracker editor; touch / point-and-click scene type; save/load | |
| 7 | Platformer and shmup scene types; scrolling if phase 2 shows it fits | |
| 8 | Open BIOS subset; editor installers (signed); docs site and tutorials | Play works with no BIOS files present |
| 9 | The engine's "not yet" list: what the schemas describe and the build refused | Every schema event and option builds and plays |
| 10 | The music composer (score, piano roll, on-screen piano, MIDI), a dedicated sprite editor, and backgrounds drawn or imported with a preview, with animated areas | Someone new makes a walking character, a background from a photo with an animated torch, and a tune, and sees and hears them in Play, without reading any docs |

Phases 1-2 are worth releasing separately: an open assembler plus calibration
data are the two things the Game.com scene lacks most.

### Phase 7 milestones (started 2026-12-03)

Scrolling comes last: it depends on the DMA budget phase 2 measures on hardware, and it needs
16-bit actor coordinates throughout the engine. Platformer and shmup scenes work on single
screens first, with flip-screen exits through triggers as top-down scenes have.

| # | What | State |
|---|---|---|
| 1 | Platformer scenes: gravity, jumping (higher while A is held), one-way cells and ladders in the collision grid, the `jump`, `fall` and `climb` animations, physics settings; in the editor, the scene type, the cell brushes and the settings | Done (2026-12-03): `docs/engine.md`, Platformers; `examples/platformer` |
| 2 | Actors that move themselves and hit things: movement types, the On Hit script, spawning and removing actors (projectiles) | Done (2026-12-03): wander, follow, patrol (falling and turning at ledges in platformers), speeds, collision groups and hit scripts, `actor.launch` and `actor.remove`; `docs/engine.md`, Actors that move themselves and Hits |
| 3 | Shmup scenes: eight-way movement, a fire button, enemies with patterns; single-screen | Done (2026-12-03): the shmup player and its shot, the fly and zigzag patterns, diagonal projectiles; `docs/engine.md`, Shmups; `examples/shmup` |
| 4 | Scrolling: scenes larger than the screen, a camera, 16-bit actor coordinates, collision grids copied to RAM, measured against the emulator's DMA model until hardware numbers exist | Done (2026-12-03): scenes up to 2040x2040, backgrounds in 256x256 blocks, the camera, 16-bit positions, actors cut at the screen's edges; grids are read in their data bank rather than copied (so they can be 8 KiB). A full redraw every frame fits the emulator's DMA model; hardware numbers wait for phase 2. `docs/engine.md`, Scrolling; `examples/scroller` |

### Phase 8 milestones (started 2026-12-04)

| # | What | State |
|---|---|---|
| 1 | The open BIOS: the vectors and stubs, the gate, tail and event post at the carts' addresses, service `4C` (most recently used first, as the console keeps records) and `6E`, the tick and the clock, a shell that runs slot 1 at once; gc-asm's `.kernel`; `gcs bios`; Play and Preview fall back to it | Done (2026-12-04): `docs/bios.md`. Every example and hand-written ROM draws the same screens as under the console's BIOS; the workspace's tests pass with no dumps |
| 2 | Editor installers (signed) for Windows, macOS and Linux | Dropped (2026-12-08): a portable zip instead, unsigned, with no update check (phase 14, milestone 9) |
| 3 | The docs site and tutorials | Done (2026-12-04): `site/`, an mdBook: an introduction, getting started, two tutorials (a two-room game; a locked door with a question, a flag and an If), a guide to each part of the editor, and pages for programmers. `crates/gc-editor/tests/tutorials.rs` does both tutorials in the real window and plays them, and takes the book's screenshots; `tests/site.rs` checks the summary, links, anchors and images, and that every event is on the events page |

The engine and the game's tables share banks `$20`-`$21` (16 KB; the engine was 11.3 KB after the
text box moved to a bank of its own on 2026-12-04, was 11.8 KiB (12,134 bytes) after phase 9, 8.7 KiB (8,898 bytes) after phase 11's milestone 0 on 2026-12-07, which moved saves and passwords into the text bank, songs and effects into data banks and movement into a motion bank, and 8,831 bytes on 2026-12-09; `crates/gc-studio/tests/layout.rs` holds it to a budget of 10,240, leaving a game at least 6 KB for its tables). Scripts,
scene data and collision grids moved to data banks read through MMU4 on 2026-12-03
(`docs/engine.md`, Banks), so games no longer run out of room for scripts; the engine's own
growth is the limit to watch.

### Phase 9 milestones (started 2026-12-04): the engine's "not yet" list

The project schemas (phase 4) describe events and options the engine couldn't do; the
compiler refused them as "not supported by engine v0 yet". This phase does them, each with
emulator tests, an editor form and the book's pages.

| # | What | State |
|---|---|---|
| 1 | Text: `text.show` at the top of the screen, `text.choice` with 3-4 options (two to a line), and a tap picking an option | Done (2026-12-04): TEXTTOP and CHOICEG (`docs/engine.md`, Text); the editor's Where and + Answer; `crates/gc-studio/tests/text.rs` |
| 1a | Room for the rest: the text box's code and font moved out of the engine's 16 KB into a text bank run through MMU3 | Done (2026-12-04): 1.5 KB freed (a new game's code meter from 12.8 to 11.3 KiB); `docs/engine.md`, Banks |
| 2 | `text.number`: a number entry, between a minimum and a maximum | Done (2026-12-04): NUMBER, in the text bank (`docs/engine.md`, Text); the editor's Ask for a number; `tests/text.rs` |
| 3 | `input.attach` and `input.detach`: a script that runs whenever a button is pressed | Done (2026-12-04): ATTACH and DETACH, `check_keys` (`docs/engine.md`, Input); the editor's When a button is pressed and Forget a button; `tests/buttons.rs` |
| 4 | Scene transitions (`fade`, `flash`) and `scene.shake` | Done (2026-12-04): TRANS and SHAKE, every pen map through `scr_fx`, the shake a redraw with the camera moved (`docs/engine.md`, Drawing); the editor's Transition and Shake the screen; `crates/gc-studio/tests/screen.rs`. A missing `transition` is now a cut (the schema's default was `fade`) |
| 5 | Scripted moves that stop at walls and solid actors (`collide`) | Done (2026-12-05): `F_COLLIDE`, AMOVEV's bit 1, each pixel through `try_move` (`docs/engine.md`, Scripted walks); the editor's Stop at walls; `tests/actors.rs`. A missing `collide` stays a walk through walls (the schema's default was `true`) |
| 6 | The engine values `scene` and `choice` | Done (2026-12-05): ENGINE 3 and 4, `cur_scene` set by `scene_start` and `last_choice` by the choice's pick (`docs/engine.md`); a scene by its id in `const`, by its name in the editor (`engine.scene == garden`); `crates/gc-studio/tests/values.rs`. The list is empty: every schema event and option builds |

### Phase 10 milestones (planned 2026-12-05): the music composer, the sprite editor and backgrounds

Music stays rows in
`music/*.json` and sprites stay PNGs, so the score, the piano roll and the tracker are views
of the same data, and the compiler and engine don't change. Creating a sprite opens it in the
sprite editor, ready to draw; so does creating a background. Backgrounds share the sprite
editor's canvas and tools; animated areas (already in the engine and compiler) get an editor, on a background (shared
by its scenes) and in a scene. Order (decided 2026-12-05): backgrounds, then sprites, then music.

| # | What | State |
|---|---|---|
| 1 | Backgrounds: the import window (crop and size, shade histogram, brightness, contrast, gamma, dithering, live preview, presets), also for sprite sheets | Done (2026-12-05): `import_ui.rs`, the new `imageImport` settings in `gc_studio::image` (crop, size, scale, fill, levels, gamma, invert, sharpen, Atkinson, dither strength) and JPEG sources; pasted pictures; Adjust the picture and Replace picture reopen it (`docs/editor.md`). A photo shows on the console exactly as the window previewed it (`tests/assets.rs`); `tests/import.rs` drives the window |
| 2 | Backgrounds: the picture editor's workspace, built for backgrounds (New background, collision grid over the canvas, stamps, pattern fill, large backgrounds) | Done (2026-12-05): the background's view is the canvas with an inspector; New background (screens across and down, a fill) opens ready to draw; zoom about the pointer, panning, strokes saved at the release and the texture rebuilt in blocks; stamps (`stamps/*.png`) and pattern fill; a scene's walls and the screens' edges over the canvas, walls from the picture; Turn it into shades for photos (`docs/editor.md`). `tests/background.rs` draws a new background, uses it in a scene and sees it in Play. A greys/LCD toggle (LCD colours) and renaming stamps (2026-12-06) |
| 3 | The new tools for backgrounds and sprites (eraser, ellipse, dithering, mirrored drawing, brush sizes, pixel-perfect pencil) | Done (2026-12-05): the eraser and ellipse tools, filled rectangles and ellipses, brushes of 1-3 pixels, the pixel-perfect pencil, dithering with a second shade (strokes, shapes and fills), mirroring left-right and top-bottom, rotating the selection, outline, and replacing a shade in the selection, frame or every frame (`docs/editor.md`). `src/paint.rs` tests each pixel for pixel; `tests/background.rs` draws with them in the window. Left for the sprite workspace (milestone 5): pasting from another frame or sprite |
| 4 | Backgrounds: animated areas, on a background and in a scene, with the timeline (reorder, durations), played on the canvas, slot and DMA counts | Done (2026-12-05): Animate this area makes a sprite of kind `area` from the picture; its frames are drawn over the background with a timeline (add, delete, earlier/later, durations, playing); it plays in every scene using the background (a background's `animatedAreas`, which the compiler adds to each) or in one; the scene canvas plays them; the slot and DMA counts (`docs/editor.md`). `tests/areas.rs`: a torch flickers in Play in two scenes and a scene's own area beside it. Reordering by dragging, and + Area in the scene editor placing any sprite's animation as the scene's own area (2026-12-06). Left: a DMA budget for the meter (phase 2) |
| 5 | Sprites: the workspace for sprites, New sprite (sizes, kinds, template) opening in it, the editor-owned picture layout, origin and hitbox on the canvas | Done (2026-12-05): New sprite (sizes, Character, Object, Projectile, a figure to draw over) opens in Draw ready to draw; pictures the editor lays out (`"layout": "frames"`, a row per animation and facing, Tidy the picture for imported ones), + Frame; the Origin and hitbox tool; Draw and Animate; the player's sprite in Game settings (`docs/editor.md`). `tests/sprites.rs`: a new Character is drawn, made the player and walks in Play. Copy and paste between frames, sprites and backgrounds, LCD colours or greys, and the hitbox dragged in Animate (2026-12-06) |
| 6 | Sprites: the rest of the timeline (linked frames, facings from each other) | Done (2026-12-05): drag to move, Alt-drag to copy, Alt-Shift-drag for a linked copy, a right edge dragged to time one frame or several picked, Unlink; links kept through the editor's layout; Make left from right and a facing started as a copy of another (`docs/editor.md`). `tests/sprites.rs` makes a four-frame walk by dragging alone |
| 7 | Sprites: the preview in a scene with the D-pad, and in the console | Done (2026-12-05): the sprite walks with the arrow keys over a background, as the engine walks a top-down player (`src/walk.rs`); Walk it on the console plays a small cart with it as the player (`docs/editor.md`). `walk.rs` checks the walker against the engine tick by tick; `tests/sprites.rs` walks a new character in the preview and on the console. Walls and platformer and shmup players (2026-12-06): the preview walks in a scene, with its walls and kind; `walk.rs` checks a platformer (jumps, a head hit, a ladder, a one-way platform) against the engine tick by tick |
| 8 | Reload on save; Aseprite open, reload and convert | Done (2026-12-05): a project's PNG and Aseprite pictures reload when another program saves them (a thread watches them, a reload is a step Undo takes back); Open in another program and Open in Aseprite; Make it a studio sprite (`docs/editor.md`). `tests/outside.rs` saves the Hero's PNG and an Aseprite file outside the editor and sees both reload. Reloading the project's JSON files saved elsewhere (2026-12-06) |
| 9 | Music: audition (the chip model driven alone), the on-screen piano, mute and solo | Done (2026-12-05): `gc_core`'s `Audio` can't be stepped alone, so `src/synth.rs` follows the chip's rules in the editor, checked against the emulator (pitch within 1%, each tick's loudness within 15%); the piano under the rows (C2-C7, the instrument being edited, held or clicked, keys lit while Preview plays); Mute and Solo for Preview (`docs/editor.md`). A test renders A4 at 440 Hz with its envelope; `tests/music.rs` holds A4 and hears it from its first millisecond, through a 5 ms output start. The keyboard as a piano followed (2026-12-05: two letter rows, Z and X the octave; `tests/music.rs`). A metronome followed (Preview clicks on the beats, in time with the engine's rows; `src/preview.rs`), then Loop selection (Preview repeats the notes selected on the score, or the cursor's bar; `music::loop_rows`; `tests/music.rs`). Nothing is left of it |
| 10 | Music: the piano roll | Done (2026-12-05): a Piano roll tab beside the Tracker shows the piano's channel as notes (the others faintly); click to add, drag to move, drag the end to lengthen, right-click to delete, each an undo step that sounds the note (`docs/editor.md`). The rows stay the truth: `src/roll.rs` reads them as notes and writes them back, and a test checks they play the same row by row. `tests/music.rs` enters, moves and lengthens a tune with the mouse and checks the Tracker's cells. Selecting notes followed, shared with the score, for Loop selection, then moving the selection together, Snap to (rows, half beats, beats, bars) and zoom (2026-12-06; `tests/music.rs`). Nothing is left of it |
| 11 | Music: the score, read-only, with the playhead | Done (2026-12-05): a Score tab draws a stave a channel with the Bravura font (bundled, SIL OFL): clefs from each channel's range, bars, note values with ties, bar rests, beams within a beat, dots, ledger lines, sharps in C major, and Noise as drums at their own heights; notes in their instrument's colour; the playhead follows Preview (`docs/editor.md`). The platformer, scroller and shmup examples gained a tune each, played from their first scene. `src/score.rs` tests rows to score and back for every example's music and a thousand made-up channels; `tests/music.rs` draws every example's music. Key signatures with flats, and a meter in the file (with MIDI files carrying both) followed (2026-12-06), then lines that wrap to the view (whole bars, justified). Nothing is left of it |
| 12 | Music: entering notes on the score (palette, keys, step input from the piano, chords across channels) | Done (2026-12-05): the score is the first view of music; Write notes (N), the palette and keys 1-5 and `.`, A-G at a cursor in the nearest octave, 0 a rest, Up and Down (Ctrl an octave) on the selection, Shift and a letter for a note over the last on the other tone channel (refused when both are busy), Alt+Up and Alt+Down between staves (taking the stave's instrument), clicks that write or select (Shift-click a range, Ctrl+A all), Delete, and the piano writing at the cursor; Mute and Solo moved beside the view tabs (`docs/editor.md`). `tests/music.rs` writes a melody and a bass line by keyboard and Preview plays both. Cut, copy and paste followed (2026-12-05: `roll::Clip`, through the system's clipboard; `tests/music.rs`). Duplicating a bar followed (Ctrl+D, `roll::duplicate`), then changing the selection's instrument (Plays, `roll::set_instrument`), then dragging notes on the score (`roll::move_notes`). Nothing is left of it |
| 13 | Music: MIDI file import and export; sound effect presets | Done (2026-12-05): `src/midi.rs` reads Standard MIDI Files (no new dependency) and imports the tracks picked for Tone 1, Tone 2 and Noise (General MIDI drums by name), quantised to rows at the nearest whole ticks a row, listing what changes (tempo, tempo changes, meter, chords cut, drum hits left out, notes moved into range, notes made a row long); Export MIDI... writes the rows back; + Sound starts from presets (Blip, Jump, Coin, Hit, Explosion, Menu) and effects open in the piano roll (`docs/editor.md`). A clean-room test file, written byte by byte, imports with the changes listed, in a unit test and in the window. A drum map to edit, Quantise to (sixteenths, eighths, beats) and Into music that's there (replacing channels or after the end) followed (2026-12-06). Nothing is left of it |
| 14 | Music: a MIDI keyboard | Done (2026-12-05): `src/midi_in.rs`, through `midir` (a new dependency): the first keyboard found (looked for again while none is plugged in), one chosen, or none, beside the piano; its keys play the piano (the last held sounds) and, writing on the score, write at the cursor (`docs/editor.md`). `tests/music.rs` sends a keyboard's messages to the window; a unit test plays a virtual port where the OS has them (not Windows, so not run here). Recording in time (2026-12-06): Record writes the keys played at the rows Preview is playing, snapped, with the keys mixed into Preview |

### Phase 11 milestones (planned 2026-12-06): title cards, intermission cards and menus

A title card, a "World 2, get ready" card between levels, and menus (a title menu with New
game, Continue and Options) are basic to most games. Today a `pointclick` scene (no player)
with a background, `text.show`, `input.wait` and `scene.change` can make a rough title card,
but text appears only in the text box, a choice has at most 4 options in that box, and
`scene.change` goes only to a fixed scene, so one intermission card can't serve every level.
Decided on 2026-12-06: a **level list** in the project, not scenes held in variables. **Menu
screens** come first, and the pause menu over a running level follows. The cursor is a
**glyph or a sprite**.

The engine was at 12,134 of its 12,800-byte budget (8,898 of 10,240 after milestone 0), so the new drawing and menu code goes in
the text bank (MMU3) beside the text box, and the engine gains only the opcodes' entry stubs.
Clean-room as always: the cards and menus use the studio font and the project's own pictures.

**Engine room first (milestone 0).** The real limit is 16,352 bytes (`CODE_LIMIT`) for the
engine and the game's tables together in banks `$20`-`$21`; the 12,800 budget is our own split,
keeping about 3.5 KB for tables. The demo's tables take 220 bytes, but a game with many
sprites, animations and sounds would fill the rest. Measured from the demo's symbols
(2026-12-06): the VM's op handlers take 1,708 bytes, platformer physics about 1,000,
passwords about 770, the movement AI (follow, patrol, wander, projectiles) about 600,
drawing (`draw_page`, `bg_blit`, `render`) about 870, save about 360 and `smp_irq` 218 (an
interrupt handler, so it stays). The text bank is about 1.9 KB full, about 6 KB free. Ideas,
best first, each to be investigated before it is chosen:

1. **More overlay banks, like the text bank.** Code that runs rarely and only from a VM op
   (passwords, save and load) moves to a bank mapped at MMU3, and the engine keeps an 11-byte
   entry stub per routine (as the `tx_` stubs). Passwords and save would free about 1.1 KB,
   and banks are cheap (the demo uses 3 of 110), so a second overlay can follow the first.
2. **Shrinking.** 126 `jmp`s, some of which fit `br` (a byte each; better, gc-asm picks the
   short form itself), and helpers for the operand fetching the op handlers repeat: perhaps
   300-600 bytes.
3. **Leaving out what a game doesn't use.** The compiler knows whether a game has platformer
   scenes, passwords, samples, ladders, projectiles or touch; a typical game might lose 2-3 KB.
   But gc-asm has no `.if`, every combination would need testing, and a game that uses
   everything must still fit, so it helps typical games without raising the ceiling.
4. **The game's tables out of `$20`-`$21`.** The engine could then have nearly all 16 KB, but
   the renderer reads the frames table for every actor every frame and MMU4 is busy with
   scripts and grids, so it costs speed. Kept in reserve.

| # | What | State |
|---|---|---|
| 0 | Engine room. Investigate first, then decide: (a) for passwords and save, every engine routine and RAM block they reach, which tables in bank `$21` they read (the password and save tables would move into the overlay bank), and whether the BIOS's save calls work from code at MMU3 (an emulator test, under both BIOSes); (b) a general overlay call (bank and routine) in place of one stub per routine, its cost in bytes and cycles, and how `text_deps_end` and `the_text_bank_reaches_only_what_stays_mapped` extend to every overlay; (c) how many `jmp`s are in reach of `br`, and whether gc-asm should relax them itself (checked against gc-core's decoder as now); (d) the op handlers' repeated operand fetches, and what shared helpers would save; (e) the tables a large project needs (the biggest example, and a made-up worst case), to set the engine's budget from real numbers. Then the chosen changes, with the budget test covering each overlay's size as well. Done when phase 11's new code has room planned for it, with the measurements written in `docs/engine.md` | Done (2026-12-07). Measured (a-e): (a) passwords and save need only `flag_at`, `bit_masks`, `vm_word` and `var_at` moved below $6000, and their tables beside them; the BIOS's save call already ran from MMU3 (bank `$21`). (b) one stub per routine stays: a general overlay call would save about 4 bytes a stub and cost cycles each call. (c) only 15 of 138 `jmp`s reach with `br`: about 15 bytes, not done. (d) the op handlers already share their operand fetches; under 100 bytes, not done. (e) the tables: a short looping tune took 535-600 bytes, so a few songs filled the room; sprites take about 8 bytes a frame. Chosen: 1. saves and passwords into the text bank (engine 12,134 to 10,795 bytes; the text bank 3,305 of a 5,376-byte budget, `tests/layout.rs`); 2. songs and effects into data banks behind far pointers (the platformer's engine and tables 13,004 to 11,190 bytes); 3. platformer players and actors that move themselves (2.2 KB) into a motion bank at MMU3, calling the engine through wrappers that map `$21` back (engine 10,795 to 8,898 bytes; budget lowered from 12,800 to 10,240; every example's engine and tables about 9.1-9.2 KB, from 12.4-13.0 KB). Phase 11's new code goes in the text bank (2 KB free of its budget) |
| 1 | Text on the screen: `text.print` (a string with `{$var}` values at a cell column and row, or centred on a row; it stays until cleared or the scene changes) and `text.clear` (a row range, or all). In the engine, PRINT and CLEARTXT in the text bank. In the editor, Print text and Clear text, with the text drawn on the scene canvas where it will appear. Blinking ("PRESS START") is a loop of print, wait, clear; the event's help shows it | Done (2026-12-07): `docs/engine.md`, Printed text. Changed rows are wiped strip by strip, not redrawn in full, so printing a score costs the shmup no ticks; the text bank grew to about 3.9 KB of its 5,376 bytes. The editor's preview is checked against the console's pixels (`crates/gc-studio/tests/cards.rs`), and `tests/ui.rs` drives both events in the window |
| 2 | Menus: a `menu` event with 2-8 options placed anywhere (a column and row; one column, or two side by side), each with an optional condition that hides it (Continue only `save.if_saved`), the starting option, wrap-around, B's cancel, and tapping an option. The cursor is a `>` glyph, or a sprite (an actor of the scene, moved beside the option, playing its animation). The pick goes into `engine.choice` and branches like `text.choice`. MENU in the text bank. In the editor, Menu, with the options and cursor previewed on the canvas | Done (2026-12-07): `docs/engine.md`, Menus (`engine/menu.s`). Options are printed text; hidden options close up and keep their numbers; `engine.saved` for Continue; `spacing` 2 so a tap reaches every option (touch rows are 16 pixels, printed rows 12). The text bank is 4,782 of its 5,376 bytes. Tests: `crates/gc-studio/tests/cards.rs` (the console), `tests/ui.rs` (the editor) |
| 3 | The level list: `levels` in project.json (an ordered list of a scene and where the player arrives, facing which way), the engine value `level` (1-based, 0 before any), and the events `level.next` (to the next level, or to the scene given for after the last) and `level.go` (to level N, an expression), each with the scene change's transition. In the engine, LEVEL and the `cur_level` byte, kept across scenes and saved with the saved variables when asked. So one intermission card prints "LEVEL {level}", waits and runs `level.next` | Done (2026-12-07): `docs/engine.md`, Levels. `levels` in project.json holds `list`, `after` (the start when left out), `saved` and `password`; LEVEL went in the main engine (about 60 bytes), and `cur_level` is the word below the variables, so saves and passwords hold it as a variable with no code of their own. Past the last level, and at `level.go 0`, the game goes to `after` with the level 0 again. Text shows engine values (`{$engine.level}`). The events are in the editor; the Levels list in Game settings is milestone 4. Tests: `crates/gc-studio/tests/levels.rs`, `cards.rs` (the card printing the level), `tests/ui.rs` |
| 4 | The editor: New scene offers Title card, Intermission card and Menu screen, which are no-player scenes with a script ready to edit (title: a picture, a blinking PRESS START, A to the first level; intermission: LEVEL n, a wait, next level; menu: New game, Continue, Options). A Levels list in Game settings, reordered by dragging, with each level's arrival placed on its scene. The world view numbers the levels and draws their order | Done (2026-12-07): `src/template.rs` (`add_card`: Title card with PRESS A blinking and A to the next level, optionally the start; Intermission card with LEVEL and the level coming, through a scene variable; Menu screen with New game, Continue when the game saves, and Options, in a loop), the New scene dialog's "It starts as"; Levels in Game settings (`src/settings.rs`: scene, facing, drag handles and Up/Down, Remove, After the last level, the save and password ticks; `model.rs` raises the save layout when the level's bits change); each level's start marked and dragged on its scene (`Sel::Level`); the world view's level badges and gold arrows in order. Level events with no levels became a warning, going to the start, so a new card never stops Play. Tests: the cards played in the emulator (`template.rs`), the list (`model.rs`), the window (`tests/ui.rs`, a handle dragged), the schemas |
| 5 | An example and the book: `examples/demo` (or a new example) gains title, menu and intermission cards around its levels. A tutorial, "A title screen and levels", is played by `tests/tutorials.rs`, and the events page covers the new events | Done (2026-12-07): `examples/quest` (a title card, a menu with New game, Continue and Options, two levels with an intermission card, an ending; the level saved), played through to the end and back to Continue by `crates/gc-studio/tests/quest.rs` and compared under both BIOSes in `open_bios.rs`. The tutorial `site/src/tutorials/title-and-levels.md` is played by `tests/tutorials.rs` (`tutorial_3`), which takes its pictures. The title card now prints the game's name itself, since events added after its endless blink loop never run; a door to a card no longer offers an arrival |
| 6 | A pause menu over a running level: Pause (through `input.attach`) opens a `menu` over the scene. Actors, threads that move them, and the player hold still as they do for the text box, what the menu covered is redrawn when it closes, and the level carries on. Resume, Restart level and Quit to title are the template | Done (2026-12-07): the menu's `pause` (`MN_PAUSE`: `menu_open` 2; `update` and `run_threads` hold everything but the menu's thread; Pause picks the cancel option); **+ Pause menu** in a scene's inspector adds the template to On entering the scene (Restart level only in a game with levels; Quit to title goes to the start); the canvas leaves pause menus out. `examples/quest` pauses in both levels. Tests: `cards.rs`, `tests/quest.rs` (both BIOSes), `template.rs` (the template played), `tests/ui.rs` |

Each milestone ships with emulator-backed tests in `crates/gc-studio/tests/` (a new `cards.rs`:
the text drawn at its cells, every menu path with buttons and taps, conditions hiding options,
the sprite cursor's position, `level.next` through a list and past its end, `level` across
scenes and saves) and editor tests in the real window.

### Phase 12 milestones (planned 2026-12-07): room in the engine, a fuller platformer

After phase 11 the engine was at 9,402 of its 10,240-byte budget, with about 840 bytes left
for everything after it. Room first, then what a platformer still lacks: the engine's own
"not yet" list (dropping through a one-way cell, running with a button), and lives, which
most action games need and every game would otherwise build by hand.

| # | What | State |
|---|---|---|
| 1 | Room: the sound driver (`sound.s`: the players, the channels, MUSIC, SFX and samples' start) into the motion bank, entered through `sound_tick`, `op_music` and `sfx_play`, which read the far pointer first; the layout test covers it as it does `motion.s` | Done (2026-12-07): engine 9,402 to 8,779 bytes, the motion bank 2,197 to 2,858 of 4,096 (`docs/engine.md`, Banks); every example's engine and tables 9.0-9.1 KB |
| 2 | The platformer: Down and A drops through a one-way cell, and a run button (B, C, D or none) at a run speed with a run animation, in Game settings and the walking preview | Done (2026-12-07): `player.platform.runButton` and `runSpeed`, `RUN_MASK`, `RUN_SPEED` and `ANIM_RUN` (the walk one without a `run`), in the motion bank (`docs/engine.md`, Platformers); Game settings' Run while holding and Run speed; the preview drops with Down and Space and runs with Shift. `tests/platformer.rs`; the preview matches the engine tick by tick through both. A ladder's top is climbed down, not dropped through |
| 3 | Lives: a template in the editor that makes the variable, prints it on the screen, loses one on a hit and goes to a game over card at none; the book's section | Done (2026-12-07): **+ Lives** and the Game over card (`docs/editor.md`, milestone 28; the book's Scenes page, Lives). No engine code. Found on the way: the title card's A went to the next level, so after Quit to title or a game over it skipped levels; it goes to level 1 now |

### Phase 13 milestones (planned 2026-12-07): platformer pieces, debugging, programmers, housekeeping

| # | What | State |
|---|---|---|
| 1 | Platformer pieces: stomping enemies, moving platforms, coins and a score, pits with a respawn, checkpoints | Done (2026-12-07): `stompable` and `stomped`, movement `platform` with `range` (`docs/engine.md`, Platformers: Stomping, Moving platforms; AHIT gained the stomped script); **+ Coin**, **+ Checkpoint**, **+ Pit** and **Duplicate** in the editor, Lose a life a custom script (`docs/editor.md`, milestone 29; the book's Platformers and Scenes pages). Engine 8,797 bytes, motion bank 3,462. `tests/platformer.rs` (stomps, rides, pushes), `template.rs` (pits, checkpoints, coins, lives in the emulator), `tests/ui.rs` |
| 2 | Debugging, in the editor: the live watch shows scene and actor variables; Play from here with chosen starting values; a script trace through the build's `.map` | Done (2026-12-07): the map gained scenes' and actors' variables, `playing` and `vm`; the watch's In (scene) section, Play here's Start with:, and the Script trace through a breakpoint at the VM's fetch (`docs/editor.md`, milestone 30; the book's Editor page) |
| 3 | Programmers: Tiger's `ASM8521` syntax in gc-asm (from public sources only); a look at Cate; a standalone release of the assembler and the calibration ROM | Tiger syntax done (2026-12-07): `gcs asm --tiger`, `gc_asm::assemble_tiger` and `src/tiger.rs`, with `.if/.else/.endif/.error`, `.data/.program`, `.end`, comparisons, the conditions `eq ne ult uge` and negative word indexes in the native syntax too (`docs/assembly.md`). Tpot's homebrew Tetris assembles, boots and plays (`tests/tiger.rs`, given `GCS_TIGER_TETRIS`). On the way, 512K and 1M carts were fixed: their header now goes in bank `$20`, at file offset `0x40000`, and the body wraps round (`gc_pack::ChipSize`; `tests/far.rs`). Cate looked at (MIT, SM85 support but no banks or Game.com; nothing to build in), and its worked example since (2026-12-09): `examples/cate`, a game in Cate linked at 5000 behind a gc-asm cart with a jump table of routines in Cate's calling convention (`tests/cate.rs` plays it, and rebuilds it given `GCS_CATE`). The release: still to come |
| 4 | Housekeeping: a review of the whole project; the old clippy warnings | Clippy clean (2026-12-07), tests included. The review (2026-12-07) found studio games over 256K untested (now `banking.rs`, 512K-2M), a 512K layout no real cart uses (documented: emulator only until hardware), an unchecked entry bank in source-written headers (now refused) and animation ids that could collide (now an error). Done since: room before the text bank fills (milestone 5), the editor's build off the UI thread (phase 14, milestone 4), and CI (2026-12-09): `.github/workflows/ci.yml` runs clippy (warnings as errors) and every test on Linux for each pull request and from the Run workflow button, under the open BIOS with no ROMs, the emulator from its pinned tag; the look snapshots are compared on Windows only, as Linux's software Vulkan samples scaled pixel art differently |
| 5 | Engine room: saves and passwords out of the text bank into a save bank of their own | Done (2026-12-07): `save.s` and the save and password tables in a third bank at MMU3, reaching the text box through the `tx_` routines. The text bank went from 4,794 of 5,376 bytes to 3,383 of 8,192; the save bank holds 1,411 of 5,376, with the largest tables after it (`docs/engine.md`, Banks; `tests/layout.rs`, `tests/text.rs`) |
| 6 | Splitting the biggest code: `compile()`, then the editor's `app.rs`, `assets_ui.rs` and `model.rs` | `compile()` done (2026-12-07): `src/compile.rs`, 13 stage functions (symbols, save layout, checks, images, sprites, image banks, scripts, a scene's scripts, stack depth, the engine banks' tables, a scene's data, the data and overlay banks, assembling and packing), none over 175 lines; every example builds to the same bytes as before. The editor's files done the same day, as child modules: `app/dialogs.rs` and `app/panels.rs`; `assets_ui/background.rs`, `timeline.rs` and `walking.rs`; `model/doors.rs` and `model/vars.rs` (`app.rs` 1,806 lines to 1,225, `assets_ui.rs` 1,824 to 1,119, `model.rs` 1,609 to 1,008 with its tests) |
| 7 | A newcomer's check, then a top-down kit: a sword, enemies with health, keys and locked doors, hearts | The check (2026-12-07): the automated first-time tester made a two-room game with a door and a talking character, drew on a background and counted talks in a variable, with no docs and no dead end; its snags (text naming a variable by id, build problems in JSON paths, the actor's scripts below the fold) are milestone 8. The kit done the same day: **+ Sword**, **+ Enemy**, **+ Key**, **+ Locked door**, **+ Heart** for walk-around scenes, from existing events, no engine change (`docs/editor.md`, milestone 31; the book's Scenes page) |
| 8 | The newcomer's snags: variables named in text, build problems that say where they are, scroll bars that show | Done (2026-12-07): text boxes, Print text and questions take `{$talks}` and store `{$v_1}` (`expr::text_ids`, `text_names`); a build problem reads "Room › Old man › when talked to › event 4 (If answer == 0) › then › event 2 (...)", and clicking it selects the actor, picks the script, opens the events and scrolls to the one at fault (`events::locate`); scroll bars show at rest; Shades by brightness no longer appears under the pen. `expr.rs`, `events.rs` and `tests/ui.rs` (`a_build_problem_says_where_it_is_and_goes_there`) test them (`docs/editor.md`, milestone 32) |

### Phase 14 milestones (planned 2026-12-07): a commercial-quality editor

| # | What | State |
|---|---|---|
| 1 | Never losing work: ask on close, New, Open and Close project; recovery autosave; the panic hook; undo toasts; Save as | Done (2026-12-07): `app/work.rs`, `recovery.rs`, `tests/work.rs` (`docs/editor.md`, milestone 33). Close project waits for milestone 3's File menu |
| 2 | The design system: `theme.rs` (dark and light), the UI and icon fonts, button kinds, shared widgets, UI scale | Done (2026-12-07): `theme.rs` (palettes, type, spacing, button kinds, section, row, segmented, empty state, message), `icons.rs`, Inter and Phosphor in `fonts/`, the gear menu (theme, size), `tests/look.rs` (snapshots of five views and the widgets in both themes; the gear) and the contrast test (`docs/editor.md`, milestone 34). The per-view passes (milestones 6-8) put the widgets to use |
| 3 | The shell: menu bar, start screen, recent projects, window state, title, icon, About | Done (2026-12-07): `app/shell.rs`, the menus (File, Edit, View, Game, Help) with their keys and a slim toolbar; the start screen with New game, Open, Recent (up to 10, kept in the config, a lost folder marked and removable) and the book's links; Close game (Ctrl+W); the window's size, place and maximised state kept; the title "name • — GC COMplete Studio"; the program's icon (`assets/`, put in the exe by `build.rs`, with its version); About (version, licences, the trademark sentence). The gear's Theme and Size moved to View. `tests/shell.rs`, and `tests/look.rs` snapshots of the start screen, the File menu and About (`docs/editor.md`, milestone 35). The panels' sizes kept too (2026-12-09, `panel_sizes.rs`) |
| 4 | Feedback: toasts, a problems panel, the status bar, progress, dialogs as modals | Done (2026-12-07): `app/feedback.rs`. Notices at the bottom right replace the one-line note (information and done pass after 4 s or with the next change, warnings and errors stay until closed; Undo, Show in folder and BIOS... on theirs); the status bar (Building... or Starting the console... with a spinner, Ready, or the problems' count, which opens the problems panel; the hint for what's under the pointer; the budget meters as small bars with their figures in tooltips); a build that stops Play or Export opens the panel. The build runs on its own thread (left from phase 13's review). Every dialog's buttons come from `theme::dialog_buttons`: Windows' order, Enter for the primary and Escape to cancel, a name that's empty or taken said in the dialog with Create greyed out. `tests/feedback.rs`; `tests/look.rs` snapshots of the problems panel (`docs/editor.md`, milestone 36). Moving the views' instruction lines into the hint is for the per-view passes |
| 5 | The keyboard: one shortcut table, the command palette, the shortcuts sheet, focus, AccessKit | Done (2026-12-08): `keys.rs` (every command with its keys, what it does and its group; the paint tools' letters and the console's keys; the views' own keys listed for the sheet), `app/commands.rs` (the handler, the menus' items, Go to anything on Ctrl+K, the Keyboard shortcuts sheet on Ctrl+/, the focus ring while Tab moves, file dialogs through `App::asker`). New: Duplicate, Delete, Rename (F2 focuses the name field shown), zoom keys for the scene, the picture being drawn and the piano roll (the UI's size stays in View, Size), Ctrl+Tab through the views opened lately, F1. A dialog's first field no longer takes the keyboard back from Tab. The canvases have names for screen readers. `tests/keys.rs` presses every key of the table; `tests/site.rs` holds the book's table to it (`docs/editor.md`, milestone 37) |
| 6 | Per-view passes: sidebar, inspector and scripts, scene canvas | Done (2026-12-08): the sidebar as one tree (`app/sidebar.rs`: icons, counts, folding kinds with their + on the header, the start and the playing scene marked, rename by double-click, a right-click menu of Open, Rename, Show in Explorer and Delete, a filter from 16 things); the inspectors in folding sections of rows, the kits as one **Add to the scene** menu with an icon and a line each (greyed, saying why, when the scene has one); event cards (a handle to drag, a menu, right-click, Escape to close the form, + Event searched); the scene's icon toolbar with keys (V, W, D, T, P), labels on a backing that may stand past the canvas, cursors and hover outlines, the zoom buttons and readout, Ctrl and the wheel, Space and drag, the tool's help in the status bar. `tests/views.rs`; snapshots of the kits menu, an actor and a scene at 150% (`docs/editor.md`, milestone 38). Duplicate in the sidebar's menu since (2026-12-09, `duplicate.rs`): scenes, scripts, music and sounds, sprites, and backgrounds with their animated areas |
| 7 | Per-view passes: sprite editor and backgrounds (a tool palette) | Done (2026-12-08): the drawing tools as a column of icons beside the picture with the letters other paint programs use (B, E, L, U for the rectangle then the ellipse, G, I, M, T, P, H), the four shades under them with a second shade (right-click; X swaps; dithering starts with it); the chosen tool's settings in one bar, the transforms in a **Transform** menu that stays open, the view's zoom buttons, grid and **...** menu (LCD colours, tile grid, screens, onion skin); a sprite's frame strip along the bottom, always in sight, its help in the status bar; Preview and Walking in a scene folding; the inspectors and the preview making room at 150%. Backgrounds share it all. Tests in `tests/views.rs`; snapshots of Draw, the Transform menu, a background and Draw at 150% (`docs/editor.md`, milestone 39) |
| 8 | Per-view passes: music, Play and debug, the import window, Game settings, Variables | Done (2026-12-08): music's views as a segmented control, the transport, Mute and Solo as icon toggles, and its instructions in the status bar; Play's toolbar (pause, step a frame, restart, screenshot, mute, an LCD grid), the game's sound, the watch docked and resizable; Game settings and Variables in folding sections of property rows; the import window's headings. Tests in `tests/views.rs` and `play.rs`; snapshots of music, Variables and Play (`docs/editor.md`, milestone 40) |
| 9 | Release: a portable zip (no installer, no update check: decided 2026-12-08), opening from outside, drag and drop, single instance, what's new | Done (2026-12-08): `cargo run -p xtask -- dist` makes `target/zip/gc-complete-studio-VERSION-windows.zip` (the editor, `gcs`, the book, the examples, the licences, a README) and checks it by building the demo with the zip's own `gcs`; `gcstudio` opens a project folder or its `project.json` (Open with); files dropped on the window open a project or import a picture or MIDI file; one window a project (`instance.rs`: the other window comes forward); What's new from `CHANGELOG.md` once after an update, and in Help. `docs/release.md`; `tests/arrive.rs`, `instance.rs`'s and xtask's tests (`docs/editor.md`, milestone 41). Left: the clean-machine check (milestone 10) |
| 10 | The polish review: automated first-time tester, the book's screenshots retaken, a person's sign-off | Done but the sign-off (2026-12-08): the automated first-time tester made the two-room game with a door and a talking character, drew, played, paused and stepped, with no dead end; what it found is fixed (`docs/editor.md`, milestone 42), the book's screenshots and the look snapshots retaken. Left: a person's look at them. Done since (2026-12-09, `docs/editor.md`, milestone 43), the review's leftovers: a still frame's 255 ticks, plain door and character kits, numbers on the status bar's meters, a legend for walls, Game settings' program id and engine values, notices over buttons, the background's shades beside the file's colours, the world's thumbnails (on the start screen), the new sprite dialog's layout |

### Phase 15 milestones (planned 2026-12-16): assembly in the studio

Today there are two kinds of game and they never meet. Studio games are made in `gcstudio`
from scenes, events and the VM, and a project can't hold a line of assembly of its own.
Assembly games (Starfall, the Ants vs Marbles port, the Cate example) are made on the
command line with `gcs asm`, `gcs img` and the emulator's CLI, so the sprite editor, the
music composer, Play, the live watch and the problems panel can't help them. This phase
joins them, in both directions: hand-written assembly inside a studio game, and assembly
projects opened in the editor. It folds in what was planned as tools for hand-written
assembly games, the lessons from porting Ants vs Marbles
([its `docs/lessons.md`](https://github.com/jonknibbs/ants-vs-marbles-gamecom/blob/main/docs/lessons.md)): that project wrote its own test runner,
label probe, art packer and rules generator in Python, and every assembly project would
write them again. `farcall`, `farmap`, the MMU4 warning, `gcs img` (2026-12-11) and `.icon`
(2026-12-16) are already here.

Everything stays on the command line too: the editor calls the same code as `gcs`, and the
`.sym` and `cartinfo` formats stay as they are, since the Ants vs Marbles port's tools read
them. A studio game is never turned into an assembly project: that would hand its maker
about 9 KB of engine to own. The user bank (milestone 3) is the way out instead. People who
keep their own editor can: files changed outside are rebuilt, and problems name the file
and line.

Done when: (1) a studio game calls a hand-written routine from an event and runs a hook
every tick, is stopped at a breakpoint on a line of its assembly in the editor, and is
played by its tests in the emulator; (2) a new assembly project made from the start screen
builds, plays, draws a sprite drawn in the editor, plays a tune written in the editor's
composer (or brought in from a MIDI file) with a sound effect over it, runs a scenario that
asserts RAM by label, and shows each bank's free bytes, with no Python of its own.

**Milestone 0 first.**
- (a) The user bank: a bank of its own at MMU3 (MMU4 is unsafe for code), entered through
  stubs below `$6000` as the motion bank is. What a call costs, how big it can be, and that
  it reaches the text, motion and save banks only through the engine's wrappers.
- (b) The ABI: the registers a routine may change, how arguments come in (expressions into
  VM variables, by address) and a result goes back, and a block of RAM that is the game's
  own. Phase 17's milestone 0 asks what is free past `F0FE` and at `E780-E8FF`: answer it
  once, for both.
- (c) The public engine API: a short list of engine labels a game's code may name (drawing,
  the pad and touch, variables, random, sound effects, the far-call helpers), marked in
  `engine/*.s`, with a warning when user code names any other. Labels are resolved at
  build, so it is their names that must stay, not their addresses.
- (d) A line table from gc-asm (each address's file and line, beside the `.sym`) for
  breakpoints and a trace by line, and what it adds to the build's time and output.
- (e) The code view in egui: highlighting through `TextEdit`'s layouter or a crate, how big
  a file it stays quick with, and how it shares `outside.rs`'s watching of changed files.
- (f) Sound for assembly games: what the driver (`engine/sound.s`) needs from the game
  around it (its 96 bytes of players, MMU4 put back as it found it, and for samples the
  Timer0 vector and a handler below `$6000`), what it costs in bytes and in cycles a tick
  with and without samples, and whether a song may share a bank with the game's data or
  always has banks of its own.

| # | What | State |
|---|---|---|
| 0 | Room and numbers: (a)-(f) above, written in `docs/engine.md` and `docs/assembly.md` | Planned |
| 1 | The shared pieces: gc-asm's line table; every problem at a file and line; `gcs asm` reports each bank's free bytes, and an overflow error names the bank | Planned |
| 2 | The code view: Code in the sidebar (the project's `.s` files, new, renamed, deleted); highlighting; go to a label's definition (from the `.sym`) and find where it is used; an instruction's bytes and cycles on hover, from gc-asm's tables; build problems in the problems panel, clicked to their line; a rebuild on save and when a file changes outside; Open in your own editor | Planned |
| 3 | Assembly in studio games: an `asm/` folder assembled into the user bank; the event **Call routine** (a new VM opcode, its arguments from expressions, its result into a variable); hooks the engine calls every tick, as a scene starts and as it ends, named in Game settings and a scene's inspector; the game's own RAM block; the build's warnings for private engine labels and the user bank's budget on the budget bar | Planned |
| 4 | Assembly projects in the editor: `"kind": "asm"` in project.json with its entry files; Play, Play with presses and taps; the live watch by labels from the `.sym`; breakpoints on lines, a step, and the registers and the stack beside the watch; the same breakpoints for a studio game's own routines | Planned |
| 5 | The editor's assets for assembly: sprites and backgrounds built into image banks and `.s` files with the labels named in the project (`spr_ant`), the cart icon from Game settings (`.icon`); rebuilt when an asset changes (music and sounds: milestone 6). `gcs img` also takes text art (`@WxH`, one character a pixel in 4 shades) and writes the sheet and its constants, with `--check` | Planned |
| 6 | Music for assembly games: a tune made in the editor, or a MIDI file, played with a handful of calls. The engine's driver becomes an include both share, so they never drift: `sound.s` with `snd_init`, `snd_tick` (once a tick, from the game's vblank or Timer1 loop), `snd_music`, `snd_stop` and `snd_sfx` (a song's or effect's label and its bank; a `music song_title` macro does both), its players at RAM the game names (`SND_RAM`), and samples (Timer0 and the DAC) left out unless `SND_SAMPLES = 1`. `gcs music` turns `music/*.json`, `sounds/*.json` and `.mid` files (tracks to channels as the editor's MIDI import does, or by flags) into a `.s` of labelled data placed in banks, as `gcs img` does for pictures, with `--check`. In an assembly project the Music and Sounds views (the score, the piano roll, the tracker, the presets, Preview) work as in a studio game, saving a song rebuilds it, Play is heard, and the status bar gives the music's bytes and the driver's cycles a tick. Tests: an assembly cart playing a song records the same chip, frame for frame, as a studio game playing it (`tests/sound.rs`'s recorder); `gcs music`'s data matches the studio compiler's; the include builds with and without samples | Planned |
| 7 | Testing, on the command line and then as panels: `gcs test` (build every entry file, run `cartinfo`, run the scenarios in parallel; nothing printed for a pass, one line a failure, a total; cart paths from the project, not the ROM folder); `gcs peek LABEL...` (run headless with presses and taps, print labels' values from the `.sym`); `gc-cli profile --budget CYCLES` in the emulator repo, failing when a frame passes it; a golden-trace skeleton comparing a reference implementation's trace with RAM snapshots within stated tolerances. In the editor, a Tests panel (each scenario, run one or all, a failure clicked to its scenario) and the frame's cost on the status bar | Planned |
| 8 | The rules table: a project file of named numbers with units, shown in the editor as a table, built into `.equ` constants and lookup tables, with 8.8 and 8.16 helpers; studio games' routines can read it too | Planned |
| 9 | New assembly projects: `gcs new asm`, and New game, Assembly on the start screen: a project with a test cart, a status block at a fixed address, test entry files with `TEST_*` constants, a `BUILD_FLAGS` byte and a release check that they are off, a lost-ticks counter, stubs of the plan, rules and RAM map, and notes and review agents for an AI assistant. The assembly guide and Starfall gain the same conventions | Planned |
| 10 | Examples and the book: a studio example with a routine of its own (a particle effect) played by its tests under both BIOSes; Starfall opened in the editor, its graphics redrawn as the editor's sprites, its beeps traded for a tune and effects from the composer, its tests run from the panel; the assembly guide working through the editor; a tutorial, "Your own assembly", played by `tests/tutorials.rs`; the book's page on assembly | Planned |

It comes first among the planned phases because the others lean on it: phase 17's board
loop needs a hook for the mechanics its kit leaves out, and the RPG's damage formulas and
the puzzles' rules may want routines of their own. It also serves the Ants vs Marbles port
straight away.

### Phase 16 milestones (planned 2026-12-13): adventures, items and puzzles across a world

An arcade adventure in the Dizzy style is a world of flip-screen rooms. You walk and jump,
pick up items, carry a few at a time, and use the right one in the right place (the bone on
the dog, the bucket on the fire). People give hints, and hazards send you back to the room's
entrance. The example and templates are our own: no character, room or puzzle from those
games.

Most of it is there already: platformer scenes with flip-screen exits, the text box,
choices and menus, flags and variables, saves, the top-down kit, lives and checkpoints. What
is missing is **objects that persist**. Today an actor belongs to its scene and is rebuilt
when the scene starts. Done when: someone makes a six-room adventure with three item puzzles
and a talking character, with buttons or the stylus, and it is played through by a test in
the emulator.

**Milestone 0 first.**
- (a) An object table in RAM (an object's scene and position, or "carried") that the engine
  reads as a scene starts, spawning the objects in that scene into free actor slots. Compare
  it with the compiler doing the same through variables and generated On enter scripts,
  which needs no engine code but more script and variables.
- (b) How many objects a world can have, and how many in one room (actor slots).
- (c) What fits the 64-byte save: scenes and positions in cells, or only the objects that
  moved, and a bit for each collectable (milestone 8), so how many a world can have.
  Passwords are probably out for these games.
- (d) The genre's jump (a fixed arc, no steering once started, a roll animation) as an
  option of platformer scenes, and whether the motion bank has room for it.

| # | What | State |
|---|---|---|
| 0 | Room and numbers: (a)-(d) above, written in `docs/engine.md` | Done (2026-12-19): `docs/engine.md`, Objects. (a) an object table in RAM that `scene_start` reads, objects taking free slots from 15 down (the compiler alone can't: a droppable object needs a slot in every room); (b) 64 objects in a world, a room's actors and objects at most 16, dropping refused in a full room; (c) 13 bits an object in a world of single screens, packed into the save beside the variables, collectables a flag each; (d) `jump: "fixed"`, about 40 bytes of the motion bank's 634 to spare |
| 1 | Objects that persist: `objects` in project.json (a sprite, a name, a home scene and position), their place kept across scenes and saved; the events `object.move` (to a scene and position, or out of the world), `If object is in` (a scene, near the player, carried) | Done (2026-12-19): the engine's object table, objects taking slots from 15 down as a scene starts, `OBJAT`, `OBJWHERE`, `OBJNEAR` and `OBJRESET` in the save bank; `object.move`, `object.remove` and `object.reset`, the condition `{ "object", "in" }` or `{ "object", "near" }`, and `engine.room`; an object moved is saved (bits by its range); `crates/gc-studio/tests/objects.rs` under both BIOSes. The editor's side (the sidebar, the canvas, the events) is milestone 6's |
| 2 | The inventory: carry up to N (1-8, 3 by default), pick up (A, or a tap, near an object), drop where you stand, and a full-hands choice (swap or leave it). The inventory screen as a menu (phase 11) of the carried objects with their pictures; the engine values `carried` and the object last used | Done (2026-12-19): picked up with the talk button (an object's pick-up script is its actor's talk script; the tap is milestone 5's), `object.carry`, `object.drop`, `inventory.open`, `whenFull` `leave` or `swap`, `engine.carried` and `{ "object", "used" }`; the menu lists names, the pictures beside them wait for milestone 6 |
| 3 | Using an object: each object has Use scripts keyed by what it is used on (an actor, a trigger region, or anywhere), and a default line when nothing fits ("That doesn't help."); using one can take it, swap it for another, or keep it. Talking characters can take and give objects | Done (2026-12-19): an object's `uses` (on an actor, a trigger or anywhere, a script, then `keep`, `take` or `swap`), `object.use` (an object or `$used`), the inventory's `useText`; compiled into scripts, with one opcode, `USEON`; characters take and give with `object.remove`, `object.carry` and `{ "object", "in": "carried" }` (`docs/engine.md`, Using objects) |
| 4 | The genre's platforming: the fixed-arc jump and roll (milestone 0d), hazards that kill and put the player back where they came into the room, an energy bar as the other choice to lives (a HUD bar, phase 27), the world's collectables (milestone 8) counted on the screen, and the room's name printed at the screen's bottom | Done (2026-12-19): `player.platform.jump: "fixed"` with the `roll` animation (the motion bank, `JUMP_FIXED`; **Jump** in Game settings; the walking preview the same); the editor's **Hazard** and **Energy** kits (energy the other choice to lives, 25 of 100 a hit); a scene's `showName` (**Show its name at the bottom**). The energy is printed as a number: its bar is phase 27's (a HUD bar), and the collectables' count on the screen is milestone 8's (`docs/engine.md`, Objects (d)) |
| 5 | Touch: first the stylus held and let go (the cell under the stylus every tick, `PAD2_TAP` for the press and a release bit, the engine value `touch.held`, the events When the stylus is let go and Wait for the stylus). Then the carried objects on a strip of touch cells (or a pull-up strip), a tap to pick one, then a tap on something in the room to use it there, or on the player to drop it. A tap on a character near the player to talk. Phase 17 builds its drag on this | Done (2026-12-19): `PAD2_UP` for the let-go, the `release` scripts of scenes and touch regions, `input.wait` `release`, `engine.touch_held`; `inventory.tap` for a scene's touch script, on two opcodes, `TAP` (the actor under the cell nearest its middle, the player turned to face it) and `TALK`: a tap on the player opens the inventory (its menu taken with a tap) or puts the object in hand down, a tap on an actor in reach talks to it (an object: picks it up) or uses the object in hand on it, a tap elsewhere uses it there. The inventory is the menu a tap on the player pulls up, not a strip of its own (`docs/engine.md`, Touch in Objects) |
| 6 | The editor: Objects in the sidebar, placed on their home scene's canvas; each object's Use table; the world view showing where every object starts and where it is used; a build check that each puzzle can be solved (no object needed behind the door it opens) | Done (2026-12-19): `objects.rs` in the editor (the sidebar's Objects, New object, the canvas, the inspector and its **Using it** table), the object events and expressions (`key.carried`, `key.in(cellar)`), Game settings' Inventory, the world view's objects and their dashed arrows; gc-studio's `puzzles.rs` plays the world out loosely (the scenes reached, the values variables can hold, the objects got) and warns about an object that can never be got or a use that can never happen. The menu's pictures beside the names are still to come (`docs/editor.md`, row 45) |
| 7 | An example and the book: `examples/adventure`, an original six-room adventure, played through by its tests under both BIOSes; a tutorial, "Items and puzzles", played by `tests/tutorials.rs`; the book's page on objects | Done (2026-12-19): `examples/adventure`, six top-down rooms from the library's scene templates (Home, Village, Fields, Forest, Dungeon, Castle) and an ending card: grandpa's hints, the potion for the guard who blocks the castle, the gem from the forest swapped with the villager for her key, the key opening the dungeon's chest for the star, and the star above the throne; played through with buttons and the start with the stylus by `crates/gc-studio/tests/adventure.rs`, and compared under both BIOSes in `open_bios.rs`. The tutorial `site/src/tutorials/items-and-puzzles.md` (`tutorial_5`) and the guide page `site/src/guide/objects.md`. On the way: an object can start `nowhere`, for one a character gives (the compiler, the schema, the puzzle check and the inspector's **Starts in**); a use takes or swaps its object before its script, so a script that changes scene still uses it up; Game settings' **+ Open it with B in every scene** (`template::add_bag`). The library has one side-view background (the cave), so the example is top-down; a platforming adventure waits for side-view backgrounds |
| 8 | Collectables across the world, in every kind of scene (platformer, top-down, adventure, shmup): kinds of collectable (a coin, a gem, a heart, from the library's collectables), each one placed in a scene stays taken once taken, across scenes, in the save, and after a Game over unless the game says to reset them; a bit each in the save, beside milestone 1's object table. The engine values the count of each kind taken and in the world; an On collect script for each kind (a sound, a score, an extra life at 100); the events `If all collected` (a kind, in this scene or the world) and `Reset collectables`; a counter printed on the screen ("Gems 3/20"). Phase 13's **+ Coin** becomes a collectable with an option to come back each time the scene starts, as coins do today. The editor: **+ Collectable** on every scene's canvas, the kinds in Game settings, each scene's count in the world view and the scene list, and the build's warning past the save's limit. Tests: taken in one scene, still gone after leaving and coming back, after a save and power cycle, and counted, under both BIOSes | Done (2026-12-19): compiled into what the engine has, no engine code: each one placed an actor with a flag, each kind a count and its On collect a custom script, a scene's init removing the ones taken (`docs/engine.md`, Collectables; `docs/studio.md`); `{ "collectable", "count" }` (`taken`, `total`, `left`, `here`) and `{$gem}` in text; `collectable.if_all` and `collectable.reset`; `save.load` takes away the scene's taken ones; the save-limit error counts them. The editor: **New collectable**, the inspector and its kind's settings, Game settings' **Collectables**, the counts in the scene list and the world view, the events and `gem.taken` in expressions (`docs/editor.md`, row 46); **+ Coin** a kind that comes back, still adding to `coins`, what a shop spends. The counter is a Print text of `{$Gem}/{$Gem.total}`, not an engine HUD. `crates/gc-studio/tests/collectables.rs` under both BIOSes, `tests/editor/collectables.rs`; the book's page `site/src/guide/collectables.md` |

It comes before phase 17, the tower defence, because it is the smaller of the two: most of
it is data and templates over what the engine already has. Its milestone 5 gives the stylus
the held and let-go states that phase 17 needs.

### Phase 17 milestones (planned 2026-12-13): touch-heavy games, tower defence

Tower defence and lane defence suit the Game.com better than most genres: the board is a grid,
and the stylus reads a grid. The yardstick is the Ants vs Marbles port
([ants-vs-marbles-gamecom](https://github.com/jonknibbs/ants-vs-marbles-gamecom), a lane-defence game in hand-written assembly). Its plan says why
it isn't a studio game. It needs up to about 45 ants, 40 marbles, shots, shards and crumbs
moving at once, each with its own physics and damage. The engine has 16 actors and 8 script
threads, and an actor is about 64 bytes of RAM. Done when: someone makes a game in that
style (lanes on touch columns, an item bar, a currency that falls to be tapped, towers that
shoot, blockers, waves) in the editor without writing code. It must keep its 60 Hz rules
with a full board in the emulator.

What is there today: a tap is a button of its own (`PAD2_TAP`), the cell stays in
`touch_col` and `touch_row`, and touch regions run tap scripts. Phase 16 adds holding the
stylus and letting it go; there is no drag yet.

The approach is a **board scene type** with its own native loop, not more actors. Enemies,
towers, shots and pickups are rows in fixed tables, about 8-12 bytes each. Each kind's
numbers (health, speed, damage, range, rate, cost, reward) come from the project's tables.
One loop moves them, without the VM. Scripts run only at the edges: a wave starts, an enemy
dies, one reaches the exit, a wave is cleared, the board is tapped. The loop goes in a bank
of its own at MMU3 (a board bank), entered through stubs as the motion bank is. The engine's
16 KB and the motion bank are nearly full (about 8,800 of 10,240 and 3,462 of 4,096 bytes).

**Milestone 0 first.** As in phase 11, measure before choosing:
- (a) what drawing N 8x8 and 16x16 sprites costs in the emulator's DMA model, and the
  largest board that holds 60 Hz, or 30 Hz drawing with 60 Hz rules (Ants vs Marbles' plan
  B).
- (b) the RAM: what is free past `F0FE` and at `E780-E8FF`, and whether a board scene can
  borrow the actors' extension block.
- (c) whether the board bank can call the drawing and the VM, and what its stubs cost.
- (d) which of Ants vs Marbles' mechanics are general enough to be options (lanes or a
  path, shooters, blockers, area damage, producers, one-shot drops). The rest is left to a
  hook into the game's own assembly, in phase 15's user bank.

The counts the kit promises come from (a).

| # | What | State |
|---|---|---|
| 0 | Room and numbers: (a)-(d) above, written in `docs/engine.md` with the chosen limits | Planned |
| 1 | Dragging the stylus, on phase 16's held and let-go states: the cell held as an engine value, and touch regions gain a script on let go, so a drag from an item to a cell can place it | Planned |
| 2 | The board scene type: a cell grid over the background (lanes, or a path of cells drawn in the editor), cells marked buildable or not, an entrance and an exit. The board bank's loop moves enemies along their lane or path, at speeds in 8.8 or 8.16, timed from Timer1 | Planned |
| 3 | Enemies and waves: enemy kinds (sprite, health, speed, armour, reward, what they do when blocked), and a wave list (a tick, a kind, a lane or a random one, a count). The engine values `wave` and `enemies.left`; the events `wave.start`; scripts On wave cleared, On an enemy reaching the exit (a life lost; phase 12's lives template) and On the last wave | Planned |
| 4 | Towers and shots: tower kinds (sprite, cost, cooldown, health, and what it does: shoots along its lane or at the nearest enemy in range, blocks, damages an area on a timer, makes currency, or goes off once). Shots in their own table, and hits that do damage and can slow. Placing a tower on a tapped cell, or by dragging from the bar (milestone 1). Selling or removing one | Planned |
| 5 | The economy and the item bar: a currency (a variable) that ticks up or falls as pickups that are tapped or touched by the cursor; the item bar as a strip of touch cells with an icon, the cost (drawn light when it can't be paid), the cooldown and the one selected; D-pad and button play for everything the stylus does (a cursor, as Ants vs Marbles has) | Planned |
| 6 | The editor: New scene, Board; the grid painted on the canvas (lanes, path, buildable); Enemies, Towers and Waves as their own views (forms, and the waves as a timeline); the item bar laid out on the canvas; the budget bar counts the board's tables and warns past milestone 0's limits | Planned |
| 7 | An example and the book: `examples/defence`, an original game (five lanes, three towers, three enemies, ten waves, a title card and levels from phase 11), played to a win and a loss by its tests; a tutorial played by `tests/tutorials.rs`; the book's page on board scenes | Planned |

Tests, as always: emulator tests in `crates/gc-studio/tests/` (a new `board.rs`). Each covers
its rule with exact numbers: a tower's shot takes exactly so much health, a wave spawns on
its tick in its lane, a tap on a cell places in that cell and nowhere else, and a full board
keeps the rules on time. Editor tests drive the views in the window. The waves are seeded,
so a recorded run plays the same each time.

### Phase 18 milestones (planned 2026-12-13): grid puzzles

Picross, Lights Out, sliding blocks, Sokoban and match-3 are boards of cells, played a move
at a time. The 13x10 touch grid fits them, and they never strain the 16 actors or the
drawing budget. They share phase 17's board scene (its grid over the background, its cells
in the editor), with a **cell rules** mode in place of the real-time loop. Done when: someone
makes a picross game and a Sokoban game of ten levels each in the editor without writing
code, played with the stylus and the D-pad.

| # | What | State |
|---|---|---|
| 0 | Numbers: the largest board (cells across and down, cell sizes of 8, 12 and 16 pixels against the touch grid's 15x16), the bytes a cell (a state of up to 16), how the board is drawn (only the cells that changed), and where the rules run (the VM, or a small native interpreter in the board bank) | Planned |
| 1 | Cells and their states: a picture a state (a tile from a sheet), the board's starting states a level, the cursor (D-pad, A), and a tap on a cell. The engine values the cell last tapped and its state; events to set and read a cell's state | Planned |
| 2 | Rules: When a cell is tapped (or A pressed on it), with its neighbours (flip the four around it, slide into the empty one, push a block one cell), and a win check (every cell matches the solution, none of a state is left, a count reached). Turn counts and a move limit | Planned |
| 3 | Undo and restart: each move kept on a stack so B takes it back; restart the level. The levels as phase 11's level list, each a board | Planned |
| 4 | Match-3's falls: cells of a row or column that match are cleared, those above fall, and new ones come in, with a score and chains. In the board bank, as one rule the editor offers | Planned |
| 5 | The editor: New scene, Puzzle board; the cell states as a palette; levels painted on the canvas, with their solution; a build check that each picross level's clues have one solution | Planned |
| 6 | Examples and the book: `examples/puzzles` (picross and Sokoban, ten levels each), played to each level's solution by its tests; a tutorial and the book's page on puzzle boards | Planned |

### Phase 19 milestones (planned 2026-12-13): turn-based RPGs

The most made genre in GB Studio: towns and a world map to walk, people to talk to, and
battles from a menu. Walking scenes, the text box, menus, variables and saves are there.
Phase 16's objects and inventory become the RPG's items. What is missing is the battle, the
stats behind it, and shops. Done when: someone makes a short RPG (a town, a field, a cave, a
boss; a party of up to three; level-ups, a shop and equipment) without writing code, and a
test plays it through.

| # | What | State |
|---|---|---|
| 0 | Numbers: the RAM for a party (up to 4) and a battle's enemies (up to 4), what the save holds (stats from the level, not each number, so a level and the experience may be enough), whether battles get a bank of their own at MMU3, and what is a battle script (the VM) and what is native (damage formulas) | Planned |
| 1 | Stats: the party's members, each with health, magic, attack, defence, speed, a level, experience, and a level-up table (the stats at each level, drawn in the editor as curves); equipment that adds to them | Planned |
| 2 | The battle screen: a battle background, the enemies drawn on it, the party's health and magic printed, a command menu (Fight, Magic, Item, Run) a member at a time, turn order by speed, damage numbers, wins (experience, money, objects dropped) and losses (to the last save, or a script) | Planned |
| 3 | Enemies and encounters: enemy kinds (stats, a picture, what they do on their turn: a table of moves with odds, or a script), troops, and random encounters by region of a scene (a step count with odds), or battles started by a script (bosses) | Planned |
| 4 | Magic and items in battle: spells (cost, damage or healing, one or all, a status: poison, sleep), phase 16's objects as items with a battle use | Planned |
| 5 | Shops and inns: a shop as a menu of objects with prices (buy and sell), an inn that heals for money; money as a variable shown on the status screen | Planned |
| 6 | The status screen: the party's stats, equipment changed from the inventory, a pause menu entry (phase 11's pause menu) | Planned |
| 7 | The editor: Party, Enemies, Troops, Spells and Shops as views of forms; encounter regions painted on a scene; a battle tried on its own with Play (a test battle) | Planned |
| 8 | An example and the book: `examples/rpg`, original, played through by its tests under both BIOSes, with battles seeded so they play the same; a tutorial and the book's pages on battles | Planned |

### Phase 20 milestones (planned 2026-12-13): virtual pets

The BIOS keeps a real-time clock, which no other genre here uses. A pet gets hungry, sleeps
and grows over real hours, also while the game isn't running. You touch it to pet, feed and
clean it. It is small, and its state fits the 64-byte save. Done when: someone makes a pet
that needs feeding, sleeps at night and grows over days, and a test runs it across a
changed clock.

**Milestone 0 first**:
- (a) whether the clock keeps counting while the console is off on hardware, or only across
  a reset (the BIOS keeps it across a warm start, `0120-0129`); if not, the pet counts only
  the time it is played, or asks the time at start as the console's own clock setting does.
- (b) the BIOS services `35` and `36` (get the time and the date) from the engine, under the
  console's BIOS, and adding them to the open BIOS, whose clock starts at 1 January 2000.
- (c) how the emulator sets the clock for a test, so a day can pass in a frame.

| # | What | State |
|---|---|---|
| 0 | The clock: (a)-(c) above, written in `docs/engine.md` and `docs/bios.md` | Planned |
| 1 | The clock in the engine: engine values for the hour, minute, day of the week and date; a value for the minutes since the last save (the save keeps the time it was made); the open BIOS's `35` and `36` | Planned |
| 2 | Needs that change with time: variables that fall or rise by so much an hour (hunger, happiness, tiredness), worked out from the time passed as the game starts and each minute while it runs; scripts On a need reaching a value | Planned |
| 3 | Times of day: scripts at an hour (night, morning), and a day and night look (the palette effects phase 6 has) | Planned |
| 4 | The pet template: a pointclick scene with the pet (its moods as animations), touch to pet it, a menu to feed, play and clean, its needs as bars, growing up at so many days | Planned |
| 5 | An example and the book: `examples/pet`, original, run by its tests across days of changed clock; the book's page | Planned |

### Phase 21 milestones (planned 2026-12-13): rhythm games

Notes come down lanes in time with the music, and you tap or press as each reaches its mark.
The sound driver and Timer1 are there. What is missing is the notes' chart, timing a hit
against the music, and the score. Timing comes from Timer1 and the music's own rows, never
from instruction counts. The emulator's timing isn't checked against hardware yet, so the
windows are in ticks, which can be made wider on hardware. Done when: someone charts a song
of their own in the editor and plays it with buttons or the stylus, and a test plays a chart
perfectly and once badly and checks both scores.

| # | What | State |
|---|---|---|
| 0 | Numbers: how many notes on screen (the drawing budget), how a note's time follows the music driver's row (so they never drift apart), the hit windows (perfect, good, miss) in ticks, and whether the lanes are the board scene's (phase 17) or a scene type of their own | Planned |
| 1 | Charts: notes at rows of a song, each in a lane (a button or a touch column) and of a kind (a tap or a hold); the engine moves them down to the mark in time with the driver | Planned |
| 2 | Hits and the score: a press or tap in a lane judged against the nearest note, a combo, a score and a grade at the end; scripts On a miss and On the song's end | Planned |
| 3 | The editor: a chart's lanes beside the piano roll (phase 10), notes placed on the rows, a chart made from one channel's notes to start from, and Preview playing the notes falling | Planned |
| 4 | An example and the book: `examples/rhythm`, with original music, played perfectly and badly by its tests; the book's page | Planned |

### Phase 22 milestones (planned 2026-12-16, done 2026-12-17): the engine's RAM around the BIOS's store

All of extended RAM is battery-backed, and `E000-F3FB` is the BIOS's own store (a chain
from `E000`, `F0 00 00 FF` when empty; the phone book's, it seems), signed `AA AA AA AA` at
`F3FC`. At power-on the BIOS keeps battery RAM only if both are whole, and otherwise
clears all of it, every game's save records too (`docs/assembly.md`, RAM). Commercial carts
write nothing in `E000-F7FF`. The engine (`engine/ram.s`) puts its RAM at `E000` and up,
past `EF00`, so a power cycle after any studio game wipes every save on the console, and
the player's phone book. Found by Ants vs Marbles, which fixed it in its own RAM; Starfall
moved to `F400-F7FF` (its 71 bytes fit), with a test that the store is left whole. Done
when: a studio game leaves the store and its signature whole, under both BIOSes, and a
power cycle under the console's BIOS keeps its save.

| # | What | State |
|---|---|---|
| 0 | Numbers: the engine's RAM by part (actors, the scene's data, printed text, the VM's), what fits `F400-F7FF` (1 KiB) and what needs `E004-F3FB` | Done: 3,985 bytes (globals 250, actors 512 and their other fields 512, threads 336, variables, flags and the rest 841, the scene's data 1,024, printed text 479, the menu 31), so most of it needs `E004-F3FB`. The globals fit `E004-E0FD`, so only they move: everything else stays where it was, and `F0FE-F3FB` and `F400-F7FF` stay free (`docs/engine.md`, RAM) |
| 1 | The layout: the engine's RAM in `E004-F3FB` and `F400-F7FF`, never `E000-E003` or `F3FC-F3FF`; boot writes an empty store and its signature after its clear, so they are whole whatever happens (as Ants vs Marbles' `start`) | Done: `STORE`, `STORE_SIG` in `ram.s`; `layout.rs` checks every block is between them |
| 2 | Data in the store at launch: before boot writes any RAM, a screen says playing erases it, A goes on (the store emptied) and B returns from the entry to the BIOS's menu, with its MMU3 put back (Ants vs Marbles' `store_check`); its text in the engine's font | Done: `store_check` in the text bank (`text.s`), about 250 bytes there |
| 3 | Tests: every example project, under both BIOSes, leaves `E000-F3FF` as the BIOS left it (as Starfall's test); a power cycle under the console's BIOS (gc-core's `set_battery_ram`) keeps a save; the warning's A and B with a store holding an entry | Done: `tests/store.rs`, `save.rs`'s `a_save_lasts_a_power_cycle` (it fails on the old layout); the boot helper's `power_cycle` answers the BIOS's "DATA FOUND" with A |
| 4 | The open BIOS writes an empty, signed store at power-on, as the console's does at a cold boot, so the two start alike | Done: when battery RAM is unsigned; it clears nothing else (`docs/bios.md`; `open_bios.rs`) |

### Phase 23 milestones (planned 2026-12-17, done 2026-12-18): a starter library for new users

A new game starts empty, so someone new must draw a hero, an enemy, a coin and a room before
anything moves, and drawing is where many stop. The kits draw a few sprites in code
(`template.rs`, `pixel_sprite`: the Slime, the Coin, the Heart, the Key), but there is no
place to look through ready-made art and take what you want. This phase ships a **library**
with the studio: animated characters, enemies, objects, collectables and example
backgrounds, all original and drawn for the console's 200x160 screen and four shades, a
**Library** view to browse them and add them to a project, and **props**: library pictures
placed in a scene that the build draws into the scene's background.

Props are the answer to RAM. An actor takes one of 16 slots (32 bytes each at `E100-E2FF`)
and is drawn every frame. A tree, a crate, a table or a sign that never moves needs neither:
drawn into the background picture at build, it costs bytes of ROM in the background's image
banks and nothing at run time. A prop with an animation becomes an animated area (phase 10,
milestone 4), which needs no script but does take an actor slot, as every animated area does
(found in milestone 0; a still frame of it costs nothing). In the
editor a prop stays its own thing: it can be moved, flipped, put in front of or behind
another, swapped for another picture and deleted, and the background's own file is never
changed. Props can add walls (a prop's hitbox as solid cells in the collision grid) so a
tree blocks the player without anyone painting walls by hand.

The library is part of the studio, not of a project. Adding an asset copies its files into
the project (`sprites/`, `backgrounds/`, `stamps/`), so a project never depends on the
studio's version and its copy can be redrawn freely.

**Nothing joins the game by itself.** Importing an asset (from the library, a picture from
another program, or another project) never puts it in the game: it lands on the project's
**shelf**, a carousel of assets the project can see, play and preview but doesn't use. Only
assets **in the game** are built and counted by the budget bar (banks, frames, bytes); the
shelf costs nothing. **Add to game** moves an asset off the shelf, and **Take out of game**
puts it back, keeping its files and any redrawing, so trying a dozen heroes leaves the
budget where it was. The library's assets show on the carousel too, without being copied,
until one is added. An asset a scene, actor, prop or script still uses can't be taken out:
the editor names what uses it, and the build treats a shelved asset that something uses
as a problem, with **Add to game** as its fix. The shelf holds anything a project
holds, each kind with its own carousel: sprites, backgrounds, stamps, music, sound effects,
custom scripts, actors (an actor with its sprite and scripts: an enemy that patrols and
hurts, a shopkeeper who talks), scenes (a room with its background, actors and triggers),
and, after phase 15, assembly routines.

**What an asset needs comes with it.** A script uses variables, other scripts, sprites and
sounds; an actor and a scene use more. Saving one to a library saves what it needs beside it
(its sprites, sounds and the scripts it calls, and its variables by name), and adding it to a
project brings those along: the assets onto the shelf or into the game with it, and each
variable matched to one of the project's by name, made new, or mapped to another in a small
dialog listing them, before anything changes. Taking one out of the game leaves what it
brought until nothing else uses it.

**My library** is the user's own store beside the studio's: a folder outside any project
(in the user's settings folder, with a choice of folder, so it can sit in a synced or shared
place). **Save to My library** on anything in the list above copies it there with
its `asset.json`, and from then on it is on every project's carousel, the same as the
studio's assets. A song written once can then be used in many games, and so can a hero, a
tileset of stamps, a set of sound effects, a background, a talking shopkeeper or a door
script. Adding it to a game copies it in, as with the
studio's library, so a later change in My library never changes a game that's already made;
**Update from My library** brings in the newer copy by choice. Music shows on its carousel
with Play, its length and its cost, and the music editor can audition it before it's added. The library's art is clean-room as
everything else: drawn for this project, never taken from Tiger's carts, and under a licence
that lets people ship it in their games (CC0, decided in milestone 0).

Done when: someone new starts a game from the start screen, picks a hero, an enemy, coins
and a background from the library, paints a path, water and trees into a new background
with the library's stamps, dresses the room with props, and plays it, without
drawing a pixel and without reading any docs; assets on the shelf cost nothing in the
budget until they're added to the game; a scene with twenty props uses no more actor
slots or RAM than the same scene without them, and its build draws them exactly where the
editor showed them.

**Milestone 0 first.**
- (a) The art: who draws it and how (drawn by hand in the editor, or by a person
  commissioned for it), the style (one consistent look across characters, so a hero and an
  enemy from the library sit together), the sizes (16x16 and 16x24 characters, 8x8 and 16x16
  objects), and the animations each kind has (characters: idle, walk in four facings, and
  for a platformer jump, fall, climb and hurt; enemies: walk and hurt; collectables: a spin
  or shine loop). CC0 packs by others may fill gaps if their licence allows it and they are
  credited, but the core set is our own.
- (b) The licence for the library (CC0 recommended, so a game's maker owes nothing), and the
  credits file shipped beside it.
- (c) The format: a `library/` folder in the repository, shipped in the portable zip, each
  asset its studio files (a sprite's PNG and JSON in the editor's own layout, a background's,
  a stamp's) plus a small `asset.json` with a name, kind, tags (platformer, top-down, shmup,
  touch; forest, dungeon, town, space) and a credit. The shelf in the project files: a
  `shelf` list in the project (assets whose files are in the project but not in the game),
  so a project made before this phase has everything in the game and an empty shelf; the
  build and the budget skip what's on it. My library: where it lives, its layout (the
  studio library's, with music, sounds, scripts, actors and scenes added; what a saved
  script, actor or scene lists as needing), how an asset remembers where it came from
  (for **Update from My library**), and names that clash between the two libraries.
- (d) Props in the project files: a scene's `props` list (the library or project picture, its
  frame, x and y, a flip, an order, whether it adds walls), and how the compiler draws them:
  a scene with props gets its own baked copy of its background, built to the build folder,
  and scenes that share a background and the same props share one copy. What a baked copy
  costs in image banks (a one-screen background is one 256x256 block, 8,000 of its bank's
  16 KiB, the rest shared with sprite frames), and that the budget bar shows it.
- (e) How props and the background's shades combine: a prop's transparent pixels, a shade
  map so a prop drawn for a light floor reads on a dark one, and dithering left as drawn.

| # | What | State |
|---|---|---|
| 0 | The art, the licence, the format and props in the compiler: (a)-(e) above, written in `docs/studio.md` and `docs/editor.md` | (a) done (2026-12-17): the art is drawn by Claude as text pixel art in `library/tools/` (`sprites_art.py`, `bg_art.py`), built to PNGs and review sheets (`library/sheet/`) by `build.py`, and approved by a person; one look throughout, three shades in sprites (pen 0 is transparent), 8x8 to 32x32. (b)-(e) done (2026-12-17), in `docs/studio.md` (The library, the shelf and props) and `docs/editor.md`: (b) the library is CC0 (`library/LICENSE`, `library/CREDITS.md`), the rest of the repository MIT; (c) an asset is a folder of its studio files and an `asset.json` (`schemas/asset.schema.json`: id, kind, category, tags, credit, licence, revision, files, needs, variables), and `build.py` now writes the library that way (sprites in the editor's layout with origins, hitboxes, the engine's animation names and timings; stamps in five sets), checked by `the_library_validates` and built and played in the emulator as a game's own; the shelf is `shelf` in project.json, a list of ids the compiler drops first (measured: unused sprites and backgrounds already cost nothing, but music, sounds, samples and custom scripts are always built); My library is `%APPDATA%\gcstudio\library` by default, copies remember `from` (library, asset, revision), clashes are renamed on adding; (d) a scene's `props` (sprite, animation, facing, frame, x, y, flip, walls, shades): still props are baked into a copy of the background per distinct set, blocks deduplicated by their pixels, a one-screen copy one 16 KiB image bank of 110; an animated prop is an animated area and takes an actor slot; (e) pen 0 transparent, `shades` maps pens 1-3 (Lighter, Darker), dithering as drawn |
| 1 | The first library: about 6 characters (a hero for top-down and one for platformers, a few villagers), 8 enemies (a slime, a bat, a walker that patrols, a flyer for shmups, a boss), 12 objects (a chest that opens, a door, a sign, a crate, a barrel, a lever, a switch, a torch, a tree, a rock, a bush, a table) and 8 collectables (a coin, a gem, a heart, a key, a potion, a star, a power-up, an extra life), each animated where it moves, in the editor's layout with its origin and hitbox set. The kits (**+ Coin**, **+ Enemy**, **+ Key**, **+ Heart**, **+ Sword**) use the library's art in place of `pixel_sprite`'s | Art drawn and approved (2026-12-17): 6 characters (a four-way hero, a platformer hero with jump, fall, climb and hurt, an old man, a villager, a child, a guard), 8 enemies (slime, bat, ghost, spider, beetle, snapper, a shmup raider, a 32x32 stone golem), 12 objects and 8 collectables, as PNG strips in `library/sprites/`. Done (2026-12-17): the studio's sprite files (origins, hitboxes, durations) and `asset.json` (milestone 0), a Slash effect for the sword, and the library built into the editor (`gc-editor/build.rs`, `src/library.rs`: `add` copies an asset and what it needs, renaming names, ids and files that are taken). The kits use it: **+ Coin**, **+ Enemy**, **+ Key**, **+ Locked door**, **+ Heart** and **+ Sword** add the library's Coin, Slime, Key, Door, Heart and Slash (a sprite of that name already in the game is reused), and `pixel_sprite` is gone |
| 2 | Example backgrounds: at least 8, each one screen or larger: a grass field, a forest path, a village, a house inside, a dungeon room, a cave for platformers, a castle hall, and a starfield for shmups (scrolling); each with walls already painted in a matching scene template, and stamps from the same set (a tile of path, wall, water) for drawing more | Art drawn and approved (2026-12-17): grass field, forest path, village, house inside, dungeon room, cave, castle hall and a 200x320 starfield in `library/backgrounds/`, and 23 stamps in `library/stamps/`. Done (2026-12-17): a scene template for each in `library/scenes/` (a `gcs-scene` that needs its background, the scene type its own: the cave a platformer, the starfield a shmup) with its walls built from the same map as the art (walls, water, rock and fences solid, planks one-way, ladders; the furniture's footprints solid), checked on `library/sheet/walls.png`. Tested: every template builds with the library's hero, and in the emulator the house's walls and table stop the hero and the cave's hero lands on the rock (`crates/gc-studio/tests/library.rs`); every asset adds to the demo and the game builds (`library::tests`) |
| 3 | The Library view: a sidebar entry and a window of thumbnails by kind (Characters, Enemies, Objects, Collectables, Backgrounds, Stamps), animations playing on hover, filters by tag and a search; an asset opened large, with each animation played and its size and cost (frames, bytes, and what the budget bar would read with it in the game); **Put on the shelf** (copied, renamed if the name is taken, costing nothing), **Add to game** (an undo step) and **Add and place** (into the open scene, as an actor or a prop, which adds it to the game) | Done (2026-12-17), but for the shelf: the Library view (`src/library_ui.rs`) under Variables in the sidebar, in the View menu and Go to anything, with Effects and Scene templates among the headings; a card walks while pointed at; an asset opened beside the cards plays every animation in each facing and gives its size, frames and the bytes it costs once used (nothing before; the game's image banks beside it), a scene template shown with its walls. **Add to game** is one undo step (a scene template opens once added); **Add and place** puts a sprite in the scene last open as an actor, chosen (as a prop with milestone 5). **Put on the shelf** comes with the shelf (3a). Tested in the window (`crates/gc-editor/tests/library.rs`) |
| 3a | The shelf: the `shelf` list in the project; the build and the budget bar skip shelved assets; importing (the library, pictures from other programs, another project's assets) lands on the shelf; **Add to game** and **Take out of game** (an undo step each, the files and redrawing kept), refused with the users named while something uses the asset; a shelved asset in use is a problem whose fix adds it; under Sprites, Backgrounds, Stamps, Music and Sounds, the carousel: a strip of thumbnails (for music and sounds, a name, a length and Play) above the list, the shelf's assets and the libraries', playing on hover, dragged into the list or clicked to add, and dragged back out to take out | Done (2026-12-18), but for another project's assets (no import from another project yet): `shelf` in project.json (`schemas/project.schema.json`); the build drops shelved files before checking them, and a reference to one says `"sp_x" is on the shelf` (`crates/gc-studio/tests/shelf.rs`); the editor's `src/shelf.rs` (Add to game brings the shelved assets it names; Take out of game refused naming the users, as "Room: Old man"); an edit that names a shelved asset (an actor given its sprite, a song played) takes it off the shelf in the same undo step; the problem's fix, **Add Old man to game**; **Put on the shelf** in the Library view; the carousel above Music, Sounds, Sprites and Backgrounds (`src/carousel.rs`: the shelf's cards, then the library's; a song's name, length and Play; walking on hover; click or drag into the list to add, a row dragged onto the strip or **Take out of game** in its menu to shelve). Shelved scenes and scripts stay in their lists, marked. Imported pictures (PNG, JPEG, Aseprite, pasted or dropped) land on the shelf, their card chosen while their view is open. Stamps are never shelved: the library's are on the Stamp list under their sets, copied into the game's stamps when chosen. Tested in the window (`crates/gc-editor/tests/shelf.rs`, `tests/import.rs`) |
| 3b | My library: **Save to My library** on sprites, backgrounds, stamps, songs and sound effects; its folder chosen in the editor's settings; its assets on every project's carousels and in the Library view under their own heading; **Update from My library** for an asset that has a newer copy there; music auditioned from the carousel and the music editor before it's added | Done (2026-12-18), but for auditioning in the music editor and backgrounds with areas (refused for now): `src/mylib.rs` saves a sprite, background, song or sound effect (with its picture, source or sample) to `<folder>/<kind>/<name>/` with an `asset.json`, and a selection made a stamp to the `stamps/my_stamps` set (**Save to My library** in the stamp options); saving a copy from My library again replaces its asset there one revision on; the folder is `%APPDATA%\gcstudio\library` unless **Choose folder...** in the Library view picks another (kept in the settings, `library`); My library's assets come first on the carousels ("Old man, in My library") and under their own heading in the Library view, and its stamps are on the Stamp list (My library · My stamps); a song's or sound's card and its Library view detail play it before it's added (a preview of a scratch project, nothing added), the detail giving its length; a copy remembers `from` (an optional property in the sprite, background, music and scene schemas, `$defs.from`), an older one is marked in the sidebar and **Update from My library** (or from the library) replaces it keeping its id, name and paths, one undo step; `asset.json`'s credit and licence are optional, required of the studio's own by `the_library_validates`; tests in `src/mylib.rs` and `tests/my_library.rs` |
| 3c | Scripts, actors and scenes in the libraries: **Save to My library** on a custom script, an actor and a scene, with what each needs saved beside it; adding one brings its needs (onto the shelf or into the game with it) and opens the variables dialog (match by name, make new, or map to another), one undo step for the whole; carousels for Scripts, Actors and Scenes (a scene's thumbnail its background with its actors); the studio library gains a few (an enemy that patrols, a door that opens with a key, a shopkeeper) | Done (2026-12-18): **Save to My library** in a script's and a scene's menu and an actor's inspector, saving what it uses beside it (a need from My library unchanged is used as it is) and its game variables, flags and constants by name with the ids its files use (`asset.json`'s `variables`); an actor naming another of its scene's things is refused. An actor is a `gcs-actor` file (`schemas/actor.schema.json`), placed in a scene rather than added. Adding one opens the variables dialog (Use one of the game's, or Make new; by name by default), brings its needs once each (reusing the game's copy), swaps every id at once, keeps the ids it defines where free, and is one undo step; a door to a missing scene is said. The sidebar's Scenes, Actors and Scripts strips and the Library view's Actors heading; `library/actors/`: Key, Locked door, Slime that patrols, Shopkeeper. Tests in `src/library.rs`, `src/mylib.rs` and `tests/my_library.rs` (the dialog, a scene and an actor saved and brought back, the Library view placing an actor) |
| 4 | Starting from the library: New game offers starters (Top-down, Platformer, Shmup, Point-and-click) that bring a hero, an enemy, a collectable and a background from the library into the game, with the rest of their kind on the shelf, with the player's sprite set in Game settings; New sprite and New background gain **From the library...** | Done (2026-12-18): every kind's + (New scene, script, music, sound, sprite, background) shows the shelf's and the libraries' of that kind under its form, one clicked added and opened (so New sprite and New background have the library without a button of their own); the Actors heading's + places a library actor (`docs/editor.md`, A kind's +). With that, the sidebar's strips of cards (milestones 3a-3c) were taken out: shelved things are listed with the rest, marked, with Add to game in their menu. New game's starters (`src/starter.rs`): One room (as before, the first), Top-down (the grass field, the hero, a sword, a slime, a coin), Platformer (the cave, the platformer hero and its jump settings, a slime to stomp, a coin), Shmup (the starfield, a ship firing lasers, a zigzagging raider, a coin, its printing in light ink) and Point-and-click (the house as a point-and-click scene, a villager and a key with touch regions; the hero kept as the player's sprite, which the format needs); the rest of the library's characters, enemies, collectables and scene templates with the kind's tag go on the shelf. A ship and its laser were drawn for the Shmup starter, and approved (2026-12-18). Tests: `starter.rs`'s own, `tests/starters.rs` (each played in the emulator) and `tests/library.rs` (the dialog) |
| 5 | Props in the scene editor: a **Props** tool (key R) and a props layer; library and project pictures dragged from the Library view or the sidebar onto the canvas; move, flip, order (in front, behind), snap to 8 pixels, duplicate, delete, each an undo step; the props drawn on the canvas as the console will show them, the background's file untouched; **Adds walls** to put a prop's hitbox in the collision grid; a prop with an animation shown playing and counted as an animated area | Done (2026-12-18): the Props tool (R) with a picker beside the canvas in place of dragging from the Library view (which takes the canvas's place): the game's sprites, then the library's, any of them placed by clicking, a library picture added to the game in the same undo step; the sidebar's sprites dragged onto the canvas too. Snap to 8 pixels (Alt drags freely), Order (To back, Back, Forward, To front), Ctrl+D, Delete, Flip, Adds walls (the cells crossed in red), Still or Animated, the frame, and Shades; still props drawn into the background with the compiler's own `gc_studio::props::draw` (`src/props.rs`, tested against the build's baked picture), animated ones playing; the scene's inspector gives what the props cost. A scene's or template's copy renames its props. `src/props.rs`'s tests; `tests/props.rs` in the window |
| 5a | Stamps from the library: with the Stamp tool (T) on, a palette beside the canvas of every stamp to hand, by set (the project's own, then the studio library's sets by theme, then My library's), with a search; a stamp picked from the library paints at once, and the first stroke copies it into `stamps/` in the same undo step (the rest of its set onto the shelf), so nothing has to be added first. The library's objects (tree, bush, rock, sign, crate, barrel) are stamps too, a frame of the sprite painted into the picture (a stamp is painted in for good; a prop stays movable, milestone 5; both cost nothing at run time). More stamp art for each theme, drawn and approved like the rest: trees and bushes in sizes, rocks, platformer blocks and ground (top, fill, ends, one-way platforms, ladders, bridges), houses (wall, roof, door, window), and paths, water, ground and cave edges with their corners. A **pattern brush** (added 2026-12-18): a ground pattern (any stamp: grass, a path, water, a floor) painted with a brush, of the pencil's sizes and larger ones of 8 and 16 pixels, the pattern tiled from the picture's top-left wherever the brush goes, so every stroke lines up with what's there and the ground stays seamless with no hand-matching; a stamp with variants gives a variant a tile, the same tile always the same one, so overlapping strokes agree; its patterns are the stamp palette's, the library's ground stamps first. Paths and water made easy: a set can name **terrains** in its `asset.json` (the middle, the edges and the corners), and a terrain brush paints on the 8- or 16-pixel grid and picks the edge and corner pieces from the cells around, redrawing its neighbours as it goes; a stamp with variants (grass, flowers, stones) paints one of them at random, so a field doesn't look tiled. Snap to the grid, flip, and walls: a stamp can say which of its cells are solid or one-way (a block, a tree's trunk, a platform), and stamping in a scene's background offers to paint those walls into the scene's collision grid too, one undo step | Done (2026-12-18): the palette (`src/stamps.rs`, `paint_ui::stamp_palette`) beside the picture with Stamp or Pattern fill on: the game's stamps, the studio library's sets, **Library · Objects** (each library object sprite with one frame: tree, bush, rock, sign, crate, barrel, table) and My library's, with a search; a library's stamp paints at once and the first stroke brings it into `stamps/` in the same undo step (only the stamp: stamps are never shelved, `docs/studio.md`, so the rest of its set stays in the palette); a stamp's see-through pixels (its PNG's alpha) leave the picture as it was; Snap (off, 8 or 16 pixels) and Flip. `src/stamps.rs`'s tests, `tests/stamps.rs` in the window. Walls on stamps, done (2026-12-18): `walls` rows over a stamp's 8-pixel cells (`#`, `-`, `H`), in a set's `asset.json` (`stamps`) and beside a game's stamp (`stamps/<name>.json`, `gcs-stamp`, `schemas/stamp.schema.json`), brought, renamed, deleted and saved to My library with it; an object's from its hitbox; the library's walls, rocks, bricks, fences and water solid, the plank one-way and the ladder a ladder (the five sets at revision 2); stamping with a scene's walls shown paints them into its collision in the same undo step (**Paint its walls into**), the cell each stamp cell's middle lands in; **Stamp walls** shows them, a click changing a game stamp's cell (one-way and ladder offered when the game has a platformer). The Rock object becomes `stamps/rock_object.png`, apart from the Cave's rock. Variants, done (2026-12-18): pictures of one size side by side in a stamp's PNG and `variants` beside it (or in its set's `asset.json`), one painted a stamp chosen by a hash of its place (the ghost shows it; a pattern fill one a tile), **Variant** to paint one only, **Add as a variant** from a selection its size and **Remove this variant** for the game's stamps, a ×N badge on its card; `src/stamps.rs`'s tests and `tests/stamps.rs`. The library's variants drawn and approved (2026-12-18): grass, tall grass, flowers and the path's stones three each, the cave's back two (Outdoors and Cave at revision 3). The pattern brush, done (2026-12-18): **Pattern brush** (P again after Pattern fill), sizes 1, 2, 3, 8 and 16, each pixel the pattern's for its place (`stamps::pattern_at`, `pattern_dab`, `pattern_line`), the same as a pattern fill there, variants and all; a library pattern brought in with the stroke; `src/stamps.rs`'s tests and `tests/stamps.rs` in the window. Terrains, done (2026-12-18): a stamp marked `terrain` whose picture is a sheet of 5 by 3 cells (a 3x3 block and the inner corners round a hole), with an optional `ground` (`schemas/stamp.schema.json`, a set's `asset.json`); the **Terrain brush** (T again) paints whole cells, each drawn as four quarters fitted to the cells beside them, so any shape works and the order of strokes doesn't matter, and erases to the ground; which cells are terrain is read back from the picture (`stamps::is_terrain`), so nothing more is kept; a game's 5x3 stamp has a **Terrain** switch and a **Ground**; `src/stamps.rs`'s tests and `tests/stamps.rs` in the window. The library's terrains drawn and approved (2026-12-18): a dirt path and a pond on grass (Outdoors), a rock face on the cave back (Cave), both sets at revision 4, made from a shape in `library/tools/bg_art.py` (`terrain_sheet`) so their pieces line up. A terrain's walls, done (2026-12-18): a terrain's `walls` one cell, the wall each cell painted gives the scene shown and erasing opens (`stamps::terrain_marks`), the pond and rock face solid (both sets at revision 5), **Solid** for a game's terrain; the pattern tools' palette puts the grounds first (`stamps::is_ground`). The new stamp art drawn and approved (2026-12-18): a small and a big tree, a small bush, a boulder and pebbles (Outdoors, revision 6); **Houses** (roof, eaves, house wall, door, window) and **Platformer** (grass top and its ends, dirt and its edges, a one-way ledge and its ends, a one-way rope bridge), new sets; the trees and the platformer's pieces see-through round their edges (`PICTURES` in `library/tools/bg_art.py`), each with its walls |
| 6 | Props in the build: the compiler draws each scene's props into a baked copy of its background (shared between scenes with the same background and props), animated props become the scene's animated areas, walls from props merge into the grid; the budget bar's banks count the baked copies; a problem when a prop is off the scene or an animated prop passes the area slots | Done (2026-12-18): `crates/gc-studio/src/props.rs` reads a scene's `props` (`schemas/scene.schema.json`) and holds the drawing (`draw`, flipped and shaded) and the walls (`wall_cells`) for the editor to share; a still prop (one frame, or `frame` given) is drawn into a copy of its scene's background, an animated one becomes one of the scene's animated areas (flip, facing and shades refused for it). Identical 256x256 blocks are now stored once, so scenes with the same background and props share one copy, and a background only scenes with props use costs nothing more; one also used without them costs one more bank, counted by the budget bar's image banks. Walls from props are merged into the scene's grid; a prop off the scene, a missing sprite, animation, facing or frame, and animated props past the slots are errors. `Build::baked` has the baked pictures, and `gcs studio build` writes them to `build/baked/<scene>.png`. Tests: `props.rs`'s own and `crates/gc-studio/tests/props.rs` (both BIOSes: the screen against the baked picture pixel for pixel, a prop's walls stopping the player, an animated prop playing, the banks and slots, the errors) |
| 7 | Turning one into the other: **Make it a prop** on an actor that has no scripts and doesn't move, and **Make it an actor** on a prop (to give it a script), keeping its place; a hint on an actor that could be a prop, saying the slot it would free | Done (2026-12-18): **Make it an actor** beside a prop's Duplicate and **Make it a prop** at the top of an actor's inspector, each one undo step, the new one selected (`props::from_actor`, `to_actor`). An actor can be a prop when it has no scripts or variables, stays put, is shown, isn't stompable, in a collision group or flashing, and no script names it (`events::uses`); an animated one only when it faces the way an animated area does, unmirrored, in its own shades. Its direction becomes the facing set the engine would show (left without frames of its own: `side` flipped), its palette shades, solid walls; back again, the reverse, with what an actor can't keep (a held frame, a mirror) said on the button. A still one says it would free a slot. `src/props.rs`'s tests; `tests/make_prop.rs` builds a scene's actors and the props made of them and compares the screens pixel for pixel in the emulator; `tests/props.rs` in the window |
| 8 | Tests and the book: the library's every asset loads, matches its `asset.json`, has only the four shades and fits its kind's sizes (a test over `library/`); a scene with props builds to the same screen pixels in the emulator as the editor's canvas (`crates/gc-studio/tests/props.rs`, both BIOSes), uses no more actors or RAM than without them, and walks into a prop's walls; a shelved asset changes neither the cart nor the budget, Take out and Add to game round-trip the files and an edited copy, and taking out something in use is refused (unit tests in gc-studio); a song saved to My library from one project is added to a second and plays the same in both, and a scene with an actor and a script carried the same way, its variables mapped, plays the same too (`tests/library.rs`); the Library view, the shelf's carousel, the Props tool and the stamp palette driven in the window (`tests/library.rs`: a library stamp painted and copied in one undo step, a path drawn with the terrain brush getting its corners, a stamp's walls in the scene's grid); the zip carries `library/` and its credits; a tutorial, "A game from the library", played by `tests/tutorials.rs`, the book's pages on the library and props, and the first-time tester making a game from the library alone | Done (2026-12-18): the library's pictures (`library.rs`, `every_picture_has_the_four_shades_and_fits_its_kind`); props on the screen as baked, walls, cost (`crates/gc-studio/tests/props.rs`); the shelf's cost and round trip (`tests/shelf.rs`, `shelf.rs`); a song and a carried scene playing the same in a second game (`mylib.rs`, in the emulator); the Library view, the New dialog's library cards (the shelf's carousel), Props and the stamp palette in the window (`tests/library.rs`, `tests/stamps.rs`); the zip's `licences/library-*` (xtask); the tutorial `site/src/tutorials/from-the-library.md`, played by `tests/tutorials.rs` (`tutorial_4_a_game_from_the_library`), and the book's page `guide/library.md`. The first-time tester's run (2026-12-18) made a two-room game from the library alone, with a door, a talking character, props, stamps and a terrain, and played it. Its bugs are fixed: adding what the shelf already has takes the shelf's copy off it, not a second copy (`library.rs`, `adding_what_the_shelf_has_takes_it_off_the_shelf`); a placed actor or sprite stands on free floor with room in front to talk to it (`model::free_spot`, `a_placed_actor_stands_where_it_can_be_talked_to`); choosing Props with an actor selected shows the pictures at once (`tests/props.rs`). The rest is milestone 9 |
| 9 | The tester's other snags (2026-12-18): one place to put a character in a scene (the Actors list's **+**, the scene's **+ Add to the scene** kits and the Library view's characters show different things: one picker for the kits and the library's actors and characters, with full names and what each does, "talks", "sells a potion for 5 coins"); the shelf shown beyond a tooltip (a shelf badge in the World view and a line in a shelved scene's inspector; a note when a door or an edit brings something off the shelf); the Library view's stamps saying where they're used (the Stamp tool in a background) and their Add to game showing what it did; the canvas not jumping under the pointer (the Props warning line, the terrain brush's second row, the Stamp tool's zoom change); the terrain brush's options without the stamp's name, Save and Delete; the library's stamp names in one case, with no double spaces; the status bar saying "T again" for the terrain brush and its hints not cut off; the Actors list saying what it lists; House inside's arrival clear of its cabinet | Done (2026-12-18): Place an actor as the one picker (ready-made kits, the library's actors with an `about` line, its characters; `tests/library.rs`); shelved scenes dimmed and marked in the World view, a line with Add to game in their inspector, and a notice of what an edit brought off the shelf (`History::unshelved`; `tests/shelf.rs`, `tests/tutorials.rs`); a stamp set's card saying where it's used instead of Add to game; the scene's problems over the canvas, the picture fitted beside the stamp palette's room for every tool and the bar's rows one height (`tests/props.rs`, `tests/stamps.rs`); a terrain's name, Save and Delete in a menu; stamps named alike in the game and the library (`stamps::name_of`); "T again" in the second tool's hint and the status bar keeping whole sentences that fit; the Actors heading listing the scene open's actors; an arrival at an opening in another wall when the facing one has none (House inside's doorway) |

It doesn't depend on phases 15-21 and helps every one of them, so it can go first among the
planned phases. Phase 16's objects, phase 17's towers and enemies, phase 19's battle sprites
and phase 20's pet can each start from the library and add to it.

After the phase (2026-12-19): six more terrains in the library (a cobbled path, a hedge and a
ploughed field outdoors, a pit in the dungeon, a rug indoors and a carpet runner in the
castle), and **New terrain...** beside the terrain brush, which makes a game's own terrain
from a pattern and one of the library's edge looks, so a user's terrain lines up as the
library's do without drawing its sheet by hand (`docs/editor.md`; `stamps::make_terrain`,
tested against the library's own sheets).

### Phase 24 milestones (planned 2026-12-17): particle effects

A hit with nothing flying off it, a coin taken without a sparkle, a torch without smoke: a
game feels flat without particles, and today the only way to make them is to spend actors
(16 slots, 32 bytes each and a whole script's worth of logic per piece) or, after phase 15,
to write the routine in assembly. This phase puts particles in the engine and the editor.

The hardware decides the shape of it. There are no sprites, so every particle is a DMA blit
onto the back page and every place it was must be restored from the background two frames
later, as for actors; VRAM can't be read back, and four pixels share a byte, so the CPU
can't plot a lone pixel without the blitter. A particle is therefore a small picture (1x1 to
8x8, from a particle sheet in ROM) blitted with transparency, and its cost is a blit to draw
it and a blit to restore it. The pool's size is set by RAM (the 766 unused bytes at
`F0FE-F3FB`, after phase 15 takes what it needs) and by the DMA budget per frame, which
waits on the calibration ROM's hardware numbers, so the limits are settings the engine reads
and the editor shows, not constants built into everything.

**What a particle effect is.** A project file (`particles/<name>.json`) giving the shapes (a
particle sheet's frames, or a shade and a size), how many and how often (a burst of N, or a
rate per second for an emitter, with a total or for ever), where from (a point, a box, a
line across the top of the screen for rain), the direction and its spread, the speed and its
range, gravity and drag, the life in ticks and its range, what happens over the life
(frames played in order, so a spark shrinks or a puff of smoke thins through the shades), and
whether particles stop at walls, bounce or pass through. Everything moves in ticks from
vblank, never instruction counts, and the randomness comes from the engine's own generator,
seeded, so a test and the editor's preview can follow the console exactly.

**How a game uses one.** A **Particles burst** event (an effect at an actor, at a point or at
the touch), **Start emitter** and **Stop emitter** (an emitter that follows an actor, so a
torch smokes and a rocket leaves a trail), and a scene's **weather** (an emitter over the
whole scene, running from its start). A scene's actors and kits gain the obvious ones: **+
Coin**'s sparkle, **+ Enemy**'s puff when it's beaten, the platformer's dust when landing.
Particles are drawn above the actors by default, or behind them by the effect's choice; they
freeze while the game is paused or the text box is open, unless the effect says otherwise;
and they never hit anything, which is what keeps them cheap (a shot that hurts stays an
actor, a projectile).

Done when: someone new adds a sparkle to a coin, smoke to a torch and snow to a scene from
the presets, changes how they look in the Particles editor while watching its preview, and
plays it, without reading any docs; the emulator draws a burst frame for frame as the
editor's preview showed it, and when the last particle dies the screen is the background and
actors again, pixel for pixel; a scene at its effects' worst stays within the frame in the
emulator's DMA model, and the budget bar said so before Play.

**Milestone 0 first.**
- (a) The pool: how many particles, their record (an x and a y with fractions, a speed in
  each, a life, a frame, the effect, and the rectangle last drawn on each page, about 14
  bytes), where it lives in RAM and what's left to phase 15's user RAM; what happens when
  it's full (a new particle is dropped, or replaces the oldest; an effect's choice).
- (b) The drawing: particles' place in the frame (after the actors' restore, before or after
  their draw), restoring them with the actors' dirty rectangles or as their own, merging
  rectangles that touch, and what a blit's fixed cost means for many 1x1 particles against
  a few 4x4 ones (the calibration ROM's numbers, or the emulator's model until then).
- (c) The code's place: which bank the particle code goes in (the engine and scripts fill
  `$20`-`$21`; the motion bank or a bank of its own), and the VM opcodes (PBURST, PEMIT,
  PSTOP) and engine values (particles alive) it adds.
- (d) The random generator: the engine's, seeded per scene so a replay and a test match, and
  the editor's preview running the same steps in Rust (the engine's arithmetic, 8.8 fixed
  point, so the preview can't drift).
- (e) The project files: `particles/` and its schema, the events and the scene's `weather`,
  and particle effects in the libraries (phase 23): presets in the studio's library, the
  shelf and **Save to My library** working for them like any other asset.

| # | What | State |
|---|---|---|
| 0 | The pool, the drawing, the code's place, the random generator and the files: (a)-(e) above, written in `docs/engine.md` and `docs/studio.md` | Planned |
| 1 | Bursts in the engine: the pool, moving, gravity and drag, life and frames over life, drawing and restoring on both pages, cut at the screen's edges and the scene's, and right while the camera scrolls; PBURST from a script at a point or an actor | Planned |
| 2 | Emitters and weather: PEMIT and PSTOP, an emitter following an actor (and stopping when it's removed), a rate in ticks, a total or for ever; a scene's weather started with the scene and spread across the camera's view; walls (stop, bounce, pass) from the collision grid | Planned |
| 3 | The compiler: `particles/` files and their errors, the events (**Particles burst**, **Start emitter**, **Stop emitter**) and the scene's **Weather**; the build's summary and the budget bar count the pool, the emitters a scene can have at once and their blits a frame at the worst, with a problem when a scene's effects can pass the pool or the frame | Planned |
| 4 | The Particles editor: a view per effect with a property for each setting (grouped: shape, how many, where from, motion, life), the particle sheet drawn in the pixel editor, and a live preview on the console's screen at its size and shades, over a background picked from the project, with Burst again, emitters running, and the pool's use and the frame's blits shown as it plays; changes seen at once | Planned |
| 5 | Presets and kits: a spark, a hit, an explosion, dust, smoke, fire, a sparkle, a splash, confetti, rain, snow and falling leaves, in the studio's library with thumbnails that play; **+ Coin**, **+ Enemy** and the platformer's landing use them; particle effects on the shelf and in My library like other assets | Planned |
| 6 | Tests and the book: a burst in the emulator matches the editor's preview frame for frame, and the screen is the background and actors again after it (`crates/gc-studio/tests/particles.rs`, both BIOSes); an emitter on an actor that walks and is removed, weather while the camera scrolls, the pool full, particles frozen while paused and through a scene change; the frame budget at an effect's worst in the emulator's DMA model; the Particles editor driven in the window (`tests/particles.rs` in gc-editor); a tutorial, "Sparks and smoke", played by `tests/tutorials.rs`, and the book's page on particles | Planned |

It needs phase 23's libraries only for milestone 5's presets, and phase 15's user RAM only
for how much of the spare RAM the pool may take, so it can start with either. The phase 15
example that writes a particle routine in assembly stays: it shows how a game would do its
own.

### Phase 25 milestones (planned 2026-12-17): a VS Code extension

Phase 15 brings assembly into `gcstudio`, but many people who write assembly will keep
their own editor, and most of them use VS Code: the Ants vs Marbles port is written there
today, with build tasks of its own and no help from the tools beyond their error messages.
This phase gives them the studio's help where they already work: highlighting, problems as
they type, labels they can follow, and a debugger that runs the cart in COMplete and stops on
a line of their source.

The extension itself stays thin. VS Code wants it in TypeScript, so that part only
registers the language, the grammar, the tasks and the debugger, and starts two programs
that `gcs` already ships: `gcs lsp`, a language server, and `gcs dap`, a debug adapter. All
the work is in Rust, in the same code `gcs asm` and the editor's code view use, so VS Code,
`gcstudio` and the command line never disagree about what a line means. Nothing in it is
Tiger's: the highlighting for `--tiger` sources comes from our own parser's rules.

**Plugging into COMplete.** The emulator already has what a debugger needs: `gc-core` has
address breakpoints, a single step, write watches, memory reads with no side effects and a
disassembler, and `gc-desktop` has a debugger panel built on them. There are two ways to
reach it from VS Code, and milestone 0 settles which comes first:
- *Launch*: `gcs dap` links `gc-core` and `gc-host` (already this repo's dependencies, as
  the editor's Play does) and runs the cart itself, showing the screen in a VS Code panel
  with the pad, the buttons and the stylus on it, or in a small window of its own. Nothing
  changes in the emulator repo.
- *Attach*: COMplete's desktop app gains a debug port (DAP itself, or a small protocol
  `gcs dap` speaks to), so VS Code drives the full emulator with its own panels, sound,
  link play and save states. This is work in the emulator repo, and other tools could use
  the port too.

Either way the hardware leaves one problem: a breakpoint in `gc-core` is a 16-bit address,
but code in a cart bank is at the same CPU address in every bank mapped there. A source line
is a bank and an address (`BB:AAAA`, from phase 15's line table), so a hit must check the
MMU register and run on when the wrong bank is in, or COMplete takes bank-aware breakpoints.

Done when: someone opens `examples/asm/starfall` in VS Code with the extension installed and
sees it highlighted; a mistake is underlined as they type, with the same message `gcs asm`
gives; they follow a label to where it's defined and see an instruction's bytes and cycles
on hover; F5 builds the cart and plays it in COMplete; it stops at a breakpoint on a line of
`starfall.s` in any bank, steps over a call and out of a routine, and shows the registers,
the stack, a label's value and the bytes in memory; and the same works in the Ants vs
Marbles port with no setup of its own beyond the extension.

**Milestone 0 first.**
- (a) Launch or attach (above): what each costs in this repo and the emulator's, how the
  screen, sound and input reach the person in each, and which comes first.
- (b) Bank-aware breakpoints: checked in `gcs dap` on each hit, or in `gc-core`; what the
  check costs while running at full speed.
- (c) Stepping on SM8521: step over a CALL or CALS (run until the return address with the
  stack back where it was), step out (until the routine's RET or IRET), and what a step
  does across an interrupt, a far call through the MMU and a BIOS system call.
- (d) The shared core: the analysis the language server and the editor's code view both
  need (symbols, references, hover, problems, from `gc-asm` without assembling the whole
  cart on each key), and the debugging the debug adapter and the editor's breakpoints both
  need, and which crate each lives in so neither is written twice.
- (e) The libraries: an LSP and DAP crate or our own JSON-RPC over stdio (a small amount of
  code, and `gc-asm` keeps no runtime dependencies either way), and how the extension finds
  `gcs` (the portable zip's, one on the PATH, or a setting).
- (f) Shipping: a `.vsix` in the portable zip from `xtask dist`, and whether to publish it
  on the VS Code Marketplace and Open VSX (the user's call).
- (g) Where it lives (decided 2026-12-17): in this repo, under `editors/vscode/`, not a
  project of its own. The work is in `gcs lsp` and `gcs dap`, which must share `gc-asm` and
  the editor's debugging code; the extension and `gcs` change together, so one commit tests
  both and the zip ships them at matching versions (rust-analyzer keeps its extension in
  its own repo for the same reasons). Node and npm stay inside that folder, `node_modules`
  gitignored, and only the extension's build needs them. The debug port for attaching
  belongs in the emulator repo either way. Split it out only if the extension grows a lot of
  TypeScript of its own, or the debugger becomes a general COMplete debugger for any cart.

| # | What | State |
|---|---|---|
| 0 | Launch or attach, bank-aware breakpoints, stepping, the shared core, the libraries and shipping: (a)-(f) above ((g) is settled), written in a new `docs/vscode.md` | Planned |
| 1 | The extension's first cut, needing nothing new from `gcs`: the language (`.s`, and `.inc` sources), a TextMate grammar for gc-asm's syntax and Tiger's (instructions, registers, directives, labels, numbers in every base, comments, strings), bracket and comment settings, snippets for the BIOS launch and a vblank loop, a build task on Ctrl+Shift+B with a problem matcher for `gcs asm`'s errors, and Run, which starts `gc-cli` with the built cart | Planned |
| 2 | `gcs lsp`: problems as you type, at their file and line (phase 15, milestone 1); go to a label's definition across `.include`s and find where it's used; hover for an instruction's bytes, cycles and flags from gc-asm's tables, and a label's bank and address; the outline of labels and sections; completion of instructions, registers, directives and labels; rename a label | Planned |
| 3 | `gcs dap`, launch: F5 builds and plays the cart in COMplete with its screen and input; breakpoints on lines, bank-aware; continue, pause, step in, over and out; the registers, the flags and the stack; labels from the `.sym` as variables; the memory view and the disassembly view from `gc-core`'s disassembler; write watches as data breakpoints; the BIOS (dumps or open) picked as Play picks it | Planned |
| 4 | Attach, if milestone 0 puts it here: the debug port in COMplete's desktop app (in the emulator repo, released with a tag this repo pins), and `gcs dap` attaching to it; the same breakpoints, steps and views as milestone 3 | Planned |
| 5 | Studio games in VS Code: a studio project's own routines (phase 15, milestone 3) highlighted, checked and debugged like an assembly project's, the engine's public labels in completion and hover, and `gcs studio build` as the build task | Planned |
| 6 | Tests and the book: `gcs lsp` and `gcs dap` driven over stdio from Rust tests (a problem at its line, go to definition, hover, a Starfall breakpoint hit in a far bank and not in the same address in another, a step over a call, a label's value), the grammar checked against Starfall, the engine and the open BIOS, and the extension packed and loaded by a smoke test; the book's page on VS Code, and the assembly guide's build and run section pointing to it | Planned |

Milestone 1 can start at any time. Milestone 2 needs phase 15's line table and problems at a
file and line (milestone 1) and shares the code view's analysis (milestone 2); milestones 3
and 4 share the editor's breakpoints and stepping (phase 15, milestone 4), so the editor
and VS Code are built on the same core and stay in step.

### Phase 26 milestones (planned 2026-12-17): link play and online play

The Game.com's only way out is its link port: the SM8521's UART and two handshake lines
each way. The console used it in two ways: the Compete.com cable joined two consoles for
two-player games (Mortal Kombat Trilogy, Fighters MegaMix, Jeopardy!), and the Game.com
Internet cart dialled out through a Hayes modem on the same port. Studio games use neither
today. This phase lets them do both: **link play**, two people with a console each playing
the same game together, and **online play**, a game that talks to a server on the internet.

COMplete already has the hard half on its side (its `docs/link-play-research.md` and
`docs/online-plan.md`): the UART, the handshake lines, timer 0's baud and overruns are
modelled; two consoles can be joined by a cable in one window (`gc-cli link`, Link play >
Play both here) or over the network, in real time or in lockstep (`gc_host::link::net`); the
modem and a mock dial-up service drive the Internet cart; and its online plan already names
studio games as the first users, with the studio's part (an engine UART driver, echoes,
chat, the editor's settings and a server) in its section 7. This phase is that section,
plus link play, which the online plan leaves out.

**The pipe.** At the BIOS's fastest rate, about 22 kbaud, the port carries about 2,200 bytes
a second each way, 37 a frame. That is plenty for two consoles side by side, and it shapes
what online can be:
- *Link play* sends each console's pad and stylus every frame (2-4 bytes) and both run the
  same game in **lockstep**: the engine is made deterministic from inputs (a random seed
  agreed at the handshake, no reads of the clock in game logic), so the two consoles never
  disagree about the world and nothing else is sent. Player 2 is an actor driven by the far
  pad. Over the network COMplete's own lockstep carries the cable, so two emulators on two
  machines play a studio game exactly as two consoles on a cable would.
- *Online play* is a thin client: the console never speaks TCP or TLS. A **gateway** at the
  other end of the port (COMplete's `OnlineGateway`, or an ESP32 adapter on a real console)
  holds the internet connection and passes small, checked messages through. The server
  decides; the console only says what the player intends. What fits a few updates a second:
  high-score tables, **echoes** (other players drawn as ghosts in the same room, live or
  recorded), **chat** (phrases first, free text later), turn-based games against someone
  far away (chess, a card game, a quiz), and slow shared worlds. Fast action online is out.
- *The original modem*: the dial-up services it called are long gone, and a homebrew game
  could only use it with something answering a phone line. COMplete's modem stays for the
  Internet cart; studio games go online through the gateway. Milestone 0 says whether a game
  should also be able to dial through the modem to a bridge, or leave it.

**What the person making a game sees.** A game says in its settings whether it has link
play, online play or both. Events: **Wait for player 2** (with the search and lost-connection
screens drawn like a card), **Is player 2 here**, **Send** and **On received** (a value or a
few bytes, for games that want their own messages), **Connect**, **Submit score** and
**Show scores**, **Say** (a phrase). A scene sets how many echoes it shows. Play gains
**Play two** (two consoles on a cable in the editor, COMplete's pair) and **Play online**
(the gateway with a local, offline server: bots, recorded echoes and scripted chat), so
everything is tried without an internet connection or a second person.

Done when: someone makes a two-player game (a top-down game where two heroes share a room,
and a turn-based one) with the events above and plays it with Play two; the same cart plays
on two COMplete windows on two machines over the network; a game with a score table and
echoes plays online against the local server in Play, and against a hosted server from two
machines; the engine's own link driver has no overruns while the engine draws a full scene;
and every link and online event is covered by emulator tests with two paired consoles and
with the local gateway, under both BIOSes.

**Milestone 0 first.**
- (a) The UART driver: the engine's own, interrupt-driven with rings in a net bank of its
  own, or the BIOS's services 3C-42 (the console's BIOS has them; the open BIOS doesn't, so
  either it gains them or the engine drives the hardware itself). Measure with COMplete's
  loopback peer: overruns and CPU cost at each baud while the engine blits, and whether DMA
  holds off the UART interrupt as it holds off timer 0's (online plan, phase 0).
- (b) The timer 0 clash: timer 0 is both the UART's baud clock and the engine's sample clock
  (`docs/engine.md`, Sound). Samples off while linked, samples moved to another timer, or
  one rate shared by both.
- (c) Lockstep in the engine: what in the engine is not yet a pure function of the inputs
  (the random number, the clock, Timer1-timed music only if it feeds game logic), the delay
  of a frame or two that hides the cable, what happens when a byte is late (wait, as MKT
  does), and a checksum of the game's variables sent now and then so a desync is caught.
- (d) The messages: COMplete's `gc-link` online protocol (frames with a CRC, sequence
  numbers, credits) for online play; for link play, the same framing or a bare input byte
  stream; what the handshake carries (the cart's id and version, so different games or
  builds refuse to pair).
- (e) The server and hosting: a small Rust server in this repo (scores, recorded echoes and
  chat over HTTP first, then live echoes over WebSocket), which kind of host is available
  (shared web hosting covers scores and recorded echoes; live play needs one that runs a
  program), and who runs the public one.
- (f) Safety and moderation: phrases before free text, names, rate limits, block and report;
  the UK's Online Safety Act for any user-to-user chat (check Ofcom's current guidance before
  opening one); what a game made by someone else may send to the studio's server.
- (g) Real hardware: the ESP32 adapter (COMplete's parked firmware, the link port's pinout
  and voltage, a Compete.com plug) and the baud a real console runs reliably; whether the
  original modem is worth supporting (above).

| # | What | State |
|---|---|---|
| 0 | The driver, the timer 0 clash, lockstep, the messages, the server, safety and hardware: (a)-(g) above, written in a new `docs/link.md`, with COMplete's online plan updated to match | Planned |
| 1 | The engine's link driver (milestone 0's choice), the cart's id and version in the handshake, **Wait for player 2**, **Is player 2 here**, the search and lost-connection screens; the open BIOS's UART services if milestone 0 puts them there | Planned |
| 2 | Link play in lockstep: the far pad and stylus as player 2, a player 2 actor and its controls in the editor, the shared random seed, the desync check; **Send** and **On received** for games' own values; **Play two** in the editor; `examples/quest` gains a two-player mode, and a new turn-based example | Planned |
| 3 | Online through the gateway with a local server: COMplete's `OnlineGateway` and `LocalBackend` (pinned by a new tag), **Connect**, **Submit score**, **Show scores**, echoes in a scene, **Say** with the game's phrase list; **Play online**; the online settings (server, phrases, rooms) in the editor | Planned |
| 4 | The server: scores, recorded echoes and phrase chat over HTTP, then live echoes over WebSocket; COMplete's `NetBackend` reaching it; account pairing and rate limits; two emulators on two machines in the same room | Planned |
| 5 | Hosting and free text, if milestone 0 says yes: a public test server, the keyboard on the 13x10 grid, the word filter, block and report, admin tools | Planned |
| 6 | Real hardware: the ESP32 gateway on `gc-link` with its Wi-Fi setup page, and two consoles on a Compete.com cable playing a studio game | Planned |
| 7 | Tests and the book: two paired consoles in emulator tests (both players move, a late byte waits, a desync is caught, a different game refuses to pair), the local gateway in scenarios (a score submitted and shown, an echo walking a path, a phrase sent and seen), the server's own tests with truncated and corrupt messages; the book's pages on two-player games and on going online | Planned |

Milestones 1 and 2 need nothing from the emulator repo and no internet, so they can start
first. Milestones 3 and 4 follow COMplete's online plan (its phases 1 and 2: the protocol
and the gateway), released with a tag this repo pins.

### Phase 27 milestones (planned 2026-12-18): a HUD

Almost every game shows a score, lives or health while it plays. Today that takes a script:
`text.print` with `{$var}` values (phase 11), printed again whenever the value changes, in
every scene, and there is no way to draw a bar or a row of hearts. This phase gives games a
HUD (heads-up display) that is laid out once, kept up to date by the engine and drawn in the
editor where it will appear.

**What a HUD is.** A list of elements, each at a place on the screen:
- **Text**: fixed words, or words with values (`Score {$v_score}`), as `text.print` formats
  them.
- **A number**: a variable with a set number of digits, padded with zeros or spaces, so it
  doesn't move as it grows.
- **A bar**: a variable out of a maximum (a number, or another variable), drawn as a bar of a
  set length and height, in the shades picked, with a border or without, filling from the
  left, the right or the bottom, solid or in segments. Health becomes a bar, and so do
  energy, a timer or a boss's life.
- **Icons**: a small picture repeated for a variable's value (three hearts for three lives),
  with an empty picture up to a maximum (half hearts as a choice), or one picture beside a
  number ("x 12").
- **A picture**: a fixed frame from the project's sprites or the library (phase 23), such
  as a coin beside the coin count.

The game has a HUD, set in Game settings, that every scene of the kinds picked shows; a scene
can hide it or use one of its own. An element can be shown only while a condition holds (a
boss's bar while the boss is alive).

**How the engine keeps it.** Each element remembers the value it last drew. Each tick the
engine compares and redraws only the elements whose values changed, as printed text does today
for its rows, so a HUD costs nothing while nothing changes. A script never has to print the
score again.

Done when: someone new adds a score, three hearts for lives and a health bar to a platformer
in the HUD view without reading any docs, and plays it; in the emulator the hearts and the
bar change when the player is hurt, the score when a coin is taken, and the screen matches
the editor's preview pixel for pixel; a scrolling scene with the HUD stays within the frame.

**Milestone 0 first.**
- (a) Where the HUD is drawn: over the scene like printed text (the actors restored around
  it, and every element redrawn on a full redraw while the camera scrolls), or in a band at
  the top or bottom that the camera never covers, so a scroll redraws a shorter view and the
  band only when it changes. Measure both in the emulator's DMA model, on the shmup and the
  scrolling platformer.
- (b) How bars and icons are drawn: blits from a small HUD sheet in ROM (the DMA blitter, as
  for actors), or glyphs in the studio font's spare codes (as printed text), and what a bar
  that changes by one pixel costs.
- (c) The RAM: an element's record (its kind, place, variable, maximum and last value, about
  8 bytes), how many a HUD can have, and where it lives; whether printed text's cells
  (`EF00-F0DE`) can hold the text elements.
- (d) The code's place: the text bank (about 3.9 KB of 5,376 bytes used) or another, the VM
  opcodes (HUDSHOW, HUDHIDE, HUDSET) and the project files (`hud` in project.json and in a
  scene, and its schema).
- (e) What it replaces: phase 12's lives, phase 13's coin score, phase 16's energy bar,
  collectables counter (milestone 8) and room name, phase 17's currency and item bar, and
  phase 19's party health, all built as HUD elements instead of their own printing.

| # | What | State |
|---|---|---|
| 0 | Where it's drawn, bars and icons, the RAM, the code's place and what it replaces: (a)-(e) above, written in `docs/engine.md` and `docs/studio.md` | Planned |
| 1 | Text and numbers: the HUD's elements in the engine, each redrawn when its value changes, drawn on both pages and kept while the camera scrolls, the text box opens and closes, a menu or the pause menu covers it, and the scene changes; the band or over the scene (milestone 0a) | Planned |
| 2 | Bars and icons: a bar from a variable and a maximum (lengths, shades, border, direction, segments), icons repeated up to a maximum with empty and half pictures, a picture beside a number | Planned |
| 3 | The compiler and events: `hud` in project.json and in scenes, its errors (a variable that isn't there, an element off the screen or over another); **Show HUD**, **Hide HUD**, **Show element** and **Hide element**, and an element's condition; the budget bar counts its RAM and its draws a frame at the worst | Planned |
| 4 | The editor: a HUD view (the game's, or a scene's) with the elements placed on the console's screen by dragging, a property for each setting, and values to try (sliders for each variable, so the bar and hearts can be seen full and empty); the HUD drawn on every scene canvas that shows it; **+ Score**, **+ Lives as hearts** and **+ Health bar** as starting points; HUD pictures from the library (phase 23) | Planned |
| 5 | The kits use it: the platformer, top-down and shmup templates and **+ Lives** gain a HUD in place of their printing; `examples/quest` and the shmup example move their scores and lives to it | Planned |
| 6 | Tests and the book: each element in the emulator against the editor's preview pixel for pixel (`crates/gc-studio/tests/hud.rs`, both BIOSes); values changing (hurt, healed, a coin, a life lost), a scrolling scene, the text box and pause menu over the HUD, a scene with its own HUD and one with none; the frame budget in the emulator's DMA model; the HUD view driven in the window (`tests/hud.rs` in gc-editor); a tutorial, "Score, lives and health", played by `tests/tutorials.rs`, and the book's page on the HUD | Planned |

It needs nothing from the other planned phases, so it can come before them; phases 16, 17
and 19 then build their counters and bars on it (milestone 0e).

### Phase 28 milestones (planned 2026-12-18): drawing walls faster

A scene's walls are painted a cell at a time with the Walls tool, so a room's outline, a row
of platforms or the same staircase in five scenes is a lot of clicking, and there is no way
to take the walls of one room into the next. Drawing a background is the other half: its
art has to line up with the 8-pixel cells the walls will fill, and today the grid shows only
through **Show the walls of** a scene, which needs a scene using the background already.
This phase is editor work only: the walls are the same collision grid, so the engine and the
cart don't change.

Done when: someone new draws a room's outline, copies a row of platforms from one scene into
another, and places a ladder and a one-way ledge from the wall stamps without reading any
docs; and draws a new background with the wall grid over it, painting its walls in the same
view, so they line up with the art when the scene is played.

| # | What | State |
|---|---|---|
| 1 | Wall shapes: with the Walls tool, a rectangle (filled or an outline), a line, a fill of the area enclosed, and brush sizes of 1, 2 and 4 cells, each in the kind picked (solid, one-way, ladder and the rest the scene's kind has), each one undo step; the cell under the pointer ghosted before it's painted; the same keys as the pixel editor's tools | Planned |
| 2 | Select, copy and paste walls: a rectangle of cells selected with the Walls tool, then Ctrl+C, Ctrl+X, Ctrl+V and Delete; the pasted cells follow the pointer as a ghost until clicked, snapped to the grid, flipped across or down first; a selection dragged to move it; pasting into another scene (the clipboard keeps the cells and their kinds); the scene's actors, triggers and areas inside the selection carried too, as a choice | Planned |
| 3 | Wall stamps: **Make a wall stamp** from a selection (named, in the project, shared by its scenes), a palette of them beside the canvas, with presets to start from (a room's outline for one screen, a doorway gap, a platform, a one-way ledge, stairs, a ladder); wall stamps on the shelf and in My library like other assets (phase 23); phase 23's picture stamps that carry walls (milestone 5a) listed beside them | Planned |
| 4 | The wall grid over a background: a **Wall grid** choice in the background view that draws the 8-pixel cells (and the 16-pixel touch grid as another choice) whether or not a scene uses the picture, so the art can be drawn to the cells; **Show the walls of** a scene drawing each kind in its own colour and pattern, with a slider for how see-through they are; the Walls tool there too, painting the chosen scene's walls over the picture, with milestones 1-3's shapes, selection and stamps; **Walls from the picture** shown as a ghost before it's applied | Planned |
| 5 | Tests and the book: each shape, a copy and paste between two scenes, a wall stamp made and placed, and the walls painted from the background view, driven in the window (`tests/walls.rs` in gc-editor), with the built scene's grid checked; one undo step each; the book's pages on scenes and backgrounds updated | Planned |

It needs nothing from the other planned phases and is small, so it can go at any time;
milestone 3's library half waits for phase 23's My library (milestone 3b).

### Phase 29 milestones (planned 2026-12-18, done 2026-12-19): background layers

A background is one picture today, so a stamp painted on the grass replaces the grass under
it, and moving a tree or a house means painting the ground back where it was and drawing it
again somewhere else. With layers, a background is drawn as a stack of pictures: the ground
pattern at the bottom, then paths, then buildings and scenery, each its own picture whose
unpainted pixels are see-through. Drawing, stamping, erasing and moving on one layer never
touch the others, so a house can be moved across the field and the grass is still there
under where it stood. The console still sees one picture: the build flattens the layers into
the four shades it always had, so the cart, the engine and the background's cost don't
change. Props (phase 23) stay what they are: sprites placed in one scene and drawn in by the
build. Layers are part of the background, shared by every scene that uses it.

Done when: someone new fills a background with a grass pattern, stamps a path, trees and a
house on a layer above it, then moves the house and deletes a tree, and the grass is whole
under both, without reading any docs; and the scene in Play shows exactly what the canvas
showed.

| # | What | State |
|---|---|---|
| 0 | Decide the format, written into `docs/studio.md` and the schemas: `layers` in a background's JSON (bottom first: a name, a picture with see-through pixels or placed stamps, shown or hidden, locked); who flattens them (the editor, into `source` on each save, so the compiler, `gcs img` and older tools are unchanged; a `source` changed outside the editor offered as a new layer); what a hidden layer means to the build (left out); how an imported picture, **Replace picture** and **Adjust the picture** apply (to the chosen layer); and what animated areas read (nothing: they're sprites over the background, their first frame taken from what's seen) | Done (2026-12-19): `docs/studio.md`, Background layers; `schemas/background.schema.json`'s `layers`, with a layered example and seven broken copies in `crates/gc-studio/tests/schemas.rs` |
| 1 | Layers in the background view: a Layers list in the inspector (an eye to show or hide, a lock, the name renamed in place, dragged to reorder), **+ Layer**, Duplicate, Merge down, Delete, each an undo step; the chosen layer is the one drawn on; the canvas draws the stack as the cart will show it, the chosen layer's own pixels outlined on request. A background made before this phase opens as one layer, and saving it unchanged leaves its files as they were | Done (2026-12-19): the Layers section of the background view (`layers.rs`); the chosen layer drawn on with the others shown round it, **Show this layer alone** in place of an outline; an old background is one layer and saved unchanged keeps its files (`tests/editor/layers.rs`). Also **Import as a layer...**, Replace and Adjust on the chosen layer, Open in another program, and the dialog for a flattened picture changed elsewhere |
| 2 | The tools on a layer: the pencil, shapes, fills, stamps, pattern fill and paste draw on the chosen layer; the eraser on a layer above the bottom makes pixels see-through, on the bottom one paints the lightest shade; Fill and Pick a shade choose between the layer's own pixels and what's seen (a **Sample all layers** choice); a selection lifts the chosen layer's pixels only, so dragging it moves a house and leaves the grass; **Move layer** (the whole layer dragged, or nudged with the arrows); **Make a stamp** takes what's seen or the layer alone | Done (2026-12-19): **Move layer** is nudged with the arrows (8 with Shift), not dragged |
| 3 | Stamp layers: a layer kind that keeps each stamp painted on it as an item (the stamp, where, flipped, which variant), drawn from them each time, so a stamp is selected, dragged, flipped, put in front or behind, copied or deleted long after it was painted, and a stamp changed in the game changes everywhere it was placed; the stamp's walls (milestone 5a of phase 23) moved with it in the scene shown, as a choice; **Turn into pixels** to make it an ordinary layer | Done (2026-12-19): the item bar (Flip, To front, To back, Copy, Delete), the Delete key and arrows; a stamp placed on a stamp layer can't be deleted, and renamed it's followed |
| 4 | The build: the layers flattened (as milestone 0 decided), shown ones only, into the picture the compiler banks; the baked copies with props (phase 23) made from the flattened picture; the budget bar unchanged by layers; the library's backgrounds rebuilt as layers (the ground, then paths and water, then scenery), so a library background's trees and houses can be moved once it's in a game | Done (2026-12-19): `props.rs`'s `a_background_in_layers_builds_as_the_canvas_shows_it` (the same cart and budget as the flattened picture alone); the library's eight backgrounds in layers, revision 2 |
| 5 | Tests and the book: the canvas's stack against the build's picture, pixel for pixel, and the scene played in the emulator under both BIOSes; each tool on a layer leaving the others untouched; a stamp layer's item moved and deleted with the ground whole under it; an old background opened and saved unchanged; the book's backgrounds page with a layers section and a tutorial step | Done (2026-12-19): `tests/editor/layers.rs` (the emulator under both BIOSes, each layer left alone, stamp items moved and deleted, the old background, the changed flat picture); the book's Layers section and step 7 of "A game from the library", moving a tree |

It needs phase 23's stamp palette (milestone 5a) for its stamp layers; the rest can go at
any time. Phase 28's wall grid over the background (milestone 4) draws over the stack the
same way.

## 5. Testing

- Assembler: the round-trip test over every commercial ROM, plus unit tests
  for each addressing mode.
- Engine and compiler: scenarios in `tests/scenarios` against the example
  projects. `smoke` gets a "studio examples" set so engine regressions show
  up like cart regressions.
- Hardware: the game.flash cart for each phase deliverable. Calibration
  ROMs print their results on screen, so a phone photo is enough.

## 6. Risks and open questions

- **The DMA budget** is the biggest unknown for what the engine can draw each
  frame. Phase 2 resolves it. Until then, design for flip-screen and dirty
  rectangles.
- **Real hardware differs from the emulator** in places that are only partly
  known (SG2 noise, LCD refresh: 59.7 Hz for us against about 75 Hz derived
  in the FPGA core, CPU clock). The engine should time itself from vblank or
  Timer1, never from instruction counts.
- **The touch grid on hardware.** The 13x10 cell mapping is the emulator's, still tentative.
  Phases 15 and 16 lean on it (lanes as touch columns, item strips as cells), so a hardware
  check of the grid's edges should come before their layouts are fixed.
- **The 64-byte save** may push some games towards password systems; the
  engine could offer a password generator event.
- **Legal:** the engine, font, open BIOS and sample assets must be
  clean-room. Use the BIOS map's behaviour descriptions, never Tiger code or
  graphics, and don't ship or depend on Tiger's leaked SDK tools.
- **Is a high-level language wanted?** GB Studio power users drop down to GBDK C.
  SDCC and LLVM don't support the SM8521, but inufuto's Cate (a C-like
  language, MIT) does. Recommendation: assembly plus a "raw VM script" event
  for now. After phase 5, look at making the engine's ABI usable from Cate.

### Why our own assembler when asm8 and Kitrinx's exist (decided 2026-11-30)

One Rust toolchain that also compiles to WASM, so Export works in the browser
editor. No GPL inside the studio. No external .exe. Encoding comes from the
same tables as the emulator's disassembler, with a round-trip test over every
commercial ROM. The existing tools act as cross-checks, not dependencies.
