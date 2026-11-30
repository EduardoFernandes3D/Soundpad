import { useEffect, useState } from "react";
import { Headphones, Mic, X } from "lucide-react";
import { SoundIcon } from "./SoundIcon";
import { Slider } from "./Slider";
import { WaveformTrim } from "./WaveformTrim";
import { HotkeyCapture } from "./HotkeyCapture";
import { sameHotkey } from "../lib/hotkey";
import { formatTimePrecise } from "../lib/useSounds";
import type { Sounds } from "../lib/useSounds";
import type { RepeatMode, SoundView } from "../lib/types";

interface Props {
  sound: SoundView;
  sounds: Sounds;
  onClose(): void;
}

const REPEAT: { id: RepeatMode; label: string }[] = [
  { id: "restart", label: "Recomeçar" },
  { id: "stop", label: "Parar" },
  { id: "overlap", label: "Sobrepor" },
];

/** "Editar som": trim, volume, test buttons and what a second press does. */
export function SoundEditor({ sound, sounds, onClose }: Props) {
  const [draft, setDraft] = useState(sound);
  const [waveform, setWaveform] = useState<number[]>([]);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [saving, setSaving] = useState(false);
  const playing = sounds.playing.get(sound.id);
  const endMs = draft.endMs ?? sound.durationMs;

  useEffect(() => {
    sounds.waveform(sound.id).then(setWaveform).catch(() => setWaveform([]));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sound.id]);

  // Esc closes the editor (and stops the test), Enter saves.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // While the shortcut box listens, Esc belongs to it.
      if (e.key === "Escape" && !document.querySelector(".hotkey-box.listening")) {
        e.stopPropagation();
        close();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  });

  const close = () => {
    if (playing) sounds.stop(sound.id);
    onClose();
  };

  const test = (route: "mic" | "headphonesOnly") =>
    sounds.preview(sound.id, { volume: draft.volume, startMs: draft.startMs, endMs: draft.endMs, route });

  const save = async () => {
    setSaving(true);
    try {
      await sounds.update(draft);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  const suggested = Math.round(sound.suggestedVolume * 100);
  const takenBy = draft.hotkey
    ? sounds.sounds.find((s) => s.id !== sound.id && sameHotkey(s.hotkey, draft.hotkey))
    : undefined;
  const savedError = draft.hotkey === sound.hotkey ? sounds.hotkeyErrors[sound.id] : null;
  const peak = sound.peakDb.toFixed(1).replace(".", ",").replace("-", "−");

  return (
    <div className="modal-backdrop" onPointerDown={(e) => e.target === e.currentTarget && close()}>
      <div className="modal editor" role="dialog" aria-modal="true" aria-label={`Editar ${sound.name}`}>
        <header className="editor-head">
          <SoundIcon icon={draft.icon} color={draft.color} size={44} />
          <div className="grow">
            <input
              className="name-input"
              value={draft.name}
              aria-label="Nome do som"
              onChange={(e) => setDraft({ ...draft, name: e.target.value })}
            />
            <div className="mono hint">
              {sound.originalFile} · {formatTimePrecise(sound.durationMs)} · {(sound.sampleRate / 1000).toFixed(1)} kHz
            </div>
          </div>
          <button className="icon-button" aria-label="Fechar" onClick={close}>
            <X size={20} />
          </button>
        </header>

        <section className="field">
          <div className="field-row">
            <span className="label">Corte</span>
            <span className="mono time-range">
              {formatTimePrecise(draft.startMs)} → {formatTimePrecise(endMs)}
            </span>
          </div>
          <WaveformTrim
            waveform={waveform}
            durationMs={sound.durationMs}
            startMs={draft.startMs}
            endMs={endMs}
            playheadMs={playing ? draft.startMs + playing.elapsedMs : null}
            onChange={(startMs, end) =>
              setDraft({ ...draft, startMs, endMs: end >= sound.durationMs ? null : end })
            }
          />
        </section>

        <section className="field">
          <div className="field-row">
            <span className="label">Volume deste som</span>
            <span className="big-value">{Math.round(draft.volume * 100)}%</span>
          </div>
          <Slider
            accent
            label="Volume deste som"
            value={draft.volume}
            onChange={(volume) => {
              setDraft({ ...draft, volume });
              if (playing) sounds.setPlayingVolume(sound.id, volume);
            }}
          />
          <span className="hint">
            Pico do arquivo: {peak} dB. Volume sugerido para ficar no nível da sua voz: {suggested}%.{" "}
            {Math.round(draft.volume * 100) !== suggested && (
              <a href="#" onClick={(e) => (e.preventDefault(), setDraft({ ...draft, volume: sound.suggestedVolume }))}>
                Usar {suggested}%
              </a>
            )}
          </span>
        </section>

        <div className="test-buttons">
          <button className="button accent" onClick={() => test("headphonesOnly")}>
            <Headphones size={18} />
            Testar só no meu fone
          </button>
          <button className="button outline" onClick={() => test("mic")}>
            <Mic size={18} />
            Tocar no microfone
          </button>
        </div>

        <section className="field">
          <span className="label">Atalho</span>
          <HotkeyCapture
            value={draft.hotkey}
            onChange={(hotkey) => setDraft((d) => ({ ...d, hotkey }))}
            error={savedError}
            placeholder="Clique e aperte o atalho (ou o botão do mouse configurado no Logi Options+)"
          />
          <span className="hint">
            {takenBy
              ? `${draft.hotkey} está no som "${takenBy.name}". Ao salvar, ele passa para este.`
              : "Dica: use F13 a F24 ou Ctrl+Alt+Shift + uma tecla. Funcionam com o jogo aberto, e o Logi Options+ consegue mandar esses atalhos pelo mouse."}
          </span>
        </section>

        <section className="field">
          <span className="label">Se apertar de novo enquanto toca</span>
          <div className="segmented" role="radiogroup" aria-label="Se apertar de novo enquanto toca">
            {REPEAT.map((r) => (
              <button
                key={r.id}
                role="radio"
                aria-checked={draft.onRepeat === r.id}
                onClick={() => setDraft({ ...draft, onRepeat: r.id })}
              >
                {r.label}
              </button>
            ))}
          </div>
        </section>

        <footer className="editor-foot">
          {confirmRemove ? (
            <span className="danger-confirm">
              Remover "{sound.name}"?{" "}
              <button
                className="link danger"
                onClick={async () => {
                  await sounds.remove(sound.id);
                  onClose();
                }}
              >
                Sim, remover
              </button>{" "}
              <button className="link" onClick={() => setConfirmRemove(false)}>
                Não
              </button>
            </span>
          ) : (
            <button className="link danger" onClick={() => setConfirmRemove(true)}>
              Remover som
            </button>
          )}
          <span className="grow" />
          <button className="button ghost borderless" onClick={close}>
            Cancelar
          </button>
          <button className="button" onClick={save} disabled={saving}>
            Salvar
          </button>
        </footer>
      </div>
    </div>
  );
}
