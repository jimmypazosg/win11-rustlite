use crate::catalog::Tool;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WingetAction {
    Install,
    Uninstall,
}

impl WingetAction {
    pub fn label(self) -> &'static str {
        match self {
            WingetAction::Install => "Instalar",
            WingetAction::Uninstall => "Desinstalar",
        }
    }
}

pub fn build_winget_args(action: WingetAction, winget_id: &str) -> Vec<&str> {
    match action {
        WingetAction::Install => vec![
            "install",
            "--id",
            winget_id,
            "--exact",
            "--accept-source-agreements",
            "--accept-package-agreements",
        ],
        WingetAction::Uninstall => vec![
            "uninstall",
            "--id",
            winget_id,
            "--exact",
            "--accept-source-agreements",
        ],
    }
}

pub fn is_installed(winget_id: &str) -> bool {
    let output = Command::new("winget")
        .args([
            "list",
            "--id",
            winget_id,
            "--exact",
            "--accept-source-agreements",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();

    let Ok(out) = output else {
        return false;
    };

    if !out.status.success() {
        return false;
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .to_ascii_lowercase()
        .contains(&winget_id.to_ascii_lowercase())
}

pub fn execute_action(action: WingetAction, tool: &Tool, dry_run: bool) -> Result<(), String> {
    let args = build_winget_args(action, tool.winget_id);
    if dry_run {
        println!(
            "  [dry-run] winget {} ({})",
            args.join(" "),
            tool.name
        );
        return Ok(());
    }

    println!(
        "==> {} {} [{}] ...",
        action.label(),
        tool.name,
        tool.winget_id
    );
    let status = Command::new("winget")
        .args(&args)
        .status()
        .map_err(|e| format!("No se pudo ejecutar winget para '{}': {e}", tool.name))?;

    if status.success() {
        println!("    OK: {} completado.", tool.name);
        Ok(())
    } else {
        Err(format!(
            "winget devolvio codigo {:?} al {} {}",
            status.code(),
            action.label().to_lowercase(),
            tool.name
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_exact_winget_commands() {
        let inst = build_winget_args(WingetAction::Install, "sharkdp.fd");
        assert_eq!(
            inst,
            vec![
                "install",
                "--id",
                "sharkdp.fd",
                "--exact",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ]
        );

        let uninst = build_winget_args(WingetAction::Uninstall, "sharkdp.fd");
        assert_eq!(
            uninst,
            vec![
                "uninstall",
                "--id",
                "sharkdp.fd",
                "--exact",
                "--accept-source-agreements",
            ]
        );
    }
}
