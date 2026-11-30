//! Decoding sound files into memory (mp3, wav, ogg, flac, m4a/aac, aiff).

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::dsp::to_db;

/// Sounds longer than this are refused: a soundboard is for short clips.
pub const MAX_SECONDS: u32 = 10 * 60;
/// Number of bars in the waveform overview sent to the UI.
pub const WAVEFORM_BINS: usize = 160;

/// File extensions the importer accepts.
pub const EXTENSIONS: &[&str] = &[
    "mp3", "wav", "ogg", "flac", "m4a", "aac", "aif", "aiff", "opus",
];

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("não foi possível abrir o arquivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("formato de áudio não reconhecido")]
    Unsupported,
    #[error("o arquivo não tem áudio")]
    Empty,
    #[error("som longo demais (máximo {} minutos)", MAX_SECONDS / 60)]
    TooLong,
    #[error("erro ao ler o áudio: {0}")]
    Decode(String),
}

/// A sound decoded to mono `f32`, kept in memory for instant playback.
#[derive(Debug)]
pub struct DecodedSound {
    pub samples: Arc<[f32]>,
    pub sample_rate: u32,
    pub analysis: SoundAnalysis,
}

/// Facts about a sound the editor shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundAnalysis {
    pub duration_ms: u32,
    pub sample_rate: u32,
    pub peak_db: f32,
    pub rms_db: f32,
    /// A volume (0..1) that puts this sound at a comfortable level next to a voice.
    pub suggested_volume: f32,
    /// Peak per bin, 0..1, for drawing the waveform.
    pub waveform: Vec<f32>,
}

impl DecodedSound {
    pub fn from_samples(samples: Vec<f32>, sample_rate: u32) -> Result<Self, DecodeError> {
        if samples.is_empty() || sample_rate == 0 {
            return Err(DecodeError::Empty);
        }
        let analysis = analyse(&samples, sample_rate);
        Ok(Self {
            samples: samples.into(),
            sample_rate,
            analysis,
        })
    }

    pub fn duration_ms(&self) -> u32 {
        self.analysis.duration_ms
    }
}

/// Reads and decodes a whole file, downmixing to mono.
pub fn decode_file(path: &Path) -> Result<DecodedSound, DecodeError> {
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| DecodeError::Unsupported)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(DecodeError::Unsupported)?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or(DecodeError::Unsupported)?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| DecodeError::Unsupported)?;

    let mut mono: Vec<f32> = Vec::new();
    let mut interleaved: Vec<f32> = Vec::new();
    let mut rate = 0u32;

    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            // Some files end with a truncated packet; keep what was decoded.
            Err(SymError::IoError(_)) => break,
            Err(e) => return Err(DecodeError::Decode(e.to_string())),
        };
        if packet.track_id != track_id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(DecodeError::Decode(e.to_string())),
        };
        rate = buf.spec().rate();
        let channels = buf.spec().channels().count().max(1);
        interleaved.resize(buf.samples_interleaved(), 0.0);
        buf.copy_to_slice_interleaved(&mut interleaved);
        let scale = 1.0 / channels as f32;
        mono.extend(
            interleaved
                .chunks_exact(channels)
                .map(|f| f.iter().sum::<f32>() * scale),
        );
        if rate > 0 && mono.len() as u64 > MAX_SECONDS as u64 * rate as u64 {
            return Err(DecodeError::TooLong);
        }
    }
    DecodedSound::from_samples(mono, rate)
}

