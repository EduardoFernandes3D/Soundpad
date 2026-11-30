//! Settings saved as one JSON file in the app's config folder
//! (`%APPDATA%\com.duzera.soundpad\settings.json` on Windows).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use soundpad_audio::{DeviceList, DeviceSelection, VoiceSettings};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Saved device ids. `None` = pick automatically.
    pub devices: DeviceSelection,
    /// Mic level before it reaches the cable (1.0 = unchanged).
    pub mic_gain: f32,
    /// "Volume geral": everything that goes to Discord.
    pub master_volume: f32,
    /// "Me ouvir no fone".
    pub monitor_enabled: bool,
    pub monitor_volume: f32,
    /// Global shortcuts on or off (e.g. while typing in a game chat).
    pub hotkeys_enabled: bool,
    /// Global shortcut for "Parar tudo".
    pub stop_all_hotkey: Option<String>,
    /// "Processamento de voz": the effect currently in use.
    pub voice: VoiceSettings,
    /// Named voice setups from "Salvar como…".
    pub voice_presets: Vec<VoicePreset>,
    /// Closing the window keeps SoundPad running next to the clock.
    pub close_to_tray: bool,
    /// The first-run guide (VB-Cable and Discord) was finished or skipped.
    pub setup_done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicePreset {
    pub name: String,
    pub voice: VoiceSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            devices: DeviceSelection::default(),
            mic_gain: 1.0,
            master_volume: 0.8,
            monitor_enabled: false,
            monitor_volume: 0.8,
            hotkeys_enabled: true,
            stop_all_hotkey: Some("Ctrl+Alt+Shift+0".into()),
            voice: VoiceSettings::default(),
            voice_presets: Vec::new(),
            close_to_tray: true,
            setup_done: false,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|err| {
                log::warn!("settings file is invalid, using defaults: {err}");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    /// Writes to a temp file first so a crash mid-save never leaves a broken file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }

    /// Saves the current voice setup under `name`, replacing a preset with the same name.
    pub fn save_voice_preset(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let preset = VoicePreset {
            name: name.to_string(),
            voice: self.voice,
        };
        match self
            .voice_presets
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(name))
        {
            Some(existing) => *existing = preset,
            None => self.voice_presets.push(preset),
        }
    }

    /// Devices to actually open: saved ones if they still exist, otherwise sensible picks.
    /// The cable is chosen automatically the first time VB-Cable shows up.
    pub fn resolve_devices(&self, list: &DeviceList) -> DeviceSelection {
        let has_in = |id: &String| list.inputs.iter().any(|d| &d.id == id);
        let has_out = |id: &String| list.outputs.iter().any(|d| &d.id == id);
        DeviceSelection {
            input: self
                .devices
                .input
                .clone()
                .filter(has_in)
                .or_else(|| list.default_mic().map(|d| d.id.clone())),
            cable: self
                .devices
                .cable
                .clone()
                .filter(has_out)
                .or_else(|| list.virtual_cable().map(|d| d.id.clone())),
            monitor: self
                .devices
                .monitor
                .clone()
                .filter(has_out)
                .or_else(|| list.default_headphones().map(|d| d.id.clone())),
        }
    }
}

pub fn settings_path(config_dir: PathBuf) -> PathBuf {
    config_dir.join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_presets_replace_by_name_and_old_files_still_load() {
        let mut s = Settings::default();
        s.voice.strength = 1.0;
        s.save_voice_preset("Rap");
        s.voice.strength = 0.3;
        s.save_voice_preset(" rap ");
        s.save_voice_preset("   ");
        assert_eq!(s.voice_presets.len(), 1);
        assert_eq!(s.voice_presets[0].voice.strength, 0.3);

        // A settings file from phase 3 has no voice fields.
        let old: Settings = serde_json::from_str(r#"{"micGain":1.5}"#).unwrap();
        assert_eq!(old.mic_gain, 1.5);
        assert_eq!(old.voice, VoiceSettings::default());
        assert!(old.voice_presets.is_empty());
    }
    use soundpad_audio::{DeviceInfo, Direction};

    fn dev(id: &str, direction: Direction, default: bool, cable: bool) -> DeviceInfo {
        DeviceInfo {
            id: id.into(),
            name: id.into(),
            direction,
            is_default: default,
            is_virtual_cable: cable && direction == Direction::Output,
            is_cable_return: cable && direction == Direction::Input,
        }
    }

    fn list() -> DeviceList {
        DeviceList {
            inputs: vec![
                dev("mic-usb", Direction::Input, true, false),
                dev("cable-out", Direction::Input, false, true),
            ],
            outputs: vec![
                dev("fones", Direction::Output, true, false),
                dev("cable-in", Direction::Output, false, true),
            ],
        }
    }

    #[test]
    fn round_trips_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = settings_path(dir.path().to_path_buf());
        let s = Settings {
            monitor_enabled: true,
            devices: DeviceSelection {
                input: Some("mic-usb".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
    }

    #[test]
    fn broken_or_partial_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = settings_path(dir.path().to_path_buf());
        fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        fs::write(&path, r#"{"masterVolume":0.5}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.master_volume, 0.5);
        assert_eq!(s.mic_gain, 1.0);
    }

    #[test]
    fn resolves_missing_devices_to_defaults_and_finds_the_cable() {
        let s = Settings {
            devices: DeviceSelection {
                input: Some("unplugged-mic".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let sel = s.resolve_devices(&list());
        assert_eq!(sel.input.as_deref(), Some("mic-usb"));
        assert_eq!(sel.cable.as_deref(), Some("cable-in"));
        assert_eq!(sel.monitor.as_deref(), Some("fones"));
    }

    #[test]
    fn no_cable_means_none() {
        let mut l = list();
        l.outputs.retain(|d| !d.is_virtual_cable);
        assert_eq!(Settings::default().resolve_devices(&l).cable, None);
    }
}
