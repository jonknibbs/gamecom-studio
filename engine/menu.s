; Menus (phase 11): MENU prints its options as printed text (text.s, pt_write) and waits in
; TS_MENU for the D-pad, A, B or a tap. In the text bank, after text.s: engine.s's op_menu
; reads the cursor actor and calls mn_show here; the scheduler calls menu_tick each tick.
; docs/engine.md, Menus.

; MENU's operands after the actor (rr10, the cursor if MN_SPRITE): count, column, column 2,
; row, flags, start, cancel, dx, dy, a string (word) per option. Pops the mask of the options
; shown. The options shown take the slots in order; the cursor starts at the slot of option
; start, or the first. Keeps r5 and r6 (the scheduler's).
mn_show:
        push r5
        push r6
        movw mn_aptr, rr10
        call vm_pop             ; the options shown
        mov mn_mask, r1
        movw rr8, #mn_cnt       ; count, column, column 2, row, flags into mn_cnt...
        mov r7, #5
.ops:   mov r4, (rr12)+
        mov (rr8)+, r4
        dbnz r7, .ops
        mov r4, (rr12)+         ; start: the option, for now
        mov mn_sel, r4
        mov r4, (rr12)+
        mov mn_cancel, r4
        mov r4, (rr12)+
        mov mn_dx, r4
        mov r4, (rr12)+
        mov mn_dy, r4
        clr r4                  ; the ink: light or dark
        mov r0, mn_flags
        bbc r0, #2, .ink        ; MN_LIGHT
        inc r4
.ink:   mov pt_ink, r4
        clr r4
        mov mn_n, r4
        mov mn_i, r4
.opt:   call vm_word            ; rr0 = the option's string, in the script's bank (MMU4)
        mov r4, mn_mask
        srl r4
        mov mn_mask, r4
        br nc, .next            ; not shown
        movw rr8, #mn_opt       ; the slot's option
        mov r4, mn_n
        add r9, r4
        adc r8, #0
        mov r4, mn_i
        mov @rr8, r4
        movw rr8, #pt_buf       ; its text, into pt_buf: r5 = its length
        clr r5
.ch:    mov r4, (rr0)+
        cmp r4, #0
        br z, .end
        mov (rr8)+, r4
        inc r5
        br .ch
.end:   movw rr8, #mn_w
        mov r4, mn_n
        add r9, r4
        adc r8, #0
        mov @rr8, r5
        call slot_at            ; r4 = the slot: r0 = its cursor's column, pt_row its row
        add r0, #2
        call pt_write
        mov r4, mn_n
        inc r4
        mov mn_n, r4
.next:  mov r4, mn_i
        inc r4
        mov mn_i, r4
        cmp r4, mn_cnt
        br c, .opt
        mov r1, mn_sel          ; the starting slot: option start's, or the first
        clr r0
        clr r4
        movw rr8, #mn_opt
.find:  cmp r4, mn_n
        br nc, .found
        mov r2, (rr8)+
        cmp r2, r1
        br nz, .nf
        mov r0, r4
.nf:    inc r4
        br .find
.found: mov mn_sel, r0
        mov r4, #1
        mov r0, mn_flags
        bbc r0, #5, .open       ; MN_PAUSE: menu_open 2 holds the game still
        inc r4
.open:  mov menu_open, r4
        call mn_cursor_on
        pop r6
        pop r5
        ret

; Slot r4: r0 = its cursor's column, and pt_row its row. Uses r1, r4.
slot_at:
        mov r0, mn_col
        mov r1, mn_flags
        bbc r1, #0, .one        ; MN_TWO: two a row, the odd ones in column 2
        bbc r4, #0, .left
        mov r0, mn_col2
.left:  srl r4
.one:   bbc r1, #4, .row        ; MN_STEP2
        sll r4
.row:   add r4, mn_row
        mov pt_row, r4
        ret

; The cursor at slot mn_sel: off empties its cell; on draws '>' there, or puts the cursor
; actor's hitbox at the cell (6 x column + dx, 12 x row + dy, from the camera). Uses r0-r9.
mn_cursor_off:
        clr r4
        br mn_cursor
mn_cursor_on:
        mov r4, mn_n            ; no option shown: no cursor
        cmp r4, #0
        br z, mn_out
        mov r4, #'>'
mn_cursor:
        mov r1, mn_flags
        bbs r1, #3, .sprite     ; MN_SPRITE
        mov pt_buf, r4
        mov r4, mn_sel
        call slot_at
        mov r5, #1
        jmp pt_write
.sprite:
        cmp r4, #0
        br z, mn_out            ; the actor stays where it is until it moves
        mov r4, mn_sel
        call slot_at
        clr r2                  ; across: rr2 = 6 x column + dx + the camera's x
        mov r3, r0
        mult rr2, #6
        mov r1, mn_dx
        call .add
        movw rr0, cam_x
        addw rr2, rr0
        movw rr10, mn_aptr
        mov A_XH(rr10), r2
        mov A_X(rr10), r3
        clr r2                  ; down: 12 x row + dy + the camera's y
        mov r3, pt_row
        mult rr2, #12
        mov r1, mn_dy
        call .add
        movw rr0, cam_y
        addw rr2, rr0
        mov A_YH(rr10), r2
        mov A_Y(rr10), r3
        clr r0
        mov A_X+1(rr10), r0
        mov A_Y+1(rr10), r0
        ret
.add:   clr r0                  ; rr2 += r1, signed
        bbc r1, #7, .pos
        mov r0, #$FF
.pos:   addw rr2, rr0
mn_out: ret

; Each tick while the thread (rr14) waits in TS_MENU: Up and Down move the cursor a row,
; Left and Right across two columns (wrapping round from the last to the first if MN_WRAP),
; A picks, B picks option mn_cancel if there is one, and a tap on an option picks it. r4 = 1
; when picked: the menu's text is cleared, and the option is in last_choice and pushed. No
; option shown picks $FF at once. Keeps r5 and r6.
menu_tick:
        push r5
        push r6
        call .go
        pop r6
        pop r5
        ret
.go:    mov r1, #$FF
        mov r4, mn_n
        cmp r4, #0
        jmp z, .give
        mov r0, pad_new
        bbc r0, #PAD_A, .nota
        jmp .pick
.nota:  mov r1, pad2_new
        bbs r1, #PAD2_TAP, .tap
        bbs r0, #PAD_PAUSE, .cancel ; Pause, as B: so Pause closes a pause menu
        bbc r1, #PAD2_B, .move
.cancel:
        mov r1, mn_cancel
        cmp r1, #$FF
        br z, .move
        jmp .give
.tap:   push r0
        call mn_at_touch
        pop r0
        cmp r4, #$FF
        br z, .move
        mov mn_sel, r4
        jmp .pick
.move:  mov r1, mn_sel          ; r1 = the slot, r2 = the slots, r3 = a row's step
        mov r2, mn_n
        mov r3, #1
        mov r4, mn_flags
        bbc r4, #0, .up         ; MN_TWO
        mov r3, #2
.up:    bbc r0, #PAD_UP, .down
        mov r4, r1
        sub r4, r3
        br nc, .to
        mov r4, mn_flags        ; past the top: to the last in the column, if it wraps
        bbc r4, #1, .none
        mov r4, r2
        dec r4
        cmp r3, #2
        br nz, .to
        mov r7, r4
        xor r7, r1
        bbc r7, #0, .to
        dec r4
        br .to
.down:  bbc r0, #PAD_DOWN, .left
        mov r4, r1
        add r4, r3
        cmp r4, r2
        br c, .to
        mov r4, mn_flags        ; past the bottom: to the first in the column, if it wraps
        bbc r4, #1, .none
        mov r4, r1
        and r4, #1
        cmp r3, #2
        br z, .to
        clr r4
        br .to
.left:  cmp r3, #2
        br nz, .none
        bbc r0, #PAD_LEFT, .right
        bbc r1, #0, .none
        mov r4, r1
        dec r4
        br .to
.right: bbc r0, #PAD_RIGHT, .none
        bbs r1, #0, .none
        mov r4, r1
        inc r4
        cmp r4, r2
        br nc, .none
.to:    cmp r4, r1
        br z, .none
        push r4
        call mn_cursor_off
        pop r4
        mov mn_sel, r4
        call mn_cursor_on
.none:  clr r4
        ret
.pick:  movw rr2, #mn_opt       ; the slot's option
        mov r4, mn_sel
        add r3, r4
        adc r2, #0
        mov r1, @rr2
.give:  push r1
        call mn_close
        pop r1
        mov last_choice, r1     ; engine.choice
        clr r0
        call vm_push
        mov r4, #1
        ret

; Empty the menu's cells (each slot's cursor and text) and let the player go on.
mn_close:
        clr r4
        mov menu_open, r4
        movw rr8, #pt_buf       ; pt_buf: zeros
        mov r7, #PT_COLS
