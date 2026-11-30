import { segments } from "../lib/meter";

const COLORS = {
  green: "var(--green)",
  yellow: "var(--yellow)",
  red: "var(--red)",
  off: "var(--track)",
};

/** The 12-segment meter from the bottom bar. Takes a linear peak. */
export function SegmentMeter({ linear, label }: { linear: number; label: string }) {
  return (
    <div className="seg-meter" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={1} aria-valuenow={linear}>
      {segments(linear).map((c, i) => (
        <span key={i} style={{ background: COLORS[c] }} />
      ))}
    </div>
  );
}

/** Wide bar meter. `position` is 0..1 on the -60..0 dB scale. */
export function BarMeter({ position, label }: { position: number; label: string }) {
  const tone = position > 0.95 ? "clip" : position > 0.8 ? "hot" : "";
  return (
    <div className="bar-meter" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={1} aria-valuenow={position}>
      <div className={`fill ${tone}`} style={{ width: `${position * 100}%` }} />
    </div>
  );
}
