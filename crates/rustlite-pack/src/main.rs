mod catalog;
mod interactive;
mod winget;

use catalog::{filter_tools, find_pack, Tool, PACKS};
use clap::{Parser, Subcommand};
use std::process::ExitCode;
use winget::{execute_action, is_installed, WingetAction};

#[derive(Parser)]
#[command(
    name = "rustlite-pack",
    version,
    about = "Gestor declarativo e interactivo de packs oficiales en Rust sobre winget (100% reversible)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Lista todos los packs disponibles y sus fuentes oficiales.
    List,

    /// Comprueba el estado actual (instalada / no instalada) de un pack en este equipo.
    Status {
        /// Nombre del pack (por defecto: search-files).
        #[arg(default_value = "search-files")]
        pack: String,
    },

    /// Instala todas las herramientas de un pack (o solo las seleccionadas) desde fuentes oficiales.
    Install {
        /// Nombre del pack (ej. search-files).
        #[arg(default_value = "search-files")]
        pack: String,

        /// Instalar solo estas claves separadas por coma (ej. --only rg,fd).
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,

        /// Excluir estas claves separadas por coma (ej. --exclude yazi).
        #[arg(long, value_delimiter = ',')]
        exclude: Vec<String>,

        /// Abrir selector interactivo para marcar/desmarcar antes de instalar.
        #[arg(long, short = 'i')]
        interactive: bool,

        /// Simular sin instalar nada (muestra los comandos winget exactos).
        #[arg(long)]
        dry_run: bool,
    },

    /// Desinstala todas las herramientas de un pack (o solo las seleccionadas).
    Uninstall {
        /// Nombre del pack (ej. search-files).
        #[arg(default_value = "search-files")]
        pack: String,

        /// Desinstalar solo estas claves separadas por coma (ej. --only yazi).
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,

        /// Mantener estas claves separadas por coma (ej. --exclude rg).
        #[arg(long, value_delimiter = ',')]
        exclude: Vec<String>,

        /// Abrir selector interactivo para marcar/desmarcar antes de desinstalar.
        #[arg(long, short = 'i')]
        interactive: bool,

        /// Simular sin desinstalar nada.
        #[arg(long)]
        dry_run: bool,
    },

    /// Modo interactivo unificado: marca lo que quieres tener instalado y desmarca lo que quieres quitar.
    Manage {
        /// Nombre del pack (por defecto: search-files).
        #[arg(default_value = "search-files")]
        pack: String,

        /// Simular sin ejecutar cambios reales.
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::List => {
            cmd_list();
            Ok(())
        }
        Commands::Status { pack } => cmd_status(&pack),
        Commands::Install {
            pack,
            only,
            exclude,
            interactive,
            dry_run,
        } => cmd_batch(
            &pack,
            WingetAction::Install,
            &only,
            &exclude,
            interactive,
            dry_run,
        ),
        Commands::Uninstall {
            pack,
            only,
            exclude,
            interactive,
            dry_run,
        } => cmd_batch(
            &pack,
            WingetAction::Uninstall,
            &only,
            &exclude,
            interactive,
            dry_run,
        ),
        Commands::Manage { pack, dry_run } => cmd_manage(&pack, dry_run),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_list() {
    println!("=== Win11-RustLite | Catalogo de Packs Oficiales ===");
    for pack in PACKS {
        println!();
        println!("Pack: {} — {}", pack.id, pack.title);
        println!("  {}", pack.description);
        println!(
            "  {:<8} {:<10} {:<26} {}",
            "Clave", "Nombre", "Winget ID", "Repositorio oficial"
        );
        println!("  {}", "-".repeat(86));
        for t in pack.tools {
            println!(
                "  {:<8} {:<10} {:<26} {}",
                t.key, t.name, t.winget_id, t.repo_url
            );
        }
    }
}

fn cmd_status(pack_id: &str) -> Result<(), String> {
    let pack = require_pack(pack_id)?;
    println!("=== Win11-RustLite | Estado del Pack '{}' ===", pack.id);
    println!(
        "{:<8} {:<10} {:<14} {}",
        "Clave", "Nombre", "Estado", "Winget ID"
    );
    println!("{}", "-".repeat(62));

    let mut installed_count = 0usize;
    for t in pack.tools {
        let inst = is_installed(t.winget_id);
        if inst {
            installed_count += 1;
        }
        let state = if inst { "Instalada" } else { "No instalada" };
        println!("{:<8} {:<10} {:<14} {}", t.key, t.name, state, t.winget_id);
    }
    println!();
    println!(
        "Resumen: {installed_count}/{} herramientas instaladas.",
        pack.tools.len()
    );
    Ok(())
}

fn cmd_batch(
    pack_id: &str,
    action: WingetAction,
    only: &[String],
    exclude: &[String],
    use_interactive: bool,
    dry_run: bool,
) -> Result<(), String> {
    let pack = require_pack(pack_id)?;

    let targets: Vec<&'static Tool> = if use_interactive {
        let installed: Vec<bool> = pack.tools.iter().map(|t| is_installed(t.winget_id)).collect();
        let initial: Vec<bool> = match action {
            WingetAction::Install => installed.iter().map(|&i| !i).collect(),
            WingetAction::Uninstall => installed.clone(),
        };
        let Some(chosen) = interactive::prompt_selection(
            pack,
            &installed,
            &initial,
            action.label(),
        )?
        else {
            println!("Operacion cancelada.");
            return Ok(());
        };
        pack.tools
            .iter()
            .zip(chosen.into_iter())
            .filter_map(|(t, sel)| if sel { Some(t) } else { None })
            .collect()
    } else {
        filter_tools(pack, only, exclude)?
    };

    if targets.is_empty() {
        println!("No hay herramientas seleccionadas para {}.", action.label().to_lowercase());
        return Ok(());
    }

    println!(
        "=== Win11-RustLite | {} {} herramienta(s) del pack '{}' ===",
        action.label(),
        targets.len(),
        pack.id
    );

    let mut failures = Vec::new();
    for tool in targets {
        if let Err(err) = execute_action(action, tool, dry_run) {
            eprintln!("    ERROR: {err}");
            failures.push(err);
        }
    }

    if failures.is_empty() {
        if !dry_run && action == WingetAction::Install {
            println!();
            println!("Nota: abre una nueva terminal si algun comando recien instalado aun no aparece en PATH.");
        }
        Ok(())
    } else {
        Err(format!("{} operacion(es) fallaron.", failures.len()))
    }
}

