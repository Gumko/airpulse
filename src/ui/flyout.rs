use crate::config::{
    AppConfig, Language, TaskbarWidgetMode, TrayIconStyle, is_autostart_enabled,
    set_autostart_enabled,
};
use crate::i18n::{advice_profile_label, anomaly_title, band_advisor_text, grade_label, tr, verdict_text};
use crate::model::{AuditCheckId, TelemetryState, format_bps, now_epoch_secs};
use crate::telemetry::{TelemetryCommand, TelemetryEngine};
use crate::ui::renderer::{
    DONATE_WALLETS, FLYOUT_HEIGHT_DIP, FLYOUT_WIDTH_DIP, FlyoutRenderer, FlyoutTab, UiAction,
    UiState,
};
use crate::ui::taskbar_widget::TaskbarWidget;
use crate::ui::tray::TrayController;
use crate::ui::{
    IDM_ABOUT, IDM_AUTO_GAMING, IDM_AUTOSTART, IDM_EXIT, IDM_GAMING_MODE, IDM_LANG_EN,
    IDM_LANG_RU, IDM_LANG_ZH, IDM_OPEN, IDM_SHOW_TRAY_ICON, IDM_TASKBAR_WIDGET, IDM_TRAY_PING,
    IDM_TRAY_RSSI, IDM_TRAY_SIGNAL, IDM_WIDGET_COMPACT, IDM_WIDGET_MINIMAL, IDM_WIDGET_SPARKLINE,
    WM_TELEMETRY_UPDATED, WM_TRAY_ICON, WM_WIDGET_CLICK, WM_WIDGET_RCLICK, Win11Theme,
    compute_flyout_rect, copy_text_to_clipboard, monitor_dpi_for_anchor, open_uri, window_dpi,
};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMSBT_TRANSIENTWINDOW,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetMessageW, GetWindowLongPtrW, HICON, HTCLIENT, HWND_TOPMOST,
    IDC_ARROW, IDC_HAND, IMAGE_ICON, IsWindowVisible, KillTimer, LR_DEFAULTSIZE, LoadCursorW,
    LoadImageW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SW_HIDE, SW_SHOW, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SetCursor, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WA_INACTIVE,
    WM_ACTIVATE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_DWMCOLORIZATIONCOLORCHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCALCSIZE,
    WM_NCHITTEST, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_THICKFRAME,
};
use windows::core::w;

const TIMER_TASKBAR_SYNC: usize = 1;
const WM_FOREGROUND_SYNC: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 8;
const WM_RECHECK_ORDER: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 9;

thread_local! {
    static TRAY_HOST: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
}

unsafe extern "system" fn foreground_changed(
    _: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    _: u32,
    foreground: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let host = TRAY_HOST.get();
    if !host.0.is_null() {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
            let mut class = [0u16; 64];
            let n = GetClassNameW(foreground, &mut class) as usize;
            let shell = matches!(
                String::from_utf16_lossy(&class[..n]).as_str(),
                "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
            );
            let _ = PostMessageW(host, WM_FOREGROUND_SYNC, WPARAM(shell as usize), LPARAM(0));
        }
    }
}

struct AppHost {
    hwnd: HWND,
    wm_taskbar_created: u32,
    config: AppConfig,
    theme: Win11Theme,
    tray: TrayController,
    widget: TaskbarWidget,
    renderer: FlyoutRenderer,
    ui: UiState,
    engine: TelemetryEngine,
    last_hide: Instant,
    tracking_mouse: bool,
    last_fullscreen_at: Option<Instant>,
    auto_gaming_active: bool,
    auto_gaming_holdoff: bool,
    desktop_watch: std::sync::mpsc::SyncSender<()>,
}

impl AppHost {
    fn snapshot(&self) -> TelemetryState {
        self.engine
            .state
            .read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    fn apply_dwm(&self) {
        unsafe {
            let dark: BOOL = BOOL(if self.theme.dark_apps { 1 } else { 0 });
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const BOOL as *const c_void,
                size_of::<BOOL>() as u32,
            );
            let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const DWM_WINDOW_CORNER_PREFERENCE as *const c_void,
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
            let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop as *const DWM_SYSTEMBACKDROP_TYPE as *const c_void,
                size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(self.hwnd, &margins);
        }
    }

    fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn toggle_flyout(&mut self) {
        if self.is_visible() {
            self.hide_flyout();
        } else if self.last_hide.elapsed() > Duration::from_millis(220) {
            self.show_flyout();
        }
    }

