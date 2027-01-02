#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    use axi::{panel::Panel, settings};
    use windows::{
        Win32::{
            Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
            System::Threading::CreateMutexW,
            UI::WindowsAndMessaging::*,
        },
        core::w,
    };

    let has = |name: &str| std::env::args().any(|a| a == name);
    if has("--register-startup") || has("--unregister-startup") {
        return match settings::set_starts_with_windows(has("--register-startup")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    if has(axi::lights::aura::ARGUMENT) {
        return match axi::lights::aura::keep() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    let in_tray = has("--tray");
    let alert = |text, icon| unsafe { MessageBoxW(None, text, w!("AXI"), MB_OK | icon) };
    unsafe {
        // Released when the process ends. Version 0.2 uses the same name.
        let only = CreateMutexW(None, true, w!(r"Local\AxiLiveWallpaper.Singleton"));
        if only.is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
            if !in_tray {
                alert(
                    w!("AXI Live Wallpaper ya está abierto (bandeja del sistema)."),
                    MB_ICONINFORMATION,
                );
            }
            return ExitCode::SUCCESS;
        }
        let panel = match Panel::open(in_tray) {
            Ok(panel) => panel,
            Err(reason) => {
                axi::with_wide(&reason, |text| alert(text, MB_ICONERROR));
                return ExitCode::FAILURE;
            }
        };
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(panel.window(), &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    ExitCode::SUCCESS
}

#[cfg(not(windows))]
fn main() {
    eprintln!("AXI Live Wallpaper only runs on Windows.");
}
