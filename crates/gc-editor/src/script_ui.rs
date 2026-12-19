//! The event list: a script as an indented list of events, each one line (its summary) that
//! opens into a form. Expressions are typed as text and parsed as you type; the project
//! keeps the last text that parsed, and leaving the field shows it again. Used for actor,
//! trigger, scene and custom scripts.

use std::collections::{HashMap, HashSet};

use egui::{ComboBox, DragValue, RichText, TextEdit, Ui};
use serde_json::{Value, json};

use crate::events::{self, GROUPS, KINDS};
use crate::expr::{self, Place, Scope};
use crate::history::History;
use crate::model::{self, DIRS};
use crate::project::Project;

/// Editor state shared by every script: open events, text being typed, the clipboard.
#[derive(Default)]
pub struct ScriptUi {
    pub open: HashSet<String>,
    /// Text being typed in a field, by field key, while it is focused (or doesn't parse).
    pub edits: HashMap<String, String>,
    pub clipboard: Option<Value>,
    /// The slot shown for each owner (file + pointer).
    slot: HashMap<String, String>,
    /// A variable just made from an event's dropdown, to name right there.
    naming: Option<String>,
    focus_name: bool,
    /// A variable or script whose Delete was pressed while it is in use.
    pub confirm: Option<String>,
    /// An event to scroll into view once it is drawn (a build problem's).
    pub reveal: Option<String>,
}

const BUTTONS: [&str; 9] = ["a", "b", "c", "d", "pause", "up", "down", "left", "right"];

/// The four pens, for people.
pub const PENS: [&str; 4] = ["pen 0 (lightest)", "pen 1", "pen 2", "pen 3 (darkest)"];

const EFFECTS: [(&str, &str); 4] = [
    ("none", "As drawn"),
    ("flash", "Flash (every pen one shade, for a while)"),
    ("silhouette", "Silhouette (every pen one shade)"),
    ("remap", "Other shades (each pen drawn as another)"),
];

/// A pen chooser. Returns the new pen when it changed.
fn pen_box(ui: &mut Ui, salt: &str, label: &str, pen: u64) -> Option<u64> {
    let mut out = None;
    let l = ui.label(label).id;
    ComboBox::from_id_salt(salt)
        .selected_text(PENS[pen.min(3) as usize])
        .show_ui(ui, |ui| {
            for (i, name) in PENS.iter().enumerate() {
                if ui.selectable_label(i as u64 == pen, *name).clicked() {
                    out = Some(i as u64);
                }
            }
        })
        .response
        .labelled_by(l);
    out
}

/// A speed in pixels a tick (1/16 to 8, in sixteenths). Returns it when it changed.
pub fn speed_form(ui: &mut Ui, label: &str, v: f64) -> Option<f64> {
    let mut s = v;
    let l = ui.label(label).id;
    let r = ui.add(DragValue::new(&mut s).range(0.0625..=8.0).speed(0.0625).max_decimals(4)).labelled_by(l);
    let s = ((s * 16.0).round() / 16.0).clamp(0.0625, 8.0);
    (r.changed() && s != v).then_some(s)
}

/// The collision groups a list holds ("player", "1", "2", "3"), as a row of checkboxes over
/// `options` (value, label). `cur` is the list, or `default` when left out. Returns the new
/// list when it changed.
pub fn groups_form(ui: &mut Ui, label: &str, cur: &Value, default: &[&str], options: &[(&str, &str)]) -> Option<Value> {
    let have: Vec<String> = match cur.as_array() {
        Some(a) => a.iter().filter_map(|g| g.as_str().map(str::to_owned)).collect(),
        None => default.iter().map(|s| s.to_string()).collect(),
    };
    let mut out = None;
    ui.label(label);
    ui.horizontal_wrapped(|ui| {
        for (v, name) in options {
            let mut on = have.iter().any(|h| h == v);
            if ui.checkbox(&mut on, *name).changed() {
                // Kept in the options' order.
                let list: Vec<&str> = options.iter().map(|o| o.0).filter(|o| if o == v { on } else { have.iter().any(|h| h == o) }).collect();
                out = Some(json!(list));
            }
        }
    });
    out
}

/// Collision groups, for the forms: what each is called.
pub const GROUP_NAMES: [(&str, &str); 4] = [("player", "the player"), ("1", "group 1"), ("2", "group 2"), ("3", "group 3")];

/// A palette effect's form (`common.schema.json#/$defs/paletteEffect`). Returns the new
/// effect when it changed. Pen 0 stays see-through in sprites whatever the effect.
pub fn palette_form(ui: &mut Ui, salt: &str, v: &Value) -> Option<Value> {
    let kind = v["effect"].as_str().unwrap_or("none").to_owned();
    let pen = v["pen"].as_u64().unwrap_or(3);
    let mut out = None;
    ui.push_id(salt, |ui| {
        let l = ui.label("Shades").id;
        ComboBox::from_id_salt("effect")
            .selected_text(EFFECTS.iter().find(|e| e.0 == kind).map_or("?", |e| e.1))
            .width(260.0)
            .show_ui(ui, |ui| {
                for (k, name) in EFFECTS {
                    if ui.selectable_label(k == kind, name).clicked() && k != kind {
                        out = Some(match k {
                            "flash" => json!({ "effect": "flash", "pen": 0, "ticks": 8 }),
                            "silhouette" => json!({ "effect": "silhouette", "pen": 3 }),
                            "remap" => json!({ "effect": "remap", "map": [0, 3, 2, 1] }),
                            _ => json!({ "effect": "none" }),
                        });
                    }
                }
            })
            .response
            .labelled_by(l);
        match kind.as_str() {
            "flash" | "silhouette" => {
                ui.horizontal(|ui| {
                    if let Some(p) = pen_box(ui, "pen", "Drawn in", pen) {
                        let mut n = v.clone();
                        n["pen"] = p.into();
                        out = Some(n);
                    }
                });
                if kind == "flash" {
                    ui.horizontal(|ui| {
                        let mut t = v["ticks"].as_i64().unwrap_or(8);
                        let l = ui.label("For (ticks)").id;
                        if ui.add(DragValue::new(&mut t).range(1..=255)).labelled_by(l).changed() {
                            let mut n = v.clone();
                            n["ticks"] = t.into();
                            out = Some(n);
                        }
                    });
                }
            }
            "remap" => {
                let map: Vec<u64> = (0..4).map(|i| v["map"][i].as_u64().unwrap_or(i as u64)).collect();
                for i in 1..4 {
                    ui.horizontal(|ui| {
                        if let Some(p) = pen_box(ui, &format!("map{i}"), &format!("{} drawn as", PENS[i]), map[i]) {
                            let mut n = v.clone();
                            n["map"] = json!(map);
                            n["map"][i] = p.into();
                            out = Some(n);
                        }
                    });
                }
            }
            _ => {}
        }
    });
    out
}

/// A text field that keeps what is typed while it has the focus. Returns the response and
/// the new text when it changed.
pub fn buffered(ui: &mut Ui, su: &mut ScriptUi, key: &str, shown: &str, edit: impl FnOnce(&mut String) -> TextEdit<'_>) -> (egui::Response, Option<String>) {
    let mut text = su.edits.get(key).cloned().unwrap_or_else(|| shown.to_owned());
    let r = ui.add(edit(&mut text));
    let changed = r.changed().then(|| text.clone());
    if r.changed() || r.has_focus() {
        su.edits.insert(key.to_owned(), text);
    } else if r.lost_focus() {
        su.edits.remove(key);
    }
    (r, changed)
}

