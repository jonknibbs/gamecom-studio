//! The keyboard: one table of the editor's commands with their
//! shortcuts. The app's key handler, the menus, the command palette and the Keyboard
//! shortcuts sheet all read it, so a key is changed in one place. The keys that belong to one
//! view (the paint tools, the score, the console's buttons) are listed here too, by view, for
//! the sheet; the paint tools' letters and the console's keys are read from here by their
//! handlers.

use egui::{Key, KeyboardShortcut, Modifiers};

/// A command the editor can run from anywhere: a menu item, a shortcut, the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cmd {
    NewGame,
    Open,
    Save,
    SaveAs,
    CloseGame,
    Export,
    Undo,
    Redo,
    Duplicate,
    Delete,
    Rename,
    Play,
    Stop,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    LastView,
    LastViewBack,
    Palette,
    Shortcuts,
    Book,
}

/// A command's row in the table: its name (as menus and the palette show it), its keys (the
/// first is the one shown), what it does, and its group on the sheet.
pub struct Binding {
    pub cmd: Cmd,
    pub name: &'static str,
    pub keys: &'static [KeyboardShortcut],
    pub about: &'static str,
    pub group: &'static str,
}

const fn ctrl(k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, k)
}

const fn ctrl_shift(k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), k)
}

const fn plain(k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::NONE, k)
}

const fn shift(k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::SHIFT, k)
}

/// Every command. The order is the sheet's, and the palette's when nothing is typed.
pub const TABLE: &[Binding] = &[
    Binding { cmd: Cmd::NewGame, name: "New game...", keys: &[ctrl(Key::N)], about: "Start a new game", group: "Games" },
    Binding { cmd: Cmd::Open, name: "Open...", keys: &[ctrl(Key::O)], about: "Open a game's folder", group: "Games" },
    Binding { cmd: Cmd::Save, name: "Save", keys: &[ctrl(Key::S)], about: "Save the game", group: "Games" },
    Binding { cmd: Cmd::SaveAs, name: "Save as...", keys: &[ctrl_shift(Key::S)], about: "Save the game in another folder", group: "Games" },
    Binding { cmd: Cmd::CloseGame, name: "Close game", keys: &[ctrl(Key::W)], about: "Back to the start screen", group: "Games" },
    Binding { cmd: Cmd::Export, name: "Export cart", keys: &[ctrl(Key::E)], about: "Make the cart (.tgc)", group: "Games" },
    Binding { cmd: Cmd::Undo, name: "Undo", keys: &[ctrl(Key::Z)], about: "Take back the last change", group: "Editing" },
    // Ctrl+Shift+Z before Ctrl+Z in the handler: the plain one would match it too.
    Binding { cmd: Cmd::Redo, name: "Redo", keys: &[ctrl(Key::Y), ctrl_shift(Key::Z)], about: "Make the change again", group: "Editing" },
    Binding { cmd: Cmd::Duplicate, name: "Duplicate", keys: &[ctrl(Key::D)], about: "A copy of the actor or prop selected", group: "Editing" },
    Binding { cmd: Cmd::Delete, name: "Delete", keys: &[plain(Key::Delete), plain(Key::Backspace)], about: "Remove what is selected in the scene", group: "Editing" },
    Binding { cmd: Cmd::Rename, name: "Rename", keys: &[plain(Key::F2)], about: "Type a new name for what is open or selected", group: "Editing" },
    Binding { cmd: Cmd::Play, name: "Play", keys: &[plain(Key::F5)], about: "Play the game from its start", group: "Playing" },
    Binding { cmd: Cmd::Stop, name: "Stop", keys: &[shift(Key::F5)], about: "Back to editing", group: "Playing" },
    Binding { cmd: Cmd::ZoomIn, name: "Zoom in", keys: &[ctrl(Key::Equals), ctrl(Key::Plus)], about: "The scene, picture or piano roll bigger", group: "Viewing" },
    Binding { cmd: Cmd::ZoomOut, name: "Zoom out", keys: &[ctrl(Key::Minus)], about: "The scene, picture or piano roll smaller", group: "Viewing" },
    Binding { cmd: Cmd::ZoomFit, name: "Zoom to fit", keys: &[ctrl(Key::Num0)], about: "As big as fits", group: "Viewing" },
    Binding { cmd: Cmd::LastView, name: "Last view", keys: &[ctrl(Key::Tab)], about: "The view opened before this one (again for the one before that)", group: "Viewing" },
    Binding { cmd: Cmd::LastViewBack, name: "Last view, the other way", keys: &[ctrl_shift(Key::Tab)], about: "Through the views opened lately, the other way", group: "Viewing" },
    Binding { cmd: Cmd::Palette, name: "Go to anything...", keys: &[ctrl(Key::K), ctrl(Key::P)], about: "Find any command, scene, sprite, script or music by name", group: "Help" },
    Binding { cmd: Cmd::Shortcuts, name: "Keyboard shortcuts", keys: &[ctrl(Key::Slash)], about: "This list", group: "Help" },
    Binding { cmd: Cmd::Book, name: "The book", keys: &[plain(Key::F1)], about: "The editor's book, in your browser", group: "Help" },
];

