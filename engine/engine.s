; Engine v0: boot, 60 Hz tick, input, double-buffered compositor, animated actors,
; collision grid and triggers. Design and data formats: docs/engine.md.
; Assembled into bank $20 (the entry bank, mapped at MMU2) by a game file that provides
; `start_scene`, `sprites`, `frames`, `var_init` (VAR_INIT_LEN bytes copied to `vars` at
; boot) and PLAYER_SPEED (pixels per tick, 8.8) (see demo.s). Data past 5FFF continues in
; bank $21, which stays mapped at MMU3. The script VM is in vm.s.
;
; Register use: r0-r4, r7, r8 and r9 are scratch in every routine; r5 and r6 are loop
; counters that routines leave alone; rr10 points at the current actor; rr12 is scratch
; while updating and the back-page rectangle while drawing.

IE0_RUN = $40                   ; interrupt masks while running: Timer0 (samples; it runs
                                ; only while one plays), LCDC and DMA polled
IE1_RUN = $50                   ; Timer1 (our tick) and the clock timer (BIOS RTC)
TICK_SELECT = $81               ; Timer1 on, prescaler selection 1
TICK_LIMIT = 81                 ; 60.3 Hz in the emulator's model (docs/calibration.md)
MAX_CATCH_UP = 4                ; logic ticks run per frame at most
DMC_OPAQUE = $83                ; ROM image bank to VRAM, overwrite
DMC_TRANSPARENT = $82           ; ROM image bank to VRAM, pen 0 transparent
DMC_MIRROR = $10                ; read source lines backwards: mirror left-right on screen
PALETTE = $E4                   ; DMA pen map 1:1
SCREEN_W = 200
SCREEN_H = 160
GRID_W = 25                     ; collision grid: 8x8-pixel cells, one byte each (0 = open)
GRID_H = 20
TRIG_SIZE = 8                   ; x, y, w, h, enter script (word), leave script (word)

; ---------------------------------------------------------------- entry
; The BIOS calls 4020 with a message in r2: 3 (init) at boot and at launch, 0 (run) once
; the launch animation is over. Return from everything but run.
entry:  cmp r2, #0
        br z, start
        ret

start:  di
        movw rr0, #tick_irq     ; Timer1 vector and the bank the BIOS stub maps for it
        movw $0102, rr0
        mov $A6, #bank(tick_irq)
        mov TM0C, #0            ; Timer0 (the BIOS's link-port clock) stops until a sample
        movw rr0, #smp_irq      ; Timer0 vector and its bank
        movw $0106, rr0
        mov $A9, #bank(smp_irq)
        mov TM1D, #TICK_LIMIT   ; the limit first: writing TM1C restarts the count
        mov TM1C, #TICK_SELECT
        mov IE0, #IE0_RUN
        mov IE1, #IE1_RUN
        mov SGC, #0             ; silence: the BIOS leaves sound as it was
        mov MMU3, #$21          ; the rest of the game's code and data
        movw rr0, #ram_start    ; clear engine RAM
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #ram_end
        br nz, .clr
        movw rr0, #var_init     ; initial values of variables and flags
        movw rr2, #vars
        movw rr8, #VAR_INIT_LEN
.init:  cmpw rr8, #0
        br z, .seed
        mov r4, (rr0)+
        mov (rr2)+, r4
        decw rr8
        br .init
.seed:  movw rr0, #$ACE1        ; random seed
        movw rng, rr0
        movw rr0, #PLAYER_SPEED
        movw player_speed, rr0
        movw rr2, #start_scene
        call scene_start
        ei

; ---------------------------------------------------------------- main loop
main:   mov r0, ticks           ; ticks due = ticks - done_ticks
        mov r1, done_ticks
        mov r2, r0
        sub r2, r1
        br z, main
        cmp r2, #MAX_CATCH_UP + 1
        br c, .run
        mov r2, #MAX_CATCH_UP   ; too far behind: drop the rest
        mov r1, r0
        sub r1, r2
.run:   add r1, r2
        mov done_ticks, r1
        mov r6, r2
.tick:  call update
        movw rr0, next_scene
        cmpw rr0, #0
        br nz, .change
        dbnz r6, .tick
        br .draw
.change:
        call change_scene
        mov r0, ticks           ; the new scene starts now
        mov done_ticks, r0
.draw:  call render
        call wait_vblank
        mov r0, back_page       ; show the page just drawn, draw on the other
        cmp r0, #0
        br z, .show0
        bset LCDC, #6
        clr r0
        br .flip
.show0: bclr LCDC, #6
        mov r0, #1
.flip:  mov back_page, r0
        br main

; Timer1, through the BIOS stub: PS0 = $38, MMU2 saved in this bank's r14.
tick_irq:
        mov r0, ticks
        inc r0
        mov ticks, r0
        jmp $2142               ; the BIOS's restore-MMU2-and-iret tail

; Wait for the next vblank (LCDC request), or 2 ticks if none comes.
wait_vblank:
        mov r1, ticks
        add r1, #2
        bclr IR0, #0
.w:     bbs IR0, #0, .done
        mov r0, ticks
        cmp r0, r1
        br nz, .w
.done:  ret

; ---------------------------------------------------------------- scenes
; rr2 -> the scene's far pointer. Its data there: its size (word: the bytes after it, at most
; SCENE_MAX), background image bank, collision grid (bank, address), init script (word, 0:
; none), triggers (count, then TRIG_SIZE bytes each), actors (count, then flags, sprite, x,
; y, facing, talk script word each), then touch. The data is copied into scene_ram and the
; grid into grid_ram, so nothing is read from its bank while the scene runs. Every script
; thread ends; the player is unlocked.
scene_start:
        movw rr0, #actors       ; forget every actor, what it drew, and every thread
        clr r4
.clr:   mov (rr0)+, r4
        cmpw rr0, #threads_end
        br nz, .clr
        movw rr0, #actor_ext    ; and the actors' other fields
.clrx:  mov (rr0)+, r4
        cmpw rr0, #actor_ext_end
        br nz, .clrx
        mov lock, r4
        mov text_open, r4
        mov r0, (rr2)+          ; the far pointer
        mov MMU4, r0
        movw rr2, @rr2
        mov r0, (rr2)+          ; the size
        mov r1, (rr2)+
        movw rr8, #scene_ram
.cp:    cmpw rr0, #0
        br z, .cpd
        mov r4, (rr2)+
        mov (rr8)+, r4
        decw rr0
        br .cp
.cpd:   movw rr2, #scene_ram
        mov r0, (rr2)+
        mov bg_bank, r0
        mov r0, (rr2)+          ; the grid's far pointer
        mov MMU4, r0
        mov r0, (rr2)+
        mov r1, (rr2)+
        movw rr8, #grid_ram
        movw rr10, #GRID_W * GRID_H
.gr:    mov r4, (rr0)+
        mov (rr8)+, r4
        decw rr10
        cmpw rr10, #0
        br nz, .gr
        movw rr0, #grid_ram
        movw scene_grid, rr0
        mov r0, (rr2)+
        mov r1, (rr2)+
        movw scene_init, rr0
        movw scene_trigs, rr2
        mov r1, (rr2)+          ; skip the triggers
        sll r1
        sll r1
        sll r1
        clr r0
        addw rr2, rr0
        clr r0
        call draw_background
        mov r0, #1
        call draw_background
        mov r5, (rr2)+
        movw rr10, #actors
.a:     mov r0, (rr2)+
        mov A_FLAGS(rr10), r0
        mov r0, (rr2)+
        mov A_SPRITE(rr10), r0
        mov r0, (rr2)+
        mov A_X(rr10), r0
        mov r0, (rr2)+
        mov A_Y(rr10), r0
        mov r0, (rr2)+
        mov A_DIR(rr10), r0
        mov r0, (rr2)+
        mov A_SCRIPT(rr10), r0
        mov r0, (rr2)+
        mov A_SCRIPT+1(rr10), r0
        pushw rr2
        call restart_anim       ; idle, step 0
        popw rr2
        addw rr10, #ACTOR_SIZE
        dbnz r5, .a
        movw scene_touch, rr2   ; the touch script and regions follow the actors
        movw rr10, #actors      ; the player is in the player's collision group
        mov r0, #GROUP_PLAYER
        mov A_GROUP(rr10), r0
        call trig_mask         ; the triggers the player starts in don't fire
        movw trig_in, rr10
        movw rr0, scene_init
        cmpw rr0, #0
        br z, .done
        mov r2, #SELF
        call thread_start
.done:  ret

; Start the queued scene with the player (actor 0) at next_x, next_y, facing next_dir or,
; if that is $FF, the way it faced.
change_scene:
        movw rr10, #actors
        mov r0, A_DIR(rr10)
        push r0
        movw rr2, next_scene
        call scene_start
        movw rr10, #actors
        pop r1
        mov r0, next_dir
        cmp r0, #$FF
        br z, .keep
        mov r1, r0
.keep:  mov r0, next_x
        mov A_X(rr10), r0
        mov r0, next_y
        mov A_Y(rr10), r0
        clr r0
        call set_anim
        movw rr0, #0
        movw next_scene, rr0
        call trig_mask
        movw trig_in, rr10
        ret

; ---------------------------------------------------------------- logic (one tick)
update: call read_input
        movw rr10, #actors
        mov r5, #MAX_ACTORS
.a:     mov r0, A_FLAGS(rr10)
        bbc r0, #0, .next       ; F_ACTIVE
        clr r1                  ; a signal lasts the tick it is sent in
        mov A_SIG(rr10), r1
        mov r1, A_FLASH(rr10)
        cmp r1, #0
        br z, .move
        dec r1
        mov A_FLASH(rr10), r1
.move:  bbc r0, #4, .own        ; F_MOVING: a script walks it
        call step_move
        br .anim
.own:   bbc r0, #2, .self       ; F_PLAYER
        call move_player
        br .anim
.self:  mov r1, A_MOVE(rr10)    ; a movement type: it moves itself
        cmp r1, #0
        br z, .anim
        call move_actor
        mov r0, A_FLAGS(rr10)   ; a projectile may be gone
        bbc r0, #0, .next
.anim:  call animate
.next:  addw rr10, #ACTOR_SIZE
        dbnz r5, .a
        call check_hits
        call check_triggers
        call check_talk
        call check_tap
        call sound_tick
        movw rr0, tick_count
        addw rr0, #1
        movw tick_count, rr0
        jmp run_threads

; Walk the actor at rr10 toward A_TX, A_TY (x first) at its speed, or a pixel a tick if it
; has none, animating as it goes.
step_move:
        movw rr0, A_SPEED(rr10)
        mov r4, #1
        cmpw rr0, #0
        br z, .n
        call speed_steps
        cmp r4, #0
        br z, .done
.n:     mov move_steps, r4
.s:     call step_one
        mov r0, A_FLAGS(rr10)
        bbc r0, #4, .done       ; there
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .s
.done:  ret

; r4 = the whole pixels the actor at rr10 moves this tick at A_SPEED (8.8), carrying the
; fraction over in A_ACC.
speed_steps:
        clr r4
        mov r0, A_ACC(rr10)
        mov r1, A_SPEED+1(rr10)
        add r0, r1
        mov r1, A_SPEED(rr10)
        adc r4, r1
        mov A_ACC(rr10), r0
        ret

; One pixel of a scripted walk.
step_one:
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        mov r2, A_TX(rr10)
        mov r3, A_TY(rr10)
        cmp r0, r2
        br z, .y
        br c, .right
        dec r0
        mov r4, #DIR_LEFT
        br .moved
.right: inc r0
        mov r4, #DIR_RIGHT
        br .moved
.y:     cmp r1, r3
        br z, .there
        br c, .down
        dec r1
        mov r4, #DIR_UP
        br .moved
.down:  inc r1
        mov r4, #DIR_DOWN
.moved: mov A_X(rr10), r0
        mov A_Y(rr10), r1
        mov r1, r4
        mov r0, #ANIM_WALK
        jmp auto_anim
.there: mov r0, A_FLAGS(rr10)
        and r0, #~F_MOVING & $FF
        mov A_FLAGS(rr10), r0
        mov r0, #ANIM_IDLE
        mov r1, A_DIR(rr10)
        jmp auto_anim

; When A (B in a platformer, where A jumps) is pressed and the player isn't locked, start
; the talk script of the actor the player faces (its hitbox overlaps the player's moved 4
; pixels that way), unless that actor's script is already running.
check_talk:
        movw rr10, #actors      ; no player (a point-and-click scene): nobody to talk
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .no
        mov r1, lock
        or r1, text_open
        cmp r1, #0
        br nz, .no
        bbs r0, #5, .b          ; F_GRAVITY
        bbs r0, #6, .b          ; F_SHMUP
        mov r0, pad_new
        bbc r0, #PAD_A, .no
        br .talk
.b:     mov r0, pad2_new
        bbc r0, #PAD2_B, .no
.talk:
        call hitbox
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        mov r4, A_DIR(rr10)
        cmp r4, #DIR_DOWN
        br nz, .up
        add r1, #4
.up:    cmp r4, #DIR_UP
        br nz, .right
        sub r1, #4
.right: cmp r4, #DIR_RIGHT
        br nz, .left
        add r0, #4
.left:  cmp r4, #DIR_LEFT
        br nz, .probe
        sub r0, #4
.probe: movw rr12, #actors + ACTOR_SIZE
        mov r7, #MAX_ACTORS - 1
.a:     mov r4, A_FLAGS(rr12)
        bbc r4, #0, .next
        movw rr8, A_SCRIPT(rr12)
        cmpw rr8, #0
        br z, .next
        call overlaps
        cmp r4, #0
        br nz, .found
.next:  addw rr12, #ACTOR_SIZE
        dbnz r7, .a
.no:    ret
.found: mov r2, #MAX_ACTORS     ; owner index = MAX_ACTORS - loop counter
        sub r2, r7
        call thread_busy
        cmp r4, #0
        br nz, .no
        movw rr0, A_SCRIPT(rr12)
        jmp thread_start

; A new tap starts the tap script of the touch region it is in or, outside every region,
; the scene's touch script. Not while the text box is open or the player is locked.
check_tap:
        mov r0, pad2_new
        bbc r0, #PAD2_TAP, .no
        mov r0, lock
        or r0, text_open
        cmp r0, #0
        br nz, .no
        movw rr12, scene_touch
        mov r0, (rr12)+         ; the scene's touch script
        mov r1, (rr12)+
        movw rr10, rr0
        mov r7, (rr12)+         ; regions
        cmp r7, #0
        br z, .scene
        mov r2, touch_col
        mov r3, touch_row
.r:     mov r0, 0(rr12)         ; col <= touch_col < col + cols
        mov r4, 2(rr12)
        cmp r2, r0
        br c, .next
        add r0, r4
        cmp r2, r0
        br nc, .next
        mov r1, 1(rr12)         ; row <= touch_row < row + rows
        mov r4, 3(rr12)
        cmp r3, r1
        br c, .next
        add r1, r4
        cmp r3, r1
        br nc, .next
        movw rr0, 4(rr12)       ; the region's tap script
        br .start
.next:  addw rr12, #6
        dbnz r7, .r
.scene: movw rr0, rr10
.start: cmpw rr0, #0
        br z, .no
        mov r2, #SELF
        jmp thread_start
.no:    ret

; The actor at rr10 walks PLAYER_SPEED pixels per tick with the D-pad (a pixel at a time,
; carrying the fraction over to the next tick) and faces the way it is told (left/right
; win over up/down). Not while locked. A platformer's player moves by move_platform; a
; shmup's keeps its facing and fires with A.
move_player:
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .shmup      ; F_GRAVITY
        jmp move_platform
.shmup: bbc r4, #6, .top        ; F_SHMUP
        call fire
.top:   mov r4, lock
        or r4, text_open
        cmp r4, #0
        br nz, .idle
        mov r4, pad
        and r4, #$0F
        br nz, .walk
.idle:  mov r0, #ANIM_IDLE
        mov r1, A_DIR(rr10)
        jmp auto_anim
.walk:  mov r1, A_DIR(rr10)
        mov r0, A_FLAGS(rr10)
        bbs r0, #6, .f4         ; F_SHMUP: it keeps facing the same way
        bbc r4, #PAD_UP, .f1
        mov r1, #DIR_UP
.f1:    bbc r4, #PAD_DOWN, .f2
        mov r1, #DIR_DOWN
.f2:    bbc r4, #PAD_LEFT, .f3
        mov r1, #DIR_LEFT
.f3:    bbc r4, #PAD_RIGHT, .f4
        mov r1, #DIR_RIGHT
.f4:    mov r0, #ANIM_WALK
        call auto_anim
        call player_steps
        cmp r4, #0
        br z, .done
        mov move_steps, r4
.step:  mov r4, pad
        bbc r4, #PAD_RIGHT, .m1
        mov r0, #1
        clr r1
        call try_move
.m1:    mov r4, pad
        bbc r4, #PAD_LEFT, .m2
        mov r0, #$FF
        clr r1
        call try_move
.m2:    mov r4, pad
        bbc r4, #PAD_DOWN, .m3
        clr r0
        mov r1, #1
        call try_move
.m3:    mov r4, pad
        bbc r4, #PAD_UP, .m4
        clr r0
        mov r1, #$FF
        call try_move
.m4:    mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.done:  ret

