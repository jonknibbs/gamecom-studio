//! The Music and Sounds views: the settings, the tracker (a row of text per channel: `C4 lead`,
//! `C4`, `off` or `-`), the instruments (the waveform and the volume envelope, drawn with the
//! mouse), recordings (WAV) and Preview.

use egui::{Color32, Key, Pos2, Rect, RichText, Sense, Stroke, TextEdit, TextStyle, Ui, vec2};
use serde_json::Value;

use crate::history::History;
use crate::music::{self, CHANNEL_NAMES, ENVELOPE_MAX, VOLUME_MAX, WAVE_MAX, WAVE_MIN, WAVE_STEPS};
use crate::project::Project;

/// What the view asks of the window.
pub enum Action {
    /// Hear it from this row.
    Preview(usize),
    Stop,
    /// The file was deleted: a note for the status line.
    Deleted(String),
}

/// How Preview is going, for the button.
#[derive(Clone, Copy, PartialEq)]
pub enum PreviewState {
    Off,
    Starting(f32),
    /// The row playing, while it plays rows.
    Playing(Option<usize>),
}

#[derive(Clone, Copy, PartialEq)]
enum Canvas {
    Wave,
    Volume,
}

pub struct MusicUi {
    pub id: String,
    /// The instrument being edited.
    pub inst: Option<String>,
    /// Its name as typed, until it's used.
    rename: Option<String>,
    /// The cell to put the keyboard in next frame: (channel, row).
    focus: Option<(usize, usize)>,
    /// Drawing on a canvas: which, and the last step drawn (to fill gaps in a fast stroke).
    painting: Option<(Canvas, usize, i64)>,
    /// Counts strokes, so each is one undo step.
    stroke: u32,
    /// What went wrong last; it goes when the project next changes.
    pub problem: Option<String>,
    /// The project when `problem` was shown.
    seen: Option<Project>,
    /// The playing row last scrolled to.
    follow_row: Option<usize>,
}

impl MusicUi {
    pub fn new(id: &str) -> Self {
        MusicUi { id: id.to_owned(), inst: None, rename: None, focus: None, painting: None, stroke: 0, problem: None, seen: None, follow_row: None }
    }
}

const WAVE_CELL: Vec2 = Vec2 { x: 10.0, y: 7.0 };
const VOLUME_W: f32 = 320.0;
const VOLUME_H: f32 = 96.0;
const BACKDROP: Color32 = Color32::from_rgb(0x1c, 0x22, 0x1e);
const BAR: Color32 = Color32::from_rgb(0x7c, 0xc4, 0x8a);
type Vec2 = egui::Vec2;

/// Edit the file and record it (one undo step per run of the same tag).
fn edit(h: &mut History, id: &str, tag: Option<&str>, f: impl FnOnce(&mut Value)) {
    let next = music::update(&h.present, id, f);
    h.apply(next, tag);
}

/// Pick a WAV file: its name and bytes.
fn pick_wav() -> Option<Result<(String, Vec<u8>), String>> {
    let path = rfd::FileDialog::new().set_title("A recording (WAV)").add_filter("WAV", &["wav"]).pick_file()?;
    let name = path.file_name().map_or("sample.wav".into(), |n| n.to_string_lossy().into_owned());
    Some(std::fs::read(&path).map(|d| (name, d)).map_err(|e| format!("Couldn't read {}: {e}", path.display())))
}

