; Engine v0: boot, 60 Hz tick, input, double-buffered compositor, animated actors,
; collision grid and triggers. Design and data formats: docs/engine.md.
; Assembled into bank $20 (the entry bank, mapped at MMU2) by a game file that provides
; `start_scene`, `sprites`, `frames`, `var_init` (VAR_INIT_LEN bytes copied to `vars` at
; boot) and PLAYER_SPEED (pixels per tick, 8.8) (see demo.s). Data past 5FFF continues in
; bank $21, which stays mapped at MMU3. The script VM is in vm.s.
;
; Register use: r0-r4, r7, r8 and r9 are scratch in every routine; r5 and r6 are loop
; counters that routines leave alone; rr10 points at the current actor; rr12 is scratch
; while updating and the back-page rectangle while drawing.

IE0_RUN = $40                   ; interrupt masks while running: Timer0 (samples; it runs
                                ; only while one plays), LCDC and DMA polled
IE1_RUN = $50                   ; Timer1 (our tick) and the clock timer (BIOS RTC)
TICK_SELECT = $81               ; Timer1 on, prescaler selection 1
TICK_LIMIT = 81                 ; 60.3 Hz in the emulator's model (docs/calibration.md)
MAX_CATCH_UP = 4                ; logic ticks run per frame at most
DMC_OPAQUE = $83                ; ROM image bank to VRAM, overwrite
DMC_TRANSPARENT = $82           ; ROM image bank to VRAM, pen 0 transparent
DMC_MIRROR = $10                ; read source lines backwards: mirror left-right on screen
PALETTE = $E4                   ; DMA pen map 1:1
FX_FADE = 1                     ; next_fx: fade through black
FX_FLASH = 2                    ;   flash white
FX_WHITE = $80                  ; scr_fx: everything white
FADE_FRAMES = 4                 ; vblanks each shade of a fade shows for
FLASH_FRAMES = 8                ; vblanks a flash shows for
SCREEN_W = 200
SCREEN_H = 160
GRID_W = 25                     ; collision grid: 8x8-pixel cells, one byte each (0 = open)
GRID_H = 20
TRIG_SIZE = 12                  ; x, y, w, h (words), enter script (word), leave script (word)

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
        mov TM0C, #0            ; Timer0 (the BIOS's link-port clock) stops until a sample
        movw rr0, #smp_irq      ; Timer0 vector and its bank
        movw $0106, rr0
        mov $A9, #bank(smp_irq)
        mov TM1D, #TICK_LIMIT   ; the limit first: writing TM1C restarts the count
        mov TM1C, #TICK_SELECT
        mov IE0, #IE0_RUN
        mov IE1, #IE1_RUN
        mov SGC, #0             ; silence: the BIOS leaves sound as it was
        mov MMU3, #$21          ; the rest of the game's code and data
        movw rr0, #ram_start    ; clear engine RAM
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #ram_end
        br nz, .clr
        movw rr0, #var_init     ; initial values of variables and flags
        movw rr2, #vars
        movw rr8, #VAR_INIT_LEN
.init:  cmpw rr8, #0
        br z, .seed
        mov r4, (rr0)+
        mov (rr2)+, r4
        decw rr8
        br .init
.seed:  movw rr0, #$ACE1        ; random seed
        movw rng, rr0
        movw rr0, #PLAYER_SPEED
        movw player_speed, rr0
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
        movw rr0, next_scene
        cmpw rr0, #0
        br nz, .change
        dbnz r6, .tick
        br .draw
.change:
        call change_scene
        mov r0, ticks           ; the new scene starts now
        mov done_ticks, r0
.draw:  call frame
        br main

; Draw the back page and show it at the next vblank.
frame:  call render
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
        ret

; Make both pages draw everything again.
redraw_all:
        mov r4, #$FF
        movw rr0, #page_cam
        mov r7, #8
.pc:    mov (rr0)+, r4
        dbnz r7, .pc
        ret

; Show the screen through effect r0 (scr_fx) for r1 vblanks (at least 2): both pages are
; drawn with it, then it is held. The game's logic waits meanwhile.
fx_show:
        mov scr_fx, r0
        push r1
        call redraw_all
        call frame
        call frame
        pop r1
        sub r1, #2
        br z, .out
.h:     push r1
        call wait_vblank
        pop r1
        dbnz r1, .h
.out:   ret

; The way out of a scene, for next_fx: a fade to black a shade at a time, or white.
fx_out: mov r0, next_fx
        cmp r0, #FX_FLASH
        br nz, .fade
        mov r0, #FX_WHITE
        mov r1, #FLASH_FRAMES
        jmp fx_show
.fade:  mov r0, #1
.f:     push r0
        mov r1, #FADE_FRAMES
        call fx_show
        pop r0
        inc r0
        cmp r0, #4
        br nz, .f
        ret

; The way into the new scene: after a fade, its first tick runs while the screen is still
; black, so it fades in already set up; then back a shade at a time. After a flash, a cut.
fx_in:  mov r0, next_fx
        clr r4
        mov next_fx, r4
        cmp r0, #FX_FADE
        br nz, .cut
        call update
        mov r0, #2
.f:     push r0
        mov r1, #FADE_FRAMES
        call fx_show
        pop r0
        dbnz r0, .f
.cut:   clr r0
        mov scr_fx, r0
        jmp redraw_all

; r4 = pen map r4 seen through the screen effect, scr_fx: 0 leaves it, 1-3 makes every
; shade that much darker (3 is black), FX_WHITE makes everything white.
pal_fx: push r0
        mov r0, scr_fx
        cmp r0, #0
        br z, .out
        cmp r0, #FX_WHITE
        br nz, .dark
        clr r4
        br .out
.dark:  push r1
        push r2
        mov r2, #4              ; four pens, two bits each
.p:     mov r1, r4
        and r1, #3
        add r1, r0
        cmp r1, #4
        br c, .ok
        mov r1, #3
.ok:    and r4, #$FC
        or r4, r1
        rr r4
        rr r4
        dbnz r2, .p
        pop r2
        pop r1
.out:   pop r0
        ret

; Timer1, through the BIOS stub: PS0 = $38, MMU2 saved in this bank's r14.
tick_irq:
        mov r0, ticks
        inc r0
        mov ticks, r0
        jmp $2142               ; the BIOS's restore-MMU2-and-iret tail

; Timer0, through the BIOS stub: one step of the sample. The stub calls it on the running
; register bank (unlike Timer1's, which switches bank and keeps MMU2 in that bank's r14 for
; the `jmp $2142` tail), then restores MMU2 and returns itself: so this keeps every register
; it uses and ends with `ret`.
; It sits below $6000, in bank $20 as tick_irq does: the stub maps its bank at MMU2 only, and
; the text box maps its own bank at MMU3 while it works. Its state and smp_start are in sound.s.
smp_irq:
        push r0
        push r1
        pushw rr2
        mov r0, smp_state
        cmp r0, #SMP_UP
        br nz, .play
        mov r1, smp_level       ; up to the middle, or straight on if a cut-short sample left it higher
        cmp r1, #$80
        br nc, .top
        add r1, #SMP_RAMP
        mov smp_level, r1
        mov SGDA, r1
        jmp .out
.top:   mov r0, #SMP_PLAY
        mov smp_state, r0
        jmp .out
.play:  cmp r0, #SMP_PLAY
        br nz, .down
        movw rr2, smp_ptr
        mov r1, MMU4
        push r1
        mov r1, smp_bank
        mov MMU4, r1
        mov r0, @rr2
        pop r1
        mov MMU4, r1
        mov r1, smp_half
        cmp r1, #0
        br nz, .low
        mov r1, r0              ; the high nibble: hhhh hhhh
        and r1, #$F0
        swap r0
        and r0, #$0F
        or r0, r1
        mov r1, #1
        mov smp_half, r1
        br .write
.low:   and r0, #$0F            ; the low nibble, then on to the next byte
        mov r1, r0
        swap r1
        or r0, r1
        clr r1
        mov smp_half, r1
        addw rr2, #1
        cmpw rr2, #$A000
        br nz, .same
        movw rr2, #$8000        ; the next memory bank
        mov r1, smp_bank
        inc r1
        mov smp_bank, r1
.same:  movw smp_ptr, rr2
        movw rr2, smp_count
        subw rr2, #1
        movw smp_count, rr2
        cmpw rr2, #0
        br nz, .write
        mov r1, #SMP_DOWN
        mov smp_state, r1
.write: mov SGDA, r0
        mov smp_level, r0
        br .out
.down:  cmp r0, #SMP_DOWN
        br nz, .out
        mov r1, smp_level
        sub r1, #SMP_RAMP
        br nc, .level
        clr r1
.level: mov smp_level, r1
        mov SGDA, r1
        cmp r1, #0
        br nz, .out
        mov TM0C, #0            ; done: the channels are the music's again
        clr r0
        mov smp_state, r0
        mov SGC, r0
.out:   popw rr2
        pop r1
        pop r0
        ret                     ; to the stub, which restores MMU2 and returns from the interrupt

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

