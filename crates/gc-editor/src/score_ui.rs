//! Drawing the score (`score.rs`): a stave a channel, one long line that scrolls, painted with
//! the Bravura font (SMuFL glyphs, SIL Open Font License, `fonts/`): clefs, the time
//! signature, noteheads, stems, flags, beams within a beat, dots, ties, ledger lines and
//! sharps (in C major, once a bar). Notes take their instrument's colour, and are red where
//! the chip can't play them. The noise channel is one line, its instruments named as drums
//! (kick, snare...): each has a height on the line, the lowest-pitched lowest, and the names
//! above it say which, from the top. While Preview plays, a line marks the row playing and
//! the score follows it. Spacing follows the notes' lengths, the same in every stave, so the
//! beats line up.

use egui::epaint::CubicBezierShape;
use egui::{Color32, FontFamily, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, vec2};
use serde_json::Value;

use crate::music::{self, CHANNEL_NAMES};
use crate::music_ui::{BAR, CHANNEL_COLOURS, MusicUi, note_name};
use crate::score::{self, Clef, Meter, Staff};

/// The music font's family name.
pub const FAMILY: &str = "Bravura";

/// Install the music font (once: again does nothing).
pub fn add_font(ctx: &egui::Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    ctx.add_font(FontInsert::new(
        FAMILY,
        egui::FontData::from_static(include_bytes!("../fonts/Bravura.otf")),
        vec![InsertFontFamily { family: FontFamily::Name(FAMILY.into()), priority: FontPriority::Highest }],
    ));
}

// SMuFL code points.
const G_CLEF: char = '\u{E050}';
const F_CLEF: char = '\u{E062}';
const PERCUSSION_CLEF: char = '\u{E069}';
const HEADS: [char; 3] = ['\u{E0A2}', '\u{E0A3}', '\u{E0A4}']; // whole, half, black
const X_HEADS: [char; 3] = ['\u{E0A7}', '\u{E0A8}', '\u{E0A9}'];
const FLAGS_UP: [char; 4] = ['\u{E240}', '\u{E242}', '\u{E244}', '\u{E246}'];
const FLAGS_DOWN: [char; 4] = ['\u{E241}', '\u{E243}', '\u{E245}', '\u{E247}'];
const RESTS: [char; 7] = ['\u{E4E3}', '\u{E4E4}', '\u{E4E5}', '\u{E4E6}', '\u{E4E7}', '\u{E4E8}', '\u{E4E9}'];
const SHARP: char = '\u{E262}';
const NATURAL: char = '\u{E261}';
const DOT: char = '\u{E1E7}';
const TIME_DIGITS: u32 = 0xE080;

/// A staff space, in points.
const SP: f32 = 7.0;
const STAFF_COLOUR: Color32 = Color32::from_gray(110);
const OUT_OF_RANGE: Color32 = Color32::from_rgb(0xe8, 0x50, 0x50);
const INSTRUMENT_COLOURS: [Color32; 6] = [
    Color32::from_rgb(0x5a, 0xa8, 0xf0),
    Color32::from_rgb(0xf0, 0xa0, 0x40),
    Color32::from_rgb(0x7c, 0xd0, 0x8a),
    Color32::from_rgb(0xe0, 0x80, 0xc8),
    Color32::from_rgb(0xe8, 0xd8, 0x60),
    Color32::from_rgb(0x70, 0xd8, 0xd8),
];

struct Engraver<'a> {
    painter: &'a Painter,
}

impl Engraver<'_> {
    fn font() -> FontId {
        // SMuFL: an em is four staff spaces.
        FontId::new(SP * 4.0, FontFamily::Name(FAMILY.into()))
    }

    /// Draw `c` with its origin (on its baseline) at `p`; returns its width.
    fn glyph(&self, c: char, p: Pos2, colour: Color32) -> f32 {
        let g = self.painter.layout_no_wrap(c.to_string(), Self::font(), colour);
        let (base, w) = g.rows.first().and_then(|r| r.glyphs.first().map(|gl| (r.pos.y + gl.pos.y, gl.advance_width))).unwrap_or((0.0, 0.0));
        self.painter.galley(Pos2::new(p.x, p.y - base), g, colour);
        w
    }

    fn width(&self, c: char) -> f32 {
        let g = self.painter.layout_no_wrap(c.to_string(), Self::font(), Color32::WHITE);
        g.rows.first().and_then(|r| r.glyphs.first().map(|gl| gl.advance_width)).unwrap_or(SP)
    }
}

