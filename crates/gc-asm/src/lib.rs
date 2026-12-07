//! Open SM8521 assembler for the Game.com.
//!
//! [`assemble`] turns source (syntax in [`asm`]) into a header-relative cart image plus
//! symbols; `gcs` packs it with gc-pack. Instructions use gc-core's disassembler syntax
//! with expressions for numbers. The encoder is held to the decoder by
//! `tests/round_trip.rs`: every encoding the decoder knows must reassemble to an
//! instruction that disassembles the same, and the code in every commercial cart and the
//! kernel must reassemble to identical bytes.

pub mod asm;
pub mod encode;
pub mod expr;
pub mod names;
pub mod operand;
pub mod tiger;

pub use asm::{CartInfo, Loader, Output, Symbol, assemble, assemble_tiger};

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsmError(pub String);

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AsmError {}

/// Assemble one instruction, as it would sit at `addr` (for relative branches).
/// Text after `;` is a comment.
pub fn assemble_instr(line: &str, addr: u16) -> Result<Vec<u8>, AsmError> {
    let code = line.split(';').next().unwrap_or("").trim();
    let (mnemonic, rest) = code.split_once(char::is_whitespace).unwrap_or((code, ""));
    let ops = if rest.trim().is_empty() {
        Vec::new()
    } else {
        rest.split(',').map(operand::parse).collect::<Result<Vec<_>, _>>().map_err(AsmError)?
    };
    encode::encode(mnemonic, &ops, addr)
        .ok_or_else(|| AsmError(format!("no encoding for `{code}`")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_rom_code() {
        let src = [
            ("cmp r2, #$00", &[0x50, 0x00, 0x02][..]),
            ("br nz, $403C", &[0xDE, 0x17]),
            ("movw rr0, #$4060", &[0x78, 0x40, 0x60]),
            ("movw rr2, #$A000", &[0x7A, 0xA0, 0x00]),
            ("mov r6, (rr0)+", &[0x38, 0x70]),
            ("mov (rr2)+, r6", &[0x39, 0x72]),
            ("cmpw rr0, #$5FA0", &[0x68, 0x00, 0x5F, 0xA0]),
            ("br $403A", &[0xD8, 0xFE]),
            ("ret", &[0xF8]),
        ];
        let addrs = [0x4020, 0x4023, 0x4025, 0x4028, 0x402E, 0x4030, 0x4034, 0x403A, 0x403C];
        for ((text, bytes), addr) in src.iter().zip(addrs) {
            assert_eq!(assemble_instr(text, addr).as_deref(), Ok(*bytes), "{text}");
        }
    }

    #[test]
    fn gc_core_oracle_links() {
        let bytes = [0xFFu8, 0, 0, 0];
        let i = gc_core::cpu::decode(0x4020, |a| bytes[(a - 0x4020) as usize]);
        assert_eq!(gc_core::cpu::disasm(&i), "nop");
    }
}
