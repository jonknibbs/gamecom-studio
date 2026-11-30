; Game.com calibration ROM, v1 (plan.md phase 2).
;
; Measures how fast things run against the BIOS's real-time-clock seconds, and shows the
; raw counts in hex for a phone photo. The same ROM gives the emulator's numbers, so the
; two compare directly (docs/calibration.md). Rows, top to bottom (labels in calib.rs):
;
;   1     CPU: iterations of a fixed polling loop in one second
;   2     vblank: LCDC requests (IR0 bit 0) in four seconds, polled with LCDC masked
;   3-5   Timer1 overflows in one second, polled from IR1 bit 6, three TM1C/TM1D settings
;   6-14  DMA: transfers completed in one second, nine sizes and sources
;   15    the RTC seconds, live, to check the RTC against a stopwatch
;
; Each count is also kept at RESULTS (4 bytes per row, big-endian, row 1 first) for the
; emulator test. Timer1 stays masked afterwards, so the BIOS tick (and with it auto
; power-off) stops while the results are shown.
;
; Registers: r10:rr8 = the count (24 bits), rr12 = screen cell, r14/r15 = IE0/IE1 to
; restore after each DMA. put6 and its helpers use r0-r7.

        .title "CALIB"
        .program_id 0           ; no save data
        .chip 256K

VRAM0 = $A000                   ; VRAM page 0; this ROM displays only page 0
SECONDS = $0129                 ; BIOS RTC seconds (0-59), kept by its clock-timer handler
RESULTS = $F000                 ; ext RAM, clear of the DMA test's writes and of F800- (BIOS)
VALUE_X = 160                   ; screen x of the value column
CELL = VRAM0 + VALUE_X * 40     ; + 2 * row: rows are 8 pixels apart, 4 pixels a byte
LIVE_ROW = 15

; ---------------------------------------------------------------- RAM
        .org $F100
row:    .ds 1                   ; next result row - 1

; ---------------------------------------------------------------- bank $20: entry, image
        .bank $20
        .org $4020
entry:  cmp r2, #0              ; BIOS message 0 = run; init (3) and others must return
        br z, .run
        ret
.run:   mov MMU3, #$21          ; code and font are in bank $21, at 6000
        jmp main

        .org $4060
background: .incbin "background.bin"    ; labels, drawn by calib.rs
background_end:

; ---------------------------------------------------------------- bank $21: code
        .bank $21
        .org $6000
main:   ei
        bclr LCDC, #6           ; show page 0
        call show_background
        bclr IE0, #0            ; vblank requests are polled, not taken
        bclr IE1, #6            ; so are Timer1's (this stops the BIOS tick)
        mov r14, IE0            ; interrupt enables to restore after each DMA
        mov r15, IE1
        clr r0
        mov row, r0

        call cpu_loop
        call report
        call vblank_4s
        call report

        mov r0, #$80            ; Timer1 enabled, prescaler selection 0
        mov r1, #$FF            ; overflow at $FF
        call timer1
        call report
        mov r0, #$81            ; selection 1
        mov r1, #$01
        call timer1
        call report
        mov r0, #$81
        mov r1, #$10
        call timer1
        call report

        movw rr2, #dma_tests
        mov r1, #(dma_tests_end - dma_tests) / 10
.dma:   call dma_test           ; advances rr2 to the next configuration
        pushw rr2
        push r1
        call report
        pop r1
        popw rr2
        dbnz r1, .dma

.live:  call wait_edge          ; the RTC seconds, forever
        mov r11, r6
        movw rr12, #CELL + 2 * LIVE_ROW
        call putbyte
        br .live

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

; r10:rr8 = iterations of this loop in one second.
cpu_loop:
        call wait_edge
        clr r10
        movw rr8, #0
.l:     incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret

; r10:rr8 = vblank (LCDC) requests in four seconds.
vblank_4s:
        call wait_edge
        clr r10
        movw rr8, #0
        mov r5, #4
        bclr IR0, #0
.l:     bbc IR0, #0, .n
        bclr IR0, #0
        incw rr8
.n:     cmp r6, SECONDS
        br z, .l
        mov r6, SECONDS
        dbnz r5, .l
        ret

; r10:rr8 = Timer1 overflows in one second with TM1C = r0, TM1D = r1.
timer1: mov TM1D, r1            ; the limit first: writing TM1C restarts the count
        mov TM1C, r0
        call wait_edge
        bclr IR1, #6
        clr r10
        movw rr8, #0
.l:     bbc IR1, #6, .n
        bclr IR1, #6
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret

; r10:rr8 = DMA transfers completed in one second, with the configuration at rr2:
; DMX1 DMY1 DMDX DMDY DMX2 DMY2 DMPL DMBR DMVP, then DMC. rr2 is advanced past it.
; Each transfer masks every interrupt but DMA and halts until it ends, as the BIOS does.
dma_test:
        mov r4, #DMX1           ; DMX1-DMVP are consecutive registers
        mov r5, #9
.cp:    mov r6, (rr2)+
        mov (r4)+, r6
        dbnz r5, .cp
        mov r7, (rr2)+          ; DMC, written per transfer to start it
        call wait_edge
        clr r10
        movw rr8, #0
.blit:  di
        mov IE0, #$80           ; only the DMA request may wake the halt
        clr IE1
        mov DMC, r7
        halt
        bclr IR0, #7
        mov IE1, r15
        mov IE0, r14
        ei
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .blit
        ret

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

; DMA configurations, one per result row 6-14 (labels in calib.rs). Destination VRAM
; page 1 (DMVP bit 1), which is not displayed. DMBR $10 is cart image bank 16 (this
; cart's first 16 KiB); DMBR 0 is kernel image bank 0. DMPL $E4 maps pens 1:1.
;           DMX1 DMY1 DMDX DMDY DMX2 DMY2 DMPL DMBR DMVP DMC
dma_tests:
        .db  0,   0,   7,   7,   0,   0,  $E4, $10, 2,  $83   ; ROM 8x8
        .db  0,   0,  31,  31,   0,   0,  $E4, $10, 2,  $83   ; ROM 32x32
        .db  0,   0,  63,  63,   0,   0,  $E4, $10, 2,  $83   ; ROM 64x64
        .db  0,   0,  63,  63,   0,   0,  $E4, $10, 2,  $82   ; ROM 64x64, transparent
        .db  0,   0, 159, 199,   0,   0,  $E4, $10, 2,  $83   ; ROM 160x200
        .db  0,   0, 159, 199,   0,   0,  $E4,  0,  2,  $81   ; VRAM page 0 to 1, 160x200
        .db  0,   0,  63,  63,   0,   0,  $E4,  0,  2,  $83   ; kernel ROM 64x64
        .db  0,   0,  63,  63,   0,   0,  $E4,  0,  2,  $85   ; ext RAM to VRAM 64x64
        .db  0,   0,  63,  63,   0,   0,  $E4,  0,  0,  $87   ; VRAM to ext RAM 64x64
dma_tests_end:

hexfont: .incbin "hexfont.bin"  ; 16 glyphs x 16 bytes (12 used), drawn by calib.rs
