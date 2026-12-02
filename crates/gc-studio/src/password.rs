//! Passwords: the variables listed in project.json's `save.password`, as a short string of
//! characters (docs/engine.md, Passwords). This is the engine's scheme (engine/save.s, PWSHOW
//! and PWENTER), for the compiler's sizes, the tests and the editor.
//!
//! The bytes: a checksum, then the variables packed as a save packs them (low bit first; a
//! flag 1 bit, a number its width, stored minus its minimum). The checksum is the program
//! id's two bytes, the layout version and the packed bytes added up, XOR `$5A`; the packed
//! bytes are then XORed with a stream that starts from it (k = 5k + `$3B`), so one changed
//! value changes the whole password. Every 5 bits, low bit first, is a character of
//! [`ALPHABET`].

/// 32 characters that can't be mistaken for one another (no I, O, 0 or 1).
pub const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// The longest password, in characters, and its bytes (the checksum included).
pub const MAX_CHARS: usize = 20;
pub const MAX_BYTES: usize = MAX_CHARS * 5 / 8;
/// The most bits of variables a password holds.
pub const MAX_BITS: usize = (MAX_BYTES - 1) * 8;

/// Bytes for `bits` of variables: the checksum and at least one packed byte.
pub fn bytes_for(bits: usize) -> usize {
    1 + bits.div_ceil(8).max(1)
}

/// Characters for that many bytes.
pub fn chars_for(bytes: usize) -> usize {
    (bytes * 8).div_ceil(5)
}

fn checksum(id: u16, version: u8, packed: &[u8]) -> u8 {
    let [hi, lo] = id.to_be_bytes();
    packed.iter().fold(hi.wrapping_add(lo).wrapping_add(version), |s, &b| s.wrapping_add(b)) ^ 0x5A
}

fn whiten(buf: &mut [u8]) {
    let mut k = buf[0];
    for b in &mut buf[1..] {
        k = k.wrapping_mul(5).wrapping_add(0x3B);
        *b ^= k;
    }
}

/// The password for these values: (width, value already minus the minimum) each.
pub fn encode(id: u16, version: u8, values: &[(u8, u16)]) -> String {
    let bits: usize = values.iter().map(|v| v.0 as usize).sum();
    let bytes = bytes_for(bits);
    let mut buf = vec![0u8; bytes + 1];
    let mut at = 8;
    for &(w, v) in values {
        for i in 0..w as usize {
            if v >> i & 1 == 1 {
                buf[at / 8] |= 1 << (at % 8);
            }
            at += 1;
        }
    }
    buf[0] = checksum(id, version, &buf[1..bytes]);
    whiten(&mut buf[..bytes]);
    (0..chars_for(bytes))
        .map(|j| {
            let sym = (0..5).fold(0usize, |s, i| s | ((buf[(5 * j + i) / 8] >> ((5 * j + i) % 8) & 1) as usize) << i);
            ALPHABET[sym] as char
        })
        .collect()
}

/// The values in a password (spaces ignored, lower case read as upper case), or None if it
/// isn't one for this layout.
pub fn decode(id: u16, version: u8, widths: &[u8], text: &str) -> Option<Vec<u16>> {
    let bits: usize = widths.iter().map(|&w| w as usize).sum();
    let bytes = bytes_for(bits);
    let syms: Vec<usize> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| ALPHABET.iter().position(|&a| a as char == c.to_ascii_uppercase()))
        .collect::<Option<_>>()?;
    if syms.len() != chars_for(bytes) {
        return None;
    }
    let mut buf = vec![0u8; bytes + 1];
    for (j, s) in syms.iter().enumerate() {
        for i in 0..5 {
            if s >> i & 1 == 1 {
                buf[(5 * j + i) / 8] |= 1 << ((5 * j + i) % 8);
            }
        }
    }
    whiten(&mut buf[..bytes]);
    if checksum(id, version, &buf[1..bytes]) != buf[0] {
        return None;
    }
    let mut at = 8;
    Some(
        widths
            .iter()
            .map(|&w| {
                let v = (0..w as usize).fold(0u16, |v, i| v | ((buf[(at + i) / 8] >> ((at + i) % 8) & 1) as u16) << i);
                at += w as usize;
                v
            })
            .collect(),
    )
}

/// The password grouped as the engine shows it: fours, a space between.
pub fn grouped(p: &str) -> String {
    p.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(MAX_BYTES, 12);
        assert_eq!(MAX_BITS, 88);
        assert_eq!((bytes_for(0), chars_for(bytes_for(0))), (2, 4));
        assert_eq!((bytes_for(9), chars_for(bytes_for(9))), (3, 5));
        assert_eq!(chars_for(bytes_for(MAX_BITS)), MAX_CHARS);
    }

    #[test]
    fn values_come_back_and_mistakes_are_caught() {
        let values = [(1, 1), (16, 1234), (7, 99), (1, 0)];
        let widths: Vec<u8> = values.iter().map(|v| v.0).collect();
        let p = encode(0x1234, 3, &values);
        assert_eq!(p.len(), 8, "25 bits: 4 packed bytes and the checksum");
        assert!(p.bytes().all(|c| ALPHABET.contains(&c)));
        let back = decode(0x1234, 3, &widths, &grouped(&p).to_lowercase()).unwrap();
        assert_eq!(back, [1, 1234, 99, 0]);
        // Another game, another layout, a changed character: not a password.
        assert!(decode(0x1235, 3, &widths, &p).is_none());
        assert!(decode(0x1234, 4, &widths, &p).is_none());
        let mut wrong = 0;
        for i in 0..p.len() {
            for &c in ALPHABET {
                let mut q = p.clone().into_bytes();
                if q[i] != c {
                    q[i] = c;
                    wrong += decode(0x1234, 3, &widths, &String::from_utf8(q).unwrap()).is_some() as usize;
                }
            }
        }
        assert!(wrong <= 2, "one wrong character is nearly always caught: {wrong} of {} got through", 31 * p.len());
        assert!(decode(0x1234, 3, &widths, "ABC").is_none());
        assert!(decode(0x1234, 3, &widths, "ABCDEFG1").is_none(), "not in the alphabet");
    }

    #[test]
    fn a_changed_value_changes_the_whole_password() {
        let a = encode(1, 1, &[(16, 100)]);
        let b = encode(1, 1, &[(16, 101)]);
        let same = a.chars().zip(b.chars()).filter(|(x, y)| x == y).count();
        assert!(same <= 2, "{a} {b}");
    }
}