/// A channel's stave, ready to draw.
struct Laid {
    ch: usize,
    staff: Staff,
    /// Each symbol's sharp or natural, if it needs one.
    accidentals: Vec<Option<char>>,
    /// Groups of symbols (indices) beamed together.
    beams: Vec<Vec<usize>>,
    /// On the noise line, each instrument (drum) has a height, the lowest-pitched lowest.
    drums: Vec<(Option<String>, i32)>,
}

impl Laid {
    /// Where a note goes, in half-spaces above the bottom line.
    fn pos(&self, n: &crate::roll::Note) -> i32 {
        match self.staff.clef {
            Clef::Percussion => self.drums.iter().find(|(i, _)| *i == n.inst).map_or(4, |d| d.1),
            c => score::position(n.midi, c).0,
        }
    }
}

fn lay(ch: usize, staff: Staff, m: &Meter) -> Laid {
    let mut accidentals = vec![None; staff.syms.len()];
    // Sharps last written in the bar, by white-key step.
    let mut sharp_in_bar: std::collections::HashMap<i32, bool> = Default::default();
    let mut bar = usize::MAX;
    for (k, y) in staff.syms.iter().enumerate() {
        if y.start / m.bar() != bar {
            bar = y.start / m.bar();
            sharp_in_bar.clear();
        }
        let Some(n) = y.note.map(|n| &staff.notes[n]) else { continue };
        if staff.clef == Clef::Percussion {
            continue;
        }
        let (step, sharp) = score::step(n.midi);
        let was = sharp_in_bar.get(&step).copied().unwrap_or(false);
        if !y.cont && sharp != was {
            accidentals[k] = Some(if sharp { SHARP } else { NATURAL });
        }
        sharp_in_bar.insert(step, sharp);
    }
    // Notes of an eighth or shorter within one beat, with no rest between, share beams.
    let mut beams: Vec<Vec<usize>> = vec![];
    let mut group: Vec<usize> = vec![];
    let beat = m.beat();
    for (k, y) in staff.syms.iter().enumerate() {
        let beamable = y.note.is_some() && y.value.beams() > 0 && !y.bar_rest;
        let same_beat = group.first().is_some_and(|&g| staff.syms[g].start / beat == y.start / beat);
        if !(beamable && same_beat) && !group.is_empty() {
            if group.len() > 1 {
                beams.push(std::mem::take(&mut group));
            }
            group.clear();
        }
        if beamable && (y.start + y.len - 1) / beat == y.start / beat {
            group.push(k);
        }
    }
    if group.len() > 1 {
        beams.push(group);
    }
    // The drums by their mean pitch, spread over the line: one on it, two either side...
    let mut drums: Vec<(Option<String>, f32)> = vec![];
    for n in &staff.notes {
        if !drums.iter().any(|(i, _)| *i == n.inst) {
            let of: Vec<f32> = staff.notes.iter().filter(|m| m.inst == n.inst).map(|m| m.midi as f32).collect();
            drums.push((n.inst.clone(), of.iter().sum::<f32>() / of.len() as f32));
        }
    }
    drums.sort_by(|a, b| a.1.total_cmp(&b.1));
    let at: &[i32] = match drums.len() {
        1 => &[4],
        2 => &[2, 6],
        3 => &[2, 4, 6],
        _ => &[0, 2, 4, 6, 8],
    };
    let drums = drums.into_iter().enumerate().map(|(k, (i, _))| (i, at[k % at.len()])).collect();
    Laid { ch, staff, accidentals, beams, drums }
}

/// The colour for each instrument of the file, in name order.
fn instrument_colour(v: &Value, inst: Option<&str>) -> Color32 {
    let mut names: Vec<&String> = v["instruments"].as_object().map(|o| o.keys().collect()).unwrap_or_default();
    names.sort();
    let k = inst.and_then(|i| names.iter().position(|n| n.as_str() == i)).unwrap_or(0);
    INSTRUMENT_COLOURS[k % INSTRUMENT_COLOURS.len()]
}

