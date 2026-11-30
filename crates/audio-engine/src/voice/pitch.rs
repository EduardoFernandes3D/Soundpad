//! YIN pitch detection (de Cheveigné & Kawahara, 2002), tuned for singing and speech.
//!
//! Runs on a 2× decimated copy of the mic to keep the cost low: at 48 kHz that is a
//! 512-sample window at 24 kHz every 5.3 ms.

/// Lowest and highest pitch we look for (a low bass voice to a high soprano).
pub const MIN_HZ: f32 = 70.0;
pub const MAX_HZ: f32 = 1000.0;

pub struct PitchDetector {
    rate: f32,
    window: usize,
    diff: Vec<f32>,
    threshold: f32,
}

impl PitchDetector {
    /// `rate` is the rate of the samples passed to `detect`.
    pub fn new(rate: u32, window: usize) -> Self {
        Self {
            rate: rate as f32,
            window,
            diff: vec![0.0; window / 2 + 1],
            threshold: 0.15,
        }
    }

    /// Lowest normalised difference of the last `detect` (0 = perfectly periodic).
    #[cfg(test)]
    pub fn last_clarity(&self) -> f32 {
        self.diff[2..].iter().copied().fold(f32::MAX, f32::min)
    }

    pub fn window(&self) -> usize {
        self.window
    }

    /// Returns the pitch in Hz of the last `window` samples, or `None` for silence,
    /// breath or noise. `frame.len()` must be at least `window`.
    pub fn detect(&mut self, frame: &[f32]) -> Option<f32> {
        let w = self.window / 2;
        let x = &frame[frame.len() - self.window..];
        let min_lag = (self.rate / MAX_HZ).floor().max(2.0) as usize;
        let max_lag = ((self.rate / MIN_HZ).ceil() as usize).min(w - 1);

        // Too quiet to be a voice.
        let energy: f32 = x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32;
        if energy < 1e-6 {
            return None;
        }

        // Difference function and its cumulative mean normalised form.
        self.diff[0] = 1.0;
        let mut running = 0.0;
        for tau in 1..=max_lag {
            let mut d = 0.0;
            for j in 0..w {
                let delta = x[j] - x[j + tau];
                d += delta * delta;
            }
            running += d;
            self.diff[tau] = if running > 0.0 {
                d * tau as f32 / running
            } else {
                1.0
            };
        }

        // First dip below the threshold, then walk down to its local minimum.
        let mut tau = min_lag;
        while tau < max_lag {
            if self.diff[tau] < self.threshold {
                while tau + 1 < max_lag && self.diff[tau + 1] < self.diff[tau] {
                    tau += 1;
                }
                break;
            }
            tau += 1;
        }
        if tau >= max_lag || self.diff[tau] >= self.threshold {
            return None;
        }

        // Parabolic interpolation for sub-sample accuracy.
        let better = if tau > 1 && tau + 1 < max_lag {
            let (a, b, c) = (self.diff[tau - 1], self.diff[tau], self.diff[tau + 1]);
            let denom = a + c - 2.0 * b;
            if denom.abs() > 1e-9 {
                tau as f32 + 0.5 * (a - c) / denom
            } else {
                tau as f32
            }
        } else {
            tau as f32
        };
        Some(self.rate / better)
    }
}

/// Hz → MIDI note number (A4 = 440 Hz = 69), fractional.
pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

pub fn midi_to_hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice_like(freq: f32, rate: f32, n: usize) -> Vec<f32> {
        // A few harmonics, like a sung vowel.
        (0..n)
            .map(|i| {
                let t = i as f32 / rate;
                let w = std::f32::consts::TAU * freq * t;
                0.5 * w.sin() + 0.25 * (2.0 * w).sin() + 0.12 * (3.0 * w).sin()
            })
            .collect()
    }

    #[test]
    fn finds_sung_notes() {
        let mut d = PitchDetector::new(24_000, 1024);
        for f in [72.0, 82.4, 110.0, 196.0, 220.0, 440.0, 659.3, 950.0] {
            let x = voice_like(f, 24_000.0, 1024);
            let got = d.detect(&x).unwrap_or(0.0);
            let cents = 1200.0 * (got / f).log2();
            assert!(cents.abs() < 10.0, "{f} Hz detected as {got} Hz");
        }
    }

    #[test]
    fn ignores_silence_and_noise() {
        let mut d = PitchDetector::new(24_000, 1024);
        assert_eq!(d.detect(&vec![0.0; 1024]), None);
        // Deterministic white-ish noise.
        let mut seed = 12345u32;
        let noise: Vec<f32> = (0..1024)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (seed >> 16) as f32 / 32768.0 - 1.0
            })
            .collect();
        assert_eq!(d.detect(&noise), None);
    }

    #[test]
    fn midi_conversions() {
        assert!((hz_to_midi(440.0) - 69.0).abs() < 1e-4);
        assert!((hz_to_midi(220.0) - 57.0).abs() < 1e-4);
        assert!((midi_to_hz(60.0) - 261.63).abs() < 0.01);
    }
}
