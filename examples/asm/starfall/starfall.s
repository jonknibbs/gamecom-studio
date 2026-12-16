; STARFALL: a complete Game.com game in plain SM8521 assembly, without the studio engine.
;
; Catch the falling stars in your basket. Miss three and the game is over; the best score
; is kept in the console's battery RAM. The D-pad or the touch screen moves the basket.
;
; It is the worked example for docs/assembly.md, and uses every part of the machine a game
; needs: the cart header, the BIOS's launch messages, memory banks and the MMU, the Timer1
; interrupt, vblank and double-buffered VRAM, DMA sprites from an image bank, text drawn by
; the CPU, the pad and the touch screen, the sound chip, a BIOS save record, a random number
; generator and BCD arithmetic.
;
; Build and run:
;   gcs asm examples/asm/starfall/starfall.s -o out/starfall.tgc
;   gc-cli run --cart out/starfall.tgc --frames 1200 --screenshot starfall.png
;
; Register use: every routine may change r0-r9 unless its comment says otherwise; r10-r15
; are kept, except where a routine says it moves rr10 or rr12.

; ================================================================= the cart header
        .title "STARFALL"       ; the name on the BIOS menu (9 characters at most)
        .program_id $5346       ; the id of our save record; 0 = no saves
        .chip 256K              ; the smallest cart: 32 banks of 8 KiB

; ================================================================= constants
; --- the screen
SCREEN_W = 200
VRAM0 = $A000                   ; VRAM page 0; page 1 is $2000 higher, at $C000
VRAM_END = $E000
PAGE1 = $2000                   ; VRAM page 1 - page 0
COLUMN = 40                     ; VRAM bytes in a screen column (160 rows, 4 pixels a byte)

; --- the playfield and the HUD (rows 140-159)
PADDLE_Y = 132
PADDLE_W = 24
PADDLE_MAX = SCREEN_W - PADDLE_W
PADDLE_START = (SCREEN_W - PADDLE_W) / 2
PADDLE_SPEED = 2                ; pixels a tick
STAR_W = 8
STAR_MAX_X = SCREEN_W - STAR_W
CATCH_Y = PADDLE_Y - 6          ; a star this low, over the basket, is caught
MISS_Y = PADDLE_Y               ; a star this low is lost
STARS = 3                       ; stars that can fall at once
START_LIVES = 3
FIRST_SPAWN = 30                ; ticks before the first star
RULE = VRAM0 + 140 / 4          ; the byte holding rows 140-143 of column 0
RULE_BITS = %00001100           ; pen 3 in row 142, pen 0 in 140, 141 and 143
HUD_X = 4
HUD_LINE1 = VRAM0 + HUD_X * COLUMN + 144 / 4    ; text rows must start on a multiple of 4
HUD_LINE2 = VRAM0 + HUD_X * COLUMN + 152 / 4
MSG_ROW = VRAM0 + 152 / 4

; --- game states
ST_TITLE = 0
ST_PLAY = 1
ST_OVER = 2

; --- objects in RAM: the basket is object 0, the stars 1-3
O_ON = 0                        ; 1: in play
O_X = 1                         ; screen position of its top-left
O_Y = 2
O_SPR = 3                       ; sprite (SPR_*)
O_RECT0 = 4                     ; x, y, w, h last drawn on VRAM page 0 (w = 0: nothing)
O_RECT1 = 8                     ; the same for page 1
OBJ_SIZE = 12
OBJ_COUNT = 1 + STARS

; --- sprites (the table `sprites`) and the image bank they are drawn from
SPR_STAR = 0
SPR_PADDLE = 1
SHEET_BANK = bank(sheet) / 2    ; DMBR counts 16 KiB image banks: two 8 KiB memory banks
ERASER_LINE = 32                ; sheet lines 32-63 are blank: copied over a sprite, they
                                ; erase it (the playfield is all pen 0)
DMC_OPAQUE = $83                ; DMA from an image bank to VRAM, every pen copied
DMC_TRANSPARENT = $82           ; the same, pen 0 left out
PALETTE = $E4                   ; DMPL: pens 0-3 map to themselves

