//! The assembler: source text to a cart image.
//!
//! ```text
//!         .title "HELLO"          ; cart header: name (9 chars max),
//!         .program_id 0           ;   save id (0 = no save),
//!         .chip 256K              ;   image size (256K, 512K, 1M, 2M; default: smallest fit)
//!         .entry start            ;   entry label (default 20:4020)
//! SCREEN = $A000                  ; constant (register names work too: `#DMX1` is `#$35`)
//!         .bank $20               ; cart bank (default $20, the header's bank)
//!         .org $4020              ; CPU address (default $4020, just after the header)
//! start:  movw rr0, #SCREEN       ; global label
//! .loop:  br .loop                ; local label: scoped to the last global label
//!         .db 1, "text", 'c'      ; bytes   .dw $1234 ; big-endian words
//!         .ds 16[, fill]          ; reserve (emits bytes only with a fill)
//!         .align 256[, fill]      ; pad to a multiple
//!         .include "file.s"       ; source     .incbin "file.bin" ; raw bytes
//! ```
//!
//! Code runs on from one 8 KiB window into the next, and its bank with it, so bank
//! `$20` at `$4000` followed by bank `$21` at `$6000` is one continuous block. Bytes may
//! only be emitted in the cart windows (`2000-9FFF`); labels elsewhere (RAM) just name
//! addresses. Sizes depend on symbol values (zero page or 16-bit), so lenient passes run
//! until the labels settle, then a strict pass reports errors.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::expr::{self, Context, EvalError, Expr};
use crate::operand::{self, Num};
use crate::{AsmError, encode, names};

/// The cart header occupies the first bytes of bank `$20`.
pub const HEADER_LEN: usize = 0x20;
pub const FIRST_CART_BANK: u8 = 0x20;
const BANK_SIZE: usize = 0x2000;
const MAX_PASSES: usize = 16;
const MAX_INCLUDE_DEPTH: usize = 16;

/// Reads `.include` and `.incbin` files by the name written in the source.
pub type Loader<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// Cart header settings from the source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CartInfo {
    pub title: Option<String>,
    pub program_id: Option<u16>,
    /// Image size in bytes.
    pub chip: Option<usize>,
    /// Entry bank and CPU address.
    pub entry: Option<(u8, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub value: i64,
    /// Cart bank, for labels in a cart window.
    pub bank: Option<u8>,
    /// A label rather than a `=` constant.
    pub label: bool,
}

#[derive(Debug, Clone)]
pub struct Output {
    /// Header-relative image: index 0 is the header's first byte (bank `$20`, `$4000`).
    /// Header bytes are left zero; unused bytes are zero too (see `used`).
    pub image: Vec<u8>,
    pub used: Vec<bool>,
    pub symbols: Vec<(String, Symbol)>,
    pub cart: CartInfo,
}

#[derive(Debug, Clone)]
struct Line {
    file: String,
    num: usize,
    stmts: Vec<Stmt>,
}

#[derive(Debug, Clone)]
enum Stmt {
    Label(String),
    Equ(String, String),
    Dir(String, Vec<String>),
    Incbin(Vec<u8>),
    Instr(String, Vec<String>),
}

/// Strip a `;` comment, ignoring `;` inside quotes.
fn strip_comment(s: &str) -> &str {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, ';') => return &s[..i],
            _ => {}
        }
    }
    s
}

/// Split on commas outside quotes and parentheses.
fn split_args(s: &str) -> Vec<String> {
    let s = s.trim();
    if s.is_empty() {
        return Vec::new();
    }
    let (mut out, mut cur, mut depth, mut quote) = (Vec::new(), String::new(), 0i32, None);
    for c in s.chars() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(cur.trim().to_owned());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur.trim().to_owned());
    out
}

/// A leading identifier and the rest.
fn ident(s: &str) -> Option<(&str, &str)> {
    if !s.starts_with(expr::is_ident_start) {
        return None;
    }
    let end = s.find(|c| !expr::is_ident(c)).unwrap_or(s.len());
    Some((&s[..end], &s[end..]))
}