.z:     mov (rr8)+, r4
        dbnz r7, .z
        mov mn_i, r4
.slot:  mov r4, mn_i
        cmp r4, mn_n
        br nc, .out
        movw rr8, #mn_w         ; r5 = the cursor, a space and the text
        add r9, r4
        adc r8, #0
        mov r5, @rr8
        add r5, #2
        call slot_at
        call pt_write
        mov r4, mn_i
        inc r4
        mov mn_i, r4
        br .slot
.out:   ret

; r4 = the slot under the touched cell, or $FF: the option on the screen row (of printed
; text) holding the cell's middle, else its top, else its bottom, if the cell reaches across
; the option's cursor or text. With two columns, the cell's middle picks the column. Uses
; r0-r4 and r7-r9.
mn_at_touch:
        movw rr2, #touch_x      ; r8 = the cell's left x, r9 its top y
        mov r4, touch_col
        add r3, r4
        adc r2, #0
        mov r4, @rr2
        mov r8, r4
        mov r4, touch_row
        swap r4
        mov r9, r4
        mov r7, #8
        call mn_try
        cmp r4, #$FF
        br nz, .out
        clr r7
        call mn_try
        cmp r4, #$FF
        br nz, .out
        mov r7, #15
        jmp mn_try
.out:   ret

