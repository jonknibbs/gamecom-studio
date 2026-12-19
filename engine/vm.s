; Script VM (engine v0 milestone 3). docs/engine.md, "Scripts".
;
; Up to MAX_THREADS threads, each with a PC, a 16-word stack and a wait state. Every tick,
; each thread that is not waiting runs until it yields (a wait, or VM_BUDGET instructions).
; Values are 16-bit. While running: rr12 = the script PC, rr14 = the thread record.
; Handlers may use r0-r4 and r7-r11; r5 belongs to the scheduler.

VM_BUDGET = 100                 ; instructions per thread per tick at most

; Opcodes. Operands follow the opcode byte; words are big-endian.
OP_STOP = 0                     ; end the thread
OP_PUSH = 1                     ; word: push it
OP_PUSHB = 2                    ; byte: push it
OP_LOAD = 3                     ; var: push global variable
OP_STORE = 4                    ; var: pop into global variable
OP_LOADL = 5                    ; n: push the owner's actor variable n (0-3)
OP_STOREL = 6                   ; n: pop into the owner's actor variable n
OP_FLAG = 7                     ; flag (word): push 1 if set, else 0
OP_SETFLAG = 8                  ; flag (word): pop; set the flag if non-zero, else clear it
OP_ALU = 9                      ; ALU_* : pop b, pop a, push a op b (unary: pop a)
OP_JMP = 10                     ; address
OP_JZ = 11                      ; address: pop; jump if zero
OP_JNZ = 12                     ; address: pop; jump if not zero
OP_CALL = 13                    ; far pointer: push the return address and bank, jump
OP_RET = 14                     ; pop the bank and the return address
OP_WAIT = 15                    ; ticks (word)
OP_WAITV = 16                   ; pop ticks
OP_WAITBTN = 17                 ; pad mask, pad2 mask: wait until one of those buttons is
                                ; newly pressed
OP_LOCK = 18                    ; the D-pad stops moving the player until UNLOCK, or until
                                ; this thread stops
OP_UNLOCK = 19
OP_AMOVE = 20                   ; actor, x, y: walk there (ignores collision), wait until there
OP_APOS = 21                    ; actor, x, y: put it there
OP_AFACE = 22                   ; actor, facing
OP_ASHOW = 23                   ; actor
OP_AHIDE = 24                   ; actor
OP_SCENE = 25                   ; scene (word), x, y: change scene (ends every thread)
OP_RND = 26                     ; pop n, push a random number 0 .. n-1
OP_DUP = 27
OP_DROP = 28
OP_START = 29                   ; address: start a thread with the same owner
OP_TEXT = 30                    ; string: show it in the text box, wait for A, close it
OP_CHOICE = 31                  ; string, cancel: prompt and options; push the chosen option
                                ; (0-1), or the cancel index when B is pressed ($FF: B
                                ; does nothing)
OP_PICK = 32                    ; n: push a copy of the stack entry n below the top
OP_PUT = 33                     ; n: pop, then store it in the entry n below the top
OP_AGET = 34                    ; actor, property: push its origin x (0), origin y (1),
                                ; facing (2) or visibility (3: 1/0)
OP_AMOVEV = 35                  ; actor, wait: pop y, x (origin); walk there; wait=1: until
                                ; it arrives
OP_APOSV = 36                   ; actor: pop y, x (origin); put it there
OP_AFACEA = 37                  ; actor, other: face towards the other actor
OP_STARTA = 38                  ; actor, address: start a thread owned by that actor
OP_SCENEV = 39                  ; scene (word), facing ($FF: keep): pop y, x (the player's
                                ; origin there); change scene
OP_SAVE = 40                    ; table: write the saved variables into the BIOS record
OP_LOADSAVE = 41                ; table: read them back and push 1, or push 0 if no save
OP_HASSAVE = 42                 ; table: push 1 if there is a save, else 0
OP_ERASE = 43                   ; table: the record no longer counts as a save
OP_ENGINE = 44                  ; value: push an engine value (ENGINE_*)
OP_MUSIC = 45                   ; song (word): play it from the start (0: stop the music)
OP_SFX = 46                     ; effect (word): play it on its channel, over the music
OP_PWSHOW = 47                  ; table (word), bytes, chars: show the password; wait for A
OP_PWENTER = 48                 ; table, bytes, chars: the entry screen; push 1 if a password
                                ; was entered (its variables loaded), else 0
OP_AANIM = 49                   ; actor, animation, wait: play it from the start; idle and
                                ; walk leave it alone until it ends (once) or ARELEASE.
                                ; wait = 1: until it ends
OP_ARELEASE = 50                ; actor: back to idle and walk
OP_APAL = 51                    ; actor, DMPL, ticks: draw it with that pen map (ticks 0:
                                ; from now on; else a flash for that many ticks)
