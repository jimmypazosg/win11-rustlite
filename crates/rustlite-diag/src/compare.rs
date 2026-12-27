use crate::metrics::{bytes_to_mib, ProcessGroup, Snapshot};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Serialize)]
pub struct ComparisonReport {
    pub before_utc: String,
    pub after_utc: String,
    pub before_label: Option<String>,
    pub after_label: Option<String>,
    pub memory_diffs: Vec<MetricDiff>,
    pub count_diffs: Vec<CountDiff>,
    pub focus_diffs: Vec<ProcessGroupDiff>,
    pub top_group_diffs: Vec<ProcessGroupDiff>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricDiff {
    pub metric: String,
    pub before_mib: f64,
    pub after_mib: f64,
    pub delta_mib: f64,
    pub delta_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CountDiff {
    pub metric: String,
    pub before: u32,
    pub after: u32,
    pub delta: i64,
    pub delta_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessGroupDiff {
    pub group_name: String,
    pub before_instances: u32,
    pub after_instances: u32,
    pub before_mib: f64,
    pub after_mib: f64,
    pub delta_mib: f64,
    pub delta_pct: Option<f64>,
}

pub fn build_comparison(before: &Snapshot, after: &Snapshot, top_n: usize) -> ComparisonReport {
    let memory_diffs = vec![
        diff_mib(
            "Commit Usado (Commit Charge)",
            before.memory.commit_total_bytes,
            after.memory.commit_total_bytes,
        ),
        diff_mib(
            "Commit Pico",
            before.memory.commit_peak_bytes,
            after.memory.commit_peak_bytes,
        ),
        diff_mib(
            "RAM Fisica Usada",
            before.memory.physical_used_bytes,
            after.memory.physical_used_bytes,
        ),
        diff_mib(
            "RAM Fisica Disponible",
            before.memory.physical_available_bytes,
            after.memory.physical_available_bytes,
        ),
        diff_mib(
            "Cache del Sistema",
            before.memory.system_cache_bytes,
            after.memory.system_cache_bytes,
        ),
    ];

    let count_diffs = vec![
        diff_count("Procesos", before.counts.processes, after.counts.processes),
        diff_count("Hilos", before.counts.threads, after.counts.threads),
        diff_count("Handles", before.counts.handles, after.counts.handles),
    ];

    let focus_diffs = diff_group_lists(&before.focus_groups, &after.focus_groups, false);
    let mut top_group_diffs = diff_group_lists(&before.top_groups, &after.top_groups, true);
    top_group_diffs.truncate(top_n);

    ComparisonReport {
        before_utc: before.captured_at_utc.clone(),
        after_utc: after.captured_at_utc.clone(),
        before_label: before.label.clone(),
        after_label: after.label.clone(),
        memory_diffs,
        count_diffs,
        focus_diffs,
        top_group_diffs,
    }
}

fn diff_mib(metric: &str, before_bytes: u64, after_bytes: u64) -> MetricDiff {
    let before_mib = bytes_to_mib(before_bytes);
    let after_mib = bytes_to_mib(after_bytes);
    let delta_mib = after_mib - before_mib;
    let delta_pct = pct_change(before_mib, after_mib);

    MetricDiff {
        metric: metric.to_string(),
        before_mib,
        after_mib,
        delta_mib,
        delta_pct,
    }
}

fn diff_count(metric: &str, before: u32, after: u32) -> CountDiff {
    let delta = after as i64 - before as i64;
    let delta_pct = pct_change(before as f64, after as f64);

    CountDiff {
        metric: metric.to_string(),
        before,
        after,
        delta,
        delta_pct,
    }
}

fn diff_group_lists(
    before: &[ProcessGroup],
    after: &[ProcessGroup],
    sort_by_abs_delta: bool,
) -> Vec<ProcessGroupDiff> {
    let before_map: HashMap<&str, &ProcessGroup> = before
        .iter()
        .map(|g| (g.group_name.as_str(), g))
        .collect();
    let after_map: HashMap<&str, &ProcessGroup> =
        after.iter().map(|g| (g.group_name.as_str(), g)).collect();

    let mut ordered_names: Vec<String> = Vec::new();
    if sort_by_abs_delta {
        let mut set = BTreeSet::new();
        for g in before {
            set.insert(g.group_name.clone());
        }
        for g in after {
            set.insert(g.group_name.clone());
        }
        ordered_names.extend(set);
    } else {
        for g in before {
            ordered_names.push(g.group_name.clone());
        }
        for g in after {
            if !before_map.contains_key(g.group_name.as_str()) {
                ordered_names.push(g.group_name.clone());
            }
        }
    }

    let mut diffs: Vec<ProcessGroupDiff> = ordered_names
        .into_iter()
        .map(|name| {
            let b = before_map.get(name.as_str());
            let a = after_map.get(name.as_str());
            let before_instances = b.map(|g| g.instances).unwrap_or(0);
            let after_instances = a.map(|g| g.instances).unwrap_or(0);
            let before_mib = bytes_to_mib(b.map(|g| g.working_set_bytes).unwrap_or(0));
            let after_mib = bytes_to_mib(a.map(|g| g.working_set_bytes).unwrap_or(0));
            let delta_mib = after_mib - before_mib;
            let delta_pct = pct_change(before_mib, after_mib);

            ProcessGroupDiff {
                group_name: name,
                before_instances,
                after_instances,
                before_mib,
                after_mib,
                delta_mib,
                delta_pct,
            }
        })
        .collect();

    if sort_by_abs_delta {
        diffs.sort_by(|x, y| {
            y.delta_mib
                .abs()
                .partial_cmp(&x.delta_mib.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| x.group_name.cmp(&y.group_name))
        });
    }

    diffs
}

pub fn pct_change(before: f64, after: f64) -> Option<f64> {
    if before.abs() < f64::EPSILON {
        if after.abs() < f64::EPSILON {
            Some(0.0)
        } else {
            None
        }
    } else {
        Some(((after - before) / before) * 100.0)
    }
}

fn fmt_pct(pct: Option<f64>) -> String {
    match pct {
        Some(v) => format!("{v:+.1}%"),
        None => "n/a".to_string(),
    }
}

pub fn print_comparison_report(report: &ComparisonReport) {
    let b_tag = report
        .before_label
        .as_deref()
        .unwrap_or("antes");
    let a_tag = report
        .after_label
        .as_deref()
        .unwrap_or("despues");

    println!("=== Win11-RustLite | Comparativa de Snapshots ===");
    println!("Antes   : {} ({})", b_tag, report.before_utc);
    println!("Despues : {} ({})", a_tag, report.after_utc);
    println!();

    println!(
        "{:<30} {:>11} {:>11} {:>12} {:>9}",
        "Metrica de Memoria", "Antes (MB)", "Desp. (MB)", "Delta (MB)", "Delta (%)"
    );
    println!("{}", "-".repeat(77));
    for m in &report.memory_diffs {
        println!(
            "{:<30} {:>11.1} {:>11.1} {:>+12.1} {:>9}",
            m.metric,
            m.before_mib,
            m.after_mib,
            m.delta_mib,
            fmt_pct(m.delta_pct)
        );
    }

    println!();
    println!(
        "{:<30} {:>11} {:>11} {:>12} {:>9}",
        "Contadores del Sistema", "Antes", "Despues", "Delta", "Delta (%)"
    );
    println!("{}", "-".repeat(77));
    for c in &report.count_diffs {
        println!(
            "{:<30} {:>11} {:>11} {:>+12} {:>9}",
            c.metric,
            c.before,
            c.after,
            c.delta,
            fmt_pct(c.delta_pct)
        );
    }

    println!();
    println!(
        "{:<26} {:>9} {:>11} {:>11} {:>11} {:>8}",
        "Focos Win11 (Working Set)", "Inst A->D", "Antes (MB)", "Desp. (MB)", "Delta (MB)", "Delta %"
    );
    println!("{}", "-".repeat(81));
    for g in &report.focus_diffs {
        let inst = format!("{}->{}", g.before_instances, g.after_instances);
        println!(
            "{:<26} {:>9} {:>11.1} {:>11.1} {:>+11.1} {:>8}",
            g.group_name,
            inst,
            g.before_mib,
            g.after_mib,
            g.delta_mib,
            fmt_pct(g.delta_pct)
        );
    }

    if !report.top_group_diffs.is_empty() {
        println!();
        println!(
            "{:<26} {:>9} {:>11} {:>11} {:>11} {:>8}",
            "Mayores Cambios por Grupo",
            "Inst A->D",
            "Antes (MB)",
            "Desp. (MB)",
            "Delta (MB)",
            "Delta %"
        );
        println!("{}", "-".repeat(81));
        for g in &report.top_group_diffs {
            let inst = format!("{}->{}", g.before_instances, g.after_instances);
            println!(
                "{:<26} {:>9} {:>11.1} {:>11.1} {:>+11.1} {:>8}",
                g.group_name,
                inst,
                g.before_mib,
                g.after_mib,
                g.delta_mib,
                fmt_pct(g.delta_pct)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::{MemoryMetrics, OsSummary, SystemCounts, SCHEMA_VERSION};

    fn sample_snapshot(commit_mb: u64, webview_mb: u64) -> Snapshot {
        let mb = 1024 * 1024;
        Snapshot {
            schema_version: SCHEMA_VERSION,
            captured_at_utc: "2026-01-01T00:00:00Z".to_string(),
            label: None,
            os: OsSummary {
                name: "Windows".to_string(),
                version: "11".to_string(),
            },
            memory: MemoryMetrics {
                source: "test".to_string(),
                physical_total_bytes: 8192 * mb,
                physical_used_bytes: 3500 * mb,
                physical_available_bytes: 4692 * mb,
                commit_total_bytes: commit_mb * mb,
                commit_limit_bytes: 10240 * mb,
                commit_peak_bytes: commit_mb * mb,
                system_cache_bytes: 500 * mb,
                kernel_total_bytes: 400 * mb,
            },
            counts: SystemCounts {
                processes: 150,
                threads: 1800,
                handles: 65000,
            },
            focus_groups: vec![ProcessGroup {
                group_name: "msedgewebview2".to_string(),
                instances: if webview_mb > 0 { 6 } else { 0 },
                working_set_bytes: webview_mb * mb,
                virtual_bytes: webview_mb * mb,
            }],
            top_groups: vec![ProcessGroup {
                group_name: "msedgewebview2".to_string(),
                instances: if webview_mb > 0 { 6 } else { 0 },
                working_set_bytes: webview_mb * mb,
                virtual_bytes: webview_mb * mb,
            }],
            webview2_by_parent: Vec::new(),
        }
    }

    #[test]
    fn computes_commit_reduction_accurately() {
        let before = sample_snapshot(3400, 320);
        let after = sample_snapshot(2720, 40);
        let report = build_comparison(&before, &after, 10);

        let commit = &report.memory_diffs[0];
        assert_eq!(commit.metric, "Commit Usado (Commit Charge)");
        assert!((commit.delta_mib - (-680.0)).abs() < 0.01);
        assert!((commit.delta_pct.unwrap() - (-20.0)).abs() < 0.01);

        let webview = &report.focus_diffs[0];
        assert!((webview.delta_mib - (-280.0)).abs() < 0.01);
    }
}
