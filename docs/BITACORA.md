# Bitácora de Progreso y Aprendizaje — Win11-RustLite

> Archivo público y sanitizado. Registra el avance del proyecto, los conceptos aprendidos y el próximo paso pendiente para poder retomar en cualquier sesión sin perder contexto.

---

## Estado actual

- **Fase:** Fase 1 (MVP) completada — `crates/rustlite-diag`
- **Último paso completado:** Paso 9 — `README.md` bilingüe (EN/ES), inicialización de Git en `main` y primer push al repositorio público (`49b6c86`).
- **Próximo paso pendiente:** Paso 10 — Decidir siguiente mejora en `rustlite-diag` (ej. incluir `widgetboard` en el grupo `Widgets` y/o añadir columna de proceso padre para `msedgewebview2`) o avanzar a Fase 2/3.
- **Git:** Rama `main` inicializada y sincronizada con `origin/main` en GitHub.

---

## Registro paso a paso

### Paso 0 — Estructura inicial del workspace
- **Qué se hizo:** Se creó el workspace Cargo raíz (`Cargo.toml`), `.gitignore` estricto (excluye binarios, `target/` y reportes locales), `README.md`, `LICENSE` (MIT) y el crate `crates/rustlite-diag` con:
  - `src/main.rs`: interfaz CLI con `clap` (`snapshot` y `compare`).
  - `src/metrics.rs`: lectura de RAM y *Commit Charge* real con Win32 (`GetPerformanceInfo`) + procesos agrupados con `sysinfo`.
  - `src/compare.rs`: cálculo de deltas (MB y `%`) y tabla comparativa antes/después.
- **Conceptos clave:**
  - **Cargo Workspace:** permite tener varios binarios/crates independientes en un mismo repositorio compartiendo versiones de dependencias y perfiles de compilación.
  - **Perfil `release-small`:** compila optimizando tamaño (`opt-level = "z"`, `lto = true`, `strip = true`) para obtener un `.exe` portable muy ligero.

### Paso 1 — Instalación de Rust (`rustup`)
- **Qué se hizo:** Se instaló `Rustlang.Rustup` mediante `winget`.

### Paso 2 — Verificación del toolchain en PowerShell
- **Qué se hizo:** Se abrió una nueva PowerShell y se verificó con `rustup show` y `rustc --version` que el toolchain activo es `stable-x86_64-pc-windows-msvc`.
- **Conceptos clave:**
  - `rustup`: gestor de versiones y *targets* de Rust.
  - `rustc`: el compilador de Rust.
  - `cargo`: gestor de proyectos, dependencias (*crates*), compilación y tests.
  - No hace falta ejecutar PowerShell como Administrador para programar ni compilar en Rust.

### Paso 3 — Primera ejecución de `cargo test -p rustlite-diag`
- **Qué se hizo:** Se ejecutó `cargo test -p rustlite-diag`. Cargo descargó correctamente todos los *crates* desde `crates.io`, pero la compilación se detuvo porque falta el enlazador de Microsoft (`link.exe`).
- **Concepto clave:** En Windows con el target `x86_64-pc-windows-msvc`, `rustc` compila el código Rust a código objeto, pero necesita el **linker de MSVC (`link.exe`)** y las librerías base del SDK de Windows (incluidos en Visual Studio Build Tools) para unir todo y producir un `.exe` nativo.

### Paso 4 — Instalación de Build Tools (C++) y primeros tests en verde
- **Qué se hizo:** Se instaló `Microsoft.VisualStudio.2022.BuildTools` con la carga de trabajo C++ (`VCTools` + Windows 11 SDK). Al compilar `rustlite-diag`, `rustc` detectó dos closures en `src/metrics.rs` (`System::name()` y `System::os_version()`) porque en `sysinfo 0.40` devuelven `Result` en vez de `Option`. Se corrigió de `||` a `|_|` y los 3 tests unitarios pasaron en 1.29 s sin warnings.
- **Conceptos clave:**
  - **`Option<T>` vs `Result<T, E>` en Rust:** `.unwrap_or_else(|| ...)` sirve para `Option` (no recibe argumento cuando es `None`), mientras que en `Result` el closure recibe el error (`|err| ...`, o `|_| ...` si lo ignoramos).
  - **Compilación incremental de Cargo:** la primera compilación compiló las 66 dependencias (~36 s); tras editar 2 líneas, la recompilación solo tardó **1.29 s**.

### Paso 5 — Compilación de binarios `release` y `release-small`
- **Qué se hizo:** Se compiló `rustlite-diag` con los dos perfiles de producción (`cargo build --release -p rustlite-diag` y `cargo build --profile release-small -p rustlite-diag`), ambos sin errores ni warnings.
- **Comparativa de tamaños:**
  - `target/release/rustlite-diag.exe`: **938.5 KB (~0.92 MB)**
  - `target/release-small/rustlite-diag.exe`: **437.5 KB (~0.43 MB)** — una reducción del **53%** gracias a `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true` y `panic = "abort"`.