fn parse_line(text: &str) -> Vec<Stmt> {
    let mut rest = strip_comment(text).trim();
    let mut out = Vec::new();
    if let Some((name, after)) = ident(rest)
        && let Some(after) = after.strip_prefix(':')
    {
        out.push(Stmt::Label(name.to_owned()));
        rest = after.trim();
    }
    if rest.is_empty() {
        return out;
    }
    if let Some((name, after)) = ident(rest)
        && let Some(value) = after.trim_start().strip_prefix('=')
    {
        out.push(Stmt::Equ(name.to_owned(), value.trim().to_owned()));
        return out;
    }
    let (word, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    match word.strip_prefix('.') {
        Some(d) => out.push(Stmt::Dir(d.to_ascii_lowercase(), split_args(args))),
        None => out.push(Stmt::Instr(word.to_owned(), split_args(args))),
    }
    out
}

/// A `"..."` string with `\" \\ \n \0` escapes.
fn string(s: &str) -> Option<Result<Vec<u8>, String>> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = Vec::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        let c = if c == '\\' {
            match chars.next() {
                Some('n') => '\n',
                Some('0') => '\0',
                Some(c @ ('"' | '\\')) => c,
                other => return Some(Err(format!("bad escape `\\{}`", other.unwrap_or(' ')))),
            }
        } else {
            c
        };
        if !c.is_ascii() {
            return Some(Err(format!("non-ASCII character {c:?} in string")));
        }
        out.push(c as u8);
    }
    Some(Ok(out))
}

fn reserved(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    operand::parse(&l).is_ok_and(|op| {
        matches!(op, operand::Op::R(_) | operand::Op::RR(_) | operand::Op::BF | operand::Op::Cond(_))
    }) || names::addr(name).is_some()
}

/// Load the source and its includes into parsed lines.
fn load(
    file: &str,
    text: &str,
    loader: &Loader,
    depth: usize,
    lines: &mut Vec<Line>,
    errors: &mut Vec<AsmError>,
) {
    for (i, raw) in text.lines().enumerate() {
        let num = i + 1;
        let err = |m: String| AsmError(format!("{file}:{num}: {m}"));
        let mut stmts = Vec::new();
        for st in parse_line(raw) {
            match st {
                Stmt::Dir(d, args) if d == "include" || d == "incbin" => {
                    let name = match args.as_slice() {
                        [a] => string(a).and_then(Result::ok),
                        _ => None,
                    };
                    let Some(name) = name.map(|n| String::from_utf8_lossy(&n).into_owned()) else {
                        errors.push(err(format!(".{d} takes one quoted file name")));
                        continue;
                    };
                    let data = match loader(&name) {
                        Ok(d) => d,
                        Err(e) => {
                            errors.push(err(format!("{name}: {e}")));
                            continue;
                        }
                    };
                    if d == "incbin" {
                        stmts.push(Stmt::Incbin(data));
                    } else if depth >= MAX_INCLUDE_DEPTH {
                        errors.push(err("includes nested too deeply".into()));
                    } else {
                        // Flush this line's earlier statements before the included lines.
                        lines.push(Line { file: file.to_owned(), num, stmts: std::mem::take(&mut stmts) });
                        let text = String::from_utf8_lossy(&data).into_owned();
                        load(&name, &text, loader, depth + 1, lines, errors);
                    }
                }
                st => stmts.push(st),
            }
        }
        lines.push(Line { file: file.to_owned(), num, stmts });
    }
}

struct Pass<'a> {
    strict: bool,
    prev: &'a HashMap<String, Symbol>,
    syms: HashMap<String, Symbol>,
    scope: String,
    bank: u8,
    pc: u32,
    /// `pc` at the start of the current statement.
    stmt_pc: u32,
    image: Vec<u8>,
    used: Vec<bool>,
    cart: CartInfo,
    errors: RefCell<Vec<AsmError>>,
    location: String,
    unresolved: Cell<bool>,
}

impl Context for Pass<'_> {
    /// Symbols, then on-chip register names (`#DMX1` is `#$35`).
    fn symbol(&self, name: &str) -> Option<i64> {
        self.lookup(name).map(|s| s.value).or_else(|| names::addr(name).map(i64::from))
    }
    fn bank(&self, name: &str) -> Option<u8> {
        self.lookup(name).and_then(|s| s.bank)
    }
    fn pc(&self) -> i64 {
        self.stmt_pc as i64
    }
}

impl<'a> Pass<'a> {
    fn new(strict: bool, prev: &'a HashMap<String, Symbol>) -> Self {
        Pass {
            strict,
            prev,
            syms: HashMap::new(),
            scope: String::new(),
            bank: FIRST_CART_BANK,
            pc: 0x4020,
            stmt_pc: 0x4020,
            image: Vec::new(),
            used: Vec::new(),
            cart: CartInfo::default(),
            errors: RefCell::new(Vec::new()),
            location: String::new(),
            unresolved: Cell::new(false),
        }
    }

