# The studio compiler (phase 4)

`gc-studio` turns a project folder (the formats in `schemas/`) into a cart image. The editor
(`docs/editor.md`) calls the same crate for Play, Export and the budget bar; the command line
does it with:

```
gcs studio build examples/demo                  # writes examples/demo/build/demo.tgc
gcs studio build DIR -o out/game.tgc            # .sym, .map and .s are written beside it
```

| Output | What |
|---|---|
| `.tgc` | the cart image, both security checks passing |
| `.sym` | every label, `BB:AAAA name`, as `gcs asm` writes |
| `Build::usage` | code bytes, image banks, number variables and flags, each with its limit (the editor's budget bar) |
| `.map` | JSON: each variable's RAM address (flags with their bit; a scene's variables with their `scene`, an actor's with its `scene` and `actor`, in its record), each scene's address, each event's address (`g_ev_<id>` labels), `playing` (where the engine keeps the scene playing, `cur_scene`) and `vm` (`next`, the VM's fetch, and `threads`). For the editor's live watch and script trace |
| `.s` | the generated assembly, for reading and debugging |

Errors name the file and the place in it (`scenes/house.json: actors.a_old_man.scripts.interact[2]: "v_x" doesn't exist`), and a build reports all the errors it can find, not just the first.

## How it works

1. **Load** `project.json` and every `*.json` in `scenes/`, `sprites/`, `backgrounds/` and
   `scripts/`, with a small JSON parser that keeps key order and reports line and column.
   Anything engine v0 can't do yet is an error that says so (below).
2. **Names.** Every id gets a meaning: a global variable slot (0-255), a flag (0-1023), a
   constant, a scene, an actor index, and so on. Ids must be unique across the project.
   Scene variables take the slots after the globals, and every scene reuses the same ones.
3. **Images.** PNGs and JPEGs (`zune-jpeg`) are converted to the four pens (`image.rs`).
   The import settings first crop and scale the picture (`crop`, which may reach past the
   edges, `size`, `scale`: averaging or nearest). Then up to 4 opaque colours map exactly (by
   `colourOrder`, or by brightness); anything else is quantised by luminance after
   brightness, contrast, gamma, invert and sharpen, cut into shades at the `levels` (three
   lightnesses; even steps without), with optional ordered, error-diffusion or Atkinson
   dithering at a strength. Transparent pixels, and anything outside the picture, are the
   `fill` pen (0 unless set), which sprites don't draw. The editor's import window shows
   this same conversion. Backgrounds are 200x160 (one screen) or larger, up to 2040x2040 in multiples of 8: the scene is its background's size and scrolls, its collision a cell per 8x8 pixels, and the background goes into 256x256 blocks, an image bank each (`docs/engine.md`, Scrolling). Aseprite files
   (`aseprite.rs`, from the published format) are flattened frame by frame: visible normal
   layers composited bottom to top, hidden layers, hidden groups and reference layers left
   out; RGBA, greyscale and indexed files; linked cels. Their frames are converted as one
   strip so every frame maps colours the same way, and `sourceFrame` picks one.
   The cart icon (`cart.icon`, 64x64) goes into an image bank like a frame; the header's
   icon x and y are sheet coordinates, as `the_cart_icon_shows_in_the_two_cart_chooser`
   shows (the BIOS draws it only in the two-cart chooser).
