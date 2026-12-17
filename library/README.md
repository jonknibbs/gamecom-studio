# The studio's library

Ready-made art for Game.com games: characters, enemies, objects, collectables, effects,
backgrounds, stamps and scene templates, all original and drawn for the console's 200x160 screen and four shades. It is
CC0 (`LICENSE`): use it in your games however you like.

The editor has it built in (`crates/gc-editor/src/library.rs`): the kits' **+ Coin**, **+ Enemy**,
**+ Key**, **+ Locked door**, **+ Heart** and **+ Sword** add their sprites from it. A Library view
to browse it and add any asset is coming (phase 23 in `docs/plan.md`). Until then, an asset
can be copied in by hand: its `asset.json` lists each file and where it goes in a project.

| Folder | What |
|---|---|
| `sprites/<category>/<name>/` | a sprite: its PNG, its `gcs-sprite` JSON and `asset.json` |
| `backgrounds/<name>/` | a background: its PNG, its `gcs-background` JSON and `asset.json` |
| `stamps/<set>/` | a set of 8x8 stamps, a PNG each, and `asset.json` |
| `scenes/<name>/` | a scene template for a background, its walls painted, and `asset.json` |
| `sheet/` | the whole library on review sheets, in the LCD's colours; `walls.png` the templates' walls |
| `tools/` | the text art and the script that builds everything above from it |

## Changing it

The pictures are text: one character a pixel in `tools/sprites_art.py` and
`tools/bg_art.py` (`.` transparent, `1` light, `2` dark, `#` black). Change the text, then:

```
python library/tools/build.py          # needs Pillow
```

That writes every asset folder and the sheets again. `tools/zoom.py` draws chosen sprites
large for checking. Raise an asset's `revision` (`REVISIONS` in `build.py`) when it changes, so projects
with a copy are offered the newer one. `cargo test -p gc-studio --test schemas` checks every
file against the schemas, and `--test library` plays the scene templates in the emulator. The format is in `docs/studio.md`, The library, the shelf and props.
