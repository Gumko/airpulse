use crate::config::{AppConfig, Language, TaskbarWidgetMode, TrayIconStyle, is_autostart_enabled};
use crate::i18n::{grade_label, tr};
use crate::model::{HealthGrade, TelemetryState, format_bps};
use crate::ui::{
    IDM_ABOUT, IDM_AUTO_GAMING, IDM_AUTOSTART, IDM_EXIT, IDM_GAMING_MODE, IDM_LANG_EN,
    IDM_LANG_RU, IDM_LANG_ZH, IDM_OPEN, IDM_SHOW_TRAY_ICON, IDM_TASKBAR_WIDGET, IDM_TRAY_PING,
    IDM_TRAY_RSSI, IDM_TRAY_SIGNAL, IDM_WIDGET_COMPACT, IDM_WIDGET_MINIMAL, IDM_WIDGET_SPARKLINE,
    TRAY_ICON_ID, WM_TRAY_ICON, Win11Theme, window_dpi,
};
use std::ffi::c_void;
use std::mem::size_of;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    HICON, ICONINFO, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW,
    SM_CXSMICON, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    TrackPopupMenuEx, WM_NULL,
};
use windows::core::PCWSTR;

pub struct TrayController {
    hwnd: HWND,
    current_icon: Option<HICON>,
    added: bool,
    last_render_key: String,
}

