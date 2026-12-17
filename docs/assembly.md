# Writing a Game.com game in assembly

This guide shows how to write a Game.com cart by hand in SM8521 assembly, with `gcs asm` and
no studio engine. It works through a complete game, **Starfall**
(`examples/asm/starfall/starfall.s`), which uses every part of the machine a game needs:

| Feature | In Starfall | Section |
|---|---|---|
| Cart header, entry point, BIOS launch messages | `.title`, `entry` | [The BIOS contract](#the-bios-contract) |
| Memory banks and the MMU | code in `$20`, data in `$21`, images in `$24` | [Banks](#banks-and-the-mmu) |
| A 60 Hz tick from the Timer1 interrupt | `tick_irq`, `main` | [Timing](#timing-timer1-and-the-main-loop) |
| Double-buffered VRAM, flipped at vblank | `main`, `wait_vblank` | [Timing](#timing-timer1-and-the-main-loop) |
| DMA sprites from an image bank, erased by dirty rectangles | `render`, `blit`, `sheet` | [Sprites](#sprites-the-dma-blitter) |
| Text and lines drawn by the CPU | `put_char`, `fill_row`, `font` | [Text](#text-drawing-with-the-cpu) |
| D-pad and buttons, touch screen | `read_input`, `read_touch` | [Input](#input) |
| Tone and noise from the sound chip | `tone`, `noise`, `sound_tick` | [Sound](#sound) |
| A high score in battery RAM | `load_best`, `save_best` | [Saving](#saving) |
| Random numbers, BCD scores | `random`, `caught` | [Arithmetic](#arithmetic-tricks) |

If you'd rather not write assembly, the editor (`docs/editor.md`) builds games on the studio
engine (`docs/engine.md`), which already does all of this. Read this guide to learn the
hardware, to write something the engine can't do, or to work on the engine itself.

## Build and run

```
cargo build --release -q
./target/release/gcs.exe asm examples/asm/starfall/starfall.s -o out/starfall.tgc
./target/release/gcs.exe cartinfo out/starfall.tgc      # header and both security checks
```

`gcs asm` writes the cart and a `.sym` file beside it, with one label per line:
`BB:AAAA name` for a cart bank and address, or `--:AAAA name` for a RAM label. `.include` and
`.incbin` paths are relative to the source file.

To run it, use the command-line player `gc-cli` from [COMplete](https://github.com/jonknibbs/COMplete), the emulator these
tools are tested with (build it in its `emulator` folder with `cargo build --release -p gc-cli`). The BIOS has to
launch the cart: tap its icon at about frame 700, and the game gets its run message about 240
frames later.

```
EMU=path/to/COMplete/emulator/target/release/gc-cli
"$EMU" run --cart out/starfall.tgc --frames 1500 --tap 700:30:40:30 \
     --press 1200:a:3 --screenshot starfall.png              # launch, press A, screenshot
"$EMU" run --cart out/starfall.tgc --frames 1500 --tap 700:30:40:30 \
     --press 1200:a:3 --sheet sheet.png --every 30           # a contact sheet of frames
```

Other useful options are `--press FRAME:BUTTON[:FRAMES]`, `--tap FRAME:X:Y[:FRAMES]`,
`--break PC` (stop when the program counter gets there; take the address from the `.sym`
file) and `--audio out.wav`. The desktop emulator (`gc-desktop`) plays the cart
interactively.

## The machine in one page

| Address | What |
|---|---|
| `0000-00FF` | the register file: r0-r15 (the bank PS0 selects) and the I/O registers (`LCDC`, `DMC`, `SGC`...) |
| `0100-03FF` | on-chip RAM; the BIOS's, including the interrupt vectors at `0100-010F` |
| `1000-1FFF` | the internal BIOS |
| `2000-3FFF` | MMU1 window (the BIOS uses it; leave it alone) |
| `4000-5FFF` | MMU2: the header's bank, where your entry point runs |
| `6000-7FFF` | MMU3: yours to map |
| `8000-9FFF` | MMU4: yours to map (map it again after BIOS calls; the studio engine reads its data banks here) |
| `A000-BFFF` | VRAM page 0, **write-only** |
| `C000-DFFF` | VRAM page 1, write-only |
| `E000-F3FB` | battery-backed RAM: the BIOS's store (the phone book's), `F0 00 00 FF` when empty; see RAM below |
| `F3FC-F3FF` | the store's signature, `AA AA AA AA` |
| `F400-F7FF` | battery-backed RAM: the game's |
| `F800-FFFF` | battery-backed RAM: the BIOS's (save records at `FC60-FEDF`) |

- **CPU:** a Sharp SM8521. It has 16 8-bit registers, r0-r15, which pair into rr0, rr2 ...
  rr14 (big-endian: r0 is rr0's high byte). Words in memory are big-endian too.
- **Screen:** 200x160 pixels, 4 shades (pens 0-3). VRAM is **column-major**: a column is 40
  bytes, a byte holds 4 vertical pixels and the top pixel is in bits 7-6. Pixel (x, y) is
  byte `x*40 + y/4`, at shift `6 - 2*(y%4)`. The LCD shows one page (LCDC bit 6). The CPU
  can write VRAM but can't read it, so most drawing goes through the DMA blitter.
- **Cart:** 8 KiB banks numbered from `$20`. The header takes the first 32 bytes of bank `$20`.
  The DMA reads 16 KiB *image banks*: DMBR *n* is cart banks 2*n* and 2*n*+1 (bank `$24` is
  DMBR `$12`).

For the details, see COMplete's [`docs/hardware.md`](https://github.com/jonknibbs/COMplete/blob/main/emulator/docs/hardware.md) and
[`docs/bios-map.md`](https://github.com/jonknibbs/COMplete/blob/main/emulator/docs/bios-map.md).

## The assembler

The syntax is the emulator's disassembler syntax plus expressions. The full reference is the
module comment in `crates/gc-asm/src/asm.rs`.

```
        .title "STARFALL"       ; header: the menu name (9 characters at most)
        .program_id $5346       ;   the save id (0: the game doesn't save)
        .chip 256K              ;   cart size: 256K, 512K, 1M or 2M (default: the smallest fit)
        .entry start            ;   entry label (default 20:4020)
        .icon $24, 0, 64        ;   menu icon: 64x64 at x 0, y 64 of the image bank
                                ;   .incbin'd at cart bank $24 (even; default: none)
SCREEN_W = 200                  ; a constant; register names work too (`#DMX1` is `#$35`)
        .bank $20               ; cart bank for what follows
        .org $4020              ; CPU address for what follows
start:  movw rr0, #SCREEN_W     ; a global label
.loop:  br .loop                ; a local label, scoped to the last global label
        .db 1, "text", 'c', %0101       ; bytes: numbers, strings, characters, binary
        .dw $1234, label        ; big-endian words
        .ds 16, 0               ; reserve 16 bytes; with a fill value, emit them
        .align 64, 0            ; pad to a multiple of 64
        .include "more.s"       ; more source
        .incbin "art.bin"       ; raw bytes
        .macro wait n, reg      ; a macro: `\n` is an argument, and `\@` a number unique
.w\@:   dbnz \reg, .w\@        ;   to each expansion, for labels
        .endm
        wait 3, r0              ; used like an instruction
        farcall label           ; call code in another bank (see Banks and the MMU)
        farmap label            ; map a data label's bank
        .if SIZE > $40          ; assemble what follows only if true (not 0), with .else
        .error "too big"        ;   and .endif, nested; .error stops the build
        .endif
        .data                   ; a second location counter, for RAM labels say;
        .program                ;   .program goes back to the code's where it left off
        .end                    ; the rest of this file is ignored
        .kernel                 ; a BIOS instead of a cart (first, before any code)
```

- **Expressions:** `$1F` (hex), `%0101` (binary), `'A'`, `$` (this address), `+ - * / %`,
  `<< >> & ^ |`, the comparisons `== != < > <= >=` (1 or 0, loosest of all), unary `- ~`,
  `lo(x)`, `hi(x)` and `bank(label)`, the cart bank a label is in.
- **Banks:** code runs on from one 8 KiB window into the next, and on into the next bank.
  `.bank $20` at `$4000` continues as bank `$21` at `$6000`. Bytes can only be emitted at
  `2000-9FFF`. Under `.org $F400`, labels just name RAM addresses, as Starfall's RAM block
  does with `.ds`.
- **Macros** are expanded as the source is read, so define one before its first use. A
  macro can't have an instruction's name, macros can use other macros, and an error inside
  one gives the line that used it and the macro's line.
- **`.kernel`** builds a BIOS image instead of a cart: banks are kernel banks `$00`-`$1F` with
  no header, and `1000-1FFF` is the internal ROM, returned on its own. The open BIOS
  (`bios/bios.s`, `docs/bios.md`) is the one user.
- **Zero page:** a value written with 2 hex digits (`$A6`) or a register name is a register
  file address, and gets the short encodings. `$00A6` and plain numbers are 16-bit
  addresses.
- **Conditions** have the disassembler's names (`z nz c nc lt ge ult ule ugt uge ...`) and
  four more for after a compare: `eq` (`z`), `ne` (`nz`), `ult` (`c`) and `uge` (`nc`).
- **Indexed** operands with a word register may have a negative index: `-1(rr4)` is
  `$FFFF(rr4)`, the byte before.
- **Cart sizes:** bank `$20` (the header's) is at file offset `0x40000` modulo the size, so
  the header is at 0 in a 256K cart and at `0x40000` in the others, and banks past the end
  of the file wrap round to its start: a 1M cart's last bank is `$9F`, and 2M's is `$FF`.

### Tiger's ASM8521 syntax

`gcs asm --tiger SRC` (`gc_asm::assemble_tiger`) reads sources written for Tiger's own
assembler, as homebrew written for the SDK's tools is. The rules come from public
descriptions of the dialect and open-source homebrew in it, never from the SDK itself. Each
line is turned into the syntax above as it's read (`crates/gc-asm/src/tiger.rs` has the
table):

- Labels at column 0, with or without a colon; `name equ 5` and `name set 5`.
- Directives without dots: `org db defb dw defw ds defs dm defm align end include incbin
  program data if else endif error`; `dm 'text'` is a string. `title type list nlist page
  global public extern` are ignored.
- Numbers `0FFh`, `1010b` and `0x12`; operators `.gt. .lt. .ge. .le. .eq. .ne. .and. .or.
  .xor. .not. .shl. .shr. .mod.`; `(rr2)` and `[rr2]` as indirect operands.
- `include` paths are relative to the source's folder, or failing that its parent's (these
  sources are usually built from the folder above).
- Labels are case-sensitive; mnemonics, registers and directives are not.
- The source writes the cart header at `4000` itself (with `db`, `dw` and `dm`); the packer
  keeps it, and recomputes only the checksum and the security bytes.

One difference: Tiger's assembler is said to evaluate expressions strictly left to right,
while here `*` binds tighter than `+` as usual. Bracket expressions that mix them.
`crates/gcs/tests/tiger.rs` runs a small program written this way under the BIOS, and,
given `GCS_TIGER_TETRIS`, assembles Tpot's MIT-licensed homebrew Tetris, packs it with its
graphics banks, and checks that it draws.

### Instruction set notes

The instructions are the SM8521's. [Instruction reference](#instruction-reference) lists
every one, and the disassembler (`gc-core/src/cpu/disasm.rs`) is the reference for the
operand forms. These things catch people out:

- **A register moved to or from memory must be r0-r7.** `mov r11, score` and
  `mov @rr12, r8` have no encoding, so go through a low register: `mov r0, score` then
  `mov r11, r0`. Register-to-register moves and ALU operations can use any register.
- **There is no `n(rr0)`.** That encoding means an absolute address. Use rr2-rr14 as an
  indexed pointer. `@rr0` and `(rr0)+` are fine.
- **Addressing modes:** `@rr2` (indirect), `(rr2)+` (post-increment), `-(rr2)`,
  `n(rr2)` (indexed, with an 8- or 16-bit displacement, so `$2000(rr12)` reaches VRAM
  page 1 from a page-0 pointer), and absolute (`mov r0, $E005`).
- **Conditions:** after `cmp a, b`, `br c` branches if a < b (unsigned) and `br nc` if
  a >= b. `ule` and `ugt` test unsigned <= and >, and `lt le gt ge` are their signed
  forms. `sub` sets carry on a borrow, so `sub r0, #2; br nc, .ok` means "no underflow".
- **Bit tests:** `bbs reg, #bit, label` and `bbc reg, #bit, label` branch on a register
  bit. `bset` and `bclr` work on any register, I/O ones included (`bset LCDC, #6`).
- **Loops:** `dbnz r5, .loop` decrements and branches while non-zero.
- **Multiply:** `mult rr2, #15` sets rr2 = r3 x 15. Clear r2 first.
- **Branch range:** `br`, `dbnz`, `bbs` and `bbc` reach about +/-127 bytes. Past that the
  assembler reports an error: use `jmp`, or branch to a nearby `jmp`.

## Instruction reference

Every mnemonic `gcs asm` accepts, grouped by job. In the operand columns:

| Shorthand | Means |
|---|---|
| `r` | any byte register `r0`-`r15`, a register name (`LCDC`) or a zero-page address (`$A6`) |
| `rl` | a low register, `r0`-`r7` |
| `rr` | a word register `rr0`-`rr14`, or a zero-page word |
| `#n` | an immediate: 8 bits for byte instructions, 16 for word ones |
| `mem` | a memory operand: `@r2`, `(r2)+`, `-(r2)`, `4(r2)`, `@rr2`, `(rr2)+`, `-(rr2)`, `$2000(rr2)` or an absolute `$E005` |
| `label` | a code address |

The flags live in PS1: **C** carry, **Z** zero, **S** sign (bit 7 of the result), **V**
overflow, plus **H** half-carry and **D** (set by subtraction) for `da`, **B** the bit
flag (`BF`) and **I** interrupts enabled. The flag column says which of C, Z, S and V an
instruction changes; "-" means none. The semantics follow the emulator
(`gc-core/src/cpu/exec.rs`), which follows MAME.

### Moving data

| Instruction | Does | Flags |
|---|---|---|
| `mov r, #n` | r = n | - |
| `mov r, r` | copy a byte; with two `r0`-`r7` it's the short form | - |
| `mov rl, mem` / `mov mem, rl` | load or store a byte. **The register must be `r0`-`r7`** | - |
| `mov (r1)+, #n` | store an immediate at the zero-page address in r1, then r1 + 1. **Use only this form:** the emulator (after MAME) runs `mov @r1, #n` and `mov 4(r1), #n` through a second pointer. Otherwise load the value into a register first | - |
| `movw rr, #n` | rr = n (16-bit) | - |
| `movw rr, rr` | copy a word | - |
| `movw rr, mem` / `movw mem, rr` | load or store a big-endian word | - |
| `movm r, #mask, #n` | r = (r & mask) \| n: replace the bits `mask` clears | - |
| `movm r, #mask, r2` | the same, with the new bits from a register | - |
| `push r` / `pop r` | push or pop a byte on the stack (SP, `$1C`) | - |
| `pushw rr` / `popw rr` | push or pop a word | - |

`mov PS0, #n` selects the register bank (which 16 bytes `r0`-`r15` are); the BIOS sets it,
so leave it alone unless you know why.

### Arithmetic and logic

All take the forms `op r, r`, `op r, #n` and `op rl, mem`, and `cmp` also takes
`cmp @r1, #n` (a byte pointer against an immediate). The result goes to the first operand.

| Instruction | Does | Flags |
|---|---|---|
| `add a, b` | a = a + b | C Z S V |
| `adc a, b` | a = a + b + C, for multi-byte sums | C Z S V |
| `sub a, b` | a = a - b; C set on a borrow | C Z S V |
| `sbc a, b` | a = a - b - C | C Z S V |
| `cmp a, b` | a - b, flags only | C Z S V |
| `and a, b` | a = a & b | Z S, V cleared |
| `or a, b` | a = a \| b | Z S, V cleared |
| `xor a, b` | a = a ^ b; `xor r0, #$FF` inverts | Z S, V cleared |

The word forms `addw adcw subw sbcw cmpw andw orw xorw` take `rr, #n` or `rr, rr` and set
the same flags from the 16-bit result.

### Single-operand byte instructions

All take `r`. `clr`, `inc`, `dec` and the others also take `@r0`-`@r7` (the byte a
register points at).

| Instruction | Does | Flags |
|---|---|---|
| `clr r` | r = 0 | - |
| `inc r` / `dec r` | r + 1, r - 1. **C is kept**, so don't chain carries with them | Z S V |
| `neg r` | r = -r (two's complement) | C Z S V |
| `com r` | r = ~r (invert every bit) | Z S, V cleared |
| `sll r` | shift left, 0 into bit 0, bit 7 into C | C Z S |
| `srl r` | shift right, 0 into bit 7, bit 0 into C (unsigned / 2) | C Z |
| `sra r` | shift right, bit 7 kept (signed / 2), bit 0 into C | C Z S |
| `rl r` / `rr r` | rotate left or right by one bit; the bit that falls off goes round and into C | C Z S V |
| `rlc r` / `rrc r` | rotate through carry: 9 bits, C included (for multi-byte shifts) | C Z S V |
| `swap r` | swap the two nibbles | - |
| `da r` | decimal-adjust after `add`/`sub` on BCD bytes (see [Arithmetic](#arithmetic-tricks)) | C Z S |

### Word instructions

| Instruction | Does | Flags |
|---|---|---|
| `incw rr` / `decw rr` | rr + 1, rr - 1 | Z S V |
| `exts rr` | sign-extend: the high byte becomes $FF if bit 7 of the low byte is set, else 0 | - |
| `mult rr, #n` / `mult rr, r` | rr = (low byte of rr) x n, a 16-bit result | Z |
| `div rr, #n` | rr = rr / n (16-bit by 8-bit) | Z; V on divide by 0 |
| `div rr, rr2` | rr = rr / (low byte of rr2), and the remainder goes to rr2's high byte | Z; V on divide by 0 |

`mult` and `div` are slow (24 and about 45 cycles), but much faster than a loop.

### Bits

| Instruction | Does | Flags |
|---|---|---|
| `bset r, #b` / `bclr r, #b` | set or clear bit b (0-7); works on I/O registers | - |
| `bset $FFdd, #b`, `bset 3(r1), #b` | the same on a byte at `$FF00-$FFFF` or at `$dd + r1` | - |
| `bbs r, #b, label` / `bbc r, #b, label` | branch if bit b is set / clear (same address forms as `bset`) | - |
| `btst r, #mask` | test: Z set if `r & mask` is 0. **A mask, not a bit number** | Z, V cleared |
| `bmov BF, r, #b` | copy bit b of r into the bit flag | Z |
| `bmov r, #b, BF` | copy the bit flag into bit b of r | - |
| `bcmp BF, r, #b` | Z set if bit b of r equals the bit flag | Z |
| `band` / `bor` / `bxor BF, r, #b` | BF = BF op bit b of r | Z |

### Branches, jumps and calls

| Instruction | Does |
|---|---|
| `br label` | branch always, within about +/-127 bytes |
| `br cc, label` | branch if the condition holds |
| `dbnz rl, label` | decrement `r0`-`r7`, branch if it isn't zero; flags unchanged |
| `jmp label` / `jmp cc, label` | jump anywhere in the 64 KiB (3 bytes) |
| `jmp rr` / `jmp @$addr` / `jmp @$addr(r1)` | jump to the address in rr, or to the word stored at addr (+ r1): jump tables |
| `call label` / `call rr` / `call @$addr(r1)` | call: pushes the return address, then jumps the same ways |
| `cals $1xxx` | a 2-byte call into the BIOS page `$1000-$1FFF` |
| `ret` | return from a call |
| `iret` | return from an interrupt: pops PS1 and the PC |

The conditions (`cc`), for `br` and `jmp`:

| `cc` | Branches if | Use after `cmp a, b` |
|---|---|---|
| `z` / `nz` | Z set / clear | a = b / a != b |
| `c` / `nc` | C set / clear | a < b / a >= b, unsigned |
| `ule` / `ugt` | C or Z / neither | a <= b / a > b, unsigned |
| `lt` / `ge` | S != V / S = V | a < b / a >= b, signed |
| `le` / `gt` | Z or S != V / neither | a <= b / a > b, signed |
| `mi` / `pl` | S set / clear | the result is negative / not |
| `ov` / `nov` | V set / clear | signed overflow / none |
| `f` | never | (a 2-byte no-op) |

### CPU control

| Instruction | Does |
|---|---|
| `ei` / `di` | enable or disable interrupts (the I flag) |
| `setc` / `clrc` / `comc` | set, clear or invert the carry flag |
| `halt` | sleep until an interrupt; the cheap way to wait for the next Timer1 tick |
| `stop` | stop the clock (the emulator treats it as `nop`; don't use it) |
| `nop` | do nothing (1 byte) |

## The BIOS contract

The BIOS keeps running underneath a cart: its clock interrupt, its battery RAM and its
system calls. A cart deals with it in four ways:

1. **The entry point.** The BIOS maps the header's bank at MMU2 and calls `4020` with a
   message in r2. **3** (init) comes at power-on and again at launch, and **0** (run) comes
   once the launch animation ends. You must `ret` from every message except the one you run
   on. A cart that doesn't return from the power-on init hangs the console with the LCD off.

   ```
   entry:  cmp r2, #0
           br z, start
           ret
   ```

2. **System calls:** `pushw rr6; mov r7, #service; jmp $20F1`. Arguments go in r8-r15 (or
   rr0, for service `4C`). Results come back in r0-r3 and carry. A call can change any
   register, so push what you need (see `save_best`).
3. **Interrupts.** The BIOS owns the hardware vectors, and its stubs call through RAM
   vectors at `0100-010F`. Timer1's is `@$0102`. The stub first maps the bank stored at
   `$A6` into MMU2, switches to register bank `$38` (PS0) and saves MMU2. The handler ends
   with `jmp $2142`, which restores MMU2 and returns. A handler must sit at `4000-5FFF`.
4. **RAM.** Don't touch `0100-03FF` except the vectors, or `F800-FFFF` except to read
   save records. `F400-F7FF` (1 KiB) is yours. All of extended RAM is battery-backed, and
   `E000-F3FB` is the BIOS's own store: a chain from `E000` of entries tagged `F0`, each
   with a length, ending in `FF` (`F0 00 00 FF` when empty), signed `AA AA AA AA` at
   `F3FC`. At power-on the BIOS keeps battery RAM only if the signature and the chain are
   whole (kernel `4BE7`, the chain's walk at `5685`); otherwise it cold-boots and clears
   all of it, every game's save records too. Commercial carts write nothing in
   `E000-F7FF`. A game that needs more than `F400-F7FF` can use `E004-F3FB` if it keeps
   `E000-E003` as an empty store (`F0 00 00 FF`) and `F3FC-F3FF` signed at all times, and
   first asks the player when the store holds data (it is theirs: the phone book's,
   it seems), before writing any of it. [Ants vs Marbles](https://github.com/jonknibbs/ants-vs-marbles-gamecom) does this (its `store_check`), and so do studio games (`docs/engine.md`, RAM).
   The open BIOS writes an empty, signed store at power-on when battery RAM isn't signed,
   as the console's BIOS does at a cold boot, but clears nothing else.

`hello.s` (`crates/gcs/src/hello.s`) is the smallest cart that works: it handles the
messages, copies an image to both VRAM pages and spins.

## Banks and the MMU

Starfall uses three areas of the cart:

- **Bank `$20`** holds the header and all the code. The BIOS maps it at MMU2, and it stays
  there.
- **Bank `$21`** holds the strings, the font and the tables. `start` maps it at MMU3 with
  `mov MMU3, #bank(font)`, and the CPU reads it at `6000-7FFF`.
- **Banks `$24-$25`** are an image bank for the DMA, which reads cart memory directly by
  DMBR. They're never mapped. The `.org` there only gives labels an address.

A bigger game swaps banks in MMU3 or MMU4 as it goes. Keep interrupt handlers and the code
that does the swapping in a bank that stays mapped. The BIOS's interrupt code may change
MMU4, so read MMU4 data with interrupts off, or map it again before each read, as the
engine's sample player does.

Two instructions in the assembler do the mapping for you, and check that it's safe:

- **`farcall label`** calls code assembled at `6000-7FFF` in any bank. It expands to
  `push MMU3`, `mov MMU3, #bank(label)`, `call label` and `pop MMU3`, so the caller's own
  MMU3 bank comes back afterwards. The caller must not itself run at `6000-7FFF` (it would
  unmap itself), and the target can't be at `8000-9FFF`, because the BIOS's interrupt code
  changes MMU4.
- **`farmap label`** maps a data label's bank in the MMU of its window: MMU3 for
  `6000-7FFF`, MMU4 for `8000-9FFF`. It's `mov MMU3, #bank(label)` that can't use the
  wrong MMU.

`crates/gcs/tests/far.rs` runs both under the BIOS, with two routines at the same address
in two banks.

### The security check

The BIOS runs two checks before it launches a cart. The first is a header checksum. The
second adds up three bytes of the cart chosen by the program id, and they must come to a
fixed sum. `gcs asm` makes both pass. For the second, it writes a fix-up byte into one of
the three that your program doesn't use. For id `$5346` they are at offsets `39A7`, `5F4B`
and `6078` from the header (banks `$21`, `$22` and `$23`), so Starfall leaves the end of
bank `$21` and all of `$22-$23` empty. If all three are used, `gcs asm` refuses to pack the
cart. Move some data, or pick another id. For id 0 the offsets are `08A7`, `5673` and
`6B41`.

## Timing: Timer1 and the main loop

**Time the game from Timer1 or vblank, never from instruction counts.** The emulator's CPU
speed and DMA cost differ from the hardware's. Starfall's Timer1 handler only counts:

```
tick_irq:
        mov r0, ticks           ; r0 of register bank $38, not the main loop's
        inc r0
        mov ticks, r0
        jmp $2142
```

`start` installs it (the vector, then the bank), sets the rate and enables the interrupt:

```
        movw rr0, #tick_irq
        movw $0102, rr0
        mov $A6, #bank(tick_irq)
        mov TM1D, #81           ; the limit first: writing TM1C restarts the count
        mov TM1C, #$81          ; on, prescaler selection 1: 60.3 Hz in the emulator
        mov IE1, #$50           ; Timer1 and the BIOS's clock timer
```

Replacing the BIOS's tick also stops its key repeat and its auto power-off.

The main loop runs the logic once per tick that has passed, up to 4, so a slow frame
doesn't slow the game. Then it draws the hidden page, waits for vblank and swaps:

```
main:   ticks due = ticks - done_ticks  (8-bit maths, so the wrap is harmless)
        if none: loop
        run `update` that many times (at most 4)
        render the back page
        wait for vblank: poll IR0 bit 0 (LCDC masked in IE0), giving up after 2 ticks
        toggle LCDC bit 6 to show the page just drawn; draw on the other one next
```

The vblank wait gives up after 2 ticks so a cart can't hang if the hardware's LCD request
differs from the emulator's.

## Sprites: the DMA blitter

The DMA copies a rectangle from an image bank, VRAM or extended RAM into VRAM, with
optional transparency (pen 0 left out), a pen remap (DMPL) and mirroring. The CPU starts it
and then sleeps until it finishes:

```
dma_go: di
        mov IE0, #$80           ; only the DMA's request may wake the halt
        clr IE1
        mov DMC, r7             ; $83 opaque, $82 transparent (from an image bank)
        halt
        bclr IR0, #7
        mov IE1, #IE1_RUN       ; put the masks back
        mov IE0, #IE0_RUN
        ei
        ret
```

**The axes are swapped.** An image bank is laid out like VRAM: 256 *lines* of 64 bytes, each
line one column of pixels. The DMA's x runs along a line, so for screen coordinates:

| Register | Holds |
|---|---|
| `DMBR` | source image bank |
| `DMY1`, `DMX1` | source line (screen x) and pixel along it (screen y) |
| `DMDY`, `DMDX` | width - 1 and height - 1 |
| `DMY2`, `DMX2` | destination screen x and y |
| `DMPL` | pen map: `$E4` copies pens as they are |
| `DMVP` | bit 1: write VRAM page 1, else page 0 |

**Drawing the sheet.** Starfall writes its art straight into the source. Each line is a
`.dw` holding the top 8 pixels of one column, 2 bits per pixel, top pixel first, padded to
64 bytes:

```
STAR_0 = %0000110000001100      ; pens 0 0 3 0 0 0 3 0, top to bottom
        .dw STAR_0
        .align 64, 0            ; the next line
```

For real art, `gcs img` packs pictures (PNG, JPEG or Aseprite) into one image bank, converted
to the four pens as the studio converts sprites:

```
gcs img -o out/sprites.bin art/marble.png ant=art/ant-walk.png@6x6 art/hero.aseprite
```

It writes `sprites.bin` (16 KiB, the DMA layout) and `sprites.s`, constants for where each
picture went: `MARBLE_X`, `MARBLE_Y`, `MARBLE_W`, `MARBLE_H`, and for a picture with frames
(`@WxH` cuts a sheet; an Aseprite file has its own) `ANT_FRAMES`, `ANT_COLS`, `ANT_3_X` and so
on, plus `HERO_WALK` and `HERO_WALK_LAST` for an Aseprite tag. The frames stay together as a
grid, so frame i is at `X + (i % COLS) * W`, `Y + (i / COLS) * H`. `--png` also writes the
sheet as a picture to look at. Include the constants anywhere (they emit no bytes) and the
bank at the start of an even cart bank:

```
        .include "sprites.s"
        .bank $22
        .org $4000
sprites: .incbin "sprites.bin"
```

A picture with more than four colours is quantised by brightness, with a warning; draw with
four for exact pens.

**Dirty rectangles.** Nothing clears the back page between frames, and it still holds what
was drawn on it two frames ago. Each object remembers the rectangle it drew on each page
(`O_RECT0`, `O_RECT1`). `render` first erases every object's old rectangle on the back page
with an opaque copy of blank lines (`ERASER_LINE`), and only then draws every object in play.
Doing all the erasing first means an erase can't cut into a sprite that was just drawn.
With a picture behind the sprites, copy the background's rectangle back instead, as the
engine does.

## Text: drawing with the CPU

The CPU can't read VRAM, so it writes whole bytes: 4 pixels of a column at once. Starfall
draws text only in its own rows (the HUD, rows 144-159, each line starting on a multiple of
4) and **writes it to both pages**, so it shows whichever page the LCD is on. The DMA never
draws there, so text and sprites don't need to know about each other.

The font is 7 rows of 5 bits per glyph, written in binary so you can see the shapes:

```
        .db %01110, %10001, %10001, %11111, %10001, %10001, %10001  ; A
```

`put_char` turns a glyph on its side into columns. For each of the 5 columns it walks down
the rows, shifting the pair r8:r9 left two bits per row and setting pen 3 when the row's bit
is on. Then it writes the two bytes at `@rr12` and `$2000(rr12)` (page 1) and moves on a
column (`addw rr12, #40`). `fill_row` draws the rule above the HUD and clears the message
line the same way.

## Input

**Buttons.** The pad is wired through ports P0-P2, and everything reads active low:

```
        mov P1, #$FF
        mov P2, #$7F
        mov r0, P0      ; U D L R Menu Pause Sound A (bits 0-7)
        com r0
        mov r1, P1      ; B C in bits 0-1
        com r1
        and r1, #3
        mov P2, #$FF
        mov r2, P0      ; Power D in bits 0-1
```

New presses are `held & ~held_last_tick`. Use them for actions (A starts a game), and use the
held bits for movement.

**Touch screen.** The stylus reads as a 13x10 grid of cells, about 15x16 pixels each.
`read_touch` selects each column by clearing its bit (2-14) in the P2:P1 input mux, then reads
the rows, active low: 0-7 on P0 and 8-9 on P1 bits 0-1. **Deselect every column afterwards,
P2 first.** A column left selected turns the next pad read into that column's rows, which
gives phantom B and C presses and a dead D-pad. Starfall treats a touch as a button of its
own (`pad2` bit 7), so a tap can start the game, and holding the stylus steers the basket.

## Sound

The chip has two wavetable channels and a noise channel:

| Register | Holds |
|---|---|
| `SG0W0-SG0W15` (`$60-$6F`), `SG1W0-15` (`$70-$7F`) | a 32-step waveform, 4 bits per step, low nibble first |
| `SG0TH/TL`, `SG1TH/TL`, `SG2TH/TL` | 12-bit time constant n: a tone of 5 MHz / (32 x (n - 1)) Hz, so 356 is A4 |
| `SG0L`, `SG1L`, `SG2L` | level, 0-31 |
| `SGC` | bits 0-2 turn the channels on, bit 7 the chip |
| `SGDA` | the DAC, for samples (see `docs/engine.md`, "Sound") |

The hardware has no envelopes or note lengths. Starfall's `sound_tick` counts each sound down
once a tick and switches its channel off at the end. It turns the chip off when nothing is
playing. Switch a channel off while you change its time constant or waveform: between the
TH and TL writes the value is half old and half new. The BIOS leaves sound as it was, so
clear `SGC` at boot. For music, see the engine's driver (`engine/sound.s`).

## Saving

The BIOS keeps 10 records of 64 bytes in battery RAM, shared by every game, one per program
id. Service `4C`, with the id in rr0, finds or makes yours and returns its data address in
rr0 (61 bytes). The record starts with the id and a byte the BIOS takes from r2. The BIOS
keeps the records most recently used first: `4C` moves yours to the front, so its data is
always at `FC63` straight after the call, and the other records shift down.

```
        movw rr0, #$5346
        clr r2
        call .svc               ; rr0 = the record's data
        ...
.svc:   pushw rr6
        mov r7, #$4C
        jmp $20F1
```

A new record's data isn't zeroed, so Starfall stores a magic byte, the best score and a
checksum. Anything else reads as "no save". **To read a save, look for the record yourself**:
scan `FC60` in 64-byte steps for your id. Calling `4C` just to check would create a record,
and with only 10 slots, that can push another game's save out.

## Arithmetic tricks

- **BCD scores.** Keep the score in binary-coded decimal and printing it needs no division.
  Each nibble is a digit, so `swap` and `and #$0F` pull the digits out. After a binary add,
  `da` corrects the digits:

  ```
        add r1, #1
        da r1
        adc r0, #0              ; the carry from the low pair of digits
        da r0
  ```

  BCD values compare correctly with `cmpw`, so a new high score is just `score > best`.
- **Random numbers.** A 16-bit Galois LFSR (taps `$B400`) costs four instructions:
  `srl r0; rrc r1; br nc, .k; xor r0, #$B4`. Starfall XORs the tick count into it when a game
  starts, so each game is different, and guards against an all-zero state.
- **Fixed point.** The engine keeps positions as 8.8 fixed point for speeds below a pixel a
  tick. Starfall uses whole pixels.

## Testing

`crates/gcs/tests/starfall.rs` boots the real BIOS in the emulator (`gc-core`), launches the
cart from the menu and plays it. A bot steers the basket under the lowest star until it has
caught 12. The test checks the BCD score, the speed-up, the beeps and noise in `SGC`, the
lives, game over, the battery record's bytes, the best score coming back after a power
cycle, a corrupt record being ignored, and the D-pad and stylus moving the basket. Every
frame it inspects is compared pixel for pixel with the sprites RAM says were drawn on the
page being shown, which also catches trails left by a missed erase. It looks up RAM
addresses by label in the assembler's symbol table, so moving a variable doesn't break it.
Use it as a template for your own cart.

```
cargo test -q -p gcs --test starfall
```

Tests that need the BIOS are skipped when no dumps are found (set `GC_ROM_DIR` to the folder
holding your own). To run a cart
without the dumps, `gcs bios` writes the studio's open BIOS (`docs/bios.md`), which runs
carts written to this contract with no menu.

## Other languages

[`examples/cate`](../examples/cate/README.md) is a small game written in inufuto's Cate, a
C-like language whose compiler targets this CPU. A gc-asm file gives the compiled code what
this guide describes: the header, the launch message, a Timer1 tick, and routines for the
screen and the pad, called the way Cate calls functions.

## Rules

- **Clean-room only.** Never copy Tiger code, graphics or fonts, or output from the leaked SDK.
  Use the BIOS map for how things behave. Starfall's font and sprites were drawn for it.
- **Time from Timer1 or vblank,** never from instruction counts.
- **Unknown on hardware:** whether the LCD latches LCDC bit 6 mid-refresh (tearing), the
  exact tick rate (`docs/calibration.md`), and the real DMA cost. The emulator can't show
  these, so keep a frame's drawing small and test on a flash cart when you can.
