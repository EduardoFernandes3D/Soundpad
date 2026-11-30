import { useState } from "react";
import { AlertTriangle, Cable, Headphones, Mic, RefreshCw } from "lucide-react";
import { DiscordSteps } from "../components/DiscordSteps";
import { HotkeyCapture } from "../components/HotkeyCapture";
import { MouseCard } from "../components/MouseCard";
import type { Sounds } from "../lib/useSounds";
import { DeviceSelect } from "../components/DeviceSelect";
import { Slider } from "../components/Slider";
import { Switch } from "../components/Switch";
import { formatLatency, percent } from "../lib/meter";
import type { Audio } from "../lib/useAudio";

export function SettingsPage({ audio, sounds }: { audio: Audio; sounds: Sounds }) {
  const [autostartError, setAutostartError] = useState<string | null>(null);
  const { snapshot, status, setDevices, setLevels, rescan, setHotkeys } = audio;
  if (!snapshot) return null;
  const { devices, settings, active } = snapshot;
  const hasCable = devices.outputs.some((d) => d.isVirtualCable);
  const micIsCable = devices.inputs.find((d) => d.id === active.input)?.isCableReturn;
  const cableNotVirtual = active.cable && !devices.outputs.find((d) => d.id === active.cable)?.isVirtualCable;
  const error = status.error ?? snapshot.error;

  return (
    <>
      <header className="page-header">
        <div className="grow">
          <h1>Configurações</h1>
          <p>Dispositivos de áudio, volumes e como ligar o SoundPad no Discord.</p>
        </div>
        <button className="button ghost" onClick={rescan}>
          <RefreshCw size={16} />
          Procurar dispositivos
        </button>
      </header>

      <div className="settings-grid">
        <section className="card settings-card">
          <h3>Dispositivos</h3>
          {error && (
            <div className="warn error">
              <AlertTriangle size={16} />
              <span>{error}</span>
            </div>
          )}
          <div className="field">
            <span className="label">Microfone</span>
            <DeviceSelect
              wide
              icon={Mic}
              label="Microfone"
              devices={devices.inputs}
              value={settings.devices.input}
              active={active.input}
              onChange={(input) => setDevices({ input })}
              autoLabel="Automático (padrão do Windows)"
            />
            {micIsCable && (
              <div className="warn">
                <AlertTriangle size={16} />
                <span>
                  "CABLE Output" é o lado do Discord. Usar como microfone faz o som voltar em loop.
                </span>
              </div>
            )}
          </div>
          <div className="field">
            <span className="label">Saída para o Discord (cabo virtual)</span>
            <DeviceSelect
              wide
              icon={Cable}
              label="Cabo virtual"
              devices={devices.outputs}
              value={settings.devices.cable}
              active={active.cable}
              onChange={(cable) => setDevices({ cable })}
              autoLabel="Automático (primeiro cabo virtual)"
              emptyLabel="Nenhum cabo encontrado"
            />
            {cableNotVirtual && (
              <div className="warn">
                <AlertTriangle size={16} />
                <span>Essa saída não parece um cabo virtual: o Discord não vai ouvir por ela.</span>
              </div>
            )}
          </div>
          <div className="field">
            <span className="label">Fone (para você se ouvir)</span>
            <DeviceSelect
              wide
              icon={Headphones}
              label="Fone"
              devices={devices.outputs.filter((d) => !d.isVirtualCable)}
              value={settings.devices.monitor}
              active={active.monitor}
              onChange={(monitor) => setDevices({ monitor })}
              autoLabel="Automático (padrão do Windows)"
            />
          </div>
        </section>

        <section className="card settings-card">
          <h3>Volumes</h3>
          <div className="field">
            <div className="field-row">
              <span className="label">Volume do microfone</span>
              <span className="value">{percent(settings.micGain)}</span>
            </div>
            <Slider accent label="Volume do microfone" min={0} max={2} value={settings.micGain} onChange={(micGain) => setLevels({ micGain })} />
          </div>
          <div className="field">
            <div className="field-row">
              <span className="label">Volume geral (o que o Discord ouve)</span>
              <span className="value">{percent(settings.masterVolume)}</span>
            </div>
            <Slider accent label="Volume geral" value={settings.masterVolume} onChange={(masterVolume) => setLevels({ masterVolume })} />
          </div>
          <div className="field-row">
            <div>
              <div style={{ fontWeight: 600 }}>Me ouvir no fone</div>
              <div className="hint">Atraso no fone: {formatLatency(status.monitorLatencyMs)}</div>
            </div>
            <Switch small label="Me ouvir no fone" checked={settings.monitorEnabled} onChange={(monitorEnabled) => setLevels({ monitorEnabled })} />
          </div>
          <div className="field">
            <div className="field-row">
              <span className="label">Volume no fone</span>
              <span className="value">{percent(settings.monitorVolume)}</span>
            </div>
            <Slider accent label="Volume no fone" value={settings.monitorVolume} onChange={(monitorVolume) => setLevels({ monitorVolume })} />
          </div>
        </section>

        <section className="card settings-card">
          <div className="field-row">
            <h3>Atalhos globais</h3>
            <Switch
              small
              label="Atalhos globais ligados"
              checked={settings.hotkeysEnabled}
              onChange={(enabled) => setHotkeys({ enabled })}
            />
          </div>
          <span className="hint">
            {settings.hotkeysEnabled
              ? "Funcionam mesmo com o jogo ou o Discord em primeiro plano. Desligue para digitar sem disparar sons."
              : "Desligados: os sons só tocam clicando no SoundPad."}
          </span>
          <div className="field">
            <span className="label">Parar tudo</span>
            <HotkeyCapture
              value={settings.stopAllHotkey}
              onChange={(stopAll) => setHotkeys({ stopAll })}
              error={snapshot.hotkeyErrors.stopAll}
            />
          </div>
          <div className="field">
            <span className="label">Sons com atalho</span>
            <HotkeyList sounds={sounds} />
          </div>
        </section>

        <MouseCard audio={audio} sounds={sounds} />

        <section className="card settings-card">
          <h3>Ligar no Discord</h3>
          {!hasCable && (
            <div className="warn">
              <AlertTriangle size={16} />
              <span>
                Instale o VB-Audio Virtual Cable (grátis, em <b className="selectable">vb-audio.com/Cable</b>), reinicie o
                PC e clique em "Procurar dispositivos".
              </span>
            </div>
          )}
          <DiscordSteps />
        </section>

        <section className="card settings-card">
          <h3>Aplicativo</h3>
          <div className="field-row">
            <div>
              <div style={{ fontWeight: 600 }}>Iniciar com o Windows</div>
              <div className="hint">Abre escondido ao lado do relógio, pronto para os atalhos.</div>
            </div>
            <Switch
              small
              label="Iniciar com o Windows"
              checked={audio.autostart ?? false}
              onChange={(on) => audio.setAutostart(on).then(setAutostartError)}
            />
          </div>
          {autostartError && <div className="warn error">{autostartError}</div>}
          <div className="field-row">
            <div>
              <div style={{ fontWeight: 600 }}>Fechar para a bandeja</div>
              <div className="hint">
                {settings.closeToTray
                  ? "O X esconde a janela; o SoundPad continua tocando e ouvindo atalhos."
                  : "O X fecha o SoundPad de vez."}
              </div>
            </div>
            <Switch
              small
              label="Fechar para a bandeja"
              checked={settings.closeToTray}
              onChange={(closeToTray) => audio.setAppPrefs({ closeToTray })}
            />
          </div>
          <button className="link" style={{ alignSelf: "flex-start" }} onClick={() => audio.setAppPrefs({ setupDone: false })}>
            Abrir o guia de primeira vez
          </button>
        </section>

        <section className="card settings-card">
          <h3>Diagnóstico</h3>
          <div className="field-row">
            <span className="hint">Áudio</span>
            <span className="value">{status.running ? "rodando" : "parado"}</span>
          </div>
          <div className="field-row">
            <span className="hint">Taxa do microfone</span>
            <span className="value">{status.sampleRate ? `${status.sampleRate} Hz` : "—"}</span>
          </div>
          <div className="field-row">
            <span className="hint">Atraso até o Discord (estimado)</span>
            <span className="value">{formatLatency(status.latencyMs)}</span>
          </div>
          <div className="field-row">
            <span className="hint">Falhas de buffer (faltou / sobrou)</span>
            <span className="value">
              {status.underruns} / {status.overruns}
            </span>
          </div>
          <span className="hint">
            O atraso estimado não inclui o driver do Windows nem o Discord. Se ouvir estalos, o número de falhas sobe.
          </span>
        </section>
      </div>
    </>
  );
}

function HotkeyList({ sounds }: { sounds: Sounds }) {
  const withKeys = sounds.sounds.filter((s) => s.hotkey);
  if (withKeys.length === 0) {
    return <span className="hint">Nenhum ainda. Clique direito num som e escolha um atalho.</span>;
  }
  return (
    <ul className="hotkey-list">
      {withKeys.map((s) => {
        const error = sounds.hotkeyErrors[s.id];
        return (
          <li key={s.id}>
            <span className={`kbd${error ? " broken" : ""}`}>{s.hotkey}</span>
            <span className="grow">{s.name}</span>
            {error && <span className="field-error">{error}</span>}
          </li>
        );
      })}
    </ul>
  );
}
