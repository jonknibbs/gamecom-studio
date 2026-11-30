; Engine v0, milestone 1: boot, 60 Hz tick, input, double-buffered compositor, actors.
; Design: docs/engine.md. Assembled into bank $20 (the entry bank, mapped at MMU2) by a
; game file that also provides `start_scene` and `frames` (see demo.s).
;
; Register use: r0-r4 and r7 are scratch in every routine; r5 and r6 are loop counters
; that the routines called from loops leave alone; rr10 points at the current actor and
; rr12 at its rectangle for the back page.

IE0_RUN = $00                   ; interrupt masks while running: LCDC and DMA polled
IE1_RUN = $50                   ; Timer1 (our tick) and the clock timer (BIOS RTC)
TICK_SELECT = $81               ; Timer1 on, prescaler selection 1
TICK_LIMIT = 81                 ; 60.3 Hz in the emulator's model (docs/calibration.md)
MAX_CATCH_UP = 4                ; logic ticks run per frame at most
DMC_OPAQUE = $83                ; ROM image bank to VRAM, overwrite
DMC_TRANSPARENT = $82           ; ROM image bank to VRAM, pen 0 transparent
PALETTE = $E4                   ; DMA pen map 1:1
SCREEN_W = 200
SCREEN_H = 160

; ---------------------------------------------------------------- entry
; The BIOS calls 4020 with a message in r2: 3 (init) at boot and at launch, 0 (run) once
; the launch animation is over. Return from everything but run.
entry:  cmp r2, #0
        br z, start
        ret

start:  di
        movw rr0, #tick_irq     ; Timer1 vector and the bank the BIOS stub maps for it
        movw $0102, rr0
        mov $A6, #bank(tick_irq)
        mov TM1D, #TICK_LIMIT   ; the limit first: writing TM1C restarts the count
        mov TM1C, #TICK_SELECT
        mov IE0, #IE0_RUN
        mov IE1, #IE1_RUN
        movw rr0, #ram_start    ; clear engine RAM
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #ram_end
        br nz, .clr
        movw rr2, #start_scene
        call scene_start
        ei

; ---------------------------------------------------------------- main loop
main:   mov r0, ticks           ; ticks due = ticks - done_ticks
        mov r1, done_ticks
        mov r2, r0
        sub r2, r1
        br z, main
        cmp r2, #MAX_CATCH_UP + 1
        br c, .run
        mov r2, #MAX_CATCH_UP   ; too far behind: drop the rest
        mov r1, r0
        sub r1, r2
.run:   add r1, r2
        mov done_ticks, r1
        mov r6, r2
.tick:  call update
        dbnz r6, .tick
        call render
        call wait_vblank
        mov r0, back_page       ; show the page just drawn, draw on the other
        cmp r0, #0
        br z, .show0
        bset LCDC, #6
        clr r0
        br .flip
.show0: bclr LCDC, #6
        mov r0, #1
.flip:  mov back_page, r0
        br main

; Timer1, through the BIOS stub: PS0 = $38, MMU2 saved in this bank's r14.
tick_irq:
        mov r0, ticks
        inc r0
        mov ticks, r0
        jmp $2142               ; the BIOS's restore-MMU2-and-iret tail

; Wait for the next vblank (LCDC request), or 2 ticks if none comes.
wait_vblank:
        mov r1, ticks
        add r1, #2
        bclr IR0, #0
.w:     bbs IR0, #0, .done
        mov r0, ticks
        cmp r0, r1
        br nz, .w
.done:  ret

; ---------------------------------------------------------------- scenes
; rr2 -> scene record: background image bank, actor count, then per actor
; flags, frame, x, y.
scene_start:
        mov r0, (rr2)+
        mov bg_bank, r0
        clr r0
        call draw_background
        mov r0, #1
        call draw_background
        mov r5, (rr2)+
        movw rr10, #actors
.a:     mov r0, (rr2)+
        mov A_FLAGS(rr10), r0
        mov r0, (rr2)+
        mov A_FRAME(rr10), r0
        clr r1
        mov r0, (rr2)+
        mov A_X(rr10), r0
        mov A_X+1(rr10), r1
        mov r0, (rr2)+
        mov A_Y(rr10), r0
        mov A_Y+1(rr10), r1
        addw rr10, #ACTOR_SIZE
        dbnz r5, .a
        ret

; ---------------------------------------------------------------- logic (one tick)
update: call read_input
        movw rr10, #actors
        mov r5, #MAX_ACTORS
.a:     mov r0, A_FLAGS(rr10)
        bbc r0, #2, .next       ; F_PLAYER
        call move_player
.next:  addw rr10, #ACTOR_SIZE
        dbnz r5, .a
        ret

; Move the actor at rr10 one pixel per tick with the D-pad, keeping it on screen.
move_player:
        call frame_ptr          ; r2 = SCREEN_W - w, r3 = SCREEN_H - h
        mov r0, 3(rr2)
        mov r1, 4(rr2)
        mov r2, #SCREEN_W
        sub r2, r0
        mov r3, #SCREEN_H
        sub r3, r1
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        mov r4, pad
        bbc r4, #PAD_RIGHT, .nr
        cmp r0, r2
        br nc, .nr
        inc r0
