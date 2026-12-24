use super::AppState;
use super::window::WindowState;
use crate::icons::{TrayVisual, tray_png};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{BadIcon, Icon, TrayIcon, TrayIconBuilder};

mod status;
mod wakeup;

use status::{OutputActivityTracker, TrayStatus};

/// Cache only successful native updates. Failed resources retry independently.
struct NativeUpdate<T> {
    applied: T,
    retry_at: Option<Instant>,
}

impl<T: PartialEq> NativeUpdate<T> {
    fn new(applied: T) -> Self {
        Self {
            applied,
            retry_at: None,
        }
    }

    fn needs_update(&self, desired: &T, now: Instant) -> bool {
        &self.applied != desired && self.retry_at.is_none_or(|retry| now >= retry)
    }

    fn succeeded(&mut self, applied: T) {
        self.applied = applied;
        self.retry_at = None;
    }

    /// Returns true only when beginning a new failure episode.
    fn failed(&mut self, now: Instant) -> bool {
        let first = self.retry_at.is_none();
        self.retry_at = Some(now + Duration::from_secs(1));
        first
    }
}

struct TrayImages {
    stopped: Icon,
    muted: Icon,
    running: Icon,
    active: Icon,
}

impl TrayImages {
    fn new() -> Result<Self, BadIcon> {
        Self::load_with(Icon::from_rgba)
    }

    fn load_with(
        mut create: impl FnMut(Vec<u8>, u32, u32) -> Result<Icon, BadIcon>,
    ) -> Result<Self, BadIcon> {
        let mut load = |visual| {
            let image = image::load_from_memory(tray_png(visual))
                .expect("embedded tray PNG")
                .into_rgba8();
            create(image.to_vec(), image.width(), image.height())
        };
        Ok(Self {
            stopped: load(TrayVisual::Stopped)?,
            muted: load(TrayVisual::Muted)?,
            running: load(TrayVisual::Running)?,
            active: load(TrayVisual::Active)?,
        })
    }

    fn get(&self, visual: TrayVisual) -> Icon {
        match visual {
            TrayVisual::Stopped => &self.stopped,
            TrayVisual::Muted => &self.muted,
            TrayVisual::Running => &self.running,
            TrayVisual::Active => &self.active,
        }
        .clone()
    }
}

fn available_images(images: Result<TrayImages, BadIcon>) -> Option<TrayImages> {
    images.map_err(|error| {
        tracing::warn!(%error, "tray artwork unavailable; keeping the settings window accessible");
        error
    }).ok()
}

pub(crate) struct TrayController {
    hidden_timer: wakeup::HiddenWindowTimer,
    icon: Option<TrayIcon>,
    activity: OutputActivityTracker,
    images: Option<TrayImages>,
    applied_image: NativeUpdate<TrayVisual>,
    applied_tooltip: NativeUpdate<String>,
    events: Receiver<MenuEvent>,
    show: MenuId,
    start: MenuId,
    stop: MenuId,
    mute: MenuId,
    monitor: MenuId,
    quit: MenuId,
    profiles: Submenu,
    profile_items: Vec<(MenuItem, String)>,
}

