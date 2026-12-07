//! Game.com cartridge header: parse, verify and write.
//!
//! Layout and both security checks follow simontime/gcdocs `cart.md`:
//!
//! | Off  | Size | Field |
//! |------|------|-------|
//! | 0x00 | 1 | unknown (kernel ignores it; 0 for homebrew) |
//! | 0x01 | 1 | entry bank (8 KiB banks) |
//! | 0x02 | 2 | entry address, big-endian, MMU2-relative (usually 0x4020) |
//! | 0x04 | 1 | flags (slot 1, slot 2, data-only, compressed icon) |
//! | 0x05 | 9 | "TigerDMGC" |
//! | 0x0E | 1 | icon bank (0 = none) |
//! | 0x0F | 2 | icon x,y (uncompressed) or MMU3-relative address (compressed) |
//! | 0x11 | 9 | program name |
//! | 0x1A | 2 | program id, big-endian (0 = no save) |
//! | 0x1C | 1 | checksum = (id_hi + id_lo) ^ 0xA5 |
//! | 0x1D | 3 | padding |

use std::fmt;

pub const HEADER_LEN: usize = 0x20;
pub const MAGIC: &[u8; 9] = b"TigerDMGC";
/// File offsets where the header can sit: 0, or after the 256 KiB gap of a 2 MiB image.
pub const HEADER_FILE_OFFSETS: [usize; 2] = [0x0, 0x4_0000];

pub mod flags {
    pub const SLOT1: u8 = 1 << 0;
    pub const SLOT2: u8 = 1 << 1;
    pub const DATA_ONLY: u8 = 1 << 2;
    pub const COMPRESSED_ICON: u8 = 1 << 3;
}

/// Security check 2: for `checksum & 0xF`, the three ROM bytes at these
/// header-relative offsets must sum (mod 256) to 0x5A.
pub const ROM_CHECK_TABLE: [[u16; 3]; 16] = [
    [0x33E4, 0x5757, 0x6666],
    [0x1245, 0x3505, 0x4707],
    [0x2267, 0x635A, 0x7ABC],
    [0x1AC2, 0x36BB, 0x84E3],
    [0x4F27, 0x56E1, 0x7FDB],
    [0x08A7, 0x6B41, 0x5673],
    [0x0245, 0x33BE, 0x8B6F],
    [0x1743, 0x5F7E, 0x6376],
    [0x2875, 0x3764, 0x4FD0],
    [0x230F, 0x44E7, 0x67B1],
    [0x2209, 0x34F1, 0x3AA8],
    [0x200D, 0x33C9, 0x63EC],
    [0x39A7, 0x5F4B, 0x6078],
    [0x1327, 0x224C, 0x7086],
    [0x2903, 0x4F72, 0x6600],
    [0x1108, 0x3ABB, 0x590A],
];
pub const ROM_CHECK_SUM: u8 = 0x5A;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Icon {
    None,
    /// Uncompressed: 64x64 at (x, y) inside a 256x256 image bank (16 KiB, = memory bank 2N).
    Image { image_bank: u8, x: u8, y: u8 },
    /// RLE-compressed: memory bank plus MMU3-relative address (0x6000-0x7FFF).
    Rle { bank: u8, addr: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub unknown0: u8,
    pub entry_bank: u8,
    pub entry_addr: u16,
    pub flags: u8,
    pub icon: Icon,
    /// Up to 9 bytes, space padded on write.
    pub name: [u8; 9],
    pub program_id: u16,
    pub checksum: u8,
}

pub fn checksum_for(program_id: u16) -> u8 {
    let [hi, lo] = program_id.to_be_bytes();
    hi.wrapping_add(lo) ^ 0xA5
}

impl Header {
    pub fn parse(raw: &[u8]) -> Option<Self> {
        let raw: &[u8; HEADER_LEN] = raw.get(..HEADER_LEN)?.try_into().ok()?;
        if &raw[5..14] != MAGIC {
            return None;
        }
        let flags = raw[4];
        let icon = match (raw[0x0E], flags & flags::COMPRESSED_ICON != 0) {
            (0, _) => Icon::None,
            (bank, true) => Icon::Rle {
                bank,
                addr: u16::from_be_bytes([raw[0x0F], raw[0x10]]),
            },
            (image_bank, false) => Icon::Image {
                image_bank,
                x: raw[0x0F],
                y: raw[0x10],
            },
        };
        Some(Header {
            unknown0: raw[0],
            entry_bank: raw[1],
            entry_addr: u16::from_be_bytes([raw[2], raw[3]]),
            flags,
            icon,
            name: raw[0x11..0x1A].try_into().unwrap(),
            program_id: u16::from_be_bytes([raw[0x1A], raw[0x1B]]),
            checksum: raw[0x1C],
        })
    }

    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut b = [0u8; HEADER_LEN];
        b[0] = self.unknown0;
        b[1] = self.entry_bank;
        b[2..4].copy_from_slice(&self.entry_addr.to_be_bytes());
        b[4] = self.flags;
        b[5..14].copy_from_slice(MAGIC);
        match self.icon {
            Icon::None => {}
            Icon::Image { image_bank, x, y } => {
                b[0x0E] = image_bank;
                b[0x0F] = x;
                b[0x10] = y;
            }
            Icon::Rle { bank, addr } => {
                b[0x0E] = bank;
                b[0x0F..0x11].copy_from_slice(&addr.to_be_bytes());
            }
        }
        b[0x11..0x1A].copy_from_slice(&self.name);
        b[0x1A..0x1C].copy_from_slice(&self.program_id.to_be_bytes());
        b[0x1C] = self.checksum;
        b
    }

    pub fn name_str(&self) -> String {
        self.name
            .iter()
            .map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { '.' })
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    pub fn checksum_ok(&self) -> bool {
        self.checksum == checksum_for(self.program_id)
    }
}

