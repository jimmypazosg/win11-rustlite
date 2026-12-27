use crate::catalog::{Pack, Tool};
use std::io::{self, Write};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagePlan {
    pub to_install: Vec<&'static Tool>,
    pub to_uninstall: Vec<&'static Tool>,
}

/// Calcula que herramientas instalar y cuales desinstalar comparando el estado
/// actual (`installed`) frente al estado deseado por el usuario (`desired`).
pub fn compute_manage_plan(
    tools: &'static [Tool],
    installed: &[bool],
    desired: &[bool],
) -> ManagePlan {
    let mut to_install = Vec::new();
    let mut to_uninstall = Vec::new();

    for ((tool, &is_inst), &want) in tools.iter().zip(installed.iter()).zip(desired.iter()) {
        if want && !is_inst {
            to_install.push(tool);
        } else if !want && is_inst {
            to_uninstall.push(tool);
        }
    }

    ManagePlan {
        to_install,
        to_uninstall,
    }
}

/// Selector interactivo ligero por consola.
/// Devuelve `Some(vec_bool)` con la seleccion final o `None` si el usuario cancela.
pub fn prompt_selection(
    pack: &Pack,
    installed: &[bool],
    initial_selected: &[bool],
    prompt_title: &str,
) -> Result<Option<Vec<bool>>, String> {
    let mut selected = initial_selected.to_vec();
    let stdin = io::stdin();

    loop {
        println!();
        println!("=== {prompt_title} | Pack: {} ===", pack.id);
        for (idx, tool) in pack.tools.iter().enumerate() {
            let mark = if selected[idx] { "x" } else { " " };
            let state = if installed[idx] {
                "instalada"
            } else {
                "no instalada"
            };
            println!(
                "  {}. [{}] {:<8} ({:<12}) - {}",
                idx + 1,
                mark,
                tool.name,
                state,
                tool.summary
            );
        }
        println!();
        println!("Comandos: numeros para marcar/desmarcar (ej. '1 3'), 'all', 'none', 'ok' para aplicar, 'q' para cancelar.");
        print!("> ");
        io::stdout()
            .flush()
            .map_err(|e| format!("Error de salida estandar: {e}"))?;

        let mut line = String::new();
        let bytes = stdin
            .read_line(&mut line)
            .map_err(|e| format!("Error leyendo entrada: {e}"))?;
        if bytes == 0 {
            return Ok(None);
        }

        let trimmed = line.trim().to_ascii_lowercase();
        match trimmed.as_str() {
            "" | "ok" | "go" | "aplicar" => return Ok(Some(selected)),
            "q" | "quit" | "cancel" | "salir" => return Ok(None),
            "all" | "todo" => {
                for s in &mut selected {
                    *s = true;
                }
            }
            "none" | "nada" => {
                for s in &mut selected {
                    *s = false;
                }
            }
            _ => {
                for token in trimmed.split(|c: char| c.is_whitespace() || c == ',') {
                    if token.is_empty() {
                        continue;
                    }
                    match token.parse::<usize>() {
                        Ok(num) if num >= 1 && num <= selected.len() => {
                            selected[num - 1] = !selected[num - 1];
                        }
                        _ => {
                            println!("  Opcion no reconocida: '{token}'");
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::find_pack;

    #[test]
    fn computes_install_and_uninstall_diff() {
        let pack = find_pack("search-files").unwrap();
        // rg y fd instalados; zoxide y yazi no instalados
        let installed = [true, true, false, false];
        // queremos quitar fd, mantener rg, instalar zoxide, dejar yazi sin instalar
        let desired = [true, false, true, false];

        let plan = compute_manage_plan(pack.tools, &installed, &desired);
        let inst_keys: Vec<&str> = plan.to_install.iter().map(|t| t.key).collect();
        let uninst_keys: Vec<&str> = plan.to_uninstall.iter().map(|t| t.key).collect();

        assert_eq!(inst_keys, vec!["zoxide"]);
        assert_eq!(uninst_keys, vec!["fd"]);
    }
}
