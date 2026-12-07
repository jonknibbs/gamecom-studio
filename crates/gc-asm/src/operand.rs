//! Operand syntax, the same as gc-core's disassembler prints:
//!
//! | Text | Operand |
//! |---|---|
//! | `r0`-`r15`, `rr0`-`rr14` | register file (`rrN`: even N) |
//! | `IE0`, `MMU2`, `SP`, ... | on-chip register (a zero-page address) |
//! | `$xx` (1-2 hex digits) | zero-page address |
//! | `$xxxx` (3-4 hex digits) | 16-bit address (also branch targets) |
//! | `#$xx`, `#12`, `#-1` | immediate, hex or decimal |
//! | `@r1`, `@rr2`, `@$xx`, `@$xxxx`, `@$xxxx(r1)` | indirect |
//! | `(r1)+`, `-(r1)`, `(rr2)+`, `-(rr2)` | post-increment, pre-decrement |
//! | `$xx(r1)`, `$xxxx(rr2)`, `-1(rr2)` | indexed (a word register's index may be negative) |
//! | `BF` | the bit flag (bit-move instructions) |
//! | `z`, `nz`, `c`, `ult`, ... | branch condition |
//!
//! Whether an address is zero-page or 16-bit is decided by its digit count when it is a
//! single hex literal, as the disassembler prints it (several instructions exist in both
//! forms), and otherwise by its value. With the assembler, every number can be an
//! expression ([`crate::expr`]).
//!
//! `rN` and `$0N` are the same register-file byte, but only `rN` may use the short forms
//! with a 3-bit register field: `cmp r2, r0` is `10 10`, `cmp $02, r0` is `40 00 02`.
//! Commercial code uses the long forms occasionally; this spelling reproduces them.

use crate::names;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    R(u8),
    RR(u8),
    Zp(u8),
    Abs(u16),
    Imm(i32),
    IndR(u8),
    IndRR(u8),
    IndZp(u8),
    IndAbs(u16),
    /// `@$xxxx(rN)`
    IndAbsIdx(u16, u8),
    PostInc(u8),
    PreDec(u8),
    PostIncW(u8),
    PreDecW(u8),
    /// `$d(rN)`
    Idx(u16, u8),
    /// `$dddd(rrN)`
    IdxW(u16, u8),
    BF,
    Cond(u8),
}

/// Condition names by their 4-bit code. Code 8 (always) has no name.
pub const COND: [&str; 16] = [
    "f", "lt", "le", "ule", "ov", "mi", "z", "c", "", "ge", "gt", "ugt", "nov", "pl", "nz", "nc",
];

/// Other names for conditions, after a compare: equal, not equal, and unsigned lower and
/// not lower (the carry's borrow). Tiger's ASM8521 sources use them.
pub const COND_ALIASES: [(&str, u8); 4] = [("eq", 6), ("ne", 14), ("ult", 7), ("uge", 15)];

/// A number an operand evaluated to. `hex_digits` is set when it was written as one hex
/// literal; it decides between zero page (1-2 digits) and 16-bit (3-4 digits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Num {
    pub value: i64,
    pub hex_digits: Option<usize>,
}

/// Evaluates the expression parts of an operand.
pub type Eval<'a> = dyn FnMut(&str) -> Result<Num, String> + 'a;

/// Literal-only evaluator: `$hex` or decimal, as the disassembler prints.
fn literal(s: &str) -> Result<Num, String> {
    let s = s.trim();
    let (digits, radix) = match s.strip_prefix('$') {
        Some(h) => (h, 16),
        None => (s, 10),
    };
    let value = i64::from_str_radix(digits, radix).map_err(|_| format!("bad number: {s:?}"))?;
    Ok(Num { value, hex_digits: (radix == 16).then_some(digits.len()) })
}

/// `rN` or `rrN`.
fn register(s: &str) -> Option<Op> {
    let l = s.trim().to_ascii_lowercase();
    if let Some(n) = l.strip_prefix("rr") {
        let n: u8 = n.parse().ok()?;
        return (n <= 14 && n.is_multiple_of(2)).then_some(Op::RR(n));
    }
    let n: u8 = l.strip_prefix('r')?.parse().ok()?;
    (n <= 15).then_some(Op::R(n))
}

fn word(n: Num, what: &str) -> Result<u16, String> {
    u16::try_from(n.value).map_err(|_| format!("{what} out of range: {}", n.value))
}

/// An address: zero page or 16-bit, from how it was written, else from its value.
fn address(n: Num) -> Result<Op, String> {
    let v = word(n, "address")?;
    Ok(match n.hex_digits {
        Some(d) if d <= 2 => Op::Zp(v as u8),
        Some(_) => Op::Abs(v),
        None if v <= 0xFF => Op::Zp(v as u8),
        None => Op::Abs(v),
    })
}

