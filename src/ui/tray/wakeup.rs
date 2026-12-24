use eframe::egui;

// Window-associated timers must use a private nonzero ID for both creation
// and removal; SetTimer's return value is not the HWND timer identifier.
#[cfg(windows)]
const HIDDEN_TIMER_ID: usize = 0x4D50;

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

/// Windows suppresses ordinary redraws for hidden windows. A UI-thread timer
/// keeps output activity refreshing through the same paint wakeup as menu events.
pub(super) struct HiddenWindowTimer {
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(windows)]
    timer: usize,
}

impl HiddenWindowTimer {
    pub(super) fn new(_wakeup: &WindowWakeup) -> Self {
        Self {
            #[cfg(windows)]
            hwnd: _wakeup.hwnd,
            #[cfg(windows)]
            timer: 0,
        }
    }

    pub(super) fn set_hidden(&mut self, _hidden: bool) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
            if self.hwnd == 0 {
                return;
            }
            if _hidden && self.timer == 0 {
                // SAFETY: this is the UI thread and the root window is live.
                let created = unsafe {
                    SetTimer(
                        self.hwnd as _,
                        HIDDEN_TIMER_ID,
                        100,
                        Some(wake_hidden_window),
                    )
                };
                if created == 0 {
                    tracing::warn!("could not start hidden tray activity timer");
                } else {
                    self.timer = HIDDEN_TIMER_ID;
                }
            } else if !_hidden && self.timer != 0 {
                // SAFETY: only removes the timer this instance owns.
                unsafe {
                    KillTimer(self.hwnd as _, self.timer);
                }
                self.timer = 0;
            }
        }
    }
}

impl Drop for HiddenWindowTimer {
    fn drop(&mut self) {
        self.set_hidden(false);
    }
}

#[cfg(windows)]
unsafe extern "system" fn wake_hidden_window(
    hwnd: windows_sys::Win32::Foundation::HWND,
    _message: u32,
    _timer: usize,
    _time: u32,
) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_PAINT};
    // SAFETY: Windows supplies this window handle while dispatching its timer.
    // Posting does not show the window or re-enter the egui update.
    unsafe {
        PostMessageW(hwnd, WM_PAINT, 0, 0);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, IsWindowVisible, KillTimer, MSG,
        PM_REMOVE, PeekMessageW, WM_PAINT, WM_TIMER,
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
        let mut timer = HiddenWindowTimer::new(&wakeup);
        timer.set_hidden(true);
        assert_eq!(timer.timer, 0x4D50, "use the private nonzero HWND timer ID");
        let timer_id = timer.timer;
        timer.set_hidden(true);
        assert_eq!(timer.timer, timer_id, "do not allocate a timer each frame");
        // Native timer integration: dispatch WM_TIMER independently of menu
        // wakeups, then require the callback to have posted its own paint.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let mut dispatched = false;
        while std::time::Instant::now() < deadline {
            // SAFETY: this thread owns the hidden window and message storage.
            unsafe {
                let mut message: MSG = std::mem::zeroed();
                if PeekMessageW(&mut message, hwnd, WM_TIMER, WM_TIMER, PM_REMOVE) != 0 {
                    assert_eq!(message.wParam, timer_id);
                    DispatchMessageW(&message);
                    dispatched = true;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            dispatched,
            "hidden timer must dispatch without menu actions"
        );
        // SAFETY: the window is live; drain only its posted paint message.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            assert_ne!(
                PeekMessageW(&mut message, hwnd, WM_PAINT, WM_PAINT, PM_REMOVE),
                0
            );
        }
        timer.set_hidden(false);
        assert_eq!(timer.timer, 0);
        // SAFETY: a second removal must fail because set_hidden stopped it.
        assert_eq!(unsafe { KillTimer(hwnd, timer_id) }, 0);
        timer.set_hidden(true);
        drop(timer);
        // SAFETY: Drop must remove that same owned HWND timer.
        assert_eq!(unsafe { KillTimer(hwnd, timer_id) }, 0);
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
