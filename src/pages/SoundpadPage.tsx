import { useMemo, useState } from "react";
import { AlertTriangle, ArrowRight, ChevronDown, FileAudio, Mic, Plus, Search, X } from "lucide-react";
import { EffectButtons } from "../components/EffectButtons";
import { PitchGraph } from "../components/PitchGraph";
import { Slider } from "../components/Slider";
import { BarMeter } from "../components/Meters";
import { Switch } from "../components/Switch";
import { shortName } from "../components/DeviceSelect";
import { SoundTile } from "../components/SoundTile";
import { SoundEditor } from "../components/SoundEditor";
import { formatLatency, percent } from "../lib/meter";
import type { Audio } from "../lib/useAudio";
import type { Sounds } from "../lib/useSounds";
import type { Key } from "../lib/types";
import { MODES, NOTES, keyLabel, usesKey, voiceSummary } from "../lib/voice";

export function SoundpadPage({ audio, sounds }: { audio: Audio; sounds: Sounds }) {
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const filtered = useMemo(() => {
    const q = normalize(query.trim());
    return q ? sounds.sounds.filter((s) => normalize(s.name).includes(q)) : sounds.sounds;
  }, [sounds.sounds, query]);
  const editingSound = sounds.sounds.find((s) => s.id === editing);

  return (
    <>
      <VoiceHeader audio={audio} />
      <EffectButtons
        effect={audio.voice.effect}
        enabled={audio.voice.enabled}
        onPick={(effect) => audio.setVoice({ effect, enabled: true })}
      />
      <QuickCard audio={audio} />
      <LiveCard audio={audio} />

      <section className="sounds-section">
        <div className="section-head">
          <div>
            <h2>Sons</h2>
            <p>Clique ou aperte o atalho para tocar no Discord. Clique direito para editar.</p>
          </div>
          <div className="section-actions">
            {sounds.sounds.length > 0 && (
              <label className="search">
                <Search size={16} />
                <input
                  placeholder="Buscar som…"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  aria-label="Buscar som"
                />
              </label>
            )}
            <button className="button" onClick={sounds.add}>
              <Plus size={16} strokeWidth={2.6} />
              Adicionar
            </button>
          </div>
        </div>

        {sounds.lastImport && (sounds.lastImport.failed.length > 0 || sounds.lastImport.added.length > 0) && (
          <ImportNotice sounds={sounds} />
        )}

        {sounds.loaded && sounds.sounds.length === 0 ? (
          <button className="empty-sounds" onClick={sounds.add}>
            <FileAudio size={28} color="var(--text-4)" />
            <strong>Solte seus sons aqui</strong>
            <span>Arraste arquivos .mp3, .wav, .ogg ou .flac para esta janela, ou clique para escolher.</span>
          </button>
        ) : (
          <div className="sound-grid">
            {filtered.map((s) => (
              <SoundTile
                key={s.id}
                sound={s}
                hotkeyError={sounds.hotkeyErrors[s.id]}
                playing={sounds.playing.get(s.id)}
                onPlay={() => sounds.trigger(s.id)}
                onEdit={() => setEditing(s.id)}
              />
            ))}
            {!query && (
              <button className="tile add-tile" onClick={sounds.add}>
                <Plus size={22} color="var(--text-4)" />
                <span>Solte um .mp3 ou .wav</span>
              </button>
            )}
            {query && filtered.length === 0 && <span className="hint">Nenhum som com "{query}".</span>}
          </div>
        )}
      </section>

      {editingSound && <SoundEditor sound={editingSound} sounds={sounds} onClose={() => setEditing(null)} />}
      {sounds.dragging && (
        <div className="drop-overlay">
          <FileAudio size={40} />
          <strong>Solte para adicionar</strong>
          <span>mp3, wav, ogg, flac ou m4a</span>
        </div>
      )}
    </>
  );
}

function normalize(s: string) {
  return s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
}

function ImportNotice({ sounds }: { sounds: Sounds }) {
  const r = sounds.lastImport!;
  const ok = r.added.length;
  return (
    <div className={r.failed.length ? "warn" : "notice"}>
      {r.failed.length > 0 && <AlertTriangle size={16} />}
      <span className="grow">
        {ok > 0 && `${ok === 1 ? "1 som adicionado" : `${ok} sons adicionados`}. `}
        {r.failed.length > 0 &&
          `Não deu para adicionar: ${r.failed.map((f) => `${f.file} (${f.error})`).join(", ")}.`}
      </span>
      <button className="icon-button" aria-label="Fechar aviso" onClick={sounds.dismissImport}>
        <X size={16} />
      </button>
    </div>
  );
}