; ---------------------------------------------------------------- buttons
; A button newly pressed starts the script attached to it (ATTACH), owned by the owner of the
; thread that attached it, unless the text box is open, the player is locked, or the script
; it started last is still running (its thread's T_KEY is the slot + 1).
check_keys:
        mov r0, lock
        or r0, text_open
        cmp r0, #0
        br nz, .out
        push r6
        movw rr12, #keys
        mov r6, #1              ; the slot + 1
.k:     movw rr0, 2(rr12)       ; the script
        cmpw rr0, #0
        br z, .next
        mov r2, pad_new
        and r2, 0(rr12)
        mov r3, pad2_new
        and r3, 1(rr12)
        or r2, r3
        cmp r2, #0
        br z, .next
        movw rr8, #threads      ; its last run still going?
        mov r7, #MAX_THREADS
.t:     mov r4, T_STATE(rr8)
        cmp r4, #TS_FREE
        br z, .tn
        mov r4, T_KEY(rr8)
        cmp r4, r6
        br z, .next
.tn:    addw rr8, #THREAD_SIZE
        dbnz r7, .t
        mov r2, 4(rr12)         ; the owner
        call thread_start
        cmp r4, #0
        br nz, .next            ; no thread free
        mov T_KEY(rr8), r6
.next:  addw rr12, #KEY_SIZE
        inc r6
        cmp r6, #KEY_SLOTS + 1
        br nz, .k
        pop r6
.out:   ret

; ---------------------------------------------------------------- the text bank
; The text box (text.s, with its font) is in a memory bank of its own, run at 6000-7FFF in
; place of bank $21 while it works. The rest of the engine reaches it only through these,
; which must stay below $6000: each maps the text bank at MMU3, calls, and maps back what was
; there. Text code may call only engine routines below $6000 too (vm_pop, vm_push, udiv,
; bg_blit, kept just below, before text_deps_end), and read no tables in bank $21.
; crates/gc-studio/tests/text.rs checks both.
tx_show_text:
        farcall show_text
        ret
tx_show_text_top:
        farcall show_text_top
        ret
tx_show_choice:
        farcall show_choice
        ret
tx_choice_tick:
        farcall choice_tick
        ret
tx_close_text:
        farcall close_text
        ret
tx_put_char:
        farcall put_char
        ret
tx_show_number:
        farcall show_number
        ret
tx_number_tick:
        farcall number_tick
        ret
; Saves and passwords (save.s) are in the text bank too: these opcodes call them there and go
; on with the script here, where vm_next, push_next and text_wait are mapped.
op_save:
        farcall sv_save
        jmp vm_next
op_loadsave:
        farcall sv_loadsave
        jmp push_next
op_hassave:
        farcall sv_hassave
        jmp push_next
op_erase:
        farcall sv_erase
        jmp vm_next
op_pwshow:
        farcall sv_pwshow
        mov r0, #TS_TEXT
        jmp text_wait
op_pwenter:
        farcall sv_pwenter
        mov r0, #TS_PASSWORD
        jmp text_wait
pw_tick:
        farcall sv_pw_tick
        ret
tx_end:

; ---------------------------------------------------------------- what the text bank calls
; These, and everything they call, sit between tx_end and text_deps_end, below $6000, so they
; stay mapped while the text bank is (pal_fx is further up). tests/text.rs checks that every
; call out of text.s lands before text_deps_end.

; Script operands, variables and flags (vm.s's; save.s's too).
; rr0 = the word operand at the PC.
vm_word:
        mov r0, (rr12)+
        mov r1, (rr12)+
        ret

; rr2 = the address of global variable rr0.
var_at: movw rr2, rr0
        sll r3
        rlc r2
        addw rr2, #vars
        ret

; rr2 = the flag's byte, r4 = its bit mask (word operand at the PC).
vm_flag:
        call vm_word
; The same for flag number rr0. Uses rr8.
flag_at:
        mov r4, r1
        and r4, #7
        srl r0                  ; rr0 / 8
        rrc r1
        srl r0
        rrc r1
        srl r0
        rrc r1
        movw rr2, #flags
        addw rr2, rr0
        movw rr8, #bit_masks
        add r9, r4
        adc r8, #0
        mov r4, @rr8
        ret
bit_masks:
        .db $01, $02, $04, $08, $10, $20, $40, $80

; The script stack (vm.s's threads).
; Push rr0 on the thread's stack (dropped if it is full).
vm_push:
        mov r4, T_SP(rr14)
        cmp r4, #STACK_DEPTH
        br nc, .full
        call stack_slot
        movw @rr8, rr0
        inc r4
        mov T_SP(rr14), r4
.full:  ret

; Pop into rr0 (0 if the stack is empty).
vm_pop: mov r4, T_SP(rr14)
        cmp r4, #0
        br z, .empty
        dec r4
        mov T_SP(rr14), r4
        call stack_slot
        movw rr0, @rr8
        ret
.empty: movw rr0, #0
        ret

; rr8 = the address of stack slot r4.
stack_slot:
        movw rr8, rr14
        addw rr8, #T_STACK
        add r9, r4
        adc r8, #0
        add r9, r4
        adc r8, #0
        ret

; Unsigned rr0 / rr2: quotient in rr0, remainder in rr8 (rr2 = 0: rr0 = 0, rr8 = a).
udiv:   movw rr8, #0
        cmpw rr2, #0
        br nz, .go
        movw rr8, rr0
        movw rr0, #0
        ret
.go:    mov r4, #16
.l:     sll r1                  ; shift the dividend's top bit into the remainder
        rlc r0
        rlc r9
        rlc r8
        cmpw rr8, rr2
        br c, .n
        subw rr8, rr2
        inc r1                  ; quotient bit
.n:     dbnz r4, .l
        ret

; Copy the background under screen rectangle r0 (x), r1 (y), r2 (w), r3 (h) to the page in
; bl_page (DMVP), for the camera at cam_x, cam_y. The background is in 256x256 blocks, an
; image bank each (bg_blocks, bg_cols across): a block's column is the world x's high byte,
; and the x in it the low byte, the same down. So the rectangle goes in up to four pieces.
; Uses r0-r4 and r7-r9.
bg_blit:
        mov bl_x, r0
        mov bl_w, r2
        mov bl_y0, r1
        mov bl_h0, r3
.xp:    mov r1, cam_x+1         ; the piece's world x
        mov r0, cam_x
        add r1, bl_x
        adc r0, #0
        mov bl_bx, r0
        mov bl_lx, r1
        mov r2, bl_w            ; its width: what is left, up to the block's edge
        mov r4, r1
        neg r4                  ; 256 - x (0: the whole block)
        cmp r4, #0
        br z, .wok
        cmp r4, r2
        br nc, .wok
        mov r2, r4
.wok:   mov bl_pw, r2
        mov r0, bl_y0
        mov bl_y, r0
        mov r0, bl_h0
        mov bl_h, r0
.yp:    mov r1, cam_y+1         ; the piece's world y
        mov r0, cam_y
        add r1, bl_y
        adc r0, #0
        push r1
        clr r8                  ; its block: bg_blocks[row * bg_cols + column]
        mov r9, r0
        mov r4, bg_cols
        mult rr8, r4
        mov r4, bl_bx
        add r9, r4
        adc r8, #0
        movw rr2, bg_blocks
        addw rr8, rr2
        mov r4, @rr8
        mov DMBR, r4
        pop r1
        mov DMX1, r1            ; DMA x is screen y, DMA y is screen x
        mov r4, bl_lx
        mov DMY1, r4
        mov r2, bl_h            ; its height: what is left, up to the block's edge
        mov r4, r1
        neg r4
        cmp r4, #0
        br z, .hok
        cmp r4, r2
        br nc, .hok
        mov r2, r4
.hok:   mov r3, r2
        dec r2
        mov DMDX, r2
        mov r4, bl_pw
        dec r4
        mov DMDY, r4
        mov r4, bl_y
        mov DMX2, r4
        mov r4, bl_x
        mov DMY2, r4
        mov r4, #PALETTE
        call pal_fx
        mov DMPL, r4
        mov r4, bl_page
        mov DMVP, r4
        push r3
        mov r7, #DMC_OPAQUE
        call dma_go
        pop r3
        mov r0, bl_y            ; the next piece down
        add r0, r3
        mov bl_y, r0
        mov r0, bl_h
        sub r0, r3
        mov bl_h, r0
        cmp r0, #0
        jmp nz, .yp
        mov r2, bl_pw           ; the next piece across
        mov r0, bl_x
        add r0, r2
        mov bl_x, r0
        mov r0, bl_w
        sub r0, r2
        mov bl_w, r0
        cmp r0, #0
        jmp nz, .xp
        ret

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
text_deps_end:

; ---------------------------------------------------------------- scenes
; rr2 -> the scene's far pointer. Its data there: its size (word: the bytes after it, at most
; SCENE_MAX), its width and height in pixels (words, multiples of 8, at least the screen's),
; its background's 256x256 blocks across (byte) then their image banks row by row, collision
; grid (far pointer: width / 8 cells a row), init script (word, 0: none), triggers (count,
; then TRIG_SIZE bytes each), actors (count, then flags, sprite, x and y (words), facing and
; talk script word each), then touch. The data is copied into scene_ram; the grid is read
; where it is, with its bank mapped at MMU4 for each tick's logic. Every script thread ends;
; the player is unlocked; both pages are drawn afresh.
scene_start:
        movw cur_scene, rr2     ; engine.scene
        movw rr0, #actors       ; forget every actor, what it drew, and every thread
        clr r4
.clr:   mov (rr0)+, r4
        cmpw rr0, #threads_end
        br nz, .clr
        movw rr0, #actor_ext    ; and the actors' other fields
.clrx:  mov (rr0)+, r4
        cmpw rr0, #actor_ext_end
        br nz, .clrx
        movw rr0, #keys         ; and the scripts attached to buttons
.clrk:  mov (rr0)+, r4
        cmpw rr0, #keys_end
        br nz, .clrk
        mov lock, r4
        mov text_open, r4
        mov shake_t, r4
        call redraw_all         ; no page shows this scene yet
        mov r0, (rr2)+          ; the far pointer
        mov MMU4, r0
        movw rr2, @rr2
        mov r0, (rr2)+          ; the size
        mov r1, (rr2)+
        movw rr8, #scene_ram
.cp:    cmpw rr0, #0
        br z, .cpd
        mov r4, (rr2)+
        mov (rr8)+, r4
        decw rr0
        br .cp
.cpd:   movw rr2, #scene_ram
        mov r0, (rr2)+          ; width
        mov r1, (rr2)+
        movw scene_w, rr0
        call div8
        mov grid_w, r1
        mov r0, (rr2)+          ; height
        mov r1, (rr2)+
        movw scene_h, rr0
        call div8
        mov grid_h, r1
        mov r0, (rr2)+          ; background blocks across, then their banks
        mov bg_cols, r0
        movw bg_blocks, rr2
        mov r0, @rr2
        mov bg_bank, r0         ; (the first block's: tests watch it for scene changes)
        movw rr0, scene_h       ; rows of blocks: (height + 255) / 256
        addw rr0, #255
        clr r8
        mov r9, r0
        mov r0, bg_cols
        mult rr8, r0
        addw rr2, rr8
        mov r0, (rr2)+          ; the grid's far pointer
        mov grid_bank, r0
        mov r0, (rr2)+
        mov r1, (rr2)+
        movw scene_grid, rr0
        mov r0, (rr2)+
        mov r1, (rr2)+
        movw scene_init, rr0
        movw scene_trigs, rr2
        mov r1, (rr2)+          ; skip the triggers
        clr r0
        mult rr0, #TRIG_SIZE
        addw rr2, rr0
        mov r5, (rr2)+
        movw rr10, #actors
.a:     mov r0, (rr2)+
        mov A_FLAGS(rr10), r0
        mov r0, (rr2)+
        mov A_SPRITE(rr10), r0
        mov r0, (rr2)+
        mov A_XH(rr10), r0
        mov r0, (rr2)+
        mov A_X(rr10), r0
        mov r0, (rr2)+
        mov A_YH(rr10), r0
        mov r0, (rr2)+
        mov A_Y(rr10), r0
        mov r0, (rr2)+
        mov A_DIR(rr10), r0
        mov r0, (rr2)+
        mov A_SCRIPT(rr10), r0
        mov r0, (rr2)+
        mov A_SCRIPT+1(rr10), r0
        pushw rr2
        call restart_anim       ; idle, step 0
        popw rr2
        addw rr10, #ACTOR_SIZE
        dbnz r5, .a
        movw scene_touch, rr2   ; the touch script and regions follow the actors
        movw rr10, #actors      ; the player is in the player's collision group
        mov r0, #GROUP_PLAYER
        mov A_GROUP(rr10), r0
        call trig_mask          ; the triggers the player starts in don't fire
        movw trig_in, rr10
        movw rr0, scene_init
        cmpw rr0, #0
        br z, .done
        mov r2, #SELF
        call thread_start
.done:  ret

; r1 = rr0 / 8, for rr0 below 2048 (a world pixel to a cell). Keeps r2-r15.
div8:   srl r0
        rrc r1
        srl r0
        rrc r1
        srl r0
        rrc r1
        ret

; Start the queued scene with the player (actor 0) at next_x, next_y, facing next_dir or,
; if that is $FF, the way it faced; through the transition in next_fx.
change_scene:
        mov r0, next_fx
        cmp r0, #0
        br z, .go
        call fx_out
.go:    movw rr10, #actors
        mov r0, A_DIR(rr10)
        push r0
        movw rr2, next_scene
        call scene_start
        movw rr10, #actors
        pop r1
        mov r0, next_dir
        cmp r0, #$FF
        br z, .keep
        mov r1, r0
.keep:  mov r0, next_x
        mov A_XH(rr10), r0
        mov r0, next_x+1
        mov A_X(rr10), r0
        mov r0, next_y
        mov A_YH(rr10), r0
        mov r0, next_y+1
        mov A_Y(rr10), r0
        clr r0
        call set_anim
        movw rr0, #0
        movw next_scene, rr0
        call trig_mask
        movw trig_in, rr10
        jmp fx_in

; ---------------------------------------------------------------- logic (one tick)
update: mov r0, grid_bank       ; the collision grid, for the actors' moves
        mov MMU4, r0
        call read_input
        mov r0, shake_t         ; the shake's countdown
        cmp r0, #0
        br z, .calm
        dec r0
        mov shake_t, r0
.calm:  movw rr10, #actors
        mov r5, #MAX_ACTORS
.a:     mov r0, A_FLAGS(rr10)
        bbc r0, #0, .next       ; F_ACTIVE
        clr r1                  ; a signal lasts the tick it is sent in
        mov A_SIG(rr10), r1
        mov r1, A_FLASH(rr10)
        cmp r1, #0
        br z, .move
        dec r1
        mov A_FLASH(rr10), r1
.move:  bbc r0, #4, .own        ; F_MOVING: a script walks it
        call step_move
        br .anim
.own:   bbc r0, #2, .self       ; F_PLAYER
        call move_player
        br .anim
.self:  mov r1, A_MOVE(rr10)    ; a movement type: it moves itself
        cmp r1, #0
        br z, .anim
        call move_actor
        mov r0, A_FLAGS(rr10)   ; a projectile may be gone
        bbc r0, #0, .next
.anim:  call animate
.next:  addw rr10, #ACTOR_SIZE
        dbnz r5, .a
        call check_hits
        call check_triggers
        call check_talk
        call check_tap
        call check_keys
        call sound_tick
        movw rr0, tick_count
        addw rr0, #1
        movw tick_count, rr0
        jmp run_threads

; Walk the actor at rr10 toward A_TX, A_TY (x first) at its speed, or a pixel a tick if it
; has none, animating as it goes.
step_move:
        movw rr0, A_SPEED(rr10)
        mov r4, #1
        cmpw rr0, #0
        br z, .n
        call speed_steps
        cmp r4, #0
        br z, .done
.n:     mov move_steps, r4
.s:     call step_one
        mov r0, A_FLAGS(rr10)
        bbc r0, #4, .done       ; there
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .s
.done:  ret

; r4 = the whole pixels the actor at rr10 moves this tick at A_SPEED (8.8), carrying the
; fraction over in A_ACC.
speed_steps:
        clr r4
        mov r0, A_ACC(rr10)
        mov r1, A_SPEED+1(rr10)
        add r0, r1
        mov r1, A_SPEED(rr10)
        adc r4, r1
        mov A_ACC(rr10), r0
        ret

; One pixel of a scripted walk: across first, then up or down (16-bit positions). A walk
; with F_COLLIDE moves as the player does (try_move) and ends where it is blocked, facing
; the way it tried.
step_one:
        mov r0, A_XH(rr10)
        mov r1, A_X(rr10)
        mov r2, A_TXH(rr10)
        mov r3, A_TX(rr10)
        cmpw rr0, rr2
        br z, .y
        br c, .right
        mov r0, #$FF
        mov r4, #DIR_LEFT
        br .mx
.right: mov r0, #1
        mov r4, #DIR_RIGHT
.mx:    clr r1
        br .go
.y:     mov r0, A_YH(rr10)
        mov r1, A_Y(rr10)
        mov r2, A_TYH(rr10)
        mov r3, A_TY(rr10)
        cmpw rr0, rr2
        br z, .there
        br c, .down
        mov r1, #$FF
        mov r4, #DIR_UP
        br .my
.down:  mov r1, #1
        mov r4, #DIR_DOWN
.my:    clr r0
.go:    push r4
        call step_by
        pop r1                  ; the way it went
        cmp r4, #0
        br nz, .stop
        mov r0, #ANIM_WALK
        jmp auto_anim
.there: mov r1, A_DIR(rr10)
.stop:  mov r0, A_FLAGS(rr10)
        and r0, #~(F_MOVING | F_COLLIDE) & $FF
        mov A_FLAGS(rr10), r0
        mov r0, #ANIM_IDLE
        jmp auto_anim

; Move the actor at rr10 by (r0, r1), each -1, 0 or 1: through try_move if its walk has
; F_COLLIDE (the player counting as solid meanwhile), else straight there. r4 = 0 if it
; moved. Uses r0-r4, r7-r9 and rr12.
step_by:
        mov r4, A_FLAGS(rr10)
        bbs r4, #7, .try        ; F_COLLIDE
        push r1
        mov r4, r0
        mov r0, A_XH(rr10)
        mov r1, A_X(rr10)
        call add_signed
        mov A_XH(rr10), r0
        mov A_X(rr10), r1
        pop r4
        mov r0, A_YH(rr10)
        mov r1, A_Y(rr10)
        call add_signed
        mov A_YH(rr10), r0
        mov A_Y(rr10), r1
        clr r4
        ret
.try:   mov r4, actors          ; the player's flags (actor 0, A_FLAGS = 0)
        push r4
        or r4, #F_SOLID
        mov actors, r4
        call try_move
        pop r0
        mov actors, r0
        ret

; When A (B in a platformer, where A jumps) is pressed and the player isn't locked, start
; the talk script of the actor the player faces (its hitbox overlaps the player's moved 4
; pixels that way), unless that actor's script is already running.
check_talk:
        movw rr10, #actors      ; no player (a point-and-click scene): nobody to talk
        mov r0, A_FLAGS(rr10)
        bbs r0, #0, .on
        ret
.on:    mov r1, lock
        or r1, text_open
        cmp r1, #0
        jmp nz, .no
        bbs r0, #5, .b          ; F_GRAVITY
        bbs r0, #6, .b          ; F_SHMUP
        mov r0, pad_new
        bbc r0, #PAD_A, .no
        br .talk
.b:     mov r0, pad2_new
        bbc r0, #PAD2_B, .no
.talk:  call actor_box          ; the player's hitbox moved 4 pixels the way it faces
        mov r4, A_DIR(rr10)
        mov r1, box_y+1
        mov r0, box_y
        cmp r4, #DIR_DOWN
        br nz, .up
        addw rr0, #4
.up:    cmp r4, #DIR_UP
        br nz, .ys
        subw rr0, #4
.ys:    movw box_y, rr0
        mov r1, box_x+1
        mov r0, box_x
        cmp r4, #DIR_RIGHT
        br nz, .left
        addw rr0, #4
.left:  cmp r4, #DIR_LEFT
        br nz, .xs
        subw rr0, #4
.xs:    movw box_x, rr0
        movw rr12, #actors + ACTOR_SIZE
        mov r7, #MAX_ACTORS - 1
.a:     mov r4, A_FLAGS(rr12)
        bbc r4, #0, .next
        movw rr8, A_SCRIPT(rr12)
        cmpw rr8, #0
        br z, .next
        call box_overlaps
        cmp r4, #0
        br nz, .found
.next:  addw rr12, #ACTOR_SIZE
        dbnz r7, .a
.no:    ret
.found: mov r2, #MAX_ACTORS     ; owner index = MAX_ACTORS - loop counter
        sub r2, r7
        call thread_busy
        cmp r4, #0
        br nz, .no
        movw rr0, A_SCRIPT(rr12)
        jmp thread_start

; A new tap starts the tap script of the touch region it is in or, outside every region,
; the scene's touch script. Not while the text box is open or the player is locked.
check_tap:
        mov r0, pad2_new
        bbc r0, #PAD2_TAP, .no
        mov r0, lock
        or r0, text_open
        cmp r0, #0
        br nz, .no
        movw rr12, scene_touch
        mov r0, (rr12)+         ; the scene's touch script
        mov r1, (rr12)+
        movw rr10, rr0
        mov r7, (rr12)+         ; regions
        cmp r7, #0
        br z, .scene
        mov r2, touch_col
        mov r3, touch_row
.r:     mov r0, 0(rr12)         ; col <= touch_col < col + cols
        mov r4, 2(rr12)
        cmp r2, r0
        br c, .next
        add r0, r4
        cmp r2, r0
        br nc, .next
        mov r1, 1(rr12)         ; row <= touch_row < row + rows
        mov r4, 3(rr12)
        cmp r3, r1
        br c, .next
        add r1, r4
        cmp r3, r1
        br nc, .next
        movw rr0, 4(rr12)       ; the region's tap script
        br .start
.next:  addw rr12, #6
        dbnz r7, .r
.scene: movw rr0, rr10
.start: cmpw rr0, #0
        br z, .no
        mov r2, #SELF
        jmp thread_start
.no:    ret

; The actor at rr10 walks PLAYER_SPEED pixels per tick with the D-pad (a pixel at a time,
; carrying the fraction over to the next tick) and faces the way it is told (left/right
; win over up/down). Not while locked. A platformer's player moves by move_platform; a
; shmup's keeps its facing and fires with A.
move_player:
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .shmup      ; F_GRAVITY
        jmp move_platform
.shmup: bbc r4, #6, .top        ; F_SHMUP
        call fire
.top:   mov r4, lock
        or r4, text_open
        cmp r4, #0
        br nz, .idle
        mov r4, pad
        and r4, #$0F
        br nz, .walk
.idle:  mov r0, #ANIM_IDLE
        mov r1, A_DIR(rr10)
        jmp auto_anim
.walk:  mov r1, A_DIR(rr10)
        mov r0, A_FLAGS(rr10)
        bbs r0, #6, .f4         ; F_SHMUP: it keeps facing the same way
        bbc r4, #PAD_UP, .f1
        mov r1, #DIR_UP
.f1:    bbc r4, #PAD_DOWN, .f2
        mov r1, #DIR_DOWN
.f2:    bbc r4, #PAD_LEFT, .f3
        mov r1, #DIR_LEFT
.f3:    bbc r4, #PAD_RIGHT, .f4
        mov r1, #DIR_RIGHT
.f4:    mov r0, #ANIM_WALK
        call auto_anim
        call player_steps
        cmp r4, #0
        br z, .done
        mov move_steps, r4
.step:  mov r4, pad
        bbc r4, #PAD_RIGHT, .m1
        mov r0, #1
        clr r1
        call try_move
.m1:    mov r4, pad
        bbc r4, #PAD_LEFT, .m2
        mov r0, #$FF
        clr r1
        call try_move
.m2:    mov r4, pad
        bbc r4, #PAD_DOWN, .m3
        clr r0
        mov r1, #1
        call try_move
.m3:    mov r4, pad
        bbc r4, #PAD_UP, .m4
        clr r0
        mov r1, #$FF
        call try_move
.m4:    mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.done:  ret

; A shmup's player fires its shot (SHOT_*) with A, again every SHOT_COOLDOWN ticks while A
; is held; not while locked or while the text box is open. SHOT_SPRITE $FF: no shot.
fire:   mov r4, shot_wait
        cmp r4, #0
        br z, .ready
        dec r4
        mov shot_wait, r4
        cmp r4, #0
        br nz, .no
.ready: mov r4, lock
        or r4, text_open
        cmp r4, #0
        br nz, .no
        mov r4, pad
        bbc r4, #PAD_A, .no
        mov r4, #SHOT_SPRITE
        cmp r4, #$FF
        br z, .no
        mov launch_spr, r4
        mov r4, #SHOT_DIR
        mov launch_dir, r4
        movw rr0, #SHOT_SPEED
        movw launch_spd, rr0
        mov r4, #SHOT_GROUP
        mov launch_grp, r4
        clr r4
        mov launch_life, r4
        call launch
        mov r4, #SHOT_COOLDOWN
        mov shot_wait, r4
.no:    ret

; r4 = the whole pixels the player moves this tick at player_speed (8.8), carrying the
; fraction over in speed_acc.
player_steps:
        movw rr8, player_speed
        clr r4
        mov r0, speed_acc
        add r0, r9
        adc r4, r8
        mov speed_acc, r0
        ret

; Move the actor at rr10 by (r0, r1), each -1 ($FF), 0 or 1, if its hitbox there stays in
; the scene and clear of solid cells and other solid actors (a projectile passes through
; actors). r4 = 0 if it moved, else 1. Uses r0-r4, r7-r9 and rr12.
try_move:
        push r1
        push r0
        call actor_box
        pop r0
        clr r4                  ; box_x += r0 (signed)
        bbc r0, #7, .xp
        mov r4, #$FF
.xp:    mov r3, box_x+1
        mov r2, box_x
        add r3, r0
        adc r2, r4
        mov box_x+1, r3
        mov box_x, r2
        pop r1                  ; box_y += r1
        clr r4
        bbc r1, #7, .yp
        mov r4, #$FF
.yp:    mov r3, box_y+1
        mov r2, box_y
        add r3, r1
        adc r2, r4
        mov box_y+1, r3
        mov box_y, r2
        call box_in_scene
        cmp r4, #0
        br nz, .no
        call box_grid
        cmp r4, #0
        br nz, .no
        mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_PROJECTILE
        br z, .yes
        call actor_hit
        cmp r4, #0
        br nz, .no
.yes:   mov r4, box_x           ; there
        mov A_XH(rr10), r4
        mov r4, box_x+1
        mov A_X(rr10), r4
        mov r4, box_y
        mov A_YH(rr10), r4
        mov r4, box_y+1
        mov A_Y(rr10), r4
        clr r4
        ret
.no:    mov r4, #1
        ret

; r2, r3 = the hitbox size of the actor at rr10. Uses r4, r8, r9.
hitbox: mov r4, A_SPRITE(rr10)
        call sprite_addr
        movw rr8, @rr8          ; a sprite starts with its hitbox width and height
        mov r2, r8
        mov r3, r9
        ret

; rr8 = the sprite record for sprite id r4.
sprite_addr:
        clr r8
        mov r9, r4
        sll r9
        addw rr8, #sprites
        movw rr8, @rr8
        ret

; ---------------------------------------------------------------- the box
; The box (box_x, box_y, box_w, box_h) is a rectangle in the world, in 16-bit pixels, that
; the collision tests below take.

; box = the hitbox of the actor at rr10. Uses r2-r4, r8, r9.
actor_box:
        call hitbox
        mov box_w, r2
        mov box_h, r3
        mov r4, A_XH(rr10)
        mov box_x, r4
        mov r4, A_X(rr10)
        mov box_x+1, r4
        mov r4, A_YH(rr10)
        mov box_y, r4
        mov r4, A_Y(rr10)
        mov box_y+1, r4
        ret

; The box a pixel bigger each way (not past 0): what touches it overlaps this. Uses r0, r1, r4.
box_grow:
        mov r4, box_w
        add r4, #2
        mov box_w, r4
        mov r1, box_x+1
        mov r0, box_x
        cmpw rr0, #0
        br nz, .x
        dec r4
        mov box_w, r4
        br .y
.x:     decw rr0
        movw box_x, rr0
.y:     mov r4, box_h
        add r4, #2
        mov box_h, r4
        mov r1, box_y+1
        mov r0, box_y
        cmpw rr0, #0
        br nz, .y1
        dec r4
        mov box_h, r4
        ret
.y1:    decw rr0
        movw box_y, rr0
        ret

; r4 = 1 unless the box lies inside the scene. Uses r2, r3.
box_in_scene:
        mov r3, scene_w+1       ; box_x <= scene_w - box_w (a negative box_x is huge)
        mov r2, scene_w
        sub r3, box_w
        sbc r2, #0
        sub r3, box_x+1
        sbc r2, box_x
        br c, .out
        mov r3, scene_h+1
        mov r2, scene_h
        sub r3, box_h
        sbc r2, #0
        sub r3, box_y+1
        sbc r2, box_y
        br c, .out
        clr r4
        ret
.out:   mov r4, #1
        ret

; r4 = 1 if the box (inside the scene) touches a solid grid cell (one-way and ladder cells
; are open here). Uses r0-r3, r7-r9 and rr12.
box_grid:
        mov r0, box_x           ; its first and last columns and rows
        mov r1, box_x+1
        call div8
        mov grid_cx0, r1
        mov r0, box_x
        mov r1, box_x+1
        add r1, box_w
        adc r0, #0
        decw rr0
        call div8
        mov grid_cx1, r1
        mov r0, box_y
        mov r1, box_y+1
        add r1, box_h
        adc r0, #0
        decw rr0
        call div8
        mov r7, r1
        mov r0, box_y
        mov r1, box_y+1
        call div8
.row:   mov r2, grid_cx0
.col:   call cell_at
        cmp r0, #CELL_SOLID
        br z, .hit
        cmp r2, grid_cx1
        br z, .rend
        inc r2
        br .col
.rend:  cmp r1, r7
        br z, .clear
        inc r1
        br .row
.hit:   mov r4, #1
        ret
.clear: clr r4
        ret

; r4 = 1 if the box overlaps the hitbox of another active, solid actor than the one at rr10.
; Uses r0-r4, r7-r9 and rr12.
actor_hit:
        movw rr12, #actors
        mov r7, #MAX_ACTORS
.a:     cmpw rr12, rr10
        br z, .next
        mov r4, A_FLAGS(rr12)
        and r4, #F_ACTIVE | F_SOLID
        cmp r4, #F_ACTIVE | F_SOLID
        br nz, .next
        call box_overlaps
        cmp r4, #0
        br nz, .hit
.next:  addw rr12, #ACTOR_SIZE
        dbnz r7, .a
        clr r4
.hit:   ret

; r4 = 1 if the box overlaps the hitbox of the actor at rr12. Uses r0-r3, r8, r9.
box_overlaps:
        mov r4, A_SPRITE(rr12)
        call sprite_addr
        movw rr8, @rr8          ; r8, r9 = its hitbox size
        movw rr2, rr8
        clr r0
        mov rect_w, r0
        mov rect_h, r0
        mov rect_w+1, r2
        mov rect_h+1, r3
        mov r0, A_XH(rr12)
        mov rect_x, r0
        mov r0, A_X(rr12)
        mov rect_x+1, r0
        mov r0, A_YH(rr12)
        mov rect_y, r0
        mov r0, A_Y(rr12)
        mov rect_y+1, r0
; r4 = 1 if the box overlaps rect (x, y, w, h, words): box_x < rect_x + rect_w and
; rect_x < box_x + box_w, and the same down. Uses r0-r3.
box_vs:
        mov r1, rect_x+1
        mov r0, rect_x
        add r1, rect_w+1
        adc r0, rect_w
        mov r3, box_x+1
        mov r2, box_x
        sub r3, r1
        sbc r2, r0
        br nc, .no
        mov r3, box_x+1
        mov r2, box_x
        add r3, box_w
        adc r2, #0
        mov r1, rect_x+1
        mov r0, rect_x
        sub r1, r3
        sbc r0, r2
        br nc, .no
        mov r1, rect_y+1
        mov r0, rect_y
        add r1, rect_h+1
        adc r0, rect_h
        mov r3, box_y+1
        mov r2, box_y
        sub r3, r1
        sbc r2, r0
        br nc, .no
        mov r3, box_y+1
        mov r2, box_y
        add r3, box_h
        adc r2, #0
        mov r1, rect_y+1
        mov r0, rect_y
        sub r1, r3
        sbc r0, r2
        br nc, .no
        mov r4, #1
        ret
.no:    clr r4
        ret

; ---------------------------------------------------------------- platformer
; A platformer's player (F_GRAVITY, at rr10). Left and Right walk at PLAYER_SPEED. A jumps
; from the ground at JUMP_VY (8.8, negative: up); letting go of A while rising halves the
; speed up each tick, so a tap jumps lower. Gravity adds GRAVITY to the speed each tick, up to
; MAX_FALL, and the player moves a pixel at a time, stopped by solid cells and actors, the
; screen's edges, and, falling, by one-way cells and ladder tops it comes down onto (from
; below it passes through them). Up in front of a ladder or Down above or on one climbs it at
; PLAYER_SPEED with no gravity, until the player leaves it, reaches solid ground going down, or
; jumps off with A. While locked the buttons count as up, and gravity still pulls.
move_platform:
        clr r2                  ; the buttons that count
        clr r3
        mov r4, lock
        or r4, text_open
        cmp r4, #0
        br nz, .in
        mov r2, pad
        mov r3, pad_new
.in:    mov plat_pad, r2
        mov plat_new, r3
        mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .off
        bbc r3, #PAD_A, .walk   ; on a ladder: A jumps off it
        clr r4
        mov A_CLIMB(rr10), r4
        br .jump
.off:   and r2, #1 << PAD_UP | 1 << PAD_DOWN
        br z, .ground
        clr r0                  ; Up: a ladder behind the player; Down: or below its feet
        mov r1, plat_pad
        bbc r1, #PAD_DOWN, .lad
        inc r0
.lad:   call ladder_in
        cmp r4, #0
        br z, .ground
        mov A_CLIMB(rr10), r4
        clr r0
        mov A_Y+1(rr10), r0
        mov A_GROUND(rr10), r0
        clr r1
        movw A_VY(rr10), rr0
        br .walk
.ground:
        mov r4, plat_new
        bbc r4, #PAD_A, .walk
        mov r4, A_GROUND(rr10)
        cmp r4, #0
        br z, .walk
.jump:  movw rr0, #JUMP_VY
        movw A_VY(rr10), rr0
        clr r0
        mov A_GROUND(rr10), r0
        mov A_Y+1(rr10), r0

.walk:  mov r4, plat_pad        ; the directions that move it: Left and Right, and on a
        and r4, #$0F            ; ladder Up and Down
        mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br nz, .dirs
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
.dirs:  mov plat_dirs, r4
        cmp r4, #0
        jmp z, .fall
        call player_steps
        cmp r4, #0
        jmp z, .fall
        mov move_steps, r4
.step:  mov r4, plat_dirs
        bbc r4, #PAD_RIGHT, .s1
        mov r0, #1
        clr r1
        call try_move
.s1:    mov r4, plat_dirs
        bbc r4, #PAD_LEFT, .s2
        mov r0, #$FF
        clr r1
        call try_move
.s2:    mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .s4
        mov r4, plat_dirs
        bbc r4, #PAD_UP, .s3
        clr r0
        mov r1, #$FF
        call try_move
.s3:    mov r4, plat_dirs
        bbc r4, #PAD_DOWN, .s4
        mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #1
        call try_move
        mov r0, A_Y(rr10)       ; solid ground below: off the ladder
        cmp r0, plat_y
        br nz, .s4
        clr r0
        mov A_CLIMB(rr10), r0
.s4:    mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
        mov r4, A_CLIMB(rr10)   ; still on the ladder?
        cmp r4, #0
        jmp z, .fall
        mov r0, #1
        call ladder_in
        mov A_CLIMB(rr10), r4

.fall:  call fall

.anim:  mov r1, A_DIR(rr10)     ; facing: Left or Right
        mov r4, plat_pad
        bbc r4, #PAD_RIGHT, .a1
        mov r1, #DIR_RIGHT
.a1:    bbc r4, #PAD_LEFT, .a2
        mov r1, #DIR_LEFT
.a2:    mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br z, .a3
        mov r0, #ANIM_CLIMB     ; climbing faces up (a sprite can draw its back)
        mov r1, #DIR_UP
        jmp auto_anim
.a3:    cmp r1, #DIR_RIGHT
        br nc, .a4
        mov r1, #DIR_RIGHT
.a4:    mov r4, A_GROUND(rr10)
        cmp r4, #0
        br nz, .a5
        mov r0, #ANIM_JUMP
        mov r4, A_VY(rr10)
        bbs r4, #7, .set
        mov r0, #ANIM_FALL
        br .set
.a5:    mov r0, #ANIM_IDLE
        mov r4, plat_pad
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
        br z, .set
        mov r0, #ANIM_WALK
.set:   jmp auto_anim

; Gravity for the actor at rr10 (F_GRAVITY), unless it climbs: its speed down gains GRAVITY
; each tick, up to MAX_FALL (rising without A held in plat_pad, it first halves), and it
; moves a pixel at a time, stopped by solid cells and actors, the screen's edges, and, going
; down, by one-way cells and ladder tops. A_GROUND says whether it stands on something.
fall:   mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .go
        ret
.go:    movw rr0, A_VY(rr10)
        bbc r0, #7, .grav       ; rising without A held: half the speed up
        mov r4, plat_pad
        bbs r4, #PAD_A, .grav
        sra r0
        rrc r1
.grav:  addw rr0, #GRAVITY
        cmpw rr0, #MAX_FALL
        br le, .vy
        movw rr0, #MAX_FALL
.vy:    movw A_VY(rr10), rr0
        mov r2, A_Y(rr10)       ; y (8.8) + speed: the pixels to move
        mov r3, A_Y+1(rr10)
        addw rr2, rr0
        mov A_Y+1(rr10), r3
        sub r2, A_Y(rr10)
        br z, .settle
        bbc r2, #7, .down
        neg r2
        mov move_steps, r2
.up:    mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #$FF
        call try_move
        mov r0, A_Y(rr10)
        cmp r0, plat_y
        br z, .stop             ; its head hit something
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .up
        br .settle
.down:  mov move_steps, r2
.dn:    call land_hit
        cmp r4, #0
        br nz, .stop
        mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #1
        call try_move
        mov r0, A_Y(rr10)
        cmp r0, plat_y
        br z, .stop
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .dn
        br .settle
.stop:  clr r0                  ; stopped: no speed, no fraction
        clr r1
        movw A_VY(rr10), rr0
        mov A_Y+1(rr10), r0
.settle:
        clr r4                  ; on the ground: only when not rising
        mov r0, A_VY(rr10)
        bbs r0, #7, .gset
        call on_ground
        cmp r4, #0
        br z, .gset
        clr r0                  ; standing: gravity starts again from 0 each tick
        clr r1
        movw A_VY(rr10), rr0
        mov A_Y+1(rr10), r0
.gset:  mov A_GROUND(rr10), r4
        ret

; r4 = 1 if the actor at rr10 stands on something: a solid cell or actor or the bottom of the
; scene right below it, or a one-way cell or ladder top it would land on.
on_ground:
        call land_hit
        cmp r4, #0
        br nz, .yes
        call actor_box          ; a pixel lower
        mov r1, box_y+1
        mov r0, box_y
        incw rr0
        movw box_y, rr0
        call box_in_scene
        cmp r4, #0
        br nz, .yes             ; the bottom of the scene
        call box_grid
        cmp r4, #0
        br nz, .yes
        jmp actor_hit
.yes:   mov r4, #1
        ret

; r4 = 1 if the actor at rr10, moving down a pixel, lands on a one-way cell or a ladder's top
; (a ladder cell with no ladder above it): its feet are just above such a cell. Not while it
; climbs. Uses r0-r3, r7-r9 and rr12.
land_hit:
        mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br nz, .no
        call actor_box
        mov r1, box_y+1         ; the pixel row below its feet
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        mov r4, r1
        and r4, #7
        br nz, .no              ; not the top of a cell
        call div8
        cmp r1, grid_h
        br nc, .no
        push r1
        call box_cols           ; r2 .. r7: its cell columns
        pop r1
.col:   call cell_at
        cmp r0, #CELL_ONEWAY
        br z, .yes
        cmp r0, #CELL_LADDER
        br nz, .next
        cmp r1, #0
        br z, .yes
        dec r1                  ; a ladder's top: no ladder above
        call cell_at
        inc r1
        cmp r0, #CELL_LADDER
        br nz, .yes
.next:  cmp r2, r7
        br z, .no
        inc r2
        br .col
.yes:   mov r4, #1
        ret
.no:    clr r4
        ret

; r2, r7 = the first and last cell columns the box covers. Uses r0, r1.
box_cols:
        mov r0, box_x
        mov r1, box_x+1
        add r1, box_w
        adc r0, #0
        decw rr0
        call div8
        mov r7, r1
        mov r0, box_x
        mov r1, box_x+1
        call div8
        mov r2, r1
        ret

; r4 = 1 if a ladder cell lies in the centre column of the actor at rr10, in the cell rows its
; hitbox covers, and with r0 = 1 the row below its feet too (rows past the grid hold none).
; Uses r0-r3, r7-r9 and rr12.
ladder_in:
        push r0
        call actor_box
        pop r4
        mov r1, box_y+1         ; r1 .. r7: the cell rows
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        cmp r4, #0
        br nz, .below
        decw rr0
.below: call div8
        mov r7, r1
        mov r0, box_y
        mov r1, box_y+1
        call div8
        push r1
        mov r1, box_x+1         ; the centre column
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        call div8
        mov r2, r1
        pop r1
.row:   cmp r1, grid_h
        br nc, .no
        call cell_at
        cmp r0, #CELL_LADDER
        br z, .yes
        cmp r1, r7
        br z, .no
        inc r1
        br .row
.yes:   mov r4, #1
        ret
.no:    clr r4
        ret

; r0 = the collision cell at column r2, row r1. Keeps r1-r7; uses rr8 and rr12.
cell_at:
        mov r0, grid_w
        clr r8
        mov r9, r1
        mult rr8, r0
        add r9, r2
        adc r8, #0
        movw rr12, scene_grid
        addw rr8, rr12
        mov r0, @rr8
        ret

; ---------------------------------------------------------------- actors that move themselves
; An actor with a movement type (A_MOVE) moves A_SPEED pixels a tick, a pixel at a time:
; wander walks a random way (or stands) for 32-95 ticks at a time, follow walks towards the
; player until it touches it, patrol walks the way it faces and turns back when it is
; stopped (in a platformer also at a ledge), and a projectile flies the way it faces until it
; hits a wall or the screen's edge or its lifetime runs out, and is removed. In a platformer
; (F_GRAVITY) they walk left and right and fall. Nothing moves while the text box is open.
move_actor:
        mov r4, text_open
        cmp r4, #0
        br z, .go
        ret
.go:    mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_PROJECTILE
        jmp z, move_projectile
        cmp r4, #MOVE_FLY
        jmp nc, move_fly
        cmp r4, #MOVE_WANDER
        br nz, .speed
        call wander_choose
.speed: call speed_steps
        cmp r4, #0
        br z, .fall
        mov move_steps, r4
.step:  call actor_step         ; r4 = 0: it stops for this tick
        cmp r4, #0
        br z, .fall
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.fall:  mov r0, A_FLAGS(rr10)
        bbc r0, #5, .anim       ; F_GRAVITY
        clr r0
        mov plat_pad, r0
        call fall
        mov r4, A_GROUND(rr10)  ; in the air: falling
        cmp r4, #0
        br nz, .anim
        mov r0, #ANIM_FALL
        mov r1, A_DIR(rr10)
        jmp auto_anim
.anim:  mov r0, #ANIM_IDLE
        mov r4, A_MDIR(rr10)
        cmp r4, #$FF
        br z, .set
        mov r0, #ANIM_WALK
.set:   mov r1, A_DIR(rr10)
        jmp auto_anim

; One pixel of the actor's own movement (not a projectile's). r4 = 0 when it stops for this
; tick; A_MDIR = the way it walks, $FF when it stands.
actor_step:
        mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_FOLLOW
        jmp z, follow_step
        cmp r4, #MOVE_PATROL
        jmp z, patrol_step
        mov r1, A_MDIR(rr10)    ; wander: the way it chose
        cmp r1, #$FF
        br z, .stop
        call dir_delta
        call try_move
        cmp r4, #0
        br z, .on
        mov r4, #$FF            ; stopped: it stands until it chooses again
        mov A_MDIR(rr10), r4
.stop:  clr r4
        ret
.on:    mov r4, #1
        ret

; Wander: when its timer runs out, choose a way to walk (or to stand) and how long for.
wander_choose:
        mov r4, A_MTIMER(rr10)
        cmp r4, #0
        br z, .pick
        dec r4
        mov A_MTIMER(rr10), r4
        ret
.pick:  call random             ; rr0
        mov r4, r1
        and r4, #63
        add r4, #32
        mov A_MTIMER(rr10), r4
        mov r1, r0
        and r1, #7
        cmp r1, #4
        br c, .walk
        mov r1, #$FF            ; half the time it stands
        mov A_MDIR(rr10), r1
        ret
.walk:  mov r4, A_FLAGS(rr10)
        bbc r4, #5, .dir        ; F_GRAVITY: right or left only
        or r1, #DIR_RIGHT
.dir:   mov A_MDIR(rr10), r1
        jmp face

; Patrol: a pixel the way it faces; stopped (or at a ledge, standing in a platformer), it
; turns back and stops for this tick.
patrol_step:
        mov r1, A_DIR(rr10)
        push r1
        call dir_delta
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .try        ; F_GRAVITY: not off a ledge
        mov r4, A_GROUND(rr10)
        cmp r4, #0
        br z, .try
        push r0
        push r1
        call ground_ahead
        pop r1
        pop r0
        cmp r4, #0
        br z, .turn
.try:   call try_move
        cmp r4, #0
        br nz, .turn
        pop r1
        mov A_MDIR(rr10), r1
        mov r4, #1
        ret
.turn:  pop r1
        xor r1, #1              ; down/up, right/left
        call face
        mov r4, A_DIR(rr10)
        mov A_MDIR(rr10), r4
        clr r4
        ret

; Follow: a pixel towards the player, across and up or down (across only in a platformer),
; comparing hitbox centres and facing the way it is further. It stands while it touches the
; player, or when there is no player.
follow_step:
        movw rr12, #actors
        mov r4, A_FLAGS(rr12)
        bbc r4, #0, .none
        call actor_box
        call box_grow
        call box_overlaps
        cmp r4, #0
        br z, .go
.none:  jmp .stand
.go:    call actor_box          ; its centre, kept in rect_x, rect_y for the moment
        mov r1, box_x+1
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_x, rr0
        mov r1, box_y+1
        mov r0, box_y
        mov r4, box_h
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_y, rr0
        mov r4, A_SPRITE(rr12)  ; the player's centre, less its: rect_x, rect_y = dx, dy
        call sprite_addr
        movw rr2, @rr8
        srl r2
        srl r3
        mov r0, A_XH(rr12)
        mov r1, A_X(rr12)
        add r1, r2
        adc r0, #0
        movw rr8, rect_x
        subw rr0, rr8
        movw rect_x, rr0
        mov r0, A_YH(rr12)
        mov r1, A_Y(rr12)
        add r1, r3
        adc r0, #0
        movw rr8, rect_y
        subw rr0, rr8
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .dy         ; F_GRAVITY: across only
        movw rr0, #0
.dy:    movw rect_y, rr0
        movw rr0, rect_x        ; r7 = the step across, rr2 = how far
        call step_of
        mov r7, r4
        movw rr0, rect_y        ; r4 = the step down, rr8 = how far
        push r3
        push r2
        call step_of
        movw rr8, rr2
        pop r2
        pop r3
        mov r0, r7
        or r0, r4
        jmp z, .stand           ; there
        push r7
        push r4
        mov r1, #DIR_DOWN       ; facing: across if it is further across
        cmpw rr2, rr8
        br ugt, .side
        bbc r4, #7, .f
        mov r1, #DIR_UP
        br .f
.side:  mov r1, #DIR_RIGHT
        bbc r7, #7, .f
        mov r1, #DIR_LEFT
.f:     call face
        pop r1                  ; the step down
        pop r0                  ; the step across
        push r1
        clr r1
        clr r2                  ; r2 = 1 if any step moved it
        cmp r0, #0
        br z, .down
        call try_move
        mov r2, r4
        xor r2, #1
.down:  pop r1
        cmp r1, #0
        br z, .done
        push r2
        clr r0
        call try_move
        pop r2
        xor r4, #1
        or r2, r4
.done:  cmp r2, #0
        br z, .stand
        mov r4, A_DIR(rr10)
        mov A_MDIR(rr10), r4
        mov r4, #1
        ret
.stand: mov r4, #$FF
        mov A_MDIR(rr10), r4
        clr r4
        ret

; For a signed distance rr0: r4 = the step towards it (1, -1, or 0 for none) and rr2 = how
; far (its size).
step_of:
        clr r4
        movw rr2, rr0
        cmpw rr0, #0
        br z, .out
        mov r4, #1
        bbc r0, #7, .out
        mov r4, #$FF
        movw rr2, #0
        subw rr2, rr0
.out:   ret

; A projectile: its lifetime counts down, then it flies its speed's pixels its way (A_MDIR).
; It is removed when its lifetime ends or anything but an actor stops it.
move_projectile:
        mov r4, A_LIFE(rr10)
        cmp r4, #0
        br z, .fly
        dec r4
        mov A_LIFE(rr10), r4
        cmp r4, #0
        jmp z, remove_actor
.fly:   call speed_steps
        cmp r4, #0
        br z, .done
        mov move_steps, r4
.step:  mov r1, A_MDIR(rr10)
        call dir_delta
        call try_move
        cmp r4, #0
        jmp nz, remove_actor
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.done:  ret

; The actor at rr10 faces r1, walking (unless a script's animation plays).
face:   push r1
        mov r0, #ANIM_WALK
        call auto_anim
        pop r1
        mov A_DIR(rr10), r1
        ret

; r0, r1 = the step across and down (each -1, 0 or 1) for way r1 (DIR_*, diagonals too).
dir_delta:
        clr r8
        mov r9, r1
        sll r9
        addw rr8, #dir_deltas
        mov r0, (rr8)+
        mov r1, @rr8
        ret
dir_deltas:
        .db 0, 1, 0, $FF, 1, 0, $FF, 0  ; down, up, right, left
        .db $FF, 1, 1, 1, $FF, $FF, 1, $FF ; down-left, down-right, up-left, up-right

; Fly and zigzag: its speed's pixels the way it faces, through walls and actors, coming back
; in at the other side past an edge of the screen. A zigzag also sways across its way,
; turning back every A_LIFE pixels.
move_fly:
        call speed_steps
        cmp r4, #0
        br z, .anim
        mov move_steps, r4
.step:  mov r1, A_DIR(rr10)
        call dir_delta
        mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_ZIGZAG
        br nz, .go
        call sway
.go:    call wrap_move
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.anim:  mov r0, #ANIM_WALK
        mov r1, A_DIR(rr10)
        jmp auto_anim

; A zigzag's step (r0, r1) gains a pixel across its way: the positive way, or the negative
; one while A_MDIR bit 0 is set, which flips every A_LIFE pixels.
sway:   mov r4, A_MTIMER(rr10)
        cmp r4, #0
        br nz, .on
        mov r4, A_MDIR(rr10)
        xor r4, #1
        mov A_MDIR(rr10), r4
        mov r4, A_LIFE(rr10)
.on:    dec r4
        mov A_MTIMER(rr10), r4
        mov r4, #1
        mov r7, A_MDIR(rr10)
        bbc r7, #0, .s
        mov r4, #$FF
.s:     cmp r0, #0
        br nz, .across
        mov r0, r4              ; flying up or down: it sways across
        ret
.across:
        mov r1, r4              ; flying across: up and down
        ret

; Move the actor at rr10 by (r0, r1), each -1, 0 or 1, through walls and actors; past an edge
; of the screen it comes back in at the other side.
wrap_move:
        push r1
        push r0
        call actor_box
        pop r0
        mov r3, scene_w+1       ; rr2 = the last x it can have
        mov r2, scene_w
        sub r3, box_w
        sbc r2, #0
        movw rr8, box_x         ; rr8 = x + r0 (signed)
        clr r4
        bbc r0, #7, .xa
        mov r4, #$FF
.xa:    add r9, r0
        adc r8, r4
        cmpw rr8, rr2
        br ugt, .xw
        br .xok
.xw:    movw rr8, #0            ; going right: in at the left
        bbc r0, #7, .xok
        movw rr8, rr2           ; going left: in at the right
.xok:   movw rr2, rr8
        mov A_XH(rr10), r2
        mov A_X(rr10), r3
        pop r1
        mov r3, scene_h+1       ; the same down
        mov r2, scene_h
        sub r3, box_h
        sbc r2, #0
        movw rr8, box_y
        clr r4
        bbc r1, #7, .ya
        mov r4, #$FF
.ya:    add r9, r1
        adc r8, r4
        cmpw rr8, rr2
        br ugt, .yw
        br .yok
.yw:    movw rr8, #0
        bbc r1, #7, .yok
        movw rr8, rr2
.yok:   movw rr2, rr8
        mov A_YH(rr10), r2
        mov A_Y(rr10), r3
        ret

; A projectile in a free actor slot (none free: nothing), its hitbox centred on the actor at
; rr10's, flying launch_dir (DIR_*, the diagonals too; $FF: the actor's facing) at launch_spd,
; in group launch_grp, for launch_life ticks (0: no limit). It faces the way it flies (down for
; the diagonals going down, up for those going up). The slot is cleared but for the rectangles
; it last drew, restored as usual, and no actor counts as touching it already. Keeps rr10,
; rr12, rr14, r5 and r6.
launch:
        pushw rr10
        call actor_box          ; rect_x, rect_y = the launcher's centre
        mov r1, box_x+1
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_x, rr0
        mov r1, box_y+1
        mov r0, box_y
        mov r4, box_h
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_y, rr0
        mov r1, launch_dir
        cmp r1, #$FF
        br nz, .find
        mov r1, A_DIR(rr10)
.find:  movw rr10, #actors + ACTOR_SIZE
        mov r7, #MAX_ACTORS - 1
.f:     mov r4, A_FLAGS(rr10)
        bbc r4, #0, .free
        addw rr10, #ACTOR_SIZE
        dbnz r7, .f
        popw rr10               ; no room
        ret
.free:  clr r4
        movw rr8, rr10
        addw rr8, #A_ANIM
        mov r7, #ACTOR_SIZE - A_ANIM
.c1:    mov (rr8)+, r4
        dbnz r7, .c1
        movw rr8, rr10
        addw rr8, #A_EXT
        mov r7, #ACTOR_SIZE
.c2:    mov (rr8)+, r4
        dbnz r7, .c2
        mov A_MDIR(rr10), r1
        cmp r1, #DIR_DOWN_LEFT
        br c, .face
        srl r1                  ; 4, 5: down (0); 6, 7: up (1)
        sub r1, #2
.face:  mov A_DIR(rr10), r1
        mov r0, launch_spr
        mov A_SPRITE(rr10), r0
        mov r0, #F_ACTIVE | F_VISIBLE
        mov A_FLAGS(rr10), r0
        mov r0, #MOVE_PROJECTILE
        mov A_MOVE(rr10), r0
        movw rr0, launch_spd
        movw A_SPEED(rr10), rr0
        mov r0, launch_grp
        mov A_GROUP(rr10), r0
        mov r0, launch_life
        mov A_LIFE(rr10), r0
        call hitbox             ; its hitbox's centre on the launcher's
        srl r2
        srl r3
        movw rr0, rect_x
        sub r1, r2
        sbc r0, #0
        br nc, .x
        movw rr0, #0
.x:     mov A_XH(rr10), r0
        mov A_X(rr10), r1
        movw rr0, rect_y
        sub r1, r3
        sbc r0, #0
        br nc, .y
        movw rr0, #0
.y:     mov A_YH(rr10), r0
        mov A_Y(rr10), r1
        clr r0
        mov A_X+1(rr10), r0
        mov A_Y+1(rr10), r0
        call restart_anim       ; standing, the way it faces
        call actor_index        ; nothing counts as touching it from before
        movw rr0, #1
        cmp r2, #0
        br z, .mask
.sh:    sll r1
        rlc r0
        dbnz r2, .sh
.mask:  com r0
        com r1
        movw rr8, #actors + A_TOUCH
        mov r7, #MAX_ACTORS
.u:     movw rr2, @rr8
        andw rr2, rr0
        movw @rr8, rr2
        addw rr8, #ACTOR_SIZE
        dbnz r7, .u
        popw rr10
        ret

; r4 = 1 unless the actor at rr10, standing on a cell's top, would step (r0: 1 right, $FF
; left) off it: the cell below its leading edge after the step is open.
ground_ahead:
        push r0
        call actor_box
        pop r4
        mov r1, box_y+1         ; the row below its feet
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        mov r2, r1
        and r2, #7
        br nz, .yes             ; not on a cell's top (on an actor): don't judge
        call div8
        cmp r1, grid_h
        br nc, .yes
        push r1
        mov r1, box_x+1         ; the column its leading edge steps into
        mov r0, box_x
        cmp r4, #1
        br nz, .left
        add r1, box_w           ; its right edge after the step
        adc r0, #0
        br .col
