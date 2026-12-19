//! Events and expressions to VM bytecode (engine/vm.s), written as assembly for gc-asm.
//!
//! The compiler tracks the thread's stack depth at every point, so script parameters and
//! loop counters live on the stack and are reached with PICK and PUT.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::Diag;
use crate::engine::{GRID_COL, PT_COLS, PT_ROWS, TEXT_COLS, TEXT_LINES};
use crate::json::Value;
use crate::project::{LATER, N, Script};

/// The cell (8x8 pixels) an object whose hitbox's top-left is at x, y is kept in: the
/// nearest (objects sit on the cells; docs/engine.md, Objects).
pub fn object_cell(x: i32, y: i32) -> (i32, i32) {
    ((x + 4).div_euclid(8), (y + 4).div_euclid(8))
}

/// What an id names.
#[derive(Debug, Clone)]
pub enum Sym {
    Global(u8),
    Flag(u16),
    Const(i32),
    SceneVar { scene: String, slot: u8 },
    ActorVar { actor: String, n: u8 },
    Param { script: String, i: usize },
    Scene(String),
    Script { label: String, params: usize },
    Actor { scene: String, index: u8 },
    /// An object (project.json `objects`): its number in the engine's table.
    Object(u8),
    Other(&'static str),
}

/// Who a script belongs to.
pub struct Ctx<'a> {
    pub scene: Option<&'a str>,
    /// The actor whose script this is.
    pub actor: Option<&'a str>,
    /// The custom script this is, and its parameter count.
    pub custom: Option<(&'a str, usize)>,
}

/// One compiled script body. It and its strings go in one data bank (`size` bytes together).
pub struct Body {
    pub lines: Vec<String>,
    /// Its strings, after it in the same bank.
    pub data: Vec<String>,
    /// Bytes of code and strings.
    pub size: usize,
    /// Most stack entries it uses itself.
    pub max: i32,
    /// Custom scripts it calls, with the depth at the call (arguments included).
    pub calls: Vec<(i32, String)>,
}

/// State shared by every script in a build.
pub struct Gen<'a> {
    pub syms: &'a HashMap<String, Sym>,
    labels: u32,
    pub warnings: Vec<Diag>,
    event_ids: HashSet<String>,
    /// Some variable is saved, so the save events have a table (`g_save`).
    pub saves: bool,
    /// How many levels the project lists (`levels.list`).
    pub levels: usize,
    /// Some variable is in the password: its length in bytes and characters (`g_pass`).
    pub password: Option<(usize, usize)>,
    /// The engine's numbers for the animations scripts play (`Names::anims`).
    pub anims: BTreeMap<String, u8>,
    /// The signals frame events send, numbered.
    pub signals: BTreeMap<String, u8>,
    /// Each sprite's animation names, each scene actor's sprite and the player's, to check
    /// that an actor has the animation a script plays.
    pub sprite_anims: HashMap<String, Vec<String>>,
    pub actor_sprites: HashMap<String, String>,
    pub player_sprite: String,
    /// Each sprite's hitbox width and height (a menu's cursor actor is centred by it).
    pub sprite_boxes: HashMap<String, (i32, i32)>,
    /// The engine's sprite numbers of the sprites `actor.launch` launches.
    pub launch_sprites: HashMap<String, usize>,
    /// Scripts compiled inside others (`input.attach`'s): each a thread entry of its own,
    /// with its far pointer's label, and the file it is in.
    pub inner: Vec<(String, String, Body)>,
    /// Each scene's index, the room objects name (its place in the project's scenes).
    pub rooms: HashMap<String, u8>,
    /// Each scene's collision grid size in cells, to check an object put there is on it.
    pub room_cells: HashMap<String, (i32, i32)>,
    /// Each object's sprite's hitbox offset from its origin (objects are kept by their
    /// hitbox's top-left cell).
    pub object_hitbox: HashMap<String, (i32, i32)>,
    /// The inventory's menu operands (column, column 2, row, flags), and what object.drop
    /// says when no slot is free.
    pub inventory_menu: [u8; 4],
    pub no_room_text: String,
    /// Each object's Use table, compiled: per entry where it fits (its room, and 0 an actor
    /// faced or 1 a trigger stood in, and which; None: anywhere), the custom script it calls
    /// (its id), and then whether the object goes, and what is carried in its place.
    pub use_tables: HashMap<String, Vec<UseRow>>,
    /// Said when using an object fits none of its Use table.
    pub use_text: String,
    /// Each kind of collectable's numbers (project.rs, expand_collectables).
    pub collectables: BTreeMap<String, crate::project::KindInfo>,
}

/// One compiled Use table entry (Gen::use_tables).
#[derive(Clone)]
pub struct UseRow {
    pub on: Option<(u8, u8, u8)>,
    pub call: Option<String>,
    pub take: bool,
    pub swap: Option<u8>,
}

enum Item {
    Byte(String),
    Word(String),
    Label(String),
    Comment(String),
}

/// How a script ends.
pub enum End {
    Stop,
    Ret,
    /// Loop forever, once a tick.
    EveryTick,
}

impl<'a> Gen<'a> {
    pub fn new(syms: &'a HashMap<String, Sym>) -> Self {
        Gen {
            syms,
            labels: 0,
            warnings: vec![],
            event_ids: HashSet::new(),
            saves: false,
            levels: 0,
            password: None,
            anims: BTreeMap::new(),
            signals: BTreeMap::new(),
            sprite_anims: HashMap::new(),
            actor_sprites: HashMap::new(),
            player_sprite: String::new(),
            sprite_boxes: HashMap::new(),
            launch_sprites: HashMap::new(),
            inner: vec![],
            rooms: HashMap::new(),
            room_cells: HashMap::new(),
            object_hitbox: HashMap::new(),
            inventory_menu: [0, 0, 1, 0],
            no_room_text: String::new(),
            use_tables: HashMap::new(),
            use_text: String::new(),
            collectables: BTreeMap::new(),
        }
    }

    fn label(&mut self) -> String {
        self.labels += 1;
        format!("g_l{}", self.labels)
    }

    /// Compile `prologue` (opcode lines, stack-neutral) then the script's events, then the end.
    pub fn compile(&mut self, cx: &Ctx, label: &str, prologue: &[&str], script: Option<&Script>, end: End) -> Result<Body, Diag> {
        self.compile_after(cx, label, prologue, None, script, end)
    }

    /// As compile, with the events of `before` (from the same file) ahead of the script's.
    pub fn compile_after(&mut self, cx: &Ctx, label: &str, prologue: &[&str], before: Option<&Script>, script: Option<&Script>, end: End) -> Result<Body, Diag> {
        let file = script.or(before).map_or(String::new(), |s| s.file.clone());
        let mut sc = Sc { g: self, cx, items: vec![], depth: 0, max: 0, calls: vec![], file: file.clone(), data: vec![], data_size: 0 };
        sc.items.push(Item::Label(label.to_owned()));
        for p in prologue {
            for b in p.split(',') {
                sc.items.push(Item::Byte(b.trim().to_owned()));
            }
        }
        let top = sc.g.label();
        sc.items.push(Item::Label(top.clone()));
        for s in before.into_iter().chain(script) {
            sc.events(&s.node()).map_err(|message| Diag { file: file.clone(), message })?;
        }
        match end {
            End::Stop => sc.op("STOP", 0),
            End::Ret => sc.op("RET", 0),
            End::EveryTick => {
                sc.op("WAIT", 0);
                sc.w("1");
                sc.op("JMP", 0);
                sc.w(&top);
            }
        }
        let code: usize = sc
            .items
            .iter()
            .map(|it| match it {
                Item::Byte(b) if b.starts_with("w:") => 2,
                Item::Byte(_) => 1,
                Item::Word(_) => 2,
                _ => 0,
            })
            .sum();
        Ok(Body { lines: lines(&sc.items), data: sc.data, size: code + sc.data_size, max: sc.max, calls: sc.calls })
    }
}

/// Assembly lines for items: runs of bytes and of words share a line.
fn lines(items: &[Item]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut run: Vec<&str> = vec![];
    let mut kind = "";
    let flush = |out: &mut Vec<String>, run: &mut Vec<&str>, kind: &str| {
        if !run.is_empty() {
            out.push(format!("        {kind} {}", run.join(", ")));
            run.clear();
        }
    };
    for it in items {
        match it {
            Item::Byte(b) | Item::Word(b) => {
                let k = if matches!(it, Item::Byte(_)) { ".db" } else { ".dw" };
                if k != kind || run.len() >= 12 {
                    flush(&mut out, &mut run, kind);
                    kind = k;
                }
                run.push(b);
            }
            Item::Label(l) => {
                flush(&mut out, &mut run, kind);
                out.push(format!("{l}:"));
            }
            Item::Comment(c) => {
                flush(&mut out, &mut run, kind);
                out.push(format!("        ; {c}"));
            }
        }
    }
    flush(&mut out, &mut run, kind);
    out
}

/// Bytes of a string for `.db`: printable runs quoted, the rest as numbers.
pub fn db_string(bytes: &[u8]) -> String {
    let mut parts = vec![];
    let mut quoted = String::new();
    for &b in bytes {
        if (32..127).contains(&b) && b != b'"' && b != b'\\' {
            quoted.push(b as char);
        } else {
            if !quoted.is_empty() {
                parts.push(format!("\"{quoted}\""));
                quoted.clear();
            }
            parts.push(b.to_string());
        }
    }
    if !quoted.is_empty() {
        parts.push(format!("\"{quoted}\""));
    }
    format!("        .db {}", parts.join(", "))
}

