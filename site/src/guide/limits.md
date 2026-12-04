# Limits

The Game.com is a small machine, and a game has to fit in it. The **budget bar** along the
bottom of the editor shows how full each space is. A meter turns amber at 75% and red at 90%;
hover over it to see what it holds.

| Meter | What fills it |
|---|---|
| Code | the engine and your game's tables (sprites, animations, sounds) share 16 KiB |
| Banks | the cartridge's 16 KiB banks: pictures, recordings, and your scripts and scenes |
| Numbers | number variables: the game's, plus the most any one scene has |
| Flags | flags |
| Save data | the bits the saved variables take |

## The numbers

| Limit | Value |
|---|---|
| Cartridge | up to 2 MiB |
| Number variables (the game's plus the largest scene's) | 256 |
| Flags | 1024 |
| A save | 472 bits (59 bytes) |
| A password | 88 bits (20 characters) |
| Actors in a scene, the player and projectiles included | 16 |
| Triggers in a scene | 16 |
| Touch regions in a scene | 32 |
| Scripts running at once when a scene starts (at the start and every tick scripts) | 8 |
| A script or a scene's data | 8 KiB |
| Different sprite frames | 256 |
| Animations that scripts play, by name, in the whole game | 30 |
| Steps in one animation | 126 |
| Signals | 255 |
| A recording | about 26 seconds |
| A background | 2040 by 2040 pixels |
| Text | 3 lines of 31 characters a box; 2 with a question's answers |
| Numbers | -32768 to 32767, whole |

When something doesn't fit, the build says what and where, in the list of problems.

## Not yet

These are planned but the engine can't do them yet; using them is a build problem that says
so:

- Questions with 3 or 4 answers, text at the top of the screen, and fades between scenes.
- Scripted moves that stop at walls (they go through them for now).
- Shaking the screen.
