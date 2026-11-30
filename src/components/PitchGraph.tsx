import { useRef } from "react";
import type { Key, PitchFrame } from "../lib/types";
import { inKey, noteName } from "../lib/voice";
import { PITCH_HISTORY_FRAMES } from "../lib/useAudio";

interface Props {
  frames: PitchFrame[];
  musicalKey: Key;
  /** Small version for the Soundpad screen: no labels, no grid. */
  mini?: boolean;
  /** Show "what you sang" as a dashed line under the corrected one. */
  showInput?: boolean;
}

const MIN_SPAN = 7;

/** Live graph of the pitch you sing (dashed) and what goes to Discord (solid). */
export function PitchGraph({ frames, musicalKey, mini, showInput = true }: Props) {
  const view = useRef({ center: 57, span: MIN_SPAN });
  const total = PITCH_HISTORY_FRAMES;
  const offset = total - frames.length;

  // Follow the voice smoothly so the lines stay on screen without jumping.
  const notes = frames.flatMap((f) => [f.input, f.output]).filter((n): n is number => n !== null);
  if (notes.length > 0) {
    const lo = Math.min(...notes);
    const hi = Math.max(...notes);
    const v = view.current;
    v.center += ((lo + hi) / 2 - v.center) * 0.08;
    v.span += (Math.max(MIN_SPAN, hi - lo + 3) - v.span) * 0.08;
  }
  const { center, span } = view.current;
  const top = center + span / 2;
  const bottom = center - span / 2;
  const y = (midi: number) => ((top - midi) / (top - bottom)) * 100;

  const path = (pick: (f: PitchFrame) => number | null) => {
    let d = "";
    let pen = false;
    frames.forEach((f, i) => {
      const n = pick(f);
      if (n === null) {
        pen = false;
        return;
      }
      d += `${pen ? "L" : "M"}${i + offset} ${y(n).toFixed(2)}`;
      pen = true;
    });
    return d;
  };

  const lines: number[] = [];
  if (!mini) {
    for (let n = Math.ceil(bottom); n <= Math.floor(top); n++) {
      if (musicalKey.mode === "chromatic" ? n % 2 === 0 : inKey(n, musicalKey)) lines.push(n);
    }
  }

  const last = [...frames].reverse().find((f) => f.output !== null);

  return (
    <div className={mini ? "pitch-graph mini" : "pitch-graph"}>
      {!mini && (
        <div className="pitch-labels" aria-hidden>
          {lines.map((n) => (
            <span key={n} style={{ top: `${y(n)}%` }}>
              {noteName(n)}
            </span>
          ))}
        </div>
      )}
      <svg viewBox={`0 0 ${total} 100`} preserveAspectRatio="none" role="img" aria-label="Gráfico da sua voz ao vivo">
        {lines.map((n) => (
          <line key={n} className="grid" x1={0} x2={total} y1={y(n)} y2={y(n)} />
        ))}
        {mini && <line className="grid dashed" x1={0} x2={total} y1={50} y2={50} />}
        {showInput && <path className="sung" d={path((f) => f.input)} />}
        <path className="corrected" d={path((f) => f.output)} />
        {!mini && last && frames[frames.length - 1].output !== null && (
          <circle className="head" cx={total} cy={y(last.output!)} r={1} />
        )}
      </svg>
    </div>
  );
}
