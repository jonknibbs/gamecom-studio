//! Play: the game in the emulator, under the user's BIOS dumps or the studio's open BIOS
//! (`bios/bios.s`). Under the dumps it boots, taps the Cartridge icon and waits for the game as
//! fast as it can; the open BIOS starts the game at once. Then it runs at the LCD's rate with
//! the keyboard and the mouse.

use std::path::PathBuf;


/// Frames from power-on until the BIOS menu takes a tap, how long the tap is held, and the
/// frames until the launched cart runs (the tests use the same numbers).
pub const MENU_FRAMES: u32 = 700;
pub const TAP_FRAMES: u32 = 30;
pub const LAUNCH_FRAMES: u32 = 400;
pub const LAUNCHED: u32 = MENU_FRAMES + TAP_FRAMES + LAUNCH_FRAMES;
/// Under the open BIOS, which runs the cart at once: frames for the engine to set its first
/// scene up, and how long to wait for a watched tick counter to move.
pub const OPEN_LAUNCHED: u32 = 30;
const OPEN_TICK_WAIT: u32 = 120;
/// Where the BIOS menu's Cartridge icon is.
const CART_ICON: (u32, u32) = (30, 40);
/// The emulator's frame rate.
pub const FPS: f64 = 59.73;

/// Keys for the console's buttons: arrows, Z (A), X (B), C, V (D), Enter (Pause).
pub const KEYS: [(egui::Key, u16); 9] = crate::keys::CONSOLE;

/// The folder holding the user's BIOS dumps; where to look first.
pub fn default_bios_dir() -> Option<PathBuf> {
    gc_core::bios::default_rom_dir().filter(|d| gc_core::Bios::find_paths_in_dir(d).is_ok())
}

/// The BIOS a console boots.
#[derive(Clone, Debug, PartialEq)]
pub enum BiosChoice {
    /// The user's dumps, in this folder: the console's own menu starts the game.
    Dumps(PathBuf),
    /// The studio's open BIOS: no menu, the game starts at once. Nothing to find or choose.
    Open,
}

impl BiosChoice {
    /// The dumps in `dir`, or where gc-core looks first; the open BIOS without them.
    pub fn find(dir: Option<PathBuf>) -> BiosChoice {
        dir.or_else(default_bios_dir).map_or(BiosChoice::Open, BiosChoice::Dumps)
    }

    fn load(&self) -> Result<gc_core::Bios, String> {
        match self {
            BiosChoice::Dumps(dir) => gc_core::Bios::find_in_dir(dir).map_err(|e| e.to_string()),
            BiosChoice::Open => {
                let img = gc_studio::bios::images();
                gc_core::Bios::from_bytes(&img.internal, &img.kernel).map_err(|e| e.to_string())
            }
        }
    }
}

/// A variable the live watch shows: where the build put it in RAM.
#[derive(Clone, Debug, PartialEq)]
pub struct Watched {
    pub id: String,
    pub name: String,
    pub addr: u16,
    /// A flag's bit in its byte; None for a number (a big-endian 16-bit word).
    pub bit: Option<u8>,
    /// A scene's or an actor's variable: the scene it belongs to (None: the game's).
    pub scene: Option<String>,
    /// An actor's variable: the actor's name.
    pub actor: Option<String>,
}

/// The game's variables from a build's map, then each scene's and each actor's, by name (the
/// names from the project, which the map leaves out for scenes' and actors' variables).
pub fn watch_list(map: &str, p: &crate::project::Project) -> Vec<Watched> {
    let map: serde_json::Value = serde_json::from_str(map).unwrap_or_default();
    let scenes = crate::model::scenes(p);
    let scene = |id: &str| scenes.iter().find(|s| s.id() == id).map(|s| s.scene.clone()).unwrap_or_default();
    let mut out: Vec<Watched> = map["variables"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, v)| {
            let sid = v["scene"].as_str();
            let (name, actor) = match (v["kind"].as_str(), sid) {
                (Some("scene"), Some(s)) => (scene(s)["variables"][id]["name"].as_str().map(str::to_owned), None),
                (Some("actor"), Some(s)) => {
                    let a = &scene(s)["actors"][v["actor"].as_str()?];
                    (a["variables"][id]["name"].as_str().map(str::to_owned), Some(a["name"].as_str().unwrap_or("?").to_owned()))
                }
                _ => (v["name"].as_str().map(str::to_owned), None),
            };
            Some(Watched {
                id: id.clone(),
                name: name.unwrap_or_else(|| id.clone()),
                addr: u16::from_str_radix(v["address"].as_str()?, 16).ok()?,
                bit: if v["kind"] == "flag" { Some(v["bit"].as_u64()? as u8) } else { None },
                scene: sid.map(str::to_owned),
                actor,
            })
        })
        .collect();
    out.sort_by_key(|w| (w.scene.is_some(), w.actor.clone().map(|a| a.to_lowercase()), w.name.to_lowercase()));
    out
}

/// The script trace: each event as it starts, caught where the VM fetches an opcode (a
/// breakpoint at `vm.next` while it's on), whose script PC (rr12) is an event's address in
/// the thread's bank.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// Catching events (the breakpoint is set).
    pub on: bool,
    next: u16,
    threads: u16,
    /// Event ids by bank and address (an address can start more than one: a comment, a
    /// loop and its first event).
    events: std::collections::HashMap<(u8, u16), Vec<String>>,
    /// The newest last, at most `TRACE_LINES`.
    pub log: std::collections::VecDeque<Traced>,
    /// Each event's line to read and where it is, as found in the project.
    pub text: std::collections::HashMap<String, (String, String)>,
}

/// An event starting: the frame, the thread (0-7), its owner (an actor's index, 255 the
/// scene) and the event (ids starting at its address).
#[derive(Clone, Debug, PartialEq)]
pub struct Traced {
    pub frame: u32,
    pub thread: u8,
    pub owner: u8,
    pub events: Vec<String>,
}

pub const TRACE_LINES: usize = 400;

/// The trace's addresses and events from a build's map (None from a map without them).
pub fn trace(map: &str) -> Option<Trace> {
    let map: serde_json::Value = serde_json::from_str(map).ok()?;
    let at = |s: &serde_json::Value| -> Option<(u8, u16)> {
        let (b, a) = s.as_str()?.split_once(':')?;
        Some((u8::from_str_radix(b, 16).unwrap_or(0), u16::from_str_radix(a, 16).ok()?))
    };
    let mut events: std::collections::HashMap<(u8, u16), Vec<String>> = Default::default();
    for (id, a) in map["events"].as_object()? {
        if let Some(k) = at(a) {
            events.entry(k).or_default().push(id.clone());
        }
    }
    let (next, threads) = (at(&map["vm"]["next"])?.1, at(&map["vm"]["threads"])?.1);
    Some(Trace { on: false, next, threads, events, log: Default::default(), text: Default::default() })
}

/// Where the engine keeps the scene playing, and each scene's word there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playing {
    pub addr: u16,
    pub scenes: Vec<(u16, String)>,
}

/// The scene playing, from a build's map (None from a map without it).
pub fn playing(map: &str) -> Option<Playing> {
    let map: serde_json::Value = serde_json::from_str(map).ok()?;
    let addr = u16::from_str_radix(map["playing"].as_str()?, 16).ok()?;
    let scenes = map["scenes"]
        .as_object()?
        .iter()
        .filter_map(|(id, a)| Some((u16::from_str_radix(a.as_str()?.rsplit(':').next()?, 16).ok()?, id.clone())))
        .collect();
    Some(Playing { addr, scenes })
}

pub struct Console {
    pub sys: gc_core::System,
    pub frames: u32,
    /// Real time not yet run, in frames.
    behind: f64,
    /// The variables shown while the game plays.
    pub watch: Vec<Watched>,
    /// How to tell the scene playing, for its variables and its actors'.
    pub playing: Option<Playing>,
    /// The script trace, when the build's map has what it needs.
    pub trace: Option<Trace>,
    bios: BiosChoice,
    rom: Vec<u8>,
    /// The engine's tick counter, when the cart counts as running once it moves.
    ticking: Option<Ticking>,
    /// Held still: `advance` runs nothing (`frame` still steps one).
    pub paused: bool,
    /// The speaker's filter, for `sound`.
    stage: gc_host::audio_output::OutputStage,
}

struct Ticking {
    addr: u16,
    last: u16,
    /// Frames in a row it counted up (by one or two: a tick a frame, near enough).
    moves: u8,
}

/// A label's address in a build's symbols (`BB:AAAA name` lines).
pub fn symbol(sym: &str, name: &str) -> Option<u16> {
    sym.lines().find_map(|l| {
        let (at, n) = l.split_once(' ')?;
        (n == name).then(|| u16::from_str_radix(at.get(3..)?, 16).ok()).flatten()
    })
}

