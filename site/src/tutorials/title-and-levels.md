# A title screen and levels

This tutorial carries on from [Your first game](first-game.md). The game will begin on a
**title card** showing its name and a blinking PRESS A. The two rooms become **level 1** and
**level 2**, with an **intermission card** between them that says LEVEL 2.

## 1. A title card

Click **World**, then **+ Scene**. Under **It starts as**, pick **Title card**. Its name
becomes *Title*, and **The game starts here** is ticked. Pick any picture, then click
**Create**.

![The New scene dialog, making a title card](../images/levels-01-title-card.png)

A title card is a **Point and click** scene, so there's no player in it. Its script, under
**On entering the scene**, is ready made:

- **Print text** puts the game's name on row 3.
- **When a is pressed** goes to the next level. No level is playing yet, so that's level 1.
- **Repeat forever** prints PRESS A, waits, clears it and waits again, so it blinks.

Click the **Print "KEY QUEST"** line to open it, and change the text to *THE KEY QUEST*. The
scene shows the text where the console will print it.

![The title card's script, with the game's name changed](../images/levels-02-title.png)

The bottom of the window warns that the game has no levels yet. Until it has some, going to
the next level goes back to the start.

## 2. The levels

Click **Game settings**. Under **Levels**, click **+ Level**, and pick **Start** as Level 1's
scene. Click **+ Level** again and pick **Garden** for Level 2.

![Two levels: the start room, then the garden](../images/levels-03-list.png)

You can drag a level by its **::** handle, or use **Up** and **Down**, to change the order.
**After the last level** says where the game goes when the last one is over: the start (the
title) unless you pick another scene.

## 3. An intermission card

Back in **World**, click **+ Scene** and pick **Intermission card**, then **Create**. Its
script works out the number of the level coming into a variable of its own, prints LEVEL and
that number, waits two seconds, and goes on to the next level.

Now send the door to the card instead of the garden. Open **Start**, click the door with
**Select**, and under **Leads to** pick **Intermission**. The card has no player, so there's
nowhere to arrive.

![The door, now leading to the intermission card](../images/levels-05-door.png)

## 4. Where level 2 begins

Open **Garden**. A player marked *level 2* stands in the middle: that's where the player
arrives when level 2 begins. Drag it just inside the doorway on the left. Click it to see where
it is exactly and which way the player faces.

![Level 2's start, dragged inside the garden's doorway](../images/levels-04-garden.png)

Level 1 is marked in **Start** the same way.

## 5. Play it

Press **Play**. The title shows your game's name, and PRESS A blinks under it.

![The title card in Play](../images/levels-06-playing-title.png)

Press **Z** (the A button): level 1 begins in the first room. Walk through the door on the
right, and the card shows the level coming before the garden begins.

![The intermission card](../images/levels-07-playing-card.png)

## What you learned

- **+ Scene** can start a scene as a **Title card**, **Intermission card** or **Menu screen**,
  each with its script ready to change.
- **Levels**, in Game settings, gives the game's levels in order. **Go to the next level**
  goes through them, and `engine.level` is the level playing.
- Each level's start is marked on its scene: drag it to move it.
- One intermission card serves every level: send the end of each level to it.

A **Menu screen** adds New game, Continue and Options. To make Continue work, tick **The
save keeps the level** in Game settings; [Saving and passwords](../guide/saving.md) explains
saves. The `examples/quest` project has a title, a menu, two levels with a card between them,
and an ending.
