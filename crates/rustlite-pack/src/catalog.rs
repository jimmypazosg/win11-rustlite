#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub key: &'static str,
    pub name: &'static str,
    pub winget_id: &'static str,
    pub repo_url: &'static str,
    pub summary: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Pack {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub tools: &'static [Tool],
}

const SEARCH_FILES_TOOLS: &[Tool] = &[
    Tool {
        key: "rg",
        name: "ripgrep",
        winget_id: "BurntSushi.ripgrep.MSVC",
        repo_url: "https://github.com/BurntSushi/ripgrep",
        summary: "Busqueda ultrarrapida de texto dentro de archivos (0 MB en reposo)",
    },
    Tool {
        key: "fd",
        name: "fd",
        winget_id: "sharkdp.fd",
        repo_url: "https://github.com/sharkdp/fd",
        summary: "Busqueda instantanea de archivos y carpetas por nombre",
    },
    Tool {
        key: "zoxide",
        name: "zoxide",
        winget_id: "ajeetdsouza.zoxide",
        repo_url: "https://github.com/ajeetdsouza/zoxide",
        summary: "Salto inteligente a carpetas frecuentes en 2-3 teclas",
    },
    Tool {
        key: "yazi",
        name: "Yazi",
        winget_id: "sxyazi.yazi",
        repo_url: "https://github.com/sxyazi/yazi",
        summary: "Explorador de archivos en Rust con I/O asincrono",
    },
];

pub const PACKS: &[Pack] = &[Pack {
    id: "search-files",
    title: "Busqueda y Archivos (Rust)",
    description: "Herramientas portables oficiales en Rust para buscar y navegar archivos al instante sin procesos en segundo plano.",
    tools: SEARCH_FILES_TOOLS,
}];

pub fn find_pack(id: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
}

pub fn filter_tools(
    pack: &Pack,
    only: &[String],
    exclude: &[String],
) -> Result<Vec<&'static Tool>, String> {
    if !only.is_empty() && !exclude.is_empty() {
        return Err("No puedes combinar --only y --exclude al mismo tiempo.".to_string());
    }

    for token in only.iter().chain(exclude.iter()) {
        let exists = pack
            .tools
            .iter()
            .any(|t| t.key.eq_ignore_ascii_case(token) || t.name.eq_ignore_ascii_case(token));
        if !exists {
            let valid: Vec<&str> = pack.tools.iter().map(|t| t.key).collect();
            return Err(format!(
                "Herramienta desconocida '{}' en el pack '{}'. Validas: {}",
                token,
                pack.id,
                valid.join(", ")
            ));
        }
    }

    let selected: Vec<&'static Tool> = pack
        .tools
        .iter()
        .filter(|t| {
            if !only.is_empty() {
                only.iter()
                    .any(|o| t.key.eq_ignore_ascii_case(o) || t.name.eq_ignore_ascii_case(o))
            } else if !exclude.is_empty() {
                !exclude
                    .iter()
                    .any(|e| t.key.eq_ignore_ascii_case(e) || t.name.eq_ignore_ascii_case(e))
            } else {
                true
            }
        })
        .collect();

    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_default_search_files_pack() {
        let pack = find_pack("search-files").expect("pack search-files debe existir");
        assert_eq!(pack.tools.len(), 4);
        assert_eq!(pack.tools[0].winget_id, "BurntSushi.ripgrep.MSVC");
    }

    #[test]
    fn filters_tools_with_only_and_exclude() {
        let pack = find_pack("search-files").unwrap();

        let only_res = filter_tools(pack, &["rg".to_string(), "fd".to_string()], &[]).unwrap();
        let keys: Vec<&str> = only_res.iter().map(|t| t.key).collect();
        assert_eq!(keys, vec!["rg", "fd"]);

        let exc_res = filter_tools(pack, &[], &["yazi".to_string()]).unwrap();
        let keys: Vec<&str> = exc_res.iter().map(|t| t.key).collect();
        assert_eq!(keys, vec!["rg", "fd", "zoxide"]);

        assert!(filter_tools(pack, &["inexistente".to_string()], &[]).is_err());
        assert!(filter_tools(pack, &["rg".to_string()], &["fd".to_string()]).is_err());
    }
}