/// A header found in a cartridge image, with where it was found.
#[derive(Debug, Clone)]
pub struct Located {
    pub file_offset: usize,
    pub header: Header,
}

pub fn find_header(image: &[u8]) -> Option<Located> {
    HEADER_FILE_OFFSETS.iter().find_map(|&o| {
        Some(Located {
            file_offset: o,
            header: Header::parse(image.get(o..)?)?,
        })
    })
}

/// The three bytes security check 2 reads, as (header-relative offset, value).
pub fn rom_check_bytes(image: &[u8], header_offset: usize, checksum: u8) -> [(u16, Option<u8>); 3] {
    ROM_CHECK_TABLE[(checksum & 0xF) as usize]
        .map(|a| (a, image.get(header_offset + a as usize).copied()))
}

pub fn rom_check_ok(image: &[u8], header_offset: usize, checksum: u8) -> bool {
    let bytes = rom_check_bytes(image, header_offset, checksum);
    bytes.iter().all(|(_, v)| v.is_some())
        && bytes.iter().fold(0u8, |s, (_, v)| s.wrapping_add(v.unwrap())) == ROM_CHECK_SUM
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    NoHeader,
    BadChecksum { stored: u8, expected: u8 },
    RomCheckFailed { sum: u8 },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NoHeader => write!(f, "no TigerDMGC header at 0x0 or 0x40000"),
            Problem::BadChecksum { stored, expected } => {
                write!(f, "checksum byte {stored:02X}, expected {expected:02X}")
            }
            Problem::RomCheckFailed { sum } => {
                write!(f, "ROM check bytes sum to {sum:02X}, expected {ROM_CHECK_SUM:02X}")
            }
        }
    }
}

/// Run both security checks the kernel performs before launching a cart.
pub fn verify(image: &[u8]) -> Result<Located, Problem> {
    let loc = find_header(image).ok_or(Problem::NoHeader)?;
    let h = &loc.header;
    if !h.checksum_ok() {
        return Err(Problem::BadChecksum {
            stored: h.checksum,
            expected: checksum_for(h.program_id),
        });
    }
    if !rom_check_ok(image, loc.file_offset, h.checksum) {
        let sum = rom_check_bytes(image, loc.file_offset, h.checksum)
            .iter()
            .fold(0u8, |s, (_, v)| s.wrapping_add(v.unwrap_or(0)));
        return Err(Problem::RomCheckFailed { sum });
    }
    Ok(loc)
}

/// Byte used for unused ROM space (erased flash).
pub const FILL: u8 = 0xFF;

