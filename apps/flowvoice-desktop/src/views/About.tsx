import { PageHead, type Context } from "../App";
import { Badge, Mark } from "../ui";

export function AboutView({ context }: { context: Context }) {
  const { info, settings } = context;

  return (
    <>
      <PageHead
        eyebrow="Local, private, yours"
        title="About FlowVoice"
        lede="Dictation that runs on the device: no account, no audio upload, no per-word billing. Recognition by TinyASR, wrapped in a Rust core and this shell."
        aside={<Mark size={48} />}
      />

      <div className="chamber" style={{ marginBottom: 16 }}>
        <div className="grid-2">
          <div>
            <div className="eyebrow" style={{ color: "var(--lumen-stone)" }}>
              Version
            </div>
            <p className="serif-stat">{info?.version ?? "—"}</p>
          </div>
          <div>
            <div className="eyebrow" style={{ color: "var(--lumen-stone)" }}>
              Platform
            </div>
            <p className="serif-stat" style={{ fontSize: 32 }}>
              {info?.platform ?? "—"}
            </p>
          </div>
        </div>
        <div className="divider" style={{ background: "#3a3a3a", margin: "24px 0" }} />
        <div className="grid-2">
          <div>
            <div className="caption" style={{ color: "var(--lumen-stone)" }}>
              Models
            </div>
            <p className="mono clip" style={{ marginTop: 6 }}>
              {info?.modelsDir ?? "—"}
            </p>
          </div>
          <div>
            <div className="caption" style={{ color: "var(--lumen-stone)" }}>
              Settings & history
            </div>
            <p className="mono clip" style={{ marginTop: 6 }}>
              {info?.configDir ?? "—"}
            </p>
          </div>
        </div>
      </div>

      <div className="grid-2">
        <div className="card">
          <h3>Languages</h3>
          <div className="stack" style={{ marginTop: 16 }}>
            {(info?.langs ?? []).map((lang) => (
              <div key={lang.code} className="row" style={{ justifyContent: "space-between" }}>
                <span>{lang.label}</span>
                <span className="mono caption">{lang.pack}</span>
              </div>
            ))}
          </div>
          <p className="caption" style={{ marginTop: 16 }}>
            One language per sentence. Automatic mode asks tinylid which is being spoken before recognition starts.
          </p>
        </div>

        <div className="card">
          <h3>How the text gets in</h3>
          <div className="stack" style={{ marginTop: 16, gap: 10 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <span>Clipboard</span>
              <Badge tone={info?.caps.clipboard ? "forest" : "muted"}>
                {info?.caps.clipboard ? "available" : "blocked"}
              </Badge>
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <span>Paste keystroke</span>
              <Badge tone={info?.caps.paste ? "forest" : "lavender"}>{info?.caps.paste ?? "none"}</Badge>
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <span>Typing</span>
              <Badge tone={info?.caps.typeText ? "forest" : "muted"}>{info?.caps.typeText ?? "none"}</Badge>
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <span>Focused window title</span>
              <Badge tone={info?.caps.focusedApp ? "forest" : "muted"}>{info?.caps.focusedApp ?? "none"}</Badge>
            </div>
          </div>
          <p className="hint" style={{ marginTop: 16 }}>
            Shortcut in use: <span className="mono">{settings.hotkey}</span> ({settings.hotkeyMode})
          </p>
        </div>
      </div>

      <div className="lavender-panel" style={{ marginTop: 16 }}>
        <h3>Licences</h3>
        <p style={{ marginTop: 8 }}>
          FlowVoice is Apache-2.0. The TinyASR library and its INT4 models are Apache-2.0; the models were trained
          mostly on YODAS v3 (Creative Commons YouTube audio, CC BY 3.0) and use Silero VAD (MIT). Keep those
          attributions if you redistribute.
        </p>
      </div>
    </>
  );
}