//! The engine's layout, checked against the assembled engine: the RAM blocks of engine/ram.s
//! stay apart and inside extended RAM, every constant the compiler keeps a copy of matches
//! the engine's, and the engine's code stays inside its budget in banks $20-$21.
//!
//! gc-asm's `.ds` only steps the address, so nothing else notices one block running into
//! the next: a variable too many in the $E000 block would silently overwrite the player.

mod common;

use gc_studio::{Build, engine, password, project};

fn engine() -> Build {
    common::compiled(&common::project(""))
}

fn label(b: &Build, name: &str) -> i64 {
    b.label(name).unwrap_or_else(|| panic!("no label {name} in the engine")) as i64
}

fn constant(b: &Build, name: &str) -> i64 {
    b.constant(name).unwrap_or_else(|| panic!("no constant {name} in the engine"))
}

#[test]
fn ram_blocks_stay_apart_and_inside_extended_ram() {
    let b = engine();
    let l = |name| label(&b, name);
    assert_eq!(l("ram_start"), 0xE000);
    // Each block's end, then the start of the block after it.
    let order = [
        ("e000_end", "actors"),
        ("actors_end", "threads"),
        ("threads_end", "vars"),
        ("ram_end", "actor_ext"),
        ("actor_ext_end", "scene_ram"),
    ];
    for (end, next) in order {
        assert!(
            l(end) <= l(next),
            "engine/ram.s: the block ending at {end} (${:04X}) runs into {next} (${:04X}) by {} bytes",
            l(end),
            l(next),
            l(end) - l(next)
        );
    }
    assert!(l("scene_ram_end") <= 0xF800, "scene_ram runs into the BIOS's battery-backed RAM at $F800");
    assert_eq!(l("actor_ext"), l("actors") + constant(&b, "A_EXT"), "actor_ext is A_EXT bytes after actors");
}

#[test]
fn record_fields_fit_their_records() {
    let b = engine();
    let size = constant(&b, "ACTOR_SIZE");
    let ext = constant(&b, "A_EXT");
    // A_* fields: offsets into an actor record, or into its second record at A_EXT.
    for (name, v) in b.consts.iter().filter(|(n, _)| n.starts_with("A_") && n != "A_EXT") {
        let off = if *v >= ext { v - ext } else { *v };
        assert!(off < size, "actor field {name} at offset {off} is past the {size}-byte record");
    }
    let size = constant(&b, "THREAD_SIZE");
    let stack_end = constant(&b, "T_STACK") + 2 * constant(&b, "STACK_DEPTH");
    for (name, v) in b.consts.iter().filter(|(n, _)| n.starts_with("T_")) {
        assert!(*v < size, "thread field {name} at offset {v} is past the {size}-byte record");
        if *v > constant(&b, "T_STACK") {
            assert!(*v >= stack_end, "thread field {name} at offset {v} is inside the stack (to {stack_end})");
        }
    }
}

