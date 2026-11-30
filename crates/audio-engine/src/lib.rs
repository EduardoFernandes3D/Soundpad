//! SoundPad audio engine.
//!
//! Phase 1 ("audio core"): pick a mic and headphones, send the mic into a virtual
//! cable that Discord uses as its microphone, meter levels, and optionally let you
//! hear yourself ("Me ouvir no fone").

pub mod devices;
pub mod dsp;
pub mod engine;

pub use devices::{list_devices, DeviceInfo, DeviceList, Direction};
pub use engine::{AudioEngine, DeviceSelection, EngineError, EngineStatus};
