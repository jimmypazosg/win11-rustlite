use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

pub const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub schema_version: u32,
    pub captured_at_utc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub os: OsSummary,
    pub memory: MemoryMetrics,
    pub counts: SystemCounts,
    pub focus_groups: Vec<ProcessGroup>,
    pub top_groups: Vec<ProcessGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub webview2_by_parent: Vec<ProcessGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsSummary {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMetrics {
    pub source: String,
    pub physical_total_bytes: u64,
    pub physical_used_bytes: u64,
    pub physical_available_bytes: u64,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub commit_peak_bytes: u64,
    pub system_cache_bytes: u64,
    pub kernel_total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemCounts {
    pub processes: u32,
    pub threads: u32,
    pub handles: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcessGroup {
    pub group_name: String,
    pub instances: u32,
    pub working_set_bytes: u64,
    pub virtual_bytes: u64,
}

pub fn bytes_to_mib(bytes: u64) -> f64 {
    bytes as f64 / BYTES_PER_MIB
}

pub fn capture_snapshot(top_n: usize, label: Option<String>) -> Result<Snapshot, String> {
    let mut sys = System::new().map_err(|e| format!("No se pudo inicializar sysinfo: {e}"))?;
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );

    let (memory, counts) = collect_memory_and_counts(&sys);

    let mut grouped: HashMap<String, ProcessGroup> = HashMap::new();
    let mut focus_map: HashMap<&'static str, ProcessGroup> = init_focus_groups();
    let mut webview2_parents: HashMap<String, ProcessGroup> = HashMap::new();

    let processes = sys.processes();
    for process in processes.values() {
        let raw_name = process.name().to_string_lossy();
        let norm = normalize_process_name(&raw_name);
        let ws = process.memory();
        let vm = process.virtual_memory();

        let group_key = canonical_group_name(&norm);
        grouped
            .entry(group_key.clone())
            .and_modify(|g| {
                g.instances = g.instances.saturating_add(1);
                g.working_set_bytes = g.working_set_bytes.saturating_add(ws);
                g.virtual_bytes = g.virtual_bytes.saturating_add(vm);
            })
            .or_insert_with(|| ProcessGroup {
                group_name: group_key,
                instances: 1,
                working_set_bytes: ws,
                virtual_bytes: vm,
            });

        if let Some(focus_key) = classify_focus_group(&norm) {
            if let Some(fg) = focus_map.get_mut(focus_key) {
                fg.instances = fg.instances.saturating_add(1);
                fg.working_set_bytes = fg.working_set_bytes.saturating_add(ws);
                fg.virtual_bytes = fg.virtual_bytes.saturating_add(vm);
            }
        }

        if norm == "msedgewebview2" {
            let host = resolve_webview2_host(process.parent().map(|p| p.as_u32()), |pid| {
                processes.get(&Pid::from_u32(pid)).map(|parent_proc| {
                    (
                        parent_proc.name().to_string_lossy().into_owned(),
                        parent_proc.parent().map(|pp| pp.as_u32()),
                    )
                })
            });
            webview2_parents
                .entry(host.clone())
                .and_modify(|g| {
                    g.instances = g.instances.saturating_add(1);
                    g.working_set_bytes = g.working_set_bytes.saturating_add(ws);
                    g.virtual_bytes = g.virtual_bytes.saturating_add(vm);
                })
                .or_insert_with(|| ProcessGroup {
                    group_name: host,
                    instances: 1,
                    working_set_bytes: ws,
                    virtual_bytes: vm,
                });
        }
    }

    let mut top_groups: Vec<ProcessGroup> = grouped.into_values().collect();
    top_groups.sort_by(|a, b| {
        b.working_set_bytes
            .cmp(&a.working_set_bytes)
            .then_with(|| a.group_name.cmp(&b.group_name))
    });
    top_groups.truncate(top_n);

    let mut webview2_by_parent: Vec<ProcessGroup> = webview2_parents.into_values().collect();
    webview2_by_parent.sort_by(|a, b| {
        b.working_set_bytes
            .cmp(&a.working_set_bytes)
            .then_with(|| a.group_name.cmp(&b.group_name))
    });

    let focus_order = [
        "msedgewebview2",
        "Browsers (total)",
        "Widgets",
        "SearchHost",
        "StartMenuExperienceHost",
    ];
    let focus_groups = focus_order
        .iter()
        .filter_map(|k| focus_map.remove(k))
        .collect();

    let os = OsSummary {
        name: System::name().unwrap_or_else(|_| "Windows".to_string()),
        version: System::os_version().unwrap_or_else(|_| "unknown".to_string()),
    };

    Ok(Snapshot {
        schema_version: SCHEMA_VERSION,
        captured_at_utc: now_utc_iso8601(),
        label,
        os,
        memory,
        counts,
        focus_groups,
        top_groups,
        webview2_by_parent,
    })
}

fn init_focus_groups() -> HashMap<&'static str, ProcessGroup> {
    let keys = [
        "msedgewebview2",
        "Browsers (total)",
        "Widgets",
        "SearchHost",
        "StartMenuExperienceHost",
    ];
    keys.into_iter()
        .map(|k| {
            (
                k,
                ProcessGroup {
                    group_name: k.to_string(),
                    instances: 0,
                    working_set_bytes: 0,
                    virtual_bytes: 0,
                },
            )
        })
        .collect()
}

pub fn normalize_process_name(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

pub fn is_browser_process(norm: &str) -> bool {
    matches!(
        norm,
        "msedge"
            | "chrome"
            | "firefox"
            | "brave"
            | "opera"
            | "vivaldi"
            | "arc"
            | "waterfox"
            | "librewolf"
            | "zen"
    )
}

pub fn is_widget_process(norm: &str) -> bool {
    matches!(norm, "widgets" | "widgetservice" | "widgetboard")
}

/// Walks up the parent PID chain until it finds the first ancestor that is not `msedgewebview2`.
/// Stops on missing parents or after a safe hop limit to prevent cycles.
pub fn resolve_webview2_host<F>(start_parent: Option<u32>, lookup: F) -> String
where
    F: Fn(u32) -> Option<(String, Option<u32>)>,
{
    let mut current = start_parent;
    let mut hops = 0usize;
    while let Some(pid) = current {
        if hops >= 16 {
            break;
        }
        hops += 1;
        match lookup(pid) {
            Some((raw_name, next_parent)) => {
                let norm = normalize_process_name(&raw_name);
                if norm != "msedgewebview2" && !norm.is_empty() {
                    return canonical_group_name(&norm);
                }
                current = next_parent;
            }
            None => return "unknown".to_string(),
        }
    }
    "unknown".to_string()
}

pub fn canonical_group_name(norm: &str) -> String {
    if norm == "msedgewebview2" {
        "msedgewebview2".to_string()
    } else if is_browser_process(norm) {
        format!("browser:{norm}")
    } else if is_widget_process(norm) {
        "widgets".to_string()
    } else {
        norm.to_string()
    }
}

pub fn classify_focus_group(norm: &str) -> Option<&'static str> {
    if norm == "msedgewebview2" {
        Some("msedgewebview2")
    } else if is_browser_process(norm) {
        Some("Browsers (total)")
    } else if is_widget_process(norm) {
        Some("Widgets")
    } else if norm == "searchhost" {
        Some("SearchHost")
    } else if norm == "startmenuexperiencehost" {
        Some("StartMenuExperienceHost")
    } else {
        None
    }
}

#[cfg(windows)]
fn collect_memory_and_counts(sys: &System) -> (MemoryMetrics, SystemCounts) {
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};

    let mut perf = PERFORMANCE_INFORMATION::default();
    perf.cb = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;

    let ok = unsafe { GetPerformanceInfo(&mut perf, perf.cb).is_ok() };
    if ok {
        let page = perf.PageSize as u64;
        let physical_total = (perf.PhysicalTotal as u64).saturating_mul(page);
        let physical_available = (perf.PhysicalAvailable as u64).saturating_mul(page);
        let physical_used = physical_total.saturating_sub(physical_available);

        let memory = MemoryMetrics {
            source: "win32_get_performance_info".to_string(),
            physical_total_bytes: physical_total,
            physical_used_bytes: physical_used,
            physical_available_bytes: physical_available,
            commit_total_bytes: (perf.CommitTotal as u64).saturating_mul(page),
            commit_limit_bytes: (perf.CommitLimit as u64).saturating_mul(page),
            commit_peak_bytes: (perf.CommitPeak as u64).saturating_mul(page),
            system_cache_bytes: (perf.SystemCache as u64).saturating_mul(page),
            kernel_total_bytes: (perf.KernelTotal as u64).saturating_mul(page),
        };
        let counts = SystemCounts {
            processes: perf.ProcessCount,
            threads: perf.ThreadCount,
            handles: perf.HandleCount,
        };
        return (memory, counts);
    }

    collect_memory_fallback(sys)
}

#[cfg(not(windows))]
fn collect_memory_and_counts(sys: &System) -> (MemoryMetrics, SystemCounts) {
    collect_memory_fallback(sys)
}

fn collect_memory_fallback(sys: &System) -> (MemoryMetrics, SystemCounts) {
    let total = sys.total_memory();
    let used = sys.used_memory();
    let available = sys.available_memory();
    let commit_total = used.saturating_add(sys.used_swap());
    let commit_limit = total.saturating_add(sys.total_swap());

    let memory = MemoryMetrics {
        source: "sysinfo_fallback".to_string(),
        physical_total_bytes: total,
        physical_used_bytes: used,
        physical_available_bytes: available,
        commit_total_bytes: commit_total,
        commit_limit_bytes: commit_limit,
        commit_peak_bytes: commit_total,
        system_cache_bytes: 0,
        kernel_total_bytes: 0,
    };
    let counts = SystemCounts {
        processes: sys.processes().len() as u32,
        threads: 0,
        handles: 0,
    };
    (memory, counts)
}

pub fn now_utc_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_utc(secs)
}

/// Formats a Unix timestamp (seconds) as `YYYY-MM-DDTHH:MM:SSZ` without external crates.
pub fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    // Howard Hinnant's civil_from_days algorithm (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_groups_processes() {
        assert_eq!(normalize_process_name("MSEdgeWebView2.EXE"), "msedgewebview2");
        assert_eq!(canonical_group_name("msedgewebview2"), "msedgewebview2");
        assert_eq!(canonical_group_name("chrome"), "browser:chrome");
        assert_eq!(canonical_group_name("msedge"), "browser:msedge");
        assert_eq!(canonical_group_name("widgetservice"), "widgets");
        assert_eq!(canonical_group_name("widgetboard"), "widgets");
        assert_eq!(classify_focus_group("widgetboard"), Some("Widgets"));
        assert_eq!(classify_focus_group("searchhost"), Some("SearchHost"));
        assert_eq!(
            classify_focus_group("startmenuexperiencehost"),
            Some("StartMenuExperienceHost")
        );
        assert_eq!(classify_focus_group("chrome"), Some("Browsers (total)"));
    }

    #[test]
    fn formats_known_utc_timestamps() {
        assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn resolves_webview2_host_across_nested_children() {
        let mut table: HashMap<u32, (&str, Option<u32>)> = HashMap::new();
        table.insert(10, ("SearchHost.exe", Some(1)));
        table.insert(20, ("msedgewebview2.exe", Some(10)));
        table.insert(30, ("msedgewebview2.exe", Some(20)));
        table.insert(40, ("WidgetBoard.exe", Some(1)));
        table.insert(50, ("msedgewebview2.exe", Some(50))); // cycle guard

        let lookup = |pid: u32| table.get(&pid).map(|&(n, p)| (n.to_string(), p));

        assert_eq!(resolve_webview2_host(Some(30), lookup), "searchhost");
        assert_eq!(resolve_webview2_host(Some(40), lookup), "widgets");
        assert_eq!(resolve_webview2_host(Some(999), lookup), "unknown");
        assert_eq!(resolve_webview2_host(Some(50), lookup), "unknown");
        assert_eq!(resolve_webview2_host(None, lookup), "unknown");
    }
}