/// The view of one music or sound effect file.
pub fn show(ui: &mut Ui, h: &mut History, st: &mut MusicUi, preview: PreviewState) -> Option<Action> {
    let p = h.present.clone();
    let s = music::find(&p, &st.id)?;
    let (id, v, is_music) = (st.id.clone(), s.value.clone(), s.is_music());
    let mut action = None;
    if st.seen.as_ref().is_some_and(|q| !q.same(&p)) {
        st.problem = None; // an edit since it was said
    }
    st.seen = Some(p.clone());

    ui.horizontal(|ui| {
        let ln = ui.label("Name").id;
        let mut name = s.name().to_owned();
        if ui.text_edit_singleline(&mut name).labelled_by(ln).changed() {
            edit(h, &id, Some(&format!("music:{id}:name")), |v| v["name"] = name.clone().into());
        }
        match preview {
            PreviewState::Off => {
                let tip = if is_music { "Hear it as the game will play it (it loops)" } else { "Hear it as the game will play it" };
                if ui.button("Preview").on_hover_text(tip).clicked() {
                    action = Some(Action::Preview(0));
                }
            }
            PreviewState::Starting(f) => {
                if ui.button("Stop").clicked() {
                    action = Some(Action::Stop);
                }
                ui.add(egui::ProgressBar::new(f).text("Starting the console...").desired_width(160.0));
            }
            PreviewState::Playing(_) => {
                if ui.button("Stop").clicked() {
                    action = Some(Action::Stop);
                }
                ui.weak("Playing. Stop and Preview again to hear your changes.");
            }
        }
        if ui.button(if is_music { "Delete music" } else { "Delete sound" }).clicked() {
            match music::delete(&h.present, &id) {
                Ok(next) => {
                    h.apply(next, None);
                    action = Some(Action::Deleted(format!("{name} deleted.")));
                }
                Err(e) => st.problem = Some(e),
            }
        }
    });
    if let Some(e) = &st.problem {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    if matches!(action, Some(Action::Deleted(_))) {
        return action;
    }

    // A recording.
    if let Some(wav) = music::sample_of(&v) {
        ui.horizontal(|ui| {
            ui.label(format!("A recording: {wav}"));
            match p.files.get(wav).map(|d| music::sample_seconds(d)) {
                Some(Ok(secs)) => {
                    ui.weak(format!("{secs:.1} seconds. The music is silent while it plays."));
                }
                Some(Err(e)) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                None => {
                    ui.colored_label(ui.visuals().error_fg_color, "The file is missing.");
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Replace recording...").clicked()
                && let Some(file) = pick_wav()
            {
                st.problem = file.and_then(|(name, data)| music::set_sample(&h.present, &id, &name, data)).map(|next| h.apply(next, None)).err();
            }
            if ui.button("Use notes instead").on_hover_text("Rows and instruments, played on a channel over the music").clicked() {
                h.apply(music::clear_sample(&h.present, &id), None);
            }
        });
        return action;
    }

    settings(ui, h, st, &id, &v, is_music);
    let noise = !is_music && v["channel"].as_i64() == Some(2);
    egui::Panel::right(egui::Id::unique(("music-instruments", &id))).resizable(false).exact_size(360.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| instruments(ui, h, st, &id, &v, noise));
    });
    let playing = match preview {
        PreviewState::Playing(r) => r,
        _ => None,
    };
    if let Some(r) = tracker(ui, h, st, &id, &v, is_music, playing) {
        action = Some(Action::Preview(r));
    }
    action
}

fn settings(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, is_music: bool) {
    ui.horizontal(|ui| {
        let l = ui.label("Ticks per row").id;
        let mut t = v["ticksPerRow"].as_i64().unwrap_or(6);
        if ui.add(egui::DragValue::new(&mut t).range(1..=255)).labelled_by(l).on_hover_text("A tick is 1/60 of a second").changed() {
            edit(h, id, Some(&format!("music:{id}:ticks")), |v| v["ticksPerRow"] = t.into());
        }
        ui.weak(format!("{} ms a row; {:.0} beats a minute at 4 rows a beat", t * 1000 / 60, 900.0 / t as f64));
        ui.separator();
        if is_music {
            let mut lp = v["loop"].as_bool().unwrap_or(true);
            if ui.checkbox(&mut lp, "Loop").on_hover_text("Play round and round, or stop after the last row").changed() {
                edit(h, id, None, |v| v["loop"] = lp.into());
            }
        } else {
            let l = ui.label("Channel").id;
            let before = v["channel"].as_u64().unwrap_or(0).min(2) as usize;
            let mut ch = before;
            let r = egui::ComboBox::from_id_salt(("sound-channel", id)).selected_text(CHANNEL_NAMES[ch]).show_ui(ui, |ui| {
                for (i, n) in CHANNEL_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut ch, i, *n);
                }
            });
            r.response.labelled_by(l).on_hover_text("The channel this effect takes from the music while it plays");
            if ch != before {
                edit(h, id, None, |v| v["channel"] = ch.into());
            }
            if ui.button("Use a recording...").on_hover_text("A WAV file, played through the DAC instead").clicked()
                && let Some(file) = pick_wav()
            {
                match file.and_then(|(name, data)| music::set_sample(&h.present, id, &name, data)) {
                    Ok(next) => h.apply(next, None),
                    Err(e) => st.problem = Some(e),
                }
            }
        }
    });
}