/// The engine's slot for a button scripts attach to (engine/ram.s, KEY_SLOTS: up down left
/// right A B C D Pause), with its pad and pad2 masks.
fn key_slot(b: &N) -> Result<(usize, u8, u8), String> {
    const ORDER: [&str; 9] = ["up", "down", "left", "right", "a", "b", "c", "d", "pause"];
    let name = b.str()?;
    let slot = ORDER.iter().position(|n| *n == name).ok_or_else(|| b.err(format!("unknown button \"{name}\"")))?;
    let &(_, p, p2) = BUTTONS.iter().find(|(n, ..)| *n == name).expect("every slot is a button");
    let bit = |b: u8| if b == 0xFF { 0 } else { 1u8 << b };
    Ok((slot, bit(p), bit(p2)))
}

const BUTTONS: &[(&str, u8, u8)] = &[
    // name, pad bit, pad2 bit (0xFF: none)
    ("up", 0, 0xFF),
    ("down", 1, 0xFF),
    ("left", 2, 0xFF),
    ("right", 3, 0xFF),
    ("pause", 5, 0xFF),
    ("a", 7, 0xFF),
    ("b", 0xFF, 0),
    ("c", 0xFF, 1),
    ("d", 0xFF, 3),
];

/// A scene change's `transition`: none (a cut), fade or flash.
fn transition(e: &N) -> Result<Option<&'static str>, String> {
    Ok(match e.get("transition") {
        None => None,
        Some(t) => match t.str()? {
            "none" => None,
            "fade" => Some("FX_FADE"),
            "flash" => Some("FX_FLASH"),
            _ => return Err(t.err("a transition is none, fade or flash")),
        },
    })
}

fn dir_name(s: &str) -> Option<&'static str> {
    Some(match s {
        "down" => "DIR_DOWN",
        "up" => "DIR_UP",
        "right" => "DIR_RIGHT",
        "left" => "DIR_LEFT",
        _ => return None,
    })
}

/// One script being compiled.
struct Sc<'g, 'a, 'c> {
    g: &'g mut Gen<'a>,
    cx: &'c Ctx<'c>,
    items: Vec<Item>,
    depth: i32,
    max: i32,
    calls: Vec<(i32, String)>,
    file: String,
    data: Vec<String>,
    data_size: usize,
}

fn wrap16(v: i64) -> i32 {
    v as u16 as i16 as i32
}

