use crate::icons::{AppAppearance, app_png};
use anyhow::{Context, Result, ensure};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{io::Cursor, ptr::null_mut};
use windows_sys::Win32::{
    System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    UI::{
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        WindowsAndMessaging::{
            CreateIconFromResourceEx, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, IsWindow,
            LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
        },
    },
};

struct OwnedIcon(HICON);
impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: this handle was created without LR_SHARED and is owned here.
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

struct IconPair {
    _big: OwnedIcon,
    _small: OwnedIcon,
    dpi: u32,
}

pub(super) struct NativeIcons {
    hwnd: isize,
    pair: Option<IconPair>,
}

impl NativeIcons {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Result<Self> {
        let RawWindowHandle::Win32(handle) = cc.window_handle()?.as_raw() else {
            anyhow::bail!("missing Win32 root window");
        };
        Ok(Self {
            hwnd: handle.hwnd.get(),
            pair: None,
        })
    }

    pub(super) fn appearance(&self) -> Option<AppAppearance> {
        let key: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        let name: Vec<u16> = "SystemUsesLightTheme\0".encode_utf16().collect();
        let mut value = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: read-only DWORD lookup into a correctly sized stack buffer.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&mut value as *mut u32).cast(),
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }
        match value {
            0 => Some(AppAppearance::Dark),
            1 => Some(AppAppearance::Light),
            _ => None,
        }
    }

    fn dpi(&self) -> u32 {
        // SAFETY: a read-only query; a missing window falls back to the base DPI.
        unsafe { GetDpiForWindow(self.hwnd as _) }.max(96)
    }

    pub(super) fn needs_update(&self) -> bool {
        self.pair.as_ref().is_none_or(|pair| pair.dpi != self.dpi())
    }

    pub(super) fn apply(&mut self, appearance: AppAppearance) -> Result<()> {
        // SAFETY: handles are validated before message delivery; getters are read-only.
        let hwnd = self.hwnd as _;
        ensure!(unsafe { IsWindow(hwnd) } != 0, "app window is unavailable");
        let dpi = self.dpi();
        let image = image::load_from_memory(app_png(appearance))?.into_rgba8();
        let create = |metric| -> Result<OwnedIcon> {
            let size = unsafe { GetSystemMetricsForDpi(metric, dpi) }.max(16) as u32;
            let pixels =
                image::imageops::resize(&image, size, size, image::imageops::FilterType::Lanczos3);
            let mut data = Cursor::new(Vec::new());
            pixels.write_to(&mut data, image::ImageFormat::Png)?;
            let mut bytes = data.into_inner();
            // SAFETY: CreateIconFromResourceEx supports PNG icon data and copies it.
            let icon = unsafe {
                CreateIconFromResourceEx(
                    bytes.as_mut_ptr(),
                    bytes.len() as u32,
                    1,
                    0x0003_0000,
                    size as i32,
                    size as i32,
                    LR_DEFAULTCOLOR,
                )
            };
            ensure!(
                !icon.is_null(),
                "create app icon: {}",
                std::io::Error::last_os_error()
            );
            Ok(OwnedIcon(icon))
        };
        let big = create(SM_CXICON).context("large app icon")?;
        let small = create(SM_CXSMICON).context("small app icon")?;
        // SAFETY: the HWND is live and both new icons stay owned until replaced.
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big.0 as isize);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small.0 as isize);
        }
        self.pair = Some(IconPair {
            _big: big,
            _small: small,
            dpi,
        });
        Ok(())
    }
}

impl Drop for NativeIcons {
    fn drop(&mut self) {
        let hwnd = self.hwnd as _;
        // SAFETY: detach our icons before their owning fields release handles.
        unsafe {
            if self.pair.is_some() && IsWindow(hwnd) != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, 0);
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WM_GETICON},
    };

    fn hidden_window() -> HWND {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: STATIC is a built-in class, and this test owns the hidden window.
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
        assert!(!hwnd.is_null());
        hwnd
    }

    #[test]
    fn theme_switch_updates_large_and_small_icons_and_releases_them_on_drop() {
        let hwnd = hidden_window();
        let mut icons = NativeIcons {
            hwnd: hwnd as isize,
            pair: None,
        };
        for appearance in [
            AppAppearance::Light,
            AppAppearance::Dark,
            AppAppearance::Light,
        ] {
            icons.apply(appearance).unwrap();
            // SAFETY: queries against this test's live window do not retain handles.
            unsafe {
                assert_ne!(SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0), 0);
                assert_ne!(SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0), 0);
            }
        }
        drop(icons);
        // SAFETY: our icon owner detached its handles; the window is still live.
        unsafe {
            assert_eq!(SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0), 0);
            assert_eq!(SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0), 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn controller_refreshes_stale_dpi_without_a_theme_change() {
        let hwnd = hidden_window();
        let mut controller = super::super::AppIconController {
            native: NativeIcons {
                hwnd: hwnd as isize,
                pair: None,
            },
            applied: None,
            next_poll: None,
            failed: false,
        };
        let ctx = eframe::egui::Context::default();
        controller.sync(&ctx);
        let appearance = controller.applied;
        let dpi = controller.native.dpi();
        let pair = controller.native.pair.as_mut().unwrap();
        let old_handles = (pair._big.0, pair._small.0);
        // Model a previously installed pair from another monitor's scale.
        pair.dpi = if dpi == 192 { 96 } else { 192 };
        controller.next_poll = None;
        controller.sync(&ctx);
        assert_eq!(controller.applied, appearance);
        let pair = controller.native.pair.as_ref().unwrap();
        assert_eq!(pair.dpi, dpi);
        let new_handles = (pair._big.0, pair._small.0);
        assert_ne!(old_handles.0, new_handles.0);
        assert_ne!(old_handles.1, new_handles.1);
        // SAFETY: this test owns the window and the controller owns its icons.
        unsafe {
            assert_eq!(
                SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0),
                new_handles.0 as isize
            );
            assert_eq!(
                SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0),
                new_handles.1 as isize
            );
        }
        controller.next_poll = None;
        controller.sync(&ctx);
        let pair = controller.native.pair.as_ref().unwrap();
        assert_eq!((pair._big.0, pair._small.0), new_handles);
        drop(controller);
        // SAFETY: the controller detached its icons before window destruction.
        unsafe { DestroyWindow(hwnd) };
    }
}
