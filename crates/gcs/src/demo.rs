//! Engine v0 demo (`gcs demo`): the engine in `engine/` with a room and a garden joined by
//! a door, a walking hero and an old man. The art and collision grids are made here
//! (clean-room) until the phase 4 compiler imports PNGs.

use crate::font::{SCREEN_H, SCREEN_W};

/// Engine and demo sources, embedded so `gcs` works from anywhere.
pub const FILES: &[(&str, &str)] = &[
    ("demo.s", include_str!("../../../engine/demo.s")),
    ("vmtest.s", include_str!("../../../engine/vmtest.s")),
    ("engine.s", include_str!("../../../engine/engine.s")),
    ("vm.s", include_str!("../../../engine/vm.s")),
    ("ram.s", include_str!("../../../engine/ram.s")),
    ("assets.s", include_str!("../../../engine/assets.s")),
    ("text.s", include_str!("../../../engine/text.s")),
];

pub const GRID_W: usize = 25;
pub const GRID_H: usize = 20;
/// DMBR of the two scenes' image banks (memory banks $24 and $26 in demo.s).
pub const ROOM_BANK: u8 = 0x12;
pub const GARDEN_BANK: u8 = 0x13;

#[rustfmt::skip]
const HEAD_DOWN: [&str; 6] = [
    ".....333333.....",
    "....32222223....",
    "....32322323....",
    "....32222223....",
    ".....322223.....",
    "......3333......",
];
#[rustfmt::skip]
const HEAD_UP: [&str; 6] = [
    ".....333333.....",
    "....33333333....",
    "....33333333....",
    "....32222223....",
    ".....322223.....",
    "......3333......",
];
#[rustfmt::skip]
const HEAD_RIGHT: [&str; 6] = [
    ".....333333.....",
    "....32222223....",
    "....32222323....",
    "....322222222...",
    ".....322223.....",
    "......3333......",
];
#[rustfmt::skip]
const BODY: [&str; 6] = [
    "....33111133....",
    "...3111111113...",
    "...3131111313...",
    "...3131111313...",
    "....31111113....",
    ".....311113.....",
];
#[rustfmt::skip]
const LEGS: [[&str; 4]; 3] = [
    [".....33..33.....", ".....32..23.....", ".....32..23.....", "....333..333...."],
    [".....33..33.....", ".....32...23....", "....332...23....", "..........333..."],
    [".....33..33.....", "....32...23.....", "....32...233....", "...333.........."],
];
#[rustfmt::skip]
const OLD_MAN: [&str; 16] = [
    "......3333......",
    ".....322223.....",
    "....32222223....",
    "....32322323....",
    "....32222223....",
    "....31111113....",
    ".....311113.....",
    "......3113......",
    "....33222233....",
    "...3222222223...",
    "...3232222323...",
    "...3232222323...",
    "....32222223....",
    "....32222223....",
    "....32222223....",
    "....33333333....",
];

/// A sprite frame, as `frames` in demo.s lists them (same order, same numbers).
pub struct Frame {
    /// Position in the room's image bank (screen terms).
    pub at: (usize, usize),
    pub art: Vec<String>,
    /// Offset from the hitbox's top-left to the frame's top-left.
    pub dx: i32,
    pub dy: i32,
}

pub fn frames() -> Vec<Frame> {
    let mut out = Vec::new();
    for head in [&HEAD_DOWN, &HEAD_UP, &HEAD_RIGHT] {
        for legs in &LEGS {
            let art = head.iter().chain(&BODY).chain(legs).map(|s| s.to_string()).collect();
            out.push(Frame { at: (16 * out.len(), 160), art, dx: -3, dy: -10 });
        }
    }
    let man: Vec<String> = OLD_MAN.iter().map(|s| s.to_string()).collect();
    let mut blink = man.clone();
    blink[3] = "....32222223....".into();
    for art in [man, blink] {
        out.push(Frame { at: (16 * out.len(), 160), art, dx: -2, dy: -10 });
    }
    out
}

