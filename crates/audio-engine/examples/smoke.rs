//! Runs the real engine for a few seconds and prints meters and latency.
//! `cargo run -p soundpad-audio --example smoke` (talk into the mic while it runs).
use std::time::Duration;

fn main() {
    let list = soundpad_audio::list_devices();
    let selection = soundpad_audio::DeviceSelection {
        input: list.default_mic().map(|d| d.id.clone()),
        cable: list
            .virtual_cable()
            .or_else(|| list.outputs.first())
            .map(|d| d.id.clone()),
        monitor: list.default_headphones().map(|d| d.id.clone()),
    };
    println!("{selection:?}");
    let mut engine = soundpad_audio::AudioEngine::new();
    if let Err(e) = engine.start(&selection) {
        eprintln!("start failed: {e}");
        std::process::exit(1);
    }
    // A 1 s, 440 Hz beep played "no microfone" after half a second.
    let beep: Vec<f32> = (0..44_100)
        .map(|i| 0.3 * (i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin())
        .collect();
    let beep = soundpad_audio::DecodedSound::from_samples(beep, 44_100).unwrap();
    for step in 0..10 {
        if step == 1 {
            engine.play(
                1,
                &beep,
                soundpad_audio::PlayOptions {
                    volume: 1.0,
                    start_ms: 0,
                    end_ms: None,
                    route: soundpad_audio::Route::Mic,
                },
            );
        }
        std::thread::sleep(Duration::from_millis(300));
        let s = engine.status();
        println!(
            "mic {:>5.1} dB  cable {:>5.1} dB  latency {:>4.1} ms  underruns {} overruns {}  playing {}  {}",
            soundpad_audio::dsp::to_db(s.mic_peak),
            soundpad_audio::dsp::to_db(s.cable_peak),
            s.latency_ms,
            s.underruns,
            s.overruns,
            s.playing.len(),
            s.error.unwrap_or_default()
        );
    }
}