.nr:    bbc r4, #PAD_LEFT, .nl
        cmp r0, #0
        br z, .nl
        dec r0
.nl:    bbc r4, #PAD_DOWN, .nd
        cmp r1, r3
        br nc, .nd
        inc r1
.nd:    bbc r4, #PAD_UP, .nu
        cmp r1, #0
        br z, .nu
        dec r1
.nu:    mov A_X(rr10), r0
        mov A_Y(rr10), r1
        ret

; rr2 = the frame record of the actor at rr10 (frames + 5 * frame).
frame_ptr:
        mov r3, A_FRAME(rr10)
        mov r4, r3
        sll r3
        sll r3
        add r3, r4
        clr r2
        addw rr2, #frames
        ret

; Read the pad into pad/pad2 and the newly pressed buttons into pad_new/pad2_new.
read_input:
        mov P1, #$FF            ; select U D L R Menu Pause Sound A on P0, B C on P1
        mov P2, #$7F
        mov r0, P0
        com r0
        mov r1, P1
        com r1
        and r1, #3
        mov P2, #$FF            ; select Power D on P0
        mov r2, P0
        com r2
        and r2, #3
        sll r2
        sll r2
        or r1, r2
        mov r3, pad
        com r3
        and r3, r0
        mov pad_new, r3
        mov pad, r0
        mov r3, pad2
        com r3
        and r3, r1
        mov pad2_new, r3
        mov pad2, r1
        ret

; ---------------------------------------------------------------- drawing
; Draw one frame on the back page: restore what every actor covered the last time this
; page was drawn, then draw every visible actor and remember its rectangle.
render: movw rr10, #actors
        mov r5, #MAX_ACTORS
.r:     call rect_ptr
        mov r2, 2(rr12)
        cmp r2, #0
        br z, .rnext
        mov r0, 0(rr12)
        mov r1, 1(rr12)
        mov r3, 3(rr12)
        clr r4
        mov 2(rr12), r4
        call restore_rect
.rnext: addw rr10, #ACTOR_SIZE
        dbnz r5, .r

        movw rr10, #actors
        mov r5, #MAX_ACTORS
.d:     mov r0, A_FLAGS(rr10)
        bbc r0, #0, .dnext      ; F_ACTIVE
        bbc r0, #1, .dnext      ; F_VISIBLE
        call frame_ptr
        call rect_ptr
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        mov 0(rr12), r0
        mov 1(rr12), r1
        mov r4, 3(rr2)
        mov 2(rr12), r4
        mov r4, 4(rr2)
        mov 3(rr12), r4
        call draw_frame
.dnext: addw rr10, #ACTOR_SIZE
        dbnz r5, .d
        ret

; rr12 = the rectangle of the actor at rr10 for the back page.
rect_ptr:
        movw rr12, rr10
        addw rr12, #A_RECT0
        mov r4, back_page
        cmp r4, #0
        br z, .p0
        addw rr12, #A_RECT1 - A_RECT0
.p0:    ret

; DMVP for drawing on the back page (r4).
dest_page:
        mov r4, back_page
        sll r4
        ret

; Copy the whole background to page r0.
draw_background:
        mov r4, bg_bank
        mov DMBR, r4
        clr DMX1
        clr DMY1
        clr DMX2
        clr DMY2
        mov DMDX, #SCREEN_H - 1
        mov DMDY, #SCREEN_W - 1
        mov DMPL, #PALETTE
        mov r4, r0
        sll r4
        mov DMVP, r4
        mov r7, #DMC_OPAQUE
        jmp dma_go

; Restore the background in screen rectangle r0 (x), r1 (y), r2 (w), r3 (h) on the back page.
restore_rect:
        mov r4, bg_bank
        mov DMBR, r4
        mov DMX1, r1            ; DMA x is screen y, DMA y is screen x
        mov DMX2, r1
        mov DMY1, r0
        mov DMY2, r0
        mov r4, r3
        dec r4
        mov DMDX, r4
        mov r4, r2
        dec r4
        mov DMDY, r4
        mov DMPL, #PALETTE
        call dest_page
        mov DMVP, r4
        mov r7, #DMC_OPAQUE
        jmp dma_go

; Draw frame record rr2 (bank, sheet x, sheet y, w, h) at screen r0, r1 on the back page,
; pen 0 transparent.
draw_frame:
        mov r4, 0(rr2)
        mov DMBR, r4
        mov r4, 1(rr2)
        mov DMY1, r4
        mov r4, 2(rr2)
        mov DMX1, r4
        mov r4, 3(rr2)
        dec r4
        mov DMDY, r4
        mov r4, 4(rr2)
        dec r4
        mov DMDX, r4
        mov DMY2, r0
        mov DMX2, r1
        mov DMPL, #PALETTE
        call dest_page
        mov DMVP, r4
        mov r7, #DMC_TRANSPARENT
; Start a transfer with DMC = r7 and wait for it, as the BIOS blit routine does: only the
; DMA request may wake the halt.
dma_go: di
        mov IE0, #$80
        clr IE1
        mov DMC, r7
        halt
        bclr IR0, #7
        mov IE1, #IE1_RUN
        mov IE0, #IE0_RUN
        ei
        ret
