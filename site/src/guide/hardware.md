# Exporting and real hardware

**Export** makes your game's cartridge image: a `.tgc` file in the game's `build` folder,
named after **Name on the cart**. It's the same file the command line's
`gcs studio build` makes (see [The command line](../programmers/command-line.md)). A message at
the bottom right says where it went; **Show in folder** opens that folder.

## In an emulator

A `.tgc` runs in Game.com emulators, which need dumps of the console's BIOS: the studio
can't supply Tiger's. The studio's own emulator, which Play uses, can also run it with the
**open BIOS** instead:

```text
gcs bios
```

writes `open-internal.bin` and `open-kernel.bin` to `out/bios`, for an emulator to load in
place of the console's own.

## On a real Game.com

A real console needs the game on a cartridge. The open-source
[game.flash](https://github.com/zwenergy/game.flash) cartridge holds up to 2 MiB, which is the
most a game made here can be, and is written from a PC.

Games made with the studio haven't been tried on a console yet. The engine is built to time
itself from the console's own clock, not from how fast the emulator runs, and it passes both
of the console's checks on a cartridge's header, but until it has run on the real thing,
treat that as untested.

Saves go through the console's own save service, so on a real Game.com they're kept in the
console beside other games' saves.
