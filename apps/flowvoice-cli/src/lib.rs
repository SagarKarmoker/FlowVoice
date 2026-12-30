//! `flowvoice` command line, as a library so the argument handling and output can be tested.
//!
//! Everything that touches the OS (microphone, models on disk, network) is injected: [`run`] takes an output sink
//! and a microphone factory, and the tests hand it files.

use std::io::Write;
use std::time::Instant;

use flowvoice_core::store::size_label;
use flowvoice_core::{audio, Engine, Lang, Snapshot, Store, SAMPLE_RATE};
use flowvoice_refine::Mode;

/// A source of 20 ms frames: the microphone, or a file replayed frame by frame.
pub trait Frames {
    /// Fill `dst` with the next frame; returns the number of samples (0 at end of stream).
    fn next_frame(&mut self, dst: &mut Vec<f32>) -> Result<usize, String>;
}

/// Reads a WAV file as if it were a microphone.
pub struct FileFrames {
    pcm: Vec<f32>,
    pos: usize,
}

impl FileFrames {
    pub fn new(pcm: Vec<f32>) -> FileFrames {
        FileFrames { pcm, pos: 0 }
    }

    pub fn seconds(&self) -> f64 {
        self.pcm.len() as f64 / SAMPLE_RATE as f64
    }
}

impl Frames for FileFrames {
    fn next_frame(&mut self, dst: &mut Vec<f32>) -> Result<usize, String> {
        let end = (self.pos + audio::FRAME).min(self.pcm.len());
        let n = end - self.pos;
        dst.extend_from_slice(&self.pcm[self.pos..end]);
        self.pos = end;
        Ok(n)
    }
}

/// Flags that take a value (`--lang en` or `--lang=en`); everything else is a boolean.
pub const VALUED: &[&str] = &["lang", "seconds", "dir", "phrases", "score", "input", "mode"];

pub struct Args {
    opts: Vec<(String, Option<String>)>,
    pub positional: Vec<String>,
}

impl Args {
    pub fn parse(args: &[String]) -> Args {
        let mut opts = Vec::new();
        let mut positional = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            i += 1;
            let Some(rest) = arg.strip_prefix("--") else {
                positional.push(arg.clone());
                continue;
            };
            if let Some((name, value)) = rest.split_once('=') {
                opts.push((name.to_string(), Some(value.to_string())));
            } else if VALUED.contains(&rest) {
                let value = args.get(i).cloned();
                i += usize::from(value.is_some());
                opts.push((rest.to_string(), value));
            } else {
                opts.push((rest.to_string(), None));
            }
        }
        Args { opts, positional }
    }

    pub fn has(&self, name: &str) -> bool {
        self.opts.iter().any(|(key, _)| key == name)
    }

    pub fn value(&self, name: &str) -> Option<String> {
        self.opts.iter().find(|(key, _)| key == name)?.1.clone()
    }

    pub fn store(&self) -> Store {
        match self.value("dir") {
            Some(dir) => Store::new(dir),
            None => Store::new(Store::default_dir()),
        }
    }

    /// `--lang`: `None` for auto (or absent), an error for anything unsupported.
    pub fn lang(&self) -> Result<Option<Lang>, String> {
        match self.value("lang") {
            None => Ok(None),
            Some(code) if code == "auto" => Ok(None),
            Some(code) => {
                Lang::parse(&code).map(Some).ok_or_else(|| format!("unsupported language `{code}` (en, bn)"))
            }
        }
    }

    /// `--phrases FILE`: one custom word per line.
    pub fn phrases(&self) -> Result<Vec<String>, String> {
        let Some(path) = self.value("phrases") else { return Ok(Vec::new()) };
        let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
        Ok(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect())
    }

    pub fn mode(&self) -> Mode {
        Mode::parse(&self.value("mode").unwrap_or_else(|| "refine".into()))
    }
}

pub fn help() -> String {
    format!(
        "\
flowvoice {version} — on-device dictation for English + Bengali

USAGE:
  flowvoice models [--dry-run] [--dir PATH]     show / fetch the model files from Hugging Face
  flowvoice transcribe FILE.wav [--lang en|bn] [--phrases PATH] [--score S] [--mode exact|refine] [--json]
  flowvoice dictate [--lang en|bn] [--seconds N] [--input FILE.wav] [--realtime] [--phrases PATH] [--json]

  Without --lang, the spoken language is picked by tinylid between the loaded models.
  --phrases FILE: one custom word per line (names, jargon) to bias the recognizer.
  --score S:       bias strength for those words (0 = default, try 3-5 for stubborn names).

ENVIRONMENT:
  FLOWVOICE_DIR   data directory (default: $XDG_DATA_HOME/flowvoice)
  FLOWVOICE_LANG  default language for `dictate`
",
        version = env!("CARGO_PKG_VERSION")
    )
}

/// Run one command. `open_mic` is called only when there is no `--input` file.
pub fn run(
    args: Vec<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
    open_mic: &mut dyn FnMut() -> Result<Box<dyn Frames>, String>,
) -> Result<(), String> {
    let Some(command) = args.first().cloned() else {
        let _ = write!(out, "{}", help());
        return Ok(());
    };
    let rest = &args[1..];
    let parsed = Args::parse(rest);
    match command.as_str() {
        "models" => models(&parsed, out, err),
        "transcribe" => transcribe(&parsed, out, err),
        "dictate" => dictate(&parsed, out, err, open_mic),
        "-h" | "--help" | "help" => {
            let _ = write!(out, "{}", help());
            Ok(())
        }
        other => Err(format!("unknown command `{other}` (try `flowvoice --help`)")),
    }
}

