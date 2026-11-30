import { useEffect, useRef, useState } from "react";
import { getBackend } from "../lib/backend";
import { fromKeyEvent, problem } from "../lib/hotkey";

interface Props {
  value: string | null;
  onChange(value: string | null): void;
  /** Shown under the box (e.g. "outro programa já usa esse atalho"). */
  error?: string | null;
  placeholder?: string;
}

/** "Clique e aperte uma tecla": records a shortcut, with global shortcuts paused meanwhile. */
export function HotkeyCapture({ value, onChange, error, placeholder = "Clique e aperte uma tecla" }: Props) {
  const [listening, setListening] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  // The parent re-renders ~30 times a second (meters); keep the listener stable.
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;

  useEffect(() => {
    if (!listening) return;
    getBackend().then((b) => b.pauseHotkeys(true));
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        setListening(false);
        return;
      }
      const { accelerator, waiting } = fromKeyEvent(e);
      if (waiting || !accelerator) return;
      const why = problem(accelerator);
      if (why) {
        setMessage(`${accelerator}: ${why}`);
        return;
      }
      setMessage(null);
      onChangeRef.current(accelerator);
      setListening(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      getBackend().then((b) => b.pauseHotkeys(false));
    };
  }, [listening]);

  return (
    <div className="field">
      <div
        ref={box}
        className={`hotkey-box${listening ? " listening" : ""}`}
        role="button"
        tabIndex={0}
        aria-label="Atalho"
        onClick={() => {
          setMessage(null);
          setListening(true);
        }}
        onBlur={() => setListening(false)}
        onKeyDown={(e) => {
          if (!listening && (e.key === "Enter" || e.key === " ")) {
            e.preventDefault();
            setListening(true);
          }
        }}
      >
        {value && !listening && <span className="kbd active">{value}</span>}
        <span className="grow">
          {listening ? "Aperte o atalho agora… (Esc cancela)" : value ? "Clique para trocar" : placeholder}
        </span>
        {value && !listening && (
          <button
            className="link"
            onClick={(e) => {
              e.stopPropagation();
              onChange(null);
            }}
          >
            Limpar
          </button>
        )}
      </div>
      {(message || error) && <span className="field-error">{message ?? error}</span>}
    </div>
  );
}
