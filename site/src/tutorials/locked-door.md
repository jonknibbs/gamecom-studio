# A locked door

This tutorial carries on from [Your first game](first-game.md). The door to the garden will be
locked, and a keeper in the first room will give the player the key if they ask for it. On the
way you'll use three things most games need: a **question**, a **flag** that remembers
something, and an **If** that does one thing or another.

## 1. The keeper

Open the **Start** scene and click **New actor** (the figure) above it. In the actor's settings on the right, change
its **Name** to *Keeper*.

Further down, under **Scripts**, **When talked to** is already chosen. This is where you
build what happens when the player talks to the keeper, one event at a time.

## 2. A question

Click **+ Event**, then **Text**, then **Ask a question**. Fill it in:

- **Question**: *Want the key to the garden?*
- **Answer 1**: *Yes, please*
- **Answer 2**: *No, thanks*

The player's answer has to go somewhere, so the game can act on it. Click the box under
**The answer goes in**, and pick **+ New variable**. A name field appears with the new
variable's name selected: type *answer*. A **variable** is a number the game keeps. This one
will be 0 if the player picks the first answer and 1 for the second.

![The question, with its answer going into a new variable](../images/locked-01-question.png)

The question gets one line: the two answers take the rest of the text box. If it's too long,
the editor says so under it.

## 3. If they said yes

Click the **+ Event** at the bottom of the script, then **Control**, then **If**. In
**Condition**, type:

```text
answer == 0
```

That reads "answer is 0": the player picked *Yes, please*. Under the If is a **Then** list,
with its own **+ Event**. Events there only run when the condition is true.

1. Click the **+ Event** under **Then**, then **Variables**, then **Set a flag**. Click the
   box under **Flag**, pick **+ New flag** and type *has_key*. Leave **On** ticked. A **flag**
   is a yes-or-no that the game remembers: this one says whether the player has the key.
2. Click the **+ Event** under **Then** again, then **Text**, then **Show text**, and type
   *Here you are. It opens the door on the right.*

![The If, with the flag and the keeper's words under Then](../images/locked-02-if.png)

Each event's line at the top sums it up: *Ask "Want the key..." into answer*, *If answer ==
0*, *has_key = on*. Click a line to open or close its form.

## 4. Lock the door

Click **Select** in the tools above the scene, then click the door you made in the first
tutorial. Its **On entering** script has one event: **Go to Garden**. Before that, it should
check for the key.

1. Click the script's **+ Event**, then **Control**, then **If**. For the condition, type
   *not has_key*: "the player doesn't have the key".
2. Under its **Then**: **+ Event**, **Text**, **Show text**, and type *The door is locked.*
3. Under **Then** again: **+ Event**, **Control**, **Stop this script**. This ends the script
   there, so the player doesn't go on to the garden.
4. The If is below **Go to Garden**, so it would run too late. Right-click the If's card (or
   click the three dots at its right end) and choose **Move up**. You can also drag a card by
   the dots at its left end.

![The door's script: the If, then Go to Garden](../images/locked-03-door.png)

## 5. Play it

Press **Play** and walk through the doorway. The door is locked.

![The locked door](../images/locked-04-locked.png)

Press **Z** to close the message, then walk to the keeper and press **Z** to talk. Use the
arrow keys to pick an answer and **Z** to choose it.

![The keeper's question](../images/locked-05-question.png)

Say *Yes, please*, and the door opens. Say *No, thanks* and it stays locked: talk to the
keeper again to change your mind.

The panel beside the game shows **answer** and **has_key** as they change. You can change
them there too: tick **has_key** and the door opens without asking the keeper. That's handy
for trying out the end of a game without playing all of it.

## What you learned

- An actor's **When talked to** script is a list of events, run one after another.
- **Ask a question** puts the answer in a **variable**. **Set a flag** remembers a yes or no.
- **If** runs the events under **Then** only when its condition is true. **+ Else** adds
  events for when it's false.
- **Stop this script** ends a script early. An event's menu (right-click its card) moves,
  copies and deletes it.

The [Events](../guide/events.md) page lists every event, and
[Variables and expressions](../guide/variables.md) covers what conditions can say.
