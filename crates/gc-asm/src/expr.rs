//! Expressions: numbers, symbols, operators and `lo` / `hi` / `bank`.
//!
//! | Syntax | Meaning |
//! |---|---|
//! | `$1F`, `%0101`, `42`, `'A'` | hex, binary, decimal, character |
//! | `name`, `.local` | symbol (`.local` is scoped to the last global label) |
//! | `$` | address of the current statement |
//! | `- ~` | negate, complement |
//! | `* / %`, `+ -`, `<< >>`, `&`, `^`, <code>&#124;</code> | binary operators, tightest first |
//! | `== != < <= > >=` | comparisons, loosest of all: 1 if true, else 0 (for `.if`) |
//! | `lo(x)`, `hi(x)`, `bank(label)` | low byte, high byte, cart bank of a label |

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// A number, with its hex digit count when written in hex (it picks zero page or 16-bit).
    Num(i64, Option<usize>),
    Sym(String),
    Pc,
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(String, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    /// A symbol not defined (yet). Lenient passes substitute a placeholder.
    Unresolved(String),
    Other(String),
}

/// What an expression needs from the assembler.
pub trait Context {
    fn symbol(&self, name: &str) -> Option<i64>;
    fn bank(&self, name: &str) -> Option<u8>;
    fn pc(&self) -> i64;
}

impl Expr {
    pub fn eval(&self, cx: &dyn Context) -> Result<i64, EvalError> {
        use EvalError::*;
        Ok(match self {
            Expr::Num(v, _) => *v,
            Expr::Pc => cx.pc(),
            Expr::Sym(s) => cx.symbol(s).ok_or_else(|| Unresolved(s.clone()))?,
            Expr::Neg(e) => e.eval(cx)?.wrapping_neg(),
            Expr::Not(e) => !e.eval(cx)?,
            Expr::Call(f, e) => match (f.as_str(), &**e) {
                ("lo", e) => e.eval(cx)? & 0xFF,
                ("hi", e) => (e.eval(cx)? >> 8) & 0xFF,
                ("bank", Expr::Sym(s)) => {
                    if cx.symbol(s).is_none() {
                        return Err(Unresolved(s.clone()));
                    }
                    cx.bank(s).ok_or_else(|| Other(format!("`{s}` is not in a cart bank")))? as i64
                }
                ("bank", _) => return Err(Other("bank() takes a label".into())),
                _ => return Err(Other(format!("unknown function `{f}`"))),
            },
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(cx)?, b.eval(cx)?);
                match op {
                    '+' => a.wrapping_add(b),
                    '-' => a.wrapping_sub(b),
                    '*' => a.wrapping_mul(b),
                    '/' | '%' if b == 0 => return Err(Other("division by zero".into())),
                    '/' => a / b,
                    '%' => a % b,
                    '&' => a & b,
                    '|' => a | b,
                    '^' => a ^ b,
                    '<' => a.wrapping_shl(b as u32),
                    '>' => a.wrapping_shr(b as u32),
                    '=' => (a == b) as i64,
                    '!' => (a != b) as i64,
                    'l' => (a < b) as i64,
                    'L' => (a <= b) as i64,
                    'g' => (a > b) as i64,
                    'G' => (a >= b) as i64,
                    _ => unreachable!(),
                }
            }
        })
    }

    /// Hex digit count when the whole expression is one hex literal.
    pub fn hex_digits(&self) -> Option<usize> {
        match self {
            Expr::Num(_, d) => *d,
            _ => None,
        }
    }
}

pub fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '.'
}

