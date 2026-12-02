; Saves (phase 6). docs/engine.md, "Saves".
;
; The BIOS keeps one 64-byte record per program id in battery RAM (FC60-FEDF, 10 records):
; the id (big-endian), a byte the BIOS writes from the caller's r2, then 61 data bytes.
; Service $4C finds the record for the id in rr0, or makes one (carry set; its data starts
; FF FF FF FF FF), and returns the address of its data in rr0. Only SAVE calls it: checking,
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
; SAVE table: write the saved variables into the record.
op_save:
        call vm_word
        call save_open
        movw rr2, save_rec      ; clear the packed bytes
        addw rr2, #SAVE_PACKED
        mov r7, #SAVE_BYTES
        clr r0
.clr:   mov (rr2)+, r0
        dbnz r7, .clr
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
.done:  movw rr8, save_tab
        mov r0, 2(rr8)
        movw rr2, save_rec
        mov SAVE_VERSION(rr2), r0
        call save_sum
        movw rr2, save_rec
        mov SAVE_SUM(rr2), r0
        jmp vm_next

; LOADSAVE table: if the record holds a save, read the variables from it and push 1;
; otherwise change nothing and push 0.
op_loadsave:
        call vm_word
        call save_find
        call save_valid
        cmp r0, #0
        br z, .no
        call save_entries
.entry: call save_entry
        br nc, .yes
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
.yes:   movw rr0, #1
        jmp push_next
.no:    movw rr0, #0
        jmp push_next

; HASSAVE table: push 1 if the record holds a save with this layout version, else 0.
op_hassave:
        call vm_word
        call save_find
        call save_valid
        mov r1, r0
        clr r0
        jmp push_next

; ERASE table: the record no longer counts as a save.
op_erase:
        call vm_word
        call save_find
        movw rr2, save_rec
        cmpw rr2, #0
        jmp z, vm_next          ; no record: nothing to erase
        clr r0
        mov SAVE_VERSION(rr2), r0
        mov SAVE_SUM(rr2), r0
        jmp vm_next