function VoiceHeader({ audio }: { audio: Audio }) {
  const monitorOn = audio.snapshot?.settings.monitorEnabled ?? false;
  const on = audio.voice.enabled;
  return (
    <header className="page-header">
      <div className={on ? "avatar" : "avatar off"}>
        <Mic size={28} strokeWidth={2} />
      </div>
      <div className="grow">
        <h1>Processamento de voz</h1>
        <p>{voiceSummary(audio.voice, monitorOn)}</p>
      </div>
      <Switch label="Processamento de voz" checked={on} onChange={(enabled) => audio.setVoice({ enabled })} />
    </header>
  );
}

/** Tom, Intensidade and a small live graph, for quick changes without leaving the grid. */
function QuickCard({ audio }: { audio: Audio }) {
  const { voice, setVoice } = audio;
  const keyMatters = usesKey(voice.effect);
  return (
    <section className={keyMatters ? "card quick-card" : "card quick-card dim"} aria-label="Ajuste rápido">
      <div className="quick-col">
        <span className="label">Tom</span>
        <KeySelect value={voice.key} onChange={(key) => setVoice({ key })} />
      </div>
      <div className="quick-col wide">
        <div className="row">
          <span className="label">Intensidade</span>
          <span className="mono value">{Math.round(voice.strength * 100)}%</span>
        </div>
        <Slider accent label="Intensidade da correção" value={voice.strength} onChange={(strength) => setVoice({ strength })} />
      </div>
      <div className="quick-col graph">
        <span className="label">Ao vivo</span>
        <PitchGraph frames={audio.pitchHistory} musicalKey={voice.key} mini showInput={false} />
      </div>
    </section>
  );
}

const KEY_OPTIONS: Key[] = [
  ...NOTES.flatMap((_, root) => [
    { root, mode: "major" as const },
    { root, mode: "minor" as const },
  ]),
  { root: 0, mode: "chromatic" },
];
const keyId = (k: Key) => (k.mode === "chromatic" ? "chromatic" : `${k.root}-${k.mode}`);

function KeySelect({ value, onChange }: { value: Key; onChange(key: Key): void }) {
  return (
    <label className="select key-select">
      <span className="current">{keyLabel(value)}</span>
      <ChevronDown size={14} strokeWidth={2.6} />
      <select
        aria-label="Tom"
        value={keyId(value)}
        onChange={(e) => {
          const k = KEY_OPTIONS.find((o) => keyId(o) === e.target.value);
          if (k) onChange(k.mode === "chromatic" ? { ...value, mode: "chromatic" } : k);
        }}
      >
        {MODES.filter((m) => m.mode !== "chromatic").map((m) => (
          <optgroup key={m.mode} label={m.label}>
            {KEY_OPTIONS.filter((k) => k.mode === m.mode).map((k) => (
              <option key={keyId(k)} value={keyId(k)}>
                {keyLabel(k)}
              </option>
            ))}
          </optgroup>
        ))}
        <option value="chromatic">{keyLabel({ root: 0, mode: "chromatic" })}</option>
      </select>
    </label>
  );
}

function LiveCard({ audio }: { audio: Audio }) {
  const { snapshot, status, levels } = audio;
  const name = (id: string | null | undefined, list = snapshot?.devices.outputs) =>
    list?.find((d) => d.id === id)?.name;
  const micName = name(snapshot?.active.input, snapshot?.devices.inputs);
  const cableName = name(snapshot?.active.cable);
  return (
    <section className="card live-card" aria-label="Ao vivo">
      <div className="live-col">
        <div className="row">
          <span className="label">Microfone</span>
          <span className="value">{percent(levels.mic)}</span>
        </div>
        <BarMeter position={levels.mic} label="Nível do microfone" />
        <div className="flow">
          <span className="chip" title={micName}>
            {micName ? shortName(micName) : "Nenhum microfone"}
          </span>
        </div>
      </div>
      <div className="live-col">
        <div className="row">
          <span className="label">Indo para o Discord</span>
          <span className="value">{status.cableConnected ? percent(levels.cable) : "—"}</span>
        </div>
        <BarMeter position={status.cableConnected ? levels.cable : 0} label="Nível enviado ao Discord" />
        <div className="flow">
          {cableName ? (
            <>
              <span className="chip" title={cableName}>
                {shortName(cableName)}
              </span>
              <ArrowRight size={14} />
              <span>Discord</span>
            </>
          ) : (
            <span className="chip missing">Cabo virtual não encontrado</span>
          )}
        </div>
      </div>
      <div className="latency">
        <span className="label">Atraso</span>
        <span className="big">{formatLatency(status.latencyMs)}</span>
        <span className="hint">meta: abaixo de 30 ms</span>
        <label className="monitor-toggle">
          <Switch
            small
            label="Me ouvir no fone"
            checked={snapshot?.settings.monitorEnabled ?? false}
            onChange={(monitorEnabled) => audio.setLevels({ monitorEnabled })}
          />
          Me ouvir no fone
        </label>
      </div>
    </section>
  );
}
