# The editor

When the editor starts, it shows the **start screen**: **New game...**, **Open...**, the
games you opened lately, each with a picture of where it starts (click one to open it; the **×** takes it off the list, and a game
whose folder has gone says so), and links to this book. **File › Close game** (Ctrl+W) brings
you back to it.

With a game open, the window has four parts:

- **The menus and the toolbar** along the top:
  - **File**: New game, Open, **Open recent**, Save, Save as, **Show in Explorer**, Export
    cart, Close game and Exit.
  - **Edit**: Undo and Redo.
  - **View**: the World, Variables and Game settings, then **Theme** (a dark or light look,
    or your system's) and **Size** (how big everything is).
  - **Game**: Play (or Stop), Export cart and **BIOS...**.
  - **Help**: this book, the first tutorial, **What's new** (what changed in this version;
    it also shows once after an update), **Check for updates** and **About**. At start the
    editor looks for a newer version too, at most once a day, and says so only when there
    is one; untick **Check for updates at start** to stop it. It asks GitHub for the latest
    release and nothing else.

  The toolbar on the right has Save, Undo, Redo, **Play** and **Export**. "(unsaved)" after
  the game's name means there are changes to save, and the window's title shows a dot. Hover
  over the name to see the name on the cart. The editor remembers the window's size and place.