OP_AWAITSIG = 52                ; actor, signal: wait until its animation sends the signal
OP_AEND = 53                    ; actor, script (word): its animation-end script (0: none)
OP_AMOVET = 54                  ; actor, type, speed (word), width: how it moves itself
                                ; (MOVE_*; width: a zigzag's sway)
OP_ASPEED = 55                  ; actor, speed (word): pixels a tick, 8.8 (the player's too)
OP_AHIT = 56                    ; actor, group, hit-by groups, script (word), stomped script
                                ; (word): its collision group, what starts its hit script,
                                ; and what landing on it starts
OP_ALAUNCH = 57                 ; actor, sprite, way (DIR_*, diagonals too; $FF: the actor's
                                ; facing), speed (word), group, lifetime: a projectile
OP_AREMOVE = 58                 ; actor: remove it (not the player); its scripts end
OP_TEXTTOP = 59                 ; string: as TEXT, in a box at the top of the screen
OP_CHOICEG = 60                 ; string, cancel, count: as CHOICE with 3-4 options, two to
                                ; a line (the D-pad moves across and down)
OP_NUMBER = 61                  ; string, least (word), most (word): pop the starting value;
                                ; a number entry below the prompt; push the number chosen
OP_ATTACH = 62                  ; slot, pad mask, pad2 mask, script (word): a press of the
                                ; button starts the script, owned by this thread's owner
OP_DETACH = 63                  ; slot: no script for that button
OP_TRANS = 64                   ; transition (FX_FADE, FX_FLASH): the next scene change goes
                                ; through it
OP_SHAKE = 65                   ; ticks, pixels: shake the screen (doesn't wait)
OP_PRINT = 66                   ; string, column ($FF: centred), row, ink (0 dark, 1 light):
                                ; print it on the screen, over the picture (text.s)
OP_CLEARTXT = 67                ; first row, last row: clear the printed text there
OP_MENU = 68                    ; actor, count, column, column 2, row, flags (MN_*), start,
                                ; cancel ($FF: none), dx, dy, a string (word) per option: pop
                                ; the options shown (bit n: option n); push the option picked
OP_LEVEL = 69                   ; pop n: go to level n (cur_level = n) or, if n is 0 or past the
                                ; last, to the scene after the last (cur_level = 0)
OP_OBJAT = 70                   ; object, room, cell x, cell y: the object goes there (room
                                ; OB_GONE: out of the world; save.s, ob_at)
OP_OBJWHERE = 71                ; object: push its room (a scene's index, OB_CARRIED, OB_GONE)
OP_OBJNEAR = 72                 ; object, pixels: push 1 if it's in this scene within that many
                                ; pixels of the player, else 0
OP_OBJRESET = 73                ; every object back at its home
OP_OBJDROP = 74                 ; object ($FF: the one last picked in the inventory): put it
                                ; where the player stands; push 1, or 0 if no slot is free
OP_INVMENU = 75                 ; actor, column, column 2, row, flags, cancel: MENU of the
                                ; objects carried (save.s, iv_menu); push the option picked
OP_INV = 76                     ; what: push 0 the objects carried, 1 the one last picked
OP_INVPICK = 77                 ; pop the inventory menu's pick: the object last picked
OP_USEON = 78                   ; kind, n: push 1 if the player faces actor n (kind 0, as
                                ; talking needs) or stands in trigger n (kind 1), else 0
OP_TAP = 79                     ; what the last tap was on (save.s, ob_tap: tap_res, tap_actor);
                                ; an actor: the player turns to face it
OP_TALK = 80                    ; the actor TAP found starts its talk script, as the talk button
                                ; starts it
VM_OP_COUNT = 81
ENGINE_TOUCH_COL = 0            ; the last touch cell
ENGINE_TOUCH_ROW = 1
ENGINE_TICK = 2                 ; ticks since power-on
ENGINE_SCENE = 3                ; the scene playing (its word)
ENGINE_CHOICE = 4               ; the option last picked in a choice
ENGINE_LEVEL = 5                ; the level playing (1-based; 0 before any or after the last)
ENGINE_ROOM = 6                 ; the scene playing's index, the room objects name
ENGINE_HELD = 7                 ; 1 while the stylus is held, else 0
ENGINE_TAP = 8                  ; what the last TAP found (tap_res)

; ALU operations (OP_ALU operand). Comparisons are signed and push 1 or 0. Division
; truncates towards zero and the remainder takes the dividend's sign (x / 0 = 0,
; x % 0 = x).
ALU_ADD = 0
ALU_SUB = 1
ALU_MUL = 2
ALU_DIV = 3
ALU_MOD = 4
ALU_AND = 5
ALU_OR = 6
ALU_XOR = 7
ALU_EQ = 8
ALU_NE = 9
ALU_LT = 10
ALU_LE = 11
ALU_GT = 12
ALU_GE = 13
ALU_MIN = 14
ALU_MAX = 15
ALU_NOT = 16                    ; unary: 1 if zero, else 0
ALU_NEG = 17                    ; unary
ALU_ABS = 18                    ; unary
ALU_UNARY = ALU_NOT

SELF = $FF                      ; actor operand: the thread's owner (the player if none)

; ---------------------------------------------------------------- threads
; Start a thread at the script whose far pointer is at rr0, owned by actor r2 ($FF: none),
; if a slot is free. Uses r4, r7 and rr8; changes rr0.
thread_start:
        movw rr8, #threads
        mov r7, #MAX_THREADS
.find:  mov r4, T_STATE(rr8)
        cmp r4, #TS_FREE
        br z, .take
        addw rr8, #THREAD_SIZE
        dbnz r7, .find
        ret
.take:  mov r4, #TS_RUN
        mov T_STATE(rr8), r4
        mov T_OWNER(rr8), r2
        mov r4, @rr0
        mov T_BANK(rr8), r4
        addw rr0, #1
        movw rr0, @rr0
        movw T_PC(rr8), rr0
        clr r4
        mov T_SP(rr8), r4
        mov T_KEY(rr8), r4
        ret

; r4 = 1 if a thread owned by actor r2 is running.
thread_busy:
        movw rr8, #threads
        mov r7, #MAX_THREADS
.t:     mov r4, T_STATE(rr8)
        cmp r4, #TS_FREE
        br z, .next
        mov r4, T_OWNER(rr8)
        cmp r4, r2
        br nz, .next
        mov r4, #1
        ret
.next:  addw rr8, #THREAD_SIZE
        dbnz r7, .t
        clr r4
        ret

; Run every thread whose wait is over. While a pause menu is open (menu_open 2), only its
; thread: the others' waits hold.
run_threads:
        movw rr14, #threads
        mov r5, #MAX_THREADS
.t:     mov r0, T_STATE(rr14)
        cmp r0, #TS_FREE
        br z, .next
        mov r1, menu_open
        cmp r1, #2
        br nz, .live
        cmp r0, #TS_MENU
        br nz, .next
.live:  cmp r0, #TS_TICKS
        br nz, .move
        movw rr0, T_WAIT(rr14)
        decw rr0
        movw T_WAIT(rr14), rr0
        cmpw rr0, #0
        br nz, .next
        br .go
.move:  cmp r0, #TS_MOVE
        br nz, .btn
        mov r4, T_ARG(rr14)
        call actor_ptr
        mov r0, A_FLAGS(rr10)
        bbs r0, #4, .next       ; F_MOVING: still walking
        br .go
.btn:   cmp r0, #TS_BUTTON
        br nz, .text
        mov r0, pad_new
        and r0, T_ARG(rr14)
        mov r1, pad2_new
        and r1, T_WAIT(rr14)
        or r0, r1
        cmp r0, #0
        br z, .next
        br .go
.text:  cmp r0, #TS_TEXT
        br nz, .choice
        mov r0, pad_new
        bbc r0, #PAD_A, .next
        call tx_close_text
        br .go
.choice:
        call ui_tick
        cmp r4, #0
        br z, .next
.go:    mov r0, #TS_RUN
        mov T_STATE(rr14), r0
        call vm_run
.next:  addw rr14, #THREAD_SIZE
        dec r5
        jmp nz, .t
        ret

; A thread (rr14) in state r0 waiting on a screen of the text box (a choice or the password
; entry) or on an actor's animation. r4 = 1 when it goes on; any other state goes on at once.
ui_tick:
        cmp r0, #TS_CHOICE
        jmp z, tx_choice_tick
        cmp r0, #TS_PASSWORD
        jmp z, pw_tick
        cmp r0, #TS_NUMBER
        jmp z, tx_number_tick
        cmp r0, #TS_MENU
        jmp z, tx_menu_tick
        cmp r0, #TS_ANIM
        br z, .anim
        cmp r0, #TS_SIGNAL
        br z, .sig
        mov r4, #1
        ret
.anim:  call waited_actor
        cmp r4, #0
        br z, .over
        jmp anim_over
.sig:   call waited_actor
        cmp r4, #0
        br z, .over
        jmp sig_sent
.over:  mov r4, #1              ; the actor was removed: the wait is over
        ret

; rr10 = the actor the thread at rr14 waits on (T_ARG); r4 = 0 if it is no longer active.
waited_actor:
        mov r4, T_ARG(rr14)
        call actor_ptr
        mov r4, A_FLAGS(rr10)
        and r4, #F_ACTIVE
        ret

; r4 = 1 if the animation (T_WAIT) the thread at rr14 waits for is over for the actor at
; rr10: it has ended, or the actor plays another, or is back to idle and walk.
anim_over:
        mov r0, A_ANIM(rr10)
        cmp r0, T_WAIT(rr14)
        br nz, .yes
        mov r0, A_END(rr10)
        cmp r0, #0
        br nz, .yes
        mov r0, A_LOCKED(rr10)
        cmp r0, #0
        br z, .yes
        clr r4
        ret
.yes:   mov r4, #1
        ret

; r4 = 1 if the actor at rr10 sent the signal (T_WAIT) the thread at rr14 waits for.
sig_sent:
        clr r4
        mov r0, A_SIG(rr10)
        cmp r0, T_WAIT(rr14)
        br nz, .no
        mov r4, #1
.no:    ret

; Run the thread at rr14 until it yields, with its script's bank mapped at MMU4.
vm_run: movw rr12, T_PC(rr14)
        mov r0, T_BANK(rr14)
        mov MMU4, r0
        mov r0, #VM_BUDGET
        mov vm_steps, r0
vm_next:
        mov r0, vm_steps
        dec r0
        mov vm_steps, r0
        cmp r0, #0
        br z, vm_yield
        mov r1, (rr12)+
        cmp r1, #VM_OP_COUNT
        jmp nc, op_stop         ; not an opcode: end the thread
        sll r1
        jmp @vm_ops(r1)
vm_yield:
        movw T_PC(rr14), rr12
        ret

vm_ops: .dw op_stop, op_push, op_pushb, op_load, op_store, op_loadl, op_storel
        .dw op_flag, op_setflag, op_alu, op_jmp, op_jz, op_jnz, op_call, op_ret
        .dw op_wait, op_waitv, op_waitbtn, op_lock, op_unlock, op_amove, op_apos
        .dw op_aface, op_ashow, op_ahide, op_scene, op_rnd, op_dup, op_drop, op_start
        .dw op_text, op_choice, op_pick, op_put, op_aget, op_amovev, op_aposv, op_afacea
        .dw op_starta, op_scenev, op_save, op_loadsave, op_hassave, op_erase, op_engine
        .dw op_music, op_sfx, op_pwshow, op_pwenter, op_aanim, op_arelease, op_apal
        .dw op_awaitsig, op_aend, op_amovet, op_aspeed, op_ahit, op_alaunch, op_aremove
        .dw op_texttop, op_choiceg, op_number, op_attach, op_detach, op_trans, op_shake
        .dw op_print, op_cleartxt, op_menu, op_level, op_objat, op_objwhere, op_objnear
        .dw op_objreset, op_objdrop, op_invmenu, op_inv, op_invpick, op_useon, op_tap
        .dw op_talk

; rr10 = the actor named by the byte operand at the PC (SELF: the owner, or the player).
vm_actor:
        mov r4, (rr12)+
        cmp r4, #SELF
        br nz, actor_ptr
        mov r4, T_OWNER(rr14)
        cmp r4, #SELF
        br nz, actor_ptr
        clr r4
; rr10 = actor r4.
actor_ptr:
        clr r10
        mov r11, r4
        swap r11                ; r4 * 16 (r4 < 16)
        sll r11
        rlc r10                 ; * 32
        addw rr10, #actors
        ret

; rr2 = the address of global variable (byte operand at the PC).
vm_var: clr r2
        mov r3, (rr12)+
        sll r3
        rlc r2
        addw rr2, #vars
        ret

; rr2 = the address of the owner's actor variable (byte operand at the PC).
vm_local:
        mov r4, T_OWNER(rr14)
        cmp r4, #SELF
        br nz, .own
        clr r4
.own:   call actor_ptr
        movw rr2, rr10
        addw rr2, #A_VARS
        mov r4, (rr12)+
        sll r4
        add r3, r4
        adc r2, #0
        ret

; rr8 = the address of the stack entry n below the top (n: byte operand at the PC), and
; r4 = 1; r4 = 0 if there is no such entry.
pick_slot:
        mov r7, (rr12)+
        mov r4, T_SP(rr14)
        cmp r7, r4
        br nc, .none
        sub r4, r7
        dec r4
        call stack_slot
        mov r4, #1
        ret
.none:  clr r4
        ret

; r4 = the offset (signed) from the origin to the hitbox of the actor at rr10, along x
; (r7 = 0) or y (r7 = 1). Uses rr8.
origin_off:
        mov r4, A_SPRITE(rr10)
        call sprite_addr
        add r9, r7
        adc r8, #0
        mov r4, 2(rr8)
        ret

; Pop y, then x: an origin for the actor at rr10. box_x, box_y = its hitbox position there
; (16-bit).
pop_xy: call vm_pop
        movw box_y, rr0
        call vm_pop
        movw box_x, rr0
        clr r7
        call origin_off
        movw rr0, box_x
        call add_signed
        movw box_x, rr0
        mov r7, #1
        call origin_off
        movw rr0, box_y
        call add_signed
        movw box_y, rr0
        ret

; ---------------------------------------------------------------- opcodes
; The thread ends; if it locked the player, the player is unlocked.
op_stop:
        clr r0
        mov T_STATE(rr14), r0
        mov r0, lock
        dec r0
        cmp r0, r15
        br nz, .out
        clr r0
        mov lock, r0
.out:   ret                     ; out of vm_run

op_push:
        call vm_word
        br push_next
op_pushb:
        clr r0
        mov r1, (rr12)+
push_next:
        call vm_push
        jmp vm_next

op_load:
        call vm_var
        movw rr0, @rr2
        br push_next
op_store:
        call vm_pop
        call vm_var
        movw @rr2, rr0
        jmp vm_next

op_loadl:
        call vm_local
        movw rr0, @rr2
        br push_next
op_storel:
        call vm_pop
        call vm_local
        movw @rr2, rr0
        jmp vm_next

op_flag:
        call vm_flag
        mov r0, @rr2
        and r0, r4
        cmp r0, #0
        br z, .clear
        movw rr0, #1
        br push_next
.clear: movw rr0, #0
        br push_next
op_setflag:
        call vm_pop
        movw rr10, rr0          ; keep the value
        call vm_flag
        mov r0, @rr2
        cmpw rr10, #0
        br z, .clear
        or r0, r4
        br .store
.clear: com r4
        and r0, r4
.store: mov @rr2, r0
        jmp vm_next

op_alu: mov r7, (rr12)+
        cmp r7, #ALU_UNARY
        br nc, .unary
        call vm_pop
        movw rr2, rr0           ; b
.unary: call vm_pop             ; a
        cmp r7, #ALU_ABS + 1
        br nc, alu_done         ; unknown: leave a
        sll r7
        jmp @alu_ops(r7)
alu_done:
        jmp push_next

alu_ops:
        .dw alu_add, alu_sub, alu_mul, alu_div, alu_mod, alu_and, alu_or, alu_xor
        .dw alu_eq, alu_ne, alu_lt, alu_le, alu_gt, alu_ge, alu_min, alu_max
        .dw alu_not, alu_neg, alu_abs

alu_min: cmpw rr0, rr2
        br le, alu_done
        movw rr0, rr2
        br alu_done
alu_max: cmpw rr0, rr2
        br ge, alu_done
        movw rr0, rr2
        br alu_done
alu_abs: bbc r0, #7, alu_done
        br alu_neg

alu_add: addw rr0, rr2
        br alu_done
alu_sub: subw rr0, rr2
        br alu_done
alu_and: andw rr0, rr2
        br alu_done
alu_or: orw rr0, rr2
        br alu_done
alu_xor: xorw rr0, rr2
        br alu_done
alu_neg: movw rr2, rr0
        movw rr0, #0
        subw rr0, rr2
        br alu_done
alu_not: cmpw rr0, #0
        br z, alu_true
        br alu_false
alu_eq: cmpw rr0, rr2
        br z, alu_true
        br alu_false
alu_ne: cmpw rr0, rr2
        br nz, alu_true
        br alu_false
alu_lt: cmpw rr0, rr2
        br lt, alu_true
        br alu_false
alu_le: cmpw rr0, rr2
        br le, alu_true
        br alu_false
alu_gt: cmpw rr0, rr2
        br gt, alu_true
        br alu_false
alu_ge: cmpw rr0, rr2
        br ge, alu_true
alu_false:
        movw rr0, #0
        jmp push_next
alu_true:
        movw rr0, #1
        jmp push_next

; rr0 = a * b, low 16 bits: al*bl + ((ah*bl + al*bh) << 8).
alu_mul:
        movw rr8, rr0
        mult rr8, r3            ; al * bl
        clr r10
        mov r11, r0
        mult rr10, r3           ; ah * bl
        add r8, r11
        clr r10
        mov r11, r1
        mult rr10, r2           ; al * bh
        add r8, r11
        movw rr0, rr8
        jmp alu_done

alu_div:
        call sdiv
        jmp alu_done
alu_mod:
        call sdiv
        movw rr0, rr8
        jmp alu_done

; Signed rr0 / rr2, truncating: quotient in rr0, remainder (with the dividend's sign) in
; rr8. Uses r4, r10, r11.
sdiv:   mov r10, r0             ; bit 7: the remainder's sign
        mov r11, r0
        xor r11, r2             ; bit 7: the quotient's sign
        bbc r0, #7, .a
        com r0
        com r1
        addw rr0, #1
.a:     bbc r2, #7, .b
        com r2
        com r3
        addw rr2, #1
.b:     call udiv
        bbc r11, #7, .q
        com r0
        com r1
        addw rr0, #1
.q:     bbc r10, #7, .r
        com r8
        com r9
        addw rr8, #1
.r:     ret

op_jmp: call vm_word
        movw rr12, rr0
        jmp vm_next

op_jz:  call vm_pop
        movw rr2, rr0
        call vm_word
        cmpw rr2, #0
        br nz, .no
        movw rr12, rr0
.no:    jmp vm_next

op_jnz: call vm_pop
        movw rr2, rr0
        call vm_word
        cmpw rr2, #0
        br z, .no
        movw rr12, rr0
.no:    jmp vm_next

; CALL's operand is the callee's far pointer: the return address and the caller's bank go on
; the stack (two entries), and RET takes them back.
op_call:
        call vm_word
        movw rr2, rr0
        movw rr0, rr12          ; return address: after the operand
        call vm_push
        clr r0
        mov r1, T_BANK(rr14)
        call vm_push
        mov r0, @rr2
        mov T_BANK(rr14), r0
        mov MMU4, r0
        addw rr2, #1
        movw rr12, @rr2
        jmp vm_next

op_ret: call vm_pop             ; the caller's bank
        mov T_BANK(rr14), r1
        mov MMU4, r1
        call vm_pop
        movw rr12, rr0
        jmp vm_next

op_wait:
        call vm_word
wait_rr0:
        cmpw rr0, #0            ; 0: carry on next tick
        jmp z, vm_yield
        movw T_WAIT(rr14), rr0
        mov r0, #TS_TICKS
        mov T_STATE(rr14), r0
        jmp vm_yield
op_waitv:
        call vm_pop
        br wait_rr0

op_waitbtn:
        mov r0, (rr12)+
        mov T_ARG(rr14), r0
        mov r0, (rr12)+
        mov T_WAIT(rr14), r0
        mov r0, #TS_BUTTON
        mov T_STATE(rr14), r0
        jmp vm_yield

op_lock:
        mov r0, r15             ; the thread record's low byte, plus 1: never 0
        inc r0
        mov lock, r0
        jmp vm_next
op_unlock:
        clr r0
        mov lock, r0
        jmp vm_next

op_amove:
        call vm_actor
        mov r0, (rr12)+
        mov A_TX(rr10), r0
        mov r0, (rr12)+
        mov A_TY(rr10), r0
        clr r0
        mov A_TXH(rr10), r0
        mov A_TYH(rr10), r0
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .gone       ; not active (no player in a point-and-click scene): it
                                ; would never arrive, so don't wait for it
        and r0, #~F_COLLIDE & $FF
        or r0, #F_MOVING
        mov A_FLAGS(rr10), r0
        br amove_wait
.gone:  jmp vm_next
amove_wait:
        call actor_index
        mov T_ARG(rr14), r2
        mov r0, #TS_MOVE
        mov T_STATE(rr14), r0
        jmp vm_yield

op_apos:
        call vm_actor
        mov r0, (rr12)+
        mov A_X(rr10), r0
        mov r0, (rr12)+
        mov A_Y(rr10), r0
        clr r0
        mov A_XH(rr10), r0
        mov A_YH(rr10), r0
        mov A_X+1(rr10), r0
        mov A_Y+1(rr10), r0
        jmp vm_next

op_aface:
        call vm_actor
        mov r1, (rr12)+
        mov r0, A_ANIM(rr10)
        call set_anim
        jmp vm_next

op_ashow:
        call vm_actor
        mov r0, A_FLAGS(rr10)
        or r0, #F_VISIBLE
        br aflags
op_ahide:
        call vm_actor
        mov r0, A_FLAGS(rr10)
        and r0, #~F_VISIBLE & $FF
aflags: mov A_FLAGS(rr10), r0
        jmp vm_next

op_scene:
        call vm_word
        movw next_scene, rr0
        clr r0
        mov r1, (rr12)+
        movw next_x, rr0
        mov r1, (rr12)+
        movw next_y, rr0
        mov r0, #$FF
        mov next_dir, r0
        jmp vm_yield

op_rnd: call random             ; rr0 = random
        movw rr10, rr0
        call vm_pop             ; n
        movw rr2, rr0
        movw rr0, rr10
        call udiv
        movw rr0, rr8
        jmp push_next

; rr0 = the next number of a 16-bit Galois LFSR (taps $B400).
random: movw rr0, rng
        srl r0
        rrc r1
        br nc, .k
        xor r0, #$B4
.k:     movw rng, rr0
        ret

op_dup: call vm_pop
        call vm_push
        jmp push_next
op_drop:
        call vm_pop
        jmp vm_next

op_attach:
        call key_slot
        mov r0, (rr12)+
        mov 0(rr8), r0          ; the masks
        mov r0, (rr12)+
        mov 1(rr8), r0
        call vm_word
        movw 2(rr8), rr0        ; the script
        mov r0, T_OWNER(rr14)
        mov 4(rr8), r0
        jmp vm_next
op_trans:
        mov r0, (rr12)+
        mov next_fx, r0
        jmp vm_next
op_shake:
        mov r0, (rr12)+
        mov shake_t, r0
        mov r0, (rr12)+
        mov shake_s, r0
        jmp vm_next
op_detach:
        call key_slot
        movw rr0, #0
        movw 2(rr8), rr0
        jmp vm_next
; rr8 = the slot named by the next operand. Uses rr2.
key_slot:
        clr r2
        mov r3, (rr12)+
        mult rr2, #KEY_SIZE
        movw rr8, #keys
        addw rr8, rr2
        ret

op_start:
        call vm_word
        mov r2, T_OWNER(rr14)
        call thread_start
        jmp vm_next

op_text:
        call vm_word
        call tx_show_text
        mov r0, #TS_TEXT
        br text_wait
op_texttop:
        call vm_word
        call tx_show_text_top
        mov r0, #TS_TEXT
        br text_wait
op_number:
        call vm_word
        pushw rr0               ; the prompt
        call vm_word
        xor r0, #$80
        movw num_min, rr0
        call vm_word
        xor r0, #$80
        movw num_max, rr0
        call vm_pop             ; the starting value, above the prompt's values
        xor r0, #$80
        movw num_val, rr0
        popw rr0
        call tx_show_number
        mov r0, #TS_NUMBER
        jmp text_wait
op_choice:
        call vm_word
        clr r2                  ; one option a line
        br choice_go
op_choiceg:
        call vm_word
        mov r2, 1(rr12)         ; the count, after the cancel index
        or r2, #CHOICE_GRID
choice_go:
        call tx_show_choice
        mov r0, (rr12)+
        mov T_WAIT(rr14), r0    ; the cancel index
        mov r0, T_WAIT+1(rr14)
        bbc r0, #7, .one
        addw rr12, #1           ; CHOICEG's count
.one:   mov r0, #TS_CHOICE
text_wait:
        mov T_STATE(rr14), r0
        jmp vm_yield

op_pick:
        call pick_slot
        movw rr0, #0
        cmp r4, #0
        jmp z, push_next
        movw rr0, @rr8
        jmp push_next
op_put: call vm_pop
        call pick_slot
        cmp r4, #0
        br z, .none
        movw @rr8, rr0
.none:  jmp vm_next

op_aget:
        call vm_actor
        mov r7, (rr12)+
        cmp r7, #2
        br nc, .dir
        call origin_off         ; origin = hitbox position - offset
        neg r4
        cmp r7, #0
        br nz, .y
        mov r0, A_XH(rr10)
        mov r1, A_X(rr10)
        br .o
.y:     mov r0, A_YH(rr10)
        mov r1, A_Y(rr10)
.o:     call add_signed
        jmp push_next
.dir:   clr r0
        cmp r7, #2
        br nz, .vis
        mov r1, A_DIR(rr10)
        jmp push_next
.vis:   mov r1, A_FLAGS(rr10)
        srl r1
        and r1, #1
        jmp push_next

op_amovev:
        call vm_actor
        call pop_xy
        mov r0, box_x
        mov A_TXH(rr10), r0
        mov r0, box_x+1
        mov A_TX(rr10), r0
        mov r0, box_y
        mov A_TYH(rr10), r0
        mov r0, box_y+1
        mov A_TY(rr10), r0
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .gone       ; not active: no walk, no wait
        and r0, #~F_COLLIDE & $FF
        or r0, #F_MOVING
        mov r1, (rr12)+         ; bit 0: wait until it arrives; bit 1: stop at walls and
        bbc r1, #1, .free       ;   solid actors (F_COLLIDE)
        or r0, #F_COLLIDE
.free:  mov A_FLAGS(rr10), r0
        bbs r1, #0, .wait
        jmp vm_next
.wait:  jmp amove_wait
.gone:  addw rr12, #1            ; skip the wait operand
        jmp vm_next

op_aposv:
        call vm_actor
        call pop_xy
        mov r0, box_x
        mov A_XH(rr10), r0
        mov r0, box_x+1
        mov A_X(rr10), r0
        mov r0, box_y
        mov A_YH(rr10), r0
        mov r0, box_y+1
        mov A_Y(rr10), r0
        clr r0
        mov A_X+1(rr10), r0
        mov A_Y+1(rr10), r0
        jmp vm_next

; Face right or left if the other actor is further away across than up or down, else
; down or up (comparing hitbox positions, 16-bit).
op_afacea:
        call vm_actor
        movw rr2, rr10
        call vm_actor           ; the other: its position less this one's
        mov r0, A_XH(rr10)
        mov r1, A_X(rr10)
        mov r4, A_YH(rr10)
        mov r8, r4
        mov r4, A_Y(rr10)
        mov r9, r4
        movw rr10, rr2
        mov r4, A_XH(rr10)
        mov r2, A_X(rr10)
        sub r1, r2
        sbc r0, r4
        mov r4, A_YH(rr10)
        mov r2, A_Y(rr10)
        sub r9, r2
        sbc r8, r4
        call step_of            ; r4 = the way across, rr2 = how far
        mov r7, #DIR_RIGHT
        bbc r4, #7, .h
        mov r7, #DIR_LEFT
.h:     push r7
        push r3
        push r2
        movw rr0, rr8
        call step_of            ; the way down, how far
        movw rr8, rr2
        pop r2
        pop r3
        pop r1
        cmpw rr2, rr8
        br ugt, .set
        mov r1, #DIR_DOWN
        bbc r4, #7, .set
        mov r1, #DIR_UP
.set:   mov r0, A_ANIM(rr10)
        call set_anim
        jmp vm_next

op_starta:
        mov r2, (rr12)+
        cmp r2, #SELF
        br nz, .go
        mov r2, T_OWNER(rr14)
.go:    call vm_word
        call thread_start
        jmp vm_next

op_engine:
        mov r4, (rr12)+
        clr r0
        mov r1, touch_col
        cmp r4, #ENGINE_TOUCH_COL
        jmp z, push_next
        mov r1, touch_row
        cmp r4, #ENGINE_TOUCH_ROW
        jmp z, push_next
        mov r1, last_choice
        cmp r4, #ENGINE_CHOICE
        jmp z, push_next
        mov r1, cur_room
        cmp r4, #ENGINE_ROOM
        jmp z, push_next
        mov r1, tap_res
        cmp r4, #ENGINE_TAP
        jmp z, push_next
        cmp r4, #ENGINE_HELD
        br nz, .scene
        clr r1
        mov r2, pad2
        bbc r2, #PAD2_TAP, .up
        inc r1
.up:    jmp push_next
.scene:
        movw rr0, cur_scene
        cmp r4, #ENGINE_SCENE
        jmp z, push_next
        movw rr0, cur_level
        cmp r4, #ENGINE_LEVEL
        jmp z, push_next
        cmp r4, #ENGINE_TICK
        br nz, .none
        movw rr0, tick_count
        jmp push_next
.none:  movw rr0, #0
        jmp push_next

op_scenev:
        clr r4
        call actor_ptr          ; the player
        call pop_xy
        movw rr0, box_x
        movw next_x, rr0
        movw rr0, box_y
        movw next_y, rr0
        call vm_word
        movw next_scene, rr0
        mov r0, (rr12)+
        mov next_dir, r0
        jmp vm_yield

; LEVEL: pop n. Entry n of g_levels (a count, then 7 bytes an entry: the scene word, the
; player's hitbox x and y, a facing; entry 0 is the scene after the last level) is queued
; as the next scene, and n becomes cur_level. Past the last level, n is 0.
op_level:
        call vm_pop
        movw rr2, #g_levels
        mov r4, @rr2            ; the count
        cmp r0, #0
        br nz, .after
        cmp r4, r1
        br nc, .go
.after: clr r1
.go:    clr r0
        movw cur_level, rr0
        movw rr2, rr0           ; 7n + 1: the entry
        sll r3
        rlc r2
        sll r3
        rlc r2
        sll r3
        rlc r2
        subw rr2, rr0
        addw rr2, #g_levels + 1
        mov r0, 0(rr2)
        mov r1, 1(rr2)
        movw next_scene, rr0
        mov r0, 2(rr2)
        mov r1, 3(rr2)
        movw next_x, rr0
        mov r0, 4(rr2)
        mov r1, 5(rr2)
        movw next_y, rr0
        mov r0, 6(rr2)
        mov next_dir, r0
        jmp vm_yield

op_aanim:
        call vm_actor
        mov r0, (rr12)+
        mov r4, #1
        mov A_LOCKED(rr10), r4
        mov A_ANIM(rr10), r0
        push r0
        call restart_anim
        pop r0
        mov r1, (rr12)+
        cmp r1, #0
        br z, .go
        mov r1, A_FLAGS(rr10)
        bbc r1, #0, .go         ; not active: it doesn't animate, so don't wait
        mov T_WAIT(rr14), r0
        call actor_index
        mov T_ARG(rr14), r2
        mov r0, #TS_ANIM
        mov T_STATE(rr14), r0
        jmp vm_yield
.go:    jmp vm_next

op_arelease:
        call vm_actor
        mov r0, A_LOCKED(rr10)
        cmp r0, #0
        br z, .go
        clr r0
        mov A_LOCKED(rr10), r0
        mov A_ANIM(rr10), r0
        call restart_anim
.go:    jmp vm_next

op_apal:
        call vm_actor
        mov r0, (rr12)+
        mov r1, (rr12)+
        call set_palette
        jmp vm_next

op_awaitsig:
        call vm_actor
        mov r0, (rr12)+
        mov T_WAIT(rr14), r0
        call sig_sent           ; sent already this tick (by a step this thread started)
        cmp r4, #0
        br nz, .go
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .go         ; not active: it sends nothing, so don't wait
        call actor_index
        mov T_ARG(rr14), r2
        mov r0, #TS_SIGNAL
        mov T_STATE(rr14), r0
        jmp vm_yield
.go:    jmp vm_next

op_aend:
        call vm_actor
        call vm_word
        movw A_ENDSCR(rr10), rr0
        jmp vm_next

op_amovet:
        call vm_actor
        mov r0, (rr12)+
        mov A_MOVE(rr10), r0
        call vm_word
        movw A_SPEED(rr10), rr0
        mov r0, (rr12)+         ; zigzag: the sway's width
        mov A_LIFE(rr10), r0
        clr r0
        mov A_MTIMER(rr10), r0  ; a wanderer chooses at once
        mov r0, #$FF            ; standing until it first steps
        mov A_MDIR(rr10), r0
        jmp vm_next

op_aspeed:
        call vm_actor
        call vm_word
        cmpw rr10, #actors
        br z, .player
        movw A_SPEED(rr10), rr0
        jmp vm_next
.player:
        movw player_speed, rr0
        jmp vm_next

op_ahit:
        call vm_actor
        mov r0, (rr12)+
        mov A_GROUP(rr10), r0
        mov r0, (rr12)+
        mov A_HITBY(rr10), r0
        call vm_word
        movw A_HITSCR(rr10), rr0
        call vm_word
        movw A_STOMP(rr10), rr0
        jmp vm_next

; A projectile from the actor (engine.s, launch).
op_alaunch:
        call vm_actor
        mov r0, (rr12)+
        mov launch_spr, r0
        mov r0, (rr12)+
        mov launch_dir, r0
        call vm_word
        movw launch_spd, rr0
        mov r0, (rr12)+
        mov launch_grp, r0
        mov r0, (rr12)+
        mov launch_life, r0
        call launch
        jmp vm_next

op_aremove:
        call vm_actor
        call remove_actor
        mov r0, T_STATE(rr14)   ; it owned this thread: that ends too
        cmp r0, #TS_FREE
        jmp z, op_stop
        jmp vm_next
