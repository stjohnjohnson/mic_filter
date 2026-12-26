use anyhow::{Context, Result, bail, ensure};
use objc2::{
    msg_send, msg_send_id,
    rc::Retained,
    runtime::{AnyClass, AnyObject},
};
use objc2_foundation::{MainThreadMarker, NSBundle, NSError};

use super::Status;

#[cfg(test)]
#[path = "macos_tests.rs"]
mod tests;

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

fn service() -> Result<Retained<AnyObject>> {
    MainThreadMarker::new().context("Login items must be accessed on the main thread.")?;
    // Resolve dynamically so older macOS versions show an explanation instead
    // of sending a message to an unavailable class.
    let class =
        AnyClass::get("SMAppService").context("Launch at login requires macOS 13 or later.")?;
    let bundle = NSBundle::mainBundle();
    // SAFETY: read-only query on the process's main bundle.
    let identifier = unsafe { bundle.bundleIdentifier() };
    ensure!(
        identifier.is_some_and(|id| id.to_string() == "com.mic-processor.mic-processor"),
        "Open the packaged Mic Processor.app to configure launch at login (scripts/run-macos.sh)."
    );
    // SAFETY: macOS 13+ SMAppService exposes a non-null mainAppService object.
    Ok(unsafe { msg_send_id![class, mainAppService] })
}

fn service_status(service: &AnyObject) -> Result<Status> {
    // SAFETY: service is an SMAppService; status is an NSInteger enum.
    let status: isize = unsafe { msg_send![service, status] };
    match status {
        0 => Ok(Status::Disabled),
        1 => Ok(Status::Enabled),
        2 => Ok(Status::RequiresApproval),
        // Do not disable the control: a new or moved app must be able to
        // register this copy even when the OS has no service record for it.
        3 => Ok(Status::NotFound),
        other => bail!("Unrecognized macOS login item status: {other}"),
    }
}

pub(super) fn status() -> Result<Status> {
    let service = service()?;
    service_status(&service)
}

pub(super) fn set_enabled(enabled: bool) -> Result<Status> {
    let service = service()?;
    set_service_enabled(&service, enabled)
}

fn set_service_enabled(service: &AnyObject, enabled: bool) -> Result<Status> {
    let current = service_status(service)?;
    if current.is_registered() == enabled {
        return Ok(current);
    }
    // SAFETY: both selectors are SMAppService methods with BOOL return and an
    // autoreleasing NSError** out parameter, handled by objc2's Result bridge.
    let result: Result<(), Retained<NSError>> = unsafe {
        if enabled {
            msg_send![service, registerAndReturnError: _]
        } else {
            msg_send![service, unregisterAndReturnError: _]
        }
    };
    let updated = service_status(service)?;
    // Registration can be denied pending approval. Retain the registered state
    // and tell the user where to grant approval rather than claiming it is active.
    if let Err(error) = result
        && !(enabled && updated == Status::RequiresApproval)
    {
        bail!("macOS could not update the login item: {error}");
    }
    ensure!(
        updated.is_registered() == enabled,
        "macOS has not applied the login item change. Try again."
    );
    Ok(updated)
}
