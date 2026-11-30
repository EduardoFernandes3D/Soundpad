import { Headphones, Mic } from "lucide-react";
import { DeviceSelect } from "./DeviceSelect";
import { SegmentMeter } from "./Meters";
import { Slider } from "./Slider";
import type { Audio } from "../lib/useAudio";

export function BottomBar({ audio }: { audio: Audio }) {
  const { snapshot, levels, setDevices, setLevels } = audio;
  if (!snapshot) return <div className="bottom-bar" />;
  const mics = snapshot.devices.inputs.filter((d) => !d.isCableReturn);
  const phones = snapshot.devices.outputs.filter((d) => !d.isVirtualCable);
  return (
    <footer className="bottom-bar">
      <DeviceSelect
        icon={Mic}
        label="Microfone"
        devices={mics}
        value={snapshot.settings.devices.input}
        active={snapshot.active.input}
        onChange={(input) => setDevices({ input })}
        emptyLabel="Nenhum microfone"
      />
      <DeviceSelect
        icon={Headphones}
        label="Fone"
        devices={phones}
        value={snapshot.settings.devices.monitor}
        active={snapshot.active.monitor}
        onChange={(monitor) => setDevices({ monitor })}
        emptyLabel="Nenhum fone"
      />
      <div className="volume">
        Volume geral
        <Slider
          label="Volume geral"
          value={snapshot.settings.masterVolume}
          onChange={(masterVolume) => setLevels({ masterVolume })}
        />
      </div>
      <SegmentMeter linear={levels.micLinear} label="Nível do microfone" />
    </footer>
  );
}