    fn full_name(&self, name: &str) -> String {
        if name.starts_with('.') { format!("{}{name}", self.scope) } else { name.to_owned() }
    }

    fn lookup(&self, name: &str) -> Option<&Symbol> {
        let n = self.full_name(name);
        self.syms.get(&n).or_else(|| self.prev.get(&n))
    }

    fn error(&self, msg: impl Into<String>) {
        if self.strict {
            self.errors.borrow_mut().push(AsmError(format!("{}: {}", self.location, msg.into())));
        }
    }

    fn in_window(&self) -> bool {
        (0x2000..0xA000).contains(&self.pc)
    }

    /// Header-relative file offset of `pc`.
    fn offset(&self) -> usize {
        (self.bank - FIRST_CART_BANK) as usize * BANK_SIZE + (self.pc as usize & (BANK_SIZE - 1))
    }

    fn step(&mut self) {
        self.pc += 1;
        if (0x2000..0xA000).contains(&self.pc) && (self.pc as usize).is_multiple_of(BANK_SIZE) {
            match self.bank.checked_add(1) {
                Some(b) => self.bank = b,
                None => self.error("ran past cart bank $FF"),
            }
        }
    }

    fn emit(&mut self, bytes: &[u8]) {
        let mut reported = false;
        for &b in bytes {
            let problem = if !self.in_window() {
                Some(format!("${:04X} is outside the cart windows (2000-9FFF)", self.pc))
            } else if self.offset() < HEADER_LEN {
                Some("overlaps the cart header (bank $20, 4000-401F)".to_owned())
            } else if self.used.get(self.offset()).copied().unwrap_or(false) {
                Some(format!("overlaps earlier output at {:02X}:{:04X}", self.bank, self.pc))
            } else {
                None
            };
            match problem {
                Some(p) if !reported => {
                    self.error(p);
                    reported = true;
                }
                Some(_) => {}
                None => {
                    let o = self.offset();
                    if self.image.len() <= o {
                        self.image.resize(o + 1, 0);
                        self.used.resize(o + 1, false);
                    }
                    self.image[o] = b;
                    self.used[o] = true;
                }
            }
            self.step();
        }
    }

    /// Evaluate an expression; in lenient passes an undefined symbol gives `placeholder`.
    fn value(&self, text: &str, placeholder: Option<i64>) -> Option<Num> {
        let e: Expr = match expr::parse(text) {
            Ok(e) => e,
            Err(m) => {
                self.error(m);
                return None;
            }
        };
        match e.eval(self) {
            Ok(v) => Some(Num { value: v, hex_digits: e.hex_digits() }),
            Err(EvalError::Unresolved(s)) => {
                self.unresolved.set(true);
                if self.strict {
                    self.error(format!("undefined symbol `{s}`"));
                    None
                } else {
                    placeholder.map(|v| Num { value: v, hex_digits: Some(4) })
                }
            }
            Err(EvalError::Other(m)) => {
                self.error(m);
                None
            }
        }
    }

    fn int(&self, text: &str, range: std::ops::RangeInclusive<i64>, what: &str) -> Option<i64> {
        let v = self.value(text, None)?.value;
        if range.contains(&v) {
            Some(v)
        } else {
            self.error(format!("{what} out of range: {v}"));
            None
        }
    }

    fn define(&mut self, name: &str, value: i64, label: bool) {
        if reserved(name) {
            self.error(format!("`{name}` is a register or condition name"));
            return;
        }
        if !name.starts_with('.') && label {
            self.scope = name.to_owned();
        }
        let full = self.full_name(name);
        let bank = (label && self.in_window()).then_some(self.bank);
        if self.syms.contains_key(&full) {
            self.error(format!("`{full}` defined twice"));
            return;
        }
        self.syms.insert(full, Symbol { value, bank, label });
    }

    fn stmt(&mut self, st: &Stmt) {
        self.stmt_pc = self.pc;
        match st {
            Stmt::Label(n) => self.define(n, self.pc as i64, true),
            Stmt::Equ(n, e) => {
                if let Some(v) = self.value(e, None) {
                    self.define(n, v.value, false);
                }
            }
            Stmt::Incbin(data) => self.emit(data),
            Stmt::Instr(m, args) => self.instr(m, args),
            Stmt::Dir(d, args) => self.directive(d, args),
        }
    }

