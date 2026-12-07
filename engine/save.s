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
;   byte width (1-16; bit 7: a flag, width 1), word variable index or flag number,
;   word minimum (numbers are stored minus it).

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
.num:   call var_at             ; rr2 = the variable
        movw rr0, @rr2
        subw rr0, rr10          ; minus the minimum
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
.num:   pushw rr10
        call save_get
        popw rr10
        addw rr0, rr10          ; plus the minimum
        movw rr10, rr0
        movw rr0, save_idx
        call var_at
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

pw_alphabet: .db "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
pw_title:    .db "YOUR PASSWORD:\n", 0
pw_keys:     .db "\nA B C D E F G H J K L M N P Q R\nS T U V W X Y Z 2 3 4 5 6 7 8 9", 0
save_end:                       ; the game's save and password tables follow (gc-studio)
