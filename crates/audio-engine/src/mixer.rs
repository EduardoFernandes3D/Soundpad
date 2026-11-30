//! The soundboard mixer that runs inside each output callback.
//!
//! The UI thread sends commands through a lock-free queue; the audio thread applies
//! them at the start of each block and mixes every playing sound into the output.
//! Each output (cable, headphones) has its own mixer, resampling sounds to its rate.

use std::sync::Arc;

use ringbuf::traits::Consumer;
use ringbuf::HeapCons;
use serde::{Deserialize, Serialize};

/// At most this many sounds play at once per output; the oldest is cut first.
pub const MAX_VOICES: usize = 32;
const FADE_IN_MS: f32 = 2.0;
const FADE_OUT_MS: f32 = 10.0;

/// Where a sound goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    /// "Tocar no microfone": Discord hears it, and so do you.
    Mic,
    /// "Testar só no meu fone": only your headphones.
    HeadphonesOnly,
}

/// A request to start one sound on one output.
#[derive(Debug, Clone)]
pub struct PlayCommand {
    pub sound_key: u64,
    pub samples: Arc<[f32]>,
    pub sample_rate: u32,
    /// Trim, in samples of the source.
    pub start: usize,
    pub end: usize,
    pub volume: f32,
}

#[derive(Debug, Clone)]
pub enum MixerCommand {
    Play(PlayCommand),
    /// Fade out every voice of this sound.
    Stop {
        sound_key: u64,
    },
    StopAll,
    /// Change the volume of a playing sound (the editor's slider while testing).
    SetVolume {
        sound_key: u64,
        volume: f32,
    },
}

#[derive(Debug)]
struct Voice {
    sound_key: u64,
    samples: Arc<[f32]>,
    pos: f64,
    step: f64,
    end: f64,
    volume: f32,
    /// 0..1 envelope; ramps up at start and down when stopped.
    env: f32,
    stopping: bool,
}

pub struct Mixer {
    voices: Vec<Voice>,
    commands: HeapCons<MixerCommand>,
    out_rate: u32,
    fade_in_step: f32,
    fade_out_step: f32,
}

