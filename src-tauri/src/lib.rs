//! Tauri shell: wires the React UI to the Rust audio engine.

mod settings;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use soundpad_audio::{AudioEngine, DeviceList, DeviceSelection, EngineStatus};
use tauri::{AppHandle, Emitter, Manager, State};

use settings::{settings_path, Settings};

/// How often the UI gets meter updates (~30 per second).
const METER_INTERVAL: Duration = Duration::from_millis(33);

struct AppState {
    engine: Mutex<AudioEngine>,
    settings: Mutex<Settings>,
    path: PathBuf,
    /// Why audio could not start, shown in the UI until the next successful start.
    start_error: Mutex<Option<String>>,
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

/// Everything the UI needs on startup or after a device change.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    devices: DeviceList,
    settings: Settings,
    /// The devices actually in use after resolving defaults.
    active: DeviceSelection,
    error: Option<String>,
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

#[tauri::command]
fn set_devices(patch: DevicePatch, state: State<'_, AppState>) -> Snapshot {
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
    snapshot(&state)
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

/// Re-scans devices (e.g. after installing VB-Cable) and restarts audio.
#[tauri::command]
fn rescan_devices(state: State<'_, AppState>) -> Snapshot {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state.restart_audio(&settings);
    snapshot(&state)
}

fn spawn_meter_loop(app: AppHandle) {
    std::thread::Builder::new()
        .name("meter".into())
        .spawn(move || loop {
            std::thread::sleep(METER_INTERVAL);
            let state = app.state::<AppState>();
            let status: EngineStatus = match state.engine.lock() {
                Ok(engine) => engine.status(),
                Err(_) => continue,
            };
            let _ = app.emit("audio://status", status);
        })
        .expect("spawn meter thread");
}

pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let path = settings_path(config_dir);
            let settings = Settings::load(&path);
            let state = AppState {
                engine: Mutex::new(AudioEngine::new()),
                settings: Mutex::new(settings.clone()),
                path,
                start_error: Mutex::new(None),
            };
            state.apply_levels(&settings);
            state.restart_audio(&settings);
            app.manage(state);
            spawn_meter_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_devices,
            set_levels,
            rescan_devices
        ])
        .run(tauri::generate_context!())
        .expect("error while running SoundPad");
}
