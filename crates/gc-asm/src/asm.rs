//! The assembler: source text to a cart image.
//!
//! ```text
//!         .title "HELLO"          ; cart header: name (9 chars max),
//!         .program_id 0           ;   save id (0 = no save),
//!         .chip 256K              ;   image size (256K, 512K, 1M, 2M; default: smallest fit)
//!         .entry start            ;   entry label (default 20:4020)
//!         .icon $24, X, Y         ;   menu icon: 64x64 at X, Y in the image bank at cart
//!                                 ;   bank $24 (even); see gc_pack::Icon (default: none)
//! SCREEN = $A000                  ; constant (register names work too: `#DMX1` is `#$35`)
//!         .bank $20               ; cart bank (default $20, the header's bank)
//!         .org $4020              ; CPU address (default $4020, just after the header)
//! start:  movw rr0, #SCREEN       ; global label
//! .loop:  br .loop                ; local label: scoped to the last global label
//!         .db 1, "text", 'c'      ; bytes   .dw $1234 ; big-endian words
//!         .ds 16[, fill]          ; reserve (emits bytes only with a fill)
//!         .align 256[, fill]      ; pad to a multiple
//!         .include "file.s"       ; source     .incbin "file.bin" ; raw bytes
//!
//!         .macro wait n, reg      ; a macro: `\n` is an argument, `\@` a number unique
//! .w\@:   dbnz \reg, .w\@        ;   to each expansion (for labels)
//!         .endm
//!         wait 3, r0              ; used like an instruction
//!
//!         .if SIZE > $40          ; assemble what follows only if true (not 0); with
//!         .error "too big"        ;   .else and .endif, nested; .error stops the build
//!         .endif
//!         .data                   ; another location counter (RAM labels, say); .program
//!         .program                ;   goes back to the code's, where it left off
//!         .end                    ; the rest of this file is ignored
//!
//!         .kernel                 ; a BIOS, not a cart: before any code or data
//!
//!         farcall label           ; call code in another bank, mapped at 6000-7FFF:
//!                                 ;   push MMU3 / mov MMU3, #bank(label) / call / pop MMU3
//!         farmap label            ; map a data label's bank in the MMU of its window
//!                                 ;   (6000-7FFF: MMU3, 8000-9FFF: MMU4)
//! ```
//!
//! Macros are expanded as the source is read, so a macro must be defined before its first
//! use. A macro can't be named like an instruction, and macros may call other macros.
//! `farcall` must be called from code outside 6000-7FFF (switching MMU3 would unmap the
//! caller), and its target must be in 6000-7FFF: MMU4 is out, because the BIOS's interrupt
//! code maps its own banks there.
//!
//! [`assemble_tiger`] reads Tiger's ASM8521 dialect instead (`crate::tiger`), turning each
//! line into this syntax as it's read; there the source writes the cart header itself.
//!
//! `.kernel` assembles a BIOS instead of a cart (the open BIOS, `bios/bios.s`): banks are
//! kernel banks `$00`-`$1F`, the image starts at kernel bank 0 with no header, and
//! `1000-1FFF` is the 4 KiB internal ROM, which comes back on its own in
//! [`Output::internal`].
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
/// The internal ROM's addresses, which `.kernel` sources may fill.
const INTERNAL: std::ops::Range<u32> = 0x1000..0x2000;
/// Kernel banks: 256 KiB.
const KERNEL_BANKS: u8 = 0x20;
const MAX_PASSES: usize = 16;
const MAX_INCLUDE_DEPTH: usize = 16;
/// Macro expansions nested inside each other (and includes), which also stops recursion.
const MAX_NEST_DEPTH: usize = 32;

/// Instruction mnemonics, which macros may not shadow (`farcall` and `farmap` included).
const MNEMONICS: &[&str] = &[
    "band", "bbc", "bbs", "bclr", "bcmp", "bmov", "bor", "br", "bset", "btst", "bxor", "call",
    "cals", "clrc", "comc", "dbnz", "decw", "di", "div", "ei", "exts", "halt", "incw", "iret",
    "jmp", "mov", "movm", "movw", "mult", "nop", "popw", "pushw", "ret", "setc", "stop",
    "farcall", "farmap",
];

