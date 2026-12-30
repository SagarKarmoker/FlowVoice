# Models

FlowVoice runs TinyASR: INT4 Zipformer recognizer packs plus three shared helpers. Everything below lives in one
directory, downloaded once from Hugging Face, and never touched again unless you ask.

## What gets installed

| File | Size (gz) | On disk | Role |
| --- | --- | --- | --- |
| `en-ru-uk.tzf.gz` | 33.4 MB | 38.3 MB | recognizer pack for **English** (shares the pack with Russian and Ukrainian) |
| `bn.tzf.gz` | 35.8 MB | 40.1 MB | recognizer pack for **Bengali** |
| `silero_vad.onnx.gz` | 1.9 MB | 2.2 MB | voice activity detection (MIT) |
| `tinylid.bin.gz` | 3.9 MB | 4.4 MB | spoken language identification, 78 languages (4-bit Whisper-tiny encoder) |
| `tinypar.tpar.gz` | 0.7 MB | 0.8 MB | paragraph segmentation for long dictations |

75.7 MB compressed, about 86 MB on disk, ~120 MB in RAM once loaded. Bengali and English are both provisioned
automatically on first launch: the desktop app starts the download in the background and shows progress in the
widget and the Dictation tab. No tab detour, no manual step.

The files are gzipped on the Hugging Face side and must be **uncompressed** before `Models::load_file` — that is
handled by the downloader (`curl` + `gzip -dc`, or `tar -xzf … -O` on Windows, which ships no `gzip`). If you fetch
them by hand, decompress them yourself.

```bash
# what the app does, by hand
hf download TelegramMessenger/TinyASR models/bn.tzf.gz --local-dir /tmp/tinyasr
gzip -dc /tmp/tinyasr/models/bn.tzf.gz > "$XDG_DATA_HOME/flowvoice/models/bn.tzf"
```

## Where they live

| Platform | Directory |
| --- | --- |
| Linux | `$XDG_DATA_HOME/flowvoice/models` (usually `~/.local/share/flowvoice/models`) |
| macOS | `~/Library/Application Support/com.flowvoice.desktop/models` |
| Windows | `%APPDATA%\com.flowvoice.desktop\models` |

Overrides: `FLOWVOICE_DIR` (the *data* directory; models go in `$FLOWVOICE_DIR/models`) or `--dir` for the CLI.
`FLOWVOICE_MODELS` points the benchmark and tests straight at a directory of model files.

## Downloading

- **Desktop app**: automatic on launch, also available as **Download** in the Models tab. Progress is reported per
  file over the `flowvoice://models` event.
- **CLI**: `flowvoice models` (add `--dry-run` to see what is missing). `flowvoice transcribe` and `flowvoice dictate`
  provision what they need before they start.
- **Manual**: the URLs are in `crates/flowvoice-core/src/store.rs` (`HF_BASE` + each `Asset::url`).

Downloads that fail leave no partial model behind: the `.part.gz` is removed and the command returns the reason.
Re-running resumes from whatever is still missing.

## Languages inside a pack

`en-ru-uk.tzf` has three languages; a session uses exactly one. `Models::langs()` reports the codes the file names
(`en`, `ru`, `uk`). If you only ever dictate English, you still get the 38 MB pack — TinyASR's packs are not
split per language.

## Fine-tuning on your own voice

The upstream Hugging Face repository ships float32 checkpoints and training recipes:

```bash
hf download TelegramMessenger/TinyASR --include "checkpoints/float32/en-ru-uk/*" --local-dir /tmp/bn-ft
# then, in a clone of github.com/dkaraush/tinyasr:
EXP_DIR=$PWD/exp/finetune INIT_CKPT=/tmp/bn-ft/checkpoints/float32/en-ru-uk/model.safetensors \
TOK_DIR=/tmp/bn-ft/checkpoints/float32/en-ru-uk/tokenizer MIX_JSON=$PWD/data/mix.json \
DEV_CUTS=$PWD/data/valid.jsonl.gz MODEL_LANGS=en GPUS=0 \
bash train/finetune.sh --dry-run
```

Quantisation-aware training and export back to `.tzf.gz` are part of the same recipes. A fine-tuned pack drops
into the models directory with the same file name and is picked up on the next launch — nothing in FlowVoice needs
to change.

Checkpoints are ~250 MB each, so fine-tuning is a separate, deliberate task; it is not part of the app build.

## Versions

The library and the model files are versioned together (`tinyasr_version()` = 10). A model file from a newer
TinyASR than the vendored library, or a corrupted file, makes `Models::load_file` return an error and the app reports
it in the widget — it never crashes. Updating the vendored crate: see
[installation.md](installation.md#updating-tinyasr).

## Licences

- TinyASR library **and** the model files: Apache-2.0.
- Training data: mostly YODAS v3 (Creative Commons YouTube audio, **CC BY 3.0**) — keep the attribution when you
  redistribute the models or a product containing them.
- Silero VAD: MIT.

FlowVoice's own code is Apache-2.0. The About tab shows the licences in-app.