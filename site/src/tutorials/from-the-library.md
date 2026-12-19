# A game from the library

This tutorial makes a small top-down game without drawing a single pixel. Everything comes
from the studio's [library](../guide/library.md): a grass field, a village to walk to, a
shopkeeper who sells potions, crates to stack and a dirt path to paint. It takes about ten
minutes. If you haven't made a game yet, [Your first game](first-game.md) covers scenes, doors and
characters more slowly.

## 1. Start from the library

Click **New game...** and call the game *Village Tale*. Under **Start from**, pick
**Top-down**, then click **Create**.

![The New game window, starting from Top-down](../images/library-01-new.png)

The game starts in the **Grass field** scene, with a hero who swings a sword (**B**), a slime
to fight and a coin to collect. You can press **Play** straight away.

## 2. The shelf

Look at the scenes in the sidebar. Most have a small box at the right: they're **on the
shelf**. The starter put the rest of the top-down art in your game's folder, ready to use,
but they aren't in the game yet, so they cost nothing.

Click **Village** in the list. It's a whole scene: two houses, paths, a well and a fence.

![The Village, still on the shelf](../images/library-02-village.png)

## 3. A door to the village

Click **Grass field** in the list again. The road across the field runs off its right-hand
edge: that's where the village will be.

1. Click **Door / trigger** in the tools above the scene, then drag a rectangle over the end
   of the road, at the right edge.
2. In the door's settings, click the box under **Leads to** and choose **Village**.

![The door at the end of the road, leading to the Village](../images/library-03-door.png)

The Village's box has gone from the scenes list, and a note says it came off the shelf: a
door leads to it, so it's in the game now.
The editor also picked where the player arrives, at the left edge of the village's road.

## 4. A shopkeeper

Click **Village** in the list, then the **+** beside **Actors** in the sidebar. The **Place
an actor** window has ready-made pieces first (a character who says Hello!, an enemy, a
key...), then the library's actors, each with its scripts already written and a line on
what it does, then the library's characters.

![Place an actor: ready-made pieces, the library's actors and its characters](../images/library-04-place-actor.png)

Click the **Shopkeeper**. He appears in the village, on a free spot. Drag him onto the road,
a little to the right of the faint player labelled *from Grass field*.

![The shopkeeper on the road, with his script on the right](../images/library-05-shopkeeper.png)

His **When talked to** script is on the right: he asks *A potion for 5 coins?* and, if you
say yes and have the coins, takes them and gives you a potion. Change his words, his price or what he sells: it's
your copy now.

## 5. Crates

Click an empty part of the scene, so nothing is selected, then click **Props** in the tools.
A **prop** is a picture put on the background: it costs nothing while the game runs.

Under **From the library**, click the **Crate**, then click twice on the scene, beside the
path on the right, for two crates side by side. Placing one added its sprite to the game.

![Two crates by the right-hand path](../images/library-06-props.png)

## 6. A dirt path

Back in the grass field, a path down from the road would be nice. Click **Grass field** under
**Backgrounds** in the sidebar to open its picture.

The field is drawn in **layers**, listed in the inspector on the right: the **Grass** at the
bottom, the **Path and pond** over it, the **Trees and rocks** on top. What you draw goes on the
layer you've chosen, so click **Path and pond**: the dirt path belongs with the road.

Click the **Terrain brush** in the tools beside the picture (or press **T** twice). The
library's terrains are listed on the right: click the **Dirt path**. Then drag down from the
road to the bottom of the picture, and once more beside it to make the path wider.

![The dirt path, painted down from the road](../images/library-07-path.png)

The brush fits the path's edges and corners as you paint, and its **Ground** is grass, the
field's own. Painting with it copied the dirt path into your game, under **In the game**.

## 7. Move a tree

The tree at the bottom right is in the way of nothing, but it would look better nearer the
path. Click **Trees and rocks** in the Layers list, then the **Select** tool (or press **M**).
Drag a box round the tree, then drag from inside the box to the left.

![The tree moved, the grass whole where it stood](../images/library-08-tree.png)

The tree moved on its own layer, so the grass where it stood is still there: no hole to paint
over. Each layer can be hidden with its eye, or locked so nothing draws on it by mistake. The
game sees one picture, the layers flattened, so they cost nothing more.

## 8. Play it

Press **Play**. Walk up to the road, then right along it and off the edge. You arrive in the
village. Walk on to the shopkeeper, face him and press **Z**.

![The shopkeeper asks if you want a potion](../images/library-09-talking.png)

Pick *Yes*. He says *You need 5 coins*: you have none yet. In the editor, his **If coins >=
5** is the price check. Make your game's coins worth more, or the potion cheaper, and he'll sell
you one. Press **Stop** to go back to editing.

## What you learned

- **New game...** can start from the library, and puts the rest of that kind of game's art
  **on the shelf**: in the folder, free until you use it.
- Using something on the shelf, such as leading a door to a shelved scene, adds it to the
  game.
- **Place an actor** (the **+** beside Actors) puts in a ready-made piece, one of the
  library's actors with its scripts, or one of its characters.
- **Props** put pictures on the background; the **Terrain brush** paints paths and water that
  fit their own edges.
- A background can be drawn in **layers**: what's drawn on one never touches the others, so
  a tree or a house can be moved with the ground whole under it.

[The library](../guide/library.md) covers everything the library holds, and how to keep
your own pieces in **My library** for every game you make.
