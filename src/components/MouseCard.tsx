import { useEffect, useRef, useState } from "react";
import { Check, Copy, MousePointerClick } from "lucide-react";
import { getBackend } from "../lib/backend";
import { sameHotkey } from "../lib/hotkey";
import type { Audio } from "../lib/useAudio";
import type { Sounds } from "../lib/useSounds";

/** Shortcuts the Logi Options+ buttons send. Typed in Options+ by pressing them. */
export const MOUSE_SLOTS = [
  { id: "back", button: "Voltar", where: "botão lateral de trás", accelerator: "Ctrl+Alt+Shift+1" },
  { id: "forward", button: "Avançar", where: "botão lateral da frente", accelerator: "Ctrl+Alt+Shift+2" },
] as const;
export const MOUSE_STOP_ALL = "Ctrl+Alt+Shift+0";

/** "Botões do mouse": which sounds the MX Vertical side buttons play, and Options+ setup. */
export function MouseCard({ audio, sounds }: { audio: Audio; sounds: Sounds }) {
  const settings = audio.snapshot?.settings;
  const [lastFired, setLastFired] = useState<{ id: string; at: number } | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const clear = useRef<number | undefined>(undefined);

  useEffect(() => {
    let off: (() => void) | undefined;
    getBackend()
      .then((b) => b.onHotkeyFired((id) => setLastFired({ id, at: Date.now() })))
      .then((u) => (off = u));
    return () => off?.();
  }, []);

  useEffect(() => {
    if (!lastFired) return;
    window.clearTimeout(clear.current);
    clear.current = window.setTimeout(() => setLastFired(null), 2500);
  }, [lastFired]);

  if (!settings) return null;
  const owner = (accelerator: string) => sounds.sounds.find((s) => sameHotkey(s.hotkey, accelerator));
  const stopAllOk = sameHotkey(settings.stopAllHotkey, MOUSE_STOP_ALL);
  const empty = MOUSE_SLOTS.every((slot) => !owner(slot.accelerator));

  const assign = (accelerator: string, soundId: string) => {
    const current = owner(accelerator);
    if (current?.id === soundId) return;
    if (!soundId) {
      if (current) sounds.update({ ...current, hotkey: null });
      return;
    }
    const target = sounds.sounds.find((s) => s.id === soundId);
    // The backend takes the shortcut away from the previous sound.
    if (target) sounds.update({ ...target, hotkey: accelerator });
  };

  const useTopTwo = async () => {
    for (const [i, slot] of MOUSE_SLOTS.entries()) {
      const s = sounds.sounds[i];
      if (s) await sounds.update({ ...s, hotkey: slot.accelerator });
    }
  };

  const copy = (text: string) => {
    navigator.clipboard?.writeText(text).then(() => {
      setCopied(text);
      window.setTimeout(() => setCopied((c) => (c === text ? null : c)), 1500);
    });
  };

  const firedFor = (id: string) => lastFired?.id === id;

  return (
    <section className="card settings-card mouse-card">
      <div className="field-row">
        <h3>Botões do mouse</h3>
        <MousePointerClick size={18} color="var(--text-3)" />
      </div>
      <span className="hint">
        Pelo Logi Options+, os botões do MX Vertical mandam um atalho e o SoundPad toca o som, mesmo com o jogo aberto.
      </span>

      {MOUSE_SLOTS.map((slot) => {
        const s = owner(slot.accelerator);
        return (
          <div key={slot.id} className={s && firedFor(s.id) ? "mouse-slot fired" : "mouse-slot"}>
            <div className="mouse-button">
              <strong>{slot.button}</strong>
              <span className="hint">{slot.where}</span>
            </div>
            <select
              aria-label={`Som do botão ${slot.button}`}
              value={s?.id ?? ""}
              onChange={(e) => assign(slot.accelerator, e.target.value)}
            >
              <option value="">Nenhum som</option>
              {sounds.sounds.map((x) => (
                <option key={x.id} value={x.id}>
                  {x.name}
                </option>
              ))}
            </select>
            <AcceleratorChip accelerator={slot.accelerator} copied={copied} onCopy={copy} />
          </div>
        );
      })}

      <div className={firedFor("stopAll") ? "mouse-slot fired" : "mouse-slot"}>
        <div className="mouse-button">
          <strong>Botão de cima</strong>
          <span className="hint">velocidade do cursor</span>
        </div>
        <span className="mouse-action">Parar tudo</span>
        {stopAllOk ? (
          <AcceleratorChip accelerator={MOUSE_STOP_ALL} copied={copied} onCopy={copy} />
        ) : (
          <button className="link" onClick={() => audio.setHotkeys({ stopAll: MOUSE_STOP_ALL })}>
            Usar {MOUSE_STOP_ALL}
          </button>
        )}
      </div>

      {empty && sounds.sounds.length >= 2 && (
        <button className="button outline" style={{ alignSelf: "flex-start" }} onClick={useTopTwo}>
          Usar os dois primeiros sons do Soundpad
        </button>
      )}

      <div className={lastFired ? "mouse-test on" : "mouse-test"} aria-live="polite">
        {lastFired ? (
          <>
            <Check size={14} strokeWidth={3} />
            Recebido: {lastFired.id === "stopAll" ? "Parar tudo" : sounds.sounds.find((s) => s.id === lastFired.id)?.name}
          </>
        ) : (
          "Aperte um botão do mouse para testar: ele acende aqui."
        )}
      </div>

      <details className="mouse-steps">
        <summary>Como configurar no Logi Options+</summary>
        <ol className="steps">
          <li>
            Abra o <b>Logi Options+</b> e clique no <b>MX Vertical</b>.
          </li>
          <li>
            Deixe o perfil em <b>Todos os aplicativos</b>, para funcionar com qualquer jogo aberto.
          </li>
          <li>
            Clique no botão <b>Voltar</b> e escolha a ação de <b>atalho de teclado</b> (Keystroke assignment).
          </li>
          <li>
            Clique no campo do atalho e aperte <b>Ctrl+Alt+Shift+1</b> no teclado. Faça o mesmo no <b>Avançar</b> com{" "}
            <b>Ctrl+Alt+Shift+2</b> e no botão de cima com <b>Ctrl+Alt+Shift+0</b>.
          </li>
          <li>Volte aqui e aperte cada botão: a linha acende quando o SoundPad recebe.</li>
        </ol>
        <span className="hint">
          Os botões laterais deixam de voltar páginas no navegador. Se sentir falta, use Gestos no botão de cima para o
          Parar tudo e deixe um dos laterais livre.
        </span>
      </details>
    </section>
  );
}

function AcceleratorChip({
  accelerator,
  copied,
  onCopy,
}: {
  accelerator: string;
  copied: string | null;
  onCopy(text: string): void;
}) {
  return (
    <button className="kbd accel-chip" title="Copiar" onClick={() => onCopy(accelerator)}>
      {accelerator}
      {copied === accelerator ? <Check size={12} /> : <Copy size={12} />}
    </button>
  );
}
