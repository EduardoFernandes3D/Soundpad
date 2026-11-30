// Mirrors the Rust types sent over Tauri IPC (camelCase on both sides).

export type Direction = "input" | "output";

export interface DeviceInfo {
  id: string;
  name: string;
  direction: Direction;
  isDefault: boolean;
  /** "CABLE Input": where SoundPad writes so Discord can hear it. */
  isVirtualCable: boolean;
  /** "CABLE Output": Discord's side. Never use it as SoundPad's mic. */
  isCableReturn: boolean;
}

export interface DeviceList {
  inputs: DeviceInfo[];
  outputs: DeviceInfo[];
}

export interface DeviceSelection {
  input: string | null;
  cable: string | null;
  monitor: string | null;
}

export interface Settings {
  devices: DeviceSelection;
  micGain: number;
  masterVolume: number;
  monitorEnabled: boolean;
  monitorVolume: number;
  hotkeysEnabled: boolean;
  stopAllHotkey: string | null;
  voice: VoiceSettings;
  voicePresets: VoicePreset[];
  /** Closing the window keeps SoundPad in the tray. */
  closeToTray: boolean;
  /** First-run guide finished or skipped. */
  setupDone: boolean;
}

export interface AppPrefsPatch {
  closeToTray?: boolean;
  setupDone?: boolean;
}

// ── voice ──

export type VoiceEffect = "autotune" | "robot" | "deep" | "high" | "echo";
export type ScaleMode = "major" | "minor" | "chromatic";

/** Root 0..11 (C = 0). */
export interface Key {
  root: number;
  mode: ScaleMode;
}

export interface VoiceSettings {
  enabled: boolean;
  effect: VoiceEffect;
  key: Key;
  /** "Força da correção" 0..1. */
  strength: number;
  /** "Humanizar" 0..1. */
  humanize: number;
  /** "Tom da voz" in semitones, -12..12. */
  voicePitch: number;
  /** "Mistura" 0..1. */
  mix: number;
}

export interface VoicePreset {
  name: string;
  voice: VoiceSettings;
}

/** One point of the live pitch graph (MIDI notes; null = silence or noise). */
export interface PitchFrame {
  input: number | null;
  output: number | null;
}

export const DEFAULT_VOICE: VoiceSettings = {
  enabled: false,
  effect: "autotune",
  key: { root: 9, mode: "minor" },
  strength: 0.75,
  humanize: 0.2,
  voicePitch: 0,
  mix: 1,
};

export interface Snapshot {
  devices: DeviceList;
  settings: Settings;
  active: DeviceSelection;
  error: string | null;
  /** Sound id (or "stopAll") → why its shortcut is not active. */
  hotkeyErrors: Record<string, string>;
}

/** The sound grid plus shortcut problems. */
export interface LibraryState {
  sounds: SoundView[];
  hotkeyErrors: Record<string, string>;
}

export interface HotkeyPatch {
  enabled?: boolean;
  stopAll?: string | null;
}

export interface EngineStatus {
  running: boolean;
  cableConnected: boolean;
  monitorEnabled: boolean;
  micPeak: number;
  micRms: number;
  cablePeak: number;
  latencyMs: number;
  monitorLatencyMs: number;
  /** Part of the latency added by the voice effect. */
  voiceLatencyMs: number;
  sampleRate: number;
  underruns: number;
  overruns: number;
  error: string | null;
  playing: PlayingSound[];
  /** Pitch graph points since the last status (one every 5 ms). */
  pitch: PitchFrame[];
}

export type Route = "mic" | "headphonesOnly";
export type RepeatMode = "restart" | "stop" | "overlap";

export interface PlayingSound {
  soundKey: number;
  route: Route;
  elapsedMs: number;
  durationMs: number;
}

/** A saved sound (what `sounds.json` stores). */
export interface SoundEntry {
  id: string;
  name: string;
  file: string;
  originalFile: string;
  volume: number;
  startMs: number;
  endMs: number | null;
  onRepeat: RepeatMode;
  icon: string;
  color: string;
  hotkey: string | null;
  favorite: boolean;
}

/** A sound plus facts from decoding it. */
export interface SoundView extends SoundEntry {
  key: number;
  durationMs: number;
  sampleRate: number;
  peakDb: number;
  suggestedVolume: number;
  error: string | null;
}

export interface ImportResult {
  added: SoundView[];
  failed: { file: string; error: string }[];
}

export interface PlayOptions {
  volume: number;
  startMs: number;
  endMs: number | null;
  route: Route;
}

export type DevicePatch = Partial<DeviceSelection>;

export type LevelsPatch = Partial<
  Pick<Settings, "micGain" | "masterVolume" | "monitorEnabled" | "monitorVolume">
>;

/** A sound found on Myinstants ("Explorar"). */
export interface WebSound {
  title: string;
  audioUrl: string;
  pageUrl: string | null;
}

export interface WebSearchPage {
  sounds: WebSound[];
  hasMore: boolean;
}

export interface WebAdded {
  id: string;
  library: LibraryState;
}

export const IDLE_STATUS: EngineStatus = {
  running: false,
  cableConnected: false,
  monitorEnabled: false,
  micPeak: 0,
  micRms: 0,
  cablePeak: 0,
  latencyMs: 0,
  monitorLatencyMs: 0,
  voiceLatencyMs: 0,
  sampleRate: 0,
  underruns: 0,
  overruns: 0,
  error: null,
  playing: [],
  pitch: [],
};
