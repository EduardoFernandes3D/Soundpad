// Fake devices and a fake voice for working on the UI in a browser.
// Add `?nocable` to the URL to see the "cable missing" state.

import type { Backend, FileDropEvent } from "./backend";
import { problem, sameHotkey } from "./hotkey";
import { snapToKey } from "./voice";
import { DEFAULT_VOICE } from "./types";
import type { DeviceInfo, EngineStatus, PitchFrame, PlayingSound, Settings, Snapshot, SoundView } from "./types";

const HOTKEYS = ["F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", null];

const DEMO: [string, string, string, number, number][] = [
  // name, icon, color, volume, duration ms
  ["Aplauso", "hand", "yellow", 0.8, 4200],
  ["Risada", "laugh", "green", 0.8, 3100],
  ["Air Horn", "megaphone", "red", 0.45, 2400],
  ["Suspense", "clapperboard", "blue", 0.7, 6000],
  ["Vitória", "trophy", "yellow", 0.9, 5000],
  ["Erro", "x", "red", 0.6, 1000],
  ["Bruh", "meh", "blurple", 0.65, 1000],
  ["Ba dum tss", "drum", "green", 0.75, 2000],
  ["Sirene", "megaphone", "red", 0.4, 3000],
  ["Grilos", "moon", "blue", 0.85, 4000],
  ["Moeda", "coins", "yellow", 1, 1000],
];

function demoSound(i: number, name: string, icon: string, color: string, volume: number, durationMs: number): SoundView {
  return {
    id: `demo${i}`,
    key: i + 1,
    name,
    file: `demo${i}.mp3`,
    originalFile: `${name.toLowerCase().replace(/\s+/g, "_")}.mp3`,
    volume,
    startMs: 0,
    endMs: null,
    onRepeat: "restart",
    icon,
    color,
    hotkey: HOTKEYS[i] ?? null,
    favorite: i < 3,
    durationMs,
    sampleRate: 44100,
    peakDb: -1.2 - i * 0.7,
    suggestedVolume: 0.45,
    error: null,
  };
}

function device(id: string, name: string, dir: "input" | "output", isDefault = false): DeviceInfo {
  const lower = name.toLowerCase();
  return {
    id,
    name,
    direction: dir,
    isDefault,
    isVirtualCable: dir === "output" && lower.includes("cable input"),
    isCableReturn: dir === "input" && lower.includes("cable output"),
  };
}

