# SoundPad

A Windows soundboard and autotune for Discord. SoundPad reads your mic, mixes in sounds and voice effects, and writes the result into a virtual audio cable that Discord uses as its microphone.

The UI is in Brazilian Portuguese. The design lives in Paper ("SoundPad — Dark UI") and the build plan in the "SoundPad — plano do app" doc.

## Status

| Phase | What | State |
| --- | --- | --- |
| 1 | Audio core: mic → virtual cable, "Me ouvir no fone", level meters, latency readout | in progress |
| 2 | Soundboard: import, play into the cable and headphones, per-sound volume, "Parar tudo" | next |
| 3 | Global hotkeys | |
| 4 | Voice effects and autotune | |
| 5 | Polish, tray, Biblioteca, installer | |
| 6 | Logi Options+ mouse buttons | |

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
- `src-tauri`: the Tauri app. Settings (`%APPDATA%\com.duzera.soundpad\settings.json`), commands the UI calls, and a 30 Hz `audio://status` event with meters.
- `src`: React UI. `lib/backend.ts` is the only file that talks to Rust; `lib/mockBackend.ts` stands in for it in a browser.

### Audio path (phase 1)

```
mic ─► downmix ► mic gain ► meter ─┬─► ring ► resample ► volume geral ► CABLE Input ─► Discord
                                   └─► ring ► resample ► monitor vol  ► headphones (when "Me ouvir no fone" is on)
```

Each output keeps its buffer near 10 ms by nudging its resampling speed (at most ±0.5%), so the mic, the cable and the headphones can run on different clocks and sample rates without latency creeping up.
