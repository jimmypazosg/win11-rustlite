use std::collections::HashMap;

pub const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;
pub const BYTES_PER_GIB: f64 = 1024.0 * 1024.0 * 1024.0;
pub const MAX_TOOLTIP_CHARS: usize = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureLevel {
    Green,
    Amber,
    Red,
}

impl PressureLevel {
    /// Clasifica la presion de memoria segun el porcentaje de RAM fisica usada.
    pub fn from_used_pct(used_pct: f64) -> Self {
        if used_pct >= 85.0 {
            PressureLevel::Red
        } else if used_pct >= 70.0 {
            PressureLevel::Amber
        } else {
            PressureLevel::Green
        }
    }

    /// Color RGB (R, G, B) para dibujar el icono dinamico 16x16.
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            PressureLevel::Green => (34, 197, 94),
            PressureLevel::Amber => (245, 158, 11),
            PressureLevel::Red => (239, 68, 68),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MemoryReading {
    pub physical_used_bytes: u64,
    pub physical_total_bytes: u64,
    pub commit_used_bytes: u64,
    pub commit_limit_bytes: u64,
    pub processes: u32,
}

impl MemoryReading {
    pub fn ram_used_pct(&self) -> f64 {
        if self.physical_total_bytes == 0 {
            return 0.0;
        }
        (self.physical_used_bytes as f64 / self.physical_total_bytes as f64) * 100.0
    }

    pub fn pressure(&self) -> PressureLevel {
        PressureLevel::from_used_pct(self.ram_used_pct())
    }

    pub fn format_tooltip(&self) -> String {
        let ram_used = self.physical_used_bytes as f64 / BYTES_PER_GIB;
        let ram_total = self.physical_total_bytes as f64 / BYTES_PER_GIB;
        let commit_used = self.commit_used_bytes as f64 / BYTES_PER_GIB;
        let commit_limit = self.commit_limit_bytes as f64 / BYTES_PER_GIB;
        let pct = self.ram_used_pct().round() as u32;

        let text = format!(
            "Win11-RustLite\nRAM: {ram_used:.1}/{ram_total:.1} GB ({pct}%)\nCommit: {commit_used:.1}/{commit_limit:.1} GB | {proc} proc",
            proc = self.processes
        );
        text.chars().take(MAX_TOOLTIP_CHARS).collect()
    }

    pub fn format_menu_summary(&self) -> String {
        let ram_used = self.physical_used_bytes as f64 / BYTES_PER_GIB;
        let ram_total = self.physical_total_bytes as f64 / BYTES_PER_GIB;
        let commit_used = self.commit_used_bytes as f64 / BYTES_PER_GIB;
        let pct = self.ram_used_pct().round() as u32;

        format!(
            "RAM: {ram_used:.1}/{ram_total:.1} GB ({pct}%) | Commit: {commit_used:.1} GB | {} proc",
            self.processes
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopProcessGroup {
    pub name: String,
    pub instances: u32,
    pub working_set_bytes: u64,
}

impl TopProcessGroup {
    pub fn format_menu_line(&self) -> String {
        let mib = self.working_set_bytes as f64 / BYTES_PER_MIB;
        if self.instances > 1 {
            format!("  {} ({}) — {:.0} MB", self.name, self.instances, mib)
        } else {
            format!("  {} — {:.0} MB", self.name, mib)
        }
    }
}

pub fn normalize_proc_name(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

/// Agrupa procesos por nombre normalizado y devuelve el Top `limit` por Working Set.
pub fn aggregate_top_processes(
    samples: &[(String, u64)],
    limit: usize,
) -> Vec<TopProcessGroup> {
    let mut map: HashMap<String, TopProcessGroup> = HashMap::new();
    for (raw_name, ws) in samples {
        if *ws == 0 {
            continue;
        }
        let name = normalize_proc_name(raw_name);
        if name.is_empty() {
            continue;
        }
        map.entry(name.clone())
            .and_modify(|g| {
                g.instances = g.instances.saturating_add(1);
                g.working_set_bytes = g.working_set_bytes.saturating_add(*ws);
            })
            .or_insert_with(|| TopProcessGroup {
                name,
                instances: 1,
                working_set_bytes: *ws,
            });
    }

    let mut groups: Vec<TopProcessGroup> = map.into_values().collect();
    groups.sort_by(|a, b| {
        b.working_set_bytes
            .cmp(&a.working_set_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });
    groups.truncate(limit);
    groups
}

#[cfg(windows)]
pub fn read_memory() -> Result<MemoryReading, String> {
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};

    let mut perf = PERFORMANCE_INFORMATION {
        cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };

    // SAFETY: `perf.cb` tiene el tamano exacto de `PERFORMANCE_INFORMATION`.
    let ok = unsafe { GetPerformanceInfo(&mut perf, perf.cb) }.is_ok();
    if !ok || perf.PageSize == 0 {
        return Err("No se pudo leer GetPerformanceInfo".to_string());
    }

    let page = perf.PageSize as u64;
    let physical_total_bytes = (perf.PhysicalTotal as u64).saturating_mul(page);
    let physical_available_bytes = (perf.PhysicalAvailable as u64).saturating_mul(page);
    let physical_used_bytes = physical_total_bytes.saturating_sub(physical_available_bytes);

    Ok(MemoryReading {
        physical_used_bytes,
        physical_total_bytes,
        commit_used_bytes: (perf.CommitTotal as u64).saturating_mul(page),
        commit_limit_bytes: (perf.CommitLimit as u64).saturating_mul(page),
        processes: perf.ProcessCount,
    })
}

/// Lee bajo demanda (solo al abrir el menu) el Top N de procesos por Working Set usando Win32 nativo.
#[cfg(windows)]
pub fn read_top_processes(limit: usize) -> Vec<TopProcessGroup> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let mut samples: Vec<(String, u64)> = Vec::new();

    // SAFETY: snapshot y handles de proceso se cierran con CloseHandle antes de salir.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if pid > 4 {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..end]);

                    if let Ok(proc_handle) =
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                    {
                        let mut mem = PROCESS_MEMORY_COUNTERS {
                            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                            ..Default::default()
                        };
                        if GetProcessMemoryInfo(proc_handle, &mut mem, mem.cb).is_ok() {
                            samples.push((name, mem.WorkingSetSize as u64));
                        }
                        let _ = CloseHandle(proc_handle);
                    }
                }

                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }

        let _ = CloseHandle(snap);
    }