    fn instr(&mut self, mnemonic: &str, args: &[String]) {
        let placeholder = self.pc as i64;
        let mut ops = Vec::new();
        for a in args {
            let mut eval = |s: &str| self.value(s, Some(placeholder)).ok_or_else(String::new);
            match operand::parse_with(a, &mut eval) {
                Ok(op) => ops.push(op),
                Err(m) => {
                    if !m.is_empty() {
                        self.error(m);
                    }
                    return;
                }
            }
        }
        match encode::encode(mnemonic, &ops, self.pc as u16) {
            Some(bytes) => self.emit(&bytes),
            None if self.branch_out_of_range(mnemonic, &ops) => self.error(format!(
                "branch target out of range (-128..127 bytes): `{mnemonic} {}`; use jmp",
                args.join(", ")
            )),
            None => self.error(format!("no encoding for `{mnemonic} {}`", args.join(", "))),
        }
    }

    /// Whether a relative branch only fails because its target is too far away.
    fn branch_out_of_range(&self, mnemonic: &str, ops: &[operand::Op]) -> bool {
        let relative = ["br", "dbnz", "bbc", "bbs"].iter().any(|m| m.eq_ignore_ascii_case(mnemonic));
        let mut near = ops.to_vec();
        match near.last_mut() {
            Some(target) if relative => *target = operand::Op::Abs(self.pc as u16),
            _ => return false,
        }
        encode::encode(mnemonic, &near, self.pc as u16).is_some()
    }

    fn directive(&mut self, d: &str, args: &[String]) {
        let n = args.len();
        let arity = |ok: bool, usage: &str| {
            if !ok {
                self.error(format!("usage: .{d} {usage}"));
            }
            ok
        };
        match d {
            "org" if arity(n == 1, "ADDRESS") => {
                if let Some(v) = self.int(&args[0], 0..=0xFFFF, "address") {
                    self.pc = v as u32;
                }
            }
            "bank" if arity(n == 1, "BANK") => {
                if let Some(v) = self.int(&args[0], FIRST_CART_BANK as i64..=0xFF, "cart bank") {
                    self.bank = v as u8;
                }
            }
            "db" if arity(n >= 1, "VALUE, \"text\", ...") => {
                for a in args {
                    let bytes = match string(a) {
                        Some(Ok(b)) => b,
                        Some(Err(m)) => {
                            self.error(m);
                            continue;
                        }
                        None => match self.value(a, Some(0)) {
                            Some(v) if (-0x80..=0xFF).contains(&v.value) => vec![v.value as u8],
                            Some(v) => {
                                self.error(format!("byte out of range: {}", v.value));
                                vec![0]
                            }
                            None => vec![0],
                        },
                    };
                    self.emit(&bytes);
                }
            }
            "dw" if arity(n >= 1, "VALUE, ...") => {
                for a in args {
                    let v = match self.value(a, Some(0)) {
                        Some(v) if (-0x8000..=0xFFFF).contains(&v.value) => v.value as u16,
                        Some(v) => {
                            self.error(format!("word out of range: {}", v.value));
                            0
                        }
                        None => 0,
                    };
                    self.emit(&v.to_be_bytes());
                }
            }
            "ds" if arity(n == 1 || n == 2, "COUNT[, FILL]") => {
                let Some(count) = self.int(&args[0], 0..=0x20_0000, "count") else { return };
                self.fill(count as usize, args.get(1));
            }
            "align" if arity(n == 1 || n == 2, "N[, FILL]") => {
                let Some(a) = self.int(&args[0], 1..=0x1_0000, "alignment") else { return };
                let pad = (a - self.pc as i64 % a) % a;
                self.fill(pad as usize, args.get(1));
            }
            "title" if arity(n == 1, "\"NAME\"") => match string(&args[0]) {
                Some(Ok(t)) if t.len() <= 9 => {
                    self.cart.title = Some(String::from_utf8(t).unwrap());
                }
                Some(Ok(_)) => self.error("the title is at most 9 characters"),
                _ => self.error("usage: .title \"NAME\""),
            },
            "program_id" if arity(n == 1, "ID") => {
                if let Some(v) = self.int(&args[0], 0..=0xFFFF, "program id") {
                    self.cart.program_id = Some(v as u16);
                }
            }
            "chip" if arity(n == 1, "256K|512K|1M|2M") => {
                let size = match args[0].to_ascii_uppercase().as_str() {
                    "256K" => 0x4_0000,
                    "512K" => 0x8_0000,
                    "1M" => 0x10_0000,
                    "2M" => 0x20_0000,
                    _ => return self.error("usage: .chip 256K|512K|1M|2M"),
                };
                self.cart.chip = Some(size);
            }
            "entry" if arity(n == 1, "LABEL") => {
                let Some(v) = self.int(&args[0], 0..=0xFFFF, "entry address") else { return };
                match self.lookup(args[0].trim()).and_then(|s| s.bank) {
                    Some(b) => self.cart.entry = Some((b, v as u16)),
                    None if self.strict => self.error(".entry takes a label in a cart window"),
                    None => {}
                }
            }
            "org" | "bank" | "db" | "dw" | "ds" | "align" | "title" | "program_id" | "chip"
            | "entry" => {} // wrong arity, already reported
            _ => self.error(format!("unknown directive `.{d}`")),
        }
    }