.left:  cmpw rr0, #0
        br z, .edge
        decw rr0
.col:   movw rr2, scene_w       ; past the scene's edge: don't judge
        cmpw rr0, rr2
        br nc, .edge
        call div8
        mov r2, r1
        pop r1
        call cell_at
        clr r4
        cmp r0, #0
        br z, .no
.yes:   mov r4, #1
.no:    ret
.edge:  pop r1
        mov r4, #1
        ret

; ---------------------------------------------------------------- hits
; For each active, visible actor with groups in A_HITBY: the active, visible actors of those
; groups that touch it (overlap it or meet its edge). When some touch it that didn't last
; tick, its hit script (A_HITSCR) starts, owned by it, and each projectile among them is
; removed. Uses r5 and rr14.
check_hits:
        movw rr10, #actors
        mov r5, #MAX_ACTORS
.a:     mov r0, A_HITBY(rr10)
        cmp r0, #0
        jmp z, .next
        mov r0, A_FLAGS(rr10)
        and r0, #F_ACTIVE | F_VISIBLE
        cmp r0, #F_ACTIVE | F_VISIBLE
        br z, .on
        movw rr0, #0            ; gone or hidden: touching starts again
        movw A_TOUCH(rr10), rr0
        jmp .next
.on:    call actor_box
        call box_grow
        movw rr8, #0
        movw hit_now, rr8
        movw rr14, #1           ; the bit of the actor at rr12
        movw rr12, #actors
        mov r7, #MAX_ACTORS
