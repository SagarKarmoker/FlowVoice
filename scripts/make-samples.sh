# WAV files for the benchmark: real LibriSpeech speech (public domain) and Bengali speech.
#
#   ./scripts/make-samples.sh
#
# English: the two fixtures in crates/flowvoice-core/tests/fixtures (LibriSpeech dev-clean, public domain), plus a
# longer file made by joining them and leaving a pause, which is what dictation looks like.
# Bengali: generated with edge-tts (install: python3 -m venv .venv && .venv/bin/pip install edge-tts) from the texts
# below, so the reference transcript is known; needs `gst-launch-1.0` to decode the mp3.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=${FLOWVOICE_BENCH_DIR:-benchmark/audio}
mkdir -p "$OUT"

fixtures=crates/flowvoice-core/tests/fixtures
cp "$fixtures/en-quilter-a.wav" "$OUT/en-short.wav"
cp "$fixtures/en-quilter-b.wav" "$OUT/en-medium.wav"

# English long: both clips back to back (their trailing pauses act as sentence ends).
python3 - "$OUT/en-short.wav" "$OUT/en-medium.wav" "$OUT/en-long.wav" <<'PY'
import struct, sys
out, *inputs = sys.argv[3], sys.argv[1], sys.argv[2]
frames = []
fmt = None
for path in inputs:
    raw = open(path, "rb").read()
    pos, data = 12, b""
    while pos + 8 <= len(raw):
        cid = raw[pos:pos + 4]
        size = struct.unpack("<I", raw[pos + 4:pos + 8])[0]
        body = raw[pos + 8:pos + 8 + size]
        if cid == b"fmt ":
            fmt = body
        elif cid == b"data":
            data = body
        pos += 8 + size + (size & 1)
    frames.append(data)
payload = b"".join(frames) + b"\x00" * (16000 * 2 // 2)
header = b"RIFF" + struct.pack("<I", 36 + len(payload)) + b"WAVEfmt " + struct.pack("<I", len(fmt)) + fmt
header += b"data" + struct.pack("<I", len(payload))
open(out, "wb").write(header + payload)
PY

# Bengali: three lengths, known transcripts (see docs/benchmark.md).
tts() {
  local name=$1 text=$2 minutes=$3
  local mp3="$OUT/$name.mp3"
  edge-tts --voice bn-BD-NabanitaNeural --text "$text" --write-media "$mp3"
  gst-launch-1.0 -q filesrc location="$mp3" ! decodebin ! audioconvert ! audioresample \
    ! audio/x-raw,rate=16000,channels=1,format=S16LE ! wavenc ! filesink location="$OUT/$name.wav"
  rm -f "$mp3"
  echo "wrote $OUT/$name.wav ($minutes)"
}

EDGE=${EDGE_TTS:-edge-tts}
if command -v "$EDGE" >/dev/null || [[ -x .venv/bin/edge-tts ]]; then
  EDGE=${EDGE_TTS:-$(command -v "$EDGE" || echo .venv/bin/edge-tts)}
  export PATH="$(dirname "$EDGE"):$PATH"
  tts bn-short \
    "আমি আমার কম্পিউটারে বাংলায় কথা বলতে চাই। ফ্লোভয়েস আমার কথা লিখে দেয়।" "short"
  tts bn-medium \
    "আজ সকালে আমি অফিসে গিয়েছিলাম। সেখানে আমার সহকর্মীদের সঙ্গে একটি নতুন প্রকল্প নিয়ে আলোচনা করেছি। আমরা সিদ্ধান্ত নিয়েছি যে আগামী সপ্তাহে কাজ শুরু করব।" "medium"
  tts bn-long \
    "বাংলা ভাষা আমাদের মাতৃভাষা। এই ভাষায় আমরা কথা বলি, লিখি এবং স্বপ্ন দেখি। প্রযুক্তির এই যুগে আমাদের উচিত নিজের ভাষাকে সম্মান করা এবং এর বিকাশে কাজ করা। কম্পিউটারে বাংলা লেখা এখন অনেক সহজ হয়েছে। ভয়েস দিয়ে লেখা আরও সহজ, কারণ তখন হাত দিয়ে টাইপ করতে হয় না। শুধু মুখে বললেই লেখা হয়ে যায়। এই প্রযুক্তি প্রতিবন্ধী মানুষদের জন্যও বড় উপকারী।" "long"
else
  echo "edge-tts not installed: skipping Bengali samples (pip install edge-tts)" >&2
fi

echo "done: $(ls -1 "$OUT" | wc -l) files in $OUT"