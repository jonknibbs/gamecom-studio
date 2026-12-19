//! The scene editor: the scene drawn as the cart will draw it, with tools to place actors,
//! paint walls (the collision grid) and draw triggers, and an inspector for the selection.

use egui::{Align2, Color32, ComboBox, DragValue, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};
use serde_json::Value;

use crate::history::History;
use crate::images::{Images, color_image, frame_rect, standing_frame};
use crate::events::{ACTOR_SLOTS, SCENE_SLOTS, STOMPED_SLOT, TOUCH_SLOTS, TRIGGER_SLOTS};
use crate::expr::Place;
use crate::model::{self, DIRS, Door, Owner, Speech};
use crate::project::Project;
use crate::script_ui::{self, ScriptUi};
use crate::variables;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Walls,
    Trigger,
    Touch,
    /// Pictures on the background (`props.rs`).
    Props,
    PlayHere,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sel {
    Actor(String),
    Trigger(String),
    /// A touch region.
    Touch(String),
    /// One of the scene's own animated areas.
    Area(String),
    Start,
    /// Where a door (a trigger in scene `from`) brings the player into this scene.
    Arrival { from: String, trigger: String },
    /// Where level n (0 for the first) begins, in this scene.
    Level(usize),
    /// A prop, by its id.
    Prop(String),
    /// An object (project.json `objects`) that starts in this scene.
    Object(String),
    /// A collectable placed in this scene.
    Collectable(String),
}

enum Drag {
    Move { sel: Sel, dx: i64, dy: i64 },
    Resize(String),
    /// Painting this cell (model::WALL, ONE_WAY, LADDER or OPEN to rub out).
    Walls(u8),
    Trigger(i64, i64),
    /// A touch region being drawn, from this cell.
    Touch(i64, i64),
}

pub struct SceneUi {
    pub scene: String,
    tool: Tool,
    pub sel: Option<Sel>,
    /// None: the largest whole zoom that fits the space.
    zoom: Option<f32>,
    /// Ctrl and the wheel, or a pinch, added up until it makes a step of zoom.
    pinch: f32,
    show_walls: bool,
    /// The cell the Walls tool paints: a wall, or in platformers a one-way cell or a ladder.
    brush: u8,
    drag: Option<Drag>,
    strokes: u32,
    preview: Option<(i64, i64, i64, i64)>,
    problem: Option<String>,
    /// Where the canvas was last drawn, on screen, and its zoom.
    pub canvas: Option<(egui::Rect, f32)>,
    /// Set by a click with Play here: where the player starts, for the app to play.
    pub play_from: Option<(i64, i64)>,
    /// Play here's starting values: variable id to the value it starts at (the game's, and
    /// the scene's), kept from scene to scene.
    pub start_with: std::collections::BTreeMap<String, i32>,
    /// Set by the actor's Save to My library: its id, for the app to save.
    pub save_actor: Option<String>,
    /// The Props tool: the picture it places, and snapping.
    pub props: crate::props_ui::PropsUi,
    /// Set when the object selected moved to another scene: open it there.
    pub follow: Option<(String, String)>,
}

impl SceneUi {
    pub fn new(scene: &str) -> Self {
        SceneUi {
            scene: scene.to_owned(),
            tool: Tool::Select,
            sel: None,
            zoom: None,
            pinch: 1.0,
            show_walls: true,
            brush: model::WALL,
            drag: None,
            strokes: 0,
            preview: None,
            problem: None,
            canvas: None,
            play_from: None,
            start_with: Default::default(),
            save_actor: None,
            props: Default::default(),
            follow: None,
        }
    }

    /// The tool chosen.
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// The canvas's zoom: a whole number, or None to fit the space.
    pub fn zoom(&self) -> Option<f32> {
        self.zoom
    }

    /// Zoom in (1) or out (-1) a step from the zoom shown, or (0) back to fitting the space.
    pub fn zoom_step(&mut self, by: i32) {
        if by == 0 {
            self.zoom = None;
            return;
        }
        let now = self.zoom.or(self.canvas.map(|c| c.1)).unwrap_or(2.0);
        self.zoom = Some((now + by as f32).clamp(1.0, 6.0));
    }

    /// Whether something that Delete removes is selected.
    pub fn can_remove(&self) -> bool {
        matches!(self.sel, Some(Sel::Actor(_) | Sel::Trigger(_) | Sel::Touch(_) | Sel::Area(_) | Sel::Prop(_) | Sel::Object(_) | Sel::Collectable(_)))
    }
}

/// A box in scene pixels: x, y, w, h.
type Box4 = (i64, i64, i64, i64);

fn inside(b: Box4, x: i64, y: i64) -> bool {
    x >= b.0 && x < b.0 + b.2 && y >= b.1 && y < b.1 + b.3
}

/// Where a sprite's standing frame is drawn for an actor at x, y, and a texture of it.
#[allow(clippy::too_many_arguments)]
fn place(
    ui: &Ui,
    p: &Project,
    images: &mut Images,
    sprites: &[Value],
    sprite: &str,
    x: i64,
    y: i64,
    dir: &str,
    anim: Option<&str>,
) -> (Box4, Option<egui::TextureHandle>) {
    let fallback = ((x - 4, y - 8, 8, 8), None);
    let Some(s) = sprites.iter().find(|s| s["id"] == sprite) else { return fallback };
    let Some(path) = s["source"].as_str() else { return fallback };
    let pic = images.picture(p, path, s);
    let Ok(pic) = pic.as_ref() else { return fallback };
    let Some((frame, mirror)) = standing_frame(s, dir, anim) else { return fallback };
    let r = frame_rect(frame, pic);
    let (ox, oy) = (frame["origin"]["x"].as_i64().unwrap_or(0), frame["origin"]["y"].as_i64().unwrap_or(0));
    let key = format!("frame:{path}:{r:?}:{mirror}:{}", s["import"]);
    let version = std::sync::Arc::as_ptr(&p.files[path]) as usize;
    let tex = images.texture(ui.ctx(), &key, version, || color_image(&pic.pens, r, mirror, true));
    let (w, h) = (r.2 as i64, r.3 as i64);
    // Mirrored frames are reflected about the origin, as the compiler does.
    (((if mirror { x + ox - w } else { x - ox }), y - oy, w, h), Some(tex))
}

/// Play here's starting values: each chosen variable with its value (a tick for a flag) and ×,
/// and + Starting value to choose another of the game's or this scene's.
fn starting_values(ui: &mut Ui, pj: &Value, scene: &Value, st: &mut SceneUi) {
    let mut vars: Vec<(String, String, bool)> = vec![];
    for (owner, list) in [("", &pj["variables"]), ("scene: ", &scene["variables"])] {
        for (id, v) in list.as_object().into_iter().flatten() {
            vars.push((id.clone(), format!("{owner}{}", v["name"].as_str().unwrap_or(id)), v["kind"] == "flag"));
        }
    }
    vars.sort_by_key(|v| v.1.to_lowercase());
    ui.horizontal_wrapped(|ui| {
        ui.label("Start with:").on_hover_text("Values the game starts with when you click: the game's start and its variables in the project don't change.");
        let mut drop = None;
        let chosen: Vec<_> = vars.iter().filter(|v| st.start_with.contains_key(&v.0)).collect();
        for (id, name, flag) in chosen {
            let v = st.start_with.get_mut(id).unwrap();
            let l = ui.label(name).id;
            if *flag {
                let mut on = *v != 0;
                if ui.checkbox(&mut on, "").labelled_by(l).changed() {
                    *v = on as i32;
                }
            } else {
                ui.add(egui::DragValue::new(v).range(-32768..=32767)).labelled_by(l);
            }
            if ui.small_button("×").on_hover_text(format!("Start {name} as usual")).clicked() {
                drop = Some(id.clone());
            }
        }
        if let Some(id) = drop {
            st.start_with.remove(&id);
        }
        let left: Vec<_> = vars.iter().filter(|v| !st.start_with.contains_key(&v.0)).collect();
        if left.is_empty() {
            if vars.is_empty() {
                ui.weak("(the game has no variables)");
            }
            return;
        }
        ui.menu_button("+ Starting value", |ui| {
            for (id, name, _) in left {
                if ui.button(name).clicked() {
                    st.start_with.insert(id.clone(), 0);
                    ui.close();
                }
            }
        });
    });
}

pub fn show(ui: &mut Ui, h: &mut History, images: &mut Images, st: &mut SceneUi, su: &mut ScriptUi) -> Option<String> {
    let p = h.present.clone();
    let Some(sf) = model::scene_by_id(&p, &st.scene) else {
        ui.label("This scene is missing.");
        return None;
    };
    let scene = sf.scene;
    let path = sf.path;
    let sid = st.scene.clone();
    let pj = model::project_json(&p);
    let sprites = model::sprites(&p);
    let player = pj["player"]["sprite"].as_str().unwrap_or("").to_owned();
    let is_start = pj["start"]["scene"] == sid.as_str();
    let mut closed = None;

    // The inspector takes about 40% of the room, between 260 and 420 points wide.
    let wide = (ui.available_width() * 0.4).clamp(260.0, 420.0);
    let panel = egui::Panel::right("inspector").resizable(true).default_size(crate::panel_sizes::size(ui, "inspector", wide));
    let shown = panel.min_size(260.0).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            closed = inspector(ui, h, images, &p, &path, &scene, &sprites, st, su);
        });
    });
    crate::panel_sizes::note(ui, "inspector", wide, &shown.response, false);

    let mut closing = None;
    egui::CentralPanel::default().show(ui, |ui| {
        // The tools, by their keys too (while nothing's being typed).
        if crate::theme::keys_free(ui.ctx()) {
            for (t, _, _, key) in TOOLS {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                    choose_tool(st, t);
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (t, name, glyph, key) in TOOLS {
                if crate::theme::icon_toggle(ui, st.tool == t, glyph, name, &format!("{name} ({}): {}", key.name(), help(t))).clicked() {
                    choose_tool(st, t);
                }
            }
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            let actor = crate::theme::icon_toggle(ui, false, crate::icons::PERSON, "New actor", "New actor: a character or thing in the scene; pick its sprite and what it does beside");
            if actor.clicked() {
                let sprite = sprites.iter().filter(|s| !crate::areas::is_area(s)).map(|s| s["id"].as_str().unwrap_or("")).find(|s| *s != player).or(Some(player.as_str()));
                match sprite.filter(|s| !s.is_empty()) {
                    Some(sprite) => {
                        let (x, y) = model::free_spot(&p, &sid);
                        let (np, id) = model::add_actor(&p, &sid, sprite, x, y);
                        h.apply(np, None);
                        st.sel = Some(Sel::Actor(id));
                        st.tool = Tool::Select;
                    }
                    None => st.problem = Some("Add a sprite first.".into()),
                }
            }
            let object = crate::theme::icon_toggle(
                ui,
                false,
                crate::icons::OBJECT,
                "New object",
                "New object: a thing the player can pick up, carry and use, that stays where it's left in every scene; pick its sprite and its uses beside",
            );
            if object.clicked() {
                let (x, y) = model::free_spot(&p, &sid);
                let (np, id) = crate::objects::add(&p, &sid, x, y);
                h.apply(np, None);
                st.sel = Some(Sel::Object(id));
                st.tool = Tool::Select;
            }
            let collectable = crate::theme::icon_toggle(
                ui,
                false,
                crate::icons::COIN,
                "New collectable",
                "New collectable: a coin, a gem, a heart to collect, counted, that stays taken; pick its kind beside",
            );
            if collectable.clicked() {
                let (x, y) = model::free_spot(&p, &sid);
                // The kind last placed here, else the game's first, else a new Coin.
                let last = crate::collectables::placed(&scene).last().and_then(|c| c.1["kind"].as_str().map(str::to_owned));
                let (q, kind) = match last.or(crate::collectables::kinds(&p).first().map(|k| k.0.clone())) {
                    Some(k) => (p.clone(), k),
                    None => crate::collectables::add_kind(&p, "Coin"),
                };
                let (np, id) = crate::collectables::place(&q, &sid, &kind, x, y);
                h.apply(np, None);
                st.sel = Some(Sel::Collectable(id));
                st.tool = Tool::Select;
            }
            let area = crate::theme::icon_toggle(ui, false, crate::icons::FILM_STRIP, "New area", "New area: a sprite's animation playing in a spot (water, torches), not solid; pick the sprite and animation beside");
            if area.clicked() {
                // A sprite other than the player's, with its first animation.
                let pick = sprites.iter().find(|s| s["id"] != player.as_str()).or(sprites.first());
                let anim = pick.and_then(|s| s["animations"].as_object()).and_then(|o| o.keys().next().cloned());
                match (pick.and_then(|s| s["id"].as_str()), anim) {
                    (Some(sprite), Some(anim)) => {
                        let (x, y) = model::free_spot(&p, &sid);
                        let (np, id) = crate::areas::place(&p, &sid, sprite, &anim, x, y);
                        h.apply(np, None);
                        st.sel = Some(Sel::Area(id));
                        st.tool = Tool::Select;
                    }
                    _ => st.problem = Some("Add a sprite first.".into()),
                }
            }
            let platformer = scene["type"] == "platformer";
            if !platformer {
                st.brush = model::WALL;
            } else if st.tool == Tool::Walls {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                for (b, name, tip, glyph) in BRUSHES {
                    if crate::theme::icon_toggle(ui, st.brush == b, glyph, name, &format!("{name}: {tip}")).clicked() {
                        st.brush = b;
                    }
                }
            }
            // The view, at the right (on a row of its own when there's no room): the walls shown
            // or not, and the zoom.
            if ui.available_size_before_wrap().x < VIEW_BAR {
                ui.end_row();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::icon_button(ui, crate::icons::FIT, "Fit to the window (Ctrl+0)").clicked() {
                    st.zoom_step(0);
                }
                if crate::theme::icon_button(ui, crate::icons::ZOOM_IN, "Zoom in (Ctrl+=, or Ctrl and the wheel)").clicked() {
                    st.zoom_step(1);
                }
                let shown = st.zoom.or(st.canvas.map(|c| c.1)).map_or("Fit".to_owned(), |z| format!("{z}x"));
                let r = ui.add_sized(vec2(30.0, ui.spacing().interact_size.y), egui::Label::new(egui::RichText::new(shown.clone()).color(crate::theme::palette(ui).weak)));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Zoom {shown}")));
                if crate::theme::icon_button(ui, crate::icons::ZOOM_OUT, "Zoom out (Ctrl+-)").clicked() {
                    st.zoom_step(-1);
                }
                ui.add_space(6.0);
                let r = ui.add(egui::Button::selectable(st.show_walls, crate::theme::icon(crate::icons::EYE).size(crate::theme::size::ICON)).frame_when_inactive(false));
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, st.show_walls, "Show walls"));
                if crate::theme::hint(r, "Show walls").on_hover_text("Show walls").clicked() {
                    st.show_walls = !st.show_walls;
                }
            });
        });
        if st.tool == Tool::PlayHere {
            starting_values(ui, &pj, &scene, st);
        }
        if st.show_walls {
            wall_legend(ui, &scene, st.tool == Tool::Walls);
        }
        // Fit leaves a little room round the canvas.
        let room = ui.available_size() - vec2(16.0, 16.0);
        let (sw, sh) = model::scene_size(&p, &scene);
        let fit = (room.x / sw as f32).min(room.y / sh as f32).floor().clamp(1.0, 6.0);
        let z = st.zoom.unwrap_or(fit);
        let tip = if st.tool == Tool::Walls && scene["type"] == "platformer" { PLATFORM_WALLS_HELP } else { help(st.tool) };
        let top = ui.cursor().min;
        egui::ScrollArea::both().show(ui, |ui| canvas(ui, h, &p, &scene, &sprites, &pj, is_start, images, st, z, tip));
        // A problem shows over the canvas's top, so the canvas never moves under the pointer.
        if let Some(m) = st.problem.clone() {
            let width = room.x.max(120.0);
            egui::Area::new(egui::Id::unique("scene-problem")).order(egui::Order::Foreground).fixed_pos(top + vec2(4.0, 4.0)).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(width);
                    crate::theme::message(ui, crate::theme::Tone::Error, m);
                });
            });
        }
        let _ = &mut closing;
    });
    closed.or(closing)
}