/// A command's row.
pub fn binding(cmd: Cmd) -> &'static Binding {
    TABLE.iter().find(|b| b.cmd == cmd).expect("every command is in the table")
}

/// A shortcut as people read it on Windows: "Ctrl+Shift+S", "F5", "Del".
pub fn text(s: &KeyboardShortcut) -> String {
    let mut out = String::new();
    if s.modifiers.command || s.modifiers.ctrl {
        out.push_str("Ctrl+");
    }
    if s.modifiers.alt {
        out.push_str("Alt+");
    }
    if s.modifiers.shift {
        out.push_str("Shift+");
    }
    out.push_str(match s.logical_key {
        Key::Equals => "=",
        Key::Plus => "Plus",
        Key::Minus => "-",
        Key::Slash => "/",
        Key::Delete => "Del",
        Key::Num0 => "0",
        k => k.name(),
    });
    out
}

/// A command's first shortcut, as text ("" for none): for menus and tooltips.
pub fn shortcut(cmd: Cmd) -> String {
    binding(cmd).keys.first().map(text).unwrap_or_default()
}

/// A command's name with its shortcut, for a tooltip: "Save (Ctrl+S)".
pub fn tip(cmd: Cmd) -> String {
    let b = binding(cmd);
    match b.keys.first() {
        Some(k) => format!("{} ({})", b.about, text(k)),
        None => b.about.to_owned(),
    }
}

/// The paint tools' keys (`paint::TOOLS` reads them): the letters other paint programs use.
pub mod paint {
    use egui::Key;
    pub const PENCIL: Key = Key::B;
    pub const ERASER: Key = Key::E;
    pub const LINE: Key = Key::L;
    /// Rectangle, and again for the ellipse.
    pub const RECT: Key = Key::U;
    pub const ELLIPSE: Key = Key::U;
    pub const FILL: Key = Key::G;
    pub const PICK: Key = Key::I;
    pub const SELECT: Key = Key::M;
    /// Stamp, and again for the terrain brush.
    pub const STAMP: Key = Key::T;
    pub const TERRAIN: Key = Key::T;
    /// Pattern fill, and again for the pattern brush.
    pub const PATTERN: Key = Key::P;
    pub const PATTERN_BRUSH: Key = Key::P;
    pub const ORIGIN: Key = Key::H;
    pub const DITHER: Key = Key::D;
    /// With Shift (M alone is Select).
    pub const MIRROR: Key = Key::M;
    /// The chosen shade and the second shade change places.
    pub const SWAP: Key = Key::X;
}

