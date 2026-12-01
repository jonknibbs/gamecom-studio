; Engine RAM layout (extended RAM, E000-F7FF; F800- belongs to the BIOS). docs/engine.md.

MAX_ACTORS = 16
ACTOR_SIZE = 32

; Actor fields (offsets into an actor record)
A_FLAGS = 0                     ; F_* bits
A_SPRITE = 1                    ; sprite id (index into `sprites`)
A_X = 2                         ; hitbox top-left, 8.8 fixed point, big-endian:
A_Y = 4                         ;   pixel at A_X, fraction at A_X+1
A_RECT0 = 6                     ; x, y, w, h last drawn on page 0 (w = 0: nothing drawn)
A_RECT1 = 10                    ; the same for page 1
A_ANIM = 14                     ; animation id (ANIM_*)
A_DIR = 15                      ; facing (DIR_*)
A_STEP = 16                     ; step within the animation
A_TIMER = 17                    ; ticks left on this step
A_FRAME = 18                    ; frame index (into `frames`) being shown
A_MIRROR = 19                   ; 1: draw mirrored left-right
; 20-31 free: script thread, actor variables (milestone 3)

F_ACTIVE = 1
F_VISIBLE = 2
F_PLAYER = 4                    ; moved by the D-pad
F_SOLID = 8                     ; blocks other actors

ANIM_IDLE = 0
ANIM_WALK = 1
DIR_DOWN = 0
DIR_UP = 1
DIR_RIGHT = 2
DIR_LEFT = 3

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
scene_grid: .ds 2               ; the scene's collision grid (GRID_W x GRID_H bytes)
scene_exits: .ds 2              ; the scene's exit list (count, then 8-byte exits)
next_scene: .ds 2               ; scene to change to after this tick (0: none)
next_x:     .ds 1               ; where the player arrives in it
next_y:     .ds 1
grid_cx0:   .ds 1               ; grid_hit's cell range
grid_cx1:   .ds 1
grid_cy1:   .ds 1

        .org $E100
actors:     .ds ACTOR_SIZE * MAX_ACTORS
actors_end:
ram_end:
