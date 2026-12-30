# Benchmark: speed and accuracy, English + Bengali

Measured on this machine with the models shipped by the app, on real audio files that live in `benchmark/audio/`.
Reproduce with:

```bash
cargo run --release -p flowvoice-benchmark -- \
  --lang en "benchmark/audio/en-a.wav:Mister Quilter is the apostle of the middle classes and we are glad to welcome his gospel" \
  --lang bn "benchmark/audio/bn-medium.wav:আজ সকালে আমি অফিসে গিয়েছিলাম। ..."
```

`scripts/make-samples.sh` regenerates every clip (English from the LibriSpeech fixtures, Bengali with `edge-tts`).

## Machine

| | |
| --- | --- |
| CPU | AMD Ryzen 5 5600G (6 cores / 12 threads) |
| Cores reported | 12 |
| OS | Linux x86_64 |
| Threads used by the app | 8 (`min(cores, 8)`, see `flowvoice_core::engine`) |
| Models | `en-ru-uk.tzf` + `bn.tzf`, INT4, Silero VAD, tinylid, tinypar |

## Audio clips

| clip | language | length | source | reference words |
| --- | --- | --- | --- | --- |
| `en-a.wav` | English | 5.86 s | LibriSpeech dev-clean 1272-128104-0000 (public domain) | 17 |
| `en-b.wav` | English | 4.82 s | LibriSpeech dev-clean 1272-128104-0001 (public domain) | 10 |
| `en-long.wav` | English | 10.67 s | the two above, back to back | 27 |
| `bn-short.wav` | Bengali | 5.88 s | `edge-tts` bn-BD-NabanitaNeural | 12 |
| `bn-medium.wav` | Bengali | 11.66 s | `edge-tts` bn-BD-NabanitaNeural | 24 |
| `bn-long.wav` | Bengali | 26.26 s | `edge-tts` bn-BD-NabanitaNeural | 60 |

The Bengali clips are synthetic speech, so their WER is optimistic compared with a real microphone in a room; the
English clips are real recording-studio speech read aloud, which is the harder, more representative case. Neither is
accented Indian English or spontaneous Bengali, so treat the numbers as *engine* performance, not a promise about
your own voice.

## File transcription (`Transcription`, full-context pass, beam 4)

| clip | audio s | wall s | realtime | words | WPM (speech) | WPM (throughput) | WER | CER |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| en-a.wav | 5.86 | 0.077 | **76.1×** | 17 | 174 | 13 263 | 5.9% | 4.5% |
| en-b.wav | 4.82 | 0.138 | **34.9×** | 10 | 125 | 4 343 | 10.0% | 6.5% |
| en-long.wav | 10.67 | 0.209 | **51.1×** | 27 | 152 | 7 765 | 7.4% | 5.3% |
| bn-short.wav | 5.88 | 0.155 | **37.8×** | 12 | 122 | 4 633 | 16.7% | 3.1% |
| bn-medium.wav | 11.66 | 0.303 | **38.5×** | 24 | 123 | 4 757 | 0.0% | 0.0% |
| bn-long.wav | 26.26 | 0.715 | **36.7×** | 60 | 137 | 5 032 | 0.0% | 0.0% |

How to read the columns:

- **realtime**: audio seconds ÷ wall seconds. 36× means a minute of speech takes 1.6 s to transcribe.
- **WPM (speech)**: the speaker's own pace — 122–174 words per minute, i.e. normal dictation speed, 2–3× faster than
  typing (45 wpm on a keyboard).
- **WPM (throughput)**: words produced per minute of *CPU time* — 4 300–13 300. This is the number that matters for
  batch work: an hour of audio lands in about 1–2 minutes.
- **WER / CER**: word / character error rate against the reference transcript (case- and punctuation-insensitive).
  `bn-short` loses 2 of 12 words: the brand name `ফ্লোভয়েস` comes out `ফ্লোভেস`, and `দেয়` becomes `দেয়া` — both are
  exactly what the app's Dictionary fixes (`ফ্লোভেস → ফ্লোভয়েস` is the shipped example). The two longer Bengali
  clips are word-perfect.

## Thread scaling (file transcription)

| clip | 1 thread | 4 threads | 8 threads |
| --- | --- | --- | --- |
| en-a.wav | 39.8× | 79.5× | 76.1× |
| en-b.wav | 15.3× | 34.8× | 34.9× |
| en-long.wav | 24.2× | 53.6× | 51.1× |
| bn-short.wav | 16.4× | 34.8× | 37.8× |
| bn-medium.wav | 15.8× | 33.5× | 38.5× |
| bn-long.wav | 15.9× | 34.0× | 36.7× |

Four threads capture almost all of the gain (2.1–2.2× over one thread); eight add a few percent. On a laptop with
4 performance cores, expect the "4 threads" column. TinyASR itself reports ~155× realtime on an Apple M5 Pro with
4 threads, so this table is dominated by the CPU, not by the engine.

## Live dictation (`Session`, the path used while you speak)

Audio fed as 20 ms frames, as fast as the engine accepts them, with 8 threads:

| clip | audio s | decode s | realtime | first words at | finalize (end-of-turn) | total s |
| --- | --- | --- | --- | --- | --- | --- |
| en-a.wav | 5.86 | 1.073 | 5.5× | 0.07 s | 0.143 s | 1.073 |
| en-b.wav | 4.82 | 0.769 | 6.3× | 0.11 s | 0.117 s | 0.769 |
| en-long.wav | 10.67 | 1.880 | 5.7× | 0.07 s | 0.124 s | 1.880 |
| bn-short.wav | 5.88 | 1.211 | 4.9× | 0.02 s | 0.280 s | 1.211 |
| bn-medium.wav | 11.66 | 3.839 | 3.0× | 0.02 s | 0.450 s | 3.839 |
| bn-long.wav | 26.26 | 11.272 | 2.3× | 0.02 s | 0.544 s | 11.272 |

- **realtime** here is throughput headroom, not latency: in the app the audio arrives at 1× realtime, so the session
  spends at most 1/2.3 = 43% of one core on the hardest clip (Bengali, 26 s) and ~18% on English.
- **first words at**: how long after the first frame the first partial text was painted in the widget.
- **finalize**: how long the end-of-turn pass takes once the speaker stops — the user-visible "insert" delay.
  English inserts in ~0.12 s, Bengali in ~0.3–0.5 s.

## What this means for the product

- The engine is not the bottleneck on any of these clips: even a 6-year-old mid-range desktop decodes 2–6× faster
  than real time while streaming, and 35–76× offline.
- Accuracy is within the published TinyASR band (FLEURS WER 7.8 / CV17 13.5 for English). The dictionary exists for
  the words that no general model knows: names, brands, product vocabulary.
- Bengali and English cost about the same (36–38× vs 35–76×); there is no reason to gate Bengali behind a
  "premium" tier.
- The 2–3× typing-speed advantage is real *if* the pipeline stays out of the way: the measured finalize latency
  (0.12–0.54 s) is small enough to insert on end-of-turn instead of waiting for a key release.