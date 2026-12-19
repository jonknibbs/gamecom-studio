# Pictures and animation

The Game.com's screen is 200 by 160 pixels, in four shades from light to dark. Every
picture you import is turned into those four shades, and the editor shows you how it will
look beside the picture as you drew it.

## Backgrounds

The plus beside **Backgrounds** in the list at the left makes a new background to draw: give it a name, how many screens across
and down (one screen is 200 by 160; more makes a scene that scrolls) and the shade to fill
it with. It opens ready to draw (see [Drawing](#drawing)).

**Import a picture instead...** imports a PNG or a JPEG (a photo works), or paste a picture
with Ctrl+V. Before anything is added, the **import window** shows the picture beside how the Game.com
will show it, and both change as you adjust it. The background it makes goes **on the
shelf**, listed with the Backgrounds and marked with a box: it costs nothing until a scene uses
it (pick it as a scene's background, or right-click it and choose **Add to game**). Its view opens, so you can draw on it
first. The adjustments:

- **Size**: one screen (200 by 160), the picture's own size, or another size up to 2040
  pixels each way in multiples of 8, which makes a scene that scrolls.
- **Fit**: **Crop to fill** uses part of the picture in the screen's shape: drag the yellow
  frame to move it and its corner to size it. **Fit with bars** uses all of it, with bars of
  a shade round it; **Stretch** stretches it. **Scaling** is smooth for photos and sharp for
  pixel art.
- **Shades**: the bar shows the picture's pixels by brightness, dark on the left, coloured
  by the shade each becomes. Drag the three marks to choose where each shade starts; **Auto**
  gives each shade about a quarter of the picture.
- **Brightness**, **contrast**, **gamma**, **sharpen** and **invert**, and **dithering**
  (a regular pattern, scattered dots, or Atkinson's lighter dots) with its strength.
- **Photo**, **Drawing** and **Pixel art** set these to a good start.
- **Compare** splits the result with the picture; drag the line to move it.

The picture is kept in the project as it was, with these settings, so **Adjust the
picture...** in the background's view opens the window again to change them. **Replace
picture...** opens it with a new picture. Pick a scene's background in its inspector.

## Layers

A background can be drawn in **layers**, a stack of pictures listed under **Layers** in its
inspector, top first: the ground at the bottom, then paths and water, then buildings and
trees. A layer's unpainted pixels are see-through, so the ones under it show. What you draw,
stamp, erase or move goes on the chosen layer only (its name is highlighted; click another to
choose it), so a house can be moved across the field and the grass is still there under where
it stood. The library's backgrounds come in layers like this.

Each row has an **eye** to hide the layer and a **lock** so nothing draws on it by mistake;
drag a row by its handle to put it higher or lower. Under the list:

- **+ Layer** adds an empty layer over the chosen one; **Import as a layer...** adds a picture
  through the import window. **Layer name** renames the chosen one.
- **Duplicate**, **Merge down** (into the layer below, as one picture) and **Delete layer**.
- **Move layer** moves everything on it a pixel at a time, 8 with Shift.
- **Replace picture...**, **Adjust the picture...** and **Open in another program** act on the
  chosen layer's picture.
- **Show this layer alone** hides the others while you look at it.

On a layer above the bottom one the **eraser** makes pixels see-through; on the bottom one it
paints the lightest shade. **Fill**, **Pick a shade** and **Select** use the layer's own pixels,
or with **Sample all layers** ticked, what's seen. A selection lifts the chosen layer's pixels
only.

**+ Stamp layer** adds a layer that keeps each stamp as you put it down. With the **Stamp** tool
a click places one; with any other tool, click a stamp to choose it (it's outlined) and drag it
to move it. The bar above the picture flips it, puts it in front or behind, copies or deletes
it; the arrow keys nudge it and Delete removes it. Change a stamp in the game and every copy
placed on a stamp layer changes too. A stamp placed on a stamp layer can't be deleted until
it's taken off. **Turn into pixels** makes a stamp layer an ordinary one to draw on.

The game sees one picture: each change flattens the shown layers into the background's
picture file (`backgrounds/<name>.flat.png`), so layers cost nothing more on the cartridge.
Hidden layers are left out. If another program changes that flattened picture, the editor
asks whether to keep the change as a layer of its own or to put back the picture the layers
make.

## Shades

A picture with 4 colours or fewer maps each colour to a shade, and you can change which
colour gets which in its view: under **Shades**, each colour of the file is shown beside
the Game.com shade it becomes, lightest first. A picture with more colours is turned into shades in the
import window, as above. Sprites have the same settings.

In sprites, see-through pixels become the lightest shade, and the lightest shade isn't
drawn: the background shows through it.

## Sprites

A **sprite** is the picture of an actor: every frame of every animation it has.
The plus beside **Sprites** at the left makes a new sprite to draw. Give it a name, a size and a kind:

- **Character**: `idle` and `walk`, facing down, up and right (left is right, mirrored).
  Tick **Start from a figure to draw over** for a plain figure in a light shade, already
  walking, to draw your character on.
- **Object**: one frame, the same every way.
- **Projectile**: two frames that loop.

It opens ready to draw its first frame. The editor keeps its picture tidy: a row for each
animation and facing, a frame in each cell, however you add, move and delete frames.
**+ Frame** adds a blank frame and **Duplicate** a copy of the one you're on. To make it the
player, choose it as the **Player's sprite** in Game settings.

**Import a picture instead...** imports either of the following. Like an imported background,
it lands **on the shelf**: in your game's folder, but not in the cart until something uses it.
It's listed with the Sprites, marked with a box; choose it for an actor, or right-click it and
choose **Add to game**, to add it to the game.

- **A PNG sheet**: frames in a grid. The import window asks for the frame size, and every
  cell with something drawn in it becomes a frame of the `idle` animation.
- **An Aseprite file**: each tag becomes an animation, with the frames' durations. Tags named
  `walk_down`, `walk_up` and `walk_side` make one `walk` animation with three facings.

The sprite's view shows its animations, the selected frame large, a preview playing at the
game's speed, and the timeline along the bottom, always in sight, where each frame is as wide
as it lasts. The **Preview** and **Walking in a scene** panels fold away with the arrow by
their names. In the timeline (the status bar says this too, with the pointer on a frame):

- **Drag** a frame to move it.
- **Alt-drag** a frame to copy it.
- **Alt-Shift-drag** a frame to use it again, linked: the walk's standing frame comes twice
  in a walk, and drawing on one draws on both. Linked frames are marked "= 2" (the frame
  they repeat); **Unlink** in the inspector makes it a copy of its own.
- **Drag a frame's right edge** to make it last longer or shorter. Shift-click or Ctrl-click
  to pick several frames first, and they all change together.

**Walking in a scene**, under the preview, shows the sprite in one of your scenes (or over
just a background). Click it and walk it with the arrow keys: it picks the animation and the
facing just as the game will, and the scene's walls stop it. In a platformer scene, Space is
the A button: it jumps, falls, lands on platforms, drops through them (Down and Space) and
climbs ladders (Up and Down) as the game's player does, playing its jump, fall and climb
animations. If the game has a run button, Shift stands for it. In a shoot-'em-up scene it
flies, keeping its facing (its shots don't show here). **Walk it on the console** plays it in
the emulator, for the exact look.

**Make left from right** gives a character a left facing of its own, starting as the right
frames flipped, for art that isn't the same both ways (a sword in one hand). **Start ... as
a copy of** starts a facing from another's frames. Click a cell of the
picture to add it as a frame after the selected one.

On the selected frame, the red cross is the **origin**: the point that stands at the actor's
position. The yellow box is the **hitbox**, the part that bumps into walls and other actors.
In **Animate**, click to move the origin, drag inside the box to move it, or drag its corner
to size it. In **Draw**, the **Origin and hitbox** tool (key H) does the same.
**Tidy the picture** lays an imported picture out the editor's way.

### Animations

The engine plays `idle` while an actor stands and `walk` while it moves. Platformers also use
`jump`, `fall` and `climb` for the player (see [Platformers and shoot-'em-ups](action.md)).
Any other animation is played by the **Play an animation** event.

**+ Animation** adds one. Each animation plays in one of these ways:

| Plays | What |
|---|---|
| Loop | round and round |
| Ping-pong | forwards, then backwards, and again |
| Once | once, then goes on to the animation under **Then** |
| Once, holding the last frame | once, then stays on its last frame |

### Facings

The **facing layout** says how a sprite looks in each direction:

- **The same in every direction**: one set of frames.
- **Facing right (mirrored for left)**: frames facing right, flipped for left.
- **Down, up and right (mirrored for left)**: a set for each, and optionally a left set of
  its own in place of the flipped right.

Each set has its own tab.

### Frame events

A frame can do something when it shows: **+ Sound** plays a sound effect (footsteps),
**+ Signal** sends a signal that a script can wait for with **Wait for an animation's
signal** (the moment a sword swing lands), and **+ Shades** changes the actor's shades.

## Drawing

A background's view is the pixel editor, with the background's settings on the right.
**Draw**, in a sprite's view, opens it for a sprite. The tools are a column of icons at the
left of the picture, with the four shades under them; the pointer on a tool shows its name
and key. The keys are the letters other paint programs use:

| Tool | Key |
|---|---|
| Pencil | B |
| Eraser | E |
| Line | L |
| Rectangle, and again for the ellipse | U |
| Fill | G |
| Pick a shade | I |
| Select | M |
| Stamp, and again for the terrain brush | T |
| Pattern fill, and again for the pattern brush | P |
| Origin and hitbox (sprites) | H |
| The four shades, lightest to darkest | 1 to 4 |
| Swap the shade and the second shade | X |

Click a shade to draw with it. Right-click one to make it the **second shade**, marked with a
thin ring: X swaps the two, and dithering starts with it.

The bar above the picture holds the chosen tool's settings:

- **1**, **2** or **3**: the brush's size in pixels (keys [ and ]). The pattern brush has
  **8** and **16** too.
- **Pixel-perfect**: a thin pencil line drawn by hand has no doubled corners on its curves.
- **Filled**: rectangles and ellipses drawn solid.
- **Dither** (key D) lays a checker of the chosen shade and the one picked beside **with**, which
  looks like a shade between them: four shades go further this way. It works for lines,
  shapes and fills too.
- **Mirror left-right** (Shift+M) and **Mirror top-bottom**, the two mirror buttons, draw a
  copy on the other side of the middle, shown by a blue line: handy for faces and anything
  seen from the front.

With **Select**, drag out a rectangle, then drag inside it to move what it holds (Ctrl-drag
copies it). **Copy** (Ctrl+C) keeps what it holds, and **Paste** (Ctrl+V) puts it in any
frame, sprite or background: at the top-left, or at the top-left of the selection there,
selected so you can drag it into place. Ctrl+X cuts. The **Transform** menu, in the same
bar, works on the selection, or on the whole frame: **Flip left-right**, **Flip top-bottom**,
**Shift a pixel** (the arrows), **Rotate right** and **Rotate left**; **Outline** draws the
chosen shade round whatever's drawn, and **Replace shade** changes one shade into the chosen
one (for a sprite, in every frame if you tick it). The menu stays open until you click
elsewhere, so you can shift a few pixels in a row. With **Onion skin** on, the frames before and after show faintly behind
it (red before, blue after).

The view's buttons are at the right of the bar: zoom out, the zoom, zoom in, and fit, which
shows it all again; the grid button shows or hides the pixel grid. Ctrl and the mouse wheel,
or a pinch, zoom about the pointer; when the picture is bigger than the view the wheel
scrolls it. Drag with the middle button, or hold Space and drag, to move it. The **...**
menu holds the rest: pictures show in the greens of the console's screen, and unticking
**LCD colours** shows them in plain greys, everywhere in the editor; **Tile grid every**
draws a grid of that many pixels; **Onion skin** shows a sprite's frames before and after.

**Make a stamp** turns the selection into a stamp, kept with the project and shared by every
picture. With **Stamp**, **Pattern fill** or **Pattern brush** on, the stamps are beside the picture: your
game's first, then the library's by set (**Library · Cave**, **Library · Outdoors**), then
**Library · Objects** (a tree, a bush, a rock, a sign, a crate, a barrel, a table) and My
library's; **Search** finds them by name. Pick one and draw: the **Stamp** tool draws it
centred where you click, and **Pattern fill** fills an area with it, repeated. The
**Pattern brush** paints with it as a ground pattern: grass, a path, water, a floor. However
you brush, the pattern stays lined up with the picture's top-left, so strokes meet without a
seam and you never match the tiles by hand. A library
stamp needs no adding: the first time you draw with it, it's copied into your game, and
Undo takes both back. An object paints only its own pixels, leaving the picture round it as
it was. For the Stamp tool, **Snap** puts stamps on a grid of 8 or 16 pixels, so tiles line up, and the flip
button draws the stamp mirrored.

A stamp can have **variants**: other pictures of the same size, such as grass with its tufts
in other places. Each stamp you paint is one of them, chosen by where it lands, so a field
doesn't look tiled (the faint stamp under the pointer shows which); **Pattern fill** and
the **Pattern brush** mix them a tile at a time, the same tile always the same one, so
strokes that overlap agree. **Variant** paints one of them only. To give one of your stamps a
variant, select a part of the picture the stamp's size and click **Add as a variant**;
**Remove this variant** takes the one chosen away. A card in the palette shows how many a
stamp has (×3).

The **Terrain brush** (T again) paints paths, water and anything else with edges and
corners, a cell at a time: drag along and each cell gets the right piece, an edge, a corner
or the middle, and the cells round it change to fit, so a path turns corners and meets other
paths by itself. **Erase** takes it off again, putting the ground back. With the terrain
brush on, the palette shows the terrains.

To make your own, press **New terrain...** at the top of the palette. Pick its **Middle** (any
pattern: water, a floor, flowers), its **Edge** (Outlined, Soft, Plain, Ragged, Shore, Leafy,
Fringe, Trimmed or Deep, the looks the library's own terrains have), its **Cells** (8 pixels,
or 16 for wide paths and big ponds), its **Ground** and whether it's **Solid**. The preview
paints it on its ground as you choose; **Make it** adds it to your game, ready to paint, its
corners always fitting.

To draw one entirely by hand instead, draw it as a sheet of 5 by 3 cells of 8 (or 16) pixels:

- on the left, a 3x3 patch of it: the corners, the edges and the middle;
- on the right, in the top two rows, 2x2 cells of it round a hole: the inner corners;
- see-through where the ground shows (or draw the ground in).

Select the sheet, **Make a stamp** and tick **Terrain**; **Ground** chooses the stamp
painted round it and where it's erased, such as grass. A pond or a rock face is solid:
with a scene's walls shown, painting it makes those cells walls too, and erasing it opens
them again (tick **Solid** to make your own terrain one).

A stamp can bring walls: a rock or a brick is solid, a plank is a one-way platform, a ladder
is a ladder. When the background shows a scene's walls (**Show the walls of**, beside),
stamping one paints its walls into that scene too, in the same step; untick **Paint its
walls into** to paint the picture only. **Stamp walls** shows which of the stamp's 8-pixel
cells are walls; for your game's stamps, click a cell to change it (open or solid, and in a
game with platformers, one-way or ladder). Type a new name in **Stamp name** to rename one of your
game's stamps. **Save to My library** keeps it for every game of yours, under **My library ·
My stamps**.

### The library

The studio's library, the shelf and My library (your own pieces, for every game you make)
have a page of their own: [The library](library.md).

The **+** beside each kind in the sidebar offers the library too: under the form for a new
sprite, background, scene, script, song or sound are the library's own (and yours), and
clicking one adds a copy to your game and opens it. The **+** beside **Actors** puts an
actor in the scene that's open: a ready-made one, one of the library's (such as a shopkeeper
who sells potions) or one of its characters (see [Characters](actors.md)).

For backgrounds, **Screens** (in the **...** menu) shows where each screen ends, and **Show the walls of** draws a
scene's walls over the picture in red. **Walls from the picture** makes that scene's walls
from the picture: every 8 by 8 cell that's at least half the chosen shade becomes a wall.

A photo or a cropped picture is shown in the Game.com's shades, but it can't be drawn on
until you press **Turn it into shades**; the picture as it was is kept beside it.

Every change is saved into the PNG as you draw, so you can open it in another program too:
**Open in another program** opens it in the program your computer uses for PNGs. When that
program saves it, the studio reloads it (Undo takes the reload back).

Sprites imported from Aseprite are drawn in Aseprite: **Open in Aseprite** opens the file
there, and each time Aseprite saves it the sprite reloads. The first time, if the studio
can't find Aseprite, it asks where it is. **Make it a studio sprite** moves its frames into a
PNG you draw in here, keeping its animations.

## Animated areas

Water that ripples, a torch that flickers: part of a background can animate. Select it and
press **Animate this area**. Its first frame is the picture there; draw on it, and add
frames with **+ Frame** (a copy of the frame you're on). Each frame is drawn over the
background, and the lightest shade lets the background show through. Under the canvas the
frames sit in a row, each as wide as it lasts: click one to draw it, drag it (or use
**Earlier** and **Later**) to move it, and set how long it shows with **Lasts** (60 ticks are a second).
The area plays beside them.

An area plays in every scene that uses the background, or choose **Plays in** to keep it
to one scene. Scenes show their areas playing in the editor too. Each area takes one of a
scene's 16 actor slots (the scene's inspector counts them), and an area that changes often
keeps the console busier, so slow flickers and small areas are best.

## The cartridge icon

The console shows a game's icon, a 64 by 64 picture, when two cartridges are in. A new game
starts with its hero as the icon. To change it, open **Game settings**: the **Icon** row in
**The cart** shows it in the console's shades. **Choose picture...** takes a PNG or JPEG.
Pixel art of 64 by 64 is used as it is. Any other picture is cropped to a square from its
middle and shrunk to 64 by 64. **Remove** leaves the game without an icon.

The picture is kept in your game's folder as `icon.png` (or `icon.jpg`).