#[allow(clippy::too_many_arguments)]
/// A name field for a variable, constant or parameter: applied while valid, the problem shown
/// while not.
pub fn name_field(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, id: &str, current: &str, label: &str, width: f32, set: impl FnOnce(&Project, &str) -> Project) -> egui::Response {
    let key = format!("name:{id}");
    let l = ui.label(label).id;
    let (r, changed) = buffered(ui, su, &key, current, |t| TextEdit::singleline(t).desired_width(width));
    let r = r.labelled_by(l);
    let typed = su.edits.get(&key).cloned();
    if let Some(t) = changed
        && model::check_name(&h.present, id, &t).is_ok()
    {
        let next = set(&h.present, &t);
        h.apply(next, Some(&key));
    }
    if let Some(t) = typed
        && let Err(e) = model::check_name(&h.present, id, &t)
    {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    r
}

/// The script slots of an owner (an actor, a trigger, the scene): a tab per slot, then its
/// events. `owner` is the pointer to the owner ("" for the scene itself).
impl ScriptUi {
    /// Shows `slot` of the scripts owned by `key` (file + owner pointer), as if it was picked.
    pub fn show_slot(&mut self, key: &str, slot: &str) {
        self.slot.insert(key.to_owned(), slot.to_owned());
    }
}

pub fn slots(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, file: &str, owner: &str, slots: &[(&str, &str)], at: &Place) {
    let root = h.present.read_json(file).unwrap_or(Value::Null);
    let key = format!("{file}{owner}");
    let count = |slot: &str| root.pointer(&format!("{owner}/scripts/{slot}")).and_then(|l| l.as_array()).map_or(0, |l| l.len());
    let chosen = su.slot.get(&key).cloned().unwrap_or_else(|| {
        // The first slot with events, else the first.
        slots.iter().find(|(s, _)| count(s) > 0).unwrap_or(&slots[0]).0.to_owned()
    });
    ui.horizontal_wrapped(|ui| {
        for (s, when) in slots {
            let n = count(s);
            let text = if n > 0 { format!("{} ({n})", cap(when)) } else { cap(when) };
            if ui.selectable_label(chosen == *s, text).clicked() {
                su.slot.insert(key.clone(), s.to_string());
            }
        }
    });
    ui.add_space(4.0);
    editor(ui, h, su, file, &format!("{owner}/scripts/{chosen}"), at);
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// The events of the list at `list` in `file`.
pub fn editor(ui: &mut Ui, h: &mut History, su: &mut ScriptUi, file: &str, list: &str, at: &Place) {
    let p = h.present.clone();
    let root = p.read_json(file).unwrap_or(Value::Null);
    let events = root.pointer(list).and_then(|l| l.as_array()).cloned().unwrap_or_default();
    let scope = Scope::new(&p, at);
    // Escape closes the events' forms (not while a field, a menu or a dialog has it).
    if !su.open.is_empty()
        && crate::theme::keys_free(ui.ctx())
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        su.open.clear();
    }
    let mut cx = Cx { h, su, p: &p, file, scope: &scope, at };
    ui.push_id(list, |ui| cx.list(ui, list, &events));
}

/// An event being dragged by its grip: its list, where it was, and its id.
#[derive(Clone)]
struct Dragging {
    list: String,
    from: usize,
    id: String,
}

fn drag_id() -> egui::Id {
    egui::Id::unique("event-drag")
}

/// Forget an event drag once no button is down (called at the end of each frame): one whose
/// list wasn't drawn, or that had nowhere to drop, never moves an event later.
pub fn end_drag(ctx: &egui::Context) {
    if !ctx.input(|i| i.pointer.any_down()) {
        ctx.data_mut(|d| d.remove::<Dragging>(drag_id()));
    }
}

struct Cx<'a> {
    h: &'a mut History,
    su: &'a mut ScriptUi,
    p: &'a Project,
    file: &'a str,
    scope: &'a Scope,
    at: &'a Place,
}

