# Variables and expressions

A game remembers things in **variables**: how many coins the player has, whether they've met
the old man, which answer they gave. **Variables**, in the list on the left, lists them all.

## Kinds

| Kind | Holds | Made with |
|---|---|---|
| Number | a whole number from -32768 to 32767 | **+ Number** |
| Flag | on or off | **+ Flag** |
| Constant | a fixed number with a name, such as `max_lives`. It takes no memory | **+ Constant** |

Each has a name, a starting value and a description for yourself. The list shows how many
times each is used: hover over it to see where. Rename a variable freely: every script
that uses it follows. Deleting one that's used asks first, and lists where it's used.

**+ Range** keeps a number between two values. That matters for saving: a number that only
goes from 0 to 9 takes 4 bits of the save, not 16.

The **saved** and **password** ticks say which variables go in the save and the password:
see [Saving and passwords](saving.md).

## Scene and actor variables

A scene can have variables of its own, in its inspector. They start again each time the
player enters the scene, so they suit things like "enemies beaten in this room".

An actor can have up to 4 variables of its own, in its inspector. Scripts reach them by name
from the actor's own scripts.

## Parameters

A script from the **Scripts** list can have up to 4 **parameters** (**+ Parameter**). **Call a
script** passes a number for each; inside the script, each parameter is a variable.

## Expressions

Wherever an event wants a number or a condition, you can type an **expression**:

```text
coins >= 5 and not rich
player.x < 100
gold - price * 2
```

| Write | Means |
|---|---|
| `12`, `-3` | a number |
| `coins`, `has_key` | a variable, flag, constant or parameter, by name |
| `+ - * / %` | add, take away, times, divide (whole numbers), remainder |
| `== != < <= > >=` | equal, not equal, less, at most, more, at least |
| `and or not` | both, either, the opposite (`&& \|\| !` work too) |
| `true false` | 1 and 0 |
| `min(a, b)`, `max(a, b)`, `abs(a)` | the smaller, the larger, without its minus sign |
| `rnd(n)` | a random number from 0 to n - 1 |
| `player.x`, `self.y`, `old_man.direction`, `chest.visible` | an actor's position, facing or whether it's shown. `self` is the actor the script belongs to |
| `engine.touch_col`, `engine.touch_row` | the cell of the last tap on the screen |
| `engine.touch_held` | 1 while the stylus is on the screen, else 0 |
| `key.carried`, `key.here`, `key.gone` | 1 if the object called Key is carried, in the scene playing, or out of the world |
| `key.in(cellar)`, `key.near`, `key.used` | in the scene called Cellar; within 16 pixels of the player (`key.near(24)`: 24); the one picked in the inventory |
| `gem.taken`, `gem.total`, `gem.left`, `gem.here` | how many of the kind of collectable called Gem have been collected, are placed, are left in the game, and are left in the scene playing ([Collectables](collectables.md)) |
| `engine.carried`, `engine.room` | how many objects the player carries; the scene playing's number, as objects count them |
| `engine.tick` | a count that goes up every tick |
| `engine.scene` | the scene playing: `engine.scene == garden` is true in the scene called Garden |
| `engine.choice` | the answer last picked in a question or a menu, counting from 0 (the cancel answer if B was pressed) |
| `engine.saved` | 1 if there's a save, else 0: a menu's Continue shows only if engine.saved. Only in a game where some variable is saved |
| `engine.level` | the level playing: 1 for the first level, 0 before any and after the last. In text, `{$engine.level}` shows it, so one card can print `LEVEL {$engine.level}` between every level. The levels are listed in [Game settings](editor.md#levels) |

For conditions, 0 is false and anything else is true. A flag is 1 when on.

If an expression has a mistake, the editor says what's wrong under the field, and the game
keeps the last version that made sense until you fix it.

## Watching variables

While the game plays, the panel beside its screen shows every variable as it changes. Type a
number, or tick a flag, to change it in the running game. Scene and actor variables aren't
shown there yet.
