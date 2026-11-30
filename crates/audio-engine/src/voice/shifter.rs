//! Real-time pitch shifter: two crossfaded read heads gliding through a short delay
//! line. Cheap, with about half a grain of latency; the grain follows the voice's
//! period, which keeps the usual "phasey" artefacts of this method low on voice.

pub struct PitchShifter {
    buf: Vec<f32>,
    write: usize,
    /// Delay of head A in samples; head B is half a grain behind.
    delay: f32,
    grain: f32,
    next_grain: f32,
    min_grain: f32,
    max_grain: f32,
}

impl PitchShifter {
    pub fn new(rate: u32) -> Self {
        let min_grain = rate as f32 * 0.010; // 10 ms
        let max_grain = rate as f32 * 0.030; // 30 ms
        let size = (max_grain as usize * 4).next_power_of_two();
        Self {
            buf: vec![0.0; size],
            write: 0,
            delay: min_grain,
            grain: min_grain * 1.5,
            next_grain: min_grain * 1.5,
            min_grain,
            max_grain,
        }
    }

    /// Average delay this adds, in samples.
    pub fn latency(&self) -> f32 {
        self.grain / 2.0
    }

    /// Fits the grain to an even number of the voice's periods (applied at the next
    /// wrap). The second head runs half a grain behind, so this keeps both heads in
    /// phase; otherwise they partly cancel and the voice "wobbles".
    pub fn set_period(&mut self, period_samples: Option<f32>) {
        if let Some(p) = period_samples.filter(|p| *p > 1.0) {
            let two = 2.0 * p;
            let mut g = two * (self.min_grain / two).ceil().max(1.0);
            if g > self.max_grain {
                // Very low voices: one pair of periods even if it is long.
                g = two.max(self.min_grain).min(self.max_grain * 1.5);
            }
            self.next_grain = g;
        }
    }

    #[inline]
    fn read(&self, delay: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let pos = self.write as f32 - delay;
        let pos = pos.rem_euclid(self.buf.len() as f32);
        let i = pos as usize;
        let frac = pos - i as f32;
        let a = self.buf[i & mask];
        let b = self.buf[(i + 1) & mask];
        a + (b - a) * frac
    }

    /// Shifts one sample by `ratio` (2.0 = an octave up).
    #[inline]
    pub fn process(&mut self, input: f32, ratio: f32) -> f32 {
        let mask = self.buf.len() - 1;
        self.buf[self.write & mask] = input;

        // When the pitch barely moves the heads rarely wrap, so slide the grain toward
        // its new size instead of waiting (slowly, so head B's tiny glide is inaudible).
        let diff = self.next_grain - self.grain;
        if diff.abs() > 0.01 {
            self.grain += diff.clamp(-0.02, 0.02);
        }

        // Delay changes by (1 - ratio) per sample: shrinking delay reads faster (higher).
        self.delay += 1.0 - ratio;
        if self.delay < 1.0 {
            self.grain = self.next_grain;
            self.delay += self.grain;
        } else if self.delay >= self.grain + 1.0 {
            self.grain = self.next_grain;
            self.delay -= self.grain;
            if self.delay >= self.grain + 1.0 {
                self.delay = 1.0;
            }
        }
        let delay_b = {
            let d = self.delay + self.grain / 2.0;
            if d >= self.grain + 1.0 {
                d - self.grain
            } else {
                d
            }
        };

        // Triangular window: a head fades out as it nears either end of the grain.
        let phase_a = (self.delay - 1.0) / self.grain;
        let phase_b = (delay_b - 1.0) / self.grain;
        let wa = 1.0 - (2.0 * phase_a - 1.0).abs();
        let wb = 1.0 - (2.0 * phase_b - 1.0).abs();
        let out = (self.read(self.delay) * wa + self.read(delay_b) * wb) / (wa + wb).max(1e-3);

        self.write = (self.write + 1) & mask;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::pitch::PitchDetector;

    fn shifted_pitch(freq: f32, ratio: f32) -> f32 {
        let rate = 48_000u32;
        let mut s = PitchShifter::new(rate);
        s.set_period(Some(rate as f32 / freq));
        let out: Vec<f32> = (0..rate as usize / 2)
            .map(|i| {
                let x = 0.5 * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin();
                s.process(x, ratio)
            })
            .collect();
        // Detect on the tail, decimated to 24 kHz like the real chain.
        let tail: Vec<f32> = out[out.len() - 2048..].iter().step_by(2).copied().collect();
        let mut d = PitchDetector::new(24_000, 1024);
        let got = d.detect(&tail).unwrap_or(0.0);
        // No level wobble: both grain heads stay in phase with the voice.
        let rms: Vec<f32> = out[out.len() - 2048..]
            .chunks(128)
            .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / 128.0).sqrt())
            .collect();
        let (lo, hi) = rms
            .iter()
            .fold((f32::MAX, 0f32), |(lo, hi), &r| (lo.min(r), hi.max(r)));
        assert!(hi / lo < 1.5, "{freq} × {ratio}: level wobbles {lo}..{hi}");
        got
    }

    #[test]
    fn shifts_up_and_down() {
        for (f, ratio) in [
            (220.0, 1.0),
            (220.0, 1.122),
            (220.0, 0.891),
            (150.0, 1.5),
            (300.0, 0.75),
        ] {
            let got = shifted_pitch(f, ratio);
            let want = f * ratio;
            let cents = 1200.0 * (got / want).log2();
            assert!(
                cents.abs() < 25.0,
                "{f} Hz × {ratio}: got {got}, want {want}"
            );
        }
    }

    #[test]
    fn latency_stays_small() {
        let s = PitchShifter::new(48_000);
        assert!(s.latency() / 48.0 < 16.0, "{} ms", s.latency() / 48.0);
    }
}