    fn show_flyout(&mut self) {
        self.theme = Win11Theme::detect();
        self.apply_dwm();

        let anchor = if self.config.taskbar_widget {
            self.widget.rect().or_else(|| self.tray.icon_rect())
        } else {
            self.tray.icon_rect()
        };
        let dpi = monitor_dpi_for_anchor(anchor, self.hwnd);
        let scale = dpi as f32 / 96.0;
        let width_px = (FLYOUT_WIDTH_DIP * scale).round() as i32;
        let height_px = (FLYOUT_HEIGHT_DIP * scale).round() as i32;
        let margin_px = (12.0 * scale).round() as i32;
        let (x, y) = compute_flyout_rect(anchor, self.hwnd, width_px, height_px, margin_px);

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width_px,
                height_px,
                SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = InvalidateRect(self.hwnd, None, false);
        }
        let snap = self.snapshot();
        self.widget.render(&snap, &self.config, &self.theme, true);
    }

    fn hide_flyout(&mut self) {
        if self.is_visible() {
            self.last_hide = Instant::now();
            self.ui.hovered = None;
            self.ui.mouse_dip = None;
            self.ui.show_about = false;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            let snap = self.snapshot();
            if snap.antenna.active {
                self.engine.send(TelemetryCommand::SetAntennaMode(false));
            }
            self.widget.render(&snap, &self.config, &self.theme, false);
        }
    }

    fn repaint(&self) {
        if self.is_visible() {
            unsafe {
                let _ = InvalidateRect(self.hwnd, None, false);
            }
        }
    }

    fn sync_tray_and_widget(&mut self) {
        let snap = self.snapshot();
        let _ = self.widget.update_target_width(&snap, &self.config);
        let (_, _) = self.widget.sync_position(self.config.taskbar_widget, self.hwnd);
        self.widget
            .render(&snap, &self.config, &self.theme, self.is_visible());

        if self.config.show_tray_icon || !self.config.taskbar_widget || !self.widget.is_docked() {
            self.tray.add_or_update(&snap, &self.config, &self.theme);
        } else {
            self.tray.remove();
        }
    }

    fn handle_action(&mut self, action: UiAction) {
        match action {
            UiAction::SelectTab(tab) => {
                if self.ui.tab == FlyoutTab::Rf && tab != FlyoutTab::Rf && self.snapshot().antenna.active {
                    self.engine.send(TelemetryCommand::SetAntennaMode(false));
                }
                self.ui.tab = tab;
                if tab == FlyoutTab::Diagnostics {
                    self.engine.send(TelemetryCommand::RerunAudit);
                } else if tab == FlyoutTab::Rf {
                    self.engine.send(TelemetryCommand::ForceBssRefresh);
                }
            }
            UiAction::CycleLanguage => {
                self.config.language = self.config.language.next();
                self.config.save();
                self.sync_tray_and_widget();
            }
            UiAction::SetLanguage(lang) => {
                self.config.language = lang;
                self.config.save();
                self.sync_tray_and_widget();
            }
            UiAction::ToggleGamingMode => {
                self.toggle_gaming_mode();
            }
            UiAction::ToggleAutoGamingMode => {
                self.config.auto_gaming_mode = !self.config.auto_gaming_mode;
                self.config.save();
                self.engine
                    .send(TelemetryCommand::UpdateConfig(self.config.clone()));
            }
            UiAction::ToggleAntennaMode => {
                let cur = self.snapshot().antenna.active;
                self.engine.send(TelemetryCommand::SetAntennaMode(!cur));
            }
            UiAction::RefreshBss => {
                self.engine.send(TelemetryCommand::ForceBssRefresh);
            }
            UiAction::CycleAdviceProfile => {
                self.config.advice_profile = self.config.advice_profile.next();
                self.config.save();
                self.engine
                    .send(TelemetryCommand::UpdateConfig(self.config.clone()));
            }
            UiAction::ToggleAuditSubView => {
                self.ui.show_device_params = !self.ui.show_device_params;
                self.ui.params_page = 0;
            }
            UiAction::ParamsPagePrev => {
                self.ui.params_page = self.ui.params_page.saturating_sub(1);
            }
            UiAction::ParamsPageNext => {
                let count = self.snapshot().driver_profile.params.len();
                let total_pages = (count.max(1) + 7) / 8;
                if self.ui.params_page + 1 < total_pages {
                    self.ui.params_page += 1;
                }
            }
            UiAction::OpenAdapterProperties => {
                let pnp_id = self.snapshot().driver_profile.pnp_instance_id;
                open_adapter_properties(&pnp_id);
            }
            UiAction::RunNetProbe => {
                self.engine.send(TelemetryCommand::RunNetProbe);
            }
            UiAction::ExportSessionCsv => {
                let snap = self.snapshot();
                if export_session_csv(&snap).is_some() {
                    self.ui.exported_until = Some(Instant::now() + Duration::from_secs(3));
                }
            }
            UiAction::CopyReport => {
                let snap = self.snapshot();
                let report = build_diagnostic_report(&snap, &self.config);
                if copy_text_to_clipboard(self.hwnd, &report) {
                    self.ui.copied_until = Some(Instant::now() + Duration::from_secs(2));
                }
            }
            UiAction::OpenLocationSettings => {
                open_uri("ms-settings:privacy-location");
            }
            UiAction::RerunAudit => {
                self.ui.audit_refreshed_until = Some(Instant::now() + Duration::from_millis(1400));
                self.engine.send(TelemetryCommand::RerunAudit);
            }
            UiAction::ClearAnomalies => {
                self.engine.send(TelemetryCommand::ClearAnomalies);
            }
            UiAction::ToggleTaskbarWidget => {
                self.config.taskbar_widget = !self.config.taskbar_widget;
                if !self.config.taskbar_widget && !self.config.show_tray_icon {
                    self.config.show_tray_icon = true;
                }
                self.config.save();
                self.sync_tray_and_widget();
            }
            UiAction::CycleWidgetMode => {
                self.config.widget_mode = self.config.widget_mode.next();
                self.config.save();
                self.sync_tray_and_widget();
            }
            UiAction::ToggleTrayIcon => {
                self.config.show_tray_icon = !self.config.show_tray_icon;
                if !self.config.show_tray_icon && !self.config.taskbar_widget {
                    self.config.taskbar_widget = true;
                }
                self.config.save();
                self.sync_tray_and_widget();
            }
            UiAction::CycleTrayStyle => {
                self.config.tray_style = self.config.tray_style.next();
                self.config.save();
                self.sync_tray_and_widget();
            }
            UiAction::CycleWanTarget => {
                self.config.cycle_wan_target();
                self.config.save();
                self.engine
                    .send(TelemetryCommand::UpdateConfig(self.config.clone()));
            }
            UiAction::CycleSpikeThreshold => {
                self.config.gateway_spike_ms = match self.config.gateway_spike_ms as u32 {
                    0..=10 => 15.0,
                    11..=15 => 25.0,
                    16..=25 => 40.0,
                    _ => 10.0,
                };
                self.config.save();
                self.engine
                    .send(TelemetryCommand::UpdateConfig(self.config.clone()));
            }
            UiAction::ToggleAutostart => {
                let cur = is_autostart_enabled();
                let _ = set_autostart_enabled(!cur);
            }
            UiAction::HoverAuditRow(idx) => {
                let snap = self.snapshot();
                if let Some(check) = snap.audit_checks.get(idx) {
                    match check.id {
                        AuditCheckId::BackgroundScan => {
                            self.toggle_gaming_mode();
                        }
                        AuditCheckId::WifiPowerPlan | AuditCheckId::PcieAspm => {
                            open_shell_cmd("rundll32.exe", "shell32.dll,Control_RunDLL powercfg.cpl,,3");
                        }
                        AuditCheckId::DriverIdlePower
                        | AuditCheckId::DriverRss
                        | AuditCheckId::DriverRoaming
                        | AuditCheckId::VendorDriverTweaks => {
                            open_adapter_properties(&snap.driver_profile.pnp_instance_id);
                        }
                        AuditCheckId::DeliveryOptimization => {
                            open_uri("ms-settings:delivery-optimization");
                        }
                        AuditCheckId::NetworkBloatware => {
                            open_uri("ms-settings:appsfeatures");
                        }
                        AuditCheckId::ChannelDfsOrBand => {
                            self.ui.tab = FlyoutTab::Rf;
                            self.engine.send(TelemetryCommand::ForceBssRefresh);
                        }
                        AuditCheckId::SecondaryStaLoop => {
                            if copy_text_to_clipboard(self.hwnd, "+net_option DualWifi_Enable 0") {
                                self.ui.copied_until = Some(Instant::now() + Duration::from_secs(2));
                            }
                        }
                    }
                }
            }
            UiAction::HoverParamRow(_) => {
                let pnp_id = self.snapshot().driver_profile.pnp_instance_id;
                open_adapter_properties(&pnp_id);
            }
            UiAction::OpenAbout => {
                self.ui.show_about = true;
                self.ui.hovered = None;
            }
            UiAction::CloseAbout => {
                self.ui.show_about = false;
                self.ui.hovered = None;
            }
            UiAction::OpenGithubRepo => {
                open_uri("https://github.com/Gumko/airpulse");
            }
            UiAction::OpenGithubReleases => {
                open_uri("https://github.com/Gumko/airpulse/releases");
            }
            UiAction::OpenGithubBugReport => {
                open_uri("https://github.com/Gumko/airpulse/issues/new");
            }
            UiAction::CopySanitizedReport => {
                let snap = self.snapshot();
                let report = build_sanitized_debug_report(&snap, &self.config);
                if copy_text_to_clipboard(self.hwnd, &report) {
                    self.ui.sanitized_copied_until =
                        Some(Instant::now() + Duration::from_secs(2));
                }
            }
            UiAction::CopyWallet(idx) => {
                if let Some((_, addr)) = DONATE_WALLETS.get(idx) {
                    if copy_text_to_clipboard(self.hwnd, addr) {
                        self.ui.wallet_copied =
                            Some((idx, Instant::now() + Duration::from_secs(2)));
                    }
                }
            }
        }
        self.repaint();
    }

    fn toggle_gaming_mode(&mut self) {
        let snap = self.snapshot();
        if snap.gaming_mode {
            if snap.gaming_mode_auto {
                self.auto_gaming_holdoff = true;
                self.auto_gaming_active = false;
                self.engine
                    .send(TelemetryCommand::SetAutoGamingActive(false));
            }
            self.engine.send(TelemetryCommand::SetGamingMode(false));
        } else {
            self.auto_gaming_holdoff = false;
            self.engine.send(TelemetryCommand::SetGamingMode(true));
        }
    }

    fn handle_menu_command(&mut self, cmd_id: u32) {
        match cmd_id {
            IDM_OPEN => {
                self.ui.show_about = false;
                self.show_flyout();
            }
            IDM_ABOUT => {
                self.ui.show_about = true;
                if self.is_visible() {
                    self.repaint();
                } else {
                    self.show_flyout();
                }
            }
            IDM_GAMING_MODE => self.handle_action(UiAction::ToggleGamingMode),
            IDM_AUTO_GAMING => self.handle_action(UiAction::ToggleAutoGamingMode),
            IDM_TASKBAR_WIDGET => self.handle_action(UiAction::ToggleTaskbarWidget),
            IDM_SHOW_TRAY_ICON => self.handle_action(UiAction::ToggleTrayIcon),
            IDM_WIDGET_SPARKLINE => {
                self.config.widget_mode = TaskbarWidgetMode::Sparkline;
                self.config.save();
                self.sync_tray_and_widget();
                self.repaint();
            }
            IDM_WIDGET_COMPACT => {
                self.config.widget_mode = TaskbarWidgetMode::Compact;
                self.config.save();
                self.sync_tray_and_widget();
                self.repaint();
            }
            IDM_WIDGET_MINIMAL => {
                self.config.widget_mode = TaskbarWidgetMode::Minimal;
                self.config.save();
                self.sync_tray_and_widget();
                self.repaint();
            }
            IDM_TRAY_SIGNAL => {
                self.config.tray_style = TrayIconStyle::SignalDot;
                self.config.save();
                self.sync_tray_and_widget();
                self.repaint();
            }
            IDM_TRAY_PING => {
                self.config.tray_style = TrayIconStyle::PingMs;
                self.config.save();
                self.sync_tray_and_widget();
                self.repaint();
            }
            IDM_TRAY_RSSI => {
                self.config.tray_style = TrayIconStyle::RssiDbm;
                self.config.save();
                self.sync_tray_and_widget();
                self.repaint();
            }
            IDM_LANG_EN => self.handle_action(UiAction::SetLanguage(Language::En)),
            IDM_LANG_RU => self.handle_action(UiAction::SetLanguage(Language::Ru)),
            IDM_LANG_ZH => self.handle_action(UiAction::SetLanguage(Language::Zh)),
            IDM_AUTOSTART => self.handle_action(UiAction::ToggleAutostart),
            IDM_EXIT => unsafe {
                let _ = DestroyWindow(self.hwnd);
            },
            _ => {}
        }
    }
}