    fn fill(&mut self, count: usize, fill: Option<&String>) {
        match fill {
            Some(f) => {
                let Some(b) = self.int(f, -0x80..=0xFF, "fill byte") else { return };
                self.emit(&vec![b as u8; count]);
            }
            None => (0..count).for_each(|_| self.step()),
        }
    }
}

fn run<'a>(lines: &[Line], strict: bool, prev: &'a HashMap<String, Symbol>) -> Pass<'a> {
    let mut p = Pass::new(strict, prev);
    for line in lines {
        p.location = format!("{}:{}", line.file, line.num);
        for st in &line.stmts {
            p.stmt(st);
        }
    }
    p
}

/// Assemble `source` (named `file` in messages). `loader` reads `.include` / `.incbin` files.
pub fn assemble(file: &str, source: &str, loader: &Loader) -> Result<Output, Vec<AsmError>> {
    let mut lines = Vec::new();
    let mut errors = Vec::new();
    load(file, source, loader, 0, &mut lines, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut prev = HashMap::new();
    for _ in 0..MAX_PASSES {
        let p = run(&lines, false, &prev);
        let settled = p.syms == prev;
        prev = p.syms;
        if settled {
            break;
        }
    }
    let p = run(&lines, true, &prev);
    let mut errors = p.errors.into_inner();
    if errors.is_empty() && p.syms != prev {
        errors.push(AsmError(format!("{file}: symbol values did not settle after {MAX_PASSES} passes")));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut symbols: Vec<_> = p.syms.into_iter().collect();
    symbols.sort_by(|a, b| (a.1.bank, a.1.value, &a.0).cmp(&(b.1.bank, b.1.value, &b.0)));
    Ok(Output { image: p.image, used: p.used, symbols, cart: p.cart })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_files(name: &str) -> Result<Vec<u8>, String> {
        Err(format!("no file {name}"))
    }

    fn asm(src: &str) -> Result<Output, Vec<AsmError>> {
        assemble("t.s", src, &no_files)
    }

    fn bytes_at(out: &Output, cpu: u16, len: usize) -> &[u8] {
        let o = cpu as usize - 0x4000;
        &out.image[o..o + len]
    }

    fn sym(out: &Output, name: &str) -> Symbol {
        out.symbols.iter().find(|(n, _)| n == name).unwrap().1.clone()
    }

    #[test]
    fn labels_forward_refs_and_locals() {
        let out = asm(
            "start:  br .end\n\
             .loop:  dbnz r0, .loop\n\
             .end:   jmp start\n\
             next:   br .loop\n\
             .loop:  ret\n",
        )
        .unwrap();
        assert_eq!(bytes_at(&out, 0x4020, 9), [0xD8, 0x02, 0x70, 0xFE, 0x98, 0x40, 0x20, 0xD8, 0x00]);
        assert_eq!(sym(&out, "start.loop").value, 0x4022);
        assert_eq!(sym(&out, "next.loop").value, 0x4029);
        assert_eq!(sym(&out, "start").bank, Some(0x20));
    }

    #[test]
    fn size_depends_on_values_defined_later() {
        // `counter` is zero page, known only after its use: mov r0, $90 is B0 90 (2 bytes).
        let out = asm("mov r0, counter\nafter: ret\ncounter = $90\n").unwrap();
        assert_eq!(bytes_at(&out, 0x4020, 3), [0xB0, 0x90, 0xF8]);
        assert_eq!(sym(&out, "after").value, 0x4022);
        // A 16-bit address takes the long form.
        let out = asm("mov r0, var\nvar = $E000\n").unwrap();
        assert_eq!(bytes_at(&out, 0x4020, 4), [0x38, 0x80, 0xE0, 0x00]);
    }

    #[test]
    fn register_names_are_values() {
        let out = asm("mov r4, #DMX1
mov r5, #LCDC + 1
").unwrap();
        assert_eq!(bytes_at(&out, 0x4020, 4), [0xC4, 0x35, 0xC5, 0x31]);
    }

    #[test]
    fn data_directives() {
        let out = asm(".db 1, \"AB\", 'c', -1\n.dw $1234, lo(x)\n.align 4, $EE\nx: .ds 2, 7\n").unwrap();
        assert_eq!(&out.image[0x20..0x2E], &[1, b'A', b'B', b'c', 0xFF, 0x12, 0x34, 0x00, 0x2C, 0xEE, 0xEE, 0xEE, 7, 7]);
    }

    #[test]
    fn banks_and_windows() {
        let out = asm(
            ".bank $22
.org $6000
far: ret
             .bank $20
.org $5FFF
nop
next_bank: nop
             .org $E000
ram: .ds 2
ram2:
",
        )
        .unwrap();
        assert_eq!(sym(&out, "far").bank, Some(0x22));
        assert_eq!(out.image[0x4000], 0xF8);
        // 5FFF runs on into 6000, which is bank $21.
        assert_eq!(sym(&out, "next_bank"), Symbol { value: 0x6000, bank: Some(0x21), label: true });
        assert_eq!(out.image[0x2000], 0xFF);
        assert_eq!(sym(&out, "ram").bank, None);
        assert_eq!(sym(&out, "ram2").value, 0xE002);
        let err = asm(".org $5FFF
nop
nop
.bank $21
.org $6000
ret
").unwrap_err();
        assert_eq!(err[0].0, "t.s:6: overlaps earlier output at 21:6000");
    }

    #[test]
    fn cart_settings() {
        let out = asm(".title \"HI\"\n.program_id $1234\n.chip 512K\n.org $4100\nmain: ret\n.entry main\n").unwrap();
        assert_eq!(
            out.cart,
            CartInfo {
                title: Some("HI".into()),
                program_id: Some(0x1234),
                chip: Some(0x8_0000),
                entry: Some((0x20, 0x4100)),
            }
        );
    }

    #[test]
    fn far_branches_say_so() {
        let e = asm("br far\n.org $4200\nfar: ret\n").unwrap_err();
        assert_eq!(e[0].0, "t.s:1: branch target out of range (-128..127 bytes): `br far`; use jmp");
        assert!(asm("jmp far\n.org $4200\nfar: ret\n").is_ok());
    }

    #[test]
    fn errors_have_locations() {
        let e = asm("nop\nbr nowhere\nmov r0\n.org $4000\nnop\n.bogus\nr3: nop\n").unwrap_err();
        let text: Vec<_> = e.iter().map(|e| e.0.as_str()).collect();
        assert_eq!(
            text,
            [
                "t.s:2: undefined symbol `nowhere`",
                "t.s:3: no encoding for `mov r0`",
                "t.s:5: overlaps the cart header (bank $20, 4000-401F)",
                "t.s:6: unknown directive `.bogus`",
                "t.s:7: `r3` is a register or condition name",
                "t.s:7: overlaps the cart header (bank $20, 4000-401F)",
            ]
        );
    }

    #[test]
    fn includes() {
        let files = |n: &str| match n {
            "consts.s" => Ok(b"VALUE = 7\n".to_vec()),
            "data.bin" => Ok(vec![9, 8]),
            _ => Err("missing".into()),
        };
        let out = assemble("t.s", ".include \"consts.s\"\nmov r0, #VALUE\n.incbin \"data.bin\"\n", &files).unwrap();
        assert_eq!(bytes_at(&out, 0x4020, 4), [0xC0, 7, 9, 8]);
        let e = assemble("t.s", ".include \"nope.s\"\n", &files).unwrap_err();
        assert_eq!(e[0].0, "t.s:1: nope.s: missing");
    }
}
