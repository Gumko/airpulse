use crate::config::{AppConfig, TaskbarWidgetMode};
use crate::model::{HealthGrade, TelemetryState, WifiSnapshot};
use crate::ui::{
    WM_TELEMETRY_UPDATED, WM_WIDGET_CLICK, WM_WIDGET_RCLICK, Win11Theme, rgba, rgba_u8,
    window_dpi, with_alpha,
};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1PathGeometry, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW,
    FindWindowW, GW_HWNDPREV, GWLP_USERDATA, GetClassNameW, GetForegroundWindow, GetWindow,
    GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, IDC_HAND, IsWindowVisible, LoadCursorW,
    MA_NOACTIVATE, PostMessageW, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetCursor, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY,
    WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

pub const WIDGET_SPARKLINE_WIDTH_DIP: f32 = 146.0;
const WIDGET_GAP_DIP: f32 = 4.0;

struct WidgetProcState {
    host_hwnd: HWND,
    hovered: Arc<AtomicBool>,
    tracking: bool,
}

pub struct TaskbarWidget {
    hwnd: HWND,
    d2d_factory: ID2D1Factory,
    dc_rt: ID2D1DCRenderTarget,
    dwrite_factory: IDWriteFactory,
    fmt_top: IDWriteTextFormat,
    fmt_bottom: IDWriteTextFormat,
    round_stroke: Option<ID2D1StrokeStyle>,
    desired_width_dip: f32,
    last_rect: Option<RECT>,
    visible: bool,
    docked: bool,
    hovered: Arc<AtomicBool>,
}