4. **Sprites.** Each frame is cut from its sheet and trimmed to its visible pixels; identical
   frames, animations and sprite records are stored once. Facings: `all` serves every
   direction; `side` faces right and is mirrored by the DMA for left, unless the sprite has a
   `left` set; down and up use `down` and `up` when given, else `side`. A mirrored frame is
   reflected about the origin, so asymmetric art stays in place. Ping-pong animations are
   unrolled into a loop. Each actor's sprite record holds the animation it stands with
   (`idle`, or the actor's `animation`), `walk` (or the standing one if there is none), then
   every animation a script plays (`actor.set_animation`) or a once animation goes on to
   (`then`), numbered by name across the project. Only the ones that differ from the
   standing animation are stored: one the sprite doesn't have, or the same as its standing
   one, plays the standing one, so a sprite costs what its own animations do. Animations
   nothing can play aren't compiled. Frame events become lists the steps point at, stored
   once each.
5. **Image banks.** Each background starts a 256x256 bank; frames are packed into the space
   left (a guillotine packer), then into new banks. The bank pair holding a security check 2
   byte is skipped (`docs/engine.md`, "Packing constraint").
6. **Scripts** become VM bytecode (`script.rs`). The compiler tracks the thread's stack depth
   everywhere, so custom script parameters and loop counters live on the stack and are reached
   with PICK and PUT, and it checks that no thread can need more than the 16 stack entries,
   following calls. Recursion is an error.
7. **Assembly.** One file, `game.s`, includes the engine and holds every table, script,
   string and collision grid, then the image banks, the text, motion and save banks (`text.s`, `motion.s` and `save.s`
   at `$6000`) and the data banks. gc-asm assembles it and gc-pack packs it.
   The engine, scripts and data must fit in banks `$20`-`$21` (16,352 bytes); the summary line
   shows how much they take.

### Where things go at run time

| Project | Engine |
|---|---|
| the player | actor 0 in every scene, moved by the D-pad at `player.speed` |
| scene actors | actors 1-15, in file order |
| animated areas | actors after them (a background's areas first, in every scene using it, then the scene's own): visible, not solid, playing their animation |
| actor `interact` | its talk script: locks the player, which is unlocked when the script ends |
| actor `init`, `update`; scene `update` | threads the scene's init script starts (`update` runs its events, waits a tick and repeats) |
| actor `palette`, `animationEnd` | set by the scene's init script (APAL, AEND) |
| actor variables with initial values | set by the actor's init thread |
| scene variables | reset by the scene's init script |
| global variables and flags | `var_init`, copied into RAM at boot |
| triggers | the scene's trigger table, with enter and leave scripts |
| custom scripts | subroutines: the caller pushes the arguments (0 for any left out), calls and drops them |
| text | word-wrapped to 31 characters a line, at most 3 lines a page (2 with a choice's options, which take 1 line each, or 2 lines for 3-4 options); `{$id}` prints a variable, counted as 6 characters. `position: top` is TEXTTOP |
| positions | the origin, as in the editor; the engine keeps hitbox corners and converts |

## What engine v0 supports

Scenes: `topdown`, `platformer`, `shmup`, a background, collision, scene variables, actors, triggers, animated
areas, and `init`, `update` and `playerHit` scripts (with `playerHitBy`). Actors: `static`,
`wander`, `follow` and `patrol` movement with a `speed`, `solid`, `visible`, `direction`, a
starting `animation`, a `palette` effect, a `collisionGroup` and `hitBy`, up to 4
variables, and `init`, `interact`, `update`, `hit` and `animationEnd` scripts. Sprites: PNG sheets with `rect` frames or
Aseprite files with `sourceFrame`, all facing sets, every loop mode (loop, ping-pong, once
with `then`, hold) and frame events (a sound effect, a signal, a palette effect). The cart
icon.

Events: `comment`, `control.if`, `control.loop` (counted or forever), `control.while`,
`control.wait`, `control.wait_until`, `control.call`, `control.stop`, `var.set`, `var.add`,
`var.random`, `flag.set`, `flag.toggle`, `actor.move_to`, `actor.move_by`,
`actor.set_position`, `actor.face` (a direction or towards an actor), `actor.show`,
`actor.hide`, `actor.set_animation` (optionally waiting for it to end),
`actor.release_animation`, `actor.set_palette`, `actor.wait_signal`, `actor.set_speed`,
`actor.launch`, `actor.remove`, `text.show` (at the bottom or the top), `text.choice` (2-4 options, with an optional B cancel; 3-4 are two to a line, up to 13 characters each),
`text.number` (a number between `min` and `max`, starting at the variable's value), `text.print` (one line at a `column` 0-32, or centred, on a `row` 0-12, in `dark` or `light` ink; a value counts as 6 characters, and the line must fit from its column), `text.clear` (rows `from` to `to`, all by default), `menu` (2-8 options, each a string or `{ "text", "if" }`, at a `row` and `column` or centred, `columns` 1 or 2, `spacing` 1 or 2, `start`, `cancel`, `wrap`, `ink`, `pause` (the game holds still while it is open; Pause, like B, picks the cancel), a `cursor` actor, and the pick into `var` and `engine.choice`; `engine.saved` in an expression is 1 when there's a save), `level.next` and `level.go` (a `level` expression; both with a `transition`: through `levels` in project.json, its `list` of a `scene` with `x`, `y` and `direction`, `after` (the start when left out), `saved` and `password`; `engine.level` is the level playing, 1 for the first, 0 before any and after the last; text shows it, or any engine value, as `{$engine.level}`), `scene.change` (its `transition`: `none`, the default, `fade` or `flash`), `scene.shake` (it waits while the screen shakes), `input.wait` (buttons), `input.attach` (its script compiled as a thread entry of its own) and `input.detach`, `save.save`, `save.load`, `save.if_saved`,
`save.erase`, `raw.bytecode`. Disabled events are left out.

Platformers (phase 7): `platformer` scenes, whose player runs, jumps with A (higher while it
is held) and climbs, pulled down by gravity, and talks with B; collision cells `-` (one-way:
stood on from above, passed through otherwise) and `H` (ladder), which other scene types
refuse; `player.platform` in project.json (`jumpHeight` in pixels, `gravity` and `maxFall` in
pixels a tick; since phase 12 `runButton`, `none`, `b`, `c` or `d`, and `runSpeed` in pixels a
tick); and the player's `jump`, `fall`, `climb` and (with a run button) `run` animations, picked by name
(`docs/engine.md`, Platformers). `examples/platformer` is a two-screen example.

Actors that move themselves and hit things (phase 7): `movement` (`wander`, `follow`,
`patrol`; `speed` in pixels a tick, half a pixel when left out) becomes an AMOVET in the
scene's init script, and a static actor's `speed` (for its scripted walks) an ASPEED. In a
platformer, actors that move themselves get gravity and face right if they faced up or down.
An actor's `hit` script runs when something in its `hitBy` (`player`, `1`, `2`, `3`; just
the player when left out) starts to touch it; `collisionGroup` puts it in a group; both become
an AHIT. The scene's `playerHit` runs when something in `playerHitBy` (every group when left
out) touches the player. `actor.launch` sends a projectile (a sprite, `speed`, `group`, an
optional `direction` and `lifetime` in ticks) from an actor's centre; `actor.remove` removes an
actor for the rest of the scene (not the player, an error); `actor.set_speed` sets an actor's
speed, or the player's walking speed (`docs/engine.md`, Actors that move themselves, Hits).

