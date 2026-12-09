; Demo assets shared by demo.s and vmtest.s: sprites, frames, collision grids and image
; banks. `gcs demo` draws the images and grids (crates/gcs/src/demo.rs, which lists the
; frames in this order). Include it after the far pointers: it ends in the data bank ($28,
; read through MMU4 at $8000) after the grids, where the including file puts its scenes and
; scripts.

ROOM = bank(room_bank) / 2      ; DMBR of each image bank
GARDEN = bank(garden_bank) / 2
SPR_HERO = 0
SPR_MAN = 1

sprites: .dw spr_hero, spr_man

; Hitbox w, h; its offset from the origin x, y; entry count; then per entry an animation
; number and its down, up, right, left versions. The demo's origin is the hitbox's top-left.
spr_hero:
        .db 10, 6, 0, 0, 2
        .db ANIM_IDLE
        .dw hero_idle_d, hero_idle_u, hero_idle_r, hero_idle_l
        .db ANIM_WALK
        .dw hero_walk_d, hero_walk_u, hero_walk_r, hero_walk_l
; Animations: flags (AF_MIRROR), steps, the next animation ($FF: none), then frame (word,
; high byte first) and ticks per step.
hero_idle_d: .db 0, 1, $FF, 0, F_HERO_D0, 255
hero_idle_u: .db 0, 1, $FF, 0, F_HERO_U0, 255
hero_idle_r: .db 0, 1, $FF, 0, F_HERO_R0, 255
hero_idle_l: .db 1, 1, $FF, 0, F_HERO_R0, 255
hero_walk_d: .db 0, 2, $FF, 0, F_HERO_D1, 8, 0, F_HERO_D2, 8
hero_walk_u: .db 0, 2, $FF, 0, F_HERO_U1, 8, 0, F_HERO_U2, 8
hero_walk_r: .db 0, 2, $FF, 0, F_HERO_R1, 8, 0, F_HERO_R2, 8
hero_walk_l: .db 1, 2, $FF, 0, F_HERO_R1, 8, 0, F_HERO_R2, 8
; The old man blinks when standing; he walks with his standing frame.
spr_man:
        .db 12, 6, 0, 0, 2
        .db ANIM_IDLE
        .dw man_idle, man_idle, man_idle, man_idle
        .db ANIM_WALK
        .dw man_walk, man_walk, man_walk, man_walk
man_idle: .db 0, 2, $FF, 0, F_MAN0, 110, 0, F_MAN1, 10
man_walk: .db 0, 1, $FF, 0, F_MAN0, 255
frame_events:                   ; none

; Frames: image bank, sheet x, sheet y, w, h, dx, dy (hitbox to frame top-left), 0.
F_HERO_D0 = 0
F_HERO_D1 = 1
F_HERO_D2 = 2
F_HERO_U0 = 3
F_HERO_U1 = 4
F_HERO_U2 = 5
F_HERO_R0 = 6
F_HERO_R1 = 7
F_HERO_R2 = 8
F_MAN0 = 9
F_MAN1 = 10
frames: .db ROOM,   0, 160, 16, 16, -3, -10, 0
        .db ROOM,  16, 160, 16, 16, -3, -10, 0
        .db ROOM,  32, 160, 16, 16, -3, -10, 0
        .db ROOM,  48, 160, 16, 16, -3, -10, 0
        .db ROOM,  64, 160, 16, 16, -3, -10, 0
        .db ROOM,  80, 160, 16, 16, -3, -10, 0
        .db ROOM,  96, 160, 16, 16, -3, -10, 0
        .db ROOM, 112, 160, 16, 16, -3, -10, 0
        .db ROOM, 128, 160, 16, 16, -3, -10, 0
        .db ROOM, 144, 160, 16, 16, -2, -10, 0
        .db ROOM, 160, 160, 16, 16, -2, -10, 0

; ---------------------------------------------------------------- image banks
; Banks $22-$23 stay free: with program id 0, security check 2 adjusts one of the bytes
; at 5673 and 6B41 (file offsets), which only works while they are unused. Code and data
; above may run on into bank $21 (mapped at MMU3).
        .bank $24               ; image bank $12 = memory banks $24-$25
        .org $6000
room_bank:
        .incbin "room.bin"      ; background in sheet 0-199 x 0-159, sprite frames below
        .bank $26               ; image bank $13
        .org $6000
garden_bank:
        .incbin "garden.bin"

; ---------------------------------------------------------------- data bank
        .bank $28
        .org $8000
room_grid:   .incbin "room.grid"        ; 25 x 20 cells, row by row, 1 = solid
garden_grid: .incbin "garden.grid"
