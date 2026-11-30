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
}

export interface Snapshot {
  devices: DeviceList;
  settings: Settings;
  active: DeviceSelection;
  error: string | null;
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
  sampleRate: number;
  underruns: number;
  overruns: number;
  error: string | null;
}

export type DevicePatch = Partial<DeviceSelection>;

export type LevelsPatch = Partial<
  Pick<Settings, "micGain" | "masterVolume" | "monitorEnabled" | "monitorVolume">
>;

export const IDLE_STATUS: EngineStatus = {
  running: false,
  cableConnected: false,
  monitorEnabled: false,
  micPeak: 0,
  micRms: 0,
  cablePeak: 0,
  latencyMs: 0,
  monitorLatencyMs: 0,
  sampleRate: 0,
  underruns: 0,
  overruns: 0,
  error: null,
};
