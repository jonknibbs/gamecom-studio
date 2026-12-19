; Saves (phase 6). docs/engine.md, "Saves".
;
; This is the save bank: run at 6000-7FFF through MMU3 in place of bank $21, entered through
; op_save to pw_tick in engine.s, with the game's save and password tables after save_end.
; The text box is in another bank, so it is reached through the tx_ routines, which map it
; and then this bank back; engine routines called here must sit below $6000 too.
;
; The BIOS keeps one 64-byte record per program id in battery RAM (FC60-FEDF, 10 records):
; the id (big-endian), a byte the BIOS writes from the caller's r2, then 61 data bytes.
; Service $4C finds the record for the id in rr0, or makes one (carry set; its data is left
; partly as it was), moves it to the front (the BIOS keeps the records most recently used
; first) and returns the address of its data in rr0. Only SAVE calls it: checking,
; loading and erasing look for the record without making one, so they never push another
; game's record out. Our data: the layout version, a checksum, then the saved variables
; packed into SAVE_BYTES bytes, low bits first. A record counts as a save only if both match.
;
; The opcodes take a table the compiler writes:
;   word program id, byte layout version, byte entry count, then 5 bytes an entry:
;   byte width (1-16; bit 7: a flag, width 1; bit 6: a byte at an address, the word that
;   follows, bit 5 too if it's signed: an object's place), word variable index or flag
;   number, word minimum (numbers are stored minus it).

SAVE_BYTES = 59
SAVE_VERSION = 0                ; offsets in the record's data
SAVE_SUM = 1
SAVE_PACKED = 2
SVC_GATE = $20F1
SVC_SCORE = $4C
RECORDS = $FC60
RECORD_COUNT = 10
RECORD_SIZE = 64
RECORD_DATA = 3

; Find or make the record for the table at rr0: save_tab = the table, save_rec = its data.
; The BIOS call may use any register, so the VM's are kept on the stack.
save_open:
        movw save_tab, rr0
        movw rr0, @rr0          ; the program id
        pushw rr12
        pushw rr14
        push r5
        clr r2                  ; the BIOS keeps r2 in the record's header
        call .svc
        pop r5
        popw rr14
        popw rr12
        movw save_rec, rr0
        ret
.svc:   pushw rr6
        mov r7, #SVC_SCORE
        jmp SVC_GATE

; Find the record for the table at rr0 without making one: save_tab = the table, and
; save_rec = its data, or 0 if the game has no record.
save_find:
        movw save_tab, rr0
        movw rr10, @rr0         ; the program id
        movw rr2, #RECORDS
        mov r7, #RECORD_COUNT
.rec:   movw rr0, @rr2
        cmpw rr0, rr10
        br z, .found
        addw rr2, #RECORD_SIZE
        dbnz r7, .rec
        movw rr2, #0
        br .out
.found: addw rr2, #RECORD_DATA
.out:   movw save_rec, rr2
        ret

; r0 = the checksum of the record's data: the program id's bytes, the version and every
; packed byte added up, XOR $A5.
save_sum:
        movw rr2, save_tab
        mov r0, @rr2
        mov r1, 1(rr2)
        add r0, r1
        movw rr2, save_rec
        mov r1, SAVE_VERSION(rr2)
        add r0, r1
        addw rr2, #SAVE_PACKED
        mov r7, #SAVE_BYTES
.add:   mov r1, (rr2)+
        add r0, r1
        dbnz r7, .add
        xor r0, #$A5
        ret

; r0 = 1 if the record holds a save with the table's layout version, else 0.
save_valid:
        movw rr2, save_rec
        cmpw rr2, #0
        br z, .no               ; no record
        movw rr8, save_tab
        mov r0, 2(rr8)          ; the layout version
        mov r1, SAVE_VERSION(rr2)
        cmp r0, r1
        br nz, .no
        call save_sum
        movw rr2, save_rec
        mov r1, SAVE_SUM(rr2)
        cmp r0, r1
        br nz, .no
        mov r0, #1
        ret
.no:    clr r0
        ret

; rr2 = the packed byte holding bit save_bit, r4 = its mask.
save_bit_at:
        pushw rr8
        movw rr2, save_bit
        mov r4, r3
        and r4, #7
        srl r2                  ; rr2 / 8
        rrc r3
        srl r2
        rrc r3
        srl r2
        rrc r3
        movw rr8, save_rec
        addw rr2, rr8
        addw rr2, #SAVE_PACKED
        movw rr8, #bit_masks
        add r9, r4
        adc r8, #0
        mov r4, @rr8
        popw rr8
        ret

; Append the low r7 bits of rr0 at save_bit, low bit first. Uses rr2, r4, r7.
save_put:
        push r5
        cmp r7, #0
        br z, .out
.bit:   bbc r1, #0, .zero
        call save_bit_at
        mov r5, @rr2
        or r5, r4
        mov @rr2, r5
.zero:  srl r0                  ; rr0 >> 1
        rrc r1
        call save_next
        dbnz r7, .bit
.out:   pop r5
        ret

; rr0 = the next r7 bits from save_bit, low bit first. Uses rr2, r4, r7, save_mask.
save_get:
        push r5
        movw rr0, #0
        movw rr2, #1
        movw save_mask, rr2
        cmp r7, #0
        br z, .out