fn is_mnemonic(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    MNEMONICS.contains(&n.as_str())
        || encode::UNARY.contains(&n.as_str())
        || encode::ALU.contains(&n.as_str())
        || n.strip_suffix('w').is_some_and(|b| encode::ALU.contains(&b))
}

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
    /// The menu icon: image bank (the cart bank / 2), x and y of its 64x64 inside it.
    pub icon: Option<(u8, u8, u8)>,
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
    /// Header bytes are left zero; unused bytes are zero too (see `used`). With `.kernel`,
    /// the kernel image from bank 0 instead.
    pub image: Vec<u8>,
    pub used: Vec<bool>,
    /// With `.kernel`: the internal ROM (`1000-1FFF`), 4 KiB, unused bytes zero.
    pub internal: Vec<u8>,
    pub kernel: bool,
    pub symbols: Vec<(String, Symbol)>,
    pub cart: CartInfo,
}

#[derive(Debug, Clone)]
struct Line {
    /// `file:line`, plus the macros it came through.
    location: String,
    stmts: Vec<Stmt>,
}

#[derive(Debug, Clone)]
struct Macro {
    name: String,
    params: Vec<String>,
    /// Body lines: where each is defined, and its text.
    body: Vec<(String, String)>,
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

/// Replace `\param` with its argument and `\@` with `id`. Other backslashes stay.
fn substitute(text: &str, params: &[String], args: &[String], id: usize) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(a) = after.strip_prefix('@') {
            out.push_str(&id.to_string());
            rest = a;
        } else if let Some((name, a)) = ident(after)
            && let Some(k) = params.iter().position(|p| p == name)
        {
            out.push_str(&args[k]);
            rest = a;
        } else {
            out.push('\\');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Reads the source, its includes and macro expansions into parsed lines.
struct Reader<'a> {
    loader: &'a Loader<'a>,
    /// Sources are in Tiger's dialect: each line is translated as it's read.
    tiger: bool,
    macros: HashMap<String, Macro>,
    /// The macro being defined, and where its `.macro` is. A macro whose `.macro` line
    /// had an error is read to its `.endm` too, then dropped (its name is empty).
    defining: Option<(Macro, String)>,
    expansions: usize,
    lines: Vec<Line>,
    errors: Vec<AsmError>,
}

impl Reader<'_> {
    fn error(&mut self, location: &str, m: impl std::fmt::Display) {
        self.errors.push(AsmError(format!("{location}: {m}")));
    }

    fn source(&mut self, file: &str, text: &str, depth: usize) {
        for (i, raw) in text.lines().enumerate() {
            let translated;
            let raw = if self.tiger {
                translated = crate::tiger::line(raw);
                translated.as_str()
            } else {
                raw
            };
            let end = self.defining.is_none() && matches!(parse_line(raw).last(), Some(Stmt::Dir(d, _)) if d == "end");
            self.line(format!("{file}:{}", i + 1), raw, depth);
            if end {
                break; // .end: the rest of this file is ignored
            }
        }
        if let Some((m, at)) = self.defining.take() {
            let name = if m.name.is_empty() { String::new() } else { format!(" {}", m.name) };
            self.error(&at, format!(".macro{name} has no .endm"));
        }
    }

    fn line(&mut self, location: String, raw: &str, depth: usize) {
        let parsed = parse_line(raw);
        if let Some((m, _)) = &mut self.defining {
            match parsed.as_slice() {
                [Stmt::Dir(d, _)] if d == "endm" => {
                    let (m, _) = self.defining.take().unwrap();
                    if !m.name.is_empty() {
                        self.macros.insert(m.name.to_ascii_lowercase(), m);
                    }
                }
                [.., Stmt::Dir(d, _)] if d == "macro" => {
                    self.error(&location, "a .macro inside a .macro");
                }
                _ => m.body.push((location, raw.to_owned())),
            }
            return;
        }
        let mut stmts = Vec::new();
        for st in parsed {
            match st {
                Stmt::Dir(d, args) if d == "macro" => self.define(&location, &args),
                Stmt::Dir(d, _) if d == "endm" => self.error(&location, ".endm without .macro"),
                Stmt::Dir(d, args) if d == "include" || d == "incbin" => {
                    let name = match args.as_slice() {
                        [a] => string(a).and_then(Result::ok),
                        _ => None,
                    };
                    let Some(name) = name.map(|n| String::from_utf8_lossy(&n).into_owned()) else {
                        self.error(&location, format!(".{d} takes one quoted file name"));
                        continue;
                    };
                    let data = match (self.loader)(&name) {
                        Ok(d) => d,
                        Err(e) => {
                            self.error(&location, format!("{name}: {e}"));
                            continue;
                        }
                    };
                    if d == "incbin" {
                        stmts.push(Stmt::Incbin(data));
                    } else if depth >= MAX_INCLUDE_DEPTH {
                        self.error(&location, "includes nested too deeply");
                    } else {
                        // Flush this line's earlier statements before the included lines.
                        self.lines.push(Line { location: location.clone(), stmts: std::mem::take(&mut stmts) });
                        let text = String::from_utf8_lossy(&data).into_owned();
                        self.source(&name, &text, depth + 1);
                    }
                }
                Stmt::Instr(m, args) if self.macros.contains_key(&m.to_ascii_lowercase()) => {
                    self.lines.push(Line { location: location.clone(), stmts: std::mem::take(&mut stmts) });
                    let mac = self.macros[&m.to_ascii_lowercase()].clone();
                    self.expand(&location, &mac, &args, depth);
                }
                st => stmts.push(st),
            }
        }
        self.lines.push(Line { location, stmts });
    }

