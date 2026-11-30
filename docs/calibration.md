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