- **The list on the left**: **Game settings**, the **World** view and **Variables**, then
  everything in your game, by kind: scenes, scripts, sprites, backgrounds, music and sounds.
  Each kind has a **+** button to add one, and folds away with the arrow by its name. The
  start scene has a flag beside it. Double-click a name to rename it (Enter keeps the new
  name, Escape doesn't), and right-click for **Open**, **Rename**, **Duplicate**, **Show in
  Explorer** and **Delete**. A copy gets a name of its own ("Cave 2") and its own variables,
  so it doesn't share them with the original. With a lot in the game, a box at the top
  filters the list.
- **The middle**: whatever you picked on the left. A scene, a sprite, a tune.
- **The inspector on the right**: the settings of what's selected in the middle.

Along the bottom, the **status bar** says what's going on. The editor builds the game again a
moment after each change, without stopping you working: **Building...**, then **Ready**. If
something stops the game from building, such as a script that uses a variable you deleted,
the status bar counts the problems instead: click the count to see them, each with where it
is. Click that to go straight to the event. Hover over something to see what it does in the
middle of the status bar. On the right, small meters show how full the cartridge is, with
the percentage beside each when the window is wide enough (see [Limits](limits.md)).

Messages about what just happened (saved, exported, reloaded) appear in the status bar, so
they never cover anything, and go by themselves after a few seconds, or with your next
change. Messages about something that went wrong appear at the bottom right and stay until
you close them. After **Export**, the message says where the
cartridge went, with **Show in folder**.

In a dialog, **Enter** presses its main button and **Escape** cancels. If a name is missing or
already used, the dialog says so before you press **Create**.

A game is a folder of PNG pictures and JSON text files, so you can change them in other
programs while the editor is open. When another program saves one, the editor loads it again
(Undo takes that back). A JSON file it can't read, perhaps saved half-finished, is left as it
was until it's saved again.

## Starting a game

**New game...** asks for the game's name and what to start from:

| Start from | What you get |
|---|---|
| One room | A walled room with a doorway and the player: the smallest game, to build up yourself |
| Top-down | A grass field seen from above: a hero with a sword (**B**), a slime to fight and a coin |
| Platformer | A cave to run and jump through (**A** jumps): a hero, a slime to stomp on and a coin |
| Shmup | A scrolling starfield: a ship that fires with **A**, a raider to shoot and a coin |
| Point-and-click | A room played with the stylus: a villager to tap and talk to, and a key to pick up |

All but One room come from the library and play straight away: press **Play**. The rest of
the library's art for that kind of game is put **on the shelf**, listed with the rest and
marked with a box, ready to use (see [Pictures and animation](art.md)); every kind's **+**
has the whole library too.

## Opening games and files

Besides **File › Open**, you can:

- **Drop a game's folder** (or its `project.json`) on the window to open it.
- **Drop a picture** (PNG, JPEG or Aseprite) on a game to import it. In a sprite's view it
  becomes a sprite and in a background's view a background; elsewhere the editor asks which,
  suggesting a background for a picture about a screen or bigger.
- **Drop a MIDI file** on a game to import it as music.
- In Explorer, right-click a game's `project.json`, choose **Open with**, and pick
  `gcstudio.exe`.

A game opens in one window only. Opening a game that's already open in another window brings
that window to the front instead.

## Not losing work

Closing the window or the game, **New game** or **Open...** with changes you haven't saved asks first:
**Save**, **Don't save** or **Cancel**. **Save as...** keeps a copy of the game in another
folder and goes on working there. If the folder you pick already has things in it, the game
gets a folder of its own inside it, named after the game.

While you work, the editor keeps a copy of your unsaved changes on the side, a few seconds
behind. If the editor or the computer stops before you save, the next time you open the game
the editor offers them back: **Restore** puts them back (Undo takes them off again),
**Discard** throws them away.

Deleting a scene, sprite, background, tune, sound or script says so in the status bar, with
**Undo** to bring it back.

## Keys

**Help › Keyboard shortcuts** (Ctrl+/) lists every key, those of the drawing tools and the
score too. **Help › Go to anything** (Ctrl+K) finds a command, scene, sprite, script, tune,
background or setting as you type its name: Up and Down choose, Enter goes there.

| Key | What |
|---|---|
| Ctrl+N | New game: a new game |
| Ctrl+O | Open: open a game |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save as: into another folder |
| Ctrl+W | Close game: back to the start screen |
| Ctrl+E | Export cart: make the cartridge |
| Ctrl+Z | Undo |
| Ctrl+Y or Ctrl+Shift+Z | Redo |
| Ctrl+D | Duplicate: a copy of the actor selected |
| Del or Backspace | Delete: remove the actor, trigger, touch region or area selected |
| F2 | Rename: type a new name for the selection, or what is open |
| F5 | Play |
| Shift+F5 | Stop: back to editing |
| Ctrl+= or Ctrl+Plus | Zoom in: the scene, the picture being drawn or the piano roll |
| Ctrl+- | Zoom out |
| Ctrl+0 | Zoom to fit |
| Ctrl+Tab | Last view: the view before this one; hold Ctrl and press Tab again to go further back |
| Ctrl+Shift+Tab | Last view, the other way |
| Ctrl+K or Ctrl+P | Go to anything |
| Ctrl+/ | Keyboard shortcuts |
| F1 | The book |

The size of everything (the editor's text and buttons) is in **View › Size**, or type *size*
in Go to anything. Tab moves from one control to the next, with a green ring round the one
the keyboard is on; Enter or Space presses it.

Each drag, stroke or typed field is one undo step.

While the game plays, the list on the left marks the scene the game is in with *(playing)*.


| Key | Game.com |
|---|---|
| Arrow keys | D-pad |
| Z | A |
| X | B |
| C | C |
| V | D |
| Enter | The console's Pause button |
| Mouse click on the screen | A tap of the stylus |

## Playing

**Play** builds the game and runs it beside the editor, in a Game.com emulator. Next to the
screen, the **live watch** shows your game's variables as they change; type a number or tick
a flag to change it in the running game. Drag the watch's edge to make it wider. **Stop**
goes back to editing. The screen is drawn at a whole number of times its size (up to 4x, as
the window allows), so every pixel is the same size.

Above the screen, Play's toolbar has:

| Button | What |
|---|---|
| Pause | Holds the game still (once it has started). It becomes **Resume**, which goes on |
| Step a frame | While paused, runs the game one frame (a sixtieth of a second), with the keys you're holding |
| Restart | Builds the game again and starts it from the beginning (or from the same place, after **Play here**) |
| Save a screenshot | Saves the screen as a 200 by 160 PNG picture |
| Mute | Plays the game without its sound |
| LCD grid | Draws thin lines between the pixels, as on the console's screen (at 3x and over) |

Under your game's variables, the watch shows the variables of the scene playing and of its
characters ("Guard: steps"), and those change the same way.

**Play here**, in a scene's tools, starts the game in that scene: move the pointer to where
the player should stand, and click. The game's real start doesn't change. While Play here is
picked, **Start with:** lets you choose values to start with: **+ Starting value** picks a
variable (the game's, or this scene's), and you set it beside its name. Try a level with one
life left, or with a door already open, without playing up to it. **×** takes one off again.
Your project's own starting values don't change.

**Script trace**, under the watch, lists each event as it starts, newest first, with where it
is: the scene and the character or trigger, or the script. An event that runs again and again
(in a loop, or **Every tick**) shows once with a count. It's the quickest way to see which
script is running, and where one stops. It only watches while it's open, and it stays open
from one Play to the next: open it, then Stop and Play again to see the first scene's events.

## The BIOS button

Play doesn't need anything from a real console: it uses the studio's own **open BIOS**. If
you have dumps of your console's BIOS, the button lets you pick their folder, and Play then
starts your game from the console's own menu. See [Getting started](../getting-started.md#do-i-need-the-gamecoms-bios).

## Game settings

| Setting | What |
|---|---|
| Name on the cart | The name in the cartridge, 1 to 9 letters, digits or symbols (made capitals) |
| Program id | Four hex digits that tell your game's save apart from other games'. 0000 means the game doesn't save; ticking **saved** on a variable gives the game one. **Change** edits it, for a game that must read another's save |
| Start in, Starting point, Facing | Where the game begins, and which way the player faces |
| Player's sprite | The sprite the player is drawn with |
| Player speed | How fast the player walks, in pixels a tick |

Platformers and shoot-'em-ups add their own settings: see
[Platformers and shoot-'em-ups](action.md).

A **tick** is one step of the game: about 60 a second.

### Levels

Below the settings, **Levels** lists the game's levels, level 1 first. Each row has the
level's scene and, in a scene with a player, which way they face as it begins (where they
arrive is marked on the scene: drag it there). Drag a level by its handle (the six dots) to move it,
or use **Up** and **Down**. **+ Level** adds one at the end; **Remove** takes one out.

| Setting | What |
|---|---|
| After the last level | Where **Go to the next level** goes after the last level: the start, or a scene you pick (an ending). The level is 0 again there, so going to the next level begins at level 1 |
| The save keeps the level | **Save the game** keeps the level playing, and **Load the save** brings it back, for a Continue |
| The password holds the level | **Show the password** includes the level, first, and a password typed in brings it back |

A scene holding a level can't be deleted until the level is taken out of the list.