fn analyse(samples: &[f32], sample_rate: u32) -> SoundAnalysis {
    let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
    // Loudness of the "body" of the sound: RMS over 50 ms windows, loudest 20% averaged.
    let window = (sample_rate as usize / 20).max(1);
    let mut energies: Vec<f32> = samples
        .chunks(window)
        .map(|c| c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32)
        .collect();
    energies.sort_by(|a, b| b.total_cmp(a));
    let top = &energies[..energies.len().div_ceil(5)];
    let rms = (top.iter().sum::<f32>() / top.len() as f32).sqrt();

    let rms_db = to_db(rms);
    // Aim for about -20 dBFS RMS, close to a normal speaking voice, never above 100%.
    let suggested_volume = 10f32.powf((-20.0 - rms_db) / 20.0).clamp(0.05, 1.0);

    // Always exactly WAVEFORM_BINS bars, however long the sound is.
    let len = samples.len();
    let mut waveform: Vec<f32> = (0..WAVEFORM_BINS)
        .map(|b| {
            let start = (b * len / WAVEFORM_BINS).min(len - 1);
            let end = ((b + 1) * len / WAVEFORM_BINS).clamp(start + 1, len);
            samples[start..end].iter().fold(0f32, |m, s| m.max(s.abs()))
        })
        .collect();
    if peak > 0.0 {
        for w in waveform.iter_mut() {
            *w /= peak;
        }
    }

    SoundAnalysis {
        duration_ms: (samples.len() as u64 * 1000 / sample_rate as u64) as u32,
        sample_rate,
        peak_db: to_db(peak),
        rms_db,
        suggested_volume,
        waveform,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn sine(freq: f32, amp: f32, rate: u32, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize)
            .map(|i| amp * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    /// Minimal 16-bit PCM WAV writer for tests.
    fn write_wav(path: &Path, rate: u32, channels: u16, samples: &[f32]) {
        let data_len = (samples.len() * 2) as u32;
        let mut f = File::create(path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_len).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&rate.to_le_bytes()).unwrap();
        f.write_all(&(rate * channels as u32 * 2).to_le_bytes())
            .unwrap();
        f.write_all(&(channels * 2).to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_len.to_le_bytes()).unwrap();
        for s in samples {
            f.write_all(&((s * 32767.0) as i16).to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn decodes_stereo_wav_to_mono() {
        let dir = std::env::temp_dir().join(format!("soundpad-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone.wav");
        let left = sine(440.0, 0.5, 44_100, 0.5);
        let stereo: Vec<f32> = left.iter().flat_map(|&s| [s, s]).collect();
        write_wav(&path, 44_100, 2, &stereo);

        let sound = decode_file(&path).unwrap();
        assert_eq!(sound.sample_rate, 44_100);
        assert_eq!(sound.samples.len(), left.len());
        assert_eq!(sound.duration_ms(), 500);
        assert!(
            (sound.analysis.peak_db + 6.0).abs() < 0.2,
            "peak {}",
            sound.analysis.peak_db
        );
        assert_eq!(sound.analysis.waveform.len(), WAVEFORM_BINS);
        std::fs::remove_dir_all(dir).ok();

        // Very short sounds still get a full waveform.
        let tiny = DecodedSound::from_samples(vec![0.5; 7], 8_000).unwrap();
        assert_eq!(tiny.analysis.waveform.len(), WAVEFORM_BINS);
    }

    #[test]
    fn rejects_non_audio() {
        let path = std::env::temp_dir().join(format!("soundpad-bad-{}.mp3", std::process::id()));
        std::fs::write(&path, b"definitely not audio").unwrap();
        assert!(decode_file(&path).is_err());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn loud_sounds_get_a_lower_suggested_volume() {
        let loud = DecodedSound::from_samples(sine(440.0, 0.95, 48_000, 1.0), 48_000).unwrap();
        let quiet = DecodedSound::from_samples(sine(440.0, 0.05, 48_000, 1.0), 48_000).unwrap();
        assert!(
            loud.analysis.suggested_volume < 0.2,
            "{}",
            loud.analysis.suggested_volume
        );
        assert_eq!(quiet.analysis.suggested_volume, 1.0);
    }

    #[test]
    fn empty_is_an_error() {
        assert!(matches!(
            DecodedSound::from_samples(vec![], 48_000),
            Err(DecodeError::Empty)
        ));
    }
}