; A shmup's player fires its shot (SHOT_*) with A, again every SHOT_COOLDOWN ticks while A
; is held; not while locked or while the text box is open. SHOT_SPRITE $FF: no shot.
fire:   mov r4, shot_wait
        cmp r4, #0
        br z, .ready
        dec r4
        mov shot_wait, r4
        cmp r4, #0
        br nz, .no
.ready: mov r4, lock
        or r4, text_open
        cmp r4, #0
        br nz, .no
        mov r4, pad
        bbc r4, #PAD_A, .no
        mov r4, #SHOT_SPRITE
        cmp r4, #$FF
        br z, .no
        mov launch_spr, r4
        mov r4, #SHOT_DIR
        mov launch_dir, r4
        movw rr0, #SHOT_SPEED
        movw launch_spd, rr0
        mov r4, #SHOT_GROUP
        mov launch_grp, r4
        clr r4
        mov launch_life, r4
        call launch
        mov r4, #SHOT_COOLDOWN
        mov shot_wait, r4
.no:    ret

; r4 = the whole pixels the player moves this tick at player_speed (8.8), carrying the
; fraction over in speed_acc.
player_steps:
        movw rr8, player_speed
        clr r4
        mov r0, speed_acc
        add r0, r9
        adc r4, r8
        mov speed_acc, r0
        ret

; Move the actor at rr10 by (r0, r1), each -1 ($FF), 0 or 1, if its hitbox there stays
; on screen and clear of solid cells and other solid actors (a projectile passes through
; actors). r4 = 0 if it moved, else 1.
try_move:
        add r0, A_X(rr10)
        add r1, A_Y(rr10)
        call hitbox             ; r2, r3 = hitbox size
        mov r4, #SCREEN_W       ; on screen? (unsigned: -1 wraps to 255)
        sub r4, r2
        cmp r0, r4
        br ugt, .no
        mov r4, #SCREEN_H
        sub r4, r3
        cmp r1, r4
        br ugt, .no
        call grid_hit
        cmp r4, #0
        br nz, .no
        mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_PROJECTILE
        br z, .yes
        call actor_hit
        cmp r4, #0
        br nz, .no
.yes:   mov A_X(rr10), r0
        mov A_Y(rr10), r1
        clr r4
        ret
.no:    mov r4, #1
        ret

; r2, r3 = the hitbox size of the actor at rr10.
hitbox: mov r4, A_SPRITE(rr10)
        call sprite_addr
        movw rr8, @rr8          ; a sprite starts with its hitbox width and height
        mov r2, r8
        mov r3, r9
        ret

; rr8 = the sprite record for sprite id r4.
sprite_addr:
        clr r8
        mov r9, r4
        sll r9
        addw rr8, #sprites
        movw rr8, @rr8
        ret

; r4 = 1 if the rectangle r0 (x), r1 (y), r2 (w), r3 (h) touches a solid grid cell (one-way
; and ladder cells are open here). Keeps r0-r3.
grid_hit:
        push r0
        push r1
        push r2
        push r3
        add r2, r0              ; last cell column = (x + w - 1) / 8
        dec r2
        srl r2
        srl r2
        srl r2
        mov grid_cx1, r2
        add r3, r1              ; last cell row
        dec r3
        srl r3
        srl r3
        srl r3
        mov grid_cy1, r3
        srl r0
        srl r0
        srl r0
        mov grid_cx0, r0
        srl r1                  ; r1 = cell row
        srl r1
        srl r1
.row:   clr r8                  ; rr8 = grid + row * GRID_W + first column
        mov r9, r1
        mult rr8, #GRID_W
        movw rr12, scene_grid
        addw rr8, rr12
        mov r0, grid_cx0
        add r9, r0
        adc r8, #0
        mov r2, grid_cx1        ; cells in the row
        sub r2, r0
        inc r2
.col:   mov r3, (rr8)+
        cmp r3, #CELL_SOLID
        br z, .hit
        dbnz r2, .col
        mov r3, grid_cy1
        cmp r1, r3
        br z, .clear
        inc r1
        br .row
.hit:   mov r4, #1
        br .out
.clear: clr r4
.out:   pop r3
        pop r2
        pop r1
        pop r0
        ret

; r4 = 1 if the rectangle r0-r3 overlaps the hitbox of another active, solid actor.
; Keeps r0-r3.
actor_hit:
        movw rr12, #actors
        mov r7, #MAX_ACTORS
.a:     cmpw rr12, rr10
        br z, .next
        mov r4, A_FLAGS(rr12)
        and r4, #F_ACTIVE | F_SOLID
        cmp r4, #F_ACTIVE | F_SOLID
        br nz, .next
        call overlaps
        cmp r4, #0
        br nz, .hit
.next:  addw rr12, #ACTOR_SIZE
        dbnz r7, .a
        clr r4
.hit:   ret

; r4 = 1 if the rectangle r0 (x), r1 (y), r2 (w), r3 (h) overlaps the hitbox of the actor
; at rr12. Keeps r0-r3.
overlaps:
        mov r4, A_SPRITE(rr12)
        call sprite_addr
        movw rr8, @rr8          ; r8, r9 = its hitbox size
        mov r4, A_X(rr12)       ; overlap if x < x2 + w2, x2 < x + w, and the same in y
        add r8, r4
        cmp r0, r8
        br nc, .no
        mov r8, r0
        add r8, r2
        cmp r4, r8
        br nc, .no
        mov r4, A_Y(rr12)
        add r9, r4
        cmp r1, r9
        br nc, .no
        mov r9, r1
        add r9, r3
        cmp r4, r9
        br nc, .no
        mov r4, #1
        ret
.no:    clr r4
        ret

; ---------------------------------------------------------------- platformer
; A platformer's player (F_GRAVITY, at rr10). Left and Right walk at PLAYER_SPEED. A jumps
; from the ground at JUMP_VY (8.8, negative: up); letting go of A while rising halves the
; speed up each tick, so a tap jumps lower. Gravity adds GRAVITY to the speed each tick, up to
; MAX_FALL, and the player moves a pixel at a time, stopped by solid cells and actors, the
; screen's edges, and, falling, by one-way cells and ladder tops it comes down onto (from
; below it passes through them). Up in front of a ladder or Down above or on one climbs it at
; PLAYER_SPEED with no gravity, until the player leaves it, reaches solid ground going down, or
; jumps off with A. While locked the buttons count as up, and gravity still pulls.
move_platform:
        clr r2                  ; the buttons that count
        clr r3
        mov r4, lock
        or r4, text_open
        cmp r4, #0
        br nz, .in
        mov r2, pad
        mov r3, pad_new
.in:    mov plat_pad, r2
        mov plat_new, r3
        mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .off
        bbc r3, #PAD_A, .walk   ; on a ladder: A jumps off it
        clr r4
        mov A_CLIMB(rr10), r4
        br .jump
.off:   and r2, #1 << PAD_UP | 1 << PAD_DOWN
        br z, .ground
        call hitbox             ; Up: a ladder behind the player; Down: or below its feet
        mov r1, A_Y(rr10)
        mov r4, r1
        add r4, r3
        mov r0, plat_pad
        bbs r0, #PAD_DOWN, .lad
        dec r4
.lad:   call ladder_in
        cmp r4, #0
        br z, .ground
        mov A_CLIMB(rr10), r4
        clr r0
        mov A_Y+1(rr10), r0
        mov A_GROUND(rr10), r0
        clr r1
        movw A_VY(rr10), rr0
        br .walk
.ground:
        mov r4, plat_new
        bbc r4, #PAD_A, .walk
        mov r4, A_GROUND(rr10)
        cmp r4, #0
        br z, .walk
.jump:  movw rr0, #JUMP_VY
        movw A_VY(rr10), rr0
        clr r0
        mov A_GROUND(rr10), r0
        mov A_Y+1(rr10), r0

.walk:  mov r4, plat_pad        ; the directions that move it: Left and Right, and on a
        and r4, #$0F            ; ladder Up and Down
        mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br nz, .dirs
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
.dirs:  mov plat_dirs, r4
        cmp r4, #0
        jmp z, .fall
        call player_steps
        cmp r4, #0
        jmp z, .fall
        mov move_steps, r4
.step:  mov r4, plat_dirs
        bbc r4, #PAD_RIGHT, .s1
        mov r0, #1
        clr r1
        call try_move
.s1:    mov r4, plat_dirs
        bbc r4, #PAD_LEFT, .s2
        mov r0, #$FF
        clr r1
        call try_move
.s2:    mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .s4
        mov r4, plat_dirs
        bbc r4, #PAD_UP, .s3
        clr r0
        mov r1, #$FF
        call try_move
