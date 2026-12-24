use super::AppState;
use crate::icons::TrayVisual;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

const ACTIVITY_HOLD: Duration = Duration::from_millis(300);

#[derive(Default)]
pub(super) struct OutputActivityTracker {
    last_activity: Option<Instant>,
    generation: Option<u64>,
}

impl OutputActivityTracker {
    pub(super) fn observe_reset(&mut self, generation: u64) {
        if self.generation != Some(generation) {
            self.last_activity = None;
            self.generation = Some(generation);
        }
    }

    pub(super) fn update(
        &mut self,
        now: Instant,
        running: bool,
        muted: bool,
        detected: bool,
    ) -> TrayVisual {
        if !running || muted {
            self.last_activity = None;
            return if running {
                TrayVisual::Muted
            } else {
                TrayVisual::Stopped
            };
        }
        if detected {
            self.last_activity = Some(now);
        }
        if self
            .last_activity
            .is_some_and(|last| now.saturating_duration_since(last) < ACTIVITY_HOLD)
        {
            TrayVisual::Active
        } else {
            TrayVisual::Running
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TrayStatus {
    pub(super) visual: TrayVisual,
    muted: bool,
    monitor_enabled: bool,
}

impl TrayStatus {
    pub(super) fn from_state(
        state: &AppState,
        activity: &mut OutputActivityTracker,
        now: Instant,
    ) -> Self {
        let muted = state.params.muted.load(Ordering::Relaxed);
        // A restart or paired mute actions can happen within one UI update.
        // Invalidate the old hold before consuming audio from the new stream.
        activity.observe_reset(state.meters.output_activity_generation());
        let visual = activity.update(
            now,
            state.engine.is_running(),
            muted,
            state.meters.take_output_activity(),
        );
        Self {
            visual,
            muted,
            monitor_enabled: state.params.monitor_enabled.load(Ordering::Relaxed),
        }
    }

    pub(super) fn tooltip(self) -> String {
        let status = match self.visual {
            TrayVisual::Stopped => "Stopped",
            TrayVisual::Muted => "Muted",
            TrayVisual::Running => "Running (quiet)",
            TrayVisual::Active => "Output active",
        };
        format!(
            "Mic Processor - {status} | {} | Mic Test {}",
            if self.muted { "Muted" } else { "Unmuted" },
            if self.monitor_enabled {
                "enabled"
            } else {
                "disabled"
            },
        )
    }
}
