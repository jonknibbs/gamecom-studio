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
| 2 | Projects: new from a template, open and save folders (File System Access API), zip import and export, autosave, undo and redo, the settings form | done |
| 3 | Scene editor: world view, scene canvas (background, collision painting, actors, triggers), inspector | done |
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

## Milestone 2 (2026-12-01)

- **History** (`history.ts`): undo and redo over whole project values (Ctrl+Z, Ctrl+Y,
  Ctrl+Shift+Z), up to 200 steps. Edits with the same tag in a row are one step, so typing a
  name or, later, dragging an actor undoes in one go.
- **New** (`template.ts`): a walled room with a doorway and the player, the room drawn by
  the editor and encoded by `png.ts` (pens as greys, the same greys gc-studio writes), the
  hero copied from the example. The cart name comes from the game's name, in whole words.
- **Open and Save** (`storage.ts`): in Chrome and Edge, a project folder through the File
  System Access API; Save writes only the files that changed and removes deleted ones. The
  first Save of a new project asks for a folder. Other browsers open a folder through a
  file input and save zips. **Import .zip** and **Save .zip** (`zip.ts`, deflate from the
  platform's CompressionStream) take a project's folder or its files at the top.
- **Autosave**: every change goes to IndexedDB, and the editor reopens it on the next visit.
  A dot after the project's name means it isn't saved to a folder or zip yet.
- **Settings** (`Settings.tsx`): the cart's name and program id, the start scene and point,
  the player's speed, with the rules shown as you type.

Tests: history, changed files, zip round trips (in a folder or at the top), CRC-32, cart
names, the template's collision, and the template compiled and launched in WASM. The smoke
test edits the name, undoes it, makes a new project through the name prompt and plays it.

Play's keys: arrows for the D-pad, Z for A, X for B, C for C, V for D, Enter for Pause. Click
the screen to tap it.

## Milestone 3 (2026-12-01)

- **Pictures come from the compiler.** `gc-web` exposes `gc_studio::source_pens` (PNG and
  Aseprite to pens, with the sprite's or background's import settings) and the text layout
  rule, so the canvas shows the pens the cart will have and speech is checked as the build
  checks it. Actors are drawn with the frame they stand in, mirrored about the origin as
  the engine does.
- **World** (`World.tsx`): every scene at its `world` place, half size, with arrows from each
  door to where it arrives. Drag to arrange (snapped to 8 pixels), click to open, **+ Scene**.
- **Scene** (`SceneEditor.tsx`): the background with walls tinted red, triggers (blue: doors),
  actors and the start. **Select** moves things and resizes triggers by the corner; **Walls**
  paints and rubs out collision cells; **Trigger** draws a rectangle; **+ Actor**; Delete
  removes. Each drag or paint stroke is one undo step.
- **Inspector**: the scene (name, background, delete; the start scene can't be deleted), an
  actor (name, sprite, position, facing, solid, visible, and what it says when talked to:
  boxes split at blank lines, each checked against the text box), a trigger (position, size,
  and the scene it leads to with the arrival point), the start (position, facing). Actors and
  triggers with scripts of their own say so; the event editor (milestone 4) edits those.

Tests (`scenes.test.ts`): ids, adding and deleting scenes, walls, doors and speech, and
a two-room game made only with these operations (New, + Scene, a door in the doorway, an
actor that speaks), which builds and plays: the player walks through the door, arrives
where the door says and opens the actor's text box with A. The smoke test opens the world,
the settings and the room, and selects the old man by clicking him.

One bug the smoke test caught: effects that depended on objects rebuilt every render looped
forever. The image effects now depend on the project and the ids.
