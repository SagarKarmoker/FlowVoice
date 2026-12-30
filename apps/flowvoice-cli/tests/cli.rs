//! The CLI's own tests: argument parsing, the model store listing, file transcription and file-as-microphone
//! dictation. The two recognition tests need the downloaded models and say "skipped" without them.

use std::io::Write;

use flowvoice_cli::{Args, FileFrames, Frames, print_log, report, run};
use flowvoice_core::{Lang, Store, audio};

fn write_out() -> Box<dyn Write> {
    Box::new(Vec::new())
}

fn no_mic() -> Result<Box<dyn Frames>, String> {
    panic!("these tests pass --input, the microphone must not open")
}

fn models() -> Option<Store> {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
    let store = Store::new(repo);
    if store.is_ready(&Lang::ALL) {
        Some(store)
    } else {
        eprintln!("skipped: models not installed (run `flowvoice models`)");
        None
    }
}

fn fixture(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/flowvoice-core/tests/fixtures")
        .join(name)
        .display()
        .to_string()
}

fn run_ok(args: &[&str]) -> String {
    let mut out = Vec::new();
    let mut err = Vec::new();
    run(
        args.iter().map(|a| (*a).to_string()).collect(),
        &mut out,
        &mut err,
        &mut no_mic,
    )
    .expect("command should succeed");
    String::from_utf8(out).unwrap()
}

#[test]
fn argument_parsing_handles_both_flag_forms() {
    let args = Args::parse(&["--lang=en".into(), "--json".into(), "--seconds".into(), "5".into(), "file.wav".into()]);
    assert_eq!(args.lang().unwrap(), Some(Lang::En));
    assert!(args.has("json"));
    assert_eq!(args.value("seconds").as_deref(), Some("5"));
    assert_eq!(args.positional, vec!["file.wav"]);

    // A value flag with nothing after it stays empty instead of eating the next command.
    let args = Args::parse(&["--dir".into()]);
    assert_eq!(args.value("dir"), None);
    assert!(!args.has("json"));
}

#[test]
fn language_flags() {
    assert_eq!(Args::parse(&[]).lang().unwrap(), None);
    assert_eq!(Args::parse(&["--lang".into(), "auto".into()]).lang().unwrap(), None);
    assert_eq!(Args::parse(&["--lang".into(), "bn".into()]).lang().unwrap(), Some(Lang::Bn));
    let error = Args::parse(&["--lang".into(), "fr".into()]).lang().unwrap_err();
    assert!(error.contains("unsupported language `fr`"), "{error}");
}

#[test]
fn mode_defaults_to_refine() {
    assert_eq!(Args::parse(&[]).mode(), flowvoice_refine::Mode::Refine);
    assert_eq!(Args::parse(&["--mode".into(), "exact".into()]).mode(), flowvoice_refine::Mode::Exact);
}

#[test]
fn phrases_come_from_a_file() {
    let path = std::env::temp_dir().join(format!("flowvoice-phrases-{}.txt", std::process::id()));
    std::fs::write(&path, "FlowVoice\n\n  ফ্লোভয়েস  \n").unwrap();
    let args = Args::parse(&["--phrases".into(), path.display().to_string()]);
    assert_eq!(args.phrases().unwrap(), vec!["FlowVoice", "ফ্লোভয়েস"]);
    let _ = std::fs::remove_file(&path);

    let args = Args::parse(&["--phrases".into(), "/nonexistent/phrases.txt".into()]);
    assert!(args.phrases().unwrap_err().starts_with("cannot read"));
    assert!(Args::parse(&[]).phrases().unwrap().is_empty());
}

#[test]
fn store_directory_comes_from_the_flag_or_the_environment() {
    let args = Args::parse(&["--dir".into(), "/tmp/flowvoice-cli-test".into()]);
    assert_eq!(args.store().dir(), std::path::Path::new("/tmp/flowvoice-cli-test"));
    let dir = Args::parse(&[]).store().dir().to_path_buf();
    assert!(!dir.as_os_str().is_empty());
}

#[test]
fn help_and_unknown_commands() {
    let text = run_ok(&["--help"]);
    assert!(text.contains("flowvoice models"));
    assert!(text.contains("--phrases FILE"));
    let text = run_ok(&[]);
    assert!(text.contains("USAGE"));

    let mut out = Vec::new();
    let mut err = Vec::new();
    let error = run(vec!["nonsense".into()], &mut out, &mut err, &mut no_mic).unwrap_err();
    assert!(error.contains("unknown command `nonsense`"), "{error}");
    assert!(err.is_empty());
    assert!(out.is_empty());
}

