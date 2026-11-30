//! Audio device discovery and virtual-cable detection.

use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

/// Which way a device carries audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Input,
    Output,
}

/// A device as the UI sees it. `id` is stable across restarts and is what gets saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub direction: Direction,
    pub is_default: bool,
    /// The playback side of a virtual cable ("CABLE Input"): where SoundPad writes.
    pub is_virtual_cable: bool,
    /// The recording side of a virtual cable ("CABLE Output"): what Discord listens to.
    /// Picking it as SoundPad's mic would create a feedback loop.
    pub is_cable_return: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceList {
    pub inputs: Vec<DeviceInfo>,
    pub outputs: Vec<DeviceInfo>,
}

impl DeviceList {
    /// The first output that looks like a virtual cable, if any.
    pub fn virtual_cable(&self) -> Option<&DeviceInfo> {
        self.outputs.iter().find(|d| d.is_virtual_cable)
    }

    /// The default input, skipping a virtual cable's recording side.
    pub fn default_mic(&self) -> Option<&DeviceInfo> {
        self.inputs
            .iter()
            .find(|d| d.is_default && !d.is_cable_return)
            .or_else(|| self.inputs.iter().find(|d| !d.is_cable_return))
    }

    /// The default output, skipping virtual cables (those are not headphones).
    pub fn default_headphones(&self) -> Option<&DeviceInfo> {
        self.outputs
            .iter()
            .find(|d| d.is_default && !d.is_virtual_cable)
            .or_else(|| self.outputs.iter().find(|d| !d.is_virtual_cable))
    }
}

/// Names of virtual cable endpoints we know about, lowercased.
/// VB-Audio Virtual Cable: "CABLE Input" (playback) / "CABLE Output" (recording).
/// VB-Audio Hi-Fi Cable and VoiceMeeter use the same Input/Output naming.
pub fn is_virtual_cable_playback(name: &str) -> bool {
    let n = name.to_lowercase();
    (n.contains("cable input") || n.contains("cable-a input") || n.contains("cable-b input"))
        || (n.contains("voicemeeter") && n.contains("input"))
        || n.contains("hi-fi cable input")
}

pub fn is_virtual_cable_recording(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("cable output")
        || n.contains("cable-a output")
        || n.contains("cable-b output")
        || (n.contains("voicemeeter") && n.contains("output"))
}

/// Lists every input and output device on the default host (WASAPI on Windows).
pub fn list_devices() -> DeviceList {
    let host = cpal::default_host();
    let default_in = host.default_input_device().and_then(|d| d.id().ok());
    let default_out = host.default_output_device().and_then(|d| d.id().ok());

    let mut list = DeviceList::default();

    if let Ok(devices) = host.input_devices() {
        for device in devices {
            let Ok(id) = device.id() else { continue };
            let name = device_name(&device);
            list.inputs.push(DeviceInfo {
                is_default: default_in.as_ref() == Some(&id),
                id: id.to_string(),
                is_virtual_cable: false,
                is_cable_return: is_virtual_cable_recording(&name),
                name,
                direction: Direction::Input,
            });
        }
    }

    if let Ok(devices) = host.output_devices() {
        for device in devices {
            let Ok(id) = device.id() else { continue };
            let name = device_name(&device);
            list.outputs.push(DeviceInfo {
                is_default: default_out.as_ref() == Some(&id),
                id: id.to_string(),
                is_virtual_cable: is_virtual_cable_playback(&name),
                is_cable_return: false,
                name,
                direction: Direction::Output,
            });
        }
    }

    list
}

fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| device.to_string())
}

/// Finds a device by the id string the UI saved. Falls back to `None` if it is gone.
pub(crate) fn find_device(id: &str, direction: Direction) -> Option<cpal::Device> {
    let host = cpal::default_host();
    let parsed: cpal::DeviceId = id.parse().ok()?;
    let device = host.device_by_id(&parsed)?;
    let ok = match direction {
        Direction::Input => device.supports_input(),
        Direction::Output => device.supports_output(),
    };
    ok.then_some(device)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(name: &str, direction: Direction, is_default: bool) -> DeviceInfo {
        DeviceInfo {
            id: name.into(),
            name: name.into(),
            direction,
            is_default,
            is_virtual_cable: direction == Direction::Output && is_virtual_cable_playback(name),
            is_cable_return: direction == Direction::Input && is_virtual_cable_recording(name),
        }
    }

    #[test]
    fn detects_vb_audio_cable_names() {
        assert!(is_virtual_cable_playback(
            "CABLE Input (VB-Audio Virtual Cable)"
        ));
        assert!(is_virtual_cable_playback(
            "CABLE-A Input (VB-Audio Cable A)"
        ));
        assert!(is_virtual_cable_playback(
            "VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)"
        ));
        assert!(!is_virtual_cable_playback(
            "Fones de ouvido (Realtek(R) Audio)"
        ));
        assert!(is_virtual_cable_recording(
            "CABLE Output (VB-Audio Virtual Cable)"
        ));
        assert!(!is_virtual_cable_recording("Microfone (USB Audio Device)"));
    }

    #[test]
    fn picks_sensible_defaults() {
        let list = DeviceList {
            inputs: vec![
                dev(
                    "CABLE Output (VB-Audio Virtual Cable)",
                    Direction::Input,
                    true,
                ),
                dev("Microfone (USB)", Direction::Input, false),
            ],
            outputs: vec![
                dev(
                    "CABLE Input (VB-Audio Virtual Cable)",
                    Direction::Output,
                    true,
                ),
                dev("Fones (Realtek)", Direction::Output, false),
            ],
        };
        // Even when Windows has the cable as default, we never pick it as mic or headphones.
        assert_eq!(list.default_mic().unwrap().name, "Microfone (USB)");
        assert_eq!(list.default_headphones().unwrap().name, "Fones (Realtek)");
        assert_eq!(
            list.virtual_cable().unwrap().name,
            "CABLE Input (VB-Audio Virtual Cable)"
        );
    }
}