.s3:    mov r4, plat_dirs
        bbc r4, #PAD_DOWN, .s4
        mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #1
        call try_move
        mov r0, A_Y(rr10)       ; solid ground below: off the ladder
        cmp r0, plat_y
        br nz, .s4
        clr r0
        mov A_CLIMB(rr10), r0
.s4:    mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
        mov r4, A_CLIMB(rr10)   ; still on the ladder?
        cmp r4, #0
        jmp z, .fall
        call hitbox
        mov r1, A_Y(rr10)
        mov r4, r1
        add r4, r3
        call ladder_in
        mov A_CLIMB(rr10), r4

.fall:  call fall

.anim:  mov r1, A_DIR(rr10)     ; facing: Left or Right
        mov r4, plat_pad
        bbc r4, #PAD_RIGHT, .a1
        mov r1, #DIR_RIGHT
.a1:    bbc r4, #PAD_LEFT, .a2
        mov r1, #DIR_LEFT
.a2:    mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br z, .a3
        mov r0, #ANIM_CLIMB     ; climbing faces up (a sprite can draw its back)
        mov r1, #DIR_UP
        jmp auto_anim
.a3:    cmp r1, #DIR_RIGHT
        br nc, .a4
        mov r1, #DIR_RIGHT
.a4:    mov r4, A_GROUND(rr10)
        cmp r4, #0
        br nz, .a5
        mov r0, #ANIM_JUMP
        mov r4, A_VY(rr10)
        bbs r4, #7, .set
        mov r0, #ANIM_FALL
        br .set
.a5:    mov r0, #ANIM_IDLE
        mov r4, plat_pad
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
        br z, .set
        mov r0, #ANIM_WALK
.set:   jmp auto_anim

; Gravity for the actor at rr10 (F_GRAVITY), unless it climbs: its speed down gains GRAVITY
; each tick, up to MAX_FALL (rising without A held in plat_pad, it first halves), and it
; moves a pixel at a time, stopped by solid cells and actors, the screen's edges, and, going
; down, by one-way cells and ladder tops. A_GROUND says whether it stands on something.
fall:   mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .go
        ret
.go:    movw rr0, A_VY(rr10)
        bbc r0, #7, .grav       ; rising without A held: half the speed up
        mov r4, plat_pad
        bbs r4, #PAD_A, .grav
        sra r0
        rrc r1
.grav:  addw rr0, #GRAVITY
        cmpw rr0, #MAX_FALL
        br le, .vy
        movw rr0, #MAX_FALL
.vy:    movw A_VY(rr10), rr0
        mov r2, A_Y(rr10)       ; y (8.8) + speed: the pixels to move
        mov r3, A_Y+1(rr10)
        addw rr2, rr0
        mov A_Y+1(rr10), r3
        sub r2, A_Y(rr10)
        br z, .settle
        bbc r2, #7, .down
        neg r2
        mov move_steps, r2
.up:    mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #$FF
        call try_move
        mov r0, A_Y(rr10)
        cmp r0, plat_y
        br z, .stop             ; its head hit something
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .up
        br .settle
.down:  mov move_steps, r2
.dn:    call land_hit
        cmp r4, #0
        br nz, .stop
        mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #1
        call try_move
        mov r0, A_Y(rr10)
        cmp r0, plat_y
        br z, .stop
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .dn
        br .settle
.stop:  clr r0                  ; stopped: no speed, no fraction
        clr r1
        movw A_VY(rr10), rr0
        mov A_Y+1(rr10), r0
.settle:
        clr r4                  ; on the ground: only when not rising
        mov r0, A_VY(rr10)
        bbs r0, #7, .gset
        call on_ground
        cmp r4, #0
        br z, .gset
        clr r0                  ; standing: gravity starts again from 0 each tick
        clr r1
        movw A_VY(rr10), rr0
        mov A_Y+1(rr10), r0
.gset:  mov A_GROUND(rr10), r4
        ret

; r4 = 1 if the actor at rr10 stands on something: a solid cell or actor or the bottom of the
; screen right below it, or a one-way cell or ladder top it would land on.
on_ground:
        call land_hit
        cmp r4, #0
        br nz, .yes
        call hitbox
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        inc r1
        mov r4, #SCREEN_H
        sub r4, r3
        cmp r1, r4
        br ugt, .edge
        call grid_hit
        cmp r4, #0
        br nz, .yes
        jmp actor_hit
.edge:  mov r4, #1
.yes:   ret

; r4 = 1 if the actor at rr10, moving down a pixel, lands on a one-way cell or a ladder's top
; (a ladder cell with no ladder above it): its feet are just above such a cell. Not while it
; climbs. Uses r0-r3, r7-r9 and rr12.
land_hit:
        mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br nz, .no
        call hitbox
        mov r1, A_Y(rr10)       ; the pixel row below its feet
        add r1, r3
        mov r4, r1
        and r4, #7
        br nz, .no              ; not the top of a cell
        srl r1
        srl r1
        srl r1
        cmp r1, #GRID_H
        br nc, .no
        mov r7, A_X(rr10)       ; r2 .. r7: its cell columns
        add r7, r2
        dec r7
        srl r7
        srl r7
        srl r7
        mov r2, A_X(rr10)
        srl r2
        srl r2
        srl r2
.col:   call cell_at
        cmp r0, #CELL_ONEWAY
        br z, .yes
        cmp r0, #CELL_LADDER
        br nz, .next
        cmp r1, #0
        br z, .yes
        dec r1                  ; a ladder's top: no ladder above
        call cell_at
        inc r1
        cmp r0, #CELL_LADDER
        br nz, .yes
.next:  cmp r2, r7
        br z, .no
        inc r2
        br .col
.yes:   mov r4, #1
        ret
.no:    clr r4
        ret

; r4 = 1 if a ladder cell lies in the centre column of the actor at rr10, in the pixel rows
; r1 to r4 (rows below the grid hold none). Uses r0-r3, r7-r9 and rr12.
ladder_in:
        mov r7, r4              ; r1 .. r7: the cell rows
        srl r7
        srl r7
        srl r7
        srl r1
        srl r1
        srl r1
        call hitbox
        srl r2                  ; the centre column
        add r2, A_X(rr10)
        srl r2
        srl r2
        srl r2
.row:   cmp r1, #GRID_H
        br nc, .no
        call cell_at
        cmp r0, #CELL_LADDER
        br z, .yes
        cmp r1, r7
        br z, .no
        inc r1
        br .row
.yes:   mov r4, #1
        ret
.no:    clr r4
        ret

; r0 = the collision cell at column r2, row r1. Keeps r1-r7; uses rr8 and rr12.
cell_at:
        clr r8
        mov r9, r1
        mult rr8, #GRID_W
        add r9, r2
        adc r8, #0
        movw rr12, scene_grid
        addw rr8, rr12
        mov r0, @rr8
        ret

; ---------------------------------------------------------------- actors that move themselves
; An actor with a movement type (A_MOVE) moves A_SPEED pixels a tick, a pixel at a time:
; wander walks a random way (or stands) for 32-95 ticks at a time, follow walks towards the
; player until it touches it, patrol walks the way it faces and turns back when it is
; stopped (in a platformer also at a ledge), and a projectile flies the way it faces until it
; hits a wall or the screen's edge or its lifetime runs out, and is removed. In a platformer
; (F_GRAVITY) they walk left and right and fall. Nothing moves while the text box is open.
move_actor:
        mov r4, text_open
        cmp r4, #0
        br z, .go
        ret
.go:    mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_PROJECTILE
        jmp z, move_projectile
        cmp r4, #MOVE_FLY
        jmp nc, move_fly
        cmp r4, #MOVE_WANDER
        br nz, .speed
        call wander_choose
.speed: call speed_steps
        cmp r4, #0
        br z, .fall
        mov move_steps, r4
.step:  call actor_step         ; r4 = 0: it stops for this tick
        cmp r4, #0
        br z, .fall
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.fall:  mov r0, A_FLAGS(rr10)
        bbc r0, #5, .anim       ; F_GRAVITY
        clr r0
        mov plat_pad, r0
        call fall
        mov r4, A_GROUND(rr10)  ; in the air: falling
        cmp r4, #0
        br nz, .anim
        mov r0, #ANIM_FALL
        mov r1, A_DIR(rr10)
        jmp auto_anim
.anim:  mov r0, #ANIM_IDLE
        mov r4, A_MDIR(rr10)
        cmp r4, #$FF
        br z, .set
        mov r0, #ANIM_WALK
.set:   mov r1, A_DIR(rr10)
        jmp auto_anim

