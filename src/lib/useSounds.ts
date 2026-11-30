import { useCallback, useEffect, useMemo, useState } from "react";
import { getBackend, SOUND_EXTENSIONS } from "./backend";
import type { ImportResult, LibraryState, PlayingSound, PlayOptions, SoundEntry, SoundView } from "./types";

export interface Sounds {
  sounds: SoundView[];
  hotkeyErrors: Record<string, string>;
  loaded: boolean;
  /** Playing info by sound id (the longest-running play if overlapping). */
  playing: Map<string, PlayingSound>;
  dragging: boolean;
  lastImport: ImportResult | null;
  dismissImport(): void;
  trigger(id: string): void;
  preview(id: string, options: PlayOptions): void;
  setPlayingVolume(id: string, volume: number): void;
  stop(id: string): void;
  stopAll(): void;
  add(): void;
  update(sound: SoundEntry): Promise<void>;
  remove(id: string): Promise<void>;
  waveform(id: string): Promise<number[]>;
  /** Downloads a Myinstants sound into the library; resolves with its id. */
  addFromWeb(audioUrl: string, title: string): Promise<string>;
}

export function useSounds(statusPlaying: PlayingSound[]): Sounds {
  const [sounds, setSounds] = useState<SoundView[]>([]);
  const [hotkeyErrors, setHotkeyErrors] = useState<Record<string, string>>({});
  const applyLibrary = useCallback((lib: LibraryState) => {
    setSounds(lib.sounds);
    setHotkeyErrors(lib.hotkeyErrors);
  }, []);
  const [loaded, setLoaded] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [lastImport, setLastImport] = useState<ImportResult | null>(null);

  const importPaths = useCallback(async (paths: string[]) => {
    const audio = paths.filter((p) => SOUND_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""));
    const skipped = paths
      .filter((p) => !audio.includes(p))
      .map((p) => ({ file: p.replace(/^.*[\\/]/, ""), error: "não é um arquivo de áudio" }));
    const backend = await getBackend();
    const result = audio.length ? await backend.importSounds(audio) : { added: [], failed: [] };
    result.failed.push(...skipped);
    if (result.added.length) setSounds((s) => [...s, ...result.added]);
    setLastImport(result);
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    (async () => {
      const backend = await getBackend();
      const lib = await backend.listSounds();
      if (cancelled) return;
      applyLibrary(lib);
      setLoaded(true);
      unlisten = await backend.onFileDrop((e) => {
        if (e.type === "over") setDragging(true);
        else if (e.type === "leave") setDragging(false);
        else {
          setDragging(false);
          if (e.paths.length) importPaths(e.paths);
        }
      });
    })();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [importPaths, applyLibrary]);

  const playing = useMemo(() => {
    const byKey = new Map(sounds.map((s) => [s.key, s.id]));
    const map = new Map<string, PlayingSound>();
    for (const p of statusPlaying) {
      const id = byKey.get(p.soundKey);
      if (!id) continue;
      const prev = map.get(id);
      // With overlapping plays, show the newest one.
      if (!prev || p.elapsedMs < prev.elapsedMs) map.set(id, p);
    }
    return map;
  }, [sounds, statusPlaying]);

  const call = <A extends unknown[]>(fn: (b: Awaited<ReturnType<typeof getBackend>>, ...a: A) => Promise<unknown>) =>
    (...args: A) => {
      getBackend().then((b) => fn(b, ...args)).catch((e) => console.error(e));
    };

  return {
    sounds,
    hotkeyErrors,
    loaded,
    playing,
    dragging,
    lastImport,
    dismissImport: () => setLastImport(null),
    trigger: call((b, id: string) => b.triggerSound(id)),
    preview: call((b, id: string, o: PlayOptions) => b.previewSound(id, o)),
    setPlayingVolume: call((b, id: string, v: number) => b.setPlayingVolume(id, v)),
    stop: call((b, id: string) => b.stopSound(id)),
    stopAll: call((b) => b.stopAll()),
    add: () => {
      getBackend()
        .then((b) => b.pickSoundFiles())
        .then((paths) => {
          if (paths.length) return importPaths(paths);
        });
    },
    update: async (sound) => {
      const b = await getBackend();
      applyLibrary(await b.updateSound(sound));
    },
    remove: async (id) => {
      const b = await getBackend();
      applyLibrary(await b.removeSound(id));
    },
    waveform: async (id) => (await getBackend()).soundWaveform(id),
    addFromWeb: async (audioUrl, title) => {
      const b = await getBackend();
      const added = await b.webAdd(audioUrl, title);
      applyLibrary(added.library);
      return added.id;
    },
  };
}

/** "0:02" style time. */
export function formatTime(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

/** "0:02.4" style time, for the editor. */
export function formatTimePrecise(ms: number): string {
  const tenths = Math.max(0, Math.round(ms / 100));
  const s = Math.floor(tenths / 10);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}.${tenths % 10}`;
}
