; The open BIOS: just enough of the console's BIOS to run studio games in the emulator without
; the user's BIOS dumps (phase 8). Design and limits: docs/bios.md.
;
; Clean-room: written from the cart interface COMplete's docs/bios-map.md describes
; (sections 3, 5, 6 and 7) and from the machine state the console's BIOS leaves when it runs a
; cart, as the emulator shows it. No Tiger code or data.
;
; It builds two images: the 4 KiB internal ROM (1000-1FFF: the interrupt vectors, their stubs
; and the reset code) and the 256 KiB kernel, of which only bank 2 is used. Bank 2 stays mapped
; at 2000-3FFF (MMU1), because carts jump to three addresses in it: the system-call gate
; (20F1), the interrupt tail (2142) and the event post (22FA).
;
; At power-on it sets the machine up as the console's BIOS leaves it for a cart, then runs the
; cart in slot 1 straight away: no menu and no launch animation. Message 3 (init) twice, as at
; boot and launch, then 0 (run).

        .kernel

; ---------------------------------------------------------------- RAM the cart interface fixes
VEC_UART = $0100                ; interrupt handlers, one word each
VEC_TIMER1 = $0102
VEC_PIO = $0104
VEC_TIMER0 = $0106
VEC_CLOCK = $0108
VEC_EXT = $010A
VEC_NMI = $010C
VEC_WDT = $010E
SAVED_PS0 = $A4                 ; PS0 of the code a switching stub interrupted
BANK_UART = $A5                 ; the bank each stub maps at MMU2 for its handler
BANK_TIMER1 = $A6
BANK_PIO = $A7
BANK_TIMER0 = $A9
BANK_CLOCK = $AA
BANK_EXT = $AB
BANK_WDT = $B2
BANK_NMI = $B3
TICKS = $0112                   ; the system tick count (word)
CLOCK = $0124                   ; year (since 2000), month, day, hours, minutes, seconds
ACTIVE_APP = $0168              ; 4: the cartridge
CART_ENTRY = $017A              ; the cart's entry address (word)
CART_SLOT = $017C               ; slot (1), header bank, 0
STORE = $E000                   ; battery RAM: a store, F0 00 00 FF when empty (as the
STORE_SIG = $F3FC               ; console's, which keeps its own there), and its signature
RECORDS = $FC60                 ; battery RAM: ten 64-byte save records
RECORD_COUNT = 10
RECORD_SIZE = 64
RECORD_DATA = 3                 ; after the id (word) and the caller's r2

HANDLER_PS0 = $38               ; switching stubs run their handler on this register bank
KERNEL_BANK = 2
HEADER_BANK = $20               ; a cart's header bank
SLOT1 = $73                     ; P3: slot 1 selected (bit 6), the other bits as the BIOS has them
MSG_RUN = 0
MSG_INIT = 3
SVC_RECORD = $4C
SVC_EXIT = $6E

; ---------------------------------------------------------------- internal ROM
        .org $1000
        .dw irq_return          ; 1000 DMA: only wakes `halt`
        .dw irq_timer0          ; 1002
        .dw irq_return          ; 1004
        .dw irq_ext             ; 1006
        .dw irq_uart            ; 1008
        .dw irq_return          ; 100A
        .dw irq_return          ; 100C
        .dw irq_return          ; 100E LCDC: carts poll IR0 for it
        .dw irq_return          ; 1010
        .dw irq_timer1          ; 1012
        .dw irq_return          ; 1014
        .dw irq_clock           ; 1016
        .dw irq_return          ; 1018
        .dw irq_pio             ; 101A
        .dw irq_wdt             ; 101C
        .dw irq_nmi             ; 101E

reset:  di                      ; 1020
        mov IE0, #0
        mov IE1, #0
        mov MMU1, #KERNEL_BANK
        jmp boot

irq_return:
        iret

; A switching stub: the handler runs on register bank $38 with the bank in `bankbyte` at MMU2,
; and ends with `jmp $2142`, which puts MMU2 (kept in that bank's r14) and PS0 back.
        .macro switching vector, bankbyte
        mov SAVED_PS0, PS0
        mov PS0, #HANDLER_PS0
        mov r14, MMU2
        mov MMU2, \bankbyte
        jmp @\vector
        .endm

irq_timer1:
        switching VEC_TIMER1, BANK_TIMER1
irq_clock:
        switching VEC_CLOCK, BANK_CLOCK
irq_uart:
        switching VEC_UART, BANK_UART
irq_pio:
        switching VEC_PIO, BANK_PIO
irq_ext:
        switching VEC_EXT, BANK_EXT
irq_wdt:
        switching VEC_WDT, BANK_WDT
irq_nmi:
        switching VEC_NMI, BANK_NMI

; Timer0 calls its handler on the running register bank, and the handler returns with `ret`
; (engine/sound.s plays samples from it).
irq_timer0:
        pushw rr0
        push MMU2
        mov MMU2, BANK_TIMER0
        movw rr0, VEC_TIMER0
        call rr0
        pop MMU2
        popw rr0
        iret

; ---------------------------------------------------------------- kernel bank 2
        .bank KERNEL_BANK
        .org $2000
        .db "GC COMplete Studio open BIOS", 0

        .org $20F1
; The system-call gate: `pushw rr6 / mov r7, #N / jmp $20F1`, arguments in r8-r15 (or rr0),
; results in r0-r3 and carry. Services return with `popw rr6 / ret`.
gate:   jmp services

        .org $2142
; The end of every switching stub's handler.
irq_tail:
        mov MMU2, r14
        mov PS0, SAVED_PS0
        iret

        .org $22FA
; Post the event in r0 to the shell (carry set if the queue is full). This BIOS's shell has
; no apps that read events, so they are taken and dropped.
post_event:
        clrc
        ret

; ---------------------------------------------------------------- boot
boot:   di
        mov SYS, #$46           ; 16-bit stack pointer
        mov SPH, #$03
        mov SPL, #$FF
        mov PS0, #0
        mov P0C, #$00           ; the ports as the console's BIOS leaves them for a cart
        mov P1C, #$FC
        mov P2C, #$FF
        mov P3C, #$A2
        mov P0, #$FF
        mov P1, #$FF
        mov P2, #$FF
        mov P3, #SLOT1
        mov SGC, #0             ; silence
        movw rr0, #$0080        ; clear the BIOS's on-chip RAM (the stack too: nothing is on it)
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #$0400
        br nz, .clr

        movw rr0, #irq_ignore   ; every switching vector: return at once
        movw rr2, #VEC_UART
        mov r4, #8
.vec:   mov (rr2)+, r0
        mov (rr2)+, r1
        dbnz r4, .vec
        movw rr0, #tick
        movw VEC_TIMER1, rr0
        movw rr0, #clock
        movw VEC_CLOCK, rr0
        movw rr0, #call_ignore
        movw VEC_TIMER0, rr0
        mov BANK_UART, #KERNEL_BANK ; every handler's bank: this one
        mov BANK_TIMER1, #KERNEL_BANK
        mov BANK_PIO, #KERNEL_BANK
        mov BANK_TIMER0, #KERNEL_BANK
        mov BANK_CLOCK, #KERNEL_BANK
        mov BANK_EXT, #KERNEL_BANK
        mov BANK_WDT, #KERNEL_BANK
        mov BANK_NMI, #KERNEL_BANK

        movw rr0, #CLOCK        ; the clock: 1 January 2000, 00:00:00
        movw rr2, #$0001
        clr r4
        mov (rr0)+, r4          ; year 0
        mov (rr0)+, r3          ; month 1
        mov (rr0)+, r3          ; day 1

        movw rr0, #STORE_SIG    ; battery RAM unsigned: an empty store and its signature, as
        mov r3, #4              ; the console's BIOS writes at a cold boot. Unlike it, the
.sig:   mov r2, (rr0)+          ; rest of battery RAM is left as it is (tests put save
        cmp r2, #$AA            ; records there before power-on)
        br nz, .store
        dbnz r3, .sig
        br .stored
.store: movw rr0, #STORE
        mov r2, #$F0
        mov (rr0)+, r2
        clr r2
        mov (rr0)+, r2
        mov (rr0)+, r2
        mov r2, #$FF
        mov (rr0)+, r2
        movw rr0, #STORE_SIG
        mov r2, #$AA
        mov r3, #4
.sign:  mov (rr0)+, r2
        dbnz r3, .sign
.stored:

        mov LCH, #$07           ; the LCD, on, showing page 0
        mov LCV, #$27
        mov LCDC, #$B0
        mov TM1D, #$18          ; the system tick
        mov TM1C, #$81
        mov CLKT, #$80          ; the clock: once a second
        mov IE1, #$50           ; Timer1 and the clock timer
        ei

; ---------------------------------------------------------------- the shell: run the cart in slot 1
        mov MMU2, #HEADER_BANK
        movw rr0, #$4005        ; "TigerDMGC" after the header's first 5 bytes
        movw rr2, #magic
        mov r4, #9
.magic: mov r5, (rr0)+
        mov r6, (rr2)+
        cmp r5, r6
        br nz, idle             ; no cart
        dbnz r4, .magic
        mov r0, #4
        mov ACTIVE_APP, r0
        movw rr0, #CART_SLOT
        mov r2, #1
        mov (rr0)+, r2
        mov r2, #HEADER_BANK
        mov (rr0)+, r2
        movw rr2, $4002         ; the entry address
        movw CART_ENTRY, rr2
        mov r0, $4001           ; the entry bank
        mov MMU2, r0
        mov MMU3, #0
        mov MMU4, #0
        mov r2, #MSG_INIT       ; init, as at power-on
        call .enter
        mov r2, #MSG_INIT       ; init, as when the user starts the cart
        call .enter
        movw rr4, #idle         ; run, with a jump: the emulator counts a cart as running from
        pushw rr4               ; the first jump into it that leaves the stack where it was
        mov r2, #MSG_RUN
        movw rr4, CART_ENTRY
        jmp rr4
.enter: movw rr4, CART_ENTRY
        jmp rr4

; A cart that returns from run, and no cart at all, end here.
idle:   halt
        br idle

magic:  .db "TigerDMGC"

; ---------------------------------------------------------------- services
services:
        cmp r7, #SVC_RECORD
        br z, svc_record
        cmp r7, #SVC_EXIT
        jmp z, svc_exit
        popw rr6                ; any other service does nothing
        clrc
        ret

; $4C: find the save record for the program id in rr0, or make one with the caller's r2 in it,
; and move it to the front: the records are kept most recently used first, as the console's
; BIOS keeps them, so a new record pushes the last one out when all ten are taken. A record
; whose id is 0000 or FFFF is free. A new record's data is all $FF. Returns rr0 = the front
; record's data (FC63), and carry set when the record was just made.
svc_record:
        movw rr14, rr0          ; the id
        movw rr8, #RECORDS
        clr r6                  ; its record's index
        clr r3                  ; 1: made now
.find:  movw rr12, @rr8
        cmpw rr12, rr14
        br z, .front
        addw rr8, #RECORD_SIZE
        inc r6
        cmp r6, #RECORD_COUNT
        br nz, .find
        movw rr8, #RECORDS      ; not there: the first free record, or the last
        clr r6
.free:  movw rr12, @rr8
        cmpw rr12, #0
        br z, .new
        cmpw rr12, #$FFFF
        br z, .new
        cmp r6, #RECORD_COUNT - 1
        br z, .new
        addw rr8, #RECORD_SIZE
        inc r6
        br .free
.new:   mov r3, #1
; Rotate records 0 to r6 (at rr8) a byte column at a time, so that record r6 comes first.
.front: mov r7, #RECORD_SIZE
.col:   movw rr12, rr8
        mov r0, @rr12           ; the byte that moves to the front
        mov r1, r6
        cmp r1, #0
        br z, .put
.down:  movw rr10, rr12         ; the records in front of it move down one
        subw rr10, #RECORD_SIZE
        mov r4, @rr10
        mov @rr12, r4
        movw rr12, rr10
        dbnz r1, .down
.put:   mov @rr12, r0
        incw rr8
        dbnz r7, .col
        cmp r3, #0
        br z, .done
        movw rr0, #RECORDS      ; a new record: the id, the caller's r2, data all FF
        movw rr4, rr14
        mov (rr0)+, r4
        mov (rr0)+, r5
        mov (rr0)+, r2
        mov r4, #$FF
        mov r7, #RECORD_SIZE - RECORD_DATA
.fill:  mov (rr0)+, r4
        dbnz r7, .fill
.done:  movw rr0, #RECORDS + RECORD_DATA
        popw rr6
        cmp r3, #0
        br z, .found
        setc
        ret
.found: clrc
        ret

; $6E: exit to the BIOS. With no menu to go back to, the console starts again (battery RAM
; stays as it is).
svc_exit:
        di
        jmp boot

; ---------------------------------------------------------------- interrupt handlers
irq_ignore:
        jmp irq_tail

call_ignore:
        ret

; Timer1: the system tick.
tick:   movw rr0, TICKS
        incw rr0
        movw TICKS, rr0
        jmp irq_tail

; The clock timer, once a second: seconds to years, with each month's length (February has 29
; days in years divisible by four).
clock:  movw rr2, #CLOCK + 5
        mov r1, #60             ; seconds
        clr r4
        call .roll
        br nc, .done
        mov r1, #60             ; minutes
        call .roll
        br nc, .done
        mov r1, #24             ; hours
        call .roll
        br nc, .done
        clr r8                  ; days: this month's length + 1
        mov r5, CLOCK + 1       ; the month, 1-12
        mov r9, r5
        movw rr0, #month_days - 1
        addw rr0, rr8
        mov r5, @rr0
        cmp r9, #2
        br nz, .days
        mov r0, CLOCK
        and r0, #3
        br nz, .days
        inc r5                  ; 29 February
.days:  inc r5
        mov r1, r5
        mov r4, #1
        call .roll
        br nc, .done
        mov r1, #13             ; months
        call .roll
        br nc, .done
        mov r0, CLOCK           ; years
        inc r0
        mov CLOCK, r0
.done:  jmp irq_tail
; Count up the byte at rr2; at r1 it goes back to r4, with carry set. Then on to the one before.
.roll:  mov r0, @rr2
        inc r0
        cmp r0, r1
        br c, .keep
        mov r0, r4
        mov @rr2, r0
        decw rr2
        setc
        ret
.keep:  mov @rr2, r0
        clrc
        ret

month_days:
        .db 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31