.o:     cmpw rr12, rr10
        br z, .onext
        mov r4, A_FLAGS(rr12)
        and r4, #F_ACTIVE | F_VISIBLE
        cmp r4, #F_ACTIVE | F_VISIBLE
        br nz, .onext
        mov r4, A_HITBY(rr10)
        mov r8, r4
        mov r4, A_GROUP(rr12)
        and r4, r8
        br z, .onext
        call box_overlaps
        cmp r4, #0
        br z, .onext
        movw rr8, hit_now
        orw rr8, rr14
        movw hit_now, rr8
.onext: sll r15
        rlc r14
        addw rr12, #ACTOR_SIZE
        dbnz r7, .o
        movw rr0, hit_now       ; the new ones: touching now, not last tick
        movw rr2, A_TOUCH(rr10)
        movw A_TOUCH(rr10), rr0
        com r2
        com r3
        andw rr0, rr2
        cmpw rr0, #0
        br z, .next
        movw hit_new, rr0
        movw rr0, A_HITSCR(rr10)
        cmpw rr0, #0
        br z, .proj
        call actor_index
        call thread_start
.proj:  movw rr12, #actors      ; remove the projectiles among them
        mov r7, #MAX_ACTORS
.p:     movw rr0, hit_new
        srl r0
        rrc r1
        movw hit_new, rr0
        br nc, .pnext
        mov r4, A_MOVE(rr12)
        cmp r4, #MOVE_PROJECTILE
        br nz, .pnext
        push r7
        pushw rr10
        movw rr10, rr12
        call remove_actor
        popw rr10
        pop r7
