# The editor (phase 5)

`gcstudio` (`crates/gc-editor`) is the editor: make a game by drawing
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
  model.rs     scene, actor, trigger, door, speech, settings, variable and custom script
               edits on the JSON files; model/doors.rs (doors, arrivals, free spots) and
               model/vars.rs (variables, names, saving, levels, the password)
  expr.rs      expressions: infix text <-> the stored tree, names resolved by a scope
  events.rs    the event kinds, new events, one-line summaries, list edits, where an id is used
  template.rs  New: a walled room with a doorway, and the example's hero and old man
  images.rs    pictures converted by gc_studio::source_pens (the build's own conversion)
  play.rs      the emulator: boot the BIOS, tap the Cartridge icon, run at 59.73 Hz
  app.rs       the window: navigation, Play, Export, build problems; app/shell.rs (the menu
               bar, the toolbar, the start screen and Recent, the title, the window kept,
               the book), app/dialogs.rs (the New ... dialogs, MIDI import, unsaved changes,
               recovered work, About),
               app/feedback.rs (notices, the status bar and its budget meters, the problems
               panel, the build on its own thread), app/panels.rs (the live watch, the script
               trace) and
               app/work.rs (asking on close, recovery copies, the Undo toast)
  recovery.rs  recovery copies of unsaved work on disk, and the panic hook
  theme.rs     the design system: the dark and light palettes, fonts, type sizes, spacing,
               button kinds (primary, danger, quiet, icon) and shared widgets; app/look.rs
               (the theme and UI size, kept in the config)
  icons.rs     the Phosphor icons the editor uses (fonts/README.md lists the fonts)
  script_ui.rs the event list and a form per event
  variables.rs the Variables view, scene and actor variables, custom scripts
  assets.rs    sprites and backgrounds: import (PNG, JPEG, Aseprite tags), import settings
               (and refitting scenes when a background's size changes), animations, facing
               layouts, frames, uses, the ROM cost, the preview's timing
  assets_ui.rs the Sprites and Backgrounds views; assets_ui/background.rs (Backgrounds),
               assets_ui/timeline.rs and assets_ui/walking.rs (a sprite's timeline and walk)
  import_ui.rs the import window: size, crop, shades and adjustments with a live preview
  paint.rs     the pixel editor's drawing: shapes, fills, pattern fill, selections, walls
               from a picture, saving the shades into the PNG
  paint_ui.rs  the canvas and its tools: zoom and pan, strokes, stamps, overlays
  areas.rs     animated areas: made from a background, placed on it or in a scene, frames
  sprites.rs   New sprite (sizes, kinds, the figure to draw over) and pictures the editor
               lays out: a row per animation and facing, written again as frames change;
               an Aseprite sprite made a studio sprite
  walk.rs      a sprite walking with the D-pad as the engine walks the player
  outside.rs   pictures and JSON saved by other programs (reloaded; a thread watches them), opening
               them in Aseprite or the system's program
  synth.rs     the sound chip's channels in the editor, for the piano
  roll.rs      the piano roll's notes: a channel's rows read as notes and written back
  midi.rs      MIDI files: read (formats 0 and 1), imported with what changed listed, exported
  midi_in.rs   a MIDI keyboard (midir): its keys play the piano and write on the score
  music.rs     music and sound effects: new files (and the effect presets), the tracker's rows (checked as the
               compiler does), instruments (waveform, volume envelope), recordings (WAV)
  score.rs     the score: a channel's rows as a stave (note values, ties, bar rests, clefs)
  score_ui.rs  the score: drawn with Bravura (fonts/: SIL Open Font License), and written
               on with the keyboard, the mouse and the piano
  music_ui.rs  the Music and Sounds views
  preview.rs   Preview: a small cart that plays the sound as it starts, in the emulator
  audio.rs     the speakers (cpal): the emulator's 48 kHz samples at the device's rate
  config.rs    kept between runs in %APPDATA%\gcstudio\config.json: the BIOS folder, the
               Recent list, the theme and size, the window; written only once the binary
               calls `enable_preferences` (tests give theirs with `use_config`)
  settings.rs, world.rs, scene.rs   the views
```

- **One compiler.** Play and Export run the same `gc-studio` as `gcs studio build`.
- **The canvas shows the cart's pens.** Backgrounds and sprites go through
  `gc_studio::source_pens`; speech is checked with `gc_studio::script::layout`, the build's
  own text rule. Actors are drawn in their standing frame, mirrored about the origin as the
  engine does.
- **Expressions are text in the editor and trees in the files.** `expr::parse` turns
  `coins >= 5 and not rich` into `{"op": "and", ...}` with variables by id, against a scope
  (parameters, actor, scene, then global variables and flags; constants; `player.x`,
  `self.y`, `old_man.direction`, an actor's name made into a word). `expr::print` writes a
  tree back with the current names and the fewest brackets, so a rename shows everywhere and
  changes no script file. A field keeps what you type while it has the focus; the project
  keeps the last text that parsed, and the problem shows under the field.
- **Events are found by id**, which is unique in the project, and lists by a JSON pointer
  (`/actors/a_old_man/scripts/interact`). Pasted and duplicated events get new ids, nested
  ones too. An emptied script slot is removed, and so is an empty `scripts`.
- **The BIOS.** Play and Preview use the console's BIOS dumps when they're found, and the
  studio's open BIOS (`docs/bios.md`) otherwise, so they work with nothing to set up
  (`play::BiosChoice`). Under the dumps the console boots to its menu and the Cartridge icon is
  tapped; the open BIOS starts the game at once (counted as running after 30 frames, or when
  Preview sees the engine's tick move). The toolbar's button says "BIOS: open" or "BIOS:
  yours". The editor looks for dumps in the emulator's ROM folder, or a folder you choose
  with that button, and remembers it in `%APPDATA%\gcstudio\config.json`
  (`~/.config/gcstudio` elsewhere), with the last project. Dumps are told apart by size,
  carts skipped.

## Milestones

| # | What | State |
|---|---|---|
| 1 | Open a project, build it, Play (keyboard and mouse as stylus), Export, build problems | done |
| 2 | New from a template, open and save folders (only changed files are written), undo and redo, settings | done |
| 3 | World view, scene editor (background, walls, actors, triggers and doors, the start), inspector | done |
| 4 | Events and variables: the event list with a form per event, expressions typed as text, the variables panel | done |
| 5 | Assets: background and sprite import (PNG, Aseprite) with a pen preview, the animation timeline | done |
| 6 | Play from here, live watch, the ROM/RAM budget bar; a first-time-user pass | done; what it left for later, chosen values before Play from here and scene and actor variables in the watch, came in milestone 30 |
| 7 | Music and sounds (phase 6): the tracker, instruments, recordings, Preview through the speakers, the playhead, Preview from a row | done |
| 8 | Animations (phase 6): once and hold with Then, frame events (a sound, a signal, shades), an actor's shades and "when an animation ends", the animation events | done |
| 9 | The pixel editor (phase 6): Draw on a sprite's frame or a background | done |
| 10 | Platformers (phase 7): the Platformer scene kind, Wall, One-way and Ladder brushes, the jump in Game settings | done |
| 11 | Actors that move themselves (phase 7): Moves and Speed, the actor's group and Hit by, "when hit" and "when the player is hit", and the launch, remove and set speed events | done |
| 12 | Shmups (phase 7): the Shoot-'em-up scene kind, the shot in Game settings, the fly and zigzag movements (with the sway), the diagonal launch directions | done |
| 13 | The import window (phase 10, milestone 1): size, crop, fit, scaling, the shade marks, adjustments, dithering, presets, a live preview with Compare; for backgrounds (PNG or JPEG, pasted too) and sprite sheets; Adjust the picture and Replace picture open it again | done |
| 14 | The background workspace (phase 10, milestone 2): New background (screens across and down, a fill), the canvas with the inspector beside it, zoom about the pointer and panning, stamps, pattern fill, a scene's walls and the screens' edges over the picture, walls from the picture, Turn it into shades | done |
| 15 | The new drawing tools (phase 10, milestone 3): eraser, ellipse, filled shapes, brush sizes, the pixel-perfect pencil, dithering, mirrored drawing, rotate, outline, replace a shade | done |
| 16 | Animated areas (phase 10, milestone 4): Animate this area, an area's frames drawn over the background with its timeline (add, delete, reorder, durations, playing), every scene using the background or one scene, the scene canvas playing them, the actor slots and DMA cost | done |
| 17 | The sprite workspace (phase 10, milestone 5): New sprite (sizes, Character, Object or Projectile, the figure to draw over) opening ready to draw, Draw and Animate, pictures laid out by the editor (Tidy the picture for imported ones), + Frame, the origin and hitbox dragged on the canvas, the player's sprite in Game settings | done |
| 18 | The sprite timeline (phase 10, milestone 6): drag to move, Alt-drag to copy, Alt-Shift-drag for a linked copy (shown "= n", one picture), a right edge dragged to time a frame or every frame picked (Shift- or Ctrl-click), Unlink; Make left from right and starting a facing as a copy of another | done |
| 19 | Walking in a scene (phase 10, milestone 7): the sprite walks with the arrow keys in a scene (its walls; top-down, platformer or shmup) beside the frames, its animation and facing picked as the engine picks them (`src/walk.rs`, checked tick by tick against the engine); Walk it on the console builds a small cart with it as the player | done |
| 20 | Pictures from other programs (phase 10, milestone 8): a project's PNG or Aseprite file reloads when another program saves it; Open in another program, Open in Aseprite; Make it a studio sprite | done |
| 21 | The piano, mute and solo (phase 10, milestone 9): a key sounds the instrument at once through `src/synth.rs` (the chip's rules, checked against the emulator), keys playing light up during Preview; Mute and Solo shape Preview | done |
| 22 | The piano roll (phase 10, milestone 10): the tracker's rows as notes, click to add, drag to move or lengthen, right-click to delete; the rows stay the truth | done |
| 23 | The score, to read (phase 10, milestone 11): a stave a channel with clefs, bars, ties, beams and drum names, painted with the Bravura font; the playhead follows Preview. The platformer, scroller and shmup examples have a tune each | done |
| 24 | Writing on the score (phase 10, milestone 12): the first view of music; the palette, notes by letter at a cursor, step input from the piano, chords across the tone channels, selecting, transposing, deleting; Mute and Solo in every view | done |
| 25 | MIDI files and sound effect presets (phase 10, milestone 13): From a MIDI file... (tracks picked for each channel, what changes listed), Export MIDI..., + Sound's presets (Blip, Jump, Coin, Hit, Explosion, Menu); effects open in the piano roll | done |
| 26 | A MIDI keyboard (phase 10, milestone 14): its keys play the piano and, writing on the score, write at the cursor; the first keyboard found, or one chosen, or none | done |
| 27 | Cards and levels (phase 11, milestone 4): New scene starts a scene as a Title card, Intermission card or Menu screen (`src/template.rs`, `add_card`: point-and-click scenes with their init script, played in the emulator by its tests); Levels in Game settings (scene, facing, `::` handles dragged or Up and Down, Remove, After the last level, the save and the password keeping the level); each level's start marked on its scene (`Sel::Level`), dragged there; the world view's level badges and gold arrows in level order | done |
| 28 | Lives and game over (phase 12, milestone 3): **+ Lives** in a scene with a player (`template::add_lives`): the game's `lives` variable (3) if it has none, LIVES n printed at the top left as the scene starts, a player-hit script that takes a life, prints it, flashes the player and holds off further hits for 60 ticks (a scene variable, `hurt`; a custom script and a game variable since milestone 29), and at none goes to a Game over card, made if the game has none; a start with no player puts the lives back. The Game over card in New scene (GAME OVER, a wait, the lives back, the start). The title card's A now goes to level 1 (`level.go`), not the next level, which after Quit to title or a game over skipped levels. `template.rs`'s tests play it in the emulator; `tests/ui.rs`, `lives_are_added_to_a_scene` | done |
| 29 | The platformer kit (phase 13, milestone 1): an actor's **Stomped on** tick (its **When stomped on** script) and **Moves: Moving platform** with its **Range**; **Duplicate** beside Delete actor (a copy 16 pixels right, fresh event ids, its variables renamed: `template::duplicate_actor`); in a scene's inspector **+ Coin** (the Coin sprite, the game's `coins`, the custom script Collect a coin: COINS n at the top right and a life every 100 with lives; since phase 16, milestone 8, a collectable of the kind Coin, row 46), **+ Checkpoint** and, in a platformer, **+ Pit** (triggers that set and use the game's `respawn_x` and `respawn_y`, set as the scene starts; a pit takes a life in a game with lives). **+ Lives** now makes a custom script, Lose a life, which the player-hit script and pits call, and `hurt` became a game variable. `template.rs`'s tests play pits, checkpoints, coins and lives in the emulator; `tests/ui.rs`, `a_platformer_gets_a_pit_checkpoint_coins_and_a_stompable_platform` | done |
| 30 | Debugging (phase 13, milestone 2): the live watch shows the scene playing's variables and its actors' (the map gives their addresses and `playing`); Play here's **Start with:** chosen starting values; the **Script trace** of events as they start, through a breakpoint at the VM's fetch. `play.rs`'s tests trace a loop and read scene and actor variables in the emulator; `model.rs` the starting values; `tests/ui.rs`, `makes_a_scene_and_plays` and `the_script_trace_lists_events_as_they_start` | done |
| 31 | The top-down kit (phase 13, milestone 7): a walk-around scene's **+ Sword** (B calls the custom script Swing the sword: a slash projectile the way the player faces, group 1, 8 ticks; the player hit by group 2 only), **+ Enemy** (a wandering Slime in group 2, hit by group 1, with its own `health` of 3, flashing and removed at none; it brings lives), **+ Key** and **+ Locked door** (`keys`, KEYS n on row 1; a solid door that takes a key, or says it's locked) and **+ Heart** (a life back, up to the starting lives). Sprites drawn in `template.rs` (`pixel_sprite`); since phase 23 they come from the library (`library::sprite`). `template.rs` plays each in the emulator; `tests/ui.rs` adds them through the buttons | Done (2026-12-07) |
| 32 | The newcomer's snags (phase 13, milestone 8): text takes variables by name (`{$talks}`, kept as `{$v_1}` in the files: `expr::text_ids`, `text_names`, in Show text, Print text, questions and an actor's "it says"); build problems name their place for people and link there (`events::locate`: the scene, the actor, trigger or touch region, the script, the events in it, opened and scrolled to; problems outside scripts keep the file and path); scroll bars visible at rest; Shades by brightness always shown, greyed out when it is already so | Done (2026-12-07) |

| 33 | Never losing work (phase 14, milestone 1): Save, Don't save or Cancel on close, New and Open, a never-saved game included (New used to do nothing with unsaved changes: its dialog closed the question it opened); recovery copies written while working and offered back, Restore or Discard; the panic hook; the Undo toast for deletions; Save as, into a folder of its own when the one picked isn't empty. `tests/work.rs` | Done (2026-12-07) |

| 34 | The design system (phase 14, milestone 2): `theme.rs` with a dark and a light palette (their text pairs AA-contrast, tested), Inter for text, Phosphor for icons in a family of its own, type sizes and spacing; button kinds (primary for Play and each dialog's action, danger for every Delete, quiet and icon buttons with accessible names); shared widgets (folding section, labelled property row, segmented control, empty state, message with its tone); drop-down lists tall enough not to scroll; the gear menu (Like the system, Dark, Light; 80-150%, which Ctrl+plus and minus follow), kept in the config. Chrome colours from the palette (the note, the budget bar, the timeline, the world's arrows). `tests/look.rs`: snapshots in `tests/snapshots` of the world, a scene, a sprite, Game settings and a dialog, and the widgets, in both themes | Done (2026-12-07) |
| 35 | The shell (phase 14, milestone 3): a menu bar (File, Edit, View, Game, Help, each item with its key) and a slim toolbar (Save, Undo, Redo, Play or Stop, Export, BIOS); the gear's Theme and Size moved to View. A start screen instead of opening the last game: New game, Open, Recent (10, newest first, a lost folder marked "Not found" and removable, Clear the list) and links into the book. Close game (Ctrl+W) asks about unsaved work and goes back to it. The window's size, place and maximised state kept, and the sizes given to the sidebar, the inspectors, the live watch and the problems panel (`panel_sizes.rs`, 2026-12-09); the title "name • — GC COMplete Studio" (• with unsaved work); the program's icon (`assets/make_icon.py` draws it; `build.rs` puts it and the version into the exe with windres or rc, and gives About the commit in release builds); About with the version, the licences and the trademark sentence. `tests/shell.rs`; `tests/look.rs` snapshots of the start screen, the File menu and About | Done (2026-12-07) |
| 36 | Feedback (phase 14, milestone 4): notices at the bottom right in place of the one-line note (`App::tell`, `say`, `say_done`, `say_error`); the status bar with the build's state, the problems' count, the hint for what's under the pointer (`theme::hint`) and the budget meters; the problems panel; the build on a thread of its own, waking the window when done; `theme::dialog_buttons` for every dialog and the import window (Windows' order, Enter and Escape, a name empty or taken said in the dialog: `theme::check_name`). `tests/feedback.rs`; the problems snapshots in `tests/look.rs` | Done (2026-12-07) |
| 46 | Collectables (phase 16, milestone 8, `collectables.rs`): **New collectable** in a scene's tools (the kind last placed there, else the game's first, else a new Coin), collectables drawn with their kind's sprite on the canvas, selected, dragged and deleted there; the inspector (its kind, or a new one from the library's, x and y, then **Every Gem (n in the game)**: name, sprite, **Comes back each time its scene starts** and the **On collect** script); Game settings' **Collectables** (each kind with how many are placed, + Kind, Delete); the scene list's coin and count, and the world view's line under each scene ("3 Gems, 1 Coin"); `free_spot` keeps clear of objects and collectables. The events **If all are collected** and **Put collectables back** in the Objects group; `gem.taken`, `gem.total`, `gem.left` and `gem.here` in expressions and `{$Gem}`, `{$Gem.total}` in text; a kind's On collect is one of the project's script slots, and a problem in it is opened on one placed (`events::locate`). A saved kind gives the game a program id and a new save layout. **+ Coin** places a Coin, a kind that comes back, whose On collect adds to the game's `coins` (what a shop takes from) and prints it (`template::coin_kind`). `src/collectables.rs`'s and `expr.rs`'s tests, `template.rs`'s `coins_count_and_every_hundred_is_a_life` in the emulator; `tests/editor/collectables.rs` | done |
| 45 | Objects (phase 16, milestone 6, `objects.rs`): **Objects** in the sidebar (each row opens its scene, the object selected; + puts one in the scene open), **New object** in a scene's tools, objects drawn and named on their home scene's canvas, selected, dragged and deleted there; the object's inspector (name, sprite, the scene it starts in, which follows it there, x and y, picked up, solid, kept in the save) and its **Using it** table (what each entry is used on, among every scene's actors and triggers or anywhere, its script, then kept, used up or swapped, in order); a saved object gives the game a program id and a new save layout, as a saved variable does. The object events in an **Objects** group with forms and summaries, and `key.carried`, `key.here`, `key.gone`, `key.used`, `key.near(px)` and `key.in(scene)` in expressions, with `engine.room`, `engine.carried` and `engine.tap`; Game settings' **Inventory** (how many, full hands, its three lines, where its menu is, and the bag on a button in every scene, milestone 7); an object that starts nowhere (milestone 7); the world view's objects, with dashed arrows to what they're used on. A problem in a Use script is found and opened (`events::locate`). The build warns about an object that can never be got, or a use that can never happen, behind the door it opens (gc-studio's `puzzles.rs`). `tests/editor/objects.rs`; `crates/gc-studio/tests/puzzles.rs` | done |
| 44 | The genre's platforming (phase 16, milestone 4): **Jump** in Game settings (Steered or Fixed, `player.platform.jump`), and the walking preview's fixed jump, compared with the engine tick by tick (`walk.rs`, `a_fixed_jump_keeps_its_way_as_the_engine_does`); in **Add to the scene**, **Hazard** (a 16x8 trigger to size over spikes or fire: put back where the scene began or at the last checkpoint, and a life or energy lost, as a pit does; `template::add_hazard`, `put_back`) and **Energy** (`template::add_energy`: the game's `energy`, 100, and the custom script Lose energy, 25 a hit, at none the Game over card, which puts it back; the other choice to lives, so each greys the other); **Show its name at the bottom** in a scene's inspector (`showName`). `template.rs`'s `a_hazard_puts_the_player_back_and_takes_energy` plays it in the emulator; `tests/editor/ui.rs`, `an_adventure_room_gets_hazards_energy_and_its_name` | done |
| 43 | Loose ends of the polish review (2026-12-09): the panels' sizes kept between runs (`panel_sizes.rs`); **Duplicate** in the sidebar's menu for scenes, scripts, music and sounds, sprites, and backgrounds with their animated areas (`duplicate.rs`); a still frame (one frame of 255 ticks) that gains frames lasts 8 ticks, like the others (`assets::update_frames`); **Character** and **Door** first in **Add to the scene** for walk-around scenes and platformers (`template::add_character`, `add_door`); each status bar meter's percentage beside it when the bar has room (900 points); a legend above the scene for the kinds of wall cell it has (`scene::wall_legend`); the program id shown as what it means ("0000: the game doesn't save") with **Change**, and the Levels help without `engine.level`; passing notices (information, done, Undo) in the status bar in place of the hint, so they never cover a button, warnings and errors still at the bottom right (`feedback::status_notice`); the start screen's recent games each with a picture of their start scene (`shell::thumbnail`); a picture's Shades as the file's colour, an arrow and the console's shade, lightest first; the New sprite dialog in property rows, with segmented Size and Kind (a look snapshot, `new-sprite`). `duplicate.rs`'s tests, `tests/shell.rs`, `views.rs`, `ui.rs`, `feedback.rs`; the look snapshots retaken | Done (2026-12-09) |
| 42 | The polish review (phase 14, milestone 10): what the automated first-time tester found at 1200 by 800, fixed. A label and its control never split across lines (`theme::keep_together`: music's Key, the score's Plays, a sprite's Facing), and the score's toolbar no longer runs under the Instruments panel; the pixel editor's tools and shades two to a row, so every shade and Swap are above the frame strip, and a sprite's preview column has room for the walking view. One tooltip on the top bar's Save, Undo and Redo, the sidebar's + and Restart (`theme::icon_button_tip`). Play's Pause becomes Resume, the status bar says Paused, Step's tooltip says what it does, Mute shows a speaker until it's muted (music's too), Enter is "the console's Pause". Play here a map pin, Show walls an eye. A door is headed Door, with Delete door, and tagged on the canvas with where it leads; the scene's counts say doors. New actors 28 pixels clear of the start and each other, named after their sprite, the name following a new sprite unless typed; New actor skips animated areas' sprites. Preview and Stop one width (`theme::icon_text_wide`), the console's progress at the row's end; Delete music in red. The sprite's and background's inspectors in folding sections like the scene's, Delete beside the heading (its refusal under it). Plurals, the tutorial's one name, **BIOS: your dumps**. `tests/views.rs` (nothing cut off at 1200 by 800, Resume, Preview's width), `tests/first_time.rs`, `model.rs` tests; the look snapshots and the book's screenshots retaken | Done (2026-12-08) |
| 41 | Release (phase 14, milestone 9, `docs/release.md`): a portable zip, no installer (`cargo run -p xtask -- dist`: the editor and `gcs` built with the `dist` profile, the book, the examples without their builds, the licences and a README, zipped and then checked by building the demo with the zip's own `gcs`). `gcstudio` takes a project folder or its `project.json`, so Windows' Open with works. Files dropped on the window (`app/arrive.rs`): a project opens (asking about unsaved work), a picture opens the import window (a sprite in a sprite's view, a background in a background's, otherwise asked, a background suggested for one about a screen or bigger), a MIDI file its import, anything else says what can be dropped; a cover says what a drop does while files are dragged over. One window a project (`instance.rs`: a lock file each, held while the window runs, and the project it has open; opening that project elsewhere asks it forward and opens nothing; the command line exits at once when the project is open). What's new: the version's section of `CHANGELOG.md`, once after the version changes (the config's `seenVersion`), and in Help. `tests/arrive.rs` | Done (2026-12-08) |
| 40 | The per-view passes, part 3 (phase 14, milestone 8): music's Score, Piano roll and Tracker as one segmented control (`theme::segmented`, with tips); Preview and Stop with icons, Metronome, Loop selection and Record as icon toggles (`theme::icon_toggle`), each channel's Mute and Solo as icons; how to use the piano roll, the tracker and the score in the status bar while the pointer is on them (`theme::hint_at`), a short line on the score saying whether it's writing. Play's toolbar: Pause, Step a frame (with the keys held), Restart (what was played: Play from here starts there again), Save a screenshot (a PNG of the screen), Mute and an LCD grid, none keeping the keyboard from the game; the game's sound to the speakers (`Console::hear`, `sound`; the BIOS's while starting dropped); the screen at a whole number of screen pixels to each of the game's at any UI size; the watch docked at the right, from 180 to 480 wide. Game settings in folding sections of property rows (the cart, where it starts, the player, jumping and running, the player's shot, levels; units on the values, the long explanations in tooltips; problems under their row); Variables a section a kind (numbers, flags, constants); the import window's two pictures under small headings. `tests/views.rs`; `play.rs`'s pause, step, sound and screenshot test; `tests/look.rs` snapshots of music, Variables and Play paused | Done (2026-12-08) |
| 39 | The per-view passes, part 2 (phase 14, milestone 7): the pixel editor's tools as a column of icons at the left of the picture (`paint_ui::tool_palette`) with new letters: B pencil, E eraser, L line, U rectangle and again for the ellipse, G fill, I pick, M select, T stamp, P pattern fill, H origin and hitbox; the four shades under them, a right-click setting the second shade, X (or the swap button) swapping the two, dithering starting with it, Shift+M mirroring. One bar above the picture: the chosen tool's settings only (brush, pixel-perfect, filled, dither, the mirrors, the stamp), the selection's commands, a **Transform** menu (flips, shifts, rotations, outline, replace shade) that stays open until a click elsewhere, and the view (`view_bar`: zoom out, the zoom, zoom in, fit, the pixel grid, and **...** with LCD colours, the tile grid, screens and onion skin). A sprite's frames in a strip along the bottom, always in sight, the help for dragging them in the status bar; the Preview and Walking in a scene panels folding, under the picture when the view is narrow; the sprite's and background's inspectors about a third of the window. `tests/views.rs`; `tests/look.rs` snapshots of Draw, the Transform menu, a background and Draw at 150% | Done (2026-12-08) |
| 38 | The per-view passes, part 1 (phase 14, milestone 6): the sidebar (`app/sidebar.rs`) as one tree, each kind with its icon, count and + on a folding header; the start scene flagged and the playing scene marked; a double-click renames where it is (Enter keeps, Escape doesn't); a right-click menu (Open, Rename, Duplicate, Show in Explorer, Delete with Undo, or why not; Duplicate came on 2026-12-09, `duplicate.rs`: fresh ids, variable and parameter names and event ids, a copied picture, a background's animated areas with it); a filter box from 16 things. The scene's, an actor's, a trigger's and a touch region's inspectors in folding sections of rows; the scene's kits in one **Add to the scene** menu (an icon, a name and a line each, greyed with the reason when the scene has one). Events as cards: a handle to drag them within their list (`events::move_to`), a menu and right-click with the same items, Escape closing the form, + Event searched by name (Enter adds the first). The scene's toolbar as icons, with keys (V, W, D, T, P) and the tool's help in the status bar; New actor and New area; labels on a dark backing that may stand past the canvas; cursors (a crosshair to draw, a hand over what drags) and hover outlines; zoom out, the zoom, zoom in and fit, Ctrl and the wheel, Space and drag to pan; the view's buttons on a row of their own when narrow; the inspector about 40% of the window. `tests/views.rs`; `tests/look.rs` snapshots of the kits menu, an actor and a scene at 1280 by 720 and 150% | Done (2026-12-08) |
| 37 | The keyboard (phase 14, milestone 5): one table of commands and keys (`keys.rs`) feeding the key handler, the menus (each item's shortcut and greyed state), **Go to anything** (Ctrl+K: commands, scenes, scripts, music, sounds, sprites, backgrounds, the theme and size, matched by word starts) and the **Keyboard shortcuts** sheet (Ctrl+/, with the drawing tools', the score's and Play's keys); Duplicate (Ctrl+D), Delete, Rename (F2: the selection's name field, else the open thing's, selected to type over), zoom (Ctrl+=, Ctrl+-, Ctrl+0) for the scene, the picture being drawn and the piano roll, Ctrl+Tab and Ctrl+Shift+Tab through the views opened lately, F1 for the book. Keys without Ctrl are a text field's while it is typed in. Tab and Shift+Tab move through a dialog (its first field takes the keyboard only when nothing has it), with a ring round the control the keyboard is on until the next click. The scene, the world's tiles, the console's screen, the import window's picture and levels and an area's frames have names for screen readers. File dialogs go through `App::asker` (tests answer them) | done |

Left from the plan's asset sections for later: re-importing a source file when it is saved
outside the editor (until then, **Replace picture...**) and the image bank map in Settings.

## Using it

- **The start screen** (phase 14, milestone 3; `app/shell.rs`) shows when no folder is given:
  **New game...**, **Open...**, the **Recent** list (`config.recent`: up to 10, newest
  first; a folder that's gone says "Not found" and its X takes it off) and links into the
  book. **File › Close game** (Ctrl+W) comes back to it, asking about unsaved work first.
- **The menus**: File (New game... Ctrl+N, Open... Ctrl+O, Open recent, Save Ctrl+S, Save
  as... Ctrl+Shift+S, Show in Explorer, Export cart Ctrl+E, Close game, Exit), Edit (Undo,
  Redo), View (World, Variables, Game settings, Theme, Size), Game (Play F5 or Stop
  Shift+F5, Export cart, BIOS...), Help (the book, the first tutorial, About). The toolbar
  on the right keeps Save, Undo, Redo, Play and Export at hand. The window's title is
  "name • — GC COMplete Studio", the dot while there is unsaved work; its size, place and
  maximised state are kept in the config.
- **New**, **Open...** (a project folder), **Save** (Ctrl+S; a new project asks for a
  folder), **Save as...** (Ctrl+Shift+S), **Undo** and **Redo** (Ctrl+Z, Ctrl+Y or
  Ctrl+Shift+Z). "(unsaved)" after the name means there are changes to save. A folder picked
  to save in is used when empty, otherwise the game gets a folder of its own in it, named
  after it (`project::target_folder`); one holding a project is refused.
- **Not losing work** (phase 14, milestone 1; `app/work.rs`, `recovery.rs`): the window's
  close button, New and Open ask **Save**, **Don't save** or **Cancel** when there is
  unsaved work (`App::unsaved_work`: changes since the last save, or a never-saved game
  changed since it was made). A recovery copy of unsaved work is written to
  `%APPDATA%\gcstudio\recovery\<key>` (the key from the project folder's path, or `new`)
  5 s after a change, only the files that changed; it goes when the work is saved or let go,
  and opening the project (or starting, for `new`) offers it back: **Restore** applies it as
  an undoable change, **Discard** removes it. Recovery is on only when the binary calls
  `enable_recovery`, so tests use their own folders. The binary's panic hook writes the
  latest project's copy, a report in `gcstudio\crashes`, and tells the person. Deleting a
  scene, script, sprite, background, music or sound shows a toast with **Undo**.
- **The title** is the game's name alone; the cart's name is in its tooltip and Game
  settings.
- **Notices** (phase 14, milestone 4; `app/feedback.rs`) stack at the bottom right, newest
  lowest, four at most. Information and done notices (saved, exported, reloaded, a new
  game) go after 4 s, held while the pointer is on one, or with the next change to the
  project (`App::age_notices`); one with **Undo** (a deletion) stays 8 s. Warnings and
  errors stay until closed. After Export the done notice has the cart's path, in the
  system's separators, with **Show in folder** (through the launcher); when the emulator
  can't start, the error has **BIOS...**.
- **The status bar** (along the bottom): what is going on (**Building...** or **Starting
  the console...** with a spinner, **Playing**, **Ready**, or the count of problems or
  warnings, which opens and closes the problems panel), then the hint for what the pointer
  is on (`theme::hint`: icon buttons set theirs; a hint too long for the room keeps its
  whole first sentences, `sentences_that_fit`, so the scene tools' hints open with a short
  one), then the budget meters. The build runs on
  a thread of its own (`App::build_in_background`) 0.4 s after the last edit and wakes the
  window when it's in; Play and Export build at once, as they need the cart. A build that
  stops Play or Export opens the problems panel, with an error notice.
- **The problems panel**: what stops the build, each linked to its place (`events::locate`),
  the warnings, and the build's summary.
- **Dialogs** answer Enter (the primary button) and Escape (Cancel), not while a drop-down
  list is open, with their buttons right-aligned in Windows' order
  (`theme::dialog_buttons`). A name that is empty or already used by a scene, script,
  sprite, background, tune or sound effect is said in the dialog, and Create is greyed out
  until it's fixed (`theme::check_name`).
- **Scenes** (left) list the start scene first. While the game plays, the scene it is in
  (the engine's `cur_scene` looked up in the build's map, `App::playing_scene`) is the one
  selected, as "<name> (playing)".
- **World**: every scene at its place, with arrows from each door to where it arrives. Drag
  to arrange (snapped to 8 pixels), click to open, **+ Scene** (a name and a picture:
  `model::new_scene_backgrounds`, `add_scene_on`). In a new game a new scene gets
  the Room turned round, its doorway on the left (`model::with_left_room`: the background
  "Room, door on the left", made once and shared), so it has no gap leading nowhere.
- **A scene**: **Select** moves actors, triggers and the start, and resizes a trigger by its
  corner; **Walls** paints collision cells (red) and rubs them out; **Door / trigger** draws a
  rectangle (one drawn over the outer cells, such as a doorway in an edge wall, reaches a
  cell further in, so the player touches it at the face of the wall even when a pixel or two
  out of line with the gap); **+ Actor**; Delete removes. Each drag or stroke is one undo step. The
  canvas fits the space (Zoom: Fit) unless a zoom is picked. Where a door brings the player in
  is shown in the scene it leads to, a faint player in a dashed box (white when selected, so it
  never looks selected beside what is) labelled "from <scene>", with a tooltip: click it to see
  which door, drag it to move it. A door's arrival starts 16 pixels inside the other scene's
  door back, or else inside the opening facing it, else one in another wall that no trigger
  covers (House inside's doorway is in its bottom wall), or by the facing wall
  (`model::default_arrival`),
  never in the middle, where doors both ways would send the player round and round. **+ Actor** puts the new actor on the floor near the middle,
  clear of the start, the arrival points and the other actors, in a sprite that isn't the
  player's when there is one. **+ Area** places a sprite's animation as one of the scene's own
  animated areas (its `animatedAreas`: the first sprite not the player's, its first animation,
  in the same free spot); the inspector picks the sprite (keeping the animation's name if it
  has one), the animation, x and y (its origin, as an actor's), and Delete area. The scene's
  own areas are selected and dragged like actors, under them; a background's are edited on
  the background. The canvas plays each with its animation, facing down (`areas::frame_of`).
- **Touch** (a scene's tools): drag over the cells of the 13x10 touch grid (drawn in purple
  while touch regions are being worked on, and always in a point-and-click scene) for a touch
  region; its inspector has its cells and "when tapped" and "when the stylus is let go" scripts. Drag it to move it, cell
  by cell. The scene's **Kind** is "walk around" (a player with the D-pad), "platformer"
  or "point and click" (no player: the start and arrival markers aren't drawn); every scene has "when
  tapped elsewhere" and "when the stylus is let go elsewhere" scripts (phase 16, milestone 5). In Play, clicking the screen taps it. **Wait for a button** has
  "a tap on the screen counts too" and "letting go of the stylus counts too", and expressions can read `engine.touch_col`,
  `engine.touch_row`, `engine.touch_held` and `engine.tick`.
- **Objects** (phase 16): things the player picks up, carries and uses, that stay where
  they're left in every scene and in the save. **New object** (a scene's tools, or the +
  of the sidebar's Objects) puts one in the scene open; it's drawn on its home scene's
  canvas with its name over it, selected and dragged like an actor. Its inspector has its
  name (15 characters: the inventory's menu shows it), sprite, the scene it starts in
  (changing it opens that scene; **Nowhere: something gives it** keeps it out of the world,
  off every canvas and edited from the scene open), whether the player picks it up, whether it's solid and
  whether its place is kept in the save. **Using it** lists what using it does: each entry
  is used on an actor or a trigger (of any scene) or anywhere, with its script, then the
  object kept, used up or swapped for another; ↑ and ↓ order them, the first that fits
  runs. The sidebar's Objects lists every object with the scene it starts in. The events
  (Give, Put down, Use, Move, Take away, Put every object back, Open the inventory, the
  adventure's tap) are in the Objects group of + Event, and expressions ask
  `key.carried`, `key.here`, `key.gone` (out of the world), `key.used` (picked in the
  inventory), `key.near` (16 pixels, or `key.near(24)`) and `key.in(cellar)`. Game settings'
  Inventory shows once there are objects; its **+ Open it with B in every scene** (C when
  B is taken: a platformer scene, or a sword) attaches the button to the custom script Use
  something (Open the inventory, then Use the object picked) in every scene with a player,
  and gives each the adventure's tap (`template::add_bag`). The world view marks where each starts, with
  dashed arrows to the actors and triggers it's used on. The build warns about an object
  that can never be got and a use that can never happen, as when the only way to it is a
  door it opens.
- **Collectables** (phase 16, milestone 8): kinds of collectable (a name, a sprite, whether
  it comes back each time its scene starts, and an On collect script) in Game settings'
  **Collectables**, and the ones placed on the canvas with **New collectable** (row 46).
- **Platformers**: in a platformer scene **Walls** offers three brushes: Wall, One-way
  (drawn as an orange plank) and Ladder (green rails). Clicking a cell of the brush's kind
  rubs it out, and a stroke that starts that way rubs out only that kind. Changing the kind
  to another one turns one-way and ladder cells back into open ones, and says so (Undo
  brings them back). Game settings show the jump height, gravity and fastest fall once the
  game has a platformer scene, and **Run while holding** (nothing, B, C or D) with the run
  speed once a button is picked.
- **Inspector**: the scene (name, background, delete; not the start scene), an actor (name,
  sprite, position, facing, solid, visible, its shades (as drawn, a silhouette, other shades,
  or a flash), how it moves (stays put, wanders, follows the player, patrols, flies or zigzags
  round the screen) and its speed (and a zigzag's sway),
  its group and what runs its "when hit" (checkboxes: the player, groups 1-3), and what it says
  when talked to, in boxes split
  at blank lines, each shown under it as the console draws it ("On the console":
  `gc_studio::engine::textbox_page`, in capitals and the engine's font, checked against the
  emulator pixel for pixel by `gc-studio/tests/text.rs`) or why it doesn't fit), a trigger (position, size, the scene
  it leads to and the arrival point; a default name such as "Trigger 1" becomes "Door to
  <scene>" and follows it, a name of the user's own stays; one that leads somewhere is headed
  Door, with Delete door, and the canvas tags it with where it leads), the start (position,
  facing). Delete actor, Delete trigger (or door), Delete sprite and Delete background sit
  beside the heading, above the folding sections. A new actor is named after its sprite ("Old
  man", "Old man 2"), and the name follows a new sprite unless it was typed. The plain "it says" box
  and "leads to" stay for the simple cases; anything more is in the scripts below them.
- **Scripts**, in the inspector of an actor (when talked to, at the start, every tick, when
  hit, when an animation ends), a
  trigger (on entering, on leaving) and the scene (on entering, every tick, when the player is
  hit, with the groups that hit it above): one line per
  event, indented under If, Else and Repeat. Click a line to open its form; "..." moves,
  duplicates, copies, pastes after, disables or deletes it; **+ Event** adds one from a menu
  (Text, Control, Variables, Actors, Scene, Input, Sound, Save, Other). Actors: besides
  moving, facing, showing and hiding, play an animation (optionally waiting for it to end),
  back to idle and walk, wait for an animation's signal, change shades, set speed, launch a
  projectile (a sprite, a direction or the way it faces, speed, its group, optionally
  disappearing after some ticks), remove. Sound: play music,
  stop the music, play a sound effect (from `music/` and `sounds/`). Save: save the game, load
  the save, if there's a save (then and else), erase the save, show the password, enter a
  password (then if it's right, else). Variable dropdowns end with
  "+ New variable" (or flag), named right there. Move to and Move by have **Stop at walls**; Show text has **Where** (the bottom or the top of the screen); Go to a scene has a **Transition** (a cut, a fade through black or a white flash); Shake the screen has ticks and pixels; When a button is pressed has a button and its own events under Do (Forget a button undoes it); Ask for a number has a question, From and To and the variable it goes in; Ask a question has 2-4 answers (**+ Answer**, **Remove**; three or four share lines, so each is checked against 13 characters). Text checks each box as the build does;
  `{$name}` prints a variable: typed and shown by name, stored by id (`expr::text_ids`).
- **Expressions**: numbers, names, `+ - * / %`, `== != < <= > >=`, `and or not` (or `&& || !`),
  `min(a, b) max(a, b) abs(a) rnd(n)`, `true false`, and actors' `x y direction visible`
  (`player.x`, `self.y`, `old_man.x`).
- **Variables** (left): the game's numbers, flags and constants, with a name, a starting
  value, a description and how often each is used (hover for where). **saved** puts one in
  the save (the Save events); **password** puts one in the password (shown above the list as
  its length in characters, without changing the save layout); **+ Range** keeps a number between two values, so a saved one
  takes fewer bits ("Saved: 16 of 472 bits" above the list). Changing what's saved raises the
  layout version, so older saves read as no save, and ticking "saved" in a game with program
  id 0000 gives it an id of its own. Renaming is safe;
  deleting one that is used asks first and lists where. A scene's variables (reset on
  entering it) and an actor's (up to 4) are in their inspectors.
- **Scripts** (left, **+ Script**): scripts any script can call (Control > Call a script),
  with up to 4 parameters, which are variables inside the script.
- **New sprite** (left, **+ Sprite**): a name; a size (8x8, 16x16, 16x24, 24x32, 32x32, or
  another up to 64 each way); a kind: **Character** (`idle` with one frame and `walk` with
  four, each facing down, up and right, mirrored for left; the origin at the feet, a hitbox
  over them), **Object** (`idle`, one frame, every way) or **Projectile** (`idle`, two
  frames looping, the origin in the middle); and for a Character **Start from a figure to
  draw over**, a plain figure in the light shade drawn from shapes, standing and walking.
  **Create** opens it in Draw on its first frame with the pencil and the darkest shade;
  **Import a picture instead...** goes to the import window. Its picture is the editor's
  (`"layout": "frames"`): a row for each animation and facing, a frame in each cell, written
  again whenever frames are added, deleted or moved (each frame its own cell, so Duplicate,
  a new animation and a new facing are copies to draw on). **+ Frame** adds a blank frame.
  An imported PNG keeps its layout until **Tidy the picture** (every frame looks the same).
  **Draw** shows the canvas with the preview beside it; **Animate** shows the frame with its
  origin to click, the hitbox to drag (inside it, or its corner handle) and the preview. In
  Draw, the **Origin and hitbox** tool (key H, sprites only) drags the origin (the hitbox moves with it), the hitbox (inside it) or its size (its
  corner, a handle); each drag is one undo step. **Game settings** chooses the player's
  sprite.
- **The timeline** (a sprite's frames, each as wide as it lasts): click to pick a frame,
  Shift- or Ctrl-click to pick several; drag one to move it (a gold line shows where it
  lands), **Alt-drag** to copy it (a picture of its own in pictures the editor lays out),
  **Alt-Shift-drag** to put a linked copy: the same place in the picture, so drawing on one
  draws on both, marked "= n" with a gold line (the walk's middle step used twice). Drag a
  frame's right edge to set how long it lasts (4 pixels a tick); with several picked, all of
  them. A linked frame's inspector says so and offers **Unlink**. Frames that share a place
  stay linked when the editor lays the picture out again; a new animation or facing made from
  existing frames gets copies of its own. **Make left from right** (an animation facing
  right, mirrored for left) adds a left facing of its own, each right frame flipped with its
  origin; **Start ... as a copy of** another facing copies that facing's frames into this
  one (links kept). The picture to pick cells from is shown only for pictures the editor
  doesn't lay out.
- **Walking in a scene** (under the preview, in Draw and Animate): the sprite in a scene (its
  background, walls and kind; the start scene at first), over a background alone, or plain,
  at actual size. Click it and the arrow keys walk it as the engine walks the player
  (`src/walk.rs` copies `move_player`, `move_platform`, `fall` and the animation steps). Top-
  down: walk while an arrow is held, idle after, facing the last way held (right over left,
  left and right over up and down), left drawn mirrored unless the animation has left frames
  of its own, at the game's speed, kept inside the scene and out of solid cells, the screen
  following it. A shmup's player moves so but keeps its facing (its shots aren't shown). A
  platformer's walks left and right, jumps with Space (A; letting go early jumps lower), falls
  with the game's physics (`player.platform`), lands on one-way cells and ladder tops, drops
  through one-way cells with Down and Space, runs with Shift when the game has a run button
  (whichever button it is), and climbs ladders with Up and Down, playing jump, fall (else
  jump), run (else walk) and climb. It starts in the
  middle of the first screen, or the nearest place clear of walls. A line says what it shows
  ("Walking right: walk, frame 2", "Jumping, facing right"). **Back to the middle** starts it
  again; **Walk it on the console** builds a small cart (a new project's, its one scene
  showing that background, with the scene's walls, kind and the game's platformer physics if
  a scene was chosen; the sprite as the player, frame events left out) and plays it as Play
  does; Stop comes back to the sprite.
- **Sprites** (left): import a PNG sheet (asked for the frame size; every cell
  with something drawn becomes a frame of `idle`) or an Aseprite file (tags become animations;
  `walk_down`, `walk_up` and `walk_side` make one `walk` with three facings; durations are
  kept, in ticks). A sprite's view: its animations (+ Animation, rename, how it plays: loop,
  ping-pong, once with what it goes on to (Then), or once holding the last frame; delete),
  the facing layout (one set, right mirrored for left, or down, up and right, with an optional
  left set of its own) and a tab per set; the selected frame large, with the origin (red
  cross, set by clicking) and the hitbox (yellow), and the frame before it as an onion skin;
  the preview at true speed, actual size and 3x, mirrored to check facing left; the timeline,
  each frame as wide as it lasts; and the picture, where clicking a cell (or an Aseprite
  frame) adds it after the selected frame. The inspector has the name, the picture (Replace
  picture... keeps the frames), the shades, the hitbox, the ROM cost and where the sprite is
  used, and the selected frame's duration (ticks and ms), origin, place in the picture, what
  happens when it shows (+ Sound, + Signal, + Shades: a sound effect, a signal scripts can
  wait for, a flash or other shades), move, duplicate and delete. Renaming an animation
  updates actors that start in it and animations that go on to it.
- **Draw** (a sprite's view, by the facing tabs; a background's view is always the editor):
  the pixel editor. Its tools in a column at the left: Pencil, Eraser, Line, Rectangle,
  Ellipse, Fill, Pick a shade, Select, Stamp, Terrain brush, Pattern fill and Pattern brush
  (keys B, E, L, U and U again, G, I, M, T and T again, P and P again), the four shades under them (keys 1-4; shade 0 is see-through in sprites;
  a right-click sets the second shade, X swaps them). The bar above shows the chosen tool's
  settings: **Brush**: size 1-3 (keys [ and ]; a 2-pixel
  brush reaches right and down), **Pixel-perfect** (a 1-pixel pencil or eraser stroke drops
  the corner of each L), **Filled** rectangles and ellipses, **Dither** with a second shade
  (key D: a checker lined up on the picture, for every tool but the eraser, fills too) and
  **Mirror left-right** (Shift+M) and **top-bottom**, about the middle of the frame or
  background (the axes drawn in blue). In the **Transform** menu, **Rotate right** and **left** turn the selection a
  quarter about its middle (or a square frame), **Outline** draws the chosen shade round
  anything not shade 0, and **Replace shade** ... **with the chosen one** works in the
  selection, the frame, or a sprite's every frame. In the **...** menu, LCD colours (on at first; not saved)
  shows every picture in the editor in the LCD's greens or, unticked, in greys
  (`images::shade`, read by every texture made; textures follow it). Zoom (fits unless set), a pixel grid and a
  tile grid every so many pixels, and for a sprite the frames before and after as an onion
  skin (red before, blue after). Select drags out a rectangle; dragging inside it moves what
  it holds (Ctrl-drag copies it); Copy (Ctrl+C) and Ctrl+X keep its pixels in the editor's
  memory (egui temp data, so they outlive the view) and put a line of text on the system
  clipboard, and Paste (Ctrl+V, a paste of that text) puts them in any frame, sprite or
  background, at the top-left or the selection's, selected; a picture copied in another
  program afterwards replaces the text, so Ctrl+V opens the import window instead. Flip
  left-right, Flip top-bottom and Shift (a pixel, round
  the edge) work on the selection or the whole frame. A sprite draws on its selected frame's
  rectangle of the picture. Every change is saved into the PNG as it happens, so other tools
  still open it: each shade keeps the colour the picture had for it (or a grey), and the
  import settings pin the four colours to their shades (a picture of more colours becomes
  one of four). A stroke, a shape or a move is one undo step. An Aseprite sprite is drawn in
  Aseprite.
- **Pictures from other programs** (`src/outside.rs`): while a project is open from a
  folder, a thread looks at its pictures (PNG and Aseprite) and JSON files (scenes, sprites,
  backgrounds, music, scripts, project.json: those the project has) twice a second (each
  one's time and size) and wakes the window when one changes; one another program has saved
  reloads: a step Undo takes back, a notice saying so (and that unsaved changes to it were
  replaced, if there were any). A JSON file that doesn't parse (saved half-done) is left as
  it was, a warning naming it, until it's saved again. A reload
  doesn't make the project unsaved: the folder already has it. **Open in another program**
  (a PNG sprite or background) opens it with the program the system opens PNGs with; **Open
  in Aseprite** (an Aseprite sprite) opens it in Aseprite, found where it installs (and
  Steam's), on the PATH, or chosen once and kept in the settings. Both need the project saved,
  the picture included. **Make it a studio sprite** turns an Aseprite sprite into one drawn
  here: its frames, converted to shades as the build converts them, in a PNG beside it that
  the editor lays out, with the animations, origins, durations and frame events kept; the
  Aseprite file stays in the folder, unused.
- **The import window** opens for a PNG or JPEG background, a PNG sprite sheet and a pasted
  picture (Ctrl+V: a sprite in a sprite's view, else a background), before anything is added.
  The picture (left) and how the cart shows it (right) change together. **Size** (one screen,
  its own size rounded to 8, or another size up to 2040 in multiples of 8) and **Fit** (Crop
  to fill: drag the frame to move it and its corner to size it, kept in the size's shape;
  Fit with bars, of the **Bars and see-through** shade; Stretch) and **Scaling** (smooth or
  sharp pixels) for backgrounds; the frame size for a sprite sheet. For a picture of more
  than 4 colours: **Shades**, the picture's brightness histogram coloured by shade with three
  marks to drag where shades meet (**Auto**: a quarter of the picture each; **Even**),
  Brightness, Contrast, Gamma, Sharpen, Invert, Dithering (none, ordered, diffusion,
  Atkinson) and its strength, and the starting points **Photo**, **Drawing** and **Pixel
  art**. **Compare** splits the result with the picture at a line you drag. The picture is
  kept as it was and the settings go into its `import`, so **Adjust the picture...** in a
  picture's view opens the window again (Done is one undo step; a background's new size
  refits the collision of scenes using it), and a background's **Replace picture...** opens
  it with the new picture at the background's size. A picture over 4096 pixels is kept
  shrunk to 4096. Drawing on a cropped, scaled or JPEG picture saves the drawn shades as a
  PNG with no settings but the colours.
- **A background's view** is the canvas with an inspector on the right (name, picture,
  shades, size and ROM, the scenes using it, Delete). **+ Background** asks for a name, the
  screens across and down (up to 10x12; 200x160 each) and the shade to fill it with, and
  opens the new picture (a PNG of greys) with the pencil and the darkest shade; **Import a
  picture instead...** goes to the import window. The wheel and the zoom gesture zoom about
  the pointer (the wheel pans when the picture is larger than the view); the middle button or
  Space-drag pans; **Fit** fits it again, below 1x for a large background, beside the stamp
  palette's room (156 pixels, three cards) whatever the tool, so choosing a stamp tool never
  zooms the picture out, and the bar's rows are 24 high whatever the tool (milestone 9). A stroke is drawn
  on the canvas and saved once when the button is let go; only the changed 256-pixel blocks
  of the texture are rebuilt. **Make a stamp** turns the selection into `stamps/stamp_N.png`
  (shared by every background and sprite, chosen in the Stamp list, renamed in Stamp name
  (its file becomes `stamps/<name>.png`, spaces as `_`; a name taken is refused; the game's
  stamps and the library's are named from their files alike, `stamps::name_of`: "Big tree",
  runs of spaces as one), drawn centred on the
  pointer with a ghost of it); **Pattern fill** fills an area with the stamp, lined up from
  the picture's top-left; the **Pattern brush** paints with it as a ground pattern, sizes 1,
  2, 3, 8 and 16 (keys [ and ], a square outline under the pointer), each pixel the
  pattern's for its place (`stamps::pattern_at`: tiled from the top-left, a variant a tile
  by its place, see-through pixels left alone), so strokes meet a fill and each other
  seamlessly; it paints no walls, and Snap is hidden for both. The **Terrain brush** paints
  a terrain (a stamp marked `terrain`, `docs/studio.md`) cell by cell, a drag through every
  cell between (`stamps::terrain_line`), each cell and those round it drawn to fit
  (`stamps::paint_terrain`), with **Paint** or **Erase** (its ground put back, refused
  without one) and the cell outlined under the pointer; its palette shows only terrains,
  the other tools' none. **New terrain...** at the top of the terrain brush's palette makes one
  from a pattern and a rim (`stamps::make_terrain`, a port of the library's `terrain_sheet`,
  so the pieces always line up): a dialog with its name, **Middle** (a ground stamp),
  **Edge** (`stamps::Edge`: the library's looks, Outlined, Soft, Plain, Ragged, Shore, Leafy,
  Fringe, Trimmed and Deep), **Cells** (8 or 16), **Ground** and **Solid**, previewed painted
  on its ground; **Make it** adds it, its ground brought in, one undo step
  (`stamps::add_terrain`). A game's stamp whose picture is a 5x3 sheet has a **Terrain**
  switch (ticked, the terrain brush takes it up) and, as a terrain, a **Ground** of the
  stamps that paint every pixel (its own set's first); a library terrain shows its ground,
  brought in with it by the first stroke. Save to My library takes a terrain's ground too.
  With the terrain brush, the game's own terrain's name, Save to My library and Delete
  terrain are in a **...** menu (More for this terrain), off the bar. The second tool on a
  key says so in its hint: "Terrain brush (T again)", `paint_ui::tool_tip`.
  A terrain's walls (**Solid**, for the game's own) go into the scene shown as it's painted
  (**Paint its walls into**, `stamps::terrain_marks`), opened where it's erased. With Pattern
  fill or the pattern brush on, the palette puts each set's grounds (`stamps::is_ground`:
  not terrains, every pixel painted) first and the sets without any (the objects) last. **Screens** draws dashed lines at the screens' edges; **Show the
  walls of** a scene draws its walls in red on an 8-pixel grid, and **Walls from the
  picture** makes that scene's walls from the cells at least half of the chosen shade (one
  undo step). A picture of more than four colours, or one cropped or scaled, is shown as the
  cart shows it and can't be drawn on until **Turn it into shades**, which saves the shades
  as `<name>.png` and keeps the picture as `<name>-original.<ext>`.
- **Animated areas** (a background's inspector): select part of the picture and **Animate
  this area**. It becomes a sprite of kind `area` (listed under its background, not with the
  sprites) whose first frame is the picture there, and the canvas draws its frame over the
  background (shade 0 shows it through), with the onion skin and every tool. Below, its
  frames are a timeline, each as wide as it lasts: **+ Frame** copies the frame after
  itself, **Delete frame**, dragging a frame (a line where it will go) or **Earlier** and
  **Later** reorder, **Lasts** sets the ticks, and
  the area plays beside it over its background. **Plays in**: every scene using the
  background (the area is kept in the background's `animatedAreas`, and the compiler adds it
  to each of them) or only one of them (it moves to that scene's `animatedAreas`). The
  inspector shows its size, frames, the actor slot it takes and the DMA bytes and changes a
  second; **Back to the background** returns to drawing it, where areas are outlined. The
  scene canvas plays every area at true speed, and the scene's inspector counts its actor
  slots (the player, actors and areas, of 16). Deleting a background deletes its areas.
- **Backgrounds** (left, **+ Background**): 200x160, or larger (in multiples of 8, up to 2040 each way) for a scene that scrolls, once the import settings crop and scale the picture; the scene canvas, its walls and the world view take the background's size, and changing a scene's background fits its collision to it. Shown as the file has it beside how
  the cart shows it. **Shades**: a picture of up to 4 colours maps each colour to a shade,
  which can be changed (the colours swap); a picture of more colours lists its adjustments,
  changed in the import window. Sprites have the same settings. A sprite or background that's used
  can't be deleted; the message says where it's used.
- **Music** and **Sounds** (left, **+ Music**, **+ Sound**): new music is a lead over a bass
  line, 16 rows; a new sound effect starts from a preset (Blip, a rising blip; Jump; Coin;
  Hit and Explosion on the noise channel; Menu), and opens in the piano roll (effects have
  no score). The tracker has a row per step and a
  column per channel (music: Tone 1, Tone 2, then Noise, added with **+ Channel**; an effect:
  the channel it takes from the music). A cell is text: `C4 lead` (a note and its
  instrument), `C4` (the channel's last instrument), `off`, or `-` to hold. Mistakes turn
  red, with the compiler's message above the grid and on hover. Down and Enter go to the next
  row (adding one at the end), Up to the one before; right-click a row number to preview from it, insert or
  delete a row. **Ticks per row** sets the speed (shown in ms and beats a minute); music can
  loop. **Instruments**: pick one; rename it (its rows follow), delete it (once no row names
  it), draw its waveform (32 steps, -8 to 7; presets Square, Pulse, Triangle, Saw, Sine) and
  its volume envelope (a level 0-31 a tick, the last held; its length; presets) with the
  mouse, a stroke an undo step. A sound effect can be **a recording** instead (Use a
  recording...: a WAV file, kept in `sounds/`; Use notes instead goes back). **Preview**
  plays it through the speakers as the game will: the editor builds a small cart that plays
  it as it starts and runs it in the emulator under the BIOS. The first Preview or Play of a
  session takes about two seconds to start; later ones under a second, as the console's
  start up to the BIOS menu is kept and reused. Edits to music are heard while it plays
  (`Preview::update`): when the music (or Mute and Solo) changes, the new version's cart is
  built and started on a thread of its own (so the window, and the sound, never wait for
  it), silently, a few rows ahead of the playhead (as many as the last start-up took, with a
  quarter to spare; a loop's rows turned round to start there, `preview_project_at`), plays
  until its first row change and waits; the one playing hands
  over as it starts that row, the frame after coming from the new console, so the music goes
  on, changed, without a gap or a jump (a start-up slower than the estimate takes over at
  once, a row or two back). Edits made meanwhile are taken by the one after. An effect, or
  music played from a recording, plays what you last previewed (press it
  again after a change). While it plays, a ▶ marks the row playing, read from the sound
  driver's player in the console's RAM, and the tracker scrolls to follow it. **Preview from
  here** (right-click a row number) starts at that row: each channel keeps the instrument
  in use there and starts again a note still sounding; music that loops plays the rows
  before at the end, as it would. It stops when you leave the view or press Play.
  **Mute** and **Solo** (M and S for each channel of music, beside the view tabs; not saved):
  Preview leaves muted channels silent (their rows emptied in the cart, so they keep time)
  and, with any soloed, plays only those; changing them while it plays is heard as an edit
  is. **Metronome** (beside Preview, for music; kept from file to file):
  Preview clicks on every beat of the score's meter, higher on a bar's first, in the editor
  only. The console runs a frame at a time (`Console::advance_with`); after each, a row
  that has just started on a beat puts a click (`preview::click`, 30 ms dying away in 6)
  from that frame's first sample, so the clicks keep time with the notes the engine plays.
  It can be turned on and off while Preview plays. **Loop selection** (beside it; kept
  from file to file too): Preview plays the rows from the first note selected (on the score
  or in the piano roll: they share the selection and the cursor) to the end of the last, over
  and over, or, with none selected, the bar the cursor is in (`MusicUi::loop_range`), shaded
  on the score and in the roll. The preview cart gets only those rows, set
  to loop (`music::loop_rows`: `start_at`, so the instrument and a held note carry in, then
  cut; a channel with nothing sounding at the start begins with `off`, so its last note
  doesn't ring into it). Turning it on or off while Preview plays plays again, and so does
  selecting notes outside the loop playing (or moving the cursor to a bar outside it): the loop
  starts again on the new rows (`MusicUi::looped` keeps the rows playing). Notes selected,
  written or changed inside it leave the loop where it is, so it can be worked on as it
  plays (the edits heard as above).
- **The piano** (under the rows, C2 to C7): a key held down sounds the instrument being
  edited on the channel chosen (an effect's own channel) until it's let go, and at least a
  quarter of a second; while Preview plays it sounds along with it (as do notes written,
  clicked or moved on the score and in the roll). It doesn't wait for the emulator:
  `src/synth.rs` works out the chip's channels in the editor (`gc_core`'s `Audio` can't be
  stepped alone), following its rules: a tone steps through its 32-step wave every n - 1
  ticks of the 5 MHz clock, noise steps a 15-bit LFSR, each adds step x level, a sample is
  the mean over its time, scaled as the chip does, and the envelope moves a level a tick, as
  the driver sets it. The note replaces what's queued for the speakers, which wait only 5 ms
  before playing (Preview's steady stream waits 50), and the synth stays at most 30 ms ahead.
  While Preview plays, the key each channel is sounding lights in its colour (not the muted
  ones).
- **A MIDI keyboard** (`src/midi_in.rs`, through `midir`; MIDI keyboard beside the piano):
  the first one found, looked for again every 2 seconds while none is connected (so one
  plugged in later is found, and one unplugged let go), one chosen by name, or None. Note on
  and note off are read on any channel (a note on of velocity 0 is a note off); the velocity
  is not, since the loudness is the instrument's envelope. `midir` calls back on a thread of
  its own, which sends the key down a channel and asks for a repaint; the piano takes them
  each frame. A key sounds as a held piano key does; of keys held, the last pressed sounds,
  and letting it go goes back to one still held. Writing on the score, each key pressed is
  written at the cursor, as from the piano (one the chip can't play is neither sounded nor
  written). Keys played away from the Music view are dropped.
- **Recording** (Record, beside Loop selection): Preview plays (it starts if it's off) and
  each key played on the piano, the MIDI keyboard or the keyboard as a piano is written on
  the piano's channel, with the instrument being edited, from the row playing when it was
  pressed to the row playing when it was let go (or another key was pressed: a channel plays
  one note), both snapped to the piano roll's Snap to. A key held over the loop's end runs
  to the end. Preview doesn't stop for the keys while recording: the piano's synth is mixed
  into its samples, so the two share the one output queue. A take (from Record on to off, or
  Preview stopping) is one undo step.
- **The keyboard as a piano** (Keyboard as piano, beside MIDI keyboard; off by default,
  since it takes the letters): the home row A S D F G H J K L ; plays the white keys and W E
  T Y U O P the black ones, an octave and a half from C ("A is C4" beside it), as in
  trackers; Z and X move the octave (A from C2 to C6). The keys go the same way as a MIDI
  keyboard's: held, they sound; of keys held the last sounds; writing on the score, each is
  written at the cursor, and the score's own letters are off while it's on (so B and C write
  nothing). The piano shows each key's letter. A text field being typed in (a tracker cell,
  say) keeps the letters, keys with Ctrl, Alt or Shift are left alone (Shift and a letter
  is still a chord), and keys held are let go when it's turned off or the window loses
  focus. It stays on from one music file to the next.
- **The piano roll** (the Piano roll tab above the rows; Tracker goes back): time across, a
  column a row, and pitch up and down (C2 to C7). The piano's channel is the one edited, in
  its colour; the others are shown faintly. Click an empty place to add a note there, as long
  as **New notes last** and played by the instrument being edited; drag a note to move it
  (a white outline shows where it will go); drag its right end to lengthen or shorten it;
  right-click it to delete it. Each is one undo step, and a note added or moved sounds.
  Click a note to select it (outlined; Shift-click adds or takes one away); the selection is
  the score's, which Loop selection uses, and a click on an empty place clears it and puts
  the score's cursor there. Dragging a selected note moves every note selected on that
  channel together (`roll::move_notes`). **Snap to** (Rows, Half beats, Beats, Bars, from the
  file's meter) puts a click's note on the place at or before it, a moved note's start on the
  nearest place and a dragged end on the nearest; the beat and bar lines follow the meter.
  **Zoom** (- and +, or Ctrl and the wheel) widens or narrows the rows, a quarter to four times.
  Notes come from the rows (`src/roll.rs`): a note row starts one, `-` and empty rows hold
  it, `off`, the next note or the end end it. Written back, a note is its row (the instrument
  named where it changes or where the file named it), holds, and `off` after it unless
  another note starts there; a note put over others removes those starting under it and cuts
  short one running into it. The tracker shows exactly what the roll wrote.
- **The score** (the Score tab, the first view of music; the view chosen stays as files
  change): a stave for each channel, in lines that wrap to the view's width (whole bars a
  line, the clef and key on each, the time signature on the first, every line but the last
  stretched across; a tie running into the next line goes to its end), with a bar of room after the
  end to write into. `src/score.rs` turns a channel's rows into
  symbols: a note row and its holds are one note, `off` and empty rows are rests, each cut at
  the bar lines and written as the longest note values that fit (tied), starting on a
  multiple of their length or a beat and not crossing a beat unless a beat long or more; an
  empty bar is a whole-bar rest. The meter is the file's `meter` (`Meter::of`; 4/4 when it
  has none), chosen beside Ticks per row from 4/4, 3/4, 2/4, 5/4, 6/8, 9/8 and 12/8 (a row
  stays a sixteenth; 6 rows a beat is a dotted quarter); the piano roll's lines, Snap to, Loop
  selection's bar and the metronome follow it. The key is the file's `key` (sharps, flats
  negative), chosen beside it by name (G major / E minor, 1 sharp): the key signature is drawn
  after the clef (a third lower in the bass), notes are spelled in it (`score::spell`: its own
  notes as it has them, other black keys sharp in sharp keys and flat in flat keys), letters
  typed and places clicked are its notes (F is F# in G major), and MIDI files carry both
  (their first time and key signatures, imported and exported). The game ignores both. The clef is treble or bass from the channel's mean pitch; Noise is
  one line, each instrument a drum at its own height (the lowest-pitched lowest), named
  above it from the top. `src/score_ui.rs` paints it with Bravura (SMuFL glyphs, SIL Open
  Font License, unmodified in `fonts/` with its licence): clef, time signature, noteheads,
  stems, flags, beams within a beat (flat, a level for each halving), dots, ties, ledger
  lines, and sharps, flats and naturals against the key (once a bar). Notes take their instrument's
  colour, red where the chip can't play them; spacing follows the notes' lengths, the same in
  every stave so beats line up. While Preview plays, a line marks the row playing and the
  score scrolls to follow it.
- **Writing on the score.** A click gives the score the keyboard and puts the cursor there;
  **Write notes** (N) starts writing, and while writing the score keeps the keyboard unless a
  field is typed in. The palette (Whole, Half, Quarter, Eighth, 16th, Dotted; keys 1-5 and
  `.`) sets the length; A-G write that note at the cursor in the octave nearest the note
  before (the stave's middle C, or C3 on a bass stave, if none), with the instrument being
  edited, and the cursor moves on by the length; 0 or **Rest** makes a rest there. The note
  written is selected: Up and Down move it a semitone, Ctrl+Up and Ctrl+Down an octave.
  Shift and a letter adds a note just above the last on the other tone channel, if nothing
  sounds there then ("Both tone channels are busy here" if something does). Alt+Up and
  Alt+Down move the cursor to the stave above or below, which also picks that stave's
  instrument (the one in use at the cursor); Left and Right move it by the length, Home to
  the start. Writing, a click writes a note at the pointer's place (its natural note; on
  Noise, the drum at that height), snapped to the length, and a piano key pressed is
  written at the cursor. Not writing, a click on a note selects it (Shift-click: every note
  on the stave from the first selected, Ctrl+A every note), and Delete makes rests of them.
  Ctrl+X, Ctrl+C and Ctrl+V cut, copy and paste them (`roll::Clip`): copied, the notes keep
  their staves (counted from the first) and the gaps between them, and go to the system's
  clipboard as JSON text (`"format": "gcs-notes"`), so they paste into other music too.
  Pasted at the cursor, the first stave copied goes on the cursor's stave and the rest below
  it; the rows the notes cover there become a rest first (a note running in is cut short),
  then take the notes, which are selected, with the cursor after them. An instrument the
  file doesn't have becomes the one being edited. Too few staves below, or text that isn't
  notes, is refused with a message. Cut is a copy and a Delete. Ctrl+D (Duplicate bar)
  plays the bars holding the selection, or the cursor's bar, twice (`roll::duplicate`): a
  copy goes in straight after them on every stave, and what followed moves along. A note
  held into the bars starts again at the copy's start; one held past their end is cut
  there in the copy and goes on after it, starting again. The cursor goes to the copy.
  **Plays** (at the end of the palette, greyed with nothing selected, so the score never
  jumps) shows the selection's instrument, or Mixed, and picking one gives it to every note
  selected (`roll::set_instrument`): the rows name it where it changes, and the notes after
  the selection keep theirs, named again where needed.
  Dragging a note (writing or not) moves it, with the notes selected if it's one of them:
  up and down by the stave's places (a natural note, the same change in semitones for
  every note; Noise's notes don't change pitch), left and right by the palette's note value,
  never before the start. Hollow noteheads show where they'd go and the grabbed note sounds
  as its pitch changes; on release they move (`roll::move_notes`: notes where they land go,
  one running in is cut short, the rows they left are rests), as one undo step, and stay
  selected.
  Each change is one undo step; a note written or moved sounds. The edits are `roll.rs`'s:
  `add` (a note over others removes those starting under it and cuts short one running in),
  `clear` (a rest, the rows growing to reach it), `free`, `transpose` and `delete_at`.
- **MIDI files** (`src/midi.rs`). **From a MIDI file...** in the New music dialog reads a
  Standard MIDI File (format 0 or 1, beats not SMPTE time; running status, note-ons of
  velocity 0 as offs) and opens **Import a MIDI file**: each track's notes on each MIDI
  channel are a source, and Tone 1, Tone 2 and Noise each play one (or nothing). It picks
  the two highest melodic sources for the tone channels (the higher on Tone 1) and the
  channel-10 drums for Noise. The import quantises to rows (4 a beat), takes the whole ticks
  a row nearest the first tempo, keeps one note a row (a chord's highest; drums the lowest,
  so the kick wins), cuts a note short where the next begins, moves notes below the chip's
  range up by octaves, makes notes shorter than a row a row long, names drums by General
  MIDI's map (kick, snare, hat, tom, crash, perc, each a noise instrument at its own pitch)
  and rounds the length up to a bar. **Quantise to** puts starts and ends on sixteenths (a
  row), eighths or beats (`Options::grid`); the **drum map** lists each General MIDI drum the
  Noise source plays (its name and hits) and what it becomes, any of the noise instruments or
  Left out (`Options::drum`). **Into** makes new music or puts the tune in music that's there
  (`midi::merge`): replacing the channels picked, or after the end, the other channels kept;
  instruments it lacks are added, its own keep their sound, and it keeps its speed, meter
  and key (listed when they differ); one undo step. The window lists what changes, live as
  the choices change: the tempo, tempo changes ignored, a meter the editor doesn't offer,
  chords cut, drum hits at once or left out by the map, notes moved, notes made longer. **Export MIDI...** (in each music or effect)
  writes a format 1 file, 96 ticks a beat at the tune's tempo, a track a channel (Noise on
  channel 10, drums by their instrument's name), which imports back row for row.
- **Export** writes the cart to `build/<cart name>.tgc` in the project folder, as
  `gcs studio build` does; a project not saved yet asks where to put it. Enter in a New
  dialog's name field is Create.
- **Play**: arrows for the D-pad, Z for A, X for B, C for C, V for D, Enter for Pause; the
  mouse on the screen is the stylus.
- **Play here** (a scene's tools): the player follows the pointer, faintly; a click plays
  the game from that scene with the player standing there. It builds a copy of the project
  with the start moved, so the game's start and the undo history don't change. Stop goes
  back to the scene. While Play here is picked, **Start with:** under the tools sets
  starting values: **+ Starting value** picks one of the game's variables or the scene's,
  and the copy starts it there (`model::with_starting_values`, within its min and max). The
  values stay from scene to scene for the session.
- **The budget meters** (the status bar's right end): how full the cart's limited spaces are: code (the
  engine and the game's tables share 16 KiB), cart banks (pictures, recordings, and the data
  banks scripts and scenes are packed into), number variables (the game's
  plus the most any scene has) and flags. Amber from 75%, red from 90%; hover for what each
  holds, with the figures. Code's colour counts only the game's part (`Usage::engine`, the engine's own bytes to
  `engine_end`, is left out), so a new game's 12 of 16 KiB is green, not amber. The project is built again 0.4 s after the last edit, so the meters and the build
  problems follow the edits; after a failed build the meters keep the last good numbers.
  **Save data** counts the saved variables' bits. The per-scene DMA meter comes with the
  hardware calibration (phase 2).
- **Live watch**: while the game plays, the game's variables are beside the screen with their
  values now, read from RAM at the addresses in the build's map, then, under **In** and the
  scene's name, the variables of the scene playing and of its actors ("Guard: steps"). The
  scene playing is told from the engine's `cur_scene` (the map's `playing`). Type a number or
  tick a flag and it's written into the game's RAM at once.
- **Script trace**, under the watch: each event as it starts, newest first, with where it is
  (scene, actor or trigger, or custom script), the same event again in a row counted (×12).
  While it's open, a breakpoint at the VM's fetch (`vm_next`, from the map) stops the
  emulator at each opcode; one whose script PC (rr12) is an event's address in its thread's
  bank (rr14's record) is that event starting. Closed, the breakpoint goes, and the game
  runs at full speed. Open from the start, it catches the first scene's events.

### The library, the shelf and props (phase 23)

The library is built into the editor (`build.rs` includes `library/`; `src/library.rs` lists
it and adds an asset to a project as copies, with what it needs, renaming names, ids and
files that are taken). The kits' sprites come from it. What it has (phase 23, done 2026-12-18):

- **The Library view** (milestone 3, `src/library_ui.rs`, `src/app/library_view.rs`), under
  Variables in the sidebar, in the View menu and in Go to anything. Cards under their
  headings (Characters, Enemies, Objects, Collectables, Effects, Actors, Backgrounds, Stamps,
  Scene templates), narrowed by a heading, a tag and a search of names, headings and tags; a card
  plays its walk while the pointer is on it. A card clicked opens the asset beside the cards:
  a sprite's every animation playing in each facing, its size, frames and the bytes it costs
  once an actor uses it; a background's size and bytes; a stamp set's stamps, with where
  they're used (a background's Stamp tool, Pattern fill or Terrain brush) in place of Add to
  game, as painting with one brings it in (milestone 9); a scene
  template at twice its size with its walls over it. **Add to game** (one undo step; the view
  stays open, and a scene template opens once added) and, for a sprite, **Add and place in**
  the scene last open: an actor on free floor (`model::free_spot`: clear across its width,
  with room in front to talk to it), the scene opened with the actor chosen. Adding what the
  game has on the shelf takes the shelf's copy off it instead of copying it again. The budget line says adding changes nothing until something uses it, and the
  image banks the game uses. **Put on the shelf** copies it (and what it needs) into the
  project, on the shelf.
- **The shelf** (milestone 3a, `src/shelf.rs`). Shelved things stay in their kinds' lists in
  the sidebar, marked with a box, with **Add to game** in their menu; **Take out of game**
  in a row's menu puts one on the shelf, refused while something uses it ("It's used by
  Room: Old man"). Each move is one undo step and keeps the files. (Strips of cards above
  the lists came first and were taken out on 2026-12-18: each kind's + offers the
  libraries' instead, below.) Choosing a shelved asset anywhere (an actor's sprite, a
  song an event plays) adds it to the game in the same step (`shelf::settle`, run by
  `History::apply`), so the game never names something shelved unless its files were
  changed outside; then the problem names it ("Old man is on the shelf") with **Add Old man
  to game** under it. An imported picture (PNG, JPEG or Aseprite; picked, pasted or
  dropped) lands on the shelf and its view opens, its row chosen. A shelved scene is dimmed
  in the World view with "on the shelf" under its name, and its inspector says so with
  **Add to game**; when a change brings something off the shelf (`History::unshelved`), a
  notice says "Village came off the shelf" (milestone 9). Stamps are
  never shelved: the Stamp tool's palette (milestone 5a, `src/stamps.rs`) has the
  library's stamps the game hasn't got under their sets (Library · Cave), and the first
  stroke with one copies it into `stamps/` (the same undo step). A stamp's walls
  (`stamps/<name>.json`, `docs/studio.md`) are painted into the scene shown over the
  background (**Show the walls of**) as it's stamped, in the same step, unless **Paint its
  walls into** is unticked; **Stamp walls** shows them and, for the game's stamps, changes
  a cell with a click. A stamp's variants (side by side in its PNG, `variants` beside it)
  are painted one a stamp by place (`stamps::variant_at`) unless **Variant** chooses one;
  **Add as a variant** adds a selection of its size, **Remove this variant** takes one out.
- **My library** (milestone 3b, `src/mylib.rs`; the registry in `src/library.rs`, whose keys
  are the studio's ids and `mine:` + My library's). **Save to My library** in a sprite's,
  background's, song's or sound's menu writes it to the folder (`<kind>/<name>/`, its files
  and an `asset.json`), or, for a copy from there, replaces it one revision on; a stamp
  saves from the stamp options, into the My stamps set. Backgrounds with areas are refused
  for now. The folder is shown in the Library view's header, with **Choose folder...**
  (kept in the settings) and **Open folder**; its assets have their own heading there and
  come first under each kind's +, labelled "in My library". A song's or sound's card, and its
  detail in the Library view, play it from a scratch project before it's added. A copy
  whose library has a newer revision is marked in the sidebar, and **Update from My
  library** (or **from the library**) replaces it, keeping its id, name and paths, one
  undo step. `tests/my_library.rs` drives it in the window.
- **Scripts, actors and scenes** (milestone 3c, `src/library.rs`, `src/mylib.rs`). **Save
  to My library** is in a custom script's and a scene's menu, and an actor's inspector has
  it as a button (books). What it uses is saved beside it (`needs`: the sprites, sounds,
  music, backgrounds and scripts its file names; one that came from My library unchanged is
  used as it is there) and the game variables, flags and constants it uses are listed by
  name in its `asset.json` (`variables`). An actor whose scripts name another of its
  scene's things (an actor, a trigger, a scene variable) is refused, naming them. Adding
  one with variables opens the variables dialog first: a row a variable, **Use** one of the
  game's of the same kind or **Make new** (the default: the game's of the same name, else
  new); then what it needs comes with it (each once, a need the game already has a copy of
  reused), every id in the copies is changed to the game's, the ids it defines are kept
  where free and made fresh where not, its local variables' names made free, its events
  numbered afresh: one undo step for the whole. A scene with a door to a scene the game
  hasn't got says so in its notice. Actors are never in a list of their own: the Actors
  heading's + and the Library view's **Actors** heading place one in the scene open (or
  last open), at a free spot, chosen. The studio's library has four actors in `library/actors/` (Key, Locked door,
  Slime that patrols, Shopkeeper), each a `gcs-actor` file and its `asset.json`.
- **A kind's +** (2026-12-18, `src/picker.rs`, `App::picked_in_new`). New scene, script,
  music, sound, sprite and background have, under their form, **Or start from the
  library**: the libraries' cards of that kind in a grid (My library's first), a picture's
  name under it and walking while pointed at, a song's or sound's with its length and Play,
  a script's with what it brings; one clicked is added to the game (through the variables dialog when it uses
  any) and opened, the dialog closed, one undo step; a song's Play is heard there; a card's
  menu has **Put on the shelf**. The
  Actors heading lists the scene open's actors (one clicked is selected; with no scene open
  or none in it, it says so), and its + (**Place an actor**) is the one place to put an actor in the scene open
  (milestone 9): the scene's ready-made kits (Character, Enemy, Key, Locked door, Heart,
  Coin: `scene::actor_kits`, the same as Add to the scene), the libraries' actors as rows
  with their whole names and their `about` line (a library actor named like a kit offered
  is left out), and the library's characters (sprites of category character, not tagged
  `player`), placed saying Hello!. `tests/library.rs` drives New sprite, New scene and
  Place an actor.
- **New game's starters** (2026-12-18, `src/starter.rs`). New game asks what to start from:
  **One room** (the first choice: the walled room and the player, as before), or a game
  from the library that plays at once: **Top-down** (the grass field, the hero, a sword on
  B, a slime and a coin), **Platformer** (the cave, the platformer hero with the jump
  settings, a slime to stomp on and a coin), **Shmup** (the scrolling starfield, the ship
  firing lasers with A, a zigzagging raider and a coin; printing in light ink) and
  **Point-and-click** (the house inside as a point-and-click scene, a villager to tap and a
  key that a tap picks up). They are built from the kits (**+ Enemy**, **+ Coin**,
  **+ Sword**) so they work as those do, and the rest of the library's characters,
  enemies, collectables and scene templates tagged for that kind of game go on the shelf.
  `tests/starters.rs` plays each in the emulator; `tests/library.rs` drives the dialog.

Decided on 2026-12-17 (phase 23, milestone 0); the formats are in `docs/studio.md`, The
library, the shelf and props. What the editor does with them:

- **Two libraries.** The studio's (`library/`, beside the editor in the zip) and My library
  (`%APPDATA%\gcstudio\library` unless the settings choose another folder). The Library
  view lists both, each under its own heading; nothing in them is copied until it's added.
- **The shelf.** Importing anything (from a library, a picture from another program, another
  project's assets) puts it in the project's files and on the shelf, marked in its list. **Add to game** and **Take out of game** are undo steps that keep the files.
  Taking out something in use is refused with what uses it named; the budget bar never
  counts the shelf.
- **Adding** copies an asset's files to the paths its `asset.json` gives, renaming files and
  ids that are taken (`slime_2.png`, the name "Slime 2") and rewriting the references in
  the copies. A script, actor or scene brings what it `needs` and opens the variables dialog
  first. The copy remembers its library, asset and revision; **Update from the library**
  appears when the library's revision is higher.
- **Props** (done, milestone 5). The Props tool (R) shows a picker beside the canvas: the
  game's sprites, then the library's (`src/props_ui.rs`). Choosing it lets go of a selection
  that isn't a prop, so the picker shows at once; the scene's problems ("Pick a picture
  beside first") show over the canvas's top, which never moves for them (milestone 9). A click places the one picked, and
  a library picture is added to the game in the same undo step; a sprite dragged from the
  sidebar onto the canvas is placed too. A prop snaps to 8 pixels as it's dragged (Alt, or
  the picker's checkbox, drags freely); its inspector has the picture, the animation and
  facing, **Still** (a frame) or **Animated** (which takes a slot), x and y, **Flip**,
  **Adds walls** (the cells crossed in red), the order (To back, Back, Forward, To front) and
  **Shades** (Lighter, Darker, or a pen each). Ctrl+D copies one, Delete removes it. The
  canvas draws still props with the compiler's own drawing (`src/props.rs`, `baked`), and
  the scene's inspector gives what the props cost. **Make it an actor** on a prop and **Make
  it a prop** on an actor with no scripts that doesn't move (and that no script names) swap
  one for the other in its place, picture and all (milestone 7, `props::from_actor`,
  `to_actor`); an actor that would be a still prop says it would free a slot.

## Tests

The editor's integration tests are modules of one test program, `crates/gc-editor/tests/editor/`
(`main.rs` lists them), so the editor and its libraries are built and stored once rather than
once a file: `tests/keys.rs` here and in the milestones above means `tests/editor/keys.rs`. A
new test file goes in that folder with a `mod` line in `main.rs`. Run one file's tests with a
filter, `cargo nextest run -p gc-editor -E 'test(keys::)'`. nextest runs each test in a process
of its own; under plain `cargo test` they share one, and tests that render side by side crash
WARP, so run it with `-- --test-threads=1`. The workspace's `Cargo.toml` builds the libraries
without debug info (it was nine tenths of each test program).

- `tests/keys.rs`: every key of every command in `keys::TABLE` pressed in an editor set up
  for it, and what the command did (a dialog, a file dialog asked, a save, a cart, undo and
  redo, an actor duplicated and deleted, a scene renamed by typing, Play and Stop, zoom,
  Ctrl+Tab); Delete left to a text field being typed in; Ctrl held through Ctrl+Tab going
  further back; Go to anything finding by name and by words, running a command, Escape; the
  sheet listing every command and key; Tab through the New game dialog; the canvases' names.
  `tests/site.rs` checks the book's Keys table has every command's keys.
- `tests/shelf.rs`: the shelf in the window: Put on the shelf and its row added back (and
  Undo), a library sprite added from New sprite and its row's Take out of game (refused for
  a sprite in use), an actor
  given a shelved sprite adding it, and the problem's fix (a library stamp: `tests/stamps.rs`).
  `tests/import.rs` checks an imported photo lands on the shelf.
- `tests/library.rs`: the Library view in the window: opened from the sidebar, searched, a
  card opened and added to the game and undone, a heading narrowing the cards, a scene
  template added with its background and opened, and a sprite added and placed in the scene
  last open (and the button waiting while none has been); screenshots in the temp folder.
  `library_ui`'s unit tests: the filters, the cards' order, a card's pose.
- `tests/views.rs`: the sidebar renaming a scene by double-click (Enter) and from its menu
  (Escape keeps the name), deleting a scene and Undo, a sprite in use not deleted and said
  why, the filter box once the game has many things; + Event searched with Enter, Escape
  closing a form, an event card dragged to the top of its list; the scene's tool keys (not
  while typing), the zoom buttons, Ctrl and the wheel (a notch a step, a pinch's small
  changes adding up to one), Space and drag moving the view and nothing in the scene; a
  dialog taking the keys from the view behind it; an event card's right-click menu; a drag
  let go away from its list moving nothing; the filter box staying while it filters. The
  drawing tools' letters (U twice for the ellipse, G, M, I, E, L, B), a shape's options and
  not the pencil's, the second shade set by right-click and swapped by X and its button,
  dither starting with it, Shift+M mirroring; the Transform menu staying open for three
  shifts; the view's menu and zoom buttons; the frame strip in the same place however far
  the view above it scrolls, and the preview folding. Music's view switch, Metronome, Loop
  selection, Mute and Solo as toggles, and the piano roll's help in the status bar; Play's
  Pause (time runs nothing), Step a frame, a screenshot saved where asked, Mute, the LCD
  grid, Restart, the watch beside a whole-number-scaled screen; Game settings' sections
  with their labels in one column and folding, and Variables' sections.
- `tests/feedback.rs`: the build under way off the UI thread, then Ready and the meters;
  the problems counted, their panel opened and closed, and Export with a problem (the panel
  opens, an error that stays until closed); done notices passing in time and with a change;
  a dialog's Escape, a name taken or empty said with Create greyed out, and Enter; the
  status bar's hint.
- `tests/arrive.rs`: a `project.json` on the command line opening its project; files dropped
  on the window (on the start screen only a project; a project opening; a sprite's sheet
  asking with Sprite first and a screen-sized picture with Background first, the answer
  opening the import window; a MIDI file its import; a text file said not to open); a project
  open in another window asked forward and nothing opened; What's new not on a first run,
  once after an update and from Help. `instance.rs` tests the windows' files (found by the
  project however it's written, asked forward once, gone when the window closes, a crashed
  window's cleared); `crates/xtask` the zip's layout, written and read back.
- `tests/look.rs`: snapshots (egui_kittest's, in `tests/snapshots`) of the main views and
  of `theme.rs`'s widgets, the start screen, the File menu, About, the problems panel, Go to
  anything, the Keyboard shortcuts sheet, a scene's Add to the scene menu, an actor's
  inspector, a scene at 1280 by 720 and 150%, a sprite in Draw (also at 150%), the
  Transform menu, a background, music in the piano roll, Variables and Play paused in the
  dark and light
  themes (the start screen's Recent list from a config of the test's own, with no one's
  folders in it). A change that moves pixels fails
  until accepted with `UPDATE_SNAPSHOTS=1`; look at the new pictures before committing them.
  They are rendered by WARP on Windows, so another renderer may need its own.
- `src/*`: project values and saving only what changed, history, the model's edits, cart
  names, and the blank project building. Expressions: every operator printed back as typed
  and re-parsed to the same tree, and the messages for mistakes. Events: list edits, uses,
  summaries, and a cart built with a default event of every kind.
- `tests/two_rooms.rs`: a two-room game made only with the editor's operations (New, a scene,
  a door in the doorway, an actor that speaks) builds and plays: the player walks through
  the door, arrives where it says and opens the actor's text box with A. Play from here starts
  in the second room at the chosen spot (only there is someone to talk to), and the project
  keeps its start.
- `tests/first_time.rs`: the first-time-user pass. The same two-room game made in the real
  window with only the mouse and keyboard, from New: + Scene, a trigger dragged over the
  doorway, Leads to, the arrival marker (inside the new room's doorway) dragged a little, + Actor, its words typed,
  the actor dragged beside the marker. Then Play: the arrow keys walk the player up to the
  doorway and through it, it arrives at the marker, and Z opens the actor's text box.
  Screenshots of each step are `gcstudio-first-*.png` in the temp folder.
- `tests/tutorials.rs`: the docs site's two tutorials (`site/src/tutorials`), done in the real
  window step by step as the pages say, then played: the first game's door and old man, and
  the locked door (locked, the keeper's question answered, then open). With
  `GCS_SITE_SHOTS=1` it writes the book's screenshots to `site/src/images` (`site/README.md`).
  It found that a variable made with "+ New variable" kept its default name in front of what
  was typed (`number_1answer`): the new name is now selected, so typing replaces it.
- `tests/site.rs`: the book's SUMMARY, links, anchors and images, and that `guide/events.md`
  has a row for every event in `events::KINDS`.
- `src/assets.rs`: importing backgrounds (wrong sizes refused, replaced, deleted with their
  picture when unused) and sprites (a PNG sheet's drawn cells; Aseprite tags grouped into
  facings, sets that don't go together split, an `idle` made when missing), renaming and
  deleting animations with the actors that use them, layouts, frame edits, the preview's
  frame order (ping-pong), colour orders, and each result building.
- `tests/assets.rs`: a background imported and given reversed shades, and a two-frame sprite
  cut from a PNG sheet, in a game run in the emulator: the screen matches the editor's
  conversion pixel for pixel, the actor stands on its origin, and both frames play. A
  400x300 photo through the import window (cropped to the screen's shape, the Photo
  starting point) shows on the console exactly as the window's preview did.
- `tests/import.rs` (egui_kittest): the import window. A photo's crop dragged to the edge and
  sized by its corner (kept 5:4), Photo, Even and Auto, Compare, Import; the background opens
  and builds; Adjust the picture opens it as it was, Fit with bars, Done, and Undo takes it
  back. A JPEG too small for a screen is scaled to one; Cancel adds nothing.
  `gcstudio-import-*.png`. `src/assets.rs` also covers settings that scale a small picture to
  a background, a size change refitting a scene's collision, sizes refused, and a JPEG
  replacing a PNG (a new file, the old one gone); `src/paint.rs`, drawing on a scaled JPEG
  saving a PNG that converts to what was drawn.
- `tests/background.rs` (egui_kittest): + Background, Create, a pencil stroke, a stamp made
  from a selection and drawn centred, a pattern fill, Undo and Redo, zooming about the
  pointer and the wheel panning, the background given to the Room, its walls shown, then
  made from a dark band; in Play the console's screen matches the drawing. A photo can't be
  drawn on until Turn it into shades (the original kept, the look the same). A 3x2-screen
  background is made and drawn across a screen's edge. `gcstudio-background-*.png`.
  `tests/sprites.rs`: New sprite makes a 16x24 Character from the figure, which opens in
  Draw on its first frame with the pencil and the darkest shade; a stroke, the hitbox widened
  by its corner and the origin dragged (undone alone), a blank frame added to the walk facing
  right and deleted; it's made the player's sprite in Game settings and walks right in Play,
  facing right, its walk frames changing. `src/sprites.rs`: a new Character's rows and
  origins, the figure's steps, frames added (copied and blank) and deleted with the picture
  laid out again and back as it was, Objects and Projectiles, and the example's hero tidied
  with every frame the same; each builds. Another makes a four-frame walk by dragging
  alone: a Projectile's two frames renamed `walk`, the step Alt-dragged to the end (a copy
  of its own, drawn as the other step), the standing frame Alt-Shift-dragged to the end
  (linked: drawing on it draws on both), the other step dragged to the front and back, and
  all four picked and timed by one frame's edge; it builds. `src/sprites.rs` also covers
  moving, linked and own copies (kept linked through a new layout, unlinked), timing several
  frames, Make left from right (flipped, origins mirrored), a facing copied from another, and
  a new facing sharing nothing with its source. A third walks a new character in the
  preview (nothing until it's clicked; right, right and up, up, standing facing up; plain and
  over a background) and then on the console, where the engine walks it right with its walk.
  `src/walk.rs` plays the engine beside the walker, tick by tick, every way and two ways at
  once at 1.5 pixels a tick, with a pingpong walk of uneven steps and its own left frames,
  into the edges: the same animation, facing, step, ticks left, mirroring, position and
  fraction every tick; and in a platformer scene (a floor, a wall, a low block, a ladder and
  a one-way platform): a fall, the wall, a tapped and a held jump, the head hitting the
  block, up the ladder onto its top, down to the floor, a jump off it and up through the
  platform onto it, with its speed down, fraction, ground and ladder the same every tick.
  Its unit tests stop a top-down walker at walls, keep a shmup's facing and read the
  physics. `tests/sprites.rs` also copies and pastes pixels between frames and sprites,
  shows the canvas in greys, drags the hitbox in Animate, and jumps the platformer
  example's hero in the preview over its start scene.
- `tests/outside.rs`, on a copy of the demo in the temp folder: the Hero's PNG saved by
  another program reloads and shows (the project still saved; Undo takes it back, and then
  it won't open until saved), Open in another program asks the system to open the file; an
  Aseprite sprite opens in Aseprite (a stand-in program), reloads when Aseprite saves it, and
  is made a studio sprite; a scene's JSON saved elsewhere (renamed, an actor moved) reloads
  and shows, a half-saved one doesn't (a warning says so) until it's fixed, and Undo takes
  each back. `src/outside.rs` finds a saved picture or JSON file once (not one saved with
  the same bytes, not other files); `src/sprites.rs` checks a studio sprite made from an
  Aseprite file frame for frame and builds it.
  `tests/areas.rs`: an area made from the Room's background with Animate this area, its two
  frames drawn (one undone and redone), a second area played only in the Room; in Play the
  first flickers on the console in the Room and in the Garden (given the same background)
  and the second only in the Room; the Room counts 4 actor slots. `src/areas.rs`: an area's
  sprite is the picture under it, frames added, timed, moved and deleted, placed in a scene
  and back (each building), renamed and deleted with its picture.
  `src/paint.rs` covers pattern fill and walls from a picture; `src/assets.rs` new
  backgrounds (sizes refused) and stamps. Another drives the new tools: a filled ellipse,
  the eraser with a 2-pixel brush, a dithered and mirrored pencil stroke, a selection turned
  a quarter, outlined and its light pixels replaced. `src/paint.rs` checks each tool pixel
  for pixel: ellipses of odd, even and flat sizes, filled rectangles, brush sizes clipped at
  the edges, the checker, mirroring both ways, the pixel-perfect stroke, dithered and
  mirrored fills, replace, rotate both ways and outline.
- `tests/events.rs`: a game scripted only with the editor's operations and parsed
  expressions (a custom script with a parameter, a variable and a flag, an if with an else,
  text printing a variable) builds and runs in the emulator; the test reads the variables
  through the live watch after each talk, then writes a number and clears a flag through it,
  and the next talk acts on both.
- `src/music.rs`: new music and effects build; rows inserted, deleted and typed in every
  channel; channels added up to three; each row checked with the compiler's messages (and a
  bad file fails the build); instruments added, renamed (rows follow, notes and duplicates
  refused) and deleted only when unused; waveform presets span -8 to 7; an effect made a
  recording and back (the WAV kept, replaced in place and removed); delete refused while an
  event plays it. `src/audio.rs`: the speaker queue waits to fill, resamples and runs dry.
  `src/preview.rs`: the preview cart plays the sound as its scene starts; under the BIOS,
  nothing is sent while the console starts, then the music is heard and the chip's tone
  channel is on.
- `tests/music.rs` (egui_kittest): + Music, rows typed into the tracker by their accessible
  names (`Tone 1 row 1`), a mistake shown above the grid and fixed, Down from the last row
  adding one with the keyboard following, Down and Up from a middle row moving one row,
  + Channel, and five undos back to the template. A stroke across the waveform sets every
  step it crosses and undoes as one step; a preset; an envelope drawn as a fade; an
  instrument renamed with its rows, also by picking another instrument to leave the field.
  A hand-edited file the build refuses (four channels, an empty envelope) opens and can be
  drawn on. + Sound: the channel changed to Noise, then Delete sound. The piano: A4 held
  sounds from its first millisecond at 440 Hz until let go, a quick click on C4 sounds it
  briefly (the speakers off: what's made is checked); Preview with the bass muted never
  turns the second tone channel on, and soloing the bass while it plays plays again with
  only the bass. The piano roll: C5, D5 and E5 added by clicking, D5 dragged to F5 later, E5's
  end dragged longer, each checked in the rows and in the Tracker's cells; Undo and Redo, a
  right-click deleting C5, and the result builds. Snapping to beats: two clicks start notes on
  the beats before them, both selected and one dragged move together to the next beats up a
  tone (one undo step, the selection following), an end dragged ends on the beat, and the rows
  widen by the Zoom button and by Ctrl and the wheel. The meter and key: 3/4 chosen makes Loop
  selection's bar 12 rows; in G major F typed after E4 is F#4 and the top line clicked F#5
  (one undo step); in F major B is Bb. Lines that wrap: the platformer's tune takes more
  than one line, all but the last as wide, a note on the second line clicked is selected, and a
  narrower window has more lines. The score: every example's music (and new
  music in the demo) draws a notehead for each part of each note on every stave, and while
  Preview plays the shmup's tune it follows the rows. Writing on the score by keyboard: a
  melody (N, 3, C D E F G, Up and Down, 0) and a bass line (Alt+Down, which picks the bass,
  Home, 2, C G F G, in the nearest octaves), each checked row by row; Shift+B writes B2 over
  the last bass note on Tone 1 and Shift+D is refused with the message; D4 to F4 selected by
  click and Shift-click go up an octave and back; Delete leaves a rest that Undo takes back;
  in another test, D4 to F4 copied (and sent to the system's clipboard) paste later on the
  lead and over the bass's tune, which one Undo takes back, C4 cut is gone, and text that
  isn't notes says so; C4 selected and Ctrl+D plays the first bar twice on both staves
  (the bass's note over the bar line cut in the copy), what followed a bar later, one undo
  step, and Duplicate bar with nothing selected does the cursor's bar; with nothing
  selected Plays is greyed, D4 and E4 selected show lead, picking bass gives them the bass
  (F4 after stays the lead, named), one undo step, and every note selected is Mixed;
  D4 dragged a beat right and a place up lands as E4 where E4 was, heard as it moves, and
  C4 and E4 selected, C4 dragged seven places down, go down an octave together, one undo
  step; the metronome on, Preview clicks at rows 0 (higher), 4 and 8, and off, it stops
  while the music goes on (`src/preview.rs` also plays the music with it and without, and
  finds only the clicks between them, each where its beat starts); G4 and E4 selected with
  Loop selection on, Preview plays rows 4, 5, 6, 7 and 4 again, F4 selected instead while it
  plays, rows 8, 9, 8, 9, and turned off, plays on past row 10 (`src/preview.rs` loops rows
  4-7 three times and never leaves them); the same selected by clicking in the piano roll
  loops the same rows, and F4 Shift-clicked off leaves the cursor's bar to loop;
  the piano's A4 is written at the cursor; and Preview plays C4 D4 E4 F4 G4 on the first tone
  channel and C3 G2 F2 G2 on the second. MIDI: the clean-room test file opens the import
  window with its tracks picked and every change listed; picking nothing for Tone 2
  takes the bass's change away and picking it again brings it back; Import makes music that
  builds; imported again into that music after its end, on beats, the hi-hat left out, it
  lists what changes, doubles the rows, puts the notes on beats and plays no hat (one undo
  step); text says it isn't a MIDI file. + Sound with Explosion makes a noise-channel effect
  that opens in the piano roll, with no Score tab. A MIDI keyboard (its messages sent by
  the test; tests open no device): A4 held sounds, C5 over it sounds instead, letting C5 go
  goes back to A4, letting A4 go is silence; writing quarters, C4 D4 E4 are written with C0
  (out of the chip's range) left out; keys away from the music are dropped. The keyboard as
  a piano: off, A does nothing; on, A sounds C4, W over it C#4 and back to C4 when W lets go,
  X then ; is E6, Z goes back; writing, A S C D write C4 D4 E4 (C writes nothing); a tracker
  cell being typed in keeps D; off again, F writes F4.
  `src/midi_in.rs`'s tests read the messages, and where the OS has virtual ports (ALSA,
  CoreMIDI; not Windows) play one into a real connection. Screenshots are `gcstudio-music-*.png`.
- `src/score.rs`: rows to the score and back give the rows (as the roll writes them) for
  the template, odd rows, every example's music and a thousand made-up channels in four
  meters, with the stave covering every row once, no part across a bar line, each part as
  long as its value and tied to the next; values (a five-row note is a quarter tied to a
  sixteenth), bar rests, clefs and places on the stave; letters in the nearest octave (a
  tie goes down), Shift's note above, and a place on the stave as its natural note.
  `src/roll.rs`: rests over a note's end and past the end, room for a chord, transposing and
  deleting by row.
- `src/midi.rs`: the clean-room file (`testdata/clean-room.mid`, written byte by byte in the
  test: tempo and meter changes, a chord, a 64th note, C1, a kick and hat together, running
  status, a controller, a program change) imports with each change listed and each row
  checked, and builds; other picks; the template and the platformer's tune with drums
  export and import back the same; broken files (not MIDI, SMPTE, cut short) say why.
  `src/music.rs`: every sound effect preset builds, on its channel.
- `src/roll.rs`: rows read as notes and written back play the same, row by row, as the
  compiler reads them (the templates, and rows with instruments changing, empty rows, two
  offs, holds before the first note, a note on the last row, notes back to back); adding over
  a note's end, past the end with another instrument, moving, lengthening and deleting.
- `src/synth.rs`: A4 with a plucked square measures 440 Hz and each tick's swing matches its
  envelope level; and the synth beside the emulator (a Preview cart of the same rows): A4,
  C3 and E5 within 1% of each other and of the note, and the first ticks as loud within
  15%. `src/preview.rs`: a muted channel's rows are emptied and it never plays on the
  console. `src/music_ui.rs`: note names, the note each channel sounds at a row, and mute
  and solo together.
- `tests/ui.rs` (egui_kittest, rendered with wgpu): the real window, driven by mouse and
  keyboard events, in five tests. The first opens the room, selects the old man by clicking
  him on the canvas, drags him, undoes the drag in one step and paints a wall. The second
  makes a scene through the dialog and plays it until the game runs, ticks a flag and types a
  number in the live watch (both land in RAM), then stops and plays it again with Play here
  and a click on the canvas (the player stands there; the start hasn't moved). The third
  opens an event, types an expression (stored as a tree), types a mistake (explained, project
  unchanged), undoes the typing in one step, adds an event through the + Event menu, and
  renames a variable in the Variables view (the script's summary changes, its file doesn't).
  The fourth opens the hero's sprite, adds a frame by clicking the picture, sets an origin by
  clicking the frame, undoes it, renames an animation, imports a background and deletes it,
  and imports a PNG sheet through the frame-size dialog. The fifth waits for the build after
  a pause, checks the budget bar's meters, adds a number variable and sees it counted. Each
  step is saved as `gcstudio-ui-*.png` in the temp folder. kittest also checks that every
  widget has an accessible name. A fifth draws a touch region with the Touch tool,
  gives it a script through + Event, makes the room point-and-click, then plays and clicks
  the region on the game's screen: the script runs. Another adds a signal and a flash to the
  hero's frame with the frame inspector's buttons, renames the signal, removes the flash,
  makes walk play once and go on to idle, and builds. Another draws: a pencil stroke on the
  hero's frame undone in one step, key 4 for the darkest shade, a rectangle, a fill inside
  it, Pick, a selection moved and Ctrl-dragged back as a copy, a flip and a shift of it (and
  the game still builds), then a line across the garden background. Another makes the room a
  platformer, paints a one-way cell, a ladder (one rubbed out) and a wall with the brushes,
  finds the jump in Game settings, and turns the room back to walking around (the one-way
  and ladder cells go, the wall stays) and undoes that. Another gives a question four answers
  with + Answer (a long one flagged), sets B to the fourth, removes the second (B's choice goes
  with it), and puts a Show text at the top of the screen; the project builds.
- `src/paint.rs`: lines, rectangles, fills (kept inside the area), mirroring, shifting round
  the edges and moving a selection; saving into the hero's PNG converts back to exactly what
  was drawn with the picture's own colours and pen 0 see-through, and a background of many
  colours becomes one of four.

Things the first-time-user pass found and fixed: the canvas opened at 3x, which hid the
room's right wall and its doorway behind the inspector (now it fits); a new door's arrival
point and a new actor were both placed at 100, 80, so the player arrived inside the actor (the
actor now goes to a free spot, and the arrival point is shown and draggable); the arrival
point could only be set as numbers in the other scene; the scenes list put "Scene 2" before
"Start"; and a new game's only sprite was the player's, so every actor looked like the player.
A second pass (2026-12-06, an automated first-time tester) found that a new scene copied the
first room's gap in the right wall, which led nowhere, and that arrivals at the middle sent
the player round and round through doors both ways: new scenes now open on the left, and
arrivals start beside the doors. Speech is previewed as the console draws it (the game
showed capitals where the editor showed what was typed), and the arrival marker is dashed
with a tooltip (its blue box looked selected beside the real selection).
Phase 5's last check still needs a person who hasn't seen the editor.

Things the UI test found: egui's built-in fonts have no ✓ ▶ ■ ↶ ↷ glyphs (the labels are
words now); the canvas needed a fixed widget id to keep its click state; and a drag's grab
point must be measured from where the button went down, not where egui starts the drag.
