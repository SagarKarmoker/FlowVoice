//! The dictation engine: one model per language, spoken-language ID, streaming sessions.
//!
//! A dictation starts *before* the language is known, because that is how a user works: they hold a key and talk.
//! [`Dictation::push`] buffers the first second of audio, asks `tinylid` which of the loaded languages is being
//! spoken, then opens a tinyasr session in that language and feeds it everything heard so far. tinyasr itself never
//! guesses: exactly one language goes in, chosen here.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use tinyasr::{Models, Options, Session, DEFAULT_BEAM};

use crate::text::Transcript;
use crate::store::{Lang, Store};

/// Audio collected before asking `tinylid` (it wants a sentence's worth, but not a paragraph).
const LID_SAMPLES: usize = 16_000;
/// If nothing is said, keep at most this much buffered.
const HOLD_SAMPLES: usize = 16_000 * 4;
/// Ask tinylid again only after this much more audio (silence would otherwise run it on every 20 ms frame).
const LID_STEP: usize = 8_000;
/// Thread count cap: past the physical cores the steps wait on the slowest task anyway.
const MAX_THREADS: usize = 8;

/// What the UI should show after a push.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub lang: Option<Lang>,
    /// Final text of this dictation.
    pub committed: String,
    /// Committed + open words: repaint the whole line with this.
    pub live: String,
    /// P(the speaker finished) at the last pause, when the model reported one.
    pub eou: Option<f32>,
    pub finished: bool,
}

impl Snapshot {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"lang\":{},\"committed\":\"{}\",\"live\":\"{}\",\"eou\":{},\"finished\":{}}}",
            match self.lang {
                Some(l) => format!("\"{}\"", l.code()),
                None => "null".to_string(),
            },
            json_escape(&self.committed),
            json_escape(&self.live),
            match self.eou {
                Some(p) => format!("{p:.3}"),
                None => "null".to_string(),
            },
            self.finished
        )
    }
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Loaded model packs plus the shared helpers.
pub struct Engine {
    store: Store,
    models: BTreeMap<Lang, Models>,
    lid: Option<tinyasr::lid::Model>,
    phrases: Vec<String>,
    /// Context-biasing strength for [`Engine::phrases`]; `0.0` is tinyasr's default.
    score: f32,
    /// Title of the window being typed into: names in it are usually names in the text.
    title: Option<String>,
    /// Replaces the monotonic wall clock tinyasr paces its re-decodes with. Sessions fed faster than realtime (file
    /// replay, tests) hand it an audio-time clock instead, so partials appear exactly as they do live.
    clock: Option<Arc<dyn Fn() -> f64 + Send + Sync>>,
}

impl Engine {
    /// Load every pack for `langs`. Fails if a model file is missing: call [`Store::ensure`] first.
    pub fn load(store: Store, langs: &[Lang]) -> Result<Engine, String> {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(MAX_THREADS);
        Self::load_with_threads(store, langs, threads)
    }

