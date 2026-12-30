//! One long-lived thread owns the models and the microphone. The UI talks to it with [`Req`]; it reports back with
//! `flowvoice://dictation` events.
//!
//! Keeping the models in a single thread means they are loaded once (on first use), never shared across threads, and
//! a dictation can be interrupted at any 20 ms boundary without locking the UI.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use flowvoice_core::{audio, Engine, Lang, Snapshot, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::history::History;
use crate::logic;
use crate::settings::Settings;

pub const EVENT: &str = "flowvoice://dictation";

/// What the UI is told, one event per change.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    /// `ready`, `models`, `listening`, `update`, `done` or `error`.
    pub phase: &'static str,
    pub lang: Option<String>,
    pub label: Option<String>,
    pub live: String,
    pub committed: String,
    pub eou: Option<f32>,
    /// Final text (after the processor) on `done`.
    pub text: Option<String>,
    /// `paste`, `typed`, `clipboard` or `none`.
    pub method: Option<String>,
    pub message: Option<String>,
    pub seconds: Option<f32>,
}

pub enum Req {
    Start { settings: Settings },
    Stop,
}

pub struct Worker {
    tx: Sender<Req>,
}

impl Worker {
    pub fn spawn(app: AppHandle, store: Store, history: Arc<Mutex<History>>) -> Worker {
        let (tx, rx) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("flowvoice-dictation".into())
            .spawn(move || run(app, store, history, rx));
        Worker { tx }
    }

    pub fn start(&self, settings: Settings) {
        let _ = self.tx.send(Req::Start { settings });
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Req::Stop);
    }
}

fn emit(app: &AppHandle, update: Update) {
    let _ = app.emit(EVENT, update);
}

fn run(app: AppHandle, store: Store, history: Arc<Mutex<History>>, rx: Receiver<Req>) {
    let mut engine: Option<Engine> = None;

    loop {
        let settings = match rx.recv() {
            Ok(Req::Start { settings }) => settings,
            Ok(Req::Stop) => continue,
            Err(_) => return,
        };

        // Models are loaded lazily and kept: a dictation should start instantly.
        if engine.is_none() {
            emit(&app, Update { phase: "models", message: Some("loading models".into()), ..Default::default() });
            match Engine::load(store.clone(), &Lang::ALL) {
                Ok(e) => {
                    engine = Some(e);
                    emit(&app, Update { phase: "ready", ..Default::default() });
                }
                Err(message) => {
                    emit(&app, Update { phase: "error", message: Some(message), ..Default::default() });
                    continue;
                }
            }
        }
        let Some(engine) = engine.as_mut() else { continue };

        engine.set_phrases(settings.phrases.clone());
        engine.set_score(settings.score);
        engine.set_title(if settings.context_bias { flowvoice_platform::focused_app() } else { None });

        let hint = match settings.lang.as_str() {
            "auto" => None,
            other => Lang::parse(other),
        };
        let mut dictation = match engine.dictate(hint) {
            Ok(d) => d,
            Err(message) => {
                emit(&app, Update { phase: "error", message: Some(message), ..Default::default() });
                continue;
            }
        };
        let mut mic = match audio::Mic::start() {
            Ok(m) => m,
            Err(message) => {
                emit(&app, Update { phase: "error", message: Some(message), ..Default::default() });
                continue;
            }
        };

        emit(&app, Update { phase: "listening", lang: hint.map(|l| l.code().to_string()), ..Default::default() });

        let started = std::time::Instant::now();
        let mut snapshot: Option<Snapshot> = None;
        let mut frame = Vec::with_capacity(audio::FRAME);
        let mut disconnected = false;

        'record: loop {
            match rx.try_recv() {
                Ok(Req::Stop) => break 'record,
                Ok(Req::Start { .. }) => {}
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break 'record;
                }
                Err(TryRecvError::Empty) => {}
            }
            frame.clear();
            let read = mic.read_frame(&mut frame).unwrap_or(0);
            if read == 0 {
                break;
            }
            if let Some(s) = dictation.push(&frame) {
                emit(&app, from_snapshot(&s, "update"));
                snapshot = Some(s);
            }
        }
        drop(mic);
        if disconnected {
            return;
        }

        if let Some(s) = dictation.finish() {
            emit(&app, from_snapshot(&s, "update"));
            snapshot = Some(s);
        }

        let seconds = started.elapsed().as_secs_f32();
        let raw = snapshot.as_ref().map(|s| s.committed.clone()).unwrap_or_default();
        finish(&app, &history, &settings, snapshot.as_ref().and_then(|s| s.lang), raw, seconds);
    }
}

fn from_snapshot(s: &Snapshot, phase: &'static str) -> Update {
    Update {
        phase,
        lang: s.lang.map(|l| l.code().to_string()),
        label: s.lang.map(|l| l.label().to_string()),
        live: s.live.clone(),
        committed: s.committed.clone(),
        eou: s.eou,
        ..Default::default()
    }
}

fn finish(
    app: &AppHandle,
    history: &Arc<Mutex<History>>,
    settings: &Settings,
    lang: Option<Lang>,
    raw: String,
    seconds: f32,
) {
    // One look at the focused window decides the processor and labels the history row: shells and editors get the
    // exact words, everything else is refined.
    let focused = if settings.context_bias || settings.route_by_app {
        flowvoice_platform::focused_app()
    } else {
        None
    };
    let text = logic::processor(settings, focused.as_deref()).process(&raw);

    let (method, message) = if text.trim().is_empty() {
        ("none".to_string(), Some("nothing heard".to_string()))
    } else {
        match flowvoice_platform::insert(&text, settings.typing, settings.restore_clipboard) {
            Ok(method) => (method.as_str().to_string(), None),
            Err(message) => ("none".to_string(), Some(message)),
        }
    };

    let lang_code = lang.map_or_else(|| "auto".to_string(), |l| l.code().to_string());
    if !text.trim().is_empty() {
        let entry = logic::entry(settings, lang, raw, text.clone(), seconds, now_secs(), focused.clone(), &method);
        let mut history = history.lock().unwrap();
        history.set_limit(settings.history_limit);
        history.push(entry);
    }

    emit(
        app,
        Update {
            phase: "done",
            lang: Some(lang_code),
            live: text.clone(),
            committed: text.clone(),
            text: Some(text),
            method: Some(method),
            message,
            seconds: Some(seconds),
            ..Default::default()
        },
    );
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}