// The only file that talks to Rust. In a plain browser (`npm run dev` without
// Tauri) it falls back to a fake backend so the UI can be designed and tested.

import type {
  DevicePatch,
  EngineStatus,
  ImportResult,
  LevelsPatch,
  PlayOptions,
  Settings,
  Snapshot,
  SoundEntry,
  SoundView,
} from "./types";

/** Drag-and-drop of files onto the window. */
export type FileDropEvent =
  | { type: "over" }
  | { type: "leave" }
  | { type: "drop"; paths: string[] };

export interface Backend {
  getSnapshot(): Promise<Snapshot>;
  setDevices(patch: DevicePatch): Promise<Snapshot>;
  setLevels(patch: LevelsPatch): Promise<Settings>;
  rescanDevices(): Promise<Snapshot>;
  onStatus(cb: (status: EngineStatus) => void): Promise<() => void>;

  listSounds(): Promise<SoundView[]>;
  importSounds(paths: string[]): Promise<ImportResult>;
  updateSound(sound: SoundEntry): Promise<SoundView>;
  removeSound(id: string): Promise<void>;
  reorderSounds(ids: string[]): Promise<void>;
  soundWaveform(id: string): Promise<number[]>;
  triggerSound(id: string): Promise<void>;
  previewSound(id: string, options: PlayOptions): Promise<void>;
  setPlayingVolume(id: string, volume: number): Promise<void>;
  stopSound(id: string): Promise<void>;
  stopAll(): Promise<void>;
  /** Opens the system file picker; resolves to the chosen paths. */
  pickSoundFiles(): Promise<string[]>;
  onFileDrop(cb: (e: FileDropEvent) => void): Promise<() => void>;
}

export const SOUND_EXTENSIONS = ["mp3", "wav", "ogg", "flac", "m4a", "aac", "aif", "aiff", "opus"];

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

    listSounds: () => invoke("list_sounds"),
    importSounds: (paths) => invoke("import_sounds", { paths }),
    updateSound: (sound) => invoke("update_sound", { sound }),
    removeSound: (id) => invoke("remove_sound", { id }),
    reorderSounds: (ids) => invoke("reorder_sounds", { ids }),
    soundWaveform: (id) => invoke("sound_waveform", { id }),
    triggerSound: (id) => invoke("trigger_sound", { id }),
    previewSound: (id, options) => invoke("preview_sound", { id, options }),
    setPlayingVolume: (id, volume) => invoke("set_playing_volume", { id, volume }),
    stopSound: (id) => invoke("stop_sound", { id }),
    stopAll: () => invoke("stop_all"),
    pickSoundFiles: async () => {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        multiple: true,
        title: "Adicionar sons",
        filters: [{ name: "Áudio", extensions: SOUND_EXTENSIONS }],
      });
      return picked ?? [];
    },
    onFileDrop: async (cb) => {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      return getCurrentWebview().onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") cb({ type: "over" });
        else if (p.type === "leave") cb({ type: "leave" });
        else if (p.type === "drop") cb({ type: "drop", paths: p.paths });
      });
    },
  };
}

let backend: Promise<Backend> | null = null;

/** The one shared backend (Tauri, or the mock in a plain browser). */
export function getBackend(): Promise<Backend> {
  backend ??= isTauri ? tauriBackend() : import("./mockBackend").then((m) => m.createMockBackend());
  return backend;
}
