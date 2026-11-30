; Engine RAM layout (extended RAM, E000-F7FF; F800- belongs to the BIOS). docs/engine.md.

MAX_ACTORS = 16
ACTOR_SIZE = 32

; Actor fields (offsets into an actor record)
A_FLAGS = 0                     ; F_* bits
A_FRAME = 1                     ; frame index (milestone 1)
A_X = 2                         ; 8.8 fixed point, big-endian: pixel at A_X, fraction at A_X+1
A_Y = 4
A_RECT0 = 6                     ; x, y, w, h last drawn on page 0 (w = 0: nothing drawn)
A_RECT1 = 10                    ; the same for page 1

F_ACTIVE = 1
F_VISIBLE = 2
F_PLAYER = 4                    ; moved by the D-pad

; Pad bits (pad), as gc_core::button: U D L R Menu Pause Sound A
PAD_UP = 0
PAD_DOWN = 1
PAD_LEFT = 2
PAD_RIGHT = 3
PAD_A = 7
; pad2: B C Power D
PAD2_B = 0
PAD2_C = 1
PAD2_D = 3

        .org $E000
ram_start:
ticks:      .ds 1               ; incremented by the Timer1 handler
done_ticks: .ds 1               ; ticks the main loop has run logic for
back_page:  .ds 1               ; the VRAM page being drawn (0 or 1); the other is shown
bg_bank:    .ds 1               ; DMBR of the scene's background image bank
pad:        .ds 1               ; buttons held (1 = pressed)
pad2:       .ds 1
pad_new:    .ds 1               ; pressed since the previous tick
pad2_new:   .ds 1

        .org $E100
actors:     .ds ACTOR_SIZE * MAX_ACTORS
ram_end:
