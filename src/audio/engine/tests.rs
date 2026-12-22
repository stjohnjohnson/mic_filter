use std::time::Duration;

use cpal::traits::HostTrait;

use super::*;
use crate::config::AppConfig;

/// Requires permission to capture the default microphone; playback stays muted.
#[test]
#[ignore = "requires real macOS audio devices and microphone permission"]
fn stopped_devices_do_not_keep_delivering_audio_after_restart() -> Result<()> {
    let host = cpal::default_host();
    let input = host
        .default_input_device()
        .context("a default microphone is required")?
        .name()?;
    let output = host
        .default_output_device()
        .context("a default playback device is required")?
        .name()?;
    let params = LiveParams::from_config(&AppConfig::default());
    params.muted.store(true, Ordering::Relaxed);
    let engine = AudioEngine::new(params, LevelMeters::new());
    let status = engine.status();
    let counters = || {
        (
            status.underruns.load(Ordering::Relaxed),
            status.overruns.load(Ordering::Relaxed),
        )
    };

    for _ in 0..2 {
        // Explicit names reproduce the device-selection path used by the UI.
        engine.start(Some(&input), Some(&output), Some(&output))?;
        thread::sleep(Duration::from_millis(150));
        engine.stop();
        assert!(!engine.is_running());
        let stopped = counters();
        // Longer than the half-second rings: orphan callbacks will overflow
        // capture or exhaust playback even after the DSP worker has exited.
        thread::sleep(Duration::from_secs(1));
        assert_eq!(counters(), stopped, "audio callbacks continued after Stop");
    }
    Ok(())
}