impl TrayController {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>, state: &AppState) -> Self {
        let (sender, events) = mpsc::channel();
        let wakeup = wakeup::WindowWakeup::new(cc);
        let hidden_timer = wakeup::HiddenWindowTimer::new(&wakeup);
        MenuEvent::set_event_handler(Some(move |event| {
            if sender.send(event).is_ok() {
                wakeup.wake();
            }
        }));
        let menu = Menu::new();
        let show = MenuItem::new("Open settings", true, None);
        let start = MenuItem::new("Start", true, None);
        let stop = MenuItem::new("Stop", true, None);
        let mute = MenuItem::new("Toggle mute", true, None);
        let monitor = MenuItem::new("Toggle mic test", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let profiles = Submenu::new("Profiles (replaces current settings)", false);
        let _ = menu.append_items(&[
            &show,
            &PredefinedMenuItem::separator(),
            &start,
            &stop,
            &mute,
            &monitor,
            &profiles,
            &PredefinedMenuItem::separator(),
            &quit,
        ]);
        let mut activity = OutputActivityTracker::default();
        let status = TrayStatus::from_state(state, &mut activity, Instant::now());
        let images = available_images(TrayImages::new());
        let icon = images.as_ref().and_then(|images| {
            TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(status.tooltip())
            .with_icon(images.get(status.visual))
            .build()
            .map_err(|error| {
                tracing::warn!(%error, "tray unavailable; keeping the settings window accessible");
                error
            })
            .ok()
        });
        Self {
            hidden_timer,
            icon,
            activity,
            images,
            applied_image: NativeUpdate::new(status.visual),
            applied_tooltip: NativeUpdate::new(status.tooltip()),
            events,
            show: show.id().clone(),
            start: start.id().clone(),
            stop: stop.id().clone(),
            mute: mute.id().clone(),
            monitor: monitor.id().clone(),
            quit: quit.id().clone(),
            profiles,
            profile_items: Vec::new(),
        }
    }

    pub(crate) fn is_available(&self) -> bool {
        self.icon.is_some()
    }

    pub(super) fn set_hidden(&mut self, hidden: bool) {
        self.hidden_timer.set_hidden(hidden);
    }

    pub(super) fn sync_status(&mut self, state: &AppState) {
        let now = Instant::now();
        let status = TrayStatus::from_state(state, &mut self.activity, now);
        let (Some(icon), Some(images)) = (&self.icon, &self.images) else {
            return;
        };
        if self.applied_image.needs_update(&status.visual, now) {
            match icon.set_icon(Some(images.get(status.visual))) {
                Ok(()) => self.applied_image.succeeded(status.visual),
                Err(error) => {
                    if self.applied_image.failed(now) {
                        tracing::warn!(%error, "could not update tray icon; will retry");
                    }
                }
            }
        }
        let tooltip = status.tooltip();
        if self.applied_tooltip.needs_update(&tooltip, now) {
            match icon.set_tooltip(Some(&tooltip)) {
                Ok(()) => self.applied_tooltip.succeeded(tooltip),
                Err(error) => {
                    if self.applied_tooltip.failed(now) {
                        tracing::warn!(%error, "could not update tray tooltip; will retry");
                    }
                }
            }
        }
    }

    fn sync_profiles(&mut self, state: &AppState) {
        if self.profile_items.iter().map(|(_, name)| name).eq(state
            .config
            .profiles
            .iter()
            .map(|profile| &profile.name))
        {
            return;
        }
        for (item, _) in self.profile_items.drain(..) {
            let _ = self.profiles.remove(&item);
        }
        for profile in &state.config.profiles {
            // Native menu labels interpret '&' as a mnemonic.
            let item = MenuItem::new(profile.name.replace('&', "&&"), true, None);
            if self.profiles.append(&item).is_ok() {
                self.profile_items.push((item, profile.name.clone()));
            }
        }
        self.profiles.set_enabled(!self.profile_items.is_empty());
    }

    pub(super) fn process_events(
        &mut self,
        state: &mut AppState,
        window: &mut WindowState,
        ctx: &egui::Context,
    ) {
        self.sync_profiles(state);
        while let Ok(event) = self.events.try_recv() {
            if event.id == self.show {
                window.show(ctx);
            } else if event.id == self.start {
                state.start_engine();
            } else if event.id == self.stop {
                state.stop_engine();
            } else if event.id == self.mute {
                state.toggle_mute();
            } else if event.id == self.monitor {
                state.toggle_monitor();
            } else if event.id == self.quit {
                state.quit_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if let Some((_, name)) = self
                .profile_items
                .iter()
                .find(|(item, _)| event.id == *item.id())
            {
                state.switch_profile(name);
            }
        }
    }
}
