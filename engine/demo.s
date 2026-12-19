; Engine demo: a room and a garden joined by a door, a walking hero and an old man who
; steps aside when you talk to him. Hand-written data until the phase 4 compiler exists.

        .title "DEMO"
        .program_id 0
        .chip 256K

        .include "ram.s"

        .bank $20
        .org $4020
        .include "engine.s"

; ---------------------------------------------------------------- variables
V_TALKS = 0                     ; times the old man was talked to
V_VISITS = 1                    ; times the room was entered
V_ANSWER = 2                    ; the last answer to the old man (0 yes, 1 no)
FL_MET = 0                      ; the old man has been talked to
PLAYER_SPEED = $0100            ; a pixel a tick
; Platformer physics (engine.s, move_platform): not used here, which has no platformer
GRAVITY = $0040
JUMP_VY = $FC00
MAX_FALL = $0400
ANIM_JUMP = 0
ANIM_FALL = 0
ANIM_CLIMB = 0
ANIM_RUN = ANIM_WALK
RUN_MASK = 0                    ; no run button
RUN_SPEED = $0200
JUMP_FIXED = 0
ANIM_ROLL = ANIM_JUMP
; A shmup's shot (engine.s, fire): none here
SHOT_SPRITE = $FF
SHOT_DIR = DIR_UP
SHOT_SPEED = $0200
SHOT_GROUP = GROUP_1
SHOT_COOLDOWN = 10
var_init:                       ; every variable starts at 0
VAR_INIT_LEN = 0
g_levels:                       ; no levels (vm.s, op_level): only the scene after them
        .db 0
        .dw start_scene, 0, 0
        .db $FF

; ---------------------------------------------------------------- far pointers
; Scenes and scripts are referred to by these, in the engine's banks; the data is in bank $28.
start_scene:   farptr scene_room
fp_garden:     farptr scene_garden
fp_room_init:  farptr room_init
fp_to_garden:  farptr to_garden
fp_to_room:    farptr to_room
fp_man_talk:   farptr man_talk

        .include "assets.s"     ; ends in the data bank

; ---------------------------------------------------------------- scenes
scene_room:
        .dw scene_room_end - scene_room - 2
        .dw SCREEN_W, SCREEN_H  ; one screen: one background block, its image bank
        .db 0                  ; its index (the room objects name)
        .db 1, ROOM
        farptr room_grid
        .dw fp_room_init
        .db 1                   ; triggers: x, y, w, h (words), enter script, leave script
        .dw 196, 64, 4, 32
        .dw fp_to_garden, 0
        .db 2                   ; actors: flags, sprite, x, y (words), facing, talk script
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, SPR_HERO
        .dw 40, 80
        .db DIR_DOWN
        .dw 0
        .db F_ACTIVE | F_VISIBLE | F_SOLID, SPR_MAN
        .dw 140, 60
        .db DIR_DOWN
        .dw fp_man_talk
        .dw 0, 0                ; touch: no script for a tap or a let-go, no touch regions
        .db 0
scene_room_end:

scene_garden:
        .dw scene_garden_end - scene_garden - 2
        .dw SCREEN_W, SCREEN_H
        .db 1                  ; its index (the room objects name)
        .db 1, GARDEN
        farptr garden_grid
        .dw 0
        .db 1
        .dw 0, 64, 4, 32
        .dw fp_to_room, 0
        .db 1
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, SPR_HERO
        .dw 100, 130
        .db DIR_DOWN
        .dw 0
        .dw 0
        .db 0
scene_garden_end:

; ---------------------------------------------------------------- scripts
; The doors.
to_garden:
        .db OP_SCENE
        .dw fp_garden
        .db 10, 77, OP_STOP
to_room:
        .db OP_SCENE
        .dw start_scene
        .db 182, 77, OP_STOP

; Count visits; from the third, the old man waits by the rug instead.
room_init:
        .db OP_LOAD, V_VISITS, OP_PUSHB, 1, OP_ALU, ALU_ADD, OP_STORE, V_VISITS
        .db OP_LOAD, V_VISITS, OP_PUSHB, 3, OP_ALU, ALU_GE
        .db OP_JZ
        .dw .done
        .db OP_APOS, 1, 110, 90
.done:  .db OP_STOP

; Talking to the old man: he greets you and offers to step aside; if you say yes he walks
; aside and back. Either way he remembers it.
man_talk:
        .db OP_LOCK
        .db OP_LOAD, V_TALKS, OP_PUSHB, 1, OP_ALU, ALU_ADD, OP_STORE, V_TALKS
        .db OP_TEXT
        .dw msg_hello
        .db OP_CHOICE
        .dw msg_ask
        .db $FF                 ; B does nothing
        .db OP_DUP, OP_STORE, V_ANSWER
        .db OP_JNZ
        .dw .no
        .db OP_TEXT
        .dw msg_yes
        .db OP_AMOVE, SELF, 160, 60
        .db OP_WAIT
        .dw 30
        .db OP_AMOVE, SELF, 140, 60
        .db OP_AFACE, SELF, DIR_DOWN
        .db OP_JMP
        .dw .end
.no:    .db OP_TEXT
        .dw msg_no
.end:   .db OP_PUSHB, 1, OP_SETFLAG
        .dw FL_MET
        .db OP_UNLOCK, OP_STOP

msg_hello: .db "HELLO, TRAVELLER!\nTHE GARDEN IS THROUGH\nTHE DOOR TO THE EAST.", 0
msg_ask:   .db "SHALL I STEP ASIDE?\n  YES\n  NO", 0
msg_yes:   .db "VERY WELL.", 0
msg_no:    .db "AS YOU WISH.", 0

; ---------------------------------------------------------------- the text bank
        .bank $2A               ; run at 6000 through MMU3 (engine.s, tx_show_text)
        .org $6000
        .include "text.s"

PT_FONT_BANK = 0                ; no printed text here (text.s, print_draw)
PT_FONT_X = 0
PT_FONT_Y = 0

; ---------------------------------------------------------------- the motion bank
        .bank $2B               ; run at 6000 through MMU3 (engine.s, move_actor)
        .org $6000
        .include "motion.s"

; ---------------------------------------------------------------- the save bank
        .bank $2C               ; run at 6000 through MMU3 (engine.s, op_save)
        .org $6000
        .include "save.s"
g_obj:  .db 0                   ; no objects
