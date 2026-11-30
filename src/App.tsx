import { useState } from "react";
import { FolderClosed, Mic } from "lucide-react";
import { BottomBar } from "./components/BottomBar";
import { Sidebar, type Page } from "./components/Sidebar";
import { PlaceholderPage } from "./pages/PlaceholderPage";
import { SettingsPage } from "./pages/SettingsPage";
import { SoundpadPage } from "./pages/SoundpadPage";
import { useAudio } from "./lib/useAudio";

export function App() {
  const audio = useAudio();
  const [page, setPage] = useState<Page>(() => (location.hash.slice(1) as Page) || "soundpad");

  return (
    <div className="app">
      <Sidebar page={page} onNavigate={setPage} snapshot={audio.snapshot} status={audio.status} />
      <main className="main">
        <div className="content">
        {page === "soundpad" && <SoundpadPage audio={audio} />}
        {page === "voz" && (
          <PlaceholderPage icon={Mic} title="Voz e autotune" text="Efeitos de voz e o autotune chegam na fase 4." />
        )}
        {page === "biblioteca" && (
          <PlaceholderPage icon={FolderClosed} title="Biblioteca" text="Pastas, busca e favoritos chegam na fase 5." />
        )}
        {page === "config" && <SettingsPage audio={audio} />}
        </div>
        <BottomBar audio={audio} />
      </main>
    </div>
  );
}
