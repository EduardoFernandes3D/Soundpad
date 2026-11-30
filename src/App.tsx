import { useEffect, useState } from "react";
import { BottomBar } from "./components/BottomBar";
import { Sidebar, type Page } from "./components/Sidebar";
import { ExplorePage } from "./pages/ExplorePage";
import { LibraryPage } from "./pages/LibraryPage";
import { SetupGuide } from "./components/SetupGuide";
import { SettingsPage } from "./pages/SettingsPage";
import { SoundpadPage } from "./pages/SoundpadPage";
import { VoicePage } from "./pages/VoicePage";
import { useAudio } from "./lib/useAudio";
import { useSounds } from "./lib/useSounds";

export function App() {
  const audio = useAudio();
  const sounds = useSounds(audio.status.playing);
  const [page, setPage] = useState<Page>(() => (location.hash.slice(1) as Page) || "soundpad");

  // Esc = "Parar tudo" while SoundPad has focus. The global "Parar tudo" shortcut is
  // set in Configurações (a global Esc would steal Esc from every game).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") sounds.stopAll();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [sounds]);

  return (
    <div className="app">
      <Sidebar
        page={page}
        onNavigate={setPage}
        snapshot={audio.snapshot}
        status={audio.status}
        onStopAll={sounds.stopAll}
      />
      <main className="main">
        <div className="content">
        {page === "soundpad" && <SoundpadPage audio={audio} sounds={sounds} />}
        {page === "voz" && <VoicePage audio={audio} />}
        {page === "biblioteca" && <LibraryPage sounds={sounds} />}
        {page === "explorar" && <ExplorePage sounds={sounds} />}
        {page === "config" && <SettingsPage audio={audio} sounds={sounds} />}
        </div>
        <BottomBar audio={audio} />
      </main>
      {audio.snapshot && !audio.snapshot.settings.setupDone && (
        <SetupGuide audio={audio} onDone={() => audio.setAppPrefs({ setupDone: true })} />
      )}
    </div>
  );
}
