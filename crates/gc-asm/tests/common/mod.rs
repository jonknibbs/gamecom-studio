//! Helpers shared by the real-code tests.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use gc_asm::assemble_instr;
use gc_core::cpu::{Instr, disasm};

/// The commercial carts and the BIOS: the developer's own dumps (`GC_ROM_DIR`), never copied here.
pub fn rom_dir() -> Option<PathBuf> {
    gc_core::bios::default_rom_dir().filter(|d| d.is_dir())
}

/// The same instruction with every `rN` / `rrN` operand written as its register-file
/// address (`$0N`), which selects the address-byte forms (`40 00 02` rather than `10 10`
/// for `cmp r2, r0`). The disassembler prints both as `rN`.
fn registers_as_addresses(text: &str) -> String {
    let Some((m, ops)) = text.split_once(' ') else { return text.to_owned() };
    let ops: Vec<String> = ops
        .split(',')
        .map(|o| {
            let o = o.trim();
            let n = o.strip_prefix("rr").or_else(|| o.strip_prefix('r'));
            match n.and_then(|n| n.parse::<u8>().ok()) {
                Some(n) => format!("${n:02X}"),
                None => o.to_owned(),
            }
        })
        .collect();
    format!("{m} {}", ops.join(", "))
}

pub struct Tally {
    pub total: usize,
    pub exact: usize,
    /// Identical only when registers are written as addresses.
    by_address: usize,
    /// opcode -> (count, example)
    differ: BTreeMap<u8, (usize, String)>,
}

impl Tally {
    pub fn new() -> Self {
        Tally { total: 0, exact: 0, by_address: 0, differ: BTreeMap::new() }
    }

    pub fn check(&mut self, i: &Instr, source: &str) {
        self.total += 1;
        let text = disasm(i);
        match assemble_instr(&text, i.addr) {
            Ok(b) if b == i.raw() => self.exact += 1,
            _ if assemble_instr(&registers_as_addresses(&text), i.addr).as_deref() == Ok(i.raw()) => {
                self.exact += 1;
                self.by_address += 1;
                println!("  by address: {:02X?} `{}`  ({source} {:04X})", i.raw(), registers_as_addresses(&text), i.addr);
            }
            other => {
                let e = self.differ.entry(i.opcode()).or_default();
                e.0 += 1;
                if e.1.is_empty() {
                    e.1 = format!("{:02X?} `{text}` -> {other:02X?}  ({source} {:04X})", i.raw(), i.addr);
                }
            }
        }
    }

    /// Print the totals and every opcode that differs, then require all identical.
    pub fn report(&self, what: &str) {
        println!(
            "{what}: {} instructions, {} identical ({} with registers written as addresses)",
            self.total, self.exact, self.by_address
        );
        for (op, (n, example)) in &self.differ {
            println!("  differ {op:02X}: {n:6}  e.g. {example}");
        }
        assert_eq!(self.exact, self.total, "some real instructions reassemble differently");
    }
}