Platformer actors (phase 13): `stompable` makes the player landing on an actor's top bounce
and run its `stomped` script (left out: one that removes it), not a hit; `stompable` outside
a platformer is an error, and a `stomped` script without it is never run. Movement `platform`
goes back and forth the way the actor faces, `range` pixels (48 when left out), carrying the
player standing on it; such an actor is always solid. Both are in the motion bank
(`docs/engine.md`, Platformers).

Shmups (phase 7): `shmup` scenes, whose player flies eight ways keeping its facing and fires
`player.shot` with A (`sprite`, `speed`, `direction` up when left out, `cooldown` in ticks, 12
when left out, `group` 1 when left out) and talks with B; the `fly` and `zigzag` movements
(`width`, the sway, 24 pixels when left out), which only wander, follow and patrol turn into
falling walkers in a platformer; and the diagonal directions `down_left`, `down_right`,
`up_left`, `up_right` for `actor.launch` and the shot (`docs/engine.md`, Shmups).
`examples/shmup` is a one-screen example.

Touch: `pointclick` scenes (no player), `touchRegions` (cells of the 13x10 grid) with `tap`
scripts, the scene's `touch` script for a tap outside them, `input.wait` with `"touch": true`,
and the engine values `touch_col`, `touch_row` and `tick` in expressions (`engine.touch_col`
in the editor).

