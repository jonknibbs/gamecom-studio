# Calibration ROM (phase 2)

`gcs calib` writes `out/calib.tgc`. Its source is `crates/gcs/src/calib.s`, and
`crates/gcs/src/calib.rs` draws its labels. It runs about 25 seconds after launch,
then shows one screen of raw counts in hex, for a phone photo. The same ROM runs in the
emulator, so the two sets of numbers compare directly.

## Running it on hardware

1. Flash `out/calib.tgc` to a game.flash cart and launch it from the BIOS menu.
2. Wait until every row has a value. The last row (RTC seconds) then ticks once a second.
3. Photograph the screen.
4. Then film the seconds row for about 30 seconds next to a phone stopwatch. This checks the
   time base itself (see below).

## What it measures

Every measurement is timed by the BIOS's real-time-clock seconds byte (`$0129`). The
BIOS's clock-timer handler keeps it while the cart runs. A measurement waits for the
second to change, then counts until it changes again.

| Row | Count | Method |
|---|---|---|
| CPU LOOPS/S | iterations in 1 s | `incw rr8; br nz; cmp r6, $0129; br z`, a fixed loop |
| VBLANKS/4S | LCDC requests in 4 s | IR0 bit 0 polled and cleared, with LCDC masked in IE0 |
| T1 SEL0 D=FF | Timer1 overflows in 1 s | TM1C=`80` (selection 0), TM1D=`FF`; IR1 bit 6 polled, Timer1 masked in IE1 |
| T1 SEL1 D=01 | same | TM1C=`81` (selection 1), TM1D=`01` |
| T1 SEL1 D=10 | same | TM1C=`81`, TM1D=`10` |
| DMA ... | transfers completed in 1 s | registers set once, then per transfer: mask all but DMA, write DMC, `halt`, clear IR0 bit 7 (as the BIOS blit routine at kernel `34AE`) |
| RTC SECONDS | live | the seconds byte |

The DMA rows are cart ROM (image bank `$10`) at 8x8, 32x32, 64x64, 64x64 transparent and
160x200, then VRAM page 0 to page 1 at 160x200, kernel ROM at 64x64, ext RAM to VRAM at 64x64,
and VRAM to ext RAM at 64x64. Every destination is VRAM page 1, except VRAM to ext RAM, whose
destination is ext RAM at E000. The ROM shows page 0 throughout.

The counts are also stored at `F000` (4 bytes per row, big-endian). The emulator test
`calib::tests::measures_in_emulator` reads them from there.

## Emulator results (2026-11-30)

These are from the test, run with and without the emulator's DMA timing model
(`--dma-timing`). The values are decimal; the screen shows hex.

| Row | Instant DMA | DMA timing | Hardware |
|---|---:|---:|---:|
| CPU LOOPS/S | 141,776 | 141,776 | |
| VBLANKS/4S | 239 | 239 | |
| T1 SEL0 D=FF /S | 19,606 | 19,607 | |
| T1 SEL1 D=01 /S | 4,882 | 4,882 | |
| T1 SEL1 D=10 /S | 305 | 305 | |
| DMA ROM 8X8 /S | 71,808 | 40,360 | |
| DMA ROM 32X32 | 71,808 | 36,862 | |
| DMA ROM 64X64 | 71,808 | 36,862 | |
| DMA ROM 64X64 TRANSP | 71,809 | 36,862 | |
| DMA ROM 160X200 | 71,808 | 36,861 | |
| DMA VRAM 160X200 | 71,808 | 36,862 | |
| DMA KERNEL 64X64 | 71,809 | 36,862 | |
| DMA EXT>VRAM 64X64 | 71,809 | 36,862 | |
| DMA VRAM>EXT 64X64 | 71,808 | 36,862 | |

The clock rows follow from the emulator's model:
- the CPU at 5.5296 MHz runs the loop in 39 cycles;
- vblank is at 59.73 Hz;
- Timer1 uses a 5 MHz peripheral clock, overflowing every TM1D counts of the prescaler, with
  selection 0 = /1 and selection 1 = /1024.

The test checks the vblank and timer rows against those figures.

The DMA rows show a gap in the emulator model. With instant DMA, a transfer costs only the
loop: 77 CPU cycles, whatever its size. With the DMA timing model, every size runs at about
half that rate. The model charges a transfer's cost as outstanding time, and main-level code
pays it off by running at most 2x slower. Back-to-back transfers never let it catch up, so
throughput is capped at half speed and does not fall with size. At the fitted 1 cycle per
pixel, a 160x200 transfer would be 32,000 cycles, about 170 per second. **Until the hardware
numbers are in, the engine can't take its DMA budget from the emulator.**

## Reading the hardware numbers

Let *c* be the count for a row, converted from hex.

- **RTC.** If the seconds row keeps pace with the stopwatch, the counts are per real second.
  If it doesn't, scale every count by (stopwatch seconds / RTC seconds).
- **Vblank rate** = *c* / 4 Hz. A count of 0 means the LCDC request bit doesn't latch at
  vblank on hardware, and the engine needs another frame signal. The emulator, MAME and the
  FPGA core all differ here: 59.73 Hz, against about 75 Hz derived in the FPGA core.
