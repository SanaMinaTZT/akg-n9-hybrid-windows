const RUN_VALUE_NAME: &str = "AKG N9 Hybrid for Windows";

pub fn format_run_command(exe_path: &str) -> Result<String, String> {
    let trimmed = exe_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('"') {
        return Err("INVALID_EXE_PATH".to_string());
    }
    Ok(format!("\"{trimmed}\" --minimized"))
}

pub fn has_minimized_arg(args: &[String]) -> bool {
    args.iter().any(|a| a == "--minimized")
}

#[cfg(windows)]
mod win_autostart {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
    };

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    struct RegKeyGuard(HKEY);

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    RegCloseKey(self.0);
                }
            }
        }
    }

    fn open_run_key(access: u32) -> Result<RegKeyGuard, u32> {
        let subkey = to_wide(RUN_SUBKEY);
        let mut hkey: HKEY = ptr::null_mut();
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut hkey) };
        if rc == ERROR_SUCCESS {
            Ok(RegKeyGuard(hkey))
        } else {
            Err(rc)
        }
    }

    pub fn is_enabled() -> bool {
        let Ok(key) = open_run_key(KEY_QUERY_VALUE) else {
            return false;
        };
        let name = to_wide(RUN_VALUE_NAME);
        let mut data_len: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                name.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                &mut data_len,
            )
        };
        rc == ERROR_SUCCESS && data_len > 2
    }

    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let key = open_run_key(KEY_SET_VALUE | KEY_QUERY_VALUE)
            .map_err(|rc| format!("REG_OPEN_FAILED:{rc}"))?;
        let name = to_wide(RUN_VALUE_NAME);
        if !enabled {
            let rc = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
            if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            return Err(format!("REG_DELETE_FAILED:{rc}"));
        }
        let exe = std::env::current_exe().map_err(|e| format!("CURRENT_EXE_FAILED:{e}"))?;
        let cmd = format_run_command(&exe.to_string_lossy())?;
        let wide_val = to_wide(&cmd);
        let byte_len = (wide_val.len() * std::mem::size_of::<u16>()) as u32;
        let rc = unsafe {
            RegSetValueExW(
                key.0,
                name.as_ptr(),
                0,
                REG_SZ,
                wide_val.as_ptr() as *const u8,
                byte_len,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("REG_WRITE_FAILED:{rc}"))
        }
    }
}

#[cfg(windows)]
pub use win_autostart::{is_enabled, set_enabled};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_run_command_quotes_spaces_and_rejects_bad_paths() {
        assert_eq!(
            format_run_command(r"C:\Program Files\AKG N9 Hybrid\akg-n9-hybrid-windows.exe").unwrap(),
            "\"C:\\Program Files\\AKG N9 Hybrid\\akg-n9-hybrid-windows.exe\" --minimized"
        );
        assert_eq!(format_run_command("").unwrap_err(), "INVALID_EXE_PATH");
        assert_eq!(format_run_command("bad\"path.exe").unwrap_err(), "INVALID_EXE_PATH");
        assert_eq!(format_run_command("bad\0path.exe").unwrap_err(), "INVALID_EXE_PATH");
    }

    #[test]
    fn test_has_minimized_arg() {
        assert!(has_minimized_arg(&["app.exe".to_string(), "--minimized".to_string()]));
        assert!(!has_minimized_arg(&["app.exe".to_string()]));
    }
}
