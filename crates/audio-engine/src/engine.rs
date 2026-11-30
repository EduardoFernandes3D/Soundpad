//! The live audio path: mic in, virtual cable out, optional headphone monitor.
//!
//! ```text
//!  mic ──► downmix ► mic gain ► meter ► voice fx ─┬─► ring ► resample ─┐
//!                                                 │          sounds ──┴► master ► CABLE Input ──► Discord
//!                                                 └─► ring ► resample ─┐ (only with "Me ouvir no fone")
//!                                                 sounds ──┴► monitor ► headphones
//! ```
//!
//! Sounds played "no microfone" go to both outputs; "só no meu fone" only to the
//! headphones.
//!
//! Each output owns its own ring buffer and drift-correcting resampler, so the three
//! devices can run at different sample rates and on different clocks. Volumes and the
//! monitor switch are atomics: changing them never rebuilds a stream.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};

use std::time::Instant;

use crate::devices::{find_device, Direction};
use crate::dsp::{downmix_into, AtomicF32, DriftResampler, Meter, SmoothedGain};
use crate::mixer::{Mixer, MixerCommand, PlayCommand, Route};
use crate::sounds::DecodedSound;
use crate::voice::{PitchFrame, VoiceParams, VoiceProcessor, VoiceSettings};

/// Room for about five seconds of live pitch graph points (one every 5 ms).
const PITCH_QUEUE: usize = 1024;

/// Room for commands between two audio callbacks.
const COMMAND_QUEUE: usize = 256;

/// Buffer between mic and each output. Small keeps latency low; too small crackles.
const DEFAULT_BUFFER_MS: f32 = 10.0;
/// Callback size we ask for (~5 ms at 48 kHz). WASAPI shared mode may ignore it.
const PREFERRED_PERIOD_FRAMES: u32 = 240;

/// Which devices to open. `None` for the mic or headphones means the system default;
/// `None` for the cable means "no cable": the app still runs so you can test the mic.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceSelection {
    pub input: Option<String>,
    pub cable: Option<String>,
    pub monitor: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("dispositivo não encontrado: {0}")]
    DeviceNotFound(String),
    #[error("nenhum microfone encontrado")]
    NoInput,
    #[error("nenhuma saída de áudio encontrada")]
    NoOutput,
    #[error("formato de áudio não suportado: {0}")]
    UnsupportedFormat(String),
    #[error("{context}: {source}")]
    Cpal {
        context: &'static str,
        #[source]
        source: cpal::Error,
    },
}

fn cpal_err(context: &'static str) -> impl FnOnce(cpal::Error) -> EngineError {
    move |source| EngineError::Cpal { context, source }
}

/// State shared between the UI side and the audio callbacks.
#[derive(Debug)]
pub struct Shared {
    pub mic_gain: AtomicF32,
    pub master_volume: AtomicF32,
    pub monitor_volume: AtomicF32,
    pub monitor_enabled: AtomicBool,
    pub mic_meter: Meter,
    pub cable_meter: Meter,
    /// Voice effect settings, read by the mic callback.
    pub voice: Arc<VoiceParams>,
    /// Extra delay of the voice effect, in microseconds.
    voice_latency_us: AtomicU32,
    in_rate: AtomicU32,
    in_period: AtomicU32,
    cable_rate: AtomicU32,
    cable_period: AtomicU32,
    cable_fill: AtomicU32,
    monitor_rate: AtomicU32,
    monitor_period: AtomicU32,
    monitor_fill: AtomicU32,
    underruns: AtomicU64,
    overruns: AtomicU64,
    last_error: Mutex<Option<String>>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            mic_gain: AtomicF32::new(1.0),
            master_volume: AtomicF32::new(1.0),
            monitor_volume: AtomicF32::new(1.0),
            monitor_enabled: AtomicBool::new(false),
            mic_meter: Meter::default(),
            cable_meter: Meter::default(),
            voice: Arc::new(VoiceParams::default()),
            voice_latency_us: AtomicU32::new(0),
            in_rate: AtomicU32::new(0),
            in_period: AtomicU32::new(0),
            cable_rate: AtomicU32::new(0),
            cable_period: AtomicU32::new(0),
            cable_fill: AtomicU32::new(0),
            monitor_rate: AtomicU32::new(0),
            monitor_period: AtomicU32::new(0),
            monitor_fill: AtomicU32::new(0),
            underruns: AtomicU64::new(0),
            overruns: AtomicU64::new(0),
            last_error: Mutex::new(None),
        }
    }
}

impl Shared {
    fn set_error(&self, message: String) {
        if let Ok(mut e) = self.last_error.lock() {
            *e = Some(message);
        }
    }
}

/// What the UI shows: meters, the latency estimate and anything that went wrong.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub running: bool,
    pub cable_connected: bool,
    pub monitor_enabled: bool,
    /// Peak since the last status read, linear 0..1.
    pub mic_peak: f32,
    pub mic_rms: f32,
    pub cable_peak: f32,
    /// Mic callback + buffer + cable callback, in milliseconds. Excludes driver latency.
    pub latency_ms: f32,
    pub monitor_latency_ms: f32,
    /// Part of the latency added by the voice effect (0 while it is off).
    pub voice_latency_ms: f32,
    pub sample_rate: u32,
    pub underruns: u64,
    pub overruns: u64,
    pub error: Option<String>,
    pub playing: Vec<PlayingSound>,
    /// Pitch graph points since the last status read.
    pub pitch: Vec<PitchFrame>,
}

/// A sound that is playing right now, for the "tocando 0:02" label and progress bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingSound {
    pub sound_key: u64,
    pub route: Route,
    pub elapsed_ms: u32,
    pub duration_ms: u32,
}

/// How to play a sound: its volume, trim and destination.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayOptions {
    pub volume: f32,
    pub start_ms: u32,
    /// `None` = to the end of the file.
    pub end_ms: Option<u32>,
    pub route: Route,
}

#[derive(Debug, Clone)]
struct Playback {
    sound_key: u64,
    route: Route,
    started: Instant,
    duration_ms: u32,
}

struct Running {
    _input: cpal::Stream,
    cable: Option<cpal::Stream>,
    _monitor: Option<cpal::Stream>,
}

/// Owns the streams. Dropping it (or calling `stop`) closes every device.
pub struct AudioEngine {
    shared: Arc<Shared>,
    running: Option<Running>,
    buffer_ms: f32,
    cable_commands: Option<HeapProd<MixerCommand>>,
    monitor_commands: Option<HeapProd<MixerCommand>>,
    playbacks: Vec<Playback>,
    pitch_frames: Option<HeapCons<PitchFrame>>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared::default()),
            running: None,
            buffer_ms: DEFAULT_BUFFER_MS,
            cable_commands: None,
            monitor_commands: None,
            playbacks: Vec::new(),
            pitch_frames: None,
        }
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn set_mic_gain(&self, gain: f32) {
        self.shared.mic_gain.store(gain.clamp(0.0, 4.0));
    }

    pub fn set_master_volume(&self, volume: f32) {
        self.shared.master_volume.store(volume.clamp(0.0, 2.0));
    }

    pub fn set_monitor_volume(&self, volume: f32) {
        self.shared.monitor_volume.store(volume.clamp(0.0, 2.0));
    }

    pub fn set_monitor_enabled(&self, enabled: bool) {
        self.shared
            .monitor_enabled
            .store(enabled, Ordering::Relaxed);
    }

    /// Applies "Processamento de voz" settings live, without restarting audio.
    pub fn set_voice(&self, settings: &VoiceSettings) {
        self.shared.voice.set(settings);
    }

    pub fn voice(&self) -> VoiceSettings {
        self.shared.voice.get()
    }

    /// Time spent on each note (C..B) since the last clear, for "Detectar pela música".
    pub fn pitch_histogram(&self) -> [f32; 12] {
        self.shared.voice.histogram()
    }

    pub fn clear_pitch_histogram(&self) {
        self.shared.voice.clear_histogram()
    }

    pub fn stop(&mut self) {
        self.running = None;
        self.pitch_frames = None;
        self.cable_commands = None;
        self.monitor_commands = None;
        self.playbacks.clear();
        for a in [
            &self.shared.in_rate,
            &self.shared.cable_rate,
            &self.shared.monitor_rate,
        ] {
            a.store(0, Ordering::Relaxed);
        }
    }

    /// Opens the devices and starts audio. Restarting with new devices is just `start` again.
    pub fn start(&mut self, selection: &DeviceSelection) -> Result<(), EngineError> {
        self.stop();
        if let Ok(mut e) = self.shared.last_error.lock() {
            *e = None;
        }

        let input_device = open(selection.input.as_deref(), Direction::Input)?;
        let input_config = input_device
            .default_input_config()
            .map_err(cpal_err("ao ler o formato do microfone"))?;
        let in_rate = input_config.sample_rate();
        let buffer_frames = ((in_rate as f32 * self.buffer_ms / 1000.0) as usize).max(64);

        // One ring per output; capacity leaves room for a slow output to catch up.
        let capacity = buffer_frames * 8 + 4096;
        let (cable_prod, cable_cons) = HeapRb::<f32>::new(capacity).split();
        let (monitor_prod, monitor_cons) = HeapRb::<f32>::new(capacity).split();
        let (cable_cmd_tx, cable_cmd_rx) = HeapRb::<MixerCommand>::new(COMMAND_QUEUE).split();
        let (monitor_cmd_tx, monitor_cmd_rx) = HeapRb::<MixerCommand>::new(COMMAND_QUEUE).split();

        let cable = match selection.cable.as_deref() {
            Some(id) => {
                let device = open(Some(id), Direction::Output)?;
                Some(build_output(
                    &device,
                    OutputRole::Cable,
                    cable_cons,
                    cable_cmd_rx,
                    in_rate,
                    buffer_frames,
                    self.shared.clone(),
                )?)
            }
            None => None,
        };

        let monitor_device = open(selection.monitor.as_deref(), Direction::Output)?;
        let monitor = build_output(
            &monitor_device,
            OutputRole::Monitor,
            monitor_cons,
            monitor_cmd_rx,
            in_rate,
            buffer_frames,
            self.shared.clone(),
        )?;

        let (pitch_tx, pitch_rx) = HeapRb::<PitchFrame>::new(PITCH_QUEUE).split();
        let input = build_input(
            &input_device,
            input_config.sample_format(),
            input_config.into(),
            Outputs {
                cable: cable.is_some().then_some(cable_prod),
                monitor: monitor_prod,
                pitch: pitch_tx,
            },
            buffer_frames,
            self.shared.clone(),
        )?;

        input.play().map_err(cpal_err("ao iniciar o microfone"))?;
        if let Some(s) = &cable {
            s.play().map_err(cpal_err("ao iniciar o cabo virtual"))?;
        }
        monitor.play().map_err(cpal_err("ao iniciar o fone"))?;

        log::info!(
            "audio started: mic {} Hz, buffer {} frames, cable {}",
            in_rate,
            buffer_frames,
            cable.is_some()
        );

        self.cable_commands = cable.is_some().then_some(cable_cmd_tx);
        self.monitor_commands = Some(monitor_cmd_tx);
        self.pitch_frames = Some(pitch_rx);
        self.running = Some(Running {
            _input: input,
            cable,
            _monitor: Some(monitor),
        });
        Ok(())
    }

    fn send(&mut self, route: Route, command: MixerCommand) {
        let targets: [Option<&mut HeapProd<MixerCommand>>; 2] = match route {
            Route::Mic => [self.cable_commands.as_mut(), self.monitor_commands.as_mut()],
            Route::HeadphonesOnly => [None, self.monitor_commands.as_mut()],
        };
        for tx in targets.into_iter().flatten() {
            if tx.try_push(command.clone()).is_err() {
                log::warn!("mixer queue full, dropped a command");
            }
        }
    }

    /// Starts a sound. Several plays of the same sound overlap; the caller decides
    /// whether a second press restarts or stops instead (see `is_playing`).
    pub fn play(&mut self, sound_key: u64, sound: &DecodedSound, options: PlayOptions) {
        let rate = sound.sample_rate as u64;
        let len = sound.samples.len();
        let to_index = |ms: u32| ((ms as u64 * rate / 1000) as usize).min(len);
        let start = to_index(options.start_ms);
        let end = options.end_ms.map(to_index).unwrap_or(len).max(start);
        let duration_ms = ((end - start) as u64 * 1000 / rate.max(1)) as u32;
        if duration_ms == 0 {
            return;
        }
        let command = MixerCommand::Play(PlayCommand {
            sound_key,
            samples: sound.samples.clone(),
            sample_rate: sound.sample_rate,
            start,
            end,
            volume: options.volume.clamp(0.0, 2.0),
        });
        self.send(options.route, command);
        self.prune();
        self.playbacks.push(Playback {
            sound_key,
            route: options.route,
            started: Instant::now(),
            duration_ms,
        });
    }

    pub fn stop_sound(&mut self, sound_key: u64) {
        self.send(Route::Mic, MixerCommand::Stop { sound_key });
        self.playbacks.retain(|p| p.sound_key != sound_key);
    }

    /// "Parar tudo".
    pub fn stop_all(&mut self) {
        self.send(Route::Mic, MixerCommand::StopAll);
        self.playbacks.clear();
    }

    /// Live volume change for a sound that is playing (editor slider while testing).
    pub fn set_sound_volume(&mut self, sound_key: u64, volume: f32) {
        let volume = volume.clamp(0.0, 2.0);
        self.send(Route::Mic, MixerCommand::SetVolume { sound_key, volume });
    }

    pub fn is_playing(&mut self, sound_key: u64) -> bool {
        self.prune();
        self.playbacks.iter().any(|p| p.sound_key == sound_key)
    }

    fn prune(&mut self) {
        self.playbacks
            .retain(|p| p.started.elapsed().as_millis() < p.duration_ms as u128);
    }

    pub fn playing(&mut self) -> Vec<PlayingSound> {
        self.prune();
        self.playbacks
            .iter()
            .map(|p| PlayingSound {
                sound_key: p.sound_key,
                route: p.route,
                elapsed_ms: p.started.elapsed().as_millis() as u32,
                duration_ms: p.duration_ms,
            })
            .collect()
    }

    /// Reads the meters (resetting their peaks) and the latency estimate.
    pub fn status(&mut self) -> EngineStatus {
        let playing = self.playing();
        let pitch = self
            .pitch_frames
            .as_mut()
            .map(|rx| rx.pop_iter().collect())
            .unwrap_or_default();
        let s = &self.shared;
        let (mic_peak, mic_rms) = s.mic_meter.read();
        let (cable_peak, _) = s.cable_meter.read();
        let in_rate = s.in_rate.load(Ordering::Relaxed);
        let ms = |frames: u32, rate: u32| {
            if rate == 0 {
                0.0
            } else {
                frames as f32 * 1000.0 / rate as f32
            }
        };
        let voice_latency_ms = s.voice_latency_us.load(Ordering::Relaxed) as f32 / 1000.0;
        let in_ms = ms(s.in_period.load(Ordering::Relaxed), in_rate) + voice_latency_ms;
        let latency_ms = in_ms
            + ms(s.cable_fill.load(Ordering::Relaxed), in_rate)
            + ms(
                s.cable_period.load(Ordering::Relaxed),
                s.cable_rate.load(Ordering::Relaxed),
            );
        let monitor_latency_ms = in_ms
            + ms(s.monitor_fill.load(Ordering::Relaxed), in_rate)
            + ms(
                s.monitor_period.load(Ordering::Relaxed),
                s.monitor_rate.load(Ordering::Relaxed),
            );
        EngineStatus {
            running: self.running.is_some(),
            cable_connected: self.running.as_ref().is_some_and(|r| r.cable.is_some()),
            monitor_enabled: s.monitor_enabled.load(Ordering::Relaxed),
            mic_peak,
            mic_rms,
            cable_peak,
            latency_ms,
            monitor_latency_ms,
            voice_latency_ms,
            sample_rate: in_rate,
            underruns: s.underruns.load(Ordering::Relaxed),
            overruns: s.overruns.load(Ordering::Relaxed),
            error: s.last_error.lock().ok().and_then(|e| e.clone()),
            playing,
            pitch,
        }
    }
}

fn open(id: Option<&str>, direction: Direction) -> Result<cpal::Device, EngineError> {
    use cpal::traits::HostTrait;
    match id {
        Some(id) => {
            find_device(id, direction).ok_or_else(|| EngineError::DeviceNotFound(id.into()))
        }
        None => {
            let host = cpal::default_host();
            match direction {
                Direction::Input => host.default_input_device().ok_or(EngineError::NoInput),
                Direction::Output => host.default_output_device().ok_or(EngineError::NoOutput),
            }
        }
    }
}

/// Picks a callback size near `PREFERRED_PERIOD_FRAMES` when the device reports a range.
fn with_small_buffer(
    mut config: StreamConfig,
    supported: &cpal::SupportedBufferSize,
) -> StreamConfig {
    if let cpal::SupportedBufferSize::Range { min, max } = *supported {
        config.buffer_size = cpal::BufferSize::Fixed(PREFERRED_PERIOD_FRAMES.clamp(min, max));
    }
    config
}

// ── input ────────────────────────────────────────────────────────────────────

struct InputState {
    cable: Option<HeapProd<f32>>,
    monitor: HeapProd<f32>,
    channels: usize,
    mono: Vec<f32>,
    gain: SmoothedGain,
    voice: Option<VoiceProcessor>,
    max_fill: usize,
    shared: Arc<Shared>,
}

/// Where the mic callback sends its audio.
struct Outputs {
    cable: Option<HeapProd<f32>>,
    monitor: HeapProd<f32>,
    pitch: HeapProd<PitchFrame>,
}

impl InputState {
    fn process(&mut self, interleaved: &[f32]) {
        let s = &self.shared;
        downmix_into(interleaved, self.channels, &mut self.mono);
        let target_gain = s.mic_gain.load();
        for x in self.mono.iter_mut() {
            *x *= self.gain.next(target_gain);
        }
        // The meter shows your real voice; the effect comes after it.
        s.mic_meter.record(&self.mono);
        if let Some(voice) = self.voice.as_mut() {
            voice.process(&mut self.mono);
            s.voice_latency_us
                .store((voice.latency_ms() * 1000.0) as u32, Ordering::Relaxed);
        }
        s.in_period.store(self.mono.len() as u32, Ordering::Relaxed);

        let max_fill = self.max_fill.max(self.mono.len() * 8);
        if let Some(cable) = self.cable.as_mut() {
            push_bounded(cable, &self.mono, max_fill, &s.overruns);
        }
        // The monitor ring only fills while "Me ouvir no fone" is on, so turning it on
        // never plays stale audio from minutes ago.
        if s.monitor_enabled.load(Ordering::Relaxed) {
            push_bounded(&mut self.monitor, &self.mono, max_fill, &s.overruns);
        }
    }
}

/// Pushes a block, dropping it if the output has stalled and the buffer is already
/// far beyond its target (prevents latency from piling up after a hiccup).
fn push_bounded(prod: &mut HeapProd<f32>, block: &[f32], max_fill: usize, overruns: &AtomicU64) {
    if prod.occupied_len() + block.len() > max_fill {
        overruns.fetch_add(1, Ordering::Relaxed);
        return;
    }
    prod.push_slice(block);
}

fn build_input(
    device: &cpal::Device,
    format: SampleFormat,
    config: StreamConfig,
    outputs: Outputs,
    buffer_frames: usize,
    shared: Arc<Shared>,
) -> Result<cpal::Stream, EngineError> {
    shared.in_rate.store(config.sample_rate, Ordering::Relaxed);
    let state = InputState {
        cable: outputs.cable,
        monitor: outputs.monitor,
        channels: config.channels as usize,
        mono: Vec::with_capacity(8192),
        gain: SmoothedGain::new(shared.mic_gain.load(), config.sample_rate, 20.0),
        voice: Some(VoiceProcessor::new(
            config.sample_rate,
            shared.voice.clone(),
            Some(outputs.pitch),
        )),
        max_fill: buffer_frames * 6,
        shared,
    };
    let supported = device
        .supported_input_configs()
        .ok()
        .and_then(|mut it| {
            it.find(|c| c.sample_format() == format)
                .map(|c| *c.buffer_size())
        })
        .unwrap_or_default();

    // Try a small callback first, then whatever the driver wants.
    let small = with_small_buffer(config, &supported);
    let state = Arc::new(Mutex::new(state));
    let try_build = |cfg: StreamConfig| -> Result<cpal::Stream, EngineError> {
        macro_rules! build {
            ($t:ty) => {
                build_input_typed::<$t>(device, cfg, state.clone())
            };
        }
        match format {
            SampleFormat::F32 => build!(f32),
            SampleFormat::I16 => build!(i16),
            SampleFormat::I32 => build!(i32),
            SampleFormat::U16 => build!(u16),
            SampleFormat::F64 => build!(f64),
            SampleFormat::I8 => build!(i8),
            SampleFormat::U8 => build!(u8),
            other => Err(EngineError::UnsupportedFormat(other.to_string())),
        }
    };
    if small.buffer_size != config.buffer_size {
        if let Ok(stream) = try_build(small) {
            return Ok(stream);
        }
    }
    try_build(config)
}

fn build_input_typed<T>(
    device: &cpal::Device,
    config: StreamConfig,
    state: Arc<Mutex<InputState>>,
) -> Result<cpal::Stream, EngineError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let shared = state.lock().map(|s| s.shared.clone()).ok();
    let mut scratch: Vec<f32> = Vec::with_capacity(16384);
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                scratch.clear();
                scratch.extend(data.iter().map(|&s| cpal::Sample::to_sample::<f32>(s)));
                // Only the audio thread ever locks this, so it never waits.
                if let Ok(mut st) = state.try_lock() {
                    st.process(&scratch);
                }
            },
            move |err| {
                log::warn!("mic stream error: {err}");
                if let Some(s) = &shared {
                    s.set_error(format!("Microfone: {err}"));
                }
            },
            None,
        )
        .map_err(cpal_err("ao abrir o microfone"))
}

// ── outputs ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputRole {
    Cable,
    Monitor,
}

struct OutputState {
    role: OutputRole,
    cons: HeapCons<f32>,
    resampler: DriftResampler,
    /// Buffer target from settings, in input frames; raised if callbacks are bigger.
    base_target: usize,
    channels: usize,
    mono: Vec<f32>,
    sounds: Vec<f32>,
    mixer: Mixer,
    /// The mic's share: always 1 on the cable, follows "Me ouvir no fone" on the monitor.
    mic_gain: SmoothedGain,
    gain: SmoothedGain,
    shared: Arc<Shared>,
}

impl OutputState {
    fn process(&mut self, out: &mut [f32]) {
        let s = &self.shared;
        let frames = out.len() / self.channels.max(1);
        self.mono.resize(frames, 0.0);

        let monitor_on = s.monitor_enabled.load(Ordering::Relaxed);
        let (fill_slot, period_slot, target_gain, target_mic) = match self.role {
            OutputRole::Cable => (&s.cable_fill, &s.cable_period, s.master_volume.load(), 1.0),
            OutputRole::Monitor => (
                &s.monitor_fill,
                &s.monitor_period,
                s.monitor_volume.load() * s.master_volume.load(),
                if monitor_on { 1.0 } else { 0.0 },
            ),
        };

        let fill = self.cons.occupied_len();
        fill_slot.store(fill as u32, Ordering::Relaxed);
        period_slot.store(frames as u32, Ordering::Relaxed);

        if self.role == OutputRole::Monitor && !monitor_on {
            // Drain so that switching the monitor on starts fresh.
            self.cons.clear();
            self.resampler = DriftResampler::new_like(&self.resampler);
        }

        // The buffer must hold at least one and a half of the biggest callback, or it
        // runs dry between callbacks and crackles. Many USB mics deliver 10–20 ms chunks.
        let in_period = s.in_period.load(Ordering::Relaxed) as usize;
        let out_period = (frames as f64 * self.resampler.nominal_ratio()).ceil() as usize;
        let target = self.base_target.max(in_period.max(out_period) * 3 / 2);
        self.resampler.set_target_fill(target);

        // Too far behind (e.g. after the PC slept): skip ahead instead of lagging forever.
        if fill > target * 4 {
            self.cons.skip(fill - target);
        }

        self.resampler.set_fill(self.cons.occupied_len());
        let cons = &mut self.cons;
        let missing = self.resampler.process(&mut self.mono, || cons.try_pop());
        // A short gap while the mic starts is normal; only count real underruns.
        if missing > 0 && (self.role == OutputRole::Cable || monitor_on) {
            s.underruns.fetch_add(1, Ordering::Relaxed);
        }

        self.sounds.clear();
        self.sounds.resize(frames, 0.0);
        self.mixer.mix_into(&mut self.sounds);

        for (x, &snd) in self.mono.iter_mut().zip(&self.sounds) {
            let mic = *x * self.mic_gain.next(target_mic);
            *x = ((mic + snd) * self.gain.next(target_gain)).clamp(-1.0, 1.0);
        }
        if self.role == OutputRole::Cable {
            s.cable_meter.record(&self.mono);
        }

        for (frame, &sample) in out.chunks_exact_mut(self.channels.max(1)).zip(&self.mono) {
            frame.fill(sample);
        }
    }
}

impl DriftResampler {
    fn new_like(other: &DriftResampler) -> DriftResampler {
        let mut r = other.clone();
        r.reset();
        r
    }
}

fn build_output(
    device: &cpal::Device,
    role: OutputRole,
    cons: HeapCons<f32>,
    commands: HeapCons<MixerCommand>,
    in_rate: u32,
    buffer_frames: usize,
    shared: Arc<Shared>,
) -> Result<cpal::Stream, EngineError> {
    let supported = device
        .default_output_config()
        .map_err(cpal_err("ao ler o formato da saída"))?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let out_rate = config.sample_rate;
    match role {
        OutputRole::Cable => shared.cable_rate.store(out_rate, Ordering::Relaxed),
        OutputRole::Monitor => shared.monitor_rate.store(out_rate, Ordering::Relaxed),
    }

    let state = OutputState {
        role,
        cons,
        resampler: DriftResampler::new(in_rate, out_rate, buffer_frames),
        base_target: buffer_frames,
        channels: config.channels as usize,
        mono: Vec::with_capacity(8192),
        sounds: Vec::with_capacity(8192),
        mixer: Mixer::new(commands, out_rate),
        mic_gain: SmoothedGain::new(
            if role == OutputRole::Cable { 1.0 } else { 0.0 },
            out_rate,
            20.0,
        ),
        gain: SmoothedGain::new(shared.master_volume.load(), out_rate, 20.0),
        shared,
    };
    let state = Arc::new(Mutex::new(state));

    let buffer_range = device
        .supported_output_configs()
        .ok()
        .and_then(|mut it| {
            it.find(|c| c.sample_format() == format)
                .map(|c| *c.buffer_size())
        })
        .unwrap_or_default();
    let small = with_small_buffer(config, &buffer_range);

    let try_build = |cfg: StreamConfig| -> Result<cpal::Stream, EngineError> {
        macro_rules! build {
            ($t:ty) => {
                build_output_typed::<$t>(device, cfg, state.clone())
            };
        }
        match format {
            SampleFormat::F32 => build!(f32),
            SampleFormat::I16 => build!(i16),
            SampleFormat::I32 => build!(i32),
            SampleFormat::U16 => build!(u16),
            SampleFormat::F64 => build!(f64),
            SampleFormat::I8 => build!(i8),
            SampleFormat::U8 => build!(u8),
            other => Err(EngineError::UnsupportedFormat(other.to_string())),
        }
    };
    if small.buffer_size != config.buffer_size {
        if let Ok(stream) = try_build(small) {
            return Ok(stream);
        }
    }
    try_build(config)
}

fn build_output_typed<T>(
    device: &cpal::Device,
    config: StreamConfig,
    state: Arc<Mutex<OutputState>>,
) -> Result<cpal::Stream, EngineError>
where
    T: SizedSample + FromSample<f32>,
{
    let (shared, role) = state
        .lock()
        .map(|s| (Some(s.shared.clone()), s.role))
        .unwrap_or((None, OutputRole::Monitor));
    let mut scratch: Vec<f32> = Vec::with_capacity(16384);
    device
        .build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], _| {
                scratch.clear();
                scratch.resize(data.len(), 0.0);
                if let Ok(mut st) = state.try_lock() {
                    st.process(&mut scratch);
                }
                for (dst, &src) in data.iter_mut().zip(&scratch) {
                    *dst = T::from_sample(src);
                }
            },
            move |err| {
                log::warn!("{role:?} stream error: {err}");
                if let Some(s) = &shared {
                    let who = match role {
                        OutputRole::Cable => "Cabo virtual",
                        OutputRole::Monitor => "Fone",
                    };
                    s.set_error(format!("{who}: {err}"));
                }
            },
            None,
        )
        .map_err(cpal_err("ao abrir a saída de áudio"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> Arc<Shared> {
        Arc::new(Shared::default())
    }

    type Ring = (HeapProd<f32>, HeapCons<f32>);

    fn rings(cap: usize) -> (Ring, Ring) {
        (HeapRb::new(cap).split(), HeapRb::new(cap).split())
    }

    fn input(shared: &Arc<Shared>, cable: HeapProd<f32>, monitor: HeapProd<f32>) -> InputState {
        InputState {
            cable: Some(cable),
            monitor,
            channels: 2,
            mono: Vec::new(),
            gain: SmoothedGain::new(1.0, 48_000, 0.001),
            voice: None,
            max_fill: 4800,
            shared: shared.clone(),
        }
    }

    fn output(shared: &Arc<Shared>, role: OutputRole, cons: HeapCons<f32>) -> OutputState {
        output_with_mixer(shared, role, cons).0
    }

    fn output_with_mixer(
        shared: &Arc<Shared>,
        role: OutputRole,
        cons: HeapCons<f32>,
    ) -> (OutputState, HeapProd<MixerCommand>) {
        let (tx, rx) = HeapRb::new(16).split();
        let state = OutputState {
            role,
            cons,
            resampler: DriftResampler::new(48_000, 48_000, 480),
            base_target: 480,
            channels: 2,
            mono: Vec::new(),
            sounds: Vec::new(),
            mixer: Mixer::new(rx, 48_000),
            mic_gain: SmoothedGain::new(
                if role == OutputRole::Cable { 1.0 } else { 0.0 },
                48_000,
                0.001,
            ),
            gain: SmoothedGain::new(1.0, 48_000, 0.001),
            shared: shared.clone(),
        };
        (state, tx)
    }

    #[test]
    fn sounds_mix_with_the_mic_and_reach_headphones_without_monitor() {
        let s = shared();
        let ((cp, cc), (mp, mc)) = rings(48_000);
        let mut inp = input(&s, cp, mp);
        let (mut cable, mut cable_tx) = output_with_mixer(&s, OutputRole::Cable, cc);
        let (mut monitor, mut monitor_tx) = output_with_mixer(&s, OutputRole::Monitor, mc);

        let block: Vec<f32> = std::iter::repeat_n([0.1f32, 0.1], 960).flatten().collect();
        inp.process(&block);
        inp.process(&block);
        let play = MixerCommand::Play(PlayCommand {
            sound_key: 1,
            samples: vec![0.3f32; 48_000].into(),
            sample_rate: 48_000,
            start: 0,
            end: 48_000,
            volume: 1.0,
        });
        cable_tx.try_push(play.clone()).unwrap();
        monitor_tx.try_push(play).unwrap();

        let mut out = vec![0.0f32; 960];
        cable.process(&mut out);
        assert!(
            (out[600] - 0.4).abs() < 1e-3,
            "mic 0.1 + sound 0.3, got {}",
            out[600]
        );
        let mut mon = vec![0.0f32; 960];
        monitor.process(&mut mon);
        assert!(
            (mon[600] - 0.3).abs() < 1e-3,
            "headphones hear the sound only, got {}",
            mon[600]
        );
    }

    #[test]
    fn mic_reaches_cable_but_not_monitor_until_enabled() {
        let s = shared();
        let ((cp, cc), (mp, mc)) = rings(48_000);
        let mut inp = input(&s, cp, mp);
        let mut cable = output(&s, OutputRole::Cable, cc);
        let mut monitor = output(&s, OutputRole::Monitor, mc);

        let block: Vec<f32> = std::iter::repeat_n([0.5f32, 0.5], 480).flatten().collect();
        for _ in 0..4 {
            inp.process(&block);
        }

        let mut out = vec![0.0f32; 960];
        cable.process(&mut out);
        assert!(
            out[100..].iter().all(|&x| (x - 0.5).abs() < 1e-3),
            "cable should carry the mic"
        );

        let mut mon = vec![1.0f32; 960];
        monitor.process(&mut mon);
        assert!(
            mon.iter().all(|&x| x.abs() < 1e-6),
            "monitor is silent while off"
        );

        s.monitor_enabled.store(true, Ordering::Relaxed);
        for _ in 0..4 {
            inp.process(&block);
        }
        monitor.process(&mut mon);
        assert!(
            mon[100..].iter().all(|&x| (x - 0.5).abs() < 1e-3),
            "monitor plays when on"
        );
    }

    #[test]
    fn volumes_and_meters_apply() {
        let s = shared();
        s.mic_gain.store(0.5);
        s.master_volume.store(0.5);
        let ((cp, cc), (mp, _mc)) = rings(48_000);
        let mut inp = input(&s, cp, mp);
        inp.gain = SmoothedGain::new(0.5, 48_000, 0.001);
        let mut cable = output(&s, OutputRole::Cable, cc);
        cable.gain = SmoothedGain::new(0.5, 48_000, 0.001);

        let block: Vec<f32> = std::iter::repeat_n([0.8f32, 0.8], 480).flatten().collect();
        inp.process(&block);
        inp.process(&block);
        let (mic_peak, _) = s.mic_meter.read();
        assert!(
            (mic_peak - 0.4).abs() < 1e-3,
            "mic meter after gain: {mic_peak}"
        );

        let mut out = vec![0.0f32; 480];
        cable.process(&mut out);
        assert!(
            (out[200] - 0.2).abs() < 1e-3,
            "0.8 * 0.5 mic * 0.5 master, got {}",
            out[200]
        );
        let (cable_peak, _) = s.cable_meter.read();
        assert!((cable_peak - 0.2).abs() < 1e-3);
    }

    #[test]
    fn big_mic_chunks_raise_the_buffer_target() {
        let s = shared();
        let ((cp, cc), (mp, _mc)) = rings(48_000);
        let mut inp = input(&s, cp, mp);
        let mut cable = output(&s, OutputRole::Cable, cc);
        // A mic that delivers 20 ms (960 frames) at a time, output asking for 5 ms.
        let block = vec![0.3f32; 960 * 2];
        inp.process(&block);
        inp.process(&block);
        let mut out = vec![0.0f32; 480];
        cable.process(&mut out);
        assert_eq!(cable.resampler.target_fill(), 1440);
        // Four 5 ms callbacks per mic chunk: the buffer never runs dry.
        let before = s.underruns.load(Ordering::Relaxed);
        for _ in 0..20 {
            inp.process(&block);
            for _ in 0..4 {
                cable.process(&mut out);
            }
        }
        assert_eq!(s.underruns.load(Ordering::Relaxed), before);
    }

    #[test]
    fn stalled_output_does_not_pile_up_latency() {
        let s = shared();
        let ((cp, cc), (mp, _mc)) = rings(48_000);
        let mut inp = input(&s, cp, mp);
        let block = vec![0.1f32; 960];
        // The output stalls while the mic keeps going for a full second.
        for _ in 0..100 {
            inp.process(&block);
        }
        assert!(cc.occupied_len() <= 4800, "input stops at max_fill");
        assert!(s.overruns.load(Ordering::Relaxed) > 0);

        let mut cable = output(&s, OutputRole::Cable, cc);
        let mut out = vec![0.0f32; 960];
        cable.process(&mut out);
        // After one callback the backlog is cut back to about the target.
        assert!(
            cable.cons.occupied_len() <= 480,
            "fill {}",
            cable.cons.occupied_len()
        );
    }
}
