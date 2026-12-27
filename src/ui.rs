use crate::config::save_config;
use eframe::egui;

mod devices;
mod filters;
mod graphic_eq;
mod panels;
mod profiles;
mod startup;
mod state;
mod tray;
mod tuning;
mod widgets;
mod window;

#[cfg(test)]
mod tests;

pub use state::AppState;
pub(crate) use tray::TrayController;

fn hide_on_launch(start_minimized: bool, start_processing: bool, engine_running: bool) -> bool {
    start_minimized && (!start_processing || engine_running)
}

pub struct MicProcessorApp {
    pub state: AppState,
    tray: Option<TrayController>,
    window: window::WindowState,
    app_icon: Option<crate::app_icon::AppIconController>,
}

impl MicProcessorApp {
    pub(crate) fn new(
        state: AppState,
        tray: TrayController,
        cc: &eframe::CreationContext<'_>,
    ) -> Self {
        // Keep a failed automatic audio start visible so its error can be acted
        // on. Intentionally starting stopped may still use tray-only startup.
        let start_hidden = hide_on_launch(
            state.config.start_minimized,
            state.config.start_processing,
            state.engine.is_running(),
        );
        let window = window::WindowState::new(tray.is_available(), start_hidden);
        Self {
            state,
            tray: Some(tray),
            window,
            app_icon: crate::app_icon::AppIconController::new(cc),
        }
    }

    fn show(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        self.state.meters.decay();
        self.state.toolbar(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.heading("Mic Processor");
                ui.label("Microphone → configurable filter chain → Virtual Cable");
                ui.separator();
                self.state.levels_panel(ui);
                self.state.monitor_panel(ui);
                self.state.tuning_panel(ui);
                self.state.devices_panel(ui);
                self.state.profiles_panel(ui);
                if filters::filter_chain_ui(ui, &mut self.state.config.filters, &mut self.state.next_filter_id) {
                    self.state.params.publish_filters(&self.state.config.filters);
                }
                self.state.limiter_panel(ui);
                self.state.startup_panel(ui);
                ui.separator();
                ui.small("Tip: Install VB-Cable, set this app's output to \"CABLE Input\", and set apps \
(Discord/Zoom) to use \"CABLE Output\" as their microphone. Use Mic Test with headphones to verify the chain.");
                ui.add_space(12.0);
            });
        });
    }
}

impl eframe::App for MicProcessorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(icon) = &mut self.app_icon {
            icon.sync(ctx);
        }
        if let Some(tray) = &mut self.tray {
            tray.process_events(&mut self.state, &mut self.window, ctx);
        }
        self.window.update(ctx, self.state.quit_requested);
        if self.state.quit_requested {
            return;
        }
        if self.window.is_hidden() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            self.show(ctx);
        }
        // Read the resulting state after both tray events and window controls,
        // including when settings are hidden. Avoid native updates every frame.
        if let Some(tray) = &mut self.tray {
            tray.set_hidden(self.window.is_hidden());
            tray.sync_status(&self.state);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.params.snapshot_into(&mut self.state.config);
        let _ = save_config(&self.state.config);
        self.state.engine.stop();
    }
}
