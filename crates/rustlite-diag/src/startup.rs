use crate::metrics::{now_utc_iso8601, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StartupStatus {
    Enabled,
    Disabled,
}

impl StartupStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            StartupStatus::Enabled => "Activa",
            StartupStatus::Disabled => "Deshabilitada",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartupEntry {
    pub scope: String,
    pub name: String,
    pub status: StartupStatus,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupReport {
    pub schema_version: u32,
    pub captured_at_utc: String,
    pub total_entries: usize,
    pub enabled_entries: usize,
    pub disabled_entries: usize,
    pub entries: Vec<StartupEntry>,
}

pub fn audit_startup() -> Result<StartupReport, String> {
    let entries = collect_startup_entries()?;
    let enabled_entries = entries
        .iter()
        .filter(|e| e.status == StartupStatus::Enabled)
        .count();
    let disabled_entries = entries.len().saturating_sub(enabled_entries);

    Ok(StartupReport {
        schema_version: SCHEMA_VERSION,
        captured_at_utc: now_utc_iso8601(),
        total_entries: entries.len(),
        enabled_entries,
        disabled_entries,
        entries,
    })
}

pub fn print_startup_report(report: &StartupReport) {
    println!("=== Win11-RustLite | Auditoria de Inicio (Run HKCU/HKLM) ===");
    println!("UTC              : {}", report.captured_at_utc);
    println!(
        "Resumen          : {} entradas ({} activas | {} deshabilitadas)",
        report.total_entries, report.enabled_entries, report.disabled_entries
    );

    if report.entries.is_empty() {
        println!();
        println!("No se encontraron entradas en las claves Run auditadas.");
        return;
    }

    println!();
    println!(
        "{:<12} {:<14} {:<26} {}",
        "Ambito", "Estado", "Nombre", "Comando (sanitizado)"
    );
    println!("{}", "-".repeat(92));
    for e in &report.entries {
        println!(
            "{:<12} {:<14} {:<26} {}",
            e.scope,
            e.status.as_str(),
            truncate_display(&e.name, 26),
            e.command
        );
    }
}

fn truncate_display(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() && max_chars > 3 {
        let short: String = taken.chars().take(max_chars - 3).collect();
        format!("{short}...")
    } else {
        taken
    }
}

/// Interpreta el primer byte de `StartupApproved\Run` en Windows 10/11.
/// Valores pares (`0x02`, `0x06`, `0x00`) indican entrada habilitada;
/// valores impares (`0x03`, `0x07`, `0x05`) indican entrada deshabilitada.
pub fn parse_startup_approved_flag(bytes: &[u8]) -> StartupStatus {
    match bytes.first() {
        Some(first) if first % 2 == 1 => StartupStatus::Disabled,
        _ => StartupStatus::Enabled,
    }
}

/// Redacta rutas de perfil de usuario (`C:\Users\<nombre>\...`) para evitar
/// exponer nombres de usuario reales en reportes o JSON compartidos.
pub fn sanitize_user_paths(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let needle = "\\users\\";
    let mut result = String::with_capacity(input.len());
    let mut cursor = 0usize;

    while let Some(rel_pos) = lower[cursor..].find(needle) {
        let start = cursor + rel_pos;
        let user_start = start + needle.len();
        result.push_str(&input[cursor..user_start]);

        let rest = &input[user_start..];
        let user_len = rest
            .find(|c: char| matches!(c, '\\' | '/' | '"' | '\'' | ' ' | '\t' | ',' | ';'))
            .unwrap_or(rest.len());

        let segment = &rest[..user_len];
        let is_public = segment.eq_ignore_ascii_case("public")
            || segment.eq_ignore_ascii_case("default")
            || segment.eq_ignore_ascii_case("<user>");

        if user_len == 0 || is_public {
            result.push_str(segment);
        } else {
            result.push_str("<USER>");
        }

        cursor = user_start + user_len;
    }

    result.push_str(&input[cursor..]);
    result
}

#[cfg(windows)]
mod win_reg {
    use super::{parse_startup_approved_flag, sanitize_user_paths, StartupEntry, StartupStatus};
    use std::collections::HashMap;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ, REG_BINARY, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    };

    /// Guard RAII sobre `HKEY`: garantiza que la clave se cierra con `RegCloseKey` al salir de ámbito.
    struct RegKeyGuard(HKEY);

    impl RegKeyGuard {
        fn open_read(root: HKEY, subkey: &str) -> Option<Self> {
            let wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
            let mut hkey = HKEY::default();
            // SAFETY: `wide` es UTF-16 terminado en NUL y `hkey` es una referencia válida de salida.
            let status = unsafe {
                RegOpenKeyExW(root, PCWSTR(wide.as_ptr()), Some(0), KEY_READ, &mut hkey)
            };
            if status == ERROR_SUCCESS {
                Some(Self(hkey))
            } else {
                None
            }
        }
    }

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            // SAFETY: `self.0` fue abierto exitosamente por `RegOpenKeyExW` y solo se cierra aquí.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    struct RawRegValue {
        name: String,
        kind: REG_VALUE_TYPE,
        data: Vec<u8>,
    }

    fn enum_values(root: HKEY, subkey: &str) -> Vec<RawRegValue> {
        let Some(guard) = RegKeyGuard::open_read(root, subkey) else {
            return Vec::new();
        };

        let mut values = Vec::new();
        let mut index: u32 = 0;

        loop {
            let mut name_buf = vec![0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let mut data_buf = vec![0u8; 1024];
            let mut data_len = data_buf.len() as u32;
            let mut kind = REG_VALUE_TYPE::default();

            // SAFETY: buffers y longitudes coinciden exactamente con el tamaño asignado.
            let mut status = unsafe {
                RegEnumValueW(
                    guard.0,
                    index,
                    Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    Some(&mut kind.0),
                    Some(data_buf.as_mut_ptr()),
                    Some(&mut data_len),
                )
            };

            if status == ERROR_MORE_DATA {
                name_buf.resize(name_len as usize + 1, 0);
                name_len = name_buf.len() as u32;
                data_buf.resize(data_len as usize + 2, 0);
                data_len = data_buf.len() as u32;

                // SAFETY: buffers redimensionados según el tamaño requerido por Win32.
                status = unsafe {
                    RegEnumValueW(
                        guard.0,
                        index,
                        Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                        &mut name_len,
                        None,
                        Some(&mut kind.0),
                        Some(data_buf.as_mut_ptr()),
                        Some(&mut data_len),
                    )
                };
            }

            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status != ERROR_SUCCESS {
                break;
            }

            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            data_buf.truncate(data_len as usize);
            values.push(RawRegValue {
                name,
                kind,
                data: data_buf,
            });
            index = index.saturating_add(1);
        }

        values
    }

    fn decode_utf16_bytes(bytes: &[u8]) -> String {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
            .trim_end_matches('\0')
            .trim()
            .to_string()
    }

    fn read_approved_map(root: HKEY, subkey: &str) -> HashMap<String, StartupStatus> {
        let mut map = HashMap::new();
        for val in enum_values(root, subkey) {
            if val.kind == REG_BINARY {
                let status = parse_startup_approved_flag(&val.data);
                map.insert(val.name.to_ascii_lowercase(), status);
            }
        }
        map
    }

    pub fn collect_startup_entries() -> Result<Vec<StartupEntry>, String> {
        let sources: [(&str, HKEY, &str, &str); 3] = [
            (
                "HKCU\\Run",
                HKEY_CURRENT_USER,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            ),
            (
                "HKLM\\Run",
                HKEY_LOCAL_MACHINE,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            ),
            (
                "HKLM\\Run32",
                HKEY_LOCAL_MACHINE,
                r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
            ),
        ];

        let mut entries = Vec::new();
        for (scope, root, run_key, approved_key) in sources {
            let approved = read_approved_map(root, approved_key);
            for val in enum_values(root, run_key) {
                if val.name.is_empty() {
                    continue;
                }
                if val.kind != REG_SZ && val.kind != REG_EXPAND_SZ {
                    continue;
                }
                let raw_cmd = decode_utf16_bytes(&val.data);
                let command = sanitize_user_paths(&raw_cmd);
                let status = approved
                    .get(&val.name.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(StartupStatus::Enabled);

                entries.push(StartupEntry {
                    scope: scope.to_string(),
                    name: val.name,
                    status,
                    command,
                });
            }
        }

        entries.sort_by(|a, b| {
            a.scope
                .cmp(&b.scope)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });

        Ok(entries)
    }
}

#[cfg(windows)]
fn collect_startup_entries() -> Result<Vec<StartupEntry>, String> {
    win_reg::collect_startup_entries()
}

#[cfg(not(windows))]
fn collect_startup_entries() -> Result<Vec<StartupEntry>, String> {
    Err("audit-startup solo esta soportado en Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_startup_approved_flags() {
        assert_eq!(
            parse_startup_approved_flag(&[0x02, 0x00, 0x00, 0x00]),
            StartupStatus::Enabled
        );
        assert_eq!(
            parse_startup_approved_flag(&[0x06, 0x00, 0x00, 0x00]),
            StartupStatus::Enabled
        );
        assert_eq!(
            parse_startup_approved_flag(&[0x03, 0x00, 0x00, 0x00]),
            StartupStatus::Disabled
        );
        assert_eq!(
            parse_startup_approved_flag(&[0x07, 0x00, 0x00, 0x00]),
            StartupStatus::Disabled
        );
        assert_eq!(parse_startup_approved_flag(&[]), StartupStatus::Enabled);
    }

    #[test]
    fn sanitizes_user_profile_paths_preserving_public() {
        let raw = r#""C:\Users\alice\AppData\Local\Microsoft\OneDrive\OneDrive.exe" /background"#;
        assert_eq!(
            sanitize_user_paths(raw),
            r#""C:\Users\<USER>\AppData\Local\Microsoft\OneDrive\OneDrive.exe" /background"#
        );

        let public = r#"C:\Users\Public\Tools\app.exe --arg "D:\USERS\Bob\file.txt""#;
        assert_eq!(
            sanitize_user_paths(public),
            r#"C:\Users\Public\Tools\app.exe --arg "D:\USERS\<USER>\file.txt""#
        );
    }
}
