//! The design system (`docs/polish-plan.md` §5): the editor's colours, type, spacing and
//! shared widgets, in one place. Views take their colours from `palette(ui)` and their
//! buttons and section headers from the helpers here, not from numbers of their own, so a
//! change here changes the whole editor, in the dark theme and the light one alike.
//!
//! Canvas content keeps its own colours: the console's LCD shades (`images::LCD`), the
//! score's notes, the marks drawn over a scene (they sit on the LCD picture, not on a panel).

use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::{Color32, CornerRadius, FontData, FontFamily, FontId, Margin, Response, RichText, Stroke, TextStyle, Theme, ThemePreference, Ui, Vec2, vec2};

use crate::icons;

/// The colour tokens. Text pairs (`text` on `panel`, `on_accent` on `accent`, ...) meet
/// WCAG AA contrast in both themes (`tests::text_meets_aa_contrast`).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The window's panels and the main area.
    pub panel: Color32,
    /// Buttons and other controls at rest.
    pub raised: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    /// Lines between panels and around controls.
    pub border: Color32,
    /// Text fields and other wells.
    pub field: Color32,
    pub text: Color32,
    /// Hints, captions, units.
    pub weak: Color32,
    /// The primary action (one per view or dialog), and what is chosen.
    pub accent: Color32,
    pub on_accent: Color32,
    /// The selected item in a list.
    pub selection: Color32,
    pub on_selection: Color32,
    pub link: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

/// The dark theme: near-black with a little of the LCD's green in it, the LCD's light
/// green for the accent.
pub const DARK: Palette = Palette {
    panel: Color32::from_rgb(0x1a, 0x1d, 0x1b),
    raised: Color32::from_rgb(0x2b, 0x30, 0x2c),
    hover: Color32::from_rgb(0x37, 0x3d, 0x38),
    pressed: Color32::from_rgb(0x43, 0x4a, 0x44),
    border: Color32::from_rgb(0x3a, 0x40, 0x3b),
    field: Color32::from_rgb(0x12, 0x14, 0x12),
    text: Color32::from_rgb(0xe8, 0xeb, 0xe6),
    weak: Color32::from_rgb(0xa3, 0xab, 0xa1),
    accent: Color32::from_rgb(0xa6, 0xd4, 0x5c),
    on_accent: Color32::from_rgb(0x12, 0x17, 0x0c),
    selection: Color32::from_rgb(0x3e, 0x5a, 0x22),
    on_selection: Color32::from_rgb(0xf2, 0xf7, 0xea),
    link: Color32::from_rgb(0x9f, 0xd0, 0xff),
    success: Color32::from_rgb(0x7f, 0xd6, 0x8a),
    warning: Color32::from_rgb(0xe9, 0xbd, 0x52),
    danger: Color32::from_rgb(0xff, 0x7a, 0x6b),
};

/// The light theme: off-white with the same green, darkened to read on it.
pub const LIGHT: Palette = Palette {
    panel: Color32::from_rgb(0xf3, 0xf4, 0xf0),
    raised: Color32::from_rgb(0xff, 0xff, 0xff),
    hover: Color32::from_rgb(0xe6, 0xe9, 0xe2),
    pressed: Color32::from_rgb(0xd8, 0xdc, 0xd3),
    border: Color32::from_rgb(0xc6, 0xcc, 0xc1),
    field: Color32::from_rgb(0xff, 0xff, 0xff),
    text: Color32::from_rgb(0x1b, 0x1f, 0x1a),
    weak: Color32::from_rgb(0x58, 0x60, 0x55),
    accent: Color32::from_rgb(0x46, 0x74, 0x1a),
    on_accent: Color32::from_rgb(0xff, 0xff, 0xff),
    selection: Color32::from_rgb(0xd3, 0xe8, 0xb0),
    on_selection: Color32::from_rgb(0x1b, 0x1f, 0x1a),
    link: Color32::from_rgb(0x1f, 0x5f, 0xa8),
    success: Color32::from_rgb(0x2b, 0x7a, 0x35),
    warning: Color32::from_rgb(0x85, 0x55, 0x00),
    danger: Color32::from_rgb(0xb4, 0x23, 0x18),
};

/// The palette of the theme `ui` is drawn in.
pub fn palette(ui: &Ui) -> &'static Palette {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