.pnext: addw rr12, #ACTOR_SIZE
        dbnz r7, .p
.next:  addw rr10, #ACTOR_SIZE
        dec r5
        jmp nz, .a
        ret

; Remove the actor at rr10 (not the player): it stops being active, and its scripts end.
; What it drew is restored as usual. Uses r2, r4, r7 and rr8.
remove_actor:
        call actor_index
        cmp r2, #0
        br nz, .go
        ret
.go:    clr r4
        mov A_FLAGS(rr10), r4
; End every thread owned by actor r2, closing the text box if one of them has it open and
; unlocking the player if one of them locked it.
end_owned:
        movw rr8, #threads
        mov r7, #MAX_THREADS
.t:     mov r4, T_STATE(rr8)
        cmp r4, #TS_FREE
        br z, .next
        mov r4, T_OWNER(rr8)
        cmp r4, r2
        br nz, .next
        mov r4, T_STATE(rr8)    ; text, a choice, the password screen or a number
        sub r4, #TS_TEXT
        cmp r4, #TS_NUMBER - TS_TEXT + 1
        br nc, .end
        push r2
        push r7
        pushw rr8
        call tx_close_text
        popw rr8
        pop r7
        pop r2
.end:   clr r4
        mov T_STATE(rr8), r4
        mov r4, lock
        dec r4
        cmp r4, r9
        br nz, .next
        clr r4
        mov lock, r4
