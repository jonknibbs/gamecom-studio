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
pub const OBJECT: &str = "\u{E390}"; // package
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

// The keyboard, the palette and the views' toolbars (phase 14, milestones 5-8).
pub const COMMAND: &str = "\u{E1C4}";
pub const KEYBOARD: &str = "\u{E2D8}";
pub const PAUSE: &str = "\u{E39E}";
pub const CAMERA: &str = "\u{E10E}";
pub const STEP: &str = "\u{E5A6}"; // skip forward
pub const RESTART: &str = "\u{E094}"; // arrows clockwise
pub const MUTE: &str = "\u{E45C}"; // speaker x
pub const ZOOM_IN: &str = "\u{E310}";
pub const ZOOM_OUT: &str = "\u{E30E}";
pub const FIT: &str = "\u{E1D0}"; // corners out
pub const CURSOR: &str = "\u{E1DC}";
pub const LINE: &str = "\u{E6D2}";
pub const SQUARE: &str = "\u{E45E}";
pub const CIRCLE: &str = "\u{E18A}";
pub const EYEDROPPER: &str = "\u{E568}";
pub const SELECTION: &str = "\u{E69A}";
pub const STAMP: &str = "\u{EA48}";
pub const CHECKERBOARD: &str = "\u{E8C4}";
pub const TERRAIN: &str = "\u{E39C}"; // path
pub const CROSSHAIR: &str = "\u{E1D6}";
pub const MOVE: &str = "\u{E0A4}"; // arrows out cardinal
pub const METRONOME: &str = "\u{EC8E}";
pub const REPEAT: &str = "\u{E3F6}";
pub const RECORD: &str = "\u{E3EE}";
pub const COPY: &str = "\u{E1CA}";
pub const DOOR: &str = "\u{E61C}";
pub const GRID: &str = "\u{E296}";
pub const LIST: &str = "\u{E2F0}";
pub const HAND_TAP: &str = "\u{EC90}";
pub const PIANO: &str = "\u{E9C8}";
pub const FLIP: &str = "\u{ED6A}";
pub const DOTS: &str = "\u{E1FE}";
pub const BRUSH: &str = "\u{E6F0}";
pub const TABLE: &str = "\u{E476}";
pub const WALK: &str = "\u{E73A}";
pub const SQUARES: &str = "\u{E464}";
pub const LIGHTNING: &str = "\u{E2DE}";
pub const TEXT: &str = "\u{E48A}";
pub const EYE: &str = "\u{E220}";
pub const EYE_SLASH: &str = "\u{E224}";
pub const LOCK_OPEN: &str = "\u{E306}";
pub const BOUNDING_BOX: &str = "\u{E6CE}";
pub const SPARKLE: &str = "\u{E6A2}";
pub const GRIP: &str = "\u{EAE2}"; // dots six vertical: drag to reorder
pub const DOTS_VERTICAL: &str = "\u{E208}";
pub const FLAG: &str = "\u{E244}";
pub const FUNNEL: &str = "\u{E266}";
pub const RECTANGLE: &str = "\u{E3F0}";
pub const BOOKS: &str = "\u{E758}"; // the library
pub const SHELF: &str = "\u{E00C}"; // archive box: the shelf
pub const LADDER: &str = "\u{E9E4}";
pub const ARROW_UP: &str = "\u{E066}"; // arrow line up: one-way
pub const FOLDER: &str = "\u{E25A}";
pub const HEART: &str = "\u{E2A8}";
pub const COIN: &str = "\u{E60E}";
pub const SWORD: &str = "\u{E5BA}";
pub const KEY: &str = "\u{E2D6}";
pub const LOCK: &str = "\u{E2FA}";
pub const ENEMY: &str = "\u{E62A}"; // ghost
pub const CHECKPOINT: &str = "\u{EA38}"; // flag checkered
pub const PIT: &str = "\u{E518}"; // arrow fat down
pub const PAUSE_MENU: &str = "\u{E3A0}"; // pause circle
pub const LIVES: &str = "\u{E2AC}"; // heartbeat
pub const ENERGY: &str = "\u{E2DE}"; // lightning
pub const HAZARD: &str = "\u{E242}"; // fire
pub const WALL: &str = "\u{E688}";
pub const PERSON: &str = "\u{E3A8}";
pub const FILM_STRIP: &str = "\u{E792}";
pub const MAP_PIN: &str = "\u{E316}"; // Play here: a spot to start from
pub const SWAP: &str = "\u{E83C}";
pub const FLIP_VERTICAL: &str = "\u{ED6C}";
pub const TRANSFORM: &str = "\u{E094}"; // arrows clockwise
pub const HEADPHONES: &str = "\u{E2A6}";
