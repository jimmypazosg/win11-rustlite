#![cfg(windows)]

use crate::autorun::{is_autorun_enabled, toggle_autorun};
use crate::monitor::{read_memory, read_top_processes, MemoryReading, PressureLevel};
use std::cell::RefCell;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC, DeleteObject, Ellipse,
    FillRect, GetDC, ReleaseDC, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, KillTimer,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, TrackPopupMenu,
    TranslateMessage, HICON, ICONINFO, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, SW_SHOWNORMAL, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

const WM_TRAY_ICON: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;
const REFRESH_INTERVAL_MS: u32 = 5_000;
const TRAY_ICON_ID: u32 = 1;
const TOP_PROCESSES_COUNT: usize = 5;

const MENU_ID_STATUS: usize = 1001;
const MENU_ID_REFRESH: usize = 1002;
const MENU_ID_TASKMGR: usize = 1003;
const MENU_ID_STARTUP_SETTINGS: usize = 1004;
const MENU_ID_AUTORUN: usize = 1005;
const MENU_ID_EXIT: usize = 1006;
const MENU_ID_PROC_BASE: usize = 1100;

struct TrayState {
    hwnd: HWND,
    current_icon: Option<HICON>,
    last_level: Option<PressureLevel>,
    last_reading: Option<MemoryReading>,
    icon_added: bool,
}

impl TrayState {
    fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            current_icon: None,
            last_level: None,
            last_reading: None,
            icon_added: false,
        }
    }

    fn refresh(&mut self) {
        let Ok(reading) = read_memory() else {
            return;
        };
        let level = reading.pressure();

        if self.last_level != Some(level) || self.current_icon.is_none() {
            if let Ok(new_icon) = create_status_icon(level) {
                if let Some(old) = self.current_icon.replace(new_icon) {
                    // SAFETY: `old` fue creado por `CreateIconIndirect`.
                    let _ = unsafe { DestroyIcon(old) };
                }
                self.last_level = Some(level);
            }
        }

        let Some(hicon) = self.current_icon else {
            return;
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: hicon,
            ..Default::default()
        };

        let tip = reading.format_tooltip();
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = src;
        }

        let msg = if self.icon_added {
            NIM_MODIFY
        } else {
            NIM_ADD
        };
        // SAFETY: `nid` esta inicializado con `cbSize` y handle validos.
        if unsafe { Shell_NotifyIconW(msg, &nid) }.as_bool() {
            self.icon_added = true;
        }
        self.last_reading = Some(reading);
    }

    fn cleanup(&mut self) {
        if self.icon_added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            // SAFETY: retira el icono de la bandeja del sistema.
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
            self.icon_added = false;
        }
        if let Some(old) = self.current_icon.take() {
            // SAFETY: libera el HICON creado por GDI.
            let _ = unsafe { DestroyIcon(old) };
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Genera en memoria un icono circular 16x16 del color correspondiente al nivel de presion.
fn create_status_icon(level: PressureLevel) -> Result<HICON, String> {
    let (r, g, b) = level.rgb();
    let size = 16;

    // SAFETY: todos los recursos GDI creados se liberan antes de retornar.
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("GetDC fallo".to_string());
        }

        let color_dc = CreateCompatibleDC(Some(screen_dc));
        let mask_dc = CreateCompatibleDC(Some(screen_dc));
        let color_bmp = CreateCompatibleBitmap(screen_dc, size, size);
        let mask_bmp = CreateCompatibleBitmap(mask_dc, size, size);
        let _ = ReleaseDC(None, screen_dc);

        let old_color = SelectObject(color_dc, color_bmp.into());
        let old_mask = SelectObject(mask_dc, mask_bmp.into());

        let rect = windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };

        let black_brush = CreateSolidBrush(COLORREF(0x0000_0000));
        let white_brush = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        let fill_color = COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16));
        let status_brush = CreateSolidBrush(fill_color);

        FillRect(color_dc, &rect, black_brush);
        FillRect(mask_dc, &rect, white_brush);

        let prev_c_brush = SelectObject(color_dc, status_brush.into());
        let _ = Ellipse(color_dc, 1, 1, size - 1, size - 1);
        SelectObject(color_dc, prev_c_brush);

        let prev_m_brush = SelectObject(mask_dc, black_brush.into());
        let _ = Ellipse(mask_dc, 1, 1, size - 1, size - 1);
        SelectObject(mask_dc, prev_m_brush);

        SelectObject(color_dc, old_color);
        SelectObject(mask_dc, old_mask);

        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&info).map_err(|e| format!("CreateIconIndirect: {e}"));

        let _ = DeleteObject(black_brush.into());
        let _ = DeleteObject(white_brush.into());
        let _ = DeleteObject(status_brush.into());
        let _ = DeleteObject(color_bmp.into());
        let _ = DeleteObject(mask_bmp.into());
        let _ = DeleteDC(color_dc);
        let _ = DeleteDC(mask_dc);

        icon
    }
}