/// The console at the BIOS menu, ready for the tap: the first 700 frames are the same whatever
/// the cart, so they run once a session. The BIOS reads the cart when it's launched, so a later
/// console loads this state and swaps its own cart in.
struct Warm {
    bios_dir: PathBuf,
    /// The cart in the slot when the state was saved (loading checks it).
    rom: Vec<u8>,
    state: Vec<u8>,
}

static WARM: std::sync::Mutex<Option<Warm>> = std::sync::Mutex::new(None);

impl Console {
    /// A console with `bios` and `rom` in slot 1, powered on; or, under dumps, at the BIOS
    /// menu, if a console with these dumps got there before in this session.
    pub fn new(bios: &BiosChoice, rom: &[u8]) -> Result<Console, String> {
        let mut c = Console::cold(bios, rom)?;
        let BiosChoice::Dumps(bios_dir) = bios else { return Ok(c) };
        let warm = WARM.lock().unwrap();
        if let Some(w) = warm.as_ref().filter(|w| &w.bios_dir == bios_dir)
            && let Ok(old) = gc_core::Cart::from_bytes(&w.rom)
        {
            let new = c.sys.eject_cart(0);
            c.sys.insert_cart(0, old);
            let loaded = c.sys.load_state(&w.state).is_ok();
            c.sys.insert_cart(0, new.expect("just inserted"));
            if loaded {
                c.frames = MENU_FRAMES;
            } else {
                c = Console::cold(bios, rom)?;
            }
        }
        Ok(c)
    }

    /// A console powered on, without the kept menu state.
    pub fn cold(bios: &BiosChoice, rom: &[u8]) -> Result<Console, String> {
        let mut sys = gc_core::System::new(bios.load()?);
        sys.insert_cart(0, gc_core::Cart::from_bytes(rom).map_err(|e| format!("{e:?}"))?);
        Ok(Console {
            sys,
            frames: 0,
            behind: 0.0,
            watch: vec![],
            playing: None,
            trace: None,
            bios: bios.clone(),
            rom: rom.to_vec(),
            ticking: None,
            paused: false,
            stage: Default::default(),
        })
    }

    /// Keep the state at the BIOS menu for the next console, unless one is kept for these dumps.
    fn keep_warm(&self) {
        let BiosChoice::Dumps(dir) = &self.bios else { return };
        let mut w = WARM.lock().unwrap();
        if w.as_ref().is_none_or(|w| &w.bios_dir != dir) {
            *w = Some(Warm { bios_dir: dir.clone(), rom: self.rom.clone(), state: self.sys.save_state() });
        }
    }

    /// Frames from power-on until the game counts as running, if its tick counter (when
    /// watched) hasn't said so first.
    fn launch_frames(&self) -> u32 {
        match self.bios {
            BiosChoice::Dumps(_) => LAUNCHED,
            BiosChoice::Open if self.ticking.is_some() => OPEN_TICK_WAIT,
            BiosChoice::Open => OPEN_LAUNCHED,
        }
    }

    /// How far the console has got through starting the cart, 0-1; 1 once it plays.
    pub fn progress(&self) -> f32 {
        if self.launched() { 1.0 } else { (self.frames as f32 / self.launch_frames() as f32).min(0.99) }
    }

    /// A variable's value in the running game: a number, or 0 or 1 for a flag.
    pub fn read(&self, w: &Watched) -> i32 {
        match w.bit {
            Some(b) => (self.sys.peek(w.addr) >> b & 1) as i32,
            None => i16::from_be_bytes([self.sys.peek(w.addr), self.sys.peek(w.addr.wrapping_add(1))]) as i32,
        }
    }

    /// At the VM's fetch: the event starting there, if the script's PC is one's address.
    fn traced(&mut self) {
        use gc_studio::engine::ram::{MAX_THREADS, T_BANK, T_OWNER, THREAD_SIZE};
        let Some(t) = &self.trace else { return };
        let (pc, rec) = (self.sys.cpu().rr(12), self.sys.cpu().rr(14));
        let k = rec.wrapping_sub(t.threads);
        if k % THREAD_SIZE != 0 || k / THREAD_SIZE >= MAX_THREADS as u16 {
            return; // not the VM (the same address in another bank)
        }
        let bank = self.sys.peek(rec + T_BANK);
        let Some(ids) = t.events.get(&(bank, pc)) else { return };
        let line = Traced { frame: self.frames, thread: (k / THREAD_SIZE) as u8, owner: self.sys.peek(rec + T_OWNER), events: ids.clone() };
        let t = self.trace.as_mut().unwrap();
        if t.log.len() == TRACE_LINES {
            t.log.pop_front();
        }
        t.log.push_back(line);
    }

