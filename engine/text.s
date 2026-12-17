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
        push r5
        mov r5, text_inv        ; $FF: inverted (the password keyboard's selected key)
        call put_char_xor
        pop r5
        ret
; The same, inverted when r5 is $FF (0: not): store_check, before the RAM is the engine's.
put_char_xor:
        call glyph_index
        clr r2                  ; rr2 = font + 12 * index
        mov r3, r4
        mult rr2, #GLYPH_BYTES
        addw rr2, #font
        movw rr10, rr8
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

; r4 = the font's index (0-63) for character r4: lowercase as uppercase, anything the font
; doesn't have as '?'.
glyph_index:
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
        ret

; Close the box: restore its rows from the background on both pages, and mark every row of
; printed text on both pages, so what was under the box is drawn again (drawing a character
; over itself changes nothing). Not a full redraw: the next box may open at once, and a full
; redraw with the box open loses an actor that stands half under it.
close_text:
        clr r0
        call restore_box
        mov r0, #1
        call restore_box
        clr r0
        mov text_open, r0
        mov r0, #$FF
        mov pt_rows, r0
        mov pt_rows+1, r0
        mov pt_rows+2, r0
        mov pt_rows+3, r0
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

; ---------------------------------------------------------------- printed text
; PRINT puts a string in pt_cells (ram.s): 13 rows 12 pixels apart (the text box's line
; spacing) of 33 cells 6 pixels wide, each a character with bit 7 for light ink. The engine
; draws it after the actors on every frame, in the rows a restored or drawn rectangle reached
; (pt_mark in engine.s), all of them after a full redraw, and the rows wiped: a transparent blit a character
; from the font sheet the compiler places in an image bank (PT_FONT_BANK, PT_FONT_X,
; PT_FONT_Y: two rows of 32 characters, 6x8 cells, the ink pen 3), so only the glyph's own
; pixels change: the CPU can't read VRAM to mix them in. The pen map makes the ink black
; (dark) or white (light), through the screen effect like everything else.
PALETTE_LIGHT = $24             ; pen 3 drawn as pen 0

; PRINT string, column ($FF: centred), row, ink. Values in the string are popped from the
; thread's stack (rr14), the first first. What doesn't fit the row is cut off; cells past
; its end keep what they had; the row is wiped if a cell changed (wipe_row), to clear the
; letters that were there. Keeps r5 and r6 (the scheduler's).
print_put:
        push r5
        push r6
        call .go
        pop r6
        pop r5
        ret
.go:    call vm_word            ; the string, in the script's bank (MMU4)
        mov r2, (rr12)+
        mov pt_col, r2
        mov r2, (rr12)+
        mov pt_row, r2
        mov r2, (rr12)+
        mov pt_ink, r2
        movw rr8, #pt_buf       ; write it out, with its values, in pt_buf
        clr r5                  ; its length
.ch:    mov r4, (rr0)+
        cmp r4, #0
        br z, .done
        cmp r4, #1
        br z, .value
        call .put
        br .ch
.value: pushw rr0
        pushw rr8
        push r5
        call format_value       ; at text_num
        pop r5
        popw rr8
        movw rr0, #text_num
.v:     mov r4, (rr0)+
        cmp r4, #0
        br z, .vend
        call .put
        br .v
.vend:  popw rr0
        br .ch
.put:   cmp r5, #PT_COLS
        br nc, .full            ; the rest is cut off
        mov (rr8)+, r4
        inc r5
.full:  ret
.done:  mov r0, pt_col          ; centred: (PT_COLS - length) / 2
        cmp r0, #$FF
        br nz, pt_write
        mov r0, #PT_COLS
        sub r0, r5
        srl r0
; Write pt_buf's r5 characters into the cells of row pt_row from column r0, in ink pt_ink
; (a 0 empties its cell), and wipe the row if a cell changed. Uses r0-r9.
pt_write:
        clr r6                  ; a cell changed
        mov r4, #1
        mov pt_used, r4
        mov r4, pt_row          ; the row holds text
        call row_bit
        movw rr8, pt_live
        orw rr8, rr2
        movw pt_live, rr8
        mov r4, pt_row          ; rr8 = its first cell
        clr r8
        mov r9, r4
        mult rr8, #PT_COLS
        addw rr8, #pt_cells
        add r9, r0
        adc r8, #0
        mov r1, pt_ink          ; bit 7: light
        rr r1
        and r1, #$80
        movw rr2, #pt_buf
.copy:  cmp r5, #0
        br z, .out
        cmp r0, #PT_COLS
        br nc, .out             ; past the row's end
        mov r4, (rr2)+
        cmp r4, #0
        br z, .ink
        or r4, r1
.ink:   mov r7, @rr8
        cmp r7, r4
        br z, .same
        mov r6, #1
.same:  mov (rr8)+, r4
        inc r0
        dec r5
        br .copy
.out:   cmp r6, #0              ; a cell changed: wipe the row's old letters
        br z, .kept
        mov r4, pt_row
        call wipe_row
.kept:  ret

; CLEARTXT first, last: empty the rows of printed text from first to last, and wipe the
; ones that held some. Keeps r5.
print_clear:
        mov r0, (rr12)+         ; the first row
        mov r1, (rr12)+         ; the last
.row:   mov r4, r0              ; the row holds no text
        call row_bit
        com r2
        com r3
        movw rr8, pt_live
        andw rr8, rr2
        movw pt_live, rr8
        clr r8                  ; rr8 = its first cell
        mov r9, r0
        mult rr8, #PT_COLS
        addw rr8, #pt_cells
        mov r7, #PT_COLS
        clr r10                 ; what its cells held, or-ed
        clr r4
.c:     mov r2, @rr8
        or r10, r2
        mov (rr8)+, r4
        dbnz r7, .c
        cmp r10, #0
        br z, .empty
        mov r4, r0
        call wipe_row
.empty: inc r0
        cmp r1, r0
        br nc, .row
        movw rr8, pt_live       ; no row holds text: nothing is printed
        cmpw rr8, #0
        br nz, .some
        clr r4
        mov pt_used, r4
.some:  ret

; Wipe row r4 on both pages: its strip of background is restored before the actors are
; drawn (engine.s, pt_restore), and the text in it drawn again. Uses r2-r4.
wipe_row:
        call row_bit
        pushw rr8
        movw rr8, pt_wipe
        orw rr8, rr2
        movw pt_wipe, rr8
        movw rr8, pt_wipe+2
        orw rr8, rr2
        movw pt_wipe+2, rr8
        popw rr8
        ret

; rr2 = row r4's bit in pt_live and pt_rows: 1 << r4. Uses r4.
row_bit:
        movw rr2, #1
        cmp r4, #0
        br z, .out
.s:     sll r3
        rlc r2
        dbnz r4, .s
.out:   ret

; Draw the printed text in the rows marked for the page being drawn (back_page, bl_page)
; and clear the marks; not in rows under the open text box.
print_draw:
        movw rr8, #pt_rows
        mov r0, back_page
        sll r0
        add r9, r0
        adc r8, #0
        movw rr0, @rr8          ; the marked rows that hold text
        movw rr2, #0
        movw @rr8, rr2
        movw rr2, pt_live
        andw rr0, rr2
        cmpw rr0, #0
        jmp z, .out
        movw pt_mask, rr0
        movw rr12, #pt_cells    ; the row's first cell
        clr r6                  ; its first screen row, 12 n
.row:   movw rr0, pt_mask
        bbc r1, #0, .next
        mov r0, text_open       ; under the open box?
        cmp r0, #0
        br z, .draw
        mov r0, tb_top
        add r0, #BOX_H
        cmp r6, r0
        br nc, .draw            ; it starts below the box
        mov r0, r6
        add r0, #8
        cmp r0, tb_top
        br z, .draw
        br nc, .next            ; it ends after the box's top: under it
.draw:  movw rr14, rr12
        mov r5, #PT_COLS
.col:   mov r4, (rr14)+
        cmp r4, #0
        br z, .skip
        call pt_glyph
.skip:  dbnz r5, .col
.next:  movw rr0, pt_mask
        srl r0
        rrc r1
        movw pt_mask, rr0
        addw rr12, #PT_COLS
        add r6, #12
        cmp r6, #PT_ROWS * 12
        br c, .row
.out:   ret

; Blit printed character r4 (bit 7: light ink) into cell PT_COLS - r5 of the row at screen
; row r6. Uses r0-r4, r7.
pt_glyph:
        mov r0, r4
        mov r4, #PALETTE
        bbc r0, #7, .ink
        mov r4, #PALETTE_LIGHT
.ink:   call pal_fx             ; through the screen effect
        mov DMPL, r4
        mov r4, r0
        and r4, #$7F
        call glyph_index
        mov r0, r4              ; the glyph's place on the sheet: 6 * (index % 32) across,
        and r0, #31             ; 8 * (index / 32) down
        mov r1, r0
        sll r1
        add r1, r0
        sll r1
        add r1, #PT_FONT_X
        mov DMY1, r1
        mov r1, #PT_FONT_Y
        bbc r4, #5, .y
        add r1, #8
.y:     mov DMX1, r1
        mov r0, #PT_COLS        ; the cell: 6 * its column across, r6 down
        sub r0, r5
        mov r1, r0
        sll r1
        add r1, r0
        sll r1
        mov DMY2, r1
        mov DMX2, r6
        mov DMDY, #5 - 1        ; 5 wide (the glyph), 8 tall
        mov DMDX, #8 - 1
        mov DMBR, #PT_FONT_BANK
        mov r4, bl_page
        mov DMVP, r4
        mov r7, #DMC_TRANSPARENT
        jmp dma_go

; ---------------------------------------------------------------- the BIOS's store
; Before boot clears the engine's RAM (engine.s, start): is the BIOS's store (STORE, ram.s)
; empty? The console's BIOS leaves it F0 00 00 FF, signed at STORE_SIG, unless something was
; saved there (the phone book's, it seems), and so does the open BIOS. Empty or unsigned
; (no store to keep: the console's BIOS clears it at the next power-on), it returns at once,
; carry clear. Otherwise the engine's RAM holds that
; data, so a screen says playing erases it: A returns carry clear (boot then empties the
; store), B carry set (start returns to the BIOS's menu). Either waits for the button to be
; let go, so the game or the menu doesn't see it pressed. Uses registers and the stack only,
; with interrupts off: the RAM is the store's until A. (The BIOS's warm-boot check: kernel
; 4BE7, the chain's walk 5685; docs/assembly.md, RAM.)
WARN_X = 4                      ; the warning's first column
WARN_Y = 28                     ; and row (a multiple of 4)
store_check:
        movw rr0, #STORE_SIG
        mov r3, #4
.sig:   mov r2, (rr0)+
        cmp r2, #$AA
        br nz, .ok              ; not signed: no store to keep
        dbnz r3, .sig
        movw rr0, #STORE
        mov r2, (rr0)+
        cmp r2, #$F0
        br nz, .ask
        mov r2, (rr0)+
        or r2, (rr0)+           ; F0 00 00: the empty entry
        br nz, .ask
        mov r2, @rr0
        cmp r2, #$FF            ; and the chain ends
        br nz, .ask
.ok:    clrc
        ret
.ask:   bclr LCDC, #6           ; show page 0, cleared
        movw rr0, #VRAM0
        clr r2
.cls:   mov (rr0)+, r2
        cmpw rr0, #VRAM0 + SCREEN_W * 40
        br nz, .cls
        movw rr12, #s_store
        movw rr0, #VRAM0 + WARN_X * 40 + WARN_Y / 4
.line:  mov r4, (rr12)+         ; the lines, each ending in 0; $FF after the last
        cmp r4, #$FF
        br z, .keys
        movw rr8, rr0
.ch:    cmp r4, #0
        br z, .eol
        clr r5
        call put_char_xor
        mov r4, (rr12)+
        br .ch
.eol:   addw rr0, #LINE_BYTES
        br .line
.keys:  call .pad               ; wait for A and B to be let go (A may have launched it)
        br nz, .keys
.wait:  call .pad
        br z, .wait
        mov r3, r0
.let:   call .pad
        br nz, .let
        bbs r3, #7, .ok         ; A: play
        setc                    ; B: back to the BIOS's menu
        ret
; A (bit 7) and B (bit 0) in r0, 1 while held; Z when neither. Uses r1.
.pad:   mov P1, #$FF            ; as read_pad (engine.s)
        mov P2, #$7F
        mov r0, P0
        com r0
        and r0, #$80
        mov r1, P1
        com r1
        and r1, #1
        or r0, r1
        ret
s_store:
        .db "THIS GAME.COM HAS PHONE BOOK OR", 0
        .db "OTHER DATA IN ITS MEMORY.", 0
        .db "THIS GAME NEEDS THAT MEMORY,", 0
        .db "AND PLAYING ERASES IT.", 0
        .db 0
        .db 0
        .db "A  ERASE IT AND PLAY", 0
        .db "B  BACK TO THE MENU", 0
        .db $FF

font:    .incbin "font.bin"     ; ASCII 32-95, GLYPH_BYTES each (font.rs, engine_font)
textbox: .incbin "textbox.bin"  ; column patterns: blank, edge, inside (demo.rs, textbox)

        .include "menu.s"       ; menus (engine.s, op_menu)
text_end:
