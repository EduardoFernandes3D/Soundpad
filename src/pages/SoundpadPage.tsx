import { ArrowRight, Mic, Music2, Plus } from "lucide-react";
import { BarMeter } from "../components/Meters";
import { Switch } from "../components/Switch";
import { shortName } from "../components/DeviceSelect";
import { formatLatency, percent } from "../lib/meter";
import type { Audio } from "../lib/useAudio";

export function SoundpadPage({ audio }: { audio: Audio }) {
  const { snapshot, status, levels, setLevels } = audio;
  const settings = snapshot?.settings;
  const name = (id: string | null | undefined, list = snapshot?.devices.outputs) =>
    list?.find((d) => d.id === id)?.name;
  const micName = name(snapshot?.active.input, snapshot?.devices.inputs);
  const cableName = name(snapshot?.active.cable);
  const monitorOn = settings?.monitorEnabled ?? false;

  return (
    <>
      <header className="page-header">
        <div className="avatar">
          <Mic size={28} strokeWidth={2} />
        </div>
        <div className="grow">
          <h1>Sua voz no Discord</h1>
          <p>{monitorOn ? "Você está se ouvindo no fone" : "Ligue para se ouvir no fone e testar o microfone"}</p>
        </div>
        <span className="hint" style={{ fontSize: 13 }}>
          Me ouvir no fone
        </span>
        <Switch
          label="Me ouvir no fone"
          checked={monitorOn}
          onChange={(monitorEnabled) => setLevels({ monitorEnabled })}
        />
      </header>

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
        </div>
      </section>

      <section style={{ display: "flex", flexDirection: "column", gap: 16 }}>
        <div className="section-head">
          <div>
            <h2>Sons</h2>
            <p>Clique ou aperte o atalho para tocar no Discord.</p>
          </div>
          <button className="button" disabled title="Chega na fase 2">
            <Plus size={16} strokeWidth={2.6} />
            Adicionar
          </button>
        </div>
        <div className="empty-sounds">
          <Music2 size={26} color="var(--text-4)" />
          <strong>Nenhum som ainda</strong>
          <span>Na próxima etapa você vai poder soltar arquivos .mp3 e .wav aqui.</span>
        </div>
      </section>
    </>
  );
}