    /// `.macro NAME [PARAM, ...]`: `args` is split on commas, so the name and the first
    /// parameter share `args[0]`.
    fn define(&mut self, location: &str, args: &[String]) {
        let m = match self.check_macro(args) {
            Ok(m) => m,
            Err(e) => {
                self.error(location, e);
                Macro { name: String::new(), params: Vec::new(), body: Vec::new() }
            }
        };
        self.defining = Some((m, location.to_owned()));
    }

    fn check_macro(&self, args: &[String]) -> Result<Macro, String> {
        let usage = "usage: .macro NAME [PARAM, ...]";
        let Some(first) = args.first() else { return Err(usage.into()) };
        let (name, p0) = first.split_once(char::is_whitespace).unwrap_or((first, ""));
        let mut params: Vec<String> = Vec::new();
        if !p0.trim().is_empty() || args.len() > 1 {
            params.push(p0.trim().to_owned());
        }
        params.extend(args[1..].iter().cloned());
        let whole = |s: &str| ident(s).is_some_and(|(_, rest)| rest.is_empty());
        if !whole(name) {
            return Err(usage.into());
        }
        if let Some(p) = params.iter().find(|p| !whole(p)) {
            return Err(format!("bad macro parameter `{p}`"));
        }
        if let Some(p) = params.iter().enumerate().find(|(i, p)| params[..*i].contains(p)).map(|(_, p)| p) {
            return Err(format!("macro parameter `{p}` named twice"));
        }
        if is_mnemonic(name) || reserved(name) {
            return Err(format!("`{name}` is an instruction or register name"));
        }
        if self.macros.contains_key(&name.to_ascii_lowercase()) {
            return Err(format!("macro `{name}` defined twice"));
        }
        Ok(Macro { name: name.to_owned(), params, body: Vec::new() })
    }