/// The width of the toolbar's view buttons (walls, zoom out, the zoom, zoom in, fit).
const VIEW_BAR: f32 = 190.0;

/// The scene's tools: name, icon and key (`keys::VIEW_KEYS` lists them).
pub const TOOLS: [(Tool, &str, &str, egui::Key); 6] = [
    (Tool::Select, "Select", crate::icons::CURSOR, egui::Key::V),
    (Tool::Walls, "Walls", crate::icons::WALL, egui::Key::W),
    (Tool::Trigger, "Door / trigger", crate::icons::DOOR, egui::Key::D),
    (Tool::Touch, "Touch", crate::icons::HAND_TAP, egui::Key::T),
    (Tool::Props, "Props", crate::icons::IMAGE, egui::Key::R),
    (Tool::PlayHere, "Play here", crate::icons::MAP_PIN, egui::Key::P),
];

/// The Walls tool's cells in a platformer scene.
const BRUSHES: [(u8, &str, &str, &str); 3] = [
    (model::WALL, "Wall", "Solid: nothing passes through", crate::icons::WALL),
    (model::ONE_WAY, "One-way", "A platform the player jumps up through and stands on", crate::icons::ARROW_UP),
    (model::LADDER, "Ladder", "Climbed with Up and Down; the player can stand on its top", crate::icons::LADDER),
];

/// The walls' colours on the canvas.
const WALL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(220, 40, 40, 90);
const ONE_WAY_EDGE: Color32 = Color32::from_rgb(240, 160, 30);
const ONE_WAY_FILL: Color32 = Color32::from_rgba_unmultiplied_const(240, 160, 30, 40);
const LADDER_LINE: Color32 = Color32::from_rgb(60, 200, 90);

/// The kinds of wall cell the scene has (or, painting walls, can have): `BRUSHES`' order.
fn wall_kinds(scene: &Value, painting: bool) -> Vec<u8> {
    let platformer = scene["type"] == "platformer";
    let rows: String = scene["collision"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    BRUSHES
        .iter()
        .map(|b| b.0)
        .filter(|&b| (painting && (platformer || b == model::WALL)) || rows.as_bytes().contains(&b))
        .collect()
}

/// What the colours over the scene mean: a swatch and a word for each kind of wall it has.
fn wall_legend(ui: &mut Ui, scene: &Value, painting: bool) {
    let kinds = wall_kinds(scene, painting);
    if kinds.is_empty() {
        return;
    }
    let weak = crate::theme::palette(ui).weak;
    ui.horizontal(|ui| {
        for b in kinds {
            let (_, name, tip, _) = BRUSHES.iter().find(|x| x.0 == b).unwrap();
            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            let p = ui.painter();
            match b {
                model::WALL => {
                    p.rect_filled(rect, 0.0, WALL_FILL);
                }
                model::ONE_WAY => {
                    p.rect_filled(rect, 0.0, ONE_WAY_FILL);
                    p.rect_filled(egui::Rect::from_min_size(rect.min, vec2(12.0, 3.0)), 0.0, ONE_WAY_EDGE);
                }
                _ => {
                    let s = Stroke::new(1.5, LADDER_LINE);
                    for x in [rect.left() + 2.0, rect.right() - 2.0] {
                        p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], s);
                    }
                    for y in [rect.top() + 3.0, rect.bottom() - 3.0] {
                        p.line_segment([egui::pos2(rect.left() + 2.0, y), egui::pos2(rect.right() - 2.0, y)], s);
                    }
                }
            }
            ui.label(egui::RichText::new(format!("{name} cells")).size(crate::theme::size::SMALL).color(weak)).on_hover_text(*tip);
            ui.add_space(8.0);
        }
    });
}

/// Movement types (scene.schema.json, actor movement), as the inspector names them.
const MOVES: [(&str, &str); 7] = [
    ("static", "Stays put (scripts move it)"),
    ("wander", "Wanders about"),
    ("follow", "Follows the player"),
    ("patrol", "Patrols: walks, turns back at walls"),
    ("fly", "Flies straight on, round the screen"),
    ("zigzag", "Zigzags on, round the screen"),
    ("platform", "Moving platform: back and forth, carrying the player"),
];

const PLATFORM_WALLS_HELP: &str = "Pick Wall, One-way or Ladder above, then click or drag to paint cells; on a cell of that kind, it rubs them out. A jumps, B talks.";

/// Choose a tool. Props drops a selection that isn't a prop, so its pictures show beside.
fn choose_tool(st: &mut SceneUi, t: Tool) {
    if t == Tool::Props && !matches!(st.sel, Some(Sel::Prop(_))) {
        st.sel = None;
    }
    st.tool = t;
}

fn help(t: Tool) -> &'static str {
    // A short first sentence: the status bar keeps whole sentences that fit.
    match t {
        Tool::Select => "Click to select, drag to move. Delete removes the selection. Drag a trigger's corner to resize it.",
        Tool::Walls => "Click or drag to paint walls. The player can't walk through them (red); on a wall, it rubs them out.",
        Tool::Trigger => "Drag a rectangle for a door or a trigger. Something happens when the player steps in; for a door, pick where it leads beside.",
        Tool::Touch => "Drag over the touch grid's cells for a touch region. Tapping it with the stylus runs its script.",
        Tool::Props => "Pick a picture beside, then click to place it. Drag a prop to move it (Alt: off the 8-pixel grid); Delete removes it.",
        Tool::PlayHere => "Click where the player should stand to play from here. The game's start doesn't change.",
    }
}

/// Remove the selection (Delete, `keys::Cmd::Delete`).
pub fn remove_selected(h: &mut History, st: &mut SceneUi) {
    let p = h.present.clone();
    match st.sel.take() {
        Some(Sel::Actor(id)) => h.apply(model::remove(&p, &st.scene, "actors", &id), None),
        Some(Sel::Trigger(id)) => h.apply(model::remove(&p, &st.scene, "triggers", &id), None),
        Some(Sel::Touch(id)) => h.apply(model::remove(&p, &st.scene, "touchRegions", &id), None),
        Some(Sel::Area(id)) => h.apply(model::remove(&p, &st.scene, "animatedAreas", &id), None),
        Some(Sel::Prop(id)) => h.apply(crate::props::remove(&p, &st.scene, &id), None),
        Some(Sel::Object(id)) => h.apply(crate::objects::remove(&p, &id), None),
        Some(Sel::Collectable(id)) => h.apply(crate::collectables::remove(&p, &st.scene, &id), None),
        other => st.sel = other,
    }
}