/// Spacing, on a 4-pixel scale.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
}

/// Corner radii: controls, and windows and popups.
pub const RADIUS: u8 = 5;
pub const WINDOW_RADIUS: u8 = 8;

/// Type sizes, in points.
pub mod size {
    pub const SMALL: f32 = 11.0;
    pub const BODY: f32 = 13.0;
    pub const HEADING: f32 = 17.0;
    pub const MONO: f32 = 12.0;
    pub const ICON: f32 = 16.0;
}

/// The semibold face, for headings and strong labels.
pub const SEMIBOLD: &str = "inter-semibold";

/// The icon font's family. Icons are drawn in it alone (`icon`), not as a fallback of the
/// text font: Inter has glyphs of its own in the private-use area Phosphor's icons are in.
pub const ICONS: &str = "icons";

/// An icon, as text in the icon font: `ui.label(theme::icon(icons::PLAY))`.
pub fn icon(glyph: &str) -> RichText {
    RichText::new(glyph).family(FontFamily::Name(ICONS.into()))
}

/// The theme the person chose: their system's, dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Choice {
    #[default]
    System,
    Dark,
    Light,
}

impl Choice {
    pub const ALL: [(Choice, &str); 3] = [(Choice::System, "Like the system"), (Choice::Dark, "Dark"), (Choice::Light, "Light")];

    pub fn as_str(self) -> &'static str {
        match self {
            Choice::System => "system",
            Choice::Dark => "dark",
            Choice::Light => "light",
        }
    }

    pub fn parse(s: &str) -> Choice {
        match s {
            "dark" => Choice::Dark,
            "light" => Choice::Light,
            _ => Choice::System,
        }
    }

    pub fn preference(self) -> ThemePreference {
        match self {
            Choice::System => ThemePreference::System,
            Choice::Dark => ThemePreference::Dark,
            Choice::Light => ThemePreference::Light,
        }
    }
}

/// UI sizes offered, as zoom factors over the system's own scaling.
pub const SCALES: [f32; 6] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5];

/// Set up the fonts and both themes' styles. Once, before the first frame is laid out.
pub fn install(ctx: &egui::Context) {
    let font = |bytes: &'static [u8]| FontData::from_static(bytes);
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("inter".into(), font(include_bytes!("../fonts/Inter-Regular.ttf")).into());
    fonts.font_data.insert(SEMIBOLD.into(), font(include_bytes!("../fonts/Inter-SemiBold.ttf")).into());
    // Icons sit on the text's baseline; nudged down to centre on it.
    let icons = font(include_bytes!("../fonts/Phosphor.ttf")).tweak(egui::FontTweak { y_offset_factor: 0.1, ..Default::default() });
    fonts.font_data.insert("phosphor".into(), icons.into());
    // Inter first, then egui's own fonts for anything else (emoji).
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "inter".into());
    let rest: Vec<String> = prop.iter().skip(1).cloned().collect();
    let mut semibold = vec![SEMIBOLD.to_owned()];
    semibold.extend(rest);
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    fonts.families.insert(FontFamily::Name(ICONS.into()), vec!["phosphor".into(), "inter".into()]);
    ctx.set_fonts(fonts);
    // Ctrl+plus and Ctrl+minus zoom the canvas (`keys.rs`); the UI's size is in View, Size.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    for (theme, p, dark) in [(Theme::Dark, &DARK, true), (Theme::Light, &LIGHT, false)] {
        // Motion stays as the host set it (tests turn animation and blinking off).
        let old = ctx.style_of(theme);
        let mut s = style(p, dark);
        s.animation_time = old.animation_time;
        s.scroll_animation = old.scroll_animation;
        s.visuals.text_cursor.blink = old.visuals.text_cursor.blink;
        ctx.set_style_of(theme, s);
    }
}

/// Add a font (the score's music font) after `install`, which replaces the font set.
pub fn add_font(ctx: &egui::Context, name: &str, data: FontData) {
    ctx.add_font(FontInsert::new(name, data, vec![InsertFontFamily { family: FontFamily::Name(name.into()), priority: FontPriority::Highest }]));
}

