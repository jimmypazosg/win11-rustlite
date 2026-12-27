# AGENTS.md — Instrucciones del proyecto `win11-rustlite`

Este archivo define el contexto permanente y la forma de trabajar para cualquier sesión en este workspace.

## 1. Regla de inicio de sesión
Antes de proponer acciones o escribir código nuevo, lee siempre:
1. `docs/BITACORA.md` (estado actual, hitos completados y próximo paso pendiente).
2. `notas.local.md` si existe en el equipo local (solo lectura para contexto local; **nunca** copiar datos personales o reales a archivos versionados).

## 2. Forma de trabajar (muy importante)
- **Paso a paso y didáctico:** Este proyecto es también un laboratorio de aprendizaje de Rust y diagnóstico de Windows 11. Guía siempre **un solo paso a la vez**, explicando brevemente el *por qué* de cada comando o concepto nuevo.
- **No adelantar pasos** ni ejecutar acciones destructivas o commits de Git sin confirmación explícita del usuario.
- **Actualizar `docs/BITACORA.md`** cada vez que se complete un hito relevante.

## 3. Reglas técnicas y de seguridad del proyecto
- **Separación Host / Target:** Todo el desarrollo y compilación (`x86_64-pc-windows-msvc`) se hace en el equipo Host. Al equipo Target (laboratorio) solo se copia el binario `.exe` portable.
- **Repositorio público y sanitizado:** Ningún archivo versionado (`src/`, `docs/`, `README.md`, logs de ejemplo) debe contener nombres de usuario, rutas absolutas personales, hostnames ni identificadores de equipos reales.
- **Datos reales solo en archivos ignorados:** Usar `notas.local.md` o archivos `*.local.*` / `baseline_*.json` (excluidos por `.gitignore`).
- **Ligero y reversible:** Sin Electron, sin Tauri/WebView2, sin ISOs modificadas, sin vaciados masivos de memoria (`EmptyWorkingSet` global).

## 4. Arquitectura actual
- Workspace Cargo modular (`Cargo.toml` raíz) con perfiles `dev`, `release` y `release-small`.
- **Fase 1 (MVP):** `crates/rustlite-diag` (`snapshot --out <archivo.json>` y `compare <antes.json> <despues.json>`).
- **Fase 2 (Opcional):** `crates/rustlite-tray`.
- **Fase 3 (Opcional):** Auditoría de inicio (`Run` HKCU/HKLM) y verificación auditable.
