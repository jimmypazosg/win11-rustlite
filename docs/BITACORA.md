# Bitácora de Progreso y Aprendizaje — Win11-RustLite

> Archivo público y sanitizado. Registra el avance del proyecto, los conceptos aprendidos y el próximo paso pendiente para poder retomar en cualquier sesión sin perder contexto.

---

## Estado actual

- **Fase:** Fase 4 iniciada — `crates/rustlite-pack` (orquestador declarativo e interactivo de packs oficiales sobre `winget`)
- **Último paso completado:** Paso 17 (`v0.3.0`) — `crates/rustlite-tray` (**145.5 KB**, 15/15 tests) verificado en vivo en el Target tras reinicio con *Iniciar con Windows* activo (`HKCU\Run\Win11RustLiteTray` detectado por `audit-startup`): **2.14 MB** de memoria privada, **14.66 MB** Working Set, 187 handles y 0.05 s de CPU.
- **Próximo paso pendiente:** Confirmar commit/push de `v0.3.0` (`crates/rustlite-tray`, `Cargo.toml`, `README.md`, `BITACORA.md`).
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

### Paso 10 — Mejora `rustlite-diag v0.1.1`: `widgetboard` en `Widgets` y detección de proceso padre de `msedgewebview2`
- **Qué se hizo:**
  - **9A (`widgetboard`):** Se extrajo `is_widget_process` usando la macro `matches!` en `crates/rustlite-diag/src/metrics.rs` para agrupar `widgets`, `widgetservice` y `widgetboard` tanto en `top_groups` como en `focus_groups`.
  - **9B (Proceso padre de `msedgewebview2`):** Se añadió `resolve_webview2_host`, que recorre `process.parent()` de `sysinfo` hacia arriba saltando subprocesos hijos de `msedgewebview2` (con límite de 16 saltos anti-ciclos) hasta encontrar la app anfitriona real (ej. `searchhost`, `widgets`). Se añadió `webview2_by_parent` a `Snapshot` con `#[serde(default, skip_serializing_if = "Vec::is_empty")]` (100% retrocompatible con snapshots v0.1.0) y se imprimió la tabla `WebView2 por App Padre` en `snapshot`.
  - **Versión y compilación:** Se subió la versión del workspace a `0.1.1` en `Cargo.toml`, pasaron los 4 tests unitarios (`cargo test -p rustlite-diag`) y se compiló el binario portable `target/release-small/rustlite-diag.exe` (**440.5 KB**).
- **Conceptos clave:**
  - **`matches!` y DRY:** centralizar la clasificación en una función auxiliar evita divergencias entre el ranking general y los focos.
  - **Closures genéricas (`F: Fn(...)`) para testabilidad:** inyectar la búsqueda de procesos como closure permite probar árboles de padres anidados, nodos huérfanos y ciclos en tests unitarios sin depender del SO.
  - **Retrocompatibilidad con `#[serde(default)]`:** permite evolucionar el esquema JSON sin romper la lectura de snapshots anteriores.

### Paso 11 — Laboratorio remoto por OpenSSH (LAN) y hallazgos de Windows 11 moderno (Widgets y UCPD)
- **Qué se hizo:**
  - Se verificó `rustlite-diag v0.1.1` en el equipo de laboratorio (Target): confirmó `msedgewebview2` (6 inst, ~342 MB) bajo `searchhost` y la agrupación de `widgetboard` + `widgets` (2 inst, ~73 MB) en el foco `Widgets`.
  - Se configuró **OpenSSH Server** nativo de Windows 11 en el Target para desplegar binarios con `scp` y ejecutar mediciones con `ssh` desde el Host, manteniendo el control paso a paso.
  - Se capturó `baseline_ssh.json` vía SSH y se desinstaló oficialmente el paquete `Windows Web Experience Pack` (`9MSSGKG348SP`) con `winget` (100% reversible con `winget install 9MSSGKG348SP`), reiniciando el Target para medir el impacto real.
