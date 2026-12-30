# CLI: `flowvoice`

The same core as the app, for the terminal, scripts and CI. Useful for verifying that the engine works before blaming
the UI, and for batch transcription.

```bash
cargo build --release -p flowvoice-cli     # or: cargo run --release -p flowvoice-cli -- …
./target/release/flowvoice --help
```

## Commands

### `flowvoice models`

Shows the model store, then fetches what is missing.

```bash
flowvoice models                 # status + download
flowvoice models --dry-run       # status + URLs only, no network
flowvoice models --dir ./models  # keep the models with the project
```

```
model directory: /home/you/.local/share/flowvoice/models
  [x] bn.tzf                   39.2 MiB
  [x] en-ru-uk.tzf             37.4 MiB
  [x] silero_vad.onnx           2.1 MiB
  [x] tinylid.bin               4.2 MiB
  [x] tinypar.tpar              0.8 MiB
5/5 files present
```

`ready: true/false` goes to stderr when it actually downloads.

### `flowvoice transcribe FILE.wav`

Full-context transcription of a recording (`Transcription`, beam 4), printed to stdout.

```bash
flowvoice transcribe talk.wav
flowvoice transcribe talk.wav --lang bn
flowvoice transcribe talk.wav --json
flowvoice transcribe talk.wav --mode exact --phrases words.txt --score 3
```

- Accepts PCM 8/16/24/32-bit and float 32/64-bit, any rate, mono or multi-channel (mixed down, resampled to 16 kHz).
- `--lang` pins the language; otherwise tinylid decides.
- `--json` prints `{"lang":"en","text":"…"}`.
- Progress and the realtime factor go to stderr.

### `flowvoice dictate`

The live path (`Session`): partials, end-of-turn, dictionary — exactly what the desktop widget does.

```bash
flowvoice dictate                      # microphone; Enter or Ctrl-C stops
flowvoice dictate --lang bn --seconds 20
flowvoice dictate --input talk.wav     # replay a file through the live path
flowvoice dictate --input talk.wav --realtime --json
```

- `--input FILE` replays a file as if it were the microphone — the way to test dictation without speaking.
- `--realtime` sleeps 20 ms per frame, so `--input` behaves like a real microphone (useful for watching the widget
  path or measuring how it keeps up).
- `--json` prints one JSON object per update on stdout, nothing else.

JSON update (from `Snapshot::to_json`):

```json
{"lang":"bn","committed":"আমি আমার কম্পিউটারে","live":"আমি আমার কম্পিউটারে বাংলায় কথা বলতে চাই।","eou":0.62,"finished":false}
```

`committed` is final, `live` is what to paint, `eou` is P(the speaker finished) at the last pause, `finished` is set
on the last update of a dictation.

## Flags

| Flag | Applies to | Meaning |
| --- | --- | --- |
| `--dir PATH` | all | model directory (default `$XDG_DATA_HOME/flowvoice/models`) |
| `--lang en\|bn\|auto` | transcribe, dictate | pin the language (default: tinylid decides) |
| `--phrases FILE` | transcribe, dictate | one custom word per line |
| `--score S` | transcribe, dictate | bias strength, `0` = tinyasr default (try 3–5) |
| `--mode exact\|refine` | transcribe, dictate | text processor (default `refine`) |
| `--json` | transcribe, dictate | machine-readable output |
| `--seconds N` | dictate | stop after N seconds |
| `--input FILE.wav` | dictate | replay a file instead of the microphone |
| `--realtime` | dictate | pace `--input` at 20 ms per frame |
| `--dry-run` | models | list what would be fetched |
| `-h`, `--help` | — | usage |

## Environment

| Variable | Effect |
| --- | --- |
| `FLOWVOICE_DIR` | data directory; models go in `$FLOWVOICE_DIR/models` |
| `FLOWVOICE_LANG` | default language for `dictate` when `--lang` is absent |
| `FLOWVOICE_MODELS` | directory of model files, used by the benchmark and tests |

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | success (including "nothing heard" for an empty dictation) |
| 1 | any error: missing models, unreadable WAV, no microphone, unknown command |

Errors print as `flowvoice: <reason>` on stderr.

## Benchmark

```bash
cargo run --release -p flowvoice-benchmark -- \
  --lang en "benchmark/audio/en-a.wav:Mister Quilter is the apostle of the middle classes …" \
  --lang bn "benchmark/audio/bn-long.wav:বাংলা ভাষা আমাদের মাতৃভাষা। …"
```

Prints markdown tables: realtime factor, WPM, WER/CER, and live-session latency. Numbers for this machine are in
[benchmark.md](benchmark.md); regenerate the audio with `./scripts/make-samples.sh`.