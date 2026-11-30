//! SoundPad audio engine.
//!
//! Phase 1 ("audio core"): pick a mic and headphones, send the mic into a virtual
//! cable that Discord uses as its microphone, meter levels, and optionally let you
//! hear yourself ("Me ouvir no fone").
//!
//! Phase 2 ("soundboard"): decode sound files and mix them into the cable and/or
//! the headphones.

pub mod devices;
pub mod dsp;
pub mod engine;
pub mod mixer;
pub mod sounds;
pub mod voice;

pub use devices::{list_devices, DeviceInfo, DeviceList, Direction};
pub use engine::{
    AudioEngine, DeviceSelection, EngineError, EngineStatus, PlayOptions, PlayingSound,
};
pub use mixer::Route;
pub use sounds::{decode_file, DecodeError, DecodedSound, SoundAnalysis};
pub use voice::{detect_key, Key, PitchFrame, ScaleMode, VoiceEffect, VoiceSettings};