    pub fn load_with_threads(store: Store, langs: &[Lang], threads: usize) -> Result<Engine, String> {
        let mut models = BTreeMap::new();
        for &lang in langs {
            let asr = store.asr_path(lang);
            if !asr.exists() {
                return Err(format!(
                    "missing {} for {}: run `flowvoice models` to download it",
                    asr.display(),
                    lang.label()
                ));
            }
            let mut m = Models::load_file(&asr, store.vad_path())
                .map_err(|e| format!("cannot load {}: {e}", asr.display()))?;
            m.set_threads(threads.max(1));
            if store.para_path().exists() {
                // Optional: only adds paragraph breaks to long text.
                let _ = m.set_para_file(Some(&store.para_path()));
            }
            models.insert(lang, m);
        }

        // tinylid is optional: without it the caller pins the language.
        let lid = match std::fs::read(store.lid_path()) {
            Ok(bytes) => {
                let mut lid = tinyasr::lid::Model::from_bytes(&bytes).ok();
                if let (Some(lid), Ok(vad)) = (lid.as_mut(), std::fs::read(store.vad_path())) {
                    // Hear only the speech: music and noise would confuse the guess.
                    let _ = lid.set_vad(&vad);
                }
                lid
            }
            Err(_) => None,
        };

        Ok(Engine { store, models, lid, phrases: Vec::new(), score: 0.0, title: None, clock: None })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn loaded(&self) -> Vec<Lang> {
        self.models.keys().copied().collect()
    }

    /// Custom dictionary: names and rare words the recognizer should favour. Applied to every new session.
    pub fn set_phrases(&mut self, phrases: Vec<String>) {
        self.phrases = phrases;
    }

    /// Bias strength for the custom dictionary: higher pushes those words harder, `0.0` keeps the default (1.5).
    pub fn set_score(&mut self, score: f32) {
        self.score = score.max(0.0);
    }

    /// Context from the focused app ("Message to Rahim - Slack"), used when no custom dictionary is set.
    pub fn set_title(&mut self, title: Option<String>) {
        self.title = title.filter(|t| !t.trim().is_empty());
    }

    /// Pace re-decodes with `clock` (seconds) instead of the wall clock. `None` goes back to wall time.
    pub fn set_clock(&mut self, clock: Option<Arc<dyn Fn() -> f64 + Send + Sync>>) {
        self.clock = clock;
    }

    pub fn phrases(&self) -> &[String] {
        &self.phrases
    }

    /// Which of the loaded languages is being spoken in `pcm`, and how sure `tinylid` is (0..1).
    pub fn detect(&self, pcm: &[f32]) -> Option<(Lang, f32)> {
        let lid = self.lid.as_ref()?;
        let codes: Vec<&str> = self.models.keys().map(|l| l.code()).collect();
        let (code, p) = lid.detect(pcm, &codes)?;
        Some((Lang::parse(&code)?, p))
    }

    /// Live dictation. `hint` pins the language (skip `tinylid`); `None` decides from the first second of speech.
    pub fn dictate(&self, hint: Option<Lang>) -> Result<Dictation<'_>, String> {
        if let Some(lang) = hint
            && !self.models.contains_key(&lang)
        {
            return Err(format!("{} is not loaded", lang.label()));
        }
        Ok(Dictation {
            engine: self,
            fixed: hint,
            lang: hint,
            session: None,
            buf: Vec::new(),
            next_lid_at: LID_SAMPLES,
            transcript: Transcript::new(),
            finished: false,
            last_live: String::new(),
        })
    }

    /// Session settings, with this engine's clock.
    fn options(&self) -> Options {
        let clock: Box<dyn Fn() -> f64> = match &self.clock {
            Some(clock) => {
                let clock = Arc::clone(clock);
                Box::new(move || clock())
            }
            None => Box::new(monotonic_now),
        };
        Options { clock: Some(clock), decode_rtf: 0.1, beam: DEFAULT_BEAM, low_cpu: false }
    }

    /// A finished recording: the full-context pass, piece by piece (used by `flowvoice transcribe`).
    pub fn transcribe(&self, pcm: &[f32], hint: Option<Lang>) -> Result<(Lang, String), String> {
        let lang = match hint {
            Some(l) => l,
            None => self.detect(pcm).map_or(Lang::En, |(l, _)| l),
        };
        let models = self.models.get(&lang).ok_or_else(|| format!("{} is not loaded", lang.label()))?;
        let mut t = tinyasr::Transcription::new(models, lang.code(), DEFAULT_BEAM)
            .map_err(|e| format!("cannot start {} transcription: {e}", lang.label()))?;
        if !self.phrases.is_empty() {
            let phrases: Vec<&str> = self.phrases.iter().map(String::as_str).collect();
            t.set_context_phrases(&phrases, self.score);
        }
        t.push(pcm);
        t.finish();
        let mut pieces = Vec::new();
        for piece in &mut t {
            pieces.push(piece);
        }
        Ok((lang, join_pieces(pieces)))
    }
}

/// One dictation: language decision, then a streaming tinyasr session.
pub struct Dictation<'e> {
    engine: &'e Engine,
    fixed: Option<Lang>,
    lang: Option<Lang>,
    session: Option<Session<'e>>,
    buf: Vec<f32>,
    /// The buffer length at which tinylid runs next.
    next_lid_at: usize,
    transcript: Transcript,
    finished: bool,
    last_live: String,
}

impl<'e> Dictation<'e> {
    pub fn lang(&self) -> Option<Lang> {
        self.lang
    }

    /// Feed 16 kHz mono audio. Returns a snapshot when something changed worth repainting.
    pub fn push(&mut self, pcm: &[f32]) -> Option<Snapshot> {
        if self.finished || pcm.is_empty() {
            return None;
        }
        if self.session.is_none() {
            self.buf.extend_from_slice(pcm);
            if let Some(lang) = self.fixed {
                self.open(lang)?;
            } else if self.buf.len() >= self.next_lid_at {
                match self.engine.detect(&self.buf) {
                    Some((lang, _p)) => self.open(lang)?,
                    None => {
                        // No speech yet (VAD heard nothing): keep the tail, stay undecided, and do not ask again
                        // until another half second has arrived.
                        self.next_lid_at = self.buf.len() + LID_STEP;
                        if self.buf.len() > HOLD_SAMPLES {
                            let cut = self.buf.len() - HOLD_SAMPLES / 2;
                            self.buf.drain(..cut);
                            self.next_lid_at = self.next_lid_at.saturating_sub(cut).max(LID_SAMPLES);
                        }
                        return None;
                    }
                }
            } else {
                return None;
            }
            let buffered = std::mem::take(&mut self.buf);
            let events = self.session.as_mut()?.push(&buffered);
            return self.absorb(&events);
        }
        let events = self.session.as_mut()?.push(pcm);
        self.absorb(&events)
    }