/// A 256x256 image bank in screen terms: `px[x][y]`, x = DMA line.
pub struct Sheet(Box<[[u8; 256]; 256]>);

impl Sheet {
    fn new(background: &[[u8; SCREEN_H]]) -> Self {
        let mut s = Sheet(Box::new([[0; 256]; 256]));
        for (x, col) in background.iter().enumerate() {
            s.0[x][..SCREEN_H].copy_from_slice(col);
        }
        s
    }

    fn put(&mut self, (x, y): (usize, usize), art: &[String]) {
        for (dy, row) in art.iter().enumerate() {
            for (dx, c) in row.bytes().enumerate() {
                self.0[x + dx][y + dy] = if c == b'.' { 0 } else { c - b'0' };
            }
        }
    }

    /// DMA layout: line x is 64 bytes at x*64, four pixels a byte, first pixel high.
    pub fn to_bank(&self) -> Vec<u8> {
        let mut out = vec![0u8; 0x4000];
        for (x, line) in self.0.iter().enumerate() {
            for (y, &v) in line.iter().enumerate() {
                out[x * 64 + y / 4] |= v << (6 - 2 * (y % 4));
            }
        }
        out
    }
}

/// Pixel values `[x][y]` from a function of the pixel.
fn image(f: impl Fn(usize, usize) -> u8) -> Vec<[u8; SCREEN_H]> {
    (0..SCREEN_W).map(|x| std::array::from_fn(|y| f(x, y))).collect()
}

/// Solid cells (`[cy][cx]`) from a function of the cell.
fn grid(f: impl Fn(usize, usize) -> bool) -> Vec<u8> {
    (0..GRID_H).flat_map(|cy| (0..GRID_W).map(move |cx| (cx, cy))).map(|(cx, cy)| f(cx, cy) as u8).collect()
}

/// The doorway: rows 64-95, cells 8-11.
fn doorway(c: usize) -> bool {
    (8..12).contains(&c)
}

fn border(cx: usize, cy: usize) -> bool {
    cx == 0 || cx == GRID_W - 1 || cy == 0 || cy == GRID_H - 1
}

/// The room: brick walls with a door on the right, a rug, a studded floor.
pub fn room() -> Vec<[u8; SCREEN_H]> {
    image(|x, y| {
        if room_grid()[y / 8 * GRID_W + x / 8] != 0 {
            if y % 4 == 0 || (x + 4 * (y / 4 % 2)) % 8 == 0 { 3 } else { 2 }
        } else if (60..100).contains(&x) && (100..130).contains(&y) {
            ((x + y) % 2 == 0) as u8 // a rug
        } else {
            (x % 16 == 0 && y % 16 == 0) as u8
        }
    })
}

pub fn room_grid() -> Vec<u8> {
    grid(|cx, cy| border(cx, cy) && !(cx == GRID_W - 1 && doorway(cy)))
}

const BUSHES: [(usize, usize); 3] = [(60, 40), (148, 44), (140, 116)];

/// The garden: a fence with a gate on the left, grass, three bushes.
pub fn garden() -> Vec<[u8; SCREEN_H]> {
    image(|x, y| {
        let bush = BUSHES.iter().map(|&(bx, by)| (x.abs_diff(bx).pow(2) + y.abs_diff(by).pow(2)) as f64).fold(f64::MAX, f64::min).sqrt();
        if garden_grid()[y / 8 * GRID_W + x / 8] != 0 && bush > 12.0 {
            if x % 8 == 3 || y % 8 == 3 { 3 } else if (x + y) % 4 == 0 { 2 } else { 0 } // fence
        } else if bush <= 11.0 {
            if bush > 10.0 || (x * 3 + y) % 5 == 0 { 3 } else { 2 } // outline, leaves
        } else {
            ((x * 7 + y * 3) % 11 == 0) as u8 // grass
        }
    })
}