/// A theme's whole style: type, spacing, and the palette applied to egui's widgets.
pub fn style(p: &Palette, dark: bool) -> egui::Style {
    let text_styles = [
        (TextStyle::Small, FontId::proportional(size::SMALL)),
        (TextStyle::Body, FontId::proportional(size::BODY)),
        (TextStyle::Button, FontId::proportional(size::BODY)),
        (TextStyle::Heading, FontId::new(size::HEADING, FontFamily::Name(SEMIBOLD.into()))),
        (TextStyle::Monospace, FontId::monospace(size::MONO)),
    ]
    .into();
    let mut s = egui::Style { text_styles, ..Default::default() };

    let sp = &mut s.spacing;
    sp.item_spacing = vec2(space::S, 4.0);
    sp.button_padding = vec2(6.0, 2.0);
    sp.interact_size = vec2(40.0, 20.0);
    sp.indent = space::L;
    // Drop-down lists tall enough for the longest the editor has (15 keys) without scrolling.
    sp.combo_height = 400.0;
    sp.menu_margin = Margin::same(space::S as i8);
    sp.window_margin = Margin::same(space::M as i8);
    // Scroll bars that show whenever there is more to see, not only under the mouse: a long
    // inspector's scripts are found by scrolling. Still floating, so one appearing doesn't
    // move what is under the pointer.
    sp.scroll.dormant_handle_opacity = 0.6;
    sp.scroll.dormant_background_opacity = 0.4;

    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(WINDOW_RADIUS);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.faint_bg_color = p.raised;
    v.code_bg_color = p.raised;
    v.weak_text_color = Some(p.weak);
    v.hyperlink_color = p.link;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0, p.on_selection);
    let radius = CornerRadius::same(RADIUS);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = radius;
    // Controls: outlined in the light theme, where a white button on an off-white panel needs
    // an edge; filled alone in the dark one.
    let edge = if dark { Stroke::NONE } else { Stroke::new(1.0, p.border) };
    for (wv, fill) in [(&mut w.inactive, p.raised), (&mut w.hovered, p.hover), (&mut w.active, p.pressed), (&mut w.open, p.hover)] {
        wv.bg_fill = fill;
        wv.weak_bg_fill = fill;
        wv.bg_stroke = edge;
        wv.fg_stroke = Stroke::new(1.0, p.text);
        wv.corner_radius = radius;
        wv.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, p.border);
    s.visuals = v;
    s
}

/// Apply the person's choices: the theme and the UI size.
pub fn apply(ctx: &egui::Context, choice: Choice, scale: f32) {
    ctx.set_theme(choice.preference());
    ctx.set_zoom_factor(scale);
}

// ---------------------------------------------------------------------------------------
// Buttons, in four kinds.

/// The primary action: filled with the accent. One to a dialog or view.
pub fn primary(ui: &mut Ui, text: impl Into<String>) -> Response {
    let b = primary_button(ui, text);
    ui.add(b)
}

/// The primary button as a widget, for `add_enabled` and the like.
pub fn primary_button(ui: &Ui, text: impl Into<String>) -> egui::Button<'static> {
    let p = palette(ui);
    egui::Button::new(RichText::new(text).color(p.on_accent).family(FontFamily::Name(SEMIBOLD.into()))).fill(p.accent)
}

/// The primary button with an icon before its text; its accessible name is the text alone.
pub fn primary_icon(ui: &mut Ui, glyph: &str, text: &str) -> Response {
    let p = palette(ui);
    let label = RichText::new(text).color(p.on_accent).family(FontFamily::Name(SEMIBOLD.into()));
    let b = egui::Button::new((icon(glyph).color(p.on_accent), label)).fill(p.accent);
    hint(named(ui.add(b), text), text)
}

/// A normal button with an icon before its text; its accessible name is the text alone.
pub fn icon_text(ui: &mut Ui, glyph: &str, text: &str) -> Response {
    let r = ui.add(egui::Button::new((icon(glyph), text)));
    hint(named(r, text), text)
}

/// `icon_text` at least `width` wide, for a button whose text changes (Preview and Stop) and
/// mustn't move the ones after it.
pub fn icon_text_wide(ui: &mut Ui, glyph: &str, text: &str, width: f32) -> Response {
    let r = ui.add(egui::Button::new((icon(glyph), text)).min_size(vec2(width, 0.0)));
    hint(named(r, text), text)
}