/// Image sizes a packed cart can have. These are real chip sizes and all load in the emulator.
///
/// The cart is addressed in 8 KiB banks, bank `b` at `b * 0x2000` modulo the image size (a
/// smaller chip repeats through the 2 MiB space). The header and entry are in bank `$20`,
/// so the header is at file offset `0x40000` in every size but 256K, where that wraps to 0.
/// Real 1M and 2M carts do this too (Frogger, 1M); the real 512K carts (Wheel of Fortune)
/// keep the header at 0 and enter in bank `$40`, so 512K this way rests on the emulator
/// alone until it's run on hardware. Banks past the end of the image wrap to its start, so the whole image is usable
/// from bank `$20` up, except in 2M, whose first 256 KiB only kernel banks would reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipSize {
    K256,
    K512,
    M1,
    M2,
}

impl ChipSize {
    pub fn bytes(self) -> usize {
        match self {
            ChipSize::K256 => 0x4_0000,
            ChipSize::K512 => 0x8_0000,
            ChipSize::M1 => 0x10_0000,
            ChipSize::M2 => 0x20_0000,
        }
    }

    /// File offset of the header: bank `$20`'s.
    pub fn header_offset(self) -> usize {
        0x4_0000 % self.bytes()
    }

    /// Bytes available for the body after the header: banks `$20`-`$FF` (1.75 MiB) or the
    /// whole image, whichever is smaller.
    pub fn capacity(self) -> usize {
        self.bytes().min(0x1C_0000) - HEADER_LEN
    }

    /// File offset of header-relative offset `o` (bank `$20` + `o`).
    pub fn file_offset(self, o: usize) -> usize {
        (self.header_offset() + o) % self.bytes()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    TooLarge { body: usize, capacity: usize },
    /// All three security-check-2 bytes are in use, so none can be adjusted.
    /// Pick another program id (it selects the table row) or leave one of these offsets free.
    CheckBytesInBody { offsets: [u16; 3] },
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::TooLarge { body, capacity } => {
                write!(f, "body is {body} bytes, the chip holds {capacity}")
            }
            PackError::CheckBytesInBody { offsets } => write!(
                f,
                "security check bytes at {:04X}, {:04X}, {:04X} are all in use; \
                 choose another program id or leave one free",
                offsets[0], offsets[1], offsets[2]
            ),
        }
    }
}

/// Build a cart image: `body` follows the header (so body byte 0 is CPU `4020` when the
/// entry bank is mapped at MMU2), the rest is filled with [`FILL`], the header checksum is
/// computed from the program id, and one security-check-2 byte past the body is set so the
/// check passes.
pub fn pack(header: &Header, body: &[u8], size: ChipSize) -> Result<Vec<u8>, PackError> {
    let end = HEADER_LEN + body.len();
    pack_with(header, body, size, |o| o >= end)
}

