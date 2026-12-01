; VM test ROM: one scene whose init script exercises every opcode and leaves its results
; in global variables for crates/gcs/src/demo.rs (vm_ops_compute) to check.

        .title "VMTEST"
        .program_id 0
        .chip 256K

        .include "ram.s"

        .bank $20
        .org $4020
        .include "engine.s"

start_scene:
        .db ROOM
        .dw room_grid
        .dw t_init
        .db 0                   ; no exits
        .db 1
        .db F_ACTIVE | F_VISIBLE | F_PLAYER, SPR_HERO, 40, 110, DIR_DOWN    ; drawn at y 100-115: under the box's top edge
        .dw 0

; Results: v0..v14 as listed in the test, v15 = $BEEF when the script got to the end.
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
        .dw .sub                                                                ; v7 = 99
        .db OP_START
        .dw .other                                                              ; v8 = 77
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
        .db OP_PUSH
        .dw $BEEF
        .db OP_STORE, 15
        ; A text box: lowercase drawn as uppercase, ~ as ?, a 34-character line cut to 31,
        ; and a fourth line dropped.
        .db OP_TEXT
        .dw .msg
        .db OP_STOP
.msg:   .db "Lower case: abc~\n0123456789012345678901234567890123\nLINE 3\nLINE 4", 0
.sub:   .db OP_PUSHB, 99, OP_STORE, 7, OP_RET
.other: .db OP_PUSHB, 77, OP_STORE, 8, OP_STOP

        .include "assets.s"
