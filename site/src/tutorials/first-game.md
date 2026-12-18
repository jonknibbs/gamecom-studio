# Your first game

In this tutorial you make a small game with two rooms. The player starts in the first, walks
through a doorway into a garden, and finds someone there to talk to. It takes about ten
minutes, and it covers the things almost every game needs: scenes, doors and characters.

## 1. A new game

Click **New game...** on the start screen (or choose **File › New game...**). Type a name for
your game, such as *Key Quest*, leave **One room** chosen under **Start from**, and click
**Create**. (The other choices start a game from the library: see
[The editor](../guide/editor.md#starting-a-game).)

![The New game dialog](../images/first-01-new.png)

The editor makes a game with one room, called **Start**, and a player standing in it. You can
see it in the **World** view, which shows every scene in your game.

![A new game in the World view](../images/first-02-start.png)

You could press **Play** already: the player walks around the room with the arrow keys. Press
**Stop** to come back.

## 2. A second room

Click **+ Scene** at the top of the World view. Call it *Garden*, leave its picture as
*Room, door on the left*, and click **Create**. The editor opens the new scene.

![The new Garden scene](../images/first-03-garden.png)

It uses the first room's picture turned round, with its doorway in the left-hand wall.
Changing a scene's picture is covered in
[Pictures and animation](../guide/art.md).

## 3. A door

A door is a **trigger**: an area of the scene that does something when the player walks into
it. This one takes the player to the garden.

1. Click **Start** in the list on the left to go back to the first room. It has a gap in its
   right-hand wall: that's the doorway.
2. Click **Door / trigger** in the tools above the scene, then drag a rectangle over the
   doorway.
3. On the right, the trigger's settings appear. Click the box under **Leads to** and pick
   **Garden**.

![Choosing where the door leads](../images/first-04-leads-to.png)

The trigger turns into a door called *Door to Garden*, and its script says **Go to Garden**.

![The finished door](../images/first-05-door.png)

## 4. Where the player arrives

Click **Garden** in the list. A faint player labelled *from Start* shows where the door brings
the player in. It is just inside the garden's own doorway, on the left, so the player comes
in by it. To bring them in somewhere else, drag it there.

![The arrival point, inside the garden's doorway](../images/first-06-arrival.png)

## 5. Someone to talk to

Still in the garden, click **New actor** (the figure) above the scene. An actor is any character or object in a scene. The
new one appears in a free spot, as an old man.

On the right, find **When the player talks to it (A), it says:** and type something, such as
*What a lovely garden!* Then drag the old man next to where the player arrives.

![The old man, with what he says](../images/first-07-actor.png)

Underneath, **On the console** shows the text box as the game will draw it, in capitals. If
what you type is too long for the box, the editor says so there instead. A blank line starts
a new box, so a character can say several things in turn.

## 6. Play it

Press **Play**. The game starts in the first room.

![Playing the game in the editor](../images/first-08-playing.png)

On your keyboard, the arrow keys are the Game.com's D-pad and **Z** is its **A** button
(**X** is B, **C** is C, **V** is D, and **Enter** is the console's Pause button). Clicking
the game's screen taps it, like the console's stylus.

Walk up level with the doorway, then right through it. You arrive in the garden where you
put the marker. Walk up to the old man, face him and press **Z**.

![Talking to the old man](../images/first-10-talking.png)

The Game.com's text is all in capitals: the console's screen is small, and capitals read
best on it.

While the game plays, the panel on the right shows your game's variables. You'll use those
in the next tutorial. Press **Stop** to go back to editing.

## 7. Keep it

Click **Save** and choose a folder for your game: an empty one, or one the editor makes the
game's own folder in. A game is a folder of ordinary files, so
you can back it up or keep it in git like anything else.

**Export** makes the cartridge image, a `.tgc` file, in the game's `build` folder. See
[Exporting and real hardware](../guide/hardware.md) for what to do with it.

## What you learned

- A game is made of **scenes**. The World view shows them all, with arrows for the doors.
- A **trigger** is an area that runs a script when the player walks in. **Leads to** makes it
  a door.
- An **actor** is a character or object. What it says when the player talks to it is the
  simplest script it can have.
- **Play** runs the game in the editor; **Save** keeps it; **Export** makes the cartridge.

Next: [A locked door](locked-door.md).