fn cell_id(id: &str, ch: usize, row: usize) -> egui::Id {
    egui::Id::unique(("music-cell", id, ch, row))
}

/// The rows, with the one `playing` marked. Returns a row to preview from.
fn tracker(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, is_music: bool, playing: Option<usize>) -> Option<usize> {
    let mut preview_from = None;
    let chans = music::channels(v);
    let insts = music::instrument_ids(v);
    let rows = music::row_count(v);
    let errors: Vec<Vec<Option<String>>> = chans.iter().map(|c| music::check_rows(c, &insts)).collect();
    // (A hand-edited file may have more channels than the chip: the build says so.)
    let names: Vec<String> = if is_music {
        (0..chans.len()).map(|c| CHANNEL_NAMES.get(c).map_or(format!("Channel {}", c + 1), |n| n.to_string())).collect()
    } else {
        vec![CHANNEL_NAMES[v["channel"].as_u64().unwrap_or(0).min(2) as usize].to_owned()]
    };
    ui.horizontal(|ui| {
        if ui.button("+ 4 rows").clicked() {
            edit(h, id, None, |v| music::insert_rows(v, usize::MAX, 4));
        }
        if ui.button("+ 16 rows").clicked() {
            edit(h, id, None, |v| music::insert_rows(v, usize::MAX, 16));
        }
        if ui.add_enabled(rows > 1, egui::Button::new("Remove the last row")).clicked() {
            edit(h, id, None, |v| music::delete_row(v, rows - 1));
        }
        if is_music {
            ui.separator();
            if ui.add_enabled(chans.len() < CHANNEL_NAMES.len(), egui::Button::new("+ Channel")).clicked() {
                edit(h, id, None, music::add_channel);
            }
            if ui.add_enabled(chans.len() > 1, egui::Button::new("Remove the last channel")).clicked() {
                edit(h, id, None, music::remove_channel);
            }
        }
    });
    ui.weak("A row: a note and an instrument (C4 lead), a note (C4), off, or - to hold. Down and Enter go to the next row; right-click a row number to preview from it, and more.");
    let first = errors.iter().enumerate().find_map(|(ch, e)| e.iter().enumerate().find_map(|(r, x)| x.as_ref().map(|x| (ch, r, x))));
    if let Some((ch, r, e)) = first {
        ui.colored_label(ui.visuals().error_fg_color, format!("{}, row {r}: {e}", names[ch]));
    }
    let err_colour = ui.visuals().error_fg_color;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new(("tracker", id)).striped(true).spacing(vec2(6.0, 2.0)).show(ui, |ui| {
            ui.label("");
            for n in &names {
                ui.strong(n);
            }
            ui.end_row();
            // One move a frame: the cell given the keyboard sees the same key press.
            let mut moved = false;
            for r in 0..rows {
                let here = playing == Some(r);
                let num = RichText::new(format!("{}{r:02}", if here { "▶" } else { " " })).monospace();
                let num = if here {
                    num.strong().color(BAR)
                } else if r % 4 == 0 {
                    num.strong()
                } else {
                    num.weak()
                };
                let resp = ui.add(egui::Label::new(num).sense(Sense::click())).on_hover_text("Right-click: preview from here, insert or delete a row");
                if here && st.follow_row != Some(r) {
                    // Keep the playing row in view, unless a cell is being typed in.
                    if !ui.memory(|m| m.focused().is_some()) {
                        resp.scroll_to_me(None);
                    }
                    st.follow_row = Some(r);
                }
                resp.context_menu(|ui| {
                    if ui.button("Preview from here").clicked() {
                        preview_from = Some(r);
                        ui.close();
                    }
                    if ui.button("Insert a row above").clicked() {
                        edit(h, id, None, |v| music::insert_rows(v, r, 1));
                        ui.close();
                    }
                    if ui.add_enabled(rows > 1, egui::Button::new("Delete this row")).clicked() {
                        edit(h, id, None, |v| music::delete_row(v, r));
                        ui.close();
                    }
                });
                for (ch, name) in names.iter().enumerate() {
                    let mut text = chans[ch].get(r).cloned().unwrap_or_default();
                    let err = errors[ch].get(r).cloned().flatten();
                    let mut te = TextEdit::singleline(&mut text).id(cell_id(id, ch, r)).desired_width(88.0).font(TextStyle::Monospace);
                    if err.is_some() {
                        te = te.text_color(err_colour);
                    }
                    let resp = ui.add_sized([96.0, 18.0], te).accessible_name(format!("{name} row {r}"));
                    let resp = match &err {
                        Some(e) => resp.on_hover_text(e),
                        None => resp,
                    };
                    if resp.changed() {
                        edit(h, id, Some(&format!("music:{id}:cell:{ch}:{r}")), |v| music::set_cell(v, ch, r, &text));
                    }
                    if st.focus == Some((ch, r)) {
                        resp.request_focus();
                        resp.scroll_to_me(None);
                        st.focus = None;
                    }
                    let (down, up) = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp)));
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if moved {
                    } else if (resp.has_focus() && down) || enter {
                        if r + 1 >= rows {
                            edit(h, id, None, |v| music::insert_rows(v, usize::MAX, 1));
                        }
                        st.focus = Some((ch, r + 1));
                        moved = true;
                    } else if resp.has_focus() && up && r > 0 {
                        st.focus = Some((ch, r - 1));
                        moved = true;
                    }
                }
                ui.end_row();
            }
        });
    });
    if playing.is_none() {
        st.follow_row = None;
    }
    preview_from
}

