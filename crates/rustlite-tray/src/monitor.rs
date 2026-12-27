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

#[cfg(not(windows))]
pub fn read_memory() -> Result<MemoryReading, String> {
    Err("rustlite-tray solo esta soportado en Windows".to_string())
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
}