impl Cx<'_> {
    fn apply(&mut self, f: impl FnOnce(&Project) -> Project, tag: Option<&str>) {
        let next = f(&self.h.present);
        self.h.apply(next, tag);
    }

    /// Change a field of an event; edits to one field in a row are one undo step.
    fn set(&mut self, id: &str, field: &str, f: impl FnOnce(&mut Value)) {
        let file = self.file.to_owned();
        self.apply(|p| events::update(p, &file, id, f), Some(&format!("ev:{id}:{field}")));
    }

    fn list(&mut self, ui: &mut Ui, ptr: &str, list: &[Value]) {
        let mut cards = vec![];
        for (i, e) in list.iter().enumerate() {
            let id = e["id"].as_str().unwrap_or("").to_owned();
            cards.push(ui.push_id(&id, |ui| self.event(ui, &format!("{ptr}/{i}"), e, i, list.len())).inner);
        }
        self.drop_here(ui, ptr, list, &cards);
        ui.horizontal(|ui| {
            self.add_menu(ui, ptr);
            if let Some(c) = self.su.clipboard.clone()
                && ui.button("Paste").on_hover_text("The copied event, at the end").clicked()
            {
                let file = self.file.to_owned();
                self.apply(|p| events::insert(p, &file, ptr, None, events::fresh(p, &c)), None);
            }
        });
    }

    /// + Event: a search box over the events, and the events by group while it's empty.
    fn add_menu(&mut self, ui: &mut Ui, ptr: &str) {
        let key = egui::Id::unique(("event-search", ptr));
        let mut picked = None;
        let shown = ui.menu_button("+ Event", |ui| {
            let mut q: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let t = ui.add(TextEdit::singleline(&mut q).hint_text("Search, or pick below").desired_width(220.0));
            t.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, "Search events"));
            crate::theme::first_focus(&t);
            ui.data_mut(|d| d.insert_temp(key, q.clone()));
            let words: Vec<String> = q.to_lowercase().split_whitespace().map(str::to_owned).collect();
            if words.is_empty() {
                for g in GROUPS {
                    ui.menu_button(g, |ui| {
                        for k in KINDS.iter().filter(|k| k.group == g) {
                            if ui.button(k.label).clicked() {
                                picked = Some(k.ty);
                            }
                        }
                    });
                }
                return;
            }
            let hits: Vec<_> = KINDS.iter().filter(|k| words.iter().all(|w| format!("{} {}", k.label, k.group).to_lowercase().contains(w.as_str()))).collect();
            if hits.is_empty() {
                ui.weak("No event called that.");
            }
            // Enter in the field (which gives up the keyboard as it's pressed) picks the first.
            if let Some(k) = hits.first()
                && (t.has_focus() || t.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                picked = Some(k.ty);
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for k in hits {
                    if ui.add(egui::Button::new(k.label).shortcut_text(RichText::new(k.group).weak())).clicked() {
                        picked = Some(k.ty);
                    }
                }
            });
        });
        if shown.inner.is_none() {
            ui.data_mut(|d| d.remove::<String>(key)); // a fresh search next time
        }
        if let Some(ty) = picked {
            let e = events::new_event(&self.h.present, ty, self.scope);
            let id = e["id"].as_str().unwrap_or("").to_owned();
            let file = self.file.to_owned();
            self.apply(|p| events::insert(p, &file, ptr, None, e), None);
            self.su.open.insert(id);
            ui.data_mut(|d| d.remove::<String>(key));
            egui::Popup::close_all(ui.ctx());
        }
    }

    /// While an event of this list is dragged by its grip: where it would go, and on letting go,
    /// it goes there.
    fn drop_here(&mut self, ui: &mut Ui, ptr: &str, list: &[Value], cards: &[egui::Rect]) {
        // A drag left over (its list gone, or nowhere to drop) ends with the button: `end_drag`.
        let Some(d) = ui.data(|d| d.get_temp::<Dragging>(drag_id())).filter(|d| d.list == ptr) else { return };
        let Some(at) = ui.input(|i| i.pointer.interact_pos()) else { return };
        let others: Vec<egui::Rect> = cards.iter().enumerate().filter(|(k, _)| *k != d.from).map(|(_, r)| *r).collect();
        let (Some(first), Some(last)) = (others.first(), others.last()) else { return };
        // Only over the list (or just past its ends) is a drop; let go anywhere else to cancel.
        let over = cards.iter().fold(egui::Rect::NOTHING, |a, r| a.union(*r)).expand2(egui::vec2(8.0, 24.0));
        if !over.contains(at) {
            return;
        }
        let y = at.y;
        let to = others.iter().filter(|r| r.center().y < y).count();
        let line = if to < others.len() { others[to].top() - 2.0 } else { last.bottom() + 2.0 };
        let accent = crate::theme::palette(ui).accent;
        ui.painter().hline(first.x_range(), line, egui::Stroke::new(2.0, accent));
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if !ui.input(|i| i.pointer.any_down()) {
            ui.data_mut(|m| m.remove::<Dragging>(drag_id()));
            if to != d.from && list.get(d.from).and_then(|e| e["id"].as_str()) == Some(d.id.as_str()) {
                let file = self.file.to_owned();
                self.apply(|p| events::move_to(p, &file, &d.id, to), None);
            }
        }
    }

    /// An event: its card (the grip to drag it, its summary to open it, its menu), its form when
    /// open, and the events inside it. Returns the card's rectangle.
    fn event(&mut self, ui: &mut Ui, ptr: &str, e: &Value, i: usize, n: usize) -> egui::Rect {
        let id = e["id"].as_str().unwrap_or("").to_owned();
        let ty = e["type"].as_str().unwrap_or("").to_owned();
        let disabled = e["disabled"] == true;
        let open = self.su.open.contains(&id);
        let mut text = RichText::new(events::summary(e, self.scope, self.p));
        if ty == "comment" {
            text = text.italics().weak();
        }
        if disabled {
            text = text.strikethrough().weak();
        }
        let pal = crate::theme::palette(ui);
        let stroke = egui::Stroke::new(1.0, if open { pal.accent } else { pal.border });
        let card = egui::Frame::new().fill(pal.raised).stroke(stroke).corner_radius(crate::theme::RADIUS).inner_margin(egui::Margin::symmetric(4, 1)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let grip = ui.add(egui::Label::new(crate::theme::icon(crate::icons::GRIP).color(pal.weak)).sense(egui::Sense::drag()));
                grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Drag to move"));
                let grip = crate::theme::hint(grip.on_hover_cursor(egui::CursorIcon::Grab), "Drag to move the event up or down");
                if grip.drag_started() {
                    let (list, _) = ptr.rsplit_once('/').unwrap_or((ptr, ""));
                    ui.data_mut(|d| d.insert_temp(drag_id(), Dragging { list: list.to_owned(), from: i, id: id.clone() }));
                }
                let r = ui.add(egui::Button::selectable(open, text).frame_when_inactive(false));
                let r = crate::theme::hint(r, if open { "Click to close it (or Escape)" } else { "Click to change it" });
                if self.su.reveal.as_ref() == Some(&id) {
                    r.scroll_to_me(Some(egui::Align::Center));
                    self.su.reveal = None;
                }
                if r.clicked() {
                    if open {
                        self.su.open.remove(&id);
                    } else {
                        self.su.open.insert(id.clone());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let m = ui.menu_button(crate::theme::icon(crate::icons::DOTS), |ui| self.event_menu(ui, ptr, e, &id, i, n, disabled));
                    m.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Event menu"));
                    crate::theme::hint(m.response, "Move, copy, disable or delete it");
                });
            });
        });
        let rect = card.response.rect;
        card.response.container_context_menu(|ui| self.event_menu(ui, ptr, e, &id, i, n, disabled));
        if open {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.form(ui, e, &id, &ty);
            });
        }
        for body in events::bodies(&ty) {
            let present = e.get(*body).is_some();
            if *body == "else" && !present {
                if ui.small_button("+ Else").on_hover_text("Events run when the condition is false").clicked() {
                    self.set(&id, "else", |e| e["else"] = json!([]));
                }
                continue;
            }
            let label = match *body {
                "then" => "Then",
                "else" => "Else",
                _ => "Do",
            };
            ui.label(RichText::new(label).weak());
            let inner = e[*body].as_array().cloned().unwrap_or_default();
            let r = ui.indent((&id, *body), |ui| self.list(ui, &format!("{ptr}/{body}"), &inner));
            let x = r.response.rect.left() - 6.0;
            ui.painter().vline(x, r.response.rect.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
        }
        if events::kind(&ty).is_none() && !ty.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, "The engine can't run this event yet; the build says when.");
        }
        rect
    }

    /// The event's menu (its card's menu button, or a right-click on it).
    #[allow(clippy::too_many_arguments)]
    fn event_menu(&mut self, ui: &mut Ui, ptr: &str, e: &Value, id: &str, i: usize, n: usize, disabled: bool) {
        let file = self.file.to_owned();
        if ui.add_enabled(i > 0, egui::Button::new("Move up")).clicked() {
            self.apply(|p| events::shift(p, &file, id, -1), None);
            ui.close();
        }
        if ui.add_enabled(i + 1 < n, egui::Button::new("Move down")).clicked() {
            self.apply(|p| events::shift(p, &file, id, 1), None);
            ui.close();
        }
        if ui.button("Duplicate").clicked() {
            self.apply(|p| events::duplicate(p, &file, id), None);
            ui.close();
        }
        if ui.button("Copy").clicked() {
            self.su.clipboard = Some(e.clone());
            ui.close();
        }
        if let Some(c) = self.su.clipboard.clone()
            && ui.button("Paste after").clicked()
        {
            let (list, _) = ptr.rsplit_once('/').unwrap();
            self.apply(|p| events::insert(p, &file, list, Some(i + 1), events::fresh(p, &c)), None);
            ui.close();
        }
        if ui.button(if disabled { "Enable" } else { "Disable" }).on_hover_text("A disabled event stays in the script but isn't run").clicked() {
            self.apply(
                |p| {
                    events::update(p, &file, id, |e| {
                        if disabled {
                            e.as_object_mut().unwrap().remove("disabled");
                        } else {
                            e["disabled"] = true.into();
                        }
                    })
                },
                None,
            );
            ui.close();
        }
        if crate::theme::danger(ui, "Delete").clicked() {
            self.apply(|p| events::remove(p, &file, id), None);
            ui.close();
        }
    }

    // ------------------------------------------------------------ fields

    fn expr(&mut self, ui: &mut Ui, e: &Value, id: &str, field: &str, label: &str, optional: bool) {
        let key = format!("{id}:{field}");
        let shown = e.get(field).map_or(String::new(), |v| expr::print(v, self.scope));
        let l = ui.label(label).id;
        let hint = if optional { "forever" } else { "a number or an expression" };
        let (r, changed) = buffered(ui, self.su, &key, &shown, |t| TextEdit::singleline(t).hint_text(hint).desired_width(f32::INFINITY));
        r.labelled_by(l);
        if let Some(t) = changed {
            if optional && t.trim().is_empty() {
                self.set(id, field, |e| {
                    e.as_object_mut().unwrap().remove(field);
                });
            } else if let Ok(v) = expr::parse(&t, self.scope) {
                self.set(id, field, |e| e[field] = v);
            }
        }
        if let Some(t) = self.su.edits.get(&key).cloned()
            && !(optional && t.trim().is_empty())
            && let Err(m) = expr::parse(&t, self.scope)
        {
            ui.colored_label(ui.visuals().error_fg_color, m);
        }
    }

    fn var(&mut self, ui: &mut Ui, e: &Value, id: &str, field: &str, label: &str, flag: bool) {
        let cur = e[field].as_str().unwrap_or("").to_owned();
        let shown = self.scope.var(&cur).map_or_else(|| if cur.is_empty() { "(choose)".to_owned() } else { format!("?{cur}") }, |v| v.name.clone());
        let options: Vec<(String, String)> = if flag { self.scope.flags().map(|v| (v.id.clone(), v.name.clone())).collect() } else { self.scope.numbers().map(|v| (v.id.clone(), v.name.clone())).collect() };
        let l = ui.label(label).id;
        let mut made = None;
        ComboBox::from_id_salt(field)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (vid, name) in &options {
                    if ui.selectable_label(*vid == cur, name).clicked() {
                        let v = vid.clone();
                        self.set(id, field, |e| e[field] = v.into());
                    }
                }
                ui.separator();
                if ui.selectable_label(false, if flag { "+ New flag" } else { "+ New variable" }).clicked() {
                    made = Some(());
                }
            })
            .response
            .labelled_by(l);
        if made.is_some() {
            let (q, v) = model::add_global(&self.h.present, flag);
            let q = events::update(&q, self.file, id, |e| e[field] = v.clone().into());
            self.h.apply(q, None);
            self.su.naming = Some(v);
            self.su.focus_name = true;
        }
        // A variable made here is named here: the field has the focus until you leave it.
        if let Some(v) = self.su.naming.clone().filter(|v| *v == cur) {
            let name = self.scope.var(&v).map_or(String::new(), |x| x.name.clone());
            let r = name_field(ui, self.h, self.su, &v, &name, "Its name", 160.0, |p, t| model::update_var(p, &v, |x| x["name"] = t.into()));
            if self.su.focus_name {
                // The name it was given is selected, so typing replaces it.
                r.request_focus();
                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), r.id) {
                    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()));
                    state.cursor.set_char_range(Some(all));
                    state.store(ui.ctx(), r.id);
                }
                self.su.focus_name = false;
            } else if !r.has_focus() {
                self.su.naming = None;
            }
        }
    }

    fn actor(&mut self, ui: &mut Ui, e: &Value, id: &str, field: &str, label: &str) {
        let cur = e[field].as_str().unwrap_or("").to_owned();
        let l = ui.label(label).id;
        let actors = self.scope.actors.clone();
        ComboBox::from_id_salt(field)
            .selected_text(self.scope.actor_label(&cur))
            .show_ui(ui, |ui| {
                for (_, r, name) in &actors {
                    if ui.selectable_label(*r == cur, name).clicked() {
                        let r = r.clone();
                        self.set(id, field, |e| e[field] = r.into());
                    }
                }
            })
            .response
            .labelled_by(l);
    }

    /// The object an event names; with `used`, the one picked in the inventory is offered too.
    fn object(&mut self, ui: &mut Ui, e: &Value, id: &str, used: bool) {
        let all = crate::objects::all(self.p);
        let mut opts: Vec<(String, String)> = vec![];
        if used {
            opts.push(("$used".into(), "the one picked in the inventory".into()));
        }
        opts.extend(all.iter().map(|(k, o)| (k.clone(), o["name"].as_str().unwrap_or(k).to_owned())));
        let o: Vec<(&str, &str)> = opts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        self.choose(ui, e, id, "object", "Object", &o);
        if all.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, "The game has no objects yet: New object (in a scene's tools, or the sidebar's Objects) makes one.");
        }
    }

    fn choose(&mut self, ui: &mut Ui, e: &Value, id: &str, field: &str, label: &str, options: &[(&str, &str)]) {
        let cur = e[field].as_str().unwrap_or("").to_owned();
        let l = ui.label(label).id;
        let shown = options.iter().find(|o| o.0 == cur).map_or(cur.clone(), |o| o.1.to_owned());
        ComboBox::from_id_salt(field)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (v, name) in options {
                    if ui.selectable_label(*v == cur, *name).clicked() {
                        let v = v.to_string();
                        self.set(id, field, |e| e[field] = v.into());
                    }
                }
            })
            .response
            .labelled_by(l);
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, ui: &mut Ui, e: &Value, id: &str, field: &str, label: &str, multiline: bool, f: impl FnOnce(&str) -> Value) {
        let key = format!("{id}:{field}");
        let shown = e[field].as_str().unwrap_or("").to_owned();
        self.text_as(ui, key, shown, field, id, label, multiline, f);
    }

    /// Text that can show variables: `{$talks}` as typed and shown, `{$v_1}` as stored.
    fn text_vars(&mut self, ui: &mut Ui, e: &Value, id: &str, field: &str, label: &str, multiline: bool) {
        let key = format!("{id}:{field}");
        let shown = expr::text_names(e[field].as_str().unwrap_or(""), self.scope);
        let scope = self.scope;
        self.text_as(ui, key, shown, field, id, label, multiline, |t| expr::text_ids(t, scope).into());
    }

    #[allow(clippy::too_many_arguments)]
    fn text_as(&mut self, ui: &mut Ui, key: String, shown: String, field: &str, id: &str, label: &str, multiline: bool, f: impl FnOnce(&str) -> Value) {
        let l = ui.label(label).id;
        let (r, changed) = buffered(ui, self.su, &key, &shown, |t| {
            if multiline { TextEdit::multiline(t).desired_rows(2) } else { TextEdit::singleline(t) }.desired_width(f32::INFINITY)
        });
        r.labelled_by(l);
        if let Some(t) = changed {
            let v = f(&t);
            self.set(id, field, |e| e[field] = v);
        }
    }

    /// The Menu event: its options (each with an optional condition), where it goes, how
    /// the cursor moves and looks, and where the pick goes.
    fn menu_form(&mut self, ui: &mut Ui, e: &Value, id: &str) {
        use gc_studio::engine::{PT_COLS, PT_ROWS};
        let max = gc_studio::script::MENU_MAX;
        let opts: Vec<Value> = e["options"].as_array().cloned().unwrap_or_default();
        let n = opts.len();
        let text_of = |o: &Value| o.as_str().or(o["text"].as_str()).unwrap_or("").to_owned();
        for (i, o) in opts.iter().enumerate() {
            let key = format!("{id}:mopt{i}");
            let shown = text_of(o);
            let l = ui.label(format!("Option {}", i + 1)).id;
            ui.horizontal(|ui| {
                let (r, changed) = buffered(ui, self.su, &key, &shown, |t| TextEdit::singleline(t).char_limit(PT_COLS - 2).desired_width(200.0));
                r.labelled_by(l);
                if let Some(t) = changed.filter(|t| !t.trim().is_empty()) {
                    self.set(id, &format!("mopt{i}"), |e| {
                        let o = &mut e["options"][i];
                        if o.is_string() {
                            *o = json!({ "text": t });
                        } else {
                            o["text"] = t.into();
                        }
                    });
                }
                if n > 2 && ui.small_button("Remove").on_hover_text(format!("Remove option {}", i + 1)).clicked() {
                    self.set(id, "options", |e| {
                        e["options"].as_array_mut().unwrap().remove(i);
                        for k in ["cancel", "start"] {
                            if e[k].as_i64().is_some_and(|c| c as usize >= n - 1) {
                                e.as_object_mut().unwrap().remove(k);
                            }
                        }
                    });
                }
            });
            // Its condition: shown only when it holds.
            let key = format!("{id}:mif{i}");
            let shown = if o["if"].is_null() { String::new() } else { expr::print(&o["if"], self.scope) };
            ui.horizontal(|ui| {
                let l = ui.label("    only if").id;
                let (r, changed) = buffered(ui, self.su, &key, &shown, |t| TextEdit::singleline(t).hint_text("always").desired_width(180.0));
                r.labelled_by(l);
                if let Some(t) = changed {
                    if t.trim().is_empty() {
                        self.set(id, &format!("mif{i}"), |e| {
                            if let Some(o) = e["options"][i].as_object_mut() {
                                o.remove("if");
                            }
                        });
                    } else if let Ok(v) = expr::parse(&t, self.scope) {
                        self.set(id, &format!("mif{i}"), |e| {
                            let o = &mut e["options"][i];
                            if o.is_string() {
                                *o = json!({ "text": o.as_str().unwrap_or("") });
                            }
                            o["if"] = v;
                        });
                    }
                }
            });
            if let Some(t) = self.su.edits.get(&key).cloned()
                && !t.trim().is_empty()
                && let Err(m) = expr::parse(&t, self.scope)
            {
                ui.colored_label(ui.visuals().error_fg_color, m);
            }
        }
        if n < max && ui.small_button("+ Option").on_hover_text(format!("Up to {max} options")).clicked() {
            self.set(id, "options", |e| e["options"].as_array_mut().unwrap().push(json!({ "text": format!("Option {}", n + 1) })));
        }
        ui.weak("\"only if\" hides an option unless it holds as the menu opens, like engine.saved for Continue; the others close up. Each keeps its number.");

        // Where.
        let column = e["column"].as_u64().map(|c| c as usize);
        let two = e["columns"].as_i64() == Some(2);
        let step = e["spacing"].as_i64().unwrap_or(1) as usize;
        ui.horizontal(|ui| {
            let mut row = e["row"].as_i64().unwrap_or(0);
            let l = ui.label("Row").id;
            if ui.add(DragValue::new(&mut row).range(0..=PT_ROWS as i64 - 1)).labelled_by(l).on_hover_text("The first option's row: 0 is the top of the screen, 12 the bottom").changed() {
                self.set(id, "row", |e| e["row"] = row.into());
            }
            let mut centred = column.is_none();
            if ui.checkbox(&mut centred, "Centred").changed() {
                self.set(id, "column", |e| {
                    if centred {
                        e.as_object_mut().unwrap().remove("column");
                    } else {
                        e["column"] = 0.into();
                    }
                });
            }
            if let Some(c) = column {
                let mut c = c as i64;
                let l = ui.label("Column").id;
                if ui.add(DragValue::new(&mut c).range(0..=PT_COLS as i64 - 1)).labelled_by(l).on_hover_text("The cursor's column; the option's text starts two to its right").changed() {
                    self.set(id, "column", |e| e["column"] = c.into());
                }
            }
        });
        ui.horizontal(|ui| {
            let mut t = two;
            if ui.checkbox(&mut t, "Two columns").on_hover_text("Two options a row, side by side: Left and Right move across").changed() {
                self.set(id, "columns", |e| {
                    if t {
                        e["columns"] = 2.into();
                    } else {
                        e.as_object_mut().unwrap().remove("columns");
                    }
                });
            }
            let mut apart = step == 2;
            if ui.checkbox(&mut apart, "Two rows apart").on_hover_text("A blank row between the options: then a tap can reach every one").changed() {
                self.set(id, "spacing", |e| {
                    if apart {
                        e["spacing"] = 2.into();
                    } else {
                        e.as_object_mut().unwrap().remove("spacing");
                    }
                });
            }
            let mut pause = e["pause"].as_bool().unwrap_or(false);
            if ui
                .checkbox(&mut pause, "Pauses the game")
                .on_hover_text("Everything else holds still while it's open: actors, their animations, waits and other scripts. Pause, like B, picks the B option")
                .changed()
            {
                self.set(id, "pause", |e| {
                    if pause {
                        e["pause"] = true.into();
                    } else {
                        e.as_object_mut().unwrap().remove("pause");
                    }
                });
            }
            let mut wrap = e["wrap"].as_bool().unwrap_or(false);
            if ui.checkbox(&mut wrap, "Wraps round").on_hover_text("Down from the last option goes to the first, and Up from the first to the last").changed() {
                self.set(id, "wrap", |e| {
                    if wrap {
                        e["wrap"] = true.into();
                    } else {
                        e.as_object_mut().unwrap().remove("wrap");
                    }
                });
            }
        });
        let texts: Vec<String> = opts.iter().map(text_of).collect();
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        if let Err(m) = gc_studio::script::menu_place(&refs, column, e["row"].as_u64().unwrap_or(0) as usize, two, step) {
            ui.colored_label(ui.visuals().error_fg_color, m);
        }
        if step == 1 && n > 2 {
            ui.weak("With the options a row apart, a tap can't reach some of them (touch rows are 16 pixels, printed rows 12): tick Two rows apart for a game played by touch.");
        }

        // The cursor, the start, B and the ink.
        let names: Vec<String> = (0..n).map(|i| format!("{} ({})", i, texts[i])).collect();
        let pick = |me: &mut Self, ui: &mut Ui, key: &'static str, label: &str, none: Option<&str>| {
            let cur = e[key].as_i64();
            let shown = match cur {
                None => none.unwrap_or(&names[0]).to_owned(),
                Some(c) => names.get(c as usize).cloned().unwrap_or_default(),
            };
            let l = ui.label(label).id;
            ComboBox::from_id_salt(key)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    if let Some(none) = none
                        && ui.selectable_label(cur.is_none(), none).clicked()
                    {
                        me.set(id, key, |e| {
                            e.as_object_mut().unwrap().remove(key);
                        });
                    }
                    for (c, name) in names.iter().enumerate() {
                        if ui.selectable_label(cur == Some(c as i64) || (none.is_none() && cur.is_none() && c == 0), name).clicked() {
                            me.set(id, key, |e| e[key] = c.into());
                        }
                    }
                })
                .response
                .labelled_by(l);
        };
        pick(self, ui, "start", "The cursor starts on", None);
        pick(self, ui, "cancel", "B button", Some("does nothing"));
        let mut shown = e.clone();
        if shown["ink"].is_null() {
            shown["ink"] = "dark".into();
        }
        self.choose(ui, &shown, id, "ink", "Ink", &[("dark", "Dark"), ("light", "Light (for a dark background)")]);
        let l = ui.label("Cursor").id;
        let cur = e["cursor"].as_str().map(str::to_owned);
        let actors = self.scope.actors.clone();
        let shown = match &cur {
            None => "> (a glyph)".to_owned(),
            Some(a) => actors.iter().find(|x| x.1 == *a).map_or_else(|| format!("?{a}"), |x| format!("actor {}", x.2)),
        };
        ComboBox::from_id_salt("cursor")
            .width(180.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(cur.is_none(), "> (a glyph)").clicked() {
                    self.set(id, "cursor", |e| {
                        e.as_object_mut().unwrap().remove("cursor");
                    });
                }
                for (_, aid, name) in &actors {
                    if ui.selectable_label(cur.as_deref() == Some(aid.as_str()), format!("actor {name}")).clicked() {
                        let a = aid.clone();
                        self.set(id, "cursor", |e| e["cursor"] = a.into());
                    }
                }
            })
            .response
            .labelled_by(l);
        if cur.is_some() {
            ui.weak("The actor moves beside the option the cursor is on, its hitbox centred on the cursor's cell, playing its animation.");
        }
        self.var(ui, e, id, "var", "The option picked goes in (0 for the first, 1 for the second, and so on)", false);
        ui.weak("The script waits until A or a tap picks an option, or B cancels. The pick is in engine.choice too: follow the menu with If engine.choice == 0, and so on. The menu's text goes once it's picked.");
    }

    /// A text box's text, checked against the box as the build checks it.
    fn check_text(ui: &mut Ui, text: &str, lines: usize, what: &str) {
        if let Err(m) = gc_studio::script::layout(text, lines) {
            ui.colored_label(ui.visuals().error_fg_color, format!("{what}: {m}"));
        }
    }

    fn form(&mut self, ui: &mut Ui, e: &Value, id: &str, ty: &str) {
        let dirs: Vec<(&str, &str)> = DIRS.iter().map(|d| (*d, *d)).collect();
        match ty {
            "comment" => self.text(ui, e, id, "text", "Comment", true, |t| t.into()),
            "control.if" | "control.while" | "control.wait_until" => {
                self.expr(ui, e, id, "condition", "Condition (0 is false, anything else true)", false);
                ui.weak("Like: has_key and visits > 2, player.x < 100, not met_old_man");
            }
            "control.loop" => self.expr(ui, e, id, "count", "Times (empty: forever)", true),
            "control.wait" => self.expr(ui, e, id, "ticks", "Ticks (60 is about a second)", false),
            "control.call" => {
                let scripts = model::custom_scripts(self.p);
                let opts: Vec<(String, String)> = scripts.iter().map(|s| (s.id().to_owned(), s.name().to_owned())).collect();
                if opts.is_empty() {
                    ui.weak("No scripts yet: make one under Scripts, on the left.");
                }
                let o: Vec<(&str, &str)> = opts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                self.choose(ui, e, id, "script", "Script", &o);
                if let Some(s) = scripts.iter().find(|s| e["script"] == s.id()) {
                    let params = s.value["params"].as_array().cloned().unwrap_or_default();
                    for (i, prm) in params.iter().enumerate() {
                        let key = format!("{id}:arg{i}");
                        let shown = e["args"].get(i).map_or("0".to_owned(), |v| expr::print(v, self.scope));
                        let l = ui.label(prm["name"].as_str().unwrap_or("?")).id;
                        let (r, changed) = buffered(ui, self.su, &key, &shown, |t| TextEdit::singleline(t).desired_width(f32::INFINITY));
                        r.labelled_by(l);
                        if let Some(t) = changed
                            && let Ok(v) = expr::parse(&t, self.scope)
                        {
                            let n = params.len();
                            self.set(id, &format!("arg{i}"), |e| {
                                if !e["args"].is_array() {
                                    e["args"] = json!([]);
                                }
                                let a = e["args"].as_array_mut().unwrap();
                                a.resize(n.max(a.len()), json!(0));
                                a[i] = v;
                            });
                        }
                        if let Some(t) = self.su.edits.get(&key).cloned()
                            && let Err(m) = expr::parse(&t, self.scope)
                        {
                            ui.colored_label(ui.visuals().error_fg_color, m);
                        }
                    }
                }
            }
            "control.stop" => {
                ui.weak("Ends this script here.");
            }
            "var.set" | "var.add" => {
                self.var(ui, e, id, "var", "Variable", false);
                self.expr(ui, e, id, "value", if ty == "var.set" { "Becomes" } else { "Add (negative to take away)" }, false);
            }
            "var.random" => {
                self.var(ui, e, id, "var", "Variable", false);
                self.expr(ui, e, id, "min", "From", false);
                self.expr(ui, e, id, "max", "To (inclusive)", false);
            }
            "flag.set" | "flag.toggle" => {
                self.var(ui, e, id, "flag", "Flag", true);
                if ty == "flag.set" {
                    let mut on = e["value"] == true;
                    if ui.checkbox(&mut on, "On").changed() {
                        self.set(id, "value", |e| e["value"] = on.into());
                    }
                }
            }
            "actor.move_to" | "actor.move_by" | "actor.set_position" => {
                self.actor(ui, e, id, "actor", "Actor");
                let (x, y) = if ty == "actor.move_by" { ("dx", "dy") } else { ("x", "y") };
                self.expr(ui, e, id, x, if ty == "actor.move_by" { "Right by (negative: left)" } else { "x" }, false);
                self.expr(ui, e, id, y, if ty == "actor.move_by" { "Down by (negative: up)" } else { "y" }, false);
                if ty != "actor.set_position" {
                    let mut wait = e["wait"] != false;
                    if ui.checkbox(&mut wait, "Wait until it arrives").changed() {
                        self.set(id, "wait", |e| {
                            if wait {
                                e.as_object_mut().unwrap().remove("wait");
                            } else {
                                e["wait"] = false.into();
                            }
                        });
                    }
                    let mut collide = e["collide"] == true;
                    if ui
                        .checkbox(&mut collide, "Stop at walls")
                        .on_hover_text("Stop where a solid cell, a solid actor or the player is in the way. Off, it walks through them.")
                        .changed()
                    {
                        self.set(id, "collide", |e| {
                            if collide {
                                e["collide"] = true.into();
                            } else {
                                e.as_object_mut().unwrap().remove("collide");
                            }
                        });
                    }
                }
            }
            "actor.face" => {
                self.actor(ui, e, id, "actor", "Actor");
                let towards = e.get("towards").is_some();
                ui.horizontal(|ui| {
                    if ui.radio(!towards, "a direction").clicked() && towards {
                        self.set(id, "facing", |e| {
                            e.as_object_mut().unwrap().remove("towards");
                            e["direction"] = "down".into();
                        });
                    }
                    if ui.radio(towards, "another actor").clicked() && !towards {
                        self.set(id, "facing", |e| {
                            e.as_object_mut().unwrap().remove("direction");
                            e["towards"] = "$player".into();
                        });
                    }
                });
                if towards {
                    self.actor(ui, e, id, "towards", "Towards");
                } else {
                    self.choose(ui, e, id, "direction", "Direction", &dirs);
                }
            }
            "actor.show" | "actor.hide" => self.actor(ui, e, id, "actor", "Actor"),
            "actor.set_animation" => {
                self.actor(ui, e, id, "actor", "Actor");
                let names = model::animation_names(self.p);
                let o: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
                self.choose(ui, e, id, "animation", "Animation", &o);
                let mut wait = e["wait"] == true;
                if ui.checkbox(&mut wait, "Wait until it ends").changed() {
                    self.set(id, "wait", |e| {
                        if wait {
                            e["wait"] = true.into();
                        } else {
                            e.as_object_mut().unwrap().remove("wait");
                        }
                    });
                }
                ui.weak("It plays from its first frame. Standing and walking leave it alone until it ends (a once animation) or Back to idle and walk.");
            }
            "actor.release_animation" => {
                self.actor(ui, e, id, "actor", "Actor");
                ui.weak("Ends an animation a script played: the actor stands and walks with idle and walk again.");
            }
            "actor.set_speed" => {
                self.actor(ui, e, id, "actor", "Actor");
                if let Some(s) = speed_form(ui, "Speed (pixels a tick)", e["speed"].as_f64().unwrap_or(1.0)) {
                    self.set(id, "speed", |e| e["speed"] = s.into());
                }
                ui.weak("How fast it moves by itself and walks for scripts; for the player, how fast it walks.");
            }
            "actor.remove" => {
                self.actor(ui, e, id, "actor", "Actor");
                if e["actor"] == "$player" {
                    ui.colored_label(ui.visuals().error_fg_color, "The player can't be removed: hide it instead.");
                }
                ui.weak("It disappears for the rest of the scene and its scripts stop.");
            }
            "actor.launch" => {
                self.actor(ui, e, id, "actor", "From");
                let sprites = model::sprites(self.p);
                let opts: Vec<(String, String)> = sprites
                    .iter()
                    .map(|s| {
                        let sid = s["id"].as_str().unwrap_or("").to_owned();
                        let name = s["name"].as_str().unwrap_or(&sid).to_owned();
                        (sid, name)
                    })
                    .collect();
                let o: Vec<(&str, &str)> = opts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                self.choose(ui, e, id, "sprite", "Sprite", &o);
                let l = ui.label("Direction").id;
                let cur = e["direction"].as_str().map(str::to_owned);
                ComboBox::from_id_salt("launch-dir")
                    .selected_text(cur.clone().unwrap_or_else(|| "the way it faces".into()))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(cur.is_none(), "the way it faces").clicked() {
                            self.set(id, "direction", |e| {
                                e.as_object_mut().unwrap().remove("direction");
                            });
                        }
                        for d in model::WAYS {
                            if ui.selectable_label(cur.as_deref() == Some(d), d.replace('_', "-")).clicked() {
                                self.set(id, "direction", |e| e["direction"] = d.into());
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
                if let Some(s) = speed_form(ui, "Speed (pixels a tick)", e["speed"].as_f64().unwrap_or(2.0)) {
                    self.set(id, "speed", |e| e["speed"] = s.into());
                }
                let groups: Vec<(&str, &str)> = GROUP_NAMES.to_vec();
                self.choose(ui, e, id, "group", "Its group (what it can hit: their Hit by lists it)", &groups);
                let mut limited = e["lifetime"].is_number();
                if ui.checkbox(&mut limited, "Disappears after a while").changed() {
                    self.set(id, "lifetime", |e| {
                        if limited {
                            e["lifetime"] = 60.into();
                        } else {
                            e.as_object_mut().unwrap().remove("lifetime");
                        }
                    });
                }
                if limited {
                    let mut t = e["lifetime"].as_i64().unwrap_or(60);
                    let l = ui.label("Ticks").id;
                    if ui.add(DragValue::new(&mut t).range(1..=255)).labelled_by(l).changed() {
                        self.set(id, "lifetime", |e| e["lifetime"] = t.into());
                    }
                }
                ui.weak("It flies straight from the actor's middle. It goes when it hits something that is hit by its group, a wall or the edge of the screen.");
            }
            "actor.set_palette" => {
                self.actor(ui, e, id, "actor", "Actor");
                if let Some(v) = palette_form(ui, "pal", &e["effect"]) {
                    self.set(id, "effect", |e| e["effect"] = v);
                }
            }
            "actor.wait_signal" => {
                self.actor(ui, e, id, "actor", "Actor");
                let names = model::signal_names(self.p);
                if names.is_empty() {
                    ui.weak("No animation frame sends a signal yet: add one to a frame, in Sprites.");
                }
                let o: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
                self.choose(ui, e, id, "signal", "Signal", &o);
                ui.weak("Waits until the actor's animation shows a frame that sends this signal.");
            }
            "text.show" => {
                let key = format!("{id}:pages");
                let shown = expr::text_names(&e["pages"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).collect::<Vec<_>>().join("\n\n"), self.scope);
                let l = ui.label("Text (a blank line starts a new box)").id;
                let (r, changed) = buffered(ui, self.su, &key, &shown, |t| TextEdit::multiline(t).desired_rows(3).desired_width(f32::INFINITY));
                r.labelled_by(l);
                if let Some(t) = changed {
                    let pages = model::pages(&expr::text_ids(&t, self.scope));
                    if !pages.is_empty() {
                        self.set(id, "pages", |e| e["pages"] = json!(pages));
                    }
                }
                let text = self.su.edits.get(&key).cloned().unwrap_or(shown);
                for (i, page) in model::pages(&text).iter().enumerate() {
                    Self::check_text(ui, page, gc_studio::engine::TEXT_LINES, &format!("Box {}", i + 1));
                }
                ui.weak("{$name} shows a variable's value, as in \"You have {$coins} coins\", and {$engine.level} an engine value.");
                let l = ui.label("Where").id;
                let top = e["position"] == "top";
                ComboBox::from_id_salt("position")
                    .selected_text(if top { "at the top of the screen" } else { "at the bottom of the screen" })
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(!top, "at the bottom of the screen").clicked() {
                            self.set(id, "position", |e| {
                                e.as_object_mut().unwrap().remove("position");
                            });
                        }
                        if ui.selectable_label(top, "at the top of the screen").clicked() {
                            self.set(id, "position", |e| e["position"] = "top".into());
                        }
                    })
                    .response
                    .labelled_by(l);
            }
            "text.print" => {
                use gc_studio::engine::{PT_COLS, PT_ROWS};
                self.text_vars(ui, e, id, "text", "Text (one line; {$name} shows a variable's value, {$engine.level} the level)", false);
                let column = e["column"].as_u64().map(|c| c as usize);
                if let Err(m) = gc_studio::script::check_print(e["text"].as_str().unwrap_or(""), column) {
                    ui.colored_label(ui.visuals().error_fg_color, m);
                }
                ui.horizontal(|ui| {
                    let mut row = e["row"].as_i64().unwrap_or(0);
                    let l = ui.label("Row").id;
                    if ui.add(DragValue::new(&mut row).range(0..=PT_ROWS as i64 - 1)).labelled_by(l).on_hover_text("0 is the top of the screen, 12 the bottom; a row is 12 pixels").changed() {
                        self.set(id, "row", |e| e["row"] = row.into());
                    }
                    let mut centred = column.is_none();
                    if ui.checkbox(&mut centred, "Centred").changed() {
                        self.set(id, "column", |e| {
                            if centred {
                                e.as_object_mut().unwrap().remove("column");
                            } else {
                                e["column"] = 0.into();
                            }
                        });
                    }
                    if let Some(c) = column {
                        let mut c = c as i64;
                        let l = ui.label("Column").id;
                        if ui.add(DragValue::new(&mut c).range(0..=PT_COLS as i64 - 1)).labelled_by(l).on_hover_text("0 is the left edge, 32 the right; a column is 6 pixels").changed() {
                            self.set(id, "column", |e| e["column"] = c.into());
                        }
                    }
                });
                let mut shown = e.clone();
                if shown["ink"].is_null() {
                    shown["ink"] = "dark".into();
                }
                self.choose(ui, &shown, id, "ink", "Ink", &[("dark", "Dark"), ("light", "Light (for a dark background)")]);
                ui.weak("The text stays, over the background and the actors, until Clear text or the next scene. The scene shows it where it will be.");
                ui.weak("To blink it, like PRESS START: Repeat (forever) Print text, Wait 30, Clear text, Wait 30.");
            }
            "text.clear" => {
                use gc_studio::engine::PT_ROWS;
                let last = PT_ROWS as i64 - 1;
                ui.horizontal(|ui| {
                    let (from, to) = (e["from"].as_i64().unwrap_or(0), e["to"].as_i64().unwrap_or(last));
                    for (k, label, v, lo, hi) in [("from", "From row", from, 0, to), ("to", "to row", to, from, last)] {
                        let mut v = v;
                        let l = ui.label(label).id;
                        if ui.add(DragValue::new(&mut v).range(lo..=hi)).labelled_by(l).changed() {
                            self.set(id, k, |e| e[k] = v.into());
                        }
                    }
                });
                ui.weak("Removes the printed text on these rows (0 to 12 is all of it). A new scene clears it all by itself.");
            }
            "menu" => self.menu_form(ui, e, id),
            "text.choice" => {
                self.text_vars(ui, e, id, "prompt", "Question", true);
                let n = e["options"].as_array().map_or(2, Vec::len).clamp(2, 4);
                // Two answers have a line each; three or four share two lines, two to a line.
                let lines = if n > 2 { 2 } else { n };
                let width = if n > 2 { gc_studio::engine::GRID_COL - 3 } else { gc_studio::engine::TEXT_COLS - 2 };
                Self::check_text(ui, e["prompt"].as_str().unwrap_or(""), gc_studio::engine::TEXT_LINES - lines, "Question");
                for i in 0..n {
                    let key = format!("{id}:opt{i}");
                    let shown = e["options"][i].as_str().unwrap_or("").to_owned();
                    let l = ui.label(format!("Answer {}", i + 1)).id;
                    ui.horizontal(|ui| {
                        let (r, changed) = buffered(ui, self.su, &key, &shown, |t| {
                            TextEdit::singleline(t).char_limit(gc_studio::engine::TEXT_COLS - 2).desired_width(220.0)
                        });
                        r.labelled_by(l);
                        if let Some(t) = changed.filter(|t| !t.trim().is_empty()) {
                            self.set(id, &format!("opt{i}"), |e| e["options"][i] = t.into());
                        }
                        if n > 2 && ui.small_button("Remove").on_hover_text(format!("Remove answer {}", i + 1)).clicked() {
                            self.set(id, "options", |e| {
                                e["options"].as_array_mut().unwrap().remove(i);
                                if e["cancel"].as_i64().is_some_and(|c| c as usize >= n - 1) {
                                    e.as_object_mut().unwrap().remove("cancel");
                                }
                            });
                        }
                    });
                    let len = self.su.edits.get(&key).map_or(shown.chars().count(), |t| t.chars().count());
                    if len > width {
                        ui.colored_label(ui.visuals().error_fg_color, format!("Answer {}: {len} characters; {width} fit with {n} answers", i + 1));
                    }
                }
                if n < 4 && ui.small_button("+ Answer").on_hover_text("Up to 4 answers: three or four show two to a line").clicked() {
                    self.set(id, "options", |e| e["options"].as_array_mut().unwrap().push(format!("Answer {}", n + 1).into()));
                }
                self.var(ui, e, id, "var", "The answer goes in (0 for the first, 1 for the second, and so on)", false);
                let l = ui.label("B button").id;
                let cancel = e["cancel"].as_i64();
                let shown = match cancel {
                    None => "does nothing".to_owned(),
                    Some(c) => format!("picks answer {}", c + 1),
                };
                ComboBox::from_id_salt("cancel")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(cancel.is_none(), "does nothing").clicked() {
                            self.set(id, "cancel", |e| {
                                e.as_object_mut().unwrap().remove("cancel");
                            });
                        }
                        for c in 0..n as i64 {
                            if ui.selectable_label(cancel == Some(c), format!("picks answer {}", c + 1)).clicked() {
                                self.set(id, "cancel", |e| e["cancel"] = c.into());
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
            }
            "text.number" => {
                self.text_vars(ui, e, id, "prompt", "Question", true);
                Self::check_text(ui, e["prompt"].as_str().unwrap_or(""), gc_studio::engine::TEXT_LINES - 1, "Question");
                ui.horizontal(|ui| {
                    let (lo, hi) = (e["min"].as_i64().unwrap_or(0), e["max"].as_i64().unwrap_or(0));
                    for (k, name, v) in [("min", "From", lo), ("max", "To", hi)] {
                        let l = ui.label(name).id;
                        let mut v = v;
                        if ui.add(DragValue::new(&mut v).range(-32768..=32767)).labelled_by(l).changed() {
                            self.set(id, k, |e| {
                                e[k] = v.into();
                                // Keep From at most To, moving the other end.
                                let (a, b) = (e["min"].as_i64().unwrap_or(0), e["max"].as_i64().unwrap_or(0));
                                if a > b {
                                    e[if k == "min" { "max" } else { "min" }] = v.into();
                                }
                            });
                        }
                    }
                });
                self.var(ui, e, id, "var", "The number goes in (it starts at the variable's value)", false);
                ui.weak("Up and Down change it by 1, Left and Right by 10; A picks it.");
            }
            "scene.change" => {
                let all = model::scenes(self.p);
                let opts: Vec<(String, String)> = all.iter().map(|s| (s.id().to_owned(), s.name().to_owned())).collect();
                let o: Vec<(&str, &str)> = opts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                self.choose(ui, e, id, "scene", "Scene", &o);
                ui.horizontal(|ui| {
                    ui.label("arriving at");
                    for (k, max) in [("x", 199), ("y", 159)] {
                        let mut v = e[k].as_i64().unwrap_or(0);
                        let l = ui.label(k).id;
                        if ui.add(DragValue::new(&mut v).range(0..=max)).labelled_by(l).changed() {
                            self.set(id, k, |e| e[k] = v.into());
                        }
                    }
                });
                let mut facing: Vec<(&str, &str)> = vec![("", "as before")];
                facing.extend(dirs.iter().copied());
                let cur = e["direction"].as_str().unwrap_or("").to_owned();
                let l = ui.label("Facing").id;
                ComboBox::from_id_salt("facing")
                    .selected_text(if cur.is_empty() { "as before" } else { &cur })
                    .show_ui(ui, |ui| {
                        for (v, name) in &facing {
                            if ui.selectable_label(*v == cur, *name).clicked() {
                                let v = v.to_string();
                                self.set(id, "direction", |e| {
                                    if v.is_empty() {
                                        e.as_object_mut().unwrap().remove("direction");
                                    } else {
                                        e["direction"] = v.into();
                                    }
                                });
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
                // No transition given is a cut.
                let mut shown = e.clone();
                if shown["transition"].is_null() {
                    shown["transition"] = "none".into();
                }
                self.choose(ui, &shown, id, "transition", "Transition", &[("none", "Cut"), ("fade", "Fade through black"), ("flash", "Flash white")]);
            }
            "level.next" | "level.go" => {
                if ty == "level.go" {
                    self.expr(ui, e, id, "level", "Level (1 is the first)", false);
                }
                let mut shown = e.clone();
                if shown["transition"].is_null() {
                    shown["transition"] = "none".into();
                }
                self.choose(ui, &shown, id, "transition", "Transition", &[("none", "Cut"), ("fade", "Fade through black"), ("flash", "Flash white")]);
                ui.weak(if ty == "level.next" {
                    "To the level after the one playing (the first, if none is). After the last level, to the scene after the levels (Game settings, Levels: the start unless you pick another), and engine.level is 0 again."
                } else {
                    "Level 0, or a number past the last level, goes to the scene after the levels (Game settings, Levels: the start unless you pick another)."
                });
            }
            "scene.shake" => {
                ui.horizontal(|ui| {
                    for (k, label, min, max, def) in [("ticks", "Ticks (60 is about a second)", 1, 255, 30), ("strength", "Pixels", 1, 4, 2)] {
                        let mut v = e[k].as_i64().unwrap_or(def);
                        let l = ui.label(label).id;
                        if ui.add(DragValue::new(&mut v).range(min..=max)).labelled_by(l).changed() {
                            self.set(id, k, |e| e[k] = v.into());
                        }
                    }
                });
                ui.weak("The script waits until the shake is over.");
            }
            "input.attach" | "input.detach" => {
                let o: Vec<(&str, &str)> = BUTTONS.iter().map(|b| (*b, *b)).collect();
                self.choose(ui, e, id, "button", "Button", &o);
                ui.weak(if ty == "input.attach" {
                    "Until this scene ends or Forget a button: each press runs the events under Do, owned by what this script belongs to. Not while the text box is open, and not again while they still run."
                } else {
                    "The button no longer runs the events it was given."
                });
            }
            "input.wait" => {
                ui.label("Wait until one of these is pressed:");
                let cur: Vec<String> = e["buttons"].as_array().into_iter().flatten().filter_map(|b| b.as_str().map(str::to_owned)).collect();
                let touch = e["touch"] == true;
                let release = e["release"] == true;
                ui.horizontal_wrapped(|ui| {
                    for b in BUTTONS {
                        let mut on = cur.iter().any(|c| c == b);
                        if ui.checkbox(&mut on, b).changed() {
                            let next: Vec<&str> = BUTTONS.iter().copied().filter(|x| if *x == b { on } else { cur.iter().any(|c| c == x) }).collect();
                            if !next.is_empty() || touch || release {
                                self.set(id, "buttons", |e| e["buttons"] = json!(next));
                            }
                        }
                    }
                });
                let mut tap = touch;
                if ui.checkbox(&mut tap, "a tap on the screen counts too").changed() && (tap || release || !cur.is_empty()) {
                    self.set(id, "touch", |e| {
                        if tap {
                            e["touch"] = true.into();
                        } else if let Some(o) = e.as_object_mut() {
                            o.remove("touch");
                        }
                    });
                }
                let mut up = release;
                if ui.checkbox(&mut up, "letting go of the stylus counts too").changed() && (up || touch || !cur.is_empty()) {
                    self.set(id, "release", |e| {
                        if up {
                            e["release"] = true.into();
                        } else if let Some(o) = e.as_object_mut() {
                            o.remove("release");
                        }
                    });
                }
            }
            "sound.music" | "sound.effect" => {
                let (key, all, label) = if ty == "sound.music" {
                    ("music", model::music(self.p), "Music")
                } else {
                    ("sound", model::sound_effects(self.p), "Sound effect")
                };
                let opts: Vec<(String, String)> = all
                    .iter()
                    .map(|m| (m["id"].as_str().unwrap_or("").to_owned(), m["name"].as_str().unwrap_or("?").to_owned()))
                    .collect();
                let o: Vec<(&str, &str)> = opts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                self.choose(ui, e, id, key, label, &o);
                ui.weak(if ty == "sound.music" {
                    "Plays from the start, round and round, until other music or Stop the music."
                } else {
                    "Plays once on its channel, over the music, which goes on underneath."
                });
            }
            "sound.stop_music" => {
                ui.weak("Silence: the music stops. Sound effects still play.");
            }
            "save.save" | "save.load" | "save.if_saved" | "save.erase" => {
                ui.weak(match ty {
                    "save.save" => "Keeps the saved variables in the console's battery memory, in place of the last save.",
                    "save.load" => "Puts the saved variables back as they were saved. Nothing changes if there is no save.",
                    "save.if_saved" => "Then runs if the game has a save, else Else.",
                    _ => "The save is gone: \"If there's a save\" is false until the game saves again.",
                });
                let saved = model::project_json(self.p)["variables"].as_object().is_some_and(|o| o.values().any(|v| v["saved"] == true));
                if !saved {
                    ui.colored_label(ui.visuals().warn_fg_color, "No variable is saved yet: tick \"saved\" on the ones to keep, in Variables.");
                }
            }
            "password.show" | "password.enter" => {
                ui.weak(if ty == "password.show" {
                    "Shows the password for the variables ticked \"password\" (in Variables), for the player to write down. A closes it."
                } else {
                    "The player types a password on a keyboard in the text box: the D-pad picks a letter, A types it, B rubs one out. \
                     Once it's all typed, A checks it. Then runs if it's right (its variables are loaded); Else if it's wrong, or if B \
                     is pressed with nothing typed."
                });
                if model::password_vars(self.p).is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "No variable is in the password yet: tick \"password\" on the ones it keeps, in Variables.");
                }
            }
            "object.carry" | "object.remove" => {
                self.object(ui, e, id, false);
                ui.weak(if ty == "object.carry" {
                    "The player carries it from now on, wherever it was (even past the inventory's size)."
                } else {
                    "It goes out of the world: no scene has it and the player doesn't carry it, until it's moved or the objects are put back."
                });
            }
            "object.drop" | "object.use" => {
                self.object(ui, e, id, true);
                ui.weak(if ty == "object.drop" {
                    "It goes where the player stands, in the scene playing. With no room for it there it stays where it was, and the inventory's \"no room\" line shows (Game settings)."
                } else {
                    "The first entry of its Use table (in its inspector) that fits runs: the player facing the actor within reach, standing in the trigger, or anywhere. When none does, the inventory's \"nothing happens\" line shows."
                });
            }
            "object.move" => {
                self.object(ui, e, id, false);
                let all = model::scenes(self.p);
                let opts: Vec<(String, String)> = all.iter().map(|s| (s.id().to_owned(), s.name().to_owned())).collect();
                let o: Vec<(&str, &str)> = opts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                self.choose(ui, e, id, "scene", "To the scene", &o);
                ui.horizontal(|ui| {
                    ui.label("at");
                    for k in ["x", "y"] {
                        let mut v = e[k].as_i64().unwrap_or(0);
                        let l = ui.label(k).id;
                        if ui.add(DragValue::new(&mut v).range(0..=4095)).labelled_by(l).changed() {
                            self.set(id, k, |e| e[k] = v.into());
                        }
                    }
                });
                ui.weak("Where its sprite's origin goes. In the scene playing it appears, or goes, at once.");
            }
            "object.reset" => {
                ui.weak("Every object goes back where it started, and the player carries none: for a new game.");
            }
            "inventory.open" => {
                let mut cancel = e["cancel"] != false;
                if ui.checkbox(&mut cancel, "B closes it, picking nothing").changed() {
                    self.set(id, "cancel", |e| {
                        if cancel {
                            e.as_object_mut().unwrap().remove("cancel");
                        } else {
                            e["cancel"] = false.into();
                        }
                    });
                }
                ui.weak("A menu of what the player carries, where Game settings' Inventory puts it. The one picked is \"the one picked in the inventory\" for Use and Put down, and in expressions (bone.used).");
            }
            "inventory.tap" => {
                ui.weak("For a scene's \"when tapped elsewhere\" script: a tap on the player opens the inventory, or puts down the object in hand. A tap on a character within reach talks to it (an object: picks it up), or uses the object in hand on it. A tap anywhere else uses the object in hand there.");
                if crate::objects::all(self.p).is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "The game has no objects yet: it needs some to carry.");
                }
            }
            "collectable.if_all" | "collectable.reset" => {
                let kinds = crate::collectables::kinds(self.p);
                let cur = e["kind"].as_str().map(str::to_owned);
                let every = ty == "collectable.reset";
                let shown = match &cur {
                    Some(k) => crate::collectables::kind_name(self.p, k),
                    None if every => "every kind".into(),
                    None => "(choose)".into(),
                };
                let l = ui.label("Kind").id;
                ComboBox::from_id_salt("kind")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        if every && ui.selectable_label(cur.is_none(), "every kind").clicked() {
                            self.set(id, "kind", |e| {
                                e.as_object_mut().unwrap().remove("kind");
                            });
                        }
                        for (k, v) in &kinds {
                            if ui.selectable_label(cur.as_deref() == Some(k.as_str()), v["name"].as_str().unwrap_or(k)).clicked() {
                                let k = k.clone();
                                self.set(id, "kind", |e| e["kind"] = k.into());
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
                if every {
                    ui.weak("Each one is back where it was placed, and none are counted collected: for a new game. In the scene playing they come back when it next starts.");
                } else {
                    self.choose(ui, e, id, "in", "In", &[("scene", "this scene"), ("world", "the whole game")]);
                    ui.weak("Then runs when every one placed (in the scene playing, or in the whole game) has been collected; else Else.");
                }
                if kinds.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "The game has no collectables yet: add one with New collectable on a scene's canvas.");
                }
            }
            "raw.bytecode" => {
                self.text(ui, e, id, "hex", "Bytes, in hex", false, |t| t.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().into());
                ui.weak("For engine work: inserted as is (engine/vm.s has the opcodes).");
            }
            _ => {
                ui.weak("This event has no form yet. Its JSON:");
                ui.monospace(serde_json::to_string_pretty(e).unwrap_or_default());
            }
        }
        let _ = self.at;
    }
}
