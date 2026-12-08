# Music and sound

The Game.com has two tone channels and a noise channel. Music uses up to all three; a sound
effect takes one of them over while it plays.

## Music

The plus beside **Music** in the list at the left makes a new tune: a lead over a bass line, 16 rows long. It opens on the
**score** (see [The score](#the-score) below); the **Piano roll** and **Tracker** tabs show the
same music other ways. Underneath it all, music is rows: a row for each step, read from top
to bottom, and a column for each channel: **Tone 1**, **Tone 2**, and **Noise** if you add it
with **+ Channel** (in the Tracker).

In the **Tracker**, each cell is a little text:

| Type | Means |
|---|---|
| `C4 lead` | play the note C in octave 4, with the instrument called *lead* |
| `C4` | play C4 with the channel's last instrument |
| `-` | hold: carry on with whatever was playing |
| `off` | silence the channel |

Sharps and flats are written `F#3` and `Bb5`. Down and Enter go to the next row (adding one at the end), Up to
the one before. A mistake turns red, with the reason above the grid. Right-click a row
number to preview from that row, or to insert or delete a row.

**From a MIDI file...** in the New music window imports a tune from a MIDI file. Choose which
of its tracks each channel plays (two tunes for the tone channels, drums for Noise); the
window lists what will change to fit the console, such as chords cut to their top note or a
tempo rounded to the nearest the console can play. **Quantise to** tidies the timing: notes
start and end on the nearest sixteenth, eighth or beat. The drum list says what each of the
file's drums becomes (kick, snare, hat, crash, tom, perc), or leave one out. **Into** puts the
tune in music you already have instead of new music: it can replace the channels you picked,
or go on after the end. **Export MIDI...** saves any music or sound effect as a MIDI file for
other music programs.

**Ticks per row** sets the speed; the editor shows it in beats a minute too. Tick **Loop** to
play the tune round and round. **Meter** says how the rows make beats and bars (4/4, 3/4, 6/8
and others; a row is always a sixteenth note), and **Key** picks the key signature the score
writes the notes in. Neither changes how the game plays the music: they're for you, the
score, the piano roll's lines and the metronome.

## Instruments

An instrument is the sound of a note:

- its **waveform**: 32 steps you draw with the mouse, from -8 to 7, or a preset (Square,
  Pulse, Triangle, Saw, Sine);
- its **volume envelope**: how loud it is on each tick of the note, 0 to 31, the last level
  held for as long as the note lasts. Draw it, or pick a preset.

Rename an instrument and every row that uses it follows. One can only be deleted once no
row uses it.

## Sound effects

The plus beside **Sounds** at the left makes a sound effect: a short tune on one channel, which it takes from the music
while it plays. Start from a preset: **Blip**, **Jump**, **Coin**, **Hit**, **Explosion** or
**Menu** (Hit and Explosion use the noise channel). A sound effect opens in the piano roll.

A sound effect can be **a recording** instead: **Use a recording...** picks a WAV file. It's
made mono and turned into the console's 4-bit sound, at about 4,900 samples a second, so
voices and drums come out rough but recognisable. A recording can be up to about 26
seconds, and the music is silent while it plays.

## Preview

**Preview** plays the tune or sound effect through your speakers, as the console will. A ▶
marks the row playing. The first preview takes a couple of seconds to start. While music
plays, your changes are heard as you make them: change a note, an instrument or the speed and
the music carries on with the change, a moment later, without stopping.

**Mute** (the crossed-out speaker) and **Solo** (the headphones), next to each channel's name
beside the view switch, choose what Preview plays: a muted channel is silent, and once any channel is soloed only the soloed
ones play. They aren't saved: the game plays every channel.

**Metronome**, the first of the three buttons beside Preview, clicks on every beat while Preview plays, with a higher click
on the first beat of each bar. Only you hear it: the game doesn't.

**Loop selection** (the arrows going round) makes Preview play part of the tune over and over, which helps while you
work on a few bars. Select notes on the score or in the piano roll (click one, Shift-click
another) and Preview repeats from the first to the end of the last. With nothing selected it
repeats the bar the cursor is in. The rows it repeats are shaded. While it plays, add, change
and click notes inside the loop and it stays where it is, playing your changes as it goes
round. Select notes outside it and
the loop moves to them.

## The piano

The piano under the rows plays the instrument you're editing, at once, for as long as you
hold a key down. Choose the channel it plays on beside it (on Noise, a key picks how the
noise sounds, not a pitch). While Preview plays, the keys being played light up in each
channel's colour, and what you play sounds along with the music.

A **MIDI keyboard** plugged into your computer plays the piano too. The editor uses the first
one it finds, even one you plug in later; choose another, or none, in **MIDI keyboard**
beside the piano. A channel plays one note at a time, so when you hold two keys you hear the
last one. How hard you press doesn't change how loud it is: the instrument's volume does
that.

No MIDI keyboard? Turn on **Keyboard as piano** and your computer's keyboard plays it: the
row A S D F G H J K L ; is the white keys and W E T Y U O P the black ones (the piano shows
which letter plays which key). **Z** and **X** go down and up an octave. It's off at first,
because while it's on the letters play notes instead of writing them by name on the score.

**Record** (the dot), beside Loop selection, writes what you play in time with the music. Preview
starts, and each key you play goes on the piano's channel with the instrument you're
editing, from the row playing when you press it to the row playing when you let go. Notes
start and end on the piano roll's **Snap to**, so pick Half beats or Beats to tidy your
timing. With Loop on, play over the tune as it goes round. Turn Record off, or stop Preview,
when you're done: the whole take is one undo.

## The piano roll

The **Piano roll** tab above the rows shows the same rows as notes: time goes across, a
column for each row, and pitch goes up and down. It edits the channel chosen beside the
piano; the other channels show faintly behind it.

- Click an empty place to add a note there. It lasts **New notes last** rows and is played
  by the instrument you're editing.
- Drag a note to move it, in time and pitch. If it's selected, the other notes selected move
  with it.
- Drag a note's right end to make it longer or shorter.
- Right-click a note to delete it.
- Click a note to select it, and Shift-click to select more. The score shares the selection,
  and **Loop selection** repeats it.
- **Snap to** keeps notes on the beat: choose Rows (no snapping), Half beats, Beats or Bars.
  A new note starts on the one at or before your click; moved notes and dragged ends go to
  the nearest one.
- **Zoom** - and + (or Ctrl and the mouse wheel) make the rows wider or narrower.

**Tracker** goes back to the rows, which show what you did: each note is its row, `-` while
it holds, and `off` where it ends.

## The score

The **Score** tab shows music as written music: a stave for each channel. Tone channels get
a treble or bass clef, whichever suits their notes, and Noise gets a single line with each
instrument as a drum at its own height (their names are above it, top to bottom). A row is a
sixteenth note; the **Meter** says how many make a beat and a bar (in 4/4, four and sixteen).
Notes are written in the **Key**, with its sharps or flats at the start of each stave, and
the letters you type are the key's notes (in G major, F writes F sharp). Long music carries on
onto more lines, as many bars to a line as fit across. Notes are drawn in their
instrument's colour, and in red if the console can't play them. While Preview plays, a line
follows the row playing.

### Writing notes

Click the score to put the cursor there, then press **N** (or **Write notes**):

- **A** to **G** write that note at the cursor, in the octave closest to the note before, and
  move the cursor on. **0** writes a rest.
- **1** to **5** pick the length (whole, half, quarter, eighth, sixteenth), and **.** makes it
  dotted. The buttons above the score do the same.
- **Up** and **Down** move the note you just wrote a semitone (with **Ctrl**, an octave).
- **Shift** and a letter adds a note above the last one, on the other tone channel, to make a
  chord. If that channel is already playing then, the editor says so.
- **Alt+Up** and **Alt+Down** move to the stave above or below, and pick its instrument.
- Clicking writes a note where you click, and the piano (or a MIDI keyboard, or the keyboard
  as a piano) writes the key you press.
- **Esc** stops writing.

Not writing, click a note to select it (Shift-click for all the notes up to it, Ctrl+A for
every note): Up and Down move the selection, and Delete removes it. **Ctrl+X**, **Ctrl+C** and
**Ctrl+V** cut, copy and paste it: click where it should go (on any stave, or in other music)
and paste, and the notes replace what was there, rests between them included. **Ctrl+D** (or
**Duplicate bar** above the score) plays a bar twice: the bar the cursor is in, or the bars
holding the notes selected, are copied straight after, on every stave, and the rest of the
music moves along. **Plays**, at the end of the buttons above the score, shows the instrument
the selected notes play; pick another and they all play it, while the notes after them keep
theirs. Drag a note to move it: up and down changes its pitch, left and right moves it by the
note length picked above the score. If it's selected, the other selected notes move with it.
Each change can be undone.

## In the game

The **Play music**, **Stop the music** and **Play a sound effect** events play them (see
[Events](events.md#sound)). A sprite's frame can play a sound effect too (see
[Pictures and animation](art.md#frame-events)).
