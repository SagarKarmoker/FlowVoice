// Typed wrappers over the Rust commands and events.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Settings = {
  lang: string;
  mode: string;
  routeByApp: boolean;
  typing: boolean;
  restoreClipboard: boolean;
  autoInsert: boolean;
  contextBias: boolean;
  hotkey: string;
  hotkeyMode: string;
  phrases: string[];
  replacements: [string, string][];
  score: number;
  historyLimit: number;
  hideWidgetWhenIdle: boolean;
};

export type Update = {
  phase: "ready" | "models" | "listening" | "update" | "done" | "error" | string;
  lang?: string | null;
  label?: string | null;
  live: string;
  committed: string;
  eou?: number | null;
  text?: string | null;
  method?: string | null;
  message?: string | null;
  seconds?: number | null;
};

export type Caps = {
  clipboard: boolean;
  paste: string | null;
  typeText: string | null;
  focusedApp: string | null;
  note: string;
};

export type LangInfo = { code: string; label: string; pack: string };

export type AppInfo = {
  version: string;
  platform: string;
  modelsDir: string;
  configDir: string;
  ready: boolean;
  langs: LangInfo[];
  caps: Caps;
};

export type ModelRow = {
  file: string;
  size: string;
  present: boolean;
  url: string;
  role: string;
};

export type Entry = {
  id: string;
  text: string;
  raw: string;
  lang: string;
  mode: string;
  seconds: number;
  at: number;
  app: string | null;
  method: string;
};

export type ModelEvent = {
  file?: string;
  done?: boolean;
  finished?: boolean;
  error?: string | null;
  /** True when the app started the download by itself on launch. */
  auto?: boolean;
  started?: boolean;
  count?: number;
};

/// What the UI knows about the model download in flight.
export type Download = { busy: boolean; file: string | null; done: boolean; error: string | null };

export const api = {
  settings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
  info: () => invoke<AppInfo>("app_info"),
  models: () => invoke<ModelRow[]>("models"),
  downloadModels: () => invoke<void>("download_models"),
  start: () => invoke<void>("start_dictation"),
  stop: () => invoke<void>("stop_dictation"),
  insert: (text: string) => invoke<string>("insert_text", { text }),
  copy: (text: string) => invoke<void>("copy_text", { text }),
  focusedApp: () => invoke<string | null>("focused_app"),
  history: () => invoke<Entry[]>("history"),
  clearHistory: () => invoke<void>("history_clear"),
  deleteHistory: (id: string) => invoke<void>("history_delete", { id }),
  showMain: () => invoke<void>("show_main"),
  hideMain: () => invoke<void>("hide_main"),
  modelsDir: () => invoke<string>("models_dir"),
  showWidget: () => invoke<void>("show_widget"),
  hideWidget: () => invoke<void>("hide_widget"),
};

export function onDictation(handler: (update: Update) => void): Promise<UnlistenFn> {
  return listen<Update>("flowvoice://dictation", (event) => handler(event.payload));
}

export function onModels(handler: (event: ModelEvent) => void): Promise<UnlistenFn> {
  return listen<ModelEvent>("flowvoice://models", (event) => handler(event.payload));
}

export const LANG_LABEL: Record<string, string> = { en: "English", bn: "বাংলা", auto: "Auto" };

export function timeLabel(at: number): string {
  const date = new Date(at * 1000);
  const today = new Date();
  const sameDay = date.toDateString() === today.toDateString();
  return sameDay
    ? date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })
    : date.toLocaleDateString([], { month: "short", day: "numeric" }) +
        " " +
        date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}