//! The voice chain: pitch tracking → autotune / effect → mix with the dry voice.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

use ringbuf::traits::Producer;
use ringbuf::HeapProd;
use serde::{Deserialize, Serialize};

use super::pitch::{hz_to_midi, PitchDetector};
use super::scale::{Key, ScaleMode};
use super::shifter::PitchShifter;
use crate::dsp::{AtomicF32, SmoothedGain};

/// The five buttons on the Soundpad screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceEffect {
    #[default]
    Autotune,
    /// "Robô": monotone autotune plus a ring modulator.
    Robot,
    /// "Voz grave": five semitones down.
    Deep,
    /// "Voz aguda": five semitones up.
    High,
    /// "Eco".
    Echo,
}

impl VoiceEffect {
    fn to_u8(self) -> u8 {
        self as u8
    }
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Robot,
            2 => Self::Deep,
            3 => Self::High,
            4 => Self::Echo,
            _ => Self::Autotune,
        }
    }
}

fn mode_from_u8(v: u8) -> ScaleMode {
    match v {
        0 => ScaleMode::Major,
        2 => ScaleMode::Chromatic,
        _ => ScaleMode::Minor,
    }
}

fn mode_to_u8(m: ScaleMode) -> u8 {
    match m {
        ScaleMode::Major => 0,
        ScaleMode::Minor => 1,
        ScaleMode::Chromatic => 2,
    }
}

/// Everything the Voz screen controls, as saved in settings and presets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceSettings {
    /// "Processamento de voz" on/off.
    pub enabled: bool,
    pub effect: VoiceEffect,
    pub key: Key,
    /// "Força da correção" 0..1: 1 snaps instantly (robotic), lower glides (natural).
    pub strength: f32,
    /// "Humanizar" 0..1: loosens the correction on long notes, keeping vibrato.
    pub humanize: f32,
    /// "Tom da voz" in semitones, -12..12.
    pub voice_pitch: f32,
    /// "Mistura" 0..1: dry voice ↔ effect only.
    pub mix: f32,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            effect: VoiceEffect::Autotune,
            key: Key {
                root: 9,
                mode: ScaleMode::Minor,
            },
            strength: 0.75,
            humanize: 0.2,
            voice_pitch: 0.0,
            mix: 1.0,
        }
    }
}

/// Lock-free copy of `VoiceSettings` read by the audio thread.
#[derive(Debug)]
pub struct VoiceParams {
    enabled: AtomicBool,
    effect: AtomicU8,
    root: AtomicU8,
    mode: AtomicU8,
    strength: AtomicF32,
    humanize: AtomicF32,
    voice_pitch: AtomicF32,
    mix: AtomicF32,
    /// Seconds spent on each pitch class lately, for "Detectar pela música".
    histogram: [AtomicF32; 12],
}

impl Default for VoiceParams {
    fn default() -> Self {
        let p = Self {
            enabled: AtomicBool::new(false),
            effect: AtomicU8::new(0),
            root: AtomicU8::new(9),
            mode: AtomicU8::new(1),
            strength: AtomicF32::new(0.75),
            humanize: AtomicF32::new(0.2),
            voice_pitch: AtomicF32::new(0.0),
            mix: AtomicF32::new(1.0),
            histogram: Default::default(),
        };
        p.set(&VoiceSettings::default());
        p
    }
}

impl VoiceParams {
    pub fn set(&self, s: &VoiceSettings) {
        self.enabled.store(s.enabled, Ordering::Relaxed);
        self.effect.store(s.effect.to_u8(), Ordering::Relaxed);
        self.root.store(s.key.root % 12, Ordering::Relaxed);
        self.mode.store(mode_to_u8(s.key.mode), Ordering::Relaxed);
        self.strength.store(s.strength.clamp(0.0, 1.0));
        self.humanize.store(s.humanize.clamp(0.0, 1.0));
        self.voice_pitch.store(s.voice_pitch.clamp(-12.0, 12.0));
        self.mix.store(s.mix.clamp(0.0, 1.0));
    }

    pub fn get(&self) -> VoiceSettings {
        VoiceSettings {
            enabled: self.enabled.load(Ordering::Relaxed),
            effect: VoiceEffect::from_u8(self.effect.load(Ordering::Relaxed)),
            key: Key {
                root: self.root.load(Ordering::Relaxed),
                mode: mode_from_u8(self.mode.load(Ordering::Relaxed)),
            },
            strength: self.strength.load(),
            humanize: self.humanize.load(),
            voice_pitch: self.voice_pitch.load(),
            mix: self.mix.load(),
        }
    }

    pub fn histogram(&self) -> [f32; 12] {
        std::array::from_fn(|i| self.histogram[i].load())
    }

    pub fn clear_histogram(&self) {
        for h in &self.histogram {
            h.store(0.0);
        }
    }
}

/// One point of the live pitch graph: what you sang and what came out (MIDI notes).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PitchFrame {
    pub input: Option<f32>,
    pub output: Option<f32>,
}

const HOP_MS: f32 = 5.0;
const ECHO_MS: f32 = 280.0;
const ROBOT_HZ: f32 = 55.0;

pub struct VoiceProcessor {
    rate: f32,
    params: Arc<VoiceParams>,
    detector: PitchDetector,
    decimated: Vec<f32>,
    hop: usize,
    since_hop: usize,
    odd: bool,
    shifter: PitchShifter,
    /// Last detected pitch (MIDI), if voiced.
    detected: Option<f32>,
    /// Correction currently applied, in semitones (glides toward the target).
    shift: f32,
    target_note: f32,
    held_ms: f32,
    wet: SmoothedGain,
    echo: Vec<f32>,
    echo_pos: usize,
    robot_phase: f32,
    frames: Option<HeapProd<PitchFrame>>,
}

impl VoiceProcessor {
    pub fn new(rate: u32, params: Arc<VoiceParams>, frames: Option<HeapProd<PitchFrame>>) -> Self {
        let detect_rate = rate / 2;
        Self {
            rate: rate as f32,
            params,
            // ~40 ms window: long enough for a 70 Hz bass voice.
            detector: PitchDetector::new(
                detect_rate,
                (detect_rate as usize / 24).next_power_of_two(),
            ),
            decimated: Vec::with_capacity(4096),
            hop: (rate as f32 * HOP_MS / 1000.0) as usize,
            since_hop: 0,
            odd: false,
            shifter: PitchShifter::new(rate),
            detected: None,
            shift: 0.0,
            target_note: 0.0,
            held_ms: 0.0,
            wet: SmoothedGain::new(0.0, rate, 30.0),
            echo: vec![0.0; (rate as f32 * ECHO_MS / 1000.0) as usize],
            echo_pos: 0,
            robot_phase: 0.0,
            frames,
        }
    }

    /// Extra delay the effect adds while on, in ms.
    pub fn latency_ms(&self) -> f32 {
        if self.params.enabled.load(Ordering::Relaxed) {
            self.shifter.latency() * 1000.0 / self.rate
        } else {
            0.0
        }
    }

    fn analyse(&mut self, settings: &VoiceSettings) {
        let window = self.detector.window();
        if self.decimated.len() < window {
            return;
        }
        let start = self.decimated.len() - window;
        let hz = self.detector.detect(&self.decimated[start..]);
        // Keep only the last window's worth of history.
        if self.decimated.len() > window * 2 {
            self.decimated.drain(..self.decimated.len() - window);
        }
        self.detected = hz.map(hz_to_midi);
        self.shifter.set_period(hz.map(|f| self.rate / f));

        let hop_ms = self.hop as f32 * 1000.0 / self.rate;
        let mut desired = 0.0;
        match (settings.effect, self.detected) {
            (VoiceEffect::Autotune, Some(midi)) => {
                let target = settings.key.snap(midi);
                if target == self.target_note {
                    self.held_ms += hop_ms;
                } else {
                    self.target_note = target;
                    self.held_ms = 0.0;
                }
                // On long notes, humanize lets some natural movement through.
                let loosen = if self.held_ms > 150.0 {
                    settings.humanize * 0.7
                } else {
                    0.0
                };
                desired = (target - midi) * (1.0 - loosen);
            }
            (VoiceEffect::Robot, Some(midi)) => {
                // Monotone: everything goes to the key's root in your octave.
                let root = settings.key.root as f32;
                let octave = ((midi - root) / 12.0).round();
                desired = root + octave * 12.0 - midi;
            }
            _ => {}
        }

        // Retune speed: strength 100% is instant, 0% glides over ~200 ms.
        let tau_ms = match settings.effect {
            VoiceEffect::Robot => 1.0,
            _ => 1.0 + (1.0 - settings.strength).powi(2) * 200.0,
        };
        let k = 1.0 - (-hop_ms / tau_ms).exp();
        if self.detected.is_some() {
            self.shift += (desired - self.shift) * k;
        } else {
            // Unvoiced: drift back to no correction.
            self.shift *= 1.0 - k;
        }

        if let Some(midi) = self.detected {
            let pc = (midi.round() as i32).rem_euclid(12) as usize;
            let h = &self.params.histogram[pc];
            h.store((h.load() + hop_ms / 1000.0).min(600.0));
        }

        let fixed = self.fixed_shift(settings);
        if let Some(tx) = self.frames.as_mut() {
            let _ = tx.try_push(PitchFrame {
                input: self.detected,
                output: self.detected.map(|m| m + self.shift + fixed),
            });
        }
    }

