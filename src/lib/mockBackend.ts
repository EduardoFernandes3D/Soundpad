// Fake devices and a fake voice for working on the UI in a browser.
// Add `?nocable` to the URL to see the "cable missing" state.

import type { Backend } from "./backend";
import type { DeviceInfo, EngineStatus, Settings, Snapshot } from "./types";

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
          latencyMs: 21 + Math.random() * 2,
          monitorLatencyMs: 23 + Math.random() * 2,
          sampleRate: 48000,
          underruns: 0,
          overruns: 0,
          error: null,
        };
        cb(status);
      }, 33);
      return () => clearInterval(timer);
    },
  };
}
