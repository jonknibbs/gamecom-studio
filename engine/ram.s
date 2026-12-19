; Engine RAM layout (extended RAM, E004-F3FB; F800- belongs to the BIOS). docs/engine.md.
; E000-F3FB is the BIOS's store and F3FC-F3FF its signature (docs/assembly.md, RAM): the
; console's BIOS keeps battery RAM at power-on only if both are whole, so the engine never
; writes E000-E003 or F3FC-F3FF but to keep them an empty, signed store (boot). F400-F7FF is
; left to the game.

; A far pointer: a memory bank, then an address in the MMU4 window (8000-9FFF), where the
; engine reads scripts and scene data. Every script and scene is referred to by the address
; of its far pointer: in the engine's banks for scenes and custom scripts, and for a scene's
; own scripts at the end of its data, in scene_ram while it runs.
        .macro farptr label
        .db bank(\label)
        .dw \label
        .endm

MAX_ACTORS = 16
ACTOR_SIZE = 32

; Actor fields (offsets into an actor record)
A_FLAGS = 0                     ; F_* bits
A_SPRITE = 1                    ; sprite id (index into `sprites`)
A_X = 2                         ; hitbox top-left: the pixel's low byte, then a fraction
A_Y = 4                         ;   (the high bytes are A_XH, A_YH: 16-bit world pixels)
A_RECT0 = 6                     ; x, y, w, h last drawn on page 0 (w = 0: nothing drawn)
A_RECT1 = 10                    ; the same for page 1
A_ANIM = 14                     ; animation id (ANIM_*)
A_DIR = 15                      ; facing (DIR_*)
A_STEP = 16                     ; step within the animation
A_TIMER = 17                    ; ticks left on this step
A_FRAME = 18                    ; frame index (word, into `frames`) being shown
A_SCRIPT = 20                   ; script run when the player talks to it (word, 0: none)
A_TX = 22                       ; where a scripted move is going (low bytes; A_TXH, A_TYH)
A_TY = 23
A_VARS = 24                     ; 4 actor variables (words)
; More of each actor's fields, in a second table with the same stride, A_EXT bytes on
; (actor_ext); reached from the actor's record with the same register.
A_EXT = $800
A_LOCKED = A_EXT + 0            ; non-zero: a script set the animation (the idle/walk states
                                ; leave it alone until it ends or is released)
A_END = A_EXT + 1               ; non-zero: the once or hold animation has ended
A_SIG = A_EXT + 2               ; the signal its animation sent this tick (0: none)
A_PAL = A_EXT + 3               ; DMPL it is drawn with (0: PALETTE)
A_FLASH = A_EXT + 4             ; ticks of flash left
A_FPAL = A_EXT + 5              ; DMPL while flashing
A_ENDSCR = A_EXT + 6            ; its animation-end script (word, 0: none)
A_VY = A_EXT + 8                ; F_GRAVITY: speed down (word, 8.8, signed; the fraction of
                                ; its y is A_Y+1)
A_GROUND = A_EXT + 10           ; F_GRAVITY: non-zero while it stands on something
A_CLIMB = A_EXT + 11            ; F_GRAVITY: non-zero while it is on a ladder
A_MOVE = A_EXT + 12             ; how it moves itself (MOVE_*; 0: only scripts move it)
A_SPEED = A_EXT + 13            ; pixels a tick (word, 8.8) for its movement and scripted
                                ; walks (0: walks go a pixel a tick)
A_ACC = A_EXT + 15              ; the fraction of a pixel it has yet to move
A_GROUP = A_EXT + 16            ; the collision group it belongs to (GROUP_*, 0: none)
A_HITBY = A_EXT + 17            ; the groups whose touch starts its hit script
A_HITSCR = A_EXT + 18           ; its hit script (word, 0: none)
A_TOUCH = A_EXT + 20            ; word: bit n = actor n of those groups touched it last tick
A_LIFE = A_EXT + 22             ; MOVE_PROJECTILE: ticks left (0: no limit); MOVE_ZIGZAG:
                                ; the pixels of each sway
