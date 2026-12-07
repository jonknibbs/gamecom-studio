//! The design system (docs/polish-plan.md §5, phase 14 milestone 2): the main views and the
//! shared widgets in the dark and light themes, kept as snapshots in tests/snapshots so a
//! change that moves pixels is seen (`UPDATE_SNAPSHOTS=1` accepts it); and the View menu
//! changing the theme and the size.

use std::path::Path;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gc_editor::app::App;
use gc_editor::theme::{self, Choice, Tone};
use gc_editor::{icons, model};

fn example() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo")
}

fn app(choice: Choice) -> Harness<'static, App> {
    let mut h = Harness::builder().with_size((1200.0, 800.0)).with_max_steps(16).wgpu().build_eframe(move |_| {
        let mut a = App::new(Some(example()));
        a.without_speakers();
        a.set_look(choice, 1.0);
        a
    });
    h.run();
    h
}

/// The world, a scene, a sprite, Game settings and a dialog. One harness a test: kittest
/// keeps one set of snapshot results to each.
fn views(choice: Choice, name: &str) {
    {
        let mut h = app(choice);
        assert_eq!(h.ctx.theme() == egui::Theme::Dark, choice == Choice::Dark);
        h.snapshot(format!("world-{name}"));
        h.get_by_label("File").click();
        h.run();
        h.snapshot(format!("file-menu-{name}"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.get_all_by_label("Room").next().unwrap().click();
        h.run();
        h.snapshot(format!("scene-{name}"));
        h.get_all_by_label("Hero").next().unwrap().click();
        h.run();
        h.snapshot(format!("sprite-{name}"));
        h.get_by_label("Game settings").click();
        h.run();
        h.snapshot(format!("settings-{name}"));
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("New game...").click();
        h.run();
        h.snapshot(format!("dialog-{name}"));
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
            a.use_config(file);
            a.set_look(choice, 1.0);
            a
        });
        h.run();
        assert!(h.state().is_home());
        h.snapshot(format!("start-{name}"));
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("About Game.com Studio").click();
        h.run();
        h.snapshot(format!("about-{name}"));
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
            theme::segmented(ui, &mut seg, &[(0, "Select"), (1, "Walls"), (2, "Door"), (3, "Touch")]);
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
        h.snapshot(format!("widgets-{name}"));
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
