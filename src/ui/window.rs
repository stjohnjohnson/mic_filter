use eframe::egui;

pub(super) struct WindowState {
    tray_available: bool,
    start_hidden: bool,
    hidden: bool,
    restoring: bool,
}

impl WindowState {
    pub(super) fn new(tray_available: bool, start_hidden: bool) -> Self {
        Self {
            tray_available,
            start_hidden,
            hidden: false,
            restoring: false,
        }
    }

    pub(super) fn update(&mut self, ctx: &egui::Context, quit_requested: bool) {
        if quit_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // eframe 0.29 shows the root window after painting its first frame,
        // overriding ViewportBuilder::with_visible(false). Apply hiding here.
        if std::mem::take(&mut self.start_hidden) {
            self.hide(ctx);
        }
        let (close_requested, minimized) = ctx.input(|input| {
            (
                input.viewport().close_requested(),
                input.viewport().minimized,
            )
        });
        // egui-winit 0.29 leaves minimized state stale on macOS. Read AppKit
        // directly on the UI thread instead of querying winit's locked state.
        #[cfg(target_os = "macos")]
        let minimized = macos_minimized().or(minimized);
        // Restoring is asynchronous. Ignore the old minimized value until the
        // OS acknowledges the restore, or Open settings would hide again.
        if self.restoring && minimized != Some(true) {
            self.restoring = false;
        }
        if self.tray_available {
            if close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide(ctx);
            } else if minimized == Some(true) && !self.restoring {
                self.hide(ctx);
            }
        }
    }

    pub(super) fn hide(&mut self, ctx: &egui::Context) {
        if self.tray_available {
            self.hidden = true;
            self.restoring = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            #[cfg(target_os = "macos")]
            set_dock_visible(false);
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) {
        self.start_hidden = false;
        self.hidden = false;
        self.restoring = true;
        #[cfg(target_os = "macos")]
        set_dock_visible(true);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub(super) fn is_hidden(&self) -> bool {
        self.hidden
    }
}

#[cfg(target_os = "macos")]
fn macos_minimized() -> Option<bool> {
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;

    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    let windows = app.windows();
    (!windows.is_empty()).then(|| windows.iter().any(|window| window.isMiniaturized()))
}

#[cfg(target_os = "macos")]
fn set_dock_visible(visible: bool) {
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy as Policy};
    use objc2_foundation::MainThreadMarker;

    let Some(marker) = MainThreadMarker::new() else {
        tracing::warn!("Dock visibility must update on the UI thread");
        return;
    };
    let app = NSApplication::sharedApplication(marker);
    // Window visibility alone leaves a regular macOS app in the Dock. Accessory
    // mode keeps the menu-bar status item and event loop alive without a Dock icon.
    let desired = if visible {
        Policy::Regular
    } else {
        Policy::Accessory
    };
    // SAFETY: read-only query on the AppKit main thread.
    if unsafe { app.activationPolicy() } != desired && !app.setActivationPolicy(desired) {
        tracing::warn!(visible, "could not update Dock visibility");
    }
}

#[cfg(test)]
#[path = "window/tests.rs"]
mod tests;