.next:  addw rr8, #THREAD_SIZE
        dbnz r7, .t
        ret

; ---------------------------------------------------------------- triggers
; Start the enter script of each trigger the player (actor 0) has stepped into since the
; last tick, and the leave script of each it has stepped out of, owned by the scene.
; Uses r5.
check_triggers:
        movw rr10, #actors
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .none       ; F_ACTIVE
        call trig_mask
        movw rr2, trig_in
        movw trig_in, rr10
        xorw rr2, rr10          ; rr2 = the triggers that changed
        movw rr12, scene_trigs
        mov r5, (rr12)+
        cmp r5, #0
        br z, .none
.t:     mov r4, #10             ; leave script
        srl r10                 ; the next trigger's bits, lowest first
        rrc r11
        br nc, .chg
        mov r4, #8              ; enter script
.chg:   srl r2
        rrc r3
        br nc, .next
        pushw rr2
        pushw rr10
        movw rr0, rr12
        add r1, r4
        adc r0, #0
        movw rr0, @rr0
        cmpw rr0, #0
        br z, .skip
        mov r2, #SELF
        call thread_start
.skip:  popw rr10
        popw rr2
.next:  addw rr12, #TRIG_SIZE
        dbnz r5, .t
.none:  ret

; rr10 = one bit per trigger (bit n: trigger n, at most 16) the player's hitbox overlaps.
trig_mask:
        movw rr10, #actors
        call actor_box
        movw rr10, #0
        movw rr8, #1            ; this trigger's bit
        movw rr12, scene_trigs
        mov r7, (rr12)+
        cmp r7, #0
        br z, .none