- **CPU clock** is about *c* x 39 Hz, if the emulator's cycle counts for those four
  instructions are right. Check them against the datasheet before relying on the absolute
  value. The ratio to the emulator's 141,776 is the safer figure.
- **Timer1.** Call the three counts *a* (SEL0 FF), *b* (SEL1 01) and *d* (SEL1 10).
  - *b* / *d* is 16 if the period is TM1D counts, or 17/2 = 8.5 if it is TM1D + 1.
  - The peripheral clock is *a* x 255 (or x 256 with TM1D + 1).
  - Selection 1's prescaler is the peripheral clock / (*b* x period(1)).
- **DMA.** The time for one transfer is about 1 / *c* - 77 / CPU clock seconds; the second
  term is the loop's own cost. The three ROM sizes give the cost per pixel and the fixed cost
  per transfer. Comparing sources gives the cost of ROM against VRAM against ext RAM, and the
  64x64 pair gives the cost of transparency.

## Assumptions to watch

- **The interrupt behaviour is the BIOS's own.** The ROM masks Timer1 and LCDC and polls
  their IR bits. It relies on IR bits latching while the source is masked in IE0/IE1, as the
  emulator models and as the SM8521 manual describes.
- **The BIOS tick stays stopped.** Timer1 stays masked after the measurements, so the BIOS
  tick (and its auto power-off) stops while the results are shown.

## Fetch timing

`gcs fetchcal` writes `out/fetchcal.tgc` (source `crates/gcs/src/fetchcal.s`, labels in
`crates/gcs/src/fetchcal.rs`). It asks one question: **does the CPU wait when it reads cart
ROM?** COMplete's CPU-bound games (Sonic Jam, Centipede, Lost World) run 7-10% faster than
console footage. In COMplete's scratch tests, one extra cycle on each cart-ROM opcode fetch, or
on each operand fetch, closes that gap, and a wait on kernel ROM or on data reads doesn't. The
FPGA core reads every byte in the same 2 cycles, but that comes from the datasheet, not a
measurement.

Run it like the calibration ROM: flash it, launch it, wait about 30 seconds for all 14 rows,
then photograph the screen. If the code-in-RAM rows (9-14) never appear, that is a finding
too: note which row it stopped on.

### What it measures

Each row counts the iterations of a loop in one RTC second. The loop is a body, then the
common tail `incw rr8; br nz; cmp r6, $0129; br z`. Rows 1-8 run in cart ROM. Rows 9-14 run
from a copy at `F500`, in the game's ext RAM. The data-read rows point `rr2` at cart bank
`$20` or kernel bank `$00` through MMU4 at `8000`, at ext RAM (`F400`) or at on-chip RAM
(`0200`).

| Row | Body | Bytes fetched per iteration (opcode + operand) | Data reads | Emulator cycles | Emulator count |
|---|---|---|---|---:|---:|
| 1, 9 | none | 4 + 6 | - | 39 | 141,776 |
| 2, 10 | 16 x `nop` | 20 + 6 | - | 71 | 77,877 |
| 3, 11 | 16 x `mov r0, #n` | 20 + 22 | - | 103 | 53,682 |
| 4, 12 | 16 x `movw rr0, #nn` | 20 + 38 | - | 135 | 40,958 |
| 5-8, 13-14 | 16 x `mov r0, @rr2` | 20 + 22 | 16 | 167 | 33,110 |

The emulator gives the same count from cart ROM and from RAM, and for every data source. The
test `fetchcal::tests::measures_in_emulator` checks this. Its cycle counts are MAME's, which charge 2 cycles per
byte fetched, with more for work inside the CPU.

### Reading the hardware numbers

Let *f* be the CPU clock. If ext RAM has no wait, the RAM rows give it: *f* = count x cycles,
5.5296 MHz in the emulator. Then a cart row's cycles are *f* / count, and the extra over the
table is what cart ROM costs:

| Row (code in cart) | No wait | +1 per opcode byte | +1 per operand byte | +1 per code byte |
|---|---:|---:|---:|---:|
| 1 loop | 39 | 43 | 45 | 49 |
| 2 nop | 71 | 91 | 77 | 97 |
| 3 mov #n | 103 | 123 | 125 | 145 |
| 4 movw #nn | 135 | 155 | 173 | 193 |

- Rows 2 and 4 separate the cases: `nop` adds only opcodes, and `movw` adds two operand bytes
  per opcode.
- Rows 5-8 run the same code, so any difference between them is the cost of a data read: cart
  ROM (5), kernel ROM (6), ext RAM (7) and on-chip RAM (8), 16 reads per iteration.
- Rows 13-14 repeat the cart and ext-RAM reads with the code in RAM.
- If the RAM rows also come out slower than the emulator's, by the same proportion in every row,
  the clock differs rather than the fetches. A 5 MHz CPU, as in the FPGA core, would give a loop
  row of 128,205.
- The RTC check from "Running it on hardware" applies here too.
