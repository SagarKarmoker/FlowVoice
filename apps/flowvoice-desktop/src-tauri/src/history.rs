//! Dictation history: what was said, where, how long, and what was typed.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    /// Text as inserted (after the text processor).
    pub text: String,
    /// Raw recognizer output, kept for the "exact" toggle in history.
    pub raw: String,
    pub lang: String,
    pub mode: String,
    /// Seconds of audio.
    pub seconds: f32,
    /// Unix seconds.
    pub at: u64,
    /// Focused window title when the dictation started.
    pub app: Option<String>,
    /// How the text reached the app: `paste`, `typed`, `clipboard` or `none`.
    pub method: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct History {
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    limit: usize,
}

impl History {
    pub fn load(path: PathBuf, limit: usize) -> History {
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<History>(&text).ok())
            .map(|h| h.entries)
            .unwrap_or_default();
        History { entries, path, limit }
    }

    pub fn push(&mut self, entry: Entry) {
        self.entries.insert(0, entry);
        while self.entries.len() > self.limit.max(1) {
            self.entries.pop();
        }
        self.save();
    }

    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
        self.save();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    /// Re-read the limit from settings (the settings tab can change it).
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(self.path.parent().unwrap_or(std::path::Path::new(".")));
        // These entries always serialise, and a write failure (read-only disk, permissions) is not worth a dialog:
        // the dictation itself already reached the app.
        let history = History { entries: self.entries.clone(), path: self.path.clone(), limit: self.limit };
        let _ = serde_json::to_string_pretty(&history).map(|json| std::fs::write(&self.path, json));
    }
}

pub fn data_path(dir: &Path) -> PathBuf {
    dir.join("history.json")
}
#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flowvoice-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("history.json")
    }

    fn entry(id: &str, text: &str) -> Entry {
        Entry {
            id: id.into(),
            text: text.into(),
            raw: text.into(),
            lang: "en".into(),
            mode: "refine".into(),
            seconds: 1.5,
            at: 1_700_000_000,
            app: Some("ChatGPT".into()),
            method: "paste".into(),
        }
    }

    #[test]
    fn a_missing_file_starts_empty() {
        let path = temp_path("missing");
        let history = History::load(path, 10);
        assert!(history.entries.is_empty());
    }

    #[test]
    fn push_keeps_the_newest_first_and_honours_the_limit() {
        let path = temp_path("push");
        let mut history = History::load(path.clone(), 2);
        history.push(entry("a", "one"));
        history.push(entry("b", "two"));
        history.push(entry("c", "three"));
        assert_eq!(history.entries.len(), 2);
        assert_eq!(history.entries[0].text, "three");
        assert_eq!(history.entries[1].text, "two");
        assert!(path.exists(), "every change is written through");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn what_is_saved_is_loaded_back() {
        let path = temp_path("reload");
        let mut history = History::load(path.clone(), 10);
        history.push(entry("a", "hello"));
        history.push(entry("b", "world"));

        let reloaded = History::load(path.clone(), 10);
        assert_eq!(reloaded.entries.len(), 2);
        assert_eq!(reloaded.entries[0].id, "b");
        assert_eq!(reloaded.entries[1].app.as_deref(), Some("ChatGPT"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn remove_and_clear_persist() {
        let path = temp_path("remove");
        let mut history = History::load(path.clone(), 10);
        history.push(entry("a", "one"));
        history.push(entry("b", "two"));
        history.remove("a");
        assert_eq!(History::load(path.clone(), 10).entries.len(), 1);

        history.clear();
        assert!(History::load(path.clone(), 10).entries.is_empty());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_limit_can_change_at_runtime_and_is_clamped() {
        let path = temp_path("limit");
        let mut history = History::load(path.clone(), 10);
        history.set_limit(0);
        for i in 0..5 {
            history.push(entry(&i.to_string(), "x"));
        }
        assert_eq!(history.entries.len(), 1, "a limit of 0 still keeps one entry");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_history_is_ignored_rather_than_crashing() {
        let path = temp_path("corrupt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "}}}").unwrap();
        assert!(History::load(path.clone(), 10).entries.is_empty());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn data_path_lives_in_the_config_directory() {
        let dir = std::path::Path::new("/config");
        assert_eq!(data_path(dir), PathBuf::from("/config/history.json"));
    }
}
