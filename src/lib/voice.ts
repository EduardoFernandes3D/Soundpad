// Names, labels and small music helpers for the voice screens.

import type { Key, ScaleMode, VoiceEffect, VoiceSettings } from "./types";

export const NOTES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const SOLFEGE = ["Dó", "Dó#", "Ré", "Ré#", "Mi", "Fá", "Fá#", "Sol", "Sol#", "Lá", "Lá#", "Si"];

const MAJOR = [0, 2, 4, 5, 7, 9, 11];
const MINOR = [0, 2, 3, 5, 7, 8, 10];

export const MODES: { mode: ScaleMode; label: string }[] = [
  { mode: "major", label: "Maior" },
  { mode: "minor", label: "Menor" },
  { mode: "chromatic", label: "Cromática" },
];

export const EFFECTS: { effect: VoiceEffect; label: string }[] = [
  { effect: "autotune", label: "Autotune" },
  { effect: "robot", label: "Robô" },
  { effect: "deep", label: "Voz grave" },
  { effect: "high", label: "Voz aguda" },
  { effect: "echo", label: "Eco" },
];

export function effectLabel(effect: VoiceEffect): string {
  return EFFECTS.find((e) => e.effect === effect)?.label ?? "Autotune";
}

/** "C maior (Dó)", "A menor (Lá)" or "Cromática". */
export function keyLabel(key: Key): string {
  if (key.mode === "chromatic") return "Cromática (todas as notas)";
  const root = ((key.root % 12) + 12) % 12;
  return `${NOTES[root]} ${key.mode === "major" ? "maior" : "menor"} (${SOLFEGE[root]})`;
}

/** Is this MIDI note (or pitch class) part of the key? */
export function inKey(midi: number, key: Key): boolean {
  if (key.mode === "chromatic") return true;
  const pc = (((Math.round(midi) - key.root) % 12) + 12) % 12;
  return (key.mode === "major" ? MAJOR : MINOR).includes(pc);
}

/** "A3" for MIDI 57. */
export function noteName(midi: number): string {
  const m = Math.round(midi);
  return `${NOTES[((m % 12) + 12) % 12]}${Math.floor(m / 12) - 1}`;
}

/** Nearest note of the key (same rule as the Rust autotune). */
export function snapToKey(midi: number, key: Key): number {
  const base = Math.round(midi);
  let best = base;
  let bestDist = Infinity;
  for (let c = base - 2; c <= base + 2; c++) {
    if (inKey(c, key) && Math.abs(c - midi) < bestDist) {
      bestDist = Math.abs(c - midi);
      best = c;
    }
  }
  return best;
}

/** Whether Tom and Intensidade do anything with this effect. */
export function usesKey(effect: VoiceEffect): boolean {
  return effect === "autotune" || effect === "robot";
}

/** "Autotune ligado · você está se ouvindo no fone". */
export function voiceSummary(voice: VoiceSettings, monitorOn: boolean): string {
  const state = voice.enabled
    ? `${effectLabel(voice.effect)} ligado`
    : "Desligado, sua voz vai limpa para o Discord";
  return `${state} · ${monitorOn ? "você está se ouvindo no fone" : "ligue \"Me ouvir no fone\" para testar"}`;
}

/** Presets match when every setting except on/off is the same. */
export function samePreset(a: VoiceSettings, b: VoiceSettings): boolean {
  const close = (x: number, y: number) => Math.abs(x - y) < 0.005;
  return (
    a.effect === b.effect &&
    a.key.root === b.key.root &&
    a.key.mode === b.key.mode &&
    close(a.strength, b.strength) &&
    close(a.humanize, b.humanize) &&
    close(a.voicePitch, b.voicePitch) &&
    close(a.mix, b.mix)
  );
}

export function formatSemitones(st: number): string {
  const r = Math.round(st);
  return `${r > 0 ? "+" : ""}${r} st`;
}
