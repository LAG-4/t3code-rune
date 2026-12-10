//! T3 Code's desktop client on Rune.

mod app;
mod fixtures;
mod theme;
mod ui;

use app::App;
use rune::{AppSpec, Key, KeyEvent, Tx};

fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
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
    rune::run(AppSpec::<App> {
        min_size: Some((920.0, 620.0)),
        setup: Some(|s: &mut App, waker| s.setup(waker)),
        poll: Some(|s: &mut App, _time: f64, tx: &mut Tx| s.poll(tx)),
        on_key: Some(on_key),
        scenes: &[
            ("connect", |s: &mut App| s.scene_connect()),
            ("home", |s: &mut App| s.scene_home()),
            ("new-thread", |s: &mut App| s.scene_new_thread()),
            ("add-project", |s: &mut App| s.scene_add_project()),
            ("thread", |s: &mut App| s.scene_thread()),
            ("thread-menu", |s: &mut App| s.scene_thread_menu()),
            ("thread-diff", |s: &mut App| s.scene_thread_diff()),
            ("palette", |s: &mut App| s.scene_palette()),
        ],
        ..AppSpec::new("T3 Code", (1280.0, 840.0), App::new, ui::view)
    });
}