#[test]
fn the_compilers_copies_match_the_engine() {
    let b = engine();
    let r = |name| label(&b, name);
    let c = |name| constant(&b, name);
    use engine::ram;
    let labels = [("actors", ram::ACTORS as i64), ("vars", ram::VARS as i64), ("flags", ram::FLAGS as i64)];
    let consts = [
        ("ACTOR_SIZE", ram::ACTOR_SIZE as i64),
        ("MAX_ACTORS", ram::MAX_ACTORS as i64),
        ("MAX_VARS", ram::MAX_VARS as i64),
        ("MAX_FLAGS", ram::MAX_FLAGS as i64),
        ("MAX_THREADS", ram::MAX_THREADS as i64),
        ("STACK_DEPTH", ram::STACK_DEPTH as i64),
        ("BOX_Y", engine::BOX_Y as i64),
        ("BOX_H", engine::BOX_H as i64),
        ("TEXT_LINES", engine::TEXT_LINES as i64),
        ("TEXT_COLS", engine::TEXT_COLS as i64),
        ("GRID_COL", engine::GRID_COL as i64),
        ("AF_MIRROR", gc_studio::AF_MIRROR as i64),
        ("AF_ONCE", gc_studio::AF_ONCE as i64),
        ("AF_HOLD", gc_studio::AF_HOLD as i64),
        ("AF_EVENTS", gc_studio::AF_EVENTS as i64),
        ("SCENE_MAX", gc_studio::SCENE_MAX as i64),
        ("PW_CHARS", password::MAX_CHARS as i64),
        ("PW_BYTES", password::MAX_BYTES as i64),
        ("GRID_W", project::GRID_W as i64),
        ("GRID_H", project::GRID_H as i64),
        ("CELL_SOLID", project::CELL_SOLID as i64),
        ("CELL_ONEWAY", project::CELL_ONEWAY as i64),
        ("CELL_LADDER", project::CELL_LADDER as i64),
        ("GROUP_PLAYER", project::GROUP_PLAYER as i64),
    ];
    let mut wrong = vec![];
    for (name, ours) in labels {
        if r(name) != ours {
            wrong.push(format!("{name}: the engine has ${:04X}, the compiler ${ours:04X}", r(name)));
        }
    }
    for (name, ours) in consts {
        if c(name) != ours {
            wrong.push(format!("{name}: the engine has {}, the compiler {ours}", c(name)));
        }
    }
    if c("SAVE_BYTES") * 8 != gc_studio::SAVE_BITS as i64 {
        wrong.push(format!("SAVE_BITS: the engine's SAVE_BYTES is {}, the compiler's {}", c("SAVE_BYTES"), gc_studio::SAVE_BITS / 8));
    }
    assert!(wrong.is_empty(), "the compiler's copies of engine constants are stale:\n{}", wrong.join("\n"));
}

/// Bytes of banks $20-$21 the engine's code may take. The game's tables share the rest of
/// the 16 KiB (gc_studio::CODE_LIMIT), so raise this only on purpose, and update the engine's
/// size in docs/plan.md and docs/studio.md with it.
const ENGINE_BUDGET: i64 = 12_800;

#[test]
fn the_engine_stays_inside_its_budget() {
    let b = engine();
    // `BB:AAAA engine_end`: an address in the MMU2-MMU3 windows, $4000-$7FFF, banks $20-$21.
    let line = b.sym.lines().find(|l| l.ends_with(" engine_end")).expect("engine_end in the symbols");
    let bank = i64::from_str_radix(&line[0..2], 16).unwrap();
    let addr = i64::from_str_radix(&line[3..7], 16).unwrap();
    let size = (bank - 0x20) * 0x2000 + (addr & 0x1FFF) - 0x20;
    assert!(
        size <= ENGINE_BUDGET,
        "the engine takes {size} bytes, over its budget of {ENGINE_BUDGET}: that leaves {} of {} for the game's tables",
        gc_studio::CODE_LIMIT as i64 - size,
        gc_studio::CODE_LIMIT
    );
    println!("engine: {size} of {ENGINE_BUDGET} bytes budgeted, {} of {} in all", size, gc_studio::CODE_LIMIT);
}

/// Bytes of the text bank (engine/text.s with save.s, run at $6000 through MMU3) the engine's
/// code may take. The game's save and password tables follow it in the bank, so this budget
/// plus the largest tables the compiler allows must fit the bank's 8 KiB.
const TEXT_BANK_BUDGET: i64 = 5_376;

#[test]
fn the_text_bank_stays_inside_its_budget() {
    let b = engine();
    let size = label(&b, "text_end") - 0x6000;
    assert!(size <= TEXT_BANK_BUDGET, "the text bank's code takes {size} bytes, over its budget of {TEXT_BANK_BUDGET}");
    // The largest tables: an entry (5 bytes) for every bit a save or a password holds, after
    // a 4-byte header each.
    let tables = (4 + 5 * gc_studio::SAVE_BITS + 4 + 5 * gc_studio::password::MAX_BITS) as i64;
    assert!(TEXT_BANK_BUDGET + tables <= 0x2000, "the budget leaves {} bytes for tables of up to {tables}", 0x2000 - TEXT_BANK_BUDGET);
    println!("text bank: {size} of {TEXT_BANK_BUDGET} bytes budgeted; tables up to {tables}");
}