/// Give a button the accessible name `text` (for screen readers and tests), in place of its
/// visible text with an icon in it.
fn named(r: Response, text: &str) -> Response {
    let enabled = r.enabled();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    r
}

/// A menu item: its text, its shortcut on the right (empty: none), greyed when not
/// `enabled`. Its accessible name is the text alone.
pub fn menu_item(ui: &mut Ui, text: &str, shortcut: &str, enabled: bool) -> Response {
    let b = egui::Button::new(text).shortcut_text(RichText::new(shortcut).color(palette(ui).weak));
    named(ui.add_enabled(enabled, b), text)
}

/// A destructive action: its text in the danger colour.
pub fn danger(ui: &mut Ui, text: impl Into<String>) -> Response {
    let p = palette(ui);
    ui.add(egui::Button::new(RichText::new(text).color(p.danger)))
}

/// A quiet button: no frame until the pointer is on it. For toolbars.
pub fn quiet(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(egui::Button::new(text.into()).frame_when_inactive(false))
}

/// An icon-only button, quiet, with its name (and shortcut) as its tooltip and its
/// accessible label.
pub fn icon_button(ui: &mut Ui, glyph: &str, name: &str) -> Response {
    icon_button_tip(ui, glyph, name, name)
}

/// An icon-only button, quiet: `name` for screen readers, `tip` (one tooltip, the longer
/// text) in a tooltip and the status bar.
pub fn icon_button_tip(ui: &mut Ui, glyph: &str, name: &str, tip: &str) -> Response {
    let r = ui.add(egui::Button::new(icon(glyph).size(size::ICON)).frame_when_inactive(false));
    let enabled = ui.is_enabled();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    hint(r, tip).on_hover_text(tip)
}

/// A toolbar button that shows only its icon and stays lit while `on`: `name` for screen
/// readers, `tip` in a tooltip and the status bar.
pub fn icon_toggle(ui: &mut Ui, on: bool, glyph: &str, name: &str, tip: &str) -> Response {
    let r = ui.add(egui::Button::selectable(on, icon(glyph).size(size::ICON)).min_size(vec2(30.0, 28.0)));
    let enabled = ui.is_enabled();
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    hint(r, tip).on_hover_text(tip)
}

// ---------------------------------------------------------------------------------------
// The status bar's hint, progress, and dialogs' buttons.

fn hint_id() -> egui::Id {
    egui::Id::unique("status-hint")
}

/// Whether a view may take plain keys (a tool's letter, Escape): nothing is being typed, no
/// menu or popup is open and no dialog is up (as of the last frame).
pub fn keys_free(ctx: &egui::Context) -> bool {
    !ctx.egui_wants_keyboard_input() && !egui::Popup::is_any_open(ctx) && ctx.memory(|m| m.top_modal_layer()).is_none()
}

/// Put `text` in the status bar while the pointer is on `r` (shown from the next frame).
pub fn hint(r: Response, text: &str) -> Response {
    if r.hovered() {
        r.ctx.data_mut(|d| d.insert_temp(hint_id(), text.to_owned()));
    }
    r
}

/// Put `text` in the status bar while the pointer is in `rect` (a widget drawn in it later,
/// with a hint of its own, wins).
pub fn hint_at(ui: &Ui, rect: egui::Rect, text: &str) {
    if ui.rect_contains_pointer(rect) {
        ui.ctx().data_mut(|d| d.insert_temp(hint_id(), text.to_owned()));
    }
}

/// The hint set during the last frame, taken (the status bar shows it this frame).
pub fn take_hint(ctx: &egui::Context) -> String {
    ctx.data_mut(|d| d.remove_temp::<String>(hint_id())).unwrap_or_default()
}

/// A small arc: work going on. It turns as the window redraws, but asks for no frames of its
/// own, so it never keeps the window (or a test harness) busy: what it waits for wakes it.
pub fn spinner(ui: &mut Ui) -> Response {
    let size = size::BODY;
    let (rect, r) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let t = ui.input(|i| i.time);
    let start = (t * 5.0) % std::f64::consts::TAU;
    let points: Vec<egui::Pos2> = (0..=20)
        .map(|k| {
            let a = start + k as f64 / 20.0 * 4.2;
            rect.center() + vec2(a.cos() as f32, a.sin() as f32) * (size * 0.4)
        })
        .collect();
    ui.painter().add(egui::Shape::line(points, Stroke::new(1.6, palette(ui).weak)));
    r
}

