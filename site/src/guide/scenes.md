# Scenes

A **scene** is one place in your game: a room, a level, a title screen. Each has a picture
(its background), walls, the characters in it, and areas that do things when the player
walks in.

## The World view

**World**, in the list on the left, shows every scene at once, with an arrow from each door
to where it leads. Scenes holding [levels](#levels) are labelled with their numbers, and gold
arrows go from each level to the next, then (fainter) from the last to where the game goes
after it. Drag scenes around to arrange them; it's only for you, and doesn't change the game.
Click a scene to open it. **+ Scene** makes a new one: give it a name and pick its picture
(you can change it later in the scene's settings).

## Title cards, intermission cards, menu screens and game over

**+ Scene** can start a scene as one of these cards instead of a room. Each is a
**Point and click** scene (no player) with its script ready, in **At the start**, to change
as you like:

| Card | Its script |
|---|---|
| Title card | **Print text** puts the game's name on row 3, PRESS A blinks on row 10, and A goes to level 1 (always the first, even after a game over or Quit to title). Tick **The game starts here** to make it the start. Add events above **Repeat forever**: it never ends, so nothing after it runs |
| Intermission card | Prints LEVEL and the number of the level coming, waits two seconds, and goes to it. Have each level end by going to this card, so one card serves every level |
| Menu screen | A **Menu** of New game (level 1), Continue and Options (a message, for you to replace). Continue is there only when the game saves something, and shows only once there's a save; it loads it and goes to the saved level, so tick **The save keeps the level** in Game settings |
| Game over card | Prints GAME OVER, waits two and a half seconds, puts the lives or energy back to full (in a game with [lives](#lives) or [energy](#energy)) and goes to the start |

The cards use the scene's picture, so draw your title on it. A new card's name follows its
kind (Title, Intermission, Menu, Game over) until you type one.

## Kinds of scene

A scene's **Kind**, in its inspector, decides how the player moves there:

| Kind | The player |
|---|---|
| Walk around | moves with the D-pad, seen from above. A talks |
| Platformer | runs, jumps with A and climbs ladders. B talks |
| Point and click | isn't there: taps on the screen and menus drive the scene |
| Shoot-'em-up | flies eight ways and fires with A. B talks |

Platformers and shoot-'em-ups have a page of their own:
[Platformers and shoot-'em-ups](action.md).

## The tools

Above the scene are its tools, as icons. The pointer on one shows its name, its key and what it
does, and while the pointer is over the scene the status bar at the bottom says what the tool
does there:

- **Select** (V): click an actor, trigger or marker to select it, drag to move it. Drag a
  trigger's corner to resize it. **Delete** removes what's selected.
- **Walls** (W): click or drag to paint walls (red) that the player and other characters can't go
  through. Clicking a wall rubs it out. Walls are painted in cells of 8 by 8 pixels.
- **Door / trigger** (D): drag out a rectangle for a new door or trigger.
- **Touch** (T): drag over the cells of the touch grid for a new touch region.
- **Props** (R): pictures on the background, such as trees, rocks and furniture (see
  [Props](#props) below).
- **New actor** (the figure, after the tools): adds a character (see [Characters](actors.md)).
- **New area** (the film strip): plays any sprite's animation in a spot of this scene, over and over (water,
  a flag, a fire): pick the sprite and its animation, and drag it into place. It isn't
  solid, and takes one of the scene's actor slots.
- **Play here** (P): plays the game from this scene, with the player where you click.

In a platformer, **Walls** also shows its three kinds of cell, **Wall**, **One-way** and
**Ladder**, to pick from (see [Action](action.md)).

At the right are the view's buttons: the grid shows or hides the walls, and the magnifiers
zoom out and in, with the zoom between them; the last button fits the scene to the space
again. Ctrl and the mouse wheel zoom too, and holding Space while dragging moves round a
scene bigger than the space.

## Props

A prop is a picture from your sprites, or the library's, put on a scene's background: a
tree, a rock, a barrel, a table. Choose **Props** (R): beside the scene are the pictures,
the game's first and then the library's. Click one, then click the scene where it goes;
a picture from the library is added to your game as you place it. Dragging a sprite from
the sidebar onto the scene places it too.

Props are placed on the 8-pixel grid (untick **Snap to 8 pixels**, or hold **Alt** while
dragging, to place them anywhere). Click one to select it, drag it to move it; **Delete**
removes it and **Ctrl+D** copies it. Beside, a prop has:

| Setting | What |
|---|---|
| Picture | the sprite it shows, and its animation, facing and frame |
| Still or Animated | still: one frame, drawn into the background, costing nothing while the game runs; animated: its animation plays, as an animated area, taking one of the scene's 16 actor slots |
| Flip | mirrored left to right |
| Adds walls | the cells its hitbox covers become walls, shown crossed: move the prop and they move with it |
| Order | to the back, back one, forward one, to the front: later props are drawn over earlier ones |
| Shades | **Lighter**, **Darker**, or a shade for each of its own, so a picture drawn for a light floor reads on a dark one |

A prop is part of the background, so actors and the player always walk in front of it. The
scene's own settings say what its props cost: nothing more when every scene with that
background has the same props, or an image bank for the picture with them drawn in when
another scene shows the background without them.

**Make it an actor**, beside a prop's Duplicate, puts an actor in its place showing the
same picture, so you can give it a script: a sign that says something, a chest that opens.
It takes one of the scene's 16 actor slots. The other way, an actor with no scripts that
stays put has **Make it a prop**; when it would be still, the actor says so, as a prop it
frees its slot. Both keep the picture where it is: a solid actor's prop adds walls, and the
way it faces and its shades come along.

## Triggers and doors

A **trigger** is an invisible rectangle. Its **On entering** script runs when the player walks
into it, and **On leaving** when they walk out.

The simplest trigger is a door: pick a scene under **Leads to**, and the trigger takes the
player there. It is named after where it leads, such as *Door to Garden*, unless you have
named it yourself. In the scene it leads to, a faint player in a dashed box, labelled *from ...*,
marks where they arrive (hover over it to be reminded). It starts just inside that scene's door back, or else just inside the doorway facing
this one (the left wall's, for a door on the right), so the player never arrives on a door.
Drag it to move it. Click it to see which door it belongs to.

A new scene in a new game has the first room's picture turned round, with its doorway on the
left, ready for a door from the first room's doorway on the right.

A door is just a trigger whose script says **Go to a scene**, so you can add events before it,
as in [A locked door](../tutorials/locked-door.md).

## The start

The game starts in the scene named under **Start in** in [Game settings](editor.md#game-settings),
at the **Start** marker. Drag the marker to move it. The start scene is listed first.

## A pause menu

In a scene with a player, **Pause menu** in **Add to the scene** (at the top of the scene's
inspector, with nothing selected) adds a pause menu to
**On entering the scene**: the Pause button opens a menu over the scene, and everything else
holds still until it closes: the player, the characters, their animations and the other
scripts. Its options are **Resume** (Pause and B pick it too), **Restart level** (in a game
with [levels](#levels)) and **Quit to title**, which goes to the start. Change them as you
like; any menu with **Pauses the game** ticked works the same way. Add one to each level's
scene. The canvas doesn't show it, since it appears only when the game is paused.

## Lives

In a scene with a player, **Lives** in **Add to the scene** gives the player lives:

- The game gets a **lives** variable, 3 at the start, unless it has one.
- **On entering the scene** prints LIVES and the number at the top left.
- **When the player is hit** calls the custom script **Lose a life** (under Scripts at the
  left), which takes a life, prints the number again and flashes the player, who can't lose
  another for a second (the game's **hurt** variable is 1 meanwhile). With none left, the
  game goes to a **Game over** card, which it makes if the game has none: it puts the lives
  back to full and goes to the start.
- If the start has no player (a title card or a menu), it puts the lives back too as it
  starts, so a new game always has them all.

What hits the player is set by **The player's "When the player is hit" runs when it is
touched by**, in the same inspector, and each character's **Group**. Add lives to
each level's scene; they all share the one variable and the one script. To take a life
another way, add a **Call a script** event for **Lose a life** to that script. A [pit or a hazard](action.md#pits-hazards-and-checkpoints)
does that itself.

## Energy

**Energy**, in **Add to the scene**, is the other choice to lives, as in an arcade adventure.
A game has one or the other: once it has energy, **Lives** is greyed, and the other way round.

- The game gets an **energy** variable, 100 at the start, unless it has one.
- **On entering the scene** prints ENERGY and the number at the top left.
- **When the player is hit** calls the custom script **Lose energy**, which takes 25, prints
  the number again and flashes the player, who can't lose more for a second. At none, the
  game goes to the **Game over** card, which puts the energy back to full.

Change how much a hit takes in **Lose energy** itself. A pit or a hazard calls it too.

## A room's name

**Show its name at the bottom**, in the scene's inspector, prints the scene's name centred on
the screen's bottom row as the scene starts, before **On entering the scene** runs: the room's
name in an adventure. It changes when you rename the scene, and must fit on one line (33
characters).

## Coins

**Coin**, in **Add to the scene**, places a coin, a [collectable](collectables.md), in a free
spot. Add it again for another, and drag each where you want it. The first makes the kind
**Coin**, which comes back each time its scene starts, and the game's **coins** variable.
Touching a coin adds one to **coins** and prints COINS and the number at the top right; in a
game with lives, every 100 coins is a life. The scene prints the count as it starts, and a
start with no player puts it back to 0. Change what a coin does in Game settings'
**Collectables**.

## Swords, enemies, keys and hearts

Two plain pieces come first in **Add to the scene** in walk-around scenes and platformers:
**Character**, someone who says *Hello!* when the player walks up and presses A (change what
they say and their sprite in the inspector), and **Door**, a way to the first other scene,
arriving by a door there if it has one (pick another scene in the door's inspector).

A walk-around scene has its own pieces, under the same **Add to the scene**:

- **Sword**: B swings a sword. The custom script **Swing the sword** sends a slash (the
  **Sword** sprite) the way the player faces, fast and for a moment. The player is then hurt
  by enemies only (group 2 in "When the player is hit" runs when it is touched by), never by
  its own slash.
- **Enemy**: a **Slime** that wanders, with its own **health** variable (3). Each slash
  takes one and flashes it, and at none it goes. Its touch takes a life: the scene gets
  lives if it has none.
- **Key**: a key to pick up. It adds one to the game's **keys** variable and prints KEYS
  and the number on the second row.
- **Locked door**: a door that blocks the way. Walking into it with a key uses the key and
  opens it; without one, it says it's locked.
- **Heart**: gives back a life, up to as many as the game starts with.

Each is made once (its sprite, its script, its variable) and then reused, so add it again for
another, or **Duplicate** one, and drag each where you want it. Change the sprites, the
numbers and the scripts as you like: they are ordinary actors and events.

## Levels

The **Levels** list in [Game settings](editor.md#levels) gives the game's levels in order.
Each is a scene, and in a scene with a player, where they arrive and which way they face. The
same scene can be more than one level. **Go to the next level** and **Go to a level** (see
[Events](events.md#scene)) go through them, and `engine.level` is the level playing.

In a level's scene, a player marked *level 1* (or its number) shows where the level begins.
Drag it to move it; click it to set where it is exactly and which way the player faces.

## Touch regions

The Game.com's screen is a touch screen. The console reads it as a grid of 13 by 10 cells,
each about 15 by 16 pixels, so a **touch region** is a group of whole cells. Its **When
tapped** script runs when the player taps one of its cells, and its **When the stylus is let
go** script when the stylus is lifted after touching one of them. A tap anywhere else runs the
scene's **When tapped elsewhere** script, and letting go there its **When the stylus is let go
elsewhere** script.

In Play, click the game's screen to tap it.

## The scene's own scripts

Select nothing (click an empty spot with **Select**) to see the scene's inspector. Besides
its name, kind and background, it has scripts:

| Script | Runs |
|---|---|
| On entering the scene | once, when the player arrives |
| Every tick | about 60 times a second, for as long as the player is here |
| When tapped elsewhere | on a tap outside every touch region |
| When the stylus is let go elsewhere | when the stylus is lifted outside every touch region |
| When the player is hit | when something touches the player (see [Characters](actors.md#hitting-things)) |

## Scenes larger than the screen

The screen is 200 by 160 pixels. A scene is the size of its background, so a larger
background makes a scene that scrolls: the view follows the player and stops at the edges.
Backgrounds can be up to 2040 pixels each way, in multiples of 8. See
[Pictures and animation](art.md).
