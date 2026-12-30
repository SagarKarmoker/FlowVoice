//! End-to-end engine tests against the real model files and the speech fixtures in `tests/fixtures`.
//!
//! These need the downloaded models. They look for them, in order, at `$FLOWVOICE_MODELS`, `<repo>/models` and the
//! store's default directory; if none has them the tests say "skipped" and pass, so `cargo test` still works on a
//! machine that has not fetched 76 MiB of weights yet. `scripts/test.sh` makes sure the repo copy is found.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use flowvoice_core::{audio, Engine, Lang, Snapshot, Store, SAMPLE_RATE};

fn repo_models() -> Store {
    if let Some(dir) = std::env::var_os("FLOWVOICE_MODELS") {
        return Store::new(dir);
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
    if repo.is_dir() {
        return Store::new(repo);
    }
    Store::new(Store::default_dir())
}

fn models() -> Option<Store> {
    let store = repo_models();
    if store.is_ready(&Lang::ALL) {
        Some(store)
    } else {
        eprintln!("skipped: models not installed (run `flowvoice models`)");
        None
    }
}

fn fixture(name: &str) -> Vec<f32> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    audio::read_wav(path).expect("fixture wav")
}

fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; (SAMPLE_RATE as f32 * seconds) as usize]
}

/// Feed audio in 20 ms frames, exactly like the microphone does, collecting snapshots.
fn pump(dictation: &mut flowvoice_core::Dictation<'_>, pcm: &[f32]) -> Vec<Snapshot> {
    let mut snapshots = Vec::new();
    for frame in pcm.chunks(audio::FRAME) {
        if frame.len() < audio::FRAME {
            break;
        }
        if let Some(snapshot) = dictation.push(frame) {
            snapshots.push(snapshot);
        }
    }
    snapshots
}

#[test]
fn load_fails_with_an_actionable_message_when_models_are_missing() {
    let empty = Store::new(std::env::temp_dir().join(format!("flowvoice-empty-{}", std::process::id())));
    let error = match Engine::load(empty, &Lang::ALL) {
        Err(error) => error,
        Ok(_) => panic!("an empty store must not load"),
    };
    assert!(error.contains("run `flowvoice models`"), "{error}");
}

#[test]
fn load_reports_what_is_loaded() {
    let Some(store) = models() else { return };
    let mut engine = Engine::load_with_threads(store.clone(), &Lang::ALL, 2).unwrap();
    assert_eq!(engine.loaded(), vec![Lang::En, Lang::Bn]);
    assert_eq!(engine.store().dir(), store.dir());
    assert!(engine.phrases().is_empty());
    engine.set_phrases(vec!["FlowVoice".into()]);
    assert_eq!(engine.phrases().len(), 1);
    engine.set_score(3.5);
    engine.set_title(Some("Message to Quilter - Slack".into()));
    engine.set_title(Some("   ".into())); // blank titles are ignored
}

#[test]
fn language_detection_on_real_english_audio() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    let pcm = fixture("en-quilter-a.wav");

    let (lang, probability) = engine.detect(&pcm).expect("tinylid should hear English");
    assert_eq!(lang, Lang::En);
    assert!(probability > 0.3, "probability {probability}");
}