#[allow(clippy::too_many_arguments)]
fn canvas(
    ui: &mut Ui,
    h: &mut History,
    p: &Project,
    scene: &Value,
    sprites: &[Value],
    pj: &Value,
    is_start: bool,
    images: &mut Images,
    st: &mut SceneUi,
    z: f32,
    tip: &str,
) {
    // A fixed id, so the canvas keeps its click and drag state from frame to frame.
    let (sw, sh) = model::scene_size(p, scene);
    let (cols, rows) = (sw / 8, sh / 8);
    let (area, _) = ui.allocate_exact_size(vec2(sw as f32 * z, sh as f32 * z), Sense::hover());
    let resp = ui.interact(area, egui::Id::unique(("scene-canvas", &st.scene)), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The scene"));
    let painter = ui.painter_at(area);
    // Labels may stand out past the canvas's edge (the scroll area still clips them).
    let labels = ui.painter().clone();
    let o = resp.rect.min;
    st.canvas = Some((resp.rect, z));
    crate::theme::hint(resp.clone(), tip);
    // Space and drag pans; Ctrl and the wheel zooms.
    let panning = ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input();
    if panning && resp.hovered() {
        ui.ctx().set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        if resp.dragged() {
            ui.scroll_with_delta(resp.drag_delta());
        }
    }
    // A wheel's notch is a step; a touchpad's pinch, many small changes, adds up to one.
    if resp.hovered() {
        st.pinch *= ui.input(|i| i.zoom_delta());
        if st.pinch >= 1.2 {
            st.zoom_step(1);
            st.pinch = 1.0;
        } else if st.pinch <= 1.0 / 1.2 {
            st.zoom_step(-1);
            st.pinch = 1.0;
        }
    }
    let to_screen = |x: i64, y: i64| o + vec2(x as f32 * z, y as f32 * z);
    let rect = |b: Box4| Rect::from_min_size(to_screen(b.0, b.1), vec2(b.2 as f32 * z, b.3 as f32 * z));
    let white = Stroke::new(1.0, Color32::WHITE);

    // The background.
    // With its still props drawn in, as the build bakes it (`props.rs`).
    let bg = model::backgrounds(p).into_iter().find(|b| b["id"] == scene["background"]);
    let has_props = !crate::props::list(scene).is_empty();
    let bg_tex = bg.as_ref().and_then(|b| {
        let path = b["source"].as_str()?;
        if has_props {
            let version = crate::props::baked_version(p, scene);
            let key = format!("baked:{}", st.scene);
            let baked = images.texture(ui.ctx(), &key, version, || match crate::props::baked(p, scene).or_else(|| crate::images::convert_pens(p, b).ok()) {
                Some(px) => color_image(&px, (0, 0, px.w, px.h), false, false),
                None => egui::ColorImage::new([1, 1], vec![Color32::DARK_GRAY]),
            });
            return Some(baked);
        }
        let pic = images.picture(p, path, b);
        let pic = pic.as_ref().as_ref().ok()?;
        let version = std::sync::Arc::as_ptr(p.files.get(path)?) as usize;
        Some(images.texture(ui.ctx(), &format!("bg:{path}"), version, || color_image(&pic.pens, (0, 0, pic.pens.w, pic.pens.h), false, false)))
    });
    match bg_tex {
        Some(t) => {
            painter.image(t.id(), resp.rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            painter.rect_filled(resp.rect, 0.0, Color32::DARK_GRAY);
            painter.text(resp.rect.center(), Align2::CENTER_CENTER, format!("no background \"{}\"", scene["background"]), FontId::proportional(14.0), Color32::WHITE);
        }
    }
    let tick = (ui.input(|i| i.time) * 60.0) as u64;
    // Props: the still ones are in the picture above; the animated ones play. All of them can
    // be selected, under everything else.
    let mut area_hits: Vec<(Sel, Box4)> = vec![];
    for pr in crate::props::list(scene) {
        let Some(id) = pr["id"].as_str() else { continue };
        let Some(s) = sprites.iter().find(|s| s["id"] == pr["sprite"]) else { continue };
        let Some((b, frame)) = crate::props::bounds(p, &pr, tick) else { continue };
        if crate::props::animated(s, &pr) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
            if let Some(path) = s["source"].as_str()
                && let Ok(pic) = images.picture(p, path, s).as_ref()
                && let Some(data) = p.files.get(path)
            {
                let r = frame_rect(&frame, pic);
                let key = format!("frame:{path}:{r:?}:false:{}", s["import"]);
                let tex = images.texture(ui.ctx(), &key, std::sync::Arc::as_ptr(data) as usize, || color_image(&pic.pens, r, false, true));
                painter.image(tex.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        let sel = Sel::Prop(id.to_owned());
        if st.sel.as_ref() == Some(&sel) {
            painter.rect_stroke(rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2)), 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
        }
        area_hits.push((sel, b));
    }
    // Animated areas (the background's, then the scene's own), playing as in the game.
    let playing = crate::areas::of_scene(p, scene);
    if !playing.is_empty() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    // The scene's own areas can be selected and moved; the background's are edited there.
    for a in &playing {
        let Some(s) = sprites.iter().find(|s| s["id"] == a.sprite.as_str()) else { continue };
        let Some((_, f)) = crate::areas::frame_of(s, &a.animation, tick) else { continue };
        let Some(path) = s["source"].as_str() else { continue };
        let pic = images.picture(p, path, s);
        let Ok(pic) = pic.as_ref() else { continue };
        let Some(data) = p.files.get(path) else { continue };
        let r = frame_rect(&f, pic);
        let (ox, oy) = (f["origin"]["x"].as_i64().unwrap_or(0), f["origin"]["y"].as_i64().unwrap_or(0));
        let key = format!("frame:{path}:{r:?}:false:{}", s["import"]);
        let tex = images.texture(ui.ctx(), &key, std::sync::Arc::as_ptr(data) as usize, || color_image(&pic.pens, r, false, true));
        let b = (a.x - ox, a.y - oy, r.2 as i64, r.3 as i64);
        painter.image(tex.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        if a.scene.is_some() {
            let sel = Sel::Area(a.id.clone());
            if st.sel.as_ref() == Some(&sel) {
                painter.rect_stroke(rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2)), 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
            }
            area_hits.push((sel, b));
        }
    }
    if st.show_walls {
        let ladder = Stroke::new(z.max(1.0), LADDER_LINE);
        for cy in 0..rows {
            for cx in 0..cols {
                let (x, y) = (cx as i64 * 8, cy as i64 * 8);
                match model::cell(scene, cx, cy) {
                    model::WALL => {
                        painter.rect_filled(rect((x, y, 8, 8)), 0.0, WALL_FILL);
                    }
                    model::ONE_WAY => {
                        painter.rect_filled(rect((x, y, 8, 2)), 0.0, ONE_WAY_EDGE);
                        painter.rect_filled(rect((x, y, 8, 8)), 0.0, ONE_WAY_FILL);
                    }
                    model::LADDER => {
                        for rx in [x + 1, x + 6] {
                            painter.line_segment([to_screen(rx, y), to_screen(rx, y + 8)], ladder);
                        }
                        for ry in [y + 2, y + 6] {
                            painter.line_segment([to_screen(x + 1, ry), to_screen(x + 7, ry)], ladder);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Props' walls: walls too, crossed so they read as the prop's.
        let cross = Stroke::new(1.0, Color32::from_rgb(220, 40, 40));
        for (cx, cy) in crate::props::walls(p, scene) {
            let (x, y) = (cx as i64 * 8, cy as i64 * 8);
            painter.rect_filled(rect((x, y, 8, 8)), 0.0, WALL_FILL);
            painter.line_segment([to_screen(x, y), to_screen(x + 8, y + 8)], cross);
            painter.line_segment([to_screen(x + 8, y), to_screen(x, y + 8)], cross);
        }
    }

    // Triggers, actors and the start, remembered for hit testing (topmost last).
    let triggers: Vec<(String, Value)> = scene["triggers"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    let actors: Vec<(String, Value)> = scene["actors"].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    // Areas lie under everything else.
    let mut hits: Vec<(Sel, Box4)> = area_hits;
    for (id, t) in &triggers {
        let g = |k: &str| t["rect"][k].as_i64().unwrap_or(0);
        let b = (g("x"), g("y"), g("w"), g("h"));
        let colour = match model::door_of(t) {
            Door::To { .. } => Color32::from_rgba_unmultiplied(40, 110, 230, 90),
            _ => Color32::from_rgba_unmultiplied(200, 130, 20, 90),
        };
        painter.rect_filled(rect(b), 0.0, colour);
        let selected = st.sel == Some(Sel::Trigger(id.clone()));
        painter.rect_stroke(rect(b), 0.0, if selected { white } else { Stroke::new(1.0, Color32::from_rgb(40, 110, 230)) }, StrokeKind::Inside);
        if selected {
            painter.rect_filled(rect((b.0 + b.2 - 3, b.1 + b.3 - 3, 3, 3)), 0.0, Color32::WHITE);
        }
        // A door says where it leads, inside the scene: over it (under it, along the top
        // wall), from its left edge, or (in the right half) back from its right edge.
        if let Door::To { scene: to, .. } = model::door_of(t) {
            let name = model::scene_by_id(p, &to).map_or(to.clone(), |s| s.name().to_owned());
            let text = format!("\u{2192} {name}");
            let (sw, _) = model::scene_size(p, scene);
            let above = b.1 >= 12;
            let y = if above { b.1 } else { b.1 + b.3 };
            let at = if b.0 + b.2 / 2 > sw as i64 / 2 { to_screen(b.0 + b.2, y) - vec2(tag_width(&labels, &text), 0.0) } else { to_screen(b.0, y) };
            tag(&labels, at, above, &text, Color32::WHITE);
        }
        hits.push((Sel::Trigger(id.clone()), b));
    }
    // Touch regions, and the touch grid while they're being worked on.
    let purple = Color32::from_rgb(170, 90, 220);
    let touching = st.tool == Tool::Touch || matches!(st.sel, Some(Sel::Touch(_))) || scene["type"] == "pointclick";
    if touching {
        let faint = Stroke::new(1.0, Color32::from_rgba_unmultiplied(170, 90, 220, 110));
        for c in 1..model::TOUCH_COLS {
            let x = model::touch_x(c);
            painter.line_segment([to_screen(x, 0), to_screen(x, 160)], faint);
        }
        for r in 1..model::TOUCH_ROWS {
            painter.line_segment([to_screen(0, r * 16), to_screen(200, r * 16)], faint);
        }
    }
    for (id, t) in scene["touchRegions"].as_object().into_iter().flatten() {
        let b = model::touch_rect(t);
        painter.rect_filled(rect(b), 0.0, Color32::from_rgba_unmultiplied(170, 90, 220, 70));
        let selected = st.sel == Some(Sel::Touch(id.clone()));
        painter.rect_stroke(rect(b), 0.0, if selected { white } else { Stroke::new(1.0, purple) }, StrokeKind::Inside);
        tag(&labels, to_screen(b.0, b.1) + vec2(1.0, 1.0), false, t["name"].as_str().unwrap_or(id), Color32::WHITE);
        hits.push((Sel::Touch(id.clone()), b));
    }
    let mut draw = |sel: Sel, b: Box4, tex: Option<egui::TextureHandle>| {
        match tex {
            Some(t) => painter.image(t.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
            None => painter.rect_filled(rect(b), 0.0, Color32::from_rgb(200, 50, 50)),
        };
        if st.sel.as_ref() == Some(&sel) {
            painter.rect_stroke(rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2)), 0.0, white, StrokeKind::Inside);
        }
        hits.push((sel, b));
    };
    for (id, a) in &actors {
        let (b, tex) = place(ui, p, images, sprites, a["sprite"].as_str().unwrap_or(""), a["x"].as_i64().unwrap_or(0), a["y"].as_i64().unwrap_or(0), a["direction"].as_str().unwrap_or("down"), a["animation"].as_str());
        draw(Sel::Actor(id.clone()), b, tex);
    }
    // Objects that start here, named over them: they stay where the player leaves them.
    let objects = crate::objects::in_scene(p, &st.scene);
    for (id, o) in &objects {
        let (b, tex) = place(ui, p, images, sprites, o["sprite"].as_str().unwrap_or(""), o["x"].as_i64().unwrap_or(0), o["y"].as_i64().unwrap_or(0), "down", None);
        draw(Sel::Object(id.clone()), b, tex);
        tag(&labels, to_screen(b.0, b.1) - vec2(0.0, 1.0), true, o["name"].as_str().unwrap_or(id), Color32::from_rgb(255, 214, 110));
    }
    // Collectables, each with its kind's sprite.
    let placed = crate::collectables::placed(scene);
    for (id, c) in &placed {
        let sprite = crate::collectables::kind(p, c["kind"].as_str().unwrap_or("")).and_then(|k| k["sprite"].as_str().map(str::to_owned)).unwrap_or_default();
        let (b, tex) = place(ui, p, images, sprites, &sprite, c["x"].as_i64().unwrap_or(0), c["y"].as_i64().unwrap_or(0), "down", None);
        draw(Sel::Collectable(id.clone()), b, tex);
    }
    if is_start && scene["type"] != "pointclick" {
        let (b, tex) = place(ui, p, images, sprites, pj["player"]["sprite"].as_str().unwrap_or(""), pj["start"]["x"].as_i64().unwrap_or(0), pj["start"]["y"].as_i64().unwrap_or(0), pj["start"]["direction"].as_str().unwrap_or("down"), None);
        draw(Sel::Start, b, tex);
        tag(&labels, to_screen(b.0, b.1) - vec2(0.0, 1.0), true, "start", Color32::WHITE);
    }
    // Where levels begin here: the player, labelled with the level.
    let level_marks: Vec<(usize, i64, i64)> = if scene["type"] == "pointclick" {
        vec![]
    } else {
        let all = model::levels(p);
        model::level_numbers(p, &st.scene).into_iter().map(|n| (n - 1, all[n - 1]["x"].as_i64().unwrap_or(0), all[n - 1]["y"].as_i64().unwrap_or(0))).collect()
    };
    for &(i, x, y) in &level_marks {
        let dir = model::levels(p)[i]["direction"].as_str().unwrap_or("down").to_owned();
        let (b, tex) = place(ui, p, images, sprites, pj["player"]["sprite"].as_str().unwrap_or(""), x, y, &dir, None);
        draw(Sel::Level(i), b, tex);
        tag(&labels, to_screen(b.0, b.1) - vec2(0.0, 1.0), true, &format!("level {}", i + 1), Color32::WHITE);
    }
    // Where doors bring the player in: a faint player, labelled with the scene it comes from.
    let arrivals = if scene["type"] == "pointclick" { vec![] } else { model::arrivals(p, &st.scene) };
    for a in &arrivals {
        let (b, tex) = place(ui, p, images, sprites, pj["player"]["sprite"].as_str().unwrap_or(""), a.x, a.y, "down", None);
        if let Some(t) = tex {
            painter.image(t.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(110));
        }
        let sel = Sel::Arrival { from: a.from.clone(), trigger: a.trigger.clone() };
        let r = rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2));
        if st.sel.as_ref() == Some(&sel) {
            painter.rect_stroke(r, 0.0, white, StrokeKind::Inside);
        } else {
            // A ghost: dashed and faint, so it never looks selected beside what is.
            let r = r.shrink(0.5);
            let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(egui::Shape::dashed_line(&ring, Stroke::new(1.0, Color32::from_white_alpha(140)), 3.0, 3.0));
        }
        tag(&labels, to_screen(b.0, b.1) - vec2(0.0, 1.0), true, &format!("from {}", a.from_name), Color32::from_white_alpha(200));
        hits.insert(0, (sel, b)); // under the actors and the start when they overlap
    }
    // Hovering a marker says what it is, unless something drawn over it is under the pointer.
    if st.drag.is_none()
        && let Some(pos) = resp.hover_pos()
    {
        let (x, y) = (((pos.x - o.x) / z).floor() as i64, ((pos.y - o.y) / z).floor() as i64);
        if let Some((Sel::Arrival { from, trigger }, _)) = hits.iter().rev().find(|(_, b)| inside(*b, x, y))
            && let Some(a) = arrivals.iter().find(|a| &a.from == from && &a.trigger == trigger)
        {
            let tip = format!("Where the player arrives through {}'s door. Drag to move it; click to see the door.", a.from_name);
            resp.clone().on_hover_text_at_pointer(tip);
        } else if let Some((Sel::Level(i), _)) = hits.iter().rev().find(|(_, b)| inside(*b, x, y)) {
            resp.clone().on_hover_text_at_pointer(format!("Where level {} begins. Drag to move it; the level list is in Game settings.", i + 1));
        }
    }
    if let Some(b) = st.preview {
        painter.rect_stroke(rect(b), 0.0, white, StrokeKind::Inside);
    }
    // Printed text and menus, over everything, where the console prints them (screen cells,
    // so from the scene's top left corner in a scene that scrolls). A menu shows every option
    // (one hidden by its condition closes up in the game) and the cursor at its start.
    let mut lines: Vec<(String, Option<usize>, i64, bool)> = vec![];
    let mut cursors: Vec<(String, i64, i64)> = vec![];
    for e in printed(scene) {
        let light = e["ink"] == "light";
        if e["type"] == "text.print" {
            lines.push((e["text"].as_str().unwrap_or("").to_owned(), e["column"].as_u64().map(|c| c as usize), e["row"].as_i64().unwrap_or(0), light));
            continue;
        }
        let Some((m, texts)) = menu_layout(e) else { continue };
        let start = e["start"].as_u64().unwrap_or(0) as usize;
        let actor = e["cursor"].as_str().filter(|a| scene["actors"].get(*a).is_some());
        for (k, t) in texts.iter().enumerate() {
            let (c, r) = m.slot(k);
            let mark = if k == start && actor.is_none() { ">" } else { " " };
            lines.push((format!("{mark} {t}"), Some(c), r as i64, light));
        }
        if let Some(a) = actor {
            let (c, r) = m.slot(start.min(texts.len() - 1));
            cursors.push((a.to_owned(), (c * gc_studio::engine::PT_COL_W) as i64, (r * gc_studio::engine::PT_ROW_H) as i64));
        }
    }
    for (text, column, row, light) in lines {
        let Ok((col, pens)) = gc_studio::engine::printed(&text, column) else { continue };
        let ink = if light { crate::images::shade(0) } else { crate::images::shade(3) };
        let key = format!("printed:{text:?}:{light}");
        let tex = images.texture(ui.ctx(), &key, crate::images::hash_pens(&pens), || {
            let px = pens.px.iter().map(|&v| if v == 0 { Color32::TRANSPARENT } else { ink }).collect();
            egui::ColorImage::new([pens.w, pens.h], px)
        });
        let (x, y) = ((col * gc_studio::engine::PT_COL_W) as i64, row * gc_studio::engine::PT_ROW_H as i64);
        painter.image(tex.id(), rect((x, y, pens.w as i64, pens.h as i64)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    // A cursor actor: its hitbox's middle on the cursor's cell (5 across, 4 down), as the
    // compiler places it; drawn faint, as where it goes while the menu waits.
    for (a, x, y) in cursors {
        let sprite = scene["actors"][&a]["sprite"].as_str().unwrap_or("");
        let Some(s) = sprites.iter().find(|s| s["id"] == sprite) else { continue };
        let hb = &s["hitbox"];
        let (hx, hy, hw, hh) = (hb["x"].as_i64().unwrap_or(0), hb["y"].as_i64().unwrap_or(0), hb["w"].as_i64().unwrap_or(0), hb["h"].as_i64().unwrap_or(0));
        let (ox, oy) = (x + 5 - hw / 2 - hx, y + 4 - hh / 2 - hy);
        let (b, tex) = place(ui, p, images, sprites, sprite, ox, oy, "down", scene["actors"][&a]["animation"].as_str());
        if let Some(t) = tex {
            painter.image(t.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(170));
        }
    }

    // What the pointer would do: a crosshair to draw, a hand over what can be dragged (and a
    // faint outline round it).
    if !panning && let Some(pos) = resp.hover_pos() {
        let (x, y) = (((pos.x - o.x) / z).floor() as i64, ((pos.y - o.y) / z).floor() as i64);
        let on_prop = st.tool == Tool::Props && hits.iter().rev().find(|(_, b)| inside(*b, x, y)).is_some_and(|(s, _)| matches!(s, Sel::Prop(_)));
        if st.tool != Tool::Select && !on_prop {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if st.drag.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if let Some((sel, b)) = hits.iter().rev().find(|(_, b)| inside(*b, x, y)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            if st.sel.as_ref() != Some(sel) {
                painter.rect_stroke(rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2)), 0.0, Stroke::new(1.0, Color32::from_white_alpha(120)), StrokeKind::Inside);
            }
        }
    }
    // The pointer, in scene pixels.
    let at = |pos: Pos2| {
        (((pos.x - o.x) / z).floor().clamp(0.0, sw as f32 - 1.0) as i64, ((pos.y - o.y) / z).floor().clamp(0.0, sh as f32 - 1.0) as i64)
    };
    if st.tool == Tool::PlayHere
        && let Some(pos) = resp.hover_pos()
    {
        let (x, y) = at(pos);
        let (b, tex) = place(ui, p, images, sprites, pj["player"]["sprite"].as_str().unwrap_or(""), x, y, pj["start"]["direction"].as_str().unwrap_or("down"), None);
        if let Some(t) = tex {
            painter.image(t.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(160));
        }
        painter.rect_stroke(rect((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2)), 0.0, Stroke::new(1.0, Color32::from_rgb(0x6f, 0xd0, 0x7a)), StrokeKind::Inside);
    }
    // The picture the Props tool places, faint where it would go.
    if st.tool == Tool::Props
        && st.drag.is_none()
        && let (Some(crate::props_ui::Pick::Game(sprite)), Some(pos)) = (&st.props.pick, resp.hover_pos())
    {
        let (x, y) = at(pos);
        let (x, y) = if st.props.snap { crate::props::snap((x, y)) } else { (x, y) };
        let (b, tex) = place(ui, p, images, sprites, sprite, x, y, "down", None);
        if let Some(t) = tex {
            painter.image(t.id(), rect(b), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(150));
        }
    }
    let sid = st.scene.clone();
    // A sprite dragged from the sidebar and let go here: a prop where it was let go.
    if let Some(pick) = resp.dnd_release_payload::<crate::props_ui::Pick>()
        && let Some(pos) = resp.hover_pos()
    {
        let (x, y) = at(pos);
        let spot = if st.props.snap { crate::props::snap((x, y)) } else { (x, y) };
        place_prop(h, p, st, &pick, spot);
    }
    let pressed = !panning && (resp.drag_started() || (resp.clicked() && st.drag.is_none()));
    // A drag is reported once the pointer has moved a little: hit-test and measure the grab
    // from where the button went down.
    let down_at = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
    if pressed && let Some(pos) = down_at {
        let (x, y) = at(pos);
        st.strokes += 1;
        st.problem = None;
        match st.tool {
            Tool::Walls => {
                let (cx, cy) = (x as usize / 8, y as usize / 8);
                let paint = if model::cell(scene, cx, cy) == st.brush { model::OPEN } else { st.brush };
                h.apply(model::update_scene(p, &sid, |s| {
                    model::fit_collision(s, cols, rows);
                    model::set_cell_to(s, cx, cy, paint)
                }), Some(&format!("walls:{}", st.strokes)));
                st.drag = Some(Drag::Walls(paint));
            }
            Tool::Trigger => {
                st.drag = Some(Drag::Trigger(x, y));
                st.preview = Some((x, y, 1, 1));
            }
            Tool::Touch => {
                let c = model::touch_cell(x, y);
                st.drag = Some(Drag::Touch(c.0, c.1));
                let cx = model::touch_x(c.0);
                st.preview = Some((cx, c.1 * 16, model::touch_x(c.0 + 1) - cx, 16));
            }
            Tool::PlayHere => {
                st.play_from = Some((x, y));
                st.tool = Tool::Select;
            }
            Tool::Props => {
                let on = hits.iter().rev().find(|(_, b)| inside(*b, x, y)).map(|(s, _)| s.clone()).filter(|s| matches!(s, Sel::Prop(_)));
                if let Some(Sel::Prop(id)) = on {
                    let (ox, oy) = crate::props::get(scene, &id).map_or((x, y), |v| crate::props::at(&v));
                    st.sel = Some(Sel::Prop(id.clone()));
                    st.drag = Some(Drag::Move { sel: Sel::Prop(id), dx: x - ox, dy: y - oy });
                } else if let Some(pick) = st.props.pick.clone() {
                    let spot = if st.props.snap { crate::props::snap((x, y)) } else { (x, y) };
                    place_prop(h, p, st, &pick, spot);
                } else {
                    st.sel = None;
                    st.problem = Some("Pick a picture beside first, then click where it goes.".into());
                }
            }
            Tool::Select => {
                let corner = match &st.sel {
                    Some(Sel::Trigger(id)) => hits.iter().find(|(s, _)| s == &Sel::Trigger(id.clone())).map(|(_, b)| *b).filter(|b| {
                        x >= b.0 + b.2 - 3 && x <= b.0 + b.2 && y >= b.1 + b.3 - 3 && y <= b.1 + b.3
                    }),
                    _ => None,
                };
                if let (Some(_), Some(Sel::Trigger(id))) = (corner, &st.sel) {
                    st.drag = Some(Drag::Resize(id.clone()));
                } else {
                    let hit = hits.iter().rev().find(|(_, b)| inside(*b, x, y)).map(|(s, _)| s.clone());
                    st.sel = hit.clone();
                    st.drag = hit.map(|sel| {
                        let (ox, oy) = match &sel {
                            Sel::Start => (pj["start"]["x"].as_i64().unwrap_or(0), pj["start"]["y"].as_i64().unwrap_or(0)),
                            Sel::Actor(id) => (scene["actors"][id]["x"].as_i64().unwrap_or(0), scene["actors"][id]["y"].as_i64().unwrap_or(0)),
                            Sel::Area(id) => (scene["animatedAreas"][id]["x"].as_i64().unwrap_or(0), scene["animatedAreas"][id]["y"].as_i64().unwrap_or(0)),
                            Sel::Trigger(id) => (scene["triggers"][id]["rect"]["x"].as_i64().unwrap_or(0), scene["triggers"][id]["rect"]["y"].as_i64().unwrap_or(0)),
                            Sel::Touch(id) => {
                                let b = model::touch_rect(&scene["touchRegions"][id]);
                                (b.0, b.1)
                            }
                            Sel::Arrival { from, trigger } => {
                                arrivals.iter().find(|a| &a.from == from && &a.trigger == trigger).map_or((0, 0), |a| (a.x, a.y))
                            }
                            Sel::Level(i) => level_marks.iter().find(|m| m.0 == *i).map_or((0, 0), |m| (m.1, m.2)),
                            Sel::Prop(id) => crate::props::get(scene, id).map_or((0, 0), |v| crate::props::at(&v)),
                            Sel::Object(id) => objects.iter().find(|o| &o.0 == id).map_or((0, 0), |o| (o.1["x"].as_i64().unwrap_or(0), o.1["y"].as_i64().unwrap_or(0))),
                            Sel::Collectable(id) => (scene["collectables"][id]["x"].as_i64().unwrap_or(0), scene["collectables"][id]["y"].as_i64().unwrap_or(0)),
                        };
                        Drag::Move { sel, dx: x - ox, dy: y - oy }
                    });
                }
            }
        }
    }
    if resp.dragged()
        && !panning
        && let (Some(pos), Some(d)) = (resp.interact_pointer_pos(), &st.drag)
    {
        let (x, y) = at(pos);
        let tag = format!("drag:{}", st.strokes);
        match d {
            Drag::Walls(paint) => {
                let (cx, cy) = (x as usize / 8, y as usize / 8);
                // Rubbing out takes only the brush's kind of cell.
                let cur = model::cell(scene, cx, cy);
                if cur != *paint && (*paint != model::OPEN || cur == st.brush) {
                    h.apply(model::update_scene(p, &sid, |s| {
                        model::fit_collision(s, cols, rows);
                        model::set_cell_to(s, cx, cy, *paint)
                    }), Some(&format!("walls:{}", st.strokes)));
                }
            }
            Drag::Trigger(x0, y0) => st.preview = Some(((*x0).min(x), (*y0).min(y), (x - x0).abs() + 1, (y - y0).abs() + 1)),
            Drag::Touch(c0, r0) => {
                let (c1, r1) = model::touch_cell(x, y);
                let (ca, cb, ra, rb) = ((*c0).min(c1), (*c0).max(c1), (*r0).min(r1), (*r0).max(r1));
                st.preview = Some((model::touch_x(ca), ra * 16, model::touch_x(cb + 1) - model::touch_x(ca), (rb - ra + 1) * 16));
            }
            Drag::Resize(id) => h.apply(
                model::update_scene(p, &sid, |s| {
                    let r = &mut s["triggers"][id]["rect"];
                    r["w"] = (x - r["x"].as_i64().unwrap_or(0) + 1).max(1).into();
                    r["h"] = (y - r["y"].as_i64().unwrap_or(0) + 1).max(1).into();
                }),
                Some(&tag),
            ),
            Drag::Move { sel, dx, dy } => {
                let (nx, ny) = (x - dx, y - dy);
                let next = match sel {
                    Sel::Start => model::update_project_json(p, |j| {
                        j["start"]["x"] = nx.into();
                        j["start"]["y"] = ny.into();
                    }),
                    Sel::Actor(id) => model::update_scene(p, &sid, |s| {
                        s["actors"][id]["x"] = nx.into();
                        s["actors"][id]["y"] = ny.into();
                    }),
                    Sel::Area(id) => model::update_scene(p, &sid, |s| {
                        s["animatedAreas"][id]["x"] = nx.into();
                        s["animatedAreas"][id]["y"] = ny.into();
                    }),
                    Sel::Trigger(id) => model::update_scene(p, &sid, |s| {
                        s["triggers"][id]["rect"]["x"] = nx.max(0).into();
                        s["triggers"][id]["rect"]["y"] = ny.max(0).into();
                    }),
                    Sel::Arrival { from, trigger } => model::set_door(p, from, trigger, Some((&sid, nx.clamp(0, sw as i64 - 1), ny.clamp(0, sh as i64 - 1)))),
                    Sel::Level(i) => model::update_level(p, *i, |l| {
                        l["x"] = nx.clamp(0, sw as i64 - 1).into();
                        l["y"] = ny.clamp(0, sh as i64 - 1).into();
                    }),
                    Sel::Touch(id) => {
                        // The cell nearest the dragged top-left corner.
                        let (c, r) = model::touch_cell(nx + 7, ny + 8);
                        model::move_touch_region(p, &sid, id, c, r)
                    }
                    Sel::Object(id) => crate::objects::update(p, id, |o| {
                        o["x"] = nx.into();
                        o["y"] = ny.into();
                    }),
                    Sel::Collectable(id) => crate::collectables::update(p, &sid, id, |c| {
                        c["x"] = nx.into();
                        c["y"] = ny.into();
                    }),
                    Sel::Prop(id) => {
                        let free = !st.props.snap || ui.input(|i| i.modifiers.alt);
                        crate::props::move_to(p, &sid, id, if free { (nx, ny) } else { crate::props::snap((nx, ny)) })
                    }
                };
                h.apply(next, Some(&tag));
            }
        }
    }
    if resp.drag_stopped() || (resp.clicked() && st.drag.is_some()) {
        if let (Some(Drag::Touch(c0, r0)), Some(pos)) = (&st.drag, resp.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()))) {
            let (x, y) = at(pos);
            let (np, id) = model::add_touch_region(&h.present, &sid, (*c0, *r0), model::touch_cell(x, y));
            h.apply(np, None);
            st.sel = Some(Sel::Touch(id));
            st.tool = Tool::Select;
        }
        if let (Some(Drag::Trigger(..)), Some(b)) = (&st.drag, st.preview) {
            let b = reach_in(if b.2 < 3 && b.3 < 3 { (b.0, b.1, 16, 16) } else { b });
            let (np, id) = model::add_trigger(&h.present, &sid, b.0, b.1, b.2, b.3);
            h.apply(np, None);
            st.sel = Some(Sel::Trigger(id));
            st.tool = Tool::Select;
        }
        st.drag = None;
        st.preview = None;
    }
}

/// Put the picture `pick` on the scene as a prop at `spot`, one undo step, and select it.
fn place_prop(h: &mut History, p: &Project, st: &mut SceneUi, pick: &crate::props_ui::Pick, spot: (i64, i64)) {
    let placed = match pick {
        crate::props_ui::Pick::Game(sprite) => Ok(crate::props::add(p, &st.scene, sprite, spot)),
        crate::props_ui::Pick::Library(key) => crate::props::add_from_library(p, &st.scene, key, spot),
    };
    match placed {
        Ok((q, id)) => {
            h.apply(q, None);
            st.sel = Some(Sel::Prop(id));
        }
        Err(e) => st.problem = Some(e),
    }
}

/// How wide `tag` draws `text`.
fn tag_width(painter: &egui::Painter, text: &str) -> f32 {
    painter.layout_no_wrap(text.to_owned(), FontId::proportional(11.0), Color32::WHITE).size().x + 6.0
}

/// A label on the canvas, on a dark backing so it reads over any background: `above` puts it
/// over `at` (its bottom left there), otherwise under it.
fn tag(painter: &egui::Painter, at: Pos2, above: bool, text: &str, colour: Color32) {
    let g = painter.layout_no_wrap(text.to_owned(), FontId::proportional(11.0), colour);
    let size = g.size() + vec2(6.0, 2.0);
    let min = if above { at - vec2(0.0, size.y) } else { at };
    let r = Rect::from_min_size(min, size);
    painter.rect_filled(r, 3.0, Color32::from_black_alpha(150));
    painter.galley(r.min + vec2(3.0, 1.0), g, colour);
}

/// A trigger drawn over the outer cells of the screen (a doorway in an edge wall) reaches one
/// cell further in. The player stops at the face of the wall beside a doorway when its hitbox
/// is a pixel or two out of line with the gap, so a trigger only over the gap could be out of
/// reach, and a door that looks right would do nothing.
pub fn reach_in((x, y, w, h): (i64, i64, i64, i64)) -> (i64, i64, i64, i64) {
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + w, y + h);
    if x0 < 8 {
        x1 = x1.max(16);
    }
    if x1 > 192 {
        x0 = x0.min(184);
    }
    if y0 < 8 {
        y1 = y1.max(16);
    }
    if y1 > 152 {
        y0 = y0.min(144);
    }
    (x0, y0, x1 - x0, y1 - y0)
}

fn num(ui: &mut Ui, label: &str, v: i64, range: std::ops::RangeInclusive<i64>) -> Option<i64> {
    let mut x = v;
    let l = ui.label(label).id;
    ui.add(DragValue::new(&mut x).range(range)).labelled_by(l).changed().then_some(x)
}

/// The inspector for the selection, or the scene. Returns Some(message) if the scene was
/// deleted (the caller goes back to the world view).
#[allow(clippy::too_many_arguments)]
fn inspector(ui: &mut Ui, h: &mut History, images: &mut Images, p: &Project, path: &str, scene: &Value, sprites: &[Value], st: &mut SceneUi, su: &mut ScriptUi) -> Option<String> {
    let sid = st.scene.clone();
    let at = |actor: Option<&str>| Place { scene: Some(sid.clone()), actor: actor.map(str::to_owned), custom: None };
    let err = ui.visuals().error_fg_color;
    let (sw, sh) = model::scene_size(p, scene);
    let (sw, sh) = (sw as i64, sh as i64);
    match st.sel.clone() {
        Some(Sel::Actor(id)) if scene["actors"].get(&id).is_some() => {
            let a = &scene["actors"][&id];
            let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| {
                h.apply(model::update_scene(p, &sid, |s| f(&mut s["actors"][&id])), Some(&format!("actor:{id}:{field}")));
            };
            // Delete beside the heading: the scripts below can be long.
            ui.horizontal(|ui| {
                ui.heading("Actor");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::danger(ui, "Delete actor").clicked() {
                        remove_selected(h, st);
                    }
                    if ui.button("Duplicate").on_hover_text("A copy, 16 pixels to the right, scripts and all.").clicked()
                        && let Some((q, new)) = crate::template::duplicate_actor(p, &sid, &id)
                    {
                        h.apply(q, None);
                        st.sel = Some(Sel::Actor(new));
                    }
                    let tip = "Keep it in My library, with its sprite and scripts, to place in any game of yours";
                    if crate::theme::icon_button_tip(ui, crate::icons::BOOKS, "Save to My library", tip).clicked() {
                        st.save_actor = Some(id.clone());
                    }
                });
            });
            // An actor that only stands there could be a prop, its slot freed.
            if crate::props::prop_blockers(p, scene, &id).is_empty() {
                let still = crate::props::would_be_still(p, scene, &id);
                ui.horizontal_wrapped(|ui| {
                    let tip = if still {
                        "A prop in its place, drawn into the background: it frees one of the scene's 16 actor slots"
                    } else {
                        "A prop in its place. It plays its animation, so it still takes a slot, as an animated area"
                    };
                    if ui.button("Make it a prop").on_hover_text(tip).clicked()
                        && let Ok((q, new)) = crate::props::from_actor(p, &sid, &id)
                    {
                        h.apply(q, None);
                        st.sel = Some(Sel::Prop(new));
                    }
                    if still {
                        ui.weak("Nothing runs on it and it doesn't move: as a prop it would free an actor slot.");
                    }
                });
            }
            crate::theme::section(ui, "Actor", true, |ui| {
                let mut name = a["name"].as_str().unwrap_or("").to_owned();
                let nr = crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
                crate::keys::rename_target(&nr, 1);
                if nr.changed() {
                    set(h, "name", &|a| a["name"] = name.clone().into());
                }
                let cur = a["sprite"].as_str().unwrap_or("").to_owned();
                let shown = sprites.iter().find(|s| s["id"] == cur.as_str()).and_then(|s| s["name"].as_str()).unwrap_or(&cur).to_owned();
                crate::theme::row(ui, "Sprite", |ui| {
                    ComboBox::from_id_salt("actor-sprite").selected_text(shown).show_ui(ui, |ui| {
                        for s in sprites.iter().filter(|s| !crate::areas::is_area(s)) {
                            let sid2 = s["id"].as_str().unwrap_or("").to_owned();
                            if ui.selectable_label(sid2 == cur, s["name"].as_str().unwrap_or(&sid2)).clicked() {
                                h.apply(model::set_actor_sprite(p, &sid, &id, &sid2), None);
                            }
                        }
                    }).response
                });
                ui.horizontal(|ui| {
                    ui.add_space(crate::theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
                    if let Some(v) = num(ui, "x", a["x"].as_i64().unwrap_or(0), -64..=sw + 63) {
                        set(h, "x", &|a| a["x"] = v.into());
                    }
                    if let Some(v) = num(ui, "y", a["y"].as_i64().unwrap_or(0), -64..=sh + 63) {
                        set(h, "y", &|a| a["y"] = v.into());
                    }
                });
                let dir = a["direction"].as_str().unwrap_or("down").to_owned();
                crate::theme::row(ui, "Facing", |ui| {
                    ComboBox::from_id_salt("actor-dir").selected_text(&dir).show_ui(ui, |ui| {
                        for d in DIRS {
                            if ui.selectable_label(d == dir, d).clicked() {
                                set(h, "dir", &|a| a["direction"] = d.into());
                            }
                        }
                    }).response
                });
                let mut solid = a["solid"].as_bool().unwrap_or(true);
                if ui.checkbox(&mut solid, "Solid: the player can't walk through it").changed() {
                    set(h, "solid", &|a| a["solid"] = solid.into());
                }
                let mut visible = a["visible"].as_bool().unwrap_or(true);
                if ui.checkbox(&mut visible, "Visible").changed() {
                    set(h, "visible", &|a| a["visible"] = visible.into());
                }
                if scene["type"] == "platformer" {
                    let mut stomp = a["stompable"] == true;
                    if ui
                        .checkbox(&mut stomp, "Stomped on: landing on it defeats it")
                        .on_hover_text("The player landing on its top runs its \"when stomped on\" script (none: it disappears) and bounces off, higher with A held. That touch isn't a hit.")
                        .changed()
                    {
                        set(h, "stompable", &|a| {
                            if stomp {
                                a["stompable"] = true.into();
                            } else if let Some(o) = a.as_object_mut() {
                                o.remove("stompable");
                            }
                        });
                    }
                }
                let none = serde_json::json!({ "effect": "none" });
                if let Some(v) = script_ui::palette_form(ui, "actor-pal", if a["palette"].is_object() { &a["palette"] } else { &none }) {
                    set(h, "palette", &|a| {
                        if v["effect"] == "none" {
                            if let Some(o) = a.as_object_mut() {
                                o.remove("palette");
                            }
                        } else {
                            a["palette"] = v.clone();
                        }
                    });
                }
            });
            crate::theme::section(ui, "Moving and hitting", true, |ui| {
                let mv = a["movement"]["type"].as_str().unwrap_or("static").to_owned();
                let shown = MOVES.iter().find(|m| m.0 == mv).map_or(mv.as_str(), |m| m.1).to_owned();
                crate::theme::row(ui, "Moves", |ui| {
                    ComboBox::from_id_salt("actor-move").width(ui.available_width().min(260.0)).truncate().selected_text(shown).show_ui(ui, |ui| {
                        for (ty, label) in MOVES {
                            if ui.selectable_label(ty == mv, label).clicked() && ty != mv {
                                set(h, "movement", &|a| model::set_movement(a, ty));
                            }
                        }
                    }).response
                });
                if mv != "static" {
                    let cur = a["movement"]["speed"].as_f64().unwrap_or(0.5);
                    if let Some(s) = script_ui::speed_form(ui, "Speed (pixels a tick)", cur) {
                        set(h, "speed", &|a| a["movement"]["speed"] = s.into());
                    }
                    if mv == "zigzag" {
                        let mut w = a["movement"]["width"].as_i64().unwrap_or(24);
                        let lw = ui.label("Sway (pixels each way)").id;
                        if ui.add(DragValue::new(&mut w).range(1..=255)).labelled_by(lw).changed() {
                            set(h, "width", &|a| a["movement"]["width"] = w.into());
                        }
                    }
                    if mv == "platform" {
                        let mut w = a["movement"]["range"].as_i64().unwrap_or(48);
                        let lw = ui.label("Range (pixels before it turns back)").id;
                        if ui.add(DragValue::new(&mut w).range(1..=255)).labelled_by(lw).changed() {
                            set(h, "range", &|a| a["movement"]["range"] = w.into());
                        }
                        ui.weak("It goes the way it faces (Facing: right, left, up or down) through walls, and back. It is always solid: the player stands on it and goes with it, and it pushes the player out of its way.");
                    } else if mv == "fly" || mv == "zigzag" {
                        ui.weak("It flies the way it faces, through walls, and comes back in at the other side of the screen.");
                    } else if scene["type"] == "platformer" {
                        ui.weak("In a platformer it walks left and right, and falls.");
                    }
                }
                let group = a["collisionGroup"].as_str().map(str::to_owned);
                crate::theme::row(ui, "Group", |ui| ComboBox::from_id_salt("actor-group").selected_text(group.as_deref().map_or("none".into(), |g| format!("group {g}"))).show_ui(ui, |ui| {
                    if ui.selectable_label(group.is_none(), "none").clicked() {
                        set(h, "group", &|a| {
                            if let Some(o) = a.as_object_mut() {
                                o.remove("collisionGroup");
                            }
                        });
                    }
                    for g in ["1", "2", "3"] {
                        if ui.selectable_label(group.as_deref() == Some(g), format!("group {g}")).clicked() {
                            set(h, "group", &|a| a["collisionGroup"] = g.into());
                        }
                    }
                }).response)
                .on_hover_text("Its group, for what it hits: a player or actor whose \"When hit\" lists the group is hit by it");
                if let Some(v) = script_ui::groups_form(ui, "\"When hit\" runs when it is touched by:", &a["hitBy"], &["player"], &script_ui::GROUP_NAMES) {
                    set(h, "hitBy", &|a| a["hitBy"] = v.clone());
                }
            });
            crate::theme::section(ui, "Talking", true, |ui| {
                match model::speech_of(a) {
                    Speech::Script(n) => {
                        ui.weak(format!("Talking to it runs a script of {n} events: \"When talked to\", below."));
                    }
                    speech => {
                        let ls = ui.label("When the player talks to it (A), it says:").id;
                        // Variables by name, as typed: {$talks}, stored as {$v_1}.
                        let scope = crate::expr::Scope::new(p, &crate::expr::Place { scene: Some(sid.clone()), actor: Some(id.clone()), custom: None });
                        let text = match speech {
                            Speech::Says(t) => crate::expr::text_names(&t, &scope),
                            _ => String::new(),
                        };
                        // Kept as typed while focused: a blank line is how a new box starts.
                        let key = format!("speech:{id}");
                        let (r, changed) = script_ui::buffered(ui, su, &key, &text, |t| {
                            TextEdit::multiline(t).hint_text("Hello! (A blank line starts a new box.)").desired_rows(4)
                        });
                        r.labelled_by(ls);
                        if let Some(t) = changed {
                            h.apply(model::set_speech(p, &sid, &id, &crate::expr::text_ids(&t, &scope)), Some(&format!("actor:{id}:speech")));
                        }
                        let text = su.edits.get(&key).cloned().unwrap_or(text);
                        // Each box as the console draws it: in capitals, wrapped, in its font.
                        let pages = model::pages(&text);
                        if !pages.is_empty() {
                            ui.weak("On the console:");
                        }
                        let scale = (ui.available_width() / 200.0).clamp(1.0, 2.0);
                        for (i, page) in pages.iter().enumerate() {
                            match gc_studio::engine::textbox_page(page) {
                                Ok(pens) => {
                                    let key = format!("speech-preview:{id}:{i}");
                                    let tex = images.texture(ui.ctx(), &key, crate::images::hash_pens(&pens), || color_image(&pens, (0, 0, pens.w, pens.h), false, false));
                                    ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(200.0 * scale, pens.h as f32 * scale)))
                                        .on_hover_text(format!("Box {}: what the player sees when they talk to it", i + 1));
                                }
                                Err(m) => {
                                    ui.colored_label(err, format!("Box {}: {m}", i + 1));
                                }
                            }
                        }
                    }
                }
            });
            crate::theme::section(ui, "Actor variables", true, |ui| variables::locals(ui, h, su, &Owner::Actor(sid.clone(), id.clone()), &a["variables"], "actor"));
            let mut slots = ACTOR_SLOTS.to_vec();
            if a["stompable"] == true {
                slots.push(STOMPED_SLOT);
            }
            crate::theme::section(ui, "Scripts", true, |ui| script_ui::slots(ui, h, su, path, &format!("/actors/{id}"), &slots, &at(Some(&id))));
        }
        Some(Sel::Trigger(id)) if scene["triggers"].get(&id).is_some() => {
            let t = &scene["triggers"][&id];
            let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| {
                h.apply(model::update_scene(p, &sid, |s| f(&mut s["triggers"][&id])), Some(&format!("trigger:{id}:{field}")));
            };
            // A trigger that leads somewhere is a door, and says so.
            let what = if matches!(model::door_of(t), Door::To { .. }) { "Door" } else { "Trigger" };
            ui.horizontal(|ui| {
                ui.heading(what);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::danger(ui, format!("Delete {}", what.to_lowercase())).clicked() {
                        remove_selected(h, st);
                    }
                });
            });
            // One id whether it's titled Door or Trigger, so it stays folded or open.
            crate::theme::section_with_id(ui, egui::Id::unique("trigger-section"), what, true, |ui| {
                let mut name = t["name"].as_str().unwrap_or("").to_owned();
                let nr = crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
                crate::keys::rename_target(&nr, 1);
                if nr.changed() {
                    set(h, "name", &|t| t["name"] = name.clone().into());
                }
                let g = |k: &str| t["rect"][k].as_i64().unwrap_or(0);
                ui.horizontal(|ui| {
                    for (k, r) in [("x", 0..=sw - 1), ("y", 0..=sh - 1)] {
                        if let Some(v) = num(ui, k, g(k), r) {
                            set(h, k, &|t| t["rect"][k] = v.into());
                        }
                    }
                });
                ui.horizontal(|ui| {
                    for (k, r) in [("w", 1..=sw), ("h", 1..=sh)] {
                        if let Some(v) = num(ui, k, g(k), r) {
                            set(h, k, &|t| t["rect"][k] = v.into());
                        }
                    }
                });
            });
            crate::theme::section(ui, "Where it leads", true, |ui| {
                match model::door_of(t) {
                    Door::Script(n) => {
                        ui.weak(format!("Stepping in runs a script of {n} events: \"On entering\", below."));
                    }
                    door => {
                        let all = model::scenes(p);
                        let (to, ax, ay) = match &door {
                            Door::To { scene, x, y } => (Some(scene.clone()), *x, *y),
                            _ => (None, 100, 80),
                        };
                        let lc4 = ui.label("Leads to").id;
                        let shown = to.as_ref().map_or("nowhere (not a door)".to_owned(), |t| all.iter().find(|s| s.id() == t).map_or(t.clone(), |s| s.name().to_owned()));
                        let _ = ComboBox::from_id_salt("door").selected_text(shown).show_ui(ui, |ui| {
                            if ui.selectable_label(to.is_none(), "nowhere (not a door)").clicked() {
                                h.apply(model::set_door(p, &sid, &id, None), None);
                            }
                            for s in &all {
                                let label = if s.id() == sid { format!("{} (this scene)", s.name()) } else { s.name().to_owned() };
                                if ui.selectable_label(to.as_deref() == Some(s.id()), label).clicked() && to.as_deref() != Some(s.id()) {
                                    let (ax, ay) = model::default_arrival(p, &sid, &id, s.id());
                                    h.apply(model::set_door(p, &sid, &id, Some((s.id(), ax, ay))), None);
                                }
                            }
                        }).response.labelled_by(lc4);
                        let no_player = to.as_ref().and_then(|t| model::scene_by_id(p, t)).filter(|t| t.scene["type"] == "pointclick").map(|t| t.name().to_owned());
                        if let Some(name) = no_player {
                            ui.weak(format!("{name} has no player, so there's nowhere to arrive."));
                        } else if let Some(to) = &to {
                            let (tw, th) = model::scene_by_id(p, to).map_or((200, 160), |t| model::scene_size(p, &t.scene));
                            ui.horizontal(|ui| {
                                ui.label("arriving at");
                                if let Some(v) = num(ui, "x", ax, 0..=tw as i64 - 1) {
                                    h.apply(model::set_door(p, &sid, &id, Some((to, v, ay))), Some(&format!("door:{id}:x")));
                                }
                                if let Some(v) = num(ui, "y", ay, 0..=th as i64 - 1) {
                                    h.apply(model::set_door(p, &sid, &id, Some((to, ax, v))), Some(&format!("door:{id}:y")));
                                }
                            });
                            let name = all.iter().find(|s| s.id() == to).map_or(to.clone(), |s| s.name().to_owned());
                            ui.weak(format!("{name} shows where the player arrives: drag it there to move it."));
                        }
                    }
                }
            });
            crate::theme::section(ui, "Scripts", true, |ui| script_ui::slots(ui, h, su, path, &format!("/triggers/{id}"), &TRIGGER_SLOTS, &at(None)));
        }
        Some(Sel::Touch(id)) if scene["touchRegions"].get(&id).is_some() => {
            let t = &scene["touchRegions"][&id];
            let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| {
                h.apply(model::update_scene(p, &sid, |s| f(&mut s["touchRegions"][&id])), Some(&format!("touch:{id}:{field}")));
            };
            ui.horizontal(|ui| {
                ui.heading("Touch region");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::danger(ui, "Delete touch region").clicked() {
                        remove_selected(h, st);
                    }
                });
            });
            let mut name = t["name"].as_str().unwrap_or("").to_owned();
            let nr = crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
            crate::keys::rename_target(&nr, 1);
            if nr.changed() {
                set(h, "name", &|t| t["name"] = name.clone().into());
            }
            let (c, r, cs, rs) = model::touch_cells(t);
            ui.horizontal(|ui| {
                if let Some(v) = num(ui, "column", c, 0..=model::TOUCH_COLS - cs) {
                    set(h, "col", &|t| t["col"] = v.into());
                }
                if let Some(v) = num(ui, "row", r, 0..=model::TOUCH_ROWS - rs) {
                    set(h, "row", &|t| t["row"] = v.into());
                }
            });
            ui.horizontal(|ui| {
                if let Some(v) = num(ui, "columns", cs, 1..=model::TOUCH_COLS - c) {
                    set(h, "cols", &|t| t["cols"] = v.into());
                }
                if let Some(v) = num(ui, "rows", rs, 1..=model::TOUCH_ROWS - r) {
                    set(h, "rows", &|t| t["rows"] = v.into());
                }
            });
            ui.weak("The touch screen is a grid of 13 by 10 cells; a tap anywhere in these cells runs the script below.");
            crate::theme::section(ui, "Scripts", true, |ui| script_ui::slots(ui, h, su, path, &format!("/touchRegions/{id}"), &TOUCH_SLOTS, &at(None)));
        }
        Some(Sel::Area(id)) if scene["animatedAreas"].get(&id).is_some() => {
            let a = &scene["animatedAreas"][&id];
            let set = |h: &mut History, field: &str, f: &dyn Fn(&mut Value)| {
                h.apply(model::update_scene(p, &sid, |s| f(&mut s["animatedAreas"][&id])), Some(&format!("area:{id}:{field}")));
            };
            ui.heading("Animated area");
            let mut name = a["name"].as_str().unwrap_or("").to_owned();
            let nr = crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
            crate::keys::rename_target(&nr, 1);
            if nr.changed() {
                set(h, "name", &|a| a["name"] = name.clone().into());
            }
            let sprite = a["sprite"].as_str().unwrap_or("").to_owned();
            let anim = a["animation"].as_str().unwrap_or("").to_owned();
            let name_of = |id: &str| sprites.iter().find(|s| s["id"] == id).and_then(|s| s["name"].as_str()).unwrap_or(id).to_owned();
            ui.horizontal(|ui| {
                let l = ui.label("Sprite").id;
                ComboBox::from_id_salt(("area-sprite", &id))
                    .selected_text(name_of(&sprite))
                    .show_ui(ui, |ui| {
                        for s in sprites {
                            let sid2 = s["id"].as_str().unwrap_or("");
                            if ui.selectable_label(sid2 == sprite, s["name"].as_str().unwrap_or(sid2)).clicked() && sid2 != sprite {
                                // Its own animation of the same name, else its first.
                                let names: Vec<String> = s["animations"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                                let keep = if names.contains(&anim) { anim.clone() } else { names.first().cloned().unwrap_or_default() };
                                set(h, "sprite", &|a| {
                                    a["sprite"] = sid2.into();
                                    a["animation"] = keep.clone().into();
                                });
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
            });
            ui.horizontal(|ui| {
                let l = ui.label("Animation").id;
                let names: Vec<String> = sprites.iter().find(|s| s["id"] == sprite.as_str()).and_then(|s| s["animations"].as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
                ComboBox::from_id_salt(("area-anim", &id))
                    .selected_text(&anim)
                    .show_ui(ui, |ui| {
                        for n in &names {
                            if ui.selectable_label(n == &anim, n).clicked() {
                                set(h, "animation", &|a| a["animation"] = n.clone().into());
                            }
                        }
                    })
                    .response
                    .labelled_by(l);
            });
            ui.horizontal(|ui| {
                if let Some(v) = num(ui, "x", a["x"].as_i64().unwrap_or(0), 0..=sw - 1) {
                    set(h, "x", &|a| a["x"] = v.into());
                }
                if let Some(v) = num(ui, "y", a["y"].as_i64().unwrap_or(0), 0..=sh - 1) {
                    set(h, "y", &|a| a["y"] = v.into());
                }
            });
            ui.weak("It plays its animation over and over, facing down, in this scene only: drag it to move it. It isn't solid, and takes one of the scene's actor slots.");
            ui.separator();
            if crate::theme::danger(ui, "Delete area").clicked() {
                remove_selected(h, st);
            }
        }
        Some(Sel::Object(id)) if crate::objects::get(p, &id).is_some() => match crate::objects::inspector(ui, h, su, &id) {
            Some(crate::objects::Asked::Deleted) => st.sel = None,
            Some(crate::objects::Asked::MovedTo(to)) => st.follow = Some((to, id)),
            None => {}
        },
        Some(Sel::Collectable(id)) if crate::collectables::get(scene, &id).is_some() => {
            if let Some(crate::collectables::Asked::Deleted) = crate::collectables::inspector(ui, h, su, &sid, &id) {
                st.sel = None;
            }
        }
        Some(Sel::Prop(id)) if crate::props::get(scene, &id).is_some() => {
            match crate::props_ui::inspector(ui, h, p, &sid, scene, &id) {
                Some(crate::props_ui::Then::Select(new)) => st.sel = Some(Sel::Prop(new)),
                Some(crate::props_ui::Then::Deselect) => st.sel = None,
                Some(crate::props_ui::Then::Actor(new)) => st.sel = Some(Sel::Actor(new)),
                None => {}
            }
            if st.tool == Tool::Props {
                ui.separator();
                crate::props_ui::palette(ui, images, p, sprites, &mut st.props);
            }
        }
        _ if st.tool == Tool::Props => crate::props_ui::palette(ui, images, p, sprites, &mut st.props),
        Some(Sel::Arrival { from, trigger }) => {
            let Some(a) = model::arrivals(p, &sid).into_iter().find(|a| a.from == from && a.trigger == trigger) else {
                st.sel = None;
                return None;
            };
            ui.heading("Arrival");
            let door = model::scene_by_id(p, &from).and_then(|s| s.scene["triggers"][&trigger]["name"].as_str().map(str::to_owned)).unwrap_or_default();
            ui.weak(format!("The player arrives here through {door} in {}. Drag it to move it.", a.from_name));
            ui.horizontal(|ui| {
                if let Some(v) = num(ui, "x", a.x, 0..=sw - 1) {
                    h.apply(model::set_door(p, &from, &trigger, Some((&sid, v, a.y))), Some(&format!("door:{trigger}:x")));
                }
                if let Some(v) = num(ui, "y", a.y, 0..=sh - 1) {
                    h.apply(model::set_door(p, &from, &trigger, Some((&sid, a.x, v))), Some(&format!("door:{trigger}:y")));
                }
            });
        }
        Some(Sel::Level(i)) => {
            let Some(l) = model::levels(p).get(i).cloned().filter(|l| l["scene"] == sid.as_str()) else {
                st.sel = None;
                return None;
            };
            ui.heading(format!("Level {}", i + 1));
            ui.weak("The player begins this level here. Drag it to move it. The level list is in Game settings.");
            ui.horizontal(|ui| {
                for (k, r) in [("x", 0..=sw - 1), ("y", 0..=sh - 1)] {
                    if let Some(v) = num(ui, k, l[k].as_i64().unwrap_or(0), r) {
                        h.apply(model::update_level(p, i, |l| l[k] = v.into()), Some(&format!("level:{i}:{k}")));
                    }
                }
            });
            let lf = ui.label("Facing").id;
            let dir = l["direction"].as_str().unwrap_or("").to_owned();
            let _ = ComboBox::from_id_salt("level-facing").selected_text(if dir.is_empty() { "as before" } else { &dir }).show_ui(ui, |ui| {
                if ui.selectable_label(dir.is_empty(), "as before").clicked() {
                    h.apply(model::update_level(p, i, |l| {
                        l.as_object_mut().unwrap().remove("direction");
                    }), None);
                }
                for d in DIRS {
                    if ui.selectable_label(d == dir, d).clicked() {
                        h.apply(model::update_level(p, i, |l| l["direction"] = d.into()), None);
                    }
                }
            }).response.labelled_by(lf);
        }
        Some(Sel::Start) => {
            ui.heading("Start");
            ui.weak("The player starts the game here. Drag it to move it.");
            let j = model::project_json(p);
            ui.horizontal(|ui| {
                for (k, r) in [("x", 0..=sw - 1), ("y", 0..=sh - 1)] {
                    if let Some(v) = num(ui, k, j["start"][k].as_i64().unwrap_or(0), r) {
                        h.apply(model::update_project_json(p, |j| j["start"][k] = v.into()), Some(&format!("start:{k}")));
                    }
                }
            });
            let lc5 = ui.label("Facing").id;
            let dir = j["start"]["direction"].as_str().unwrap_or("down").to_owned();
            let _ = ComboBox::from_id_salt("start-facing").selected_text(&dir).show_ui(ui, |ui| {
                for d in DIRS {
                    if ui.selectable_label(d == dir, d).clicked() {
                        h.apply(model::update_project_json(p, |j| j["start"]["direction"] = d.into()), None);
                    }
                }
            }).response.labelled_by(lc5);
        }
        _ => {
            let kind = scene["type"].as_str().unwrap_or("topdown").to_owned();
            ui.horizontal(|ui| {
                ui.heading("Scene");
                if kind != "pointclick" {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| kits_menu(ui, h, p, &sid, scene, &kind));
                }
            });
            if crate::shelf::on_shelf(p, &sid) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::theme::icon(crate::icons::SHELF));
                    ui.label("On the shelf: not in the game yet. A door to it, or Add to game, puts it in.");
                    if ui.button("Add to game").clicked() {
                        h.apply(crate::shelf::add_to_game(p, &sid), None);
                    }
                });
            }
            if let Some(c) = crate::props_ui::cost(p, scene) {
                ui.weak(c);
            }
            crate::theme::section(ui, "Scene", true, |ui| {
                let mut name = scene["name"].as_str().unwrap_or("").to_owned();
                let nr = crate::theme::row(ui, "Name", |ui| ui.add(TextEdit::singleline(&mut name).desired_width(f32::INFINITY)));
                crate::keys::rename_target(&nr, 0);
                if nr.changed() {
                    h.apply(model::update_scene(p, &sid, |s| s["name"] = name.clone().into()), Some(&format!("scene:{sid}:name")));
                }
                // showName: true (or a row and ink, kept as they are when ticked again).
                let mut show = scene["showName"].as_bool().unwrap_or(scene["showName"].is_object());
                let tip = "The scene's name is printed centred on the screen's bottom row as the scene starts, before On entering the scene: a room's name in an adventure. It must fit a line (33 characters).";
                if ui.checkbox(&mut show, "Show its name at the bottom").on_hover_text(tip).changed() {
                    h.apply(
                        model::update_scene(p, &sid, |s| match s.as_object_mut() {
                            Some(o) if !show => {
                                o.remove("showName");
                            }
                            _ => s["showName"] = true.into(),
                        }),
                        None,
                    );
                }
                let bgs = model::backgrounds(p);
                let cur = scene["background"].as_str().unwrap_or("").to_owned();
                let shown = bgs.iter().find(|b| b["id"] == cur.as_str()).and_then(|b| b["name"].as_str()).unwrap_or(&cur).to_owned();
                crate::theme::row(ui, "Background", |ui| {
                    ComboBox::from_id_salt("bg")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for b in &bgs {
                                let id = b["id"].as_str().unwrap_or("").to_owned();
                                if ui.selectable_label(id == cur, b["name"].as_str().unwrap_or(&id)).clicked() {
                                    let (w, h2) = model::background_size(p, &id);
                                    h.apply(
                                        model::update_scene(p, &sid, |s| {
                                            s["background"] = id.clone().into();
                                            model::fit_collision(s, w / 8, h2 / 8);
                                        }),
                                        None,
                                    );
                                }
                            }
                        })
                        .response
                });
                let shown = KINDS.iter().find(|k| k.0 == kind).map_or(kind.as_str(), |k| k.1);
                crate::theme::row(ui, "Kind", |ui| {
                    ComboBox::from_id_salt("scene-kind")
                        .width(ui.available_width().min(280.0))
                        .truncate()
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for (ty, label) in KINDS {
                                if ui.selectable_label(ty == kind, label).clicked() && ty != kind {
                                    let mut cleared = 0;
                                    h.apply(model::update_scene(p, &sid, |s| cleared = model::set_kind(s, ty)), None);
                                    if cleared > 0 {
                                        st.problem = Some(format!(
                                            "{} became open: they work in platformers only. Undo brings them back.",
                                            model::count(cleared, "one-way or ladder cell", "one-way and ladder cells")
                                        ));
                                    }
                                }
                            }
                        })
                        .response
                });
                let count = |k: &str| scene[k].as_object().map_or(0, |o| o.len());
                // In words a newcomer has: doors apart from other triggers, touch regions only
                // where there are any (or the scene is point and click).
                let doors = scene["triggers"].as_object().map_or(0, |o| o.values().filter(|t| matches!(model::door_of(t), Door::To { .. })).count());
                let mut parts = vec![model::count(count("actors"), "actor", "actors"), model::count(doors, "door", "doors")];
                if count("triggers") > doors {
                    parts.push(model::count(count("triggers") - doors, "other trigger", "other triggers"));
                }
                if count("touchRegions") > 0 || scene["type"] == "pointclick" {
                    parts.push(model::count(count("touchRegions"), "touch region", "touch regions"));
                }
                ui.weak(format!("{}. Select one on the scene to change it.", parts.join(", ")));
                // The engine's actor slots: the player (its slot is kept in every scene), the
                // actors and the animated areas.
                let areas = crate::areas::of_scene(p, scene).len();
                let used = 1 + count("actors") + areas;
                let max = gc_studio::engine::ram::MAX_ACTORS;
                let text = format!(
                    "Actor slots: {used} of {max} (the player, {}, {}).",
                    model::count(count("actors"), "actor", "actors"),
                    model::count(areas, "animated area", "animated areas")
                );
                if used > max {
                    crate::theme::message(ui, crate::theme::Tone::Error, text);
                } else {
                    ui.weak(text);
                }
                if kind != "pointclick" {
                    let groups = &script_ui::GROUP_NAMES[1..];
                    if let Some(v) = script_ui::groups_form(ui, "The player's \"When the player is hit\" runs when it is touched by:", &scene["playerHitBy"], &["1", "2", "3"], groups) {
                        h.apply(model::update_scene(p, &sid, |s| s["playerHitBy"] = v.clone()), None);
                    }
                }
            });
            crate::theme::section(ui, "Scene variables", true, |ui| variables::locals(ui, h, su, &Owner::Scene(sid.clone()), &scene["variables"], "scene"));
            crate::theme::section(ui, "Scripts", true, |ui| script_ui::slots(ui, h, su, path, "", &SCENE_SLOTS, &at(None)));
            ui.separator();
            if crate::theme::danger(ui, "Delete scene").clicked() {
                match model::delete_scene(p, &sid) {
                    Ok(np) => {
                        h.apply(np, None);
                        return Some("Scene deleted.".into());
                    }
                    Err(e) => st.problem = Some(e),
                }
            }
        }
    }
    None
}

