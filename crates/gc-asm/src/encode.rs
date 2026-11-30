//! Instruction encoder: mnemonic + operands → bytes.
//!
//! Many operand combinations can be encoded more than one way (`mov r1, r2` has two
//! 2-byte encodings, `mov r1, $45` three). Within each mnemonic the forms are tried in
//! order and the first that fits wins; the order is the one the commercial carts use
//! (see `tests/round_trip.rs`).

// `first!` calls a closure in place so each candidate form can use `?`.
#![allow(clippy::redundant_closure_call)]

use crate::operand::Op::{self, *};

/// Word-register field index → `rrN`.
const B2W: [u8; 8] = [0, 8, 2, 10, 4, 12, 6, 14];
pub const UNARY: [&str; 16] = [
    "clr", "neg", "com", "rr", "rl", "rrc", "rlc", "srl", "inc", "dec", "sra", "sll", "da", "swap",
    "push", "pop",
];
pub const ALU: [&str; 8] = ["cmp", "add", "sub", "adc", "sbc", "and", "or", "xor"];

/// Byte operand addressed by an 8-bit address: `rN` or a zero-page address.
fn zp(o: &Op) -> Option<u8> {
    match *o {
        R(n) => Some(n),
        Zp(a) => Some(a),
        _ => None,
    }
}

/// Word operand addressed by an 8-bit address: `rrN`, `rN` (odd) or zero page.
fn wzp(o: &Op) -> Option<u8> {
    match *o {
        RR(n) => Some(n),
        _ => zp(o),
    }
}

/// `r0`-`r7`, as a 3-bit register field.
fn r3(o: &Op) -> Option<u8> {
    match *o {
        R(n) if n < 8 => Some(n),
        _ => None,
    }
}

/// `rrN` as a 3-bit word-register field.
fn rr3(o: &Op) -> Option<u8> {
    match *o {
        RR(n) => B2W.iter().position(|&w| w == n).map(|i| i as u8),
        _ => None,
    }
}

fn w3(n: u8) -> Option<u8> {
    rr3(&RR(n))
}

/// An 8-bit immediate; -128..=-1 are taken as their two's complement byte.
fn imm8(o: &Op) -> Option<u8> {
    match *o {
        Imm(v) if (-0x80..=0xFF).contains(&v) => Some(v as u8),
        _ => None,
    }
}

fn imm16(o: &Op) -> Option<u16> {
    match *o {
        Imm(v) => Some(v as u16),
        _ => None,
    }
}

fn bit(o: &Op) -> Option<u8> {
    match *o {
        Imm(v) if (0..8).contains(&v) => Some(v as u8),
        _ => None,
    }
}

fn target(o: &Op) -> Option<u16> {
    match *o {
        Abs(t) => Some(t),
        Zp(t) => Some(t as u16),
        _ => None,
    }
}

/// Relative displacement for an instruction of `len` bytes at `addr`.
fn rel(t: u16, addr: u16, len: u16) -> Option<u8> {
    let d = t.wrapping_sub(addr.wrapping_add(len)) as i16;
    i8::try_from(d).ok().map(|d| d as u8)
}

/// Byte-pointer operand (`ARG_rmb`): mode|pointer bits and an optional displacement.
/// Mode `80` with pointer 0 is direct zero page; `direct` allows that form.
fn ea_byte(o: &Op, direct: bool) -> Option<(u8, Option<u8>)> {
    match *o {
        IndR(p) if p < 8 => Some((p, None)),
        PostInc(p) if p < 8 => Some((0x40 | p, None)),
        Idx(d, p) if (1..8).contains(&p) && d <= 0xFF => Some((0x80 | p, Some(d as u8))),
        PreDec(p) if p < 8 => Some((0xC0 | p, None)),
        _ if direct => zp(o).map(|a| (0x80, Some(a))),
        _ => None,
    }
}

/// Word-pointer operand (`ARG_rmw`): mode|pointer bits and an optional 16-bit displacement.
fn ea_word(o: &Op) -> Option<(u8, Option<u16>)> {
    match *o {
        IndRR(p) => Some((w3(p)?, None)),
        PostIncW(p) => Some((0x40 | w3(p)?, None)),
        IdxW(d, p) if p != 0 => Some((0x80 | w3(p)?, Some(d))),
        Abs(a) => Some((0x80, Some(a))),
        PreDecW(p) => Some((0xC0 | w3(p)?, None)),
        _ => None,
    }
}

fn with_byte(op: u8, reg: u8, (m, d): (u8, Option<u8>)) -> Vec<u8> {
    let mut v = vec![op, m | reg << 3];
    v.extend(d);
    v
}

fn with_word(op: u8, reg: u8, (m, d): (u8, Option<u16>)) -> Vec<u8> {
    let mut v = vec![op, m | reg << 3];
    if let Some(d) = d {
        v.extend(d.to_be_bytes());
    }
    v
}