; One pixel of the actor's own movement (not a projectile's). r4 = 0 when it stops for this
; tick; A_MDIR = the way it walks, $FF when it stands.
actor_step:
        mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_FOLLOW
        jmp z, follow_step
        cmp r4, #MOVE_PATROL
        jmp z, patrol_step
        mov r1, A_MDIR(rr10)    ; wander: the way it chose
        cmp r1, #$FF
        br z, .stop
        call dir_delta
        call try_move
        cmp r4, #0
        br z, .on
        mov r4, #$FF            ; stopped: it stands until it chooses again
        mov A_MDIR(rr10), r4
.stop:  clr r4
        ret
.on:    mov r4, #1
        ret

; Wander: when its timer runs out, choose a way to walk (or to stand) and how long for.
wander_choose:
        mov r4, A_MTIMER(rr10)
        cmp r4, #0
        br z, .pick
        dec r4
        mov A_MTIMER(rr10), r4
        ret
.pick:  call random             ; rr0
        mov r4, r1
        and r4, #63
        add r4, #32
        mov A_MTIMER(rr10), r4
        mov r1, r0
        and r1, #7
        cmp r1, #4
        br c, .walk
        mov r1, #$FF            ; half the time it stands
        mov A_MDIR(rr10), r1
        ret
.walk:  mov r4, A_FLAGS(rr10)
        bbc r4, #5, .dir        ; F_GRAVITY: right or left only
        or r1, #DIR_RIGHT
.dir:   mov A_MDIR(rr10), r1
        jmp face

; Patrol: a pixel the way it faces; stopped (or at a ledge, standing in a platformer), it
; turns back and stops for this tick.
patrol_step:
        mov r1, A_DIR(rr10)
        push r1
        call dir_delta
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .try        ; F_GRAVITY: not off a ledge
        mov r4, A_GROUND(rr10)
        cmp r4, #0
        br z, .try
        push r0
        push r1
        call ground_ahead
        pop r1
        pop r0
        cmp r4, #0
        br z, .turn
.try:   call try_move
        cmp r4, #0
        br nz, .turn
        pop r1
        mov A_MDIR(rr10), r1
        mov r4, #1
        ret
.turn:  pop r1
        xor r1, #1              ; down/up, right/left
        call face
        mov r4, A_DIR(rr10)
        mov A_MDIR(rr10), r4
        clr r4
        ret

; Follow: a pixel towards the player, across and up or down (across only in a platformer),
; comparing hitbox centres and facing the way it is further. It stands while it touches the
; player, or when there is no player.
follow_step:
        movw rr12, #actors
        mov r4, A_FLAGS(rr12)
        bbc r4, #0, .none
        call hitbox
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        call grow
        call overlaps
        cmp r4, #0
        br z, .go
.none:  jmp .stand
.go:    call hitbox             ; r2, r3 = its centre
        srl r2
        srl r3
        add r2, A_X(rr10)
        add r3, A_Y(rr10)
        mov r4, A_SPRITE(rr12)  ; r8, r9 = the player's
        push r2
        call sprite_addr
        pop r2
        movw rr8, @rr8
        srl r8
        srl r9
        mov r4, A_X(rr12)
        add r8, r4
        mov r4, A_Y(rr12)
        add r9, r4
        clr r0                  ; r0 = the step across, r7 = how far
        mov r7, r8
        sub r7, r2
        br z, .y
        br c, .xl
        mov r0, #1
        br .y
.xl:    mov r0, #$FF
        neg r7
.y:     clr r1                  ; r1 = the step down, r4 = how far
        clr r4
        mov r2, A_FLAGS(rr10)
        bbs r2, #5, .face       ; F_GRAVITY: across only
        mov r4, r9
        sub r4, r3
        br z, .face
        br c, .yl
        mov r1, #1
        br .face
.yl:    mov r1, #$FF
        neg r4
.face:  mov r2, r0
        or r2, r1
        br z, .stand            ; there
        push r0
        push r1
        cmp r7, r4              ; facing: across if it is further across
        br ugt, .side
        mov r2, #DIR_DOWN
        bbc r1, #7, .f
        mov r2, #DIR_UP
        br .f
.side:  mov r2, #DIR_RIGHT
        bbc r0, #7, .f
        mov r2, #DIR_LEFT
.f:     mov r1, r2
        call face
        pop r1
        pop r0
        push r1
        clr r1
        clr r2                  ; r2 = 1 if any step moved it
        cmp r0, #0
        br z, .down
        call try_move
        mov r2, r4
        xor r2, #1
.down:  pop r1
        cmp r1, #0
        br z, .done
        push r2
        clr r0
        call try_move
        pop r2
        xor r4, #1
        or r2, r4
.done:  cmp r2, #0
        br z, .stand
        mov r4, A_DIR(rr10)
        mov A_MDIR(rr10), r4
        mov r4, #1
        ret
.stand: mov r4, #$FF
        mov A_MDIR(rr10), r4
        clr r4
        ret

; A projectile: its lifetime counts down, then it flies its speed's pixels its way (A_MDIR).
; It is removed when its lifetime ends or anything but an actor stops it.
move_projectile:
        mov r4, A_LIFE(rr10)
        cmp r4, #0
        br z, .fly
        dec r4
        mov A_LIFE(rr10), r4
        cmp r4, #0
        jmp z, remove_actor
.fly:   call speed_steps
        cmp r4, #0
        br z, .done
        mov move_steps, r4
.step:  mov r1, A_MDIR(rr10)
        call dir_delta
        call try_move
        cmp r4, #0
        jmp nz, remove_actor
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.done:  ret

; The actor at rr10 faces r1, walking (unless a script's animation plays).
face:   push r1
        mov r0, #ANIM_WALK
        call auto_anim
        pop r1
        mov A_DIR(rr10), r1
        ret

; r0, r1 = the step across and down (each -1, 0 or 1) for way r1 (DIR_*, diagonals too).
dir_delta:
        clr r8
        mov r9, r1
        sll r9
        addw rr8, #dir_deltas
        mov r0, (rr8)+
        mov r1, @rr8
        ret
dir_deltas:
        .db 0, 1, 0, $FF, 1, 0, $FF, 0  ; down, up, right, left
        .db $FF, 1, 1, 1, $FF, $FF, 1, $FF ; down-left, down-right, up-left, up-right

; Fly and zigzag: its speed's pixels the way it faces, through walls and actors, coming back
; in at the other side past an edge of the screen. A zigzag also sways across its way,
; turning back every A_LIFE pixels.
move_fly:
        call speed_steps
        cmp r4, #0
        br z, .anim
        mov move_steps, r4
.step:  mov r1, A_DIR(rr10)
        call dir_delta
        mov r4, A_MOVE(rr10)
        cmp r4, #MOVE_ZIGZAG
        br nz, .go
        call sway
.go:    call wrap_move
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.anim:  mov r0, #ANIM_WALK
        mov r1, A_DIR(rr10)
        jmp auto_anim

; A zigzag's step (r0, r1) gains a pixel across its way: the positive way, or the negative
; one while A_MDIR bit 0 is set, which flips every A_LIFE pixels.
sway:   mov r4, A_MTIMER(rr10)
        cmp r4, #0
        br nz, .on
        mov r4, A_MDIR(rr10)
        xor r4, #1
        mov A_MDIR(rr10), r4
        mov r4, A_LIFE(rr10)
.on:    dec r4
        mov A_MTIMER(rr10), r4
        mov r4, #1
        mov r7, A_MDIR(rr10)
        bbc r7, #0, .s
        mov r4, #$FF
.s:     cmp r0, #0
        br nz, .across
        mov r0, r4              ; flying up or down: it sways across
        ret
.across:
        mov r1, r4              ; flying across: up and down
        ret

; Move the actor at rr10 by (r0, r1), each -1, 0 or 1, through walls and actors; past an edge
; of the screen it comes back in at the other side.
wrap_move:
        push r1
        push r0
        call hitbox             ; r2, r3 = its size
        pop r0
        pop r1
        mov r4, #SCREEN_W       ; the last x it can have
        sub r4, r2
        mov r7, A_X(rr10)
        add r7, r0
        cmp r7, r4
        br ugt, .xw
        br .xok
.xw:    clr r7                  ; going right: in at the left
        bbc r0, #7, .xok
        mov r7, r4              ; going left: in at the right
.xok:   mov A_X(rr10), r7
        mov r4, #SCREEN_H
        sub r4, r3
        mov r7, A_Y(rr10)
        add r7, r1
        cmp r7, r4
        br ugt, .yw
        br .yok
.yw:    clr r7
        bbc r1, #7, .yok
        mov r7, r4
.yok:   mov A_Y(rr10), r7
        ret

; A projectile in a free actor slot (none free: nothing), its hitbox centred on the actor at
; rr10's, flying launch_dir (DIR_*, the diagonals too; $FF: the actor's facing) at launch_spd,
; in group launch_grp, for launch_life ticks (0: no limit). It faces the way it flies (down for
; the diagonals going down, up for those going up). The slot is cleared but for the rectangles
; it last drew, restored as usual, and no actor counts as touching it already. Keeps rr10,
; rr12, rr14, r5 and r6.
launch:
        pushw rr10
        call hitbox             ; r2, r3 = the launcher's centre
        srl r2
        srl r3
        add r2, A_X(rr10)
        add r3, A_Y(rr10)
        mov r1, launch_dir
        cmp r1, #$FF
        br nz, .find
        mov r1, A_DIR(rr10)
