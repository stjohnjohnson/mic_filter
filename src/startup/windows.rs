use std::{os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

use anyhow::{Context, Result, ensure};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    },
};

use super::Status;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Mic Processor";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn command(path: &Path) -> Result<Vec<u16>> {
    let path: Vec<u16> = path.as_os_str().encode_wide().collect();
    ensure!(
        !path.is_empty() && !path.contains(&0) && !path.contains(&(b'"' as u16)),
        "The executable path cannot be used for launch at login."
    );
    // Run-key commands are limited to 260 characters. Always quote the entire
    // executable path so spaces cannot change which program Windows executes.
    ensure!(
        path.len() + 2 <= 260,
        "Move Mic Processor to a shorter path before enabling launch at login."
    );
    Ok(std::iter::once(b'"' as u16)
        .chain(path)
        .chain([b'"' as u16, 0])
        .collect())
}

fn check(code: u32) -> Result<()> {
    if code != ERROR_SUCCESS {
        return Err(std::io::Error::from_raw_os_error(code as i32).into());
    }
    Ok(())
}

pub(super) fn status() -> Result<Status> {
    let key = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    let mut size = 0;
    // SAFETY: null-terminated UTF-16 inputs; a null data pointer queries size
    // only and does not change the current user's registry.
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    if matches!(code, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(Status::Disabled);
    }
    check(code).context("Could not read the Windows startup entry")?;
    Ok(Status::Enabled)
}

pub(super) fn set_enabled(enabled: bool) -> Result<Status> {
    let key = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    let code = if enabled {
        let executable = std::env::current_exe().context("Could not find this executable")?;
        let data = command(&executable)?;
        // SAFETY: REG_SZ data includes its UTF-16 terminator and byte count.
        // This touches only our named value under the current user's Run key.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * size_of::<u16>()) as u32,
            )
        }
    } else {
        // SAFETY: only our value is removed, leaving the key and other apps intact.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    };
    if !enabled && matches!(code, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(Status::Disabled);
    }
    check(code).context("Could not update the Windows startup entry")?;
    status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_quotes_the_whole_unicode_path_and_terminates_it() {
        let path = r"C:\Users\Zoë\Mic Processor\mic_filter.exe";
        let data = command(Path::new(path)).unwrap();
        assert_eq!(data.last(), Some(&0));
        assert_eq!(
            String::from_utf16(&data[..data.len() - 1]).unwrap(),
            format!("\"{path}\"")
        );
    }

    #[test]
    fn startup_command_rejects_invalid_or_overlong_paths() {
        for path in [
            String::new(),
            "bad\0path".into(),
            "bad\"path".into(),
            "x".repeat(259),
        ] {
            assert!(command(Path::new(&path)).is_err());
        }
        assert_eq!(command(Path::new(&"x".repeat(258))).unwrap().len(), 261);
    }
}
