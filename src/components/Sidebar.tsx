import { Compass, FolderClosed, Mic, Play, Settings as Cog, type LucideIcon } from "lucide-react";
import { Logo } from "./Logo";
import type { EngineStatus, Snapshot } from "../lib/types";

export type Page = "soundpad" | "voz" | "biblioteca" | "explorar" | "config";

const NAV: { id: Page; label: string; icon: LucideIcon }[] = [
  { id: "soundpad", label: "Soundpad", icon: Play },
  { id: "voz", label: "Voz", icon: Mic },
  { id: "biblioteca", label: "Biblioteca", icon: FolderClosed },
  { id: "explorar", label: "Explorar", icon: Compass },
  { id: "config", label: "Configurações", icon: Cog },
];

interface Props {
  page: Page;
  onNavigate(page: Page): void;
  snapshot: Snapshot | null;
  status: EngineStatus;
  onStopAll(): void;
}

export function Sidebar({ page, onNavigate, snapshot, status, onStopAll }: Props) {
  return (
    <aside className="sidebar">
      <div className="brand">
        <Logo />
        SoundPad
      </div>
      <nav className="nav">
        {NAV.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            className="nav-item"
            aria-current={page === id ? "page" : undefined}
            onClick={() => onNavigate(id)}
          >
            <Icon size={20} strokeWidth={page === id ? 2.4 : 1.8} fill={id === "soundpad" && page === id ? "currentColor" : "none"} />
            {label}
          </button>
        ))}
      </nav>
      <div className="sidebar-bottom">
        <OutputStatus snapshot={snapshot} status={status} onFix={() => onNavigate("config")} />
        <button className="stop-all" onClick={onStopAll} title="Para todos os sons (Esc)">
          <span style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <span className="square" />
            Parar tudo
          </span>
          <span className="kbd">Esc</span>
        </button>
      </div>
    </aside>
  );
}

function OutputStatus({ snapshot, status, onFix }: { snapshot: Snapshot | null; status: EngineStatus; onFix(): void }) {
  const error = status.error ?? snapshot?.error;
  const hasCable = !!snapshot?.devices.outputs.some((d) => d.isVirtualCable);

  if (!snapshot) {
    return (
      <div className="status-card">
        <div className="title">
          <span className="dot" style={{ background: "var(--text-4)" }} />
          Iniciando o áudio…
        </div>
      </div>
    );
  }
  if (error) {
    return (
      <div className="status-card">
        <div className="title">
          <span className="dot" style={{ background: "var(--red)" }} />
          Problema no áudio
        </div>
        <div className="body">
          {error}.{" "}
          <a href="#" onClick={(e) => (e.preventDefault(), onFix())}>
            Ver dispositivos
          </a>
        </div>
      </div>
    );
  }
  if (!hasCable) {
    return (
      <div className="status-card">
        <div className="title">
          <span className="dot" style={{ background: "var(--yellow)" }} />
          Cabo virtual não encontrado
        </div>
        <div className="body">
          Sem ele o Discord não ouve o SoundPad.{" "}
          <a href="#" onClick={(e) => (e.preventDefault(), onFix())}>
            Como instalar
          </a>
        </div>
      </div>
    );
  }
  const active = status.running && status.cableConnected;
  return (
    <div className="status-card">
      <div className="title">
        <span className="dot" style={{ background: active ? "var(--green)" : "var(--text-4)" }} />
        {active ? "Saída virtual ativa" : "Saída virtual parada"}
      </div>
      <div className="body">Discord e jogos ouvem os sons pelo seu microfone</div>
    </div>
  );
}
