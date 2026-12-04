# Project files

A game is a folder of ordinary files. The editor reads and writes them, and so can you: with
a text editor, a script, or git.

```text
my-game/
  project.json        the name on the cart, the start, the player, the game's variables
  icon.png            the cartridge icon, 64x64
  scenes/*.json       one per scene: background, walls, actors, triggers, scripts
  sprites/*.json      one per sprite, beside its .png or .aseprite picture
  backgrounds/*.json  one per background, beside its .png
  scripts/*.json      scripts made with + Script
  music/*.json        tunes
  sounds/*.json       sound effects (and their .wav recordings)
  build/              what Export makes
```

The compiler reads every `.json` in those folders; nothing lists them. Every file has a
`format` (such as `gcs-scene`) and a `version`.

## Conventions

- **Ids, not names.** Everything that can be referred to has an id that never changes, such
  as `v_coins` or `sc_garden`, and is referred to by it. The name is only what the editor
  shows, so renaming changes one file. Ids are unique across the whole game.
  Animations are the exception: they're referred to by name, so "play `attack`" works for any
  sprite that has an `attack`.
- **Collections are objects, keyed by id, and saved with sorted keys**, so a change shows as
  a small diff. Lists where order matters, such as events and frames, are arrays.
- **Walls are text**, a row per 8 pixels: `.` open, `#` wall, `-` one-way, `H` ladder.
- **Expressions are trees**: `coins >= 5` is stored as
  `{"op": ">=", "args": [{"var": "v_coins"}, 5]}`. The editor shows them as text.
- **Text** can hold `{$v_coins}` to print a variable.
- **Ticks** are 1/60 of a second.

Part of a scene file (the walls cut short):

```json
{
  "format": "gcs-scene",
  "version": 1,
  "id": "sc_garden",
  "name": "Garden",
  "type": "topdown",
  "background": "bg_garden",
  "collision": [
    "#########################",
    "#.......................#",
    "...                      "
  ],
  "actors": {
    "a_old_man": {
      "name": "Old man",
      "sprite": "sp_old_man",
      "x": 70,
      "y": 78,
      "direction": "down",
      "scripts": {
        "interact": [
          { "id": "e_1", "type": "text.show", "pages": ["What a lovely garden!"] }
        ]
      }
    }
  }
}
```

## The schemas

The studio's repository has a JSON Schema for each kind of file in `schemas/`, with a
README that goes through them. An editor such as VS Code checks a file against its schema
when the file names it in `$schema`, as the examples do.

The compiler checks what a schema can't: that every id a file refers to exists and is the
right kind, that text fits its box, that saved variables fit, and so on. `gcs studio build`
is the quickest way to check a file you've changed by hand.
