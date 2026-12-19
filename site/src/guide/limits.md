# Limits

The Game.com is a small machine, and a game has to fit in it. The **meters** at the right of the
status bar, along the bottom of the editor, show how full each space is. A meter turns amber
at 75% and red at 90%; hover over it to see its figures and what it holds. **Code** starts most of the way along, because the engine
takes about 9 KiB of it in every game: its colour counts only your game's part, so it stays
green until your game fills most of what's left.

| Meter | What fills it |
|---|---|
| Code | the engine and your game's tables (sprites, animations, frames, and a few bytes a scene) share 16 KiB |
| Banks | the cartridge's 16 KiB banks: pictures, recordings, music and sounds, and your scripts and scenes |
| Numbers | number variables: the game's, plus the most any one scene has |
| Flags | flags, and a flag for each collectable placed |
| Save data | the bits the saved variables, objects and collectables take |

## The numbers

| Limit | Value |
|---|---|
| Cartridge | up to 2 MiB |
| Number variables (the game's plus the largest scene's) | 256 |
| Flags (a collectable placed is one) | 1024 |
| A save | 472 bits (59 bytes) |
| A password | 88 bits (20 characters) |
| Actors in a scene, the player, projectiles, objects and collectables included | 16 |
| Triggers in a scene | 16 |
| Touch regions in a scene | 32 |
| Scripts running at once when a scene starts (at the start and every tick scripts) | 8 |
| A script | 8 KiB |
| A scene's data: its triggers, actors and touch regions, and 3 bytes a script | 1024 bytes |
| Different sprite frames | as many as fit in the code space above, 8 bytes each |
| Animations that scripts play, by name, in the whole game | 253 |
| Frames in one animation (in each facing) | 255; 128 for ping-pong, which plays its middle frames twice |
| Signals | 255 |
| A recording | about 26 seconds |
| A background | 2040 by 2040 pixels |
| Text | 3 lines of 31 characters a box; 2 with a question's answers, 1 with 3 or 4 answers |
| Numbers | -32768 to 32767, whole |

When something doesn't fit, the build says what and where, in the list of problems.
