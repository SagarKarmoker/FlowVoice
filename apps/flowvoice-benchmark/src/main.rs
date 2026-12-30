//! `flowvoice-bench`: how fast and how accurate, per audio file, on this machine.
//!
//! Two measurements per clip:
//! - **File transcription** (`Transcription`, the full-context pass) — wall time, realtime factor, words per minute
//!   of audio, and WER/CER against the reference text when one is given.
//! - **Live dictation** (`Session`, the path the desktop app uses while you speak) — the same clip fed as 20 ms
//!   frames as fast as the engine takes them, plus the latency from the first word to the end.
//!
//! Usage:
//!   flowvoice-bench [--threads N] [--lang en|bn] FILE.wav[:REFERENCE TEXT] ...
//!
//! Without `:REFERENCE`, accuracy is not reported. The reference is the plain transcript, so quote it:
//!   flowvoice-bench en.wav:"Mister Quilter is the apostle of the middle classes"

use std::time::Instant;

use flowvoice_core::{audio, Engine, Lang, Store, SAMPLE_RATE};

struct Case {
    path: String,
    lang: Option<Lang>,
    reference: Option<String>,
}

struct Row {
    name: String,
    lang: Lang,
    seconds: f64,
    text: String,
    wall: f64,
    words: usize,
    reference: Option<String>,
}

fn main() {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    // The app's own default: the physical cores, capped at 8 (see `flowvoice_core::engine`).
    let mut threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let mut forced_lang: Option<Lang> = None;
    let mut cases = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].clone();
        i += 1;
        match arg.as_str() {
            "--threads" => {
                threads = args.get(i).and_then(|n| n.parse().ok()).unwrap_or(threads);
                i += 1;
            }
            "--lang" => {
                forced_lang = args.get(i).and_then(|code| Lang::parse(code));
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: flowvoice-bench [--threads N] [--lang en|bn] FILE.wav[:REFERENCE TEXT] ...");
                return;
            }
            _ => {
                let (path, reference) = match arg.split_once(':') {
                    Some((path, text)) if !text.is_empty() => (path.to_string(), Some(text.to_string())),
                    _ => (arg.clone(), None),
                };
                cases.push(Case { lang: forced_lang.or_else(|| infer_lang(&path)), path, reference });
            }
        }
    }
    args.clear();

    run(threads, cases);
}

/// `bn-…` files are Bengali, everything else English, unless `--lang` says otherwise.
fn infer_lang(path: &str) -> Option<Lang> {
    let name = std::path::Path::new(path).file_name()?.to_string_lossy().to_lowercase();
    if name.starts_with("bn") || name.contains("bengali") {
        Some(Lang::Bn)
    } else {
        Some(Lang::En)
    }
}

