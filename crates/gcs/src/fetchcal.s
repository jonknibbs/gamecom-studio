; Game.com fetch-timing ROM, v1 (docs/calibration.md, "Fetch timing").
;
; Does the CPU wait when it reads cart ROM? Each row counts the iterations of a small loop
; in one second of the BIOS's real-time clock, and shows the count in hex for a phone photo.
; The same loops run from cart ROM and from a copy in ext RAM, and read data from cart ROM,
; kernel ROM, ext RAM and on-chip RAM, so any difference between rows is the cost of where
; the bytes came from. The emulator charges nothing extra anywhere, so it shows what the
; instructions alone cost. Rows (labels in fetchcal.rs):
;
;   1-4    code in cart ROM: the bare loop, then 16 x nop, 16 x mov r0,#n, 16 x movw rr0,#nn
;   5-8    code in cart ROM, 16 x mov r0,@rr2 reading cart ROM, kernel ROM, ext RAM, on-chip RAM
;   9-12   rows 1-4 again, from a copy in ext RAM
;   13-14  code in ext RAM, 16 x mov r0,@rr2 reading cart ROM, then ext RAM
;   15     the RTC seconds, live
;
; The cart-ROM rows come first, so they are on screen even if running from RAM fails on a
; console. Each count is also kept at RESULTS (4 bytes per row, big-endian, row 1 first) for
; the emulator test. As in calib.s, Timer1 stays masked, so the BIOS tick (and with it auto
; power-off) stops while the ROM runs.
;
; Registers in the loops: r10:rr8 = the count (24 bits), r6 = the RTC second, rr2 = the
; data pointer. The loops use only relative branches, so they run unchanged from RAM.

        .title "FETCH"
        .program_id 0           ; no save data
        .chip 256K

VRAM0 = $A000                   ; VRAM page 0, the page shown
SECONDS = $0129                 ; BIOS RTC seconds (0-59), kept by its clock-timer handler
RESULTS = $F400                 ; the game's ext RAM (F400-F7FF), clear of the BIOS's
RAMCODE = $F500                 ; where a loop is copied to run from RAM
VALUE_X = 160                   ; screen x of the value column
CELL = VRAM0 + VALUE_X * 40     ; + 2 * row: rows are 8 pixels apart, 4 pixels a byte
LIVE_ROW = 15
CART_BANK = $20                 ; MMU4 values for the data-read rows: this cart's bank $20,
KERNEL_BANK = $00               ; and kernel bank 0

; ---------------------------------------------------------------- RAM
        .org $F440
row:    .ds 1                   ; next result row - 1
saved4: .ds 1                   ; MMU4 as the BIOS left it
tp:     .ds 2                   ; the next row's entry in tests

; ---------------------------------------------------------------- bank $20: entry, image
        .bank $20
        .org $4020
entry:  cmp r2, #0              ; BIOS message 0 = run; init (3) and others must return
        br z, .run
        ret
.run:   mov MMU3, #$21          ; code and font are in bank $21, at 6000
        jmp main

        .org $4060
background: .incbin "background.bin"    ; labels, drawn by fetchcal.rs
background_end:

; ---------------------------------------------------------------- bank $21: code
        .bank $21
        .org $6000
main:   ei
        bclr LCDC, #6           ; show page 0
        call show_background
        bclr IE0, #0            ; no vblank interrupts
        bclr IE1, #6            ; nor Timer1's (this stops the BIOS tick)
        mov r0, MMU4
        mov saved4, r0
        clr r0
        mov row, r0
        movw rr0, #tests
        movw tp, rr0
.next:  movw rr0, tp
        call one_test
        call report
        movw rr0, tp
        addw rr0, #8
        movw tp, rr0
        cmpw rr0, #tests_end
        br nz, .next

.live:  call wait_edge          ; the RTC seconds, forever
        mov r11, r6
        movw rr12, #CELL + 2 * LIVE_ROW
        call putbyte
        br .live

; Run the row whose entry in tests is at rr0; r10:rr8 = its count.
one_test:
        movw rr4, (rr0)+        ; the loop's start
        movw rr6, (rr0)+        ; and end
        movw rr2, (rr0)+        ; its data pointer
        movw rr0, @rr0          ; r0 = MMU4, r1 = 1 to run from RAM
        mov MMU4, r0
        cmp r1, #0
        br z, .go
        pushw rr2
        movw rr0, #RAMCODE
.cp:    mov r2, (rr4)+          ; copy the loop to RAMCODE
        mov (rr0)+, r2
        cmpw rr4, rr6
        br nz, .cp
        popw rr2
        movw rr4, #RAMCODE