/// Scene kinds (scene.schema.json, type), as the inspector names them.
const KINDS: [(&str, &str); 4] = [
    ("topdown", "Walk around: the player moves with the D-pad"),
    ("platformer", "Platformer: the player runs, jumps with A and climbs"),
    ("pointclick", "Point and click: no player; taps and menus drive it"),
    ("shmup", "Shoot-'em-up: the player flies eight ways and fires with A"),
];

/// A kit: what it adds, its icon, a line about it and the whole story (its tooltip).
pub struct Kit {
    pub name: &'static str,
    pub glyph: &'static str,
    pub line: &'static str,
    pub about: &'static str,
}

/// The kits of the Add to the scene menu: pieces made of ordinary events and scripts.
fn kits(kind: &str) -> Vec<Kit> {
    let mut out = vec![
        Kit { name: "Pause menu", glyph: crate::icons::PAUSE_MENU, line: "Pause shows Resume, Restart level and Quit to title", about: "Pause opens a menu over the scene, with everything held still: Resume, Restart level and Quit to title. It goes in On entering the scene." },
        Kit { name: "Lives", glyph: crate::icons::LIVES, line: "Lives on the screen, lost on a hit, then Game over", about: "LIVES and the number at the top left; a hit calls the script Lose a life, which takes one and flashes the player (nothing takes another for a second), and at none goes to a Game over card, then the start. Makes the lives and the card if the game has none." },
        Kit { name: "Coin", glyph: crate::icons::COIN, line: "A coin to collect, counted on the screen", about: "A coin to collect: touching it counts it and prints COINS n at the top right, with a life every 100 in a game with lives. Coins come back each time the scene starts; Game settings' Collectables changes what one does. Click again for another; drag each where you want it." },
        Kit { name: "Checkpoint", glyph: crate::icons::CHECKPOINT, line: "Where the player comes back after a pit or hazard", about: "A trigger: entering it makes that the place the player comes back to after a pit or a hazard. Drag it where you want it." },
    ];
    if kind == "topdown" || kind == "platformer" {
        out.insert(2, Kit { name: "Energy", glyph: crate::icons::ENERGY, line: "An energy count, lost on a hit, instead of lives", about: "ENERGY and the number at the top left, 100 to start; a hit calls the script Lose energy, which takes 25 and flashes the player (nothing takes more for a second), and at none goes to a Game over card, then the start. A game has lives or energy. Makes the energy and the card if the game has none." });
        out.push(Kit { name: "Hazard", glyph: crate::icons::HAZARD, line: "Spikes, fire or water: touching it puts the player back", about: "A trigger to drag and size over something deadly: touching it puts the player back where it came into the scene (or at the last checkpoint), and takes a life, or energy, in a game that counts them." });
    }
    if kind == "topdown" || kind == "platformer" {
        out.splice(0..0, [
            Kit { name: "Character", glyph: crate::icons::PERSON, line: "Someone the player can talk to", about: "A character with a sprite of the game's, who says Hello! when the player walks up and presses A. Change what they say, and their sprite, in the inspector. Drag them where you want them." },
            Kit { name: "Door", glyph: crate::icons::DOOR, line: "A way to another scene", about: "A door: walking into it goes to another scene (the first other one; change it in the inspector), arriving by a door there if it has one. Drag it where you want it." },
        ]);
    }
    if kind == "topdown" {
        out.extend([
            Kit { name: "Sword", glyph: crate::icons::SWORD, line: "B swings a sword that hurts enemies", about: "B swings a sword: the script Swing the sword sends a slash the way the player faces. Enemies are hurt by it; the player is hurt by enemies only." },
            Kit { name: "Enemy", glyph: crate::icons::ENEMY, line: "A wandering slime with 3 health", about: "A slime that wanders, with 3 health: each slash of the sword takes one, and at none it goes. Its touch takes a life (the scene gets lives if it has none). Drag it where you want it." },
            Kit { name: "Key", glyph: crate::icons::KEY, line: "A key to pick up, for a locked door", about: "A key to pick up: KEYS and the number on the second row. Each opens one locked door. Drag it where you want it." },
            Kit { name: "Locked door", glyph: crate::icons::LOCK, line: "A door that needs a key", about: "A door that blocks the way until the player walks into it with a key, which it uses. Without one it says it's locked. Drag it where you want it." },
            Kit { name: "Heart", glyph: crate::icons::HEART, line: "Gives back a life", about: "A heart to pick up: it gives back a life, up to as many as the game starts with (the scene gets lives if it has none). Drag it where you want it." },
        ]);
    }
    if kind == "platformer" {
        out.push(Kit { name: "Pit", glyph: crate::icons::PIT, line: "Falling in puts the player back, and costs a life", about: "A trigger along the bottom of the scene: falling into it puts the player back where it came in (or at the last checkpoint), and takes a life in a game with lives. Leave gaps in the floor above it." });
    }
    out
}

