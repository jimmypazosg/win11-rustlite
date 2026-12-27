# Win11-RustLite

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Platform](https://img.shields.io/badge/Platform-Windows%2011%20x64-0078D6?logo=windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

[English](#english) | [Español](#español)

---

<a id="english"></a>

## English

A modular, lightweight, and reversible Rust CLI toolkit to **diagnose, measure (before vs. after), and audit** memory and process usage on an official Windows 11 x64 installation.

> **Important Notice:** This project **does not include, distribute, or recommend modified/third-party Windows 11 ISOs**, nor does it apply destructive memory-flushing tricks (such as global `EmptyWorkingSet`). Every tool prioritizes objective measurement, transparency, and reversibility.

### Design Principles

- **Host / Target Separation:** Development and compilation happen on the main machine (`x86_64-pc-windows-msvc`), and only the standalone portable `.exe` binary is copied to the test machine (Target).
- **Zero Heavy Dependencies:** Native Rust (`clap`, `serde`, `serde_json`, `sysinfo`, `windows`) — no Electron, no Tauri/WebView2, no runtime installers.
- **Privacy by Default:** JSON snapshots do **not** record usernames, personal local paths, or hostnames.
- **Data-Driven Workflow:** Measure a clean baseline, apply selective and reversible changes, reboot under the same idle conditions, and compare real metrics (Physical RAM, Commit Charge, system counters, and grouped processes).

### What `rustlite-diag` Measures

- **Memory Metrics** (via Win32 `GetPerformanceInfo`, with `sysinfo` fallback):
  - Physical RAM (total, used, available)
  - Commit Charge (used, limit, peak)
  - System Cache & Kernel Total
- **System Counters:** Total processes, threads, and handles.
- **Windows 11 Focus Groups (Working Set & instances):**
  - `msedgewebview2`
  - `Browsers (total)` (`msedge`, `chrome`, `firefox`, `brave`, `opera`, `vivaldi`, `arc`, `waterfox`, `librewolf`, `zen`)
  - `Widgets` (`widgets`, `widgetservice`)
  - `SearchHost`
  - `StartMenuExperienceHost`
- **Top Process Groups:** Aggregated by normalized process name (top 15 by default).
- **Before vs. After Comparison:** Computes deltas in MB (MiB) and `%`, rendered as a terminal table or structured JSON (`--json`).

### Workspace Structure

```text
win11-rustlite/
├── Cargo.toml                # Cargo workspace and build profiles (dev, release, release-small)
├── crates/
│   └── rustlite-diag/        # Phase 1 (MVP): JSON snapshot capture & before/after comparator
├── docs/
│   └── BITACORA.md           # Public progress & learning log
├── LICENSE                   # MIT License
└── README.md
```

### Roadmap

- **Phase 1 (MVP — current):** `crates/rustlite-diag` — Portable CLI to capture anonymized RAM, Commit Charge, and grouped process snapshots in JSON, and compare two snapshots showing MB and percentage deltas.
- **Phase 2 (Optional):** `crates/rustlite-tray` — Minimal system tray utility with lightweight live metrics.
- **Phase 3 (Optional):** Startup auditing (`Run` HKCU/HKLM) and auditable verification scripts.

### Build Requirements (Host Machine)

- Windows 11 x64
- [Rust toolchain (`rustup`)](https://rustup.rs/) with target `x86_64-pc-windows-msvc`
- Visual Studio Build Tools (**Desktop development with C++** workload)

### Testing & Building

Clone the repository:

```powershell
git clone https://github.com/jimmypazosg/win11-rustlite.git
cd win11-rustlite
```

Run unit tests:

```powershell
cargo test -p rustlite-diag
```

Standard release build:

```powershell
cargo build --release -p rustlite-diag
```

Size-optimized build (`release-small`: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`):

```powershell
cargo build --profile release-small -p rustlite-diag
```

The portable executable is generated at:

- `target\release\rustlite-diag.exe` (standard release)
- `target\release-small\rustlite-diag.exe` (smallest binary)

### Usage on the Lab Machine (Target)

Copy only `rustlite-diag.exe` to a temporary folder on the target machine (for example, `C:\Lab\rustlite-diag.exe`). No installation or external dependencies are required.

#### 1. Capture the initial state (before)

After signing in and waiting ~2 minutes at idle:

```powershell
.\rustlite-diag.exe snapshot --out before.json --label "initial-baseline"
```

Options:
- `--out`, `-o <PATH>`: Output JSON file path (required).
- `--top <N>`: Maximum number of process groups to store in `top_groups` (default: `15`).
- `--label <TEXT>`: Optional descriptive label to identify the capture.

#### 2. Capture the post-change state (after)

After applying your changes and rebooting under the same idle conditions:

```powershell
.\rustlite-diag.exe snapshot --out after.json --label "post-cleanup"
```

#### 3. Compare both snapshots

```powershell
.\rustlite-diag.exe compare before.json after.json
```

Additional options:
- `--top <N>`: Maximum number of process groups to display in the top changes breakdown (default: `15`).
- `--json`: Output the comparison report as structured JSON instead of a table.

```powershell
.\rustlite-diag.exe compare before.json after.json --json
```

#### Example Output (anonymized sample)

```text
=== Win11-RustLite | Comparativa de Snapshots ===
Antes   : initial-baseline (2026-01-01T10:00:00Z)
Despues : post-cleanup (2026-01-01T10:20:00Z)

Metrica de Memoria              Antes (MB)  Desp. (MB)   Delta (MB) Delta (%)
-----------------------------------------------------------------------------
Commit Usado (Commit Charge)        3400.0      2720.0       -680.0    -20.0%
Commit Pico                         3650.0      2900.0       -750.0    -20.5%
RAM Fisica Usada                    3500.0      2950.0       -550.0    -15.7%
RAM Fisica Disponible               4692.0      5242.0       +550.0    +11.7%
Cache del Sistema                    500.0       480.0        -20.0     -4.0%

Contadores del Sistema               Antes     Despues        Delta Delta (%)
-----------------------------------------------------------------------------
Procesos                               150         128          -22    -14.7%
Hilos                                 1800        1520         -280    -15.6%
Handles                              65000       57200        -7800    -12.0%

Focos Win11 (Working Set)   Inst A->D  Antes (MB)  Desp. (MB)  Delta (MB)  Delta %
---------------------------------------------------------------------------------
msedgewebview2                   6->1       320.0        40.0      -280.0   -87.5%
Browsers (total)                 0->0         0.0         0.0        +0.0    +0.0%
Widgets                          2->0       110.0         0.0      -110.0  -100.0%
SearchHost                       1->1        85.0        82.0        -3.0    -3.5%
StartMenuExperienceHost          1->1        70.0        68.0        -2.0    -2.9%
```

### Git Hygiene & Privacy

`.gitignore` automatically excludes compiled binaries (`target/`, `*.exe`, `*.dll`, `*.pdb`) and local reports (`baseline_*.json`, `snapshot_*.json`, `*_snapshot.json`, `antes.json`, `despues.json`, `before.json`, `after.json`, `*.log`, `*.local.*`, `reports/`, `snapshots/`). Before sharing any sample output in the repository, ensure it is completely anonymized.

### License

Distributed under the [MIT](LICENSE) License.

---

<a id="español"></a>

## Español

Conjunto modular, ligero y reversible de herramientas CLI en Rust para **diagnosticar, medir (antes vs. después) y auditar** el consumo de memoria y procesos en una instalación oficial de Windows 11 x64.

> **Aviso importante:** Este proyecto **no incluye, distribuye ni recomienda ISOs modificadas de Windows 11** de terceros, ni aplica trucos destructivos como vaciados masivos de memoria (`EmptyWorkingSet` global). Todas las herramientas priorizan la medición objetiva, la transparencia y la reversibilidad.

### Principios de diseño

- **Separación Host / Target (Desarrollo / Laboratorio):** Se desarrolla y compila en el equipo principal (`x86_64-pc-windows-msvc`) y se copia únicamente el binario `.exe` portable al equipo de pruebas (Target).
- **Sin dependencias pesadas:** Rust nativo (`clap`, `serde`, `serde_json`, `sysinfo`, `windows`), sin Electron, sin Tauri/WebView2 y sin instaladores adicionales.
- **Privacidad por defecto:** Los snapshots JSON **no** guardan nombres de usuario, rutas locales personales ni nombres de equipo (*hostnames*).
- **Enfoque basado en datos:** Medir el estado base (*baseline*), aplicar cambios selectivos y reversibles, reiniciar en las mismas condiciones de reposo y comparar métricas reales (RAM física, *Commit Charge*, contadores del sistema y grupos de procesos).

### Qué mide `rustlite-diag`

- **Métricas de memoria** (mediante Win32 `GetPerformanceInfo`, con respaldo en `sysinfo`):
  - RAM física (total, usada, disponible)
  - *Commit Charge* (usado, límite, pico)
  - Caché del sistema y memoria total del kernel
- **Contadores del sistema:** Total de procesos, hilos (*threads*) y *handles*.
- **Grupos de foco en Windows 11 (*Working Set* e instancias):**
  - `msedgewebview2`
  - `Browsers (total)` (`msedge`, `chrome`, `firefox`, `brave`, `opera`, `vivaldi`, `arc`, `waterfox`, `librewolf`, `zen`)
  - `Widgets` (`widgets`, `widgetservice`)
  - `SearchHost`
  - `StartMenuExperienceHost`
- **Top grupos de procesos:** Agrupados por nombre normalizado de proceso (top 15 por defecto).
- **Comparativa antes vs. después:** Calcula diferencias en MB (MiB) y `%`, mostradas en tabla legible por consola o en JSON estructurado (`--json`).

### Estructura del workspace

```text
win11-rustlite/
├── Cargo.toml                # Workspace Cargo y perfiles (dev, release, release-small)
├── crates/
│   └── rustlite-diag/        # Fase 1 (MVP): captura de snapshots JSON y comparador antes/después
├── docs/
│   └── BITACORA.md           # Bitácora pública de progreso y aprendizaje
├── LICENSE                   # Licencia MIT
└── README.md
```

### Hoja de ruta

- **Fase 1 (MVP — actual):** `crates/rustlite-diag` — CLI portable para capturar RAM, *Commit Charge* y top N procesos agrupados en JSON anonimizado, y comparar dos snapshots mostrando diferencias en MB y porcentaje.
- **Fase 2 (Opcional):** `crates/rustlite-tray` — Utilidad mínima en bandeja del sistema con métricas ligeras en vivo.
- **Fase 3 (Opcional):** Auditoría de inicio automático (`Run` HKCU/HKLM) y scripts auditables de verificación.

### Requisitos de compilación (Equipo Host)

- Windows 11 x64
- [Rust toolchain (`rustup`)](https://rustup.rs/) con target `x86_64-pc-windows-msvc`
- Visual Studio Build Tools (carga de trabajo **Desarrollo para el escritorio con C++**)

### Tests y compilación

Clona el repositorio:

```powershell
git clone https://github.com/jimmypazosg/win11-rustlite.git
cd win11-rustlite
```

Ejecutar los tests unitarios:

```powershell
cargo test -p rustlite-diag
```

Compilación release estándar:

```powershell
cargo build --release -p rustlite-diag
```

Compilación optimizada en tamaño (`release-small`: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`):

```powershell
cargo build --profile release-small -p rustlite-diag
```

El binario portable quedará en:

- `target\release\rustlite-diag.exe` (release estándar)
- `target\release-small\rustlite-diag.exe` (tamaño mínimo)

### Uso en el equipo de laboratorio (Target)

Copia únicamente `rustlite-diag.exe` a una carpeta temporal del equipo de pruebas (por ejemplo, `C:\Lab\rustlite-diag.exe`). No requiere instalación ni dependencias externas.

#### 1. Capturar estado inicial (antes)

Tras iniciar sesión y esperar ~2 minutos en reposo:

```powershell
.\rustlite-diag.exe snapshot --out antes.json --label "baseline-inicial"
```

Opciones:
- `--out`, `-o <RUTA>`: Ruta del archivo JSON de salida (obligatorio).
- `--top <N>`: Número máximo de grupos de procesos a guardar en `top_groups` (por defecto `15`).
- `--label <TEXTO>`: Etiqueta descriptiva opcional para identificar la medición.

#### 2. Capturar estado posterior (después)

Tras aplicar los ajustes deseados y reiniciar el equipo en las mismas condiciones de reposo:

```powershell
.\rustlite-diag.exe snapshot --out despues.json --label "post-limpieza"
```

#### 3. Comparar ambos snapshots

```powershell
.\rustlite-diag.exe compare antes.json despues.json
```

Opciones adicionales:
- `--top <N>`: Número máximo de grupos de procesos a mostrar en el desglose de mayores cambios (por defecto `15`).
- `--json`: Emite la comparativa en formato JSON estructurado en lugar de tabla.

```powershell
.\rustlite-diag.exe compare antes.json despues.json --json
```

#### Ejemplo de salida (datos ficticios anonimizados)

```text
=== Win11-RustLite | Comparativa de Snapshots ===
Antes   : baseline-inicial (2026-01-01T10:00:00Z)
Despues : post-limpieza (2026-01-01T10:20:00Z)

Metrica de Memoria              Antes (MB)  Desp. (MB)   Delta (MB) Delta (%)
-----------------------------------------------------------------------------
Commit Usado (Commit Charge)        3400.0      2720.0       -680.0    -20.0%
Commit Pico                         3650.0      2900.0       -750.0    -20.5%
RAM Fisica Usada                    3500.0      2950.0       -550.0    -15.7%
RAM Fisica Disponible               4692.0      5242.0       +550.0    +11.7%
Cache del Sistema                    500.0       480.0        -20.0     -4.0%

Contadores del Sistema               Antes     Despues        Delta Delta (%)
-----------------------------------------------------------------------------
Procesos                               150         128          -22    -14.7%
Hilos                                 1800        1520         -280    -15.6%
Handles                              65000       57200        -7800    -12.0%

Focos Win11 (Working Set)   Inst A->D  Antes (MB)  Desp. (MB)  Delta (MB)  Delta %
---------------------------------------------------------------------------------
msedgewebview2                   6->1       320.0        40.0      -280.0   -87.5%
Browsers (total)                 0->0         0.0         0.0        +0.0    +0.0%
Widgets                          2->0       110.0         0.0      -110.0  -100.0%
SearchHost                       1->1        85.0        82.0        -3.0    -3.5%
StartMenuExperienceHost          1->1        70.0        68.0        -2.0    -2.9%
```

### Higiene y privacidad en Git

El archivo `.gitignore` excluye automáticamente binarios compilados (`target/`, `*.exe`, `*.dll`, `*.pdb`) y reportes locales (`baseline_*.json`, `snapshot_*.json`, `*_snapshot.json`, `antes.json`, `despues.json`, `before.json`, `after.json`, `*.log`, `*.local.*`, `reports/`, `snapshots/`). Antes de compartir cualquier ejemplo en el repositorio, asegúrate de que esté completamente anonimizado.

### Licencia

Distribuido bajo la licencia [MIT](LICENSE).