fn cmd_manage(pack_id: &str, dry_run: bool) -> Result<(), String> {
    let pack = require_pack(pack_id)?;
    println!("Consultando estado actual del pack '{}'...", pack.id);
    let installed: Vec<bool> = pack.tools.iter().map(|t| is_installed(t.winget_id)).collect();

    let Some(desired) = interactive::prompt_selection(
        pack,
        &installed,
        &installed,
        "Gestionar (marca para instalar, desmarca para quitar)",
    )?
    else {
        println!("Operacion cancelada.");
        return Ok(());
    };

    let plan = interactive::compute_manage_plan(pack.tools, &installed, &desired);
    if plan.to_install.is_empty() && plan.to_uninstall.is_empty() {
        println!("Sin cambios que aplicar.");
        return Ok(());
    }

    let mut failures = Vec::new();
    for tool in &plan.to_install {
        if let Err(err) = execute_action(WingetAction::Install, tool, dry_run) {
            eprintln!("    ERROR: {err}");
            failures.push(err);
        }
    }
    for tool in &plan.to_uninstall {
        if let Err(err) = execute_action(WingetAction::Uninstall, tool, dry_run) {
            eprintln!("    ERROR: {err}");
            failures.push(err);
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!("{} operacion(es) fallaron.", failures.len()))
    }
}

fn require_pack(id: &str) -> Result<&'static catalog::Pack, String> {
    find_pack(id).ok_or_else(|| {
        let available: Vec<&str> = PACKS.iter().map(|p| p.id).collect();
        format!(
            "Pack '{}' no encontrado. Disponibles: {}",
            id,
            available.join(", ")
        )
    })
}
