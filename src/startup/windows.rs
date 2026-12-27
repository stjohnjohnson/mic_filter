use std::{os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

use anyhow::{Context, Result, ensure};
use windows_sys::Win32::{
    Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
        ERROR_UNSUPPORTED_TYPE,
    },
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

// The production entry uses HKCU's Run key. Tests use unique disposable keys
// under HKCU\Software and exercise these same native reads and mutations.
struct StartupEntry {
    key: Vec<u16>,
    name: Vec<u16>,
}

impl StartupEntry {
    fn new(key: &str, name: &str) -> Self {
        Self {
            key: wide(key),
            name: wide(name),
        }
    }

    fn status(&self, executable: &Path) -> Result<Status> {
        // Our maximum supported command is 260 UTF-16 units plus terminator.
        // Larger/other-typed values are removable registrations, not a match.
        let mut data = [0u16; 261];
        let mut size = std::mem::size_of_val(&data) as u32;
        // SAFETY: null-terminated inputs and a writable, correctly sized buffer.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                self.key.as_ptr(),
                self.name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut size,
            )
        };
        match code {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Ok(Status::Disabled),
            ERROR_MORE_DATA | ERROR_UNSUPPORTED_TYPE => return Ok(Status::OtherCommand),
            _ => check(code).context("Could not read the Windows startup entry")?,
        }
        let length = size as usize / size_of::<u16>();
        if !(size as usize).is_multiple_of(size_of::<u16>()) || length > data.len() {
            return Ok(Status::OtherCommand);
        }
        Ok(
            if command(executable).is_ok_and(|expected| expected == data[..length]) {
                Status::Enabled
            } else {
                Status::OtherCommand
            },
        )
    }

    fn enable(&self, executable: &Path) -> Result<Status> {
        let data = command(executable)?;
        // SAFETY: REG_SZ includes a terminator and byte count. Only our named
        // value is changed; RegSetKeyValueW creates the subkey if it is absent.
        let code = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                self.key.as_ptr(),
                self.name.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * size_of::<u16>()) as u32,
            )
        };
        check(code).context("Could not update the Windows startup entry")?;
        self.status(executable)
    }

    fn disable(&self) -> Result<Status> {
        // SAFETY: remove only our value; leave the key and other values intact.
        let code =
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, self.key.as_ptr(), self.name.as_ptr()) };
        if !matches!(code, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            check(code).context("Could not update the Windows startup entry")?;
        }
        Ok(Status::Disabled)
    }
}

pub(super) fn status() -> Result<Status> {
    let executable = std::env::current_exe().context("Could not find this executable")?;
    StartupEntry::new(RUN_KEY, VALUE_NAME).status(&executable)
}

pub(super) fn set_enabled(enabled: bool) -> Result<Status> {
    let entry = StartupEntry::new(RUN_KEY, VALUE_NAME);
    if enabled {
        let executable = std::env::current_exe().context("Could not find this executable")?;
        entry.enable(&executable)
    } else {
        entry.disable()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::System::Registry::{REG_DWORD, RegDeleteTreeW};

    // Never use the real Run key in tests. Every fixture owns and removes its
    // unique HKCU Software subkey, including on assertion failure.
    struct RegistryFixture(String);

    impl RegistryFixture {
        fn new() -> Self {
            Self(format!(
                r"Software\MicProcessor-StartupTests-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
            ))
        }

        fn entry(&self, name: &str) -> StartupEntry {
            StartupEntry::new(&self.0, name)
        }

        fn write_raw(&self, name: &str, kind: u32, data: &[u16]) {
            let key = wide(&self.0);
            let name = wide(name);
            // SAFETY: inputs and data are live for the call, with a byte count.
            // The fixture key is outside all OS startup-registration locations.
            let code = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    kind,
                    data.as_ptr().cast(),
                    std::mem::size_of_val(data) as u32,
                )
            };
            check(code).unwrap();
        }
    }

    impl Drop for RegistryFixture {
        fn drop(&mut self) {
            let key = wide(&self.0);
            // SAFETY: remove only this fixture's unique disposable subtree.
            unsafe {
                RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr());
            }
        }
    }

    #[test]
    fn registry_round_trip_detects_moved_copies_and_preserves_other_values() {
        let fixture = RegistryFixture::new();
        let entry = fixture.entry(VALUE_NAME);
        let other = fixture.entry("Another app");
        let original = Path::new(r"C:\Users\Zoë\Mic Processor\mic_filter.exe");
        let moved = Path::new(r"C:\New location\mic_filter.exe");
        let other_path = Path::new(r"C:\Another app.exe");

        assert_eq!(entry.status(original).unwrap(), Status::Disabled);
        assert_eq!(entry.disable().unwrap(), Status::Disabled);
        assert_eq!(other.enable(other_path).unwrap(), Status::Enabled);
        assert_eq!(entry.enable(original).unwrap(), Status::Enabled);
        assert_eq!(entry.status(moved).unwrap(), Status::OtherCommand);
        assert_eq!(entry.enable(moved).unwrap(), Status::Enabled);
        assert_eq!(entry.status(original).unwrap(), Status::OtherCommand);
        assert_eq!(entry.disable().unwrap(), Status::Disabled);
        assert_eq!(entry.status(moved).unwrap(), Status::Disabled);
        assert_eq!(entry.disable().unwrap(), Status::Disabled);
        assert_eq!(other.status(other_path).unwrap(), Status::Enabled);
    }

    #[test]
    fn unexpected_registry_values_remain_removable() {
        let fixture = RegistryFixture::new();
        let entry = fixture.entry(VALUE_NAME);
        let executable = Path::new(r"C:\mic_filter.exe");
        fixture.write_raw(VALUE_NAME, REG_DWORD, &[1, 0]);
        assert_eq!(entry.status(executable).unwrap(), Status::OtherCommand);
        assert_eq!(entry.disable().unwrap(), Status::Disabled);
        fixture.write_raw(VALUE_NAME, REG_SZ, &wide(&"x".repeat(600)));
        assert_eq!(entry.status(executable).unwrap(), Status::OtherCommand);
        assert_eq!(entry.disable().unwrap(), Status::Disabled);
    }

    #[test]
    fn invalid_new_command_leaves_the_existing_registry_value_intact() {
        let fixture = RegistryFixture::new();
        let entry = fixture.entry(VALUE_NAME);
        let original = Path::new(r"C:\mic_filter.exe");
        assert_eq!(entry.enable(original).unwrap(), Status::Enabled);
        assert!(entry.enable(Path::new(&"x".repeat(259))).is_err());
        assert_eq!(entry.status(original).unwrap(), Status::Enabled);
    }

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