- **Concepto clave:** A diferencia de apps Electron/Tauri (que pesan decenas o cientos de MB), un binario nativo en Rust con perfil `release-small` cabe en menos de medio megabyte y no requiere instalar nada en el equipo Target.

### Paso 6 — Prueba en vivo de `snapshot` y `compare`
- **Qué se hizo:** Se ejecutó el binario `target/release-small/rustlite-diag.exe` localmente generando dos snapshots temporales (`*.local.json`, ignorados por Git) y comparándolos con `compare`.
- **Verificación:**
  - Confirmada la lectura nativa de Win32 (`Fuente memoria: win32_get_performance_info`) con RAM física, *Commit Charge*, procesos, hilos y *handles*.
  - Confirmada la agrupación de procesos (`browser:*`, `msedgewebview2`, `svchost`, etc.) y la tabla dedicada de focos de Windows 11 (`msedgewebview2`, `Browsers (total)`, `Widgets`, `SearchHost`, `StartMenuExperienceHost`).
  - Confirmado que los JSON generados no contienen nombres de usuario, *hostnames* ni rutas personales.

### Paso 7 — Primera medición real en el equipo de laboratorio (Target)
- **Qué se hizo:** Se copió únicamente `target/release-small/rustlite-diag.exe` (437 KB) al equipo de laboratorio (~8 GB RAM) y se capturó el primer `baseline-inicial` (`antes.json`) tras reinicio limpio en reposo.
- **Hallazgo clave (anonimizado):** `rustlite-diag.exe` funcionó de forma totalmente portable con `win32_get_performance_info`. El mayor consumidor en reposo volvió a ser **`msedgewebview2`** (6 instancias), seguido de los procesos propios del shell de Windows 11 (`explorer`, `svchost`, `startmenuexperiencehost`, `searchhost`).
- **Lección de laboratorio:** Siempre esperar a que terminen las tareas post-Windows Update (`TiWorker`/`TrustedInstaller`) antes de capturar el baseline para no contaminar la medición.

### Paso 8 — Ciclo completo `antes.json` vs `despues.json` y análisis científico
- **Qué se hizo:** Se identificó que `SearchHost.exe` era el proceso padre de las 6 instancias de `msedgewebview2`, se aplicó un ajuste oficial y reversible (`DisableSearchBoxSuggestions = 1` e `IsDynamicSearchBoxEnabled = 0` en `HKCU`), se reinició y se ejecutó `rustlite-diag compare antes.json despues.json`.
- **Lección científica clave:**
  - `compare` demostró en segundos que desactivar sugerencias web de Bing **no elimina** las 6 instancias de `msedgewebview2` en `SearchHost` (ya que Windows 11 usa WebView2 para renderizar su propia UI de búsqueda).
  - También permitió ver con transparencia de dónde vino el cambio real (cierre de `notepad`, `lockapp`, aparición de `updater`, `crossdeviceresume` y `widgetboard`), evitando atribuir ahorros a la causa equivocada.
- **Mejora real detectada para `rustlite-diag`:** En Windows 11 moderno existe el proceso `widgetboard` además de `widgets`/`widgetservice`; conviene agruparlo dentro del foco `Widgets` en `src/metrics.rs`.

### Paso 9 — `README.md` bilingüe, inicialización de Git y primer push a GitHub
- **Qué se hizo:** Se generó un `README.md` bilingüe (inglés y español en el mismo archivo, con *badges* y ejemplo de salida anonimizado), se actualizó la URL del repositorio en `Cargo.toml`, se inicializó Git en la rama `main`, se verificó con `git status --ignored -s` que los archivos locales (`target/`, `notas.local.md`, `*.local.json`, `*.exe`) quedan excluidos, y se subió el primer commit (`49b6c86`) a `origin/main`.
- **Conceptos clave:**
  - `git status --ignored -s`: audita qué archivos están ignorados (`!!`) frente a los no rastreados (`??`) antes del primer commit.
  - `git ls-remote --symref <url> HEAD`: consulta la rama por defecto de un repositorio remoto sin descargar nada.

---

## Hitos completados (Fase 1)

- [x] **Paso 3:** Ejecutar `cargo test -p rustlite-diag` (comprobar dependencias + enlazador C++ MSVC + tests unitarios).
- [x] **Paso 4:** Instalar Visual Studio Build Tools (C++) y pasar tests en verde.
- [x] **Paso 5:** Compilar binarios `release` y `release-small` (437.5 KB).
- [x] **Paso 6:** Prueba en vivo local de `snapshot` y `compare`.
- [x] **Paso 7–8:** Mediciones reales y comparativa `antes.json` vs `despues.json` en el equipo de laboratorio (Target).
- [x] **Paso 9:** `README.md` bilingüe, revisión de sanitización, inicialización de Git (`main`) y primer push a GitHub.
