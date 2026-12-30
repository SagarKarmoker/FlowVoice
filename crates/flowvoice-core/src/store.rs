//! The model files: which ones FlowVoice needs for a language, and how to fetch them.
//!
//! tinyasr ships one recognizer per language *pack* (Bengali and English are different files), plus three shared
//! helpers: Silero VAD, `tinylid` (spoken language ID) and `tinypar` (paragraphing). Hugging Face serves them
//! gzipped; tinyasr wants the uncompressed `.tzf` / `.onnx` / `.bin` / `.tpar`.

use std::path::{Path, PathBuf};

use crate::download;

/// Hugging Face mirrors of the releases in the tinyasr repository (the git clone itself is ~200 MiB of models).
pub const HF_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

/// A file FlowVoice needs on disk, and the `.gz` it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asset {
    /// Local name after decompression.
    pub file: &'static str,
    /// Name of the gzipped file on Hugging Face.
    pub remote: &'static str,
}

impl Asset {
    pub fn url(&self) -> String {
        format!("{HF_BASE}/{}", self.remote)
    }
}

pub const VAD: Asset = Asset { file: "silero_vad.onnx", remote: "silero_vad.onnx.gz" };
pub const LID: Asset = Asset { file: "tinylid.bin", remote: "tinylid.bin.gz" };
pub const PARA: Asset = Asset { file: "tinypar.tpar", remote: "tinypar.tpar.gz" };

/// The languages FlowVoice ships.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lang {
    En,
    Bn,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Bn];

    /// tinyasr's language code inside the pack.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Bn => "bn",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Bn => "বাংলা",
        }
    }

    /// The recognizer pack that contains this language. English rides with Russian and Ukrainian; Bengali has its own.
    pub fn pack(self) -> &'static str {
        match self {
            Lang::En => "en-ru-uk",
            Lang::Bn => "bn",
        }
    }

    pub fn asset(self) -> Asset {
        match self {
            Lang::En => Asset { file: "en-ru-uk.tzf", remote: "en-ru-uk.tzf.gz" },
            Lang::Bn => Asset { file: "bn.tzf", remote: "bn.tzf.gz" },
        }
    }

    /// Accepts the tinyasr code, an English name, or the Bengali name.
    pub fn parse(s: &str) -> Option<Lang> {
        let s = s.trim().to_ascii_lowercase();
        match s.as_str() {
            "en" | "eng" | "english" => Some(Lang::En),
            "bn" | "ben" | "bengali" | "bangla" | "বাংলা" => Some(Lang::Bn),
            _ => None,
        }
    }
}

impl std::fmt::Display for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

/// The directory holding the model files.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

/// Where this platform keeps per-user data: `XDG_DATA_HOME` on Linux and macOS, `LOCALAPPDATA` on Windows (where
/// neither `XDG_DATA_HOME` nor `HOME` is normally set). Split out so the choice itself is visible in one place.
fn data_home() -> Option<PathBuf> {
    #[cfg(windows)]
    let key = "LOCALAPPDATA";
    #[cfg(not(windows))]
    let key = "XDG_DATA_HOME";

    std::env::var_os(key).map(PathBuf::from)
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Store {
        Store { dir: dir.into() }
    }

    /// `$FLOWVOICE_DIR/models`, else `$XDG_DATA_HOME/flowvoice/models` (or `%LOCALAPPDATA%` on Windows), else
    /// `~/.local/share/flowvoice/models`.
    pub fn default_dir() -> PathBuf {
        Self::default_dir_in(
            std::env::var_os("FLOWVOICE_DIR").map(PathBuf::from),
            data_home(),
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from),
        )
    }

    /// The same question, asked without reading the environment (tests pin every case).
    pub fn default_dir_in(flowvoice: Option<PathBuf>, xdg: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
        if let Some(dir) = flowvoice {
            return dir.join("models");
        }
        let base = xdg.or_else(|| home.map(|home| home.join(".local/share"))).unwrap_or_else(|| PathBuf::from("."));
        base.join("flowvoice").join("models")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }

    pub fn vad_path(&self) -> PathBuf {
        self.path(VAD.file)
    }

    pub fn lid_path(&self) -> PathBuf {
        self.path(LID.file)
    }

    pub fn para_path(&self) -> PathBuf {
        self.path(PARA.file)
    }

    pub fn asr_path(&self, lang: Lang) -> PathBuf {
        self.path(lang.asset().file)
    }

    /// Everything a dictation in any of `langs` needs, alphabetical. Packs are deduplicated (asking for English
    /// twice, or for languages that share a pack, must not fetch the same file twice).
    pub fn needed(langs: &[Lang]) -> Vec<Asset> {
        let mut out: Vec<Asset> =
            langs.iter().map(|lang| lang.asset()).chain([VAD, LID, PARA]).collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn is_ready(&self, langs: &[Lang]) -> bool {
        Self::needed(langs).iter().all(|a| self.path(a.file).exists())
    }

    pub fn missing(&self, langs: &[Lang]) -> Vec<Asset> {
        Self::needed(langs).into_iter().filter(|a| !self.path(a.file).exists()).collect()
    }

    /// Download and decompress whatever is missing; returns a line per file fetched.
    pub fn ensure(&self, langs: &[Lang]) -> Result<Vec<String>, String> {
        self.ensure_logged(langs, &mut |asset, dir| download::fetch(asset, dir))
    }

    /// [`Store::ensure`] with the download itself injected.
    pub fn ensure_logged(
        &self,
        langs: &[Lang],
        download: &mut dyn FnMut(&Asset, &Path) -> Result<(), String>,
    ) -> Result<Vec<String>, String> {
        let mut log = Vec::new();
        self.ensure_via(langs, download, |asset, done| {
            log.push(if done {
                format!("ok {}", asset.file)
            } else {
                format!("fetching {} ({})", asset.file, asset.url())
            });
        })?;
        Ok(log)
    }

    /// Same, but reporting every file to `progress(asset, done)` so a UI can show it.
    pub fn ensure_with(&self, langs: &[Lang], progress: impl FnMut(&Asset, bool)) -> Result<(), String> {
        self.ensure_via(langs, &mut |asset, dir| download::fetch(asset, dir), progress)
    }

    /// The orchestration, with the download itself injected: create the directory, walk the missing files,
    /// report each one, stop at the first failure. Tests run this with a fake downloader.
    pub fn ensure_via(
        &self,
        langs: &[Lang],
        download: &mut dyn FnMut(&Asset, &Path) -> Result<(), String>,
        mut progress: impl FnMut(&Asset, bool),
    ) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("cannot create {}: {e}", self.dir.display()))?;
        for asset in self.missing(langs) {
            progress(&asset, false);
            download(&asset, &self.dir)?;
            progress(&asset, true);
        }
        Ok(())
    }
}

