; VM test ROM: one scene whose init script exercises every opcode and leaves its results
; in global variables for crates/gcs/src/demo.rs (vm_ops_compute) to check.

        .title "VMTEST"
        .program_id 0
        .chip 256K

        .include "ram.s"

        .bank $20
        .org $4020
        .include "engine.s"

PLAYER_SPEED = $0100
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
var_init:
        .dw 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        .dw 0, 0, 0, 0, 0, 0, 0
        .dw 1234                ; v31 starts at 1234
VAR_INIT_LEN = 64
g_levels:                       ; no levels (vm.s, op_level): only the scene after them
        .db 0
        .dw start_scene, 0, 0
        .db $FF

; Far pointers to the scene and scripts, which are in the data bank ($28).
start_scene: farptr scene
fp_init:     farptr t_init
fp_sub:      farptr t_sub
fp_other:    farptr t_other
fp_owned:    farptr t_owned
fp_locker:   farptr t_locker

        .include "assets.s"     ; ends in the data bank

scene:
        .dw scene_end - scene - 2
        .dw SCREEN_W, SCREEN_H
        .db 0                  ; its index (the room objects name)
        .db 1, ROOM
        farptr room_grid
        .dw fp_init
        .db 0                   ; no triggers
        .db 2
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, SPR_HERO
        .dw 40, 110             ; drawn at y 100-115: under the box's top edge
        .db DIR_DOWN
        .dw 0
        .db F_ACTIVE | F_VISIBLE, SPR_MAN
        .dw 100, 20
        .db DIR_DOWN
        .dw 0
        .dw 0, 0                ; touch: none
        .db 0
scene_end:

; Results: v0..v14 and v16..v31 as listed in the test, v15 = $BEEF when the script got to
; the end.
t_init:
        .db OP_PUSHB, 7, OP_PUSHB, 6, OP_ALU, ALU_MUL, OP_STORE, 0              ; 42
        .db OP_PUSH
        .dw 1000
        .db OP_PUSHB, 7, OP_ALU, ALU_DIV, OP_STORE, 1                           ; 142
        .db OP_PUSH
        .dw 1000
        .db OP_PUSHB, 7, OP_ALU, ALU_MOD, OP_STORE, 2                           ; 6
        .db OP_PUSH
        .dw -5
        .db OP_PUSHB, 3, OP_ALU, ALU_LT, OP_STORE, 3                            ; 1 (signed)
        .db OP_PUSH
        .dw 300
        .db OP_PUSH
        .dw 300
        .db OP_ALU, ALU_MUL, OP_STORE, 4                                        ; 90000 & $FFFF
        ; v5 = 1 + 2 + ... + 10, counting down in the player's actor variable 0
        .db OP_PUSHB, 0, OP_STORE, 5, OP_PUSHB, 10, OP_STOREL, 0