; mn_at_touch's slot for screen row y = r9 + r7 (r8: the cell's left x).
mn_try: mov r4, r9              ; r0 = the row of y = top + r7
        add r4, r7
        clr r0
.div:   cmp r4, #12
        br c, .row
        sub r4, #12
        inc r0
        br .div
.row:   sub r0, mn_row          ; its line of slots
        br c, .no
        mov r1, mn_flags
        bbc r1, #4, .one        ; MN_STEP2: lines two rows apart
        bbs r0, #0, .no
        srl r0
.one:   bbc r1, #0, .slot       ; MN_TWO: two slots a line; the second if the middle is at or
        sll r0                  ; past column 2's cursor
        mov r4, r8
        add r4, #7
        mov r1, mn_col2
        mov r3, r1
        sll r1
        add r1, r3
        sll r1
        cmp r4, r1
        br c, .slot
        inc r0
.slot:  cmp r0, mn_n
        br nc, .no
        mov r7, r0              ; r7 = the slot
        mov r4, r0
        call slot_at            ; r0 = its cursor's column
        mov r1, r0              ; r1 = its left x, 6 x column
        mov r3, r1
        sll r1
        add r1, r3
        sll r1
        movw rr2, #mn_w         ; r2 = its right x, 6 x (column + 2 + its length)
        add r3, r7
        adc r2, #0
        mov r2, @rr2
        add r2, r0
        add r2, #2
        mov r3, r2
        sll r2
        add r2, r3
        sll r2
        cmp r8, r2              ; the cell from x r8 to r8 + 15 reaches it
        br nc, .no
        mov r4, r8
        add r4, #15
        cmp r4, r1
        br c, .no
        mov r4, r7
        ret
.no:    mov r4, #$FF
        ret

; The touch cells' left edges: x = (column x 200 + 12) / 13, as the console's 13 columns
; divide the screen's 200 pixels.
touch_x: .db 0, 16, 31, 47, 62, 77, 93, 108, 124, 139, 154, 170, 185
