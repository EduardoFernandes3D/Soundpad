import { useRef, type PointerEvent } from "react";

interface Props {
  waveform: number[];
  durationMs: number;
  startMs: number;
  endMs: number;
  /** Playhead while testing, in ms from the start of the file. */
  playheadMs: number | null;
  onChange(startMs: number, endMs: number): void;
}

const MIN_LENGTH_MS = 50;

/** Waveform with two draggable handles for the "Corte" (trim). */
export function WaveformTrim({ waveform, durationMs, startMs, endMs, playheadMs, onChange }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const dragging = useRef<"start" | "end" | null>(null);

  const toMs = (clientX: number) => {
    const r = box.current!.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (clientX - r.left) / r.width));
    return Math.round((x * durationMs) / 10) * 10;
  };

  const onDown = (e: PointerEvent) => {
    const ms = toMs(e.clientX);
    // Grab whichever handle is closer.
    dragging.current = Math.abs(ms - startMs) <= Math.abs(ms - endMs) ? "start" : "end";
    (e.target as Element).setPointerCapture(e.pointerId);
    onMove(e);
  };

  const onMove = (e: PointerEvent) => {
    if (!dragging.current) return;
    const ms = toMs(e.clientX);
    if (dragging.current === "start") onChange(Math.min(ms, endMs - MIN_LENGTH_MS), endMs);
    else onChange(startMs, Math.max(ms, startMs + MIN_LENGTH_MS));
  };

  const pct = (ms: number) => `${(ms / Math.max(1, durationMs)) * 100}%`;
  const n = waveform.length || 1;

  return (
    <div
      ref={box}
      className="waveform"
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={() => (dragging.current = null)}
      role="slider"
      aria-label="Corte do som"
      aria-valuetext={`${startMs} a ${endMs} ms`}
      tabIndex={0}
      onKeyDown={(e) => {
        const step = e.shiftKey ? 500 : 100;
        if (e.key === "ArrowLeft") onChange(Math.max(0, startMs - step), endMs);
        if (e.key === "ArrowRight") onChange(Math.min(endMs - MIN_LENGTH_MS, startMs + step), endMs);
      }}
    >
      <div className="bars">
        {waveform.map((v, i) => {
          const ms = ((i + 0.5) / n) * durationMs;
          const inside = ms >= startMs && ms <= endMs;
          return (
            <span
              key={i}
              className={inside ? "in" : "out"}
              style={{ height: inside ? `${Math.max(4, v * 100)}%` : 3 }}
            />
          );
        })}
      </div>
      <span className="handle" style={{ left: pct(startMs) }} />
      <span className="handle" style={{ left: pct(endMs) }} />
      {playheadMs !== null && <span className="playhead" style={{ left: pct(playheadMs) }} />}
    </div>
  );
}