/// What a dialog's buttons were asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Nothing,
    /// The primary button, or Enter when it is enabled.
    Primary,
    /// Cancel, or Escape (a dialog without Cancel decides what Escape does).
    Cancel,
    /// One of the other buttons, by its place in the list.
    Other(usize),
}

/// A dialog's buttons, right-aligned in Windows' order: the primary first (Enter), the
/// others, then Cancel (Escape). When `ready` is an error, it shows above the buttons and the
/// primary is greyed out: the dialog says what's wrong before it is pressed, not after.
/// Enter and Escape are left to a drop-down list while one is open.
pub fn dialog_buttons(ui: &mut Ui, primary: &str, ready: Result<(), String>, others: &[&str], cancel: Option<&str>) -> Pressed {
    let mut pressed = Pressed::Nothing;
    if let Err(e) = &ready {
        message(ui, Tone::Warning, e.as_str());
    }
    ui.add_space(space::S);
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y.max(DIALOG_BUTTON.y));
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if let Some(c) = cancel
            && ui.add(egui::Button::new(c).min_size(DIALOG_BUTTON)).clicked()
        {
            pressed = Pressed::Cancel;
        }
        for (k, o) in others.iter().enumerate().rev() {
            if ui.add(egui::Button::new(*o).min_size(DIALOG_BUTTON)).clicked() {
                pressed = Pressed::Other(k);
            }
        }
        let b = primary_button(ui, primary).min_size(DIALOG_BUTTON);
        let r = ui.add_enabled(ready.is_ok(), b);
        let r = match &ready {
            Err(e) => r.on_disabled_hover_text(e),
            Ok(()) => r,
        };
        if r.clicked() {
            pressed = Pressed::Primary;
        }
    });
    if pressed == Pressed::Nothing && !egui::Popup::is_any_open(ui.ctx()) {
        if ready.is_ok() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            pressed = Pressed::Primary;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            pressed = Pressed::Cancel;
        }
    }
    pressed
}

/// Give a dialog's first field the keyboard unless something in the dialog has it: as the
/// dialog opens (even from a field behind it), and after a click elsewhere in it, but not
/// while Tab has moved on to another of its controls.
pub fn first_focus(r: &Response) {
    let inside = r.ctx.memory(|m| m.focused()).and_then(|id| r.ctx.read_response(id)).is_some_and(|f| f.layer_id == r.layer_id);
    if !inside {
        r.request_focus();
    }
}

/// Whether `name` is fit for something new among `taken` (names in use): not empty, and
/// not one of them (case and spaces at the ends ignored).
pub fn check_name<'a>(name: &str, what: &str, taken: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(format!("Give the {what} a name."));
    }
    if taken.into_iter().any(|t| t.trim().eq_ignore_ascii_case(n)) {
        return Err(format!("There is already a {what} called {n}."));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------
// Shared widgets.

/// A section of an inspector: a header that folds, remembering whether it is open.
pub fn section<R>(ui: &mut Ui, title: &str, open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    egui::CollapsingHeader::new(RichText::new(title).family(FontFamily::Name(SEMIBOLD.into())))
        .default_open(open)
        .show(ui, add)
        .body_returned
}

/// A folding section whose state is kept under `id`, wherever in the layout it's drawn.
pub fn section_with_id<R>(ui: &mut Ui, id: egui::Id, title: &str, open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    egui::CollapsingHeader::new(RichText::new(title).family(FontFamily::Name(SEMIBOLD.into())))
        .id_salt(id)
        .default_open(open)
        .show(ui, add)
        .body_returned
}

/// A small heading over a group, such as the sidebar's kinds: weak, small capitals.
pub fn group_label(ui: &mut Ui, text: &str) -> Response {
    ui.label(RichText::new(text.to_uppercase()).size(size::SMALL).color(palette(ui).weak))
}

/// Width of the label column in property rows.
pub const LABEL_WIDTH: f32 = 110.0;

/// A property row: its label on the left in a column of its own, the control after it,
/// labelled by it (for screen readers and tests).
pub fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    ui.horizontal(|ui| {
        let weak = palette(ui).weak;
        let size = vec2(LABEL_WIDTH, ui.spacing().interact_size.y);
        let l = ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(size);
            ui.add(egui::Label::new(RichText::new(label).color(weak)).truncate())
        });
        add(ui).labelled_by(l.inner.id)
    })
    .inner
}