.t:
        mov r4, 0(rr12)
        mov rect_x, r4
        mov r4, 1(rr12)
        mov rect_x+1, r4
        mov r4, 2(rr12)
        mov rect_x+2, r4
        mov r4, 3(rr12)
        mov rect_x+3, r4
        mov r4, 4(rr12)
        mov rect_x+4, r4
        mov r4, 5(rr12)
        mov rect_x+5, r4
        mov r4, 6(rr12)
        mov rect_x+6, r4
        mov r4, 7(rr12)
        mov rect_x+7, r4
        call box_vs             ; its x, y, w, h (words) against the player's hitbox
        cmp r4, #0
        br z, .next
        orw rr10, rr8
.next:  sll r9
        rlc r8
        addw rr12, #TRIG_SIZE
        dbnz r7, .t
.none:  ret

; ---------------------------------------------------------------- animation
; A sprite is: hitbox w, h, the hitbox's offset from the actor's origin x, y (signed;
; scripts place actors by their origin), animation count, then one animation pointer per
; animation and facing (down, up, right, left). Animation 0 is the one the actor stands
; with and 1 the one it walks with; the compiler numbers the rest. An animation is: flags
; (AF_*), step count, the animation a once animation goes on to ($FF: back to idle), then
; frame index and duration in ticks for each step; with AF_EVENTS, then a byte per step: its
; frame events (0: none, n: frame_events entry n - 1).
AF_MIRROR = 1                   ; drawn mirrored
AF_ONCE = 2                     ; play once, then go on (a script's) or stay (idle/walk)
AF_HOLD = 4                     ; play once and stay on the last step
AF_EVENTS = 8                   ; its steps have frame events
; Frame events (frame_events entries): a list of these, then FE_END.
FE_END = 0
FE_SOUND = 1                    ; effect (word): play it
FE_SIGNAL = 2                   ; signal: wakes scripts waiting for it in AWAITSIG
FE_PALETTE = 3                  ; DMPL, ticks: as APAL

; Set the actor at rr10 to animation r0 facing r1, from its first step if that changes.
set_anim:
        cmp r0, A_ANIM(rr10)
        br nz, .set
        cmp r1, A_DIR(rr10)
        br z, .same
.set:   mov A_ANIM(rr10), r0
        mov A_DIR(rr10), r1
        br restart_anim
.same:  ret
; Start the actor's animation over: its first step, and that step's frame events.
restart_anim:
        clr r4
        mov A_STEP(rr10), r4
        mov A_END(rr10), r4
        call load_step
        jmp step_events

; The idle and walk states (r0) and facing (r1) the engine gives an actor as it moves:
; not while a script's animation plays.
auto_anim:
        mov r4, A_LOCKED(rr10)
        cmp r4, #0
        br z, set_anim
        ret

; Count down the actor's step timer and move to the next step when it runs out. A once or
; hold animation stops at its end (anim_end); others loop.
animate:
        mov r4, A_END(rr10)
        cmp r4, #0
        br nz, .done            ; ended: it stays on its last step
        mov r4, A_TIMER(rr10)
        dec r4
        mov A_TIMER(rr10), r4
        cmp r4, #0
        br nz, .done
        call anim_ptr
        mov r4, A_STEP(rr10)
        inc r4
        cmp r4, 1(rr8)
        br c, .ok
        mov r4, @rr8
        and r4, #AF_ONCE | AF_HOLD
        br nz, anim_end
        clr r4
.ok:    mov A_STEP(rr10), r4
        call load_step
        jmp step_events
.done:  ret

; The once or hold animation (at rr8) of the actor at rr10 has played its last step. It
; stays on that step (A_END) and its animation-end script starts. A once animation a script
; set then goes on to its next animation or, if none, back to idle and walk.
anim_end:
        mov r4, #1
        mov A_END(rr10), r4
        movw rr0, A_ENDSCR(rr10)
        cmpw rr0, #0
        br z, .then
        pushw rr8
        call actor_index
        call thread_start
        popw rr8
.then:  mov r4, @rr8
        bbc r4, #1, .done       ; AF_ONCE
        mov r4, A_LOCKED(rr10)
        cmp r4, #0
        br z, .done             ; the idle or walk state's own: it holds
        mov r0, 2(rr8)
        cmp r0, #$FF
        br nz, .next
        clr r4                  ; back to idle and walk
        mov A_LOCKED(rr10), r4
        clr r0
.next:  mov A_ANIM(rr10), r0
        jmp restart_anim
.done:  ret

; r2 = the index of the actor at rr10.
actor_index:
        pushw rr0
        movw rr0, rr10
        subw rr0, #actors
        srl r1                  ; (rr10 - actors) / 32: r0 (0 or 1) * 8 + r1 / 32
        srl r1
        srl r1
        srl r1
        srl r1
        sll r0
        sll r0
        sll r0
        or r0, r1
        mov r2, r0
        popw rr0
        ret

; Load the frame, duration and mirroring for the actor's current step.
load_step:
        call anim_ptr
        mov r4, @rr8
        and r4, #AF_MIRROR
        mov A_MIRROR(rr10), r4
        mov r4, A_STEP(rr10)
        sll r4
        add r4, #3
        add r9, r4
        adc r8, #0
        mov r4, (rr8)+
        mov A_FRAME(rr10), r4
        mov r4, @rr8
        mov A_TIMER(rr10), r4
        ret

; Do what the frame events of the actor's current step say: play a sound effect, send a
; signal, set a palette effect. Keeps r5, r6 and rr10-rr14.
step_events:
        call anim_ptr
        mov r4, @rr8
        bbc r4, #3, .none       ; AF_EVENTS
        mov r4, 1(rr8)          ; past the steps, to this step's byte
        add r9, r4
        adc r8, #0
        add r9, r4
        adc r8, #0
        mov r4, A_STEP(rr10)
        add r9, r4
        adc r8, #0
        mov r4, 3(rr8)
        cmp r4, #0
        br z, .none
        dec r4
        clr r8
        mov r9, r4
        sll r9
        rlc r8
        addw rr8, #frame_events
        movw rr8, @rr8
.ev:    mov r4, (rr8)+
        cmp r4, #FE_SOUND
        br nz, .sig
        mov r0, (rr8)+
        mov r1, (rr8)+
        pushw rr8
        pushw rr10
        call sfx_play
        popw rr10
        popw rr8
        br .ev
.sig:   cmp r4, #FE_SIGNAL
        br nz, .pal
        mov r4, (rr8)+
        mov A_SIG(rr10), r4
        br .ev
.pal:   cmp r4, #FE_PALETTE
        br nz, .none
        mov r0, (rr8)+
        mov r1, (rr8)+
        call set_palette
        br .ev
.none:  ret

; Draw the actor at rr10 with DMPL r0 from now on (r1 = 0), or with DMPL r0 for the next r1
; ticks (a flash).
set_palette:
        cmp r1, #0
        br nz, .flash
        mov A_PAL(rr10), r0
        mov A_FLASH(rr10), r1   ; and a flash ends
        ret
.flash: mov A_FPAL(rr10), r0
        mov A_FLASH(rr10), r1
        ret

; rr8 = the animation record for the actor's animation and facing (animation 0 if the
; sprite has no animation with that number).
anim_ptr:
        mov r4, A_SPRITE(rr10)
        call sprite_addr
        mov r4, A_ANIM(rr10)
        cmp r4, 4(rr8)
        br c, .ok
        clr r4
.ok:    sll r4
        sll r4
        add r4, A_DIR(rr10)
        clr r7
        sll r4
        rlc r7
        add r4, #5              ; past hitbox w, h, its offset and the animation count
        adc r7, #0
        add r9, r4
        adc r8, r7
        movw rr8, @rr8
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
        call read_touch
        cmp r0, #$FF
        br z, .up
        or r1, #1 << PAD2_TAP   ; touching: a button of its own
.up:    mov r3, pad2
        com r3
        and r3, r1
        mov pad2_new, r3
        mov pad2, r1
        ret

; Scan the 13 columns of the touch grid. Pressed: touch_col, touch_row = the cell (the
; lowest row in the first column found) and r0 = the column; not pressed: r0 = $FF. Each
; column is selected by clearing its bit (2-14) in the P2:P1 input mux, then its rows read
; active low: 0-7 on P0, 8-9 on P1 bits 0-1. Uses rr2, r4, r7; keeps r1.
read_touch:
        movw rr2, #touch_cols
        clr r7                  ; the column
.col:   mov r4, (rr2)+
        mov P1, r4
        mov r4, (rr2)+
        mov P2, r4
        mov r4, P0
        com r4
        cmp r4, #0
        br nz, .row
        mov r4, P1
        com r4
        and r4, #3
        cmp r4, #0
        br z, .next
        mov r0, #8              ; rows 8-9
        br .bit
.row:   clr r0
.bit:   bbs r4, #0, .found
        srl r4
        inc r0
        br .bit
.found: mov touch_row, r0
        mov touch_col, r7
        mov r0, r7
        br .idle