/// If `s` is `<prefix>(<register>)`, the prefix and the register.
fn indexed(s: &str) -> Option<(&str, Op)> {
    let body = s.strip_suffix(')')?;
    let open = body.rfind('(')?;
    let reg = register(&body[open + 1..])?;
    Some((&body[..open], reg))
}

/// Parse an operand whose numbers are literals.
pub fn parse(s: &str) -> Result<Op, String> {
    parse_with(s, &mut literal)
}

/// Parse an operand, evaluating its expression parts with `eval`.
pub fn parse_with(s: &str, eval: &mut Eval) -> Result<Op, String> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("BF") {
        return Ok(Op::BF);
    }
    if let Some(c) = COND.iter().position(|&c| !c.is_empty() && c.eq_ignore_ascii_case(s)) {
        return Ok(Op::Cond(c as u8));
    }
    if let Some(&(_, c)) = COND_ALIASES.iter().find(|(a, _)| a.eq_ignore_ascii_case(s)) {
        return Ok(Op::Cond(c));
    }
    if let Some(r) = register(s) {
        return Ok(r);
    }
    if let Some(a) = names::addr(s) {
        return Ok(Op::Zp(a));
    }
    if let Some(imm) = s.strip_prefix('#') {
        let v = eval(imm)?.value;
        if !(-0x8000..=0xFFFF).contains(&v) {
            return Err(format!("immediate out of range: {v}"));
        }
        return Ok(Op::Imm(v as i32));
    }
    if let Some(inner) = s.strip_prefix('@') {
        return match parse_with(inner, eval)? {
            Op::R(n) => Ok(Op::IndR(n)),
            Op::RR(n) => Ok(Op::IndRR(n)),
            Op::Zp(a) => Ok(Op::IndZp(a)),
            Op::Abs(a) => Ok(Op::IndAbs(a)),
            Op::Idx(d, n) => Ok(Op::IndAbsIdx(d, n)),
            _ => Err(format!("bad indirect operand: {s:?}")),
        };
    }
    if let Some(r) = s.strip_prefix("-(").and_then(|r| r.strip_suffix(')')).and_then(register) {
        return Ok(match r {
            Op::R(n) => Op::PreDec(n),
            Op::RR(n) => Op::PreDecW(n),
            _ => unreachable!(),
        });
    }
    if let Some(r) = s.strip_prefix('(').and_then(|r| r.strip_suffix(")+")).and_then(register) {
        return Ok(match r {
            Op::R(n) => Op::PostInc(n),
            Op::RR(n) => Op::PostIncW(n),
            _ => unreachable!(),
        });
    }
    if let Some((disp, r)) = indexed(s).filter(|(d, _)| !d.trim().is_empty()) {
        let n = eval(disp)?;
        // A word register's displacement is added mod 64K, so a negative one wraps.
        let d = match r {
            Op::RR(_) if (-0x8000..0).contains(&n.value) => n.value as u16,
            _ => word(n, "displacement")?,
        };
        return Ok(match r {
            Op::R(n) => Op::Idx(d, n),
            Op::RR(n) => Op::IdxW(d, n),
            _ => unreachable!(),
        });
    }
    address(eval(s)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_form() {
        for (s, op) in [
            ("r6", Op::R(6)),
            ("rr14", Op::RR(14)),
            ("MMU2", Op::Zp(0x26)),
            ("SP", Op::Zp(0x1C)),
            ("$C5", Op::Zp(0xC5)),
            ("$0108", Op::Abs(0x0108)),
            ("#$5FA0", Op::Imm(0x5FA0)),
            ("#-1", Op::Imm(-1)),
            ("#3", Op::Imm(3)),
            ("@r3", Op::IndR(3)),
            ("@rr2", Op::IndRR(2)),
            ("@$45", Op::IndZp(0x45)),
            ("@$012A", Op::IndAbs(0x012A)),
            ("@$4000(r3)", Op::IndAbsIdx(0x4000, 3)),
            ("(r1)+", Op::PostInc(1)),
            ("-(rr4)", Op::PreDecW(4)),
            ("$2C(r6)", Op::Idx(0x2C, 6)),
            ("$3DA4(rr6)", Op::IdxW(0x3DA4, 6)),
            ("-1(rr4)", Op::IdxW(0xFFFF, 4)),
            ("BF", Op::BF),
            ("nz", Op::Cond(14)),
            ("eq", Op::Cond(6)),
            ("NE", Op::Cond(14)),
            ("ult", Op::Cond(7)),
            ("uge", Op::Cond(15)),
        ] {
            assert_eq!(parse(s), Ok(op), "{s}");
        }
        assert!(parse("rr3").is_err());
        assert!(parse("r16").is_err());
    }
}