.bit:   call save_bit_at
        mov r5, @rr2
        and r5, r4
        cmp r5, #0
        br z, .zero
        movw rr2, save_mask
        orw rr0, rr2
.zero:  movw rr2, save_mask     ; mask << 1
        sll r3
        rlc r2
        movw save_mask, rr2
        call save_next
        dbnz r7, .bit
.out:   pop r5
        ret

; save_bit += 1. Uses rr2.
save_next:
        movw rr2, save_bit
        addw rr2, #1
        movw save_bit, rr2
        ret

; rr8 = the table's first entry; save_n = the entry count; save_bit = 0.
save_entries:
        movw rr8, save_tab
        mov r0, 3(rr8)
        mov save_n, r0
        addw rr8, #4
        movw rr0, #0
        movw save_bit, rr0
        ret

; Read the entry at rr8: r7 = its width (bit 7: a flag), rr0 = its index, rr10 = its
; minimum; rr8 moves on to the next entry. Carry clear: no entries left.
save_entry:
        mov r0, save_n
        cmp r0, #0
        br z, .none
        dec r0
        mov save_n, r0
        mov r7, (rr8)+
        mov r0, (rr8)+
        mov r1, (rr8)+
        mov r2, (rr8)+
        mov r3, (rr8)+
        movw rr10, rr2
        setc
        ret
.none:  clrc
        ret

; ---------------------------------------------------------------- opcodes
; Each runs in the text bank, called by its op_ routine in engine.s, which goes on with the
; script (vm_next, push_next or text_wait) once it returns.

; SAVE table: write the saved variables into the record.
sv_save:
        call vm_word
        call save_open
        movw rr2, save_rec      ; clear the packed bytes
        addw rr2, #SAVE_PACKED
        mov r7, #SAVE_BYTES
        clr r0
.clr:   mov (rr2)+, r0
        dbnz r7, .clr
        call pack_vars
        movw rr8, save_tab
        mov r0, 2(rr8)
        movw rr2, save_rec
        mov SAVE_VERSION(rr2), r0
        call save_sum
        movw rr2, save_rec
        mov SAVE_SUM(rr2), r0
        ret

; Pack the variables of the table (save_tab) into the bytes at save_rec + SAVE_PACKED, which
; the caller has cleared.
pack_vars:
        call save_entries
.entry: call save_entry
        br nc, .done
        bbc r7, #7, .num
        pushw rr8
        call flag_at            ; rr2 = the flag's byte, r4 = its mask
        popw rr8
        mov r0, @rr2
        and r0, r4
        clr r1
        cmp r0, #0
        br z, .f0
        mov r1, #1
.f0:    clr r0
        mov r7, #1
        br .put
