import { SoundIcon } from "./SoundIcon";
import { formatTime } from "../lib/useSounds";
import { percent } from "../lib/meter";
import type { PlayingSound, SoundView } from "../lib/types";

interface Props {
  sound: SoundView;
  playing?: PlayingSound;
  onPlay(): void;
  onEdit(): void;
}

export function SoundTile({ sound, playing, onPlay, onEdit }: Props) {
  const progress = playing ? Math.min(1, playing.elapsedMs / Math.max(1, playing.durationMs)) : 0;
  const trimmed = (sound.endMs ?? sound.durationMs) - sound.startMs;
  return (
    <button
      className={`tile${playing ? " playing" : ""}${sound.error ? " broken" : ""}`}
      onClick={onPlay}
      onContextMenu={(e) => {
        e.preventDefault();
        onEdit();
      }}
      title={sound.error ? `Não foi possível abrir: ${sound.error}` : "Clique para tocar · clique direito para editar"}
    >
      <span className="tile-top">
        <SoundIcon icon={sound.icon} color={sound.color} />
        <span className={`kbd${playing ? " active" : ""}`}>{sound.hotkey ?? "–"}</span>
      </span>
      <span className="tile-text">
        <span className="tile-name">{sound.name}</span>
        <span className={`tile-sub mono${playing ? " live" : ""}`}>
          {sound.error
            ? "arquivo com problema"
            : playing
              ? `${playing.route === "headphonesOnly" ? "no fone" : "tocando"} ${formatTime(playing.elapsedMs)}`
              : `vol ${percent(sound.volume)} · ${formatTime(trimmed)}`}
        </span>
      </span>
      {playing && <span className="tile-progress" style={{ width: `${progress * 100}%` }} />}
    </button>
  );
}
