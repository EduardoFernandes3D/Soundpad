// Level meter maths shared by the segment meter and the bar meters.

/** Linear amplitude to dBFS, floored at -96. */
export function toDb(linear: number): number {
  return linear <= 1.6e-5 ? -96 : 20 * Math.log10(linear);
}

/** Maps dBFS to 0..1 on a -60..0 dB scale, which reads naturally for voice. */
export function meterPosition(linear: number, floorDb = -60): number {
  const db = toDb(linear);
  if (db <= floorDb) return 0;
  return Math.min(1, (db - floorDb) / -floorDb);
}

export type SegmentColor = "green" | "yellow" | "red" | "off";

/**
 * Colours for an N-segment meter: green for normal voice, yellow from -12 dB
 * (getting loud), red from -3 dB (about to clip in Discord).
 */
export function segments(linear: number, count = 12): SegmentColor[] {
  const lit = Math.round(meterPosition(linear) * count);
  return Array.from({ length: count }, (_, i) => {
    if (i >= lit) return "off";
    const db = -60 + ((i + 1) / count) * 60;
    if (db > -3) return "red";
    if (db > -12) return "yellow";
    return "green";
  });
}

/**
 * Meter ballistics: jump up instantly, fall back slowly, so short peaks stay visible.
 * `fallPerSecond` is in 0..1 meter units.
 */
export function decay(previous: number, next: number, dtSeconds: number, fallPerSecond = 1.2): number {
  if (next >= previous) return next;
  return Math.max(next, previous - fallPerSecond * dtSeconds);
}

/** "12 ms" style label; hides the number until the engine has measured it. */
export function formatLatency(ms: number): string {
  return ms > 0 ? `${Math.round(ms)} ms` : "— ms";
}

export function percent(value: number): string {
  return `${Math.round(value * 100)}%`;
}