pub fn garden_grid() -> Vec<u8> {
    grid(|cx, cy| {
        let (x, y) = (cx * 8 + 4, cy * 8 + 4);
        let bush = BUSHES.iter().any(|&(bx, by)| x.abs_diff(bx).pow(2) + y.abs_diff(by).pow(2) <= 100);
        (border(cx, cy) && !(cx == 0 && doorway(cy))) || bush
    })
}

/// The text box (engine/text.s): rows 108-159, all 200 columns.
pub const BOX_Y: usize = 108;
pub const BOX_H: usize = 52;

/// Pixel of the empty text box at screen column `x`, row `BOX_Y + r`: a 2-pixel frame
/// inset 2 pixels from the sides and the top, and 2 from the bottom edge.
pub fn textbox_pixel(x: usize, r: usize) -> u8 {
    let frame_rows = (2..BOX_H - 2).contains(&r);
    match x {
        0..=1 | 198..=199 => 0,
        2..=3 | 196..=197 => if frame_rows { 3 } else { 0 },
        _ => if (2..4).contains(&r) || (BOX_H - 4..BOX_H - 2).contains(&r) { 3 } else { 0 },
    }
}

/// The engine's box column patterns: blank, edge and inside (13 VRAM bytes each).
pub fn textbox() -> Vec<u8> {
    [0, 2, 10]
        .iter()
        .flat_map(|&x| {
            (0..BOX_H / 4).map(move |b| (0..4).fold(0u8, |acc, k| acc | textbox_pixel(x, 4 * b + k) << (6 - 2 * k)))
        })
        .collect()
}

/// Draw the text box with `text` as the engine does: up to 3 lines of 31 characters, with
/// the choice cursor (`>`) in column 0 of option line `cursor + 1`.
pub fn draw_text_box(px: &mut [[u8; SCREEN_H]], text: &str, cursor: Option<usize>) {
    for (x, col) in px.iter_mut().enumerate() {
        for r in 0..BOX_H {
            col[BOX_Y + r] = textbox_pixel(x, r);
        }
    }
    let mut cell = |line: usize, column: usize, c: char| {
        let g = crate::font::glyph_columns(crate::font::engine_char(c));
        for gx in 0..6 {
            for gy in 0..8 {
                let v = (g[gx * 2 + gy / 4] >> (6 - 2 * (gy % 4))) & 3;
                px[8 + 6 * column + gx][116 + 12 * line + gy] = v;
            }
        }
    };
    for (line, s) in text.split('\n').take(3).enumerate() {
        for (column, c) in s.chars().take(31).enumerate() {
            cell(line, column, c);
        }
    }
    if let Some(n) = cursor {
        cell(n + 1, 0, '>');
    }
}

/// The demo cart image.
pub fn rom() -> Vec<u8> {
    build("demo.s")
}

/// The VM test cart (engine/vmtest.s), same engine and assets.
pub fn vmtest_rom() -> Vec<u8> {
    build("vmtest.s")
}

