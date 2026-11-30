import { useCallback, useEffect, useRef, useState } from "react";
import { getBackend, type Backend } from "./backend";
import { decay, meterPosition } from "./meter";
import {
  IDLE_STATUS,
  type DevicePatch,
  type EngineStatus,
  type HotkeyPatch,
  type LevelsPatch,
  type Snapshot,
} from "./types";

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
}

export function useAudio(): Audio {
  const backendRef = useRef<Backend | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [status, setStatus] = useState<EngineStatus>(IDLE_STATUS);
  const [levels, setLevelsState] = useState<Levels>({ mic: 0, cable: 0, micLinear: 0 });
  const lastTick = useRef(performance.now());

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    (async () => {
      const backend = await getBackend();
      if (cancelled) return;
      backendRef.current = backend;
      setSnapshot(await backend.getSnapshot());
      unlisten = await backend.onStatus((s) => {
        const now = performance.now();
        const dt = (now - lastTick.current) / 1000;
        lastTick.current = now;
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

  return { snapshot, status, levels, setDevices, setLevels, setHotkeys, rescan };
}