    fn fixed_shift(&self, s: &VoiceSettings) -> f32 {
        match s.effect {
            VoiceEffect::Deep => -5.0,
            VoiceEffect::High => 5.0,
            VoiceEffect::Echo => 0.0,
            _ => s.voice_pitch,
        }
    }

    /// Processes a block of mono mic samples in place.
    pub fn process(&mut self, block: &mut [f32]) {
        let settings = self.params.get();
        let target_wet = if settings.enabled { settings.mix } else { 0.0 };
        let idle = !settings.enabled && self.wet.next(0.0) < 1e-4;
        if idle {
            // Keep tracking pitch for the graph and key detection, but skip the effect.
            for &x in block.iter() {
                self.feed(x, &settings);
            }
            return;
        }

        for x in block.iter_mut() {
            let dry = *x;
            self.feed(dry, &settings);
            let semis = self.shift + self.fixed_shift(&settings);
            let ratio = 2f32.powf(semis / 12.0);
            let mut wet = self.shifter.process(dry, ratio);

            match settings.effect {
                VoiceEffect::Robot => {
                    self.robot_phase = (self.robot_phase + ROBOT_HZ / self.rate).fract();
                    let carrier = (self.robot_phase * std::f32::consts::TAU).sin();
                    wet = 0.6 * wet + 0.6 * wet * carrier;
                }
                VoiceEffect::Echo => {
                    let delayed = self.echo[self.echo_pos];
                    self.echo[self.echo_pos] = wet + delayed * 0.38;
                    self.echo_pos = (self.echo_pos + 1) % self.echo.len();
                    wet += delayed * 0.5;
                }
                _ => {}
            }

            let w = self.wet.next(target_wet);
            *x = dry * (1.0 - w) + wet * w;
        }
    }

