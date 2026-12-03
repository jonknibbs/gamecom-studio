; Sound driver (phase 6). docs/engine.md, "Sound".
;
; Two wavetable channels (SG0, SG1) and the noise channel (SG2), stepped once a tick from
; `update`. Six players: music on channels 0-2 (players 0-2) and a sound effect per channel
; (players 3-5). A channel plays its effect while one runs, else its music; the music keeps
; time underneath. The hardware has no envelopes or note lengths: each tick the driver sets
; every channel's level from its instrument's volume envelope.
;
; A stream is one command per row, rows ticksPerRow ticks apart:
;   S_HOLD                  the note goes on
;   S_OFF                   silence
;   S_NOTE, period (word)   start a note: the channel's time constant, envelope from the top
;   S_INST, instrument (word), then another command in the same row
;   S_LOOP                  back to the stream's start (music)
;   S_STOP                  the stream ends (effects)
; An instrument: the waveform (16 bytes, 32 steps of 4 bits, low nibble first), the envelope
; length, then that many levels (0-31), one a tick; the last one holds.
; Music: byte ticksPerRow, then a stream word per channel (0: unused).
; Effect: byte ticksPerRow, byte channel, then its stream.

S_HOLD = 0
S_OFF = 1
S_NOTE = 2
S_INST = 3
S_LOOP = 4
S_STOP = 5

PL_PTR = 0                      ; the next row (word, 0: not playing)
PL_START = 2                    ; the stream's start (word)
PL_TIMER = 4                    ; ticks to the next row
PL_ROW = 5                      ; ticks per row
PL_INST = 6                     ; instrument (word)
PL_ENV = 8                      ; envelope step
PL_PERIOD = 9                   ; time constant (word)
PL_ON = 11                      ; a note is sounding
PL_LEVEL = 12                   ; this tick's level
PL_SIZE = 16
PLAYERS = 6
WAVE_ENV = 16                   ; instrument offsets
WAVE_LEVELS = 17

; Each tick: step every player, then drive the three channels.
sound_tick:
        movw rr10, #players
        mov r7, #PLAYERS
.p:     push r7
        call player_step
        pop r7
        addw rr10, #PL_SIZE
        dbnz r7, .p
        mov r0, smp_state       ; a sample has the chip: the music only keeps time
        cmp r0, #SMP_IDLE
        br z, .chans
        ret
.chans:
        ; The channels.
        movw rr8, #channels
        clr r7                  ; the channel
        clr r5                  ; SGC's enable bits
.c:     push r7
        call drive_channel
        pop r7
        addw rr8, #4
        inc r7
        cmp r7, #3
        br nz, .c
        cmp r5, #0
        br z, .off
        or r5, #$80             ; the master gate
.off:   mov SGC, r5
        ret

; The player at rr10: a row when its timer runs out, then its level. Uses rr0, rr2.
player_step:
        movw rr2, PL_PTR(rr10)
        cmpw rr2, #0
        br z, .out
        mov r0, PL_TIMER(rr10)
        dec r0
        mov PL_TIMER(rr10), r0
        cmp r0, #0
        br nz, .env
        mov r0, PL_ROW(rr10)
        mov PL_TIMER(rr10), r0
.cmd:   mov r0, (rr2)+
        cmp r0, #S_HOLD
        br z, .row
        cmp r0, #S_OFF
        br nz, .note
        clr r0
        mov PL_ON(rr10), r0
        br .row
.note:  cmp r0, #S_NOTE
        br nz, .inst
        mov r0, (rr2)+
        mov r1, (rr2)+
        movw PL_PERIOD(rr10), rr0
        clr r0
        mov PL_ENV(rr10), r0
        mov r0, #1
        mov PL_ON(rr10), r0
        br .row
.inst:  cmp r0, #S_INST
        br nz, .loop
        mov r0, (rr2)+
        mov r1, (rr2)+
        movw PL_INST(rr10), rr0
        br .cmd
.loop:  cmp r0, #S_LOOP
        br nz, .stop
        movw rr2, PL_START(rr10)
        br .cmd
