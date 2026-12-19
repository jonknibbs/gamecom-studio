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
`save.erase`, `object.move`, `object.remove`, `object.reset`, `object.carry`, `object.drop`, `object.use`, `inventory.open`, `inventory.tap`, `collectable.if_all`, `collectable.reset`, `raw.bytecode`. Disabled events are left out.

Objects (phase 16, milestone 1; `docs/engine.md`, Objects): `objects` in project.json, keyed
by id, each a `name`, a `sprite`, a home `scene` with `x` and `y` (its sprite's origin; it is
kept by the 8x8 cell its hitbox's top-left is nearest), or `nowhere` with no place (out of the
world until something gives it, as a character hands something over: milestone 7), `solid`
and `saved` (true when left out). They stay where they were left, across scenes. `object.move` puts one in a `scene` at
`x`, `y`, `object.remove` takes it out of the world, and `object.reset` puts every object
back home; in the scene playing an object appears or goes at once. The condition
`{ "object", "in" }` is 1 when it is in a scene (an id, `here` for the scene playing,
`carried` or `nowhere`), and `{ "object", "near" }` when it is in the scene playing within
`near` pixels of the player; `engine.room` is the scene playing's index. An object that an
event moves and that is `saved` is kept in the save beside the variables. At most 64 objects,
and a scene's player, actors, animated areas and the objects that start there take at most 16
slots. The inventory (milestone 2): an object with `carry` (true when left out) is picked up
with the talk button, facing it; `inventory` in project.json gives the `size` (1-8, 3),
`whenFull` (`leave` with `fullText`, or `swap`), `noRoomText` and the menu's `row`, `column`
and `columns`. `object.carry` gives the player an object, `object.drop` puts one (or `$used`)
where the player stands, `inventory.open` shows the menu of what's carried (names of at most
15 characters), `{ "object", "used": true }` is the one picked there, and `engine.carried`
counts them. Using objects (milestone 3): an object's `uses` lists what it does, each entry
`on` an actor, a trigger or `anywhere`, with a `script` and `then` (`keep`, `take`, or
`{ "swap": object }`, done as the use begins, so a script that changes scene still takes it);
`object.use` (an object, or `$used`) runs the first entry that fits
(the player in the entry's scene facing its actor within reach, or in its trigger), or shows
the inventory's `useText` when none does. Played with the stylus (milestone 5): `inventory.tap`
in a scene's `touch` script makes a tap on the player open the inventory (or, with an object
in hand, put it down), a tap on an actor in reach talk to it (an object: pick it up) or use
the object in hand on it, and a tap elsewhere use the object in hand there. The editor edits
objects in their home scene (milestone 6, `docs/editor.md`). The build checks that each
puzzle can be solved (`puzzles.rs`): it plays the world out loosely, from the start scene
through the scripts that can run (an If's branches by the values its variables can hold),
gathering the scenes reached, the objects got and the uses that can happen, and warns about
an object that can never be got (`objects.<id>`) or an entry of its Use table that can never
happen (`objects.<id>.uses[n]`), as when the only way to it is through the door it opens.
What it can't follow counts as possible, so it only warns about what can never happen.

Collectables (phase 16, milestone 8; `docs/engine.md`, Collectables): `collectables` in
project.json, keyed by id, are the kinds, each a `name`, a `sprite`, `comesBack` (false when
left out) and an On collect `script`; a scene's `collectables`, keyed by ids unique in the
project, place them, each a `kind`, `x` and `y` (its sprite's origin). They need no engine
code: `load` (`project::expand_collectables`) makes each one placed an actor of the scene
with its id (not solid, hit by the player), a hidden flag `_has_<id>`, and each kind a hidden
number `_got_<kind>` (0 to how many are placed) and its script a custom script
`_collect_<kind>`. Touched, a collectable hides, sets its flag, adds one to its kind's count,
calls the kind's script and goes. Each scene's init starts with one event for each placed in
it: one taken goes at once, or, of a kind that comes back, its flag is cleared. The flags and
counts of a kind that doesn't come back are saved (a bit each, and the count's range); of one
that does, nothing is, and its count goes on up. `save.load` in a scene also takes away that
scene's ones the save has taken. The expression `{ "collectable": kind, "count" }` is `taken`
(the default), `total`, `left` or `here` (left in the scene playing: its own flags in a
scene's scripts, else each scene's by `engine.room`); text shows `{$kind}`, `{$kind.total}`,
`{$kind.left}` and `{$kind.here}`. `collectable.if_all` (a `kind`, `in` `scene` or `world`,
`then` and `else`) and `collectable.reset` (a `kind`, or every kind) clear the flags and the
count; the ones in the scene playing come back when it next starts. Past the save's bits the
error says how many are collectables. `crates/gc-studio/tests/collectables.rs`, under both
BIOSes.

Platformers (phase 7): `platformer` scenes, whose player runs, jumps with A (higher while it
is held) and climbs, pulled down by gravity, and talks with B; collision cells `-` (one-way:
stood on from above, passed through otherwise) and `H` (ladder), which other scene types
refuse; `player.platform` in project.json (`jumpHeight` in pixels, `gravity` and `maxFall` in
pixels a tick; since phase 12 `runButton`, `none`, `b`, `c` or `d`, and `runSpeed` in pixels a
tick; since phase 16 `jump`, `steer` or `fixed`); and the player's `jump`, `fall`, `climb`, (with a run button) `run` and (with a fixed jump) `roll` animations, picked by name
(`docs/engine.md`, Platformers). `examples/platformer` is a two-screen example. A fixed jump
(an adventure's) keeps the way Left or Right was held as it started, at the whole height,
rolling; a wall stops its way across, and walking off a ledge falls straight down. A scene's
`showName` (`true`, or `{ "row", "ink" }`) prints its `name` centred on row 12 as it starts,
before its init; the name must fit a line.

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
scripts, the scene's `touch` script for a tap outside them, `release` scripts (the scene's
and each region's) for letting the stylus go, `input.wait` with `"touch": true` or
`"release": true`, and the engine values `touch_col`, `touch_row`, `touch_held` and `tick` in
expressions (`engine.touch_col` in the editor).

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
| saved variables, objects and collectables | 472 bits (59 bytes of the BIOS's 64-byte record) |
| a password's variables | 88 bits (20 characters) |
| a sample | 65,535 bytes: about 26 seconds at 4.88 kHz, 4 bits a sample (and the image banks it fills) |
| actors per scene (player, actors, animated areas, and the objects and collectables in it) | 16 |
| objects | 64 |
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

## The library, the shelf and props (phase 23)

Decided on 2026-12-17 (phase 23, milestone 0, `docs/plan.md`). The library's files exist and
the compiler reads the shelf (milestone 3a); the editor has My library (milestone 3b) for
sprites, backgrounds, songs, sounds and stamps, and for scripts, actors and scenes with what
they use (milestone 3c); the compiler builds props (milestone 6, `src/props.rs`), and the
editor places them (milestone 5). Nothing here changes the engine.

### The library's files

`library/` in the repository is the studio's library, shipped in the portable zip beside the
examples. Each asset is a folder holding its own studio files, exactly as they go into a
project, and an `asset.json` (`schemas/asset.schema.json`):

```
library/sprites/<category>/<name>/   <name>.png, <name>.json (gcs-sprite), asset.json
library/backgrounds/<name>/          <name>.png, <name>.json (gcs-background), asset.json
library/stamps/<set>/                a PNG a stamp, asset.json
library/scenes/<name>/               <name>.json (gcs-scene: a background's template, its walls painted), asset.json
library/actors/<name>/               <name>.json (gcs-actor: an actor to place in any scene), asset.json
```

A `gcs-actor` file (`schemas/actor.schema.json`) holds an `id`, a `name` and `actor`: what a
scene's `actors` holds for one, under the id its own scripts use. Only libraries have them;
placing one copies `actor` into a scene, at the place chosen.

| `asset.json` | What |
|---|---|
| `id` | its folder from the library's root (`sprites/enemies/slime`), never changed |
| `kind` | `sprite`, `background`, `stamps`, `scene`, `actor`; My library adds `music`, `sound`, `script` |
| `category` | a sprite's heading in the Library view: `character`, `enemy`, `object`, `collectable`, `effect` |
| `tags` | kinds of game (`top-down`, `platformer`, `shmup`, `touch`) and places (`forest`, `dungeon`, `town`, `space`) |
| `credit`, `licence` | who made it, and its SPDX licence (`CC0-1.0` for the studio's) |
| `revision` | raised when the asset changes, so a copy knows a newer one is there |
| `files` | each file in the folder and its path in a project (`"slime.png": "sprites/slime.png"`) |
| `needs`, `variables` | for scripts, actors and scenes (My library, below) |
| `stamps` | for a set of stamps: what each says beside its picture (`"rock.png": {"walls": ["#"]}`, `"grass.png": {"variants": 3}`, `"path_edges.png": {"terrain": true, "ground": "grass.png"}`) |

**A stamp's walls.** A stamp can bring walls: `walls`, a row of cells per 8 pixels of its
height and a cell per 8 pixels of its width, written as a scene's collision is (`.` open,
`#` solid, `-` one-way, `H` ladder). A set says them in its `asset.json`'s `stamps`; a stamp
in a project says them in `stamps/<name>.json` beside its picture (`gcs-stamp`,
`schemas/stamp.schema.json`), which comes with it when it's copied in, renamed, deleted or
saved to My library. A library object used as a stamp (a one-frame sprite of the Objects
kind) has the cells its hitbox covers at least half of. Stamping in a background shown with
a scene's walls paints them into that scene's collision, each of the stamp's cells into the
scene cell its middle lands in (one-way and ladder cells in platformers only). Stamps never
reach the cart, and the compiler never reads `stamps/`.

**Variants.** A stamp can hold several pictures of one size side by side in its PNG, with
`variants` (2 to 32) saying how many, beside its walls (which are each one's). Each stamp
painted is one of them, chosen by a hash of where its top-left lands, so a field of grass
doesn't look tiled, the same place always gets the same one and the ghost shows it; a
pattern fill chooses one a tile. A picture whose width doesn't divide by `variants` is one
stamp.

**Terrains.** A stamp with `"terrain": true` is a terrain (a path, water, a cave's edge),
painted with the editor's terrain brush. Its picture (each variant's) is a sheet of 5 by 3
square cells of an even size, 8 or 16 pixels: on the left a 3x3 block, the outer corners,
the edges and the middle, as a patch of the terrain looks; on the right, in the top two rows,
a 2x2 block of the inner corners, as a patch of ground surrounded by the terrain looks (a
hole in the middle); the bottom two cells unused. The brush paints whole cells of that size,
lined up from the picture's top-left, and draws each cell as four quarters, each taken from
the sheet by the three cells beside that corner (across, up or down, and the diagonal): the
middle, an edge, an outer or an inner corner. So any shape fits, a path one cell wide and
diagonals too, and a cell painted or erased redraws the cells round it; the order of the
strokes makes no difference. `ground` names a stamp (in a project its path, in a set its
file) painted as a pattern under the sheet's see-through pixels and where the terrain is
erased; it comes into the game with the terrain. Which cells are terrain is read back from
the picture (a cell each of whose quarters is one the sheet draws there), so nothing else is
kept, and a cell drawn over by hand stops being terrain. A terrain's `walls` is one cell
(`["#"]`): the wall each cell painted gives the scene whose walls are shown (a pond or a
rock face is solid; a 16-pixel cell covers four), and erasing opens them again.

The pictures are drawn as text in `library/tools/` (`sprites_art.py`, `bg_art.py`) and
`python library/tools/build.py` writes every folder and the review sheets in
`library/sheet/` from them, so a change to a picture is a change to its text, then a build.
Sprites follow the studio's conventions so they play as they are: the editor's own layout
(`"layout": "frames"`, a row per animation and facing, animations with the same frames
sharing a row), the animation names the engine picks (`idle`, `walk`, `jump`, `fall`,
`climb`, `hurt`; an enemy's `idle` and `walk` are the same frames), other states as
animations a script plays (a chest's `open`, a lever's `on`, a switch's `pressed`), the
origin under the feet of anything that stands (8,16 for a 16x16 character) and at the middle
of anything that flies, and a hitbox that is what blocks: a character's feet, the bottom half
of an object, a tree's trunk. Ids are `sp_<name>` and `bg_<name>`; a clash in a project is
settled when the asset is added (below). `crates/gc-studio/tests/schemas.rs`
(`the_library_validates`) checks every file in `library/` against its schema and every
`asset.json` against its folder.

The library is CC0 (`library/LICENSE`): a game's maker may ship its art in their game,
change it and sell the game, and owes no credit (`library/CREDITS.md` gives it anyway). The
rest of the repository stays MIT.

### The shelf

`project.json` gains `shelf`, a list of ids: assets whose files are in the project but not
in the game. A project without one (every project made before this phase) has everything in
the game. The compiler loads every file as now, then drops the shelved ones before anything
else, so their ids, pictures, music and scripts are neither checked, numbered nor built; the
editor still keeps every id unique, shelf included. A reference from the game to a shelved
asset is an error that names it (`"sp_hero_2" is on the shelf`: the compiler's "there is no
sprite", "doesn't exist" and "is not a script" errors, rewritten when the id is shelved), and
the editor offers **Add to game** as its fix. `crates/gc-studio/tests/shelf.rs` checks that a
shelved song and script aren't built, a broken shelved file isn't checked, and each kind of
reference says the shelf.

What the shelf saves, measured on 2026-12-17: sprites and backgrounds already cost nothing
when nothing uses them (a sprite record is made for each use, a background's banks for the
scenes using it), so for them the shelf keeps the build from checking files nobody uses. Music,
sound effects and samples are built whether or not anything plays them (a song's data bank,
a sample's image banks), and every custom script is compiled; for those the shelf is a real
saving. Stamps never reach the cart, so they are never shelved: a project's stamps and the
libraries' stamp sets are all in the Stamp tool's palette. An actor from a library doesn't sit on the
shelf either: placing it in a scene adds it, and what it needs comes onto the shelf or into
the game with it.

### My library

The user's own library, in the same layout as the studio's with `music/`, `sounds/`,
`scripts/`, `actors/` and `scenes/` beside `sprites/`, `backgrounds/` and `stamps/`. It is
`%APPDATA%\gcstudio\library` (`~/.config/gcstudio/library` elsewhere) unless the editor's
settings choose another folder, which may be a synced or shared one. **Save to My library**
writes an asset's files and its `asset.json`, with:

- `needs`: the assets it uses, saved beside it if My library hasn't got them (a script's
  sprites and sounds and the scripts it calls; an actor's sprite and scripts; a scene's
  background, sprites, music and scripts, its actors held in its own file).
- `variables`: the game variables, flags and constants it uses (not its needs', which list
  their own): the `id` its files use, the `name`, the `kind` (`number`, `flag`, `constant`)
  and what a new one starts as (`initial`, `min`, `max`, a constant's `value`,
  `description`). Adding it lists them in a dialog, each matched to the project's of the
  same name and kind, made new (named as the library's, numbered if that's taken), or
  mapped to another, before anything changes; then every id in the copies is changed to
  the project's at once.

What a copy defines (a scene's actors, triggers, areas and variables; an actor's
variables; a script's parameters) keeps its id where the project hasn't got it and gets a
fresh one where it has, its local variables' names are made free, and its events are
numbered afresh. A need the project already has a copy of (the same asset, at its revision
or newer) is used, not copied again. An actor whose scripts name another thing of its
scene (an actor, a trigger, an area, a scene variable, the scene) can't be saved alone:
the editor names them, and saving the whole scene is the way.

A copy in a project remembers where it came from: its file gains
`"from": {"library": "studio" | "mine", "asset": <id>, "revision": <n>}` (`$defs.from` in
`common.schema.json`, optional in the sprite, background, music and scene schemas; the
compiler ignores it). My library's `asset.json` may leave out `credit` and `licence`, which
only the studio's own must give (CC0). **Update from My library** (or the studio's) is offered
when the library's revision is higher, and replaces the copy as one undo step. The two
libraries never clash: each has its own heading, and an asset's library is part of where
it came from. Adding an asset whose file names or ids are taken in the project gives the
copies new ones (`slime_2.png`, a fresh id, the name "Slime 2"), rewriting the references
inside the copied files.

### Props

A scene gains `props`, an array in drawing order (later ones on top), each:

| Field | What |
|---|---|
| `id` | the prop's own id |
| `sprite` | a sprite in the game (placing a library picture adds it first) |
| `animation`, `facing` | which picture of it (`idle` and its first facing unless given) |
| `frame` | a frame of that animation: the prop is that still picture |
| `x`, `y` | where its origin is, as an actor's |
| `flip` | mirrored left to right about its origin |
| `walls` | its hitbox's cells become walls |
| `shades` | pens for its pens 1-3 (`[1, 2, 3]` unless given) |

A prop with one frame, or with `frame` given, is **still**: the compiler draws it into the
scene's background, and it costs nothing at run time. A prop whose animation has several
frames and no `frame` is **animated**: it becomes one of the scene's animated areas, which
take actor slots (the 16 are the player's, the actors' and the areas'), so it costs a slot
and its sprite's frames, as an area does today. The editor says which a prop is.

The compiler builds, for each scene with still props, a **baked background**: its background's
pens with each still prop's frame drawn over them, at its origin, flipped if asked, its
shades mapped, pen 0 (the sprite's transparency) leaving the background as it was. The engine
needs nothing new: a baked background is a background. Scenes with the same background and
the same still props share one baked background, and a background no scene uses unbaked isn't
built. Blocks (256x256, an image bank each) are compared by their pixels, so a scrolling
scene's props cost only the blocks they touch, and identical blocks anywhere are stored
once. The baked pictures go into the build folder (`build/baked/<scene>.png`) for checking.
A background that only scenes with props use isn't built as it is: the baked copy takes its
place and costs nothing more.

What a baked background costs, measured on 2026-12-17: a one-screen background is one 16 KiB
image bank, of the 110 a 2 MiB cart has (`DEMO`: 2 scenes, 2 image banks, 4 of 110 cart
banks; `LONG WALK`, a scrolling scene: 4 image banks). Its picture takes 8,000 bytes of the
bank; sprite frames take the rest, as they do now. So a one-screen scene with props costs one
more image bank than it would without, and the cart grows to the next size only when the
banks run out (`romSize`). The budget bar's image banks count them, and the scene's inspector
gives what its props cost ("Props: 1 image bank").

**Walls.** A prop with `walls` makes solid every cell its hitbox covers at least half of,
along each axis, at its place and flipped as it is drawn. They are merged into the scene's
collision when it's built; the scene's own `collision` stays as it was painted, so moving
the prop moves its walls. In a platformer they are solid cells.

**Shades.** A prop's pen 0 is always transparent, as a sprite's is, so the background shows
round it. `shades` lets a prop drawn for a light floor read on a dark one: the editor offers
Lighter and Darker (each pen one shade along, held between 0 and 3) and a choice for each pen.
Dithering is part of the picture and is drawn as it is; nothing is blended.

A prop must lie at least partly on the scene; one wholly off it is an error. A prop is
always under every actor and area, since it is part of the background.

## Background layers (phase 29)

Decided on 2026-12-19 (phase 29, milestone 0, `docs/plan.md`) and built in the editor the same
day (`crates/gc-editor/src/layers.rs`, the Layers section of the background view; the book's
Pictures and animation, Layers). Nothing here changes the compiler, the engine or a cart: **the editor flattens the layers into the
background's `source` every time it saves**, and everything else reads `source` as before.

### The format

A background gains `layers` (`schemas/background.schema.json`), an array bottom first. Each
layer has an `id` (unique in its background: nothing outside it names a layer), a `name`, and
optionally `hidden` and `locked`, and is one of two kinds:

| Kind | Fields | What |
|---|---|---|
| picture | `picture`, and `import` if imported | A picture the background's size. One the editor drew is a PNG of the four greys (`image::GREYS`) with see-through pixels (alpha 0). One imported keeps the original picture and its import settings, as a background does today; its see-through pixels (alpha under 128) stay see-through |
| stamp | `stamps` | Stamps placed as items, in drawing order: `stamp` (its PNG in the game, `stamps/<name>.png`), `x` and `y` (its top-left), `flip`, `variant` (the one chosen when it was placed, so moving it doesn't change it). Drawn from the stamps each time (milestone 3) |

```json
"source": "backgrounds/house.flat.png",
"layers": [
  { "id": "ly_floor", "name": "Floor", "picture": "backgrounds/house.png" },
  { "id": "ly_rug", "name": "Rug", "picture": "backgrounds/house.layers/ly_rug.png" },
  { "id": "ly_furniture", "name": "Furniture", "stamps": [{ "stamp": "stamps/table.png", "x": 96, "y": 64 }] },
  { "id": "ly_notes", "name": "Notes", "picture": "backgrounds/house.layers/ly_notes.png", "hidden": true }
]
```

The version stays 1: `layers` is optional, and the compiler already ignores fields it doesn't
read. A background without `layers` is one picture, exactly as before, and the editor shows it
as one layer; it gains `layers` only when it's given a second layer (or a layer is renamed,
hidden or locked), so a background opened and saved unchanged keeps its files as they were.

### Its files

When a background first gains `layers`, its picture becomes the bottom layer **where it is**:
`source`'s file, and `import` if it has one, move into the bottom layer's `picture` and
`import`, and no file moves. `source` becomes a new file, `backgrounds/<stem>.flat.png`. New
picture layers are `backgrounds/<stem>.layers/<layer id>.png`. Rename, Duplicate, Delete, the
shelf, My library and the library's assets carry the `.flat.png` and the `.layers/` folder
with the background, as they carry its picture now (milestone 1).

A library folder holds no folders (`schemas/asset.schema.json`, `files`), so there a layer's
picture is `<stem>.<layer id>.png` and a stamp a stamp layer places is `stamp.<name>.png`, each
mapped by `files` to its place in a project (`backgrounds/<stem>.layers/<layer id>.png`,
`stamps/<name>.png`). The stamp comes into a game that hasn't one of that name. The studio's
library backgrounds are layered this way (revision 2: the ground, then paths, water and walls,
then scenery; `library/tools/bg_art.py`), and flatten to the pictures they were.

### Flattening

The flattened picture is the background's size. For each pixel, the top shown layer that
paints it gives its shade; where no shown layer paints, the pixel is the lightest shade (pen
0). Hidden layers are left out, so they never reach the cart: a layer can hold notes or a
guide. `locked` only stops the editor drawing on it. The editor writes `source` as a PNG of
the four greys, with no `import`, in the same change (one undo step) as whatever changed what
it shows: a layer drawn on, shown or hidden, reordered, merged or deleted, or a stamp that a
stamp layer places edited.

So the compiler, `gcs img`, props' baked backgrounds and the budget read one four-shade
picture, as now, and a project built by an older `gcs` is the same cart. The canvas draws the
same flattening, so the editor shows what the cart will.

### Changes made outside the editor

- **A layer's picture** saved by another program (Aseprite, say) reloads, as pictures do
  now (`outside.rs`), and the editor flattens it into `source` as an ordinary change.
- **`source`** that doesn't match the layers' flattening, found when the project opens or when
  another program saves it (an older editor drew on it, or someone edited the flat picture):
  the editor can't tell which layer the change belongs to, so it asks. **Keep it as a layer**
  adds the picture as a new top layer, opaque, so the canvas shows what's in `source` and
  nothing is lost; **Use the layers** writes the flattening over it.
- `gcs studio build` reads `source` only. A layer edited outside the editor reaches the cart
  once the editor has flattened it; until then the build uses the last flattening.

### Imports, Replace picture, Adjust the picture

- **Import a picture** for a new background makes one as today: no `layers`.
- **Import as a layer...** in a background's Layers list adds an imported picture layer on
  top of the chosen one, through the import window; the picture's see-through pixels stay
  see-through.
- **Adjust the picture...** and **Replace picture...** act on the chosen layer when the
  background has layers, and on its one picture when it hasn't. On a drawn layer, Replace
  picture makes it an imported one.
- Drawing on an imported layer turns that layer into shades first, as **Turn it into shades**
  does for a background today; the others are untouched.

### What doesn't change

- **Animated areas** are sprites drawn over the background at run time, so they don't read the
  picture. **Animate this area** takes its first frame from what's seen (the flattening).
- **Props** (phase 23) stay sprites placed in one scene; the build bakes them over `source`.
- **Stamps' walls** go into the scene shown as they're stamped, whatever the layer. A stamp
  layer's item taking its walls with it when moved is milestone 3's.
- The terrain brush and the pattern brush draw on picture layers. A stamp layer holds
  ordinary stamps and their variants.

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
