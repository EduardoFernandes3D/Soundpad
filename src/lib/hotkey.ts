// Turning key presses into shortcut strings the Rust side understands
// ("Ctrl+Alt+Shift+1", "F13"), and showing them.

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "ShiftLeft",
  "ShiftRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
]);

/** The key part of a shortcut from `KeyboardEvent.code` ("KeyA" → "A", "Digit1" → "1"). */
export function keyName(code: string): string {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  return code;
}

export interface Captured {
  accelerator: string | null;
  /** True while only modifiers are held: keep listening. */
  waiting: boolean;
}

/** Builds a shortcut from a keydown. Returns `waiting` while only modifiers are down. */
export function fromKeyEvent(e: Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): Captured {
  if (MODIFIER_CODES.has(e.code) || !e.code) return { accelerator: null, waiting: true };
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  parts.push(keyName(e.code));
  return { accelerator: parts.join("+"), waiting: false };
}

const FKEY = /^F([1-9]|1\d|2[0-4])$/;

/** Same rule as the Rust side, so the capture box can explain right away. */
export function problem(accelerator: string): string | null {
  const parts = accelerator.split("+");
  const key = parts[parts.length - 1];
  const mods = parts.slice(0, -1);
  const isF = FKEY.test(key);
  if (mods.length === 0 && !isF && !key.startsWith("Numpad")) {
    return "Use Ctrl, Alt ou Shift junto com essa tecla, ou uma tecla de F1 a F24.";
  }
  if (mods.length === 1 && mods[0] === "Shift" && !isF) {
    return "Shift sozinho com essa tecla atrapalha a digitação: junte Ctrl ou Alt.";
  }
  return null;
}

/** Same keys, same shortcut, whatever order or spelling ("shift+ctrl+Digit1" = "Ctrl+Shift+1"). */
export function sameHotkey(a: string | null, b: string | null): boolean {
  if (!a || !b) return false;
  const norm = (s: string) => {
    const parts = s.split("+").map((p) => p.trim().toLowerCase());
    const key = keyName(parts.pop() ?? "").toLowerCase().replace(/^key(?=[a-z]$)/, "").replace(/^digit(?=\d$)/, "");
    const mods = parts.map((m) => (m === "control" ? "ctrl" : m === "option" ? "alt" : m)).sort();
    return [...mods, key].join("+");
  };
  return norm(a) === norm(b);
}

/** Compact label for the small badge on a tile: "⌃⌥⇧1", "F13". */
export function shortLabel(accelerator: string): string {
  const parts = accelerator.split("+");
  const key = keyName(parts.pop() ?? "").replace(/^Numpad/, "Num");
  const sym: Record<string, string> = { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Super: "⊞" };
  return parts.map((p) => sym[p] ?? p).join("") + key;
}