export function createMockBackend(): Backend {
  const noCable = new URLSearchParams(location.search).has("nocable");
  const inputs = [
    device("wasapi:mic-usb", "Microfone (USB Audio Device)", "input", true),
    device("wasapi:mic-realtek", "Microfone (Realtek(R) Audio)", "input"),
  ];
  const outputs = [
    device("wasapi:fones", "Fones de ouvido (Realtek(R) Audio)", "output", true),
    device("wasapi:monitor", "LG ULTRAGEAR (NVIDIA High Definition Audio)", "output"),
  ];
  if (!noCable) {
    inputs.push(device("wasapi:cable-out", "CABLE Output (VB-Audio Virtual Cable)", "input"));
    outputs.push(device("wasapi:cable-in", "CABLE Input (VB-Audio Virtual Cable)", "output"));
  }

  let settings: Settings = {
    devices: { input: null, cable: null, monitor: null },
    micGain: 1,
    masterVolume: 0.8,
    monitorEnabled: false,
    monitorVolume: 0.8,
    hotkeysEnabled: true,
    stopAllHotkey: "Ctrl+Alt+Shift+0",
    voice: new URLSearchParams(location.search).has("voiceoff") ? DEFAULT_VOICE : { ...DEFAULT_VOICE, enabled: true },
    voicePresets: [
      { name: "Trap pesado", voice: { ...DEFAULT_VOICE, strength: 1, humanize: 0 } },
      { name: "Natural", voice: { ...DEFAULT_VOICE, strength: 0.4, humanize: 0.5 } },
    ],
    closeToTray: true,
    // `?setup` shows the first-run guide.
    setupDone: !new URLSearchParams(location.search).has("setup"),
  };
  let autostart = false;
  // A sung melody around A3 with vibrato and glides between notes, plus pauses.
  const MELODY = [55, 57, 57, 59, 57, 55, 53, 55, 57, 59];
  let sungTime = 0;
  let corrected: number | null = null;
  const sing = (): PitchFrame => {
    sungTime += 0.005;
    const beat = sungTime / 0.45;
    const i = Math.floor(beat) % MELODY.length;
    const into = beat - Math.floor(beat);
    if (into > 0.88) {
      corrected = null;
      return { input: null, output: null };
    }
    const from = MELODY[(i + MELODY.length - 1) % MELODY.length];
    const glide = Math.min(1, into / 0.18);
    const sung = from + (MELODY[i] - from) * glide - 0.35 + Math.sin(sungTime * 34) * 0.18;
    const v = settings.voice;
    const shift = v.effect === "deep" ? -5 : v.effect === "high" ? 5 : v.effect === "echo" ? 0 : v.voicePitch;
    if (!v.enabled) return { input: sung, output: sung };
    if (v.effect !== "autotune" && v.effect !== "robot") return { input: sung, output: sung + shift };
    const target = v.effect === "robot" ? 57 : snapToKey(sung, v.key);
    const tauMs = 1 + (1 - v.strength) ** 2 * 200;
    corrected ??= sung;
    corrected += (target - corrected) * (1 - Math.exp(-5 / tauMs));
    return { input: sung, output: corrected + shift };
  };
  const hotkeyErrors = (): Record<string, string> => {
    const errors: Record<string, string> = {};
    if (new URLSearchParams(location.search).has("taken")) errors[sounds[2]?.id ?? ""] = "outro programa já usa esse atalho; escolha outro";
    return errors;
  };
  const libraryState = () => ({ sounds, hotkeyErrors: hotkeyErrors() });

  const empty = new URLSearchParams(location.search).has("empty");
  let sounds: SoundView[] = empty ? [] : DEMO.map(([n, ic, c, v, d], i) => demoSound(i, n, ic, c, v, d));
  let playbacks: { key: number; route: PlayingSound["route"]; started: number; durationMs: number }[] = [];
  const prune = () => (playbacks = playbacks.filter((p) => performance.now() - p.started < p.durationMs));
  const find = (id: string) => sounds.find((s) => s.id === id);
  const startPlay = (s: SoundView, route: PlayingSound["route"], startMs = s.startMs, endMs = s.endMs) => {
    const durationMs = (endMs ?? s.durationMs) - startMs;
    playbacks.push({ key: s.key, route, started: performance.now(), durationMs });
  };

  const snapshot = (): Snapshot => ({
    devices: { inputs, outputs },
    settings,
    active: {
      input: settings.devices.input ?? inputs[0].id,
      cable: settings.devices.cable ?? outputs.find((d) => d.isVirtualCable)?.id ?? null,
      monitor: settings.devices.monitor ?? outputs[0].id,
    },
    error: null,
    hotkeyErrors: hotkeyErrors(),
  });

  return {
    getSnapshot: async () => snapshot(),
    setDevices: async (patch) => {
      settings = { ...settings, devices: { ...settings.devices, ...patch } };
      return snapshot();
    },
    setLevels: async (patch) => {
      settings = { ...settings, ...patch };
      return settings;
    },
    rescanDevices: async () => snapshot(),

    listSounds: async () => libraryState(),
    importSounds: async (paths) => {
      const added = paths.map((p, i) => {
        const name = p.replace(/^.*[\\/]/, "").replace(/\.[^.]+$/, "").replace(/[_-]+/g, " ");
        return demoSound(sounds.length + i, name.charAt(0).toUpperCase() + name.slice(1), "music", "blurple", 0.8, 2000);
      });
      sounds = [...sounds, ...added];
      return { added, failed: [] };
    },
    updateSound: async (sound) => {
      const current = find(sound.id)!;
      const updated = { ...current, ...sound };
      sounds = sounds.map((s) =>
        s.id === sound.id ? updated : sameHotkey(s.hotkey, sound.hotkey) ? { ...s, hotkey: null } : s,
      );
      return libraryState();
    },
    removeSound: async (id) => {
      sounds = sounds.filter((s) => s.id !== id);
      return libraryState();
    },
    pauseHotkeys: async () => {},
    setHotkeySettings: async (patch) => {
      if (patch.enabled !== undefined) settings = { ...settings, hotkeysEnabled: patch.enabled };
      if (patch.stopAll !== undefined) settings = { ...settings, stopAllHotkey: patch.stopAll };
      return snapshot();
    },
    setVoice: async (voice) => {
      settings = { ...settings, voice };
      return settings;
    },
    saveVoicePreset: async (name) => {
      const others = settings.voicePresets.filter((p) => p.name.toLowerCase() !== name.trim().toLowerCase());
      settings = { ...settings, voicePresets: [...others, { name: name.trim(), voice: settings.voice }] };
      return settings;
    },
    deleteVoicePreset: async (name) => {
      settings = { ...settings, voicePresets: settings.voicePresets.filter((p) => p.name !== name) };
      return settings;
    },
    setAppPrefs: async (patch) => {
      settings = { ...settings, ...patch };
      return settings;
    },
    getAutostart: async () => autostart,
    setAutostart: async (enabled) => (autostart = enabled),
    onSettings: async () => () => {},
    installVbCable: async () => {
      await new Promise((r) => setTimeout(r, 800));
    },
    // In the browser, F13/F14/F15 pretend to be the mouse buttons.
    onHotkeyFired: async (cb) => {
      const onKey = (e: KeyboardEvent) => {
        const slot = { F13: sounds[0]?.id, F14: sounds[1]?.id, F15: "stopAll" }[e.code];
        if (slot) cb(slot);
      };
      window.addEventListener("keydown", onKey);
      return () => window.removeEventListener("keydown", onKey);
    },
    webSearch: async (query, page) => {
      await new Promise((r) => setTimeout(r, 300));
      if (new URLSearchParams(location.search).has("offline")) throw "não deu para abrir o Myinstants (sem internet?)";
      const names = query.trim()
        ? [`${query} (original)`, `${query} remix`, `${query} grave`, `${query} 2`, `${query} slowed`, `${query} meme`]
        : ["Faustão errou", "Ai que delícia, cara", "Vine boom", "Bruh", "Tururu", "Cavalo!", "Que isso, meu filho, calma", "Sad violin", "Rapaz…", "Among Us", "Já acabou, Jéssica?", "Windows XP erro"];
      return {
        sounds: names.map((title, i) => ({
          title,
          audioUrl: `https://www.myinstants.com/media/sounds/mock_${page}_${i}.mp3`,
          pageUrl: null,
        })),
        hasMore: page < 3,
      };
    },
    webPreview: async () => 2500,
    webStopPreview: async () => {},
    webAdd: async (url, title) => {
      const s = demoSound(sounds.length + 100, title, "music", "blurple", 0.8, 2500);
      s.id = `web${sounds.length}`;
      s.originalFile = url.replace(/^.*\//, "");
      sounds = [...sounds, s];
      return { id: s.id, library: libraryState() };
    },
    startKeyDetection: async () => {},
    detectKey: async () => ({ root: 9, mode: "minor" }),
    checkHotkey: async (accelerator) => {
      const p = problem(accelerator);
      if (p) throw p;
    },
    reorderSounds: async (ids) => {
      sounds = ids.map((id) => find(id)!).filter(Boolean);
    },
    soundWaveform: async (id) => {
      const seed = id.length + (find(id)?.key ?? 1);
      return Array.from({ length: 160 }, (_, i) => {
        const env = Math.sin((i / 160) * Math.PI) ** 0.6 * (1 - i / 220);
        return Math.min(1, Math.abs(Math.sin(i * 0.7 + seed)) * 0.5 * env + env * 0.45);
      });
    },
    triggerSound: async (id) => {
      const s = find(id);
      if (!s) return;
      prune();
      const isPlaying = playbacks.some((p) => p.key === s.key);
      if (isPlaying && s.onRepeat !== "overlap") playbacks = playbacks.filter((p) => p.key !== s.key);
      if (!isPlaying || s.onRepeat !== "stop") startPlay(s, "mic");
    },
    previewSound: async (id, options) => {
      const s = find(id);
      if (!s) return;
      playbacks = playbacks.filter((p) => p.key !== s.key);
      startPlay(s, options.route, options.startMs, options.endMs);
    },
    setPlayingVolume: async () => {},
    stopSound: async (id) => {
      const s = find(id);
      playbacks = playbacks.filter((p) => p.key !== s?.key);
    },
    stopAll: async () => {
      playbacks = [];
    },
    pickSoundFiles: async () => ["meu_som_novo.mp3"],
    onFileDrop: async (cb: (e: FileDropEvent) => void) => {
      const over = (e: DragEvent) => {
        e.preventDefault();
        cb({ type: "over" });
      };
      const leave = (e: DragEvent) => {
        if (!e.relatedTarget) cb({ type: "leave" });
      };
      const drop = (e: DragEvent) => {
        e.preventDefault();
        cb({ type: "drop", paths: Array.from(e.dataTransfer?.files ?? []).map((f) => f.name) });
      };
      window.addEventListener("dragover", over);
      window.addEventListener("dragleave", leave);
      window.addEventListener("drop", drop);
      return () => {
        window.removeEventListener("dragover", over);
        window.removeEventListener("dragleave", leave);
        window.removeEventListener("drop", drop);
      };
    },
    onStatus: async (cb) => {
      const start = performance.now();
      const timer = setInterval(() => {
        const t = (performance.now() - start) / 1000;
        // Syllable-like bursts of "speech".
        const envelope = Math.max(0, Math.sin(t * 5.3) * Math.sin(t * 1.7));
        const mic = 0.02 + envelope * 0.35 * settings.micGain;
        const status: EngineStatus = {
          running: true,
          cableConnected: !noCable,
          monitorEnabled: settings.monitorEnabled,
          micPeak: mic * (1 + Math.random() * 0.2),
          micRms: mic * 0.6,
          cablePeak: noCable ? 0 : mic * settings.masterVolume,
          latencyMs: 21 + Math.random() * 2 + (settings.voice.enabled ? 9 : 0),
          monitorLatencyMs: 23 + Math.random() * 2 + (settings.voice.enabled ? 9 : 0),
          voiceLatencyMs: settings.voice.enabled ? 9 : 0,
          sampleRate: 48000,
          underruns: 0,
          overruns: 0,
          error: null,
          pitch: Array.from({ length: 7 }, sing),
          playing: (prune(),
          playbacks.map((p) => ({
            soundKey: p.key,
            route: p.route,
            elapsedMs: performance.now() - p.started,
            durationMs: p.durationMs,
          }))),
        };
        cb(status);
      }, 33);
      return () => clearInterval(timer);
    },
  };
}
