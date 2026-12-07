; Text box and choices (engine v0 milestone 4). docs/engine.md, "Text".
;
; Assembled on its own at 6000 in a memory bank of its own (the text bank), which the engine
; maps at MMU3 to run it: only through the tx_ routines in engine.s. From here, call only
; engine routines below $6000 and read no tables in bank $21 (they aren't mapped).
;
; The box covers the bottom of the screen (rows BOX_Y-159), or the top (rows 0 to BOX_H - 1)
; for TEXTTOP, on both VRAM pages (tb_top is its first row), drawn by the
; CPU: VRAM is CPU-writable, and both pages must show it whichever is displayed. While it is
; open the engine stops drawing actors and the player can't move. Closing it restores the
; rows from the background; the next frames redraw the actors.
;
; Strings are bytes ending in 0; 10 starts a new line and 1 prints a value popped from the
; thread's stack, in decimal. Up to TEXT_LINES lines of TEXT_COLS characters, more is cut
; off. Characters 32-95 are drawn from `font`, lowercase as uppercase, anything else as `?`.

BOX_Y = 108                     ; first row of the box (a multiple of 4: whole VRAM bytes)
BOX_H = 52                      ; to the bottom of the screen
BOX_BYTES = BOX_H / 4           ; VRAM bytes per column
TEXT_X = 8                      ; first text column
TEXT_Y = 116                    ; first text row (a multiple of 4)
LINE_BYTES = 3                  ; 12 pixels between lines
TEXT_LINES = 3
TEXT_COLS = 31
GLYPH_BYTES = 12                ; 6 columns of 2 bytes (font.rs, glyph_columns)
PAGE_BYTES = $2000              ; VRAM page 1 - page 0
VRAM0 = $A000
TEXT_ORIGIN = VRAM0 + TEXT_X * 40 + TEXT_Y / 4
CHOICE_GRID = $80               ; a choice's count with this bit: two options a line
GRID_COL = 16                   ; the second option's column on a line
GRID_TOUCH_COL = 7              ; touch columns from this one pick the second option

; Put the box at screen row r4 (BOX_Y, or 0 at the top). Uses r4, rr8.
box_at:
        mov tb_top, r4
        add r4, #TEXT_Y - BOX_Y ; the first text row
        srl r4
        srl r4
        movw rr8, #VRAM0 + TEXT_X * 40
        add r9, r4
        adc r8, #0
        movw tb_base, rr8
        ret

; Draw the box at the bottom and the string at rr0 on both pages; text_row ends as the last
; line's index. Called from a script thread (rr14), which values are popped from.
; show_text_here draws it where box_at last put it.
show_text:
        mov r4, #BOX_Y
        call box_at
        br show_text_here
show_text_top:
        clr r4
        call box_at
show_text_here:
        movw text_ptr, rr0
        call draw_box
        movw rr0, text_ptr
        clr r4
        mov text_row, r4
        mov text_nest, r4
.line:  mov r3, text_row        ; rr8 = the line's first character cell
        clr r2
        mult rr2, #LINE_BYTES
        movw rr8, tb_base
        addw rr8, rr2
        clr r4
        mov text_col, r4
.ch:    mov r4, (rr0)+
        cmp r4, #0
        br z, .end
        cmp r4, #1
        br z, .value
        cmp r4, #10
        br nz, .glyph
        mov r4, text_row
        inc r4
        cmp r4, #TEXT_LINES
        br nc, .done            ; past the last line: the rest is cut off
        mov text_row, r4
        br .line
.glyph: mov r2, text_col
        cmp r2, #TEXT_COLS
        br nc, .ch              ; past the end of the line
        inc r2
        mov text_col, r2
        call put_char
        br .ch
.value: movw text_ptr, rr0      ; where to go on afterwards
        pushw rr8
        call format_value
        popw rr8
        mov r4, #1
        mov text_nest, r4
        movw rr0, #text_num
        br .ch
.end:   mov r4, text_nest       ; the end of a value: back to the string
        cmp r4, #0
        br z, .done
        clr r4
        mov text_nest, r4
        movw rr0, text_ptr
        br .ch
.done:  mov r4, #1
        mov text_open, r4
        ret

; Pop a value off the thread's stack and write it at text_num in decimal, ending in 0.
; Uses r0-r4, r7-r11.
format_value:
        call vm_pop
; Write rr0 at text_num in decimal, ending in 0. Uses r0-r4, r7-r11.
format_num:
        movw rr10, #text_num
        bbc r0, #7, .pos
        mov r4, #'-'
        mov (rr10)+, r4
        com r0
        com r1
        addw rr0, #1
.pos:   clr r7                  ; digits, last first, onto the CPU stack
.div:   movw rr2, #10
        call udiv
        mov r4, r9
        add r4, #'0'
        push r4
        inc r7
        cmpw rr0, #0
        br nz, .div
.out:   pop r4
        mov (rr10)+, r4
        dbnz r7, .out
        clr r4
        mov @rr10, r4
        ret

; Draw character r4 at VRAM cell rr8 (page 0, and the same place on page 1); rr8 moves on
; one character. Uses rr2, r4, r7, rr10.
put_char:
        cmp r4, #'a'
        br c, .upper
        cmp r4, #'z' + 1
        br nc, .upper
        sub r4, #32             ; lowercase as uppercase
.upper: cmp r4, #32
        br c, .unknown
        cmp r4, #96
        br c, .known
.unknown:
        mov r4, #'?'
.known: sub r4, #32
        clr r2                  ; rr2 = font + 12 * index
        mov r3, r4
        mult rr2, #GLYPH_BYTES
        addw rr2, #font
        movw rr10, rr8
        push r5
        mov r5, text_inv        ; $FF: inverted (the password keyboard's selected key)
        mov r7, #6
.col:   mov r4, (rr2)+
        xor r4, r5
        mov @rr10, r4
        addw rr10, #PAGE_BYTES
        mov @rr10, r4
        subw rr10, #PAGE_BYTES - 1
        mov r4, (rr2)+
        xor r4, r5
        mov @rr10, r4
        addw rr10, #PAGE_BYTES
        mov @rr10, r4
        subw rr10, #PAGE_BYTES + 1 - 40
        dbnz r7, .col
        pop r5
        addw rr8, #6 * 40
        ret

; Draw the empty box on both pages, column by column from the patterns in `textbox`:
; blank at x 0-1 and 198-199, the side edge at x 2-3 and 196-197, the inside between.
draw_box:
        mov r4, tb_top
        srl r4
        srl r4
        movw rr8, #VRAM0
        add r9, r4
        adc r8, #0
        clr r4
.col:   movw rr2, #textbox
        cmp r4, #2
        br c, .go
        cmp r4, #198
        br nc, .go
        movw rr2, #textbox + BOX_BYTES
        cmp r4, #4
        br c, .go
        cmp r4, #196
        br nc, .go
        movw rr2, #textbox + 2 * BOX_BYTES
.go:    movw rr10, rr8
        mov r7, #BOX_BYTES
.b:     mov r0, (rr2)+
        mov @rr10, r0
        addw rr10, #PAGE_BYTES
        mov @rr10, r0
        subw rr10, #PAGE_BYTES - 1
        dbnz r7, .b
        addw rr8, #40
        inc r4
        cmp r4, #SCREEN_W
        br nz, .col
        ret

; Close the box: restore its rows from the background on both pages.
close_text:
        clr r0
        call restore_box
        mov r0, #1
        call restore_box
        clr r0
        mov text_open, r0
        ret

restore_box:
        mov r4, r0              ; page r0, for the camera (engine.s, bg_blit)
        sll r4
        mov bl_page, r4
        clr r0
        mov r1, tb_top
        mov r2, #SCREEN_W
        mov r3, #BOX_H
        jmp bg_blit

; ---------------------------------------------------------------- choices
; A choice is a string whose first line is the prompt and whose next lines are the options,
; indented by two spaces for the cursor: one a line (CHOICE, 1-2 options), or two a line, the
; second at column GRID_COL (CHOICEG, 3-4). The thread (rr14) keeps the selection in T_ARG,
; the cancel index in T_WAIT ($FF: none) and the option count in T_WAIT+1, with CHOICE_GRID
; for two a line.

; Show the choice at rr0 in the box at the bottom. r2 = the count with CHOICE_GRID, or 0 for
; one option a line (counted from the lines).
show_choice:
        push r2
        call show_text
        pop r2
        cmp r2, #0
        br nz, .set
        mov r2, text_row
.set:   mov T_WAIT+1(rr14), r2
        clr r0
        mov T_ARG(rr14), r0
        jmp cursor_on

; Called each tick while the thread waits on a choice: the D-pad moves the cursor, A picks,
; B picks the cancel index if there is one, and a tap on an option picks it. r4 = 1 when
; picked (the box is closed and the option's index pushed).
choice_tick:
        mov r0, pad_new
        bbc r0, #PAD_A, .nota
        jmp .pick
.nota:  mov r1, pad2_new
        bbs r1, #PAD2_TAP, .tap
        bbc r1, #PAD2_B, .move
        mov r1, T_WAIT(rr14)
        cmp r1, #$FF
        br z, .move
        mov T_ARG(rr14), r1
        jmp .pick
.tap:   call choice_at_touch
        cmp r1, #$FF
        br z, .move
        mov T_ARG(rr14), r1
        jmp .pick
.move:  mov r1, T_ARG(rr14)     ; r1 = the selection, r2 = the count, r3 = a line's step
        mov r2, T_WAIT+1(rr14)
        mov r3, #1
        bbc r2, #7, .up
        mov r3, #2
        and r2, #$7F
.up:    bbc r0, #PAD_UP, .down
        cmp r1, r3
        br c, .none
        push r3
        call cursor_off
        pop r3
        sub r1, r3
        br .set
.down:  bbc r0, #PAD_DOWN, .left
        mov r4, r1
        add r4, r3
        cmp r4, r2
        br nc, .none
        push r4
        call cursor_off
        pop r1
        br .set
.left:  cmp r3, #2              ; across: only two a line
        br nz, .none
        bbc r0, #PAD_LEFT, .right
        bbc r1, #0, .none
        call cursor_off
        dec r1
        br .set
.right: bbc r0, #PAD_RIGHT, .none
        bbs r1, #0, .none
        mov r4, r1
        inc r4
        cmp r4, r2
        br nc, .none
        push r4
        call cursor_off
        pop r1
.set:   mov T_ARG(rr14), r1
        call cursor_on
.none:  clr r4
        ret
.pick:  call close_text
        clr r0
        mov r1, T_ARG(rr14)
        mov last_choice, r1     ; engine.choice
        call vm_push
        mov r4, #1
        ret

; r1 = the option at the touched cell, or $FF. A touch row's middle picks the text line it
; is on (lines are 12 pixels, rows 16), the last option line for rows below it in the box.
; Keeps r0. Uses r2-r4, rr8.
choice_at_touch:
        mov r4, touch_row       ; its middle row on the screen
        swap r4
        add r4, #8
        mov r2, tb_top
        add r2, #BOX_H
        cmp r4, r2
        br c, .inbox
        sub r4, #8              ; the middle is below the box: its top must be in it
        cmp r4, r2
        br nc, .no
        add r4, #8
.inbox: mov r2, tb_top
        add r2, #TEXT_Y - BOX_Y
        cmp r4, r2
        br c, .no
        sub r4, r2
        clr r1                  ; r1 = the line: (row - first text row) / 12
.div:   cmp r4, #12
        br c, .line
        sub r4, #12
        inc r1
        br .div
.line:  cmp r1, #0
        br z, .no               ; the prompt
        mov r2, T_WAIT+1(rr14)
        mov r3, r2
        and r3, #$7F            ; r3 = the count
        dec r1
        bbs r2, #7, .grid
        cmp r1, r3              ; one a line: below the last, the last
        br c, .ok
        mov r1, r3
        dec r1
        ret
.grid:  mov r4, r3              ; two a line: lines (count + 1) / 2
        inc r4
        srl r4
        cmp r1, r4
        br c, .gl
        mov r1, r4
        dec r1
.gl:    sll r1
        mov r4, touch_col
        cmp r4, #GRID_TOUCH_COL
        br c, .gc
        inc r1
.gc:    cmp r1, r3
        br nc, .no
.ok:    ret
.no:    mov r1, #$FF
        ret

cursor_off:
        mov r4, #32
        br cursor_draw
cursor_on:
        mov r4, #'>'
; Draw character r4 by option T_ARG: in column 0 of its line, or for two a line, column 0 or
; GRID_COL. Keeps r0, r1.
cursor_draw:
        mov r3, T_ARG(rr14)
        mov r2, T_WAIT+1(rr14)
        movw rr8, tb_base
        bbc r2, #7, .line
        bbc r3, #0, .left
        addw rr8, #GRID_COL * 6 * 40
.left:  srl r3
.line:  inc r3
        clr r2
        mult rr2, #LINE_BYTES
        addw rr8, rr2
        jmp put_char

; ---------------------------------------------------------------- numbers
; A number entry: the prompt, then "< n >" on the next line. Up and Down change it by 1,
; Right and Left by 10, held they repeat, and it stays between num_min and num_max; A picks
; it. num_val, num_min and num_max are biased (xor $8000): unsigned compares order them.

NUM_REPEAT = 20                 ; ticks a direction is held before it repeats, every 4
NUM_COLS = 10                   ; "< -32768 >"

; Show the prompt at rr0 in the box at the bottom, with the number below it.
show_number:
        call show_text
        call num_clamp
        clr r0
        mov num_hold, r0
        jmp num_draw

; Keep num_val between num_min and num_max. Uses rr0, rr2.
num_clamp:
        movw rr0, num_val
        movw rr2, num_min
        cmpw rr0, rr2
        br nc, .lo
        movw rr0, rr2
.lo:    movw rr2, num_max
        cmpw rr2, rr0
        br nc, .hi
        movw rr0, rr2
.hi:    movw num_val, rr0
        ret

; Draw "< n >" on the line after the prompt, over what was there.
num_draw:
        call num_line
        push r6
        mov r6, #NUM_COLS
.clr:   mov r4, #' '
        call put_char
        dbnz r6, .clr
        pop r6
        call num_line
        mov r4, #'<'
        call put_char
        mov r4, #' '
        call put_char
        movw rr0, num_val
        xor r0, #$80
        pushw rr8
        call format_num
        popw rr8
        movw rr0, #text_num
.d:     mov r4, (rr0)+
        cmp r4, #0
        br z, .end
        call put_char
        br .d
.end:   mov r4, #' '
        call put_char
        mov r4, #'>'
        jmp put_char

; rr8 = the first cell of the line after the prompt. Uses rr2.
num_line:
        mov r3, text_row
        inc r3
        clr r2
        mult rr2, #LINE_BYTES
        movw rr8, tb_base
        addw rr8, rr2
        ret

; Each tick while the thread (rr14) waits in TS_NUMBER. r4 = 1 when A picks the number (the
; box is closed and the number pushed).
number_tick:
        mov r0, pad_new
        bbc r0, #PAD_A, .dir
        call close_text
        movw rr0, num_val
        xor r0, #$80
        call vm_push
        mov r4, #1
        ret
.dir:   and r0, #$0F            ; a direction pressed now acts at once,
        cmp r0, #0
        br z, .held
        clr r1
        mov num_hold, r1
        br .act
.held:  mov r0, pad             ; one held acts after NUM_REPEAT ticks, then every 4
        and r0, #$0F
        mov r1, num_hold
        cmp r0, #0
        br nz, .count
        clr r1
        mov num_hold, r1
        br .none
.count: inc r1
        cmp r1, #NUM_REPEAT + 4
        br c, .keep
        mov r1, #NUM_REPEAT
.keep:  mov num_hold, r1
        cmp r1, #NUM_REPEAT
        br nz, .none
.act:   movw rr2, #1
        bbs r0, #PAD_UP, .add
        bbs r0, #PAD_DOWN, .sub
        movw rr2, #10
        bbs r0, #PAD_RIGHT, .add
        bbs r0, #PAD_LEFT, .sub
        br .none
.sub:   movw rr8, num_val
        subw rr8, rr2
        br nc, .set
        movw rr8, #0            ; below the least number there is
        br .set
.add:   movw rr8, num_val
        addw rr8, rr2
        br nc, .set
        movw rr8, #$FFFF        ; above the most
.set:   movw num_val, rr8
        call num_clamp
        call num_draw
.none:  clr r4
        ret

font:    .incbin "font.bin"     ; ASCII 32-95, GLYPH_BYTES each (font.rs, engine_font)
textbox: .incbin "textbox.bin"  ; column patterns: blank, edge, inside (demo.rs, textbox)

        .include "save.s"       ; saves and passwords (engine.s, op_save to pw_tick)
text_end:                       ; the game's save and password tables follow (gc-studio)