/// Where the pointer is on a canvas while the button is down on it, starting a new stroke
/// (one undo step) when it goes down.
fn stroke_at(st: &mut MusicUi, resp: &egui::Response, which: Canvas) -> Option<Pos2> {
    let down = resp.is_pointer_button_down_on();
    if !down {
        if st.painting.is_some_and(|(c, ..)| c == which) {
            st.painting = None;
        }
        return None;
    }
    if !st.painting.is_some_and(|(c, ..)| c == which) {
        st.stroke += 1;
    }
    resp.interact_pointer_pos()
}

/// Set step `k` to `level`, and the steps between it and the last one drawn in this stroke.
fn draw_line(st: &mut MusicUi, which: Canvas, k: usize, level: i64, values: &mut [i64]) {
    let (k0, l0) = match st.painting {
        Some((c, k0, l0)) if c == which => (k0, l0),
        _ => (k, level),
    };
    let (a, b) = (k0.min(k), k0.max(k));
    for (j, x) in values.iter_mut().enumerate().take(b + 1).skip(a) {
        *x = if b == a { level } else { l0 + ((level - l0) as f64 * (j as f64 - k0 as f64) / (k as f64 - k0 as f64)).round() as i64 };
    }
    st.painting = Some((which, k, level));
}

/// Use the instrument name being typed, if it changed (renaming the rows that name it).
fn commit_rename(h: &mut History, st: &mut MusicUi, id: &str) {
    let (Some(old), Some(new)) = (st.inst.clone(), st.rename.take()) else { return };
    if old == new {
        return;
    }
    let mut result = Ok(());
    edit(h, id, None, |v| result = music::rename_instrument(v, &old, &new));
    match result {
        Ok(()) => st.inst = Some(new),
        Err(e) => st.problem = Some(e),
    }
}