A_MTIMER = A_EXT + 23           ; MOVE_WANDER: ticks until it chooses again
A_MDIR = A_EXT + 24             ; the way it walks by itself ($FF: it stands); a projectile:
                                ; the way it flies (DIR_*, the diagonals too); zigzag: bit 0
                                ; set while it sways the negative way
A_XH = A_EXT + 25               ; the high bytes of its position (A_X, A_Y) and of where a
A_YH = A_EXT + 26               ;   scripted walk goes (A_TX, A_TY)
A_TXH = A_EXT + 27
A_TYH = A_EXT + 28
A_STOMP = A_EXT + 29            ; platformers: its stomped script (word, 0: it can't be
                                ; stomped); the player landing on its top starts it, each time
A_MIRROR = A_EXT + 31           ; 1: draw mirrored left-right

MOVE_WANDER = 1                 ; random steps
MOVE_FOLLOW = 2                 ; walks towards the player
MOVE_PATROL = 3                 ; walks the way it faces, turning back when stopped
MOVE_PROJECTILE = 4             ; flies its way (A_MDIR); removed at walls and the edges
MOVE_FLY = 5                    ; flies the way it faces through everything, wrapping round
MOVE_ZIGZAG = 6                 ; the same, swaying across its way every A_LIFE pixels
MOVE_PLATFORM = 7               ; flies its way through everything, turning back every A_LIFE
                                ; pixels; carries the player standing on it, pushes one in
                                ; its way

GROUP_PLAYER = 1                ; collision groups (A_GROUP, A_HITBY)
GROUP_1 = 2
GROUP_2 = 4
GROUP_3 = 8

F_ACTIVE = 1
F_VISIBLE = 2
F_PLAYER = 4                    ; moved by the D-pad
F_SOLID = 8                     ; blocks other actors
F_MOVING = 16                   ; walking to A_TX, A_TY for a script
F_GRAVITY = 32                  ; falls (and the player jumps and climbs): platformers
F_SHMUP = 64                    ; a shmup's player: flies eight ways facing one way, A fires
F_COLLIDE = 128                 ; the scripted walk stops at solid cells and actors (AMOVEV)

; Collision grid cells
CELL_SOLID = 1
CELL_ONEWAY = 2                 ; platformers: stood on from above, passed through otherwise
CELL_LADDER = 3                 ; platformers: climbed; its top is stood on as a one-way cell

ANIM_IDLE = 0
ANIM_WALK = 1
DIR_DOWN = 0
DIR_UP = 1
DIR_RIGHT = 2
DIR_LEFT = 3
DIR_DOWN_LEFT = 4               ; projectiles only (A_MDIR)
DIR_DOWN_RIGHT = 5
DIR_UP_LEFT = 6
DIR_UP_RIGHT = 7

; Pad bits (pad), as gc_core::button: U D L R Menu Pause Sound A
PAD_UP = 0
PAD_DOWN = 1
PAD_LEFT = 2
PAD_RIGHT = 3
PAD_PAUSE = 5
PAD_A = 7
; pad2: B C Power D
PAD2_B = 0
PAD2_C = 1
PAD2_D = 3
PAD2_TAP = 7                    ; the touch screen, as a button
PAD2_UP = 6                     ; pad2_new only: the stylus let go this tick

