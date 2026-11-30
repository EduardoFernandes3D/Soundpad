import { describe, expect, it } from "vitest";
import { fromKeyEvent, problem, sameHotkey, shortLabel } from "./hotkey";

const key = (code: string, mods: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe("hotkeys", () => {
  it("captures combos and F-keys", () => {
    expect(fromKeyEvent(key("Digit1", { ctrlKey: true, altKey: true, shiftKey: true })).accelerator).toBe("Ctrl+Alt+Shift+1");
    expect(fromKeyEvent(key("F13")).accelerator).toBe("F13");
    expect(fromKeyEvent(key("KeyQ", { altKey: true })).accelerator).toBe("Alt+Q");
  });

  it("keeps waiting while only modifiers are held", () => {
    expect(fromKeyEvent(key("ShiftLeft", { shiftKey: true }))).toEqual({ accelerator: null, waiting: true });
  });

  it("explains refused shortcuts", () => {
    expect(problem("A")).toMatch(/Ctrl, Alt ou Shift/);
    expect(problem("Shift+A")).toMatch(/Shift sozinho/);
    expect(problem("F13")).toBeNull();
    expect(problem("Shift+F2")).toBeNull();
    expect(problem("Ctrl+Alt+Shift+1")).toBeNull();
    expect(problem("Numpad5")).toBeNull();
  });

  it("compares shortcuts by keys, not spelling", () => {
    expect(sameHotkey("Ctrl+Alt+Shift+1", "shift+control+alt+Digit1")).toBe(true);
    expect(sameHotkey("F13", "f13")).toBe(true);
    expect(sameHotkey("F13", "F14")).toBe(false);
    expect(sameHotkey(null, "F13")).toBe(false);
  });

  it("shortens labels for tiles", () => {
    expect(shortLabel("F13")).toBe("F13");
    expect(shortLabel("Ctrl+Alt+Shift+1")).toBe("⌃⌥⇧1");
    expect(shortLabel("Alt+Numpad3")).toBe("⌥Num3");
  });
});
