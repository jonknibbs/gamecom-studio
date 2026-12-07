//! Scripts, scenes and collision grids in data banks (read through MMU4): a game with far more
//! script than the engine's 16 KiB holds runs every script, far calls with parameters come
//! back to the caller's bank, text shows from a far bank, and each scene reads its own grid
//! in its bank. Runs under the console's BIOS when its dumps are found,
//! otherwise the open BIOS (common::launch).

mod common;

use gc_studio::image::{Pens, encode_png};
use gc_studio::{Build, MemFiles, build};

const BIG: usize = 6; // custom scripts of about 6 KB each
const ADDS: usize = 850; // var.add events in each

fn project() -> MemFiles {
    let mut f = MemFiles::default();
    let mut put = |path: &str, data: &[u8]| {
        f.0.insert(path.to_owned(), data.to_vec());
    };
    put(
        "project.json",
        br#"{
  "format": "gcs-project", "version": 1,
  "cart": { "name": "BANKS", "programId": "0000" },
  "start": { "scene": "sc_one", "x": 100, "y": 100 },
  "player": { "sprite": "sp_box", "speed": 1 },
  "variables": {
    "v_n": { "name": "n", "kind": "number" },
    "v_sum": { "name": "sum", "kind": "number" },
    "v_done": { "name": "done", "kind": "number" }
  }
}"#,
    );
    // Big scripts, each adding ADDS to v_n.
    for k in 0..BIG {
        let events: Vec<String> =
            (0..ADDS).map(|i| format!(r#"{{ "id": "e_{k}_{i}", "type": "var.add", "var": "v_n", "value": 1 }}"#)).collect();
        put(
            &format!("scripts/big{k}.json"),
            format!(r#"{{ "format": "gcs-script", "version": 1, "id": "s_big{k}", "name": "big{k}", "script": [{}] }}"#, events.join(","))
                .as_bytes(),
        );
    }
    // add(a, b): v_sum += a * 10 + b; twice(a): add(a, 1) then add(a, 2). Parameters reached
    // across far calls.
    put(
        "scripts/add.json",
        br#"{ "format": "gcs-script", "version": 1, "id": "s_add", "name": "add", "params": [{ "id": "p_a" }, { "id": "p_b" }],
  "script": [{ "id": "e_a1", "type": "var.add", "var": "v_sum", "value": { "op": "+", "args": [{ "op": "*", "args": [{ "var": "p_a" }, 10] }, { "var": "p_b" }] } }] }"#,
    );
    put(
        "scripts/twice.json",
        br#"{ "format": "gcs-script", "version": 1, "id": "s_twice", "name": "twice", "params": [{ "id": "p_x" }],
  "script": [
    { "id": "e_t1", "type": "control.call", "script": "s_add", "args": [{ "var": "p_x" }, 1] },
    { "id": "e_t2", "type": "control.call", "script": "s_add", "args": [{ "var": "p_x" }, 2] }
  ] }"#,
    );
    put(
        "scripts/say.json",
        br#"{ "format": "gcs-script", "version": 1, "id": "s_say", "name": "say", "script": [
    { "id": "e_s1", "type": "text.show", "pages": ["FROM A FAR BANK"] } ] }"#,
    );
    let mut calls: Vec<String> = (0..BIG).map(|k| format!(r#"{{ "id": "e_c{k}", "type": "control.call", "script": "s_big{k}" }}"#)).collect();
    calls.push(r#"{ "id": "e_tw", "type": "control.call", "script": "s_twice", "args": [4] }"#.into());
    calls.push(r#"{ "id": "e_d", "type": "var.set", "var": "v_done", "value": 1 }"#.into());
    calls.push(r#"{ "id": "e_g", "type": "scene.change", "scene": "sc_two", "x": 100, "y": 100 }"#.into());
    // Two scenes with different grids: a wall row 3 in one, column 3 in the other.
    let grid = |wall: &dyn Fn(usize, usize) -> bool| {
        (0..20)
            .map(|y| format!("\"{}\"", (0..25).map(|x| if wall(x, y) { '#' } else { '.' }).collect::<String>()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    put(
        "scenes/one.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_one", "name": "One", "type": "topdown", "background": "bg_plain",
  "collision": [{}], "scripts": {{ "init": [{}] }} }}"#,
            grid(&|_, y| y == 3),
            calls.join(",")
        )
        .as_bytes(),
    );
    put(
        "scenes/two.json",
        format!(
            r#"{{ "format": "gcs-scene", "version": 1, "id": "sc_two", "name": "Two", "type": "topdown", "background": "bg_plain",
  "collision": [{}], "scripts": {{ "init": [{{ "id": "e_say", "type": "control.call", "script": "s_say" }}] }} }}"#,
            grid(&|x, _| x == 3)
        )
        .as_bytes(),
    );
    put(
        "backgrounds/plain.json",
        br#"{ "format": "gcs-background", "version": 1, "id": "bg_plain", "name": "Plain", "source": "backgrounds/plain.png" }"#,
    );
    put("backgrounds/plain.png", &encode_png(&Pens { w: 200, h: 160, px: vec![0; 200 * 160] }, false));
    put("sprites/box.png", &encode_png(&Pens { w: 8, h: 8, px: vec![2; 64] }, true));
    put(
        "sprites/box.json",
        br#"{ "format": "gcs-sprite", "version": 1, "id": "sp_box", "name": "Box", "source": "sprites/box.png",
  "hitbox": { "x": 0, "y": 0, "w": 8, "h": 8 },
  "animations": { "idle": { "facings": { "all": [{ "rect": { "x": 0, "y": 0, "w": 8, "h": 8 }, "origin": { "x": 0, "y": 0 }, "duration": 10 }] } } } }"#,
    );
    f
}

/// A label's bank and address, from the build's symbols (`BB:AAAA name`).
fn label(b: &Build, name: &str) -> (u8, u16) {
    let l = b.sym.lines().find(|l| l.ends_with(&format!(" {name}"))).unwrap_or_else(|| panic!("no {name}"));
    (u8::from_str_radix(&l[..2], 16).unwrap_or(0), u16::from_str_radix(&l[3..7], 16).unwrap())
}

#[test]
fn far_more_script_than_the_engine_banks_hold_runs() {
    let b = build(&project()).unwrap_or_else(|f| panic!("{:?}", f.errors));
    // Over 36 KB of script, in their own banks; the engine's banks keep only far pointers.
    let banks: std::collections::BTreeSet<u8> = (0..BIG).map(|k| label(&b, &format!("g_scr_s_big{k}__b")).0).collect();
    assert_eq!(banks.len(), BIG, "each big script in a bank of its own: {banks:?}");
    assert!(banks.iter().all(|&bk| bk >= 0x22), "{banks:?}");
    let (_, at) = label(&b, "g_scr_s_big0__b");
    assert!((0x8000..0xA000).contains(&at), "read through MMU4: {at:04X}");
    assert!(b.usage.code < 14 * 1024, "the engine's banks hold only the engine and tables: {}", b.usage.code);
    assert!(b.summary.contains("data banks"), "{}", b.summary);

    let mut sys = common::launch(&b.rom, |_| {});
    let map = gc_studio::json::parse(&b.map).unwrap();
    let var = |sys: &gc_core::System, id: &str| {
        let v = map.get("variables").and_then(|v| v.get(id)).unwrap();
        let Some(gc_studio::json::Value::Str(a)) = v.get("address") else { panic!() };
        let a = u16::from_str_radix(a, 16).unwrap();
        i16::from_be_bytes([sys.peek(a), sys.peek(a + 1)])
    };
    for _ in 0..900 {
        sys.run_frame();
        if var(&sys, "v_done") == 1 {
            break;
        }
    }
    assert_eq!(var(&sys, "v_done"), 1, "the scene's script got to its end (n = {})", var(&sys, "v_n"));
    assert_eq!(var(&sys, "v_n") as usize, BIG * ADDS, "every big script ran, each in its bank");
    assert_eq!(var(&sys, "v_sum"), 41 + 42, "twice(4) called add(4, 1) and add(4, 2)");

    // The second scene: its own grid in RAM, and a text from a far bank.
    for _ in 0..30 {
        sys.run_frame();
    }
    // The engine reads scene two's grid in its bank (mapped for each tick's logic).
    let (gbank, gaddr) = label(&b, "g_grid_1");
    let (_, grid_bank) = label(&b, "grid_bank");
    let (_, scene_grid) = label(&b, "scene_grid");
    let at = u16::from_be_bytes([sys.peek(scene_grid), sys.peek(scene_grid + 1)]);
    assert_eq!((sys.peek(grid_bank), at), (gbank, gaddr), "scene two's grid");
    let (_, text_open) = label(&b, "text_open");
    assert_ne!(sys.peek(text_open), 0, "the text from a far bank shows");
}

/// The same game in each bigger cart size: the header goes in bank $20 (file offset 0x40000
/// in these sizes, gc_pack::ChipSize), and every script in its data bank still runs.
#[test]
fn bigger_carts_run_their_data_banks() {
    for size in ["512K", "1M", "2M"] {
        let mut f = project();
        let p = f.0.get_mut("project.json").unwrap();
        *p = String::from_utf8(p.clone()).unwrap().replace(r#""programId": "0000" }"#, &format!(r#""programId": "0000", "romSize": "{size}" }}"#)).into_bytes();
        let b = build(&f).unwrap_or_else(|f| panic!("{:?}", f.errors));
        assert_eq!(gc_pack::verify(&b.rom).unwrap().file_offset, 0x40000, "{size}");
        let mut sys = common::launch(&b.rom, |_| {});
        let map = gc_studio::json::parse(&b.map).unwrap();
        let var = |sys: &gc_core::System, id: &str| {
            let v = map.get("variables").and_then(|v| v.get(id)).unwrap();
            let Some(gc_studio::json::Value::Str(a)) = v.get("address") else { panic!() };
            let a = u16::from_str_radix(a, 16).unwrap();
            i16::from_be_bytes([sys.peek(a), sys.peek(a + 1)])
        };
        for _ in 0..900 {
            sys.run_frame();
            if var(&sys, "v_done") == 1 {
                break;
            }
        }
        assert_eq!(var(&sys, "v_done"), 1, "{size}: the script got to its end");
        assert_eq!(var(&sys, "v_n") as usize, BIG * ADDS, "{size}: every big script ran");
    }
}
