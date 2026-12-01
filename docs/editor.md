# The editor (phase 5)

The web editor from `editor-plan.md`: make a game by drawing scenes, placing actors and
wiring events, press Play to run it in the browser, press Export for a `.tgc`. Phase 5 is
done when someone new makes a two-room game without reading any docs. That last check needs
a person; everything before it is tested here.

## Architecture

```
editor/ (Vite, React, TypeScript)
  project model: path -> file bytes, edited as JSON, undo/redo
  views: world, scene canvas, inspector, events, variables, assets, Play
        │ files                     ▲ rom, errors, map
        ▼                           │
crates/gc-web (wasm-bindgen) ── gc-studio (the compiler) ── gc-asm, gc-pack
        │ rom, input                ▲ RGBA frames, RAM
        ▼                           │
                 gc-core (the emulator, from ../Game.com Recomp)
```

- **One compiler.** Play and Export run the same `gc-studio` as `gcs studio build`, compiled
  to WASM, so the editor can't disagree with the CLI. The editor works on the same project
  files (`schemas/`), so a project moves freely between the editor, git and the CLI.
- **WASM.** `gc-core` and `gc-studio` build for `wasm32-unknown-unknown` unchanged (checked
  2026-12-01): the file-loading functions compile and are simply not called. `gc-web` passes
  only strings, byte arrays and numbers, so its functions are tested natively.
- **The BIOS.** Studio games boot through the real BIOS until the open BIOS exists (phase 8).
  The editor asks for the two dumps once and keeps them in the browser (IndexedDB); they are
  never uploaded or shipped. Play powers on, waits for the menu, taps the Cartridge icon and
  waits for the game, as the tests do, running those frames as fast as it can.

## Milestones

| # | What | State |
|---|---|---|
| 1 | `gc-web`; the editor shell: open the example or a folder, Play (BIOS picker, keyboard and stylus), Export, build errors | done |
| 2 | Projects: new from a template, open and save folders (File System Access API), zip import and export, autosave, undo and redo | |
| 3 | Scene editor: world view, scene canvas (background, collision painting, actors, triggers), inspector | |
| 4 | Events and variables: the event list with a form per event, expressions typed as text, the variables panel | |
| 5 | Assets: background and sprite import (PNG, Aseprite) with a pen preview, the animation timeline | |
| 6 | Play from here, live watch, the ROM/RAM budget bar; a first-time-user pass | |

## Running it

```
cd editor
npm install
npm run wasm        # cargo build --target wasm32-unknown-unknown -p gc-web, then wasm-bindgen
npm run dev         # http://localhost:5173
npm test            # vitest: the TypeScript logic, and the WASM build of the example
npm run smoke       # with the dev server running: headless Chrome picks the BIOS, plays, walks
```

`npm test` runs the real WASM module under Node: it compiles the example and launches it
under the BIOS (about 1,100 frames in 1.5 s, so Play starts in a second or two). The smoke
test checks the same in a browser and saves screenshots.

## Milestone 1 (2026-12-01)

`crates/gc-web` binds `gc_studio::build` and `gc_core::System` (`Project`, `Emu`,
`check_cart`). The editor shell opens the bundled example or a project folder, lists its
scenes and files, builds with the compiler in WASM, shows errors and warnings with their file
and place, plays the game (the first Play asks for the BIOS dumps, told apart by size, and
keeps them in IndexedDB) and exports the `.tgc`.

One trap, found by the smoke test: a 256 KiB cart is the same size as the external BIOS ROM,
so the picker skips `.tgc` files.

Play's keys: arrows for the D-pad, Z for A, X for B, C for C, V for D, Enter for Pause. Click
the screen to tap it.