/// The keys that belong to one view, for the sheet: the view, then the keys and what they do.
pub const VIEW_KEYS: &[(&str, &[(&str, &str)])] = &[
    (
        "Drawing (sprites and backgrounds)",
        &[
            ("B", "Pencil"),
            ("E", "Eraser"),
            ("L", "Line"),
            ("U", "Rectangle, again for the ellipse"),
            ("G", "Fill"),
            ("I", "Pick a shade"),
            ("M", "Select"),
            ("T", "Stamp, again for the terrain brush"),
            ("P", "Pattern fill, again for the pattern brush"),
            ("H", "Origin and hitbox (sprites)"),
            ("1 to 4", "The shades (right-click one: the second shade)"),
            ("X", "Swap the shade and the second shade"),
            ("[ and ]", "Brush size"),
            ("D", "Dither on or off"),
            ("Shift+M", "Mirror left-right on or off"),
            ("Ctrl and the wheel", "Zoom about the pointer"),
            ("Ctrl+C, X, V", "Copy, cut, paste the selection"),
            ("Esc", "Deselect"),
            ("Space and drag", "Pan"),
        ],
    ),
    (
        "A scene",
        &[
            ("V", "Select"),
            ("W", "Walls"),
            ("D", "Door / trigger"),
            ("T", "Touch"),
            ("R", "Props"),
            ("P", "Play here"),
            ("Del or Backspace", "Remove the selection"),
            ("Ctrl+D", "Duplicate the actor or prop selected"),
            ("Alt and drag", "Move a prop off the 8-pixel grid"),
            ("F2", "Rename the selection, or the scene"),
            ("Space and drag", "Pan"),
            ("Ctrl and the wheel", "Zoom"),
        ],
    ),
    (
        "The score",
        &[
            ("N", "Write notes, or stop"),
            ("A to G", "A note at the cursor"),
            ("1 to 5", "Note lengths"),
            (".", "Dotted"),
            ("0", "A rest"),
            ("Up / Down", "A semitone up or down"),
            ("Left / Right, Home", "Move the cursor"),
            ("Del", "Delete the notes selected"),
            ("Ctrl+A / Ctrl+D", "Select all / duplicate"),
            ("Esc", "Stop writing"),
        ],
    ),
    ("The piano (music)", &[("A row of letter keys", "Play notes, when the keyboard is the piano"), ("Z / X", "Octave down / up")]),
    (
        "While a game plays",
        &[("Arrows", "The D-pad"), ("Z, X, C, V", "A, B, C, D"), ("Enter", "The console's Pause button"), ("The mouse", "The stylus: click to tap")],
    ),
];

/// The console's buttons on the keyboard while a game plays (`play::KEYS` is this).
pub const CONSOLE: [(Key, u16); 9] = {
    use gc_core::button;
    [
        (Key::ArrowUp, button::UP),
        (Key::ArrowDown, button::DOWN),
        (Key::ArrowLeft, button::LEFT),
        (Key::ArrowRight, button::RIGHT),
        (Key::Z, button::A),
        (Key::X, button::B),
        (Key::C, button::C),
        (Key::V, button::D),
        (Key::Enter, button::PAUSE),
    ]
};

// ---------------------------------------------------------------------------------------
// Rename (F2): the view's name field, registered as it is drawn.

fn rename_id() -> egui::Id {
    egui::Id::unique("keys-rename-target")
}

/// Make `r` (a name field) the one F2 focuses: the selection's name (`rank` 1) over the
/// open thing's (`rank` 0).
pub fn rename_target(r: &egui::Response, rank: u8) {
    r.ctx.data_mut(|d| {
        let now = d.get_temp::<(egui::Id, u8)>(rename_id());
        if now.is_none_or(|(_, k)| k <= rank) {
            d.insert_temp(rename_id(), (r.id, rank));
        }
    });
}

/// The name field registered in the last frame, taken (views register it again as they draw).
pub fn take_rename_target(ctx: &egui::Context) -> Option<egui::Id> {
    let id = ctx.data(|d| d.get_temp::<(egui::Id, u8)>(rename_id())).map(|(id, _)| id);
    ctx.data_mut(|d| d.remove::<(egui::Id, u8)>(rename_id()));
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_one_row_and_no_two_share_a_key() {
        let mut seen = std::collections::HashMap::new();
        for b in TABLE {
            assert_eq!(TABLE.iter().filter(|o| o.cmd == b.cmd).count(), 1, "{:?} twice", b.cmd);
            for k in b.keys {
                if let Some(other) = seen.insert(text(k), b.cmd) {
                    panic!("{} is both {other:?} and {:?}", text(k), b.cmd);
                }
            }
        }
    }

    #[test]
    fn shortcuts_read_as_on_windows() {
        assert_eq!(shortcut(Cmd::SaveAs), "Ctrl+Shift+S");
        assert_eq!(shortcut(Cmd::Stop), "Shift+F5");
        assert_eq!(shortcut(Cmd::ZoomIn), "Ctrl+=");
        assert_eq!(shortcut(Cmd::Delete), "Del");
        assert_eq!(tip(Cmd::Save), "Save the game (Ctrl+S)");
    }
}
