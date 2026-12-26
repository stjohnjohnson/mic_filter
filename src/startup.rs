//! OS-owned login registration. Reading or saving app settings never registers it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Disabled,
    Enabled,
    // The Windows entry exists but does not launch this executable/command.
    #[cfg_attr(not(windows), allow(dead_code))]
    OtherCommand,
    // Windows has no equivalent pending-approval registration state.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    RequiresApproval,
    // A packaged Mac app may not yet be known to ServiceManagement.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NotFound,
}

impl Status {
    pub(crate) fn is_registered(self) -> bool {
        matches!(
            self,
            Self::Enabled | Self::RequiresApproval | Self::OtherCommand
        )
    }
}

#[cfg(target_os = "macos")]
#[path = "startup/macos.rs"]
mod macos;
#[cfg(windows)]
#[path = "startup/windows.rs"]
mod windows;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

pub(crate) fn status() -> anyhow::Result<Status> {
    platform::status()
}

pub(crate) fn set_enabled(enabled: bool) -> anyhow::Result<Status> {
    platform::set_enabled(enabled)
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use super::Status;

    pub(super) fn status() -> anyhow::Result<Status> {
        anyhow::bail!("Launch at login is supported on Windows and macOS 13 or later.")
    }

    pub(super) fn set_enabled(_enabled: bool) -> anyhow::Result<Status> {
        status()
    }
}