.next:  inc r7
        cmp r7, #13
        br nz, .col
        mov r0, #$FF
.idle:  mov P2, #$FF            ; deselect every column (the mux FFFF), P2 first: a column
        mov P1, #$FF            ; left selected would turn the next pad read into its rows
        ret
touch_cols:                     ; P1, P2 for each column
        .db $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF, $FF, $7F, $FF
        .db $FF, $FE, $FF, $FD, $FF, $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF

; ---------------------------------------------------------------- drawing
; Draw one frame on the back page. The camera follows the player first. If the page was last
; drawn with another camera, its whole background is drawn again (not under the open text
; box) and what the actors drew there is forgotten; else every rectangle an actor covered the
; last time this page was drawn is restored. Then every visible actor on the screen is drawn,
; cut at the screen's edges, and its rectangle remembered. While the text box is open, an
; actor whose old or new rectangle reaches into it is left as it is (its old rectangle kept,
; to be restored once the box has closed).
; While the screen shakes (and the text box is shut), the background is drawn first as it
; is, then again with the camera moved by sh_x, sh_y over the part the world covers, so
; the edge it leaves shows the background still; then the actors, moved too.
render: call camera_follow
        mov r0, shake_t
        cmp r0, #0
        br z, .plain
        mov r0, text_open
        cmp r0, #0
        br z, .shake
.plain: jmp draw_page
.shake: call dest_page
        mov bl_page, r4
        clr r0
        clr r1
        mov r2, #SCREEN_W
        mov r3, #SCREEN_H
        call bg_blit
        movw rr0, cam_x
        push r0
        push r1
        movw rr0, cam_y
        push r0
        push r1
        mov r4, shake_t         ; this tick's way: bit 0 across, bit 1 down
        mov r9, r4
        movw rr0, cam_x
        call shake_by
        mov sh_x, r4
        movw cam_x, rr0
        rr r9
        movw rr0, cam_y
        call shake_by
        mov sh_y, r4
        movw cam_y, rr0
        call redraw_all
        call draw_page
        pop r1
        pop r0
        movw cam_y, rr0
        pop r1
        pop r0
        movw cam_x, rr0
        clr r0
        mov sh_x, r0
        mov sh_y, r0
        jmp redraw_all          ; the next frame without a shake redraws it all

; r4 = shake_s, negated if bit 0 of r9 is clear; rr0 = camera rr0 moved the other way.
shake_by:
        mov r4, shake_s
        bbs r9, #0, .pos
        neg r4
        clr r2
        com r2
        br .sub
.pos:   clr r2
.sub:   mov r3, r4
        subw rr0, rr2
        ret

; Trim screen rectangle r0 (x), r1 (y), r2 (w), r3 (h) to the part the world covers with the
; camera moved by sh_x, sh_y (0, 0 leaves it as it is).
shake_rect:
        mov r4, sh_x
        bbs r4, #7, .xn
        add r0, r4              ; moved right: the left r4 columns are uncovered
        sub r2, r4
        br .y
.xn:    add r2, r4              ; moved left: the right ones
.y:     mov r4, sh_y
        bbs r4, #7, .yn
        add r1, r4              ; moved down: the top r4 rows
        sub r3, r4
        ret
.yn:    add r3, r4
        ret

draw_page:
        call dest_page
        mov bl_page, r4
        movw rr12, #page_cam    ; this page's camera: (x, y) at page_cam + 4 * page
        mov r4, back_page
        sll r4
        sll r4
        add r13, r4
        adc r12, #0
        movw rr0, @rr12
        movw rr2, cam_x
        cmpw rr0, rr2
        br nz, .full
        addw rr12, #2
        movw rr0, @rr12
        movw rr2, cam_y
        cmpw rr0, rr2
        br z, .dirty
        subw rr12, #2
.full:  movw rr0, cam_x         ; the camera moved: everything again
        movw @rr12, rr0
        addw rr12, #2
        movw rr0, cam_y
        movw @rr12, rr0
        movw rr10, #actors
        mov r5, #MAX_ACTORS
.fa:    call rect_ptr
        clr r4
        mov 2(rr12), r4
        addw rr10, #ACTOR_SIZE
        dbnz r5, .fa
        clr r0
        clr r1
        mov r2, #SCREEN_W
        mov r3, #SCREEN_H
        mov r4, text_open
        cmp r4, #0
        br z, .all
        mov r3, #BOX_Y          ; the box stays: below it,
        mov r4, tb_top
        cmp r4, #0
        br nz, .all
        mov r1, #BOX_H          ; or above it
        mov r3, #SCREEN_H - BOX_H
.all:   call shake_rect
        call bg_blit
        jmp .draw

.dirty: movw rr10, #actors
        mov r5, #MAX_ACTORS
.r:     call rect_ptr
        mov r2, 2(rr12)
        cmp r2, #0
        br z, .rnext
        mov r0, 0(rr12)
        mov r1, 1(rr12)
        mov r3, 3(rr12)
        mov r4, r3
        call under_box
        cmp r4, #0
        br nz, .rnext
        clr r4
        mov 2(rr12), r4
        call bg_blit
.rnext: addw rr10, #ACTOR_SIZE
        dbnz r5, .r

.draw:  movw rr10, #actors
        mov r5, #MAX_ACTORS
.d:     mov r0, A_FLAGS(rr10)
        bbc r0, #0, .dnj        ; F_ACTIVE
        bbc r0, #1, .dnj        ; F_VISIBLE
        call frame_ptr
        movw rr14, rr2          ; the frame: bank, sheet x, sheet y, w, h, dx, dy
        mov r0, A_XH(rr10)      ; across: x + dx - the camera's x
        mov r1, A_X(rr10)
        mov r4, 5(rr14)
        call add_signed
        sub r1, cam_x+1
        sbc r0, cam_x
        mov r2, 3(rr14)
        mov r3, #SCREEN_W
        call clip
        cmp r2, #0
        br z, .dnj
        mov dr_x, r0
        mov dr_w, r2
        mov r4, 1(rr14)         ; the first source line: sheet x + the cut, or mirrored (read
        mov r3, A_MIRROR(rr10)  ; backwards from the last line), sheet x + w - 1 - the cut
        cmp r3, #0
        br z, .fwd
        add r4, 3(rr14)
        dec r4
        sub r4, r1
        br .sx
.dnj:   jmp .dnext
.fwd:   add r4, r1
.sx:    mov dr_sx, r4
        mov r0, A_YH(rr10)      ; down
        mov r1, A_Y(rr10)
        mov r4, 6(rr14)
        call add_signed
        sub r1, cam_y+1
        sbc r0, cam_y
        mov r2, 4(rr14)
        mov r3, #SCREEN_H
        call clip
        cmp r2, #0
        br z, .dnj
        mov dr_y, r0
        mov dr_h, r2
        mov r4, 2(rr14)
        add r4, r1
        mov dr_sy, r4
        call rect_ptr
        mov r4, 2(rr12)         ; its old rectangle wasn't restored: leave it
        cmp r4, #0
        br nz, .dnj
        mov r1, dr_y
        mov r4, dr_h
        call under_box
        cmp r4, #0
        br nz, .dnj
        mov r4, dr_x
        mov 0(rr12), r4
        mov r4, dr_y
        mov 1(rr12), r4
        mov r4, dr_w
        mov 2(rr12), r4
        mov r4, dr_h
        mov 3(rr12), r4
        mov r7, #DMC_TRANSPARENT
        mov r4, A_MIRROR(rr10)
        cmp r4, #0
        br z, .plain
        or r7, #DMC_MIRROR
.plain: call actor_pal
        mov r4, 0(rr14)
        mov DMBR, r4
        mov r4, dr_sx
        mov DMY1, r4
        mov r4, dr_sy
        mov DMX1, r4
        mov r4, dr_w
        dec r4
        mov DMDY, r4
        mov r4, dr_h
        dec r4
        mov DMDX, r4
        mov r4, dr_x
        mov DMY2, r4
        mov r4, dr_y
        mov DMX2, r4
        mov DMPL, r8
        mov r4, bl_page
        mov DMVP, r4
        call dma_go
.dnext: addw rr10, #ACTOR_SIZE
        dec r5
        jmp nz, .d
        ret

; rr0 += r4, signed. Uses r3.
add_signed:
        clr r3
        bbc r4, #7, .p
        mov r3, #$FF
.p:     add r1, r4
        adc r0, r3
        ret

; Cut a span at signed screen position rr0, r2 long, to the screen's 0 .. r3 - 1: r0 = where
; it starts on screen, r1 = how much of its start is cut, r2 = how much shows (0: none). Uses
; r4, r8, r9.
clip:   bbc r0, #7, .pos
        movw rr8, #0            ; before the screen's start: cut what is before it
        subw rr8, rr0
        cmp r8, #0
        br nz, .none
        cmp r9, r2
        br nc, .none
        sub r2, r9
        mov r1, r9
        clr r0
        br .end
.pos:   cmp r0, #0
        br nz, .none
        cmp r1, r3
        br nc, .none
        mov r0, r1
        clr r1
.end:   mov r4, r3              ; and what is past its end
        sub r4, r0
        cmp r4, r2
        br nc, .ok
        mov r2, r4
.ok:    ret
.none:  clr r2
        ret

; The camera centres the player's hitbox, kept inside the scene: 0 .. scene_w - SCREEN_W
; across and 0 .. scene_h - SCREEN_H down. It stays put while the text box is open or there
; is no player.
camera_follow:
        mov r0, text_open
        cmp r0, #0
        br nz, .stay
        movw rr10, #actors
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .stay
        call actor_box
        mov r1, box_x+1         ; across: its centre less half the screen
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        movw rr8, #SCREEN_W / 2
        movw rr2, scene_w
        subw rr2, #SCREEN_W
        call cam_clamp
        movw cam_x, rr0
        mov r1, box_y+1         ; down
        mov r0, box_y
        mov r4, box_h
        srl r4
        add r1, r4
        adc r0, #0
        movw rr8, #SCREEN_H / 2
        movw rr2, scene_h
        subw rr2, #SCREEN_H
        call cam_clamp
        movw cam_y, rr0
.stay:  ret

; rr0 = clamp(rr0 - rr8, 0, rr2), unsigned.
cam_clamp:
        cmpw rr0, rr8
        br nc, .sub
        movw rr0, #0
        ret
.sub:   subw rr0, rr8
        cmpw rr0, rr2
        br ugt, .max
        ret
.max:   movw rr0, rr2
        ret

; r8 = the DMPL to draw the actor at rr10 with: a flash's, else its own, else 1:1. Uses r4.
actor_pal:
        mov r4, A_FLASH(rr10)
        cmp r4, #0
        br z, .own
        mov r4, A_FPAL(rr10)
        br .set
.own:   mov r4, A_PAL(rr10)
        cmp r4, #0
        br nz, .set
        mov r4, #PALETTE
.set:   call pal_fx
        mov r8, r4
        ret

; r4 = 1 if the text box is open and screen rows r1 .. r1 + r4 - 1 reach into it.
under_box:
        add r4, r1
        push r0
        mov r0, tb_top
        cmp r0, #0
        br z, .top
        pop r0
        cmp r4, #BOX_Y + 1
        br c, .clear
        br .open
.top:   pop r0
        cmp r1, #BOX_H          ; the box at the top: rows from r1 on
        br nc, .clear
.open:  mov r4, text_open
        ret
.clear: clr r4
        ret

; rr2 = the record of the frame the actor at rr10 shows: image bank, sheet x, sheet y,
; w, h, dx, dy (signed offsets from the hitbox to the frame's top-left), padding.
frame_ptr:
        clr r2
        mov r3, A_FRAME(rr10)
        sll r3
        sll r3
        sll r3
        addw rr2, #frames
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

        .include "vm.s"
        .include "sound.s"