fn store() -> Store {
    if let Some(dir) = std::env::var_os("FLOWVOICE_MODELS") {
        return Store::new(dir);
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
    if repo.is_dir() { Store::new(repo) } else { Store::new(Store::default_dir()) }
}

fn run(threads: usize, cases: Vec<Case>) {
    if cases.is_empty() {
        eprintln!("nothing to do: pass wav files");
        return;
    }
    let store = store();
    if !store.is_ready(&Lang::ALL) {
        eprintln!("models missing: run `flowvoice models` first ({})", store.dir().display());
        std::process::exit(1);
    }

    println!("## Benchmarks\n");
    println!("- cpu: {}", cpu_model());
    println!("- cores: {} (threads used: {})", std::thread::available_parallelism().map_or(0, |n| n.get()), threads);
    println!("- os: {} {}", std::env::consts::OS, std::env::consts::ARCH);
    println!();

    let mut engine = Engine::load_with_threads(store.clone(), &Lang::ALL, threads).expect("models");

    println!("### File transcription (full-context pass)\n");
    println!("| clip | lang | audio s | wall s | realtime | words | WPM (speech) | WPM (throughput) | WER | CER |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");

    let mut rows = Vec::new();
    for case in &cases {
        let pcm = match audio::read_wav(&case.path) {
            Ok(pcm) => pcm,
            Err(error) => {
                eprintln!("skip {}: {error}", case.path);
                continue;
            }
        };
        let seconds = pcm.len() as f64 / SAMPLE_RATE as f64;
        let started = Instant::now();
        let (lang, text) = match engine.transcribe(&pcm, case.lang) {
            Ok(result) => result,
            Err(error) => {
                eprintln!("skip {}: {error}", case.path);
                continue;
            }
        };
        let wall = started.elapsed().as_secs_f64();
        let words = count_words(&text);
        rows.push(Row {
            name: clip_name(&case.path),
            lang,
            seconds,
            text: text.clone(),
            wall,
            words,
            reference: case.reference.clone(),
        });
        let (wer, cer) = match &case.reference {
            Some(reference) => (format!("{:.1}%", word_error_rate(reference, &text) * 100.0), format!("{:.1}%", char_error_rate(reference, &text) * 100.0)),
            None => ("-".to_string(), "-".to_string()),
        };
        println!(
            "| {} | {} | {:.2} | {:.3} | {:.1}× | {} | {:.0} | {:.0} | {} | {} |",
            clip_name(&case.path),
            label(lang),
            seconds,
            wall,
            seconds / wall,
            words,
            words as f64 / seconds * 60.0,
            words as f64 / wall * 60.0,
            wer,
            cer
        );
    }

    println!();
    println!("### Live dictation (streaming session, same audio fed as 20 ms frames)\n");
    println!("| clip | lang | audio s | decode s | realtime | first words at | finalize s | total s |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");

    let mut engine = Engine::load_with_threads(store, &Lang::ALL, threads).expect("models");
    for case in &cases {
        let Ok(pcm) = audio::read_wav(&case.path) else { continue };
        let seconds = pcm.len() as f64 / SAMPLE_RATE as f64;
        let started = Instant::now();
        let Ok(mut dictation) = engine.dictate(case.lang) else { continue };
        let mut frame = Vec::with_capacity(audio::FRAME);
        let mut first: Option<f64> = None;
        for chunk in pcm.chunks(audio::FRAME) {
            if chunk.len() < audio::FRAME {
                break;
            }
            frame.clear();
            frame.extend_from_slice(chunk);
            if let Some(snapshot) = dictation.push(&frame)
                && first.is_none()
                && !snapshot.live.trim().is_empty()
            {
                first = Some(started.elapsed().as_secs_f64());
            }
        }
        let before_finish = started.elapsed().as_secs_f64();
        let _ = dictation.finish();
        let wall = started.elapsed().as_secs_f64();
        println!(
            "| {} | {} | {:.2} | {:.3} | {:.1}× | {} | {:.3} | {:.3} |",
            clip_name(&case.path),
            label(dictation.lang().unwrap_or_else(|| case.lang.unwrap_or(Lang::En))),
            seconds,
            before_finish,
            seconds / before_finish,
            first.map_or("-".to_string(), |t| format!("{t:.2} s")),
            before_finish,
            wall - before_finish
        );
    }

    println!();
    println!("### Transcripts\n");
    for row in &rows {
        println!("**{}** ({}, {:.1} s of audio)", row.name, label(row.lang), row.seconds);
        println!();
        println!("> {}", row.text.trim());
        println!();
        if let Some(reference) = &row.reference {
            println!("reference: {}", reference.trim());
            println!();
        }
    }
}

fn clip_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |name| name.to_string_lossy().to_string())
}

fn label(lang: Lang) -> &'static str {
    lang.code()
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines().find(|line| line.starts_with("model name")).map(|line| {
                line.split_once(':').map_or(line, |(_, value)| value).trim().to_string()
            })
        })
        .unwrap_or_else(|| "unknown cpu".to_string())
}

/// Words as a human counts them: whitespace separated, punctuation ignored.
fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|word| !word.is_empty())
        .collect()
}

fn count_words(text: &str) -> usize {
    words(text).len()
}

fn word_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let (r, h) = (words(reference), words(hypothesis));
    if r.is_empty() {
        return if h.is_empty() { 0.0 } else { 1.0 };
    }
    levenshtein(&r, &h) as f64 / r.len() as f64
}

fn char_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let norm = |text: &str| -> Vec<char> {
        text.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).map(|c| c.to_ascii_lowercase()).collect()
    };
    let (r, h) = (norm(reference), norm(hypothesis));
    if r.is_empty() {
        return if h.is_empty() { 0.0 } else { 1.0 };
    }
    levenshtein(&r, &h) as f64 / r.len() as f64
}

fn levenshtein<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, left) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, right) in b.iter().enumerate() {
            let cost = usize::from(left != right);
            current[j + 1] = (previous[j] + cost).min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}