; Script threads (vm.s)
MAX_THREADS = 8
KEY_SLOTS = 9                   ; buttons scripts attach to: up down left right A B C D Pause
KEY_SIZE = 5                    ; pad mask, pad2 mask, script (far pointer's address), owner
THREAD_SIZE = 42
STACK_DEPTH = 16
T_STATE = 0                     ; TS_*
T_OWNER = 1                     ; actor the script belongs to ($FF: the scene)
T_PC = 2                        ; word
T_SP = 4                        ; stack entries in use
T_ARG = 5                       ; wait argument: actor index (TS_MOVE) or pad mask (TS_BUTTON)
T_WAIT = 6                      ; ticks left (TS_TICKS), word
T_STACK = 8                     ; STACK_DEPTH words
T_BANK = 40                     ; the memory bank its script is in (mapped at MMU4 to run)
T_KEY = 41                      ; the button slot + 1 whose script this is (0: none; check_keys)
TS_FREE = 0
TS_RUN = 1
TS_TICKS = 2
TS_MOVE = 3
TS_BUTTON = 4
TS_TEXT = 5                     ; a text box is open: A closes it
TS_CHOICE = 6                   ; a choice is open: the D-pad, A, B or a tap
TS_PASSWORD = 7                 ; the password entry screen is open (save.s, pw_tick)
TS_NUMBER = 8                   ; a number entry is open (text.s, number_tick)
TS_ANIM = 9                     ; until actor T_ARG's animation T_WAIT ends (vm.s, anim_over)
TS_SIGNAL = 10                  ; until actor T_ARG's animation sends signal T_WAIT
TS_MENU = 11                    ; a menu is open: the D-pad, A, B or a tap (text.s, menu_tick)
MAX_VARS = 256
MAX_FLAGS = 1024
PW_CHARS = 20                   ; the longest password (password.rs, MAX_CHARS)
PW_BYTES = 12                   ; its bytes, the checksum included (MAX_BYTES)
PW_TEXT = 3 * 32                ; the entry screen's text: 3 lines of up to 31, and the 0

STORE = $E000                   ; the BIOS's store: F0 00 00 FF when empty
STORE_SIG = $F3FC               ; and its signature, AA AA AA AA
        .org STORE + 4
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
scene_trigs: .ds 2              ; the scene's triggers (count, then TRIG_SIZE bytes each)
next_scene: .ds 2               ; scene to change to after this tick (0: none)
next_x:     .ds 2               ; where the player arrives in it (its hitbox, words)
next_y:     .ds 2
grid_cx0:   .ds 1               ; grid_hit's cell range
grid_cx1:   .ds 1
grid_cy1:   .ds 1
scene_init: .ds 2               ; the scene's init script (0: none)
lock:       .ds 1               ; non-zero: the D-pad doesn't move the player (the low
                                ; byte of the locking thread's record, plus 1)
rng:        .ds 2               ; random number state
vm_steps:   .ds 1               ; instructions left for the running thread this tick
text_open:  .ds 1               ; non-zero: the text box is showing (text.s)
text_row:   .ds 1               ; line being written
text_col:   .ds 1               ; characters written on it
text_ptr:   .ds 2               ; the string being shown
text_nest:  .ds 1               ; non-zero: drawing text_num inside the string
text_num:   .ds 7               ; a value from the string, in decimal (format_value)
text_inv:   .ds 1               ; $FF: put_char draws characters inverted
speed_acc:  .ds 1               ; fraction of a pixel the player has yet to move
move_steps: .ds 1               ; pixels the player still moves this tick
trig_in:    .ds 2               ; bit n: the player is inside trigger n
next_dir:   .ds 1               ; the player's facing in next_scene ($FF: keep it)
save_tab:   .ds 2               ; the save table being used (save.s)
save_rec:   .ds 2               ; the BIOS record's data
save_bit:   .ds 2               ; the bit being read or written
save_mask:  .ds 2               ; save_get's bit in the value
save_idx:   .ds 2               ; the variable or flag being loaded
save_n:     .ds 1               ; table entries left
scene_touch: .ds 2              ; the scene's tap and let-go scripts (words), then its regions
touch_col:  .ds 1               ; the last cell touched
touch_row:  .ds 1
tick_count: .ds 2               ; ticks since power-on
chan_inst:  .ds 6               ; the instrument whose waveform is in each channel (sound.s)
chan_period: .ds 6              ; the time constant last written to each channel
smp_state:  .ds 1               ; SMP_*: the sample playing, if any
smp_half:   .ds 1               ; 1: the low nibble is next
smp_level:  .ds 1               ; the DAC's level
smp_bank:   .ds 1               ; the memory bank in MMU4
smp_ptr:    .ds 2               ; the next byte, $8000-$9FFF
smp_count:  .ds 2               ; bytes left
plat_pad:   .ds 1               ; move_platform: the buttons held (none while locked)
plat_new:   .ds 1               ; and newly pressed
plat_dirs:  .ds 1               ; the directions it walks or climbs this tick
plat_y:     .ds 1               ; its y before a pixel's move
plat_run:   .ds 1               ; non-zero while the run button (RUN_MASK in pad2) is held
plat_jump:  .ds 1               ; JUMP_FIXED: bit 7 in a jump, and the way it keeps (PAD_LEFT, PAD_RIGHT)
ride:       .ds 1               ; move_ride: 1 the player stands on the platform, 2 carried
player_speed: .ds 2             ; the player's pixels a tick (8.8; PLAYER_SPEED at power-on)
hit_now:    .ds 2               ; check_hits: the actors touching this one now
hit_new:    .ds 2               ; and those that weren't last tick
box_x:      .ds 2               ; the box: a rectangle in the world, 16-bit x and y
box_y:      .ds 2               ;   (big-endian), then its width and height (bytes)
box_w:      .ds 1
box_h:      .ds 1
rect_x:     .ds 2               ; box_vs's other rectangle: x, y, w, h, all words
rect_y:     .ds 2
rect_w:     .ds 2
rect_h:     .ds 2
cam_x:      .ds 2               ; the camera: the world pixel at the screen's top-left
cam_y:      .ds 2
page_cam:   .ds 8               ; the camera each VRAM page was last drawn with (x, y)
scene_w:    .ds 2               ; the scene's size in pixels
scene_h:    .ds 2
grid_w:     .ds 1               ; and in collision cells
grid_h:     .ds 1
grid_bank:  .ds 1               ; the memory bank of its collision grid (at scene_grid)
bg_cols:    .ds 1               ; its background's 256x256 blocks across
bg_blocks:  .ds 2               ; the blocks' image banks, row by row (in scene_ram)
bl_x:       .ds 1               ; bg_blit: the screen rectangle left to copy,
bl_w:       .ds 1
bl_y:       .ds 1
bl_h:       .ds 1
bl_y0:      .ds 1               ;   its top and height,
bl_h0:      .ds 1
bl_pw:      .ds 1               ;   this piece's width,
bl_lx:      .ds 1               ;   its x in its block,
bl_bx:      .ds 1               ;   and its block column,
bl_page:    .ds 1               ;   and the page (DMVP)
dr_sx:      .ds 1               ; render: the frame's visible part: first source line,
dr_sy:      .ds 1               ;   first source row,
dr_w:       .ds 1               ;   width and height,
dr_h:       .ds 1
dr_x:       .ds 1               ;   and screen position
dr_y:       .ds 1
shot_wait:  .ds 1               ; ticks until a shmup's player can fire again
launch_spr: .ds 1               ; launch: the projectile's sprite,
launch_dir: .ds 1               ;   its way ($FF: the launcher's facing),
launch_spd: .ds 2               ;   speed (8.8),
launch_grp: .ds 1               ;   group
launch_life: .ds 1              ;   and lifetime
players:    .ds 16 * 6          ; music on channels 0-2, then an effect per channel
e000_end:                       ; the assembler doesn't check .ds blocks for overlap, so
                                ; crates/gc-studio/tests/layout.rs checks every block's end

        .org $E100
actors:     .ds ACTOR_SIZE * MAX_ACTORS
actors_end:
        .org $E300
threads:    .ds THREAD_SIZE * MAX_THREADS
threads_end:
        .org $E4FE
cur_level:  .ds 2               ; the level playing (ENGINE_LEVEL): just below vars, so a save
                                ; or password reaches it as variable $FFFF
        .org $E500
vars:       .ds 2 * MAX_VARS    ; global variables (words)
flags:      .ds MAX_FLAGS / 8
pw_tab:     .ds 2               ; the password table (save.s)
pw_bytes:   .ds 1               ; the password's length in bytes, the checksum included
pw_chars:   .ds 1               ; and in characters
pw_len:     .ds 1               ; characters typed on the entry screen
pw_cur:     .ds 1               ; the selected key (0-31)
pw_buf:     .ds PW_BYTES + 1    ; the checksum, the packed variables, a spare byte
pw_syms:    .ds PW_CHARS        ; the typed characters (0-31)
pw_text:    .ds PW_TEXT         ; the text box's string
tb_top:     .ds 1               ; the text box's first screen row: BOX_Y, or 0 at the top
tb_base:    .ds 2               ; the VRAM cell of its first character (text.s, box_at)
num_val:    .ds 2               ; a number entry's value, least and most (text.s), each
num_min:    .ds 2               ;   biased (xor $8000) so unsigned compares order them
num_max:    .ds 2
num_hold:   .ds 1               ; ticks a direction has been held (text.s, number_tick)
keys:       .ds KEY_SIZE * KEY_SLOTS ; scripts attached to buttons (engine.s, check_keys)
keys_end:
scr_fx:     .ds 1               ; the screen effect every pen map goes through (pal_fx): 0
                                ; none, 1-3 that many shades darker, FX_WHITE all white
next_fx:    .ds 1               ; the transition into next_scene: 0 a cut, FX_FADE, FX_FLASH
shake_t:    .ds 1               ; ticks the screen still shakes (SHAKE)
shake_s:    .ds 1               ; by this many pixels
sh_x:       .ds 1               ; the shake's offset in the frame being drawn (signed)
sh_y:       .ds 1
cur_scene:  .ds 2               ; the scene playing (its word, as SCENE names it): engine.scene
last_choice: .ds 1              ; the option last picked in a choice (B's cancel too): engine.choice
ram_end:
        .org $E100 + A_EXT
actor_ext:  .ds ACTOR_SIZE * MAX_ACTORS ; the A_EXT fields (cleared by scene_start)
actor_ext_end:
SCENE_MAX = 1024                ; the most bytes a scene's data takes
        .org $EB00
scene_ram:  .ds SCENE_MAX       ; the scene's data, copied at its start
scene_ram_end:

; Printed text (text.s, PRINT): a character a cell in rows 12 pixels apart and columns 6
; apart, on top of the picture, kept until cleared or the scene changes.
PT_COLS = 33
PT_ROWS = 13
PT_ROW_H = 12                   ; a row of text is 12 pixels below the last
        .org $EF00
pt_cells:   .ds PT_COLS * PT_ROWS ; a character a cell (bit 7: light ink); 0 empty
pt_cells_end:
pt_rows:    .ds 4               ; per page, the rows to draw again (bit n: row n)
pt_wipe:    .ds 4               ; per page, the rows whose cells changed: their background
                                ; strip is restored before the actors are drawn
pt_buf:     .ds PT_COLS + 1     ; PRINT's string with its values written out
pt_col:     .ds 1               ; PRINT's operands
pt_row:     .ds 1
pt_ink:     .ds 1
pt_mask:    .ds 2               ; the rows print_draw draws
pt_live:    .ds 2               ; the rows holding text (bit n: row n)
pt_used:    .ds 1               ; not 0 once anything is printed (until all is cleared, or a new
                                ; scene): without it, nothing marks or draws rows
pt_end:

; The open menu (text.s, MENU): its options are printed text. A slot is a place an option
; shown is in, in order: down one column, or along two side by side, row by row.
MENU_MAX = 8
MN_TWO = 1                      ; mn_flags: two columns
MN_WRAP = 2                     ; the cursor wraps round from the last to the first
MN_LIGHT = 4                    ; light ink
MN_SPRITE = 8                   ; the cursor is an actor (mn_aptr), not '>'
MN_STEP2 = 16                   ; the options are two rows apart
MN_PAUSE = 32                   ; the game holds still while it is open (menu_open = 2)
menu_open:  .ds 1               ; not 0 while a menu waits: the player and the buttons stop;
                                ; 2: a pause menu, and nothing but its thread runs (update)
mn_cnt:     .ds 1               ; MENU's operands: the options
mn_col:     .ds 1               ; the cursor's column (the text is two to its right)
mn_col2:    .ds 1               ; the second column's
mn_row:     .ds 1               ; the first slot's row
mn_flags:   .ds 1
mn_cancel:  .ds 1               ; the option B picks ($FF: none)
mn_dx:      .ds 1               ; the cursor actor's hitbox from the cursor's cell (signed)
mn_dy:      .ds 1
mn_aptr:    .ds 2               ; the cursor actor
mn_mask:    .ds 1               ; the options shown (bit n: option n), shifted as they're read
mn_i:       .ds 1               ; the option being read
mn_n:       .ds 1               ; the slots
mn_sel:     .ds 1               ; the slot the cursor is at
mn_opt:     .ds MENU_MAX        ; each slot's option
mn_w:       .ds MENU_MAX        ; each slot's text length
mn_end:

; Objects (save.s; docs/engine.md, Objects): things that stay where they were left, across
; scenes and in the save. The game's table `g_obj` (in the save bank) holds each one's fixed
; part; this holds where each is: OBJ_SIZE bytes an object, in the table's order.
OBJ_MAX = 64
OBJ_SIZE = 4
OB_ROOM = 0                     ; the scene's index (scene data), or OB_CARRIED or OB_GONE
OB_CX = 1                       ; its hitbox's top-left, in 8x8 cells
OB_CY = 2
OB_SLOT = 3                     ; its actor in the scene playing ($FF: none)
OB_CARRIED = $FF
OB_GONE = $FE
GO_SIZE = 10                    ; g_obj: a count, then per object its sprite, actor flags
GO_SPRITE = 0                   ;   (F_*), home room and home cells, the talk script its
GO_FLAGS = 1                    ;   actor gets (word: picking it up; 0 none), its name in the
GO_ROOM = 2                     ;   inventory (word: a string in the save bank; 0 none) and
GO_TALK = 5                     ;   its hitbox's height
GO_NAME = 7
GO_H = 9
INV_MAX = 8                     ; the most objects carried
INV_NAME = 16                   ; a name in the inventory's menu: 15 characters, then 0
cur_room:   .ds 1               ; the scene playing's index (scene data): engine.room
ob_left:    .ds 1               ; objects still to look at (ob_spawn)
objects:    .ds OBJ_SIZE * OBJ_MAX
objects_end:
ob_i:       .ds 1               ; the object an opcode names (ob_ptrs)
inv_n:      .ds 1               ; objects carried
inv_used:   .ds 1               ; the object last picked in the inventory ($FF: none)
inv_list:   .ds INV_MAX         ; the objects carried, in the order they were picked up
inv_pc:     .ds 2               ; INVMENU: the script's PC while the menu reads inv_ops
inv_ops:    .ds 10 + 2 * INV_MAX ; MENU's operands for the carried objects
inv_text:   .ds INV_NAME * INV_MAX ; their names
inv_end:
tap_res:    .ds 1               ; TAP: what the tap was on (0 nothing, 1 the player, 2 an actor
                                ;   in reach, 3 one out of reach): engine.tap
tap_actor:  .ds 1               ; TAP: that actor's slot, for TALK
tap_d:      .ds 2               ; TAP: how far the nearest actor so far is
tap_end:
