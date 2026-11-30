import { useCallback, useEffect, useRef, useState } from "react";
import { AlertTriangle, Check, Headphones, Loader2, Play, Plus, Search, Square } from "lucide-react";
import { SoundEditor } from "../components/SoundEditor";
import { getBackend } from "../lib/backend";
import type { WebSound } from "../lib/types";
import type { Sounds } from "../lib/useSounds";

type Load = { state: "idle" | "loading" | "done" } | { state: "error"; message: string };

/** "Explorar": search Myinstants, hear a sound in your headphones, add it and pick a hotkey. */
export function ExplorePage({ sounds }: { sounds: Sounds }) {
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<WebSound[]>([]);
  const [page, setPage] = useState(1);
  const [hasMore, setHasMore] = useState(false);
  const [load, setLoad] = useState<Load>({ state: "idle" });
  const [previewing, setPreviewing] = useState<{ url: string; loading: boolean } | null>(null);
  const [adding, setAdding] = useState<Record<string, "adding" | "added" | string>>({});
  const [editing, setEditing] = useState<string | null>(null);
  const previewTimer = useRef<number | undefined>(undefined);
  const searchId = useRef(0);

  const run = useCallback(async (q: string, p: number) => {
    const id = ++searchId.current;
    setLoad({ state: "loading" });
    try {
      const b = await getBackend();
      const res = await b.webSearch(q, p);
      if (id !== searchId.current) return;
      setResults((prev) => {
        const merged = p === 1 ? res.sounds : [...prev, ...res.sounds];
        return merged.filter((s, i) => merged.findIndex((x) => x.audioUrl === s.audioUrl) === i);
      });
      setHasMore(res.hasMore && res.sounds.length > 0);
      setPage(p);
      setLoad({ state: "done" });
    } catch (e) {
      if (id === searchId.current) setLoad({ state: "error", message: String(e) });
    }
  }, []);

  useEffect(() => {
    run("", 1);
  }, [run]);

  // Stop the preview when leaving the screen.
  useEffect(
    () => () => {
      window.clearTimeout(previewTimer.current);
      getBackend().then((b) => b.webStopPreview());
    },
    [],
  );

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    setQuery(input.trim());
    run(input.trim(), 1);
  };

  const togglePreview = async (s: WebSound) => {
    const b = await getBackend();
    window.clearTimeout(previewTimer.current);
    if (previewing?.url === s.audioUrl) {
      setPreviewing(null);
      await b.webStopPreview();
      return;
    }
    setPreviewing({ url: s.audioUrl, loading: true });
    try {
      const ms = await b.webPreview(s.audioUrl);
      setPreviewing((p) => (p?.url === s.audioUrl ? { url: s.audioUrl, loading: false } : p));
      previewTimer.current = window.setTimeout(
        () => setPreviewing((p) => (p?.url === s.audioUrl ? null : p)),
        ms + 150,
      );
    } catch (e) {
      setPreviewing(null);
      setAdding((a) => ({ ...a, [s.audioUrl]: String(e) }));
    }
  };

  const add = async (s: WebSound) => {
    setAdding((a) => ({ ...a, [s.audioUrl]: "adding" }));
    try {
      const id = await sounds.addFromWeb(s.audioUrl, s.title);
      setAdding((a) => ({ ...a, [s.audioUrl]: "added" }));
      setEditing(id);
    } catch (e) {
      setAdding((a) => ({ ...a, [s.audioUrl]: String(e) }));
    }
  };

  const editingSound = sounds.sounds.find((s) => s.id === editing);

  return (
    <>
      <header className="page-header">
        <div className="grow">
          <h1>Explorar</h1>
          <p>Sons do Myinstants. Ouça no seu fone, adicione e escolha o atalho.</p>
        </div>
      </header>

      <form className="explore-search" onSubmit={submit}>
        <label className="search big">
          <Search size={18} />
          <input
            placeholder="Buscar no Myinstants: bruh, faustão, vine boom…"
            value={input}
            onChange={(e) => setInput(e.target.value)}
            aria-label="Buscar no Myinstants"
          />
        </label>
        <button className="button accent" type="submit">
          Buscar
        </button>
      </form>

      <div className="section-head">
        <div>
          <h2>{query ? `Resultados para "${query}"` : "Em alta no Brasil"}</h2>
          <p>
            <Headphones size={13} style={{ verticalAlign: -2 }} /> A prévia toca só no seu fone. O Discord não ouve.
          </p>
        </div>
      </div>

      {load.state === "error" && (
        <div className="warn error">
          <AlertTriangle size={16} />
          <span className="grow">{load.message}</span>
          <button className="link" onClick={() => run(query, 1)}>
            Tentar de novo
          </button>
        </div>
      )}

      <div className="web-grid">
        {results.map((s) => {
          const state = adding[s.audioUrl];
          const isPreview = previewing?.url === s.audioUrl;
          const failed = state && state !== "adding" && state !== "added";
          return (
            <div key={s.audioUrl} className={isPreview ? "web-tile playing" : "web-tile"}>
              <button
                className="web-play"
                aria-label={isPreview ? `Parar ${s.title}` : `Ouvir ${s.title}`}
                onClick={() => togglePreview(s)}
              >
                {isPreview && previewing.loading ? (
                  <Loader2 size={18} className="spin" />
                ) : isPreview ? (
                  <Square size={16} fill="currentColor" />
                ) : (
                  <Play size={18} fill="currentColor" />
                )}
              </button>
              <span className="web-title" title={s.title}>
                {s.title}
                {failed && <span className="web-error">{state}</span>}
              </span>
              {state === "added" ? (
                <span className="web-added">
                  <Check size={14} strokeWidth={3} />
                  Adicionado
                </span>
              ) : (
                <button className="button outline small" disabled={state === "adding"} onClick={() => add(s)}>
                  {state === "adding" ? <Loader2 size={14} className="spin" /> : <Plus size={14} strokeWidth={2.6} />}
                  Adicionar
                </button>
              )}
            </div>
          );
        })}
      </div>

      {load.state === "loading" && <p className="hint center">Procurando no Myinstants…</p>}
      {load.state === "done" && results.length === 0 && (
        <p className="hint center">Nada encontrado. Tente outra palavra (os títulos costumam estar em inglês ou português).</p>
      )}
      {load.state === "done" && hasMore && (
        <button className="button ghost center" onClick={() => run(query, page + 1)}>
          Carregar mais
        </button>
      )}
      <p className="hint center small">
        Os sons são enviados por usuários do Myinstants. O SoundPad só busca e baixa o arquivo que você escolher.
      </p>

      {editingSound && <SoundEditor sound={editingSound} sounds={sounds} onClose={() => setEditing(null)} />}
    </>
  );
}
