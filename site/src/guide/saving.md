# Saving and passwords

A game can keep the player's progress in two ways: a **save**, kept in the console, or a
**password** the player writes down.

## Saves

The Game.com keeps a small save for each game in its own battery-backed memory, so a save
lives in the console, not the cartridge. Each game's save is 64 bytes, and a game made here
can use 59 of them.

1. In **Variables**, tick **saved** on each variable the save should keep.
2. In [Game settings](editor.md#game-settings), the game needs a **Program id** other than
   0000: it's how the console tells your game's save from other games'. Ticking **saved**
   gives the game one if it has none.
3. Use the events: **Save the game**, **Load the save**, **If there's a save** and **Erase
   the save** (see [Events](events.md#save)).

A typical title screen asks **If there's a save**: then offers to carry on, and **Load the
save** if the player says yes. A game with [levels](scenes.md#levels) can keep the level too: tick **The save keeps the
level** (or **The password holds the level**) under Levels in Game settings. A new **Menu
screen** card does all this for you.

The same memory holds the console's own data, such as its phone book. A game made here needs
that part of it, so if anything is saved there when the game starts, the game first says
that playing erases it: **A** erases it and plays, **B** goes back to the console's menu.
Other games' saves are never touched.

### Fitting more in

Above the list, Variables shows how much of the save is used: "Saved: 16 of 472 bits". A flag
takes 1 bit. A number takes 16, unless you give it a range with **+ Range**: one from 0 to 99
takes 7.

If you change which variables are saved, older saves can't be read: the game treats them as
no save. That keeps a new version of your game from loading an old save the wrong way.

## Passwords

A password holds the variables ticked **password** in Variables, as up to 20 characters such
as `KXTB 7QMA 2HPD`. Above the list, Variables shows how long it is. It uses letters and
digits that can't be confused: no I, O, 0 or 1.

- **Show the password** shows it, in groups of four, for the player to write down.
- **Enter a password** shows a keyboard. The D-pad picks a key, A types it, and B rubs out
  the last character (or gives up, when nothing is typed). If the password is right, its
  variables are loaded and the events under **Then** run; otherwise **Else** runs.

Changing one value changes the whole password, so players can't easily make up their own.
The same ranges that shrink a save make a password shorter.
