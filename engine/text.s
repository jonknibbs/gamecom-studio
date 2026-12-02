; Text box and choices (engine v0 milestone 4). docs/engine.md, "Text".
;
; The box covers the bottom of the screen (rows BOX_Y-159) on both VRAM pages, drawn by the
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

; Draw the box and the string at rr0 on both pages; text_row ends as the last line's index.
; Called from a script thread (rr14), which values are popped from.
show_text:
        movw text_ptr, rr0
        call draw_box
        movw rr0, text_ptr
        clr r4
        mov text_row, r4
        mov text_nest, r4
.line:  mov r3, text_row        ; rr8 = the line's first character cell
        clr r2
        mult rr2, #LINE_BYTES
        movw rr8, #TEXT_ORIGIN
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
        movw rr8, #VRAM0 + BOX_Y / 4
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
        mov r4, bg_bank
        mov DMBR, r4
        mov DMX1, #BOX_Y
        mov DMX2, #BOX_Y
        clr DMY1
        clr DMY2
        mov DMDX, #BOX_H - 1
        mov DMDY, #SCREEN_W - 1
        mov DMPL, #PALETTE
        mov r4, r0
        sll r4
        mov DMVP, r4
        mov r7, #DMC_OPAQUE
        jmp dma_go

; ---------------------------------------------------------------- choices
; A choice is a string whose first line is the prompt and whose next lines (1 or 2) are
; the options, indented by two spaces for the cursor. The thread (rr14) keeps the
; selection in T_ARG, the cancel index in T_WAIT ($FF: none) and the option count in
; T_WAIT+1.

show_choice:
        call show_text
        mov r0, text_row
        mov T_WAIT+1(rr14), r0
        clr r0
        mov T_ARG(rr14), r0
        jmp cursor_on

; Called each tick while the thread waits on a choice: Up/Down move the cursor, A picks,
; B picks the cancel index if there is one. r4 = 1 when picked (the box is closed and the
; option's index pushed).
choice_tick:
        mov r0, pad_new
        bbs r0, #PAD_A, .pick
        mov r1, pad2_new
        bbc r1, #PAD2_B, .move
        mov r1, T_WAIT(rr14)
        cmp r1, #$FF
        br z, .move
        mov T_ARG(rr14), r1
        br .pick
.move:  mov r1, T_ARG(rr14)
        bbc r0, #PAD_UP, .down
        cmp r1, #0
        br z, .down
        call cursor_off
        dec r1
        br .set
.down:  bbc r0, #PAD_DOWN, .none
        mov r2, T_WAIT+1(rr14)
        dec r2
        cmp r1, r2
        br nc, .none
        call cursor_off
        inc r1
.set:   mov T_ARG(rr14), r1
        call cursor_on
.none:  clr r4
        ret
.pick:  call close_text
        clr r0
        mov r1, T_ARG(rr14)
        call vm_push
        mov r4, #1
        ret

cursor_off:
        mov r4, #32
        br cursor_draw
cursor_on:
        mov r4, #'>'
; Draw character r4 in column 0 of the selected option's line. Keeps r0, r1.
cursor_draw:
        mov r3, T_ARG(rr14)
        inc r3
        clr r2
        mult rr2, #LINE_BYTES
        movw rr8, #TEXT_ORIGIN
        addw rr8, rr2
        jmp put_char

font:    .incbin "font.bin"     ; ASCII 32-95, GLYPH_BYTES each (font.rs, engine_font)
textbox: .incbin "textbox.bin"  ; column patterns: blank, edge, inside (demo.rs, textbox)