The engine value `scene` is the scene playing, compared with a scene by its id in `const`
(`engine.scene == garden` in the editor, by the scene's name); `choice` is the option last
picked in a choice, B's cancel too, kept across scenes (0 before any). A `const` that is
neither a constant nor a scene is an error.

Sound: music (`music/*.json`, format `gcs-music`) and sound effects (`sounds/*.json`,
`gcs-sound`), with instruments (a 32-step waveform and a volume envelope) and rows of text:
`C4 lead` (a note and its instrument), `C4`, `off`, `-` (hold). Music has up to three
channels (two tone, then noise) and loops; an effect has one, with the channel it takes
over. A sound effect can instead be a recording, `"sample": "sounds/boom.wav"` (PCM, 8 or
16 bits, any rate): it is mixed to mono, resampled to 4.88 kHz, cut to 4 bits and put in
image banks of its own; the music is silent while it plays. Events `sound.music`,
`sound.stop_music` and `sound.effect`. Notes out of the chip's
range, unknown instruments and a first note without one are errors
(`schemas/music.schema.json`).

Saves: variables with `"saved": true` go in the BIOS save record, packed (a flag 1 bit, a
number with `min` and `max` the bits that range needs, else 16), with `save.layoutVersion`.
A game that saves needs a program id other than 0000; the save events need a saved variable.

Passwords: the variables listed in `save.password`, packed the same way, with a checksum,
as up to 20 characters (`docs/engine.md`, Passwords). `password.show` shows it;
`password.enter` is an entry screen with then (the password was right: its variables are
loaded) and else branches. Both need a variable in the list.

Expressions: numbers, variables, flags, script parameters, constants, actor `x`, `y`,
`direction` and `visible`, and every operator in the schema. Constant parts are folded at
compile time with the engine's 16-bit rules.

A scripted move with `"collide": true` stops at solid cells, solid actors and the player
(AMOVEV's bit 1); left out, it goes through them, as moves always did (the schema's default
was `true`). A script that plays an animation the actor's sprite doesn't have, waits for a
signal no frame sends, or a frame event that plays something other than a sound effect, is
an error; so is `then` on an animation that isn't `once`.

## Limits

| Limit | Value |
|---|---|
| the engine and the game's tables | 16,352 bytes (banks `$20`-`$21`); about 7.3 KB are free with the demo |
| global variables plus the largest scene's variables | 256 |
| flags | 1024 |
| saved variables | 472 bits (59 bytes of the BIOS's 64-byte record) |
| a password's variables | 88 bits (20 characters) |
| a sample | 65,535 bytes: about 26 seconds at 4.88 kHz, 4 bits a sample (and the image banks it fills) |
| actors per scene (player, actors, animated areas) | 16 |
| triggers per scene | 16 |
| touch regions per scene | 32 |
| threads at a scene's start (init, actor init and update threads, scene update) | 8 |
| stack per thread | 16 words |
| distinct sprite frames | as many as fit in the engine's banks, 8 bytes each |
| animations scripts play (by name, project-wide) | 253 |
| steps in an animation (ping-pong unrolled) | 255 |
| signals | 255 |
| image banks | up to `$7F` (a 2 MiB cart); the cart size is the smallest that fits unless `romSize` says |

Scripts (each with its strings), scene data and collision grids (500 bytes each; identical
grids are shared) are packed into 8 KiB data banks, two to an image bank, from the same pool
as the pictures, each behind a three-byte far pointer: in the engine's banks for scenes and
custom scripts, and for a scene's own scripts at the end of its data, which the engine copies
to RAM as the scene starts (so a scene costs the engine's banks three bytes, however many
scripts it has). A script or a
scene's data larger than 8 KiB, or a scene's data over 1024 bytes, is an error. What stays in
the engine's 16 KiB is the engine (8,831 bytes on 2026-12-09, held to 10,240 by `tests/layout.rs`; the text box's code and font, saves and passwords,
and movement are in banks of their own, `docs/engine.md`, Banks) and the game's tables: sprites (each holds
only the animations it has), animations, frames, frame events, the scenes' and custom scripts' far pointers, a far pointer per song and effect (their data is in data banks), and the variables' initial values.

## Tests

- `crates/gc-studio/src/*`: the JSON parser, image conversion and dithering, the packer, text
  layout.
- `crates/gc-studio/tests/animation.rs`: scripts' animations, frame events, signals and
  palettes, under the BIOS (`docs/engine.md`, Animations), and their errors.
- `crates/gc-studio/tests/platformer.rs`: platformer physics, one-way cells, ladders and
  talking with B under the BIOS, the jump speed against its height, the cell errors, and a
  run through `examples/platformer` (`docs/engine.md`, Platformers).
- `crates/gc-studio/tests/features.rs`: a feature project built in memory and run under the
  BIOS (calls with parameters, loops, expressions, initial values, flags, actor and scene
  variables and threads, text, choice cancel, waiting for a button, moves, facing, visibility,
  trigger enter and leave, speed 1.5, ping-pong, left facings), every kind of error, the
  security check bank, an Aseprite sprite compiling to the same cart as its PNG sheet, and
  `Build::usage` (`usage_counts_what_the_game_takes`).
- `the_cart_icon_shows_in_the_two_cart_chooser` (`demo.rs`): the example's icon, pixel for
  pixel, in the BIOS chooser with Lights Out in the second slot.
- `crates/gcs/src/demo.rs`, `phase4_example_project_plays_like_the_phase3_demo`: phase 4's
  "done when". `examples/demo` is the phase 3 demo as a project (its art is `demo.rs`'s, as
  PNGs; `the_example_art_is_the_demo_art` keeps them equal). Compiled, it plays like the
  hand-written demo, whose screens the phase 3 tests check pixel by pixel: same input, same
  screen, through talking (yes and no), both doors twice and the third-visit script. The only
  differences allowed are a frame or two while the CPU draws the text box, because the
  compiled cart blits trimmed frames and so reaches the vblank at a slightly different point.
