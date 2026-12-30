//! Tauri commands: the whole surface the UI can call.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use flowvoice_core::{Lang, Store};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::history::{Entry, History};
use crate::logic::{self, AppInfo, ModelRow};
use crate::settings::Settings;
use crate::{dictation::Worker, window};

pub struct AppState {
    pub store: Store,
    pub dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub history: Arc<Mutex<History>>,
    pub worker: Mutex<Worker>,
    pub recording: AtomicBool,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn set_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    {
        let mut guard = state.settings.lock().unwrap();
        *guard = settings.clone();
    }
    settings.save(&state.dir)?;
    state.history.lock().unwrap().set_limit(settings.history_limit);
    app.global_shortcut().unregister_all().map_err(|e| e.to_string())?;
    if let Ok(shortcut) = settings.hotkey.parse::<tauri_plugin_global_shortcut::Shortcut>() {
        app.global_shortcut().register(shortcut).map_err(|e| format!("cannot register {}: {e}", settings.hotkey))?;
    }
    Ok(settings)
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    logic::app_info(
        &state.store,
        &state.dir,
        env!("CARGO_PKG_VERSION"),
        &format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        flowvoice_platform::caps(),
    )
}

#[tauri::command]
pub fn models(state: State<'_, AppState>) -> Vec<ModelRow> {
    logic::model_rows(&state.store)
}

#[tauri::command]
pub fn download_models(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    fetch_models(app, state.store.clone(), false);
    Ok(())
}

/// Provision the models in the background: English and Bengali, always both.
///
/// Called when the Models tab asks for it, and on startup so a fresh install becomes usable without a detour
/// through the settings UI. Progress goes to `flowvoice://models`.
pub fn fetch_models(app: AppHandle, store: Store, automatic: bool) {
    std::thread::spawn(move || {
        let missing = store.missing(&Lang::ALL);
        if missing.is_empty() {
            let _ = app.emit("flowvoice://models", serde_json::json!({ "finished": true, "auto": automatic }));
            return;
        }
        let _ = app.emit(
            "flowvoice://models",
            serde_json::json!({ "started": true, "auto": automatic, "count": missing.len() }),
        );
        let mut failed: Option<String> = None;
        let result = store.ensure_with(&Lang::ALL, |asset, done| {
            let _ = app.emit(
                "flowvoice://models",
                serde_json::json!({ "file": asset.file, "done": done, "auto": automatic }),
            );
        });
        if let Err(error) = result {
            failed = Some(error);
        }
        let _ = app.emit(
            "flowvoice://models",
            serde_json::json!({ "finished": true, "auto": automatic, "error": failed }),
        );
    });
}

#[tauri::command]
pub fn start_dictation(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.recording.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let settings = state.settings();
    window::show_widget(&app);
    state.worker.lock().unwrap().start(settings);
    Ok(())
}

#[tauri::command]
pub fn stop_dictation(app: AppHandle, state: State<'_, AppState>) {
    state.recording.store(false, Ordering::SeqCst);
    state.worker.lock().unwrap().stop();
    if state.settings().hide_widget_when_idle {
        // Let the final text land in the widget before hiding it.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(900));
            window::hide_widget(&app);
        });
    }
}

#[tauri::command]
pub fn insert_text(state: State<'_, AppState>, text: String) -> Result<String, String> {
    let settings = state.settings();
    flowvoice_platform::insert(&text, settings.typing, settings.restore_clipboard).map(|m| m.as_str().to_string())
}

#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    flowvoice_platform::copy(&text)
}

#[tauri::command]
pub fn focused_app() -> Option<String> {
    flowvoice_platform::focused_app()
}

#[tauri::command]
pub fn history(state: State<'_, AppState>) -> Vec<Entry> {
    state.history.lock().unwrap().entries.clone()
}

#[tauri::command]
pub fn history_clear(state: State<'_, AppState>) {
    state.history.lock().unwrap().clear();
}

#[tauri::command]
pub fn history_delete(state: State<'_, AppState>, id: String) {
    state.history.lock().unwrap().remove(&id);
}

#[tauri::command]
pub fn show_main(app: AppHandle) {
    window::show_main(&app);
}

#[tauri::command]
pub fn hide_main(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn show_widget(app: AppHandle) {
    window::show_widget(&app);
}

#[tauri::command]
pub fn hide_widget(app: AppHandle) {
    window::hide_widget(&app);
}

#[tauri::command]
pub fn models_dir(state: State<'_, AppState>) -> String {
    state.store.dir().display().to_string()
}