/// The kits that put an actor in the scene: the ones Place an actor offers too.
pub const ACTOR_KITS: [&str; 6] = ["Character", "Enemy", "Key", "Locked door", "Heart", "Coin"];

/// The actor kits for a scene of `kind`, in the menu's order.
pub fn actor_kits(kind: &str) -> Vec<Kit> {
    kits(kind).into_iter().filter(|k| ACTOR_KITS.contains(&k.name)).collect()
}

/// Why the kit `name` is greyed in the scene, if it is.
pub fn kit_has(p: &Project, scene: &Value, name: &str) -> Option<&'static str> {
    match name {
        "Pause menu" => crate::template::has_pause_menu(scene).then_some("The scene has one: Pause is attached in On entering the scene."),
        "Lives" if crate::template::energy_var(p).is_some() => Some("The game counts energy instead: a game has lives or energy."),
        "Energy" if crate::template::lives_var(p).is_some() => Some("The game counts lives instead: a game has lives or energy."),
        "Lives" => crate::template::has_lives(p, scene).then_some("The scene has them: When the player is hit calls Lose a life."),
        "Energy" => crate::template::has_energy(p, scene).then_some("The scene has it: When the player is hit calls Lose energy."),
        "Sword" => crate::template::has_sword(p, scene).then_some("The scene has one: B is attached in On entering the scene."),
        "Pit" => crate::template::has_pit(scene).then_some("The scene has one: the Pit trigger along its bottom."),
        "Character" => model::sprites(p).iter().all(crate::areas::is_area).then_some("Add a sprite first: a character needs one."),
        _ => None,
    }
}

