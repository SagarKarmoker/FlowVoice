// Small presentational pieces shared by the settings app and the widget.

import type { ReactNode } from "react";

export function Waveform({ live }: { live: boolean }) {
  return (
    <span className="waveform" data-live={live} aria-hidden={!live} title={live ? "listening" : "idle"}>
      {[0, 1, 2, 3, 4].map((i) => (
        <i key={i} />
      ))}
    </span>
  );
}

export function Badge({
  children,
  tone = "forest",
  square = false,
}: {
  children: ReactNode;
  tone?: "forest" | "lavender" | "outline-cream" | "muted";
  square?: boolean;
}) {
  return <span className={`badge badge-${tone}${square ? " badge-square" : ""}`}>{children}</span>;
}

export function Switch({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      className="switch"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
    />
  );
}

export function SwitchRow({
  title,
  hint,
  checked,
  onChange,
}: {
  title: string;
  hint?: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="switch-row">
      <div>
        <div>{title}</div>
        {hint ? <div className="hint">{hint}</div> : null}
      </div>
      <Switch checked={checked} onChange={onChange} label={title} />
    </div>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
}) {
  return (
    <div className="segmented" role="group">
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={value === option.value}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <div className="field">
      <label>{label}</label>
      {children}
      {hint ? <div className="hint">{hint}</div> : null}
    </div>
  );
}

export function Mark({ size = 26 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden>
      <rect width="32" height="32" rx="9" fill="#1a1a1a" />
      <rect x="8" y="13" width="3" height="7" rx="1.5" fill="#ffffeb" />
      <rect x="12.5" y="9" width="3" height="15" rx="1.5" fill="#ffffeb" />
      <rect x="17" y="6" width="3" height="21" rx="1.5" fill="#ffffeb" />
      <rect x="21.5" y="11" width="3" height="11" rx="1.5" fill="#ffffeb" />
      <circle cx="25.5" cy="8" r="2" fill="#f0d7ff" />
    </svg>
  );
}