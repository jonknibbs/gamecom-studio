# Items and puzzles

This tutorial carries on from [Your first game](first-game.md). The gardener has lost a key,
and the player will find it in the first room and give it back. In return the gardener hands
over a gem. On the way you'll use the three things an adventure is made of: **objects** that
stay where they were left, a **bag** to carry them in, and what happens when one is **used**
on someone.

## 1. Two pictures from the library

Click the **+** beside **Sprites** in the sidebar. Under **Or start from the library**, click
**Key**. It's added to the game and opens. Do the same again for **Gem**.

![New sprite, with the library's pictures under it](../images/items-01-library.png)

## 2. The key

Click **Start** in the sidebar, then the **+** beside **Objects**. A new object appears in
the room, with its settings on the right.

- **Name**: *Key*. This is what the bag will list, so keep it short (15 letters at most).
- **Sprite**: **Key**.

Then drag the key on the canvas to the left of the player, level with them, so the player
walks into it on the way left.

![The key in the first room](../images/items-02-key.png)

An object isn't an actor that belongs to one scene. It stays where the player leaves it, in
every scene, and the save remembers it. **The player picks it up** is ticked, so walking up to
it and pressing **A** puts it in the bag.

## 3. The gem, which starts nowhere

Click the **+** beside **Objects** again. Name this one *Gem* and give it the **Gem** sprite.
The gem shouldn't lie around in a room: the gardener has it. Under **Starts in**, choose
**Nowhere: something gives it**. It disappears from the canvas: nothing shows it until
something gives it to the player.

![The gem, starting nowhere](../images/items-03-gem.png)

## 4. Using the key on the gardener

Click **Key** in the sidebar's **Objects**. Its settings have a **Using it** table, which says
what using the key does, and where. Click **+ Use**.

1. **Used on**: choose the gardener in the Garden (*Old man (Garden)*, or whatever you named
   them). The entry fits when the player is facing them, close enough to talk.
2. **Then**: choose **it's swapped for**, and **Gem** beside it. The gardener takes the key,
   and the player gets the gem in its place.
3. Under the entry, click **+ Event**, then **Text**, then **Show text**, and type *My key!
   Take this gem, with my thanks.*

![The key's Using it table](../images/items-04-use.png)

Use the key anywhere else and the game says *That doesn't help.* You can change that line in
**Game settings**, under **Inventory**.

## 5. A bag to open

The player needs a way to open the bag and choose what to use. Click **Game settings**. Under
**Inventory**, click **+ Open it with B in every scene**.

![Game settings' Inventory](../images/items-05-bag.png)

Now **B** opens the bag in every scene, and whatever the player picks is used where they
stand. The stylus works too: tap the player to open the bag, tap something to pick it up or
talk to someone, and tap someone with an object in hand to use it on them. If you add scenes
later, click the button again to give them the bag too.

## 6. Play it

Press **Play**. Walk left into the key and press **Z** (the A button): it's in the bag.

![The key picked up](../images/items-06-picked.png)

Go through the door and walk right, into the gardener. Press **X** (the B button). The bag
opens, with the key in it.

![The bag](../images/items-07-bag.png)

Press **Z** to use the key. The gardener thanks you, and the gem is in the bag in its place.

![The gardener's thanks](../images/items-08-thanks.png)

Open the bag again with **X** to see the gem. **X** closes it without using anything.

## The puzzle check

Every time the game is built, the studio plays it out roughly to check that each puzzle can be
solved. Try moving the key into the Garden behind a door that only opens once the key is used.
The problems list then says the key can never be carried. The same goes for the gem: start it
nowhere with nothing that gives it, and the build warns you.

## What you learned

- An **object** stays where it was left, in every scene and in the save. **The player picks
  it up** lets the player put it in the bag with **A**.
- **Starts in: Nowhere** keeps an object out of the world until something gives it: a swap, or
  the **Give an object** event in a script.
- An object's **Using it** table says what using it does, on whom or where, and whether it's
  kept, used up or swapped.
- **+ Open it with B in every scene** gives the player the bag, with the buttons and the
  stylus.

The [Objects and puzzles](../guide/objects.md) page covers objects in full, and
`examples/adventure` is a whole adventure made of them: six rooms, three puzzles and the people
who want things.
