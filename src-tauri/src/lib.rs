//! Tauri shell: wires the React UI to the Rust audio engine.

mod hotkeys;
mod library;
mod myinstants;
mod settings;
mod tray;
mod vbcable;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use soundpad_audio::{
    AudioEngine, DeviceList, DeviceSelection, EngineStatus, Key, PlayOptions, Route, VoiceSettings,
};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use hotkeys::Action;

use library::{ImportResult, Library, RepeatMode, SoundEntry, SoundView};
use settings::{settings_path, Settings};

/// How often the UI gets meter updates (~30 per second).
const METER_INTERVAL: Duration = Duration::from_millis(33);

struct AppState {
    engine: Mutex<AudioEngine>,
    /// Lock order: `library` before `engine` whenever both are needed.
    library: Mutex<Library>,
    settings: Mutex<Settings>,
    path: PathBuf,
    /// Why audio could not start, shown in the UI until the next successful start.
    start_error: Mutex<Option<String>>,
    /// Registered shortcut id → what it does.
    hotkey_actions: Mutex<HashMap<u32, Action>>,
    /// Sound id (or "stopAll") → why its shortcut is not active.
    hotkey_errors: Mutex<HashMap<String, String>>,
}

impl AppState {
    fn persist(&self, settings: &Settings) {
        if let Err(err) = settings.save(&self.path) {
            log::error!("could not save settings: {err}");
        }
    }

    fn apply_levels(&self, s: &Settings) {
        if let Ok(engine) = self.engine.lock() {
            engine.set_mic_gain(s.mic_gain);
            engine.set_master_volume(s.master_volume);
            engine.set_monitor_volume(s.monitor_volume);
            engine.set_monitor_enabled(s.monitor_enabled);
            engine.set_voice(&clean_voice(s.voice));
        }
    }

    /// (Re)opens the devices. On failure the error shows in the UI and the app keeps running.
    fn restart_audio(&self, settings: &Settings) {
        let list = soundpad_audio::list_devices();
        let selection = settings.resolve_devices(&list);
        let result = match self.engine.lock() {
            Ok(mut engine) => engine.start(&selection).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        if let Err(err) = &result {
            log::error!("audio did not start: {err}");
        }
        if let Ok(mut slot) = self.start_error.lock() {
            *slot = result.err();
        }
    }
}

/// Re-registers every global shortcut from the settings and the library.
fn sync_hotkeys(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let sounds = state
        .library
        .lock()
        .map(|l| l.hotkeys())
        .unwrap_or_default();
    let (actions, errors) = if settings.hotkeys_enabled {
        let mut plan = hotkeys::plan(
            settings.stop_all_hotkey.as_deref(),
            sounds
                .iter()
                .map(|(id, name, key)| (id.as_str(), name.as_str(), key.as_deref())),
        );
        let actions = hotkeys::apply(app, &mut plan);
        (actions, plan.errors)
    } else {
        let _ = app.global_shortcut().unregister_all();
        (HashMap::new(), HashMap::new())
    };
    if let Ok(mut a) = state.hotkey_actions.lock() {
        *a = actions;
    };
    if let Ok(mut e) = state.hotkey_errors.lock() {
        *e = errors;
    };
}

fn on_hotkey(app: &AppHandle, id: u32) {
    let state = app.state::<AppState>();
    let action = state
        .hotkey_actions
        .lock()
        .ok()
        .and_then(|a| a.get(&id).cloned());
    // Lets "Botões do mouse" show that a press arrived (to check Logi Options+).
    let fired = match &action {
        Some(Action::Sound(sound)) => Some(sound.clone()),
        Some(Action::StopAll) => Some(hotkeys::STOP_ALL.to_string()),
        None => None,
    };
    if let Some(id) = fired {
        let _ = app.emit("hotkey://fired", id);
    }
    let result = match action {
        Some(Action::Sound(sound)) => trigger(&state, &sound),
        Some(Action::StopAll) => lock(&state.engine).map(|mut e| e.stop_all()),
        None => Ok(()),
    };
    if let Err(e) = result {
        log::warn!("hotkey action failed: {e}");
    }
}

/// Everything the UI needs on startup or after a device change.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    devices: DeviceList,
    settings: Settings,
    /// The devices actually in use after resolving defaults.
    active: DeviceSelection,
    error: Option<String>,
    hotkey_errors: HashMap<String, String>,
}

fn snapshot(state: &AppState) -> Snapshot {
    let devices = soundpad_audio::list_devices();
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let active = settings.resolve_devices(&devices);
    Snapshot {
        devices,
        settings,
        active,
        error: state.start_error.lock().ok().and_then(|e| e.clone()),
        hotkey_errors: state
            .hotkey_errors
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default(),
    }
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    snapshot(&state)
}

/// Device choices from the UI. Each field: absent = unchanged, null = automatic.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DevicePatch {
    #[serde(default, deserialize_with = "some")]
    input: Option<Option<String>>,
    #[serde(default, deserialize_with = "some")]
    cable: Option<Option<String>>,
    #[serde(default, deserialize_with = "some")]
    monitor: Option<Option<String>>,
}

fn some<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

// Opening audio devices can take a moment, so these run off the UI thread (async).
#[tauri::command]
async fn set_devices(patch: DevicePatch, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let settings = {
        let mut s = state.settings.lock().expect("settings lock");
        if let Some(v) = patch.input {
            s.devices.input = v;
        }
        if let Some(v) = patch.cable {
            s.devices.cable = v;
        }
        if let Some(v) = patch.monitor {
            s.devices.monitor = v;
        }
        s.clone()
    };
    state.persist(&settings);
    state.restart_audio(&settings);
    Ok(snapshot(&state))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LevelsPatch {
    mic_gain: Option<f32>,
    master_volume: Option<f32>,
    monitor_enabled: Option<bool>,
    monitor_volume: Option<f32>,
}

#[tauri::command]
fn set_levels(patch: LevelsPatch, state: State<'_, AppState>) -> Settings {
    let settings = {
        let mut s = state.settings.lock().expect("settings lock");
        if let Some(v) = patch.mic_gain {
            s.mic_gain = v.clamp(0.0, 4.0);
        }
        if let Some(v) = patch.master_volume {
            s.master_volume = v.clamp(0.0, 2.0);
        }
        if let Some(v) = patch.monitor_enabled {
            s.monitor_enabled = v;
        }
        if let Some(v) = patch.monitor_volume {
            s.monitor_volume = v.clamp(0.0, 2.0);
        }
        s.clone()
    };
    state.apply_levels(&settings);
    state.persist(&settings);
    settings
}

// ── voice ────────────────────────────────────────────────────────────────────

/// Keeps sliders in range whatever the UI (or a hand-edited settings file) sends.
fn clean_voice(mut v: VoiceSettings) -> VoiceSettings {
    let unit = |x: f32| {
        if x.is_finite() {
            x.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    v.strength = unit(v.strength);
    v.humanize = unit(v.humanize);
    v.mix = unit(v.mix);
    v.voice_pitch = if v.voice_pitch.is_finite() {
        v.voice_pitch.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    v.key.root %= 12;
    v
}

/// Live change from the Voz screen or the Soundpad header.
#[tauri::command]
fn set_voice(voice: VoiceSettings, app: AppHandle, state: State<'_, AppState>) -> Settings {
    let settings = {
        let mut s = state.settings.lock().expect("settings lock");
        s.voice = clean_voice(voice);
        s.clone()
    };
    state.apply_levels(&settings);
    state.persist(&settings);
    if let Some(tray) = app.try_state::<tray::TrayMenu>() {
        tray.set_voice(settings.voice.enabled);
    }
    settings
}

/// Tray menu "Processamento de voz": flips it and tells the window.
pub(crate) fn toggle_voice(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = {
        let Ok(mut s) = state.settings.lock() else {
            return;
        };
        s.voice.enabled = !s.voice.enabled;
        s.clone()
    };
    state.apply_levels(&settings);
    state.persist(&settings);
    if let Some(tray) = app.try_state::<tray::TrayMenu>() {
        tray.set_voice(settings.voice.enabled);
    }
    let _ = app.emit("settings://changed", &settings);
}

/// Tray menu "Parar tudo".
pub(crate) fn stop_everything(app: &AppHandle) {
    if let Ok(mut engine) = app.state::<AppState>().engine.lock() {
        engine.stop_all();
    }
}

// ── explorar (Myinstants) ────────────────────────────────────────────────────

/// Engine key for the "Explorar" preview (library sounds count up from 1).
const WEB_PREVIEW_KEY: u64 = u64::MAX - 1;

fn web_cache(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_cache_dir()
        .map(|d| d.join("myinstants"))
        .map_err(|e| e.to_string())
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn web_search(query: String, page: u32) -> Result<myinstants::SearchPage, String> {
    blocking(move || myinstants::search(&query, page)).await
}

/// Plays a Myinstants sound in your headphones only (Discord does not hear it).
/// Returns its length in ms.
#[tauri::command]
async fn web_preview(url: String, app: AppHandle) -> Result<u32, String> {
    let cache = web_cache(&app)?;
    let path = blocking(move || myinstants::fetch(&url, &cache)).await?;
    let sound =
        blocking(move || soundpad_audio::decode_file(&path).map_err(|e| e.to_string())).await?;
    let state = app.state::<AppState>();
    let mut engine = lock(&state.engine)?;
    engine.stop_sound(WEB_PREVIEW_KEY);
    engine.play(
        WEB_PREVIEW_KEY,
        &sound,
        PlayOptions {
            volume: sound.analysis.suggested_volume,
            start_ms: 0,
            end_ms: None,
            route: Route::HeadphonesOnly,
        },
    );
    Ok(sound.analysis.duration_ms)
}

#[tauri::command]
fn web_stop_preview(state: State<'_, AppState>) -> Result<(), String> {
    lock(&state.engine)?.stop_sound(WEB_PREVIEW_KEY);
    Ok(())
}

/// "Baixar": adds the sound to the library under its Myinstants title.
/// Returns the new sound's id plus the grid.
#[tauri::command]
async fn web_add(url: String, title: String, app: AppHandle) -> Result<WebAdded, String> {
    let cache = web_cache(&app)?;
    let file_title = title.clone();
    let staged = blocking(move || {
        let downloaded = myinstants::fetch(&url, &cache)?;
        let ext = downloaded
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("mp3")
            .to_string();
        let dir = cache.join("add");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let base = myinstants::safe_file_name(&file_title);
        let staged = dir.join(format!(
            "{}.{ext}",
            base.trim_end_matches(&format!(".{ext}"))
        ));
        std::fs::copy(&downloaded, &staged).map_err(|e| e.to_string())?;
        Ok(staged)
    })
    .await?;

    let state = app.state::<AppState>();
    let id = {
        let mut library = lock(&state.library)?;
        let result = library.import(std::slice::from_ref(&staged));
        let _ = std::fs::remove_file(&staged);
        if let Some(failed) = result.failed.first() {
            return Err(failed.error.clone());
        }
        let added = result
            .added
            .into_iter()
            .next()
            .ok_or("o som não foi adicionado")?;
        let title = title.trim();
        if !title.is_empty() && title != added.entry.name {
            library.update(library::SoundEntry {
                name: title.chars().take(60).collect(),
                ..added.entry.clone()
            });
        }
        added.entry.id
    };
    Ok(WebAdded {
        id,
        library: library_state(&state)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebAdded {
    id: String,
    library: LibraryState,
}

// ── VB-Cable ─────────────────────────────────────────────────────────────────

/// First-run guide "Instalar VB-Cable": downloads VB-Audio's official pack and
/// starts its setup (Windows asks for permission; the user clicks Install Driver).
#[tauri::command]
async fn install_vb_cable(app: AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("vbcable");
    blocking(move || {
        let setup = vbcable::prepare(&dir)?;
        vbcable::run_as_admin(&setup)
    })
    .await
}

// ── app preferences ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppPrefsPatch {
    close_to_tray: Option<bool>,
    setup_done: Option<bool>,
}

#[tauri::command]
fn set_app_prefs(patch: AppPrefsPatch, state: State<'_, AppState>) -> Settings {
    let settings = {
        let mut s = state.settings.lock().expect("settings lock");
        if let Some(v) = patch.close_to_tray {
            s.close_to_tray = v;
        }
        if let Some(v) = patch.setup_done {
            s.setup_done = v;
        }
        s.clone()
    };
    state.persist(&settings);
    settings
}

/// "Iniciar com o Windows" (stored by Windows itself, not in settings.json).
#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(enabled: bool, app: AppHandle) -> Result<bool, String> {
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| format!("não deu para mudar a inicialização com o Windows: {e}"))?;
    Ok(launcher.is_enabled().unwrap_or(enabled))
}

/// "Salvar como…" (same name replaces).
#[tauri::command]
fn save_voice_preset(name: String, state: State<'_, AppState>) -> Settings {
    let settings = {
        let mut s = state.settings.lock().expect("settings lock");
        s.save_voice_preset(&name);
        s.clone()
    };
    state.persist(&settings);
    settings
}

#[tauri::command]
fn delete_voice_preset(name: String, state: State<'_, AppState>) -> Settings {
    let settings = {
        let mut s = state.settings.lock().expect("settings lock");
        s.voice_presets.retain(|p| p.name != name);
        s.clone()
    };
    state.persist(&settings);
    settings
}

/// "Detectar pela música", step 1: forget what was heard so far.
#[tauri::command]
fn start_key_detection(state: State<'_, AppState>) {
    if let Ok(engine) = state.engine.lock() {
        engine.clear_pitch_histogram();
    }
}

/// Step 2, a few seconds later: the key that best fits the notes heard
/// (`None` = not enough singing or music to tell).
#[tauri::command]
fn detect_key(state: State<'_, AppState>) -> Option<Key> {
    let histogram = state.engine.lock().ok()?.pitch_histogram();
    soundpad_audio::detect_key(&histogram)
}

/// Re-scans devices (e.g. after installing VB-Cable) and restarts audio.
#[tauri::command]
async fn rescan_devices(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state.restart_audio(&settings);
    Ok(snapshot(&state))
}

// ── soundboard ───────────────────────────────────────────────────────────────

fn lock<T>(m: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, String> {
    m.lock().map_err(|e| e.to_string())
}

/// The sound grid plus why any shortcut is not active.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryState {
    sounds: Vec<SoundView>,
    hotkey_errors: HashMap<String, String>,
}

fn library_state(state: &AppState) -> Result<LibraryState, String> {
    Ok(LibraryState {
        sounds: lock(&state.library)?.list(),
        hotkey_errors: lock(&state.hotkey_errors)?.clone(),
    })
}

#[tauri::command]
fn list_sounds(state: State<'_, AppState>) -> Result<LibraryState, String> {
    library_state(&state)
}

/// Copies and decodes files (drag and drop or "Adicionar").
#[tauri::command]
async fn import_sounds(
    paths: Vec<PathBuf>,
    state: State<'_, AppState>,
) -> Result<ImportResult, String> {
    Ok(lock(&state.library)?.import(&paths))
}

/// Saves the editor. Returns the whole grid, since a shortcut may have moved.
#[tauri::command]
fn update_sound(
    sound: SoundEntry,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LibraryState, String> {
    lock(&state.library)?
        .update(sound)
        .ok_or("som não encontrado")?;
    sync_hotkeys(&app);
    library_state(&state)
}

#[tauri::command]
fn remove_sound(
    id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LibraryState, String> {
    {
        let mut library = lock(&state.library)?;
        if let Some((_, _, key)) = library.get(&id) {
            lock(&state.engine)?.stop_sound(key);
        }
        library.remove(&id);
    }
    sync_hotkeys(&app);
    library_state(&state)
}

/// Turns shortcuts off while the capture box listens, so pressing a key that is
/// already a shortcut records it instead of playing a sound.
#[tauri::command]
fn pause_hotkeys(paused: bool, app: AppHandle) -> Result<(), String> {
    if paused {
        app.global_shortcut()
            .unregister_all()
            .map_err(|e| e.to_string())
    } else {
        sync_hotkeys(&app);
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HotkeyPatch {
    enabled: Option<bool>,
    #[serde(default, deserialize_with = "some")]
    stop_all: Option<Option<String>>,
}

#[tauri::command]
fn set_hotkey_settings(
    patch: HotkeyPatch,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let settings = {
        let mut s = lock(&state.settings)?;
        if let Some(v) = patch.enabled {
            s.hotkeys_enabled = v;
        }
        if let Some(v) = patch.stop_all {
            s.stop_all_hotkey = v.filter(|h| !h.trim().is_empty());
        }
        s.clone()
    };
    state.persist(&settings);
    sync_hotkeys(&app);
    Ok(snapshot(&state))
}

/// Checks a shortcut before saving it, so the capture box can explain a refusal.
#[tauri::command]
fn check_hotkey(accelerator: String) -> Result<(), String> {
    hotkeys::parse(&accelerator).map(|_| ())
}

#[tauri::command]
fn reorder_sounds(ids: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    lock(&state.library)?.reorder(&ids);
    Ok(())
}

#[tauri::command]
fn sound_waveform(id: String, state: State<'_, AppState>) -> Result<Vec<f32>, String> {
    lock(&state.library)?
        .waveform(&id)
        .ok_or_else(|| "som não carregado".into())
}

/// A click on a tile (and, from phase 3, a hotkey): plays into the mic, and a second
/// press while it plays restarts, stops or overlaps as the sound is set up.
#[tauri::command]
fn trigger_sound(id: String, state: State<'_, AppState>) -> Result<(), String> {
    trigger(&state, &id)
}

fn trigger(state: &AppState, id: &str) -> Result<(), String> {
    let library = lock(&state.library)?;
    let (entry, sound, key) = library.get(id).ok_or("som não carregado")?;
    let mut engine = lock(&state.engine)?;
    let playing = engine.is_playing(key);
    match (playing, entry.on_repeat) {
        (true, RepeatMode::Stop) => engine.stop_sound(key),
        (true, RepeatMode::Restart) => {
            engine.stop_sound(key);
            engine.play(key, &sound, entry.play_options(Route::Mic));
        }
        _ => engine.play(key, &sound, entry.play_options(Route::Mic)),
    }
    Ok(())
}

/// The editor's test buttons: plays with the unsaved volume and trim.
#[tauri::command]
fn preview_sound(
    id: String,
    options: PlayOptions,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let library = lock(&state.library)?;
    let (_, sound, key) = library.get(&id).ok_or("som não carregado")?;
    let mut engine = lock(&state.engine)?;
    engine.stop_sound(key);
    engine.play(key, &sound, options);
    Ok(())
}

/// The editor's volume slider while a test is playing.
#[tauri::command]
fn set_playing_volume(id: String, volume: f32, state: State<'_, AppState>) -> Result<(), String> {
    let library = lock(&state.library)?;
    if let Some((_, _, key)) = library.get(&id) {
        lock(&state.engine)?.set_sound_volume(key, volume);
    }
    Ok(())
}

#[tauri::command]
fn stop_sound(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let library = lock(&state.library)?;
    if let Some((_, _, key)) = library.get(&id) {
        lock(&state.engine)?.stop_sound(key);
    }
    Ok(())
}

#[tauri::command]
fn stop_all(state: State<'_, AppState>) -> Result<(), String> {
    lock(&state.engine)?.stop_all();
    Ok(())
}

fn spawn_meter_loop(app: AppHandle) {
    std::thread::Builder::new()
        .name("meter".into())
        .spawn(move || loop {
            std::thread::sleep(METER_INTERVAL);
            let state = app.state::<AppState>();
            let status: EngineStatus = match state.engine.lock() {
                Ok(mut engine) => engine.status(),
                Err(_) => continue,
            };
            let _ = app.emit("audio://status", status);
        })
        .expect("spawn meter thread");
}

/// Passed by "Iniciar com o Windows" so SoundPad starts in the tray.
const STARTED_HIDDEN_ARG: &str = "--minimized";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        on_hotkey(app, shortcut.id());
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![STARTED_HIDDEN_ARG]),
        ))
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let to_tray = window
                    .app_handle()
                    .state::<AppState>()
                    .settings
                    .lock()
                    .map(|s| s.close_to_tray)
                    .unwrap_or(true);
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let path = settings_path(config_dir);
            let settings = Settings::load(&path);
            let library = Library::load(app.path().app_data_dir()?);
            let state = AppState {
                engine: Mutex::new(AudioEngine::new()),
                library: Mutex::new(library),
                settings: Mutex::new(settings.clone()),
                path,
                start_error: Mutex::new(None),
                hotkey_actions: Mutex::new(HashMap::new()),
                hotkey_errors: Mutex::new(HashMap::new()),
            };
            state.apply_levels(&settings);
            state.restart_audio(&settings);
            app.manage(state);
            sync_hotkeys(app.handle());
            spawn_meter_loop(app.handle().clone());
            if let Err(err) = tray::build(app.handle(), settings.voice.enabled) {
                log::error!("could not create the tray icon: {err}");
            }
            // Started with Windows: stay next to the clock instead of popping up.
            if std::env::args().any(|a| a == STARTED_HIDDEN_ARG) {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_devices,
            set_levels,
            rescan_devices,
            list_sounds,
            import_sounds,
            update_sound,
            remove_sound,
            reorder_sounds,
            sound_waveform,
            trigger_sound,
            preview_sound,
            set_playing_volume,
            stop_sound,
            stop_all,
            pause_hotkeys,
            set_hotkey_settings,
            check_hotkey,
            set_voice,
            save_voice_preset,
            delete_voice_preset,
            start_key_detection,
            detect_key,
            set_app_prefs,
            get_autostart,
            set_autostart,
            web_search,
            web_preview,
            web_stop_preview,
            web_add,
            install_vb_cable
        ])
        .run(tauri::generate_context!())
        .expect("error while running SoundPad");
}
