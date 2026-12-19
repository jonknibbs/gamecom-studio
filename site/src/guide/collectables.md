# Collectables

Coins to grab, gems hidden around the world, hearts in hard-to-reach places: things the
player collects by touching them, and that the game counts. They work in every kind of scene:
walk-around, platformer and shoot-'em-up.

## Kinds and the ones placed

A game has **kinds** of collectable, such as Coin and Gem, and places as many of each as it
likes in its scenes. Each kind has:

| Setting | What it does |
|---|---|
| **Name** | What it's called in the editor, in expressions (`gem.taken`) and in text (`{$Gem}`) |
| **Sprite** | Its picture. The library's **Collectables** have coins, gems, stars, hearts and more |
| **Comes back each time its scene starts** | Ticked, it's like a coin: collected again on every visit, and not kept in the save. Unticked, each one stays collected for good: across scenes, after a Game over, and in the save |
| **On collect** | A script that runs each time one is collected, after it's counted: play a sound, add to a score, give a life |

**New collectable**, among the tools above a scene's canvas, places one in a free spot: of
the kind last placed in that scene, or a new Coin in a game that has none yet. Drag it where
you want it. Its inspector picks its **Kind**, or makes a new kind from the library's; below
that are its kind's settings, shared by every one of that kind.

Game settings lists the kinds under **Collectables**, each with how many are placed. **+ Kind**
makes another from the library's. Deleting a kind deletes every one placed.

The scene list shows a coin and a number beside each scene that has collectables. Hover over it
to see what they are. The world view writes the same under each scene: *3 Gems, 1 Coin*.

![A gem's inspector: its kind and place, then every gem's settings](../images/collectables-01-inspector.png)

## Counting them

Expressions ask each kind how many:

| Write | Means |
|---|---|
| `gem.taken` | how many have been collected, in the whole game |
| `gem.total` | how many are placed in the whole game |
| `gem.left` | how many are still to collect, in the whole game |
| `gem.here` | how many are still to collect in the scene playing |

Text shows the same counts: **Print text** with `Gems {$Gem}/{$Gem.total}` prints *Gems 3/20*.
Put it in a scene's **On entering the scene**, and again in the kind's **On collect**, to keep
it up to date. `{$Gem.left}` and `{$Gem.here}` work too.

For a kind that comes back, `taken` counts every one collected since the game was switched on.

## Events

Two events, in the **Objects** group of **+ Event**:

| Event | What it does |
|---|---|
| If all are collected | Runs **Then** if every one of a kind has been collected, in **this scene** or **the whole game**; else **Else**. Open a door once the room's gems are all gone |
| Put collectables back | Every one of a kind (or of every kind) is back where it was placed, and none are counted collected: for a new game. In the scene playing they come back when it next starts |

A Game over doesn't put them back by itself. A title card that starts a new game can, with
**Put collectables back**.

## Coins

**Coin**, in **Add to the scene**, places a coin. The first one makes the kind **Coin**, which
comes back each time its scene starts, and the variable **coins**: what the player has to
spend, so a shopkeeper can take some. Coin's **On collect** adds one to **coins** and prints
COINS and the number at the top right, and in a game with lives every 100 coins is a life.
Untick **Comes back** to make each coin a one-off.

## What it costs

Each collectable that stays collected is one bit of the save, and its kind's count a few
more. **Save data**, at the bottom of the window, shows how much of the save is used. Past its
472 bits the build says how many of them are collectables. A kind that comes back costs
nothing there.

While its scene plays, a collectable takes one of the scene's 16 actor slots, as actors do.
Once it's collected, the slot is free again.