impl TaskbarWidget {
    pub fn create(host_hwnd: HWND) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let class_name = w!("AirPulseTaskbarWidgetClass");

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(widget_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: unsafe { LoadCursorW(None, IDC_HAND)? },
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&wc);
        }

        let hovered = Arc::new(AtomicBool::new(false));
        let proc_state = Box::into_raw(Box::new(WidgetProcState {
            host_hwnd,
            hovered: Arc::clone(&hovered),
            tracking: false,
        }));

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                class_name,
                w!("AirPulseWidget"),
                WS_POPUP,
                0,
                0,
                128,
                40,
                None,
                None,
                hinstance,
                None,
            )?
        };

        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, proc_state as isize);
        }

        let d2d_factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };

        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let dc_rt = unsafe { d2d_factory.CreateDCRenderTarget(&rt_props)? };
        unsafe {
            dc_rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }

        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let font = w!("Segoe UI Variable");
        let locale = w!("");
        let fmt_top = unsafe {
            let f = dwrite_factory.CreateTextFormat(
                font,
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                locale,
            )?;
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        let fmt_bottom = unsafe {
            let f = dwrite_factory.CreateTextFormat(
                font,
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                10.0,
                locale,
            )?;
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };

        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            ..Default::default()
        };
        let round_stroke = unsafe { d2d_factory.CreateStrokeStyle(&stroke_props, None).ok() };

        Ok(Self {
            hwnd,
            d2d_factory,
            dc_rt,
            dwrite_factory,
            fmt_top,
            fmt_bottom,
            round_stroke,
            desired_width_dip: WIDGET_SPARKLINE_WIDTH_DIP,
            last_rect: None,
            visible: false,
            docked: false,
            hovered,
        })
    }

    pub fn is_docked(&self) -> bool {
        self.docked
    }

    pub fn rect(&self) -> Option<RECT> {
        if self.visible { self.last_rect } else { None }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
    }

    /// Recomputes placement immediately to the left of `TrayNotifyWnd` (`^`) and handles
    /// fullscreen/auto-hide suppression. Returns `(needs_render, fullscreen_active)`.
    pub fn sync_position(&mut self, enabled: bool, flyout_hwnd: HWND) -> (bool, bool) {
        let located = locate_taskbar();
        let fs_active = if let Some((.., mon_rc)) = located {
            is_fullscreen_active(self.hwnd, flyout_hwnd, mon_rc)
        } else {
            false
        };

        if !enabled {
            let was_vis = self.visible;
            self.docked = false;
            self.hide();
            return (was_vis, fs_active);
        }

        let Some((shell_tray, notify_rc, tb_rc, mon_rc)) = located else {
            let was_vis = self.visible;
            self.docked = false;
            self.hide();
            return (was_vis, fs_active);
        };

        self.docked = true;

        // Suppress if taskbar is auto-hidden off-screen or a fullscreen app/game is running
        let tb_hidden = !unsafe { IsWindowVisible(shell_tray).as_bool() }
            || tb_rc.top >= mon_rc.bottom - 4
            || tb_rc.bottom <= mon_rc.top + 4;
        if tb_hidden || fs_active {
            let was_vis = self.visible;
            self.hide();
            return (was_vis, fs_active);
        }

        let dpi = window_dpi(shell_tray);
        let scale = dpi as f32 / 96.0;
        let w_px = (self.desired_width_dip * scale).round() as i32;
        let tb_h = (tb_rc.bottom - tb_rc.top).max(24);
        let pad_v = (8.0 * scale).round() as i32;
        let h_px = (tb_h - pad_v).clamp(24, tb_h);
        let gap_px = (WIDGET_GAP_DIP * scale).round() as i32;

        // Place immediately to the left of the system tray chevron (`^` / TrayNotifyWnd)
        let mut x = notify_rc.left - w_px - gap_px;
        let min_x = tb_rc.left + (4.0 * scale).round() as i32;
        if x < min_x {
            x = min_x;
        }
        let y = tb_rc.top + (tb_h - h_px) / 2;
        let target_rc = RECT {
            left: x,
            top: y,
            right: x + w_px,
            bottom: y + h_px,
        };

        let rect_changed = self.last_rect != Some(target_rc);
        let was_hidden = !self.visible;

        if rect_changed {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    w_px,
                    h_px,
                    SWP_NOACTIVATE,
                );
            }
            self.last_rect = Some(target_rc);
        } else if !is_above_window(self.hwnd, shell_tray) {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        if was_hidden {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }

        (was_hidden || rect_changed, fs_active)
    }

    pub fn update_target_width(&mut self, state: &TelemetryState, cfg: &AppConfig) -> bool {
        let new_w = match cfg.widget_mode {
            TaskbarWidgetMode::Sparkline => WIDGET_SPARKLINE_WIDTH_DIP,
            TaskbarWidgetMode::Compact => {
                let (l1, l2) = format_widget_lines(state, cfg);
                let w1 = self.measure_text_width(&l1, &self.fmt_top);
                let w2 = self.measure_text_width(&l2, &self.fmt_bottom);
                (30.0 + w1.max(w2).ceil() + 8.0).clamp(84.0, 134.0)
            }
            TaskbarWidgetMode::Minimal => {
                let (l1, _) = format_widget_lines(state, cfg);
                let w1 = self.measure_text_width(&l1, &self.fmt_top);
                (30.0 + w1.ceil() + 8.0).clamp(78.0, 120.0)
            }
        };
        if (new_w - self.desired_width_dip).abs() >= 3.0 {
            self.desired_width_dip = new_w;
            true
        } else {
            false
        }
    }

    fn measure_text_width(&self, text: &str, fmt: &IDWriteTextFormat) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite_factory.CreateTextLayout(&wide, fmt, 400.0, 32.0) else {
                return 64.0;
            };
            let mut metrics = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.widthIncludingTrailingWhitespace
            } else {
                64.0
            }
        }
    }

    pub fn render(
        &mut self,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        flyout_open: bool,
    ) {
        if !self.visible {
            return;
        }
        let Some(rc) = self.last_rect else {
            return;
        };

        let width_px = (rc.right - rc.left).max(1);
        let height_px = (rc.bottom - rc.top).max(1);
        let dpi = window_dpi(self.hwnd);
        let scale = dpi as f32 / 96.0;
        let w_dip = width_px as f32 / scale;
        let h_dip = height_px as f32 / scale;

        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_invalid() {
                ReleaseDC(None, screen_dc);
                return;
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width_px,
                    biHeight: -height_px, // top-down 32-bit DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                ReleaseDC(None, screen_dc);
                return;
            };
            let old_bmp = SelectObject(mem_dc, dib);

            let bind_rc = RECT {
                left: 0,
                top: 0,
                right: width_px,
                bottom: height_px,
            };
            if self.dc_rt.BindDC(mem_dc, &bind_rc).is_ok() {
                self.dc_rt.SetDpi(dpi as f32, dpi as f32);
                self.dc_rt.BeginDraw();
                let clear = rgba(0.0, 0.0, 0.0, 0.0);
                self.dc_rt.Clear(Some(&clear));

                self.draw_contents(w_dip, h_dip, state, cfg, theme, flyout_open);

                let _ = self.dc_rt.EndDraw(None, None);

                let dst_pt = POINT {
                    x: rc.left,
                    y: rc.top,
                };
                let sz = SIZE {
                    cx: width_px,
                    cy: height_px,
                };
                let src_pt = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    screen_dc,
                    Some(&dst_pt),
                    Some(&sz),
                    mem_dc,
                    Some(&src_pt),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
            }

            let _ = SelectObject(mem_dc, old_bmp);
            let _ = DeleteObject(dib);
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
        }
    }

    fn draw_contents(
        &self,
        w: f32,
        h: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        flyout_open: bool,
    ) {
        let hovered = self.hovered.load(Ordering::Relaxed);
        let pill_rect = D2D_RECT_F {
            left: 0.5,
            top: 0.5,
            right: w - 0.5,
            bottom: h - 0.5,
        };

        // Windows 11 taskbar pill: transparent at rest (1/255 alpha for solid hit-testing),
        // subtle Fluent glass highlight on hover or while flyout is open.
        if hovered || flyout_open {
            let (bg, border) = if theme.dark_taskbar {
                (rgba_u8(255, 255, 255, 0.09), rgba_u8(255, 255, 255, 0.08))
            } else {
                (rgba_u8(0, 0, 0, 0.065), rgba_u8(0, 0, 0, 0.08))
            };
            self.fill_rounded(pill_rect, 4.5, bg);
            self.stroke_rounded(pill_rect, 4.5, border, 1.0);
        } else {
            self.fill_rounded(pill_rect, 4.5, rgba(0.0, 0.0, 0.0, 0.004));
        }

        // Left mini Wi-Fi signal arcs + health indicator dot
        self.draw_mini_wifi_icon(7.0, h * 0.5, state, theme);

        // Text colors matching Windows 11 Taskbar clock
        let (fg_primary, fg_secondary) = if theme.dark_taskbar {
            (rgba_u8(246, 248, 252, 1.0), rgba_u8(192, 198, 210, 0.92))
        } else {
            (rgba_u8(24, 26, 32, 1.0), rgba_u8(78, 84, 96, 0.92))
        };

        let (line1, line2) = format_widget_lines(state, cfg);
        let text_left = 29.0;
        let mid_y = h * 0.5;
        let line1_col = if state.wifi.connected && state.health_grade == HealthGrade::Poor {
            theme.red
        } else {
            fg_primary
        };

        match cfg.widget_mode {
            TaskbarWidgetMode::Sparkline => {
                let spark_left = (w - 44.0).max(text_left + 44.0);
                let text_right = spark_left - 4.0;
                self.draw_text(
                    &line1,
                    &self.fmt_top,
                    D2D_RECT_F {
                        left: text_left,
                        top: (mid_y - 16.0).max(1.0),
                        right: text_right,
                        bottom: mid_y + 1.0,
                    },
                    line1_col,
                );
                self.draw_text(
                    &line2,
                    &self.fmt_bottom,
                    D2D_RECT_F {
                        left: text_left,
                        top: mid_y - 1.0,
                        right: text_right,
                        bottom: (mid_y + 15.0).min(h - 1.0),
                    },
                    fg_secondary,
                );

                let spark_rect = D2D_RECT_F {
                    left: spark_left,
                    top: 6.0,
                    right: w - 6.0,
                    bottom: h - 6.0,
                };
                self.draw_mini_sparkline(spark_rect, state, theme);
            }
            TaskbarWidgetMode::Compact => {
                let text_right = w - 6.0;
                self.draw_text(
                    &line1,
                    &self.fmt_top,
                    D2D_RECT_F {
                        left: text_left,
                        top: (mid_y - 16.0).max(1.0),
                        right: text_right,
                        bottom: mid_y + 1.0,
                    },
                    line1_col,
                );
                self.draw_text(
                    &line2,
                    &self.fmt_bottom,
                    D2D_RECT_F {
                        left: text_left,
                        top: mid_y - 1.0,
                        right: text_right,
                        bottom: (mid_y + 15.0).min(h - 1.0),
                    },
                    fg_secondary,
                );
            }
            TaskbarWidgetMode::Minimal => {
                let text_right = w - 6.0;
                self.draw_text(
                    &line1,
                    &self.fmt_top,
                    D2D_RECT_F {
                        left: text_left,
                        top: 2.0,
                        right: text_right,
                        bottom: h - 2.0,
                    },
                    line1_col,
                );
            }
        }
    }

    fn draw_mini_sparkline(&self, plot: D2D_RECT_F, state: &TelemetryState, theme: &Win11Theme) {
        let pw = (plot.right - plot.left).max(4.0);
        let ph = (plot.bottom - plot.top).max(4.0);
        let track_bg = if theme.dark_taskbar {
            rgba_u8(255, 255, 255, 0.045)
        } else {
            rgba_u8(0, 0, 0, 0.04)
        };
        self.fill_rounded(plot, 3.0, track_bg);

        let n_take = state.ping.history.len().min(20);
        if n_take < 2 {
            return;
        }
        let samples: Vec<_> = state
            .ping
            .history
            .iter()
            .rev()
            .take(n_take)
            .copied()
            .collect();
        // Reverse back into chronological order
        let samples: Vec<_> = samples.into_iter().rev().collect();

        let max_ms = samples
            .iter()
            .filter_map(|s| s.gateway_ms)
            .fold(15.0_f32, f32::max);
        let y_ceil = (max_ms * 1.15).max(15.0);

        let mut prev: Option<(f32, f32)> = None;
        let denom = (n_take - 1).max(1) as f32;
        for (i, s) in samples.iter().enumerate() {
            let x = plot.left + 2.0 + (i as f32 / denom) * (pw - 4.0);
            if let Some(ms) = s.gateway_ms {
                let ratio = (ms / y_ceil).clamp(0.0, 1.0);
                let y = plot.bottom - 2.5 - ratio * (ph - 5.0);
                if let Some((px, py)) = prev {
                    self.draw_line(px, py, x, y, theme.cyan, 1.25);
                }
                if s.gw_spike {
                    self.fill_circle(x, y, 2.0, theme.red);
                }
                prev = Some((x, y));
            } else {
                self.fill_circle(x, plot.bottom - 3.0, 1.8, theme.red);
                prev = None;
            }
        }
    }

    fn draw_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: D2D1_COLOR_F, width: f32) {
        if let Some(b) = self.brush(color) {
            unsafe {
                self.dc_rt.DrawLine(
                    D2D_POINT_2F { x: x0, y: y0 },
                    D2D_POINT_2F { x: x1, y: y1 },
                    &b,
                    width,
                    self.round_stroke.as_ref(),
                );
            }
        }
    }

    fn draw_mini_wifi_icon(
        &self,
        left_x: f32,
        center_y: f32,
        state: &TelemetryState,
        theme: &Win11Theme,
    ) {
        let fg = if theme.dark_taskbar {
            rgba_u8(245, 247, 252, 1.0)
        } else {
            rgba_u8(24, 26, 32, 1.0)
        };
        let bars = signal_bars(&state.wifi);

        let origin_x = left_x + 8.5;
        let origin_y = center_y + 5.5;

        // Base dot
        let dot_col = if state.wifi.connected {
            fg
        } else {
            with_alpha(fg, 0.35)
        };
        self.fill_circle(origin_x, origin_y - 1.0, 1.4, dot_col);

        // 3 concentric Wi-Fi arcs
        let arcs = [(4.2_f32, 1u8), (7.2, 2u8), (10.2, 3u8)];
        for (radius, req_bar) in arcs {
            let active = state.wifi.connected && bars >= req_bar;
            let col = if active { fg } else { with_alpha(fg, 0.25) };
            self.draw_wifi_arc(origin_x, origin_y - 1.0, radius, col, 1.45);
        }

        // Bottom-right health status dot (green / amber / red / cyan in Gaming Mode)
        let status_col = if !state.wifi.connected {
            theme.text_muted
        } else if state.gaming_mode
            && matches!(state.health_grade, HealthGrade::Excellent | HealthGrade::Good)
        {
            theme.cyan
        } else {
            match state.health_grade {
                HealthGrade::Excellent => theme.green,
                HealthGrade::Good => rgba_u8(134, 239, 172, 1.0),
                HealthGrade::Degraded => theme.amber,
                HealthGrade::Poor => theme.red,
                HealthGrade::Disconnected => theme.text_muted,
            }
        };

        let badge_cx = left_x + 14.5;
        let badge_cy = center_y + 4.8;
        let halo = if theme.dark_taskbar {
            rgba_u8(24, 24, 28, 0.95)
        } else {
            rgba_u8(235, 238, 244, 0.95)
        };
        self.fill_circle(badge_cx, badge_cy, 3.6, halo);
        self.fill_circle(badge_cx, badge_cy, 2.6, status_col);
    }

    fn draw_wifi_arc(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F, stroke_w: f32) {
        let Ok(geo): windows::core::Result<ID2D1PathGeometry> =
            (unsafe { self.d2d_factory.CreatePathGeometry() })
        else {
            return;
        };
        let Ok(sink) = (unsafe { geo.Open() }) else {
            return;
        };

        let cos45 = std::f32::consts::FRAC_1_SQRT_2;
        let start = D2D_POINT_2F {
            x: cx - r * cos45,
            y: cy - r * cos45,
        };
        let end = D2D_POINT_2F {
            x: cx + r * cos45,
            y: cy - r * cos45,
        };
        let seg = D2D1_ARC_SEGMENT {
            point: end,
            size: D2D_SIZE_F {
                width: r,
                height: r,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };

        unsafe {
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&seg);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
        }

        if let Some(b) = self.brush(color) {
            unsafe {
                self.dc_rt
                    .DrawGeometry(&geo, &b, stroke_w, self.round_stroke.as_ref());
            }
        }
    }

    fn brush(&self, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
        unsafe { self.dc_rt.CreateSolidColorBrush(&color, None).ok() }
    }

    fn fill_rounded(&self, r: D2D_RECT_F, rad: f32, color: D2D1_COLOR_F) {
        if let Some(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: rad,
                radiusY: rad,
            };
            unsafe { self.dc_rt.FillRoundedRectangle(&rr, &b) };
        }
    }

    fn stroke_rounded(&self, r: D2D_RECT_F, rad: f32, color: D2D1_COLOR_F, width: f32) {
        if let Some(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: rad,
                radiusY: rad,
            };
            unsafe { self.dc_rt.DrawRoundedRectangle(&rr, &b, width, None) };
        }
    }

    fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: D2D1_COLOR_F) {
        if let Some(b) = self.brush(color) {
            let e = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: radius,
                radiusY: radius,
            };
            unsafe { self.dc_rt.FillEllipse(&e, &b) };
        }
    }

    fn draw_text(&self, text: &str, fmt: &IDWriteTextFormat, r: D2D_RECT_F, color: D2D1_COLOR_F) {
        if text.is_empty() {
            return;
        }
        if let Some(b) = self.brush(color) {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                self.dc_rt.DrawText(
                    &wide,
                    fmt,
                    &r,
                    &b,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }
}

impl Drop for TaskbarWidget {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn widget_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WidgetProcState };

    if !ptr.is_null() {
        let st = unsafe { &mut *ptr };
        match msg {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                if let Ok(cur) = unsafe { LoadCursorW(None, IDC_HAND) } {
                    unsafe { SetCursor(cur) };
                    return LRESULT(1);
                }
            }
            WM_MOUSEMOVE => {
                if !st.tracking {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    st.tracking = true;
                }
                if !st.hovered.swap(true, Ordering::Relaxed) {
                    unsafe {
                        let _ = PostMessageW(st.host_hwnd, WM_TELEMETRY_UPDATED, WPARAM(0), LPARAM(0));
                    }
                }
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                st.tracking = false;
                if st.hovered.swap(false, Ordering::Relaxed) {
                    unsafe {
                        let _ = PostMessageW(st.host_hwnd, WM_TELEMETRY_UPDATED, WPARAM(0), LPARAM(0));
                    }
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                unsafe {
                    let _ = PostMessageW(st.host_hwnd, WM_WIDGET_CLICK, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_RBUTTONUP => {
                unsafe {
                    let _ = PostMessageW(st.host_hwnd, WM_WIDGET_RCLICK, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn locate_taskbar() -> Option<(HWND, RECT, RECT, RECT)> {
    unsafe {
        let shell_tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok()?;
        let notify = FindWindowExW(shell_tray, None, w!("TrayNotifyWnd"), PCWSTR::null()).ok()?;

        let mut tb_rc = RECT::default();
        let mut notify_rc = RECT::default();
        GetWindowRect(shell_tray, &mut tb_rc).ok()?;
        GetWindowRect(notify, &mut notify_rc).ok()?;

        let mon = MonitorFromWindow(shell_tray, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return None;
        }

        Some((shell_tray, notify_rc, tb_rc, mi.rcMonitor))
    }
}

fn is_above_window(target: HWND, below: HWND) -> bool {
    unsafe {
        let mut cur = below;
        for _ in 0..64 {
            let Ok(prev) = GetWindow(cur, GW_HWNDPREV) else {
                break;
            };
            if prev == target {
                return true;
            }
            cur = prev;
        }
    }
    false
}

fn is_fullscreen_active(widget_hwnd: HWND, flyout_hwnd: HWND, tb_mon: RECT) -> bool {
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                return true;
            }
        }

        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == widget_hwnd || fg == flyout_hwnd {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() {
            return false;
        }

        let mut cls = [0u16; 64];
        let len = GetClassNameW(fg, &mut cls);
        if len > 0 {
            let name = String::from_utf16_lossy(&cls[..len as usize]);
            if matches!(
                name.as_str(),
                "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
            ) {
                return false;
            }
        }

        let mut fg_rc = RECT::default();
        if GetWindowRect(fg, &mut fg_rc).is_err() {
            return false;
        }
        fg_rc.left <= tb_mon.left
            && fg_rc.top <= tb_mon.top
            && fg_rc.right >= tb_mon.right
            && fg_rc.bottom >= tb_mon.bottom
    }
}

fn format_widget_lines(state: &TelemetryState, cfg: &AppConfig) -> (String, String) {
    let unit_ms = match cfg.language {
        crate::config::Language::Ru => "мс",
        _ => "ms",
    };
    let unit_dbm = match cfg.language {
        crate::config::Language::Ru => "дБм",
        _ => "dBm",
    };

    if !state.wifi.connected {
        let off = match cfg.language {
            crate::config::Language::Ru => "Откл.",
            crate::config::Language::Zh => "未连接",
            crate::config::Language::En => "Off",
        };
        (format!("Wi-Fi · {}", off), "--".to_string())
    } else {
        let ping_txt = state
            .ping
            .gateway
            .current_ms
            .map(|v| format!("{:.0}{}", v.round(), unit_ms))
            .unwrap_or_else(|| "--".to_string());
        let top = format!("{} · {}{}", ping_txt, state.wifi.rssi_dbm, unit_dbm);
        let bot = format!(
            "↓{} ↑{}",
            format_compact_bps(state.throughput.rx_bps),
            format_compact_bps(state.throughput.tx_bps)
        );
        (top, bot)
    }
}

fn signal_bars(wifi: &WifiSnapshot) -> u8 {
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

pub fn format_compact_bps(bps: f64) -> String {
    let mbps = bps / 1_000_000.0;
    if mbps >= 1000.0 {
        format!("{:.1}G", mbps / 1000.0)
    } else if mbps >= 100.0 {
        format!("{:.0}M", mbps)
    } else if mbps >= 1.0 {
        format!("{:.1}M", mbps)
    } else {
        let kbps = (bps / 1_000.0).max(0.0);
        format!("{:.0}K", kbps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_compact_bps() {
        assert_eq!(format_compact_bps(0.0), "0K");
        assert_eq!(format_compact_bps(420_000.0), "420K");
        assert_eq!(format_compact_bps(12_400_000.0), "12.4M");
        assert_eq!(format_compact_bps(350_000_000.0), "350M");
        assert_eq!(format_compact_bps(1_500_000_000.0), "1.5G");
    }
}