; --- timing: Timer1 ticks 60 times a second
TICK_SELECT = $81               ; TM1C: Timer1 on, prescaler selection 1
TICK_LIMIT = 81                 ; TM1D: 60.3 Hz in the emulator's clock model
MAX_CATCH_UP = 4                ; logic ticks run per frame at most
IE0_RUN = $00                   ; LCDC (vblank) and DMA requests are polled, not taken
IE1_RUN = $50                   ; Timer1 (our tick) and the clock timer (the BIOS's clock)

; --- input bits in `pad` (U D L R Menu Pause Sound A) and `pad2` (B C Power D, touch)
PAD_LEFT = 2
PAD_RIGHT = 3
PAD_A = 7
PAD2_TAP = 7
TOUCH_COLUMN_W = 15             ; the touch grid is 13 columns of about 15 pixels

; --- sound: a tone is 5 MHz / (32 x (n - 1)) Hz for a time constant n
NOTE_A4 = 356                   ; 440 Hz
NOTE_A5 = 179                   ; 880 Hz
NOTE_A3 = 711                   ; 220 Hz
BEEP_LEVEL = 24                 ; 0-31
BEEP_TICKS = 6
NOISE_RATE = $020
NOISE_LEVEL = 28
NOISE_TICKS = 20

; --- the BIOS
SVC_GATE = $20F1                ; system calls: pushw rr6; mov r7, #service; jmp SVC_GATE
SVC_SAVE = $4C                  ; find or make the save record for the id in rr0
IRQ_TAIL = $2142                ; how a Timer1 handler returns (restores MMU2, iret)
TIMER1_VECTOR = $0102           ; the RAM vector the BIOS's Timer1 stub calls through
TIMER1_BANK = $A6               ; and the memory bank it maps at MMU2 first
RECORDS = $FC60                 ; the BIOS's 10 save records, 64 bytes each
RECORD_COUNT = 10
RECORD_SIZE = 64
RECORD_DATA = 3                 ; the id (2 bytes) and a BIOS byte, then 61 data bytes
SAVE_MAGIC = 'S'                ; data[0]; then the best score (BCD word), then a checksum
SEED = $ACE1

; ================================================================= RAM
; Extended RAM, F400-F7FF, is the game's: E000-F3FF is the BIOS's store and its signature,
; F800- the BIOS's too (docs/assembly.md, RAM). Labels here only name addresses: nothing is
; emitted, and RAM starts with whatever was in it.
        .org $F400
ram_start:
state:       .ds 1              ; ST_*
ticks:       .ds 1              ; counted by the Timer1 handler
done_ticks:  .ds 1              ; ticks the main loop has run the logic for
due:         .ds 1              ; ticks left to run this frame
back_page:   .ds 1              ; the VRAM page being drawn (0 or 1); the other is shown
pad:         .ds 1              ; buttons held (1 = pressed)
pad2:        .ds 1
pad_new:     .ds 1              ; pressed since the last tick
pad2_new:    .ds 1
touch_col:   .ds 1              ; the last cell of the touch grid touched
touch_row:   .ds 1
rng:         .ds 2              ; random number state
score:       .ds 2              ; BCD, 0000-9999
best:        .ds 2              ; BCD
lives:       .ds 1
speed:       .ds 1              ; pixels a star falls each tick
spawn_timer: .ds 1              ; ticks until the next star
hud_dirty:   .ds 1              ; 1: redraw the score line after this tick
beep_timer:  .ds 1              ; ticks left on channel 0's tone
noise_timer: .ds 1              ; ticks left on channel 2's noise
objects:     .ds OBJ_SIZE * OBJ_COUNT
ram_end:
        .if ram_end > $F800
        .error "out of the game's RAM (F400-F7FF)"
        .endif

; ================================================================= bank $20: code
; The BIOS maps the header's bank (always $20 here) at MMU2, 4000-5FFF, and calls 4020 —
; the first byte after the 32-byte header — with a message in r2.
        .bank $20
        .org $4020
entry:  cmp r2, #0              ; 0: run. 3 (init) comes at power-on and again at launch:
        br z, start             ; return from it, and from anything else, or the BIOS hangs
        ret

start:  di
        mov MMU3, #bank(font)   ; our data bank at 6000-7FFF, for as long as we run
        movw rr0, #tick_irq     ; take over Timer1: the vector, then the handler's bank
        movw TIMER1_VECTOR, rr0
        mov TIMER1_BANK, #bank(tick_irq)
        mov TM1D, #TICK_LIMIT   ; the limit first: writing TM1C restarts the count
        mov TM1C, #TICK_SELECT
        mov IE0, #IE0_RUN
        mov IE1, #IE1_RUN
        movw rr0, #ram_start    ; clear our RAM
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #ram_end
        br nz, .clr
        movw rr0, #SEED
        movw rng, rr0
        call clear_screen
        call sound_init
        call load_best
        bclr LCDC, #6           ; show page 0 and draw on page 1 first
        mov r0, #1
        mov back_page, r0
        movw rr10, #objects     ; the basket, waiting on the title screen
        mov r0, #1
        mov O_ON(rr10), r0
        mov r0, #PADDLE_START
        mov O_X(rr10), r0
        mov r0, #PADDLE_Y
        mov O_Y(rr10), r0
        mov r0, #SPR_PADDLE
        mov O_SPR(rr10), r0
        mov r0, #START_LIVES
        mov lives, r0
        call draw_hud
        movw rr10, #s_title
        call show_msg
        ei

; ----------------------------------------------------------------- the main loop
; Run the logic once for every tick since the last frame (at most MAX_CATCH_UP, so a slow
; frame doesn't change the game's speed), draw the back page, wait for vblank, flip.
main:   mov r0, ticks
        mov r1, done_ticks
        mov r2, r0
        sub r2, r1              ; ticks due (8-bit, so it wraps correctly)
        br z, main
        cmp r2, #MAX_CATCH_UP + 1
        br c, .run
        mov r2, #MAX_CATCH_UP   ; too far behind: drop the rest
        mov r1, r0
        sub r1, r2
.run:   add r1, r2
        mov done_ticks, r1
        mov due, r2
.tick:  call update
        mov r0, due
        dec r0
        mov due, r0
        br nz, .tick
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

; Timer1, through the BIOS's stub, which has switched to register bank $38 (so r0 here is
; not the main loop's r0) and saved MMU2. It must sit in 4000-5FFF: the stub maps only
; MMU2. It replaces the BIOS's own tick, so the BIOS's auto power-off stops too.
tick_irq:
        mov r0, ticks
        inc r0
        mov ticks, r0
        jmp IRQ_TAIL

; Wait for the LCD's vblank request (IR0 bit 0), or 2 ticks if it never comes.
wait_vblank:
        mov r1, ticks
        add r1, #2
        bclr IR0, #0
.w:     bbs IR0, #0, .done
        mov r0, ticks
        cmp r0, r1
        br nz, .w
.done:  ret

; ----------------------------------------------------------------- one tick of logic
update: call read_input
        call sound_tick
        mov r0, state
        cmp r0, #ST_PLAY
        br z, play_tick
        mov r0, pad_new         ; title or game over: A or a tap starts a game
        bbs r0, #PAD_A, .go
        mov r0, pad2_new
        bbs r0, #PAD2_TAP, .go
        ret
.go:    jmp new_game

play_tick:
        call move_paddle
        call update_stars
        mov r0, lives
        cmp r0, #0
        br nz, .hud
        call game_over
.hud:   mov r0, hud_dirty
        cmp r0, #0
        br z, .done
        clr r0
        mov hud_dirty, r0
        call draw_hud
.done:  ret

new_game:
        movw rr0, rng           ; stir the tick count into the random numbers, so each
        mov r2, ticks           ; game is different: it depends on when A was pressed
        xor r1, r2
        cmpw rr0, #0            ; an LFSR stuck at 0 stays at 0
        br nz, .seeded
        movw rr0, #SEED
.seeded:
        movw rng, rr0
        movw rr0, #0
        movw score, rr0
        mov r0, #START_LIVES
        mov lives, r0
        mov r0, #1
        mov speed, r0
        mov r0, #FIRST_SPAWN
        mov spawn_timer, r0
        call stars_off
        mov r0, #ST_PLAY
        mov state, r0
        call draw_hud
        movw rr10, #s_play
        call show_msg
        movw rr0, #NOTE_A4
        jmp tone

game_over:
        mov r0, #ST_OVER
        mov state, r0
        call stars_off
        movw rr0, #NOTE_A3
        call tone
        movw rr0, score
        movw rr2, best
        cmpw rr0, rr2
        br ule, .plain          ; not a new best
        movw best, rr0
        call save_best
        call draw_hud
        movw rr10, #s_new_best
        jmp show_msg
.plain: movw rr10, #s_over
        jmp show_msg

; Take every star out of play. Uses r2, r3, rr8.
stars_off:
        movw rr8, #objects + OBJ_SIZE
        mov r3, #STARS
        clr r2
.s:     mov O_ON(rr8), r2
        addw rr8, #OBJ_SIZE
        dbnz r3, .s
        ret

; The D-pad moves the basket; touching the screen sends it toward the touched column.
move_paddle:
        movw rr10, #objects
        mov r0, O_X(rr10)
        mov r1, pad
        bbc r1, #PAD_LEFT, .right
        sub r0, #PADDLE_SPEED
        br nc, .right
        clr r0                  ; it went below 0
.right: bbc r1, #PAD_RIGHT, .touch
        add r0, #PADDLE_SPEED
        cmp r0, #PADDLE_MAX + 1
        br c, .touch
        mov r0, #PADDLE_MAX
.touch: mov r1, pad2
        bbc r1, #PAD2_TAP, .store
        clr r2                  ; r3 = the x that centres the basket on the column
        mov r3, touch_col
        mult rr2, #TOUCH_COLUMN_W
        sub r3, #PADDLE_W / 2 - TOUCH_COLUMN_W / 2
        br nc, .max
        clr r3
.max:   cmp r3, #PADDLE_MAX + 1
        br c, .seek
        mov r3, #PADDLE_MAX
.seek:  mov r2, r3              ; r2 = target - x
        sub r2, r0
        br z, .store
        br c, .left
        cmp r2, #PADDLE_SPEED + 1
        br c, .snap
        add r0, #PADDLE_SPEED
        br .store
.left:  neg r2                  ; x - target
        cmp r2, #PADDLE_SPEED + 1
        br c, .snap
        sub r0, #PADDLE_SPEED
        br .store
.snap:  mov r0, r3
.store: mov O_X(rr10), r0
        ret

; Start a star when it is time, drop every star, and catch or lose the low ones.
update_stars:
        call spawn
        movw rr10, #objects + OBJ_SIZE
        mov r5, #STARS
.s:     mov r0, O_ON(rr10)
        cmp r0, #0
        br z, .next
        mov r1, O_Y(rr10)
        mov r2, speed
        add r1, r2
        mov O_Y(rr10), r1
        cmp r1, #CATCH_Y
        br c, .next             ; still above the basket
        mov r2, objects + O_X   ; the basket's x
        mov r0, O_X(rr10)
        add r0, #STAR_W         ; the star's right edge
        cmp r2, r0
        br nc, .low             ; the basket is right of the star
        add r2, #PADDLE_W
        mov r0, O_X(rr10)
        cmp r0, r2
        br nc, .low             ; the basket is left of it
        call caught
        br .off
.low:   cmp r1, #MISS_Y
        br c, .next
        call missed
.off:   clr r0
        mov O_ON(rr10), r0
.next:  addw rr10, #OBJ_SIZE
        dbnz r5, .s
        ret

; Count down to the next star; then put one, if one is free, at a random x.
spawn:  mov r0, spawn_timer
        dec r0
        mov spawn_timer, r0
        br nz, .done
        movw rr2, #spawn_ticks - 1      ; the gap depends on the speed (1-3)
        mov r0, speed
        add r3, r0
        adc r2, #0
        mov r0, @rr2
        mov spawn_timer, r0
        movw rr2, #objects + OBJ_SIZE
        mov r4, #STARS
.find:  mov r0, O_ON(rr2)
        cmp r0, #0
        br z, .free
        addw rr2, #OBJ_SIZE
        dbnz r4, .find
        ret                     ; all three are falling
.free:  call random             ; r1 = 0-255; fold it into 0-STAR_MAX_X
        cmp r1, #STAR_MAX_X + 1
        br c, .x
        sub r1, #STAR_MAX_X + 1
.x:     mov O_X(rr2), r1
        clr r0
        mov O_Y(rr2), r0
        mov r0, #SPR_STAR
        mov O_SPR(rr2), r0
        mov r0, #1
        mov O_ON(rr2), r0
.done:  ret

; A star landed in the basket: score + 1 (in BCD), maybe speed up, beep. Keeps r5, rr10.
caught: movw rr0, score
        add r1, #1              ; BCD: add in binary, then `da` puts the digits right
        da r1
        adc r0, #0              ; carry the hundreds
        da r0
        movw score, rr0
        mov r2, #1              ; speed 1 below 10, 2 below 20, then 3
        cmpw rr0, #$0010        ; (BCD numbers compare like binary ones)
        br c, .set
        inc r2
        cmpw rr0, #$0020
        br c, .set
        inc r2
.set:   mov speed, r2
        mov r2, #1
        mov hud_dirty, r2
        movw rr0, #NOTE_A5
        jmp tone

; A star hit the ground: a life lost, and a burst of noise. Keeps r5, rr10.
missed: mov r0, lives
        cmp r0, #0
        br z, .done             ; two stars in one tick can't take it below 0
        dec r0
        mov lives, r0
        mov r0, #1
        mov hud_dirty, r0
        jmp noise
.done:  ret

; rr0 = the next number of a 16-bit Galois LFSR (taps $B400). Uses rr0 only.
random: movw rr0, rng
        srl r0
        rrc r1
        br nc, .k
        xor r0, #$B4
.k:     movw rng, rr0
        ret

; ----------------------------------------------------------------- input
; The pad: write P1 = FF, P2 = 7F and read U D L R Menu Pause Sound A on P0 and B C on P1
; bits 0-1; then P2 = FF and read Power D on P0 bits 0-1. Everything reads active low.
read_input:
        mov P1, #$FF
        mov P2, #$7F
        mov r0, P0
        com r0
        mov r1, P1
        com r1
        and r1, #3
        mov P2, #$FF
        mov r2, P0
        com r2
        and r2, #3
        sll r2
        sll r2
        or r1, r2
        mov r3, pad             ; new presses: down now, up last tick
        com r3
        and r3, r0
        mov pad_new, r3
        mov pad, r0
        call read_touch
        cmp r0, #$FF
        br z, .up
        or r1, #1 << PAD2_TAP   ; a touch counts as a button of its own
.up:    mov r3, pad2
        com r3
        and r3, r1
        mov pad2_new, r3
        mov pad2, r1
        ret

; Scan the touch screen's 13 columns. Each is selected by clearing its bit (2-14) in the
; P2:P1 input mux; its rows then read active low, 0-7 on P0 and 8-9 on P1 bits 0-1. On a
; touch: touch_col, touch_row = the cell, r0 = the column; none: r0 = $FF. Keeps r1.
read_touch:
        movw rr2, #touch_cols
        clr r7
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
.idle:  mov P2, #$FF            ; deselect every column, P2 first: a column left selected
        mov P1, #$FF            ; turns the next pad read into its rows
        ret
touch_cols:                     ; P1, P2 for each column
        .db $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF, $FF, $7F, $FF
        .db $FF, $FE, $FF, $FD, $FF, $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF

; ----------------------------------------------------------------- drawing with DMA
; Draw every object on the back page. First erase what each one drew there last time (two
; frames ago), then draw every object in play, remembering where. All erasing comes before
; any drawing, so an erase can't cut into a sprite just drawn.
render: movw rr10, #objects
        mov r5, #OBJ_COUNT
.erase: call rect_ptr
        mov r2, 2(rr12)
        cmp r2, #0
        br z, .enext            ; nothing drawn on this page
        mov r0, @rr12
        mov r1, 1(rr12)
        mov r3, 3(rr12)
        mov r8, #ERASER_LINE
        clr r9
        mov r7, #DMC_OPAQUE
        call blit
.enext: addw rr10, #OBJ_SIZE
        dbnz r5, .erase
        movw rr10, #objects
        mov r5, #OBJ_COUNT
.draw:  call rect_ptr
        clr r2
        mov 2(rr12), r2         ; w = 0: nothing drawn, unless it is in play
        mov r0, O_ON(rr10)
        cmp r0, #0
        br z, .dnext
        clr r6                  ; rr6 -> its sprite: sheet line, sheet y, w, h
        mov r7, O_SPR(rr10)
        sll r7
        sll r7
        addw rr6, #sprites
        mov r4, @rr6            ; memory moves take r0-r7 only, so via r4
        mov r8, r4
        mov r4, 1(rr6)
        mov r9, r4
        mov r2, 2(rr6)
        mov r3, 3(rr6)
        mov r0, O_X(rr10)
        mov r1, O_Y(rr10)
        mov @rr12, r0
        mov 1(rr12), r1
        mov 2(rr12), r2
        mov 3(rr12), r3
        mov r7, #DMC_TRANSPARENT
        call blit
.dnext: addw rr10, #OBJ_SIZE
        dbnz r5, .draw
        ret

; rr12 = the back page's rectangle of the object at rr10. Uses r4.
rect_ptr:
        movw rr12, rr10
        addw rr12, #O_RECT0
        mov r4, back_page
        sll r4
        sll r4
        add r13, r4
        adc r12, #0
        ret

; Copy a w x h rectangle (r2, r3) from sheet line r8, sheet y r9 to the back page at
; screen x r0, y r1, with DMC r7. In the image bank, as in VRAM, a line is a screen
; column; the DMA's x runs along a line, so its x is screen y, and its y screen x. Uses r4.
blit:   mov DMBR, #SHEET_BANK
        mov DMY1, r8            ; source: the sheet line (screen x) ...
        mov DMX1, r9            ; ... and the pixel along it (screen y)
        mov r4, r2
        dec r4
        mov DMDY, r4            ; width - 1, in lines
        mov r4, r3
        dec r4
        mov DMDX, r4            ; height - 1, in pixels
        mov DMY2, r0            ; destination: screen x ...
        mov DMX2, r1            ; ... and screen y
        mov DMPL, #PALETTE
        mov r4, back_page       ; DMVP bit 1: write VRAM page 1
        sll r4
        mov DMVP, r4
; Start a transfer with DMC = r7 and wait for it. The CPU halts until the DMA's request,
; with every other interrupt masked meanwhile, as the BIOS's own blit routine does.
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

; ----------------------------------------------------------------- drawing with the CPU
; The CPU can write VRAM but not read it, so it writes whole bytes: 4 pixels of a column,
; top pixel in bits 7-6. Text is drawn on both pages at once, so it shows whichever page
; is on the LCD, and the DMA never draws over it.

; Clear both VRAM pages, and draw the rule above the HUD.
clear_screen:
        movw rr0, #VRAM0
        clr r2
.c:     mov (rr0)+, r2
        cmpw rr0, #VRAM_END
        br nz, .c
        movw rr8, #RULE
        mov r2, #RULE_BITS
; Write byte r2 into all 200 columns at the row byte rr8 points to, on both pages.
fill_row:
        mov r4, #SCREEN_W
.c:     mov @rr8, r2
        mov PAGE1(rr8), r2
        addw rr8, #COLUMN
        dbnz r4, .c
        ret

; The score line: SCORE nnnn  BEST nnnn  LIVES n.
draw_hud:
        movw rr12, #HUD_LINE1
        movw rr10, #s_score
        call put_string
        mov r0, score             ; memory moves take r0-r7 only
        mov r11, r0
        call put_bcd
        mov r0, score + 1
        mov r11, r0
        call put_bcd
        movw rr10, #s_best
        call put_string
        mov r0, best             ; memory moves take r0-r7 only
        mov r11, r0
        call put_bcd
        mov r0, best + 1
        mov r11, r0
        call put_bcd
        movw rr10, #s_lives
        call put_string
        mov r0, lives
        add r0, #'0'
        jmp put_char

; Show the string at rr10 on the message line, clearing what was there.
show_msg:
        movw rr8, #MSG_ROW
        clr r2
        call fill_row
        movw rr8, #MSG_ROW + 1
        clr r2
        call fill_row
        movw rr12, #HUD_LINE2
; Draw the string at rr10 (ending in 0) at rr12. Moves rr10 and rr12.
put_string:
        mov r0, (rr10)+
        cmp r0, #0
        br z, .done
        call put_char
        br put_string
.done:  ret

; Draw the two BCD digits in r11 at rr12. Moves rr12; keeps r10-r11.
put_bcd:
        mov r0, r11
        swap r0
        and r0, #$0F
        add r0, #'0'
        call put_char
        mov r0, r11
        and r0, #$0F
        add r0, #'0'
; Draw character r0 (' ' to 'Z') at rr12, the top of an 8-pixel cell, on both pages; rr12
; moves on 6 columns. A glyph is 7 rows of 5 bits, top row first, bit 4 the left column.
; Each column of pixels is built in r8 (rows 0-3) and r9 (rows 4-7), 2 bits a pixel.
put_char:
        sub r0, #' '
        clr r2
        mov r3, r0
        mult rr2, #7            ; rr2 = font + 7 x index
        addw rr2, #font
        mov r4, #%10000         ; the column's bit in each row, left column first
.col:   movw rr0, rr2
        clr r8
        clr r9
        mov r6, #7
.row:   sll r9                  ; make room for one pixel: rr8 <<= 2
        rlc r8
        sll r9
        rlc r8
        mov r7, (rr0)+
        and r7, r4
        br z, .off
        or r9, #3               ; pen 3
.off:   dbnz r6, .row
        sll r9                  ; row 7, blank
        rlc r8
        sll r9
        rlc r8
        call put_column
        srl r4
        br nz, .col
        clr r8                  ; a blank column between characters
        clr r9
; Write r8 (rows 0-3) and r9 (rows 4-7) at rr12 on both pages; rr12 moves a column right.
; Uses r0, r1.
put_column:
        mov r0, r8
        mov r1, r9
        mov @rr12, r0
        mov 1(rr12), r1
        mov PAGE1(rr12), r0     ; the same bytes on page 1
        mov PAGE1 + 1(rr12), r1
        addw rr12, #COLUMN
        ret

; ----------------------------------------------------------------- sound
; Channels 0 and 1 play a 32-step, 4-bit waveform from wave RAM; channel 2 plays noise.
; SGC turns them on: bits 0-2 the channels, bit 7 the whole chip. There are no envelopes
; or note lengths in hardware: sound_tick counts each sound down and switches it off.
sound_init:
        clr SGC
        clr r2                  ; rr2 = SG0W0, channel 0's wave RAM (a register address)
        mov r3, #SG0W0
        movw rr0, #square
        mov r4, #16
.w:     mov r5, (rr0)+
        mov (rr2)+, r5
        dbnz r4, .w
        ret

; Play time constant rr0 on channel 0 for BEEP_TICKS ticks. Uses r0.
tone:   bclr SGC, #0            ; off while its time constant changes
        mov SG0TH, r0
        mov SG0TL, r1
        mov SG0L, #BEEP_LEVEL
        bset SGC, #0
        bset SGC, #7
        mov r0, #BEEP_TICKS
        mov beep_timer, r0
        ret

; A burst of noise on channel 2. Uses r0.
noise:  bclr SGC, #2
        mov SG2TH, #hi(NOISE_RATE)
        mov SG2TL, #lo(NOISE_RATE)
        mov SG2L, #NOISE_LEVEL
        bset SGC, #2
        bset SGC, #7
        mov r0, #NOISE_TICKS
        mov noise_timer, r0
        ret

sound_tick:
        mov r0, beep_timer
        cmp r0, #0
        br z, .noise
        dec r0
        mov beep_timer, r0
        br nz, .noise
        bclr SGC, #0
.noise: mov r0, noise_timer
        cmp r0, #0
        br z, .gate
        dec r0
        mov noise_timer, r0
        br nz, .gate
        bclr SGC, #2
.gate:  mov r0, SGC             ; nothing playing: the whole chip off
        and r0, #7
        br nz, .done
        clr SGC
.done:  ret

; ----------------------------------------------------------------- saving
; The BIOS keeps a 64-byte record per program id in battery RAM: the id, a byte of its
; own, then 61 bytes of ours. A new record's data is not zeroed, so ours starts with a
; magic byte and ends with a checksum: anything else reads as "no save".

; best = the saved best score, if there is a valid save. Looks for the record itself:
; the BIOS call would make one, and a game that only reads shouldn't take a slot.
load_best:
        movw rr2, #RECORDS
        mov r7, #RECORD_COUNT
.rec:   movw rr0, @rr2
        cmpw rr0, #$5346        ; our program id
        br z, .found
        addw rr2, #RECORD_SIZE
        dbnz r7, .rec
        ret
.found: addw rr2, #RECORD_DATA
        mov r0, @rr2
        cmp r0, #SAVE_MAGIC
        br nz, .bad
        call save_sum
        mov r1, 3(rr2)
        cmp r0, r1
        br nz, .bad
        mov r0, 1(rr2)
        mov r1, 2(rr2)
        movw best, rr0
.bad:   ret

; Write best into our record, made by the BIOS if it doesn't exist yet.
save_best:
        pushw rr10              ; a system call may change any register
        pushw rr12
        pushw rr14
        movw rr0, #$5346        ; service 4C takes the program id in rr0,
        clr r2                  ; and keeps r2 in the record's own byte
        call .svc               ; rr0 = the record's data
        movw rr8, rr0           ; (there is no n(rr0) addressing)
        popw rr14
        popw rr12
        popw rr10
        mov r2, #SAVE_MAGIC
        mov @rr8, r2
        movw rr2, best
        mov 1(rr8), r2
        mov 2(rr8), r3
        movw rr2, rr8
        call save_sum
        mov 3(rr2), r0
        ret
.svc:   pushw rr6               ; the system call convention; the BIOS returns to our caller
        mov r7, #SVC_SAVE
        jmp SVC_GATE

; r0 = the checksum of the data at rr2: its first three bytes added up, XOR $A5. Uses r1.
save_sum:
        mov r0, @rr2
        mov r1, 1(rr2)
        add r0, r1
        mov r1, 2(rr2)
        add r0, r1
        xor r0, #$A5
        ret

; ================================================================= bank $21: data
; Mapped at MMU3, 6000-7FFF, by `start`. The CPU reads it there; the DMA never does.
        .bank $21
        .org $6000

s_score:    .db "SCORE ", 0
s_best:     .db "  BEST ", 0
s_lives:    .db "  LIVES ", 0
s_title:    .db "PRESS A OR TAP TO PLAY", 0
s_play:     .db "CATCH THE STARS!", 0
s_over:     .db "GAME OVER - PRESS A", 0
s_new_best: .db "NEW BEST! - PRESS A", 0

spawn_ticks: .db 50, 35, 25     ; ticks between stars at speed 1, 2, 3

; Sprites: sheet line (x), sheet y, width, height.
sprites:
        .db 0, 0, STAR_W, 8     ; SPR_STAR
        .db 8, 0, PADDLE_W, 8   ; SPR_PADDLE

; Channel 0's waveform: 32 4-bit steps, two a byte, low nibble first. A square wave.
square: .db $FF, $FF, $FF, $FF, $FF, $FF, $FF, $FF
        .db $00, $00, $00, $00, $00, $00, $00, $00

; The font: ' ' (32) to 'Z' (90), 7 rows a glyph, 5 bits a row, bit 4 on the left.
font:
        .db %00000, %00000, %00000, %00000, %00000, %00000, %00000  ; ' '
        .db %00100, %00100, %00100, %00100, %00100, %00000, %00100  ; !
        .ds 7 * 5, 0                                                ; " # $ % &
        .db %00100, %00100, %00000, %00000, %00000, %00000, %00000  ; '
        .db %00010, %00100, %01000, %01000, %01000, %00100, %00010  ; (
        .db %01000, %00100, %00010, %00010, %00010, %00100, %01000  ; )
        .db %00000, %00100, %10101, %01110, %10101, %00100, %00000  ; *
        .db %00000, %00100, %00100, %11111, %00100, %00100, %00000  ; +
        .db %00000, %00000, %00000, %00000, %00110, %00100, %01000  ; ,
        .db %00000, %00000, %00000, %11111, %00000, %00000, %00000  ; -
        .db %00000, %00000, %00000, %00000, %00000, %01100, %01100  ; .
        .db %00001, %00010, %00010, %00100, %01000, %01000, %10000  ; /
        .db %01110, %10001, %10011, %10101, %11001, %10001, %01110  ; 0
        .db %00100, %01100, %00100, %00100, %00100, %00100, %01110  ; 1
        .db %01110, %10001, %00001, %00010, %00100, %01000, %11111  ; 2
        .db %11111, %00010, %00100, %00010, %00001, %10001, %01110  ; 3
        .db %00010, %00110, %01010, %10010, %11111, %00010, %00010  ; 4
        .db %11111, %10000, %11110, %00001, %00001, %10001, %01110  ; 5
        .db %00110, %01000, %10000, %11110, %10001, %10001, %01110  ; 6
        .db %11111, %00001, %00010, %00100, %01000, %01000, %01000  ; 7
        .db %01110, %10001, %10001, %01110, %10001, %10001, %01110  ; 8
        .db %01110, %10001, %10001, %01111, %00001, %00010, %01100  ; 9
        .db %00000, %01100, %01100, %00000, %01100, %01100, %00000  ; :
        .ds 7 * 4, 0                                                ; ; < = >
        .db %01110, %10001, %00001, %00010, %00100, %00000, %00100  ; ?
        .ds 7, 0                                                    ; @
        .db %01110, %10001, %10001, %11111, %10001, %10001, %10001  ; A
        .db %11110, %10001, %10001, %11110, %10001, %10001, %11110  ; B
        .db %01110, %10001, %10000, %10000, %10000, %10001, %01110  ; C
        .db %11100, %10010, %10001, %10001, %10001, %10010, %11100  ; D
        .db %11111, %10000, %10000, %11110, %10000, %10000, %11111  ; E
        .db %11111, %10000, %10000, %11110, %10000, %10000, %10000  ; F
        .db %01110, %10001, %10000, %10111, %10001, %10001, %01111  ; G
        .db %10001, %10001, %10001, %11111, %10001, %10001, %10001  ; H
        .db %01110, %00100, %00100, %00100, %00100, %00100, %01110  ; I
        .db %00111, %00010, %00010, %00010, %00010, %10010, %01100  ; J
        .db %10001, %10010, %10100, %11000, %10100, %10010, %10001  ; K
        .db %10000, %10000, %10000, %10000, %10000, %10000, %11111  ; L
        .db %10001, %11011, %10101, %10101, %10001, %10001, %10001  ; M
        .db %10001, %10001, %11001, %10101, %10011, %10001, %10001  ; N
        .db %01110, %10001, %10001, %10001, %10001, %10001, %01110  ; O
        .db %11110, %10001, %10001, %11110, %10000, %10000, %10000  ; P
        .db %01110, %10001, %10001, %10001, %10101, %10010, %01101  ; Q
        .db %11110, %10001, %10001, %11110, %10100, %10010, %10001  ; R
        .db %01111, %10000, %10000, %01110, %00001, %00001, %11110  ; S
        .db %11111, %00100, %00100, %00100, %00100, %00100, %00100  ; T
        .db %10001, %10001, %10001, %10001, %10001, %10001, %01110  ; U
        .db %10001, %10001, %10001, %10001, %10001, %01010, %00100  ; V
        .db %10001, %10001, %10001, %10101, %10101, %10101, %01010  ; W
        .db %10001, %10001, %01010, %00100, %01010, %10001, %10001  ; X
        .db %10001, %10001, %01010, %00100, %00100, %00100, %00100  ; Y
        .db %11111, %00001, %00010, %00100, %01000, %10000, %11111  ; Z

; ================================================================= banks $24-$25: images
; The DMA reads 16 KiB image banks (DMBR n = memory banks 2n and 2n+1), never through the
; MMU, so the CPU address here doesn't matter. An image bank is 256 lines of 64 bytes, and
; like VRAM, a line is a column of pixels, top first, 4 pixels a byte, 2 bits a pixel
; (pens 0-3; the top pixel in bits 7-6). Each `.dw` below is the top 8 pixels of one line:
; read its 16 binary digits in pairs, top to bottom. Pen 0 is see-through in a
; transparent blit. Banks $22-$23 stay empty: the BIOS's second security check reads
; three bytes chosen by the program id (for $5346: offsets 39A7, 5F4B and 6078 from the
; header), and the packer needs one of them unused to fix the sum (docs/assembly.md).
STAR_0 = %0000110000001100      ; ...##...    columns 0 and 7
STAR_1 = %0000111100111100      ; ...##...    columns 1 and 6
STAR_2 = %0000111111110000      ; ########    columns 2 and 5
STAR_3 = %1111111111000000      ; .######.    columns 3 and 4
                                ; ..####..
                                ; .##..##.
                                ; ##....##
BASKET_0 = %0011111111000000    ; the basket's outer walls (pen 3)
BASKET_1 = %0011111111100000    ; inner walls, with the base in pen 2
BASKET_M = %0000000011101000    ; the middle: the rim (pen 3) and the base (pen 2)

        .bank $24
        .org $6000
sheet:
        .dw STAR_0              ; line 0: the star, 8 lines
        .align 64, 0
        .dw STAR_1
        .align 64, 0
        .dw STAR_2
        .align 64, 0
        .dw STAR_3
        .align 64, 0
        .dw STAR_3
        .align 64, 0
        .dw STAR_2
        .align 64, 0
        .dw STAR_1
        .align 64, 0
        .dw STAR_0
        .align 64, 0
        .dw BASKET_0            ; line 8: the basket, 24 lines
        .align 64, 0
        .dw BASKET_1
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_M
        .align 64, 0
        .dw BASKET_1
        .align 64, 0
        .dw BASKET_0
        .align 64, 0
        .ds 64 * 32, 0          ; lines 32-63: blank, the eraser