.num:   bbc r7, #6, .var
        movw rr2, rr0           ; a byte at this address (an object's place), bit 5:
        mov r1, @rr2            ; signed
        clr r0
        bbc r7, #5, .byte
        bbc r1, #7, .byte
        mov r0, #$FF
.byte:  and r7, #$1F
        br .min
.var:   call var_at             ; rr2 = the variable
        movw rr0, @rr2
.min:   subw rr0, rr10          ; minus the minimum
.put:   pushw rr8
        call save_put
        popw rr8
        br .entry
.done:  ret

; LOADSAVE table: if the record holds a save, read the variables from it and rr0 = 1 (pushed);
; otherwise change nothing and rr0 = 0.
sv_loadsave:
        call vm_word
        call save_find
        call save_valid
        cmp r0, #0
        br z, .no
        call unpack_vars
        call ob_unspawn         ; the objects where the save put them
        call ob_relist
        call ob_spawn
        movw rr0, #1
        ret
.no:    movw rr0, #0
        ret

; Read the variables of the table (save_tab) back from the bytes at save_rec + SAVE_PACKED.
unpack_vars:
        call save_entries
.entry: call save_entry
        br nc, .done
        movw save_idx, rr0
        pushw rr8
        bbc r7, #7, .num
        mov r7, #1
        call save_get
        movw rr10, rr0          ; the bit
        movw rr0, save_idx
        call flag_at
        mov r0, @rr2
        cmpw rr10, #0
        br z, .clear
        or r0, r4
        br .set
.clear: com r4
        and r0, r4
.set:   mov @rr2, r0
        popw rr8
        br .entry
.num:   push r7
        and r7, #$1F
        pushw rr10
        call save_get
        popw rr10
        addw rr0, rr10          ; plus the minimum
        movw rr10, rr0
        movw rr0, save_idx
        pop r7
        bbc r7, #6, .word
        movw rr2, rr0           ; a byte at this address
        mov r4, r11
        mov @rr2, r4
        popw rr8
        br .entry
.word:  call var_at
        movw @rr2, rr10
        popw rr8
        br .entry
.done:  ret

; HASSAVE table: rr0 = 1 (pushed) if the record holds a save with this layout version, else 0.
sv_hassave:
        call vm_word
        call save_find
        call save_valid
        mov r1, r0
        clr r0
        ret

; ERASE table: the record no longer counts as a save.
sv_erase:
        call vm_word
        call save_find
        movw rr2, save_rec
        cmpw rr2, #0
        br z, .out              ; no record: nothing to erase
        clr r0
        mov SAVE_VERSION(rr2), r0
        mov SAVE_SUM(rr2), r0
.out:   ret

; ---------------------------------------------------------------- passwords
; docs/engine.md, "Passwords"; crates/gc-studio/src/password.rs does the same in Rust.
; PWSHOW and PWENTER take a table in the save table's format (the variables listed in
; project.json's save.password), the password's length in bytes and in characters. pw_buf
; holds a checksum, the variables packed as a save packs them, and a spare byte for the
; last character's extra bits. The checksum is the program id's bytes, the layout version
; and the packed bytes added up, XOR $5A; the packed bytes are then XORed with a stream
; that starts from it (k = 5k + $3B). Every 5 bits, low bit first, is a character.

PW_ROW = 16                     ; keys on a line of the keyboard

; The operands: pw_tab = save_tab = the table, pw_bytes, pw_chars.
pw_operands:
        call vm_word
        movw pw_tab, rr0
        movw save_tab, rr0
        mov r2, (rr12)+
        mov pw_bytes, r2
        mov r2, (rr12)+
        mov pw_chars, r2
        ret

pw_clear:
        movw rr2, #pw_buf
        mov r7, #PW_BYTES + 1
        clr r0
.c:     mov (rr2)+, r0
        dbnz r7, .c
        ret

; r0 = the checksum of pw_buf's packed bytes, for the table at save_tab.
pw_sum:
        movw rr2, save_tab
        mov r0, @rr2
        mov r1, 1(rr2)
        add r0, r1
        mov r1, 2(rr2)
        add r0, r1
        movw rr2, #pw_buf + 1
        mov r7, pw_bytes
        dec r7                  ; at least 1: the compiler gives every password a packed byte
.add:   mov r1, (rr2)+
        add r0, r1
        dbnz r7, .add
        xor r0, #$5A
        ret

; XOR the packed bytes with the stream from the checksum (twice is no change).
pw_whiten:
        mov r0, pw_buf
        movw rr2, #pw_buf + 1
        mov r7, pw_bytes
        dec r7
.x:     mov r1, r0              ; k = 5k + $3B
        sll r1
        sll r1
        add r0, r1
        add r0, #$3B
        mov r1, @rr2
        xor r1, r0
        mov (rr2)+, r1
        dbnz r7, .x
        ret

; Pack the table's variables into pw_buf, with the checksum, whitened.
pw_pack:
        call pw_clear
        movw rr0, #pw_buf + 1 - SAVE_PACKED
        movw save_rec, rr0
        call pack_vars
        call pw_sum
        mov pw_buf, r0
        jmp pw_whiten

; Write the password's characters at rr8, a space after every four; rr8 moves on.
pw_code:
        movw rr0, #pw_buf - SAVE_PACKED
        movw save_rec, rr0
        movw rr0, #0
        movw save_bit, rr0
        clr r11
.c:     mov r0, pw_chars
        cmp r11, r0
        br nc, .out
        call pw_space
        mov r7, #5
        call save_get           ; rr0 = the next character's 5 bits
        movw rr2, #pw_alphabet
        add r3, r1
        adc r2, #0
        mov r4, @rr2
        mov @rr8, r4
        addw rr8, #1
        inc r11
        br .c
.out:   ret

; Before character r11 (not the first) of every four: a space at rr8.
pw_space:
        cmp r11, #0
        br z, .out
        mov r0, r11
        and r0, #3
        br nz, .out
        mov r4, #' '
        mov @rr8, r4
        addw rr8, #1
.out:   ret

; Copy the string at rr0, without its 0, to rr8; rr8 moves on.
pw_copy:
        mov r4, (rr0)+
        cmp r4, #0
        br z, .out
        mov @rr8, r4
        addw rr8, #1
        br pw_copy
.out:   ret

; rr8 = the text cell at line r0, column r1. Uses rr2.
pw_cell:
        clr r2
        mov r3, r1
        mult rr2, #6 * 40       ; 6 pixel columns a character, 40 VRAM bytes a column
        movw rr8, #TEXT_ORIGIN
        addw rr8, rr2
        clr r2
        mov r3, r0
        mult rr2, #LINE_BYTES
        addw rr8, rr2
        ret

; rr8 = the cell of typed character r1 on the first line (a space after every four).
pw_slot:
        mov r0, r1
        srl r0
        srl r0
        add r1, r0
        clr r0
        jmp pw_cell

; Draw key r1 (0-31) of the keyboard, inverted if r0 = $FF: 16 keys a line on lines 1-2,
; a space between keys. Uses r0-r4, r7, rr8, rr10.
pw_key:
        mov text_inv, r0
        mov r0, r1
        swap r0
        and r0, #$0F
        inc r0
        push r1
        and r1, #PW_ROW - 1
        sll r1
        call pw_cell
        pop r1
        movw rr2, #pw_alphabet
        add r3, r1
        adc r2, #0
        mov r4, @rr2
        call tx_put_char
        clr r0
        mov text_inv, r0
        ret

; PWSHOW table, bytes, chars: show the password in the text box; A closes it (op_pwshow
; waits in TS_TEXT).
sv_pwshow:
        call pw_operands
        call pw_pack
        movw rr0, #pw_title
        movw rr8, #pw_text
        call pw_copy
        call pw_code
        clr r4
        mov @rr8, r4
        movw rr0, #pw_text
        jmp tx_show_text

; PWENTER table, bytes, chars: the entry screen in the text box, the characters typed so far
; on the first line and the keyboard on the next two. The thread waits in TS_PASSWORD
; (op_pwenter); sv_pw_tick pushes 1 (a password for this table: its variables are loaded) or 0.
sv_pwenter:
        call pw_operands
        movw rr8, #pw_text
        clr r11
.u:     mov r0, pw_chars        ; a _ for each character to type
        cmp r11, r0
        br nc, .keys
        call pw_space
        mov r4, #'_'
        mov @rr8, r4
        addw rr8, #1
        inc r11
        br .u
.keys:  movw rr0, #pw_keys
        call pw_copy
        clr r4
        mov @rr8, r4
        movw rr0, #pw_text
        call tx_show_text
        clr r0
        mov pw_len, r0
        mov pw_cur, r0
        mov r0, #$FF            ; the selected key, inverted
        clr r1
        jmp pw_key

; Each tick while a thread (rr14) waits in TS_PASSWORD: the D-pad moves the selected key,
; A types it (or, once every character is in, checks the password), B rubs out the last
; character (or, with none, gives up). r4 = 1 when the thread goes on (the box closed, 1 or
; 0 pushed). Keeps r5, the scheduler's. Called through pw_tick in engine.s.
sv_pw_tick:
        mov r0, pad_new
        bbs r0, #PAD_A, .a
        mov r1, pad2_new
        bbc r1, #PAD2_B, .keys
        jmp .b
.keys:  mov r1, pw_cur
        mov r2, r1
        mov r3, r1
        and r3, #PW_ROW - 1     ; the key's column
        bbc r0, #PAD_LEFT, .r
        cmp r3, #0
        br z, .r
        dec r2
.r:     bbc r0, #PAD_RIGHT, .up
        cmp r3, #PW_ROW - 1
        br z, .up
        inc r2
.up:    bbc r0, #PAD_UP, .dn
        cmp r2, #PW_ROW
        br c, .dn
        sub r2, #PW_ROW
.dn:    bbc r0, #PAD_DOWN, .mv
        cmp r2, #PW_ROW
        br nc, .mv
        add r2, #PW_ROW
.mv:    cmp r1, r2
        br z, .none
        mov pw_cur, r2
        clr r0
        call pw_key             ; the old key back to normal
        mov r1, pw_cur
        mov r0, #$FF
        call pw_key
.none:  clr r4
        ret
.a:     mov r1, pw_len
        mov r2, pw_chars
        cmp r1, r2
        br nc, .check
        movw rr2, #pw_syms      ; pw_syms[pw_len] = the selected key
        add r3, r1
        adc r2, #0
        mov r0, pw_cur
        mov @rr2, r0
        inc r1
        mov pw_len, r1
        dec r1
        call pw_slot
        mov r1, pw_cur
        movw rr2, #pw_alphabet
        add r3, r1
        adc r2, #0
        mov r4, @rr2
        call tx_put_char
        clr r4
        ret
.b:     mov r1, pw_len
        cmp r1, #0
        br z, .cancel
        dec r1
        mov pw_len, r1
        call pw_slot
        mov r4, #'_'
        call tx_put_char
        clr r4
        ret
.cancel:
        movw rr0, #0
        br .end
.check: call pw_decode
.end:   pushw rr0
        call tx_close_text
        popw rr0
        call vm_push
        mov r4, #1
        ret

; The typed characters back into pw_buf. If they're a password for the table: load its
; variables, rr0 = 1. Otherwise change nothing, rr0 = 0.
pw_decode:
        call pw_clear
        movw rr0, #pw_buf - SAVE_PACKED
        movw save_rec, rr0
        movw rr0, #0
        movw save_bit, rr0
        clr r11
.s:     mov r0, pw_chars
        cmp r11, r0
        br nc, .sum
        movw rr2, #pw_syms
        add r3, r11
        adc r2, #0
        mov r1, @rr2
        clr r0
        mov r7, #5
        call save_put
        inc r11
        br .s
.sum:   call pw_whiten
        movw rr0, pw_tab
        movw save_tab, rr0
        call pw_sum
        mov r1, pw_buf
        cmp r0, r1
        br nz, .no
        movw rr0, #pw_buf + 1 - SAVE_PACKED
        movw save_rec, rr0
        call unpack_vars
        movw rr0, #1
        ret
.no:    movw rr0, #0
        ret

; ---------------------------------------------------------------- objects
; Objects (docs/engine.md, Objects): where each is lives in `objects` (ram.s), its fixed part
; in the game's table g_obj, after save_end: a count, then GO_SIZE bytes an object. An
; object in the scene playing has an actor, taken from the free slots from 15 down so the
; scene's own actors keep their numbers. The objects carried are listed in inv_list too, in
; the order they were picked up. Entered through obj_reset, obj_spawn and the OBJ* and
; INV* opcodes' routines in engine.s.

; Every object at its home, in no actor, nothing carried: at power-on, and from ob_resetall.
ob_reset:
        clr r0
        mov inv_n, r0
        mov r0, #$FF
        mov inv_used, r0
        movw rr8, #g_obj
        mov r7, (rr8)+
        cmp r7, #0
        br z, .out
        movw rr2, #objects
.o:     mov r0, GO_ROOM(rr8)
        mov (rr2)+, r0
        mov r0, GO_ROOM+1(rr8)
        mov (rr2)+, r0
        mov r0, GO_ROOM+2(rr8)
        mov (rr2)+, r0
        mov r0, #$FF
        mov (rr2)+, r0
        addw rr8, #GO_SIZE
        dbnz r7, .o
.out:   ret

; inv_list again from the table (after a load): the objects carried, in the table's order.
ob_relist:
        clr r0
        mov inv_n, r0
        mov r0, #$FF
        mov inv_used, r0
        mov r0, g_obj
        mov ob_left, r0
        movw rr2, #objects
        clr r1                  ; the object's number
.o:     mov r0, ob_left
        cmp r0, #0
        br z, .out
        dec r0
        mov ob_left, r0
        mov r0, OB_ROOM(rr2)
        cmp r0, #OB_CARRIED
        br nz, .next
        mov ob_i, r1
        push r1
        call inv_add
        pop r1
.next:  addw rr2, #OBJ_SIZE
        inc r1
        br .o
.out:   ret

; As a scene starts, once its own actors are in: an actor for each object in this room.
; Every other actor is gone, so no object has one yet.
ob_spawn:
        movw rr8, #g_obj
        mov r0, (rr8)+
        mov ob_left, r0
        movw rr2, #objects
.o:     mov r0, ob_left
        cmp r0, #0
        br z, .out
        dec r0
        mov ob_left, r0
        mov r0, #$FF
        mov OB_SLOT(rr2), r0
        mov r0, OB_ROOM(rr2)
        mov r1, cur_room
        cmp r0, r1
        br nz, .next
        call ob_place
.next:  addw rr2, #OBJ_SIZE
        addw rr8, #GO_SIZE
        br .o
.out:   ret

; Take away the actor of every object that has one (before the table changes under them).
ob_unspawn:
        movw rr8, #g_obj
        mov r0, (rr8)+
        mov ob_left, r0
        movw rr2, #objects
.o:     mov r0, ob_left
        cmp r0, #0
        br z, .out
        dec r0
        mov ob_left, r0
        call ob_drop_actor
        addw rr2, #OBJ_SIZE
        br .o
.out:   ret

; The object at rr2 has no actor any more. Its actor goes as actor.remove's would, but the
; threads it owned go on, owned by the scene: picking an object up is its own talk script.
; Keeps rr2.
ob_drop_actor:
        mov r0, OB_SLOT(rr2)
        cmp r0, #$FF
        br z, .out
        mov r4, r0
        call ob_actor
        clr r0
        mov A_FLAGS(rr10), r0
        movw rr8, #threads
        mov r7, #MAX_THREADS
.t:     mov r0, T_OWNER(rr8)
        cmp r0, r4
        br nz, .tn
        mov r0, #SELF
        mov T_OWNER(rr8), r0
.tn:    addw rr8, #THREAD_SIZE
        dbnz r7, .t
        mov r0, #$FF
        mov OB_SLOT(rr2), r0
.out:   ret

; rr10 = the highest free slot but the player's, r7 its number (0: none free). Uses r0.
ob_slot:
        movw rr10, #actors + 15 * ACTOR_SIZE
        mov r7, #15
.find:  mov r0, A_FLAGS(rr10)
        bbc r0, #0, .out
        subw rr10, #ACTOR_SIZE
        dbnz r7, .find
.out:   ret

; Give the object at rr2 (its g_obj entry at rr8) an actor at its cells in the highest free
; slot. With none free it waits in the table, unseen. Keeps rr2 and rr8. The rectangles the
; slot was last drawn in stay, so the renderer still restores what was under them.
ob_place:
        pushw rr2
        pushw rr8
        call ob_slot
        cmp r7, #0
        br z, .out
        mov OB_SLOT(rr2), r7
        clr r4
        movw rr0, rr10
        mov r7, #A_RECT0
.c1:    mov (rr0)+, r4
        dbnz r7, .c1
        addw rr0, #A_ANIM - A_RECT0
        mov r7, #ACTOR_SIZE - A_ANIM
.c2:    mov (rr0)+, r4
        dbnz r7, .c2
        addw rr0, #A_EXT - ACTOR_SIZE
        mov r7, #ACTOR_SIZE
.c3:    mov (rr0)+, r4
        dbnz r7, .c3
        mov r0, GO_FLAGS(rr8)
        mov A_FLAGS(rr10), r0
        mov r0, GO_SPRITE(rr8)
        mov A_SPRITE(rr10), r0
        mov r0, GO_TALK(rr8)    ; picking it up
        mov A_SCRIPT(rr10), r0
        mov r0, GO_TALK+1(rr8)
        mov A_SCRIPT+1(rr10), r0
        clr r0                  ; x and y: the cells x 8
        mov r1, OB_CX(rr2)
        call .x8
        mov A_XH(rr10), r0
        mov A_X(rr10), r1
        clr r0
        mov r1, OB_CY(rr2)
        call .x8
        mov A_YH(rr10), r0
        mov A_Y(rr10), r1
        call m_restart_anim
.out:   popw rr8
        popw rr2
        ret
.x8:    sll r1
        rlc r0
        sll r1
        rlc r0
        sll r1
        rlc r0
        ret

; rr10 = actor r0 (below 16).
ob_actor:
        clr r10
        mov r11, r0
        swap r11
        sll r11
        rlc r10
        addw rr10, #actors
        ret

; The object named by the byte operand at the PC: ob_i = its number, rr2 = its place in
; `objects`, rr8 = its g_obj entry. Uses r0, r1.
ob_ptrs:
        mov r1, (rr12)+
; The same for object r1.
ob_ptrs_of:
        mov ob_i, r1
        clr r0
        movw rr2, rr0
        sll r3
        rlc r2
        sll r3
        rlc r2
        addw rr2, #objects
        mult rr0, #GO_SIZE
        movw rr8, rr0
        addw rr8, #g_obj + 1
        ret

; Object ob_i joins the end of inv_list (not past INV_MAX). Uses r0, r1, rr8.
inv_add:
        mov r1, inv_n
        cmp r1, #INV_MAX
        br nc, .out
        movw rr8, #inv_list
        add r9, r1
        adc r8, #0
        mov r0, ob_i
        mov @rr8, r0
        inc r1
        mov inv_n, r1
.out:   ret

; Object ob_i leaves inv_list, the ones after it moving up. Uses r0, r1, r7, rr8.
inv_take:
        movw rr8, #inv_list
        mov r7, inv_n
        cmp r7, #0
        br z, .out
        mov r1, ob_i
.f:     mov r0, @rr8
        cmp r0, r1
        br z, .found
        incw rr8
        dbnz r7, .f
        ret
.found: dec r7                  ; the entries after it
        br z, .last
.mv:    mov r0, 1(rr8)
        mov (rr8)+, r0
        dbnz r7, .mv
.last:  mov r0, inv_n
        dec r0
        mov inv_n, r0
.out:   ret

; Object ob_i (place at rr2, entry at rr8) goes to room r0, cells r1 and (r4), with an actor
; if that's this room. Keeps rr2 and rr8.
ob_move:
        push r0
        push r1
        push r4
        pushw rr8
        call ob_drop_actor
        mov r0, OB_ROOM(rr2)    ; carried: it leaves the list
        cmp r0, #OB_CARRIED
        br nz, .kept
        call inv_take
.kept:  popw rr8
        pop r4
        pop r1
        pop r0
        mov OB_ROOM(rr2), r0
        mov OB_CX(rr2), r1
        mov OB_CY(rr2), r4
        cmp r0, #OB_CARRIED
        br nz, .room
        pushw rr8
        call inv_add
        popw rr8
        ret
.room:  mov r1, cur_room
        cmp r0, r1
        br nz, .out
        call ob_place
.out:   ret

; OBJAT object, room, cell x, cell y: the object goes there (OB_GONE: out of the world;
; OB_CARRIED: the player carries it).
ob_at:  call ob_ptrs
        mov r0, (rr12)+
        mov r1, (rr12)+
        mov r4, (rr12)+
        jmp ob_move

; OBJDROP object ($FF: the one last picked in the inventory): it goes where the player
; stands in this room, its hitbox's bottom on the player's (the cells nearest). rr0 = 1, or
; 0 with no slot free (or no object), and it stays where it was.
ob_drop:
        mov r1, (rr12)+
        cmp r1, #$FF
        br nz, .obj
        mov r1, inv_used
        cmp r1, #$FF
        br z, .no
.obj:   call ob_ptrs_of
        mov r0, OB_SLOT(rr2)    ; here already: its own slot will do
        cmp r0, #$FF
        br nz, .free
        pushw rr2
        call ob_slot
        popw rr2
        cmp r7, #0
        br z, .no
.free:  pushw rr2
        pushw rr8
        movw rr10, #actors
        call m_hitbox           ; r3 = the player's height, kept in r7
        mov r7, r3
        popw rr8
        popw rr2
        mov r0, A_XH(rr10)      ; x: the player's, to the nearest cell
        mov r1, A_X(rr10)
        addw rr0, #4
        call .div8
        push r1
        mov r0, A_YH(rr10)      ; y: the player's bottom less the object's height
        mov r1, A_Y(rr10)
        add r1, r7
        adc r0, #0
        mov r4, GO_H(rr8)
        sub r1, r4
        sbc r0, #0
        addw rr0, #4
        bbc r0, #7, .y
        movw rr0, #0            ; above the scene's top: its top row
.y:     call .div8
        mov r4, r1
        pop r1
        mov r0, cur_room
        call ob_move
        movw rr0, #1
        ret
.no:    movw rr0, #0
        ret
.div8:  srl r0
        rrc r1
        srl r0
        rrc r1
        srl r0
        rrc r1
        ret

; OBJWHERE object: rr0 = its room (OB_CARRIED, OB_GONE, or a scene's index).
ob_where:
        call ob_ptrs
        clr r0
        mov r1, OB_ROOM(rr2)
        ret

; OBJNEAR object, pixels: rr0 = 1 if it's in this room with its hitbox within that many
; pixels of the player's, else 0.
ob_near:
        call ob_ptrs
        mov r7, (rr12)+
        mov r0, OB_SLOT(rr2)
        cmp r0, #$FF
        br z, .no
        call ob_actor
        call m_actor_box
        cmp r7, #0
        br z, .test
.grow:  call m_box_grow
        dbnz r7, .grow
.test:  pushw rr12
        movw rr12, #actors
        call m_box_overlaps
        popw rr12
        clr r0
        mov r1, r4
        ret
.no:    movw rr0, #0
        ret

; USEON kind, n: rr0 = 1 if the player faces actor n (kind 0: the actor is active and its
; hitbox overlaps the player's moved 4 pixels the way it faces, as talking needs) or stands
; in trigger n (kind 1: bit n of trig_in), else 0.
ob_useon:
        mov r4, (rr12)+
        mov r1, (rr12)+
        cmp r4, #0
        br z, .actor
        mov r3, trig_in+1       ; triggers 0-7
        cmp r1, #8
        br c, .sh
        mov r3, trig_in         ; 8-15
        sub r1, #8
.sh:    cmp r1, #0
        br z, .bit
        srl r3
        dec r1
        br .sh
.bit:   and r3, #1
        clr r0
        mov r1, r3
        ret
.actor: mov r0, r1
        call ob_actor
        mov r4, A_FLAGS(rr10)
        bbc r4, #0, .no
        pushw rr12
        movw rr12, rr10         ; the actor, for box_overlaps
        movw rr10, #actors
        mov r7, A_DIR(rr10)
        call ob_reach
        popw rr12
        clr r0
        mov r1, r4
        ret
.no:    movw rr0, #0
        ret

; r4 = 1 if the player (rr10), facing way r7, reaches the actor at rr12 as the talk button
; does: its hitbox moved 4 pixels that way overlaps the actor's. Uses r0-r4, r8, r9.
ob_reach:
        call m_actor_box
        mov r4, r7
        mov r1, box_y+1
        mov r0, box_y
        cmp r4, #DIR_DOWN
        br nz, .up
        addw rr0, #4
.up:    cmp r4, #DIR_UP
        br nz, .ys
        subw rr0, #4
.ys:    mov box_y, r0
        mov box_y+1, r1
        mov r1, box_x+1
        mov r0, box_x
        cmp r4, #DIR_RIGHT
        br nz, .left
        addw rr0, #4
.left:  cmp r4, #DIR_LEFT
        br nz, .xs
        subw rr0, #4
.xs:    mov box_x, r0
        mov box_x+1, r1
        jmp m_box_overlaps

; TAP: what the touch cell is on, in the world: of the active, visible actors whose hitboxes
; overlap the cell, the one whose middle is nearest the cell's (the player on a tie).
; tap_res = 0 none (or no player), 1 the player, 2 another (tap_actor) that the player
; reaches once it faces it, 3 one it doesn't. For an actor, r7 = the way the player is to
; face: the way across to it or, further up or down (not in a platformer), the way down;
; else r7 = $FF.
ob_tap:
        mov r7, #$FF
        clr r0
        mov tap_res, r0
        mov r4, actors          ; the player's flags: none in a point-and-click scene
        bbs r4, #0, .on
        ret
.on:    pushw rr12
        push r5                 ; run_threads' count
        movw rr2, #tp_x         ; the box = the cell, moved by the camera
        mov r4, touch_col
        add r3, r4
        adc r2, #0
        clr r0
        mov r1, @rr2
        movw rr2, cam_x
        addw rr0, rr2
        movw box_x, rr0
        mov r1, touch_row       ; row x 16
        swap r1
        clr r0
        movw rr2, cam_y
        addw rr0, rr2
        movw box_y, rr0
        mov r0, #15
        mov box_w, r0
        mov r0, #16
        mov box_h, r0
        mov r6, #$FF            ; the nearest so far: none
        movw rr0, #$FFFF
        movw tap_d, rr0
        movw rr12, #actors
        mov r5, #MAX_ACTORS
.a:     mov r4, A_FLAGS(rr12)
        and r4, #F_ACTIVE | F_VISIBLE
        cmp r4, #F_ACTIVE | F_VISIBLE
        br nz, .next
        call m_box_overlaps     ; (rect = its hitbox)
        cmp r4, #0
        br z, .next
        clr r0                  ; how far its middle is from the cell's, across and down
        mov r1, rect_w+1
        srl r1
        movw rr2, rect_x
        addw rr0, rr2
        movw rr2, box_x
        addw rr2, #7
        subw rr0, rr2
        call ob_abs
        movw rr8, rr0
        clr r0
        mov r1, rect_h+1
        srl r1
        movw rr2, rect_y
        addw rr0, rr2
        movw rr2, box_y
        addw rr2, #8
        subw rr0, rr2
        call ob_abs
        addw rr0, rr8
        movw rr2, tap_d
        cmpw rr0, rr2
        br nc, .next            ; no nearer
        movw tap_d, rr0
        mov r6, #MAX_ACTORS
        sub r6, r5
.next:  addw rr12, #ACTOR_SIZE
        dbnz r5, .a
        cmp r6, #$FF
        jmp z, .out
        mov r0, #1
        cmp r6, #0
        jmp z, .res             ; the player
        mov tap_actor, r6
        mov r0, r6
        call ob_actor
        movw rr12, rr10         ; the actor
        movw rr10, #actors
        mov r0, A_XH(rr12)      ; rr0 = its x less the player's, rr2 = the same down
        mov r1, A_X(rr12)
        mov r2, A_XH(rr10)
        mov r3, A_X(rr10)
        subw rr0, rr2
        mov r2, A_YH(rr12)
        mov r3, A_Y(rr12)
        mov r4, A_YH(rr10)
        mov r8, r4
        mov r4, A_Y(rr10)
        mov r9, r4
        subw rr2, rr8
        mov r7, #DIR_RIGHT
        bbc r0, #7, .xp
        mov r7, #DIR_LEFT
.xp:    call ob_abs
        mov r4, A_FLAGS(rr10)
        bbs r4, #5, .faced      ; F_GRAVITY: left or right only
        mov r5, #DIR_DOWN
        bbc r2, #7, .yp
        mov r5, #DIR_UP
.yp:    pushw rr0
        movw rr0, rr2
        call ob_abs
        movw rr2, rr0
        popw rr0
        cmpw rr0, rr2           ; further across, or as far: left or right
        br nc, .faced
        mov r7, r5
.faced: call ob_reach
        mov r0, #3
        cmp r4, #0
        br z, .res
        mov r0, #2
.res:   mov tap_res, r0
.out:   pop r5
        popw rr12
        ret

; rr0 = |rr0| (signed). Keeps the rest.
ob_abs: bbc r0, #7, .p
        pushw rr2
        movw rr2, #0
        subw rr2, rr0
        movw rr0, rr2
        popw rr2
.p:     ret
tp_x:   .db 0, 16, 31, 47, 62, 77, 93, 108, 124, 139, 154, 170, 185 ; the touch columns' left edges (menu.s, touch_x)

; OBJRESET: every object back at its home.
ob_resetall:
        call ob_unspawn
        call ob_reset
        jmp ob_spawn

; INV what: rr0 = 0 the objects carried, 1 the object last picked in the inventory ($FF
; none).
iv_value:
        mov r4, (rr12)+
        clr r0
        mov r1, inv_n
        cmp r4, #0
        br z, .out
        mov r1, inv_used
.out:   ret

; INVPICK: pop the inventory menu's pick: inv_used = that object carried, or $FF.
iv_pick:
        call vm_pop
        mov r0, #$FF
        cmp r1, inv_n
        br nc, .set
        movw rr8, #inv_list
        add r9, r1
        adc r8, #0
        mov r0, @rr8
.set:   mov inv_used, r0
        ret

; INVMENU actor, column, column 2, row, flags, cancel: MENU's operands for the objects
; carried, in inv_ops, their names copied into inv_text (a menu reads its strings where
; they are, and this bank isn't mapped while it runs). The mask of the options shown is
; pushed, the script's PC kept in inv_pc and rr12 pointed at inv_ops; op_invmenu then shows
; it as MENU would and puts the PC back.
iv_menu:
        movw rr8, #inv_ops
        mov r0, (rr12)+         ; the cursor actor
        mov (rr8)+, r0
        mov r0, inv_n           ; the count
        mov (rr8)+, r0
        mov r7, #4              ; column, column 2, row, flags
.ops:   mov r0, (rr12)+
        mov (rr8)+, r0
        dbnz r7, .ops
        clr r0                  ; start: the first
        mov (rr8)+, r0
        mov r0, (rr12)+         ; cancel
        mov (rr8)+, r0
        clr r0                  ; dx, dy
        mov (rr8)+, r0
        mov (rr8)+, r0
        movw inv_pc, rr12
        mov r7, inv_n           ; a string each: its name, copied
        cmp r7, #0
        br z, .mask
        movw rr2, #inv_text
        movw rr12, #inv_list
.name:  mov (rr8)+, r2
        mov (rr8)+, r3
        mov r1, (rr12)+
        pushw rr8
        pushw rr2
        call ob_ptrs_of         ; rr8 = its entry
        popw rr2
        movw rr0, GO_NAME(rr8)
        movw rr8, rr2
        cmpw rr0, #0
        br z, .end
.ch:    mov r4, (rr0)+
        cmp r4, #0
        br z, .end
        mov (rr8)+, r4
        br .ch
.end:   clr r4
        mov @rr8, r4
        popw rr8
        addw rr2, #INV_NAME
        dbnz r7, .name
.mask:  mov r4, inv_n           ; every option shown: (1 << count) - 1
        movw rr0, #0
        cmp r4, #0
        br z, .push
.bit:   sll r1
        inc r1
        dbnz r4, .bit
.push:  call vm_push
        movw rr12, #inv_ops
        ret

pw_alphabet: .db "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
pw_title:    .db "YOUR PASSWORD:\n", 0
pw_keys:     .db "\nA B C D E F G H J K L M N P Q R\nS T U V W X Y Z 2 3 4 5 6 7 8 9", 0
save_end:                       ; the game's save and password tables follow (gc-studio)