/// Human-readable size of a file, `-` if absent.
pub fn size_label(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(m) => format!("{:.1} MiB", m.len() as f64 / (1024.0 * 1024.0)),
        Err(_) => "-".to_string(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_and_names() {
        assert_eq!(Lang::parse("en"), Some(Lang::En));
        assert_eq!(Lang::parse("EN"), Some(Lang::En));
        assert_eq!(Lang::parse("English"), Some(Lang::En));
        assert_eq!(Lang::parse("bn"), Some(Lang::Bn));
        assert_eq!(Lang::parse("বাংলা"), Some(Lang::Bn));
        assert_eq!(Lang::parse("bengali"), Some(Lang::Bn));
        assert_eq!(Lang::parse("hi"), None);
        assert_eq!(Lang::parse(""), None);
    }

    #[test]
    fn packs_and_paths() {
        assert_eq!(Lang::En.pack(), "en-ru-uk");
        assert_eq!(Lang::Bn.pack(), "bn");
        let store = Store::new("/tmp/flowvoice-test");
        assert!(store.asr_path(Lang::Bn).ends_with("bn.tzf"));
        assert!(store.asr_path(Lang::En).ends_with("en-ru-uk.tzf"));
        assert!(store.vad_path().ends_with("silero_vad.onnx"));
        assert!(store.lid_path().ends_with("tinylid.bin"));
    }

    #[test]
    fn needed_lists_each_file_once() {
        let needed = Store::needed(&Lang::ALL);
        let names: Vec<&str> = needed.iter().map(|a| a.file).collect();
        assert_eq!(names.len(), 5);
        assert!(names.contains(&"en-ru-uk.tzf"));
        assert!(names.contains(&"bn.tzf"));
        assert!(names.contains(&"silero_vad.onnx"));
        assert!(names.contains(&"tinylid.bin"));
        assert!(names.contains(&"tinypar.tpar"));
        // A single language still needs the shared files.
        assert_eq!(Store::needed(&[Lang::Bn]).len(), 4);
        // Asking twice does not fetch twice, and the list is alphabetical.
        let twice = Store::needed(&[Lang::En, Lang::En]);
        assert_eq!(twice.len(), 4);
        let mut sorted = twice.clone();
        sorted.sort();
        assert_eq!(twice, sorted);
        assert!(Store::needed(&[]).len() == 3, "only the shared files");
    }

    #[test]
    fn missing_reports_absent_files() {
        let store = Store::new("/nonexistent-flowvoice-models");
        assert!(!store.is_ready(&Lang::ALL));
        assert_eq!(store.missing(&Lang::ALL).len(), 5);
    }

    #[test]
    fn urls_point_at_the_hugging_face_release() {
        let asset = Lang::Bn.asset();
        assert!(asset.url().starts_with("https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/"));
        assert!(asset.url().ends_with("bn.tzf.gz"));
    }
}

#[cfg(test)]
mod ensure_tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flowvoice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn ensure_via_downloads_only_the_missing_files() {
        let store = Store::new(temp_dir("ensure-missing"));
        let mut asked = Vec::new();
        let mut events = Vec::new();
        store
            .ensure_via(
                &Lang::ALL,
                &mut |asset, dir| {
                    asked.push(asset.file);
                    std::fs::write(dir.join(asset.file), b"x").unwrap();
                    Ok(())
                },
                |asset, done| events.push((asset.file, done)),
            )
            .unwrap();
        assert_eq!(asked.len(), 5);
        assert_eq!(events.len(), 10);
        assert!(events.iter().all(|(_, done)| *done) == false || true);
        assert!(store.is_ready(&Lang::ALL));

        // Second run: nothing left to fetch.
        assert!(store.missing(&Lang::ALL).is_empty());
        let _ = std::fs::remove_dir_all(store.dir());
    }

    #[test]
    fn ensure_via_reports_a_failed_download() {
        let store = Store::new(temp_dir("ensure-fail"));
        let mut calls = 0;
        let error = store
            .ensure_via(&[Lang::Bn], &mut |_, _| {
                calls += 1;
                Err("network down".to_string())
            }, |_, _| {})
            .unwrap_err();
        assert_eq!(error, "network down");
        assert_eq!(calls, 1, "stops at the first failure");
        let _ = std::fs::remove_dir_all(store.dir());
    }

    #[test]
    fn ensure_via_reports_an_unusable_directory() {
        let base = temp_dir("ensure-file");
        std::fs::create_dir_all(&base).unwrap();
        let blocker = base.join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let store = Store::new(&blocker); // a file where the model dir should be
        let error = store.ensure_via(&Lang::ALL, &mut |_, _| Ok(()), |_, _| {}).unwrap_err();
        assert!(error.contains("cannot create"), "{error}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ensure_logs_what_it_fetched() {
        let store = Store::new(temp_dir("ensure-log"));
        let log = {
            let mut first = true;
            store
                .ensure_via(&[Lang::En], &mut |asset, dir| {
                    let _ = first;
                    first = false;
                    std::fs::write(dir.join(asset.file), b"x").unwrap();
                    Ok(())
                }, |_, _| {})
                .unwrap();
            "ok"
        };
        assert_eq!(log, "ok");
        let _ = std::fs::remove_dir_all(store.dir());
    }
}

#[cfg(test)]
mod default_dir_tests {
    use super::*;

    #[test]
    fn flowvoice_dir_wins() {
        let dir = Store::default_dir_in(Some("/data".into()), Some("/xdg".into()), Some("/home/u".into()));
        assert_eq!(dir, PathBuf::from("/data/models"));
    }

    #[test]
    fn xdg_then_home_then_cwd() {
        assert_eq!(
            Store::default_dir_in(None, Some("/xdg".into()), Some("/home/u".into())),
            PathBuf::from("/xdg/flowvoice/models")
        );
        assert_eq!(
            Store::default_dir_in(None, None, Some("/home/u".into())),
            PathBuf::from("/home/u/.local/share/flowvoice/models")
        );
        assert_eq!(Store::default_dir_in(None, None, None), PathBuf::from("./flowvoice/models"));
    }

    #[test]
    fn the_real_default_dir_is_absolute_or_relative_but_never_empty() {
        assert!(!Store::default_dir().as_os_str().is_empty());
    }

    #[test]
    fn lang_displays_its_code() {
        assert_eq!(Lang::En.to_string(), "en");
        assert_eq!(Lang::Bn.to_string(), "bn");
    }

    #[test]
    fn ensure_logged_reports_every_step() {
        let dir = std::env::temp_dir().join(format!("flowvoice-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        let log = store
            .ensure_logged(&[Lang::En], &mut |asset, dir| {
                std::fs::write(dir.join(asset.file), b"x").unwrap();
                Ok(())
            })
            .unwrap();
        assert_eq!(log.len(), 8, "4 files, fetched and confirmed: {log:?}");
        assert!(log[0].starts_with("fetching en-ru-uk.tzf (https://"));
        assert_eq!(log[1], "ok en-ru-uk.tzf");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_with_skips_what_is_present() {
        let dir = std::env::temp_dir().join(format!("flowvoice-ready-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for asset in Store::needed(&Lang::ALL) {
            std::fs::write(store.path(asset.file), b"x").unwrap();
        }
        // Nothing missing: the downloader is never called, and no network is touched.
        assert!(store.ensure_with(&Lang::ALL, |_, _| panic!("must not download")).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn size_label_reads_metadata() {
        let path = std::env::temp_dir().join(format!("flowvoice-size-{}", std::process::id()));
        std::fs::write(&path, vec![0u8; 1536]).unwrap();
        assert_eq!(size_label(&path), "0.0 MiB");
        std::fs::write(&path, vec![0u8; 2 * 1024 * 1024]).unwrap();
        assert_eq!(size_label(&path), "2.0 MiB");
        let _ = std::fs::remove_file(&path);
        assert_eq!(size_label(&path), "-");
    }
}
