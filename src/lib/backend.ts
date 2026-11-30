// The only file that talks to Rust. In a plain browser (`npm run dev` without
// Tauri) it falls back to a fake backend so the UI can be designed and tested.

import type {
  AppPrefsPatch,
  DevicePatch,
  EngineStatus,
  HotkeyPatch,
  ImportResult,
  Key,
  LevelsPatch,
  LibraryState,
  PlayOptions,
  Settings,
  Snapshot,
  SoundEntry,
  VoiceSettings,
  WebAdded,
  WebSearchPage,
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

  listSounds(): Promise<LibraryState>;
  importSounds(paths: string[]): Promise<ImportResult>;
  updateSound(sound: SoundEntry): Promise<LibraryState>;
  removeSound(id: string): Promise<LibraryState>;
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

  /** Turns global shortcuts off while the capture box listens. */
  pauseHotkeys(paused: boolean): Promise<void>;
  setHotkeySettings(patch: HotkeyPatch): Promise<Snapshot>;
  /** Rejects with the reason when a shortcut can't be used. */
  checkHotkey(accelerator: string): Promise<void>;

  setVoice(voice: VoiceSettings): Promise<Settings>;
  saveVoicePreset(name: string): Promise<Settings>;
  deleteVoicePreset(name: string): Promise<Settings>;
  /** "Detectar pela música": forget what was heard, then call `detectKey` a few seconds later. */
  startKeyDetection(): Promise<void>;
  /** null = not enough notes heard to tell. */
  detectKey(): Promise<Key | null>;

  setAppPrefs(patch: AppPrefsPatch): Promise<Settings>;
  getAutostart(): Promise<boolean>;
  /** Resolves with the new state; rejects with a message Windows gave. */
  setAutostart(enabled: boolean): Promise<boolean>;
  /** Settings changed outside the window (tray menu). */
  onSettings(cb: (settings: Settings) => void): Promise<() => void>;

  /** Myinstants search; an empty query lists what's popular in Brazil. */
  webSearch(query: string, page: number): Promise<WebSearchPage>;
  /** Plays in the headphones only. Resolves with the length in ms. */
  webPreview(audioUrl: string): Promise<number>;
  webStopPreview(): Promise<void>;
  webAdd(audioUrl: string, title: string): Promise<WebAdded>;

  /** Downloads VB-Audio's official VB-Cable pack and starts its setup as admin. */
  installVbCable(): Promise<void>;
  /** A global shortcut fired: the sound id, or "stopAll". */
  onHotkeyFired(cb: (id: string) => void): Promise<() => void>;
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
    pauseHotkeys: (paused) => invoke("pause_hotkeys", { paused }),
    setHotkeySettings: (patch) => invoke("set_hotkey_settings", { patch }),
    checkHotkey: (accelerator) => invoke("check_hotkey", { accelerator }),
    setVoice: (voice) => invoke("set_voice", { voice }),
    saveVoicePreset: (name) => invoke("save_voice_preset", { name }),
    deleteVoicePreset: (name) => invoke("delete_voice_preset", { name }),
    startKeyDetection: () => invoke("start_key_detection"),
    detectKey: () => invoke("detect_key"),
    setAppPrefs: (patch) => invoke("set_app_prefs", { patch }),
    getAutostart: () => invoke("get_autostart"),
    setAutostart: (enabled) => invoke("set_autostart", { enabled }),
    webSearch: (query, page) => invoke("web_search", { query, page }),
    webPreview: (url) => invoke("web_preview", { url }),
    webStopPreview: () => invoke("web_stop_preview"),
    webAdd: (url, title) => invoke("web_add", { url, title }),
    installVbCable: () => invoke("install_vb_cable"),
    onHotkeyFired: (cb) => listen<string>("hotkey://fired", (e) => cb(e.payload)),
    onSettings: (cb) => listen<Settings>("settings://changed", (e) => cb(e.payload)),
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