pub fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.s[self.pos..]
    }

    fn skip_ws(&mut self) {
        while self.rest().starts_with(char::is_whitespace) {
            self.pos += 1;
        }
    }

    fn eat(&mut self, t: &str) -> bool {
        self.skip_ws();
        if self.rest().starts_with(t) {
            self.pos += t.len();
            true
        } else {
            false
        }
    }

    fn take_while(&mut self, f: impl Fn(char) -> bool) -> &str {
        let start = self.pos;
        while self.rest().starts_with(&f) {
            self.pos += self.rest().chars().next().unwrap().len_utf8();
        }
        &self.s[start..self.pos]
    }

    /// Binary operators by precedence level, loosest first. `<`/`>` stand for `<<`/`>>`;
    /// the comparisons are `= ! l L g G` (`==`, `!=`, `<`, `<=`, `>`, `>=`), the longer
    /// tokens tried first.
    const LEVELS: [&'static [(&'static str, char)]; 7] = [
        &[("==", '='), ("!=", '!'), ("<=", 'L'), (">=", 'G'), ("<", 'l'), (">", 'g')],
        &[("|", '|')],
        &[("^", '^')],
        &[("&", '&')],
        &[("<<", '<'), (">>", '>')],
        &[("+", '+'), ("-", '-')],
        &[("*", '*'), ("/", '/'), ("%", '%')],
    ];

    fn binary(&mut self, level: usize) -> Result<Expr, String> {
        if level == Self::LEVELS.len() {
            return self.unary();
        }
        let mut lhs = self.binary(level + 1)?;
        'outer: loop {
            for &(tok, op) in Self::LEVELS[level] {
                // `<` and `>` alone are comparisons, not the start of `<<` and `>>`.
                self.skip_ws();
                if (tok == "<" || tok == ">") && (self.rest().starts_with("<<") || self.rest().starts_with(">>")) {
                    continue;
                }
                if self.eat(tok) {
                    let rhs = self.binary(level + 1)?;
                    lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
                    continue 'outer;
                }
            }
            return Ok(lhs);
        }
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if self.eat("~") {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        if self.eat("+") {
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, String> {
        self.skip_ws();
        if self.eat("(") {
            let e = self.binary(0)?;
            if !self.eat(")") {
                return Err("missing `)`".into());
            }
            return Ok(e);
        }
        if self.eat("$") {
            let digits = self.take_while(|c| c.is_ascii_hexdigit()).to_owned();
            if digits.is_empty() {
                return Ok(Expr::Pc);
            }
            if self.rest().starts_with(is_ident) {
                return Err(format!("bad hex number `${digits}{}`", self.rest()));
            }
            let v = i64::from_str_radix(&digits, 16).map_err(|_| format!("hex number too large: ${digits}"))?;
            return Ok(Expr::Num(v, Some(digits.len())));
        }
        if self.rest().starts_with('%') && self.rest()[1..].starts_with(['0', '1']) {
            self.pos += 1;
            let digits = self.take_while(|c| c == '0' || c == '1').to_owned();
            let v = i64::from_str_radix(&digits, 2).map_err(|_| "binary number too large")?;
            return Ok(Expr::Num(v, None));
        }
        if self.eat("'") {
            let c = self.rest().chars().next().ok_or("unterminated character")?;
            self.pos += c.len_utf8();
            if !self.eat("'") || !c.is_ascii() {
                return Err("expected one ASCII character in quotes".into());
            }
            return Ok(Expr::Num(c as i64, None));
        }
        if self.rest().starts_with(|c: char| c.is_ascii_digit()) {
            let digits = self.take_while(|c| c.is_ascii_alphanumeric()).to_owned();
            let v = digits.parse::<i64>().map_err(|_| format!("bad number `{digits}`"))?;
            return Ok(Expr::Num(v, None));
        }
        if self.rest().starts_with(is_ident_start) {
            let name = self.take_while(is_ident).to_owned();
            if self.eat("(") {
                let arg = self.binary(0)?;
                if !self.eat(")") {
                    return Err("missing `)`".into());
                }
                return Ok(Expr::Call(name.to_ascii_lowercase(), Box::new(arg)));
            }
            return Ok(Expr::Sym(name));
        }
        Err(if self.rest().is_empty() {
            "expected a value".into()
        } else {
            format!("unexpected `{}`", self.rest())
        })
    }
}

pub fn parse(s: &str) -> Result<Expr, String> {
    let mut p = Parser { s, pos: 0 };
    let e = p.binary(0)?;
    p.skip_ws();
    if !p.rest().is_empty() {
        return Err(format!("unexpected `{}` in `{s}`", p.rest()));
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cx;
    impl Context for Cx {
        fn symbol(&self, name: &str) -> Option<i64> {
            (name == "screen").then_some(0x4060)
        }
        fn bank(&self, name: &str) -> Option<u8> {
            (name == "screen").then_some(0x21)
        }
        fn pc(&self) -> i64 {
            0x4020
        }
    }

    fn ev(s: &str) -> Result<i64, EvalError> {
        parse(s).map_err(EvalError::Other)?.eval(&Cx)
    }

    #[test]
    fn evaluates() {
        assert_eq!(ev("$1F + 1"), Ok(0x20));
        assert_eq!(ev("2 + 3 * 4"), Ok(14));
        assert_eq!(ev("1 + 1 == 2"), Ok(1));
        assert_eq!(ev("3 != 3"), Ok(0));
        assert_eq!(ev("$FF < $100"), Ok(1));
        assert_eq!(ev("2 <= 1"), Ok(0));
        assert_eq!(ev("-1 > -2"), Ok(1));
        assert_eq!(ev("4 >= 4"), Ok(1));
        assert_eq!(ev("1 << 4 > 8"), Ok(1)); // shifts aren't taken for comparisons
        assert_eq!(ev("$100 >> 4 < $20"), Ok(1));
        assert_eq!(ev("(2 + 3) * 4"), Ok(20));
        assert_eq!(ev("1 << 4 | 1"), Ok(0x11));
        assert_eq!(ev("%1010 ^ $F"), Ok(5));
        assert_eq!(ev("'A'"), Ok(65));
        assert_eq!(ev("-1"), Ok(-1));
        assert_eq!(ev("hi(screen)"), Ok(0x40));
        assert_eq!(ev("lo(screen + 8000)"), Ok(0xA0));
        assert_eq!(ev("bank(screen)"), Ok(0x21));
        assert_eq!(ev("$ + 3"), Ok(0x4023));
        assert_eq!(ev("10 % 3"), Ok(1));
        assert_eq!(ev("later"), Err(EvalError::Unresolved("later".into())));
        assert!(ev("1 +").is_err());
        assert!(ev("1 / 0").is_err());
    }

    #[test]
    fn hex_digits_only_for_a_lone_literal() {
        assert_eq!(parse("$45").unwrap().hex_digits(), Some(2));
        assert_eq!(parse("$0045").unwrap().hex_digits(), Some(4));
        assert_eq!(parse("$45 + 0").unwrap().hex_digits(), None);
    }
}
