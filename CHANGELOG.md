# Changes

The editor's Help, What's new shows the section for its version, once after an update. Each
version is a `## VERSION (date)` heading; keep the newest first.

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
