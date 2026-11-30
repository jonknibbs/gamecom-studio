; Phase 0 "hello" ROM. `gcs hello` assembles it with screen.bin, a 200x160 image in
; VRAM layout (200 columns of 40 bytes) drawn by hello.rs.
;
; The BIOS calls the entry point like a built-in app, with a message in r2: 3 (init) once
; at boot and again at launch, then 0 (run) from the shell loop once the launch animation
; is over. Every message except 0 must return, or the BIOS hangs.

        .title "HELLO"
        .program_id 0           ; no save data
        .chip 256K

VRAM0 = $A000                   ; the two VRAM pages; CPU writes only
VRAM1 = $C000

        .bank $20               ; the header's bank, mapped at MMU2 (4000-5FFF)
        .org $4020
entry:  cmp r2, #0              ; message 0 = run
        br nz, .done            ; anything else: return
        movw rr0, #screen
        movw rr2, #VRAM0        ; write both pages, so it shows whichever is displayed
        movw rr4, #VRAM1
.copy:  mov r6, (rr0)+
        mov (rr2)+, r6
        mov (rr4)+, r6
        cmpw rr0, #screen_end
        br nz, .copy
.spin:  br .spin
.done:  ret

        .org $4060
screen: .incbin "screen.bin"
screen_end:
