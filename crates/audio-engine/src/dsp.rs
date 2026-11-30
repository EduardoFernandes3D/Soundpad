//! Small, allocation-free DSP helpers that run inside the audio callbacks.

use std::sync::atomic::{AtomicU32, Ordering};

/// An `f32` that can be shared between the UI thread and audio callbacks.
#[derive(Debug, Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(value: f32) -> Self {
        Self(AtomicU32::new(value.to_bits()))
    }

    pub fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub fn store(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }

    /// Stores `value` only if it is larger than the current one (peak hold).
    pub fn fetch_max(&self, value: f32) {
        let mut current = self.0.load(Ordering::Relaxed);
        while value > f32::from_bits(current) {
            match self.0.compare_exchange_weak(
                current,
                value.to_bits(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(actual) => current = actual,
            }
        }
    }

    /// Returns the current value and resets it to zero.
    pub fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0f32.to_bits(), Ordering::Relaxed))
    }
}

/// Peak and RMS meter. The audio thread records blocks; the UI thread reads and
/// resets the peak, so each UI frame shows the loudest sample since the last one.
#[derive(Debug, Default)]
pub struct Meter {
    peak: AtomicF32,
    rms: AtomicF32,
}

impl Meter {
    pub fn record(&self, block: &[f32]) {
        if block.is_empty() {
            return;
        }
        let mut peak = 0f32;
        let mut sum = 0f32;
        for &s in block {
            peak = peak.max(s.abs());
            sum += s * s;
        }
        self.peak.fetch_max(peak);
        self.rms.store((sum / block.len() as f32).sqrt());
    }

    /// Peak since the last call, plus the RMS of the latest block (both linear, 0..=1+).
    pub fn read(&self) -> (f32, f32) {
        (self.peak.take(), self.rms.load())
    }
}

/// Converts a linear amplitude to dBFS, clamped at -96 dB for silence.
pub fn to_db(linear: f32) -> f32 {
    if linear <= 0.000_016 {
        -96.0
    } else {
        20.0 * linear.log10()
    }
}

/// One-pole smoothing for gain changes, so moving a slider never clicks.
#[derive(Debug, Clone, Copy)]
pub struct SmoothedGain {
    current: f32,
    coeff: f32,
}

impl SmoothedGain {
    /// `time_ms` is roughly how long a change takes to settle.
    pub fn new(initial: f32, sample_rate: u32, time_ms: f32) -> Self {
        let samples = (sample_rate as f32 * time_ms / 1000.0).max(1.0);
        Self {
            current: initial,
            coeff: (-1.0 / samples).exp(),
        }
    }

    #[inline]
    pub fn next(&mut self, target: f32) -> f32 {
        self.current = target + (self.current - target) * self.coeff;
        self.current
    }
}

/// Mixes interleaved frames down to mono by averaging the channels.
pub fn downmix_into(interleaved: &[f32], channels: usize, out: &mut Vec<f32>) {
    out.clear();
    if channels <= 1 {
        out.extend_from_slice(interleaved);
        return;
    }
    let scale = 1.0 / channels as f32;
    out.extend(
        interleaved
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() * scale),
    );
}

/// Linear-interpolating resampler that also corrects clock drift.
///
/// The mic and the output devices run on separate clocks, so the buffer between them
/// slowly fills up or drains. Every block, `set_fill` nudges the playback speed
/// (at most ±0.5%, inaudible) to keep the buffer near its target, which keeps latency
/// steady instead of growing until something overflows.
#[derive(Debug, Clone)]
pub struct DriftResampler {
    nominal_ratio: f64,
    ratio: f64,
    pos: f64,
    prev: f32,
    next: f32,
    target_fill: f64,
    smoothed_fill: f64,
    primed: bool,
}

impl DriftResampler {
    const MAX_CORRECTION: f64 = 0.005;
    const GAIN: f64 = 0.002;

    pub fn new(in_rate: u32, out_rate: u32, target_fill_frames: usize) -> Self {
        let nominal_ratio = in_rate as f64 / out_rate as f64;
        Self {
            nominal_ratio,
            ratio: nominal_ratio,
            pos: 1.0,
            prev: 0.0,
            next: 0.0,
            target_fill: target_fill_frames.max(1) as f64,
            smoothed_fill: target_fill_frames as f64,
            primed: false,
        }
    }

    /// Forgets the interpolation state and drift estimate (keeps the rates and target).
    pub fn reset(&mut self) {
        self.ratio = self.nominal_ratio;
        self.pos = 1.0;
        self.prev = 0.0;
        self.next = 0.0;
        self.smoothed_fill = self.target_fill;
        self.primed = false;
    }

    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    pub fn target_fill(&self) -> usize {
        self.target_fill as usize
    }

    /// Changes how many input frames the buffer should hold, e.g. when a device turns
    /// out to deliver audio in bigger chunks than expected.
    pub fn set_target_fill(&mut self, frames: usize) {
        self.target_fill = frames.max(1) as f64;
    }

    /// Input frames consumed per output frame at nominal speed.
    pub fn nominal_ratio(&self) -> f64 {
        self.nominal_ratio
    }

    /// Tell the resampler how many input frames are waiting in the buffer.
    pub fn set_fill(&mut self, fill: usize) {
        let fill = fill as f64;
        if !self.primed {
            self.smoothed_fill = fill;
            self.primed = true;
        } else {
            self.smoothed_fill += (fill - self.smoothed_fill) * 0.05;
        }
        let error = (self.smoothed_fill - self.target_fill) / self.target_fill;
        let correction = (error * Self::GAIN).clamp(-Self::MAX_CORRECTION, Self::MAX_CORRECTION);
        self.ratio = self.nominal_ratio * (1.0 + correction);
    }

    /// Fills `out` by pulling input samples from `pull`. `pull` returns `None` when the
    /// buffer is empty; the result is then silence, and the number of missing samples
    /// is returned so the caller can count underruns.
    pub fn process(&mut self, out: &mut [f32], mut pull: impl FnMut() -> Option<f32>) -> usize {
        let mut missing = 0;
        for sample in out.iter_mut() {
            while self.pos >= 1.0 {
                self.prev = self.next;
                self.next = match pull() {
                    Some(s) => s,
                    None => {
                        missing += 1;
                        0.0
                    }
                };
                self.pos -= 1.0;
            }
            *sample = self.prev + (self.next - self.prev) * self.pos as f32;
            self.pos += self.ratio;
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_f32_peak_hold_and_take() {
        let a = AtomicF32::new(0.0);
        a.fetch_max(0.5);
        a.fetch_max(0.2);
        assert_eq!(a.load(), 0.5);
        assert_eq!(a.take(), 0.5);
        assert_eq!(a.load(), 0.0);
    }

    #[test]
    fn meter_reports_peak_and_rms() {
        let m = Meter::default();
        m.record(&[0.5, -0.5, 0.5, -0.5]);
        let (peak, rms) = m.read();
        assert!((peak - 0.5).abs() < 1e-6);
        assert!((rms - 0.5).abs() < 1e-6);
        // Peak resets after reading, RMS keeps the last block.
        let (peak, _) = m.read();
        assert_eq!(peak, 0.0);
    }

    #[test]
    fn db_conversion() {
        assert!((to_db(1.0)).abs() < 1e-6);
        assert!((to_db(0.5) + 6.02).abs() < 0.01);
        assert_eq!(to_db(0.0), -96.0);
    }

    #[test]
    fn downmix_averages_channels() {
        let mut out = Vec::new();
        downmix_into(&[1.0, 0.0, 0.5, 0.5], 2, &mut out);
        assert_eq!(out, vec![0.5, 0.5]);
        downmix_into(&[0.1, 0.2], 1, &mut out);
        assert_eq!(out, vec![0.1, 0.2]);
    }

    #[test]
    fn smoothed_gain_converges_without_jumping() {
        let mut g = SmoothedGain::new(0.0, 48_000, 10.0);
        let first = g.next(1.0);
        assert!(
            first > 0.0 && first < 0.01,
            "first step should be tiny, got {first}"
        );
        let mut last = first;
        for _ in 0..48_000 {
            last = g.next(1.0);
        }
        assert!((last - 1.0).abs() < 1e-4);
    }

    #[test]
    fn resampler_same_rate_passes_signal_through() {
        let mut r = DriftResampler::new(48_000, 48_000, 480);
        let input: Vec<f32> = (0..100).map(|i| i as f32).collect();
        let mut it = input.iter().copied();
        let mut out = vec![0.0; 50];
        let missing = r.process(&mut out, || it.next());
        assert_eq!(missing, 0);
        // One sample of delay from the interpolation window.
        assert_eq!(out[1], 0.0);
        assert_eq!(out[10], 9.0);
    }

    #[test]
    fn resampler_converts_rates() {
        // 44.1 kHz in, 48 kHz out: 441 input frames become ~480 output frames.
        let mut r = DriftResampler::new(44_100, 48_000, 441);
        let mut pulled = 0usize;
        let mut out = vec![0.0; 480];
        r.process(&mut out, || {
            pulled += 1;
            Some(0.25)
        });
        assert!((440..=443).contains(&pulled), "pulled {pulled}");
        assert!(out[10..].iter().all(|&s| (s - 0.25).abs() < 1e-6));
    }

    #[test]
    fn resampler_counts_underruns_as_silence() {
        let mut r = DriftResampler::new(48_000, 48_000, 480);
        let mut out = vec![1.0; 16];
        let missing = r.process(&mut out, || None);
        assert_eq!(missing, 16);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn drift_correction_speeds_up_when_buffer_is_too_full() {
        let mut r = DriftResampler::new(48_000, 48_000, 480);
        r.set_fill(480);
        assert!((r.ratio() - 1.0).abs() < 1e-9);
        for _ in 0..200 {
            r.set_fill(960);
        }
        assert!(r.ratio() > 1.0 && r.ratio() <= 1.005 + 1e-9);
        for _ in 0..400 {
            r.set_fill(0);
        }
        assert!(r.ratio() < 1.0 && r.ratio() >= 0.995 - 1e-9);
    }
}
