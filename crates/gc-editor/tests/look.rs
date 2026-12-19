//! The design system (phase 14 milestone 2): the main views and the
//! shared widgets in the dark and light themes, kept as snapshots in tests/snapshots so a
//! change that moves pixels is seen (`UPDATE_SNAPSHOTS=1` accepts it; compared on Windows
//! only, `snapshot`); and the View menu
//! changing the theme and the size.

use std::path::Path;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::theme::{self, Choice, Tone};
use gc_editor::{icons, model};

/// Compare the window with its snapshot, on Windows, where the snapshots were taken. Elsewhere
/// the view is still drawn (Linux's CI draws with Mesa's software Vulkan), but the scaled
/// pixel art is sampled differently, so the pixels aren't compared.
fn snapshot<S>(h: &mut Harness<'_, S>, name: String) {
    if cfg!(windows) {
        h.snapshot(name);
    } else {
        let _ = h.try_snapshot(name);
    }
}

fn example() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

fn app(choice: Choice) -> Harness<'static, App> {
    app_of(choice, example())
}

fn app_of(choice: Choice, dir: std::path::PathBuf) -> Harness<'static, App> {
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(move |_| {
        let mut a = App::new(Some(dir));
        a.without_speakers();
        a.without_dumps(); // the toolbar says "BIOS: open" on every machine
        a.set_look(choice, 1.0);
        a
    });
    built(&mut h);
    h
}