/// The score of `v`, read-only, with the row `playing` marked.
pub fn view(ui: &mut Ui, st: &mut MusicUi, id: &str, v: &Value, is_music: bool, playing: Option<usize>) {
    ui.weak("The score shows the rows as notes. Change them in the Tracker or the Piano roll.");
    let m = Meter::default();
    let chans = music::channels(v);
    let total = chans.iter().map(Vec::len).max().unwrap_or(0);
    let effect_ch = v["channel"].as_u64().unwrap_or(0) as usize;
    let laid: Vec<Laid> = chans
        .iter()
        .enumerate()
        .map(|(c, rows)| {
            let ch = if is_music { c } else { effect_ch.min(2) };
            lay(ch, score::staff(rows, &m, ch == 2), &m)
        })
        .collect();

    // Spacing: each row gets the room the longest-living symbol over it needs, per row.
    let mut row_w = vec![SP * 0.9; total];
    for l in &laid {
        for (k, y) in l.staff.syms.iter().enumerate() {
            let mut w = if y.bar_rest { SP * 6.0 } else { SP * (2.2 + 1.4 * (y.len as f32).log2()) };
            if y.value.dotted {
                w += SP * 0.6;
            }
            if l.accidentals[k].is_some() {
                w += SP * 1.1;
            }
            let per = w / y.len as f32;
            for r in &mut row_w[y.start..y.start + y.len] {
                *r = r.max(per);
            }
        }
    }
    let bar_gap = SP * 1.2;
    let start_x = SP * 9.0;
    let mut x_of = Vec::with_capacity(total + 1);
    let mut x = start_x;
    for (r, w) in row_w.iter().enumerate() {
        if r > 0 && r % m.bar() == 0 {
            x += bar_gap;
        }
        x_of.push(x);
        x += w;
    }
    x_of.push(x);
    let end_x = x + SP;
    let heights: Vec<f32> = laid.iter().map(|l| if l.staff.clef == Clef::Percussion { SP * 12.0 } else { SP * 16.0 }).collect();

    let follow = playing.filter(|_| playing != st.score_follow);
    st.score_follow = playing;
    st.score_drawn.clear();
    egui::ScrollArea::both().auto_shrink(false).id_salt(("score", id)).show(ui, |ui| {
        let size = vec2(end_x + SP * 2.0, heights.iter().sum::<f32>() + SP * 2.0);
        let (area, resp) = ui.allocate_exact_size(size, Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The score"));
        st.score_at = Some(area);
        let painter = ui.painter_at(area);
        let e = Engraver { painter: &painter };
        let head_w = e.width(HEADS[2]);
        let mut top = area.top() + SP;
        let mut first_line = f32::MAX;
        let mut last_line = 0.0f32;
        for (l, h) in laid.iter().zip(&heights) {
            let perc = l.staff.clef == Clef::Percussion;
            // The bottom line's y; a position is half-spaces above it.
            let bottom = if perc { top + SP * 9.0 } else { top + SP * 11.0 };
            let y = |pos: i32| bottom - pos as f32 * SP / 2.0;
            let x0 = area.left();
            // The channel's name, its instruments in their colours.
            let mut lx = x0 + SP;
            let name = if is_music { CHANNEL_NAMES[l.ch] } else { "Sound effect" };
            let g = painter.layout_no_wrap(name.to_owned(), FontId::proportional(12.0), CHANNEL_COLOURS[l.ch.min(2)]);
            let gw = g.size().x;
            painter.galley(Pos2::new(lx, top), g, CHANNEL_COLOURS[l.ch.min(2)]);
            lx += gw + 8.0;
            let mut seen: Vec<&str> = vec![];
            let mut named: Vec<&str> = l.staff.notes.iter().filter_map(|n| n.inst.as_deref()).collect();
            if perc {
                // Drums from the top of the line down, as they sit on it.
                named.sort_by_key(|i| -l.drums.iter().find(|d| d.0.as_deref() == Some(*i)).map_or(4, |d| d.1));
            }
            for i in named {
                if !seen.contains(&i) {
                    seen.push(i);
                    let c = instrument_colour(v, Some(i));
                    let g = painter.layout_no_wrap(i.to_owned(), FontId::proportional(11.0), c);
                    let gw = g.size().x;
                    painter.galley(Pos2::new(lx, top + 1.0), g, c);
                    lx += gw + 6.0;
                }
            }
            // The lines, the clef and the time signature.
            let lines: &[i32] = if perc { &[4] } else { &[0, 2, 4, 6, 8] };
            for &p in lines {
                painter.line_segment([Pos2::new(x0 + SP, y(p)), Pos2::new(x0 + end_x, y(p))], Stroke::new(1.0, STAFF_COLOUR));
            }
            first_line = first_line.min(y(*lines.last().unwrap()));
            last_line = last_line.max(y(lines[0]));
            let (clef, at) = match l.staff.clef {
                Clef::Treble => (G_CLEF, 2),
                Clef::Bass => (F_CLEF, 6),
                Clef::Percussion => (PERCUSSION_CLEF, 4),
            };
            e.glyph(clef, Pos2::new(x0 + SP * 1.6, y(at)), Color32::from_gray(200));
            let (num, den) = m.time_signature();
            for (n, pos) in [(num, 6), (den, 2)] {
                let digits: Vec<char> = n.to_string().chars().map(|d| char::from_u32(TIME_DIGITS + d.to_digit(10).unwrap_or(0)).unwrap_or(' ')).collect();
                let w: f32 = digits.iter().map(|&d| e.width(d)).sum();
                let mut dx = x0 + SP * 6.2 - w / 2.0;
                for d in digits {
                    dx += e.glyph(d, Pos2::new(dx, y(pos)), Color32::from_gray(200));
                }
            }
            // Bar lines, and the end.
            for r in (m.bar()..total).step_by(m.bar()) {
                let bx = x0 + x_of[r] - bar_gap / 2.0;
                painter.line_segment([Pos2::new(bx, y(*lines.last().unwrap())), Pos2::new(bx, y(lines[0]))], Stroke::new(1.0, STAFF_COLOUR));
            }
            let ex = x0 + end_x;
            let (yt, yb) = (y(*lines.last().unwrap()) - if perc { SP } else { 0.0 }, y(lines[0]) + if perc { SP } else { 0.0 });
            painter.line_segment([Pos2::new(ex - SP * 0.6, yt), Pos2::new(ex - SP * 0.6, yb)], Stroke::new(1.0, STAFF_COLOUR));
            painter.rect_filled(Rect::from_min_max(Pos2::new(ex - SP * 0.35, yt), Pos2::new(ex, yb)), 0.0, STAFF_COLOUR);

            // Where each symbol's head goes, and how it's drawn.
            let head_x = |k: usize| {
                let y = &l.staff.syms[k];
                x0 + x_of[y.start] + SP * 0.4 + if l.accidentals[k].is_some() { SP * 1.1 } else { 0.0 }
            };
            let colour_of = |k: usize| {
                let n = &l.staff.notes[l.staff.syms[k].note.unwrap_or(0)];
                if gc_studio::sound::period(&note_name(n.midi)).is_err() { OUT_OF_RANGE } else { instrument_colour(v, n.inst.as_deref()) }
            };
            let beamed: std::collections::HashSet<usize> = l.beams.iter().flatten().copied().collect();
            let mut drawn = 0;
            for (k, s) in l.staff.syms.iter().enumerate() {
                let hx = head_x(k);
                let Some(ni) = s.note else {
                    // A rest: a bar's rest hangs in the middle of the bar.
                    let grey = Color32::from_gray(150);
                    if s.bar_rest {
                        let mid = x0 + (x_of[s.start] + x_of[s.start + s.len]) / 2.0;
                        let w = e.width(RESTS[0]);
                        e.glyph(RESTS[0], Pos2::new(mid - w / 2.0, y(6)), grey);
                    } else {
                        let g = RESTS[(s.value.base as usize).min(RESTS.len() - 1)];
                        let w = e.glyph(g, Pos2::new(hx, y(if s.value.base == 0 { 6 } else { 4 })), grey);
                        if s.value.dotted {
                            e.glyph(DOT, Pos2::new(hx + w + SP * 0.3, y(5)), grey);
                        }
                    }
                    continue;
                };
                let n = &l.staff.notes[ni];
                let pos = l.pos(n);
                let colour = colour_of(k);
                let heads = if perc { &X_HEADS } else { &HEADS };
                let head = heads[(s.value.base as usize).min(2)];
                e.glyph(head, Pos2::new(hx, y(pos)), colour);
                drawn += 1;
                // Ledger lines.
                let mut lp = -2;
                while lp >= pos && !perc {
                    painter.line_segment([Pos2::new(hx - SP * 0.4, y(lp)), Pos2::new(hx + head_w + SP * 0.4, y(lp))], Stroke::new(1.0, STAFF_COLOUR));
                    lp -= 2;
                }
                let mut lp = 10;
                while lp <= pos && !perc {
                    painter.line_segment([Pos2::new(hx - SP * 0.4, y(lp)), Pos2::new(hx + head_w + SP * 0.4, y(lp))], Stroke::new(1.0, STAFF_COLOUR));
                    lp += 2;
                }
                if let Some(a) = l.accidentals[k] {
                    e.glyph(a, Pos2::new(hx - SP * 1.1, y(pos)), colour);
                }
                if s.value.dotted {
                    e.glyph(DOT, Pos2::new(hx + head_w + SP * 0.35, y(pos + if pos % 2 == 0 { 1 } else { 0 })), colour);
                }
                // Stem and flag, for those not beamed.
                let up = perc || pos < 4;
                if s.value.base >= 1 && !beamed.contains(&k) {
                    let (sx, y0, y1) = if up { (hx + head_w - 0.6, y(pos) - SP * 0.2, y(pos) - SP * 3.5) } else { (hx + 0.6, y(pos) + SP * 0.2, y(pos) + SP * 3.5) };
                    painter.line_segment([Pos2::new(sx, y0), Pos2::new(sx, y1)], Stroke::new(1.1, colour));
                    let b = s.value.beams() as usize;
                    if b > 0 {
                        let f = if up { FLAGS_UP } else { FLAGS_DOWN }[(b - 1).min(3)];
                        e.glyph(f, Pos2::new(sx - 0.6, y1), colour);
                    }
                }
                // A tie to the next part, on the side away from the stem.
                if s.tied && k + 1 < l.staff.syms.len() {
                    let nx = head_x(k + 1);
                    let side = if up { 1.0 } else { -1.0 };
                    let yy = y(pos) + side * SP * 0.6;
                    let (a, b) = (Pos2::new(hx + head_w * 0.8, yy), Pos2::new(nx + head_w * 0.2, yy));
                    let bend = side * SP * 0.9;
                    let curve = CubicBezierShape::from_points_stroke(
                        [a, Pos2::new(a.x + (b.x - a.x) * 0.25, yy + bend), Pos2::new(a.x + (b.x - a.x) * 0.75, yy + bend), b],
                        false,
                        Color32::TRANSPARENT,
                        Stroke::new(1.4, colour),
                    );
                    painter.add(curve);
                }
            }
            // Beams: flat, beyond the furthest note; a level more for each halving.
            for g in &l.beams {
                let ps: Vec<i32> = g.iter().map(|&k| l.pos(&l.staff.notes[l.staff.syms[k].note.unwrap_or(0)])).collect();
                let up = perc || ps.iter().sum::<i32>() < 4 * ps.len() as i32;
                let beam_y = if up { ps.iter().map(|&p| y(p)).fold(f32::MAX, f32::min) - SP * 3.5 } else { ps.iter().map(|&p| y(p)).fold(f32::MIN, f32::max) + SP * 3.5 };
                let stem_x: Vec<f32> = g.iter().map(|&k| if up { head_x(k) + head_w - 0.6 } else { head_x(k) + 0.6 }).collect();
                for (j, &k) in g.iter().enumerate() {
                    let yp = y(ps[j]);
                    painter.line_segment([Pos2::new(stem_x[j], yp + if up { -SP * 0.2 } else { SP * 0.2 }), Pos2::new(stem_x[j], beam_y)], Stroke::new(1.1, colour_of(k)));
                }
                let colour = colour_of(g[0]);
                let levels = g.iter().map(|&k| l.staff.syms[k].value.beams()).max().unwrap_or(1);
                for level in 1..=levels {
                    let off = (level - 1) as f32 * SP * 0.75;
                    let (ya, yb) = if up { (beam_y + off, beam_y + off + SP * 0.5) } else { (beam_y - off - SP * 0.5, beam_y - off) };
                    let has = |j: usize| l.staff.syms[g[j]].value.beams() >= level;
                    for j in 0..g.len() {
                        if !has(j) {
                            continue;
                        }
                        if j + 1 < g.len() && has(j + 1) {
                            painter.rect_filled(Rect::from_min_max(Pos2::new(stem_x[j], ya), Pos2::new(stem_x[j + 1], yb)), 0.0, colour);
                        } else if j == 0 || !has(j - 1) {
                            // Alone at this level: a stub towards its neighbour.
                            let (a, b) = if j + 1 < g.len() { (stem_x[j], stem_x[j] + SP) } else { (stem_x[j] - SP, stem_x[j]) };
                            painter.rect_filled(Rect::from_min_max(Pos2::new(a, ya), Pos2::new(b, yb)), 0.0, colour);
                        }
                    }
                }
            }
            st.score_drawn.push(drawn);
            top += h;
        }
        // The row playing.
        if let Some(r) = playing.filter(|&r| r < total) {
            let px = area.left() + x_of[r] + SP * 0.4 + head_w / 2.0;
            let line = Rect::from_min_max(Pos2::new(px - 1.0, first_line - SP * 3.0), Pos2::new(px + 1.0, last_line + SP * 3.0));
            painter.rect_filled(line, 0.0, BAR);
            if follow.is_some() {
                ui.scroll_to_rect(line.expand2(vec2(SP * 20.0, 0.0)), Some(egui::Align::Center));
            }
        }
    });
}
