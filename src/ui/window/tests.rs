use super::*;
use egui::{RawInput, ViewportCommand as Command, ViewportEvent, ViewportId};

fn frame(
    ctx: &egui::Context,
    minimized: bool,
    close: bool,
    update: impl FnMut(&egui::Context),
) -> Vec<Command> {
    let mut input = RawInput::default();
    let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
    viewport.minimized = Some(minimized);
    if close {
        viewport.events.push(ViewportEvent::Close);
    }
    ctx.run(input, update).viewport_output[&ViewportId::ROOT]
        .commands
        .clone()
}

#[test]
fn windows_minimize_hides_the_window_instead_of_leaving_a_taskbar_window() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(true, false);
    let commands = frame(&ctx, true, false, |ctx| window.update(ctx, false, true));
    assert!(commands.contains(&Command::Visible(false)));
    assert!(!commands.contains(&Command::Close));
}

#[test]
fn closing_settings_is_cancelled_and_hides_to_the_tray() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(true, false);
    let commands = frame(&ctx, false, true, |ctx| window.update(ctx, false, true));
    assert!(commands.contains(&Command::CancelClose));
    assert!(commands.contains(&Command::Visible(false)));
}

#[test]
fn start_in_tray_hides_after_the_frameworks_first_frame_show() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(true, true);
    let commands = frame(&ctx, false, false, |ctx| window.update(ctx, false, true));
    assert!(commands.contains(&Command::Visible(false)));
    let commands = frame(&ctx, false, false, |ctx| {
        window.show(ctx);
        window.update(ctx, false, true);
    });
    assert!(commands.contains(&Command::Visible(true)));
    assert!(!commands.contains(&Command::Visible(false)));
}

#[test]
fn open_settings_restores_focus_without_rehiding_on_stale_minimized_input() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(true, false);
    frame(&ctx, true, false, |ctx| window.update(ctx, false, true));
    let commands = frame(&ctx, true, false, |ctx| {
        window.show(ctx);
        window.update(ctx, false, true);
    });
    assert!(commands.contains(&Command::Minimized(false)));
    assert!(commands.contains(&Command::Visible(true)));
    assert!(commands.contains(&Command::Focus));
    assert!(!commands.contains(&Command::Visible(false)));
    let commands = frame(&ctx, true, false, |ctx| window.update(ctx, false, true));
    assert!(!commands.contains(&Command::Visible(false)));
    frame(&ctx, false, false, |ctx| window.update(ctx, false, true));
    let commands = frame(&ctx, true, false, |ctx| window.update(ctx, false, true));
    assert!(commands.contains(&Command::Visible(false)));
}

#[test]
fn explicit_quit_closes_even_when_hidden_or_a_close_event_is_pending() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(true, true);
    frame(&ctx, false, false, |ctx| window.update(ctx, false, true));
    let commands = frame(&ctx, false, true, |ctx| window.update(ctx, true, true));
    assert!(commands.contains(&Command::Close));
    assert!(!commands.contains(&Command::CancelClose));
}

#[test]
fn unavailable_tray_keeps_startup_and_hide_actions_recoverable() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(false, true);
    let commands = frame(&ctx, true, true, |ctx| {
        window.hide(ctx);
        window.update(ctx, false, true);
    });
    assert!(!commands.contains(&Command::Visible(false)));
    assert!(!commands.contains(&Command::CancelClose));
}

#[test]
fn macos_normal_minimize_is_preserved_but_explicit_hide_works() {
    let ctx = egui::Context::default();
    let mut window = WindowState::new(true, false);
    let commands = frame(&ctx, true, false, |ctx| window.update(ctx, false, false));
    assert!(!commands.contains(&Command::Visible(false)));
    let commands = frame(&ctx, false, false, |ctx| window.hide(ctx));
    assert!(commands.contains(&Command::Visible(false)));
}