/// The game with the kit `name` put in scene `sid`, on free floor.
pub fn apply_kit(p: &Project, sid: &str, name: &str) -> Project {
    let (x, y) = model::free_spot(p, sid);
    match name {
        "Character" => match crate::template::add_character(p, sid, x, y) {
            Some((q, _)) => q,
            None => p.clone(), // no sprite: greyed, so not reached
        },
        "Door" => crate::template::add_door(p, sid, x - 8, y - 24).0,
        "Pause menu" => crate::template::add_pause_menu(p, sid),
        "Lives" => crate::template::add_lives(p, sid),
        "Energy" => crate::template::add_energy(p, sid),
        "Hazard" => crate::template::add_hazard(p, sid, x - 8, y - 8),
        "Coin" => crate::template::add_coin(p, sid, x, y),
        "Checkpoint" => crate::template::add_checkpoint(p, sid, x - 8, y - 24),
        "Sword" => crate::template::add_sword(p, sid),
        "Enemy" => crate::template::add_enemy(p, sid, x, y),
        "Key" => crate::template::add_key(p, sid, x, y),
        "Locked door" => crate::template::add_locked_door(p, sid, x, y),
        "Heart" => crate::template::add_heart(p, sid, x, y),
        _ => crate::template::add_pit(p, sid),
    }
}

