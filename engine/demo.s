; Engine demo: a room and a garden joined by a door, a walking hero and an old man.
; Hand-written data until the phase 4 compiler exists; `gcs demo` draws the images and
; collision grids (crates/gcs/src/demo.rs, which also lists the frames in this order).

        .title "DEMO"
        .program_id 0
        .chip 256K

        .include "ram.s"

        .bank $20
        .org $4020
        .include "engine.s"

; ---------------------------------------------------------------- scenes
ROOM = bank(room_bank) / 2      ; DMBR of each image bank
GARDEN = bank(garden_bank) / 2
SPR_HERO = 0
SPR_MAN = 1
start_scene = scene_room

scene_room:
        .db ROOM
        .dw room_grid
        .db 1                   ; exits: x, y, w, h, scene, arrival x, y
        .db 196, 64, 4, 32
        .dw scene_garden
        .db 10, 77
        .db 2                   ; actors: flags, sprite, x, y, facing
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, SPR_HERO, 40, 80, DIR_DOWN
        .db F_ACTIVE | F_VISIBLE | F_SOLID, SPR_MAN, 140, 60, DIR_DOWN

scene_garden:
        .db GARDEN
        .dw garden_grid
        .db 1
        .db 0, 64, 4, 32
        .dw scene_room
        .db 182, 77
        .db 1
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, SPR_HERO, 100, 130, DIR_DOWN

room_grid:   .incbin "room.grid"        ; 25 x 20 cells, row by row, 1 = solid
garden_grid: .incbin "garden.grid"

; ---------------------------------------------------------------- sprites
sprites: .dw spr_hero, spr_man

; Hitbox w, h; animation count; then per animation its down, up, right, left versions.
spr_hero:
        .db 10, 6, 2
        .dw hero_idle_d, hero_idle_u, hero_idle_r, hero_idle_l
        .dw hero_walk_d, hero_walk_u, hero_walk_r, hero_walk_l
; Animations: flags (bit 0 mirrored), steps, then frame and ticks per step.
hero_idle_d: .db 0, 1, F_HERO_D0, 255
hero_idle_u: .db 0, 1, F_HERO_U0, 255
hero_idle_r: .db 0, 1, F_HERO_R0, 255
hero_idle_l: .db 1, 1, F_HERO_R0, 255
hero_walk_d: .db 0, 2, F_HERO_D1, 8, F_HERO_D2, 8
hero_walk_u: .db 0, 2, F_HERO_U1, 8, F_HERO_U2, 8
hero_walk_r: .db 0, 2, F_HERO_R1, 8, F_HERO_R2, 8
hero_walk_l: .db 1, 2, F_HERO_R1, 8, F_HERO_R2, 8

spr_man:
        .db 12, 6, 1
        .dw man_idle, man_idle, man_idle, man_idle
man_idle: .db 0, 2, F_MAN0, 110, F_MAN1, 10     ; blinks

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
; Banks $21-$23 stay free: with program id 0, security check 2 adjusts one of the bytes
; at 5673 and 6B41 (file offsets), which only works while they are unused.
        .bank $24               ; image bank $12 = memory banks $24-$25
        .org $6000
room_bank:
        .incbin "room.bin"      ; background in sheet 0-199 x 0-159, sprite frames below
        .bank $26               ; image bank $13
        .org $6000
garden_bank:
        .incbin "garden.bin"
