import { useState } from "react";
import { ChevronDown, Trash2 } from "lucide-react";
import { EffectButtons } from "../components/EffectButtons";
import { KeyPicker } from "../components/KeyPicker";
import { PitchGraph } from "../components/PitchGraph";
import { Slider } from "../components/Slider";
import { Switch } from "../components/Switch";
import { formatLatency } from "../lib/meter";
import type { Audio } from "../lib/useAudio";
import { effectLabel, formatSemitones, noteName, samePreset, usesKey } from "../lib/voice";

export function VoicePage({ audio }: { audio: Audio }) {
  const { voice, setVoice, status, pitchHistory } = audio;
  const monitorOn = audio.snapshot?.settings.monitorEnabled ?? false;
  const fixedPitch = voice.effect === "deep" || voice.effect === "high" || voice.effect === "echo";
  const keyMatters = usesKey(voice.effect);

  const recent = pitchHistory.slice(-40);
  const lastSung = [...recent].reverse().find((f) => f.input !== null);
  const hearing = lastSung !== undefined;

  return (
    <>
      <header className="voice-head">
        <div className="grow">
          <h1>{voice.enabled ? effectLabel(voice.effect) : "Voz"}</h1>
          <p>Ajuste e teste ao vivo. Tudo que você muda aqui vale na hora, no Discord também.</p>
        </div>
        <PresetPicker audio={audio} />
        <SaveAs onSave={audio.savePreset} />
      </header>

      <div className="voice-toggle card">
        <div className="grow">
          <strong>Processamento de voz</strong>
          <span className="hint">
            {voice.enabled ? "Ligado: o Discord ouve sua voz com o efeito." : "Desligado: sua voz vai limpa para o Discord."}
          </span>
        </div>
        <Switch label="Processamento de voz" checked={voice.enabled} onChange={(enabled) => setVoice({ enabled })} />
      </div>
      <EffectButtons effect={voice.effect} enabled={voice.enabled} onPick={(effect) => setVoice({ effect, enabled: true })} />

      <section className="card graph-card" aria-label="Ao vivo">
        <div className="graph-top">
          <span className={hearing ? "live-chip on" : "live-chip"}>
            <span className="dot" />
            {hearing ? "Ouvindo você" : "Em silêncio"}
          </span>
          <span className="mono hint">
            latência {formatLatency(status.latencyMs)}
            {lastSung && ` · nota atual ${noteName(lastSung.input!)} → ${noteName(lastSung.output ?? lastSung.input!)}`}
          </span>
          <span className="grow" />
          <span className="switch-label">Me ouvir no fone</span>
          <Switch
            label="Me ouvir no fone"
            checked={monitorOn}
            onChange={(monitorEnabled) => audio.setLevels({ monitorEnabled })}
          />
        </div>
        <PitchGraph frames={pitchHistory} musicalKey={voice.key} />
        <div className="legend">
          <span>
            <i className="corrected" /> {voice.enabled ? "Sua voz com efeito" : "Sua voz"}
          </span>
          {voice.enabled && (
            <span>
              <i className="sung" /> Sua voz original
            </span>
          )}
        </div>
      </section>

      <div className="voice-grid">
        <KeyPicker value={voice.key} onChange={(key) => setVoice({ key })} detect={audio.detectKey} />
        <section className="card sliders-card" aria-label="Ajustes">
          <SliderRow
            title="Força da correção"
            hint="natural ⟷ robótico"
            value={`${Math.round(voice.strength * 100)}%`}
            disabled={!keyMatters}
          >
            <Slider accent label="Força da correção" value={voice.strength} onChange={(strength) => setVoice({ strength })} />
          </SliderRow>
          <SliderRow
            title="Humanizar"
            hint="deixa notas longas mais soltas"
            value={`${Math.round(voice.humanize * 100)}%`}
            disabled={voice.effect !== "autotune"}
          >
            <Slider accent label="Humanizar" value={voice.humanize} onChange={(humanize) => setVoice({ humanize })} />
          </SliderRow>
          <SliderRow
            title="Tom da voz"
            hint={fixedPitch ? `o efeito ${effectLabel(voice.effect)} já define o tom` : "mais grave ⟷ mais aguda"}
            value={formatSemitones(voice.voicePitch)}
            disabled={fixedPitch}
          >
            <Slider
              accent
              label="Tom da voz"
              min={-12}
              max={12}
              step={1}
              value={voice.voicePitch}
              onChange={(voicePitch) => setVoice({ voicePitch })}
            />
          </SliderRow>
          <SliderRow title="Mistura" hint="voz original ⟷ só efeito" value={`${Math.round(voice.mix * 100)}%`}>
            <Slider accent label="Mistura" value={voice.mix} onChange={(mix) => setVoice({ mix })} />
          </SliderRow>
          {status.voiceLatencyMs > 0 && (
            <p className="hint">O efeito soma {formatLatency(status.voiceLatencyMs)} de atraso à sua voz.</p>
          )}
        </section>
      </div>
    </>
  );
}

function SliderRow({
  title,
  hint,
  value,
  disabled,
  children,
}: {
  title: string;
  hint: string;
  value: string;
  disabled?: boolean;
  children: React.ReactNode;
}) {
  return (
    <div className={disabled ? "slider-row off" : "slider-row"}>
      <div className="row">
        <span>
          <strong>{title}</strong>
          <span className="hint"> · {hint}</span>
        </span>
        <span className="mono value">{value}</span>
      </div>
      {children}
    </div>
  );
}

function PresetPicker({ audio }: { audio: Audio }) {
  const presets = audio.snapshot?.settings.voicePresets ?? [];
  const current = presets.find((p) => samePreset(p.voice, audio.voice));
  return (
    <div className="preset">
      <label className="select preset-select">
        <span className="hint">Preset</span>
        <span className="current">{current?.name ?? (presets.length ? "Personalizado" : "Nenhum salvo")}</span>
        <ChevronDown size={14} strokeWidth={2.6} />
        <select
          aria-label="Preset"
          value={current?.name ?? ""}
          onChange={(e) => {
            const p = presets.find((x) => x.name === e.target.value);
            if (p) audio.setVoice({ ...p.voice, enabled: true });
          }}
        >
          <option value="" disabled>
            Personalizado
          </option>
          {presets.map((p) => (
            <option key={p.name} value={p.name}>
              {p.name}
            </option>
          ))}
        </select>
      </label>
      {current && (
        <button
          className="icon-button"
          aria-label={`Excluir preset ${current.name}`}
          title="Excluir este preset"
          onClick={() => audio.deletePreset(current.name)}
        >
          <Trash2 size={16} />
        </button>
      )}
    </div>
  );
}

function SaveAs({ onSave }: { onSave(name: string): void }) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const save = () => {
    if (!name.trim()) return;
    onSave(name);
    setName("");
    setOpen(false);
  };
  return (
    <div className="save-as">
      <button className="button outline" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
        Salvar como…
      </button>
      {open && (
        <form
          className="popover"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <label className="label" htmlFor="preset-name">
            Nome do preset
          </label>
          <input
            id="preset-name"
            className="text-input"
            autoFocus
            placeholder="Ex.: Trap pesado"
            maxLength={40}
            value={name}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), setOpen(false))}
          />
          <div className="row">
            <span className="hint">Mesmo nome substitui.</span>
            <button className="button accent" type="submit" disabled={!name.trim()}>
              Salvar
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