/// Wait for the build (on its own thread), so the status bar is the same in every picture.
fn built(h: &mut Harness<'static, App>) {
    for _ in 0..300 {
        h.step();
        if h.state().build_result().is_some() && !h.state().building() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(h.state().build_result().is_some(), "built");
    h.run();
}

/// The world, a scene, a sprite, Game settings and a dialog. One harness a test: kittest
/// keeps one set of snapshot results to each.
fn views(choice: Choice, name: &str) {
    {
        let mut h = app(choice);
        assert_eq!(h.ctx.theme() == egui::Theme::Dark, choice == Choice::Dark);
        snapshot(&mut h, format!("world-{name}"));
        h.get_by_label("File").click();
        h.run();
        snapshot(&mut h, format!("file-menu-{name}"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.get_all_by_label("Room").next().unwrap().click();
        h.run();
        snapshot(&mut h, format!("scene-{name}"));
        h.get_all_by_label("Hero").next().unwrap().click();
        h.run();
        snapshot(&mut h, format!("sprite-{name}"));
        h.get_by_label("Game settings").click();
        h.run();
        snapshot(&mut h, format!("settings-{name}"));
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("New game...").click();
        h.run();
        snapshot(&mut h, format!("dialog-{name}"));
    }
}

#[test]
fn the_main_views_dark() {
    views(Choice::Dark, "dark");
}

#[test]
fn the_main_views_light() {
    views(Choice::Light, "light");
}

/// The status bar's problem count, the problems panel and an error notice: Export with a
/// script that moves an actor who isn't there.
fn feedback(choice: Choice, name: &str) {
    // The folder is the game's name in the title: the same in every run.
    let base = std::env::temp_dir().join(format!("gcstudio-look-feedback-{name}-{}", std::process::id()));
    let dir = base.join("demo");
    let _ = std::fs::remove_dir_all(&base);
    let mut p = gc_editor::project::read_folder(&example()).unwrap();
    let mut room: serde_json::Value = p.read_json("scenes/room.json").unwrap();
    room["actors"]["a_old_man"]["scripts"]["interact"][3]["then"][1]["actor"] = "a_nobody".into();
    p = p.with_json("scenes/room.json", &room);
    gc_editor::project::save_to_folder(&dir, &p, None).unwrap();
    {
        let mut h = app_of(choice, dir.clone());
        h.state_mut().export();
        h.run();
        assert!(h.state().problems_open());
        snapshot(&mut h, format!("problems-{name}"));
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn feedback_dark() {
    feedback(Choice::Dark, "dark");
}

#[test]
fn feedback_light() {
    feedback(Choice::Light, "light");
}

/// The start screen, its Recent list from a config of the test's own: the example (a path
/// relative to the crate, so no one's own folders are in the picture) and a folder that's gone.
fn start_screen(choice: Choice, name: &str) {
    let file = std::env::temp_dir().join(format!("gcstudio-look-start-{name}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut c = gc_editor::config::Config::read(&file);
    let now = gc_editor::recovery::now();
    c.recent = vec![
        gc_editor::config::Recent { dir: "../../examples/demo".into(), opened: now - 3 * 3600 },
        gc_editor::config::Recent { dir: "C:/games/Lost quest".into(), opened: now - 2 * 86400 },
        gc_editor::config::Recent {
            dir: "D:/Somewhere/Projects/Game.com/Old things kept for later/Experiments from last year/The very long game".into(),
            opened: now - 40 * 86400,
        },
    ];
    c.save();
    {
        let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(move |_| {
            let mut a = App::new(None);
            a.without_speakers();
            a.without_dumps();
            a.use_config(file);
            a.set_look(choice, 1.0);
            a
        });
        h.run();
        assert!(h.state().is_home());
        snapshot(&mut h, format!("start-{name}"));
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("About GC COMplete Studio").click();
        h.run();
        snapshot(&mut h, format!("about-{name}"));
    }
}

#[test]
fn the_start_screen_dark() {
    start_screen(Choice::Dark, "dark");
}

#[test]
fn the_start_screen_light() {
    start_screen(Choice::Light, "light");
}

/// Every shared widget of `theme.rs`, in one picture.
fn widgets(choice: Choice, name: &str) {
    {
        let mut first = true;
        let mut seg = 1;
        let mut h = Harness::builder().with_size((520.0, 520.0)).with_max_steps(16).wgpu().build_ui(move |ui| {
            if std::mem::take(&mut first) {
                theme::install(ui.ctx());
                theme::apply(ui.ctx(), choice, 1.0);
            }
            ui.heading("A heading");
            ui.label("Body text, and a hint after it.");
            ui.weak("A hint, weak.");
            ui.horizontal(|ui| {
                theme::primary(ui, "Create");
                let _ = ui.button("Cancel");
                theme::danger(ui, "Delete scene");
                theme::quiet(ui, "Quiet");
                theme::icon_button(ui, icons::GEAR, "Preferences");
            });
            ui.horizontal(|ui| {
                theme::primary_icon(ui, icons::PLAY, "Play");
                theme::icon_text(ui, icons::STOP, "Stop");
                ui.add_enabled(false, egui::Button::new("Disabled"));
            });
            theme::segmented(ui, &mut seg, &[(0, "Select", ""), (1, "Walls", ""), (2, "Door", ""), (3, "Touch", "")]);
            theme::section(ui, "A section", true, |ui| {
                theme::row(ui, "Name", |ui| ui.text_edit_singleline(&mut "Room".to_owned()));
                theme::row(ui, "Speed", |ui| ui.add(egui::DragValue::new(&mut 3)));
                ui.checkbox(&mut true, "A ticked box");
                let _ = ui.selectable_label(true, "Selected");
            });
            theme::group_label(ui, "Scenes");
            for tone in [Tone::Info, Tone::Warning, Tone::Error, Tone::Done] {
                theme::message(ui, tone, format!("A message: {tone:?}"));
            }
            theme::empty_state(ui, icons::MUSIC, "No music yet", "Click + Music to write a tune.");
        });
        h.run();
        snapshot(&mut h, format!("widgets-{name}"));
    }
}

#[test]
fn the_shared_widgets_dark() {
    widgets(Choice::Dark, "dark");
}

#[test]
fn the_shared_widgets_light() {
    widgets(Choice::Light, "light");
}

#[test]
fn the_view_menu_changes_the_theme_and_the_size() {
    let mut h = app(Choice::Dark);
    assert_eq!(h.ctx.theme(), egui::Theme::Dark);
    for (submenu, item) in [("Theme", "Light"), ("Size", "125%")] {
        h.get_by_label("View").click();
        h.run();
        h.get_by_label(submenu).hover();
        h.run();
        h.get_by_label(item).click();
        h.run();
    }
    assert_eq!(h.state().look(), (Choice::Light, 1.25));
    assert_eq!(h.ctx.theme(), egui::Theme::Light, "the light theme is in use");
    assert_eq!(h.ctx.zoom_factor(), 1.25);
    // The editor still works at that size: a scene opens.
    h.get_all_by_label("Room").next().unwrap().click();
    h.run();
    assert!(h.state().view().starts_with("scene:"));
    assert!(model::scene_by_id(h.state().project(), "sc_room").is_some());
}

/// The command palette with a few letters typed, and the Keyboard shortcuts sheet.
fn keyboard(choice: Choice, name: &str) {
    {
        let mut h = app(choice);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
        h.run();
        h.event(egui::Event::Text("ro".into()));
        h.run();
        snapshot(&mut h, format!("palette-{name}"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Slash);
        h.run();
        snapshot(&mut h, format!("shortcuts-{name}"));
    }
}

#[test]
fn the_keyboard_dark() {
    keyboard(Choice::Dark, "dark");
}

#[test]
fn the_keyboard_light() {
    keyboard(Choice::Light, "light");
}

/// The scene view (phase 14 milestone 6): its Add to the scene menu and an actor's inspector.
fn scene_view(choice: Choice, name: &str) {
    {
        let mut h = app(choice);
        h.get_all_by_label("Room").next().unwrap().click();
        h.run();
        h.get_by_label("Add to the scene").click();
        h.run();
        snapshot(&mut h, format!("kits-{name}"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.state_mut().scene_ui_mut().unwrap().sel = Some(gc_editor::scene::Sel::Actor("a_old_man".into()));
        h.run();
        snapshot(&mut h, format!("actor-{name}"));
    }
}

/// A scene at 1280 by 720 and 150%, the smallest the editor is meant for.
fn scene_small(choice: Choice, name: &str) {
    {
        let dir = example();
        let mut h = Harness::builder().with_size((1280.0 / 1.5, 720.0 / 1.5)).with_pixels_per_point(1.5).with_max_steps(16).wgpu().build_eframe(move |_| {
            let mut a = App::new(Some(dir));
            a.without_speakers();
            a.without_dumps();
            a.set_look(choice, 1.0);
            a
        });
        built(&mut h);
        h.get_all_by_label("Room").next().unwrap().click();
        h.run();
        snapshot(&mut h, format!("scene-150-{name}"));
    }
}

#[test]
fn the_scene_view_dark() {
    scene_view(Choice::Dark, "dark");
}

#[test]
fn the_scene_view_light() {
    scene_view(Choice::Light, "light");
}

#[test]
fn a_scene_at_150_percent_dark() {
    scene_small(Choice::Dark, "dark");
}

#[test]
fn a_scene_at_150_percent_light() {
    scene_small(Choice::Light, "light");
}

/// The drawing views (phase 14 milestone 7): a sprite's frame in Draw, with the tool palette
/// and the Transform menu open, and a background.
fn drawing(choice: Choice, name: &str) {
    {
        let mut h = app(choice);
        h.get_all_by_label("Hero").next().unwrap().click();
        h.run();
        h.get_by_label("Draw").click();
        h.run();
        snapshot(&mut h, format!("sprite-draw-{name}"));
        h.get_by_label("Transform").click();
        h.run();
        snapshot(&mut h, format!("transform-{name}"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.get_all_by_label("Garden").last().unwrap().click(); // the background
        h.run();
        snapshot(&mut h, format!("background-{name}"));
    }
}

#[test]
fn the_drawing_views_dark() {
    drawing(Choice::Dark, "dark");
}

#[test]
fn the_drawing_views_light() {
    drawing(Choice::Light, "light");
}

/// A sprite's frame in Draw at 1280 by 720 and 150%.
fn drawing_small(choice: Choice, name: &str) {
    {
        let dir = example();
        let mut h = Harness::builder().with_size((1280.0 / 1.5, 720.0 / 1.5)).with_pixels_per_point(1.5).with_max_steps(16).wgpu().build_eframe(move |_| {
            let mut a = App::new(Some(dir));
            a.without_speakers();
            a.without_dumps();
            a.set_look(choice, 1.0);
            a
        });
        built(&mut h);
        // Below the sidebar's fold at this size.
        h.get_all_by_label("Hero").next().unwrap().scroll_to_me();
        h.run();
        h.get_all_by_label("Hero").next().unwrap().click();
        h.run();
        h.get_by_label("Draw").click();
        h.run();
        snapshot(&mut h, format!("sprite-draw-150-{name}"));
    }
}

#[test]
fn drawing_at_150_percent_dark() {
    drawing_small(Choice::Dark, "dark");
}

#[test]
fn drawing_at_150_percent_light() {
    drawing_small(Choice::Light, "light");
}

/// Music in the piano roll, Variables, and Play paused (milestone 8).
fn more_views(choice: Choice, name: &str) {
    {
        let mut h = app(choice);
        h.get_by_label("New music").click();
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        h.get_by_label("Piano roll").click();
        h.run_steps(4); // past the pause before a build
        built(&mut h);
        snapshot(&mut h, format!("music-{name}"));
        h.get_all_by_label("Variables").next().unwrap().click();
        h.run_steps(4);
        built(&mut h);
        snapshot(&mut h, format!("variables-{name}"));
        h.get_by_label("Play").click();
        for _ in 0..40 {
            h.step();
        }
        h.get_by_label("Pause").click();
        h.step();
        h.step();
        snapshot(&mut h, format!("play-{name}"));
        h.get_by_label("Stop").click();
        h.run();
        h.get_by_label("New sprite").click();
        h.run();
        snapshot(&mut h, format!("new-sprite-{name}"));
    }
}

#[test]
fn more_views_dark() {
    more_views(Choice::Dark, "dark");
}

#[test]
fn more_views_light() {
    more_views(Choice::Light, "light");
}
