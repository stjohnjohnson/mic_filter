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
