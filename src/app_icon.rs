//! Application identity only. Tray status and audio activity are independent.
use crate::icons::AppAppearance;
use eframe::egui;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "macos")]
use macos::NativeIcons;
#[cfg(windows)]
use windows::NativeIcons;

#[cfg(not(any(windows, target_os = "macos")))]
struct NativeIcons;
#[cfg(not(any(windows, target_os = "macos")))]
impl NativeIcons {
    fn new(_: &eframe::CreationContext<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }
    fn appearance(&self) -> Option<AppAppearance> {
        None
    }
    fn apply(&mut self, _: AppAppearance) -> anyhow::Result<()> {
        Ok(())
    }
}

fn select_appearance(theme: Option<egui::Theme>, previous: Option<AppAppearance>) -> AppAppearance {
    match theme {
        Some(egui::Theme::Light) => AppAppearance::Light,
        Some(egui::Theme::Dark) => AppAppearance::Dark,
        None => previous.unwrap_or(AppAppearance::Light),
    }
}

pub(crate) struct AppIconController {
    native: NativeIcons,
    applied: Option<AppAppearance>,
    next_poll: Option<Instant>,
    failed: bool,
}

impl AppIconController {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        #[cfg(target_os = "macos")]
        let native = {
            let _ = cc;
            NativeIcons::new()
        };
        #[cfg(not(target_os = "macos"))]
        let native = NativeIcons::new(cc);
        match native {
            Ok(native) => Some(Self {
                native,
                applied: None,
                next_poll: None,
                failed: false,
            }),
            Err(error) => {
                tracing::warn!(%error, "theme-aware app icon unavailable; retaining packaged icon");
                None
            }
        }
    }

    pub(crate) fn sync(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.next_poll.is_some_and(|next| now < next) {
            return;
        }
        self.next_poll = Some(now + Duration::from_millis(500));
        let desired = self.native.appearance().unwrap_or_else(|| {
            select_appearance(ctx.input(|input| input.raw.system_theme), self.applied)
        });
        #[cfg(windows)]
        let native_changed = self.native.needs_update();
        #[cfg(not(windows))]
        let native_changed = false;
        if self.applied == Some(desired) && !native_changed {
            return;
        }
        match self.native.apply(desired) {
            Ok(()) => {
                self.applied = Some(desired);
                self.failed = false;
                #[cfg(not(any(windows, target_os = "macos")))]
                ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(
                    eframe::icon_data::from_png_bytes(crate::icons::app_png(desired))
                        .expect("embedded app icon"),
                ))));
            }
            Err(error) => {
                if !self.failed {
                    tracing::warn!(%error, "could not update app icon; will retry");
                }
                self.failed = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_appearance_selects_silver_and_graphite_without_following_audio_state() {
        assert_eq!(
            select_appearance(Some(egui::Theme::Light), None),
            AppAppearance::Light
        );
        assert_eq!(
            select_appearance(Some(egui::Theme::Dark), Some(AppAppearance::Light)),
            AppAppearance::Dark
        );
        assert_eq!(
            select_appearance(Some(egui::Theme::Light), Some(AppAppearance::Dark)),
            AppAppearance::Light
        );
        assert_eq!(
            select_appearance(None, Some(AppAppearance::Dark)),
            AppAppearance::Dark
        );
        assert_eq!(select_appearance(None, None), AppAppearance::Light);
    }
}
