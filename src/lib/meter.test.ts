import { describe, expect, it } from "vitest";
import { decay, formatLatency, meterPosition, segments, toDb } from "./meter";

describe("meter", () => {
  it("converts to dB", () => {
    expect(toDb(1)).toBeCloseTo(0);
    expect(toDb(0.5)).toBeCloseTo(-6.02, 1);
    expect(toDb(0)).toBe(-96);
  });

  it("maps -60..0 dB onto 0..1", () => {
    expect(meterPosition(0)).toBe(0);
    expect(meterPosition(1)).toBe(1);
    expect(meterPosition(0.001)).toBeCloseTo(0); // -60 dB
    expect(meterPosition(Math.pow(10, -30 / 20))).toBeCloseTo(0.5);
  });

  it("lights green, then yellow, then red segments", () => {
    expect(segments(0)).toEqual(Array(12).fill("off"));
    const full = segments(1);
    expect(full.slice(0, 9).every((c) => c === "green")).toBe(true);
    expect(full[9]).toBe("yellow");
    expect(full[10]).toBe("yellow");
    expect(full[11]).toBe("red");
    // A normal speaking level (-20 dB) stays green.
    const voice = segments(0.1);
    expect(voice.filter((c) => c !== "off").every((c) => c === "green")).toBe(true);
  });

  it("rises instantly and falls slowly", () => {
    expect(decay(0.2, 0.8, 0.033)).toBe(0.8);
    expect(decay(0.8, 0, 0.1)).toBeCloseTo(0.68);
    expect(decay(0.05, 0, 1)).toBe(0);
  });

  it("formats latency", () => {
    expect(formatLatency(0)).toBe("— ms");
    expect(formatLatency(17.4)).toBe("17 ms");
  });
});

import { formatTime, formatTimePrecise } from "./useSounds";

describe("time labels", () => {
  it("formats play time", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(2400)).toBe("0:02");
    expect(formatTime(75_000)).toBe("1:15");
    expect(formatTimePrecise(2400)).toBe("0:02.4");
    expect(formatTimePrecise(100)).toBe("0:00.1");
  });
});
