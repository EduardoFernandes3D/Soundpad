import type { CSSProperties } from "react";

interface Props {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange(value: number): void;
  label: string;
  accent?: boolean;
}

export function Slider({ value, min = 0, max = 1, step = 0.01, onChange, label, accent }: Props) {
  const pct = ((value - min) / (max - min)) * 100;
  return (
    <input
      type="range"
      className={accent ? "slider accent" : "slider"}
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={value}
      style={{ "--pct": `${pct}%` } as CSSProperties}
      onChange={(e) => onChange(Number(e.target.value))}
    />
  );
}