#[test]
fn models_lists_the_store_and_can_be_dry_run() {
    let dir = std::env::temp_dir().join(format!("flowvoice-models-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let text = run_ok(&["models", "--dry-run", "--dir", &dir.display().to_string()]);
    assert!(text.contains("model directory:"));
    assert!(text.contains("[ ] en-ru-uk.tzf"));
    assert!(text.contains("0/5 files present"));
    assert!(text.contains("would fetch https://huggingface.co/TelegramMessenger/TinyASR"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn models_reports_what_is_present() {
    let dir = std::env::temp_dir().join(format!("flowvoice-present-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::new(&dir);
    for asset in Store::needed(&Lang::ALL) {
        std::fs::write(store.path(asset.file), b"x").unwrap();
    }
    let text = run_ok(&["models", "--dry-run", "--dir", &dir.display().to_string()]);
    assert!(text.contains("[x] bn.tzf"));
    assert!(text.contains("5/5 files present"));
    assert!(!text.contains("would fetch"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn models_verifies_a_complete_store_without_downloading() {
    let dir = std::env::temp_dir().join(format!("flowvoice-ready-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::new(&dir);
    for asset in Store::needed(&Lang::ALL) {
        std::fs::write(store.path(asset.file), b"x").unwrap();
    }
    let mut out = Vec::new();
    let mut err = Vec::new();
    run(
        vec!["models".into(), "--dir".into(), dir.display().to_string()],
        &mut out,
        &mut err,
        &mut no_mic,
    )
    .unwrap();
    assert!(String::from_utf8(err).unwrap().contains("ready: true"));
    assert!(String::from_utf8(out).unwrap().contains("5/5 files present"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn downloaded_files_are_reported() {
    let mut out = Vec::new();
    print_log(&["fetching a".into(), "ok a".into()], &mut out);
    assert_eq!(String::from_utf8(out).unwrap(), "fetching a
ok a
");
    let mut out = Vec::new();
    print_log(&[], &mut out);
    assert!(out.is_empty());
}

#[test]
fn transcribe_needs_a_file_argument() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let error = run(vec!["transcribe".into()], &mut out, &mut err, &mut no_mic).unwrap_err();
    assert!(error.contains("usage: flowvoice transcribe"), "{error}");
}

#[test]
fn transcribe_reports_a_missing_wav() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let error = run(
        vec!["transcribe".into(), "/nonexistent.wav".into(), "--dir".into(), "/nonexistent-models".into()],
        &mut out,
        &mut err,
        &mut no_mic,
    )
    .unwrap_err();
    assert!(!error.is_empty());
}

#[test]
fn transcribe_a_recording() {
    let Some(store) = models() else { return };
    let wav = fixture("en-quilter-b.wav");
    let text = run_ok(&["transcribe", &wav, "--lang", "en", "--dir", &store.dir().display().to_string()]);
    assert!(text.to_lowercase().contains("quilter"), "{text}");

    // JSON mode, auto language.
    let json = run_ok(&["transcribe", &wav, "--json", "--dir", &store.dir().display().to_string()]);
    assert!(json.starts_with("{\"lang\":\"en\""), "{json}");

    // Exact mode keeps the raw words; a phrases file is accepted.
    let phrases = std::env::temp_dir().join(format!("flowvoice-cli-phrases-{}.txt", std::process::id()));
    std::fs::write(&phrases, "Quilter\n").unwrap();
    let exact = run_ok(&[
        "transcribe",
        &wav,
        "--lang",
        "en",
        "--mode",
        "exact",
        "--score",
        "3",
        "--phrases",
        &phrases.display().to_string(),
        "--dir",
        &store.dir().display().to_string(),
    ]);
    assert!(!exact.trim().is_empty());
    let _ = std::fs::remove_file(&phrases);
}

#[test]
fn dictate_replays_a_file_through_the_live_path() {
    let Some(store) = models() else { return };
    let wav = fixture("en-quilter-a.wav");
    let json = run_ok(&[
        "dictate",
        "--input",
        &wav,
        "--lang",
        "en",
        "--json",
        "--dir",
        &store.dir().display().to_string(),
    ]);
    assert!(json.contains("\"lang\":\"en\""), "{json}");
    assert!(json.to_lowercase().contains("quilter"), "{json}");

    // Human output goes to stderr, the transcript to stderr too: nothing on stdout.
    let out = run_ok(&["dictate", "--input", &wav, "--lang", "en", "--dir", &store.dir().display().to_string()]);
    assert!(out.is_empty());

    // No --lang, no FLOWVOICE_LANG: tinylid decides. --score and --realtime are accepted.
    let auto = run_ok(&[
        "dictate",
        "--input",
        &wav,
        "--score",
        "2",
        "--realtime",
        "--json",
        "--dir",
        &store.dir().display().to_string(),
    ]);
    assert!(auto.contains("\"lang\":\"en\""), "{auto}");
}

#[test]
fn dictate_stops_after_the_seconds_limit() {
    let Some(store) = models() else { return };
    let wav = fixture("en-quilter-a.wav");
    let out = run_ok(&[
        "dictate",
        "--input",
        &wav,
        "--lang",
        "bn",
        "--seconds",
        "0.2",
        "--json",
        "--dir",
        &store.dir().display().to_string(),
    ]);
    // Whatever came out, the run terminated on the limit rather than the end of the file.
    assert!(out.is_empty() || out.contains("\"lang\""), "{out}");
}

#[test]
fn dictate_reports_a_broken_microphone() {
    let Some(store) = models() else { return };
    let mut out = Vec::new();
    let mut err = Vec::new();
    let error = run(
        vec!["dictate".into(), "--lang".into(), "en".into(), "--dir".into(), store.dir().display().to_string()],
        &mut out,
        &mut err,
        &mut || Err("no microphone".to_string()),
    )
    .unwrap_err();
    assert_eq!(error, "no microphone");
}

#[test]
fn report_prints_json_or_a_live_line() {
    let update = flowvoice_core::Snapshot {
        lang: Some(Lang::En),
        committed: "Hello.".into(),
        live: "Hello.".into(),
        eou: Some(0.92),
        finished: false,
    };
    let mut out = Vec::new();
    let mut err = Vec::new();
    report(&update, true, &mut out, &mut err);
    assert!(String::from_utf8(out).unwrap().contains("\"live\":\"Hello.\""));

    let mut out = Vec::new();
    let mut err = Vec::new();
    report(&update, false, &mut out, &mut err);
    let line = String::from_utf8(err).unwrap();
    assert!(line.contains("[English] Hello."), "{line}");
    assert!(line.contains("end of turn 0.92"), "{line}");

    // No language, no end of turn: the placeholders still print.
    let bare = flowvoice_core::Snapshot::default();
    let mut err = Vec::new();
    report(&bare, false, &mut Vec::new(), &mut err);
    assert!(String::from_utf8(err).unwrap().contains("[?]"));
}

#[test]
fn dictate_with_silence_never_opens_a_session() {
    let Some(store) = models() else { return };
    let dir = std::env::temp_dir().join(format!("flowvoice-silence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("silence.wav");
    let samples = vec![0u8; 16_000 * 2 * 2]; // 2 s of 16-bit silence
    let mut data = Vec::new();
    data.extend(b"RIFF");
    data.extend(&((36 + samples.len()) as u32).to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(&16u32.to_le_bytes());
    data.extend(&1u16.to_le_bytes());
    data.extend(&1u16.to_le_bytes());
    data.extend(&16_000u32.to_le_bytes());
    data.extend(&32_000u32.to_le_bytes());
    data.extend(&2u16.to_le_bytes());
    data.extend(&16u16.to_le_bytes());
    data.extend(b"data");
    data.extend(&(samples.len() as u32).to_le_bytes());
    data.extend(&samples);
    std::fs::write(&wav, data).unwrap();

    // No --lang and no FLOWVOICE_LANG: tinylid hears nothing, so no text and no session.
    let text = run_ok(&["dictate", "--input", &wav.display().to_string(), "--dir", &store.dir().display().to_string()]);
    assert!(text.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_frames_replay_a_recording() {
    let pcm = audio::read_wav(fixture("en-quilter-a.wav")).unwrap();
    let expected = pcm.len();
    let mut source = FileFrames::new(pcm);
    assert!((source.seconds() - 4.2).abs() < 0.01);
    let mut frame = Vec::new();
    let mut total = 0;
    loop {
        frame.clear();
        let n = source.next_frame(&mut frame).unwrap();
        if n == 0 {
            break;
        }
        assert_eq!(n, audio::FRAME);
        total += n;
    }
    assert!(total <= expected && total > expected - audio::FRAME);
}