- **Hallazgos clave y buenas prácticas aprendidas:**
  - **OpenSSH seguro entre dos Windows 11 en LAN:**
    1. Restringir la regla de firewall `OpenSSH-Server-In-TCP` (puerto 22) únicamente al perfil **`Private`** (y cambiar la red doméstica de `Public` a `Private` si hace falta).
    2. Usar una **llave Ed25519 dedicada** para el laboratorio y resolver el Target por **mDNS (`.local`)** para no depender de IPs DHCP dinámicas.
    3. **Detalle crítico de Windows OpenSSH:** si la cuenta del Target pertenece a `BUILTIN\Administradores` (`S-1-5-32-544`), OpenSSH ignora `~/.ssh/authorized_keys` y exige `C:\ProgramData\ssh\administrators_authorized_keys` (ASCII/UTF-8 sin BOM) con permisos estrictos solo para `SYSTEM` (`*S-1-5-18`) y `Administradores` (`*S-1-5-32-544`).
    4. Configurar `HKLM:\SOFTWARE\OpenSSH\DefaultShell` apuntando a PowerShell y verificar siempre el usuario real con `whoami` (en Windows con cuentas locales/Microsoft puede diferir del nombre de la carpeta en `C:\Users\`).
  - **Visibilidad elevada en `rustlite-diag`:** ejecutar `rustlite-diag` en una sesión elevada (como SSH Administrador) permite leer el Working Set real de procesos protegidos del sistema (`svchost`, `msmpeng`, `memory compression`) que una consola estándar no muestra. Para comparativas válidas, capturar siempre `antes` y `despues` con el mismo nivel de privilegios.
  - **Widgets en Windows 11 moderno:** desactivar Widgets tanto en la **barra de tareas** como en la **pantalla de bloqueo** solo oculta la interfaz, pero mantiene 2 procesos de `widgets` (~69–73 MB) en memoria. Además, Windows 11 protege `HKLM\SOFTWARE\Policies\Microsoft\Dsh\AllowNewsAndInterests` frente a escritura desde scripts (`powershell.exe` / `reg.exe`), incluso con sesión elevada y `FullControl`. La vía oficial, limpia y reversible sin desactivar protecciones es `winget uninstall --id 9MSSGKG348SP` (reversible con `winget install 9MSSGKG348SP`).

### Paso 12 — Medición real `post-sin-widgets` y análisis científico vía SSH
- **Qué se hizo:** Tras el reinicio y reposo del equipo de laboratorio (Target), se ejecutó en remoto vía OpenSSH `rustlite-diag snapshot --out post_sin_widgets.json --label post-sin-widgets` y `rustlite-diag compare baseline_ssh.json post_sin_widgets.json` (ambos con el mismo nivel elevado de privilegios).
- **Resultados verificados (anonimizados):**
  - **Foco `Widgets`:** pasó de **2 → 0 instancias** (`68.8 MB → 0.0 MB`, **`-68.8 MB` / `-100.0%`**). Eliminación completa y limpia de `widgets` / `widgetboard` / `widgetservice` en reposo.
  - **Memoria global:** RAM Física Usada bajó de `3552.1 MB` a `2844.8 MB` (`-707.2 MB`, `-19.9%`, dejando `5153.8 MB` disponibles de ~8 GB) y Commit Usado bajó de `2923.6 MB` a `2434.7 MB` (`-488.9 MB`, `-16.7%`).
  - **WebView2 por App Padre:** `msedgewebview2` permaneció en `6 → 6` instancias (`338.6 MB`), 100% bajo `searchhost`.
- **Lección científica clave:**
  - Aunque la caída global fue de `-707.2 MB` en RAM y `-488.9 MB` en Commit, el ahorro **directo atribuible** a desinstalar `Windows Web Experience Pack` es **`-68.8 MB`** (`Widgets 2→0`). El resto del descenso global proviene del reinicio limpio (`memory compression` `153.4 → 0 MB`, `svchost` `45→40` instancias `-60.3 MB`, caché del sistema `-2682.8 MB`), incluso con actividad temporal post-arranque (`backgroundtaskhost` `+183.3 MB`, `systemsettings` `+110.3 MB`).
  - **Tip de PowerShell + SSH:** al encadenar comandos remotos con variables de PowerShell como `$LASTEXITCODE`, usar **comillas simples** (`ssh host '...'`) en el Host evita que PowerShell local expanda `$LASTEXITCODE` antes de enviarlo al equipo remoto.

### Paso 13 — `rustlite-diag v0.1.2`: delta de `WebView2 por App Padre` en `compare`
- **Qué se hizo:**
  - Se añadió `webview2_parent_diffs: Vec<ProcessGroupDiff>` a `ComparisonReport` en `crates/rustlite-diag/src/compare.rs` con `#[serde(skip_serializing_if = "Vec::is_empty")]` para mantener 100% de retrocompatibilidad con snapshots v0.1.0.
  - Se reutilizó `diff_group_lists` para calcular y ordenar los cambios por app anfitriona de WebView2, y se extrajo `print_group_diff_table` (refactor DRY) eliminando bucles duplicados de formato.
  - Se añadió el test unitario `computes_webview2_parent_diffs` (5/5 tests en verde, 0 warnings), se subió la versión del workspace a `0.1.2` en `Cargo.toml` y se compiló `release-small` (**440.0 KB**, incluso 0.5 KB más ligero que v0.1.1 gracias al refactor DRY).
  - Se desplegó por `scp` al equipo de laboratorio (Target) y se verificó en vivo con `compare baseline_ssh.json post_sin_widgets.json`, mostrando la nueva sección `WebView2 por App Padre` (`searchhost 6->6`, `305.3 → 338.6 MB`).
- **Conceptos clave:**
  - **DRY y tamaño de binario:** factorizar helpers de formato (`print_group_diff_table`) no solo hace el código más legible; con `opt-level = "z"` y `lto = true`, también reduce las llamadas duplicadas a `std::fmt` y el tamaño final del `.exe`.

### Paso 14 — `rustlite-diag v0.2.0`: subcomando `audit-startup` (Fase 3)
- **Qué se hizo:**
  - Se activó el feature `Win32_System_Registry` en el crate `windows` del workspace (`Cargo.toml`) y se subió la versión a `0.2.0`.
  - Se creó `crates/rustlite-diag/src/startup.rs` con un guard RAII (`RegKeyGuard(HKEY)` + `impl Drop`) para leer de forma segura y **100% solo lectura** las claves `HKCU\Run`, `HKLM\Run` y `HKLM\WOW6432Node\...\Run` junto con `Explorer\StartupApproved\Run` y `Run32`.
  - Se añadió sanitización automática de rutas de usuario (`C:\Users\<nombre>\` → `C:\Users\<USER>\`, preservando `Public` y `Default`) y el subcomando CLI `rustlite-diag audit-startup [--out <archivo.json>] [--json]`.
  - Pasaron 7/7 tests unitarios sin warnings, se compiló `release-small` (**455.5 KB**) y se verificó en vivo en el Target vía SSH (distinguiendo correctamente entradas activas frente a entradas deshabilitadas en el Administrador de tareas).
- **Conceptos clave:**
  - **RAII y `Drop` en Rust:** encapsular un handle nativo de Win32 (`HKEY`) en un `struct` con `impl Drop` garantiza que `RegCloseKey` siempre se ejecuta al salir del ámbito, incluso ante retornos anticipados o errores.
  - **`StartupApproved\Run` en Windows 11:** desactivar una app desde el Administrador de tareas no borra su entrada en `Run`; escribe un `REG_BINARY` cuyo primer byte es impar (`0x03`, `0x07`, ...) si está deshabilitada o par (`0x02`, `0x06`, ...) si está habilitada.

### Paso 15 — Fase 2: `crates/rustlite-tray` (monitor nativo Win32 en bandeja del sistema)
- **Qué se hizo:**
  - Se añadió `crates/rustlite-tray` como segundo miembro del workspace Cargo (`Cargo.toml`), reutilizando `windows` con las features GUI nativas (`Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_System_ProcessStatus`, `Win32_System_LibraryLoader`).
  - Se creó `src/monitor.rs` (lectura de `GetPerformanceInfo`, clasificación de presión Verde `<70%` / Ámbar `70–85%` / Rojo `>=85%`, formato de tooltip dentro del límite Win32 de 127 UTF-16 chars y 2 tests unitarios) y `src/tray.rs` (ventana oculta de mensajes, icono circular 16×16 generado dinámicamente con GDI en memoria sin `.ico` externos, `SetTimer` cada 5 s, menú contextual nativo con *Actualizar ahora*, *Abrir Administrador de tareas* y *Salir* limpiando con `NIM_DELETE`).
  - Se usó `#![cfg_attr(not(test), windows_subsystem = "windows")]` en `src/main.rs` para evitar la ventana de consola en producción sin perder la salida de `cargo test`.
  - Pasaron **9/9 tests unitarios** en todo el workspace sin warnings, se compiló `release-small` obteniendo **`rustlite-tray.exe` de 129.5 KB**, se desplegó en el Target por `scp` y se verificó en ejecución real: **2.15 MB de memoria privada** (`PrivateMemorySize64`), **16.21 MB de Working Set** (incluyendo DLLs compartidas de Win32), **3 hilos**, **194 handles** y **0.17 s** de CPU acumulada (~0% en reposo).
- **Conceptos clave:**
  - **Cargo Workspace multi-crate:** compartir versión y dependencias desde el `Cargo.toml` raíz mientras cada crate activa solo sus propias features de `windows` (evitando engordar `rustlite-diag` con APIs GUI).
  - **`#![cfg_attr(not(test), windows_subsystem = "windows")]`:** directiva condicional que oculta la consola al ejecutar el `.exe` pero la mantiene activa al correr `cargo test`.
  - **Bucle de mensajes Win32 + `SetTimer`:** el hilo queda dormido esperando mensajes del SO (`GetMessageW`), logrando ~0% CPU en reposo.

### Paso 16 — Fase 4: `crates/rustlite-pack` (gestor de packs oficiales en Rust sobre `winget`)
- **Qué se hizo:**
  - Se creó el tercer crate del workspace (`crates/rustlite-pack`) reutilizando únicamente `clap` del workspace (sin dependencias externas nuevas).
  - Se implementaron 4 módulos:
    - `src/catalog.rs`: catálogo oficial tipado con el primer pack `search-files` (`ripgrep`, `fd`, `zoxide`, `Yazi`) y filtros `--only` / `--exclude`.
    - `src/winget.rs`: detección de estado (`winget list --id ... --exact`), construcción de comandos exactos y soporte `--dry-run`.
    - `src/interactive.rs`: selector interactivo por consola (`[x]` / `[ ]`) y planificador `compute_manage_plan` que calcula qué instalar y qué desinstalar en una sola operación (`manage`).
    - `src/main.rs`: subcomandos `list`, `status`, `install`, `uninstall` y `manage`.
  - Pasaron **13/13 tests unitarios** en todo el workspace (4 nuevos en `rustlite-pack`) sin warnings, se compiló `release-small` (**424 KB**), se copió al Target por `scp` y se instaló el pack `search-files` completo (`4/4` verificados con SHA256 en 43 s).
  - **Verificación real en Target:** los 4 comandos quedaron en `PATH` (`rg 16.0.0`, `fd 10.5.2`, `zoxide 0.11.0`, `Yazi 26.9.1`), `fd` listó 3,370 `.dll` en `System32` en **236.2 ms** frente a **434.4 ms** de `Get-ChildItem` (**1.84× más rápido** en 1 nivel), `rustlite-diag audit-startup` confirmó **0 entradas nuevas en el arranque** y **0 MB en segundo plano**, y `rustlite-pack uninstall search-files` confirmó la **reversibilidad completa** en un solo comando.
- **Conceptos clave:**
  - **Orquestación sobre `winget` vs. reempaquetado:** delegar la descarga e instalación a `winget --id <ID> --exact` conserva la cadena de confianza oficial (repos de GitHub + verificación SHA256 de Microsoft) mientras ofrece una experiencia unificada de pack 100% reversible.
  - **Cálculo declarativo de diferencias (`compute_manage_plan`):** comparar el estado actual (`installed: &[bool]`) contra el estado deseado (`desired: &[bool]`) permite marcar y desmarcar herramientas en una sola pantalla y ejecutar solo los cambios necesarios.

### Paso 17 — `rustlite-tray v0.3.0`: mejoras 100% gráficas para usuario de escritorio
- **Qué se hizo:**
  - Se subió la versión del workspace a `0.3.0` en `Cargo.toml` y se añadieron las features Win32 `Win32_System_Diagnostics_ToolHelp`, `Win32_System_Threading` y `Win32_System_Registry` exclusivamente a `crates/rustlite-tray/Cargo.toml`.
  - En `crates/rustlite-tray/src/monitor.rs` se añadió `read_top_processes(5)` usando APIs Win32 puras (`CreateToolhelp32Snapshot`, `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`, `GetProcessMemoryInfo`) ejecutado **solo bajo demanda al abrir el menú** (manteniendo ~0% CPU en reposo) y agrupado por nombre de proceso.
  - Se creó `crates/rustlite-tray/src/autorun.rs` con `RegKeyGuard` RAII para leer y alternar la entrada `Win11RustLiteTray` en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (100% reversible y visible en *Aplicaciones de inicio* / `rustlite-diag audit-startup`).
  - En `crates/rustlite-tray/src/tray.rs` se amplió el menú contextual nativo con: **Top 5 procesos (RAM)**, **Aplicaciones de inicio (Windows)** (`ms-settings:startupapps`) y casilla **Iniciar con Windows** (`MF_CHECKED` / `MF_UNCHECKED`).
  - Pasaron **15/15 tests unitarios** en todo el workspace (2 nuevos en `rustlite-tray`), 0 warnings, binario `release-small` de **145.5 KB** desplegado en `C:\Lab\rustlite-tray.exe` del Target y verificado tras reinicio real: arrancó automáticamente (`Win11RustLiteTray` visible en `rustlite-diag audit-startup`) con **2.14 MB de memoria privada**, **14.66 MB de Working Set**, **187 handles** y **0.05 s de CPU**.
- **Conceptos clave:**
  - **Medición bajo demanda vs. polling continuo:** enumerar todos los procesos solo cuando el usuario hace clic en el icono evita gastar CPU cada 5 segundos y mantiene la huella mínima en segundo plano.

---

## Hitos completados (Fases 1, 2 y 3)

- [x] **Paso 3:** Ejecutar `cargo test -p rustlite-diag` (comprobar dependencias + enlazador C++ MSVC + tests unitarios).
- [x] **Paso 4:** Instalar Visual Studio Build Tools (C++) y pasar tests en verde.
- [x] **Paso 5:** Compilar binarios `release` y `release-small` (437.5 KB).
- [x] **Paso 6:** Prueba en vivo local de `snapshot` y `compare`.
- [x] **Paso 7–8:** Mediciones reales y comparativa `antes.json` vs `despues.json` en el equipo de laboratorio (Target).
- [x] **Paso 9:** `README.md` bilingüe, revisión de sanitización, inicialización de Git (`main`) y primer push a GitHub.
- [x] **Paso 10:** `rustlite-diag v0.1.1` (`widgetboard` en `Widgets` + tabla `WebView2 por App Padre`, binario `release-small` de 440.5 KB, commit `216ccc1`).
- [x] **Paso 11:** Flujo remoto seguro por OpenSSH en LAN (mDNS + Ed25519 + `administrators_authorized_keys`) y hallazgos sobre Widgets/UCPD en Windows 11.
- [x] **Paso 12:** Verificación real `baseline_ssh.json` vs `post_sin_widgets.json` por SSH (`Widgets 2→0`, `-68.8 MB` directos; RAM usada `2844.8 MB` / `5153.8 MB` disponibles).
- [x] **Paso 13:** `rustlite-diag v0.1.2` — tabla `WebView2 por App Padre` en `compare`, 5/5 tests en verde, binario `release-small` de 440 KB verificado en Target vía SSH.
- [x] **Paso 14:** `rustlite-diag v0.2.0` — subcomando `audit-startup` (Fase 3) con Win32 Registry + `StartupApproved` + sanitización automática (7/7 tests, 455.5 KB).
- [x] **Paso 15:** `crates/rustlite-tray` (Fase 2) — monitor nativo Win32 en bandeja del sistema con icono dinámico GDI y menú contextual (9/9 tests workspace, **129.5 KB** en `release-small`).
- [x] **Paso 16:** `crates/rustlite-pack` (Fase 4) — gestor de packs oficiales sobre `winget` con `list`, `status`, `install`, `uninstall` y `manage` interactivo (13/13 tests workspace, **424 KB** en `release-small`, verificado `--dry-run` en Target).
- [x] **Paso 17:** `rustlite-tray v0.3.0` — menú gráfico ampliado (Top 5 procesos por RAM bajo demanda, acceso a *Aplicaciones de inicio* y casilla *Iniciar con Windows*, 15/15 tests workspace, **145.5 KB**).