fn instruments(ui: &mut Ui, h: &mut History, st: &mut MusicUi, id: &str, v: &Value, noise: bool) {
    ui.horizontal(|ui| {
        ui.heading("Instruments");
        if ui.small_button("+ Instrument").clicked() {
            commit_rename(h, st, id);
            let mut name = None;
            edit(h, id, None, |v| name = Some(music::add_instrument(v)));
            st.inst = name;
        }
    });
    let ids = music::instrument_ids(v);
    if !st.inst.as_ref().is_some_and(|i| ids.contains(i)) {
        st.inst = ids.first().cloned();
        st.rename = None;
    }
    ui.horizontal_wrapped(|ui| {
        for i in &ids {
            let uses = music::instrument_uses(v, i);
            if ui.selectable_label(st.inst.as_ref() == Some(i), i).on_hover_text(format!("Named in {uses} row(s)")).clicked() {
                commit_rename(h, st, id); // leaving the name field this way still renames
                st.inst = Some(i.clone());
            }
        }
    });
    let Some(inst) = st.inst.clone() else {
        ui.weak("No instruments yet: a note needs one.");
        return;
    };
    ui.separator();

    // Its name: used when the field is left, renaming the rows that name it too.
    ui.horizontal(|ui| {
        let l = ui.label("Instrument name").id;
        let buf = st.rename.get_or_insert_with(|| inst.clone());
        let r = ui.add(TextEdit::singleline(buf).desired_width(96.0)).labelled_by(l);
        let typed = buf.clone();
        if r.lost_focus() {
            commit_rename(h, st, id);
        } else if !r.has_focus() {
            st.rename = None;
        } else if let Err(e) = music::check_instrument_name(v, Some(&inst), &typed) {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if ui.button("Delete instrument").on_hover_text("Only when no row names it").clicked() {
            let mut result = Ok(());
            edit(h, id, None, |v| result = music::delete_instrument(v, &inst));
            st.problem = result.err();
        }
    });

    // The waveform: 32 steps, -8 to 7, a bar from the middle each.
    ui.strong("Waveform");
    if noise {
        ui.weak("(The noise channel plays only the volume.)");
    }
    let wave = music::wave(v, &inst);
    let levels = (WAVE_MAX - WAVE_MIN + 1) as f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(WAVE_STEPS as f32 * WAVE_CELL.x, levels * WAVE_CELL.y), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Waveform (draw on it)"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BACKDROP);
    let row_top = |l: i64| rect.top() + (WAVE_MAX as i64 - l) as f32 * WAVE_CELL.y;
    let mid = row_top(-1);
    for (k, &l) in wave.iter().enumerate() {
        let x = rect.left() + k as f32 * WAVE_CELL.x;
        let (top, bottom) = if l >= 0 { (row_top(l as i64), mid) } else { (mid, row_top(l as i64) + WAVE_CELL.y) };
        painter.rect_filled(Rect::from_min_max(Pos2::new(x + 1.0, top), Pos2::new(x + WAVE_CELL.x - 1.0, bottom)), 0.0, BAR);
    }
    painter.line_segment([Pos2::new(rect.left(), mid), Pos2::new(rect.right(), mid)], Stroke::new(1.0, Color32::from_gray(90)));
    if let Some(pos) = stroke_at(st, &resp, Canvas::Wave) {
        let k = (((pos.x - rect.left()) / WAVE_CELL.x).floor() as i64).clamp(0, WAVE_STEPS as i64 - 1) as usize;
        let l = (WAVE_MAX as i64 - ((pos.y - rect.top()) / WAVE_CELL.y).floor() as i64).clamp(WAVE_MIN as i64, WAVE_MAX as i64);
        let mut values: Vec<i64> = wave.iter().map(|&x| x as i64).collect();
        draw_line(st, Canvas::Wave, k, l, &mut values);
        let w: Vec<i8> = values.iter().map(|&x| x as i8).collect();
        edit(h, id, Some(&format!("music:{id}:wave:{inst}:{}", st.stroke)), |v| music::set_wave(v, &inst, &w));
    }
    ui.horizontal(|ui| {
        for name in music::PRESETS {
            if ui.small_button(name).clicked() {
                edit(h, id, None, |v| music::set_wave(v, &inst, &music::preset(name)));
            }
        }
    });

    // The volume envelope: a level a tick, the last held.
    ui.add_space(6.0);
    // (A hand-edited file may have no levels: the build says so; drawing starts one.)
    let vol = Some(music::volume(v, &inst)).filter(|l| !l.is_empty()).unwrap_or(vec![VOLUME_MAX]);
    ui.horizontal(|ui| {
        ui.strong("Volume");
        let l = ui.label("Length (ticks)").id;
        let mut n = vol.len();
        if ui.add(egui::DragValue::new(&mut n).range(1..=ENVELOPE_MAX)).labelled_by(l).on_hover_text("How many ticks (1/60 s) it changes for").changed() {
            edit(h, id, Some(&format!("music:{id}:vlen:{inst}")), |v| music::set_volume(v, &inst, &music::resize_envelope(&music::volume(v, &inst), n)));
        }
    });
    let (rect, resp) = ui.allocate_exact_size(vec2(VOLUME_W, VOLUME_H), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Volume envelope (draw on it)"));
    let resp = resp.on_hover_text("The level a tick from the note's start; the last one holds until the next note");
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BACKDROP);
    let col = VOLUME_W / vol.len().max(1) as f32;
    for (k, &l) in vol.iter().enumerate() {
        let top = rect.bottom() - VOLUME_H * l as f32 / VOLUME_MAX as f32;
        let x = rect.left() + k as f32 * col;
        painter.rect_filled(Rect::from_min_max(Pos2::new(x + 1.0, top), Pos2::new(x + col - 1.0, rect.bottom())), 0.0, BAR);
    }
    if let Some(pos) = stroke_at(st, &resp, Canvas::Volume) {
        let k = (((pos.x - rect.left()) / col).floor() as i64).clamp(0, vol.len() as i64 - 1) as usize;
        let l = ((VOLUME_MAX as f32 * (rect.bottom() - pos.y) / VOLUME_H).round() as i64).clamp(0, VOLUME_MAX as i64);
        let mut values: Vec<i64> = vol.iter().map(|&x| x as i64).collect();
        draw_line(st, Canvas::Volume, k, l, &mut values);
        let levels: Vec<u8> = values.iter().map(|&x| x as u8).collect();
        edit(h, id, Some(&format!("music:{id}:volume:{inst}:{}", st.stroke)), |v| music::set_volume(v, &inst, &levels));
    }
    ui.horizontal(|ui| {
        let presets: [(&str, Vec<u8>); 4] = [
            ("Steady", vec![24]),
            ("Fade", (0..12).map(|k| 24 - 2 * k).collect()),
            ("Pluck", vec![31, 24, 18, 13, 9, 6, 4, 2, 1, 0]),
            ("Swell", (1..=8).map(|k| 3 * k).collect()),
        ];
        for (name, levels) in presets {
            if ui.small_button(name).clicked() {
                edit(h, id, None, |v| music::set_volume(v, &inst, &levels));
            }
        }
    });
}
