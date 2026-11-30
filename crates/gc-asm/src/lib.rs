//! Open SM8521 assembler and linker (phase 1, not started).
//!
//! Plan (docs/plan.md §3.1): encode from the same opcode tables as gc-core's
//! disassembler, and prove it by disassembling every reachable instruction in
//! the commercial carts and kernel, reassembling, and requiring identical bytes.

#[cfg(test)]
mod tests {
    /// The test oracle is reachable: gc-core decodes and prints instructions.
    #[test]
    fn gc_core_oracle_links() {
        let bytes = [0xFFu8, 0, 0, 0];
        let i = gc_core::cpu::decode(0x4020, |a| bytes[(a - 0x4020) as usize]);
        assert!(i.len >= 1);
        assert!(!gc_core::cpu::format_instr(&i).is_empty());
    }
}