.find:  movw rr10, #actors + ACTOR_SIZE
        mov r7, #MAX_ACTORS - 1
.f:     mov r4, A_FLAGS(rr10)
        bbc r4, #0, .free
        addw rr10, #ACTOR_SIZE
        dbnz r7, .f
        popw rr10               ; no room
        ret
.free:  push r2
        push r3
        clr r4
        movw rr8, rr10
        addw rr8, #A_ANIM
        mov r7, #ACTOR_SIZE - A_ANIM
.c1:    mov (rr8)+, r4
        dbnz r7, .c1
        movw rr8, rr10
        addw rr8, #A_EXT
        mov r7, #ACTOR_SIZE
.c2:    mov (rr8)+, r4
        dbnz r7, .c2
        mov A_MDIR(rr10), r1
        cmp r1, #DIR_DOWN_LEFT
        br c, .face
        srl r1                  ; 4, 5: down (0); 6, 7: up (1)
        sub r1, #2
.face:  mov A_DIR(rr10), r1
        mov r0, launch_spr
        mov A_SPRITE(rr10), r0
        mov r0, #F_ACTIVE | F_VISIBLE
        mov A_FLAGS(rr10), r0
        mov r0, #MOVE_PROJECTILE
        mov A_MOVE(rr10), r0
        movw rr0, launch_spd
        movw A_SPEED(rr10), rr0
        mov r0, launch_grp
        mov A_GROUP(rr10), r0
        mov r0, launch_life
        mov A_LIFE(rr10), r0
        call hitbox             ; its hitbox's centre on the launcher's
        srl r2
        srl r3
        pop r1
        pop r0
        sub r0, r2
        br nc, .x
        clr r0
.x:     sub r1, r3
        br nc, .y
        clr r1
.y:     mov A_X(rr10), r0
        mov A_Y(rr10), r1
        clr r0
        mov A_X+1(rr10), r0
        mov A_Y+1(rr10), r0
        call restart_anim       ; standing, the way it faces
        call actor_index        ; nothing counts as touching it from before
        movw rr0, #1
        cmp r2, #0
        br z, .mask
.sh:    sll r1
        rlc r0
        dbnz r2, .sh
.mask:  com r0
        com r1
        movw rr8, #actors + A_TOUCH
        mov r7, #MAX_ACTORS
.u:     movw rr2, @rr8
        andw rr2, rr0
        movw @rr8, rr2
        addw rr8, #ACTOR_SIZE
        dbnz r7, .u
        popw rr10
        ret

; r4 = 1 unless the actor at rr10, standing on a cell's top, would step (r0: 1 right, $FF
; left) off it: the cell below its leading edge after the step is open.
ground_ahead:
        push r0
        call hitbox
        pop r0
        mov r1, A_Y(rr10)       ; the row below its feet
        add r1, r3
        mov r4, r1
        and r4, #7
        br nz, .yes             ; not on a cell's top (on an actor): don't judge
        cmp r1, #SCREEN_H
        br nc, .yes
        srl r1
        srl r1
        srl r1
        mov r4, A_X(rr10)
        cmp r0, #1
        br nz, .left
        add r4, r2              ; its right edge after the step
        br .col
.left:  cmp r4, #0
        br z, .yes
        dec r4
.col:   cmp r4, #SCREEN_W
        br nc, .yes
        srl r4
        srl r4
        srl r4
        mov r2, r4
        call cell_at
        clr r4
        cmp r0, #0
        br z, .no
.yes:   mov r4, #1
.no:    ret

; The rectangle r0 (x), r1 (y), r2 (w), r3 (h) a pixel bigger each way (not past 0): what
; touches it overlaps this.
grow:   add r2, #2
        add r3, #2
        cmp r0, #0
        br nz, .x
        dec r2
        br .y
.x:     dec r0
.y:     cmp r1, #0
        br nz, .y1
        dec r3
        ret
.y1:    dec r1
        ret

; ---------------------------------------------------------------- hits
; For each active, visible actor with groups in A_HITBY: the active, visible actors of those
; groups that touch it (overlap it or meet its edge). When some touch it that didn't last
; tick, its hit script (A_HITSCR) starts, owned by it, and each projectile among them is
; removed. Uses r5 and rr14.
check_hits:
        movw rr10, #actors
        mov r5, #MAX_ACTORS
.a:     mov r0, A_HITBY(rr10)
        cmp r0, #0
        jmp z, .next
        mov r0, A_FLAGS(rr10)
        and r0, #F_ACTIVE | F_VISIBLE
        cmp r0, #F_ACTIVE | F_VISIBLE
        br z, .on
        movw rr0, #0            ; gone or hidden: touching starts again
        movw A_TOUCH(rr10), rr0
        jmp .next
.on:    call hitbox
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        call grow
        movw rr8, #0
        movw hit_now, rr8
        movw rr14, #1           ; the bit of the actor at rr12
        movw rr12, #actors
        mov r7, #MAX_ACTORS
.o:     cmpw rr12, rr10
        br z, .onext
        mov r4, A_FLAGS(rr12)
        and r4, #F_ACTIVE | F_VISIBLE
        cmp r4, #F_ACTIVE | F_VISIBLE
        br nz, .onext
        mov r4, A_HITBY(rr10)
        mov r8, r4
        mov r4, A_GROUP(rr12)
        and r4, r8
        br z, .onext
        call overlaps
        cmp r4, #0
        br z, .onext
        movw rr8, hit_now
        orw rr8, rr14
        movw hit_now, rr8
.onext: sll r15
        rlc r14
        addw rr12, #ACTOR_SIZE
        dbnz r7, .o
        movw rr0, hit_now       ; the new ones: touching now, not last tick
        movw rr2, A_TOUCH(rr10)
        movw A_TOUCH(rr10), rr0
        com r2
        com r3
        andw rr0, rr2
        cmpw rr0, #0
        br z, .next
        movw hit_new, rr0
        movw rr0, A_HITSCR(rr10)
        cmpw rr0, #0
        br z, .proj
        call actor_index
        call thread_start
.proj:  movw rr12, #actors      ; remove the projectiles among them
        mov r7, #MAX_ACTORS
.p:     movw rr0, hit_new
        srl r0
        rrc r1
        movw hit_new, rr0
        br nc, .pnext
        mov r4, A_MOVE(rr12)
        cmp r4, #MOVE_PROJECTILE
        br nz, .pnext
        push r7
        pushw rr10
        movw rr10, rr12
        call remove_actor
        popw rr10
        pop r7
.pnext: addw rr12, #ACTOR_SIZE
        dbnz r7, .p
.next:  addw rr10, #ACTOR_SIZE
        dec r5
        jmp nz, .a
        ret

; Remove the actor at rr10 (not the player): it stops being active, and its scripts end.
; What it drew is restored as usual. Uses r2, r4, r7 and rr8.
remove_actor:
        call actor_index
        cmp r2, #0
        br nz, .go
        ret
.go:    clr r4
        mov A_FLAGS(rr10), r4
; End every thread owned by actor r2, closing the text box if one of them has it open and
; unlocking the player if one of them locked it.
end_owned:
        movw rr8, #threads
        mov r7, #MAX_THREADS
.t:     mov r4, T_STATE(rr8)
        cmp r4, #TS_FREE
        br z, .next
        mov r4, T_OWNER(rr8)
        cmp r4, r2
        br nz, .next
        mov r4, T_STATE(rr8)    ; text, a choice or the password screen
        sub r4, #TS_TEXT
        cmp r4, #TS_PASSWORD - TS_TEXT + 1
        br nc, .end
        push r2
        push r7
        pushw rr8
        call close_text
        popw rr8
        pop r7
        pop r2
.end:   clr r4
        mov T_STATE(rr8), r4
        mov r4, lock
        dec r4
        cmp r4, r9
        br nz, .next
        clr r4
        mov lock, r4
.next:  addw rr8, #THREAD_SIZE
        dbnz r7, .t
        ret

; ---------------------------------------------------------------- triggers
; Start the enter script of each trigger the player (actor 0) has stepped into since the
; last tick, and the leave script of each it has stepped out of, owned by the scene.
; Uses r5.
check_triggers:
        movw rr10, #actors
        mov r0, A_FLAGS(rr10)
        bbc r0, #0, .none       ; F_ACTIVE
        call trig_mask
        movw rr2, trig_in
        movw trig_in, rr10
        xorw rr2, rr10          ; rr2 = the triggers that changed
        movw rr12, scene_trigs
        mov r5, (rr12)+
        cmp r5, #0
        br z, .none