impl TrayController {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            current_icon: None,
            added: false,
            last_render_key: String::new(),
        }
    }

    pub fn add_or_update(&mut self, state: &TelemetryState, cfg: &AppConfig, theme: &Win11Theme) {
        let dpi = window_dpi(self.hwnd);
        let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.clamp(16, 64) as usize;

        let icon_key = compute_icon_key(state, cfg.tray_style, theme.dark_taskbar, size);
        let need_new_icon = !self.added || icon_key != self.last_render_key;

        let mut new_icon = None;
        if need_new_icon {
            new_icon = render_tray_hicon(state, cfg.tray_style, theme.dark_taskbar, size);
            self.last_render_key = icon_key;
        }

        let tooltip = build_tooltip(state, cfg.language);

        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            ..Default::default()
        };

        if let Some(icon) = new_icon {
            nid.uFlags |= NIF_ICON;
            nid.hIcon = icon;
        } else if let Some(icon) = self.current_icon {
            nid.uFlags |= NIF_ICON;
            nid.hIcon = icon;
        }

        write_wide_fixed(&tooltip, &mut nid.szTip);

        let msg = if self.added { NIM_MODIFY } else { NIM_ADD };
        let ok = unsafe { Shell_NotifyIconW(msg, &nid).as_bool() };
        if ok {
            self.added = true;
            if let Some(icon) = new_icon {
                if let Some(old) = self.current_icon.replace(icon) {
                    unsafe {
                        let _ = DestroyIcon(old);
                    }
                }
            }
        } else if let Some(icon) = new_icon {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
    }

    /// Reset cached tray state after Explorer restarts (`TaskbarCreated`).
    pub fn reset_for_taskbar_recreate(&mut self) {
        self.added = false;
        self.last_render_key.clear();
    }

    pub fn icon_rect(&self) -> Option<RECT> {
        let ident = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        unsafe { Shell_NotifyIconGetRect(&ident).ok() }
    }

    pub fn show_context_menu(&self, state: &TelemetryState, cfg: &AppConfig) {
        let s = tr(cfg.language);
        let autostart = is_autostart_enabled();

        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let Ok(wmode_menu) = CreatePopupMenu() else {
                let _ = DestroyMenu(menu);
                return;
            };
            let Ok(style_menu) = CreatePopupMenu() else {
                let _ = DestroyMenu(wmode_menu);
                let _ = DestroyMenu(menu);
                return;
            };
            let Ok(lang_menu) = CreatePopupMenu() else {
                let _ = DestroyMenu(style_menu);
                let _ = DestroyMenu(wmode_menu);
                let _ = DestroyMenu(menu);
                return;
            };

            append_item(menu, IDM_OPEN, s.menu_open, false);
            append_item(menu, IDM_GAMING_MODE, s.menu_gaming, state.gaming_mode);
            append_item(menu, IDM_AUTO_GAMING, s.menu_auto_gaming, cfg.auto_gaming_mode);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_item(menu, IDM_TASKBAR_WIDGET, s.menu_taskbar_widget, cfg.taskbar_widget);

            // Widget mode submenu
            append_item(
                wmode_menu,
                IDM_WIDGET_SPARKLINE,
                s.widget_mode_sparkline,
                cfg.widget_mode == TaskbarWidgetMode::Sparkline,
            );
            append_item(
                wmode_menu,
                IDM_WIDGET_COMPACT,
                s.widget_mode_compact,
                cfg.widget_mode == TaskbarWidgetMode::Compact,
            );
            append_item(
                wmode_menu,
                IDM_WIDGET_MINIMAL,
                s.widget_mode_minimal,
                cfg.widget_mode == TaskbarWidgetMode::Minimal,
            );
            let wmode_label = to_wide_z(s.menu_widget_mode);
            let _ = AppendMenuW(menu, MF_POPUP, wmode_menu.0 as usize, PCWSTR(wmode_label.as_ptr()));

            append_item(menu, IDM_SHOW_TRAY_ICON, s.menu_show_tray_icon, cfg.show_tray_icon);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            // Tray icon style submenu
            append_item(
                style_menu,
                IDM_TRAY_SIGNAL,
                s.tray_style_signal,
                cfg.tray_style == TrayIconStyle::SignalDot,
            );
            append_item(
                style_menu,
                IDM_TRAY_PING,
                s.tray_style_ping,
                cfg.tray_style == TrayIconStyle::PingMs,
            );
            append_item(
                style_menu,
                IDM_TRAY_RSSI,
                s.tray_style_rssi,
                cfg.tray_style == TrayIconStyle::RssiDbm,
            );
            let style_label = to_wide_z(s.menu_tray_style);
            let _ = AppendMenuW(menu, MF_POPUP, style_menu.0 as usize, PCWSTR(style_label.as_ptr()));

            // Language submenu
            append_item(lang_menu, IDM_LANG_EN, "English", cfg.language == Language::En);
            append_item(lang_menu, IDM_LANG_RU, "Русский", cfg.language == Language::Ru);
            append_item(lang_menu, IDM_LANG_ZH, "简体中文", cfg.language == Language::Zh);
            let lang_label = to_wide_z(s.menu_language);
            let _ = AppendMenuW(menu, MF_POPUP, lang_menu.0 as usize, PCWSTR(lang_label.as_ptr()));

            append_item(menu, IDM_AUTOSTART, s.menu_autostart, autostart);
            append_item(menu, IDM_ABOUT, s.menu_about, false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_item(menu, IDM_EXIT, s.menu_exit, false);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = PostMessageW(self.hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            let nid = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }
        if let Some(old) = self.current_icon.take() {
            unsafe {
                let _ = DestroyIcon(old);
            }
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.remove();
    }
}

unsafe fn append_item(menu: windows::Win32::UI::WindowsAndMessaging::HMENU, id: u32, text: &str, checked: bool) {
    let wide = to_wide_z(text);
    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
    let _ = unsafe { AppendMenuW(menu, flags, id as usize, PCWSTR(wide.as_ptr())) };
}

fn to_wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn write_wide_fixed(src: &str, dst: &mut [u16]) {
    dst.fill(0);
    let max_chars = dst.len().saturating_sub(1);
    for (i, ch) in src.encode_utf16().take(max_chars).enumerate() {
        dst[i] = ch;
    }
}

fn build_tooltip(state: &TelemetryState, lang: Language) -> String {
    let s = tr(lang);
    if !state.wifi.connected {
        return format!("{} · {}", s.app_name, s.status_disconnected);
    }

    let name = if !state.wifi.ssid.is_empty() {
        state.wifi.ssid.as_str()
    } else {
        s.app_name
    };
    let band = state.wifi.band.short_label();
    let gw_str = state
        .ping
        .gateway
        .current_ms
        .map(|v| format!("{:.1}{}", v, s.ms_short))
        .unwrap_or_else(|| "-".to_string());
    let jit_str = format!("{:.1}{}", state.ping.gateway.jitter_ms, s.ms_short);
    let rx = format_bps(state.throughput.rx_bps, s.mbps_short, s.kbps_short);
    let tx = format_bps(state.throughput.tx_bps, s.mbps_short, s.kbps_short);
    let grade = grade_label(lang, state.health_grade);

    let line1 = if state.gaming_mode {
        format!("{} ({}) [GAME]", name, band)
    } else {
        format!("{} ({} · {})", name, band, grade)
    };
    let line2 = format!(
        "{}{} · {} {} (J:{})",
        state.wifi.rssi_dbm, s.dbm_short, s.router_label, gw_str, jit_str
    );
    let line3 = format!("↓{} ↑{}", rx, tx);

    format!("{}\n{}\n{}", line1, line2, line3)
}

fn compute_icon_key(
    state: &TelemetryState,
    style: TrayIconStyle,
    dark_taskbar: bool,
    size: usize,
) -> String {
    match style {
        TrayIconStyle::SignalDot => {
            let bars = signal_bars(&state.wifi);
            format!(
                "sig:{}:{}:{:?}:{}:{}",
                bars, state.wifi.connected, state.health_grade, state.gaming_mode, dark_taskbar
            ) + &format!(":{}", size)
        }
        TrayIconStyle::PingMs => {
            let ms = state
                .ping
                .gateway
                .current_ms
                .map(|v| v.round().clamp(0.0, 99.0) as i32)
                .unwrap_or(-1);
            format!("ping:{}:{}:{:?}:{}", ms, state.wifi.connected, state.health_grade, size)
        }
        TrayIconStyle::RssiDbm => {
            let rssi = if state.wifi.connected {
                state.wifi.rssi_dbm.abs().clamp(0, 99)
            } else {
                -1
            };
            format!("rssi:{}:{}:{}", rssi, state.wifi.connected, size)
        }
    }
}

fn signal_bars(wifi: &crate::model::WifiSnapshot) -> u8 {
    if !wifi.connected {
        return 0;
    }
    if wifi.rssi_dbm >= -55 || wifi.signal_pct >= 80 {
        3
    } else if wifi.rssi_dbm >= -68 || wifi.signal_pct >= 55 {
        2
    } else if wifi.rssi_dbm >= -80 || wifi.signal_pct >= 25 {
        1
    } else {
        0
    }
}

fn health_rgb(grade: HealthGrade, gaming: bool) -> (u8, u8, u8) {
    if gaming && matches!(grade, HealthGrade::Excellent | HealthGrade::Good) {
        return (56, 189, 248); // Crisp Sky/Cyan when Gaming Mode is active & healthy
    }
    match grade {
        HealthGrade::Excellent => (52, 211, 153), // Emerald
        HealthGrade::Good => (134, 239, 172),     // Soft green
        HealthGrade::Degraded => (251, 191, 36),  // Amber
        HealthGrade::Poor => (248, 113, 113),     // Coral red
        HealthGrade::Disconnected => (148, 163, 184),
    }
}

/// Renders a crisp 4x4 supersampled 32-bit ARGB HICON dynamically at the exact system tray DPI.
fn render_tray_hicon(
    state: &TelemetryState,
    style: TrayIconStyle,
    dark_taskbar: bool,
    size: usize,
) -> Option<HICON> {
    let mut bgra = vec![0u8; size * size * 4];

    match style {
        TrayIconStyle::SignalDot => render_signal_dot_icon(&mut bgra, size, state, dark_taskbar),
        TrayIconStyle::PingMs => {
            let label = if !state.wifi.connected {
                "--".to_string()
            } else if let Some(ms) = state.ping.gateway.current_ms {
                let v = ms.round() as i32;
                if v > 99 { "99".to_string() } else { format!("{}", v) }
            } else {
                "!!".to_string()
            };
            let bg = if !state.wifi.connected {
                (71, 85, 105)
            } else if let Some(ms) = state.ping.gateway.current_ms {
                if ms <= 5.5 {
                    (16, 155, 98)
                } else if ms <= 15.0 {
                    (202, 130, 12)
                } else {
                    (215, 58, 62)
                }
            } else {
                (215, 58, 62)
            };
            render_numeric_badge(&mut bgra, size, &label, bg);
        }
        TrayIconStyle::RssiDbm => {
            let label = if !state.wifi.connected {
                "--".to_string()
            } else {
                format!("{}", state.wifi.rssi_dbm.abs().clamp(0, 99))
            };
            let bg = if !state.wifi.connected {
                (71, 85, 105)
            } else if state.wifi.rssi_dbm >= -58 {
                (16, 155, 98)
            } else if state.wifi.rssi_dbm >= -72 {
                (202, 130, 12)
            } else {
                (215, 58, 62)
            };
            render_numeric_badge(&mut bgra, size, &label, bg);
        }
    }

    create_hicon_from_bgra(&bgra, size as i32)
}

fn render_signal_dot_icon(
    buf: &mut [u8],
    size: usize,
    state: &TelemetryState,
    dark_taskbar: bool,
) {
    let fg: (f32, f32, f32) = if dark_taskbar {
        (246.0, 248.0, 252.0)
    } else {
        (24.0, 26.0, 32.0)
    };
    let bars = signal_bars(&state.wifi);
    let (dr, dg, db) = health_rgb(state.health_grade, state.gaming_mode);

    let cx = 0.48_f32;
    let cy = 0.80_f32;
    let dot_cx = 0.80_f32;
    let dot_cy = 0.78_f32;
    let dot_r = 0.175_f32;
    let dot_cutout = 0.24_f32;

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;

            // 4x4 supersampling for silky anti-aliased Windows 11 arcs
            for sy in 0..4 {
                for sx in 0..4 {
                    let u = (x as f32 + (sx as f32 + 0.5) * 0.25) / size as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) * 0.25) / size as f32;

                    // Health indicator badge (bottom-right)
                    let ddx = u - dot_cx;
                    let ddy = v - dot_cy;
                    let d_dot = (ddx * ddx + ddy * ddy).sqrt();
                    if d_dot <= dot_r {
                        acc_r += dr as f32;
                        acc_g += dg as f32;
                        acc_b += db as f32;
                        acc_a += 1.0;
                        continue;
                    }
                    // Clean halo cutout around status dot
                    if d_dot <= dot_cutout {
                        continue;
                    }

                    // Wi-Fi arcs centered at (cx, cy)
                    let dx = u - cx;
                    let dy = cy - v; // upward is positive
                    let dist = (dx * dx + dy * dy).sqrt();
                    let angle = dx.atan2(dy).abs(); // 0 = straight up

                    let mut hit_alpha = 0.0_f32;

                    // Base dot
                    if dist <= 0.10 {
                        hit_alpha = if state.wifi.connected { 1.0 } else { 0.35 };
                    } else if angle <= 0.78 {
                        // 3 concentric arcs
                        let rings = [
                            (0.24_f32, 0.33_f32, 1u8),
                            (0.42_f32, 0.51_f32, 2u8),
                            (0.60_f32, 0.69_f32, 3u8),
                        ];
                        for (r0, r1, req_bar) in rings {
                            if dist >= r0 && dist <= r1 {
                                hit_alpha = if state.wifi.connected && bars >= req_bar {
                                    1.0
                                } else {
                                    0.26
                                };
                                break;
                            }
                        }
                    }

                    if hit_alpha > 0.0 {
                        acc_r += fg.0 * hit_alpha;
                        acc_g += fg.1 * hit_alpha;
                        acc_b += fg.2 * hit_alpha;
                        acc_a += hit_alpha;
                    }
                }
            }

            let inv = 1.0 / 16.0;
            let a = (acc_a * inv).clamp(0.0, 1.0);
            let idx = (y * size + x) * 4;
            if a > 0.001 {
                // Store premultiplied-safe BGRA for Windows tray icon alpha blending
                buf[idx] = (acc_b * inv / a).clamp(0.0, 255.0) as u8;
                buf[idx + 1] = (acc_g * inv / a).clamp(0.0, 255.0) as u8;
                buf[idx + 2] = (acc_r * inv / a).clamp(0.0, 255.0) as u8;
                buf[idx + 3] = (a * 255.0).round() as u8;
            }
        }
    }
}

