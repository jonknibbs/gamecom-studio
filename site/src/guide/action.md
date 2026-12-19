# Platformers and shoot-'em-ups

A scene's **Kind** can make it a platformer or a shoot-'em-up. A game can mix kinds: a
walk-around village with a platformer cave. To start one ready to play, choose **Platformer**
or **Shmup** in **New game** ([Starting a game](editor.md#starting-a-game)).

## Platformers

In a platformer, the player walks with left and right and jumps with **A**: hold A to jump
higher, tap it for a little hop. **Down and A** on a one-way platform drops through it. **B**
talks.

**Walls** offers three brushes in a platformer:

| Brush | What |
|---|---|
| Wall | solid ground and walls |
| One-way | a platform (an orange plank) the player jumps up through and lands on |
| Ladder | climbed with up and down (green rails). The player can stand on its top |

Clicking a cell of the brush's kind rubs it out. If you change a platformer to another kind,
its one-way and ladder cells become open; the editor says so, and **Undo** brings them back.

In [Game settings](editor.md#game-settings), once the game has a platformer scene:

| Setting | What |
|---|---|
| Jump height | how many pixels a full jump (A held) rises |
| Jump | **Steered**: Left and Right steer a jump in the air, and letting go of A early jumps lower. **Fixed**, as in an arcade adventure: a jump goes the way Left or Right was held as it started (or straight up), always the full height; nothing steers it until it lands, a wall stops it going across, and walking off a ledge falls straight down |
| Gravity | how much faster the player falls each tick, in pixels a tick |
| Fastest fall | the most pixels a tick the player falls |
| Run while holding | a button (B, C or D) the player holds to run, or nothing: no running |
| Run speed | how fast the player runs, in pixels a tick (shown once a run button is picked) |

The player's sprite can have `jump`, `fall`, `climb` and `run` animations, played by name:
while rising, while falling, on a ladder, and running. With a fixed jump, it also plays
`roll` all the way through a jump (up and down); falling off a ledge still plays `fall`. A
sprite without `fall` or `roll` uses `jump`; one without `run` uses `walk`; one without the
others uses `idle`. A player runs on the
ground and in the air, but climbs ladders at its usual speed.

If B is the run button, it still talks: pressing it next to a character starts their
conversation. Pick C or D to keep the two apart.

Actors that wander, follow or patrol fall too, and walk only left and right. A patrol turns
back at the edge of a ledge, so it walks a platform end to end.

### Stomping

Tick **Stomped on: landing on it defeats it** on an actor, and the player landing on its top
bounces off (higher with A held) and runs its **When stomped on** script. With that script
empty, the actor disappears. Walking into it from the side is still a hit, as usual; landing
on it isn't. Give it a script to do something else, such as squashing it with an animation and
adding to a score: the script runs on each landing, so remove the actor in it if it should go.

### Moving platforms

An actor whose **Moves** is **Moving platform** goes back and forth the way it faces,
**Range** pixels each way before it turns back, at its **Speed**. Face it left or right for a
platform that slides, up or down for a lift. It is always solid. The player standing on it
rides along; one in its way is pushed out of it.

### Pits, hazards and checkpoints

In a platformer, **Pit** in **Add to the scene** adds a trigger along the bottom of the scene. Falling
into it puts the player back where they came into the scene, or at the last checkpoint they
went through, and in a game with [lives](scenes.md#lives) takes one ([energy](scenes.md#energy)
in a game with energy). Leave gaps in the floor above it. **Hazard** adds a smaller trigger,
in a platformer or a walk-around scene, for spikes, fire or water: drag it over them and
size it to fit. Touching it does what falling into a pit does. Add it again for another.
**Checkpoint** adds a trigger (drag it into place): going into it makes that the place the
player comes back to. They all use the game's **respawn_x** and **respawn_y** variables,
which **On entering the scene** sets to where the player starts.

## Shoot-'em-ups

In a shoot-'em-up the player flies eight ways with the D-pad and keeps facing the same way.
Holding **A** fires. **B** talks.

In [Game settings](editor.md#game-settings), once the game has a shoot-'em-up scene:

| Setting | What |
|---|---|
| Shot | the sprite of the player's shot (A fires it) |
| Shot speed | in pixels a tick |
| Shot direction | which way shots fly, up by default |
| Between shots | how often a held A fires, in ticks |

Enemies are actors that **fly** or **zigzag** (see [Characters](actors.md#moving-by-itself)).
Give them a group the player's shot hits, and a **When hit** script that adds to the score
and removes them. Their own bullets are **Launch a projectile** events in an **Every tick**
script, with a **Wait** between. The scene's **When the player is hit** script can take a
life away.

`examples/shmup` is a small game of this kind to take apart.

## Keep it moving

Each tick, the engine moves every actor and checks what touches what. A scene full of actors
with **Every tick** scripts has the most to do in a tick. The example shoot-'em-up uses all 16
actor places and keeps up, but if a scene of yours slows down, fewer actors or less work in
**Every tick** scripts will help.