    /// The id of the scene playing, once the game has started one.
    pub fn scene_playing(&self) -> Option<&str> {
        let p = self.playing.as_ref()?;
        let word = u16::from_be_bytes([self.sys.peek(p.addr), self.sys.peek(p.addr.wrapping_add(1))]);
        p.scenes.iter().find(|(w, _)| *w == word).map(|(_, id)| id.as_str())
    }

    /// Change a variable in the running game (numbers are clamped to 16 bits).
    pub fn write(&mut self, w: &Watched, v: i32) {
        match w.bit {
            Some(b) => {
                let byte = self.sys.peek(w.addr);
                self.sys.poke(w.addr, if v != 0 { byte | 1 << b } else { byte & !(1 << b) });
            }
            None => {
                let [hi, lo] = (v.clamp(-32768, 32767) as i16).to_be_bytes();
                self.sys.poke(w.addr, hi);
                self.sys.poke(w.addr.wrapping_add(1), lo);
            }
        }
    }

    pub fn launched(&self) -> bool {
        self.frames >= self.launch_frames() || self.ticking.as_ref().is_some_and(|t| t.moves >= 3)
    }

    /// Count the cart as running once the engine's tick counter (at `addr`, from the build's
    /// symbols) moves, about 130 frames before the fixed count (Preview, to hear the start).
    pub fn start_when_ticking(&mut self, addr: u16) {
        self.ticking = Some(Ticking { addr, last: 0, moves: 0 });
    }

    /// One frame of the boot-and-launch sequence.
    pub fn launch_step(&mut self) {
        if self.bios == BiosChoice::Open {
            return self.frame();
        }
        match self.frames {
            MENU_FRAMES => {
                self.keep_warm();
                self.sys.input_mut().set_stylus_pixel(CART_ICON.0, CART_ICON.1);
            }
            f if f == MENU_FRAMES + TAP_FRAMES => self.sys.input_mut().stylus = None,
            _ => {}
        }
        self.frame();
    }

    pub fn frame(&mut self) {
        let on = self.trace.as_ref().filter(|t| t.on).map(|t| t.next);
        if on.is_some() != !self.sys.breakpoints().is_empty() {
            self.sys.set_breakpoints(on.into_iter().collect());
        }
        // A breakpoint stops the frame part way; going on runs to the same vblank.
        while let gc_core::StopReason::Breakpoint(_) = self.sys.run_frame() {
            self.traced();
        }
        self.frames += 1;
        let tapped = self.bios == BiosChoice::Open || self.frames > MENU_FRAMES + TAP_FRAMES;
        if tapped && !self.launched()
            && let Some(t) = &mut self.ticking
        {
            let now = u16::from_be_bytes([self.sys.peek(t.addr), self.sys.peek(t.addr.wrapping_add(1))]);
            t.moves = if (1..=2).contains(&now.wrapping_sub(t.last)) { t.moves + 1 } else { 0 };
            t.last = now;
        }
    }

    /// One frame with `buttons` held (Play's Step a frame, while paused).
    pub fn step(&mut self, buttons: u16) {
        self.sys.input_mut().buttons = buttons;
        self.frame();
    }

    /// Advance by `dt` seconds of real time: the launch sequence as fast as it goes (in
    /// slices, so the window stays responsive), then the game at the LCD's rate.
    pub fn advance(&mut self, dt: f64, buttons: u16) {
        self.advance_with(dt, buttons, |_| {});
    }

    /// `advance`, calling `each` after every frame once the cart runs (Preview reads the
    /// row playing and the sound frame by frame).
    pub fn advance_with(&mut self, dt: f64, buttons: u16, mut each: impl FnMut(&mut Console)) {
        if self.paused && self.launched() {
            self.behind = 0.0;
            return;
        }
        if !self.launched() {
            for _ in 0..120 {
                if self.launched() {
                    break;
                }
                self.launch_step();
            }
            // The BIOS's sounds while the cart starts aren't the game's.
            self.sys.audio_mut().clear_samples();
            return;
        }
        self.behind = (self.behind + dt * FPS).min(4.0); // after a stall, don't race to catch up
        self.sys.input_mut().buttons = buttons;
        while self.behind >= 1.0 {
            self.frame();
            self.behind -= 1.0;
            each(self);
        }
    }

