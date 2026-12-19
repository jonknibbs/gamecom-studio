# Objects and puzzles

An adventure is a world of rooms full of things to pick up, carry and use in the right place:
the bone on the dog, the bucket on the fire. In the studio those things are **objects**. The
tutorial [Items and puzzles](../tutorials/items-and-puzzles.md) makes one, step by step, and
`examples/adventure` is a whole adventure built from them.

## What an object is

An actor belongs to its scene: it's put back as it was every time the scene starts. An object
belongs to the whole game. Wherever it is left, in any scene, it's still there when the player
comes back, and the save remembers it.

Objects are listed under **Objects** in the sidebar. The **+** there makes one in the scene
that's open, and you can drag it around the canvas like an actor. Its settings:

| Setting | What it does |
|---|---|
| **Name** | What the bag lists: 15 letters at most |
| **Sprite** | Its picture. The library's **Objects** and **Collectables** have plenty |
| **Starts in** | The scene it starts in, at its **x** and **y**. Or **Nowhere: something gives it**: out of the world until a script gives it to the player, or a use swaps another object for it. This is how a character hands something over |
| **The player picks it up** | Facing it and pressing the talk button (A, or B in a platformer) puts it in the bag. Untick it for things that stay put, like a lock or a sign |
| **Solid** | The player can't walk through it |
| **Its place is kept in the save** | Ticked unless you untick it. A saved object costs a few bits of the save: **Save data**, at the bottom of the window, shows how much is used |

An object takes one of the scene's 16 actor slots while it's in that scene, as actors do. A
game can have up to 64 objects.

## The bag

The player carries up to 3 objects at once. **Game settings**, under **Inventory**, changes
that (1 to 8), and sets what happens with full hands: leave the new one where it is (the
"full" line shows), or swap, where the bag asks which to put down in its place. It also sets
the lines the game says, and where the bag's menu sits on the screen.

**+ Open it with B in every scene** gives every scene that has a player two things:

- A button that opens the bag: **B** in a top-down game, or **C** when a scene is a
  platformer (B talks there) or B swings a sword. The object picked is then used where the
  player stands. The custom script it calls, **Use something**, is yours to change.
- The adventure's tap, for the stylus. A tap on the player opens the bag. A tap on someone
  within reach talks to them, or picks up the object tapped. With an object in hand, a tap on
  someone uses it on them, and a tap on the player puts it down.

## Using an object

An object's **Using it** table lists what using it does. Each entry is:

- **Used on**: an actor (the entry fits when the player faces them, close enough to talk), a
  trigger (when the player stands in it), or anywhere.
- **Then**: **the player keeps it**, **it's used up**, or **it's swapped for** another object,
  which the player carries from then on. This happens as the use begins, so a script that goes
  to another scene (an ending, a door it opens) still uses the object up.
- A script, for what else happens: words, a flag set, a door opened, a chest's animation.

When the player uses the object, the first entry that fits runs. If none fits, the game says
the inventory's "nothing happens" line (*That doesn't help.*). The arrows beside an entry
change the order.

Scripts can also ask about objects. In an expression, `key.carried` is 1 while the player
carries the key, `key.in(cellar)` while it's in the cellar, and `key.near` while it's within 16
pixels of the player in the scene that's playing. The events under **Objects** give, move, put down, use and
take away objects ([Events](events.md#objects)).

## The puzzle check

Every build plays the game out roughly: from the start scene, through the doors that can open
and the scripts that can run, gathering the objects that can be got and the uses that can
happen. It warns about:

- an object that can never be carried: it starts in a room the player can't reach (is it
  behind the door it opens?), or it starts nowhere and nothing gives it;
- an entry of a Using it table that can never happen, such as a use on someone the player can
  never get to.

The check is generous: anything it can't follow counts as possible. So when it does warn,
something is wrong. Click the warning to go to the object.

## The example

`examples/adventure` is six rooms seen from above, made from the library's scenes: a home, a
village, fields, a forest, a dungeon and a castle. Grandpa gives hints. The guard won't let
anyone into the castle until a potion helps him. The villager trades her old key for the gem
she lost in the forest, and the key opens the dungeon's chest. The star inside goes back above
the castle's throne, which ends the game. It plays with the buttons or the stylus. Open it to
see how each puzzle is put together, or press Play.
