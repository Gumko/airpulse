#![windows_subsystem = "windows"]

mod config;
mod i18n;
mod model;
mod telemetry;
mod ui;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, PostMessageW, SetForegroundWindow, WM_COMMAND,
};
use windows::core::w;

const IDM_OPEN: usize = 2001;

fn main() {
    // Enable crisp Per-Monitor V2 DPI scaling on Windows 10/11 without needing an external manifest tool
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Enforce single running instance
    let mutex = unsafe { CreateMutexW(None, false, w!("Local\\AirPulse_SingleInstance_Mutex")) };
    if let Ok(h) = mutex {
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                if let Ok(hwnd) = FindWindowW(w!("AirPulseWin11FlyoutClass"), None) {
                    let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(IDM_OPEN), LPARAM(0));
                    let _ = SetForegroundWindow(hwnd);
                }
                let _ = CloseHandle(h);
            }
            return;
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }

        let _ = ui::flyout::run_app();

        unsafe {
            CoUninitialize();
            let _ = CloseHandle(h);
        }
    }
}