.t:     mov r4, #6              ; leave script
        srl r10                 ; the next trigger's bits, lowest first
        rrc r11
        br nc, .chg
        mov r4, #4              ; enter script
.chg:   srl r2
        rrc r3
        br nc, .next
        pushw rr2
        pushw rr10
        movw rr0, rr12
        add r1, r4
        adc r0, #0
        movw rr0, @rr0
        cmpw rr0, #0
        br z, .skip
        mov r2, #SELF
        call thread_start
.skip:  popw rr10
        popw rr2
.next:  addw rr12, #TRIG_SIZE
        dbnz r5, .t
.none:  ret

; rr10 = one bit per trigger (bit n: trigger n, at most 16) the player's hitbox overlaps.
trig_mask:
        movw rr10, #actors
        call hitbox
        mov r0, A_X(rr10)
        mov r1, A_Y(rr10)
        add r2, r0              ; r2, r3 = right and bottom edges (exclusive)
        add r3, r1
        movw rr10, #0
        movw rr8, #1            ; this trigger's bit
        movw rr12, scene_trigs
        mov r7, (rr12)+
        cmp r7, #0
        br z, .none
.t:     mov r4, @rr12           ; x, y, w, h
        cmp r4, r2
        br nc, .next
        add r4, 2(rr12)
        cmp r0, r4
        br nc, .next
        mov r4, 1(rr12)
        cmp r4, r3
        br nc, .next
        add r4, 3(rr12)
        cmp r1, r4
        br nc, .next
        orw rr10, rr8
.next:  sll r9
        rlc r8
        addw rr12, #TRIG_SIZE
        dbnz r7, .t
.none:  ret

; ---------------------------------------------------------------- animation
; A sprite is: hitbox w, h, the hitbox's offset from the actor's origin x, y (signed;
; scripts place actors by their origin), animation count, then one animation pointer per
; animation and facing (down, up, right, left). Animation 0 is the one the actor stands
; with and 1 the one it walks with; the compiler numbers the rest. An animation is: flags
; (AF_*), step count, the animation a once animation goes on to ($FF: back to idle), then
; frame index and duration in ticks for each step; with AF_EVENTS, then a byte per step: its
; frame events (0: none, n: frame_events entry n - 1).
AF_MIRROR = 1                   ; drawn mirrored
AF_ONCE = 2                     ; play once, then go on (a script's) or stay (idle/walk)
AF_HOLD = 4                     ; play once and stay on the last step
AF_EVENTS = 8                   ; its steps have frame events
; Frame events (frame_events entries): a list of these, then FE_END.
FE_END = 0
FE_SOUND = 1                    ; effect (word): play it
FE_SIGNAL = 2                   ; signal: wakes scripts waiting for it in AWAITSIG
FE_PALETTE = 3                  ; DMPL, ticks: as APAL

; Set the actor at rr10 to animation r0 facing r1, from its first step if that changes.
set_anim:
        cmp r0, A_ANIM(rr10)
        br nz, .set
        cmp r1, A_DIR(rr10)
        br z, .same
.set:   mov A_ANIM(rr10), r0
        mov A_DIR(rr10), r1
        br restart_anim
.same:  ret
; Start the actor's animation over: its first step, and that step's frame events.
restart_anim:
        clr r4
        mov A_STEP(rr10), r4
        mov A_END(rr10), r4
        call load_step
        jmp step_events

; The idle and walk states (r0) and facing (r1) the engine gives an actor as it moves:
; not while a script's animation plays.
auto_anim:
        mov r4, A_LOCKED(rr10)
        cmp r4, #0
        br z, set_anim
        ret

; Count down the actor's step timer and move to the next step when it runs out. A once or
; hold animation stops at its end (anim_end); others loop.
animate:
        mov r4, A_END(rr10)
        cmp r4, #0
        br nz, .done            ; ended: it stays on its last step
        mov r4, A_TIMER(rr10)
        dec r4
        mov A_TIMER(rr10), r4
        cmp r4, #0
        br nz, .done
        call anim_ptr
        mov r4, A_STEP(rr10)
        inc r4
        cmp r4, 1(rr8)
        br c, .ok
        mov r4, @rr8
        and r4, #AF_ONCE | AF_HOLD
        br nz, anim_end
        clr r4
.ok:    mov A_STEP(rr10), r4
        call load_step
        jmp step_events
.done:  ret

; The once or hold animation (at rr8) of the actor at rr10 has played its last step. It
; stays on that step (A_END) and its animation-end script starts. A once animation a script
; set then goes on to its next animation or, if none, back to idle and walk.
anim_end:
        mov r4, #1
        mov A_END(rr10), r4
        movw rr0, A_ENDSCR(rr10)
        cmpw rr0, #0
        br z, .then
        pushw rr8
        call actor_index
        call thread_start
        popw rr8
.then:  mov r4, @rr8
        bbc r4, #1, .done       ; AF_ONCE
        mov r4, A_LOCKED(rr10)
        cmp r4, #0
        br z, .done             ; the idle or walk state's own: it holds
        mov r0, 2(rr8)
        cmp r0, #$FF
        br nz, .next
        clr r4                  ; back to idle and walk
        mov A_LOCKED(rr10), r4
        clr r0
.next:  mov A_ANIM(rr10), r0
        jmp restart_anim
.done:  ret

; r2 = the index of the actor at rr10.
actor_index:
        pushw rr0
        movw rr0, rr10
        subw rr0, #actors
        srl r1                  ; (rr10 - actors) / 32: r0 (0 or 1) * 8 + r1 / 32
        srl r1
        srl r1
        srl r1
        srl r1
        sll r0
        sll r0
        sll r0
        or r0, r1
        mov r2, r0
        popw rr0
        ret

; Load the frame, duration and mirroring for the actor's current step.
load_step:
        call anim_ptr
        mov r4, @rr8
        and r4, #AF_MIRROR
        mov A_MIRROR(rr10), r4
        mov r4, A_STEP(rr10)
        sll r4
        add r4, #3
        add r9, r4
        adc r8, #0
        mov r4, (rr8)+
        mov A_FRAME(rr10), r4
        mov r4, @rr8
        mov A_TIMER(rr10), r4
        ret

; Do what the frame events of the actor's current step say: play a sound effect, send a
; signal, set a palette effect. Keeps r5, r6 and rr10-rr14.
step_events:
        call anim_ptr
        mov r4, @rr8
        bbc r4, #3, .none       ; AF_EVENTS
        mov r4, 1(rr8)          ; past the steps, to this step's byte
        add r9, r4
        adc r8, #0
        add r9, r4
        adc r8, #0
        mov r4, A_STEP(rr10)
        add r9, r4
        adc r8, #0
        mov r4, 3(rr8)
        cmp r4, #0
        br z, .none
        dec r4
        clr r8
        mov r9, r4
        sll r9
        rlc r8
        addw rr8, #frame_events
        movw rr8, @rr8
.ev:    mov r4, (rr8)+
        cmp r4, #FE_SOUND
        br nz, .sig
        mov r0, (rr8)+
        mov r1, (rr8)+
        pushw rr8
        pushw rr10
        call sfx_play
        popw rr10
        popw rr8
        br .ev
.sig:   cmp r4, #FE_SIGNAL
        br nz, .pal
        mov r4, (rr8)+
        mov A_SIG(rr10), r4
        br .ev
.pal:   cmp r4, #FE_PALETTE
        br nz, .none
        mov r0, (rr8)+
        mov r1, (rr8)+
        call set_palette
        br .ev
.none:  ret

; Draw the actor at rr10 with DMPL r0 from now on (r1 = 0), or with DMPL r0 for the next r1
; ticks (a flash).
set_palette:
        cmp r1, #0
        br nz, .flash
        mov A_PAL(rr10), r0
        mov A_FLASH(rr10), r1   ; and a flash ends
        ret
.flash: mov A_FPAL(rr10), r0
        mov A_FLASH(rr10), r1
        ret

; rr8 = the animation record for the actor's animation and facing (animation 0 if the
; sprite has no animation with that number).
anim_ptr:
        mov r4, A_SPRITE(rr10)
        call sprite_addr
        mov r4, A_ANIM(rr10)
        cmp r4, 4(rr8)
        br c, .ok
        clr r4
.ok:    sll r4
        sll r4
        add r4, A_DIR(rr10)
        clr r7
        sll r4
        rlc r7
        add r4, #5              ; past hitbox w, h, its offset and the animation count
        adc r7, #0
        add r9, r4
        adc r8, r7
        movw rr8, @rr8
        ret

