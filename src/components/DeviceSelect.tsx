import { ChevronDown, type LucideIcon } from "lucide-react";
import type { DeviceInfo } from "../lib/types";

interface Props {
  icon: LucideIcon;
  label: string;
  devices: DeviceInfo[];
  /** Saved choice; `null` = automatic. */
  value: string | null;
  /** What automatic resolved to, shown when value is null. */
  active: string | null;
  onChange(id: string | null): void;
  wide?: boolean;
  /** Text for the "automatic" option. */
  autoLabel?: string;
  emptyLabel?: string;
}

export function DeviceSelect({
  icon: Icon,
  label,
  devices,
  value,
  active,
  onChange,
  wide,
  autoLabel = "Automático",
  emptyLabel = "Nenhum",
}: Props) {
  const shown = devices.find((d) => d.id === (value ?? active));
  return (
    <label className={wide ? "select wide" : "select"} title={shown?.name}>
      <Icon size={18} strokeWidth={2} />
      <span className="current">{shown ? shortName(shown.name) : emptyLabel}</span>
      <ChevronDown size={14} strokeWidth={2.6} />
      <select
        aria-label={label}
        value={value ?? ""}
        onChange={(e) => onChange(e.target.value === "" ? null : e.target.value)}
      >
        <option value="">{autoLabel}</option>
        {devices.map((d) => (
          <option key={d.id} value={d.id}>
            {d.name}
            {d.isDefault ? " (padrão do Windows)" : ""}
          </option>
        ))}
      </select>
    </label>
  );
}

/** "Microfone (USB Audio Device)" -> "Microfone (USB)" style, to fit the bar. */
export function shortName(name: string): string {
  return name.replace(/\s*Audio Device\)/i, ")").replace(/\(R\)/g, "").replace(/\s{2,}/g, " ");
}
