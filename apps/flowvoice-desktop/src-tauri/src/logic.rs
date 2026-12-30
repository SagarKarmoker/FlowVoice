//! The desktop app's decisions, separated from the Tauri plumbing so they can be tested without a window server.
//!
//! Everything here is pure: given settings and state, what should happen. `commands.rs` and `lib.rs` do the effects.

use flowvoice_core::store::size_label;
use flowvoice_core::{Lang, Store};
use flowvoice_platform::Caps;
use flowvoice_refine::Mode;
use serde::Serialize;
use tauri_plugin_global_shortcut::ShortcutState;

use crate::history::Entry;
use crate::settings::Settings;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRow {
    pub file: String,
    pub size: String,
    pub present: bool,
    pub url: String,
    /// Which languages it serves: `"en"`, `"bn"` or `"shared"`.
    pub role: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LangInfo {
    pub code: String,
    pub label: String,
    pub pack: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
    pub models_dir: String,
    pub config_dir: String,
    pub ready: bool,
    pub langs: Vec<LangInfo>,
    pub caps: Caps,
}

/// The Models tab: one row per needed file, with its size and what it serves.
pub fn model_rows(store: &Store) -> Vec<ModelRow> {
    Store::needed(&Lang::ALL)
        .into_iter()
        .map(|asset| {
            let path = store.path(asset.file);
            let role = Lang::ALL
                .iter()
                .find(|lang| lang.asset() == asset)
                .map_or_else(|| "shared".to_string(), |lang| lang.code().to_string());
            ModelRow {
                file: asset.file.to_string(),
                size: size_label(&path),
                present: path.exists(),
                url: asset.url(),
                role,
            }
        })
        .collect()
}

/// The About tab.
pub fn app_info(
    store: &Store,
    config_dir: &std::path::Path,
    version: &str,
    platform: &str,
    caps: Caps,
) -> AppInfo {
    AppInfo {
        version: version.to_string(),
        platform: platform.to_string(),
        models_dir: store.dir().display().to_string(),
        config_dir: config_dir.display().to_string(),
        ready: store.is_ready(&Lang::ALL),
        langs: Lang::ALL
            .iter()
            .map(|lang| LangInfo { code: lang.code().into(), label: lang.label().into(), pack: lang.pack().into() })
            .collect(),
        caps,
    }
}

/// Where the floating widget goes: bottom-centre of the primary monitor, 96 logical pixels above the bottom edge.
pub fn widget_position(
    monitor_position: (i32, i32),
    monitor_size: (u32, u32),
    scale: f64,
    widget: (i32, i32),
) -> (i32, i32) {
    let (mx, my) = monitor_position;
    let (width, height) = (monitor_size.0 as i32, monitor_size.1 as i32);
    let x = mx + (width - widget.0) / 2;
    let y = my + height - widget.1 - (96.0 * scale) as i32;
    (x, y)
}

/// What a hotkey event should do, given the mode and whether a dictation is running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Nothing,
}

pub fn hotkey_action(mode: &str, state: ShortcutState, recording: bool) -> Action {
    match (mode, state) {
        // Hold to talk: down starts, up inserts.
        ("toggle", ShortcutState::Pressed) if recording => Action::Stop,
        ("toggle", ShortcutState::Pressed) => Action::Start,
        ("toggle", ShortcutState::Released) => Action::Nothing,
        (_, ShortcutState::Pressed) if !recording => Action::Start,
        (_, ShortcutState::Pressed) => Action::Nothing,
        (_, ShortcutState::Released) if recording => Action::Stop,
        (_, ShortcutState::Released) => Action::Nothing,
    }
}

/// The dictionary and mode turned into a processor.
pub fn processor(settings: &Settings) -> flowvoice_refine::Processor {
    flowvoice_refine::Processor::new(Mode::parse(&settings.mode))
        .with_replacements(settings.replacements.clone())
}

