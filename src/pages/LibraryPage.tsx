import { useMemo, useState } from "react";
import { AlertTriangle, FileAudio, Pencil, Play, Plus, Search, Square, Star, Trash2 } from "lucide-react";
import { SoundEditor } from "../components/SoundEditor";
import { SoundIcon } from "../components/SoundIcon";
import { formatTime, type Sounds } from "../lib/useSounds";
import type { SoundView } from "../lib/types";

type Filter = "all" | "favorites" | "noHotkey" | "problems";
type Sort = "grid" | "name" | "duration";

const FILTERS: { id: Filter; label: string; test(s: SoundView, errors: Record<string, string>): boolean }[] = [
  { id: "all", label: "Todos", test: () => true },
  { id: "favorites", label: "Favoritos", test: (s) => s.favorite },
  { id: "noHotkey", label: "Sem atalho", test: (s) => !s.hotkey },
  { id: "problems", label: "Com problema", test: (s, errors) => Boolean(s.error || errors[s.id]) },
];

export function LibraryPage({ sounds }: { sounds: Sounds }) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("grid");
  const [editing, setEditing] = useState<string | null>(null);
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);

  const counts = useMemo(
    () => Object.fromEntries(FILTERS.map((f) => [f.id, sounds.sounds.filter((s) => f.test(s, sounds.hotkeyErrors)).length])),
    [sounds.sounds, sounds.hotkeyErrors],
  );

  const rows = useMemo(() => {
    const q = normalize(query.trim());
    const test = FILTERS.find((f) => f.id === filter)!.test;
    const list = sounds.sounds.filter(
      (s) => test(s, sounds.hotkeyErrors) && (!q || normalize(`${s.name} ${s.originalFile}`).includes(q)),
    );
    if (sort === "name") list.sort((a, b) => a.name.localeCompare(b.name, "pt-BR"));
    if (sort === "duration") list.sort((a, b) => clipMs(a) - clipMs(b));
    return list;
  }, [sounds.sounds, sounds.hotkeyErrors, query, filter, sort]);

  const editingSound = sounds.sounds.find((s) => s.id === editing);

  return (
    <>
      <header className="page-header">
        <div className="grow">
          <h1>Biblioteca</h1>
          <p>Todos os seus sons numa lista: favoritos, atalhos e volumes num lugar só.</p>
        </div>
        <label className="search">
          <Search size={16} />
          <input placeholder="Buscar som ou arquivo…" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Buscar" />
        </label>
        <button className="button" onClick={sounds.add}>
          <Plus size={16} strokeWidth={2.6} />
          Adicionar
        </button>
      </header>

      <div className="library-bar">
        <div className="chips" role="radiogroup" aria-label="Filtro">
          {FILTERS.filter((f) => f.id !== "problems" || counts.problems > 0).map((f) => (
            <button key={f.id} role="radio" aria-checked={filter === f.id} className="filter-chip" onClick={() => setFilter(f.id)}>
              {f.id === "favorites" && <Star size={14} />}
              {f.id === "problems" && <AlertTriangle size={14} />}
              {f.label}
              <span className="count">{counts[f.id]}</span>
            </button>
          ))}
        </div>
        <label className="sort">
          <span className="hint">Ordenar</span>
          <select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label="Ordenar">
            <option value="grid">Como no Soundpad</option>
            <option value="name">Nome</option>
            <option value="duration">Duração</option>
          </select>
        </label>
      </div>

      {sounds.loaded && sounds.sounds.length === 0 ? (
        <button className="empty-sounds" onClick={sounds.add}>
          <FileAudio size={28} color="var(--text-4)" />
          <strong>Nenhum som ainda</strong>
          <span>Arraste arquivos .mp3, .wav, .ogg ou .flac para esta janela, ou clique para escolher.</span>
        </button>
      ) : (
        <section className="card library-card" aria-label="Sons">
          <div className="library-row head" aria-hidden>
            <span />
            <span />
            <span>Som</span>
            <span>Duração</span>
            <span>Volume</span>
            <span>Atalho</span>
            <span />
          </div>
          {rows.map((s) => {
            const playing = sounds.playing.has(s.id);
            const hotkeyError = sounds.hotkeyErrors[s.id];
            return (
              <div key={s.id} className={playing ? "library-row playing" : "library-row"} onDoubleClick={() => setEditing(s.id)}>
                <button
                  className={s.favorite ? "icon-button star on" : "icon-button star"}
                  aria-label={s.favorite ? `Tirar ${s.name} dos favoritos` : `Favoritar ${s.name}`}
                  aria-pressed={s.favorite}
                  onClick={() => sounds.update({ ...s, favorite: !s.favorite })}
                >
                  <Star size={16} fill={s.favorite ? "currentColor" : "none"} />
                </button>
                <button
                  className="icon-button play"
                  aria-label={playing ? `Parar ${s.name}` : `Tocar ${s.name}`}
                  disabled={Boolean(s.error)}
                  onClick={() => (playing ? sounds.stop(s.id) : sounds.trigger(s.id))}
                >
                  {playing ? <Square size={14} fill="currentColor" /> : <Play size={14} fill="currentColor" />}
                </button>
                <span className="name-cell">
                  <SoundIcon icon={s.icon} color={s.color} size={32} />
                  <span className="grow">
                    <strong>{s.name}</strong>
                    <span className={s.error ? "sub error" : "sub"}>{s.error ?? s.originalFile}</span>
                  </span>
                </span>
                <span className="mono">{s.error ? "—" : formatTime(clipMs(s))}</span>
                <span className="mono">{Math.round(s.volume * 100)}%</span>
                <span>
                  {s.hotkey ? (
                    <span className={hotkeyError ? "kbd broken" : "kbd"} title={hotkeyError}>
                      {s.hotkey}
                    </span>
                  ) : (
                    <span className="hint">—</span>
                  )}
                </span>
                <span className="actions">
                  {confirmRemove === s.id ? (
                    <>
                      <span className="danger-confirm">Remover?</span>
                      <button className="link danger" onClick={() => sounds.remove(s.id).then(() => setConfirmRemove(null))}>
                        Sim
                      </button>
                      <button className="link" onClick={() => setConfirmRemove(null)}>
                        Não
                      </button>
                    </>
                  ) : (
                    <>
                      <button className="icon-button" aria-label={`Editar ${s.name}`} onClick={() => setEditing(s.id)}>
                        <Pencil size={16} />
                      </button>
                      <button className="icon-button" aria-label={`Remover ${s.name}`} onClick={() => setConfirmRemove(s.id)}>
                        <Trash2 size={16} />
                      </button>
                    </>
                  )}
                </span>
              </div>
            );
          })}
          {rows.length === 0 && <p className="hint library-empty">Nenhum som com esse filtro.</p>}
        </section>
      )}

      {editingSound && <SoundEditor sound={editingSound} sounds={sounds} onClose={() => setEditing(null)} />}
    </>
  );
}

/** Length after trimming. */
function clipMs(s: SoundView) {
  return (s.endMs ?? s.durationMs) - s.startMs;
}

function normalize(s: string) {
  return s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
}
