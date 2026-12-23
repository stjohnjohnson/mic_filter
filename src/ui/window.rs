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

    pub(super) fn update(
        &mut self,
        ctx: &egui::Context,
        quit_requested: bool,
        minimize_to_tray: bool,
    ) {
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
        // Restoring is asynchronous. Ignore the old minimized value until the
        // OS acknowledges the restore, or Open settings would hide again.
        if self.restoring && minimized != Some(true) {
            self.restoring = false;
        }
        if self.tray_available {
            if close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide(ctx);
            } else if minimize_to_tray && minimized == Some(true) && !self.restoring {
                self.hide(ctx);
            }
        }
    }

    pub(super) fn hide(&mut self, ctx: &egui::Context) {
        if self.tray_available {
            self.hidden = true;
            self.restoring = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) {
        self.start_hidden = false;
        self.hidden = false;
        self.restoring = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub(super) fn can_hide(&self) -> bool {
        self.tray_available
    }

    pub(super) fn is_hidden(&self) -> bool {
        self.hidden
    }
}

#[cfg(test)]
mod tests;
