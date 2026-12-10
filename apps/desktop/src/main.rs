//! T3 Code's desktop client on Rune.

mod app;
mod fixtures;
mod icons;
mod model_picker;
mod theme;
mod ui;

use app::App;
use rune::{AppSpec, Key, KeyEvent, Tx};

fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    if app.model_picker.is_some() {
        for digit in 1..=9 {
            if event.is_command(char::from_digit(digit, 10).unwrap_or('0')) {
                if let Some(picker) = &mut app.model_picker {
                    picker.highlighted = digit as usize - 1;
                }
                app.choose_highlighted_model();
                return true;
            }
        }
        if event.key != Key::Escape
            && (tx.focused() != Some("model-search") && !tx.focus_within("model-list")
                || event.key == Key::Enter
                    && tx
                        .focused()
                        .is_some_and(|key| key.starts_with("model-favorite-")))
        {
            return false;
        }
        match event.key {
            Key::Escape => {
                if let Some(picker) = &mut app.model_picker {
                    if picker.option_menu.take().is_some() {
                        return true;
                    }
                }
                app.model_picker = None;
                tx.focus("model-trigger", false);
                return true;
            }
            Key::Up => {
                app.move_model_highlight(-1);
                return true;
            }
            Key::Down => {
                app.move_model_highlight(1);
                return true;
            }
            Key::Enter => {
                app.choose_highlighted_model();
                return true;
            }
            _ => {}
        }
    }
    if event.is_command('k') {
        app.open_palette();
        tx.focus("palette-input", false);
        return true;
    }
    if app.palette_open {
        match event.key {
            Key::Escape => {
                app.close_palette();
                return true;
            }
            Key::Up => {
                app.move_palette(-1);
                return true;
            }
            Key::Down => {
                app.move_palette(1);
                return true;
            }
            Key::Enter => {
                app.run_palette_selection();
                return true;
            }
            _ => {}
        }
    }
    match event.key {
        Key::Escape if app.thread_menu => {
            app.close_thread_menu();
            true
        }
        Key::Escape if app.add_project.is_some() => {
            app.cancel_add_project();
            true
        }
        Key::Escape if app.new_thread.is_some() => {
            app.cancel_new_thread();
            true
        }
        Key::Escape if app.selected.is_some() => {
            app.go_home();
            true
        }
        Key::Escape if app.show_connect && app.shell.is_some() => {
            app.show_connect = false;
            true
        }
        _ => false,
    }
}

fn main() {
    rune::App::new(AppSpec::<App> {
        min_size: Some((920.0, 620.0)),
        setup: Some(|s: &mut App, waker| s.setup(waker)),
        poll: Some(|s: &mut App, _time: f64, tx: &mut Tx| s.poll(tx)),
        on_key: Some(on_key),
        scenes: &[
            ("launch-demo", |s: &mut App| s.scene_launch_demo()),
            ("connect", |s: &mut App| s.scene_connect()),
            ("home", |s: &mut App| s.scene_home()),
            ("new-thread", |s: &mut App| s.scene_new_thread()),
            ("add-project", |s: &mut App| s.scene_add_project()),
            ("thread", |s: &mut App| s.scene_thread()),
            ("long-thread", |s: &mut App| s.scene_long_thread()),
            ("thread-menu", |s: &mut App| s.scene_thread_menu()),
            ("thread-diff", |s: &mut App| s.scene_thread_diff()),
            ("model-picker", |s: &mut App| {
                s.scene_thread();
                s.open_model_picker();
            }),
            ("palette", |s: &mut App| s.scene_palette()),
        ],
        ..AppSpec::new("Rune Client", (1280.0, 840.0), App::new, ui::view)
    })
    .on_key_capture(|app, event, tx| {
        if app.model_picker.is_some() {
            on_key(app, event, tx)
        } else {
            false
        }
    })
    .tab_visits_controls(true)
    .run();
}