pub fn run_app() -> windows::core::Result<()> {
    let hinstance = unsafe { GetModuleHandleW(None)? };
    let class_name = w!("AirPulseWin11FlyoutClass");

    let app_icon = unsafe {
        LoadImageW(
            hinstance,
            windows::core::PCWSTR(1 as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default()
    };

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        hIcon: app_icon,
        hIconSm: app_icon,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: class_name,
        ..Default::default()
    };

    unsafe {
        RegisterClassExW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class_name,
            w!("AirPulse"),
            WS_POPUP | WS_THICKFRAME,
            0,
            0,
            FLYOUT_WIDTH_DIP as i32,
            FLYOUT_HEIGHT_DIP as i32,
            None,
            None,
            hinstance,
            None,
        )?
    };

    let config = AppConfig::load();
    let theme = Win11Theme::detect();
    let renderer = FlyoutRenderer::new()?;
    let wm_taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

    let hwnd_raw = hwnd.0 as isize;
    let notify_ui: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let target = HWND(hwnd_raw as *mut c_void);
        unsafe {
            let _ = PostMessageW(target, WM_TELEMETRY_UPDATED, WPARAM(0), LPARAM(0));
        }
    });

    let engine = TelemetryEngine::start(config.clone(), notify_ui);
    let tray = TrayController::new(hwnd);
    let widget = TaskbarWidget::create(hwnd)?;
    let desktop_watch = widget.watch_shell_order(hwnd, WM_RECHECK_ORDER);

    let mut host = Box::new(AppHost {
        hwnd,
        wm_taskbar_created,
        config,
        theme,
        tray,
        widget,
        renderer,
        ui: UiState::default(),
        engine,
        last_hide: Instant::now() - Duration::from_secs(10),
        tracking_mouse: false,
        last_fullscreen_at: None,
        auto_gaming_active: false,
        auto_gaming_holdoff: false,
        desktop_watch,
    });

    host.apply_dwm();
    host.sync_tray_and_widget();

    let host_ptr = Box::into_raw(host);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, host_ptr as isize);
        let _ = SetTimer(hwnd, TIMER_TASKBAR_SYNC, 350, None);
    }

    // Standard Win32 message loop (0% idle CPU while blocked in GetMessageW!)
    let mut msg = MSG::default();
    unsafe {
        use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent};
        use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT};
        TRAY_HOST.with(|host| host.set(hwnd));
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        TRAY_HOST.with(|host| host.set(HWND::default()));
        if !hook.is_invalid() {
            let _ = UnhookWinEvent(hook);
        }

        // Clean teardown: restores Gaming Mode background scan & removes tray icon
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppHost;
        if !ptr.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
        }
    }

    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppHost };

    if !ptr.is_null() {
        let host = unsafe { &mut *ptr };

        if host.wm_taskbar_created != 0 && msg == host.wm_taskbar_created {
            host.tray.reset_for_taskbar_recreate();
            host.sync_tray_and_widget();
            return LRESULT(0);
        }

        match msg {
            WM_NCCALCSIZE => {
                // Remove standard non-client border while preserving DWM shadow + Acrylic + rounded corners
                if wparam.0 != 0 {
                    return LRESULT(0);
                }
            }
            WM_NCHITTEST => {
                // Prevent accidental border resize on the flyout popup
                return LRESULT(HTCLIENT as isize);
            }
            WM_ERASEBKGND => {
                return LRESULT(1);
            }
            WM_RECHECK_ORDER => {
                host.widget.recheck_taskbar_order();
                return LRESULT(0);
            }
            WM_FOREGROUND_SYNC => {
                if wparam.0 != 0 && host.config.taskbar_widget {
                    let _ = host.desktop_watch.try_send(());
                }
                host.sync_tray_and_widget();
                return LRESULT(0);
            }
            WM_TIMER => {
                if wparam.0 == TIMER_TASKBAR_SYNC {
                    let prev_docked = host.widget.is_docked();
                    let (needs_render, fs_active) =
                        host.widget.sync_position(host.config.taskbar_widget, host.hwnd);
                    if needs_render || prev_docked != host.widget.is_docked() {
                        host.sync_tray_and_widget();
                    }

                    // Auto-Gaming Mode on Fullscreen with 2s exit debounce (0 extra OS calls!)
                    if host.config.auto_gaming_mode {
                        if fs_active {
                            host.last_fullscreen_at = Some(Instant::now());
                            if !host.auto_gaming_active && !host.auto_gaming_holdoff {
                                host.auto_gaming_active = true;
                                host.engine.send(TelemetryCommand::SetAutoGamingActive(true));
                            }
                        } else if host.auto_gaming_active || host.auto_gaming_holdoff {
                            let exited_long_enough = host
                                .last_fullscreen_at
                                .map(|t| t.elapsed() >= Duration::from_secs(2))
                                .unwrap_or(true);
                            if exited_long_enough {
                                host.auto_gaming_active = false;
                                host.auto_gaming_holdoff = false;
                                host.engine.send(TelemetryCommand::SetAutoGamingActive(false));
                            }
                        }
                    } else if host.auto_gaming_active {
                        host.auto_gaming_active = false;
                        host.engine.send(TelemetryCommand::SetAutoGamingActive(false));
                    }
                    return LRESULT(0);
                }
            }
            WM_TELEMETRY_UPDATED => {
                host.sync_tray_and_widget();
                host.repaint();
                return LRESULT(0);
            }
            WM_WIDGET_CLICK => {
                host.toggle_flyout();
                return LRESULT(0);
            }
            WM_WIDGET_RCLICK => {
                let snap = host.snapshot();
                host.tray.show_context_menu(&snap, &host.config);
                return LRESULT(0);
            }
            WM_TRAY_ICON => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                match mouse_msg {
                    WM_LBUTTONUP => host.toggle_flyout(),
                    WM_RBUTTONUP => {
                        let snap = host.snapshot();
                        host.tray.show_context_menu(&snap, &host.config);
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                let cmd_id = (wparam.0 & 0xFFFF) as u32;
                host.handle_menu_command(cmd_id);
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                let state = (wparam.0 & 0xFFFF) as u32;
                if state == WA_INACTIVE {
                    host.hide_flyout();
                }
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                if wparam.0 as u16 == VK_ESCAPE.0 {
                    if host.ui.show_about {
                        host.ui.show_about = false;
                        host.repaint();
                    } else {
                        host.hide_flyout();
                    }
                    return LRESULT(0);
                }
            }
            WM_MOUSEMOVE => {
                if !host.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    host.tracking_mouse = true;
                }
                let dpi = window_dpi(hwnd) as f32;
                let px = (lparam.0 & 0xFFFF) as i16 as f32;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let dx = px * 96.0 / dpi;
                let dy = py * 96.0 / dpi;
                host.ui.mouse_dip = Some((dx, dy));

                let new_hover = host.ui.hit_test(dx, dy);
                let over_chart = host.ui.chart_rect.map_or(false, |c| {
                    dx >= c.left && dx <= c.right && dy >= c.top && dy <= c.bottom
                });
                if new_hover != host.ui.hovered || over_chart {
                    host.ui.hovered = new_hover;
                    host.repaint();
                }
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                host.tracking_mouse = false;
                host.ui.mouse_dip = None;
                if host.ui.hovered.is_some() || host.ui.chart_rect.is_some() {
                    host.ui.hovered = None;
                    host.repaint();
                }
                return LRESULT(0);
            }
            WM_SETCURSOR => {
                let cursor_id = if host.ui.hovered.is_some() {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                if let Ok(cur) = unsafe { LoadCursorW(None, cursor_id) } {
                    unsafe {
                        SetCursor(cur);
                    }
                    return LRESULT(1);
                }
            }
            WM_LBUTTONDOWN => {
                let dpi = window_dpi(hwnd) as f32;
                let px = (lparam.0 & 0xFFFF) as i16 as f32;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let dx = px * 96.0 / dpi;
                let dy = py * 96.0 / dpi;
                if let Some(action) = host.ui.hit_test(dx, dy) {
                    host.handle_action(action);
                }
                return LRESULT(0);
            }
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
                host.theme = Win11Theme::detect();
                host.apply_dwm();
                host.sync_tray_and_widget();
                host.repaint();
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                host.renderer.discard_target();
                if lparam.0 != 0 {
                    let suggested = unsafe { &*(lparam.0 as *const RECT) };
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            suggested.left,
                            suggested.top,
                            suggested.right - suggested.left,
                            suggested.bottom - suggested.top,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                if host.is_visible() {
                    host.show_flyout();
                }
                host.sync_tray_and_widget();
                host.repaint();
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = unsafe { BeginPaint(hwnd, &mut ps) };
                let mut rc = RECT::default();
                let _ = unsafe { GetClientRect(hwnd, &mut rc) };
                let width_px = (rc.right - rc.left).max(1) as u32;
                let height_px = (rc.bottom - rc.top).max(1) as u32;
                let dpi = window_dpi(hwnd);
                let snap = host.snapshot();
                host.renderer.render(
                    hwnd,
                    width_px,
                    height_px,
                    dpi,
                    &snap,
                    &host.config,
                    &host.theme,
                    &mut host.ui,
                );
                let _ = unsafe { EndPaint(hwnd, &ps) };
                return LRESULT(0);
            }
            WM_DESTROY => {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_TASKBAR_SYNC);
                }
                host.widget.hide();
                host.tray.remove();
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn build_diagnostic_report(state: &TelemetryState, cfg: &AppConfig) -> String {
    let s = tr(cfg.language);
    let mut out = String::new();
    out.push_str("=== AirPulse Wi-Fi & Latency Report ===\n");
    out.push_str(&format!(
        "Health: {}/100 ({}) | Profile: {} | Verdict: {}\n",
        state.health_score,
        grade_label(cfg.language, state.health_grade),
        advice_profile_label(cfg.language, cfg.advice_profile),
        verdict_text(cfg.language, state.ping.verdict),
    ));
    out.push_str(&format!(
        "Adapter: {} (Driver: {} {})\n",
        state.wifi.adapter_name,
        if state.driver_profile.driver_version.is_empty() {
            "-"
        } else {
            &state.driver_profile.driver_version
        },
        state.driver_profile.driver_date,
    ));
    out.push_str(&format!(
        "Network: {} | Standard: {} | Security: {}\n",
        if state.wifi.ssid.is_empty() { "-" } else { &state.wifi.ssid },
        state.wifi.radio_standard,
        if state.wifi.security.is_empty() { "-" } else { &state.wifi.security },
    ));
    out.push_str(&format!(
        "Radio: {} Ch {} ({}{} MHz) | RSSI: {} dBm ({}%) | PHY: {:.0}/{:.0} Mbps\n",
        state.wifi.band.short_label(),
        state.wifi.channel,
        if state.wifi.bandwidth_estimated { "~" } else { "" },
        state.wifi.bandwidth_mhz,
        state.wifi.rssi_dbm,
        state.wifi.signal_pct,
        state.wifi.phy_rx_mbps,
        state.wifi.phy_tx_mbps,
    ));
    if !state.wifi.mlo_links.is_empty() {
        out.push_str("MLO Links:\n");
        for l in &state.wifi.mlo_links {
            out.push_str(&format!(
                "  - Link {}: {} Ch {} ({} MHz) RSSI {} dBm\n",
                l.link_id,
                l.band.short_label(),
                l.channel,
                l.bandwidth_mhz,
                l.rssi_dbm,
            ));
        }
    }
    out.push_str(&format!(
        "Traffic: ↓ {} / ↑ {} (Peak ↓ {} / ↑ {})\n",
        format_bps(state.throughput.rx_bps, s.mbps_short, s.kbps_short),
        format_bps(state.throughput.tx_bps, s.mbps_short, s.kbps_short),
        format_bps(state.throughput.peak_rx_bps, s.mbps_short, s.kbps_short),
        format_bps(state.throughput.peak_tx_bps, s.mbps_short, s.kbps_short),
    ));
    let gw = &state.ping.gateway;
    let hop = &state.ping.isp_hop;
    let wan = &state.ping.wan;
    out.push_str(&format!(
        "Router ({}): avg {:.1} ms | jitter {:.1} ms | p95 {:.1} ms | max {:.1} ms | loss {:.1}% | spikes {}\n",
        gw.target_ip, gw.avg_ms, gw.jitter_ms, gw.p95_ms, gw.max_ms, gw.loss_pct, gw.spike_count,
    ));
    if !hop.target_ip.is_empty() && hop.sent > 0 {
        out.push_str(&format!(
            "ISP Hop 2 ({}): avg {:.1} ms | jitter {:.1} ms | loss {:.1}%\n",
            hop.target_ip, hop.avg_ms, hop.jitter_ms, hop.loss_pct,
        ));
    }
    out.push_str(&format!(
        "WAN ({}): avg {:.1} ms | jitter {:.1} ms | p95 {:.1} ms | max {:.1} ms | loss {:.1}% | spikes {}\n",
        wan.target_ip, wan.avg_ms, wan.jitter_ms, wan.p95_ms, wan.max_ms, wan.loss_pct, wan.spike_count,
    ));
    out.push_str(&format!(
        "Bufferbloat: Grade {} (Wi-Fi +{:.1} ms / WAN +{:.1} ms)\n",
        state.ping.bufferbloat.grade.label(),
        state.ping.bufferbloat.wifi_bloat_ms,
        state.ping.bufferbloat.wan_bloat_ms,
    ));
    out.push_str(&format!(
        "RF Telemetry: TX Retry {} | FCS {}/s | TCP Retrans {}/s | Airtime {} | CCI {} | ACI {} | DFS {}\n",
        state.rf.tx_retry_pct.map(|r| format!("{:.1}%", r)).unwrap_or_else(|| "-".into()),
        state.rf.fcs_errors_per_sec,
        state.rf.tcp_retrans_per_sec,
        state.rf.airtime_util_pct.map(|u| format!("{:.0}%", u)).unwrap_or_else(|| "-".into()),
        if state.rf.bss_available { state.rf.cci_count.to_string() } else { "-".into() },
        if state.rf.bss_available { state.rf.aci_count.to_string() } else { "-".into() },
        state.rf.is_dfs,
    ));
    if state.net_probe.completed_epoch > 0 {
        out.push_str(&format!(
            "DNS & MTU: Sys({})={:.1?}ms | 1.1.1.1={:.1?}ms | 8.8.8.8={:.1?}ms | MTU={:?}\n",
            state.net_probe.system_dns_ip,
            state.net_probe.system_dns_ms,
            state.net_probe.cloudflare_dns_ms,
            state.net_probe.google_dns_ms,
            state.net_probe.path_mtu,
        ));
    }
    let (adv_head, adv_hint) = band_advisor_text(cfg.language, state.advisor.headline);
    out.push_str(&format!("Band & MLO Advisor: {} ({})\n", adv_head, adv_hint));
    if !state.detected_bloatware.is_empty() {
        out.push_str(&format!("Detected Bloatware: {}\n", state.detected_bloatware.join(", ")));
    }
    if !state.anomalies.is_empty() {
        out.push_str("Recent Anomalies:\n");
        for ev in state.anomalies.iter().take(6) {
            out.push_str(&format!(
                "  - [{}] {} (x{}): {}\n",
                ev.timestamp,
                anomaly_title(cfg.language, ev.kind),
                ev.count,
                crate::i18n::localize_anomaly_detail(cfg.language, &ev.detail),
            ));
        }
    }
    if !state.audit_checks.is_empty() {
        out.push_str("Adapter Audit:\n");
        for c in &state.audit_checks {
            out.push_str(&format!(
                "  - {:?}: {:?} ({})\n",
                c.id,
                c.status,
                crate::i18n::localize_audit_value(cfg.language, &c.value)
            ));
        }
    }
    if !state.driver_profile.params.is_empty() {
        out.push_str("Device Manager Ndi\\params:\n");
        for p in &state.driver_profile.params {
            out.push_str(&format!(
                "  - {} [{}]: {} (raw={}, def={}) [{:?}]\n",
                p.display_name, p.reg_key, p.display_value, p.raw_value, p.default_value, p.status,
            ));
        }
    }
    out
}

fn open_shell_cmd(exe: &str, args: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    let exe_w: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let args_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR(args_w.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn open_adapter_properties(pnp_instance_id: &str) {
    if pnp_instance_id.is_empty() {
        open_uri("ncpa.cpl");
        return;
    }
    let args = format!(
        "devmgr.dll,DeviceProperties_RunDLL /DeviceID \"{}\"",
        pnp_instance_id
    );
    open_shell_cmd("rundll32.exe", &args);
}

fn export_session_csv(state: &TelemetryState) -> Option<std::path::PathBuf> {
    use std::fmt::Write as _;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    let dir = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .map(|p| p.join("Documents").join("AirPulse"))
        .or_else(|| {
            std::env::var_os("APPDATA")
                .map(std::path::PathBuf::from)
                .map(|p| p.join("AirPulse").join("logs"))
        })?;
    std::fs::create_dir_all(&dir).ok()?;

    let path = dir.join(format!("AirPulse_Session_{}.csv", now_epoch_secs()));
    let mut csv = String::with_capacity(state.session_log.len() * 84 + 128);
    csv.push_str(
        "epoch_secs,rssi_dbm,band,channel,bandwidth_mhz,phy_rx_mbps,tx_retry_pct,airtime_pct,gateway_ms,isp_hop_ms,wan_ms,gw_jitter_ms,rx_mbps,tx_mbps,event_tag\n",
    );
    for s in &state.session_log {
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{}",
            s.epoch_secs,
            s.rssi_dbm,
            s.band.short_label(),
            s.channel,
            s.bandwidth_mhz,
            s.phy_rx_mbps,
            s.tx_retry_pct.map(|v| format!("{:.1}", v)).unwrap_or_default(),
            s.airtime_pct.map(|v| format!("{:.0}", v)).unwrap_or_default(),
            s.gw_ms.map(|v| format!("{:.2}", v)).unwrap_or_default(),
            s.isp_ms.map(|v| format!("{:.2}", v)).unwrap_or_default(),
            s.wan_ms.map(|v| format!("{:.2}", v)).unwrap_or_default(),
            s.gw_jitter_ms,
            s.rx_mbps,
            s.tx_mbps,
            s.event_tag,
        );
    }
    std::fs::write(&path, csv).ok()?;

    let explorer_w: Vec<u16> = "explorer.exe\0".encode_utf16().collect();
    let sel_arg = format!("/select,\"{}\"", path.display());
    let arg_w: Vec<u16> = sel_arg.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(explorer_w.as_ptr()),
            PCWSTR(arg_w.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
    Some(path)
}

/// Builds a privacy-safe debug report suitable for GitHub issues:
/// strips SSID, BSSID, gateway/ISP/DNS IPs, and adapter instance serial IDs.
pub fn build_sanitized_debug_report(state: &TelemetryState, cfg: &AppConfig) -> String {
    let mut out = String::new();
    out.push_str("=== AirPulse v0.3.1 Sanitized Debug Report ===\n");
    out.push_str(&format!(
        "Health: {}/100 ({}) | Profile: {} | GamingMode: {} (Auto: {})\n",
        state.health_score,
        grade_label(cfg.language, state.health_grade),
        advice_profile_label(cfg.language, cfg.advice_profile),
        state.gaming_mode,
        state.gaming_mode_auto,
    ));
    out.push_str(&format!(
        "Adapter: {} (Driver: {} {})\n",
        if state.wifi.adapter_name.is_empty() {
            "-"
        } else {
            &state.wifi.adapter_name
        },
        if state.driver_profile.driver_version.is_empty() {
            "-"
        } else {
            &state.driver_profile.driver_version
        },
        state.driver_profile.driver_date,
    ));
    out.push_str(&format!(
        "Link: {} | {} Ch {} ({}{} MHz) | RSSI: {} dBm | PHY: {:.0}/{:.0} Mbps | MLO Links: {}\n",
        state.wifi.radio_standard,
        state.wifi.band.short_label(),
        state.wifi.channel,
        if state.wifi.bandwidth_estimated { "~" } else { "" },
        state.wifi.bandwidth_mhz,
        state.wifi.rssi_dbm,
        state.wifi.phy_rx_mbps,
        state.wifi.phy_tx_mbps,
        state.wifi.mlo_links.len(),
    ));
    let gw = &state.ping.gateway;
    let wan = &state.ping.wan;
    out.push_str(&format!(
        "Router RTT: avg {:.1} ms | jitter {:.1} ms | p95 {:.1} ms | loss {:.1}% | spikes {}\n",
        gw.avg_ms, gw.jitter_ms, gw.p95_ms, gw.loss_pct, gw.spike_count,
    ));
    out.push_str(&format!(
        "WAN RTT: avg {:.1} ms | jitter {:.1} ms | p95 {:.1} ms | loss {:.1}% | Bufferbloat: {}\n",
        wan.avg_ms,
        wan.jitter_ms,
        wan.p95_ms,
        wan.loss_pct,
        state.ping.bufferbloat.grade.label(),
    ));
    out.push_str(&format!(
        "RF Stats: TX Retry {} | FCS {}/s | TCP Retrans {}/s | Airtime {} | CCI {} | ACI {} | DFS {}\n",
        state.rf.tx_retry_pct.map(|r| format!("{:.1}%", r)).unwrap_or_else(|| "-".into()),
        state.rf.fcs_errors_per_sec,
        state.rf.tcp_retrans_per_sec,
        state.rf.airtime_util_pct.map(|u| format!("{:.0}%", u)).unwrap_or_else(|| "-".into()),
        if state.rf.bss_available { state.rf.cci_count.to_string() } else { "-".into() },
        if state.rf.bss_available { state.rf.aci_count.to_string() } else { "-".into() },
        state.rf.is_dfs,
    ));
    if !state.audit_checks.is_empty() {
        out.push_str("Audit Summary:\n");
        for c in &state.audit_checks {
            out.push_str(&format!(
                "  - {:?}: {:?} ({})\n",
                c.id,
                c.status,
                crate::i18n::localize_audit_value(cfg.language, &c.value)
            ));
        }
    }
    if !state.driver_profile.params.is_empty() {
        out.push_str(&format!(
            "Ndi\\params Checked: {} items\n",
            state.driver_profile.params.len()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitized_debug_report_strips_secrets() {
        let mut state = TelemetryState::default();
        state.wifi.connected = true;
        state.wifi.ssid = "MySecretHomeSSID".to_string();
        state.wifi.bssid = "AA:BB:CC:DD:EE:FF".to_string();
        state.wifi.adapter_name = "Qualcomm FastConnect 7800".to_string();
        state.ping.gateway.target_ip = "192.168.88.1".to_string();
        state.ping.isp_hop.target_ip = "10.20.30.40".to_string();
        state.driver_profile.pnp_instance_id = "PCI\\VEN_17CB\\SECRET_SERIAL".to_string();

        let rep = build_sanitized_debug_report(&state, &AppConfig::default());
        assert!(!rep.contains("MySecretHomeSSID"));
        assert!(!rep.contains("AA:BB:CC:DD:EE:FF"));
        assert!(!rep.contains("192.168.88.1"));
        assert!(!rep.contains("10.20.30.40"));
        assert!(!rep.contains("SECRET_SERIAL"));
        assert!(rep.contains("Qualcomm FastConnect 7800"));
    }
}
