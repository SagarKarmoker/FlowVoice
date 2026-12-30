import { useEffect, useState } from "react";

import { Badge, PageHead, type Context } from "../App";
import { api, timeLabel, type Entry } from "../api";

export function HistoryView({ context }: { context: Context }) {
  const { update } = context;
  const [entries, setEntries] = useState<Entry[]>([]);
  const [copied, setCopied] = useState<string | null>(null);

  const reload = async () => setEntries(await api.history());

  useEffect(() => {
    void reload();
  }, [update?.phase, update?.text]);

  const copy = async (entry: Entry) => {
    await api.copy(entry.text);
    setCopied(entry.id);
    setTimeout(() => setCopied(null), 1200);
  };

  return (
    <>
      <PageHead
        eyebrow="Everything you said"
        title="History"
        lede="Kept on this machine, in plain JSON, capped by the limit in Preferences. Copy anything again, or delete it."
        aside={
          <div className="row">
            <Badge tone="muted">{entries.length} entries</Badge>
            <button
              type="button"
              className="btn btn-secondary btn-small"
              onClick={async () => {
                await api.clearHistory();
                await reload();
              }}
            >
              Clear
            </button>
          </div>
        }
      />

      {entries.length === 0 ? (
        <div className="card">
          <h3>Nothing yet</h3>
          <p className="caption" style={{ marginTop: 8 }}>
            Dictate once and the text shows up here, with the app it went into and how long you spoke.
          </p>
        </div>
      ) : (
        <div className="list">
          {entries.map((entry) => (
            <div key={entry.id} className="list-row" style={{ alignItems: "flex-start" }}>
              <Badge tone="forest">{entry.lang === "bn" ? "বাংলা" : entry.lang === "en" ? "EN" : entry.lang}</Badge>
              <div className="grow">
                <div className="caption">
                  {timeLabel(entry.at)} · {entry.seconds.toFixed(1)}s · {entry.mode} · {entry.method}
                  {entry.app ? ` · ${entry.app}` : ""}
                </div>
                <p className="entry-text">{entry.text}</p>
              </div>
              <div className="row" style={{ gap: 4 }}>
                <button type="button" className="btn btn-ghost btn-small" onClick={() => void copy(entry)}>
                  {copied === entry.id ? "copied" : "copy"}
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-small"
                  onClick={async () => {
                    await api.deleteHistory(entry.id);
                    await reload();
                  }}
                >
                  delete
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </>
  );
}