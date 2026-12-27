mod compare;
mod metrics;
mod startup;

use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rustlite-diag",
    version,
    about = "Diagnostico ligero de RAM, Commit Charge y procesos en Windows 11"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Captura un snapshot anonimizado de memoria y top N procesos agrupados en JSON.
    Snapshot {
        /// Ruta del archivo JSON de salida (ej. antes.json).
        #[arg(long, short = 'o')]
        out: PathBuf,

        /// Numero maximo de grupos de procesos a guardar en top_groups.
        #[arg(long, default_value_t = 15)]
        top: usize,

        /// Etiqueta descriptiva opcional (ej. "baseline-inicial" o "post-limpieza").
        #[arg(long)]
        label: Option<String>,
    },

    /// Compara dos snapshots JSON (antes vs. despues) mostrando diferencias en MB y %.
    Compare {
        /// Snapshot inicial (antes).
        antes: PathBuf,

        /// Snapshot posterior (despues).
        despues: PathBuf,

        /// Numero maximo de grupos de procesos a mostrar en el desglose de cambios.
        #[arg(long, default_value_t = 15)]
        top: usize,

        /// Emite la comparativa en formato JSON estructurado en lugar de tabla.
        #[arg(long)]
        json: bool,
    },

    /// Audita (solo lectura) las entradas de inicio automatico Run (HKCU/HKLM) y su estado.
    AuditStartup {
        /// Ruta opcional para guardar el reporte sanitizado en JSON.
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,

        /// Emite el reporte en formato JSON estructurado por stdout.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Snapshot { out, top, label } => run_snapshot(out, top, label),
        Commands::Compare {
            antes,
            despues,
            top,
            json,
        } => run_compare(antes, despues, top, json),
        Commands::AuditStartup { out, json } => run_audit_startup(out, json),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_snapshot(out: PathBuf, top: usize, label: Option<String>) -> Result<(), String> {
    let snapshot = metrics::capture_snapshot(top, label)?;
    let json = serde_json::to_string_pretty(&snapshot)
        .map_err(|e| format!("No se pudo serializar el snapshot a JSON: {e}"))?;

    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("No se pudo crear el directorio '{}': {e}", parent.display())
            })?;
        }
    }

    fs::write(&out, json)
        .map_err(|e| format!("No se pudo escribir '{}': {e}", out.display()))?;

    println!("=== Win11-RustLite | Snapshot capturado ===");
    println!("Archivo          : {}", out.display());
    println!("UTC              : {}", snapshot.captured_at_utc);
    if let Some(lbl) = &snapshot.label {
        println!("Etiqueta         : {lbl}");
    }
    println!("Fuente memoria   : {}", snapshot.memory.source);
    println!(
        "RAM Fisica       : {:.1} MB usada / {:.1} MB total ({:.1} MB disponible)",
        metrics::bytes_to_mib(snapshot.memory.physical_used_bytes),
        metrics::bytes_to_mib(snapshot.memory.physical_total_bytes),
        metrics::bytes_to_mib(snapshot.memory.physical_available_bytes),
    );
    println!(
        "Commit Charge    : {:.1} MB usado / {:.1} MB limite (pico {:.1} MB)",
        metrics::bytes_to_mib(snapshot.memory.commit_total_bytes),
        metrics::bytes_to_mib(snapshot.memory.commit_limit_bytes),
        metrics::bytes_to_mib(snapshot.memory.commit_peak_bytes),
    );
    println!(
        "Contadores       : {} procesos | {} hilos | {} handles",
        snapshot.counts.processes, snapshot.counts.threads, snapshot.counts.handles
    );

    println!();
    println!(
        "{:<26} {:>10} {:>13}",
        "Top Grupos (Working Set)", "Instancias", "Memoria (MB)"
    );
    println!("{}", "-".repeat(52));
    for g in snapshot.top_groups.iter().take(10) {
        println!(
            "{:<26} {:>10} {:>13.1}",
            g.group_name,
            g.instances,
            metrics::bytes_to_mib(g.working_set_bytes)
        );
    }

    if !snapshot.webview2_by_parent.is_empty() {
        println!();
        println!(
            "{:<26} {:>10} {:>13}",
            "WebView2 por App Padre", "Instancias", "Memoria (MB)"
        );
        println!("{}", "-".repeat(52));
        for g in &snapshot.webview2_by_parent {
            println!(
                "{:<26} {:>10} {:>13.1}",
                g.group_name,
                g.instances,
                metrics::bytes_to_mib(g.working_set_bytes)
            );
        }
    }

    Ok(())
}

fn run_compare(antes: PathBuf, despues: PathBuf, top: usize, as_json: bool) -> Result<(), String> {
    let before = load_snapshot(&antes)?;
    let after = load_snapshot(&despues)?;
    let report = compare::build_comparison(&before, &after, top);

    if as_json {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("No se pudo serializar la comparativa a JSON: {e}"))?;
        println!("{json}");
    } else {
        compare::print_comparison_report(&report);
    }

    Ok(())
}

fn load_snapshot(path: &PathBuf) -> Result<metrics::Snapshot, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("No se pudo leer '{}': {e}", path.display()))?;
    serde_json::from_str(&raw)
        .map_err(|e| format!("JSON invalido en '{}': {e}", path.display()))
}

fn run_audit_startup(out: Option<PathBuf>, as_json: bool) -> Result<(), String> {
    let report = startup::audit_startup()?;

    if let Some(out_path) = out {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("No se pudo serializar la auditoria a JSON: {e}"))?;
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| {
                    format!("No se pudo crear el directorio '{}': {e}", parent.display())
                })?;
            }
        }
        fs::write(&out_path, json)
            .map_err(|e| format!("No se pudo escribir '{}': {e}", out_path.display()))?;
    }

    if as_json {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("No se pudo serializar la auditoria a JSON: {e}"))?;
        println!("{json}");
    } else {
        startup::print_startup_report(&report);
    }

    Ok(())
}