/// `cmp`/`mov` with a byte pointer and an immediate (`5A`/`5B`).
fn ptr_imm(op: u8, dst: &Op, src: &Op) -> Option<Vec<u8>> {
    let v = imm8(src)?;
    Some(match *dst {
        IndR(p) if p < 8 => vec![op, p, v],
        PostInc(p) if p < 8 => vec![op, 0x40 | p, v],
        Idx(d, p) if p < 8 && d <= 0xFF => vec![op, 0x80 | p, d as u8, v],
        PreDec(p) if p < 8 => vec![op, 0xC0 | p, v],
        _ => return None,
    })
}

/// Bit address for `1C`/`1D`/`2A`/`2B`: `$FFdd`, or `$dd(rN)` with N != 0.
fn bit_addr(o: &Op, b: u8) -> Option<[u8; 2]> {
    match *o {
        Abs(a) if a >> 8 == 0xFF => Some([b, a as u8]),
        Idx(d, n) if (1..8).contains(&n) && d <= 0xFF => Some([n << 3 | b, d as u8]),
        _ => None,
    }
}

macro_rules! first {
    ($($e:expr),+ $(,)?) => {{
        $( if let Some(v) = (|| -> Option<Vec<u8>> { $e })() { return Some(v); } )+
        None
    }};
}

/// Encode one instruction at `addr`. `None` if no form takes these operands.
pub fn encode(mnemonic: &str, ops: &[Op], addr: u16) -> Option<Vec<u8>> {
    let m = mnemonic.to_ascii_lowercase();
    let m = m.as_str();
    if let Some(k) = UNARY.iter().position(|&u| u == m) {
        return unary(k as u8, ops);
    }
    if let Some(k) = ALU.iter().position(|&u| u == m) {
        return alu(k as u8, ops);
    }
    if let Some(k) = m.strip_suffix('w').and_then(|b| ALU.iter().position(|&u| u == b)) {
        return aluw(k as u8, ops);
    }
    let implied = match m {
        "stop" => Some(0xF0),
        "halt" => Some(0xF1),
        "ret" => Some(0xF8),
        "iret" => Some(0xF9),
        "clrc" => Some(0xFA),
        "comc" => Some(0xFB),
        "setc" => Some(0xFC),
        "ei" => Some(0xFD),
        "di" => Some(0xFE),
        "nop" => Some(0xFF),
        _ => None,
    };
    if let Some(op) = implied {
        return ops.is_empty().then(|| vec![op]);
    }
    match (m, ops) {
        ("mov", [a, b]) => mov(a, b),
        ("movw", [a, b]) => movw(a, b),
        ("incw" | "decw" | "pushw" | "popw" | "exts", [a]) => {
            let op = match m {
                "incw" => 0x18,
                "decw" => 0x19,
                "pushw" => 0x1E,
                "popw" => 0x1F,
                _ => 0x2C,
            };
            Some(vec![op, wzp(a)?])
        }
        ("bclr" | "bset", [a, b]) => {
            let set = (m == "bset") as u8;
            let b = bit(b)?;
            first![
                Some(vec![0xA0 + 8 * set + b, zp(a)?]),
                Some([&[0x1C + set][..], &bit_addr(a, b)?].concat()),
            ]
        }
        ("bbc" | "bbs", [a, b, t]) => {
            let set = (m == "bbs") as u8;
            let (b, t) = (bit(b)?, target(t)?);
            first![
                Some(vec![0x80 + 8 * set + b, zp(a)?, rel(t, addr, 3)?]),
                Some([&[0x2A + set][..], &bit_addr(a, b)?, &[rel(t, addr, 4)?]].concat()),
            ]
        }
        ("btst", [a, b]) => Some(vec![0x2F, zp(a)?, imm8(b)?]),
        ("jmp" | "call", [a]) => {
            let call = (m == "call") as u8;
            first![
                {
                    let t = target(a)?;
                    let [hi, lo] = t.to_be_bytes();
                    Some(vec![if call == 1 { 0x49 } else { 0x98 }, hi, lo])
                },
                Some(vec![0x3E + call, rr3(a)?]),
                match *a {
                    IndAbs(t) => Some([&[0x3E + call, 0x40][..], &t.to_be_bytes()].concat()),
                    IndAbsIdx(t, n) if (1..8).contains(&n) => {
                        Some([&[0x3E + call, 0x40 | n << 3][..], &t.to_be_bytes()].concat())
                    }
                    _ => None,
                },
            ]
        }
        ("jmp", [Cond(c), t]) => {
            let [hi, lo] = target(t)?.to_be_bytes();
            Some(vec![0x90 + c, hi, lo])
        }
        ("br", [t]) => Some(vec![0xD8, rel(target(t)?, addr, 2)?]),
        ("br", [Cond(c), t]) => Some(vec![0xD0 + c, rel(target(t)?, addr, 2)?]),
        ("dbnz", [r, t]) => Some(vec![0x70 + r3(r)?, rel(target(t)?, addr, 2)?]),
        ("cals", [t]) => {
            let t = target(t)?;
            (t >> 12 == 1).then(|| vec![0xE0 | (t >> 8 & 0xF) as u8, t as u8])
        }
        ("mult" | "div", [a, b]) => {
            let base = if m == "mult" { 0x4C } else { 0x5C };
            let dst = wzp(a)?;
            // mult's source is a byte register, div's a word register.
            let src = if m == "mult" { zp(b) } else { wzp(b) };
            first![
                Some(vec![base + 1, imm8(b)?, dst]),
                Some(vec![base, src?, dst]),
            ]
        }
        ("movm", [a, b, c]) => {
            let (a, b) = (zp(a)?, imm8(b)?);
            first![
                Some(vec![0x5F, a, b, imm8(c)?]),
                Some(vec![0x5E, a, b, zp(c)?]),
            ]
        }
        ("bmov", [BF, a, b]) => Some(vec![0x4E, bit(b)?, zp(a)?]),
        ("bmov", [a, b, BF]) => Some(vec![0x4E, 0x40 | bit(b)?, zp(a)?]),
        ("bcmp" | "band" | "bor" | "bxor", [BF, a, b]) => {
            let k = ["bcmp", "band", "bor", "bxor"].iter().position(|&n| n == m)? as u8;
            Some(vec![0x4F, k << 6 | bit(b)?, zp(a)?])
        }
        ("db", [v]) => match *v {
            Zp(b) => Some(vec![b]),
            Imm(_) => Some(vec![imm8(v)?]),
            _ => None,
        },
        _ => None,
    }
}

