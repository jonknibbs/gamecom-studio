# Changes

The editor's Help, What's new shows the section for its version, once after an update. Each
version is a `## VERSION (date)` heading; keep the newest first.

## 0.2.0 (not released yet)

A library of art and ready-made pieces to start from, and new ways to paint backgrounds.

### The library
- A library of characters, enemies, objects, collectables, effects, backgrounds, scene
  templates and stamps, all drawn for the Game.com's screen and free to use in any game
  (CC0: no credit needed).
- The Library view shows it all as cards, with a search. Click a card to see it large,
  walking in every direction, with what it costs, then add it to your game or place it in a
  scene.
- Ready-made actors with their scripts: a key, a locked door, a slime that patrols and a
  shopkeeper. The Actors list's + places one in the scene you have open.
- New game can start from the library: a top-down game, a platformer, a shoot-'em-up or a
  point-and-click game that plays at once.
- The shelf: art kept in your game's folder without being in the game, costing nothing
  until you use it. A game from the library comes with the rest of its art on the shelf,
  and imported pictures land there too.
- My library: your own sprites, backgrounds, music, sounds, stamps, scenes, actors and
  scripts, kept in one folder and shared by all your games. Save to My library puts one
  there, and a game using an older copy can update it.
- Each kind's + in the sidebar offers the library's pieces of that kind.

### Scenes
- Props: pictures placed in a scene that need no script and use no actor slot. Pick one
  beside the canvas, or drag a sprite onto it. Props can be solid or animated.
- Make it a prop and Make it an actor turn one into the other.

### Painting backgrounds
- A palette of stamps beside the picture: your game's, the library's sets (outdoors, cave,
  dungeon, indoors, castle, houses, platformer ground and more) and My library's.
- Stamps can have variants, so a field of grass doesn't look tiled, and walls, so stamping a
  rock or a fence in a scene's background makes it solid too.
- The pattern brush paints a ground pattern that never shows a seam.
- The terrain brush paints paths, ponds, hedges, rock faces, rugs and more in any shape, with
  their edges and corners drawn for you. New terrain makes your own from any pattern and
  an edge.

### The editor
- Help, Check for updates, and the editor looks for a newer version by itself at start,
  at most once a day (untick Check for updates at start to stop it).
- Many fixes from watching new users make their first game.

## 0.1.0 (2026-12-17)

The first version.

### Making games
- Scenes for walking around, platformers, shoot-'em-ups and point-and-click, with walls,
  doors, characters that talk, move and fight, and kits to add common things in one go.
- Scripts made of events, with variables, flags, saves and passwords. Saves last when the
  console is switched off and on, and a game asks before erasing the console's phone book.
- A pixel editor for sprites and backgrounds, with animation, and import from PNG, JPEG and
  Aseprite.
- Music and sound effects on a score, a piano roll or a tracker; MIDI import and export, and
  a MIDI keyboard to play and record.

### Trying them
- Play runs the game beside the editor, with its sound, a live watch of its variables, a
  script trace, pause and a frame at a time.
- The studio's own open BIOS: no Game.com BIOS needed.
- Export makes a cart (.tgc) for emulators and flash carts.

### The editor
- Dark and light themes, sizes from 80% to 150%, keyboard shortcuts for every command and
  Go to anything (Ctrl+K).
- The window and its panels open as they were left.
- The start screen shows a picture of each recent game.
- Character and Door at the top of a scene's Add to the scene menu.
- Game settings sets the cartridge icon from any picture, and a new game starts with one.
- Duplicate a scene, script, tune, sound, sprite or background from the list on the left.
- Messages about what just happened show in the status bar, out of the way.
- Recovery of unsaved work after a crash.
- Drop a project, a picture or a MIDI file on the window to open or import it. Opening a
  project that's already open in another window brings that window forward.
- A portable zip: unzip it anywhere and run gcstudio.exe.

### For programmers
- `gcs`, the command line: build a studio project, check a cart's header and security bytes,
  and write the open BIOS for other emulators.
- An assembler for the Game.com's CPU (`gcs asm`), with macros, far calls across banks and the
  cartridge header and icon; it also reads Tiger's ASM8521 syntax. `gcs img` packs pictures
  for assembly games.
- Starfall (`examples/asm/starfall`), a small game written by hand, and the assembly guide
  that works through it (`docs/assembly.md` in the repository).
