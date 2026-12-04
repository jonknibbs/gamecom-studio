//! The open BIOS (`bios/bios.s`, phase 8), embedded so Play works without the user's BIOS
//! dumps. It runs studio games in the emulator; real hardware keeps its own BIOS.
//! docs/bios.md.

/// The BIOS source.
pub const SOURCE: &str = include_str!("../../../bios/bios.s");

/// Sizes of the two images, as the emulator loads them.
pub const INTERNAL_SIZE: usize = 0x1000;
pub const KERNEL_SIZE: usize = 0x4_0000;

/// The two images: the 4 KiB internal ROM and the 256 KiB kernel. Unused bytes are `FF`.
pub struct Images {
    pub internal: Vec<u8>,
    pub kernel: Vec<u8>,
}

/// Assemble the open BIOS.
pub fn images() -> Images {
    let no_files = |n: &str| Err(format!("the open BIOS includes no files ({n})"));
    let out = gc_asm::assemble("bios.s", SOURCE, &no_files)
        .unwrap_or_else(|e| panic!("the open BIOS doesn't assemble: {}", e[0]));
    let mut kernel = vec![0xFF; KERNEL_SIZE];
    for (i, (&b, &used)) in out.image.iter().zip(&out.used).enumerate() {
        if used {
            kernel[i] = b;
        }
    }
    Images { internal: out.internal, kernel }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_images_have_the_emulators_sizes() {
        let b = images();
        assert_eq!(b.internal.len(), INTERNAL_SIZE);
        assert_eq!(b.kernel.len(), KERNEL_SIZE);
        // Carts jump to three fixed addresses in kernel bank 2 (offset 4000, mapped at 2000).
        for at in [0x20F1, 0x2142, 0x22FA] {
            assert_ne!(b.kernel[0x4000 + at - 0x2000], 0xFF, "code at {at:04X}");
        }
    }
}
