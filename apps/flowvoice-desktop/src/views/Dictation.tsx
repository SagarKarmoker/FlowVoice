import { Badge, PageHead, type Context } from "../App";
import { LANG_LABEL } from "../api";
import { Waveform } from "../ui";

export function DictationView({
  context,
  onOpenModels,
}: {
  context: Context;
  onOpenModels: () => void;
}) {
  const { settings, info, update, recording, download, save, start, stop } = context;
  const live = update?.live ?? "";
  const committed = update?.committed ?? "";
  const open = live.startsWith(committed) ? live.slice(committed.length) : "";
  const language = update?.label ?? LANG_LABEL[settings.lang] ?? settings.lang;
  const ready = info?.ready ?? false;

  return (
    <>
      <PageHead
        eyebrow="Speak · insert · done"
        title="Dictation"
        lede="Hold the shortcut, talk, and the words land in the app you were typing in. English and Bengali, chosen per sentence, entirely on this machine."
        aside={<Badge tone={ready ? "forest" : "lavender"}>{ready ? "On-device · ready" : "Models needed"}</Badge>}
      />

      {download.busy ? (
        <div className="lavender-panel" style={{ marginBottom: 16 }}>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <div>
              <h3>Installing English + Bengali</h3>
              <p className="caption" style={{ marginTop: 6 }}>
                {download.file ? `fetching ${download.file}` : "starting the download"} — this happens once, then
                everything runs offline.
              </p>
            </div>
            <span className="mono caption">76 MiB</span>
          </div>
          <div className="progress" style={{ marginTop: 16 }} />
        </div>
      ) : null}

      <div className="chamber" style={{ marginBottom: 16 }}>
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 20 }}>
          <div className="row" style={{ gap: 12 }}>
            <Waveform live={recording} />
            <Badge tone="outline-cream">{language}</Badge>
            {update?.eou != null && update.eou > 0.5 ? <Badge tone="outline-cream">end of turn</Badge> : null}
          </div>
          <span className="caption" style={{ color: "var(--lumen-stone)" }}>
            {recording ? "listening…" : "waiting for the shortcut"}
          </span>
        </div>

        <div className="live-text">
          {committed}
          {open ? <span className="open">{open}</span> : null}
          {!live && !recording ? <span className="muted">The words will appear here.</span> : null}
        </div>

        <div className="row" style={{ marginTop: 24, gap: 12 }}>
          {ready ? (
            recording ? (
              <button type="button" className="btn btn-cream" onClick={() => void stop()}>
                Stop and insert
              </button>
            ) : (
              <button type="button" className="btn btn-primary" onClick={() => void start()}>
                Start dictation
              </button>
            )
          ) : (
            <button type="button" className="btn btn-primary" onClick={onOpenModels}>
              Download models (76 MiB)
            </button>
          )}
          <span className="caption" style={{ color: "var(--lumen-stone)" }}>
            or hold{" "}
            <kbd className="mono" style={{ color: "var(--lumen-cream)" }}>
              {settings.hotkey}
            </kbd>{" "}
            {settings.hotkeyMode === "push" ? "while you speak" : "to start and stop"}
          </span>
        </div>
      </div>

      <div className="grid-2">
        <div className={`card ${settings.mode === "exact" ? "lavender-panel" : ""}`} style={{ padding: 32 }}>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <h3>Exact</h3>
            {settings.mode === "exact" ? <Badge tone="muted" square>active</Badge> : null}
          </div>
          <p className="lede" style={{ marginTop: 8 }}>
            What the recognizer heard, untouched. For terminals, code and editors where a helpful rewrite is a bug.
          </p>
          <p className="serif-stat" style={{ marginTop: 20, fontSize: 32 }}>
            {settings.mode === "exact" ? "on" : "off"}
          </p>
          <button type="button" className="btn btn-secondary btn-small" style={{ marginTop: 16 }} onClick={() => void save({ mode: "exact" })}>
            Use Exact
          </button>
        </div>

        <div className="chamber-sm">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <h3>Refine</h3>
            {settings.mode === "refine" ? <Badge tone="lavender" square>active</Badge> : null}
          </div>
          <p className="lede" style={{ marginTop: 8 }}>
            Drops “um”, applies spoken punctuation and “new paragraph”, fixes sentence case, respects your dictionary.
          </p>
          <p className="serif-stat" style={{ marginTop: 20, fontSize: 32 }}>
            {settings.mode === "refine" ? "on" : "off"}
          </p>
          <button type="button" className="btn btn-outline-cream btn-small" style={{ marginTop: 16 }} onClick={() => void save({ mode: "refine" })}>
            Use Refine
          </button>
        </div>
      </div>

      <div className="card" style={{ marginTop: 16 }}>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <div>
            <h3>Language</h3>
            <p className="caption" style={{ marginTop: 6 }}>
              Auto lets tinylid decide from the first second you speak. Pinning one skips that step.
            </p>
          </div>
          <div className="segmented">
            {[
              { value: "auto", label: "Auto" },
              { value: "en", label: "English" },
              { value: "bn", label: "বাংলা" },
            ].map((option) => (
              <button
                key={option.value}
                type="button"
                aria-pressed={settings.lang === option.value}
                onClick={() => void save({ lang: option.value })}
              >
                {option.label}
              </button>
            ))}
          </div>
        </div>
        <div className="divider" style={{ margin: "20px 0" }} />
        <div className="grid-2">
          <div>
            <div className="caption">Insert automatically</div>
            <p style={{ marginTop: 6 }}>{settings.autoInsert ? "Yes, on release" : "No, copy only"}</p>
          </div>
          <div>
            <div className="caption">Custom dictionary</div>
            <p style={{ marginTop: 6 }}>
              {settings.phrases.length + settings.replacements.length} entries
            </p>
          </div>
        </div>
      </div>
    </>
  );
}