/// As [`pack`], but `is_free(offset)` says which header-relative offsets the program does
/// not use, so the security-check-2 byte can go in a gap inside the body.
pub fn pack_with(
    header: &Header,
    body: &[u8],
    size: ChipSize,
    is_free: impl Fn(usize) -> bool,
) -> Result<Vec<u8>, PackError> {
    if body.len() > size.capacity() {
        return Err(PackError::TooLarge { body: body.len(), capacity: size.capacity() });
    }
    let mut header = header.clone();
    header.checksum = checksum_for(header.program_id);

    let base = size.header_offset();
    let mut image = vec![FILL; size.bytes()];
    image[base..base + HEADER_LEN].copy_from_slice(&header.to_bytes());
    for (i, &b) in body.iter().enumerate() {
        image[size.file_offset(HEADER_LEN + i)] = b;
    }

    let offsets = ROM_CHECK_TABLE[(header.checksum & 0xF) as usize];
    let fix = *offsets
        .iter()
        .rev()
        .find(|&&o| is_free(o as usize))
        .ok_or(PackError::CheckBytesInBody { offsets })?;
    let others = offsets
        .iter()
        .filter(|&&o| o != fix)
        .fold(0u8, |s, &o| s.wrapping_add(image[base + o as usize]));
    image[base + fix as usize] = ROM_CHECK_SUM.wrapping_sub(others);

    debug_assert!(verify(&image).is_ok());
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello_header(program_id: u16) -> Header {
        Header {
            unknown0: 0,
            entry_bank: 0x20,
            entry_addr: 0x4020,
            flags: flags::SLOT1 | flags::SLOT2,
            icon: Icon::None,
            name: *b"HELLO    ",
            program_id,
            checksum: 0,
        }
    }

    #[test]
    fn pack_passes_both_checks_for_every_table_row() {
        // Program ids 0x00A5 + n give checksum n (low byte sum ^ A5), so this covers each row.
        for row in 0..16u16 {
            let id = row ^ 0xA5;
            for size in [ChipSize::K256, ChipSize::K512, ChipSize::M1, ChipSize::M2] {
                let body = [0x12u8; 0x1000];
                let image = pack(&hello_header(id), &body, size).unwrap();
                assert_eq!(image.len(), size.bytes());
                let loc = verify(&image).unwrap();
                assert_eq!(loc.file_offset, size.header_offset());
                assert_eq!(loc.header.checksum & 0xF, row as u8);
                let b = size.header_offset() + HEADER_LEN;
                assert_eq!(&image[b..b + body.len()], &body);
            }
        }
    }

    #[test]
    fn the_body_is_where_the_cpu_banks_find_it() {
        // Bank b is b * 0x2000 in the 2 MiB cart space, which a smaller image repeats through.
        let cpu = |image: &[u8], bank: usize, i: usize| image[(bank * 0x2000 + i) % image.len()];
        for size in [ChipSize::K256, ChipSize::K512, ChipSize::M1, ChipSize::M2] {
            let body: Vec<u8> = (0..size.capacity()).map(|i| (i / 0x2000) as u8 ^ i as u8).collect();
            let image = pack_with(&hello_header(0x77), &body, size, |_| true).unwrap();
            assert_eq!(&image[size.header_offset() + 5..][..9], MAGIC);
            for k in [0, 1, size.capacity() / 0x2000 - 1] {
                // Skip the security-check byte, which may be in the body.
                let ok = (0..0x2000).filter(|&i| k > 0 || i >= HEADER_LEN).filter(|&i| cpu(&image, 0x20 + k, i) == body[k * 0x2000 + i - HEADER_LEN]).count();
                assert!(ok >= 0x2000 - HEADER_LEN - 1, "{size:?} bank {k}: {ok}");
            }
        }
    }

    #[test]
    fn pack_with_uses_a_gap_in_the_body() {
        // Program id 0: checksum A5, row 5 = 08A7, 6B41, 5673. Only 08A7 is free.
        let body = vec![0x11u8; 0x8000];
        let image = pack_with(&hello_header(0), &body, ChipSize::K256, |o| o == 0x08A7).unwrap();
        verify(&image).unwrap();
        assert_ne!(image[0x08A7], 0x11);
        assert_eq!(image[0x5673], 0x11);
    }

    #[test]
    fn pack_refuses_when_no_check_byte_is_free() {
        let body = vec![0u8; 0x9000];
        assert!(matches!(
            pack(&hello_header(0), &body, ChipSize::K256),
            Err(PackError::CheckBytesInBody { .. })
        ));
        let body = vec![0u8; ChipSize::K256.capacity() + 1];
        assert!(matches!(
            pack(&hello_header(0), &body, ChipSize::K256),
            Err(PackError::TooLarge { .. })
        ));
    }

    #[test]
    fn header_round_trips() {
        let h = Header {
            unknown0: 0,
            entry_bank: 0x20,
            entry_addr: 0x4020,
            flags: flags::SLOT1 | flags::SLOT2,
            icon: Icon::Image { image_bank: 0x11, x: 0, y: 64 },
            name: *b"HELLO    ",
            program_id: 0x1234,
            checksum: checksum_for(0x1234),
        };
        let b = h.to_bytes();
        assert_eq!(Header::parse(&b), Some(h.clone()));
        assert!(h.checksum_ok());
        assert_eq!(h.name_str(), "HELLO");
    }

    #[test]
    fn checksum_matches_doc_formula() {
        assert_eq!(checksum_for(0x0000), 0xA5);
        assert_eq!(checksum_for(0x0102), 0x03 ^ 0xA5);
        assert_eq!(checksum_for(0xFF02), 0x01 ^ 0xA5);
    }
}
