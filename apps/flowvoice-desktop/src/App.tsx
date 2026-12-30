import { useCallback, useEffect, useState, type ReactNode } from "react";

import { api, onDictation, onModels, type AppInfo, type Download, type Settings, type Update } from "./api";
import { Badge, Mark } from "./ui";
import { AboutView } from "./views/About";
import { DictationView } from "./views/Dictation";
import { DictionaryView } from "./views/Dictionary";
import { HistoryView } from "./views/History";
import { ModelsView } from "./views/Models";
import { PreferencesView } from "./views/Preferences";

type Tab = "dictation" | "models" | "dictionary" | "history" | "preferences" | "about";

const TABS: { id: Tab; label: string; glyph: string }[] = [
  { id: "dictation", label: "Dictation", glyph: "◉" },
  { id: "models", label: "Models", glyph: "▤" },
  { id: "dictionary", label: "Dictionary", glyph: "A…" },
  { id: "history", label: "History", glyph: "≡" },
  { id: "preferences", label: "Preferences", glyph: "⚙" },
  { id: "about", label: "About", glyph: "?" },
];

export type Context = {
  settings: Settings;
  info: AppInfo | null;
  update: Update | null;
  recording: boolean;
  download: Download;
  save: (patch: Partial<Settings>) => Promise<void>;
  refreshInfo: () => Promise<void>;
  start: () => Promise<void>;
  stop: () => Promise<void>;
};

export default function App() {
  const [tab, setTab] = useState<Tab>("dictation");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [update, setUpdate] = useState<Update | null>(null);
  const [recording, setRecording] = useState(false);
  const [download, setDownload] = useState<Download>({ busy: false, file: null, done: false, error: null });

  const refreshInfo = useCallback(async () => {
    setInfo(await api.info());
  }, []);

  useEffect(() => {
    void api.settings().then(setSettings);
    void refreshInfo();

    // The app provisions English + Bengali models on launch; show that here and on the Models tab.
    const stopModels = onModels((event) => {
      if (event.started) {
        setDownload({ busy: true, file: null, done: false, error: null });
        return;
      }
      if (event.finished) {
        setDownload((state) => ({ ...state, busy: false, done: true, error: event.error ?? null }));
        void refreshInfo();
        return;
      }
      if (event.file) {
        setDownload({ busy: true, file: event.file, done: false, error: null });
      }
    });

    const unlisten = onDictation((next) => {
      setUpdate(next);
      if (next.phase === "listening" || next.phase === "update") setRecording(true);
      if (next.phase === "done" || next.phase === "error" || next.phase === "ready") setRecording(false);
    });
    return () => {
      void unlisten.then((off) => off());
      void stopModels.then((off) => off());
    };
  }, [refreshInfo]);

  const save = useCallback(
    async (patch: Partial<Settings>) => {
      if (!settings) return;
      const next = { ...settings, ...patch };
      setSettings(next);
      try {
        setSettings(await api.saveSettings(next));
        void refreshInfo();
      } catch (error) {
        console.error(error);
      }
    },
    [settings, refreshInfo],
  );

  const start = useCallback(async () => {
    await api.start();
  }, []);

  const stop = useCallback(async () => {
    await api.stop();
  }, []);

  if (!settings) {
    return (
      <div className="shell" style={{ gridTemplateColumns: "1fr" }}>
        <div className="content">
          <p className="caption">Loading FlowVoice…</p>
        </div>
      </div>
    );
  }

  const context: Context = { settings, info, update, recording, download, save, refreshInfo, start, stop };

  return (
    <div className="shell">
      <aside className="rail">
        <div className="rail-brand">
          <Mark />
          <strong>FlowVoice</strong>
        </div>
        <nav className="rail-nav">
          {TABS.map((item) => (
            <button
              key={item.id}
              type="button"
              className="nav-item"
              aria-current={tab === item.id}
              onClick={() => setTab(item.id)}
            >
              <span aria-hidden style={{ width: 18, display: "inline-block", opacity: 0.85 }}>
                {item.glyph}
              </span>
              <span>{item.label}</span>
            </button>
          ))}
        </nav>
        <div className="rail-foot">
          <span
            className="status-dot"
            data-state={info?.ready ? "ready" : "missing"}
            data-recording={recording}
          >
            <i />
            <span>{info?.ready ? "Models ready" : download.busy ? "Downloading models…" : "Models missing"}</span>
          </span>
          <span>{recording ? "Listening…" : "Idle"}</span>
          <span className="mono" style={{ opacity: 0.7 }}>
            {info?.platform}
          </span>
        </div>
      </aside>

      <main className="content">
        {tab === "dictation" ? <DictationView context={context} onOpenModels={() => setTab("models")} /> : null}
        {tab === "models" ? <ModelsView context={context} /> : null}
        {tab === "dictionary" ? <DictionaryView context={context} /> : null}
        {tab === "history" ? <HistoryView context={context} /> : null}
        {tab === "preferences" ? <PreferencesView context={context} /> : null}
        {tab === "about" ? <AboutView context={context} /> : null}
      </main>
    </div>
  );
}

export function PageHead({
  eyebrow,
  title,
  lede,
  aside,
}: {
  eyebrow: string;
  title: string;
  lede?: string;
  aside?: ReactNode;
}) {
  return (
    <div className="page-head">
      <div>
        <div className="eyebrow">{eyebrow}</div>
        <h1>{title}</h1>
        {lede ? <p className="lede">{lede}</p> : null}
      </div>
      {aside}
    </div>
  );
}

export { Badge };