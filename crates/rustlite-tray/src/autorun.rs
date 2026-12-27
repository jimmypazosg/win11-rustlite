use std::path::Path;

pub const AUTORUN_VALUE_NAME: &str = "Win11RustLiteTray";

pub fn format_autorun_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

#[cfg(windows)]
mod win_autorun {
    use super::{format_autorun_command, AUTORUN_VALUE_NAME};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
    };

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    struct RegKeyGuard(HKEY);

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            // SAFETY: handle abierto por RegOpenKeyExW.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_autorun_enabled() -> bool {
        let subkey_w = to_wide(RUN_SUBKEY);
        let value_w = to_wide(AUTORUN_VALUE_NAME);
        let mut hkey = HKEY::default();

        // SAFETY: lectura segura de HKCU\...\Run.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                Some(0),
                KEY_READ,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return false;
        }
        let _guard = RegKeyGuard(hkey);

        let mut size: u32 = 0;
        let q = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(value_w.as_ptr()),
                None,
                None,
                None,
                Some(&mut size),
            )
        };
        q == ERROR_SUCCESS && size > 0
    }

    pub fn set_autorun_enabled(enable: bool) -> Result<(), String> {
        let subkey_w = to_wide(RUN_SUBKEY);
        let value_w = to_wide(AUTORUN_VALUE_NAME);
        let mut hkey = HKEY::default();

        // SAFETY: apertura con KEY_SET_VALUE en HKCU\...\Run (no requiere administrador).
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return Err("No se pudo abrir HKCU\\...\\Run para escritura".to_string());
        }
        let _guard = RegKeyGuard(hkey);

        if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("No se pudo obtener la ruta del ejecutable: {e}"))?;
            let cmd = format_autorun_command(&exe);
            let wide: Vec<u16> = to_wide(&cmd);
            let bytes: &[u8] =
                unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
            let res = unsafe {
                RegSetValueExW(hkey, PCWSTR(value_w.as_ptr()), Some(0), REG_SZ, Some(bytes))
            };
            if res != ERROR_SUCCESS {
                return Err("No se pudo escribir el valor de inicio automatico".to_string());
            }
        } else {
            let _ = unsafe { RegDeleteValueW(hkey, PCWSTR(value_w.as_ptr())) };
        }

        Ok(())
    }
}

#[cfg(windows)]
pub fn is_autorun_enabled() -> bool {
    win_autorun::is_autorun_enabled()
}

#[cfg(windows)]
pub fn toggle_autorun() -> Result<bool, String> {
    let next = !is_autorun_enabled();
    win_autorun::set_autorun_enabled(next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn quotes_executable_path_for_run_key() {
        let path = PathBuf::from(r"C:\Lab\rustlite-tray.exe");
        assert_eq!(format_autorun_command(&path), r#""C:\Lab\rustlite-tray.exe""#);
    }
}
