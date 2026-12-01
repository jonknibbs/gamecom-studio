# The editor (phase 5)

`gcstudio` (`crates/gc-editor`) is the editor from `editor-plan.md`: make a game by drawing
scenes, placing actors and wiring events, press Play to run it in the built-in emulator,
press Export for a `.tgc`. Phase 5 is done when someone new makes a two-room game without
reading any docs. That last check needs a person; everything before it is tested here.

```
cargo run --release -p gc-editor                    # opens the last project, or a new one
cargo run --release -p gc-editor -- examples/demo   # opens a project folder
cargo test -p gc-editor                             # model, end-to-end play, and the UI
```

## Native, not web (decided 2026-12-01)

The editor was first a web app (React and TypeScript, with the compiler and emulator in
WASM: milestones 1-3 in commits `a9400cd`, `b1b816f`, `26f5456`). It was rebuilt as a native
Rust app with egui. Why:

- One language. The editor calls `gc_studio::build` and `gc_core::System` directly; the WASM
  bindings, the TypeScript port of the model and the browser workarounds (File System
  Access API, IndexedDB, zip import, a PNG encoder, a BIOS file picker) are gone.
- Projects are folders on disk, as for the CLI and git. The BIOS is read from its folder.
- The emulator runs natively: Play starts sooner, and sound (phase 6) is simpler.
- egui also builds for the web, so a browser version stays possible from the same code.

The cost is the plan's "nothing to install": the editor needs a download (and, later,
signed installers). Phase 8 handles packaging.

## Architecture

```
crates/gc-editor
  project.rs   path -> bytes, values shared between versions; read and save folders
  history.rs   undo and redo over project values; tagged runs (a drag) are one step
  model.rs     scene, actor, trigger, door, speech and settings edits on the JSON files
  template.rs  New: a walled room with a doorway, and the example's hero
  images.rs    pictures converted by gc_studio::source_pens (the build's own conversion)
  play.rs      the emulator: boot the BIOS, tap the Cartridge icon, run at 59.73 Hz
  app.rs       the window: menu, navigation, dialogs, Play, Export, build problems
  settings.rs, world.rs, scene.rs   the views
```

- **One compiler.** Play and Export run the same `gc-studio` as `gcs studio build`.
- **The canvas shows the cart's pens.** Backgrounds and sprites go through
  `gc_studio::source_pens`; speech is checked with `gc_studio::script::layout`, the build's
  own text rule. Actors are drawn in their standing frame, mirrored about the origin as the
  engine does.
- **The BIOS.** Studio games boot through the real BIOS until the open BIOS exists (phase 8).
  The editor looks in the emulator's ROM folder, or a folder you choose (BIOS...), and
  remembers it in `%APPDATA%\gcstudio\config.json` (`~/.config/gcstudio` elsewhere), with the
  last project. Dumps are told apart by size, carts skipped.

## Milestones

| # | What | State |
|---|---|---|
| 1 | Open a project, build it, Play (keyboard and mouse as stylus), Export, build problems | done |
| 2 | New from a template, open and save folders (only changed files are written), undo and redo, settings | done |
| 3 | World view, scene editor (background, walls, actors, triggers and doors, the start), inspector | done |
| 4 | Events and variables: the event list with a form per event, expressions typed as text, the variables panel | next |
| 5 | Assets: background and sprite import (PNG, Aseprite) with a pen preview, the animation timeline | |
| 6 | Play from here, live watch, the ROM/RAM budget bar; a first-time-user pass | |

## Using it

- **New**, **Open...** (a project folder), **Save** (Ctrl+S; a new project asks for a
  folder), **Undo** and **Redo** (Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z). "(unsaved)" after the
  name means there are changes to save; opening another project asks first.
- **World**: every scene at its place, with arrows from each door to where it arrives. Drag
  to arrange (snapped to 8 pixels), click to open, **+ Scene**.
- **A scene**: **Select** moves actors, triggers and the start, and resizes a trigger by its
  corner; **Walls** paints collision cells (red) and rubs them out; **Trigger** draws a
  rectangle; **+ Actor**; Delete removes. Each drag or stroke is one undo step.
- **Inspector**: the scene (name, background, delete; not the start scene), an actor (name,
  sprite, position, facing, solid, visible, and what it says when talked to, in boxes split
  at blank lines, each checked against the text box), a trigger (position, size, the scene
  it leads to and the arrival point), the start (position, facing). Actors and triggers with
  scripts of their own say so; milestone 4 edits those.
- **Play**: arrows for the D-pad, Z for A, X for B, C for C, V for D, Enter for Pause; the
  mouse on the screen is the stylus.

## Tests

- `src/*`: project values and saving only what changed, history, the model's edits, cart
  names, and the blank project building.
- `tests/two_rooms.rs`: a two-room game made only with the editor's operations (New, a scene,
  a door in the doorway, an actor that speaks) builds and plays: the player walks through
  the door, arrives where it says and opens the actor's text box with A.
- `tests/ui.rs` (egui_kittest, rendered with wgpu): the real window, driven by mouse and
  keyboard events. It opens the room, selects the old man by clicking him on the canvas,
  drags him, undoes the drag in one step, paints a wall, makes a scene through the dialog
  and plays it until the game runs. Each step is saved as `gcstudio-ui-*.png` in the temp
  folder. kittest also checks that every widget has an accessible name.

Things the UI test found: egui's built-in fonts have no ✓ ▶ ■ ↶ ↷ glyphs (the labels are
words now); the canvas needed a fixed widget id to keep its click state; and a drag's grab
point must be measured from where the button went down, not where egui starts the drag.
