pub mod flyout;
pub mod renderer;
pub mod taskbar_widget;
pub mod tray;

use windows::Win32::Foundation::{GlobalFree, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNORMAL, WM_APP};
use windows::core::{PCWSTR, w};

pub const WM_TRAY_ICON: u32 = WM_APP + 1;
pub const WM_TELEMETRY_UPDATED: u32 = WM_APP + 2;
pub const WM_WIDGET_CLICK: u32 = WM_APP + 3;
pub const WM_WIDGET_RCLICK: u32 = WM_APP + 4;

pub const TRAY_ICON_ID: u32 = 1001;

// Context menu command IDs
pub const IDM_OPEN: u32 = 2001;
pub const IDM_GAMING_MODE: u32 = 2002;
pub const IDM_AUTO_GAMING: u32 = 2008;
pub const IDM_TASKBAR_WIDGET: u32 = 2003;
pub const IDM_SHOW_TRAY_ICON: u32 = 2004;
pub const IDM_WIDGET_SPARKLINE: u32 = 2005;
pub const IDM_WIDGET_COMPACT: u32 = 2006;
pub const IDM_WIDGET_MINIMAL: u32 = 2007;
pub const IDM_TRAY_SIGNAL: u32 = 2010;
pub const IDM_TRAY_PING: u32 = 2011;
pub const IDM_TRAY_RSSI: u32 = 2012;
pub const IDM_LANG_EN: u32 = 2020;
pub const IDM_LANG_RU: u32 = 2021;
pub const IDM_LANG_ZH: u32 = 2022;
pub const IDM_AUTOSTART: u32 = 2030;
pub const IDM_ABOUT: u32 = 2031;
pub const IDM_EXIT: u32 = 2099;

#[derive(Debug, Clone, Copy)]
pub struct Win11Theme {
    pub dark_apps: bool,
    pub dark_taskbar: bool,
    pub accent: D2D1_COLOR_F,
    pub accent_light: D2D1_COLOR_F,
    pub text_primary: D2D1_COLOR_F,
    pub text_secondary: D2D1_COLOR_F,
    pub text_muted: D2D1_COLOR_F,
    pub surface_backdrop_tint: D2D1_COLOR_F,
    pub card_bg: D2D1_COLOR_F,
    pub card_bg_hover: D2D1_COLOR_F,
    pub card_border: D2D1_COLOR_F,
    pub pill_bg: D2D1_COLOR_F,
    pub divider: D2D1_COLOR_F,
    pub green: D2D1_COLOR_F,
    pub amber: D2D1_COLOR_F,
    pub red: D2D1_COLOR_F,
    pub cyan: D2D1_COLOR_F,
}

impl Win11Theme {
    pub fn detect() -> Self {
        let dark_apps = read_hkcu_dword(
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
        )
        .map(|v| v == 0)
        .unwrap_or(true);

        let dark_taskbar = read_hkcu_dword(
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
        )
        .map(|v| v == 0)
        .unwrap_or(true);

        // DWM AccentColor is stored as ABGR (0xAABBGGRR)
        let accent = read_hkcu_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"))
            .map(|abgr| {
                let r = (abgr & 0xFF) as f32 / 255.0;
                let g = ((abgr >> 8) & 0xFF) as f32 / 255.0;
                let b = ((abgr >> 16) & 0xFF) as f32 / 255.0;
                rgba(r, g, b, 1.0)
            })
            .unwrap_or_else(|| rgba_u8(96, 205, 255, 1.0));

        let accent_light = rgba(
            (accent.r + 0.16).min(1.0),
            (accent.g + 0.16).min(1.0),
            (accent.b + 0.16).min(1.0),
            1.0,
        );

        if dark_apps {
            Self {
                dark_apps,
                dark_taskbar,
                accent,
                accent_light,
                text_primary: rgba_u8(245, 245, 247, 1.0),
                text_secondary: rgba_u8(190, 193, 200, 1.0),
                text_muted: rgba_u8(138, 142, 152, 1.0),
                // Semi-transparent Win11 dark smoke tint letting Acrylic shine through cleanly
                surface_backdrop_tint: rgba_u8(28, 28, 30, 0.72),
                card_bg: rgba_u8(255, 255, 255, 0.055),
                card_bg_hover: rgba_u8(255, 255, 255, 0.095),
                card_border: rgba_u8(255, 255, 255, 0.085),
                pill_bg: rgba_u8(255, 255, 255, 0.08),
                divider: rgba_u8(255, 255, 255, 0.08),
                green: rgba_u8(74, 222, 128, 1.0),
                amber: rgba_u8(251, 191, 36, 1.0),
                red: rgba_u8(248, 113, 113, 1.0),
                cyan: rgba_u8(56, 189, 248, 1.0),
            }
        } else {
            Self {
                dark_apps,
                dark_taskbar,
                accent,
                accent_light: accent,
                text_primary: rgba_u8(24, 24, 27, 1.0),
                text_secondary: rgba_u8(82, 86, 96, 1.0),
                text_muted: rgba_u8(120, 124, 134, 1.0),
                surface_backdrop_tint: rgba_u8(243, 244, 248, 0.78),
                card_bg: rgba_u8(255, 255, 255, 0.65),
                card_bg_hover: rgba_u8(255, 255, 255, 0.85),
                card_border: rgba_u8(0, 0, 0, 0.08),
                pill_bg: rgba_u8(0, 0, 0, 0.055),
                divider: rgba_u8(0, 0, 0, 0.08),
                green: rgba_u8(22, 163, 74, 1.0),
                amber: rgba_u8(217, 119, 6, 1.0),
                red: rgba_u8(220, 38, 38, 1.0),
                cyan: rgba_u8(2, 132, 199, 1.0),
            }
        }
    }
}

pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

pub fn rgba_u8(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn with_alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a, ..c }
}

fn read_hkcu_dword(subkey: PCWSTR, value_name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut ty = REG_VALUE_TYPE::default();
        let mut val = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            value_name,
            None,
            Some(&mut ty),
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok && ty == REG_DWORD {
            Some(val)
        } else {
            None
        }
    }
}

pub fn window_dpi(hwnd: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 96 } else { dpi }
}

/// Hidden windows can keep a stale `GetDpiForWindow` value after a live scale
/// change. The destination monitor DPI is the source of truth for flyout size.
pub fn monitor_dpi_for_anchor(anchor: Option<RECT>, hwnd: HWND) -> u32 {
    let monitor = unsafe {
        if let Some(tr) = anchor {
            let pt = POINT {
                x: (tr.left + tr.right) / 2,
                y: (tr.top + tr.bottom) / 2,
            };
            MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
        }
    };
    let mut dpi_x = 0u32;
    let mut dpi_y = 0u32;
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
        && dpi_x != 0
    {
        dpi_x
    } else {
        window_dpi(hwnd)
    }
}

/// Compute Windows 11 native flyout position anchored right above the tray icon / bottom-right work area.
pub fn compute_flyout_rect(
    tray_rect: Option<RECT>,
    hwnd: HWND,
    width_px: i32,
    height_px: i32,
    margin_px: i32,
) -> (i32, i32) {
    let monitor = unsafe {
        if let Some(tr) = tray_rect {
            let pt = windows::Win32::Foundation::POINT {
                x: (tr.left + tr.right) / 2,
                y: (tr.top + tr.bottom) / 2,
            };
            MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
        }
    };

    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if unsafe { GetMonitorInfoW(monitor, &mut mi).as_bool() } {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    };

    // Match Windows 11 Quick Settings & Calendar flyout alignment:
    // cleanly flush-right inside the work area with a 12 DIP gap above the taskbar & right edge!
    let mut x = work.right - width_px - margin_px;
    let mut y = work.bottom - height_px - margin_px;

    if let Some(tr) = tray_rect {
        // If tray icon is on top/left/right taskbar edge, adapt cleanly
        if tr.top < work.top + 80 {
            y = work.top + margin_px;
        }
        // Center horizontally above tray icon only if it isn't in the hidden overflow flyout and stays near bottom-right
        let icon_center_x = (tr.left + tr.right) / 2;
        if icon_center_x > work.left && icon_center_x < work.right - width_px / 2 {
            // Keep right-aligned like native Win11 notifications/quick-settings when near right side
            if work.right - icon_center_x > width_px + margin_px * 2 {
                x = icon_center_x - width_px / 2;
            }
        }
    }

    x = x.clamp(work.left + margin_px, (work.right - width_px - margin_px).max(work.left));
    y = y.clamp(work.top + margin_px, (work.bottom - height_px - margin_px).max(work.top));
    (x, y)
}

pub fn open_uri(uri: &str) {
    let wide: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr as *mut u8, byte_len);
        let _ = GlobalUnlock(hmem);
        let stored = SetClipboardData(13, windows::Win32::Foundation::HANDLE(hmem.0)).is_ok(); // CF_UNICODETEXT = 13
        if !stored {
            let _ = GlobalFree(hmem);
        }
        let _ = CloseClipboard();
        stored
    }
}