.stop:  movw rr2, #0            ; S_STOP
        clr r0
        mov PL_ON(rr10), r0
.row:   movw PL_PTR(rr10), rr2
.env:   jmp player_level
.out:   ret

; Drive channel r7 (its channels entry at rr8) from its effect player if one is running,
; else its music; its enable bit goes into r5 if it sounds.
drive_channel:
        movw rr10, #players + 3 * PL_SIZE
        call player_at          ; rr10 = the channel's effect player
        movw rr0, PL_PTR(rr10)
        cmpw rr0, #0
        br nz, .own
        movw rr10, #players
        call player_at          ; no effect: its music
.own:   mov r4, PL_LEVEL(rr10)
        cmp r4, #0
        br z, .level
        mov r0, 3(rr8)          ; enable bit
        or r5, r0
        mov r0, 2(rr8)          ; the channel's wave RAM (0: none)
        cmp r0, #0
        br z, .period
        movw rr0, PL_INST(rr10)
        push r4
        call load_wave
        pop r4
.period:
        movw rr0, PL_PERIOD(rr10)
        movw rr10, #chan_period ; only when it changes, with the channel off: between the
        mov r2, r7              ; two writes the time constant is half old, half new
        sll r2
        add r11, r2
        adc r10, #0
        movw rr2, @rr10
        cmpw rr2, rr0
        br z, .level
        movw @rr10, rr0
        mov r2, 3(rr8)          ; enable bit off
        com r2
        mov r3, SGC
        and r3, r2
        mov SGC, r3
        clr r2
        mov r3, 1(rr8)          ; SGxTH, then SGxTL
        mov @rr2, r0
        inc r3
        mov @rr2, r1
.level: clr r2
        mov r3, 0(rr8)          ; SGxL
        mov @rr2, r4
        ret

; rr10 += r7 * PL_SIZE.
player_at:
        mov r0, r7
        swap r0                 ; * 16
        add r11, r0
        adc r10, #0
        ret

; PL_LEVEL = the level of the player at rr10 this tick, from its instrument's envelope;
; the envelope moves on a step. Uses rr0, rr2.
player_level:
        clr r1
        mov r0, PL_ON(rr10)
        cmp r0, #0
        br z, .set
        movw rr2, PL_INST(rr10)
        cmpw rr2, #0
        br z, .set
        mov r0, WAVE_ENV(rr2)   ; envelope length
        mov r1, PL_ENV(rr10)
        dec r0                  ; the last step holds
        cmp r1, r0
        br nc, .hold
        inc r1
        mov PL_ENV(rr10), r1
        dec r1
.hold:  cmp r1, r0
        br c, .at
        mov r1, r0
.at:    addw rr2, #WAVE_LEVELS
        add r3, r1
        adc r2, #0
        mov r1, @rr2
.set:   mov PL_LEVEL(rr10), r1
        ret

; Put instrument rr0's waveform in the wave RAM of the channel at rr8 (channels table), if
; it isn't there already. The channel is switched off while its table changes.
load_wave:
        movw rr2, #chan_inst
        mov r4, r7
        sll r4
        add r3, r4
        adc r2, #0
        pushw rr2
        movw rr2, @rr2
        cmpw rr2, rr0
        popw rr2
        br z, .same
        movw @rr2, rr0
        mov r4, 3(rr8)          ; enable bit off
        com r4
        mov r2, SGC
        and r2, r4
        mov SGC, r2
        clr r2
        mov r3, 2(rr8)          ; SGxW0
        mov r4, #16
.copy:  push r4
        mov r4, (rr0)+
        mov (rr2)+, r4
        pop r4
        dbnz r4, .copy
.same:  ret

; Per channel: SGxL, SGxTH, its wave RAM (0: noise, none), its SGC enable bit.
channels:
        .db SG0L, SG0TH, SG0W0, 1
        .db SG1L, SG1TH, SG1W0, 2
        .db SG2L, SG2TH, 0, 4