; Read the pad into pad/pad2 and the newly pressed buttons into pad_new/pad2_new.
read_input:
        mov P1, #$FF            ; select U D L R Menu Pause Sound A on P0, B C on P1
        mov P2, #$7F
        mov r0, P0
        com r0
        mov r1, P1
        com r1
        and r1, #3
        mov P2, #$FF            ; select Power D on P0
        mov r2, P0
        com r2
        and r2, #3
        sll r2
        sll r2
        or r1, r2
        mov r3, pad
        com r3
        and r3, r0
        mov pad_new, r3
        mov pad, r0
        call read_touch
        cmp r0, #$FF
        br z, .up
        or r1, #1 << PAD2_TAP   ; touching: a button of its own
.up:    mov r3, pad2
        com r3
        and r3, r1
        mov pad2_new, r3
        mov pad2, r1
        ret

; Scan the 13 columns of the touch grid. Pressed: touch_col, touch_row = the cell (the
; lowest row in the first column found) and r0 = the column; not pressed: r0 = $FF. Each
; column is selected by clearing its bit (2-14) in the P2:P1 input mux, then its rows read
; active low: 0-7 on P0, 8-9 on P1 bits 0-1. Uses rr2, r4, r7; keeps r1.
read_touch:
        movw rr2, #touch_cols
        clr r7                  ; the column
.col:   mov r4, (rr2)+
        mov P1, r4
        mov r4, (rr2)+
        mov P2, r4
        mov r4, P0
        com r4
        cmp r4, #0
        br nz, .row
        mov r4, P1
        com r4
        and r4, #3
        cmp r4, #0
        br z, .next
        mov r0, #8              ; rows 8-9
        br .bit
.row:   clr r0
.bit:   bbs r4, #0, .found
        srl r4
        inc r0
        br .bit
.found: mov touch_row, r0
        mov touch_col, r7
        mov r0, r7
        br .idle
.next:  inc r7
        cmp r7, #13
        br nz, .col
        mov r0, #$FF
.idle:  mov P2, #$FF            ; deselect every column (the mux FFFF), P2 first: a column
        mov P1, #$FF            ; left selected would turn the next pad read into its rows
        ret
touch_cols:                     ; P1, P2 for each column
        .db $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF, $FF, $7F, $FF
        .db $FF, $FE, $FF, $FD, $FF, $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF

; ---------------------------------------------------------------- drawing
; Draw one frame on the back page: restore what every actor covered the last time this
; page was drawn, then draw every visible actor and remember its rectangle. While the text
; box is open, an actor whose old or new rectangle reaches into it is left as it is (its
; old rectangle is kept, to be restored once the box has closed).
render: movw rr10, #actors
        mov r5, #MAX_ACTORS
.r:     call rect_ptr
        mov r2, 2(rr12)
        cmp r2, #0
        br z, .rnext
        mov r0, 0(rr12)
        mov r1, 1(rr12)
        mov r3, 3(rr12)
        mov r4, r3
        call under_box
        cmp r4, #0
        br nz, .rnext
        clr r4
        mov 2(rr12), r4
        call restore_rect
.rnext: addw rr10, #ACTOR_SIZE
        dbnz r5, .r

        movw rr10, #actors
        mov r5, #MAX_ACTORS
.d:     mov r0, A_FLAGS(rr10)
        bbc r0, #0, .dnext      ; F_ACTIVE
        bbc r0, #1, .dnext      ; F_VISIBLE
        call frame_ptr          ; rr2
        mov r7, #SCREEN_H       ; screen y = actor y + frame dy, kept on screen
        sub r7, 4(rr2)
        mov r0, A_Y(rr10)
        mov r4, 6(rr2)
        call place
        mov r1, r0
        mov r7, #SCREEN_W       ; screen x
        sub r7, 3(rr2)
        mov r0, A_X(rr10)
        mov r4, 5(rr2)
        call place
        call rect_ptr
        mov r4, 2(rr12)         ; its old rectangle wasn't restored: leave it
        cmp r4, #0
        br nz, .dnext
        mov r4, 4(rr2)
        call under_box
        cmp r4, #0
        br nz, .dnext
        mov 0(rr12), r0
        mov 1(rr12), r1
        mov r4, 3(rr2)
        mov 2(rr12), r4
        mov r4, 4(rr2)
        mov 3(rr12), r4
        mov r7, #DMC_TRANSPARENT
        mov r4, A_MIRROR(rr10)
        cmp r4, #0
        br z, .plain
        or r7, #DMC_MIRROR
.plain: call actor_pal
        call draw_frame
.dnext: addw rr10, #ACTOR_SIZE
        dbnz r5, .d
        ret

; r8 = the DMPL to draw the actor at rr10 with: a flash's, else its own, else 1:1. Uses r4.
actor_pal:
        mov r4, A_FLASH(rr10)
        cmp r4, #0
        br z, .own
        mov r4, A_FPAL(rr10)
        br .set
.own:   mov r4, A_PAL(rr10)
        cmp r4, #0
        br nz, .set
        mov r4, #PALETTE
.set:   mov r8, r4
        ret

; r4 = 1 if the text box is open and screen rows r1 .. r1 + r4 - 1 reach into it.
under_box:
        add r4, r1
        cmp r4, #BOX_Y + 1
        br c, .clear
        mov r4, text_open
        ret
.clear: clr r4
        ret

; rr2 = the record of the frame the actor at rr10 shows: image bank, sheet x, sheet y,
; w, h, dx, dy (signed offsets from the hitbox to the frame's top-left), padding.
frame_ptr:
        clr r2
        mov r3, A_FRAME(rr10)
        sll r3
        sll r3
        sll r3
        addw rr2, #frames
        ret

; r0 = clamp(r0 + signed r4, 0, r7).
place:  bbc r4, #7, .plus
        neg r4
        cmp r0, r4
        br nc, .minus
        clr r0
        ret
.minus: sub r0, r4
        br .upper
.plus:  add r0, r4
        br c, .max
.upper: cmp r0, r7
        br ugt, .max
        ret
.max:   mov r0, r7
        ret

; rr12 = the rectangle of the actor at rr10 for the back page.
rect_ptr:
        movw rr12, rr10
        addw rr12, #A_RECT0
        mov r4, back_page
        cmp r4, #0
        br z, .p0
        addw rr12, #A_RECT1 - A_RECT0
.p0:    ret

; DMVP for drawing on the back page (r4).
dest_page:
        mov r4, back_page
        sll r4
        ret

; Copy the whole background to page r0.
draw_background:
        mov r4, bg_bank
        mov DMBR, r4
        clr DMX1
        clr DMY1
        clr DMX2
        clr DMY2
        mov DMDX, #SCREEN_H - 1
        mov DMDY, #SCREEN_W - 1
        mov DMPL, #PALETTE
        mov r4, r0
        sll r4
        mov DMVP, r4
        mov r7, #DMC_OPAQUE
        jmp dma_go

; Restore the background in screen rectangle r0 (x), r1 (y), r2 (w), r3 (h) on the back page.
restore_rect:
        mov r4, bg_bank
        mov DMBR, r4
        mov DMX1, r1            ; DMA x is screen y, DMA y is screen x
        mov DMX2, r1
        mov DMY1, r0
        mov DMY2, r0
        mov r4, r3
        dec r4
        mov DMDX, r4
        mov r4, r2
        dec r4
        mov DMDY, r4
        mov DMPL, #PALETTE
        call dest_page
        mov DMVP, r4
        mov r7, #DMC_OPAQUE
        jmp dma_go

; Draw frame rr2 at screen r0, r1 on the back page with DMC r7 (transparent, and
; DMC_MIRROR to mirror it: the source lines are then read from the last one back) and DMPL
; r8.
draw_frame:
        mov r4, 0(rr2)
        mov DMBR, r4
        mov r4, 1(rr2)
        bbc r7, #4, .fwd
        add r4, 3(rr2)
        dec r4
.fwd:   mov DMY1, r4
        mov r4, 2(rr2)
        mov DMX1, r4
        mov r4, 3(rr2)
        dec r4
        mov DMDY, r4
        mov r4, 4(rr2)
        dec r4
        mov DMDX, r4
        mov DMY2, r0
        mov DMX2, r1
        mov DMPL, r8
        call dest_page
        mov DMVP, r4
; Start a transfer with DMC = r7 and wait for it, as the BIOS blit routine does: only the
; DMA request may wake the halt.
dma_go: di
        mov IE0, #$80
        clr IE1
        mov DMC, r7
        halt
        bclr IR0, #7
        mov IE1, #IE1_RUN
        mov IE0, #IE0_RUN
        ei
        ret

        .include "vm.s"
        .include "save.s"
        .include "sound.s"
        .include "text.s"
