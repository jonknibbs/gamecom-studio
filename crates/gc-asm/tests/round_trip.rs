//! gc-asm against gc-core's decoder and disassembler.
//!
//! 1. Encoding space: every opcode x second byte (with sample operand bytes) that the
//!    disassembler prints must reassemble to bytes that disassemble to the same text.
//!    Where the same text has several encodings, the assembler picks one (an alias).
//! 2. Real code: instructions reachable from the entry points of every commercial cart
//!    and the kernel must reassemble to *identical* bytes. This fixes which alias to pick.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use gc_asm::assemble_instr;
use gc_core::cpu::{Flow, Instr, decode, disasm};

fn decode_bytes(addr: u16, bytes: &[u8]) -> Instr {
    decode(addr, |a| bytes.get(a.wrapping_sub(addr) as usize).copied().unwrap_or(0))
}

#[test]
fn encoding_space_round_trips() {
    const ADDR: u16 = 0x4000;
    let samples = [0x00u8, 0x45, 0x80, 0xFF];
    let mut seen = HashSet::new();
    let mut exact = 0;
    let mut aliases: BTreeMap<u8, (usize, String)> = BTreeMap::new();
    let mut failures = Vec::new();
    for op in 0..=255u8 {
        for b1 in 0..=255u8 {
            for &b2 in &samples {
                for &b3 in &samples {
                    let i = decode_bytes(ADDR, &[op, b1, b2, b3]);
                    if !seen.insert(i.raw().to_vec()) {
                        continue;
                    }
                    let text = disasm(&i);
                    if text.contains('?') {
                        continue; // invalid modes the disassembler marks
                    }
                    match assemble_instr(&text, ADDR) {
                        Ok(bytes) if bytes == i.raw() => exact += 1,
                        Ok(bytes) => {
                            let again = disasm(&decode_bytes(ADDR, &bytes));
                            if again == text {
                                let e = aliases.entry(op).or_default();
                                e.0 += 1;
                                if e.1.is_empty() {
                                    e.1 = format!("{:02X?} -> {bytes:02X?}  {text}", i.raw());
                                }
                            } else {
                                failures.push(format!("{:02X?} `{text}` -> {bytes:02X?} `{again}`", i.raw()));
                            }
                        }
                        Err(e) => failures.push(format!("{:02X?} `{text}`: {e}", i.raw())),
                    }
                }
            }
        }
    }
    println!("encoding space: {} encodings, {exact} exact, {} aliased", seen.len(),
        aliases.values().map(|a| a.0).sum::<usize>());
    for (op, (n, example)) in &aliases {
        println!("  alias {op:02X}: {n:6}  e.g. {example}");
    }
    for f in failures.iter().take(40) {
        println!("FAIL {f}");
    }
    assert!(failures.is_empty(), "{} encodings did not round-trip", failures.len());
}

/// The commercial carts and the BIOS, which live in the emulator repo and are never copied here.
fn rom_dir() -> Option<PathBuf> {
    gc_core::bios::default_rom_dir().filter(|d| d.is_dir())
}

/// A cart image laid out as the emulator maps it: 2 MiB, smaller images mirrored,
/// 1.75 MiB images at 0x40000. Bank N (>= 0x20) is at N << 13.
fn normalise(file: &[u8]) -> Vec<u8> {
    const FULL: usize = 0x20_0000;
    if file.len() == 0x1C_0000 {
        let mut v = vec![0xFF; FULL];
        v[0x4_0000..].copy_from_slice(file);
        v
    } else {
        (0..FULL).map(|i| file[i % file.len()]).collect()
    }
}

/// Code reachable by following control flow from `roots`, inside `window` only (other
/// windows hold banks that can't be known statically). `read` gives the byte at a CPU address.
fn reachable(roots: &[u16], window: std::ops::Range<u16>, read: impl Fn(u16) -> u8) -> Vec<Instr> {
    let mut todo: Vec<u16> = roots.iter().copied().filter(|a| window.contains(a)).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    while let Some(pc) = todo.pop() {
        if !window.contains(&pc) || !seen.insert(pc) {
            continue;
        }
        let i = decode(pc, &read);
        if i.next_addr() > window.end || disasm(&i).contains('?') || disasm(&i).starts_with("db ") {
            continue; // ran into data
        }
        out.push(i);
        match i.flow() {
            Flow::Next | Flow::CallIndirect | Flow::Halt => todo.push(i.next_addr()),
            Flow::Jump(t) => todo.push(t),
            Flow::Branch(t) | Flow::Call(t) => {
                todo.push(t);
                todo.push(i.next_addr());
            }
            Flow::JumpIndirect | Flow::Return | Flow::ReturnInterrupt => {}
        }
    }
    out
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

struct Tally {
    total: usize,
    exact: usize,
    /// Identical only when registers are written as addresses.
    by_address: usize,
    /// opcode -> (count, example)
    differ: BTreeMap<u8, (usize, String)>,
}

impl Tally {
    fn new() -> Self {
        Tally { total: 0, exact: 0, by_address: 0, differ: BTreeMap::new() }
    }

    fn check(&mut self, i: &Instr, source: &str) {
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
}

#[test]
fn commercial_code_reassembles_identically() {
    let Some(dir) = rom_dir() else {
        eprintln!("skipped: no ROM dir");
        return;
    };
    let mut tally = Tally::new();

    // Kernel bank 2 is fixed at 2000-3FFF. Roots: cold boot, the main loop, and every
    // system-call table entry (133 big-endian words at 3DA4) that points into the window.
    if let Ok((_, kernel)) = gc_core::Bios::find_paths_in_dir(&dir) {
        let k = std::fs::read(kernel).unwrap();
        let read = |a: u16| k[0x4000 + (a as usize - 0x2000)];
        let mut roots = vec![0x2054, 0x2413];
        roots.extend((0..133).map(|n| u16::from_be_bytes([read(0x3DA4 + 2 * n), read(0x3DA5 + 2 * n)])));
        let code = reachable(&roots, 0x2000..0x4000, |a| k.get(0x4000 + (a as usize).wrapping_sub(0x2000)).copied().unwrap_or(0));
        println!("kernel: {} instructions", code.len());
        for i in &code {
            tally.check(i, "kernel");
        }
    }

    let mut carts: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).collect();
    carts.retain(|p| p.extension().is_some_and(|e| e == "tgc"));
    carts.sort();
    for path in carts {
        let file = std::fs::read(&path).unwrap();
        let Some(loc) = gc_pack::find_header(&file) else { continue };
        let h = loc.header;
        let image = normalise(&file);
        let base = ((h.entry_bank as usize) << 13) % image.len();
        let code = reachable(&[h.entry_addr], 0x4000..0x6000, |a| image[base + (a as usize - 0x4000)]);
        let name = path.file_stem().unwrap().to_string_lossy().chars().take(20).collect::<String>();
        println!("{name:20} {} instructions", code.len());
        for i in &code {
            tally.check(i, &name);
        }
    }

    println!(
        "real code: {} instructions, {} identical ({} with registers written as addresses)",
        tally.total, tally.exact, tally.by_address
    );
    for (op, (n, example)) in &tally.differ {
        println!("  differ {op:02X}: {n:6}  e.g. {example}");
    }
    assert_eq!(tally.exact, tally.total, "some real instructions reassemble differently");
}
