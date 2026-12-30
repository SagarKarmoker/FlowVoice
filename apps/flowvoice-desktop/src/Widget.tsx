import { useEffect, useState } from "react";

import { api, onDictation, type Update } from "./api";
import { Badge, Waveform } from "./ui";

export default function Widget() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [recording, setRecording] = useState(false);

  useEffect(() => {
    const unlisten = onDictation((next) => {
      setUpdate(next);
      if (next.phase === "listening" || next.phase === "update") setRecording(true);
      if (next.phase === "done" || next.phase === "error") setRecording(false);
    });
    return () => {
      void unlisten.then((off) => off());
    };
  }, []);

  const phase = update?.phase ?? "idle";
  const text = update?.live ?? "";
  const committed = update?.committed ?? "";
  const open = text.startsWith(committed) ? text.slice(committed.length) : "";
  const language = update?.label ?? (update?.lang === "bn" ? "বাংলা" : update?.lang === "en" ? "English" : "Auto");

  return (
    <div className="widget widget-drag">
      <div className="widget-card" data-recording={recording}>
        <div className="widget-top">
          <div className="row" style={{ gap: 10 }}>
            <Waveform live={recording} />
            <Badge tone="forest">{language}</Badge>
          </div>
          <div className="row no-drag" style={{ gap: 6 }}>
            {recording ? (
              <button
                type="button"
                className="btn btn-secondary btn-small"
                onClick={() => void api.stop()}
              >
                Insert
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-primary btn-small"
                onClick={() => void api.start()}
              >
                Talk
              </button>
            )}
          </div>
        </div>

        <div className="widget-text" data-fresh={phase === "update"} key={phase === "update" ? text.length : phase}>
          {text ? (
            <>
              {committed}
              <span className="open">{open}</span>
            </>
          ) : (
            <span className="muted">
              {phase === "error"
                ? update?.message ?? "something went wrong"
                : phase === "models"
                  ? "loading models…"
                  : recording
                    ? "listening…"
                    : "hold the shortcut and speak"}
            </span>
          )}
        </div>

        <div className="widget-foot">
          {phase === "done" ? (
            <span>
              {update?.method && update.method !== "none"
                ? `inserted · ${update.method}`
                : update?.message ?? "copied"}
            </span>
          ) : phase === "error" ? (
            <span className="error-text clip">{update?.message}</span>
          ) : update?.eou != null && update.eou > 0.5 ? (
            <span>end of sentence · {Math.round(update.eou * 100)}%</span>
          ) : (
            <span>{recording ? "release to insert" : "ready"}</span>
          )}
          <span className="mono">{update?.seconds ? `${update.seconds.toFixed(1)}s` : ""}</span>
        </div>
      </div>
    </div>
  );
}