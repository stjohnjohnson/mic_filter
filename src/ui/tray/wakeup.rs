use eframe::egui;

/// Wake the UI even when its only window is hidden in the tray.
pub(super) struct WindowWakeup {
    ctx: egui::Context,
    #[cfg(windows)]
    hwnd: isize,
}

impl WindowWakeup {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match cc.window_handle().map(|handle| handle.as_raw()) {
                Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
                _ => 0,
            }
        };
        Self {
            ctx: cc.egui_ctx.clone(),
            #[cfg(windows)]
            hwnd,
        }
    }

    pub(super) fn wake(&self) {
        self.ctx.request_repaint();
        #[cfg(windows)]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_PAINT};
            // Hidden Windows windows may not receive normal redraw requests.
            // Post asynchronously so the event loop processes queued tray
            // actions without showing the window or re-entering the UI.
            // SAFETY: the handle belongs to the root window for this app's
            // lifetime. PostMessageW validates it and does not borrow Rust data.
            unsafe {
                PostMessageW(self.hwnd as _, WM_PAINT, 0, 0);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, WM_PAINT,
    };

    #[test]
    fn tray_wakeup_delivers_an_event_without_showing_the_hidden_window() {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: STATIC is a registered system class. All pointers are valid
        // for this call, and this test creates and destroys its own window.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        assert!(!hwnd.is_null(), "could not create a hidden test window");
        let wakeup = WindowWakeup {
            ctx: egui::Context::default(),
            hwnd: hwnd as isize,
        };
        wakeup.wake();
        // SAFETY: MSG accepts an all-zero initialization. The HWND is live and
        // owned by this thread; remove only its posted paint message.
        let (received, visible) = unsafe {
            let mut message: MSG = std::mem::zeroed();
            let received = PeekMessageW(&mut message, hwnd, WM_PAINT, WM_PAINT, PM_REMOVE);
            let visible = IsWindowVisible(hwnd);
            DestroyWindow(hwnd);
            (received, visible)
        };
        assert_ne!(received, 0, "a hidden window must receive the tray wakeup");
        assert_eq!(
            visible, 0,
            "mute/start/profile actions must not show settings"
        );
    }
}
