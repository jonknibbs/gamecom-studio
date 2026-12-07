//! The UI's icons: code points in the bundled Phosphor font (`fonts/Phosphor.ttf`, MIT; see
//! `fonts/README.md`), drawn in the icon family: `theme::icon(icons::PLAY)`, or
//! `theme::icon_text` for a button with an icon and a word. Only the icons the editor uses
//! are named here; Phosphor's full list is at phosphoricons.com.

// The project and the window.
pub const FILE_PLUS: &str = "\u{E236}";
pub const FOLDER_OPEN: &str = "\u{E256}";
pub const FLOPPY_DISK: &str = "\u{E248}";
pub const EXPORT: &str = "\u{EAF0}";
pub const UNDO: &str = "\u{E038}"; // arrow counter-clockwise
pub const REDO: &str = "\u{E036}"; // arrow clockwise
pub const GEAR: &str = "\u{E272}";
pub const SUN: &str = "\u{E472}";
pub const MOON: &str = "\u{E330}";
pub const CPU: &str = "\u{E610}";

// Playing.
pub const PLAY: &str = "\u{E3D0}";
pub const STOP: &str = "\u{E46C}";
pub const SPEAKER: &str = "\u{E44A}";

// Kinds of thing in a game.
pub const SLIDERS: &str = "\u{E434}";
pub const MAP: &str = "\u{E31A}";
pub const VARIABLES: &str = "\u{E860}"; // brackets curly
pub const SCENE: &str = "\u{E26E}"; // game controller
pub const SCRIPT: &str = "\u{E1BC}"; // code
pub const MUSIC: &str = "\u{E340}";
pub const SPRITE: &str = "\u{E3A8}"; // person
pub const IMAGE: &str = "\u{E2CA}";
pub const FILM: &str = "\u{E792}";

// Editing.
pub const PLUS: &str = "\u{E3D4}";
pub const CLOSE: &str = "\u{E4F6}"; // x
pub const TRASH: &str = "\u{E4A6}";
pub const PENCIL: &str = "\u{E3B4}";
pub const ERASER: &str = "\u{E21E}";
pub const FILL: &str = "\u{E392}"; // paint bucket
pub const SEARCH: &str = "\u{E30C}";
pub const CARET_DOWN: &str = "\u{E136}";
pub const CARET_RIGHT: &str = "\u{E13A}";

// Messages.
pub const INFO: &str = "\u{E2CE}";
pub const WARNING: &str = "\u{E4E0}";
pub const ERROR: &str = "\u{E4E2}"; // warning circle
pub const DONE: &str = "\u{E184}"; // check circle