; Start the stream rr0 on the player at rr10, rows r4 ticks apart (rr0 = 0: stop it).
player_start:
        movw PL_PTR(rr10), rr0
        movw PL_START(rr10), rr0
        mov r0, #1              ; the first row on the next tick
        mov PL_TIMER(rr10), r0
        mov PL_ROW(rr10), r4
        clr r0
        mov PL_ON(rr10), r0
        mov PL_LEVEL(rr10), r0
        ret

; ---------------------------------------------------------------- opcodes
; MUSIC song: play it from the start on channels 0-2 (0: stop the music).
op_music:
        call vm_word
        movw rr8, rr0
        clr r7
.ch:    movw rr10, #players
        call player_at
        movw rr0, #0
        clr r4
        cmpw rr8, #0
        br z, .set
        mov r4, @rr8            ; ticks per row
        movw rr2, rr8
        addw rr2, #1            ; the channel's stream word: song + 1 + 2 * channel
        add r3, r7
        adc r2, #0
        add r3, r7
        adc r2, #0
        movw rr0, @rr2
.set:   call player_start
        inc r7
        cmp r7, #3
        br nz, .ch
        jmp vm_next

; SFX effect: play it on its channel, over the music (a sample: through the DAC).
op_sfx:
        call vm_word
        call sfx_play
        jmp vm_next

; Play effect rr0 (frame events call this too). Uses rr0, rr8, rr10, r4, r7.
sfx_play:
        movw rr8, rr0
        mov r4, @rr8            ; ticks per row (0: a sample)
        cmp r4, #0
        jmp z, smp_start
        mov r7, 1(rr8)          ; the channel
        movw rr10, #players + 3 * PL_SIZE
        call player_at
        movw rr0, rr8
        addw rr0, #2
        jmp player_start

; ---------------------------------------------------------------- samples
; A sample plays through the DAC (SGDA), which works only with SGC = $88: every channel off.
; Timer0 interrupts once a sample (selection 1, count 1: 5 MHz / 1024, about 4.9 kHz in the
; emulator's model); the music keeps time underneath and comes back when the sample ends.
; The data is 4 bits a sample, two a byte, high nibble first, in consecutive memory banks
; read from $8000 through MMU4. The BIOS's interrupt code maps its own banks into MMU4 (the
; Timer0 path sets it to 3, the clock handler to others) and doesn't put it back, so the
; handler maps the sample's bank for each read and restores MMU4 after. The output ramps up to the middle ($80) first and back to 0
; after, as a pop would otherwise mark both ends; a sample started over one still playing
; ramps from the level it left. A DMA blit masks the timer, so samples wait
; out each blit.
; A sample effect: byte 0, its first memory bank, then words: its address ($8000) and length.

SMP_SELECT = $81                ; Timer0 on, prescaler selection 1
SMP_LIMIT = 1
SMP_IDLE = 0
SMP_UP = 1
SMP_PLAY = 2
SMP_DOWN = 3
SMP_RAMP = 4                    ; DAC steps a sample while ramping

; Play the sample whose header is at rr8.
smp_start:
        mov TM0C, #0
        clr r0
        mov smp_state, r0
        mov r0, 1(rr8)
        mov smp_bank, r0
        movw rr0, 2(rr8)
        movw smp_ptr, rr0
        movw rr0, 4(rr8)
        movw smp_count, rr0
        clr r0
        mov smp_half, r0        ; (smp_level stays: a sample cut short ramps on from it)
        mov SGC, #$88           ; the DAC on, the channels off
        mov r0, #SMP_UP
        mov smp_state, r0
        mov TM0D, #SMP_LIMIT    ; the limit first: writing TM0C restarts the count
        mov TM0C, #SMP_SELECT
        ret

; Timer0, through the BIOS stub: one step of the sample. The stub calls it on the running
; register bank (unlike Timer1's, which switches bank and keeps MMU2 in that bank's r14 for
; the `jmp $2142` tail), then restores MMU2 and returns itself: so this keeps every register
; it uses and ends with `ret`.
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
