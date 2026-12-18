# Project file schemas (format version 1)

JSON Schema (draft 2020-12) for GC COMplete Studio project files. The editor that writes them
is described in `docs/editor.md`, and the compiler that reads them in `docs/studio.md`.
`examples/two-rooms/` is a small project that uses most features. It
has no art yet: it exists to test the schemas.

| File | Schema | `format` |
|---|---|---|
| `project.json` | `project.schema.json` | `gcs-project` |
| `scenes/*.json` | `scene.schema.json` | `gcs-scene` |
| `sprites/*.json` | `sprite.schema.json` | `gcs-sprite` |
| `backgrounds/*.json` | `background.schema.json` | `gcs-background` |
| `scripts/*.json` | `script.schema.json` | `gcs-script` |
| `music/*.json`, `sounds/*.json` | `music.schema.json` | `gcs-music`, `gcs-sound` |
| `stamps/*.json` (a stamp's walls, variants and terrain, beside its PNG) | `stamp.schema.json` | `gcs-stamp` |
| a library's `*/asset.json` | `asset.schema.json` | `gcs-asset` |
| a library's `actors/*/*.json` | `actor.schema.json` | `gcs-actor` |
| (shared definitions) | `common.schema.json` | |

`cargo test` checks them: `crates/gc-studio/tests/schemas.rs` validates the schemas
themselves, the example project here, every studio project in `examples/`, and 25
deliberately broken copies that must fail. `crates/gc-editor/tests/schemas.rs` validates the
files the editor writes for a new project. Every schema's `$id` is
`https://schemas.gcstudio.invalid/v1/<file>`, so their references to each other resolve.

## Conventions

- **Every file has `format` and `version`.** The editor migrates old versions on load; the
  compiler accepts only the current one.
- **Ids, not names.** Everything that can be referenced has an id that never changes. Ids are
  unique across the whole project, so a reference such as `{"var": "v_coins"}` doesn't say
  which kind of variable it is: global, scene, actor or script parameter. The editor makes ids;
  the prefixes in the example (`v_`, `sc_`, `sp_`) are only for readability.
  **Exception:** animations are referenced by name, so `actor.set_animation "attack"` works for
  any sprite that has an `attack`, and `idle`/`walk`/`jump`/`fall`/`hurt` are picked
  automatically.
- **Keyed objects for collections, arrays for sequences.** Variables, actors, triggers and
  animations are objects keyed by id (or name), saved with sorted keys, so git diffs stay small.
  Events, frames and parameters are arrays because order matters.
- **Collision** is stored as text rows (`.` open, `#` solid), so it diffs and reviews well.
- **Expressions** are trees (`{"op": "+", "args": [...]}`), not text. The editor shows them as
  text and parses what the user types.
- **Text** can include `{$id}` to print a variable's value.
- **Ticks** are 1/60 s (Timer1-driven game logic).
- Discovery: the compiler reads every `*.json` in `scenes/`, `sprites/`, `backgrounds/`,
  `scripts/`, `music/` and `sounds/`. `project.json` doesn't list them.

## What the compiler must check (the schemas can't)

The compiler (`crates/gc-studio`, `docs/studio.md`) makes these checks, except the save and
music ones, which come with those features.

- Every referenced id exists and has the right kind (a `flag.set` names a flag, `scene.change`
  names a scene, a `control.call` passes no more args than the script has params).
- Ids are unique across the project; event ids are unique too.
- Collision has one row per 8 pixels of the background's height, each one cell per 8 pixels of
  its width.
- A background is 200x160; source images and Aseprite frame numbers exist.
- A scene's `props` are pictures from its sprites on the background, in drawing order: a
  still one (one frame, or `frame` given) is drawn into a baked copy of the background, an
  animated one is an animated area after the scene's own; `walls` makes its hitbox's cells
  solid (`docs/studio.md`, Props).
- A background's `animatedAreas` are added to every scene using it, before the scene's own;
  their ids are one name each, so a scene's own area can't reuse one.
- `min <= max`, `initial` lies inside the range, `text.choice.cancel` is less than the number
  of options.
- An animation's `then` names an animation in the same sprite.
- Saved variables fit in 62 bytes (496 bits); saved variables with program id `0000` are an
  error.
- Text fits the text box in the project font.
- RAM: globals, flags, scene variables and actors fit in the engine's budget.
- References to music and sounds (`mu_…`, `sfx_…`) resolve once those file types exist (phase 6).

## Not yet covered

Fonts, scrolling scenes, shmup scenes, and the assembly-routine event. Each will bump only
the schema it changes.
