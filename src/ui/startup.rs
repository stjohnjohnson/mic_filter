use std::time::{Duration, Instant};

use eframe::egui;

use crate::startup::{self, Status};

pub(super) struct StartupPreference {
    status: Result<Status, String>,
    error: Option<String>,
    last_refresh: Instant,
}

impl StartupPreference {
    pub(super) fn new() -> Self {
        Self::from_status(startup::status())
    }

    pub(super) fn from_status(status: anyhow::Result<Status>) -> Self {
        Self {
            status: status.map_err(|err| format!("{err:#}")),
            error: None,
            last_refresh: Instant::now(),
        }
    }

    fn refresh_with(&mut self, read: impl FnOnce() -> anyhow::Result<Status>) {
        self.status = read().map_err(|err| format!("{err:#}"));
        self.last_refresh = Instant::now();
    }

    fn apply_with(&mut self, enabled: bool, apply: impl FnOnce(bool) -> anyhow::Result<Status>) {
        match apply(enabled) {
            Ok(status) => {
                self.status = Ok(status);
                self.error = None;
            }
            Err(err) => self.error = Some(format!("Launch at login failed: {err:#}")),
        }
        self.last_refresh = Instant::now();
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        if self.last_refresh.elapsed() >= Duration::from_secs(2) {
            self.refresh_with(startup::status);
        }
        let mut enabled = self.status.as_ref().is_ok_and(|s| s.is_registered());
        if ui
            .add_enabled(self.status.is_ok(), egui::Checkbox::new(&mut enabled, "Launch at login"))
            .on_hover_text("Launch Mic Processor when you sign in to this computer. Changes apply immediately; no Save is needed.")
            .changed()
        {
            self.apply_with(enabled, startup::set_enabled);
        }
        match &self.status {
            Ok(Status::RequiresApproval) => {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    "Approval needed in System Settings → General → Login Items.",
                );
            }
            Err(message) => {
                ui.small(message);
            }
            Ok(Status::NotFound) => {
                ui.small("No macOS login item found. Enable to register this copy of the app.");
            }
            Ok(Status::OtherCommand) => {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    "Startup points to a different command or app copy. Turn this off and on to register this copy.",
                );
            }
            _ => {}
        }
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::YELLOW, error);
        }
        #[cfg(windows)]
        ui.small("This controls registration. Windows can separately disable it in Settings → Apps → Startup.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::Status;

    #[test]
    fn failed_registration_retains_selection_and_reports_error() {
        let mut preference = StartupPreference::from_status(Ok(Status::Disabled));
        preference.apply_with(true, |enabled| {
            assert!(enabled);
            anyhow::bail!("permission denied")
        });
        assert_eq!(preference.status, Ok(Status::Disabled));
        assert!(
            preference
                .error
                .as_deref()
                .unwrap()
                .contains("permission denied")
        );
        preference.apply_with(true, |_| Ok(Status::Enabled));
        assert_eq!(preference.status, Ok(Status::Enabled));
        assert!(preference.error.is_none());
    }

    #[test]
    fn pending_approval_can_be_disabled_and_failed_removal_stays_selected() {
        let mut preference = StartupPreference::from_status(Ok(Status::RequiresApproval));
        assert!(preference.status.as_ref().unwrap().is_registered());
        preference.apply_with(false, |enabled| {
            assert!(!enabled);
            anyhow::bail!("removal failed")
        });
        assert_eq!(preference.status, Ok(Status::RequiresApproval));
        preference.apply_with(false, |_| Ok(Status::Disabled));
        assert_eq!(preference.status, Ok(Status::Disabled));
        assert!(preference.error.is_none());
    }

    #[test]
    fn external_changes_and_read_failures_replace_cached_status() {
        let mut preference = StartupPreference::from_status(Ok(Status::Enabled));
        preference.refresh_with(|| Ok(Status::Disabled));
        assert_eq!(preference.status, Ok(Status::Disabled));
        preference.refresh_with(|| anyhow::bail!("startup unavailable"));
        assert!(
            preference
                .status
                .as_ref()
                .unwrap_err()
                .contains("startup unavailable")
        );
        preference.refresh_with(|| Ok(Status::Enabled));
        assert_eq!(preference.status, Ok(Status::Enabled));
    }

    #[test]
    fn a_missing_login_item_is_unchecked_and_can_be_registered() {
        let mut preference = StartupPreference::from_status(Ok(Status::NotFound));
        assert!(!preference.status.as_ref().unwrap().is_registered());
        preference.apply_with(true, |enabled| {
            assert!(enabled);
            Ok(Status::Enabled)
        });
        assert_eq!(preference.status, Ok(Status::Enabled));
    }

    #[test]
    fn a_stale_windows_command_can_be_removed_before_registering_this_copy() {
        let mut preference = StartupPreference::from_status(Ok(Status::OtherCommand));
        assert!(preference.status.as_ref().unwrap().is_registered());
        preference.apply_with(false, |_| Ok(Status::Disabled));
        assert_eq!(preference.status, Ok(Status::Disabled));
        preference.apply_with(true, |_| Ok(Status::Enabled));
        assert_eq!(preference.status, Ok(Status::Enabled));
    }
}