    fn expand(&mut self, location: &str, mac: &Macro, args: &[String], depth: usize) {
        if args.len() != mac.params.len() {
            let want = mac.params.len();
            return self.error(location, format!("macro `{}` takes {want} argument(s), got {}", mac.name, args.len()));
        }
        if depth >= MAX_NEST_DEPTH {
            return self.error(location, format!("macros nested too deeply (in `{}`)", mac.name));
        }
        self.expansions += 1;
        let id = self.expansions;
        for (at, raw) in &mac.body {
            let text = substitute(raw, &mac.params, args, id);
            self.line(format!("{location} (macro {}, {at})", mac.name), &text, depth + 1);
        }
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
    /// `.kernel`: a BIOS image, with the internal ROM in `internal`.
    kernel: bool,
    internal: Vec<u8>,
    internal_used: Vec<bool>,
    cart: CartInfo,
    errors: RefCell<Vec<AsmError>>,
    location: String,
    unresolved: Cell<bool>,
    /// The source writes the cart header (bank `$20`, `4000-401F`) itself.
    raw_header: bool,
    /// The other location counter (`.data` / `.program`), and whether `.data`'s is in use.
    other: (u8, u32),
    in_data: bool,
    /// Open `.if`s: whether the lines around it are assembled, and its condition.
    conds: Vec<Cond>,
}

#[derive(Debug, Clone, Copy)]
struct Cond {
    outer: bool,
    test: bool,
    in_else: bool,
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
            kernel: false,
            internal: Vec::new(),
            internal_used: Vec::new(),
            cart: CartInfo::default(),
            errors: RefCell::new(Vec::new()),
            location: String::new(),
            unresolved: Cell::new(false),
            raw_header: false,
            other: (FIRST_CART_BANK, 0),
            in_data: false,
            conds: Vec::new(),
        }
    }

    /// Whether statements here are assembled (not in a false `.if` or its `.else`).
    fn active(&self) -> bool {
        self.conds.last().is_none_or(|c| c.outer && (c.test != c.in_else))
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

    /// Header-relative file offset of `pc` (kernel-relative with `.kernel`).
    fn offset(&self) -> usize {
        let first = if self.kernel { 0 } else { FIRST_CART_BANK };
        (self.bank - first) as usize * BANK_SIZE + (self.pc as usize & (BANK_SIZE - 1))
    }

    fn step(&mut self) {
        self.pc += 1;
        if (0x2000..0xA000).contains(&self.pc) && (self.pc as usize).is_multiple_of(BANK_SIZE) {
            match self.bank.checked_add(1) {
                Some(b) if !self.kernel || b < KERNEL_BANKS => self.bank = b,
                _ if self.kernel => self.error("ran past kernel bank $1F"),
                _ => self.error("ran past cart bank $FF"),
            }
        }
    }

    /// Where the byte at `pc` goes: the internal ROM (`.kernel` only) or the image, as
    /// (internal, offset); or why it can't be written.
    fn dest(&self) -> Result<(bool, usize), String> {
        let (internal, o) = if self.kernel && INTERNAL.contains(&self.pc) {
            (true, (self.pc - INTERNAL.start) as usize)
        } else if !self.in_window() {
            return Err(if self.kernel {
                format!("${:04X} is outside the internal ROM (1000-1FFF) and the bank windows (2000-9FFF)", self.pc)
            } else {
                format!("${:04X} is outside the cart windows (2000-9FFF)", self.pc)
            });
        } else if !self.kernel && !self.raw_header && self.offset() < HEADER_LEN {
            return Err("overlaps the cart header (bank $20, 4000-401F)".to_owned());
        } else {
            (false, self.offset())
        };
        let used = if internal { &self.internal_used } else { &self.used };
        if used.get(o).copied().unwrap_or(false) {
            return Err(if internal {
                format!("overlaps earlier output at ${:04X}", self.pc)
            } else {
                format!("overlaps earlier output at {:02X}:{:04X}", self.bank, self.pc)
            });
        }
        Ok((internal, o))
    }

    fn emit(&mut self, bytes: &[u8]) {
        let mut reported = false;
        for &b in bytes {
            match self.dest() {
                Err(p) => {
                    if !reported {
                        self.error(p);
                        reported = true;
                    }
                }
                Ok((internal, o)) => {
                    let (image, used) = if internal {
                        (&mut self.internal, &mut self.internal_used)
                    } else {
                        (&mut self.image, &mut self.used)
                    };
                    if image.len() <= o {
                        image.resize(o + 1, 0);
                        used.resize(o + 1, false);
                    }
                    image[o] = b;
                    used[o] = true;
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
        if let Stmt::Dir(d, args) = st
            && matches!(d.as_str(), "if" | "else" | "endif")
        {
            return self.conditional(d, args);
        }
        if !self.active() {
            return;
        }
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

    /// `.if EXPR`, `.else`, `.endif`.
    fn conditional(&mut self, d: &str, args: &[String]) {
        match d {
            "if" => {
                let outer = self.active();
                let test = match args {
                    [e] if outer => self.value(e, Some(0)).is_some_and(|v| v.value != 0),
                    [_] => false,
                    _ => {
                        self.error("usage: .if EXPRESSION");
                        false
                    }
                };
                self.conds.push(Cond { outer, test, in_else: false });
            }
            "else" => match self.conds.last_mut() {
                Some(c) if !c.in_else => c.in_else = true,
                Some(_) => self.error("a second .else for one .if"),
                None => self.error(".else without .if"),
            },
            _ => {
                if self.conds.pop().is_none() {
                    self.error(".endif without .if");
                }
            }
        }
    }

    fn instr(&mut self, mnemonic: &str, args: &[String]) {
        let m = mnemonic.to_ascii_lowercase();
        if m == "farcall" || m == "farmap" {
            return self.far(&m, args);
        }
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

    /// `farcall LABEL` and `farmap LABEL`.
    fn far(&mut self, m: &str, args: &[String]) {
        let [target] = args else { return self.error(format!("usage: {m} LABEL")) };
        let target = target.trim();
        if !ident(target.trim_start_matches('.')).is_some_and(|(_, rest)| rest.is_empty()) {
            return self.error(format!("usage: {m} LABEL"));
        }
        let sym = self.lookup(target).cloned();
        // The MMU for the target's window; until the label is known (lenient passes), MMU3.
        let mmu = match &sym {
            None if self.strict => return self.error(format!("undefined symbol `{target}`")),
            None => "MMU3",
            Some(Symbol { bank: None, .. }) => {
                return self.error(format!("{m}: `{target}` is not a label in a cart bank"));
            }
            Some(s) => match (s.value, m) {
                (0x6000..=0x7FFF, _) => "MMU3",
                (0x8000..=0x9FFF, "farmap") => "MMU4",
                (0x8000..=0x9FFF, _) => {
                    return self.error(format!(
                        "farcall: `{target}` is at ${:04X}; far code must sit at 6000-7FFF (MMU3): \
                         the BIOS's interrupt code changes MMU4",
                        s.value
                    ));
                }
                (v, _) => {
                    return self.error(format!(
                        "{m}: `{target}` is at ${v:04X}, which is always mapped; far labels sit at {}",
                        if m == "farcall" { "6000-7FFF" } else { "6000-9FFF" }
                    ));
                }
            },
        };
        let window = if mmu == "MMU3" { 0x6000..0x8000 } else { 0x8000..0xA000 };
        if window.contains(&self.pc) {
            return self.error(format!(
                "{m} at ${:04X} would switch {mmu}, the window this code runs in",
                self.pc
            ));
        }
        let s = |v: &str| v.to_owned();
        let bank = format!("#bank({target})");
        if m == "farmap" {
            return self.instr("mov", &[s(mmu), bank]);
        }
        self.instr("push", &[s(mmu)]);
        self.instr("mov", &[s(mmu), bank]);
        self.instr("call", &[s(target)]);
        self.instr("pop", &[s(mmu)]);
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
                let v = if self.kernel {
                    self.int(&args[0], 0..=(KERNEL_BANKS - 1) as i64, "kernel bank")
                } else {
                    self.int(&args[0], FIRST_CART_BANK as i64..=0xFF, "cart bank")
                };
                if let Some(v) = v {
                    self.bank = v as u8;
                }
            }
            "kernel" if arity(n == 0, "") => {
                if !self.image.is_empty() || !self.internal.is_empty() || self.kernel {
                    return self.error(".kernel comes once, before any code or data");
                }
                self.kernel = true;
                self.bank = 0;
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
            "icon" if arity(n == 3, "BANK, X, Y") => {
                let Some(bank) = self.int(&args[0], 0x20..=0xFF, "icon bank") else { return };
                let Some(x) = self.int(&args[1], 0..=192, "icon x") else { return };
                let Some(y) = self.int(&args[2], 0..=192, "icon y") else { return };
                if bank % 2 != 0 {
                    return self.error("the icon's bank is an image bank's first, an even cart bank");
                }
                self.cart.icon = Some(((bank / 2) as u8, x as u8, y as u8));
            }
            "error" => {
                let text = args.join(", ");
                let text = string(&text).and_then(Result::ok).map_or(text, |t| String::from_utf8_lossy(&t).into_owned());
                self.error(if text.is_empty() { ".error".to_owned() } else { text });
            }
            "end" => {} // the reader stopped reading the file here
            "data" | "program" if arity(n == 0, "") => {
                if (d == "data") != self.in_data {
                    let here = (self.bank, self.pc);
                    (self.bank, self.pc) = self.other;
                    self.other = here;
                    self.in_data = d == "data";
                }
            }
            "org" | "bank" | "kernel" | "db" | "dw" | "ds" | "align" | "title" | "program_id"
            | "chip" | "entry" | "icon" | "data" | "program" => {} // wrong arity, already reported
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

fn run<'a>(lines: &[Line], strict: bool, prev: &'a HashMap<String, Symbol>, raw_header: bool) -> Pass<'a> {
    let mut p = Pass::new(strict, prev);
    p.raw_header = raw_header;
    for line in lines {
        p.location.clone_from(&line.location);
        for st in &line.stmts {
            p.stmt(st);
        }
    }
    if !p.conds.is_empty() {
        p.error(format!("{} .if without .endif", p.conds.len()));
    }
    p
}

/// Assemble `source` (named `file` in messages). `loader` reads `.include` / `.incbin` files.
pub fn assemble(file: &str, source: &str, loader: &Loader) -> Result<Output, Vec<AsmError>> {
    assemble_as(file, source, loader, false)
}

/// Assemble `source` written in Tiger's ASM8521 dialect (`crate::tiger`), and its includes.
/// The source writes the cart header at `4000` itself.
pub fn assemble_tiger(file: &str, source: &str, loader: &Loader) -> Result<Output, Vec<AsmError>> {
    assemble_as(file, source, loader, true)
}

fn assemble_as(file: &str, source: &str, loader: &Loader, tiger: bool) -> Result<Output, Vec<AsmError>> {
    let mut reader = Reader {
        loader,
        tiger,
        macros: HashMap::new(),
        defining: None,
        expansions: 0,
        lines: Vec::new(),
        errors: Vec::new(),
    };
    reader.source(file, source, 0);
    if !reader.errors.is_empty() {
        return Err(reader.errors);
    }
    let lines = reader.lines;

    let mut prev = HashMap::new();
    for _ in 0..MAX_PASSES {
        let p = run(&lines, false, &prev, tiger);
        let settled = p.syms == prev;
        prev = p.syms;
        if settled {
            break;
        }
    }
    let p = run(&lines, true, &prev, tiger);
    let mut errors = p.errors.into_inner();
    if errors.is_empty() && p.syms != prev {
        errors.push(AsmError(format!("{file}: symbol values did not settle after {MAX_PASSES} passes")));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut symbols: Vec<_> = p.syms.into_iter().collect();
    symbols.sort_by(|a, b| (a.1.bank, a.1.value, &a.0).cmp(&(b.1.bank, b.1.value, &b.0)));
    let mut internal = p.internal;
    if p.kernel {
        internal.resize(INTERNAL.len(), 0);
    }
    Ok(Output { image: p.image, used: p.used, internal, kernel: p.kernel, symbols, cart: p.cart })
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
        let out = asm(".title \"HI\"\n.program_id $1234\n.chip 512K\n.icon $24, 64, 192\n.org $4100\nmain: ret\n.entry main\n").unwrap();
        assert_eq!(
            out.cart,
            CartInfo {
                title: Some("HI".into()),
                program_id: Some(0x1234),
                chip: Some(0x8_0000),
                entry: Some((0x20, 0x4100)),
                icon: Some((0x12, 64, 192)),
            }
        );
        assert_eq!(asm(".icon $25, 0, 0\n").unwrap_err()[0].0, "t.s:1: the icon's bank is an image bank's first, an even cart bank");
        assert_eq!(asm(".icon $24, 193, 0\n").unwrap_err()[0].0, "t.s:1: icon x out of range: 193");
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

    /// Bytes from `cpu` up to the end of the output in bank $20.
    fn code(out: &Output, cpu: u16) -> Vec<u8> {
        out.image[cpu as usize - 0x4000..].to_vec()
    }

    #[test]
    fn macros_expand_with_arguments_and_unique_labels() {
        let out = asm(
            r"
        .macro wait n, reg
        mov \reg, #\n
.w\@:   dbnz \reg, .w\@
        .endm
        .macro twice reg
        WAIT 1, \reg            ; macros call macros, by any case
        wait 2, \reg
        .endm
start:  twice r3
done:   ret
",
        )
        .unwrap();
        let plain = asm("mov r3, #1\na: dbnz r3, a\nmov r3, #2\nb: dbnz r3, b\nret\n").unwrap();
        assert_eq!(code(&out, 0x4020), code(&plain, 0x4020));
        assert_eq!(sym(&out, "start").value, 0x4020);
        assert_eq!(sym(&out, "done").value, 0x4028);
        // Each expansion got its own `\@`.
        let locals: Vec<_> = out.symbols.iter().filter(|(n, _)| n.starts_with("start.w")).collect();
        assert_eq!(locals.len(), 2);
    }

    #[test]
    fn macro_errors() {
        let e = |src: &str| asm(src).unwrap_err().into_iter().map(|e| e.0).collect::<Vec<_>>();
        assert_eq!(e(".macro m a\nnop\n"), ["t.s:1: .macro m has no .endm"]);
        assert_eq!(e(".endm\n"), ["t.s:1: .endm without .macro"]);
        assert_eq!(e(".macro nop\n.endm\n"), ["t.s:1: `nop` is an instruction or register name"]);
        assert_eq!(e(".macro addw\n.endm\n"), ["t.s:1: `addw` is an instruction or register name"]);
        assert_eq!(e(".macro m a, a\n.endm\n"), ["t.s:1: macro parameter `a` named twice"]);
        assert_eq!(e(".macro m\n.endm\n.macro M\n.endm\n"), ["t.s:3: macro `M` defined twice"]);
        assert_eq!(e(".macro m a\n.endm\nm 1, 2\n"), ["t.s:3: macro `m` takes 1 argument(s), got 2"]);
        assert_eq!(e(".macro m\n.macro n\n.endm\n"), ["t.s:2: a .macro inside a .macro"]);
        // Errors inside an expansion name the call and the macro's line.
        assert_eq!(
            e(".macro m x\nnop\nmov r0, \\x\n.endm\nm nowhere\n"),
            ["t.s:5 (macro m, t.s:3): undefined symbol `nowhere`"]
        );
        let rec = e(".macro m\nm\n.endm\nm\n");
        assert_eq!(rec.len(), 1);
        assert!(rec[0].contains("macros nested too deeply (in `m`)"), "{rec:?}");
    }

    #[test]
    fn farcall_and_farmap() {
        let out = asm(
            "start: farcall far\n\
             farmap data\n\
             farmap low\n\
             .bank $26\n.org $6000\nfar: ret\n\
             .bank $28\n.org $8000\ndata: .db 1\n\
             .bank $29\n.org $6100\nlow: .db 2\n",
        )
        .unwrap();
        let plain = asm(
            "push MMU3\nmov MMU3, #$26\ncall $6000\npop MMU3\n\
             mov MMU4, #$28\nmov MMU3, #$29\n",
        )
        .unwrap();
        assert_eq!(code(&out, 0x4020)[..16], code(&plain, 0x4020)[..16]);
        assert_eq!(code(&plain, 0x4020).len(), 16);
    }

    #[test]
    fn farcall_errors() {
        let e = |src: &str| asm(src).unwrap_err().into_iter().map(|e| e.0).collect::<Vec<_>>();
        let far = ".bank $26\n.org $6000\nfar: ret\n.bank $28\n.org $8000\nhigh: ret\n";
        assert_eq!(
            e(&format!("farcall high\n{far}")),
            ["t.s:1: farcall: `high` is at $8000; far code must sit at 6000-7FFF (MMU3): \
              the BIOS's interrupt code changes MMU4"]
        );
        assert_eq!(
            e(&format!(".bank $21\n.org $6100\nfarcall far\n{far}")),
            ["t.s:3: farcall at $6100 would switch MMU3, the window this code runs in"]
        );
        assert_eq!(
            e("start: farcall start\n"),
            ["t.s:1: farcall: `start` is at $4020, which is always mapped; far labels sit at 6000-7FFF"]
        );
        assert_eq!(
            e("farmap ram\n.org $E000\nram: .ds 1\n"),
            ["t.s:1: farmap: `ram` is not a label in a cart bank"]
        );
        assert_eq!(e("farcall 1 + 2\n"), ["t.s:1: usage: farcall LABEL"]);
        assert_eq!(e("farcall nowhere\n"), ["t.s:1: undefined symbol `nowhere`"]);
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

    #[test]
    fn kernel_images() {
        let out = asm(
            ".kernel
             .org $1000
             .dw reset
             .org $1020
             reset: jmp boot
             .bank 2
             .org $2000
             boot: ret
             .org $3FFF
             .db 1, 2
",
        )
        .unwrap();
        assert!(out.kernel);
        assert_eq!(out.internal.len(), 0x1000);
        assert_eq!(out.internal[..2], [0x10, 0x20]);
        assert_eq!(out.internal[0x20..0x23], [0x98, 0x20, 0x00]);
        assert_eq!(out.image[0x4000], 0xF8, "kernel bank 2 at offset 4000");
        assert_eq!(out.image[0x5FFF..0x6001], [1, 2], "on into bank 3");
        assert_eq!(sym(&out, "boot").bank, Some(2));
        assert_eq!(sym(&out, "reset").bank, None);

        let e = |src: &str| asm(src).unwrap_err().into_iter().map(|e| e.0).collect::<Vec<_>>();
        assert_eq!(e(".org $1000\nnop\n"), ["t.s:2: $1000 is outside the cart windows (2000-9FFF)"]);
        assert_eq!(e("nop\n.kernel\n"), ["t.s:2: .kernel comes once, before any code or data"]);
        assert_eq!(e(".kernel\n.bank $20\n"), ["t.s:2: kernel bank out of range: 32"]);
        assert_eq!(
            e(".kernel\n.org $E000\nnop\n"),
            ["t.s:3: $E000 is outside the internal ROM (1000-1FFF) and the bank windows (2000-9FFF)"]
        );
        assert_eq!(e(".kernel\n.org $1000\nnop\n.org $1000\nnop\n"), ["t.s:5: overlaps earlier output at $1000"]);
        assert_eq!(e(".kernel\n.bank $1F\n.org $3FFF\nnop\nnop\n"), ["t.s:4: ran past kernel bank $1F"]);
        assert!(asm("nop\n").unwrap().internal.is_empty(), "carts have no internal ROM");
    }

    #[test]
    fn conditionals() {
        let src = "N = 3\n\
                   .if N > 2\n nop\n .if N == 4\n ret\n .else\n di\n .endif\n.else\n ei\n.endif\n\
                   .if 0\n undefined_macro_or_not\n .bogus\n.endif\n";
        let out = asm(src).unwrap();
        assert_eq!(code(&out, 0x4020), [0xFF, 0xFE]); // nop, di
        let e = asm(".if 1\n.error \"too big\"\n.endif\n.if 0\n.error \"never\"\n.endif\n").unwrap_err();
        assert_eq!(e.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["t.s:2: too big"]);
        let e = asm(".if 1\nnop\n").unwrap_err();
        assert_eq!(e[0].0, "t.s:2: 1 .if without .endif");
        let e = asm(".else\n.endif\n").unwrap_err();
        assert_eq!(e[0].0, "t.s:1: .else without .if");
    }

    #[test]
    fn sections_and_end() {
        let out = asm(".data\n.org $BE\nvar1: .ds 1\nvar2: .ds 2\n.program\nmov var2, #1\n.data\nvar3: .ds 1\n.program\nret\n.end\nthis is not assembled\n").unwrap();
        assert_eq!(sym(&out, "var2").value, 0xBF);
        assert_eq!(sym(&out, "var3").value, 0xC1);
        assert_eq!(code(&out, 0x4020), [0x58, 0x01, 0xBF, 0xF8]); // mov $BF, #1; ret
    }

    #[test]
    fn tiger_sources_match_their_native_twins() {
        let tiger = "\t\ttitle   Test\n\t\ttype\t8521\n\t\torg\t4000h\n\t\tNLIST\n\t\tinclude EQU.INC\n\t\tLIST\n\t\tprogram\n\
                     \t\tdb      08h\n\t\tdb      20h\n\t\tdw      Entry\n\t\tdb      00000011b\n\t\tdm      'TigerDMGC'\n\
                     \t\tdb      0,0,0\n\t\tdm      'TEST     '\n\t\tdw      0\n\t\tdb      0,0\n\t\tdw      0\n\
                     Entry:\n\t\tcmp     r2,#0\n\t\tbr      ne,Skip\n\t\tmov     Counter,#255\n\
                     Skip\tmov\tr0,0(rr2)\n\t\tmov\t(rr4)+,r0\n\t\tmov\tr1,-1(rr4)\n\t\tmov\tr0,[rr2]\n\
                     \t\tbr\tuge,Entry\n\t\tret\n\t\tend\n\t\tthis line is ignored\n";
        let include = "\t\tdata\n\t\torg\t0BEh\nCounter\tdefs\t1\n\
                       chk\n            if      chk .gt. 0FFh\n            error Too much\n            endif\nLimit\tequ\t010h\n";
        let native = "cmp r2, #0\nbr nz, Skip\nmov Counter, #255\nSkip: mov r0, 0(rr2)\nmov (rr4)+, r0\nmov r1, -1(rr4)\nmov r0, @rr2\nbr nc, Entry\nret\n\
                      Entry = $4020\nCounter = $BE\n";
        let loader = |name: &str| if name == "EQU.INC" { Ok(include.as_bytes().to_vec()) } else { Err(format!("no file {name}")) };
        let t = assemble_tiger("t.asm", tiger, &loader).unwrap();
        let n = asm(native).unwrap();
        assert_eq!(code(&t, 0x4020), code(&n, 0x4020));
        assert_eq!(&t.image[..14], b"\x08\x20\x40\x20\x03TigerDMGC");
        assert!(t.used[..0x20].iter().all(|&u| u));
        assert_eq!(sym(&t, "Limit").value, 0x10);
        // Native sources still may not write the header.
        assert!(asm(".org $4000\n.db 8\n").is_err());
    }
}
