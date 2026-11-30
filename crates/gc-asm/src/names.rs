//! On-chip register names (SM8521 datasheet), as the disassembler prints them.
//! A test checks this table against gc-core's.

#[rustfmt::skip]
const NAMES: &[(&str, u8)] = &[
    ("IE0", 0x10), ("IE1", 0x11), ("IR0", 0x12), ("IR1", 0x13),
    ("P0", 0x14), ("P1", 0x15), ("P2", 0x16), ("P3", 0x17),
    ("SYS", 0x19), ("CKC", 0x1A), ("SPH", 0x1C), ("SPL", 0x1D),
    ("PS0", 0x1E), ("PS1", 0x1F), ("P0C", 0x20), ("P1C", 0x21),
    ("P2C", 0x22), ("P3C", 0x23), ("MMU0", 0x24), ("MMU1", 0x25),
    ("MMU2", 0x26), ("MMU3", 0x27), ("MMU4", 0x28), ("URTT", 0x2B),
    ("URTR", 0x2C), ("URTS", 0x2D), ("URTC", 0x2E), ("LCDC", 0x30),
    ("LCH", 0x31), ("LCV", 0x32), ("DMC", 0x34), ("DMX1", 0x35),
    ("DMY1", 0x36), ("DMDX", 0x37), ("DMDY", 0x38), ("DMX2", 0x39),
    ("DMY2", 0x3A), ("DMPL", 0x3B), ("DMBR", 0x3C), ("DMVP", 0x3D),
    ("SGC", 0x40), ("SG0L", 0x42), ("SG1L", 0x44), ("SG0TH", 0x46),
    ("SG0TL", 0x47), ("SG1TH", 0x48), ("SG1TL", 0x49), ("SG2L", 0x4A),
    ("SG2TH", 0x4C), ("SG2TL", 0x4D), ("SGDA", 0x4E), ("TM0C", 0x50),
    ("TM0D", 0x51), ("TM1C", 0x52), ("TM1D", 0x53), ("CLKT", 0x54),
    ("WDT", 0x5E), ("WDTC", 0x5F), ("SG0W0", 0x60), ("SG0W1", 0x61),
    ("SG0W2", 0x62), ("SG0W3", 0x63), ("SG0W4", 0x64), ("SG0W5", 0x65),
    ("SG0W6", 0x66), ("SG0W7", 0x67), ("SG0W8", 0x68), ("SG0W9", 0x69),
    ("SG0W10", 0x6A), ("SG0W11", 0x6B), ("SG0W12", 0x6C), ("SG0W13", 0x6D),
    ("SG0W14", 0x6E), ("SG0W15", 0x6F), ("SG1W0", 0x70), ("SG1W1", 0x71),
    ("SG1W2", 0x72), ("SG1W3", 0x73), ("SG1W4", 0x74), ("SG1W5", 0x75),
    ("SG1W6", 0x76), ("SG1W7", 0x77), ("SG1W8", 0x78), ("SG1W9", 0x79),
    ("SG1W10", 0x7A), ("SG1W11", 0x7B), ("SG1W12", 0x7C), ("SG1W13", 0x7D),
    ("SG1W14", 0x7E), ("SG1W15", 0x7F),
];

/// Address of a register name (case-insensitive). `SP` is the word at `SPH`.
pub fn addr(name: &str) -> Option<u8> {
    if name.eq_ignore_ascii_case("SP") {
        return Some(0x1C);
    }
    NAMES
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|&(_, a)| a)
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_gc_core() {
        for a in 0u16..0x100 {
            if let Some(n) = gc_core::regs::name(a) {
                assert_eq!(super::addr(n), Some(a as u8), "{n}");
            }
        }
        let ours = super::NAMES.len();
        let theirs = (0u16..0x100).filter(|&a| gc_core::regs::name(a).is_some()).count();
        assert_eq!(ours, theirs);
    }
}