fn build(main: &str) -> Vec<u8> {
    let mut room_sheet = Sheet::new(&room());
    for f in frames() {
        room_sheet.put(f.at, &f.art);
    }
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("font.bin", crate::font::engine_font()),
        ("textbox.bin", textbox()),
        ("room.bin", room_sheet.to_bank()),
        ("garden.bin", Sheet::new(&garden()).to_bank()),
        ("room.grid", room_grid()),
        ("garden.grid", garden_grid()),
    ];
    let load = |name: &str| match FILES.iter().find(|(n, _)| *n == name) {
        Some((_, text)) => Ok(text.as_bytes().to_vec()),
        None => files.iter().find(|(n, _)| *n == name).map(|(_, b)| b.clone()).ok_or_else(|| "not found".to_owned()),
    };
    let source = FILES.iter().find(|(n, _)| *n == main).expect("a game file").1;
    let out = gc_asm::assemble(main, source, &load)
        .unwrap_or_else(|e| panic!("{main}: {}", e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    crate::build::cart(&out).expect("demo ROM packs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gc_core::button;

    const ACTORS: u16 = 0xE100;
    const ACTOR_SIZE: u16 = 32;
    const BG_BANK: u16 = 0xE003;
    const LOCK: u16 = 0xE015;
    const VARS: u16 = 0xE500;
    const FLAGS: u16 = 0xE700;
    const TEXT_OPEN: u16 = 0xE019;
    const HERO_HITBOX: (usize, usize) = (10, 6);

    struct Run {
        sys: gc_core::System,
    }

    impl Run {
        /// Boot the BIOS, launch the demo from the menu and run until it is drawing.
        fn start() -> Option<Run> {
            Run::start_with(&rom())
        }

        fn start_with(cart: &[u8]) -> Option<Run> {
            let dir = gc_core::bios::default_rom_dir().filter(|d| d.is_dir())?;
            let bios = gc_core::Bios::find_in_dir(&dir).ok()?;
            let mut sys = gc_core::System::new(bios);
            sys.insert_cart(0, gc_core::Cart::from_bytes(cart).unwrap());
            let mut run = Run { sys };
            run.frames(700, 0);
            run.sys.input_mut().set_stylus_pixel(30, 40);
            run.frames(30, 0);
            run.sys.input_mut().stylus = None;
            run.frames(400, 0);
            Some(run)
        }

        fn frames(&mut self, n: u64, buttons: u16) {
            self.sys.input_mut().buttons = buttons;
            for _ in 0..n {
                self.sys.run_frame();
            }
            self.sys.input_mut().buttons = 0;
        }

        /// Hold `buttons` until the scene with image bank `bank` is showing (at most 300 frames).
        fn walk_until_scene(&mut self, buttons: u16, bank: u8) {
            for _ in 0..300 {
                if self.scene() == bank {
                    return;
                }
                self.frames(1, buttons);
            }
        }

        fn actor(&self, i: u16, field: u16) -> u8 {
            self.sys.peek(ACTORS + i * ACTOR_SIZE + field)
        }

        /// Hitbox position of actor `i`.
        fn pos(&self, i: u16) -> (usize, usize) {
            (self.actor(i, 2) as usize, self.actor(i, 4) as usize)
        }

        /// Global variable `n`.
        fn var(&self, n: u16) -> u16 {
            u16::from_be_bytes([self.sys.peek(VARS + 2 * n), self.sys.peek(VARS + 2 * n + 1)])
        }

        fn scene(&self) -> u8 {
            self.sys.peek(BG_BANK)
        }

        /// Press and release a button.
        fn press(&mut self, buttons: u16) {
            self.frames(2, buttons);
            self.frames(2, 0);
        }

        /// The screen must be the scene's background with every active actor drawn where
        /// RAM says, in the frame RAM says, mirrored if RAM says so, and no text box.
        fn check_screen(&mut self) {
            self.check_screen_with(None);
        }

        /// As `check_screen`, with the text box showing `text` (and the choice cursor on
        /// option `cursor`) over the bottom of the screen.
        fn check_text(&mut self, text: &str, cursor: Option<usize>) {
            self.check_screen_with(Some((text, cursor)));
        }

        fn check_screen_with(&mut self, text: Option<(&str, Option<usize>)>) {
            self.frames(6, 0); // let both pages catch up
            assert_eq!(self.sys.peek(TEXT_OPEN) != 0, text.is_some(), "text box open");
            let mut want = if self.scene() == ROOM_BANK { room() } else { garden() };
            let frames = frames();
            for i in 0..16 {
                if self.actor(i, 0) & 3 != 3 {
                    continue;
                }
                let f = &frames[self.actor(i, 18) as usize];
                let mirror = self.actor(i, 19) != 0;
                let (x, y) = self.pos(i);
                let place = |p: usize, d: i32, limit: usize| (p as i32 + d).clamp(0, limit as i32 - 16) as usize;
                let (sx, sy) = (place(x, f.dx, SCREEN_W), place(y, f.dy, SCREEN_H));
                for (dy, row) in f.art.iter().enumerate() {
                    for (dx, c) in row.bytes().enumerate() {
                        let dx = if mirror { 15 - dx } else { dx };
                        if c != b'.' {
                            want[sx + dx][sy + dy] = c - b'0';
                        }
                    }
                }
            }
            if let Some((text, cursor)) = text {
                draw_text_box(&mut want, text, cursor);
            }
            let pal = gc_core::system::lcd_palette(self.sys.peek(gc_core::regs::LCDC));
            let fb = self.sys.framebuffer();
            for (x, col) in want.iter().enumerate() {
                for (y, &v) in col.iter().enumerate() {
                    assert_eq!(fb[y * SCREEN_W + x], pal[v as usize], "pixel ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn demo_packs() {
        let loc = gc_pack::verify(&rom()).unwrap();
        assert_eq!(loc.header.name_str(), "DEMO");
    }

    #[test]
    fn draws_the_room_and_actors() {
        let Some(mut run) = Run::start() else { return };
        assert_eq!(run.scene(), ROOM_BANK);
        assert_eq!(run.pos(0), (40, 80));
        assert_eq!(run.pos(1), (140, 60));
        run.check_screen();
    }

    #[test]
    fn the_hero_walks_animates_and_faces_the_way_it_goes() {
        let Some(mut run) = Run::start() else { return };
        // 60 frames at 59.73 Hz is about 61 ticks of the 60.3 Hz tick.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..60 {
            run.frames(1, button::RIGHT);
            seen.insert(run.actor(0, 18));
        }
        let (x, y) = run.pos(0);
        assert!((99..=102).contains(&x), "x = {x}");
        assert_eq!(y, 80);
        assert_eq!(seen, [7, 8].into(), "walk right uses both side frames");
        assert_eq!(run.actor(0, 19), 0, "facing right is not mirrored");
        run.check_screen();
        assert_eq!(run.actor(0, 18), 6, "standing still: idle side frame");
        run.frames(20, button::LEFT);
        assert_eq!(run.actor(0, 19), 1, "facing left is the side frame mirrored");
        run.check_screen();
        run.frames(10, button::UP);
        assert_eq!((run.actor(0, 15), run.actor(0, 19)), (1, 0), "faces up");
        run.check_screen();
    }

    #[test]
    fn walls_and_the_old_man_block_the_hero() {
        let Some(mut run) = Run::start() else { return };
        run.frames(120, button::UP);
        assert_eq!(run.pos(0).1, 8, "stopped by the top wall (row 0 of cells)");
        run.frames(120, button::LEFT);
        assert_eq!(run.pos(0).0, 8, "stopped by the left wall");
        run.check_screen();
        // Walk into the old man from the left: his hitbox starts at x = 140.
        run.frames(50, button::DOWN);
        let y = run.pos(0).1;
        assert!(y > 60 - HERO_HITBOX.1 && y < 66, "level with him: y = {y}");
        run.frames(200, button::RIGHT);
        assert_eq!(run.pos(0).0, 140 - HERO_HITBOX.0, "stopped by the old man");
        run.check_screen();
    }

    #[test]
    fn the_door_leads_to_the_garden_and_back() {
        let Some(mut run) = Run::start() else { return };
        run.frames(5, button::DOWN); // from y = 80 to the doorway's rows (y 77-82 is inside 64-95)
        run.walk_until_scene(button::RIGHT, GARDEN_BANK);
        assert_eq!(run.scene(), GARDEN_BANK, "through the door");
        assert_eq!(run.actor(1, 0), 0, "the old man stays in the room");
        let (x, _) = run.pos(0);
        assert!((10..20).contains(&x), "arrived at the gate: x = {x}");
        run.check_screen();
        run.walk_until_scene(button::LEFT, ROOM_BANK);
        assert_eq!(run.scene(), ROOM_BANK, "back through the gate");
        let (x, _) = run.pos(0);
        assert!((170..=182).contains(&x), "arrived inside the door: x = {x}");
        assert_eq!(run.actor(1, 0) & 1, 1, "the old man is back");
        run.check_screen();
    }

    #[test]
    fn vm_ops_compute() {
        let Some(mut run) = Run::start_with(&vmtest_rom()) else { return };
        run.frames(30, 0);
        assert_eq!(run.var(15), 0xBEEF, "the script ran to the end");
        let v: Vec<u16> = (0..15).map(|n| run.var(n)).collect();
        assert_eq!(v[0], 42, "7 * 6");
        assert_eq!(v[1], 142, "1000 / 7");
        assert_eq!(v[2], 6, "1000 % 7");
        assert_eq!(v[3], 1, "-5 < 3, signed");
        assert_eq!(v[4], (90_000u32 & 0xFFFF) as u16, "300 * 300, low 16 bits");
        assert_eq!(v[5], 55, "loop with an actor variable");
        assert_eq!(v[6], 1, "flags");
        assert_eq!(v[7], 99, "call and return");
        assert_eq!(v[8], 77, "a started thread");
        assert_eq!(v[9], 1, "after a wait");
        assert!(v[10] < 6, "rnd(6) = {}", v[10]);
        assert_eq!(v[11], 31, "eq, ne, gt, le, ge");
        assert_eq!(v[12], 1, "not 0");
        assert_eq!(v[13], (-5i16) as u16, "neg");
        assert_eq!(v[14], 0x0FF0, "($F0F0 xor $FF00) and $0FF0");
    }

    #[test]
    fn talking_to_the_old_man_runs_his_script() {
        let Some(mut run) = Run::start() else { return };
        walk_up_to_the_old_man(&mut run);
        run.press(button::A);
        assert_eq!(run.sys.peek(LOCK), 1, "the script locks the player");
        run.check_text(HELLO, None);
        run.frames(30, button::LEFT);
        assert_eq!(run.pos(0).0, 130, "the pad does nothing while he talks");
        run.press(button::A);
        run.check_text(ASK, Some(0));
        run.press(button::UP);
        run.check_text(ASK, Some(0)); // already on the first option
        run.press(button::DOWN);
        run.check_text(ASK, Some(1));
        run.press(button::DOWN);
        run.check_text(ASK, Some(1)); // already on the last option
        run.press(button::UP);
        run.check_text(ASK, Some(0));
        run.press(button::A);
        assert_eq!(run.var(2), 0, "V_ANSWER: yes");
        run.check_text("VERY WELL.", None);
        run.press(button::A);
        // He walks 20 pixels aside, then waits 30 ticks: check the screen while he waits
        // (while anything moves, the screen shows the frame before the latest tick).
        run.frames(25, 0);
        assert_eq!(run.pos(1), (160, 60), "he steps aside");
        run.check_screen();
        run.frames(80, 0);
        assert_eq!(run.pos(1), (140, 60), "and back");
        assert_eq!(run.var(0), 1, "V_TALKS");
        assert_eq!(run.sys.peek(FLAGS) & 1, 1, "FL_MET");
        assert_eq!(run.sys.peek(LOCK), 0, "unlocked");
        run.frames(30, button::LEFT);
        assert!(run.pos(0).0 < 130, "the player moves again");
        run.check_screen();
    }

    const HELLO: &str = "HELLO, TRAVELLER!\nTHE GARDEN IS THROUGH\nTHE DOOR TO THE EAST.";
    const ASK: &str = "SHALL I STEP ASIDE?\n  YES\n  NO";

    /// From the start: up level with the old man, then right until he blocks the way.
    fn walk_up_to_the_old_man(run: &mut Run) {
        run.frames(20, button::UP); // his hitbox is y 60-65
        run.frames(120, button::RIGHT);
        assert_eq!(run.pos(0), (130, 60));
    }

    #[test]
    fn saying_no_leaves_the_old_man_where_he_is() {
        let Some(mut run) = Run::start() else { return };
        walk_up_to_the_old_man(&mut run);
        run.press(button::A);
        run.press(button::A);
        run.press(button::DOWN);
        run.press(button::A);
        assert_eq!(run.var(2), 1, "V_ANSWER: no");
        run.check_text("AS YOU WISH.", None);
        run.press(button::A);
        run.frames(30, 0);
        assert_eq!(run.pos(1), (140, 60), "he stays");
        assert_eq!(run.sys.peek(LOCK), 0);
        run.check_screen();
        // Talking again starts his script again.
        run.press(button::A);
        assert_eq!(run.var(0), 2, "V_TALKS");
        run.check_text(HELLO, None);
    }

    #[test]
    fn text_is_cut_to_three_lines_of_31_and_mapped_to_the_font() {
        let Some(mut run) = Run::start_with(&vmtest_rom()) else { return };
        run.frames(30, 0);
        // The hero stands half under the box (drawn at y 100-115; the box starts at 108):
        // the screen checks cover the box over him, and redrawing him once it closes.
        assert_eq!(run.pos(0), (40, 110));
        // The string in vmtest.s, as the screen check renders it ...
        run.check_text("Lower case: abc~\n0123456789012345678901234567890123\nLINE 3\nLINE 4", None);
        // ... which is this text after cutting and mapping, so the engine did both.
        let (mut cut, mut raw) = (room(), room());
        draw_text_box(&mut cut, "LOWER CASE: ABC?\n0123456789012345678901234567890\nLINE 3", None);
        draw_text_box(&mut raw, "Lower case: abc~\n0123456789012345678901234567890123\nLINE 3\nLINE 4", None);
        assert!(cut == raw);
        run.press(button::A);
        run.check_screen();
    }

    /// Phase 3's "done when": walk, talk to the NPC, change room.
    #[test]
    fn phase3_demo_walk_talk_change_room() {
        let Some(mut run) = Run::start() else { return };
        run.check_screen();
        walk_up_to_the_old_man(&mut run);
        run.press(button::A);
        run.check_text(HELLO, None);
        run.press(button::A);
        run.press(button::A); // yes
        run.press(button::A); // "VERY WELL."
        run.frames(120, 0);
        assert_eq!(run.sys.peek(FLAGS) & 1, 1, "met him");
        run.frames(20, button::DOWN); // into the doorway's rows (64-95)
        let y = run.pos(0).1;
        assert!((64..=89).contains(&y), "in line with the door: y = {y}");
        run.walk_until_scene(button::RIGHT, GARDEN_BANK);
        assert_eq!(run.scene(), GARDEN_BANK);
        run.check_screen();
        run.walk_until_scene(button::LEFT, ROOM_BANK);
        assert_eq!(run.scene(), ROOM_BANK);
        assert_eq!(run.sys.peek(FLAGS) & 1, 1, "flags survive the scene change");
        run.check_screen();
    }

    #[test]
    fn the_room_script_moves_the_old_man_on_the_third_visit() {
        let Some(mut run) = Run::start() else { return };
        assert_eq!(run.var(1), 1, "first visit");
        run.frames(5, button::DOWN);
        for visit in 2..=3 {
            run.walk_until_scene(button::RIGHT, GARDEN_BANK);
            run.walk_until_scene(button::LEFT, ROOM_BANK);
            run.frames(2, 0);
            assert_eq!(run.var(1), visit);
        }
        assert_eq!(run.pos(1), (110, 90), "he waits by the rug now");
        run.check_screen();
    }
}