/// Add to the scene: the kits, each with its icon and a line, greyed when the scene has it.
fn kits_menu(ui: &mut Ui, h: &mut History, p: &Project, sid: &str, scene: &Value, kind: &str) {
    let m = ui.menu_button((crate::theme::icon(crate::icons::PLUS), "Add to the scene"), |ui| {
        ui.set_width(330.0);
        for k in kits(kind) {
            if kit_row(ui, &k, kit_has(p, scene, k.name)).clicked() {
                h.apply(apply_kit(p, sid, k.name), None);
                ui.close();
            }
        }
    });
    m.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add to the scene"));
    crate::theme::hint(m.response, "Ready-made pieces: lives, coins, a sword, keys and doors...");
}

/// A kit in the menu: its icon, its name and its line; `has` says why it's greyed.
pub fn kit_row(ui: &mut Ui, k: &Kit, has: Option<&str>) -> egui::Response {
    let pal = crate::theme::palette(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), if has.is_some() { Sense::hover() } else { Sense::click() });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, has.is_none(), k.name));
    if r.hovered() && has.is_none() {
        ui.painter().rect_filled(rect, crate::theme::RADIUS, pal.hover);
    }
    let (text, weak) = if has.is_some() { (pal.weak, pal.weak.gamma_multiply(0.7)) } else { (pal.text, pal.weak) };
    let icon = FontId::new(20.0, egui::FontFamily::Name(crate::theme::ICONS.into()));
    ui.painter().text(rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, k.glyph, icon, if has.is_some() { weak } else { pal.accent });
    let semibold = FontId::new(crate::theme::size::BODY, egui::FontFamily::Name(crate::theme::SEMIBOLD.into()));
    ui.painter().text(rect.left_top() + vec2(38.0, 3.0), Align2::LEFT_TOP, k.name, semibold, text);
    let small = FontId::proportional(crate::theme::size::SMALL);
    let line = crate::picker::fit(ui, k.line, rect.width() - 42.0, &small);
    ui.painter().text(rect.left_top() + vec2(38.0, 20.0), Align2::LEFT_TOP, line, small, weak);
    match has {
        Some(why) => r.on_hover_text(why),
        None => r.on_hover_text(k.about),
    }
}

