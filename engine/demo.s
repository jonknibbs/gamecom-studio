; Engine demo: one room, a player and an NPC. Hand-written data until the phase 4
; compiler exists; `gcs demo` draws room.bin (crates/gcs/src/demo.rs).

        .title "DEMO"
        .program_id 0
        .chip 256K

        .include "ram.s"

        .bank $20
        .org $4020
        .include "engine.s"

; ---------------------------------------------------------------- data
ROOM = bank(room_bank) / 2      ; DMBR of the room's image bank

start_scene:
        .db ROOM                ; background
        .db 2                   ; actors: flags, frame, x, y
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, 0, 40, 72
        .db F_ACTIVE | F_VISIBLE, 1, 140, 56

; Frames: image bank, sheet x, sheet y, width, height (screen terms; see demo.rs)
frames: .db ROOM, 0, 160, 16, 16        ; 0: hero
        .db ROOM, 16, 160, 16, 16       ; 1: old man

; ---------------------------------------------------------------- image banks
        .bank $22               ; image bank $11 = memory banks $22 and $23
        .org $6000
room_bank:
        .incbin "room.bin"      ; 16 KiB: background in sheet 0-199 x 0-159, sprites below