#[test]
fn a_store_without_tinylid_still_loads_and_skips_detection() {
    let Some(store) = models() else { return };
    // A copy with every recognizer but no language identifier.
    let dir = std::env::temp_dir().join(format!("flowvoice-nolid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for asset in flowvoice_core::Store::needed(&Lang::ALL) {
        if asset.file == "tinylid.bin" {
            continue;
        }
        std::fs::copy(store.path(asset.file), dir.join(asset.file)).unwrap();
    }
    let sparse = Store::new(&dir);
    let engine = Engine::load(sparse.clone(), &Lang::ALL).unwrap();
    assert!(engine.detect(&fixture("en-quilter-a.wav")).is_none(), "no tinylid, no detection");
    // A pinned language still works without it.
    let (lang, text) = engine.transcribe(&fixture("en-quilter-b.wav"), Some(Lang::En)).unwrap();
    assert_eq!(lang, Lang::En);
    assert!(text.to_lowercase().contains("quilter"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_store_without_the_paragraph_model_still_loads() {
    let Some(store) = models() else { return };
    let dir = std::env::temp_dir().join(format!("flowvoice-nopara-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for asset in flowvoice_core::Store::needed(&Lang::ALL) {
        if asset.file == "tinypar.tpar" {
            continue;
        }
        std::fs::copy(store.path(asset.file), dir.join(asset.file)).unwrap();
    }
    let engine = Engine::load(Store::new(&dir), &Lang::ALL).unwrap();
    let (lang, _) = engine.transcribe(&fixture("en-quilter-b.wav"), Some(Lang::En)).unwrap();
    assert_eq!(lang, Lang::En);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_corrupt_language_identifier_is_ignored() {
    let Some(store) = models() else { return };
    let dir = std::env::temp_dir().join(format!("flowvoice-badlid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for asset in flowvoice_core::Store::needed(&Lang::ALL) {
        std::fs::copy(store.path(asset.file), dir.join(asset.file)).unwrap();
    }
    std::fs::write(dir.join("tinylid.bin"), b"not a model").unwrap();
    let engine = Engine::load(Store::new(&dir), &Lang::ALL).unwrap();
    assert!(engine.detect(&fixture("en-quilter-a.wav")).is_none(), "a broken tinylid is simply absent");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pushing_after_finish_is_ignored() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    let mut dictation = engine.dictate(Some(Lang::En)).unwrap();
    let _ = pump(&mut dictation, &fixture("en-quilter-a.wav"));
    assert!(dictation.finish().is_some());
    assert!(dictation.push(&[0.0; 320]).is_none());
    assert!(dictation.push(&[]).is_none());
}

#[test]
fn a_transcription_yields_spaces_between_pieces() {
    use flowvoice_core::engine::join_pieces;
    use tinyasr::Word;
    let word = |text: &str| Word { text: text.to_string(), start: 0.0, end: 0.1, join: false };
    assert_eq!(join_pieces(vec![vec![word("One.")], vec![word("Two.")]]), "One. Two.");
    assert_eq!(join_pieces(vec![vec![word("One.")], Vec::new(), vec![word("\n\nTwo.")]]), "One.\n\nTwo.");
}

#[test]
fn language_detection_on_silence_finds_nothing() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    assert!(engine.detect(&silence(2.0)).is_none());
}

#[test]
fn dictation_in_a_pinned_language_produces_committed_words() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    let pcm = fixture("en-quilter-a.wav");

    let mut dictation = engine.dictate(Some(Lang::En)).unwrap();
    assert_eq!(dictation.lang(), Some(Lang::En));
    let snapshots = pump(&mut dictation, &pcm);
    assert!(!snapshots.is_empty(), "no snapshots while speaking");

    let final_snapshot = dictation.finish().expect("finish always reports");
    assert!(final_snapshot.finished);
    let text = final_snapshot.committed.to_lowercase();
    assert!(text.contains("quilter"), "{text:?}");
    assert_eq!(final_snapshot.live, final_snapshot.committed);

    // Finishing twice is a no-op rather than a second report.
    assert!(dictation.finish().is_none());
}

#[test]
fn dictation_decides_the_language_itself() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    let pcm = fixture("en-quilter-b.wav");

    let mut dictation = engine.dictate(None).unwrap();
    assert_eq!(dictation.lang(), None, "nothing heard yet");
    let snapshots = pump(&mut dictation, &pcm);
    assert!(snapshots.iter().any(|s| s.lang == Some(Lang::En)), "tinylid should pick English");
    assert!(dictation.lang() == Some(Lang::En));
    let final_snapshot = dictation.finish().unwrap();
    assert!(!final_snapshot.committed.is_empty());
}

#[test]
fn dictation_ignores_silence_without_deciding_a_language() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();

    let mut dictation = engine.dictate(None).unwrap();
    assert!(pump(&mut dictation, &silence(1.5)).is_empty());
    // More than the hold window: the oldest audio is dropped, still no session.
    assert!(pump(&mut dictation, &silence(6.0)).is_empty());
    assert_eq!(dictation.lang(), None);
    assert!(dictation.finish().is_none(), "nothing was ever opened");
}

#[test]
fn dictation_refuses_a_language_that_is_not_loaded() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &[Lang::En]).unwrap();
    assert_eq!(engine.loaded(), vec![Lang::En]);
    let error = match engine.dictate(Some(Lang::Bn)) {
        Err(error) => error,
        Ok(_) => panic!("an unloaded language must not open a session"),
    };
    assert!(error.contains("বাংলা"), "{error}");
}

#[test]
fn transcription_of_a_recording() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    let pcm = fixture("en-quilter-b.wav");

    let (lang, text) = engine.transcribe(&pcm, Some(Lang::En)).unwrap();
    assert_eq!(lang, Lang::En);
    assert!(text.to_lowercase().contains("quilter"), "{text:?}");

    // Without a hint, tinylid picks the language first.
    let (lang, again) = engine.transcribe(&pcm, None).unwrap();
    assert_eq!(lang, Lang::En);
    assert_eq!(text, again);
}

