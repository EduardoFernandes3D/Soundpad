//! Voice processing: effects and autotune, applied to the mic before it is sent to
//! the cable and the headphones.

pub mod pitch;
pub mod processor;
pub mod scale;
pub mod shifter;

pub use processor::{PitchFrame, VoiceEffect, VoiceParams, VoiceProcessor, VoiceSettings};
pub use scale::{detect_key, note_name, Key, ScaleMode};
