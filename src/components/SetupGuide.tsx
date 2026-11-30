import { useEffect, useState } from "react";
import { getBackend } from "../lib/backend";
import { Cable, Check, Download, Loader2, Mic, MonitorDown, RefreshCw } from "lucide-react";
import { BarMeter } from "./Meters";
import { DeviceSelect } from "./DeviceSelect";
import { DiscordSteps } from "./DiscordSteps";
import type { Audio } from "../lib/useAudio";

const STEPS = ["Cabo virtual", "Microfone", "Discord"] as const;

/** First run: install VB-Cable, check the mic, point Discord at the cable. */
export function SetupGuide({ audio, onDone }: { audio: Audio; onDone(): void }) {
  const [step, setStep] = useState(0);
  const [heard, setHeard] = useState(false);
  const [install, setInstall] = useState<"idle" | "working" | "started" | { error: string }>("idle");

  const installCable = async () => {
    setInstall("working");
    try {
      await (await getBackend()).installVbCable();
      setInstall("started");
    } catch (e) {
      setInstall({ error: String(e) });
    }
  };
  const { snapshot, levels, status } = audio;

  // "Fale algo": done once the mic clearly moved.
  useEffect(() => {
    if (step === 1 && levels.mic > 0.45) setHeard(true);
  }, [step, levels.mic]);

  if (!snapshot) return null;
  const hasCable = snapshot.devices.outputs.some((d) => d.isVirtualCable);
  const last = step === STEPS.length - 1;

  return (
    <div className="modal-backdrop">
      <div className="modal setup" role="dialog" aria-modal="true" aria-label="Configuração inicial">
        <header>
          <span className="label">Primeira vez no SoundPad</span>
          <h2>Vamos ligar o SoundPad no Discord</h2>
          <ol className="setup-steps">
            {STEPS.map((name, i) => (
              <li key={name} className={i === step ? "now" : i < step ? "done" : ""}>
                <span className="n">{i < step ? <Check size={12} strokeWidth={3} /> : i + 1}</span>
                {name}
              </li>
            ))}
          </ol>
        </header>

        {step === 0 && (
          <section className="setup-body">
            <div className={hasCable ? "setup-status ok" : "setup-status"}>
              {hasCable ? <Check size={18} /> : <Cable size={18} />}
              <span className="grow">
                {hasCable
                  ? "VB-Audio Virtual Cable encontrado. O Discord vai ouvir o SoundPad por ele."
                  : "Cabo virtual não encontrado."}
              </span>
            </div>
            {!hasCable && install !== "started" && (
              <div className="install-cable">
                <button className="button accent" disabled={install === "working"} onClick={installCable}>
                  {install === "working" ? <Loader2 size={16} className="spin" /> : <Download size={16} />}
                  {install === "working" ? "Baixando o VB-Cable…" : "Instalar VB-Cable"}
                </button>
                <span className="hint">Baixa o instalador oficial da VB-Audio e abre ele para você.</span>
              </div>
            )}
            {!hasCable && install === "started" && (
              <ol className="steps">
                <li>
                  No aviso do Windows, clique em <b>Sim</b>.
                </li>
                <li>
                  Na janela do VB-Cable, clique em <b>Install Driver</b> e espere a mensagem de sucesso.
                </li>
                <li>
                  <b>Reinicie o PC</b> e abra o SoundPad de novo.
                </li>
              </ol>
            )}
            {!hasCable && typeof install === "object" && (
              <>
                <div className="warn error">{install.error}</div>
                <ol className="steps">
                  <li>
                    Baixe o <b>VB-Audio Virtual Cable</b> em <b className="selectable">vb-audio.com/Cable</b>.
                  </li>
                  <li>
                    Descompacte e rode <b>VBCABLE_Setup_x64.exe</b> como administrador. Clique em <b>Install Driver</b>.
                  </li>
                  <li>Reinicie o PC e abra o SoundPad de novo (ou clique em "Procurar de novo").</li>
                </ol>
              </>
            )}
            <p className="hint">
              O cabo virtual é um "fio" dentro do PC: o SoundPad toca nele, e o Discord escuta dele como se fosse um
              microfone.
            </p>
            <p className="hint small">
              O VB-CABLE é um programa da VB-Audio (<span className="selectable">www.vb-cable.com</span>). É
              donationware: grátis para usar, e doações para eles são bem-vindas.
            </p>
            {!hasCable && (
              <button className="button ghost" onClick={audio.rescan}>
                <RefreshCw size={16} />
                Procurar de novo
              </button>
            )}
          </section>
        )}

        {step === 1 && (
          <section className="setup-body">
            <div className="field">
              <span className="label">Seu microfone</span>
              <DeviceSelect
                wide
                icon={Mic}
                label="Microfone"
                devices={snapshot.devices.inputs.filter((d) => !d.isCableReturn)}
                value={snapshot.settings.devices.input}
                active={snapshot.active.input}
                onChange={(input) => audio.setDevices({ input })}
                autoLabel="Automático (padrão do Windows)"
              />
            </div>
            <div className="field">
              <span className="label">Fale alguma coisa</span>
              <BarMeter position={levels.mic} label="Nível do microfone" />
              <span className={heard ? "hint ok" : "hint"}>
                {heard ? "Ouvi você. Tudo certo com o microfone." : "A barra deve mexer quando você fala."}
              </span>
            </div>
            {(status.error ?? snapshot.error) && <div className="warn error">{status.error ?? snapshot.error}</div>}
          </section>
        )}

        {step === 2 && (
          <section className="setup-body">
            <DiscordSteps />
            <div className="setup-status ok">
              <MonitorDown size={18} />
              <span className="grow">
                Fechar a janela deixa o SoundPad rodando ao lado do relógio, com atalhos e efeitos funcionando. Para sair
                de vez, clique direito no ícone e escolha "Sair do SoundPad".
              </span>
            </div>
          </section>
        )}

        <footer className="editor-foot">
          <button className="link" onClick={onDone}>
            Pular
          </button>
          <span className="grow" />
          {step > 0 && (
            <button className="button outline" onClick={() => setStep(step - 1)}>
              Voltar
            </button>
          )}
          <button className="button accent" onClick={() => (last ? onDone() : setStep(step + 1))}>
            {last ? "Concluir" : step === 0 && !hasCable ? "Fazer depois" : "Próximo"}
          </button>
        </footer>
      </div>
    </div>
  );
}