fn render_numeric_badge(buf: &mut [u8], size: usize, text: &str, bg: (u8, u8, u8)) {
    let radius = 0.22_f32;
    for y in 0..size {
        for x in 0..size {
            let mut cov = 0.0_f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let u = (x as f32 + (sx as f32 + 0.5) * 0.25) / size as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) * 0.25) / size as f32;
                    if inside_rounded_box(u, v, 0.04, 0.08, 0.96, 0.92, radius) {
                        cov += 1.0 / 16.0;
                    }
                }
            }
            if cov > 0.0 {
                let idx = (y * size + x) * 4;
                buf[idx] = bg.2;
                buf[idx + 1] = bg.1;
                buf[idx + 2] = bg.0;
                buf[idx + 3] = (cov * 255.0).round() as u8;
            }
        }
    }

    // Crisp 4x6 pixel glyphs centered inside the badge (scaled cleanly to tray DPI)
    let chars: Vec<char> = text.chars().take(2).collect();
    let glyph_w = 4usize;
    let glyph_h = 6usize;
    let gap = 1usize;
    let scale = (size / 14).max(1);
    let total_w = (chars.len() * glyph_w + chars.len().saturating_sub(1) * gap) * scale;
    let total_h = glyph_h * scale;
    let ox = size.saturating_sub(total_w) / 2;
    let oy = size.saturating_sub(total_h) / 2;

    for (ci, &ch) in chars.iter().enumerate() {
        let bits = glyph_4x6(ch);
        let gx = ox + ci * (glyph_w + gap) * scale;
        for row in 0..glyph_h {
            let row_bits = bits[row];
            for col in 0..glyph_w {
                if (row_bits >> (3 - col)) & 1 == 1 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let px = gx + col * scale + dx;
                            let py = oy + row * scale + dy;
                            if px < size && py < size {
                                let idx = (py * size + px) * 4;
                                buf[idx] = 255;
                                buf[idx + 1] = 255;
                                buf[idx + 2] = 255;
                                buf[idx + 3] = 255;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn inside_rounded_box(u: f32, v: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if u < x0 || u > x1 || v < y0 || v > y1 {
        return false;
    }
    let qx = (x0 + r - u).max(0.0).max(u - (x1 - r));
    let qy = (y0 + r - v).max(0.0).max(v - (y1 - r));
    (qx * qx + qy * qy) <= r * r
}

fn glyph_4x6(ch: char) -> [u8; 6] {
    match ch {
        '0' => [0b0110, 0b1001, 0b1001, 0b1001, 0b1001, 0b0110],
        '1' => [0b0010, 0b0110, 0b0010, 0b0010, 0b0010, 0b0111],
        '2' => [0b0110, 0b1001, 0b0010, 0b0100, 0b1000, 0b1111],
        '3' => [0b1110, 0b0001, 0b0110, 0b0001, 0b0001, 0b1110],
        '4' => [0b1001, 0b1001, 0b1111, 0b0001, 0b0001, 0b0001],
        '5' => [0b1111, 0b1000, 0b1110, 0b0001, 0b0001, 0b1110],
        '6' => [0b0111, 0b1000, 0b1110, 0b1001, 0b1001, 0b0110],
        '7' => [0b1111, 0b0001, 0b0010, 0b0100, 0b0100, 0b0100],
        '8' => [0b0110, 0b1001, 0b0110, 0b1001, 0b1001, 0b0110],
        '9' => [0b0110, 0b1001, 0b0111, 0b0001, 0b0001, 0b1110],
        '-' => [0b0000, 0b0000, 0b1111, 0b0000, 0b0000, 0b0000],
        '!' => [0b0100, 0b0100, 0b0100, 0b0100, 0b0000, 0b0100],
        _ => [0; 6],
    }
}

fn create_hicon_from_bgra(bgra: &[u8], size: i32) -> Option<HICON> {
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let hdc = GetDC(None);
        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let color_bmp = CreateDIBSection(
            hdc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            None,
            0,
        )
        .ok()?;
        ReleaseDC(None, hdc);

        if bits_ptr.is_null() {
            let _ = DeleteObject(color_bmp);
            return None;
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits_ptr as *mut u8, bgra.len());

        let mask_bmp = CreateBitmap(size, size, 1, 1, None);
        let info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };

        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        icon
    }
}
