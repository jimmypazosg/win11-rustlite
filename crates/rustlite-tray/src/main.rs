#![cfg_attr(not(test), windows_subsystem = "windows")]

mod autorun;
mod monitor;
#[cfg(windows)]
mod tray;

fn main() {
    #[cfg(windows)]
    {
        let _ = tray::run_tray_loop();
    }
}