fn unary(k: u8, ops: &[Op]) -> Option<Vec<u8>> {
    let [a] = ops else { return None };
    let (ind, sub) = if k < 8 { (0x1A, k) } else { (0x1B, k - 8) };
    first![
        Some(vec![k, zp(a)?]),
        match *a {
            IndR(n) if n < 8 => Some(vec![ind, n << 3 | sub]),
            // Mode bits set: the whole byte is the pointer register (only clr / inc).
            IndZp(p) if p >= 0x40 && sub == 0 => Some(vec![ind, p]),
            _ => None,
        },
    ]
}

fn alu(k: u8, ops: &[Op]) -> Option<Vec<u8>> {
    let [a, b] = ops else { return None };
    first![
        Some(vec![0x10 + k, r3(a)? << 3 | r3(b)?]),
        Some(vec![0x50 + k, imm8(b)?, zp(a)?]),
        Some(with_byte(0x20 + k, r3(a)?, ea_byte(b, false)?)),
        Some(with_word(0x30 + k, r3(a)?, ea_word(b)?)),
        if k == 0 { ptr_imm(0x5A, a, b) } else { None },
        Some(vec![0x40 + k, zp(b)?, zp(a)?]),
        Some(with_byte(0x20 + k, r3(a)?, ea_byte(b, true)?)),
    ]
}

fn aluw(k: u8, ops: &[Op]) -> Option<Vec<u8>> {
    let [a, b] = ops else { return None };
    let dst = wzp(a)?;
    first![
        {
            let [hi, lo] = imm16(b)?.to_be_bytes();
            Some(vec![0x68 + k, dst, hi, lo])
        },
        Some(vec![0x60 + k, wzp(b)?, dst]),
    ]
}

fn mov(a: &Op, b: &Op) -> Option<Vec<u8>> {
    first![
        Some(vec![0xC0 + r3(a)?, imm8(b)?]),
        {
            let r = zp(a).filter(|r| (0x10..0x18).contains(r))?;
            Some(vec![0xC8 + (r - 0x10), imm8(b)?])
        },
        {
            zp(a).filter(|&r| r == 0x1E)?;
            Some(vec![0x2E, imm8(b)?])
        },
        Some(vec![0x58, imm8(b)?, zp(a)?]),
        ptr_imm(0x5B, a, b),
        Some(vec![0xB0 + r3(a)?, zp(b)?]),
        Some(vec![0xB8 + r3(b)?, zp(a)?]),
        Some(with_byte(0x28, r3(a)?, ea_byte(b, false)?)),
        Some(with_byte(0x29, r3(b)?, ea_byte(a, false)?)),
        Some(with_word(0x38, r3(a)?, ea_word(b)?)),
        Some(with_word(0x39, r3(b)?, ea_word(a)?)),
        Some(vec![0x48, zp(b)?, zp(a)?]),
    ]
}

fn movw(a: &Op, b: &Op) -> Option<Vec<u8>> {
    first![
        {
            let [hi, lo] = imm16(b)?.to_be_bytes();
            Some(vec![0x78 + rr3(a)?, hi, lo])
        },
        {
            let [hi, lo] = imm16(b)?.to_be_bytes();
            Some(vec![0x4B, wzp(a)?, hi, lo])
        },
        Some(vec![0x3C, rr3(a)? << 3 | rr3(b)?]),
        Some(with_word(0x3A, rr3(a)?, ea_word(b)?)),
        Some(with_word(0x3B, rr3(b)?, ea_word(a)?)),
        Some(vec![0x4A, wzp(b)?, wzp(a)?]),
    ]
}