    #[inline]
    fn feed(&mut self, x: f32, settings: &VoiceSettings) {
        // 2× decimation, averaging each pair as a simple anti-alias filter.
        if self.odd {
            if let Some(last) = self.decimated.last_mut() {
                *last = (*last + x) * 0.5;
            }
        } else {
            self.decimated.push(x);
        }
        self.odd = !self.odd;
        self.since_hop += 1;
        if self.since_hop >= self.hop {
            self.since_hop = 0;
            self.analyse(settings);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::pitch::PitchDetector;
    use ringbuf::traits::{Consumer, Split};
    use ringbuf::HeapRb;

    fn sung(freqs: &[(f32, f32)], rate: f32) -> Vec<f32> {
        // (Hz, seconds) segments with a few harmonics, phase-continuous.
        let mut out = Vec::new();
        let mut phase = 0.0f32;
        for &(f, secs) in freqs {
            for _ in 0..(secs * rate) as usize {
                phase += std::f32::consts::TAU * f / rate;
                out.push(0.4 * phase.sin() + 0.15 * (2.0 * phase).sin());
            }
        }
        out
    }

    fn pitch_of(x: &[f32]) -> f32 {
        let tail: Vec<f32> = x[x.len() - 2048..].iter().step_by(2).copied().collect();
        hz_to_midi(PitchDetector::new(24_000, 1024).detect(&tail).unwrap())
    }

    fn run(settings: VoiceSettings, input: &[f32]) -> (Vec<f32>, Vec<PitchFrame>) {
        let params = Arc::new(VoiceParams::default());
        params.set(&settings);
        let (tx, mut rx) = HeapRb::new(4096).split();
        let mut p = VoiceProcessor::new(48_000, params, Some(tx));
        let mut out = input.to_vec();
        for block in out.chunks_mut(480) {
            p.process(block);
        }
        let mut frames = Vec::new();
        while let Some(f) = rx.try_pop() {
            frames.push(f);
        }
        (out, frames)
    }

    fn on(effect: VoiceEffect) -> VoiceSettings {
        VoiceSettings {
            enabled: true,
            effect,
            strength: 1.0,
            humanize: 0.0,
            ..Default::default()
        }
    }

    #[test]
    fn autotune_pulls_an_off_key_note_onto_the_scale() {
        // A3 (220 Hz) sung 40 cents flat, in A minor.
        let flat = 220.0 * 2f32.powf(-0.4 / 12.0);
        let input = sung(&[(flat, 0.6)], 48_000.0);
        let before = pitch_of(&input);
        let (out, frames) = run(on(VoiceEffect::Autotune), &input);
        let after = pitch_of(&out);
        assert!((before - 56.6).abs() < 0.1, "input {before}");
        assert!(
            (after - 57.0).abs() < 0.1,
            "corrected to {after}, want 57 (A3)"
        );
        let last = frames.iter().rev().find(|f| f.output.is_some()).unwrap();
        assert!((last.output.unwrap() - 57.0).abs() < 0.05);
        assert!((last.input.unwrap() - 56.6).abs() < 0.1);
    }

    #[test]
    fn low_strength_corrects_slowly() {
        let flat = 220.0 * 2f32.powf(-0.4 / 12.0);
        let input = sung(&[(flat, 0.08)], 48_000.0);
        let mut soft = on(VoiceEffect::Autotune);
        soft.strength = 0.0;
        let (_, frames) = run(soft, &input);
        let last = frames.iter().rev().find(|f| f.output.is_some()).unwrap();
        // After 80 ms with a ~200 ms glide it is still on its way.
        let out = last.output.unwrap();
        assert!(out > 56.65 && out < 56.95, "{out}");
    }

    #[test]
    fn deep_and_high_shift_five_semitones() {
        let input = sung(&[(220.0, 0.5)], 48_000.0);
        let (deep, _) = run(on(VoiceEffect::Deep), &input);
        let (high, _) = run(on(VoiceEffect::High), &input);
        assert!(
            (pitch_of(&deep) - 52.0).abs() < 0.25,
            "deep {}",
            pitch_of(&deep)
        );
        assert!(
            (pitch_of(&high) - 62.0).abs() < 0.25,
            "high {}",
            pitch_of(&high)
        );
    }

    #[test]
    fn off_means_untouched() {
        let input = sung(&[(200.0, 0.2)], 48_000.0);
        let (out, frames) = run(VoiceSettings::default(), &input);
        assert_eq!(out, input);
        assert!(
            frames.iter().any(|f| f.input.is_some()),
            "still tracks pitch for the graph"
        );
    }

    #[test]
    fn learns_the_key_from_what_you_sing() {
        let params = Arc::new(VoiceParams::default());
        let mut p = VoiceProcessor::new(48_000, params.clone(), None);
        // G major arpeggio-ish phrase: G B D G, B, A.
        let notes = [
            (196.0, 0.5),
            (246.9, 0.3),
            (293.7, 0.4),
            (392.0, 0.5),
            (246.9, 0.2),
            (220.0, 0.2),
            (370.0, 0.15),
        ];
        let mut x = sung(&notes, 48_000.0);
        for block in x.chunks_mut(480) {
            p.process(block);
        }
        let key = super::super::detect_key(&params.histogram()).unwrap();
        assert_eq!(
            key,
            Key {
                root: 7,
                mode: ScaleMode::Major
            }
        );
    }

    #[test]
    fn settings_round_trip_through_params() {
        let params = VoiceParams::default();
        let s = VoiceSettings {
            enabled: true,
            effect: VoiceEffect::Echo,
            key: Key {
                root: 2,
                mode: ScaleMode::Chromatic,
            },
            strength: 0.3,
            humanize: 0.9,
            voice_pitch: -3.0,
            mix: 0.5,
        };
        params.set(&s);
        assert_eq!(params.get(), s);
    }
}
