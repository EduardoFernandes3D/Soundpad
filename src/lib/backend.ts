// The only file that talks to Rust. In a plain browser (`npm run dev` without
// Tauri) it falls back to a fake backend so the UI can be designed and tested.

import type {
  DevicePatch,
  EngineStatus,
  LevelsPatch,
  Settings,
  Snapshot,
} from "./types";

export interface Backend {
  getSnapshot(): Promise<Snapshot>;
  setDevices(patch: DevicePatch): Promise<Snapshot>;
  setLevels(patch: LevelsPatch): Promise<Settings>;
  rescanDevices(): Promise<Snapshot>;
  onStatus(cb: (status: EngineStatus) => void): Promise<() => void>;
}

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function tauriBackend(): Promise<Backend> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  return {
    getSnapshot: () => invoke("get_snapshot"),
    setDevices: (patch) => invoke("set_devices", { patch }),
    setLevels: (patch) => invoke("set_levels", { patch }),
    rescanDevices: () => invoke("rescan_devices"),
    onStatus: (cb) => listen<EngineStatus>("audio://status", (e) => cb(e.payload)),
  };
}

export async function createBackend(): Promise<Backend> {
  if (isTauri) return tauriBackend();
  const { createMockBackend } = await import("./mockBackend");
  return createMockBackend();
}
