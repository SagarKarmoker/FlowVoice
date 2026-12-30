import { useEffect, useState } from "react";

import { Badge, PageHead, type Context } from "../App";
import { api, onModels, type ModelRow } from "../api";

export function ModelsView({ context }: { context: Context }) {
  const { info, refreshInfo, download: downloadState } = context;
  const [rows, setRows] = useState<ModelRow[]>([]);
  const [busy, setBusy] = useState(false);
  const [current, setCurrent] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = async () => setRows(await api.models());

  useEffect(() => {
    void reload();
    const unlisten = onModels((event) => {
      if (event.finished) {
        setBusy(false);
        setCurrent(null);
        setError(event.error ?? null);
        void reload();
        void refreshInfo();
        return;
      }
      if (event.file) setCurrent(event.file);
    });
    return () => {
      void unlisten.then((off) => off());
    };
  }, [refreshInfo]);

  const startDownload = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.downloadModels();
    } catch (problem) {
      setBusy(false);
      setError(String(problem));
    }
  };

  const missing = rows.filter((row) => !row.present).length;

  return (
    <>
      <PageHead
        eyebrow="On-device"
        title="Models"
        lede="Four files: one recognizer per language pack, plus the shared VAD, language identifier and paragraph model. Downloaded once from Hugging Face, then nothing leaves this machine."
        aside={<Badge tone={missing === 0 ? "forest" : "lavender"}>{missing === 0 ? "Complete" : `${missing} missing`}</Badge>}
      />

      <div className="chamber-sm" style={{ marginBottom: 16 }}>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <div>
            <h3>{missing === 0 ? "Everything is installed" : "Download the rest"}</h3>
            <p className="lede" style={{ marginTop: 6 }}>
              {busy || downloadState.busy
                ? `fetching ${current ?? downloadState.file ?? "…"}`
                : missing === 0
                  ? "English + Bengali are installed"
                  : "about 76 MiB compressed, ~270 MiB on disk"}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy || downloadState.busy || missing === 0}
            onClick={() => void startDownload()}
          >
            {busy || downloadState.busy ? "Downloading…" : missing === 0 ? "Installed" : "Download"}
          </button>
        </div>
        {busy || downloadState.busy ? <div className="progress" style={{ marginTop: 16 }} /> : null}
        {downloadState.done && missing === 0 ? (
          <div className="progress" data-done="true" style={{ marginTop: 16 }} />
        ) : null}
        {error || downloadState.error ? (
          <p className="error-text" style={{ marginTop: 12 }}>{error ?? downloadState.error}</p>
        ) : null}
        <p className="caption" style={{ marginTop: 16, color: "var(--lumen-stone)" }}>
          {info?.modelsDir ?? ""}
        </p>
      </div>

      <div className="list">
        {rows.map((row) => (
          <div key={row.file} className="list-row">
            <Badge tone={row.present ? "forest" : "muted"}>{row.present ? "ready" : "missing"}</Badge>
            <div className="grow">
              <div style={{ fontWeight: 500 }}>{row.file}</div>
              <div className="caption">
                {row.role === "shared" ? "shared" : row.role} · {row.size}
              </div>
            </div>
            <span className="mono caption clip" style={{ maxWidth: 220 }}>
              {row.url.split("/").slice(-1)[0]}
            </span>
          </div>
        ))}
      </div>

      <div className="card" style={{ marginTop: 16 }}>
        <h3>What each file does</h3>
        <div className="stack" style={{ marginTop: 16 }}>
          <div>
            <div style={{ fontWeight: 500 }}>en-ru-uk.tzf</div>
            <p className="caption">Recognizer for English (shares the pack with Russian and Ukrainian).</p>
          </div>
          <div>
            <div style={{ fontWeight: 500 }}>bn.tzf</div>
            <p className="caption">Bengali recognizer, punctuation and capitalization included.</p>
          </div>
          <div>
            <div style={{ fontWeight: 500 }}>silero_vad.onnx</div>
            <p className="caption">Voice activity detection, so silence and noise never reach the recognizer.</p>
          </div>
          <div>
            <div style={{ fontWeight: 500 }}>tinylid.bin</div>
            <p className="caption">Spoken language identification between English and Bengali.</p>
          </div>
          <div>
            <div style={{ fontWeight: 500 }}>tinypar.tpar</div>
            <p className="caption">Paragraph breaks for long dictations.</p>
          </div>
        </div>
      </div>
    </>
  );
}