#[test]
fn transcription_in_bengali_and_with_a_dictionary() {
    let Some(store) = models() else { return };
    let mut engine = Engine::load(store, &Lang::ALL).unwrap();

    // Silence decodes to nothing, but exercises the Bengali pack end to end.
    let (lang, text) = engine.transcribe(&silence(2.0), Some(Lang::Bn)).unwrap();
    assert_eq!(lang, Lang::Bn);
    assert!(text.is_empty());

    // The dictionary is applied to file transcription too.
    engine.set_phrases(vec!["FlowVoice".into(), "ফ্লোভয়েস".into()]);
    engine.set_score(4.0);
    let (lang, _) = engine.transcribe(&fixture("en-quilter-a.wav"), Some(Lang::En)).unwrap();
    assert_eq!(lang, Lang::En);
}

#[test]
fn dictionary_and_window_title_reach_the_session() {
    let Some(store) = models() else { return };
    let mut engine = Engine::load(store, &Lang::ALL).unwrap();
    let pcm = fixture("en-quilter-a.wav");

    // Phrases take priority over the window title.
    engine.set_phrases(vec!["Quilter".into()]);
    engine.set_title(Some("Message to Quilter".into()));
    engine.set_score(2.0);
    let mut dictation = engine.dictate(Some(Lang::En)).unwrap();
    let _ = pump(&mut dictation, &pcm);
    assert!(dictation.finish().is_some());

    // With no phrases the focused window title supplies the context instead.
    engine.set_phrases(Vec::new());
    engine.set_score(0.0);
    let mut dictation = engine.dictate(Some(Lang::En)).unwrap();
    let _ = pump(&mut dictation, &pcm);
    assert!(dictation.finish().is_some());
}

#[test]
fn a_custom_clock_replaces_wall_time() {
    let Some(store) = models() else { return };
    let mut engine = Engine::load(store, &Lang::ALL).unwrap();
    let audio_micros = Arc::new(AtomicU64::new(0));
    engine.set_clock(Some({
        let audio_micros = Arc::clone(&audio_micros);
        Arc::new(move || audio_micros.load(Ordering::Relaxed) as f64 / 1_000_000.0)
    }));
    let mut dictation = engine.dictate(Some(Lang::En)).unwrap();
    for frame in fixture("en-quilter-a.wav").chunks(audio::FRAME).take(50) {
        audio_micros.fetch_add(20_000, Ordering::Relaxed);
        let _ = dictation.push(frame);
    }
    assert!(dictation.finish().is_some());
    engine.set_clock(None); // back to the wall clock
    assert!(engine.dictate(Some(Lang::En)).is_ok());
}

#[test]
fn snapshots_serialise_for_the_ui() {
    let Some(store) = models() else { return };
    let engine = Engine::load(store, &Lang::ALL).unwrap();
    let mut dictation = engine.dictate(Some(Lang::En)).unwrap();
    let snapshots = pump(&mut dictation, &fixture("en-quilter-a.wav"));
    assert!(!snapshots.is_empty(), "the pause at the end of the fixture must produce a report");
    let json = snapshots.first().unwrap().to_json();
    assert!(json.starts_with('{') && json.ends_with('}'));
    assert!(json.contains("\"lang\":\"en\""));
}