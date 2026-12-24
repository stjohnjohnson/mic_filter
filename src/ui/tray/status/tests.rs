use super::*;
use crate::config::AppConfig;
use crate::icons::TrayVisual;
use std::time::{Duration, Instant};

#[test]
fn output_hold_uses_elapsed_time_and_extends_for_fresh_events() {
    use TrayVisual::*;
    let t = Instant::now();
    let mut activity = OutputActivityTracker::default();
    assert_eq!(activity.update(t, true, false, true), Active);
    assert_eq!(
        activity.update(t + Duration::from_millis(299), true, false, false),
        Active
    );
    assert_eq!(
        activity.update(t + Duration::from_millis(300), true, false, false),
        Running
    );
    assert_eq!(activity.update(t, true, false, true), Active);
    assert_eq!(
        activity.update(t + Duration::from_millis(250), true, false, true),
        Active
    );
    assert_eq!(
        activity.update(t + Duration::from_millis(549), true, false, false),
        Active
    );
    assert_eq!(
        activity.update(t + Duration::from_millis(550), true, false, false),
        Running
    );
}

#[test]
fn stopped_and_muted_override_activity_and_discard_the_hold() {
    use TrayVisual::*;
    let t = Instant::now();
    let mut activity = OutputActivityTracker::default();
    assert_eq!(activity.update(t, false, true, true), Stopped);
    assert_eq!(activity.update(t, true, false, false), Running);
    assert_eq!(activity.update(t, true, false, true), Active);
    assert_eq!(activity.update(t, true, true, true), Muted);
    assert_eq!(activity.update(t, true, false, false), Running);
    activity.update(t, true, false, true);
    assert_eq!(activity.update(t, false, false, false), Stopped);
    assert_eq!(activity.update(t, true, false, false), Running);
}

#[test]
fn activity_expires_with_hidden_settings_and_a_stalled_source() {
    for interval in [33, 100] {
        let t = Instant::now();
        let mut activity = OutputActivityTracker::default();
        activity.update(t, true, false, true);
        for ms in (interval..300).step_by(interval as usize) {
            assert_eq!(
                activity.update(t + Duration::from_millis(ms), true, false, false),
                TrayVisual::Active
            );
        }
        assert_eq!(
            activity.update(t + Duration::from_millis(300), true, false, false),
            TrayVisual::Running
        );
    }
}

#[test]
fn reset_generation_clears_held_audio_without_a_stopped_or_muted_frame() {
    let t = Instant::now();
    let app = crate::ui::tests::app(AppConfig::default());
    let mut activity = OutputActivityTracker::default();
    activity.observe_reset(app.state.meters.output_activity_generation());
    assert_eq!(activity.update(t, true, false, true), TrayVisual::Active);
    app.state.engine.stop();
    activity.observe_reset(app.state.meters.output_activity_generation());
    assert_eq!(activity.update(t, true, false, false), TrayVisual::Running);
    activity.update(t, true, false, true);
    app.state.toggle_mute();
    app.state.toggle_mute();
    activity.observe_reset(app.state.meters.output_activity_generation());
    assert_eq!(activity.update(t, true, false, false), TrayVisual::Running);
    // Resetting the UI hold must not consume activity from the new stream.
    app.state.meters.push_output(&[0.5]);
    activity.observe_reset(app.state.meters.output_activity_generation());
    assert_eq!(
        activity.update(t, true, false, app.state.meters.take_output_activity()),
        TrayVisual::Active
    );
}

#[test]
fn native_icon_allocation_failure_returns_an_unavailable_tray() {
    let images = super::super::TrayImages::load_with(|_, _, _| {
        Err(tray_icon::BadIcon::OsError(std::io::Error::other(
            "native icon allocation failed",
        )))
    });
    let images = super::super::available_images(images);
    assert!(
        images.is_none(),
        "native resource errors must preserve settings access"
    );
    let mut window = crate::ui::window::WindowState::new(images.is_some(), true);
    let ctx = egui::Context::default();
    window.hide(&ctx);
    assert!(!window.is_hidden());
}

#[test]
fn snapshot_uses_engine_state_and_monitor_only_changes_tooltip() {
    let mut app = crate::ui::tests::app(AppConfig {
        start_processing: true,
        ..AppConfig::default()
    });
    let t = Instant::now();
    let mut activity = OutputActivityTracker::default();
    let before = TrayStatus::from_state(&app.state, &mut activity, t);
    assert_eq!(before.visual, TrayVisual::Stopped);
    assert!(before.tooltip().contains("Stopped"));
    app.state.toggle_monitor();
    let monitor = TrayStatus::from_state(&app.state, &mut activity, t);
    assert_eq!(before.visual, monitor.visual);
    assert_ne!(before.tooltip(), monitor.tooltip());
    assert!(monitor.tooltip().contains("Mic Test enabled"));
    app.state.toggle_mute();
    let muted = TrayStatus::from_state(&app.state, &mut activity, t);
    assert_eq!(muted.visual, TrayVisual::Stopped);
    assert!(muted.tooltip().contains("Muted"));
    for (visual, text) in [
        (TrayVisual::Muted, "Muted"),
        (TrayVisual::Running, "Running (quiet)"),
        (TrayVisual::Active, "Output active"),
    ] {
        assert!(
            TrayStatus {
                visual,
                muted: visual == TrayVisual::Muted,
                monitor_enabled: false
            }
            .tooltip()
            .contains(text)
        );
    }
}

#[test]
fn native_failures_remain_dirty_and_retry_without_log_spam() {
    use super::super::NativeUpdate;
    let t = Instant::now();
    let mut update = NativeUpdate::new(TrayVisual::Stopped);
    assert!(!update.needs_update(&TrayVisual::Stopped, t));
    assert!(update.needs_update(&TrayVisual::Running, t));
    assert!(update.failed(t), "first failure is logged");
    assert!(!update.needs_update(&TrayVisual::Running, t + Duration::from_millis(999)));
    assert!(update.needs_update(&TrayVisual::Running, t + Duration::from_secs(1)));
    assert!(
        !update.failed(t + Duration::from_secs(1)),
        "repeated failures are not logged"
    );
    update.succeeded(TrayVisual::Running);
    assert!(!update.needs_update(&TrayVisual::Running, t + Duration::from_secs(2)));
    assert!(update.needs_update(&TrayVisual::Active, t + Duration::from_secs(2)));
    assert!(
        update.failed(t + Duration::from_secs(2)),
        "a new failure episode is logged"
    );
}
