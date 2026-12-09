; BOX: the cart around a game written in Cate (game.c, built to game.bin: see README.md).
;
; The game is compiled code at 5000, with its variables from E000. This file gives it what
; it can't write in Cate: the cart header, the BIOS's launch messages, a 60 Hz tick from
; Timer1, and four routines at fixed addresses, a jump table at 4100 that glue.asm names.
; It follows Cate's calling convention: byte arguments in r1, r3, r5, r7, a byte result in
; r1, and every other register kept.
;
; Build: gcs asm examples/cate/cate.s -o out/box.tgc

        .title "BOX"
        .program_id 0           ; no save record
        .chip 256K

VRAM0 = $A000                   ; VRAM page 0; page 1 is $2000 higher, at $C000
VRAM_END = $E000
PAGE1 = $2000
COLUMN = 40                     ; VRAM bytes in a screen column (160 rows, 4 pixels a byte)
SCREEN_W = 200
GAME = $5000                    ; where LinkBE put game.bin's code (its first argument)
GAME_END = $6000                ; the end of bank $20 at MMU2: game.bin must fit below

TICK_SELECT = $81               ; TM1C: Timer1 on, prescaler selection 1
TICK_LIMIT = 81                 ; TM1D: 60.3 Hz in the emulator's clock model
IE0_RUN = $00
IE1_RUN = $50                   ; Timer1 (our tick) and the clock timer (the BIOS's clock)
IRQ_TAIL = $2142                ; how a Timer1 handler returns (restores MMU2, iret)
TIMER1_VECTOR = $0102           ; the RAM vector the BIOS's Timer1 stub calls through
TIMER1_BANK = $A6               ; and the memory bank it maps at MMU2 first

; Extended RAM, E000-F7FF, is the game's. Cate's variables start at E000 (LinkBE's second
; argument); ours sits at the top.
        .org $F7FF
ticks:  .ds 1                   ; counted by the Timer1 handler

        .bank $20
        .org $4020
entry:  cmp r2, #0              ; 0: run. 3 (init) and anything else: return to the BIOS
        br z, start
        ret

start:  di
        movw rr0, #tick_irq     ; take over Timer1: the vector, then the handler's bank
        movw TIMER1_VECTOR, rr0
        mov TIMER1_BANK, #bank(tick_irq)
        mov TM1D, #TICK_LIMIT   ; the limit first: writing TM1C restarts the count
        mov TM1C, #TICK_SELECT
        mov IE0, #IE0_RUN
        mov IE1, #IE1_RUN
        clr r0
        mov ticks, r0
        bclr LCDC, #6           ; show VRAM page 0 (the routines draw on both)
        ei
        call GAME               ; Main() never returns; if it did, stop here
.stop:  br .stop

; Timer1, through the BIOS's stub, which has switched to register bank $38 and saved MMU2.
tick_irq:
        mov r0, ticks
        inc r0
        mov ticks, r0
        jmp IRQ_TAIL

; ----------------------------------------------------------------- the jump table
; Fixed addresses, so the game links against glue.asm and not against this file.
        .org $4100
        jmp clear_screen        ; ClearScreen()
        .org $4104
        jmp put_byte            ; PutByte(byte x, byte row, byte value)
        .org $4108
        jmp read_pad            ; byte ReadPad()
        .org $410C
        jmp wait_frame          ; WaitFrame()

; ClearScreen(): both VRAM pages to pen 0.
clear_screen:
        pushw rr0
        push r2
        movw rr0, #VRAM0
        clr r2
.c:     mov (rr0)+, r2
        cmpw rr0, #VRAM_END
        br nz, .c
        pop r2
        popw rr0
        ret

; PutByte(x = r1, row = r3, value = r5): the byte at VRAM0 + x * 40 + row, on both pages.
; A byte is 4 pixels of a column, the top one in bits 7-6. Off the screen: nothing.
put_byte:
        cmp r1, #SCREEN_W
        br nc, .off
        cmp r3, #COLUMN
        br nc, .off
        pushw rr8
        pushw rr10
        clr r8
        mov r9, r1
        mult rr8, #COLUMN       ; rr8 = x * 40
        clr r10
        mov r11, r3
        addw rr8, rr10
        addw rr8, #VRAM0
        mov @rr8, r5
        mov PAGE1(rr8), r5
        popw rr10
        popw rr8
.off:   ret

; ReadPad() -> r1: the buttons held, 1 = pressed: U D L R Menu Pause Sound A, bit 0 first.
read_pad:
        mov P1, #$FF            ; select the first group of buttons (active low on P0)
        mov P2, #$7F
        mov r1, P0
        com r1
        mov P2, #$FF
        ret

; WaitFrame(): until the Timer1 handler next counts a tick.
wait_frame:
        push r0
        push r2
        mov r0, ticks
.w:     mov r2, ticks
        cmp r0, r2
        br z, .w
        pop r2
        pop r0
        ret

        .if $ > GAME
        .error "the routines run into the game at 5000"
        .endif

; ----------------------------------------------------------------- the game
        .org GAME
        .incbin "game.bin"
        .if $ > GAME_END
        .error "game.bin is too big for bank $20: map more banks, or link it lower"
        .endif
