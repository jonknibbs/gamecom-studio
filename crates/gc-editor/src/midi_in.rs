//! A MIDI keyboard, through `midir`: its keys play the piano (auditions) and, writing on the
//! score, write notes at the cursor (step input). Only note on and note off are read; the
//! velocity is not (the chip's loudness is the instrument's envelope). `midir` calls back on a
//! thread of its own, so messages go through a channel and the window takes them each frame.
//!
//! Tests send messages with `sender()` and never open a device (`MidiIn::off`); where the OS
//! has virtual ports (ALSA, CoreMIDI), a test plays one into a real connection.

use std::sync::mpsc::{Receiver, Sender, channel};

use midir::{Ignore, MidiInput, MidiInputConnection};

/// A key pressed or let go on the MIDI keyboard (MIDI note numbers, middle C 60).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    On(u8),
    Off(u8),
}

/// A MIDI message as a key, on any channel: note on (velocity 0 is a note off) and note off.
/// Running status is not seen here: `midir` hands over whole messages.
pub fn parse(b: &[u8]) -> Option<Msg> {
    match *b {
        [s, n, v, ..] if s & 0xF0 == 0x90 && n < 128 && v > 0 => Some(Msg::On(n)),
        [s, n, _, ..] if (s & 0xF0 == 0x90 || s & 0xF0 == 0x80) && n < 128 => Some(Msg::Off(n)),
        _ => None,
    }
}

/// Which keyboard to use: the first one found (the default, and again when it's unplugged),
/// one by name, or none.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    First,
    Port(String),
    Off,
}

pub struct MidiIn {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    conn: Option<(String, MidiInputConnection<()>)>,
    /// The keyboards as last looked for.
    pub ports: Vec<String>,
    pub choice: Choice,
    /// Never open a device (tests).
    pub off: bool,
    /// When ports were last looked for (seconds), to find a keyboard plugged in later.
    looked: Option<f64>,
    /// Why the last connection failed.
    pub error: Option<String>,
}

/// How often to look for a keyboard while none is connected (seconds).
const LOOK_EVERY: f64 = 2.0;

impl Default for MidiIn {
    fn default() -> Self {
        let (tx, rx) = channel();
        MidiIn { tx, rx, conn: None, ports: vec![], choice: Choice::First, off: false, looked: None, error: None }
    }
}

impl MidiIn {
    /// Where messages go: the device's thread, or a test.
    pub fn sender(&self) -> Sender<Msg> {
        self.tx.clone()
    }

    /// The messages since last time.
    pub fn take(&self) -> Vec<Msg> {
        self.rx.try_iter().collect()
    }

    /// The keyboard connected, by name.
    pub fn connected(&self) -> Option<&str> {
        self.conn.as_ref().map(|c| c.0.as_str())
    }

    /// Look for keyboards now.
    pub fn scan(&mut self) {
        if self.off {
            return;
        }
        self.ports = match MidiInput::new("gcstudio") {
            Ok(input) => input.ports().iter().filter_map(|p| input.port_name(p).ok()).collect(),
            Err(e) => {
                self.error = Some(e.to_string());
                vec![]
            }
        };
    }

    /// Use this keyboard from now on (connecting at once if it's there).
    pub fn choose(&mut self, c: Choice, ctx: &egui::Context) {
        self.choice = c;
        self.conn = None;
        self.error = None;
        self.looked = None;
        self.keep(ctx, 0.0);
    }

    /// Called each frame the piano is shown: connect to the chosen keyboard if it isn't
    /// connected (looking again every `LOOK_EVERY`), and let go of one that was unplugged.
    pub fn keep(&mut self, ctx: &egui::Context, now: f64) {
        if self.off || self.choice == Choice::Off {
            self.conn = None;
            return;
        }
        if self.looked.is_some_and(|t| now - t < LOOK_EVERY && now >= t) {
            return;
        }
        self.looked = Some(now);
        self.scan();
        if let Some((name, _)) = &self.conn {
            if self.ports.contains(name) {
                return;
            }
            self.conn = None;
        }
        let want = match &self.choice {
            Choice::Port(p) => self.ports.iter().find(|n| *n == p).cloned(),
            _ => self.ports.first().cloned(),
        };
        if let Some(name) = want {
            self.connect(&name, ctx);
        }
    }

    fn connect(&mut self, name: &str, ctx: &egui::Context) {
        let Ok(mut input) = MidiInput::new("gcstudio") else { return };
        input.ignore(Ignore::All);
        let Some(port) = input.ports().into_iter().find(|p| input.port_name(p).ok().as_deref() == Some(name)) else { return };
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        match input.connect(
            &port,
            "gcstudio-in",
            move |_, bytes, _| {
                if let Some(m) = parse(bytes) {
                    let _ = tx.send(m);
                    ctx.request_repaint();
                }
            },
            (),
        ) {
            Ok(c) => {
                self.conn = Some((name.to_owned(), c));
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{name}: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_keys() {
        assert_eq!(parse(&[0x90, 60, 100]), Some(Msg::On(60)));
        assert_eq!(parse(&[0x93, 72, 1]), Some(Msg::On(72)), "any channel");
        assert_eq!(parse(&[0x90, 60, 0]), Some(Msg::Off(60)), "velocity 0 lets go");
        assert_eq!(parse(&[0x85, 61, 64]), Some(Msg::Off(61)));
        assert_eq!(parse(&[0xB0, 64, 127]), None, "the sustain pedal");
        assert_eq!(parse(&[0xE0, 0, 64]), None, "pitch bend");
        assert_eq!(parse(&[0x90, 60]), None, "cut short");
        assert_eq!(parse(&[0xF8]), None, "clock");
    }

    #[test]
    fn a_test_sends_without_a_device() {
        let mut m = MidiIn { off: true, ..Default::default() };
        m.choose(Choice::First, &egui::Context::default());
        assert_eq!(m.connected(), None);
        let tx = m.sender();
        tx.send(Msg::On(60)).unwrap();
        tx.send(Msg::Off(60)).unwrap();
        assert_eq!(m.take(), vec![Msg::On(60), Msg::Off(60)]);
        assert!(m.take().is_empty());
    }

    /// A virtual port, where the OS has them (not Windows): its keys arrive through a real
    /// connection. Skips when the OS refuses one (no ALSA sequencer, say).
    #[cfg(unix)]
    #[test]
    fn a_virtual_keyboard_plays() {
        use midir::MidiOutput;
        use midir::os::unix::VirtualOutput;
        let name = "gcstudio test keyboard";
        let Ok(out) = MidiOutput::new("gcstudio-test") else { return };
        let Ok(mut port) = out.create_virtual(name) else { return };
        let mut m = MidiIn::default();
        let ctx = egui::Context::default();
        m.scan();
        let Some(full) = m.ports.iter().find(|p| p.contains(name)).cloned() else { return };
        m.choose(Choice::Port(full.clone()), &ctx);
        assert_eq!(m.connected(), Some(full.as_str()));
        port.send(&[0x90, 64, 90]).unwrap();
        port.send(&[0x80, 64, 0]).unwrap();
        let mut got = vec![];
        for _ in 0..100 {
            got.extend(m.take());
            if got.len() >= 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(got, vec![Msg::On(64), Msg::Off(64)]);
    }
}
