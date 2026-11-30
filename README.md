# SoundPad

A Windows soundboard and autotune for Discord. SoundPad reads your mic, mixes in sounds and voice effects, and writes the result into a virtual audio cable that Discord uses as its microphone.

The UI is in Brazilian Portuguese. The design lives in Paper ("SoundPad — Dark UI") and the build plan in the "SoundPad — plano do app" doc.

## Instalar (para amigos)

Baixe o instalador mais recente em **[Releases](https://github.com/EduardoFernandes3D/Soundpad/releases/latest)** e abra. Na primeira vez, o guia do SoundPad instala o VB-Cable (o cabo virtual da VB-Audio, donationware) com um botão. Depois, reinicie o PC e escolha **CABLE Output** como microfone no Discord.

To publish a new version: bump `version` in `src-tauri/tauri.conf.json`, then push a tag like `v0.2.0`. The Release workflow builds the installer and publishes it.

## Status

| Phase | What | State |
| --- | --- | --- |
| 1 | Audio core: mic → virtual cable, "Me ouvir no fone", level meters, latency readout | done, testing on Windows |
| 2 | Soundboard: import, play into the cable and headphones, per-sound volume and trim, "Parar tudo" | done, testing on Windows |
| 3 | Global hotkeys: per-sound shortcuts, "Parar tudo" shortcut, conflict and "taken by another app" warnings | done, testing on Windows |
| 4 | Voice effects and autotune: autotune with key, strength and humanize, Robô, Voz grave, Voz aguda, Eco, live pitch graph, key detection, presets | done, testing on Windows |
| 5 | Polish: tray icon (close to tray, Parar tudo, voice on/off), start with Windows, Biblioteca list with favorites, first-run guide, installer details | done, testing on Windows |
| 5b | Explorar: search Myinstants, preview in the headphones, add to the library and set a hotkey | done, testing on Windows |
| 6 | MX Vertical buttons: pick the sounds for Voltar/Avançar, Parar tudo on the top button, Logi Options+ steps and a live "Recebido" test | done, testing on Windows |

## Using it

1. Install [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) (free) and restart Windows.
2. Install SoundPad from the latest CI run (Actions → CI → "SoundPad-windows-installer") and open it. It picks your mic, headphones and "CABLE Input" automatically; change them under **Configurações**.
3. In Discord: **Configurações › Voz e vídeo**
   - Dispositivo de entrada: **CABLE Output (VB-Audio Virtual Cable)**
   - Detecção de voz: turn off automatic sensitivity and set the threshold low
   - Supressão de ruído: **Nenhuma** (Krisp cuts sound effects and sung notes)
4. Talk: the "Indo para o Discord" bar in SoundPad and Discord's green ring should move together.

## Development

Requirements: Node 22+, Rust stable, and on Windows the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (WebView2 and the MSVC build tools).

```sh
npm install
npm run tauri dev        # the app with hot reload
npm run dev              # UI only in a browser, with a fake audio backend (add ?nocable to the URL)
npm test                 # UI unit tests
cargo test --workspace   # Rust tests
npx tauri build          # Windows installer in target/release/bundle/nsis
cargo run -p soundpad-audio --example devices   # list audio devices as SoundPad sees them
```

### Layout

- `crates/audio-engine`: Rust audio engine (cpal on WASAPI). Mic capture, one ring buffer and drift-correcting resampler per output, meters, latency estimate. No Tauri dependency, so it is testable on its own.
- `src-tauri`: the Tauri app. Settings (`%APPDATA%\com.duzera.soundpad\settings.json`), the sound library (`sounds.json` plus copies of your files in `sounds\`, same folder), commands the UI calls, and a 30 Hz `audio://status` event with meters and what is playing.
- `src`: React UI. `lib/backend.ts` is the only file that talks to Rust; `lib/mockBackend.ts` stands in for it in a browser.

### Audio path

```
mic ─► downmix ► mic gain ► meter ─┬─► ring ► resample ─┐
                                   │          sounds ──┴► volume geral ► CABLE Input ─► Discord
                                   └─► ring ► resample ─┐   (mic only with "Me ouvir no fone")
                                              sounds ──┴► monitor vol  ► headphones
```

Sounds are decoded once (symphonia: mp3, wav, ogg, flac, m4a) and kept in memory. Each output has its own mixer that resamples them to its rate, with short fades so starting, stopping and trimmed ends never click. "Tocar no microfone" plays on both outputs; "Testar só no meu fone" only on the headphones.

Each output keeps its buffer near 10 ms by nudging its resampling speed (at most ±0.5%), so the mic, the cable and the headphones can run on different clocks and sample rates without latency creeping up.