.sum:   .db OP_LOAD, 5, OP_LOADL, 0, OP_ALU, ALU_ADD, OP_STORE, 5
        .db OP_LOADL, 0, OP_PUSHB, 1, OP_ALU, ALU_SUB, OP_DUP, OP_STOREL, 0
        .db OP_JNZ
        .dw .sum                                                                ; 55
        ; v6 = flag 100 (set) + flag 101 (clear)
        .db OP_PUSHB, 1, OP_SETFLAG
        .dw 100
        .db OP_FLAG
        .dw 100
        .db OP_FLAG
        .dw 101
        .db OP_ALU, ALU_ADD, OP_STORE, 6                                        ; 1
        .db OP_CALL
        .dw fp_sub                                                                ; v7 = 99
        .db OP_START
        .dw fp_other                                                              ; v8 = 77
        .db OP_WAIT
        .dw 10
        .db OP_PUSHB, 1, OP_STORE, 9                                            ; 1, ten ticks on
        .db OP_PUSHB, 6, OP_RND, OP_STORE, 10                                   ; 0-5
        ; v11: one bit per comparison: 3 = 3, 3 != 4, 4 > 3, 3 <= 3, -1 >= -2
        .db OP_PUSHB, 3, OP_PUSHB, 3, OP_ALU, ALU_EQ
        .db OP_PUSHB, 3, OP_PUSHB, 4, OP_ALU, ALU_NE, OP_PUSHB, 2, OP_ALU, ALU_MUL, OP_ALU, ALU_OR
        .db OP_PUSHB, 4, OP_PUSHB, 3, OP_ALU, ALU_GT, OP_PUSHB, 4, OP_ALU, ALU_MUL, OP_ALU, ALU_OR
        .db OP_PUSHB, 3, OP_PUSHB, 3, OP_ALU, ALU_LE, OP_PUSHB, 8, OP_ALU, ALU_MUL, OP_ALU, ALU_OR
        .db OP_PUSH
        .dw -1
        .db OP_PUSH
        .dw -2
        .db OP_ALU, ALU_GE, OP_PUSHB, 16, OP_ALU, ALU_MUL, OP_ALU, ALU_OR, OP_STORE, 11    ; 31
        .db OP_PUSHB, 0, OP_ALU, ALU_NOT, OP_STORE, 12                          ; 1
        .db OP_PUSHB, 5, OP_ALU, ALU_NEG, OP_STORE, 13                          ; -5
        .db OP_PUSH
        .dw $F0F0
        .db OP_PUSH
        .dw $FF00
        .db OP_ALU, ALU_XOR, OP_PUSH
        .dw $0FF0
        .db OP_ALU, ALU_AND, OP_STORE, 14                                       ; $0FF0
        ; v16, v17: PICK and PUT
        .db OP_PUSHB, 5, OP_PUSHB, 6, OP_PICK, 1, OP_STORE, 16                 ; 5
        .db OP_PUSHB, 9, OP_PUT, 1, OP_DROP, OP_STORE, 17                       ; 9
        ; v18-v23: signed division and remainder, min, max, abs
        .db OP_PUSH
        .dw -7
        .db OP_PUSHB, 2, OP_ALU, ALU_DIV, OP_STORE, 18                          ; -3
        .db OP_PUSH
        .dw -7
        .db OP_PUSHB, 2, OP_ALU, ALU_MOD, OP_STORE, 19                          ; -1
        .db OP_PUSHB, 7, OP_PUSH
        .dw -2
        .db OP_ALU, ALU_DIV, OP_STORE, 20                                       ; -3
        .db OP_PUSHB, 3, OP_PUSH
        .dw -4
        .db OP_ALU, ALU_MIN, OP_STORE, 21                                       ; -4
        .db OP_PUSHB, 3, OP_PUSH
        .dw -4
        .db OP_ALU, ALU_MAX, OP_STORE, 22                                       ; 3
        .db OP_PUSH
        .dw -9
        .db OP_ALU, ALU_ABS, OP_STORE, 23                                       ; 9
        ; v24, v25: the player's origin (the demo sprites' origin is the hitbox corner)
        .db OP_AGET, 0, 0, OP_STORE, 24                                         ; 40
        .db OP_AGET, 0, 1, OP_STORE, 25                                         ; 110
        ; The old man: put him at 150, 20, then walk him to 160, 20 without waiting
        .db OP_PUSHB, 150, OP_PUSHB, 20, OP_APOSV, 1
        .db OP_AGET, 1, 0, OP_STORE, 26                                         ; 150
        .db OP_PUSHB, 160, OP_PUSHB, 20, OP_AMOVEV, 1, 0
        .db OP_AGET, 1, 0, OP_STORE, 27                                         ; 150: not yet
        .db OP_STARTA, 1
        .dw fp_owned                                                              ; his variable 0 = 33
        .db OP_START
        .dw fp_locker
        .db OP_WAIT
        .dw 20
        .db OP_AFACEA, 1, 0                                                     ; the player is left and below
        .db OP_AGET, 1, 2, OP_STORE, 28                                         ; DIR_LEFT
        .db OP_AGET, 1, 0, OP_STORE, 29                                         ; 160: arrived
        .db OP_AGET, 1, 3, OP_STORE, 30                                         ; visible: 1
        .db OP_PUSH
        .dw $BEEF
        .db OP_STORE, 15
        ; A text box: lowercase drawn as uppercase, ~ as ?, a 34-character line cut to 31,
        ; and a fourth line dropped.
        .db OP_TEXT
        .dw .msg
        ; Values in text: the first one pops first.
        .db OP_PUSHB, 0, OP_LOAD, 31, OP_PUSH
        .dw -1234
        .db OP_TEXT
        .dw .values
        .db OP_STOP
.msg:   .db "Lower case: abc~\n0123456789012345678901234567890123\nLINE 3\nLINE 4", 0
.values: .db "VALUE ", 1, " AND ", 1, "\nZERO ", 1, 0
t_owned: .db OP_PUSHB, 33, OP_STOREL, 0, OP_STOP
t_locker: .db OP_LOCK, OP_STOP                                                  ; unlocks as it stops
t_sub:   .db OP_PUSHB, 99, OP_STORE, 7, OP_RET
t_other: .db OP_PUSHB, 77, OP_STORE, 8, OP_STOP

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
