//! WASM bindings for the web editor (phase 5): the studio compiler and the emulator.
//!
//! Plain types only (strings, byte arrays, numbers), so the same functions are tested
//! natively. The editor's TypeScript wraps them (`editor/src/wasm.ts`).

use std::collections::BTreeMap;

use wasm_bindgen::prelude::*;

/// Project files the editor hands over, then built.
#[wasm_bindgen]
#[derive(Default)]
pub struct Project {
    files: BTreeMap<String, Vec<u8>>,
}

#[wasm_bindgen]
impl Project {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Project {
        Project::default()
    }

    /// Add or replace a file, by its project-relative path.
    pub fn add(&mut self, path: String, data: Vec<u8>) {
        self.files.insert(path, data);
    }

    pub fn build(&self) -> BuildResult {
        match gc_studio::build(&gc_studio::MemFiles(self.files.clone())) {
            Ok(b) => BuildResult {
                ok: true,
                rom: b.rom,
                map: b.map,
                source: b.source,
                summary: b.summary,
                errors: vec![],
                warnings: b.warnings.iter().map(diag).collect(),
            },
            Err(f) => BuildResult {
                ok: false,
                rom: vec![],
                map: String::new(),
                source: String::new(),
                summary: String::new(),
                errors: f.errors.iter().map(diag).collect(),
                warnings: f.warnings.iter().map(diag).collect(),
            },
        }
    }
}