impl Mixer {
    pub fn new(commands: HeapCons<MixerCommand>, out_rate: u32) -> Self {
        let per_ms = out_rate as f32 / 1000.0;
        Self {
            voices: Vec::with_capacity(MAX_VOICES),
            commands,
            out_rate,
            fade_in_step: 1.0 / (FADE_IN_MS * per_ms).max(1.0),
            fade_out_step: 1.0 / (FADE_OUT_MS * per_ms).max(1.0),
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.len()
    }

    fn apply_commands(&mut self) {
        while let Some(cmd) = self.commands.try_pop() {
            match cmd {
                MixerCommand::Play(p) => {
                    if self.voices.len() >= MAX_VOICES {
                        self.voices.remove(0);
                    }
                    let end = p.end.min(p.samples.len());
                    let start = p.start.min(end);
                    self.voices.push(Voice {
                        sound_key: p.sound_key,
                        samples: p.samples,
                        pos: start as f64,
                        step: p.sample_rate as f64 / self.out_rate as f64,
                        end: end as f64,
                        volume: p.volume,
                        env: 0.0,
                        stopping: false,
                    });
                }
                MixerCommand::Stop { sound_key } => {
                    for v in self.voices.iter_mut().filter(|v| v.sound_key == sound_key) {
                        v.stopping = true;
                    }
                }
                MixerCommand::StopAll => {
                    for v in self.voices.iter_mut() {
                        v.stopping = true;
                    }
                }
                MixerCommand::SetVolume { sound_key, volume } => {
                    for v in self.voices.iter_mut().filter(|v| v.sound_key == sound_key) {
                        v.volume = volume;
                    }
                }
            }
        }
    }

    /// Adds every playing sound into `out` (mono, at the output's rate).
    pub fn mix_into(&mut self, out: &mut [f32]) {
        self.apply_commands();
        let fade_in = self.fade_in_step;
        let fade_out = self.fade_out_step;
        self.voices.retain_mut(|v| {
            let data = &v.samples[..];
            for sample in out.iter_mut() {
                if v.pos >= v.end - 1.0 {
                    return false;
                }
                if v.stopping {
                    v.env -= fade_out;
                    if v.env <= 0.0 {
                        return false;
                    }
                } else if v.env < 1.0 {
                    v.env = (v.env + fade_in).min(1.0);
                }
                let i = v.pos as usize;
                let frac = (v.pos - i as f64) as f32;
                let a = data[i];
                let b = data[(i + 1).min(data.len() - 1)];
                // Distance to the trimmed end, in output samples, for the end fade.
                let left = ((v.end - v.pos) / v.step) as f32;
                let end_env = (left * fade_out).min(1.0);
                *sample += (a + (b - a) * frac) * v.volume * v.env * end_env;
                v.pos += v.step;
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ringbuf::traits::{Producer, Split};
    use ringbuf::{HeapProd, HeapRb};

    fn mixer(rate: u32) -> (HeapProd<MixerCommand>, Mixer) {
        let (p, c) = HeapRb::new(64).split();
        (p, Mixer::new(c, rate))
    }

    fn play(key: u64, samples: Vec<f32>, rate: u32, volume: f32) -> MixerCommand {
        let len = samples.len();
        MixerCommand::Play(PlayCommand {
            sound_key: key,
            samples: samples.into(),
            sample_rate: rate,
            start: 0,
            end: len,
            volume,
        })
    }

    #[test]
    fn plays_a_sound_at_its_volume_then_finishes() {
        let (mut tx, mut m) = mixer(48_000);
        tx.try_push(play(1, vec![0.5; 4800], 48_000, 0.5)).unwrap();
        let mut out = vec![0.0; 4800];
        m.mix_into(&mut out);
        // After the 2 ms fade-in, 0.5 * 0.5.
        assert!((out[2000] - 0.25).abs() < 1e-4, "{}", out[2000]);
        // Fades out right before the end, no hard cut.
        assert!(out[4798].abs() < 0.01);
        let mut out = vec![0.0; 480];
        m.mix_into(&mut out);
        assert_eq!(m.active_voices(), 0);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn sounds_overlap_by_adding() {
        let (mut tx, mut m) = mixer(48_000);
        tx.try_push(play(1, vec![0.2; 9600], 48_000, 1.0)).unwrap();
        tx.try_push(play(2, vec![0.3; 9600], 48_000, 1.0)).unwrap();
        let mut out = vec![0.0; 2000];
        m.mix_into(&mut out);
        assert!((out[1000] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn stop_fades_out_quickly_without_a_click() {
        let (mut tx, mut m) = mixer(48_000);
        tx.try_push(play(7, vec![0.8; 48_000], 48_000, 1.0))
            .unwrap();
        let mut out = vec![0.0; 1000];
        m.mix_into(&mut out);
        tx.try_push(MixerCommand::Stop { sound_key: 7 }).unwrap();
        let mut out = vec![0.0; 1000];
        m.mix_into(&mut out);
        // Smooth ramp down over ~10 ms (480 samples), then silence.
        assert!(out[0] > 0.75 && out[0] <= 0.8);
        assert!(out[240] > 0.3 && out[240] < 0.5);
        assert!(out[600..].iter().all(|&s| s == 0.0));
        assert_eq!(m.active_voices(), 0);
    }

    #[test]
    fn stop_all_and_live_volume() {
        let (mut tx, mut m) = mixer(48_000);
        tx.try_push(play(1, vec![0.5; 48_000], 48_000, 1.0))
            .unwrap();
        tx.try_push(play(2, vec![0.5; 48_000], 48_000, 1.0))
            .unwrap();
        let mut out = vec![0.0; 500];
        m.mix_into(&mut out);
        tx.try_push(MixerCommand::SetVolume {
            sound_key: 1,
            volume: 0.0,
        })
        .unwrap();
        let mut out = vec![0.0; 500];
        m.mix_into(&mut out);
        assert!(
            (out[400] - 0.5).abs() < 1e-4,
            "only sound 2 left: {}",
            out[400]
        );
        tx.try_push(MixerCommand::StopAll).unwrap();
        let mut out = vec![0.0; 1000];
        m.mix_into(&mut out);
        assert_eq!(m.active_voices(), 0);
    }

    #[test]
    fn resamples_to_the_output_rate() {
        // 1 s of 44.1 kHz audio lasts 1 s at 48 kHz too.
        let (mut tx, mut m) = mixer(48_000);
        tx.try_push(play(1, vec![0.1; 44_100], 44_100, 1.0))
            .unwrap();
        let mut out = vec![0.0; 47_000];
        m.mix_into(&mut out);
        assert_eq!(m.active_voices(), 1);
        let mut out = vec![0.0; 2_000];
        m.mix_into(&mut out);
        assert_eq!(m.active_voices(), 0);
    }

    #[test]
    fn trim_plays_only_the_selected_part() {
        let (mut tx, mut m) = mixer(1000);
        let samples: Vec<f32> = (0..1000)
            .map(|i| if (200..400).contains(&i) { 0.5 } else { 0.9 })
            .collect();
        tx.try_push(MixerCommand::Play(PlayCommand {
            sound_key: 1,
            samples: samples.into(),
            sample_rate: 1000,
            start: 200,
            end: 400,
            volume: 1.0,
        }))
        .unwrap();
        let mut out = vec![0.0; 400];
        m.mix_into(&mut out);
        assert!(
            out.iter().all(|&s| s <= 0.5 + 1e-6),
            "never plays the 0.9 parts"
        );
        assert!(out[200..].iter().all(|&s| s == 0.0));
    }

    #[test]
    fn caps_the_number_of_voices() {
        let (mut tx, mut m) = mixer(48_000);
        for k in 0..40 {
            tx.try_push(play(k, vec![0.01; 48_000], 48_000, 1.0))
                .unwrap();
        }
        let mut out = vec![0.0; 10];
        m.mix_into(&mut out);
        assert_eq!(m.active_voices(), MAX_VOICES);
    }
}
