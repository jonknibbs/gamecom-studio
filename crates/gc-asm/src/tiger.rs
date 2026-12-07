//! Tiger's ASM8521 dialect, as homebrew sources written for the SDK's assembler use it,
//! translated line by line into this assembler's syntax ([`crate::assemble_tiger`]).
//!
//! What it covers comes from public descriptions of the dialect and from open-source
//! homebrew written in it, never from the SDK's tools:
//!
//! | Tiger | Here |
//! |---|---|
//! | `Label` at column 0, with or without `:` | `label:` |
//! | `name equ 12`, `name set 12` | `name = 12` |
//! | `org`, `db`/`defb`, `dw`/`defw`, `ds`/`defs`, `align`, `end` | `.org`, `.db`, ... |
//! | `dm 'text'` (`defm`) | `.db "text"` |
//! | `include dir/file.inc`, `incbin file.bin` | `.include "dir/file.inc"`, ... |
//! | `program`, `data` | `.program`, `.data`: two location counters |
//! | `if` / `else` / `endif`, `error text` | `.if`, ..., `.error "text"` |
//! | `0FFh`, `1010b`, `0x12` | `$FF`, `%1010`, `$12` |
//! | `.gt. .lt. .ge. .le. .eq. .ne.` | `> < >= <= == !=` |
//! | `.and. .or. .xor. .not. .shl. .shr. .mod.` | `& \| ^ ~ << >> %` |
//! | `(rr2)`, `[rr2]` (indirect) | `@rr2` |
//! | `eq`, `ne`, `ult`, `uge` (conditions) | the same ([`crate::operand::COND_ALIASES`]) |
//! | `title`, `type`, `list`, `nlist`, `page`, `global`, `public`, `extern` | ignored |
//!
//! Labels and constants are case-sensitive, as the sources expect (`waitloop` and
//! `waitLoop` can both exist); mnemonics, registers, conditions and directives are not.
//! One difference remains: Tiger evaluates expressions strictly left to right,
//! with no precedence, and here `*` and `/` bind tighter than `+` and `-` as usual.
//! Parenthesise expressions that mix them. The source writes the cart header at `4000`.

/// Words that start a statement, so a bare word at column 0 is not taken for a label.
const KEYWORDS: &[&str] = &[
    "org", "db", "defb", "dw", "defw", "ds", "defs", "dm", "defm", "align", "end", "include",
    "incbin", "program", "data", "if", "else", "endif", "error", "title", "type", "list",
    "nlist", "page", "global", "public", "extern", "macro", "endm",
];

/// Tiger directives and the native ones they become.
const DIRECTIVES: &[(&str, &str)] = &[
    ("org", ".org"), ("db", ".db"), ("defb", ".db"), ("dw", ".dw"), ("defw", ".dw"),
    ("ds", ".ds"), ("defs", ".ds"), ("dm", ".db"), ("defm", ".db"), ("align", ".align"),
    ("end", ".end"), ("program", ".program"), ("data", ".data"), ("if", ".if"),
    ("else", ".else"), ("endif", ".endif"),
];

/// Directives dropped: listing control and linker visibility.
const IGNORED: &[&str] = &["title", "type", "list", "nlist", "page", "global", "public", "extern"];

/// Dotted operators.
const OPERATORS: &[(&str, &str)] = &[
    (".gt.", ">"), (".lt.", "<"), (".ge.", ">="), (".le.", "<="), (".eq.", "=="),
    (".ne.", "!="), (".and.", "&"), (".or.", "|"), (".xor.", "^"), (".not.", "~"),
    (".shl.", "<<"), (".shr.", ">>"), (".mod.", "%"),
];

/// One line of Tiger source in this assembler's syntax.
pub fn line(raw: &str) -> String {
    let (code, comment) = split_comment(raw);
    let mut out = String::new();
    let mut rest = code;
    // A label: a word at column 0, with or without a colon.
    if rest.starts_with(crate::expr::is_ident_start) {
        let end = rest.find(|c| !crate::expr::is_ident(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        if !KEYWORDS.contains(&word.to_ascii_lowercase().as_str()) || rest[end..].starts_with(':') {
            let after = rest[end..].strip_prefix(':').unwrap_or(&rest[end..]);
            // `name equ value` / `name set value`
            let t = after.trim_start();
            if let Some((kw, value)) = t.split_once(char::is_whitespace)
                && matches!(kw.to_ascii_lowercase().as_str(), "equ" | "set")
            {
                return format!("{word} = {}{comment}", expr(value.trim()));
            }
            out.push_str(word);
            out.push(':');
            rest = after;
        }
    }
    let t = rest.trim();
    if t.is_empty() {
        return format!("{out}{comment}");
    }
    let (word, args) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
    let (word, args) = (word.to_ascii_lowercase(), args.trim());
    out.push(' ');
    if IGNORED.contains(&word.as_str()) {
        return format!("{}{comment}", out.trim_end());
    }
    match word.as_str() {
        "include" | "incbin" => out.push_str(&format!(".{word} \"{}\"", args.trim_matches(['"', '\'']))),
        "error" => out.push_str(&format!(".error \"{}\"", args.replace(['"', '\\'], ""))),
        _ => match DIRECTIVES.iter().find(|(t, _)| *t == word) {
            Some((_, native)) => out.push_str(&format!("{native} {}", operands(args))),
            None => out.push_str(&format!("{word} {}", operands(args))),
        },
    }
    format!("{}{comment}", out.trim_end())
}

/// The code and its `;` comment, if any.
fn split_comment(s: &str) -> (&str, &str) {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, ';') => return (&s[..i], &s[i..]),
            _ => {}
        }
    }
    (s, "")
}

