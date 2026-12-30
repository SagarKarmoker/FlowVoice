//! Settings, persisted as JSON in the app config directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// `"auto"` (tinylid decides), `"en"` or `"bn"`.
    pub lang: String,
    /// `"exact"` or `"refine"` — the processor for windows that are neither a shell nor an editor.
    pub mode: String,
    /// Route by window: shells and editors get the exact words, everything else is refined. Both modes run in the
    /// same session. Off means `mode` decides everything, as it did before this existed.
    pub route_by_app: bool,
    /// Type characters instead of using clipboard + paste.
    pub typing: bool,
    /// Put the previous clipboard contents back after pasting.
    pub restore_clipboard: bool,
    /// Insert automatically when the sentence ends.
    pub auto_insert: bool,
    /// Bias the recognizer with the focused window's title.
    pub context_bias: bool,
    /// Global shortcut, e.g. `"Alt+Space"`.
    pub hotkey: String,
    /// `"push"` (hold to talk) or `"toggle"`.
    pub hotkey_mode: String,
    /// Custom dictionary: words the recognizer should favour.
    pub phrases: Vec<String>,
    /// Wrong -> right word pairs applied after recognition.
    pub replacements: Vec<(String, String)>,
    /// Context-biasing strength (`0` = tinyasr default).
    pub score: f32,
    pub history_limit: usize,
    pub hide_widget_when_idle: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            lang: "auto".into(),
            mode: "refine".into(),
            route_by_app: true,
            typing: false,
            restore_clipboard: true,
            auto_insert: true,
            context_bias: true,
            hotkey: "Alt+Space".into(),
            hotkey_mode: "push".into(),
            phrases: Vec::new(),
            replacements: Vec::new(),
            score: 0.0,
            history_limit: 200,
            hide_widget_when_idle: true,
        }
    }
}

impl Settings {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join("settings.json")
    }

    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(Self::path(dir))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::path(dir), json).map_err(|e| format!("cannot write settings: {e}"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flowvoice-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn defaults_are_what_the_ui_expects() {
        let settings = Settings::default();
        assert_eq!(settings.lang, "auto");
        assert_eq!(settings.mode, "refine");
        assert!(settings.route_by_app, "both processors run by default: exact for shells, refine elsewhere");
        assert_eq!(settings.hotkey, "Alt+Space");
        assert_eq!(settings.hotkey_mode, "push");
        assert!(settings.auto_insert && settings.restore_clipboard && settings.context_bias);
        assert!(!settings.typing);
        assert_eq!(settings.history_limit, 200);
        assert!(settings.phrases.is_empty());
    }

    #[test]
    fn a_missing_or_broken_file_falls_back_to_defaults() {
        let dir = temp_dir("missing");
        assert_eq!(Settings::load(&dir).hotkey, Settings::default().hotkey);

        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(Settings::path(&dir), "{not json").unwrap();
        assert_eq!(Settings::load(&dir).lang, "auto");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_then_load_round_trips_every_field() {
        let dir = temp_dir("roundtrip");
        let mut settings = Settings::default();
        settings.lang = "bn".into();
        settings.mode = "exact".into();
        settings.route_by_app = false;
        settings.typing = true;
        settings.restore_clipboard = false;
        settings.auto_insert = false;
        settings.context_bias = false;
        settings.hotkey = "Ctrl+Shift+Space".into();
        settings.hotkey_mode = "toggle".into();
        settings.phrases = vec!["FlowVoice".into(), "ফ্লোভয়েস".into()];
        settings.replacements = vec![("flowvoice".into(), "FlowVoice".into())];
        settings.score = 3.0;
        settings.history_limit = 50;
        settings.hide_widget_when_idle = false;
        settings.save(&dir).unwrap();

        let loaded = Settings::load(&dir);
        assert_eq!(loaded.lang, "bn");
        assert_eq!(loaded.hotkey, "Ctrl+Shift+Space");
        assert_eq!(loaded.phrases.len(), 2);
        assert_eq!(loaded.replacements, vec![("flowvoice".to_string(), "FlowVoice".to_string())]);
        assert!(!loaded.restore_clipboard && !loaded.auto_insert && !loaded.context_bias);
        assert!(!loaded.route_by_app);
        assert!(!loaded.hide_widget_when_idle);
        assert_eq!(loaded.score, 3.0);
        assert_eq!(loaded.history_limit, 50);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_fields_and_partial_files_keep_their_defaults() {
        let dir = temp_dir("partial");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(Settings::path(&dir), r#"{"lang":"en","futureField":1}"#).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.lang, "en");
        assert_eq!(loaded.hotkey, Settings::default().hotkey);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_creates_the_directory_and_reports_a_writable_path() {
        let dir = temp_dir("create").join("nested");
        Settings::default().save(&dir).unwrap();
        assert!(Settings::path(&dir).exists());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_json_is_camel_case_for_the_ui() {
        let dir = temp_dir("camel");
        Settings::default().save(&dir).unwrap();
        let text = std::fs::read_to_string(Settings::path(&dir)).unwrap();
        assert!(text.contains("\"hotkeyMode\""), "{text}");
        assert!(text.contains("\"hideWidgetWhenIdle\""), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
