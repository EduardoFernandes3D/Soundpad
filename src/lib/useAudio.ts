import { useCallback, useEffect, useRef, useState } from "react";
import { getBackend, type Backend } from "./backend";
import { decay, meterPosition } from "./meter";
import {
  IDLE_STATUS,
  type DevicePatch,
  type EngineStatus,
  type AppPrefsPatch,
  type HotkeyPatch,
  type Key,
  type LevelsPatch,
  type PitchFrame,
  type Snapshot,
  type VoiceSettings,
  DEFAULT_VOICE,
} from "./types";

/** Seconds of pitch graph kept (frames come every 5 ms). */
export const PITCH_HISTORY_FRAMES = 600;

/** Meter values after ballistics, 0..1 on the -60..0 dB scale, plus the raw peaks. */
export interface Levels {
  mic: number;
  cable: number;
  micLinear: number;
}

export interface Audio {
  snapshot: Snapshot | null;
  status: EngineStatus;
  levels: Levels;
  setDevices(patch: DevicePatch): void;
  setLevels(patch: LevelsPatch): void;
  setHotkeys(patch: HotkeyPatch): void;
  rescan(): void;

  voice: VoiceSettings;
  setVoice(patch: Partial<VoiceSettings>): void;
  /** Last ~3 s of the pitch graph, oldest first. Mutated in place on each status. */
  pitchHistory: PitchFrame[];
  savePreset(name: string): void;
  deletePreset(name: string): void;
  /** "Detectar pela música": listens for `ms`, then resolves with the key (null = not sure). */
  detectKey(ms: number): Promise<Key | null>;

  setAppPrefs(patch: AppPrefsPatch): void;
  /** null while unknown. */
  autostart: boolean | null;
  /** Resolves with an error message, or null when it worked. */
  setAutostart(enabled: boolean): Promise<string | null>;
}

export function useAudio(): Audio {
  const backendRef = useRef<Backend | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [status, setStatus] = useState<EngineStatus>(IDLE_STATUS);
  const [levels, setLevelsState] = useState<Levels>({ mic: 0, cable: 0, micLinear: 0 });
  const lastTick = useRef(performance.now());
  const pitchHistory = useRef<PitchFrame[]>([]);
  const [autostart, setAutostartState] = useState<boolean | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let unlistenSettings: (() => void) | undefined;
    let cancelled = false;
    (async () => {
      const backend = await getBackend();
      if (cancelled) return;
      backendRef.current = backend;
      setSnapshot(await backend.getSnapshot());
      backend.getAutostart().then(setAutostartState, () => setAutostartState(false));
      unlistenSettings = await backend.onSettings((settings) => setSnapshot((s) => s && { ...s, settings }));
      unlisten = await backend.onStatus((s) => {
        const now = performance.now();
        const dt = (now - lastTick.current) / 1000;
        lastTick.current = now;
        if (s.pitch.length) {
          const h = pitchHistory.current;
          h.push(...s.pitch);
          if (h.length > PITCH_HISTORY_FRAMES) h.splice(0, h.length - PITCH_HISTORY_FRAMES);
        }
        setStatus(s);
        setLevelsState((prev) => ({
          mic: decay(prev.mic, meterPosition(s.micPeak), dt),
          cable: decay(prev.cable, meterPosition(s.cablePeak), dt),
          micLinear: Math.max(s.micPeak, prev.micLinear * Math.exp(-dt * 6)),
        }));
      });
    })();
    return () => {
      cancelled = true;
      unlisten?.();
      unlistenSettings?.();
    };
  }, []);

  const setDevices = useCallback((patch: DevicePatch) => {
    const backend = backendRef.current;
    if (!backend) return;
    // Opening devices can take a moment on Windows; show the choice right away.
    setSnapshot((s) => s && { ...s, settings: { ...s.settings, devices: { ...s.settings.devices, ...patch } } });
    backend.setDevices(patch).then(setSnapshot);
  }, []);

  const setLevels = useCallback((patch: LevelsPatch) => {
    const backend = backendRef.current;
    if (!backend) return;
    setSnapshot((s) => s && { ...s, settings: { ...s.settings, ...patch } });
    backend.setLevels(patch).then((settings) => setSnapshot((s) => s && { ...s, settings }));
  }, []);

  const setHotkeys = useCallback((patch: HotkeyPatch) => {
    backendRef.current?.setHotkeySettings(patch).then(setSnapshot);
  }, []);

  const rescan = useCallback(() => {
    backendRef.current?.rescanDevices().then(setSnapshot);
  }, []);

  const voice = snapshot?.settings.voice ?? DEFAULT_VOICE;
  const voiceRef = useRef(voice);
  voiceRef.current = voice;

  const setVoice = useCallback((patch: Partial<VoiceSettings>) => {
    const backend = backendRef.current;
    if (!backend) return;
    const next = { ...voiceRef.current, ...patch };
    voiceRef.current = next;
    setSnapshot((s) => s && { ...s, settings: { ...s.settings, voice: next } });
    backend.setVoice(next).then((settings) => setSnapshot((s) => s && { ...s, settings }));
  }, []);

  const savePreset = useCallback((name: string) => {
    backendRef.current
      ?.saveVoicePreset(name)
      .then((settings) => setSnapshot((s) => s && { ...s, settings }));
  }, []);

  const deletePreset = useCallback((name: string) => {
    backendRef.current
      ?.deleteVoicePreset(name)
      .then((settings) => setSnapshot((s) => s && { ...s, settings }));
  }, []);

  const detectKey = useCallback(async (ms: number) => {
    const backend = backendRef.current;
    if (!backend) return null;
    await backend.startKeyDetection();
    await new Promise((resolve) => setTimeout(resolve, ms));
    return backend.detectKey();
  }, []);

  const setAppPrefs = useCallback((patch: AppPrefsPatch) => {
    const backend = backendRef.current;
    if (!backend) return;
    setSnapshot((s) => s && { ...s, settings: { ...s.settings, ...patch } });
    backend.setAppPrefs(patch).then((settings) => setSnapshot((s) => s && { ...s, settings }));
  }, []);

  const setAutostart = useCallback(async (enabled: boolean) => {
    const backend = backendRef.current;
    if (!backend) return null;
    try {
      setAutostartState(await backend.setAutostart(enabled));
      return null;
    } catch (e) {
      return String(e);
    }
  }, []);

  return {
    snapshot,
    status,
    levels,
    setDevices,
    setLevels,
    setHotkeys,
    rescan,
    voice,
    setVoice,
    pitchHistory: pitchHistory.current,
    savePreset,
    deletePreset,
    detectKey,
    setAppPrefs,
    autostart,
    setAutostart,
  };
}