/// An operand list: each operand's indirect brackets, then its expression.
fn operands(args: &str) -> String {
    let mut out = Vec::new();
    let (mut cur, mut quote, mut depth) = (String::new(), None, 0);
    for c in args.chars() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(operand(cur.trim()));
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(operand(cur.trim()));
    }
    out.join(", ")
}

fn operand(op: &str) -> String {
    let op = op.replace('[', "(").replace(']', ")");
    // `(rN)` / `(rrN)` on its own is indirect; `(rN)+`, `-(rN)` and `n(rN)` stay.
    if let Some(inner) = op.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
        && is_register(inner.trim())
    {
        return format!("@{}", inner.trim().to_ascii_lowercase());
    }
    expr(&op)
}

fn is_register(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    let digits = s.strip_prefix("rr").or_else(|| s.strip_prefix('r'));
    digits.is_some_and(|d| !d.is_empty() && d.len() <= 2 && d.bytes().all(|b| b.is_ascii_digit()))
}

/// An expression: Tiger numbers and dotted operators to ours, and strings of more than one character in double quotes.
fn expr(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c == '\'' || c == '"' {
            let close = rest[1..].find(c).map_or(rest.len(), |i| i + 2);
            let inner = &rest[1..close.saturating_sub(1).max(1)];
            if c == '\'' && inner.chars().count() == 1 {
                out.push_str(&rest[..close]);
            } else {
                out.push('"');
                out.push_str(&inner.replace('\\', "\\\\").replace('"', "\\\""));
                out.push('"');
            }
            rest = &rest[close..];
        } else if c == '.'
            && let Some((dotted, native)) = OPERATORS.iter().find(|(d, _)| rest.len() >= d.len() && rest[..d.len()].eq_ignore_ascii_case(d))
        {
            out.push_str(native);
            rest = &rest[dotted.len()..];
        } else if c.is_ascii_digit() {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
            out.push_str(&number(&rest[..end]));
            rest = &rest[end..];
        } else if crate::expr::is_ident_start(c) {
            let end = rest.find(|c| !crate::expr::is_ident(c)).unwrap_or(rest.len());
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// `0FFh` → `$FF`, `1010b` → `%1010`, `0x12` → `$12`; decimal stays. Hex is written with 2
/// digits when the value fits a byte and 4 when it fits a word, since the digit count is
/// what tells a zero-page address from a 16-bit one here, and Tiger goes by the value.
fn number(n: &str) -> String {
    let l = n.to_ascii_lowercase();
    let hex = l.strip_suffix('h').filter(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit())).or_else(|| l.strip_prefix("0x"));
    if let Some(hex) = hex {
        return match u32::from_str_radix(hex, 16) {
            Ok(v @ 0..=0xFF) => format!("${v:02X}"),
            Ok(v @ 0..=0xFFFF) => format!("${v:04X}"),
            _ => format!("${hex}"),
        };
    }
    if let Some(bin) = l.strip_suffix('b')
        && !bin.is_empty()
        && bin.bytes().all(|b| b == b'0' || b == b'1')
    {
        return format!("%{bin}");
    }
    n.to_owned()
}

#[cfg(test)]
mod tests {
    use super::line;

    #[test]
    fn lines_translate() {
        for (tiger, native) in [
            ("EntryPoint:", "EntryPoint:"),
            ("Loop\tdec r0", "Loop: dec r0"),
            ("fadeStep\tdefs\t1\t; fading", "fadeStep: .ds 1; fading"),
            ("inputUp\t\tequ\t001h\t; up", "inputUp = $01; up"),
            ("count SET 3", "count = 3"),
            ("\t\torg\t4000h", " .org $4000"),
            ("\t\torg\t0BEh", " .org $BE"),
            ("\tdb 00000011b", " .db %00000011"),
            ("\tdm      'TigerDMGC'", " .db \"TigerDMGC\""),
            ("\tdb 'A', 0x41", " .db 'A', $41"),
            ("\tinclude source/EQUATES.INC\t\t; Equates", " .include \"source/EQUATES.INC\"; Equates"),
            ("\ttitle   Tetris", ""),
            ("\tglobal Game_FadeIn", ""),
            ("\t\tprogram\t", " .program"),
            ("    if      chk_FF .gt. 0FFh", " .if chk_FF > $FF"),
            ("    error \tToo much data", " .error \"Too much data\""),
            ("\tendif", " .endif"),
            ("\tend", " .end"),
            ("\tbr      eq,GameInit\t\t; if so", " br eq, GameInit; if so"),
            ("\tmov\tr0,\t0(rr2)", " mov r0, 0(rr2)"),
            ("\tmov\t(rr2)+,r0", " mov (rr2)+, r0"),
            ("\tmov\tr1,-1(rr4)", " mov r1, -1(rr4)"),
            ("\tmov\tr0,(rr2)", " mov r0, @rr2"),
            ("\tmov\t[R4],r0", " mov @r4, r0"),
            ("\tmov\tfadeStep,#255", " mov fadeStep, #255"),
            ("\tmov\tr0,#(X .shl. 2) .or. 1", " mov r0, #(X << 2) | 1"),
        ] {
            assert_eq!(line(tiger), native, "{tiger:?}");
        }
    }
}
