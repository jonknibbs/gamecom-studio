# Characters

Anything in a scene that isn't part of the background is an **actor**: people, monsters,
chests, signs, bullets. The player is an actor too, in every scene.

**New actor** (the figure), in a scene's tools, adds one in a free spot. Select it to see its inspector.

Under **Actors** in the sidebar are the actors of the scene that's open: click one to select
it. The **+** beside **Actors** (**Place an actor**) has more to choose from, put in the
scene open:

- **Ready-made**: a character who says Hello!, an enemy, a key, a locked door, a heart or a
  coin, the same pieces as the scene's **Add to the scene**.
- **From the library**: actors with their scripts written, such as a shopkeeper who sells
  potions. Each says what it does.
- **Characters from the library**: people to talk to, placed saying Hello!.

**Duplicate**, beside **Delete actor**, adds a copy 16 pixels to its right, with its scripts
and its own variables (renamed, `steps_2` for `steps`), and selects it.

## Settings

| Setting | What |
|---|---|
| Name | How scripts refer to it (`old_man.x`) |
| Sprite | Its picture and animations (see [Pictures and animation](art.md)) |
| Position, Facing | Where it stands and which way it looks at the start |
| Solid | Whether the player and other actors bump into it |
| Visible | Whether it's shown at the start. **Show** and **Hide** change it |
| Shades | Drawn as it is, as a silhouette, in other shades, or flashing |

## Talking

**When the player talks to it (A), it says:** is the quickest way to give an actor words. A
blank line starts a new text box. Under it, **On the console** shows each box as the game
will draw it: in capitals, wrapped into lines, in the console's font. A box holds 3 lines of
31 characters; one that doesn't fit says so in place of its picture.

The player talks to an actor by standing next to it, facing it, and pressing A (B in
platformers and shoot-'em-ups). For anything more than words, such as questions, rewards or
moving about, use its **When talked to** script.

## Scripts

| Script | Runs |
|---|---|
| When talked to | when the player talks to it. The player can't move until it ends |
| At the start | once, when the scene starts |
| Every tick | about 60 times a second |
| When hit | when something in its **Hit by** list starts to touch it |
| When an animation ends | when an animation that plays once finishes |
| When stomped on | in a platformer, when the player lands on it, if **Stomped on** is ticked (see [Stomping](action.md#stomping)) |

## Moving by itself

Under **Moving and hitting**, **Moves** says how an actor gets about without a script:

| Moves | What it does |
|---|---|
| Stays put (scripts move it) | nothing, unless a script moves it |
| Wanders about | every second or so, stands or walks a random way |
| Follows the player | walks towards the player, and stops when it touches them |
| Patrols: walks, turns back at walls | walks the way it faces, and turns round when stopped |
| Flies straight on, round the screen | flies the way it faces, through walls, and comes back in at the other side |
| Zigzags on, round the screen | flies like that, swaying from side to side by **Sway** pixels |
| Moving platform | in a platformer: goes back and forth the way it faces for **Range** pixels, carrying the player (see [Moving platforms](action.md#moving-platforms)) |

**Speed** is in pixels a tick: 1 is about 60 pixels a second, and 0.5 is half that. Walls,
solid actors and the edges of the scene stop actors that walk. Nothing moves while a text
box is open.

In a platformer, actors that wander, follow or patrol fall, and walk only left and right.
A patrolling actor turns back at the edge of a ledge.

## Hitting things

Every actor can belong to a **group**: the player is in the player's group, and others can
be in group 1, 2 or 3. **Hit by** lists the groups whose touch runs the actor's **When hit**
script. For example, give enemies group 1, have the player's shots fly in group 2, and tick
group 2 in each enemy's **Hit by**: a shot that reaches an enemy runs its **When hit**.

A touch counts once, when it starts. Standing against an actor doesn't keep hitting it.

The scene's **When the player is hit** script works the same way for the player, with its own
**Hit by** list above it.

## Projectiles

**Launch a projectile**, an event in the **Actors** group, sends a sprite flying from an
actor's middle: in a direction, or the way the actor faces, at a speed, in a group. It flies
through other actors, and disappears when it hits something in a group it hits, a wall or
the edge of the scene, or, if you tick **Disappears after a while**, after some ticks. Each
projectile takes one of the scene's 16 actor places while it flies.

**Remove** takes an actor out of the scene for good (until the scene starts again), and stops
its scripts. The player can't be removed: hide it instead.