fn models(args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), String> {
    let store = args.store();
    let _ = writeln!(out, "model directory: {}", store.dir().display());
    print_status(&store, out);
    if args.has("dry-run") {
        print_missing(&store, out);
        return Ok(());
    }
    let log = store.ensure_logged(&Lang::ALL, &mut flowvoice_core::download::fetch)?;
    print_log(&log, out);
    let _ = writeln!(err, "ready: {}", store.is_ready(&Lang::ALL));
    Ok(())
}

/// The `[x] file size` table.
pub fn print_status(store: &Store, out: &mut dyn Write) -> usize {
    let needed = Store::needed(&Lang::ALL);
    let mut present = 0;
    for asset in &needed {
        let path = store.path(asset.file);
        let exists = path.exists();
        present += usize::from(exists);
        let _ = writeln!(out, "  [{}] {:<18} {:>10}", if exists { "x" } else { " " }, asset.file, size_label(&path));
    }
    let _ = writeln!(out, "{present}/{} files present", needed.len());
    present
}

/// What a `--dry-run` would fetch.
pub fn print_missing(store: &Store, out: &mut dyn Write) {
    for asset in store.missing(&Lang::ALL) {
        let _ = writeln!(out, "  would fetch {}", asset.url());
    }
}

/// One line per file the store fetched.
pub fn print_log(log: &[String], out: &mut dyn Write) {
    for line in log {
        let _ = writeln!(out, "{line}");
    }
}

fn transcribe(args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), String> {
    let path = args.positional.first().ok_or("usage: flowvoice transcribe FILE.wav [--lang en|bn]")?;
    let hint = args.lang()?;
    let store = args.store();
    store.ensure(&Lang::ALL)?;

    let pcm = audio::read_wav(path)?;
    let seconds = pcm.len() as f64 / SAMPLE_RATE as f64;
    let _ = writeln!(err, "{path}: {seconds:.1} s of audio");

    let started = Instant::now();
    let mut engine = Engine::load(store, &Lang::ALL)?;
    engine.set_phrases(args.phrases()?);
    if let Some(score) = args.value("score").and_then(|s| s.parse::<f32>().ok()) {
        engine.set_score(score);
    }
    let (lang, text) = engine.transcribe(&pcm, hint)?;
    let text = flowvoice_refine::Processor::new(args.mode()).process(&text);
    let _ = writeln!(err, "{} ({:.2}x realtime)", lang.label(), seconds / started.elapsed().as_secs_f64());

    if args.has("json") {
        let _ = writeln!(
            out,
            "{{\"lang\":\"{}\",\"text\":\"{}\"}}",
            lang.code(),
            flowvoice_core::engine::json_escape(&text)
        );
    } else {
        let _ = writeln!(out, "{text}");
    }
    Ok(())
}

fn dictate(
    args: &Args,
    out: &mut dyn Write,
    err: &mut dyn Write,
    open_mic: &mut dyn FnMut() -> Result<Box<dyn Frames>, String>,
) -> Result<(), String> {
    let hint = match args.lang()? {
        Some(lang) => Some(lang),
        None => std::env::var("FLOWVOICE_LANG").ok().and_then(|code| Lang::parse(&code)),
    };
    let limit = args.value("seconds").and_then(|s| s.parse::<f64>().ok());
    let store = args.store();
    store.ensure(&Lang::ALL)?;

    let mut engine = Engine::load(store, &Lang::ALL)?;
    engine.set_phrases(args.phrases()?);
    if let Some(score) = args.value("score").and_then(|s| s.parse::<f32>().ok()) {
        engine.set_score(score);
    }
    let processor = flowvoice_refine::Processor::new(args.mode());
    let json = args.has("json");
    let realtime = args.has("realtime");

    let mut dictation = engine.dictate(hint)?;
    let mut source: Box<dyn Frames> = match args.value("input") {
        Some(path) => Box::new(FileFrames::new(audio::read_wav(&path)?)),
        None => open_mic()?,
    };

    let started = Instant::now();
    let mut frame = Vec::with_capacity(audio::FRAME);
    let mut snapshot: Option<Snapshot> = None;

    loop {
        if let Some(limit) = limit
            && started.elapsed().as_secs_f64() >= limit
        {
            break;
        }
        frame.clear();
        if source.next_frame(&mut frame)? == 0 {
            break;
        }
        if realtime {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if let Some(update) = dictation.push(&frame) {
            report(&update, json, out, err);
            snapshot = Some(update);
        }
    }

    let last = dictation.finish().or(snapshot);
    let text = last.as_ref().map(|s| s.committed.clone()).unwrap_or_default();
    let text = processor.process(&text);
    if let Some(update) = last {
        let finished = Snapshot { committed: text.clone(), live: text.clone(), finished: true, ..update };
        report(&finished, json, out, err);
    }
    if !json {
        let _ = writeln!(err, "\n{text}");
    }
    Ok(())
}

/// Print one snapshot: JSON on stdout, or the live line on stderr for a human.
pub fn report(update: &Snapshot, json: bool, out: &mut dyn Write, err: &mut dyn Write) {
    if json {
        let _ = writeln!(out, "{}", update.to_json());
        return;
    }
    let language = update.lang.map(|lang| lang.label()).unwrap_or("?");
    let mut line = format!("[{language}] {}", update.live);
    if let Some(p) = update.eou
        && p > 0.5
    {
        line.push_str(&format!("  (end of turn {p:.2})"));
    }
    let _ = write!(err, "\r\x1b[K{line}");
    let _ = err.flush();
}