impl Sc<'_, '_, '_> {
    fn b(&mut self, s: impl Into<String>) {
        self.items.push(Item::Byte(s.into()));
    }
    fn w(&mut self, s: impl Into<String>) {
        self.items.push(Item::Word(s.into()));
    }
    fn op(&mut self, name: &str, effect: i32) {
        self.b(format!("OP_{name}"));
        self.depth += effect;
        self.max = self.max.max(self.depth);
    }
    fn place(&mut self, l: &str) {
        self.items.push(Item::Label(l.to_owned()));
    }

    fn sym(&self, n: &N, id: &str) -> Result<Sym, String> {
        self.g.syms.get(id).cloned().ok_or_else(|| n.err(format!("\"{id}\" doesn't exist")))
    }

    fn events(&mut self, n: &N) -> Result<(), String> {
        for e in n.arr()? {
            self.event(&e)?;
        }
        Ok(())
    }

    fn opt_events(&mut self, n: &N, key: &str) -> Result<(), String> {
        match n.get(key) {
            Some(b) => self.events(&b),
            None => Ok(()),
        }
    }

    fn event(&mut self, e: &N) -> Result<(), String> {
        let id = e.req("id")?.str()?;
        if !self.g.event_ids.insert(id.to_owned()) {
            return Err(e.err(format!("event id \"{id}\" is used twice")));
        }
        let t = e.req("type")?.str()?;
        if e.opt_bool("disabled", false)? || t == "comment" {
            return Ok(());
        }
        self.items.push(Item::Comment(t.to_owned()));
        self.place(&format!("g_ev_{id}"));
        let start = self.depth;
        match t {
            "control.if" => {
                let (els, end) = (self.g.label(), self.g.label());
                self.cond(&e.req("condition")?)?;
                self.op("JZ", -1);
                self.w(&els);
                self.events(&e.req("then")?)?;
                if e.get("else").is_some() {
                    self.op("JMP", 0);
                    self.w(&end);
                    self.place(&els);
                    self.opt_events(e, "else")?;
                    self.place(&end);
                } else {
                    self.place(&els);
                }
            }
            "control.loop" => {
                let (top, end) = (self.g.label(), self.g.label());
                match e.get("count") {
                    None => {
                        self.place(&top);
                        self.events(&e.req("body")?)?;
                        self.op("JMP", 0);
                        self.w(&top);
                    }
                    Some(c) => {
                        self.expr(&c)?;
                        self.place(&top);
                        self.op("PICK", 1);
                        self.b("0");
                        self.op("JZ", -1);
                        self.w(&end);
                        self.events(&e.req("body")?)?;
                        self.op("PICK", 1);
                        self.b("0");
                        self.push_const(1);
                        self.alu("SUB");
                        self.op("PUT", -1);
                        self.b("0");
                        self.op("JMP", 0);
                        self.w(&top);
                        self.place(&end);
                        self.op("DROP", -1);
                    }
                }
            }
            "control.while" => {
                let (top, end) = (self.g.label(), self.g.label());
                self.place(&top);
                self.cond(&e.req("condition")?)?;
                self.op("JZ", -1);
                self.w(&end);
                self.events(&e.req("body")?)?;
                self.op("JMP", 0);
                self.w(&top);
                self.place(&end);
            }
            "control.wait" => {
                let t = e.req("ticks")?;
                match self.fold(&t) {
                    Some(v) if v <= 0 => {}
                    Some(v) => {
                        self.op("WAIT", 0);
                        self.w(v.to_string());
                    }
                    None => {
                        self.expr(&t)?;
                        self.op("WAITV", -1);
                    }
                }
            }
            "control.wait_until" => {
                let (top, end) = (self.g.label(), self.g.label());
                self.place(&top);
                self.cond(&e.req("condition")?)?;
                self.op("JNZ", -1);
                self.w(&end);
                self.op("WAIT", 0);
                self.w("1");
                self.op("JMP", 0);
                self.w(&top);
                self.place(&end);
            }
            "control.call" => {
                let s = e.req("script")?;
                let id = s.str()?;
                let Sym::Script { label, params } = self.sym(&s, id)? else {
                    return Err(s.err(format!("\"{id}\" is not a script")));
                };
                let args = match e.get("args") {
                    Some(a) => a.arr()?,
                    None => vec![],
                };
                if args.len() > params {
                    return Err(e.err(format!("\"{id}\" takes {params} arguments, not {}", args.len())));
                }
                for a in &args {
                    self.expr(a)?;
                }
                for _ in args.len()..params {
                    self.push_const(0);
                }
                self.calls.push((self.depth, id.to_owned()));
                self.op("CALL", 0);
                self.w(&label);
                for _ in 0..params {
                    self.op("DROP", -1);
                }
            }
            "control.stop" => self.op("STOP", 0),
            "collectable.if_all" => {
                // All of a kind collected, in the scene playing or the whole world: none left.
                let k = e.req("kind")?;
                let what = match e.opt_str("in")? {
                    None | Some("world") => "left",
                    Some("scene") => "here",
                    Some(o) => return Err(e.err(format!("in \"{o}\" is scene or world"))),
                };
                let (els, end) = (self.g.label(), self.g.label());
                self.collectable_count(&k, k.str()?, what)?;
                self.alu("NOT");
                self.op("JZ", -1);
                self.w(&els);
                self.opt_events(e, "then")?;
                if e.get("else").is_some() {
                    self.op("JMP", 0);
                    self.w(&end);
                    self.place(&els);
                    self.opt_events(e, "else")?;
                    self.place(&end);
                } else {
                    self.place(&els);
                }
            }
            "collectable.reset" => {
                // Every one of a kind (or of every kind) not taken again: the ones in the scene
                // playing come back when it next starts.
                let kinds: Vec<String> = match e.get("kind") {
                    Some(k) => {
                        let id = k.str()?.to_owned();
                        if !self.g.collectables.contains_key(&id) {
                            return Err(k.err(format!("\"{id}\" is not a kind of collectable")));
                        }
                        vec![id]
                    }
                    None => self.g.collectables.keys().cloned().collect(),
                };
                for k in kinds {
                    let info = self.g.collectables[&k].clone();
                    for (_, c) in &info.placed {
                        let f = crate::project::taken_flag(c);
                        let Sym::Flag(i) = self.sym(e, &f)? else { unreachable!() };
                        self.push_const(0);
                        self.op("SETFLAG", -1);
                        self.w(i.to_string());
                    }
                    let Sym::Global(i) = self.sym(e, &info.got)? else { unreachable!() };
                    self.push_const(0);
                    self.op("STORE", -1);
                    self.b(i.to_string());
                }
            }
            "var.set" => {
                self.expr(&e.req("value")?)?;
                self.store(&e.req("var")?)?;
            }
            "var.add" => {
                let v = e.req("var")?;
                self.load(&v, v.str()?)?;
                self.expr(&e.req("value")?)?;
                self.alu("ADD");
                self.store(&v)?;
            }
            "var.random" => {
                let (lo, hi) = (e.req("min")?, e.req("max")?);
                match (self.fold(&lo), self.fold(&hi)) {
                    (Some(a), Some(b)) => {
                        if b < a {
                            return Err(e.err("max is less than min"));
                        }
                        self.push_const(b - a + 1);
                        self.op("RND", 0);
                        if a != 0 {
                            self.push_const(a);
                            self.alu("ADD");
                        }
                    }
                    _ => {
                        self.expr(&hi)?;
                        self.expr(&lo)?;
                        self.alu("SUB");
                        self.push_const(1);
                        self.alu("ADD");
                        self.op("RND", 0);
                        self.expr(&lo)?;
                        self.alu("ADD");
                    }
                }
                self.store(&e.req("var")?)?;
            }
            "flag.set" | "flag.toggle" => {
                let f = e.req("flag")?;
                let id = f.str()?;
                let Sym::Flag(i) = self.sym(&f, id)? else {
                    return Err(f.err(format!("\"{id}\" is not a flag")));
                };
                if t == "flag.set" {
                    self.push_const(e.req("value")?.bool()? as i32);
                } else {
                    self.op("FLAG", 1);
                    self.w(i.to_string());
                    self.alu("NOT");
                }
                self.op("SETFLAG", -1);
                self.w(i.to_string());
            }
            "actor.move_to" | "actor.move_by" => {
                let a = self.actor(&e.req("actor")?)?;
                // Left out, a move goes through walls, as moves always did.
                let collide = e.opt_bool("collide", false)?;
                if t == "actor.move_to" {
                    self.expr(&e.req("x")?)?;
                    self.expr(&e.req("y")?)?;
                } else {
                    for (k, prop) in [("dx", "0"), ("dy", "1")] {
                        self.op("AGET", 1);
                        self.b(a);
                        self.b(prop);
                        self.expr(&e.req(k)?)?;
                        self.alu("ADD");
                    }
                }
                self.op("AMOVEV", -2);
                self.b(a);
                // Bit 0: wait until it arrives; bit 1: stop at walls and solid actors.
                self.b((e.opt_bool("wait", true)? as u8 | (collide as u8) << 1).to_string());
            }
            "actor.set_position" => {
                let a = self.actor(&e.req("actor")?)?;
                self.expr(&e.req("x")?)?;
                self.expr(&e.req("y")?)?;
                self.op("APOSV", -2);
                self.b(a);
            }
            "actor.face" => {
                let a = self.actor(&e.req("actor")?)?;
                if let Some(d) = e.get("direction") {
                    let name = dir_name(d.str()?).ok_or_else(|| d.err("not a direction"))?;
                    self.op("AFACE", 0);
                    self.b(a);
                    self.b(name);
                } else {
                    let other = self.actor(&e.req("towards")?)?;
                    self.op("AFACEA", 0);
                    self.b(a);
                    self.b(other);
                }
            }
            "actor.show" | "actor.hide" => {
                let a = self.actor(&e.req("actor")?)?;
                self.op(if t == "actor.show" { "ASHOW" } else { "AHIDE" }, 0);
                self.b(a);
            }
            "actor.set_animation" => {
                let an = e.req("actor")?;
                let a = self.actor(&an)?;
                let name_n = e.req("animation")?;
                let name = name_n.str()?;
                if let Some(sprite) = self.sprite_of(&an)?
                    && !self.g.sprite_anims.get(&sprite).is_some_and(|l| l.iter().any(|x| x == name))
                {
                    return Err(name_n.err(format!("sprite \"{sprite}\" has no animation \"{name}\"")));
                }
                let id = self.g.anims[name];
                self.op("AANIM", 0);
                self.b(a);
                self.b(id.to_string());
                self.b(if e.opt_bool("wait", false)? { "1" } else { "0" });
            }
            "actor.release_animation" => {
                let a = self.actor(&e.req("actor")?)?;
                self.op("ARELEASE", 0);
                self.b(a);
            }
            "actor.set_speed" => {
                let a = self.actor(&e.req("actor")?)?;
                let s = crate::project::speed(&e.req("speed")?)?;
                self.op("ASPEED", 0);
                self.b(a);
                self.w(format!("${s:04X}"));
            }
            "actor.remove" => {
                let an = e.req("actor")?;
                let a = self.actor(&an)?;
                if a == "0" || (a == "SELF" && self.cx.actor.is_none() && self.cx.custom.is_none()) {
                    return Err(an.err("the player can't be removed; hide it"));
                }
                self.op("AREMOVE", 0);
                self.b(a);
            }
            "actor.launch" => {
                let a = self.actor(&e.req("actor")?)?;
                let sn = e.req("sprite")?;
                let id = sn.str()?;
                let Some(&sprite) = self.g.launch_sprites.get(id) else {
                    return Err(sn.err(format!("there is no sprite \"{id}\"")));
                };
                let dir = match e.get("direction") {
                    Some(d) => crate::project::way(&d)?,
                    None => "$FF",
                };
                let s = crate::project::speed(&e.req("speed")?)?;
                let group = match e.get("group") {
                    Some(g) => crate::project::group_bit(&g)?,
                    None => 2,
                };
                let life = e.opt_int_in("lifetime", 1, 255)?.unwrap_or(0);
                self.op("ALAUNCH", 0);
                self.b(a);
                self.b(sprite.to_string());
                self.b(dir);
                self.w(format!("${s:04X}"));
                self.b(group.to_string());
                self.b(life.to_string());
            }
            "actor.set_palette" => {
                let a = self.actor(&e.req("actor")?)?;
                let (d, ticks) = crate::project::palette(&e.req("effect")?)?;
                self.op("APAL", 0);
                self.b(a);
                self.b(format!("${d:02X}"));
                self.b(ticks.to_string());
            }
            "actor.wait_signal" => {
                let a = self.actor(&e.req("actor")?)?;
                let sn = e.req("signal")?;
                let name = sn.str()?;
                let Some(&id) = self.g.signals.get(name) else {
                    return Err(sn.err(format!("no animation frame sends the signal \"{name}\"")));
                };
                self.op("AWAITSIG", 0);
                self.b(a);
                self.b(id.to_string());
            }
            "text.show" => {
                let op = match e.opt_str("position")? {
                    Some("top") => "TEXTTOP",
                    None | Some("bottom") => "TEXT",
                    Some(other) => return Err(e.err(format!("position \"{other}\" is top or bottom"))),
                };
                for p in e.req("pages")?.arr()? {
                    let (label, values) = self.text(&p, &[])?;
                    self.op(op, -values);
                    self.w(label);
                }
            }
            "text.print" => {
                let tn = e.req("text")?;
                let s = tn.str()?;
                let row = e.req("row")?.int_in(0, PT_ROWS as i64 - 1)?;
                let column = match e.get("column") {
                    None => None,
                    Some(c) if c.str().is_ok_and(|s| s == "center") => None,
                    Some(c) => Some(c.int_in(0, PT_COLS as i64 - 1)? as usize),
                };
                let ink = match e.opt_str("ink")? {
                    None | Some("dark") => 0,
                    Some("light") => 1,
                    Some(other) => return Err(e.err(format!("ink \"{other}\" is dark or light"))),
                };
                check_print(s, column).map_err(|m| tn.err(m))?;
                let (label, values) = self.text_in(&tn, s, &[], 1, usize::MAX)?;
                self.op("PRINT", -values);
                self.w(label);
                self.b(column.map_or("$FF".into(), |c| c.to_string()));
                self.b(row.to_string());
                self.b(ink.to_string());
            }
            "text.clear" => {
                let from = e.opt_int_in("from", 0, PT_ROWS as i64 - 1)?.unwrap_or(0);
                let to_n = e.get("to");
                let to = e.opt_int_in("to", 0, PT_ROWS as i64 - 1)?.unwrap_or(PT_ROWS as i64 - 1);
                if to < from {
                    return Err(to_n.unwrap_or(e.clone()).err(format!("the last row ({to}) is above the first ({from})")));
                }
                self.op("CLEARTXT", 0);
                self.b(from.to_string());
                self.b(to.to_string());
            }
            "text.choice" => {
                let opts = e.req("options")?.arr()?;
                if !(2..=4).contains(&opts.len()) {
                    return Err(e.err("a choice has 2 to 4 options"));
                }
                // Two: one a line, up to 29 characters. Three or four: two a line, the second
                // at column GRID_COL, up to 13 characters each.
                let grid = opts.len() > 2;
                let width = if grid { GRID_COL - 3 } else { TEXT_COLS - 2 };
                let mut options = vec![];
                for o in &opts {
                    let s = o.str()?;
                    if s.is_empty() || s.len() > width || s.contains('{') || s.contains('\n') {
                        let why = if grid { " (with 3 or 4 options, two share a line)" } else { "" };
                        return Err(o.err(format!("an option is one line of 1 to {width} characters{why}")));
                    }
                    if let Some(c) = s.chars().find(|c| !(c.is_ascii_lowercase() || (' '..='_').contains(c))) {
                        return Err(o.err(format!("the font has no '{c}'")));
                    }
                    options.push(s);
                }
                let lines: Vec<String> = if grid {
                    options.chunks(2).map(|p| match p {
                        [a, b] => format!("  {a:<w$}  {b}", w = GRID_COL - 2),
                        [a] => format!("  {a}"),
                        _ => unreachable!(),
                    }).collect()
                } else {
                    options.iter().map(|o| format!("  {o}")).collect()
                };
                let prompt = match e.get("prompt") {
                    Some(p) => (p.str()?, p),
                    None => ("", e.clone()),
                };
                let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
                let (label, values) = self.text_of(&prompt.1, prompt.0, &line_refs)?;
                let cancel = match e.opt_int_in("cancel", 0, opts.len() as i64 - 1)? {
                    Some(c) => c.to_string(),
                    None => "$FF".into(),
                };
                self.op(if grid { "CHOICEG" } else { "CHOICE" }, 1 - values);
                self.w(label);
                self.b(cancel);
                if grid {
                    self.b(opts.len().to_string());
                }
                self.store(&e.req("var")?)?;
            }
            "menu" => self.menu(e)?,
            "text.number" => {
                let min = e.req("min")?.int_in(-32768, 32767)?;
                let max_n = e.req("max")?;
                let max = max_n.int_in(-32768, 32767)?;
                if min > max {
                    return Err(max_n.err(format!("the most ({max}) is less than the least ({min})")));
                }
                let prompt = match e.get("prompt") {
                    Some(p) => (p.str()?, p),
                    None => ("", e.clone()),
                };
                // The prompt, then the number on the line after it.
                let (label, values) = self.text_max(&prompt.1, prompt.0, &[], TEXT_LINES - 1)?;
                let v = e.req("var")?;
                self.load(&v, v.str()?)?; // the starting value, above the prompt's values
                self.op("NUMBER", -values);
                self.w(label);
                self.w(min.to_string());
                self.w(max.to_string());
                self.store(&v)?;
            }
            "scene.change" => {
                let s = e.req("scene")?;
                let id = s.str()?;
                let Sym::Scene(label) = self.sym(&s, id)? else {
                    return Err(s.err(format!("\"{id}\" is not a scene")));
                };
                match (e.get("x"), e.get("y")) {
                    (Some(x), Some(y)) => {
                        self.push_const(x.int_in(-32768, 32767)? as i32);
                        self.push_const(y.int_in(-32768, 32767)? as i32);
                    }
                    (None, None) => {
                        for prop in ["0", "1"] {
                            self.op("AGET", 1);
                            self.b("0");
                            self.b(prop);
                        }
                    }
                    _ => return Err(e.err("give both x and y, or neither")),
                }
                let d = match e.get("direction") {
                    Some(d) => dir_name(d.str()?).ok_or_else(|| d.err("not a direction"))?,
                    None => "$FF",
                };
                if let Some(fx) = transition(e)? {
                    self.op("TRANS", 0);
                    self.b(fx);
                }
                self.op("SCENEV", -2);
                self.w(label);
                self.b(d);
            }
            "level.next" | "level.go" => {
                if self.g.levels == 0 {
                    // It builds (a new title card shouldn't stop Play), going to the start.
                    let message = e.err(format!("{t}: the game has no levels yet (Game settings, Levels), so this goes to the start"));
                    self.g.warnings.push(crate::Diag { file: self.file.clone(), message });
                }
                if t == "level.next" {
                    self.op("ENGINE", 1);
                    self.b("ENGINE_LEVEL");
                    self.push_const(1);
                    self.alu("ADD");
                } else {
                    self.expr(&e.req("level")?)?;
                }
                if let Some(fx) = transition(e)? {
                    self.op("TRANS", 0);
                    self.b(fx);
                }
                self.op("LEVEL", -1);
            }
            "scene.shake" => {
                let t = e.req("ticks")?.int_in(1, 255)?;
                let s = match e.get("strength") {
                    Some(s) => s.int_in(1, 4)?,
                    None => 2,
                };
                self.op("SHAKE", 0);
                self.b(t.to_string());
                self.b(s.to_string());
                self.op("WAIT", 0);
                self.w(t.to_string());
            }
            "input.wait" => {
                let (mut pad, mut pad2) = (0u8, 0u8);
                if e.opt_bool("touch", false)? {
                    pad2 |= 0x80; // the engine reports a tap as pad2 bit 7
                }
                if e.opt_bool("release", false)? {
                    pad2 |= 0x40; // and the stylus let go as pad2_new bit 6
                }
                for b in e.req("buttons")?.arr()? {
                    let name = b.str()?;
                    let &(_, p, p2) =
                        BUTTONS.iter().find(|(n, ..)| *n == name).ok_or_else(|| b.err(format!("unknown button \"{name}\"")))?;
                    if p != 0xFF {
                        pad |= 1 << p;
                    }
                    if p2 != 0xFF {
                        pad2 |= 1 << p2;
                    }
                }
                self.op("WAITBTN", 0);
                self.b(format!("${pad:02X}"));
                self.b(format!("${pad2:02X}"));
            }
            "input.attach" => {
                let (slot, pad, pad2) = key_slot(&e.req("button")?)?;
                let s = e.req("script")?;
                s.arr()?;
                let label = self.g.label();
                let script = Script { file: self.file.clone(), path: s.path.clone(), events: s.v.clone() };
                let body = self.g.compile(self.cx, &label, &[], Some(&script), End::Stop).map_err(|d| d.message)?;
                self.g.inner.push((label.clone(), self.file.clone(), body));
                self.op("ATTACH", 0);
                self.b(slot.to_string());
                self.b(format!("${pad:02X}"));
                self.b(format!("${pad2:02X}"));
                self.w(label);
            }
            "input.detach" => {
                let (slot, ..) = key_slot(&e.req("button")?)?;
                self.op("DETACH", 0);
                self.b(slot.to_string());
            }
            "password.show" | "password.enter" => {
                let Some((bytes, chars)) = self.g.password else {
                    return Err(e.err("the password holds no variables: list them in project.json's save.password (in the editor, tick \"password\")"));
                };
                self.op(if t == "password.show" { "PWSHOW" } else { "PWENTER" }, (t == "password.enter") as i32);
                self.w("g_pass");
                self.b(bytes.to_string());
                self.b(chars.to_string());
                if t == "password.enter" {
                    let (els, end) = (self.g.label(), self.g.label());
                    self.op("JZ", -1);
                    self.w(&els);
                    self.opt_events(e, "then")?;
                    self.op("JMP", 0);
                    self.w(&end);
                    self.place(&els);
                    self.opt_events(e, "else")?;
                    self.place(&end);
                }
            }
            "object.move" | "object.remove" => {
                let on = e.req("object")?;
                let (k, oid) = self.object(&on)?;
                self.op("OBJAT", 0);
                self.b(k.to_string());
                if t == "object.remove" {
                    self.b("OB_GONE");
                    self.b("0");
                    self.b("0");
                } else {
                    let sn = e.req("scene")?;
                    let sid = sn.str()?;
                    let Some(&room) = self.g.rooms.get(sid) else {
                        return Err(sn.err(format!("\"{sid}\" is not a scene")));
                    };
                    let (x, y) = (e.req("x")?.int_in(-32768, 32767)? as i32, e.req("y")?.int_in(-32768, 32767)? as i32);
                    let (hx, hy) = self.g.object_hitbox[&oid];
                    let (cx, cy) = object_cell(x + hx, y + hy);
                    let (cols, rows) = self.g.room_cells[sid];
                    if !(0..cols).contains(&cx) || !(0..rows).contains(&cy) {
                        return Err(e.err(format!("{x}, {y} puts the object off scene \"{sid}\"")));
                    }
                    self.b(room.to_string());
                    self.b(cx.to_string());
                    self.b(cy.to_string());
                }
            }
            "object.reset" => self.op("OBJRESET", 0),
            "inventory.tap" => {
                // The adventure's tap (in a scene's touch script): on the player, the
                // inventory (or, with an object in hand, put it down); on an actor the player
                // reaches once it faces it, talk to it (an object: pick it up) or use the one
                // in hand on it; elsewhere, use the one in hand there. A use or a drop empties
                // the hand.
                if !self.g.syms.values().any(|s| matches!(s, Sym::Object(_))) {
                    return Err(e.err("inventory.tap: the game has no objects to carry"));
                }
                let id = e.req("id")?.str()?;
                let ev = |k: u32, rest: &str| format!(r#"{{ "id": "{id}_t{k}", {rest} }}"#);
                let is = |v: &str, n: i32| format!(r#"{{ "op": "==", "args": [{{ "engine": "{v}" }}, {n}] }}"#);
                let unhold = |k: u32| ev(k, r#""type": "_unhold""#);
                let use_it = |k: u32| format!("{}, {}", ev(k, r#""type": "object.use", "object": "$used""#), unhold(k + 1));
                let src = format!(
                    "[{tap}, {player}]",
                    tap = ev(1, r#""type": "_tap""#),
                    player = ev(2, &format!(
                        r#""type": "control.if", "condition": {c1}, "then": [{inv}], "else": [{reach}]"#,
                        c1 = is("_tap", 1),
                        inv = ev(3, &format!(
                            r#""type": "control.if", "condition": {empty}, "then": [{open}], "else": [{drop}, {u}]"#,
                            empty = is("_used", 255),
                            open = ev(4, r#""type": "inventory.open""#),
                            drop = ev(5, r#""type": "object.drop", "object": "$used""#),
                            u = unhold(6),
                        )),
                        reach = ev(7, &format!(
                            r#""type": "control.if", "condition": {c2}, "then": [{hand}], "else": [{there}]"#,
                            c2 = is("_tap", 2),
                            hand = ev(8, &format!(
                                r#""type": "control.if", "condition": {empty}, "then": [{talk}], "else": [{u}]"#,
                                empty = is("_used", 255),
                                talk = ev(9, r#""type": "_talk""#),
                                u = use_it(10),
                            )),
                            there = ev(12, &format!(
                                r#""type": "control.if", "condition": {{ "op": "!=", "args": [{{ "engine": "_used" }}, 255] }}, "then": [{u}]"#,
                                u = use_it(13),
                            )),
                        )),
                    )),
                );
                let v = crate::json::parse(&src).map_err(|m| e.err(format!("inventory.tap: {m}")))?;
                self.events(&N { v: &v, path: e.path.clone() })?;
            }
            "_tap" => self.op("TAP", 0),
            "_talk" => self.op("TALK", 0),
            "_unhold" => {
                // The hand empty: the inventory's pick is none.
                self.push_const(0xFF);
                self.op("INVPICK", -1);
            }
            "object.use" => {
                // The object's Use table (or, for $used, the table of the one last picked in
                // the inventory), each a custom script of its own (compile.rs).
                let on = e.req("object")?;
                let id = if on.str()? == "$used" { "_use_any".to_owned() } else { format!("_use_{}", self.object(&on)?.1) };
                self.calls.push((self.depth, id.clone()));
                self.op("CALL", 0);
                self.w(format!("g_scr_{id}"));
            }
            "object.use_table" => {
                // Inside _use_<id>: the first entry that fits, else the default line.
                let (k, oid) = self.object(&e.req("object")?)?;
                let rows = self.g.use_tables.get(&oid).cloned().unwrap_or_default();
                let end = self.g.label();
                for row in rows {
                    let next = self.g.label();
                    if let Some((room, kind, n)) = row.on {
                        self.op("ENGINE", 1);
                        self.b("ENGINE_ROOM");
                        self.push_const(room as i32);
                        self.alu("EQ");
                        self.op("JZ", -1);
                        self.w(&next);
                        self.op("USEON", 1);
                        self.b(kind.to_string());
                        self.b(n.to_string());
                        self.op("JZ", -1);
                        self.w(&next);
                    }
                    // Taken or swapped first, as the use begins: a script that changes scene
                    // (an ending, a door it opens) ends there.
                    if row.take {
                        self.op("OBJAT", 0);
                        for b in [k.to_string(), "OB_GONE".into(), "0".into(), "0".into()] {
                            self.b(b);
                        }
                    }
                    if let Some(o) = row.swap {
                        self.op("OBJAT", 0);
                        for b in [o.to_string(), "OB_CARRIED".into(), "0".into(), "0".into()] {
                            self.b(b);
                        }
                    }
                    if let Some(c) = &row.call {
                        self.calls.push((self.depth, c.clone()));
                        self.op("CALL", 0);
                        self.w(format!("g_scr_{c}"));
                    }
                    self.op("JMP", 0);
                    self.w(&end);
                    self.place(&next);
                }
                let text = self.g.use_text.clone();
                if !text.is_empty() {
                    let (label, values) = self.text_of(e, &text, &[])?;
                    self.op("TEXT", -values);
                    self.w(label);
                }
                self.place(&end);
            }
            "object.use_any" => {
                // Inside _use_any: the Use table of the object last picked in the inventory.
                let end = self.g.label();
                let objects: Vec<(u8, String)> = self
                    .g
                    .syms
                    .iter()
                    .filter_map(|(id, s)| match s {
                        Sym::Object(k) => Some((*k, id.clone())),
                        _ => None,
                    })
                    .collect::<std::collections::BTreeMap<_, _>>()
                    .into_iter()
                    .collect();
                for (k, oid) in objects {
                    let next = self.g.label();
                    self.op("INV", 1);
                    self.b("1");
                    self.push_const(k as i32);
                    self.alu("EQ");
                    self.op("JZ", -1);
                    self.w(&next);
                    let id = format!("_use_{oid}");
                    self.calls.push((self.depth, id.clone()));
                    self.op("CALL", 0);
                    self.w(format!("g_scr_{id}"));
                    self.op("JMP", 0);
                    self.w(&end);
                    self.place(&next);
                }
                self.place(&end);
            }
            "object.carry" => {
                let (k, _) = self.object(&e.req("object")?)?;
                self.op("OBJAT", 0);
                self.b(k.to_string());
                self.b("OB_CARRIED");
                self.b("0");
                self.b("0");
            }
            "object.drop" => {
                // Where the player stands; with no slot free, it stays carried and says so.
                let on = e.req("object")?;
                let k = if on.str()? == "$used" { "$FF".to_owned() } else { self.object(&on)?.0.to_string() };
                self.op("OBJDROP", 1);
                self.b(k);
                let ok = self.g.label();
                self.op("JNZ", -1);
                self.w(&ok);
                let text = self.g.no_room_text.clone();
                if !text.is_empty() {
                    let (label, values) = self.text_of(e, &text, &[])?;
                    self.op("TEXT", -values);
                    self.w(label);
                }
                self.place(&ok);
            }
            "inventory.open" => {
                // The menu of the objects carried; the one picked is the object last used
                // (none when B cancels, or nothing is carried).
                let [col, col2, row, flags] = self.g.inventory_menu;
                self.op("INVMENU", 1);
                self.b("0");
                self.b(col.to_string());
                self.b(col2.to_string());
                self.b(row.to_string());
                self.b(flags.to_string());
                self.b(if e.opt_bool("cancel", true)? { "$FE" } else { "$FF" });
                self.op("INVPICK", -1);
            }
            "save.save" | "save.load" | "save.erase" | "save.if_saved" => {
                if !self.g.saves {
                    return Err(e.err("no variable is saved: tick \"saved\" on the ones a save keeps"));
                }
                match t {
                    "save.save" => self.op("SAVE", 0),
                    "save.erase" => self.op("ERASE", 0),
                    "save.load" => self.op("LOADSAVE", 1),
                    _ => self.op("HASSAVE", 1),
                }
                self.w("g_save");
                if t == "save.load" {
                    self.op("DROP", -1);
                    // The scene playing's collectables the save says are taken go too (its
                    // start removed the ones taken before the load).
                    if let Some(sc) = self.cx.scene {
                        let placed: Vec<String> = self.g.collectables.values().filter(|k| !k.comes_back).flat_map(|k| k.placed.iter().filter(|p| p.0 == sc).map(|p| p.1.clone())).collect();
                        for c in placed {
                            let f = crate::project::taken_flag(&c);
                            let (Sym::Flag(i), Sym::Actor { index, .. }) = (self.sym(e, &f)?, self.sym(e, &c)?) else { unreachable!() };
                            let skip = self.g.label();
                            self.op("FLAG", 1);
                            self.w(i.to_string());
                            self.op("JZ", -1);
                            self.w(&skip);
                            self.op("AREMOVE", 0);
                            self.b(INDEXES[index as usize]);
                            self.place(&skip);
                        }
                    }
                } else if t == "save.if_saved" {
                    let (els, end) = (self.g.label(), self.g.label());
                    self.op("JZ", -1);
                    self.w(&els);
                    self.opt_events(e, "then")?;
                    if e.get("else").is_some() {
                        self.op("JMP", 0);
                        self.w(&end);
                        self.place(&els);
                        self.opt_events(e, "else")?;
                        self.place(&end);
                    } else {
                        self.place(&els);
                    }
                }
            }
            "sound.music" | "sound.effect" => {
                let (key, kind, op) = if t == "sound.music" { ("music", "music", "MUSIC") } else { ("sound", "sound effect", "SFX") };
                let n = e.req(key)?;
                let id = n.str()?;
                match self.sym(&n, id)? {
                    Sym::Other(k) if k == kind => {}
                    _ => return Err(n.err(format!("\"{id}\" is not {}", if kind == "music" { "music" } else { "a sound effect" }))),
                }
                self.op(op, 0);
                self.w(format!("g_{}_{id}", if op == "MUSIC" { "mu" } else { "sf" }));
            }
            "sound.stop_music" => {
                self.op("MUSIC", 0);
                self.w("0");
            }
            "raw.bytecode" => {
                let h = e.req("hex")?;
                let s = h.str()?;
                if s.len() % 2 != 0 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
                    return Err(h.err("expected pairs of hex digits"));
                }
                for i in (0..s.len()).step_by(2) {
                    self.b(format!("${}", &s[i..i + 2]));
                }
            }
            _ => return Err(e.err(format!("\"{t}\": {LATER}"))),
        }
        if self.depth != start {
            // Every event leaves the stack as it found it.
            unreachable!("event {id} left the stack at {} (was {start})", self.depth);
        }
        Ok(())
    }

    /// The actor operand for an actorRef.
    /// An object's number in the engine's table, and its id.
    fn object(&self, n: &N) -> Result<(u8, String), String> {
        let id = n.str()?;
        match self.sym(n, id)? {
            Sym::Object(k) => Ok((k, id.to_owned())),
            _ => Err(n.err(format!("\"{id}\" is not an object"))),
        }
    }

    fn actor(&self, n: &N) -> Result<&'static str, String> {
        Ok(match n.str()? {
            "$self" => "SELF",
            "$player" => "0",
            id => match self.sym(n, id)? {
                Sym::Actor { scene, index } if Some(scene.as_str()) == self.cx.scene => {
                    // Leaked strings stay small: one per actor index.
                    INDEXES[index as usize]
                }
                Sym::Actor { .. } => return Err(n.err(format!("actor \"{id}\" is in another scene"))),
                _ => return Err(n.err(format!("\"{id}\" is not an actor"))),
            },
        })
    }

    /// The sprite of the actor an actorRef names, when the compiler can tell (not `$self`
    /// in a custom script, which any actor may call).
    fn sprite_of(&self, n: &N) -> Result<Option<String>, String> {
        Ok(match n.str()? {
            "$player" => Some(self.g.player_sprite.clone()),
            "$self" if self.cx.custom.is_some() => None,
            "$self" => match self.cx.actor {
                Some(a) => self.g.actor_sprites.get(a).cloned(),
                None => Some(self.g.player_sprite.clone()),
            },
            id => self.g.actor_sprites.get(id).cloned(),
        })
    }

    /// `menu`: the options shown (a mask: the unconditional ones, plus each condition that
    /// holds), then MENU, then the pick into `var` (or dropped: it's in engine.choice too).
    fn menu(&mut self, e: &N) -> Result<(), String> {
        let opts = e.req("options")?.arr()?;
        if !(2..=MENU_MAX).contains(&opts.len()) {
            return Err(e.err(format!("a menu has 2 to {MENU_MAX} options")));
        }
        let mut texts = vec![];
        let mut conds = vec![];
        for o in &opts {
            let (t, c) = match o.str() {
                Ok(_) => (o.clone(), None),
                Err(_) => (o.req("text")?, o.get("if")),
            };
            let s = t.str()?;
            if s.is_empty() || s.contains('{') || s.contains('\n') {
                return Err(t.err("an option is one line of text, without values"));
            }
            layout_width(s, 1, usize::MAX).map_err(|m| t.err(m))?;
            texts.push((t, s));
            conds.push(c);
        }
        let layout = menu_layout(e, &texts.iter().map(|(_, s)| *s).collect::<Vec<_>>())?;
        let n = opts.len() as i64;
        let start = e.opt_int_in("start", 0, n - 1)?.unwrap_or(0);
        let cancel = e.opt_int_in("cancel", 0, n - 1)?;
        let mut flags = 0;
        if layout.two {
            flags |= 1;
        }
        if e.opt_bool("wrap", false)? {
            flags |= 2;
        }
        if e.opt_bool("pause", false)? {
            flags |= 32; // MN_PAUSE: the game holds still while it is open
        }
        match e.opt_str("ink")? {
            None | Some("dark") => {}
            Some("light") => flags |= 4,
            Some(other) => return Err(e.err(format!("ink \"{other}\" is dark or light"))),
        }
        if layout.step == 2 {
            flags |= 16;
        }
        let (actor, dx, dy) = match e.get("cursor") {
            None => ("0", 0, 0),
            Some(c) => {
                flags |= 8;
                let a = self.actor(&c)?;
                // The hitbox's middle on the cursor's cell: 5 across (the '>' glyph's middle
                // and the space after it), 4 down (the letters' middle).
                let (w, h) = self.sprite_of(&c)?.and_then(|s| self.g.sprite_boxes.get(&s).copied()).unwrap_or((0, 0));
                (a, 5 - w / 2, 4 - h / 2)
            }
        };
        // The options shown: those without a condition, and each whose condition holds.
        let fixed: i32 = conds.iter().enumerate().filter(|(_, c)| c.is_none()).map(|(i, _)| 1 << i).sum();
        self.push_const(fixed);
        for (i, c) in conds.iter().enumerate() {
            if let Some(c) = c {
                let skip = self.g.label();
                self.cond(c)?;
                self.op("JZ", -1);
                self.w(&skip);
                self.push_const(1 << i);
                self.alu("ADD");
                self.place(&skip);
            }
        }
        let mut labels = vec![];
        for (t, s) in &texts {
            labels.push(self.text_in(t, s, &[], 1, usize::MAX)?.0);
        }
        self.op("MENU", 0);
        self.b(actor);
        self.b(n.to_string());
        self.b(layout.column.to_string());
        self.b(layout.column2.to_string());
        self.b(layout.row.to_string());
        self.b(flags.to_string());
        self.b(start.to_string());
        self.b(cancel.map_or("$FF".into(), |c| c.to_string()));
        self.b(((dx.clamp(-128, 127)) as u8).to_string());
        self.b(((dy.clamp(-128, 127)) as u8).to_string());
        for l in labels {
            self.w(l);
        }
        match e.get("var") {
            Some(v) => self.store(&v)?,
            None => self.op("DROP", -1),
        }
        Ok(())
    }

    /// Push engine value `name` (engine.saved, engine.level, ...); `v` for errors.
    fn engine_value(&mut self, v: &N, name: &str) -> Result<(), String> {
        if name == "carried" || name == "_used" {
            // The objects carried; (inventory.tap's) the object in hand, $FF none.
            self.op("INV", 1);
            self.b(if name == "carried" { "0" } else { "1" });
            return Ok(());
        }
        if name == "saved" {
            // 1 if there's a save: HASSAVE, which needs the save table.
            if !self.g.saves {
                return Err(v.err("engine.saved: no variable is saved, so there is never a save (tick \"saved\" on the ones a save keeps)"));
            }
            self.op("HASSAVE", 1);
            self.w("g_save");
            return Ok(());
        }
        let op = match name {
            "touch_col" => "ENGINE_TOUCH_COL",
            "touch_row" => "ENGINE_TOUCH_ROW",
            "touch_held" => "ENGINE_HELD",
            "_tap" => "ENGINE_TAP",
            "tick" => "ENGINE_TICK",
            "scene" => "ENGINE_SCENE",
            "room" => "ENGINE_ROOM",
            "choice" => "ENGINE_CHOICE",
            "level" => "ENGINE_LEVEL",
            other => return Err(v.err(format!("the engine has no value \"{other}\""))),
        };
        self.op("ENGINE", 1);
        self.b(op);
        Ok(())
    }

    fn push_const(&mut self, v: i32) {
        let v = wrap16(v as i64);
        if (0..=255).contains(&v) {
            self.op("PUSHB", 1);
            self.b(v.to_string());
        } else {
            self.op("PUSH", 1);
            self.w(v.to_string());
        }
    }

    fn alu(&mut self, name: &str) {
        let unary = matches!(name, "NOT" | "NEG" | "ABS");
        self.op("ALU", if unary { 0 } else { -1 });
        self.b(format!("ALU_{name}"));
    }

    fn load(&mut self, n: &N, id: &str) -> Result<(), String> {
        match self.sym(n, id)? {
            Sym::Global(i) => {
                self.op("LOAD", 1);
                self.b(i.to_string());
            }
            Sym::Flag(i) => {
                self.op("FLAG", 1);
                self.w(i.to_string());
            }
            Sym::Const(v) => self.push_const(v),
            Sym::SceneVar { scene, slot } => {
                if Some(scene.as_str()) != self.cx.scene {
                    return Err(n.err(format!("\"{id}\" belongs to scene \"{scene}\"")));
                }
                self.op("LOAD", 1);
                self.b(slot.to_string());
            }
            Sym::ActorVar { actor, n: k } => {
                if Some(actor.as_str()) != self.cx.actor {
                    return Err(n.err(format!("\"{id}\" can only be used in the scripts of actor \"{actor}\"")));
                }
                self.op("LOADL", 1);
                self.b(k.to_string());
            }
            Sym::Param { script, i } => {
                let Some((me, count)) = self.cx.custom.filter(|(s, _)| *s == script) else {
                    return Err(n.err(format!("\"{id}\" is a parameter of script \"{script}\"")));
                };
                let _ = me;
                let k = self.depth + count as i32 - i as i32 + 1; // past the return address and bank
                self.op("PICK", 1);
                self.b(k.to_string());
            }
            _ => return Err(n.err(format!("\"{id}\" is not a variable"))),
        }
        Ok(())
    }

    fn store(&mut self, n: &N) -> Result<(), String> {
        let id = n.str()?;
        match self.sym(n, id)? {
            Sym::Global(i) => {
                self.op("STORE", -1);
                self.b(i.to_string());
            }
            Sym::Flag(_) => return Err(n.err(format!("\"{id}\" is a flag: use flag.set"))),
            Sym::SceneVar { scene, slot } => {
                if Some(scene.as_str()) != self.cx.scene {
                    return Err(n.err(format!("\"{id}\" belongs to scene \"{scene}\"")));
                }
                self.op("STORE", -1);
                self.b(slot.to_string());
            }
            Sym::ActorVar { actor, n: k } => {
                if Some(actor.as_str()) != self.cx.actor {
                    return Err(n.err(format!("\"{id}\" can only be used in the scripts of actor \"{actor}\"")));
                }
                self.op("STOREL", -1);
                self.b(k.to_string());
            }
            Sym::Param { script, i } => {
                let Some((_, count)) = self.cx.custom.filter(|(s, _)| *s == script) else {
                    return Err(n.err(format!("\"{id}\" is a parameter of script \"{script}\"")));
                };
                self.depth -= 1;
                let k = self.depth + count as i32 - i as i32 + 1;
                self.depth += 1;
                self.op("PUT", -1);
                self.b(k.to_string());
            }
            _ => return Err(n.err(format!("\"{id}\" is not a variable"))),
        }
        Ok(())
    }

    /// A constant expression's value (16-bit, as the engine computes it).
    fn fold(&self, e: &N) -> Option<i32> {
        match e.v {
            Value::Num(v) if v.fract() == 0.0 => Some(wrap16(*v as i64)),
            Value::Obj(_) => {
                if let Some(c) = e.get("const") {
                    return match self.g.syms.get(c.str().ok()?) {
                        Some(Sym::Const(v)) => Some(*v),
                        _ => None,
                    };
                }
                let op = e.get("op")?.str().ok()?;
                if op == "rnd" {
                    return None;
                }
                let args: Vec<i32> = e.get("args")?.arr().ok()?.iter().map(|a| self.fold(a)).collect::<Option<_>>()?;
                let (a, b) = (*args.first()? as i64, args.get(1).copied().unwrap_or(0) as i64);
                let r = match (op, args.len()) {
                    ("+", 2) => a + b,
                    ("-", 2) => a - b,
                    ("*", 2) => a * b,
                    ("/", 2) => if b == 0 { 0 } else { a / b },
                    ("%", 2) => if b == 0 { a } else { a % b },
                    ("==", 2) => (a == b) as i64,
                    ("!=", 2) => (a != b) as i64,
                    ("<", 2) => (a < b) as i64,
                    ("<=", 2) => (a <= b) as i64,
                    (">", 2) => (a > b) as i64,
                    (">=", 2) => (a >= b) as i64,
                    ("and", 2) => (a != 0 && b != 0) as i64,
                    ("or", 2) => (a != 0 || b != 0) as i64,
                    ("min", 2) => a.min(b),
                    ("max", 2) => a.max(b),
                    ("neg", 1) => -a,
                    ("not", 1) => (a == 0) as i64,
                    ("abs", 1) => a.abs(),
                    _ => return None,
                };
                Some(wrap16(r))
            }
            _ => None,
        }
    }

    /// Whether an expression's value is always 0 or 1.
    fn is_bool(&self, e: &N) -> bool {
        if let Some(v) = self.fold(e) {
            return v == 0 || v == 1;
        }
        if let Some(Ok(id)) = e.get("var").map(|v| v.str()) {
            return matches!(self.g.syms.get(id), Some(Sym::Flag(_)));
        }
        e.get("object").is_some() || matches!(e.get("op").map(|o| o.str()), Some(Ok("==" | "!=" | "<" | "<=" | ">" | ">=" | "and" | "or" | "not")))
    }

    /// A condition: any value, tested against 0.
    fn cond(&mut self, e: &N) -> Result<(), String> {
        self.expr(e)
    }

    /// Push kind `k`'s count `what`: `taken` (its hidden count), `total` (how many are placed),
    /// `left` (not taken, in the whole world) or `here` (not taken, in the scene playing).
    fn collectable_count(&mut self, n: &N, k: &str, what: &str) -> Result<(), String> {
        let Some(info) = self.g.collectables.get(k).cloned() else {
            return Err(n.err(format!("\"{k}\" is not a kind of collectable")));
        };
        // n_S less the flags of scene S's taken ones.
        let left_in = |me: &mut Self, scene: &str| -> Result<(), String> {
            let flags: Vec<String> = info.placed.iter().filter(|p| p.0 == scene).map(|p| crate::project::taken_flag(&p.1)).collect();
            me.push_const(flags.len() as i32);
            for f in flags {
                me.load(n, &f)?;
                me.alu("SUB");
            }
            Ok(())
        };
        match what {
            "taken" => self.load(n, &info.got)?,
            "total" => self.push_const(info.total),
            "left" => {
                self.push_const(info.total);
                for (_, c) in &info.placed {
                    self.load(n, &crate::project::taken_flag(c))?;
                    self.alu("SUB");
                }
            }
            "here" => {
                let mut scenes: Vec<&str> = vec![];
                for (s, _) in &info.placed {
                    if !scenes.contains(&s.as_str()) {
                        scenes.push(s);
                    }
                }
                match self.cx.scene {
                    Some(sc) => left_in(self, sc)?,
                    None => {
                        // Not knowing the scene: each scene's count where engine.room is it.
                        self.push_const(0);
                        for s in scenes {
                            let room = self.g.rooms.get(s).copied().unwrap_or(0);
                            self.op("ENGINE", 1);
                            self.b("ENGINE_ROOM");
                            self.push_const(room as i32);
                            self.alu("EQ");
                            left_in(self, s)?;
                            self.alu("MUL");
                            self.alu("ADD");
                        }
                    }
                }
            }
            other => return Err(n.err(format!("a collectable's count is taken, total, left or here, not \"{other}\""))),
        }
        Ok(())
    }

    /// Push an expression's value.
    fn expr(&mut self, e: &N) -> Result<(), String> {
        if let Some(v) = self.fold(e) {
            self.push_const(v);
            return Ok(());
        }
        match e.v {
            Value::Obj(_) => {}
            _ => return Err(e.err("expected a whole number or an expression")),
        }
        if let Some(v) = e.get("var") {
            return self.load(&v, v.str()?);
        }
        if let Some(c) = e.get("const") {
            // A scene: the word the engine knows it by, to compare with engine.scene.
            let id = c.str()?;
            if let Sym::Scene(label) = self.sym(&c, id)? {
                self.op("PUSH", 1);
                self.w(label);
                return Ok(());
            }
            return Err(c.err(format!("\"{id}\" is not a constant or a scene")));
        }
        if let Some(v) = e.get("engine") {
            return self.engine_value(&v, v.str()?);
        }
        if let Some(on) = e.get("object") {
            // 1 if the object is near the player, or in a room ("here": this scene; carried;
            // nowhere: out of the world), else 0.
            let (k, _) = self.object(&on)?;
            if e.get("used").is_some() {
                // The object last picked in the inventory.
                self.op("INV", 1);
                self.b("1");
                self.push_const(k as i32);
                self.alu("EQ");
                return Ok(());
            }
            if let Some(d) = e.get("near") {
                let px = d.int_in(0, 255)?;
                self.op("OBJNEAR", 1);
                self.b(k.to_string());
                self.b(px.to_string());
                return Ok(());
            }
            let wn = e.req("in")?;
            self.op("OBJWHERE", 1);
            self.b(k.to_string());
            match wn.str()? {
                "here" => {
                    self.op("ENGINE", 1);
                    self.b("ENGINE_ROOM");
                }
                "carried" => self.push_const(0xFF),
                "nowhere" => self.push_const(crate::engine::ram::OB_GONE as i32),
                sid => match self.g.rooms.get(sid) {
                    Some(&room) => self.push_const(room as i32),
                    None => return Err(wn.err(format!("\"{sid}\" isn't a scene, here, carried or nowhere"))),
                },
            }
            self.alu("EQ");
            return Ok(());
        }
        if let Some(k) = e.get("collectable") {
            let what = match e.get("count") {
                Some(c) => c.str()?.to_owned(),
                None => "taken".to_owned(),
            };
            return self.collectable_count(&k, k.str()?, &what);
        }
        if let Some(a) = e.get("actor") {
            let a = self.actor(&a)?;
            let p = e.req("prop")?;
            let prop = match p.str()? {
                "x" => "0",
                "y" => "1",
                "direction" => "2",
                "visible" => "3",
                s => return Err(p.err(format!("unknown property \"{s}\""))),
            };
            self.op("AGET", 1);
            self.b(a);
            self.b(prop);
            return Ok(());
        }
        let opn = e.req("op")?;
        let op = opn.str()?;
        let args = e.req("args")?.arr()?;
        let unary = matches!(op, "neg" | "not" | "abs" | "rnd");
        if args.len() != if unary { 1 } else { 2 } {
            return Err(e.err(format!("\"{op}\" takes {} argument(s)", if unary { 1 } else { 2 })));
        }
        if op == "and" || op == "or" {
            for a in &args {
                self.expr(a)?;
                if !self.is_bool(a) {
                    self.push_const(0);
                    self.alu("NE");
                }
            }
            self.alu(if op == "and" { "AND" } else { "OR" });
            return Ok(());
        }
        for a in &args {
            self.expr(a)?;
        }
        let name = match op {
            "+" => "ADD",
            "-" => "SUB",
            "*" => "MUL",
            "/" => "DIV",
            "%" => "MOD",
            "==" => "EQ",
            "!=" => "NE",
            "<" => "LT",
            "<=" => "LE",
            ">" => "GT",
            ">=" => "GE",
            "min" => "MIN",
            "max" => "MAX",
            "neg" => "NEG",
            "not" => "NOT",
            "abs" => "ABS",
            "rnd" => {
                self.op("RND", 0);
                return Ok(());
            }
            _ => return Err(opn.err(format!("unknown operator \"{op}\""))),
        };
        self.alu(name);
        Ok(())
    }

    /// A text page: pushes its values and returns the string's label and the value count.
    fn text(&mut self, n: &N, options: &[&str]) -> Result<(String, i32), String> {
        let s = n.str()?;
        self.text_of(n, s, options)
    }

    /// `options` are the option lines as drawn, indented for the cursor.
    fn text_of(&mut self, n: &N, s: &str, options: &[&str]) -> Result<(String, i32), String> {
        self.text_max(n, s, options, TEXT_LINES - options.len())
    }

    /// As text_of, the text in at most `max_lines` lines.
    fn text_max(&mut self, n: &N, s: &str, options: &[&str], max_lines: usize) -> Result<(String, i32), String> {
        self.text_in(n, s, options, max_lines, TEXT_COLS)
    }

    /// As text_max, wrapped to `cols` characters.
    fn text_in(&mut self, n: &N, s: &str, options: &[&str], max_lines: usize, cols: usize) -> Result<(String, i32), String> {
        let (body, ids) = layout_width(s, max_lines, cols).map_err(|m| n.err(m))?;
        // The engine pops the first value first, so push them last to first.
        for id in ids.iter().rev() {
            let (head, what) = id.split_once('.').unwrap_or((id.as_str(), "taken"));
            match id.strip_prefix("engine.") {
                Some(v) => self.engine_value(n, v)?,
                // A kind of collectable: {$k_gem} its count taken, {$k_gem.total} and so on.
                None if self.g.collectables.contains_key(head) => self.collectable_count(n, head, what)?,
                None => self.load(n, id)?,
            }
        }
        let mut bytes = body;
        for o in options {
            bytes.push(10);
            bytes.extend(o.bytes());
        }
        bytes.push(0);
        let label = self.g.label();
        self.data.push(format!("{label}:"));
        self.data.push(db_string(&bytes));
        self.data_size += bytes.len();
        Ok((label, ids.len() as i32))
    }
}

const INDEXES: [&str; 16] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15"];

/// The widest a value prints: "-32768".
const VALUE_WIDTH: usize = 6;

/// Lay text out for the text box: word-wrapped to TEXT_COLS, at most `max_lines` lines.
/// `{$id}` becomes byte 1 (a value, popped when drawn). Returns the bytes (without the
/// final 0) and the ids of the values in order.
pub fn layout(s: &str, max_lines: usize) -> Result<(Vec<u8>, Vec<String>), String> {
    layout_width(s, max_lines, TEXT_COLS)
}

/// The most options a menu has (engine/ram.s, MENU_MAX).
pub const MENU_MAX: usize = 8;

/// Where a menu's options go, in printed text's cells: the cursor's column (the option's text
/// is two to its right), the second column's when there are two, the first row, and the rows
/// from one line of options to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuLayout {
    pub column: usize,
    pub column2: usize,
    pub row: usize,
    pub two: bool,
    pub step: usize,
}

impl MenuLayout {
    /// The cursor's column and the row of slot `k` (the k-th option shown).
    pub fn slot(&self, k: usize) -> (usize, usize) {
        if self.two {
            (if k % 2 == 1 { self.column2 } else { self.column }, self.row + k / 2 * self.step)
        } else {
            (self.column, self.row + k * self.step)
        }
    }
}

/// Place a menu of these options: from `column` (None: centred), on `row`, in one column or
/// `two`, lines `step` rows apart (1 or 2). The second column's cursor is two cells after the
/// widest option. The error says what doesn't fit.
pub fn menu_place(texts: &[&str], column: Option<usize>, row: usize, two: bool, step: usize) -> Result<MenuLayout, String> {
    let widest = texts.iter().map(|t| t.len()).max().unwrap_or(0);
    let width = if two { 2 * widest + 6 } else { widest + 2 };
    if width > PT_COLS {
        return Err(format!("the menu is {width} columns wide (a cursor, a space and the widest option{}); {PT_COLS} fit", if two { ", twice, and two spaces" } else { "" }));
    }
    let column = column.unwrap_or((PT_COLS - width) / 2);
    if column + width > PT_COLS {
        return Err(format!("the menu is {width} columns wide: from column {column} it goes past the right edge (column {})", PT_COLS - 1));
    }
    let lines = if two { texts.len().div_ceil(2) } else { texts.len() };
    let last = row + (lines - 1) * step;
    if last >= PT_ROWS {
        return Err(format!("the menu's last option would be on row {last}: the bottom row is {}", PT_ROWS - 1));
    }
    Ok(MenuLayout { column, column2: column + widest + 4, row, two, step })
}

fn menu_layout(e: &N, texts: &[&str]) -> Result<MenuLayout, String> {
    let row = e.req("row")?.int_in(0, PT_ROWS as i64 - 1)? as usize;
    let column = match e.get("column") {
        None => None,
        Some(c) if c.str().is_ok_and(|s| s == "center") => None,
        Some(c) => Some(c.int_in(0, PT_COLS as i64 - 1)? as usize),
    };
    let two = e.opt_int_in("columns", 1, 2)?.unwrap_or(1) == 2;
    let step = e.opt_int_in("spacing", 1, 2)?.unwrap_or(1) as usize;
    menu_place(texts, column, row, two, step).map_err(|m| e.err(m))
}

/// Whether `text.print` text fits: one line the font has, as wide as the cells from `column`
/// (None: centred) to the right edge, a value counting as its widest, "-32768". The editor
/// shows the same message.
pub fn check_print(s: &str, column: Option<usize>) -> Result<(), String> {
    let (body, ids) = layout_width(s, 1, usize::MAX).map_err(|m| m.replace("text takes 2 lines; 1 fit", "printed text is one line"))?;
    let width = body.len() + ids.len() * (VALUE_WIDTH - 1);
    let room = PT_COLS - column.unwrap_or(0);
    if width > room {
        let from = column.map_or(String::new(), |c| format!(" from column {c}"));
        return Err(format!("the text takes {width} columns (a value counts as {VALUE_WIDTH}); {room} fit{from}"));
    }
    Ok(())
}

/// As layout, wrapped to `cols` characters.
pub fn layout_width(s: &str, max_lines: usize, cols: usize) -> Result<(Vec<u8>, Vec<String>), String> {
    enum Tok {
        Ch(u8),
        Val,
    }
    let mut ids = vec![];
    let mut lines: Vec<Vec<u8>> = vec![];
    for para in s.split('\n') {
        // Words of tokens.
        let mut words: Vec<Vec<Tok>> = vec![vec![]];
        let mut rest = para;
        while let Some(c) = rest.chars().next() {
            if let Some(after) = rest.strip_prefix("{$") {
                let end = after.find('}').ok_or("a {$ has no closing }")?;
                ids.push(after[..end].to_owned());
                words.last_mut().unwrap().push(Tok::Val);
                rest = &after[end + 1..];
                continue;
            }
            rest = &rest[c.len_utf8()..];
            if c == ' ' {
                words.push(vec![]);
            } else if c.is_ascii_lowercase() || (' '..='_').contains(&c) {
                words.last_mut().unwrap().push(Tok::Ch(c as u8));
            } else {
                return Err(format!("the font has no '{c}'"));
            }
        }
        let width = |w: &[Tok]| w.iter().map(|t| if matches!(t, Tok::Val) { VALUE_WIDTH } else { 1 }).sum::<usize>();
        let mut line: Vec<u8> = vec![];
        let mut used = 0;
        for word in words {
            let ww = width(&word);
            if used > 0 && used + 1 + ww > cols {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            if used > 0 {
                line.push(b' ');
                used += 1;
            }
            if ww > cols {
                return Err(format!("a word is longer than a line ({cols} characters)"));
            }
            for t in word {
                line.push(match t {
                    Tok::Ch(c) => c,
                    Tok::Val => 1,
                });
            }
            used += ww;
        }
        lines.push(line);
    }
    if lines.len() > max_lines {
        return Err(format!("text takes {} lines; {max_lines} fit", lines.len()));
    }
    Ok((lines.join(&10u8), ids))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_wraps_and_marks_values() {
        let (b, ids) = layout("You got {$p_amount} coins.\nNow you have {$v_coins}.", 3).unwrap();
        assert_eq!(b, b"You got \x01 coins.\nNow you have \x01.");
        assert_eq!(ids, ["p_amount", "v_coins"]);
        let (b, _) = layout("Hello, traveller! The garden is through the door to the east.", 3).unwrap();
        assert_eq!(String::from_utf8(b).unwrap(), "Hello, traveller! The garden is\nthrough the door to the east.");
        assert!(layout("a\nb\nc\nd", 3).unwrap_err().contains("4 lines"));
        assert!(layout("caf\u{e9}", 3).unwrap_err().contains("font"));
        // A value counts as 6 characters.
        let (b, _) = layout("12345678901234567890123456 {$x}", 3).unwrap();
        assert_eq!(b.iter().filter(|&&c| c == 10).count(), 1);
    }

    #[test]
    fn strings_for_the_assembler() {
        assert_eq!(db_string(b"Hi \"x\"\n\x01"), "        .db \"Hi \", 34, \"x\", 34, 10, 1");
    }
}