    pub fn image(&self) -> egui::ColorImage {
        egui::ColorImage::from_rgba_unmultiplied([200, 160], &self.sys.framebuffer_rgba())
    }

    /// Catch the game's sound for `sound` (Play; off by default, as nothing would take it).
    pub fn hear(&mut self) {
        self.sys.audio_mut().set_capture(true);
    }

    /// The game's sound since the last call, through the console's speaker (-1 to 1, 48 kHz):
    /// none from the BIOS while the cart starts (`advance` drops it).
    pub fn sound(&mut self) -> Vec<f32> {
        let stage = &mut self.stage;
        self.sys.audio_mut().drain_speaker_samples().map(|s| stage.process(s) / 32768.0).collect()
    }

    /// The screen as a PNG, 200 by 160.
    pub fn screenshot(&self) -> Vec<u8> {
        gc_host::png::encode_rgba(200, 160, &self.sys.framebuffer_rgba())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(mut c: Console, frames: u32) -> Console {
        while !c.launched() {
            c.launch_step();
        }
        for _ in 0..frames {
            c.frame();
        }
        c
    }

    /// Under the real BIOS (skipped without it): a console started from the kept menu state,
    /// kept with another cart in the slot, plays its own cart as one powered on does.
    #[test]
    fn a_warm_console_launches_its_own_cart() {
        let Some(bios) = default_bios_dir().map(BiosChoice::Dumps) else { return };
        let rom = |name: &str| {
            let p = crate::template::blank_project(name);
            gc_studio::build(&p.mem_files()).map_err(|f| f.errors[0].to_string()).unwrap().rom
        };
        let (a, b) = (rom("First"), rom("Second"));
        assert_ne!(a, b);
        launch(Console::cold(&bios, &a).unwrap(), 0).keep_warm(); // a no-op if a test got there first
        let cold = launch(Console::cold(&bios, &b).unwrap(), 60);
        let warm = Console::new(&bios, &b).unwrap();
        assert_eq!(warm.frames, MENU_FRAMES, "started at the menu");
        let warm = launch(warm, 60);
        assert_eq!(warm.sys.framebuffer_rgba(), cold.sys.framebuffer_rgba());
        assert_eq!(warm.sys.peek(0xE500), cold.sys.peek(0xE500));
    }

    /// Paused, time runs nothing and a step runs one frame (with the keys held then); the game's sound comes a frame's
    /// worth at a time once it runs, none while the console starts; a screenshot is a PNG.
    #[test]
    fn pause_step_sound_and_screenshot() {
        let p = crate::template::blank_project("T");
        let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let mut c = Console::new(&BiosChoice::Open, &b.rom).unwrap();
        c.hear();
        c.advance(0.0, 0);
        assert!(c.sound().is_empty(), "nothing while starting");
        while !c.launched() {
            c.advance(0.0, 0);
        }
        c.sound();
        c.advance(1.0 / FPS, 0);
        let n = c.sound().len();
        assert!((780..=820).contains(&n), "a frame's sound at 48 kHz: {n}");
        c.paused = true;
        let at = c.frames;
        c.advance(1.0, 0);
        assert_eq!(c.frames, at, "paused");
        c.step(1);
        assert_eq!(c.frames, at + 1, "a step");
        assert_eq!(c.sys.input_mut().buttons, 1, "with the keys held now");
        let png = c.screenshot();
        assert_eq!(crate::model::png_size(&png), Some((200, 160)));
    }

    #[test]
    fn the_watch_list_comes_from_the_map_by_name() {
        let map = r#"{"variables": {
            "v_talks": {"name": "talks", "kind": "number", "address": "E502"},
            "v_met": {"name": "Met", "kind": "flag", "address": "E700", "bit": 3}
        }, "scenes": {}}"#;
        let p = crate::template::blank_project("T");
        let w = watch_list(map, &p);
        assert_eq!(w.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["Met", "talks"]);
        assert_eq!((w[0].addr, w[0].bit), (0xE700, Some(3)));
        assert_eq!((w[1].addr, w[1].bit), (0xE502, None));
        assert!(watch_list("not json", &p).is_empty());
        assert_eq!(playing(map), None);
    }

    /// The trace catches each event as it starts, in order, in the thread that runs it, and an
    /// event in a loop each time round; off, it catches nothing and sets no breakpoint.
    #[test]
    fn the_trace_catches_events_as_they_start() {
        let p = crate::model::update_scene(&crate::template::blank_project("T"), "sc_start", |s| {
            s["variables"] = serde_json::json!({ "v_n": { "name": "n" } });
            s["scripts"]["init"] = serde_json::json!([
                { "id": "t_1", "type": "var.set", "var": "v_n", "value": 1 },
                { "id": "t_2", "type": "control.wait", "ticks": 20 },
                { "id": "t_3", "type": "control.loop", "body": [
                    { "id": "t_4", "type": "var.add", "var": "v_n", "value": 1 },
                    { "id": "t_5", "type": "control.wait", "ticks": 10 } ] } ]);
        });
        let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let run = |on: bool| {
            let mut c = Console::new(&BiosChoice::Open, &b.rom).unwrap();
            c.trace = trace(&b.map);
            c.trace.as_mut().unwrap().on = on;
            (0..120).for_each(|_| c.frame());
            c
        };
        let off = run(false);
        assert!(off.trace.as_ref().unwrap().log.is_empty() && off.sys.breakpoints().is_empty());
        let c = run(true);
        let t = c.trace.as_ref().unwrap();
        // (The loop starts where its first event does.)
        let ids: Vec<String> = t.log.iter().map(|l| l.events.iter().filter(|e| *e != "t_3").cloned().collect::<Vec<_>>().join("+")).collect();
        assert_eq!(&ids[..5], ["t_1", "t_2", "t_4", "t_5", "t_4"], "{ids:?}");
        assert!(t.log.iter().all(|l| l.owner == 0xFF && l.thread == t.log[0].thread), "the scene's thread");
        let (f2, f4) = (t.log[1].frame, t.log[2].frame);
        assert!((19..=22).contains(&(f4 - f2)), "the wait between: {f2} to {f4}");
        let count = |id: &str| t.log.iter().filter(|l| l.events.iter().any(|e| e == id)).count();
        assert!(count("t_4") >= 8 && count("t_4") == count("t_5"), "once each time round: {} and {}", count("t_4"), count("t_5"));
    }

    /// A built game's map: the scene's variable and the actor's, named from the project, after
    /// the game's; the scene playing told from the engine's word for it.
    #[test]
    fn the_watch_list_has_scene_and_actor_variables() {
        let p = crate::model::update_scene(&crate::template::blank_project("T"), "sc_start", |s| {
            s["variables"] = serde_json::json!({ "v_visits": { "name": "visits", "initial": 2 } });
            s["actors"]["a_1"] = serde_json::json!({ "name": "Guard", "sprite": "sp_old_man", "x": 40, "y": 40,
                "variables": { "v_a": { "name": "steps", "initial": 0 }, "v_b": { "name": "anger", "initial": 7 } } });
        });
        let p = crate::model::update_project_json(&p, |j| j["variables"]["v_g"] = serde_json::json!({ "name": "gold", "kind": "number", "initial": 5 }));
        let b = gc_studio::build(&p.mem_files()).unwrap_or_else(|f| panic!("{:?}", f.errors));
        let w = watch_list(&b.map, &p);
        let names: Vec<_> = w.iter().map(|w| (w.name.as_str(), w.scene.as_deref(), w.actor.as_deref())).collect();
        assert_eq!(names, [("gold", None, None), ("visits", Some("sc_start"), None), ("anger", Some("sc_start"), Some("Guard")), ("steps", Some("sc_start"), Some("Guard"))]);
        let mut c = Console::new(&BiosChoice::Open, &b.rom).unwrap();
        c.watch = w.clone();
        c.playing = playing(&b.map);
        while !c.launched() {
            c.launch_step();
        }
        (0..10).for_each(|_| c.frame());
        assert_eq!(c.scene_playing(), Some("sc_start"));
        let read = |c: &Console, n: &str| c.read(w.iter().find(|w| w.name == n).unwrap());
        assert_eq!((read(&c, "gold"), read(&c, "visits"), read(&c, "anger"), read(&c, "steps")), (5, 2, 7, 0), "where the engine keeps them");
    }
}
