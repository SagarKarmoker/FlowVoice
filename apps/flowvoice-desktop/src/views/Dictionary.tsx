import { useState } from "react";

import { PageHead, type Context } from "../App";
import { Badge } from "../ui";

export function DictionaryView({ context }: { context: Context }) {
  const { settings, save } = context;
  const [phrases, setPhrases] = useState(settings.phrases.join("\n"));
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [saved, setSaved] = useState(false);

  const commitPhrases = async (text: string) => {
    setPhrases(text);
    const list = text
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
    await save({ phrases: list });
    setSaved(true);
    setTimeout(() => setSaved(false), 1200);
  };

  const addReplacement = async () => {
    const wrong = from.trim();
    if (!wrong) return;
    const rest = settings.replacements.filter(([existing]) => existing.toLowerCase() !== wrong.toLowerCase());
    await save({ replacements: [...rest, [wrong, to.trim()]] });
    setFrom("");
    setTo("");
  };

  const removeReplacement = async (wrong: string) => {
    await save({ replacements: settings.replacements.filter(([existing]) => existing !== wrong) });
  };

  return (
    <>
      <PageHead
        eyebrow="Names, jargon, brands"
        title="Dictionary"
        lede="Two mechanisms. Phrases bias the recognizer before it decodes — the stronger one. Replacements rewrite whole words after recognition, for anything the model has no token for."
        aside={saved ? <Badge tone="forest">saved</Badge> : null}
      />

      <div className="grid-2">
        <div className="card">
          <h3>Phrases</h3>
          <p className="caption" style={{ marginTop: 6, marginBottom: 16 }}>
            One word or name per line. Applied to every new dictation, in both languages.
          </p>
          <textarea
            className="textarea"
            value={phrases}
            spellCheck={false}
            placeholder={"ফ্লোভয়েস\nFlowVoice\nShubhankar\nChatGPT"}
            onChange={(event) => void commitPhrases(event.target.value)}
          />
          <div className="row" style={{ marginTop: 16, justifyContent: "space-between" }}>
            <span className="caption">{settings.phrases.length} phrases</span>
            <span className="caption">
              bias {settings.score > 0 ? settings.score.toFixed(1) : "default"}
            </span>
          </div>
          <div className="row" style={{ marginTop: 12 }}>
            <span className="caption">Push harder</span>
            <input
              className="input"
              type="number"
              min={0}
              max={10}
              step={0.5}
              style={{ width: 96 }}
              value={settings.score}
              onChange={(event) => void save({ score: Number(event.target.value) || 0 })}
            />
          </div>
        </div>

        <div className="chamber-sm">
          <h3>Replacements</h3>
          <p className="lede" style={{ marginTop: 6, marginBottom: 16 }}>
            Whole-word, case-insensitive, applied last.
          </p>
          <div className="row" style={{ gap: 8 }}>
            <input
              className="input"
              placeholder="heard"
              value={from}
              onChange={(event) => setFrom(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") void addReplacement();
              }}
            />
            <span aria-hidden>→</span>
            <input
              className="input"
              placeholder="wanted"
              value={to}
              onChange={(event) => setTo(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") void addReplacement();
              }}
            />
            <button type="button" className="btn btn-cream btn-small" onClick={() => void addReplacement()}>
              Add
            </button>
          </div>

          <div className="stack" style={{ marginTop: 20, gap: 8 }}>
            {settings.replacements.length === 0 ? (
              <p className="caption" style={{ color: "var(--lumen-stone)" }}>
                No replacements yet — for example ফ্লোভেস → ফ্লোভয়েস.
              </p>
            ) : (
              settings.replacements.map(([wrong, right]) => (
                <div key={wrong} className="row" style={{ justifyContent: "space-between", gap: 12 }}>
                  <span>
                    {wrong} <span style={{ color: "var(--lumen-stone)" }}>→</span> {right || "∅"}
                  </span>
                  <button
                    type="button"
                    className="btn btn-outline-cream btn-small"
                    onClick={() => void removeReplacement(wrong)}
                  >
                    remove
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      </div>

      <div className="card" style={{ marginTop: 16 }}>
        <h3>Also available: per-app context</h3>
        <p className="caption" style={{ marginTop: 8 }}>
          With “context from the focused window” on, the title of the window you are typing into is fed to the
          recognizer as rare-word context — a chat titled “Message to Rahim” spells Rahim. Phrases above take priority
          when both are set.
        </p>
      </div>
    </>
  );
}