    /// End of audio: everything still open becomes final. Always reports (once), even when the last pause already
    /// committed every word, so callers never need a fallback snapshot.
    pub fn finish(&mut self) -> Option<Snapshot> {
        if self.finished {
            return None;
        }
        self.finished = true;
        let events = self.session.as_mut()?.finish();
        self.transcript.apply(&events);
        self.last_live = self.transcript.live();
        Some(self.snapshot())
    }

    fn open(&mut self, lang: Lang) -> Option<()> {
        let models = self.engine.models.get(&lang)?;
        let mut session = Session::new(models, lang.code(), self.engine.options()).ok()?;
        // Biasing uses one context graph at a time: the explicit dictionary wins, the window title is the fallback.
        if !self.engine.phrases.is_empty() {
            let phrases: Vec<&str> = self.engine.phrases.iter().map(String::as_str).collect();
            session.set_context_phrases(&phrases, self.engine.score);
        } else if let Some(title) = self.engine.title.clone() {
            session.set_context(&[(&title, 2.0)], self.engine.score);
        }
        self.lang = Some(lang);
        self.session = Some(session);
        Some(())
    }

    fn absorb(&mut self, events: &[tinyasr::Event]) -> Option<Snapshot> {
        if events.is_empty() {
            return None;
        }
        self.transcript.apply(events);
        let live = self.transcript.live();
        if live == self.last_live && !self.finished {
            return None;
        }
        self.last_live = live;
        Some(self.snapshot())
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            lang: self.lang,
            committed: self.transcript.committed(),
            live: self.transcript.live(),
            eou: self.transcript.eou(),
            finished: self.finished,
        }
    }
}

/// Seconds since the first call: monotonic, and cheap enough to call per frame.
/// One transcription's pieces as one text: a space between them unless a piece already brings its own break.
pub fn join_pieces(pieces: Vec<Vec<tinyasr::Word>>) -> String {
    let mut text = String::new();
    for piece in pieces {
        let piece = crate::text::join_words(&piece);
        if piece.is_empty() {
            continue;
        }
        if !text.is_empty() && !piece.starts_with(['\n', ' ']) {
            text.push(' ');
        }
        text.push_str(&piece);
    }
    text
}

fn monotonic_now() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_json_is_valid_and_escaped() {
        let snapshot = Snapshot {
            lang: Some(Lang::Bn),
            committed: "তিনি বললেন \"হ্যাঁ\"".into(),
            live: "line one\nline two".into(),
            eou: Some(0.75),
            finished: true,
        };
        let json = snapshot.to_json();
        assert!(json.contains(r#""lang":"bn""#));
        assert!(json.contains(r#"\"হ্যাঁ\""#));
        assert!(json.contains(r"line one\nline two"));
        assert!(json.contains(r#""eou":0.750"#));
        assert!(json.contains(r#""finished":true"#));
    }

    #[test]
    fn pieces_join_with_single_spaces_and_keep_their_breaks() {
        use tinyasr::Word;
        let w = |text: &str, join: bool| Word { text: text.to_string(), start: 0.0, end: 0.1, join };
        assert_eq!(join_pieces(Vec::new()), "");
        assert_eq!(join_pieces(vec![Vec::new(), vec![w("one", false)], vec![w("two", false)]]), "one two");
        assert_eq!(join_pieces(vec![vec![w("one.", false)], vec![w("\ntwo", false)]]), "one.\ntwo");
    }

    #[test]
    fn snapshot_json_without_language() {
        let json = Snapshot::default().to_json();
        assert!(json.contains(r#""lang":null"#));
        assert!(json.contains(r#""eou":null"#));
        assert!(json.contains(r#""finished":false"#));
    }

    #[test]
    fn json_escape_handles_control_characters() {
        assert_eq!(json_escape("a\tb"), "a\\tb");
        assert_eq!(json_escape("a\rb"), "a\\rb");
        assert_eq!(json_escape("C:\\path"), "C:\\\\path");
        assert_eq!(json_escape("a\"b"), "a\\\"b");
        assert_eq!(json_escape("a\u{1}b"), "a\\u0001b");
        assert_eq!(json_escape("বাংলা"), "বাংলা");
    }
}