/// A finished dictation, as the History tab stores it.
pub fn entry(
    settings: &Settings,
    lang: Option<Lang>,
    raw: String,
    text: String,
    seconds: f32,
    at: u64,
    app: Option<String>,
    method: &str,
) -> Entry {
    Entry {
        id: format!("{at}-{}", text.len()),
        text,
        raw,
        lang: lang.map_or_else(|| "auto".to_string(), |lang| lang.code().to_string()),
        mode: Mode::parse(&settings.mode).as_str().to_string(),
        seconds,
        at,
        app,
        method: method.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flowvoice_core::store::{LID, PARA, VAD};

    fn temp_store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("flowvoice-logic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn model_rows_name_the_language_of_each_pack() {
        let store = temp_store("rows");
        std::fs::create_dir_all(store.dir()).unwrap();
        std::fs::write(store.asr_path(Lang::En), vec![0u8; 1024]).unwrap();
        let rows = model_rows(&store);
        assert_eq!(rows.len(), 5);
        let en = rows.iter().find(|row| row.file == Lang::En.asset().file).unwrap();
        assert_eq!(en.role, "en");
        assert!(en.present);
        assert_eq!(en.size, "0.0 MiB");
        assert!(en.url.ends_with("en-ru-uk.tzf.gz"));

        let bn = rows.iter().find(|row| row.file == Lang::Bn.asset().file).unwrap();
        assert_eq!(bn.role, "bn");
        assert!(!bn.present);
        assert_eq!(bn.size, "-");

        for shared in [VAD, LID, PARA] {
            let row = rows.iter().find(|row| row.file == shared.file).unwrap();
            assert_eq!(row.role, "shared");
        }
        let _ = std::fs::remove_dir_all(store.dir());
    }

    #[test]
    fn app_info_describes_the_machine() {
        let store = temp_store("info");
        let caps = Caps::default();
        let info = app_info(&store, &std::path::Path::new("/config"), "0.1.0", "linux x86_64", caps);
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.platform, "linux x86_64");
        assert_eq!(info.config_dir, "/config");
        assert!(!info.ready);
        assert_eq!(info.langs.len(), 2);
        assert_eq!(info.langs[0].code, "en");
        assert_eq!(info.langs[1].label, "বাংলা");
    }

    #[test]
    fn the_widget_sits_bottom_centre() {
        // 1920x1080 monitor at origin, 420x148 widget, scale 1: centred horizontally, 96 px above the bottom.
        assert_eq!(widget_position((0, 0), (1920, 1080), 1.0, (420, 148)), (750, 836));
        // A second monitor to the right keeps its own origin.
        assert_eq!(widget_position((1920, 0), (1280, 720), 1.0, (420, 148)), (1920 + 430, 476));
        // HiDPI: the 96 px margin scales with the display.
        assert_eq!(widget_position((0, 0), (2560, 1440), 2.0, (420, 148)), (1070, 1100));
    }

    #[test]
    fn hotkey_covers_both_modes() {
        use Action::*;
        use ShortcutState::{Pressed, Released};
        // Push to talk.
        assert_eq!(hotkey_action("push", Pressed, false), Start);
        assert_eq!(hotkey_action("push", Pressed, true), Nothing);
        assert_eq!(hotkey_action("push", Released, true), Stop);
        assert_eq!(hotkey_action("push", Released, false), Nothing);
        // Toggle.
        assert_eq!(hotkey_action("toggle", Pressed, false), Start);
        assert_eq!(hotkey_action("toggle", Pressed, true), Stop);
        assert_eq!(hotkey_action("toggle", Released, false), Nothing);
        assert_eq!(hotkey_action("toggle", Released, true), Nothing);
    }

    #[test]
    fn the_processor_follows_the_settings() {
        let mut settings = Settings { mode: "exact".into(), ..Settings::default() };
        settings.replacements = vec![("flowvoice".into(), "FlowVoice".into())];
        assert_eq!(processor(&settings).process("use flowvoice"), "use FlowVoice");
        settings.mode = "refine".into();
        assert_eq!(processor(&settings).process("um use flowvoice"), "Use FlowVoice");
    }

    #[test]
    fn history_entries_record_everything_the_tab_shows() {
        let settings = Settings { mode: "Refine".into(), ..Settings::default() };
        let recorded = entry(
            &settings,
            Some(Lang::Bn),
            "কাঁচা".into(),
            "কাঁচা।".into(),
            3.5,
            1_700_000_000,
            Some("Message to Rahim - Slack".into()),
            "paste",
        );
        assert_eq!(recorded.id, "1700000000-18", "id = timestamp + length of the text in bytes");
        assert_eq!(recorded.lang, "bn");
        assert_eq!(recorded.mode, "refine");
        assert_eq!(recorded.method, "paste");
        assert_eq!(recorded.app.as_deref(), Some("Message to Rahim - Slack"));

        let auto = entry(&settings, None, String::new(), String::new(), 0.0, 0, None, "none");
        assert_eq!(auto.lang, "auto");
        assert_eq!(auto.id, "0-0");
    }
}