.go:    call wait_edge
        clr r10
        movw rr8, #0
        call rr4
        mov r0, saved4
        mov MMU4, r0
        ret

; Store r10:rr8 as the next result and print it in its row.
report: mov r0, row
        clr r2                  ; rr2 = RESULTS + 4 * row
        mov r3, r0
        sll r3
        sll r3
        addw rr2, #RESULTS
        clr r4
        mov (rr2)+, r4
        mov r4, r10
        mov (rr2)+, r4
        mov r4, r8
        mov (rr2)+, r4
        mov r4, r9
        mov (rr2)+, r4
        movw rr12, #CELL + 2    ; rr12 = CELL + 2 * (row + 1)
        clr r2
        mov r3, r0
        sll r3
        addw rr12, rr2
        inc r0
        mov row, r0
        jmp put6

; Wait for the RTC seconds to change; r6 = the new value.
wait_edge:
        mov r6, SECONDS
.w:     cmp r6, SECONDS
        br z, .w
        mov r6, SECONDS
        ret

; ---------------------------------------------------------------- the timed loops
; Each counts its iterations in r10:rr8 until the RTC second in r6 changes.

; The loop alone.
empty:
.l:     incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret
empty_end:

; 16 one-byte instructions: opcode fetches only.
nops:
.l:     nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret
nops_end:

; 16 x an opcode and one immediate byte.
movs:
.l:     mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        mov r0, #$55
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret
movs_end:

; 16 x an opcode and a 16-bit immediate.
movws:
.l:     movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        movw rr0, #$1234
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret
movws_end:

; 16 data reads at rr2.
reads:
.l:     mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        mov r0, @rr2
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret
reads_end:

; ---------------------------------------------------------------- display
; Copy the background image to VRAM page 0.
show_background:
        movw rr0, #background
        movw rr2, #VRAM0
.c:     mov r6, (rr0)+
        mov (rr2)+, r6
        cmpw rr0, #background_end
        br nz, .c
        ret

; Print r10, r8, r9 as six hex digits at rr12.
put6:   mov r11, r10
        call putbyte
        mov r11, r8
        call putbyte
        mov r11, r9
; Print r11 as two hex digits at rr12.
putbyte:
        mov r0, r11
        swap r0
        and r0, #$0F
        call putdigit
        mov r0, r11
        and r0, #$0F
; Draw hex digit r0 at rr12 (VRAM page 0, top of an 8-pixel cell); rr12 moves right.
putdigit:
        clr r2                  ; rr2 = hexfont + 16 * digit
        mov r3, r0
        swap r3
        addw rr2, #hexfont
        movw rr4, rr12
        mov r1, #6              ; 6 columns of 2 bytes
.c:     mov r6, (rr2)+
        mov (rr4)+, r6
        mov r6, (rr2)+
        mov @rr4, r6
        addw rr4, #39           ; next column: 40 bytes on, less the one just added
        dbnz r1, .c
        addw rr12, #6 * 40
        ret

; ---------------------------------------------------------------- the rows
; One entry per result row (labels in fetchcal.rs): the loop's start and end, its data
; pointer (rr2), the MMU4 value while it runs, and 1 to run it from a copy in RAM.
;           start   end         rr2     MMU4         RAM
tests:
        .dw empty,  empty_end,  0
        .db CART_BANK, 0
        .dw nops,   nops_end,   0
        .db CART_BANK, 0
        .dw movs,   movs_end,   0
        .db CART_BANK, 0
        .dw movws,  movws_end,  0
        .db CART_BANK, 0
        .dw reads,  reads_end,  $8000           ; cart ROM, through MMU4
        .db CART_BANK, 0
        .dw reads,  reads_end,  $8000           ; kernel ROM, through MMU4
        .db KERNEL_BANK, 0
        .dw reads,  reads_end,  RESULTS         ; ext RAM
        .db CART_BANK, 0
        .dw reads,  reads_end,  $0200           ; on-chip RAM
        .db CART_BANK, 0
        .dw empty,  empty_end,  0
        .db CART_BANK, 1
        .dw nops,   nops_end,   0
        .db CART_BANK, 1
        .dw movs,   movs_end,   0
        .db CART_BANK, 1
        .dw movws,  movws_end,  0
        .db CART_BANK, 1
        .dw reads,  reads_end,  $8000           ; cart ROM, code in RAM
        .db CART_BANK, 1
        .dw reads,  reads_end,  RESULTS         ; ext RAM, code in RAM
        .db CART_BANK, 1
tests_end:

hexfont: .incbin "hexfont.bin"  ; 16 glyphs x 16 bytes (12 used), from calib.rs