/// The scene's Print text and Menu events, in its scripts and its actors' scripts, the events
/// inside others included, in order: what the canvas shows over the scene. Not pause menus,
/// which show only while the game is paused.
pub fn printed(scene: &Value) -> Vec<&Value> {
    fn walk<'a>(list: &'a Value, out: &mut Vec<&'a Value>) {
        for e in list.as_array().into_iter().flatten() {
            if e["type"] == "text.print" || (e["type"] == "menu" && e["pause"] != true) {
                out.push(e);
            }
            for b in crate::events::bodies(e["type"].as_str().unwrap_or("")) {
                walk(&e[*b], out);
            }
        }
    }
    let mut out = vec![];
    for (_, s) in scene["scripts"].as_object().into_iter().flatten() {
        walk(s, &mut out);
    }
    for (_, a) in scene["actors"].as_object().into_iter().flatten() {
        for (_, s) in a["scripts"].as_object().into_iter().flatten() {
            walk(s, &mut out);
        }
    }
    out
}

/// A menu event's layout and its options' texts, as the compiler places them; None if it
/// doesn't fit (the event's form says why).
pub fn menu_layout(e: &Value) -> Option<(gc_studio::script::MenuLayout, Vec<String>)> {
    let texts: Vec<String> = e["options"].as_array()?.iter().map(|o| o.as_str().or(o["text"].as_str()).unwrap_or("").to_owned()).collect();
    if texts.len() < 2 {
        return None;
    }
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let column = e["column"].as_u64().map(|c| c as usize);
    let m = gc_studio::script::menu_place(&refs, column, e["row"].as_u64().unwrap_or(0) as usize, e["columns"].as_i64() == Some(2), e["spacing"].as_i64().unwrap_or(1) as usize).ok()?;
    Some((m, texts))
}
