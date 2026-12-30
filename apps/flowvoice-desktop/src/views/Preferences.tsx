import { useState, type KeyboardEvent } from "react";

import { PageHead, type Context } from "../App";
import { Badge, Field, Segmented, SwitchRow } from "../ui";

/// Turn a keydown into a Tauri/global-hotkey accelerator string.
function accelerator(event: KeyboardEvent<Element>): string | null {
  const parts: string[] = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.metaKey) parts.push(parts.includes("Super") ? "Super" : navigator.platform.includes("Mac") ? "Cmd" : "Super");
  if (event.shiftKey) parts.push("Shift");
  const key = event.key;
  if (["Control", "Alt", "Meta", "Shift", "Super"].includes(key)) return null;
  const named: Record<string, string> = {
    " ": "Space",
    Escape: "Escape",
    Enter: "Enter",
    Tab: "Tab",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
  };
  const main = named[key] ?? (key.length === 1 ? key.toUpperCase() : key);
  parts.push(main);
  return parts.length >= 2 ? parts.join("+") : null;
}

export function PreferencesView({ context }: { context: Context }) {
  const { settings, info, save, recording } = context;
  const [capturing, setCapturing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const caps = info?.caps;

  const capture = async (event: KeyboardEvent<HTMLButtonElement>) => {
    event.preventDefault();
    const acceleratorValue = accelerator(event);
    if (!acceleratorValue) return;
    setCapturing(false);
    setError(null);
    try {
      await save({ hotkey: acceleratorValue });
    } catch (problem) {
      setError(String(problem));
    }
  };

  return (
    <>
      <PageHead
        eyebrow="How it behaves"
        title="Preferences"
        lede="The shortcut, the insertion method, and what FlowVoice is allowed to touch."
        aside={<Badge tone={recording ? "lavender" : "muted"}>{recording ? "recording" : "idle"}</Badge>}
      />

      <div className="chamber-sm" style={{ marginBottom: 16 }}>
        <h3>Shortcut</h3>
        <p className="lede" style={{ marginTop: 6, marginBottom: 20 }}>
          Click the field, then press the combination. It must include Ctrl, Alt or Super.
        </p>
        <div className="row" style={{ gap: 12 }}>
          <button
            type="button"
            className="input"
            style={{ maxWidth: 280, textAlign: "left", cursor: "pointer", fontFamily: "var(--font-sans)" }}
            onClick={() => setCapturing(true)}
            onKeyDown={(event) => void capture(event)}
          >
            {capturing ? "press the keys…" : settings.hotkey}
          </button>
          <Segmented
            value={settings.hotkeyMode}
            options={[
              { value: "push", label: "Hold to talk" },
              { value: "toggle", label: "Press to toggle" },
            ]}
            onChange={(value) => void save({ hotkeyMode: value })}
          />
        </div>
        {error ? <p className="error-text" style={{ marginTop: 12 }}>{error}</p> : null}
      </div>

      <div className="card" style={{ marginBottom: 16 }}>
        <h3>Insertion</h3>
        <div style={{ marginTop: 12 }}>
          <SwitchRow
            title="Insert automatically when I stop"
            hint="Off: the text is only copied to the clipboard."
            checked={settings.autoInsert}
            onChange={(value) => void save({ autoInsert: value })}
          />
          <SwitchRow
            title="Type characters instead of pasting"
            hint="Slower, but works in terminals and apps that ignore synthetic Ctrl+V."
            checked={settings.typing}
            onChange={(value) => void save({ typing: value })}
          />
          <SwitchRow
            title="Put my clipboard back afterwards"
            hint="The previous clipboard text is restored about a fifth of a second after the paste."
            checked={settings.restoreClipboard}
            onChange={(value) => void save({ restoreClipboard: value })}
          />
        </div>
        {caps ? (
          <div className="row" style={{ marginTop: 16, gap: 8 }}>
            <Badge tone={caps.clipboard ? "forest" : "muted"}>
              {caps.clipboard ? "clipboard ok" : "clipboard blocked"}
            </Badge>
            <Badge tone={caps.paste ? "forest" : "lavender"}>
              {caps.paste ? `paste via ${caps.paste}` : "no paste tool"}
            </Badge>
            {caps.typeText ? <Badge tone="muted">type via {caps.typeText}</Badge> : null}
          </div>
        ) : null}
        {caps?.note ? <p className="hint" style={{ marginTop: 12 }}>{caps.note}</p> : null}
      </div>

      <div className="card">
        <h3>Recognition</h3>
        <div style={{ marginTop: 12 }}>
          <SwitchRow
            title="Choose the processor from the window"
            hint="Shells and editors (terminal, fish, zsh, VS Code, Zed, Vim, JetBrains) get the exact words; every other app is refined. Both run in the same session."
            checked={settings.routeByApp}
            onChange={(value) => void save({ routeByApp: value })}
          />
          <SwitchRow
            title="Use the focused window as context"
            hint="Reads the window title before you speak; names in it bias the recognizer."
            checked={settings.contextBias}
            onChange={(value) => void save({ contextBias: value })}
          />
          <SwitchRow
            title="Hide the floating widget when idle"
            hint="It appears while you speak and disappears after the text lands."
            checked={settings.hideWidgetWhenIdle}
            onChange={(value) => void save({ hideWidgetWhenIdle: value })}
          />
        </div>
        <div className="row" style={{ marginTop: 16, gap: 16 }}>
          <Field label="History limit">
            <input
              className="input"
              type="number"
              min={10}
              max={5000}
              step={10}
              value={settings.historyLimit}
              onChange={(event) => void save({ historyLimit: Number(event.target.value) || 200 })}
            />
          </Field>
        </div>
      </div>
    </>
  );
}