//! FlowVoice desktop: Tauri 2 shell around `flowvoice-core`.

pub mod commands;
pub mod dictation;
pub mod history;
pub mod logic;
pub mod settings;
pub mod window;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use commands::AppState;
use dictation::Worker;
use history::History;
use settings::Settings;

pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| on_hotkey(app, event.state()))
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = handle.path().app_config_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            let settings = Settings::load(&dir);
            let store = flowvoice_core::Store::new(flowvoice_core::Store::default_dir());
            let history = Arc::new(Mutex::new(History::load(history::data_path(&dir), settings.history_limit)));
            let worker = Worker::spawn(handle.clone(), store.clone(), history.clone());

            app.manage(AppState {
                store,
                dir,
                settings: Mutex::new(settings.clone()),
                history,
                worker: Mutex::new(worker),
                recording: std::sync::atomic::AtomicBool::new(false),
            });

            if let Ok(shortcut) = settings.hotkey.parse::<tauri_plugin_global_shortcut::Shortcut>() {
                if let Err(e) = app.global_shortcut().register(shortcut) {
                    eprintln!("flowvoice: cannot register {}: {e}", settings.hotkey);
                }
            }
            build_tray(app)?;
            window::hide_widget(&handle);

            // A fresh install should not need to visit the Models tab: English and Bengali arrive in the
            // background (a no-op when they are already there), and the UI shows the progress.
            commands::fetch_models(handle.clone(), app.state::<AppState>().store.clone(), true);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window keeps FlowVoice alive in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            commands::app_info,
            commands::models,
            commands::download_models,
            commands::start_dictation,
            commands::stop_dictation,
            commands::insert_text,
            commands::copy_text,
            commands::focused_app,
            commands::history,
            commands::history_clear,
            commands::history_delete,
            commands::show_main,
            commands::hide_main,
            commands::show_widget,
            commands::hide_widget,
            commands::models_dir,
        ])
        .run(tauri::generate_context!())
        .expect("flowvoice: cannot start the desktop app");
}

fn on_hotkey(app: &AppHandle, key_state: ShortcutState) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let settings = state.settings();
    let recording = state.recording.load(Ordering::SeqCst);
    match logic::hotkey_action(&settings.hotkey_mode, key_state, recording) {
        logic::Action::Start => start(app),
        logic::Action::Stop => stop(app),
        logic::Action::Nothing => {}
    }
}

fn start(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    if state.recording.swap(true, Ordering::SeqCst) {
        return;
    }
    window::show_widget(app);
    state.worker.lock().unwrap().start(state.settings());
}

fn stop(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    state.recording.store(false, Ordering::SeqCst);
    state.worker.lock().unwrap().stop();
    if state.settings().hide_widget_when_idle {
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(900));
            window::hide_widget(&handle);
        });
    }
}

fn build_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open FlowVoice", true, None::<&str>)?;
    let dictate = MenuItem::with_id(app, "dictate", "Start dictation", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &dictate, &quit])?;

    let mut builder = TrayIconBuilder::with_id("flowvoice")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::show_main(app),
            "dictate" => start(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}