    aggregate_top_processes(&samples, limit)
}

#[cfg(not(windows))]
pub fn read_memory() -> Result<MemoryReading, String> {
    Err("rustlite-tray solo esta soportado en Windows".to_string())
}

#[cfg(not(windows))]
pub fn read_top_processes(_limit: usize) -> Vec<TopProcessGroup> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_memory_pressure_thresholds() {
        assert_eq!(PressureLevel::from_used_pct(42.0), PressureLevel::Green);
        assert_eq!(PressureLevel::from_used_pct(69.9), PressureLevel::Green);
        assert_eq!(PressureLevel::from_used_pct(70.0), PressureLevel::Amber);
        assert_eq!(PressureLevel::from_used_pct(84.9), PressureLevel::Amber);
        assert_eq!(PressureLevel::from_used_pct(85.0), PressureLevel::Red);
        assert_eq!(PressureLevel::from_used_pct(96.5), PressureLevel::Red);
    }

    #[test]
    fn formats_tooltip_within_win32_limit() {
        let gib = 1024_u64 * 1024 * 1024;
        let reading = MemoryReading {
            physical_used_bytes: 3 * gib,
            physical_total_bytes: 8 * gib,
            commit_used_bytes: 2 * gib,
            commit_limit_bytes: 10 * gib,
            processes: 123,
        };

        let tip = reading.format_tooltip();
        assert!(tip.chars().count() <= MAX_TOOLTIP_CHARS);
        assert!(tip.contains("RAM: 3.0/8.0 GB (38%)"));
        assert!(tip.contains("Commit: 2.0/10.0 GB"));
        assert!(tip.contains("123 proc"));
    }

    #[test]
    fn aggregates_and_sorts_top_processes() {
        let mb = 1024_u64 * 1024;
        let samples = vec![
            ("msedgewebview2.exe".to_string(), 100 * mb),
            ("msedgewebview2.exe".to_string(), 150 * mb),
            ("Explorer.EXE".to_string(), 200 * mb),
            ("notepad.exe".to_string(), 20 * mb),
        ];

        let top = aggregate_top_processes(&samples, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].name, "msedgewebview2");
        assert_eq!(top[0].instances, 2);
        assert_eq!(top[0].working_set_bytes, 250 * mb);
        assert_eq!(top[0].format_menu_line(), "  msedgewebview2 (2) — 250 MB");

        assert_eq!(top[1].name, "explorer");
        assert_eq!(top[1].instances, 1);
        assert_eq!(top[1].format_menu_line(), "  explorer — 200 MB");
    }
}