fn diag(d: &gc_studio::Diag) -> Diagnostic {
    Diagnostic { file: d.file.clone(), message: d.message.clone() }
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct Diagnostic {
    pub file: String,
    pub message: String,
}

#[wasm_bindgen(getter_with_clone)]
pub struct BuildResult {
    pub ok: bool,
    /// The cart image (empty if the build failed).
    pub rom: Vec<u8>,
    /// Variables, scenes and events with addresses, as JSON (docs/studio.md).
    pub map: String,
    pub source: String,
    pub summary: String,
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
}

/// The emulator with the user's BIOS.
#[wasm_bindgen]
pub struct Emu {
    sys: gc_core::System,
    frames: u32,
}

/// Frames from power-on until the BIOS menu takes a tap, how long the tap is held, and the
/// frames until the launched cart is running (the tests use the same numbers).
pub const MENU_FRAMES: u32 = 700;
pub const TAP_FRAMES: u32 = 30;
pub const LAUNCH_FRAMES: u32 = 400;
/// Where the BIOS menu's Cartridge icon is.
pub const CART_ICON: (u32, u32) = (30, 40);

#[wasm_bindgen]
impl Emu {
    /// A powered-on console: `internal` is the CPU's internal ROM dump, `kernel` the
    /// external BIOS ROM. Errors say which file is wrong.
    #[wasm_bindgen(constructor)]
    pub fn new(internal: Vec<u8>, kernel: Vec<u8>) -> Result<Emu, String> {
        let bios = gc_core::Bios::from_bytes(&internal, &kernel).map_err(|e| e.to_string())?;
        Ok(Emu { sys: gc_core::System::new(bios), frames: 0 })
    }

    /// Insert a cart (slot 0 or 1). Do it before the first frame: the BIOS looks at boot.
    pub fn insert(&mut self, slot: usize, rom: Vec<u8>) -> Result<(), String> {
        let cart = gc_core::Cart::from_bytes(&rom).map_err(|e| format!("{e:?}"))?;
        self.sys.insert_cart(slot.min(1), cart);
        Ok(())
    }

    /// Run one frame of the boot-and-launch sequence: wait for the menu, tap the Cartridge
    /// icon, wait for the cart. Returns true once the sequence is over (the game runs).
    pub fn launch_step(&mut self) -> bool {
        let f = self.frames;
        if f == MENU_FRAMES {
            self.sys.input_mut().set_stylus_pixel(CART_ICON.0, CART_ICON.1);
        } else if f == MENU_FRAMES + TAP_FRAMES {
            self.sys.input_mut().stylus = None;
        }
        self.frame();
        self.frames >= MENU_FRAMES + TAP_FRAMES + LAUNCH_FRAMES
    }

    /// Run one frame.
    pub fn frame(&mut self) {
        self.sys.run_frame();
        self.frames += 1;
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// Buttons held, as `gc_core::button` bits.
    pub fn set_buttons(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
    }

    /// A stylus press at screen pixel x, y; `release_stylus` lifts it.
    pub fn press_stylus(&mut self, x: u32, y: u32) {
        self.sys.input_mut().set_stylus_pixel(x, y);
    }

    pub fn release_stylus(&mut self) {
        self.sys.input_mut().stylus = None;
    }

    /// The screen, 200x160 RGBA.
    pub fn rgba(&self) -> Vec<u8> {
        self.sys.framebuffer_rgba()
    }

    /// The screen as pen indices (0-4, 0 black), 200x160.
    pub fn pens(&self) -> Vec<u8> {
        self.sys.framebuffer().to_vec()
    }

    pub fn peek(&self, addr: u16) -> u8 {
        self.sys.peek(addr)
    }

    pub fn poke(&mut self, addr: u16, value: u8) {
        self.sys.poke(addr, value);
    }
}

/// An image converted to pens as a build converts it (`gc_studio::source_pens`).
#[wasm_bindgen(getter_with_clone)]
pub struct ImagePens {
    pub w: usize,
    pub h: usize,
    /// Pens 0-3, row by row.
    pub px: Vec<u8>,
    /// For an Aseprite file: each frame's width and height and the frame count (frames sit
    /// side by side in `px`); 0 for a PNG.
    pub frame_w: usize,
    pub frame_h: usize,
    pub frames: usize,
}

/// Convert `data` (the file at `path`) with the `import` settings of `owner`, the JSON of
/// the background or sprite that uses it ("{}" for none).
#[wasm_bindgen]
pub fn image_pens(path: String, data: Vec<u8>, owner: String) -> Result<ImagePens, String> {
    let v = gc_studio::json::parse(&owner).map_err(|e| e.to_string())?;
    let import = gc_studio::project::import(&gc_studio::project::N::root(&v))?;
    let (p, fs) = gc_studio::source_pens(&path, &data, &import)?;
    let (frame_w, frame_h, frames) = fs.unwrap_or((0, 0, 0));
    Ok(ImagePens { w: p.w, h: p.h, px: p.px, frame_w, frame_h, frames })
}

/// Why a text box page doesn't fit (the compiler's rule: 31 characters a line, word-wrapped,
/// 3 lines, `{$id}` counted as 6), or "" if it does.
#[wasm_bindgen]
pub fn text_problem(page: String) -> String {
    match gc_studio::script::layout(&page, gc_studio::engine::TEXT_LINES) {
        Ok(_) => String::new(),
        Err(e) => e,
    }
}

/// Header facts for Export: the cart's name and whether both security checks pass.
#[wasm_bindgen]
pub fn check_cart(rom: Vec<u8>) -> String {
    match gc_pack::verify(&rom) {
        Ok(loc) => format!("ok: {}, program id {:04X}", loc.header.name_str(), loc.header.program_id),
        Err(e) => format!("error: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn example() -> Project {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
        let mut p = Project::new();
        for sub in ["", "scenes", "sprites", "backgrounds", "scripts"] {
            let Ok(entries) = std::fs::read_dir(dir.join(sub)) else { continue };
            for e in entries.flatten().filter(|e| e.path().is_file()) {
                let name = e.file_name().into_string().unwrap();
                let path = if sub.is_empty() { name } else { format!("{sub}/{name}") };
                p.add(path, std::fs::read(e.path()).unwrap());
            }
        }
        p
    }

    #[test]
    fn builds_the_example_through_the_bindings() {
        let r = example().build();
        assert!(r.ok, "{:?}", r.errors.iter().map(|d| &d.message).collect::<Vec<_>>());
        assert!(check_cart(r.rom.clone()).starts_with("ok: DEMO"));
        let mut broken = example();
        broken.add("scenes/room.json".into(), b"{".to_vec());
        let r = broken.build();
        assert!(!r.ok && r.errors[0].file == "scenes/room.json", "{:?}", r.errors[0].message);
    }

    #[test]
    fn converts_images_like_the_compiler() {
        let png = gc_studio::image::encode_png(
            &gc_studio::image::Pens { w: 3, h: 1, px: vec![0, 1, 3] },
            true,
        );
        let p = image_pens("a.png".into(), png.clone(), "{}".into()).unwrap();
        assert_eq!((p.w, p.h, p.px, p.frames), (3, 1, vec![0, 1, 3], 0));
        // colourOrder from the owner: pen i is colourOrder[i].
        let owner = r##"{"import": {"colourOrder": ["#000000", "#555555", "#aaaaaa", "#ffffff"]}}"##;
        // The transparent pixel stays 0; grey #aaaaaa is index 2 and black index 0.
        assert_eq!(image_pens("a.png".into(), png, owner.into()).unwrap().px, vec![0, 2, 0]);
        assert!(image_pens("a.png".into(), vec![1, 2], "{}".into()).is_err());
    }

    #[test]
    fn checks_text_like_the_compiler() {
        assert_eq!(text_problem("Hello there.".into()), "");
        assert!(text_problem("a
b
c
d".into()).contains("4 lines"));
    }

    #[test]
    fn launches_the_example() {
        let Some(dir) = gc_core::bios::default_rom_dir().filter(|d| d.is_dir()) else { return };
        let Ok((internal, kernel)) = gc_core::Bios::find_paths_in_dir(&dir) else { return };
        let mut emu = Emu::new(std::fs::read(internal).unwrap(), std::fs::read(kernel).unwrap()).unwrap();
        assert!(Emu::new(vec![1, 2, 3], vec![]).is_err());
        emu.insert(0, example().build().rom).unwrap();
        while !emu.launch_step() {}
        // The engine runs: the player (actor 0) is active at its start.
        assert_eq!((emu.peek(0xE100) & 1, emu.peek(0xE102), emu.peek(0xE104)), (1, 40, 80));
        emu.set_buttons(gc_core::button::RIGHT);
        for _ in 0..30 {
            emu.frame();
        }
        assert!(emu.peek(0xE102) > 60, "the D-pad moves the player");
        assert_eq!(emu.rgba().len(), 200 * 160 * 4);
        let rgba = emu.rgba();
        let shades: std::collections::BTreeSet<&[u8]> = rgba.chunks(4).collect();
        assert!(shades.len() >= 3, "the room is drawn: {shades:?}");
        assert_eq!(emu.pens().len(), 200 * 160);
    }
}
