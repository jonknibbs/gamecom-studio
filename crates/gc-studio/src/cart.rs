//! Assembler output → cart image (gc-asm + gc-pack).

use gc_asm::Output;
use gc_pack::{ChipSize, HEADER_LEN, Header, Icon, flags};

const SIZES: [ChipSize; 4] = [ChipSize::K256, ChipSize::K512, ChipSize::M1, ChipSize::M2];

/// Pack an assembled program into a cart image, using its `.title`, `.program_id`,
/// `.chip` and `.entry` settings.
pub fn cart(out: &Output) -> Result<Vec<u8>, String> {
    cart_with_icon(out, Icon::None)
}

/// As [`cart`], with a menu icon.
pub fn cart_with_icon(out: &Output, icon: Icon) -> Result<Vec<u8>, String> {
    let c = &out.cart;
    let title = c.title.as_deref().ok_or("missing .title")?;
    let mut name = *b"         ";
    name[..title.len()].copy_from_slice(title.as_bytes());
    let (entry_bank, entry_addr) = c.entry.unwrap_or((0x20, 0x4020));
    if !(0x4000..0x6000).contains(&entry_addr) {
        // The BIOS maps the entry bank at MMU2 and calls the entry address there.
        return Err(format!("entry ${entry_addr:04X} is not in the MMU2 window (4000-5FFF)"));
    }
    let body_len = out.image.len().saturating_sub(HEADER_LEN);
    let size = match c.chip {
        Some(bytes) => *SIZES.iter().find(|s| s.bytes() == bytes).ok_or("bad .chip size")?,
        None => *SIZES
            .iter()
            .find(|s| s.capacity() >= body_len)
            .ok_or_else(|| format!("{body_len} bytes is more than a 2 MiB cart holds"))?,
    };
    let header = Header {
        unknown0: 0,
        entry_bank,
        entry_addr,
        flags: flags::SLOT1 | flags::SLOT2,
        icon,
        name,
        program_id: c.program_id.unwrap_or(0),
        checksum: 0, // computed by pack
    };
    let body: Vec<u8> = (HEADER_LEN..out.image.len())
        .map(|o| if out.used[o] { out.image[o] } else { gc_pack::FILL })
        .collect();
    let is_free = |o: usize| !out.used.get(o).copied().unwrap_or(false);
    gc_pack::pack_with(&header, &body, size, is_free).map_err(|e| e.to_string())
}

/// Symbol file: one label per line, `BB:AAAA name` in a cart bank or `--:AAAA name` elsewhere.
pub fn symbol_file(out: &Output) -> String {
    let mut s = String::new();
    for (name, sym) in out.symbols.iter().filter(|(_, s)| s.label) {
        let bank = sym.bank.map_or("--".to_owned(), |b| format!("{b:02X}"));
        s.push_str(&format!("{bank}:{:04X} {name}\n", sym.value));
    }
    s
}