/// In a wrapped row: start a new line unless `width` fits on this one, so that a label and
/// the control it names (added next, by the caller) are never split across lines.
pub fn keep_together(ui: &mut Ui, width: f32) {
    if ui.available_size_before_wrap().x < width && ui.cursor().min.x > ui.max_rect().min.x + 1.0 {
        ui.end_row();
    }
}

/// A segmented control: one of a few options, side by side in one frame, each `(value,
/// label, tip)` (an empty tip: none). Returns whether the choice changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str, &str)]) -> bool {
    let p = palette(ui);
    let mut changed = false;
    egui::Frame::new().fill(p.field).corner_radius(CornerRadius::same(RADIUS + 1)).inner_margin(Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for (v, label, tip) in options {
                let on = *value == *v;
                let text = if on { RichText::new(*label).color(p.on_accent) } else { RichText::new(*label) };
                let b = egui::Button::new(text).fill(if on { p.accent } else { Color32::TRANSPARENT }).frame_when_inactive(on);
                let r = ui.add(b);
                let enabled = r.enabled();
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, *label));
                let r = if tip.is_empty() { r } else { hint(r, tip).on_hover_text(*tip) };
                if r.clicked() && !on {
                    *value = *v;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// What an empty view or list shows: an icon, a line saying what goes here, and how to start.
pub fn empty_state(ui: &mut Ui, glyph: &str, title: &str, body: &str) {
    let p = palette(ui);
    ui.vertical_centered(|ui| {
        ui.add_space(space::XL);
        ui.label(self::icon(glyph).size(40.0).color(p.weak));
        ui.add_space(space::S);
        ui.label(RichText::new(title).size(size::HEADING - 2.0).family(FontFamily::Name(SEMIBOLD.into())));
        ui.label(RichText::new(body).color(p.weak));
    });
}

/// A message with its icon and colour: information, a warning, a problem or done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Info,
    Warning,
    Error,
    Done,
}

/// A line of text with the icon and colour of its tone.
pub fn message(ui: &mut Ui, tone: Tone, text: impl Into<String>) -> Response {
    let p = palette(ui);
    let (glyph, color) = match tone {
        Tone::Info => (icons::INFO, p.weak),
        Tone::Warning => (icons::WARNING, p.warning),
        Tone::Error => (icons::ERROR, p.danger),
        Tone::Done => (icons::DONE, p.success),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        ui.label(icon(glyph).color(color));
        ui.label(RichText::new(text).color(color))
    })
    .inner
}

/// The minimum size of a dialog's buttons, so short words (OK) aren't tiny targets.
pub const DIALOG_BUTTON: Vec2 = vec2(72.0, 24.0);

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2 relative luminance and contrast ratio.
    fn luminance(c: Color32) -> f64 {
        let ch = |v: u8| {
            let s = v as f64 / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_meets_aa_contrast() {
        for (name, p) in [("dark", DARK), ("light", LIGHT)] {
            let pairs = [
                ("text on panel", p.text, p.panel),
                ("text on a control", p.text, p.raised),
                ("text on a hovered control", p.text, p.hover),
                ("text in a field", p.text, p.field),
                ("weak text on panel", p.weak, p.panel),
                ("on accent", p.on_accent, p.accent),
                ("on selection", p.on_selection, p.selection),
                ("link", p.link, p.panel),
                ("success", p.success, p.panel),
                ("warning", p.warning, p.panel),
                ("danger", p.danger, p.panel),
                ("danger on a control", p.danger, p.raised),
            ];
            for (what, fg, bg) in pairs {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{name} theme, {what}: {c:.2}:1, under AA's 4.5:1");
            }
        }
    }

    #[test]
    fn choices_round_trip() {
        for (c, _) in Choice::ALL {
            assert_eq!(Choice::parse(c.as_str()), c);
        }
        assert_eq!(Choice::parse("anything else"), Choice::System);
    }
}