fn show_context_menu(hwnd: HWND) {
    let summary = STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.refresh();
            st.last_reading.map(|r| r.format_menu_summary())
        } else {
            None
        }
    })
    .unwrap_or_else(|| "Win11-RustLite".to_string());

    let top_procs = read_top_processes(TOP_PROCESSES_COUNT);
    let autorun_on = is_autorun_enabled();

    // SAFETY: creacion y destruccion balanceada del HMENU nativo.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };

        let status_w = to_wide(&summary);
        let _ = AppendMenuW(
            menu,
            MF_STRING | MF_GRAYED,
            MENU_ID_STATUS,
            PCWSTR(status_w.as_ptr()),
        );

        if !top_procs.is_empty() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let header_w = to_wide("Top 5 procesos (RAM):");
            let _ = AppendMenuW(
                menu,
                MF_STRING | MF_GRAYED,
                MENU_ID_PROC_BASE,
                PCWSTR(header_w.as_ptr()),
            );
            for (idx, p) in top_procs.iter().enumerate() {
                let line_w = to_wide(&p.format_menu_line());
                let _ = AppendMenuW(
                    menu,
                    MF_STRING | MF_GRAYED,
                    MENU_ID_PROC_BASE + 1 + idx,
                    PCWSTR(line_w.as_ptr()),
                );
            }
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        let refresh_w = to_wide("Actualizar ahora");
        let taskmgr_w = to_wide("Abrir Administrador de tareas");
        let startup_w = to_wide("Aplicaciones de inicio (Windows)");
        let autorun_w = to_wide("Iniciar con Windows");
        let exit_w = to_wide("Salir");

        let _ = AppendMenuW(menu, MF_STRING, MENU_ID_REFRESH, PCWSTR(refresh_w.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_ID_TASKMGR, PCWSTR(taskmgr_w.as_ptr()));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            MENU_ID_STARTUP_SETTINGS,
            PCWSTR(startup_w.as_ptr()),
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let check_flag = if autorun_on {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        let _ = AppendMenuW(
            menu,
            MF_STRING | check_flag,
            MENU_ID_AUTORUN,
            PCWSTR(autorun_w.as_ptr()),
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_ID_EXIT, PCWSTR(exit_w.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
    }
}

fn shell_open(target: &str) {
    let verb = to_wide("open");
    let file = to_wide(target);
    // SAFETY: punteros UTF-16 validos terminados en NUL.
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.refresh();
                }
            });
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let mouse_msg = (lparam.0 & 0xFFFF) as u32;
            if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_LBUTTONUP {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            match cmd {
                MENU_ID_REFRESH => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.refresh();
                        }
                    });
                }
                MENU_ID_TASKMGR => shell_open("taskmgr.exe"),
                MENU_ID_STARTUP_SETTINGS => shell_open("ms-settings:startupapps"),
                MENU_ID_AUTORUN => {
                    let _ = toggle_autorun();
                }
                MENU_ID_EXIT => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.cleanup();
                        }
                    });
                    let _ = KillTimer(Some(hwnd), TIMER_ID);
                    PostQuitMessage(0);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.cleanup();
                }
            });
            let _ = KillTimer(Some(hwnd), TIMER_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run_tray_loop() -> Result<(), String> {
    let class_name = to_wide("Win11RustLiteTrayClass");
    let window_title = to_wide("Win11-RustLite Tray");

    // SAFETY: registro de clase, ventana oculta y bucle de mensajes estandar Win32.
    unsafe {
        let hinstance = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("No se pudo registrar la clase de ventana Win32".to_string());
        }

        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            Default::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?;

        STATE.with(|s| {
            let mut state = TrayState::new(hwnd);
            state.refresh();
            *s.borrow_mut() = Some(state);
        });

        let _ = SetTimer(Some(hwnd), TIMER_ID, REFRESH_INTERVAL_MS, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        STATE.with(|s| {
            if let Some(mut st) = s.borrow_mut().take() {
                st.cleanup();
            }
        });
    }

    Ok(())
}
