import { describe, expect, it } from "vitest";
import { DEFAULT_VOICE } from "./types";
import { formatSemitones, inKey, keyLabel, noteName, samePreset, snapToKey } from "./voice";

describe("voice helpers", () => {
  it("names keys in Portuguese", () => {
    expect(keyLabel({ root: 0, mode: "major" })).toBe("C maior (Dó)");
    expect(keyLabel({ root: 9, mode: "minor" })).toBe("A menor (Lá)");
    expect(keyLabel({ root: 4, mode: "chromatic" })).toBe("Cromática (todas as notas)");
  });

  it("names notes like the graph labels", () => {
    expect(noteName(57)).toBe("A3");
    expect(noteName(60)).toBe("C4");
    expect(noteName(61.4)).toBe("C#4");
  });

  it("snaps like the Rust autotune", () => {
    const aMinor = { root: 9, mode: "minor" as const };
    expect(inKey(56, aMinor)).toBe(false); // G#
    expect(snapToKey(56.6, aMinor)).toBe(57);
    expect(snapToKey(66.3, aMinor)).toBe(67);
    expect(snapToKey(61.2, { root: 0, mode: "chromatic" })).toBe(61);
  });

  it("matches presets regardless of on/off", () => {
    expect(samePreset(DEFAULT_VOICE, { ...DEFAULT_VOICE, enabled: true })).toBe(true);
    expect(samePreset(DEFAULT_VOICE, { ...DEFAULT_VOICE, strength: 0.5 })).toBe(false);
  });

  it("formats semitones", () => {
    expect(formatSemitones(2)).toBe("+2 st");
    expect(formatSemitones(-5)).toBe("-5 st");
    expect(formatSemitones(0)).toBe("0 st");
  });
});
