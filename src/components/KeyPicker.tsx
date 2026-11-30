import { useState } from "react";
import type { Key } from "../lib/types";
import { MODES, NOTES, keyLabel } from "../lib/voice";

const LISTEN_MS = 8000;

interface Props {
  value: Key;
  onChange(key: Key): void;
  detect(ms: number): Promise<Key | null>;
}

/** "Tom": twelve notes, Maior/Menor/Cromática and "Detectar pela música". */
export function KeyPicker({ value, onChange, detect }: Props) {
  const [listening, setListening] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const chromatic = value.mode === "chromatic";

  const runDetect = async () => {
    setListening(true);
    setMessage(null);
    try {
      const key = await detect(LISTEN_MS);
      if (key) {
        onChange(key);
        setMessage(`Tom detectado: ${keyLabel(key)}.`);
      } else {
        setMessage("Não deu para reconhecer. Cante junto ou deixe a música tocar perto do microfone e tente de novo.");
      }
    } finally {
      setListening(false);
    }
  };

  return (
    <section className="card key-card" aria-label="Tom">
      <div className="row">
        <span className="label">Tom</span>
        <button className="link" disabled={listening} onClick={runDetect}>
          {listening ? "Ouvindo… cante ou toque a música" : "Detectar pela música"}
        </button>
      </div>
      <div className={chromatic ? "key-grid off" : "key-grid"} role="radiogroup" aria-label="Nota do tom">
        {NOTES.map((n, root) => (
          <button
            key={n}
            role="radio"
            aria-checked={!chromatic && value.root === root}
            disabled={chromatic}
            onClick={() => onChange({ ...value, root })}
          >
            {n}
          </button>
        ))}
      </div>
      <div className="segmented" role="radiogroup" aria-label="Escala">
        {MODES.map((m) => (
          <button
            key={m.mode}
            role="radio"
            aria-checked={value.mode === m.mode}
            onClick={() => onChange({ ...value, mode: m.mode })}
          >
            {m.label}
          </button>
        ))}
      </div>
      {listening && <div className="listen-bar" style={{ animationDuration: `${LISTEN_MS}ms` }} />}
      {message && <p className="hint">{message}</p>}
      {chromatic && !message && <p className="hint">Cromática corrige para qualquer semitom. Bom quando você não sabe o tom.</p>}
    </section>
  );
}
