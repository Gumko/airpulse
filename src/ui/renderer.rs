use crate::config::{
    AppConfig, Language, TaskbarWidgetMode, TrayIconStyle, WAN_PRESETS, is_autostart_enabled,
};
use crate::i18n::{
    advice_profile_label, anomaly_hint, anomaly_title, audit_click_hint, audit_hover_help,
    localize_anomaly_detail, localize_audit_value,
    band_advisor_text, grade_label, param_advice_tip, param_hover_help, tr, verdict_text,
};
use crate::model::{
    AnomalySeverity, AuditCheckId, AuditStatus, BandAdvisorSeverity, BufferbloatGrade, HealthGrade,
    NetworkVerdict, ParamAdviceKind, TelemetryState,
};
use crate::ui::taskbar_widget::format_compact_bps;
use crate::ui::{Win11Theme, rgba, rgba_u8, with_alpha};
use std::time::Instant;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::w;

pub const FLYOUT_WIDTH_DIP: f32 = 448.0;
pub const FLYOUT_HEIGHT_DIP: f32 = 686.0;

pub const DONATE_WALLETS: &[(&str, &str)] = &[
    ("USDT (TRC-20)", "TATdZicvZd18KQ3L8MqtNuw2t9cLL4WmKu"),
    ("TON / GRAM", "UQApB3sRWs_IygkQLdPznIDHQcECTC6AC2oW_wUp1YZPibsx"),
    ("Bitcoin (BTC)", "bc1qa9p2t2fckj7u2ld22yk6xye5du0pg9r80c6n43"),
    ("Ethereum (ETH)", "0xCF6d5504aBb02763bc150011015baDCcfd70FBbd"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyoutTab {
    Overview,
    Rf,
    Diagnostics,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    SelectTab(FlyoutTab),
    CycleLanguage,
    SetLanguage(Language),
    ToggleGamingMode,
    ToggleAutoGamingMode,
    ToggleAntennaMode,
    RefreshBss,
    CycleAdviceProfile,
    ToggleAuditSubView,
    ParamsPagePrev,
    ParamsPageNext,
    OpenAdapterProperties,
    RunNetProbe,
    ExportSessionCsv,
    CopyReport,
    HoverAuditRow(usize),
    HoverParamRow(usize),
    OpenLocationSettings,
    RerunAudit,
    ClearAnomalies,
    ToggleTaskbarWidget,
    CycleWidgetMode,
    ToggleTrayIcon,
    CycleTrayStyle,
    CycleWanTarget,
    CycleSpikeThreshold,
    ToggleAutostart,
    OpenAbout,
    CloseAbout,
    OpenGithubRepo,
    OpenGithubReleases,
    OpenGithubBugReport,
    CopySanitizedReport,
    CopyWallet(usize),
}

#[derive(Debug, Clone, Copy)]
pub struct HitRegion {
    pub rect: D2D_RECT_F,
    pub action: UiAction,
}

pub struct UiState {
    pub tab: FlyoutTab,
    pub mouse_dip: Option<(f32, f32)>,
    pub hovered: Option<UiAction>,
    pub copied_until: Option<Instant>,
    pub exported_until: Option<Instant>,
    pub audit_refreshed_until: Option<Instant>,
    pub sanitized_copied_until: Option<Instant>,
    pub wallet_copied: Option<(usize, Instant)>,
    pub show_about: bool,
    pub show_device_params: bool,
    pub params_page: usize,
    pub hits: Vec<HitRegion>,
    pub chart_rect: Option<D2D_RECT_F>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            tab: FlyoutTab::Overview,
            mouse_dip: None,
            hovered: None,
            copied_until: None,
            exported_until: None,
            audit_refreshed_until: None,
            sanitized_copied_until: None,
            wallet_copied: None,
            show_about: false,
            show_device_params: false,
            params_page: 0,
            hits: Vec::with_capacity(32),
            chart_rect: None,
        }
    }
}

impl UiState {
    pub fn hit_test(&self, x: f32, y: f32) -> Option<UiAction> {
        for h in self.hits.iter().rev() {
            if x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom {
                return Some(h.action);
            }
        }
        None
    }
}

struct TextFormats {
    title: IDWriteTextFormat,
    section: IDWriteTextFormat,
    body: IDWriteTextFormat,
    body_bold: IDWriteTextFormat,
    small: IDWriteTextFormat,
    small_bold: IDWriteTextFormat,
    small_right: IDWriteTextFormat,
    small_center: IDWriteTextFormat,
    metric_lg: IDWriteTextFormat,
    tab_center: IDWriteTextFormat,
    wrap_small: IDWriteTextFormat,
}

pub struct FlyoutRenderer {
    d2d_factory: ID2D1Factory,
    _dwrite_factory: IDWriteFactory,
    rt: Option<ID2D1HwndRenderTarget>,
    formats: TextFormats,
}

impl FlyoutRenderer {
    pub fn new() -> windows::core::Result<Self> {
        let d2d_factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let formats = create_text_formats(&dwrite_factory)?;

        Ok(Self {
            d2d_factory,
            _dwrite_factory: dwrite_factory,
            rt: None,
            formats,
        })
    }

    pub fn discard_target(&mut self) {
        self.rt = None;
    }

    fn ensure_target(&mut self, hwnd: HWND, width_px: u32, height_px: u32, dpi: u32) -> windows::core::Result<()> {
        if let Some(ref rt) = self.rt {
            let cur = unsafe { rt.GetPixelSize() };
            if cur.width != width_px || cur.height != height_px {
                let _ = unsafe { rt.Resize(&D2D_SIZE_U { width: width_px, height: height_px }) };
            }
            unsafe {
                rt.SetDpi(dpi as f32, dpi as f32);
            }
            return Ok(());
        }

        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi as f32,
            dpiY: dpi as f32,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: width_px.max(1),
                height: height_px.max(1),
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };

        let rt = unsafe { self.d2d_factory.CreateHwndRenderTarget(&rt_props, &hwnd_props)? };
        unsafe {
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        self.rt = Some(rt);
        Ok(())
    }

    pub fn render(
        &mut self,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi: u32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        if self.ensure_target(hwnd, width_px, height_px, dpi).is_err() {
            return;
        }
        let Some(rt) = self.rt.clone() else {
            return;
        };

        let w = width_px as f32 * 96.0 / dpi as f32;
        let h = height_px as f32 * 96.0 / dpi as f32;

        ui.hits.clear();
        ui.chart_rect = None;

        unsafe {
            rt.BeginDraw();
            // Clear to full transparent so DWM Windows 11 Acrylic shows through!
            let clear = rgba(0.0, 0.0, 0.0, 0.0);
            rt.Clear(Some(&clear));

            // Subtle translucent Win11 flyout surface tint (keeps Acrylic frosted & legible)
            fill_rect(&rt, rect(0.0, 0.0, w, h), theme.surface_backdrop_tint);

            if ui.show_about {
                self.draw_about_modal(&rt, w, h, state, cfg, theme, ui);
            } else {
                self.draw_header(&rt, w, state, cfg, theme, ui);
                self.draw_tabs(&rt, w, state, cfg, theme, ui);

                let content_top = 98.0;
                let footer_h = 54.0;
                let content_bottom = h - footer_h - 8.0;

                match ui.tab {
                    FlyoutTab::Overview => {
                        self.draw_overview(&rt, w, content_top, content_bottom, state, cfg, theme, ui);
                    }
                    FlyoutTab::Rf => {
                        self.draw_rf_tab(&rt, w, content_top, content_bottom, state, cfg, theme, ui);
                    }
                    FlyoutTab::Diagnostics => {
                        self.draw_diagnostics(&rt, w, content_top, content_bottom, state, cfg, theme, ui);
                    }
                    FlyoutTab::Settings => {
                        self.draw_settings(&rt, w, content_top, content_bottom, state, cfg, theme, ui);
                    }
                }

                self.draw_footer(&rt, w, h, state, cfg, theme, ui);
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }

    fn draw_header(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;

        // Status dot
        let dot_color = grade_color(state.health_grade, theme);
        fill_circle(rt, pad + 6.0, 24.0, 5.0, dot_color);
        if state.wifi.connected {
            fill_circle(rt, pad + 6.0, 24.0, 9.0, with_alpha(dot_color, 0.22));
        }

        // SSID / Title
        let title_str = if !state.wifi.connected {
            format!("{} · {}", s.app_name, s.status_disconnected)
        } else if !state.wifi.ssid.is_empty() {
            state.wifi.ssid.clone()
        } else if state.wifi.location_denied {
            s.hidden_ssid_hint.to_string()
        } else {
            s.app_name.to_string()
        };

        draw_text(
            rt,
            &title_str,
            &self.formats.title,
            rect(pad + 18.0, 12.0, w - 182.0, 34.0),
            theme.text_primary,
        );

        // Subtitle: Wi-Fi 7 (802.11be) · 6 GHz · Ch 37 · 320 MHz
        let subtitle = if state.wifi.connected {
            let mut parts = vec![state.wifi.radio_standard.clone()];
            if state.wifi.band.short_label() != "-" {
                parts.push(state.wifi.band.short_label().to_string());
            }
            if state.wifi.channel > 0 {
                parts.push(format!("{} {}", s.ch_short, state.wifi.channel));
            }
            if state.wifi.bandwidth_mhz > 0 {
                let pfx = if state.wifi.bandwidth_estimated {
                    s.estimated_prefix
                } else {
                    ""
                };
                parts.push(format!("{}{} {}", pfx, state.wifi.bandwidth_mhz, s.mhz_short));
            }
            if state.rf.is_dfs {
                parts.push(s.dfs_badge.to_string());
            }
            parts.join(" · ")
        } else if !state.wifi.adapter_name.is_empty() {
            state.wifi.adapter_name.clone()
        } else {
            s.verdict_disconnected.to_string()
        };

        draw_text(
            rt,
            &subtitle,
            &self.formats.small,
            rect(pad + 18.0, 34.0, w - 120.0, 52.0),
            theme.text_secondary,
        );

        // Language quick-switch pill (top-right)
        let lang_rect = rect(w - pad - 36.0, 14.0, w - pad, 36.0);
        let lang_bg = if ui.hovered == Some(UiAction::CycleLanguage) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, lang_rect, 6.0, lang_bg);
        stroke_rounded(rt, lang_rect, 6.0, theme.card_border, 1.0);
        draw_text(
            rt,
            cfg.language.code(),
            &self.formats.small_center,
            lang_rect,
            theme.text_primary,
        );
        ui.hits.push(HitRegion {
            rect: lang_rect,
            action: UiAction::CycleLanguage,
        });

        // About (`i`) button (left of language pill)
        let about_rect = rect(w - pad - 68.0, 14.0, w - pad - 42.0, 36.0);
        let about_bg = if ui.hovered == Some(UiAction::OpenAbout) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, about_rect, 6.0, about_bg);
        stroke_rounded(rt, about_rect, 6.0, theme.card_border, 1.0);
        draw_text(rt, "i", &self.formats.small_center, about_rect, theme.cyan);
        ui.hits.push(HitRegion {
            rect: about_rect,
            action: UiAction::OpenAbout,
        });

        // Health score pill (left of About button)
        if state.wifi.connected {
            let pill_rect = rect(w - pad - 154.0, 14.0, w - pad - 74.0, 36.0);
            fill_rounded(rt, pill_rect, 6.0, with_alpha(dot_color, 0.16));
            stroke_rounded(rt, pill_rect, 6.0, with_alpha(dot_color, 0.45), 1.0);
            let badge_txt = format!("{} · {}", state.health_score, grade_label(cfg.language, state.health_grade));
            draw_text(rt, &badge_txt, &self.formats.small_center, pill_rect, dot_color);
        }
    }

    fn draw_tabs(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;
        let bar = rect(pad, 58.0, w - pad, 88.0);
        fill_rounded(rt, bar, 8.0, theme.pill_bg);
        stroke_rounded(rt, bar, 8.0, theme.card_border, 1.0);

        let tabs = [
            (FlyoutTab::Overview, s.tab_overview),
            (FlyoutTab::Rf, s.tab_rf),
            (FlyoutTab::Diagnostics, s.tab_diagnostics),
            (FlyoutTab::Settings, s.tab_settings),
        ];

        let tab_w = (bar.right - bar.left - 6.0) / 4.0;
        let has_diag_alert = !state.anomalies.is_empty()
            || state
                .audit_checks
                .iter()
                .any(|c| c.status == AuditStatus::Issue);
        let has_rf_alert = state.rf.tx_retry_pct.map_or(false, |r| r >= 12.0)
            || state.rf.airtime_util_pct.map_or(false, |u| u >= 65.0)
            || state.rf.is_dfs;

        for (i, (tab, label)) in tabs.iter().enumerate() {
            let x0 = bar.left + 3.0 + i as f32 * tab_w;
            let r = rect(x0, bar.top + 3.0, x0 + tab_w, bar.bottom - 3.0);
            let active = ui.tab == *tab;
            let hovered = ui.hovered == Some(UiAction::SelectTab(*tab));

            if active {
                fill_rounded(rt, r, 6.0, theme.card_bg_hover);
                // Native Win11 accent indicator pill at bottom center of active tab
                let ind = rect(r.left + tab_w * 0.30, r.bottom - 2.5, r.right - tab_w * 0.30, r.bottom);
                fill_rounded(rt, ind, 1.5, theme.accent_light);
            } else if hovered {
                fill_rounded(rt, r, 6.0, with_alpha(theme.card_bg_hover, 0.5));
            }

            let fg = if active {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            draw_text(rt, label, &self.formats.tab_center, r, fg);

            if *tab == FlyoutTab::Diagnostics && has_diag_alert {
                let alert_col = if state.secondary_sta_loop_detected {
                    theme.red
                } else {
                    theme.amber
                };
                fill_circle(rt, r.right - 9.0, r.top + 7.0, 3.0, alert_col);
            } else if *tab == FlyoutTab::Rf && has_rf_alert {
                fill_circle(rt, r.right - 9.0, r.top + 7.0, 3.0, theme.amber);
            }

            ui.hits.push(HitRegion {
                rect: r,
                action: UiAction::SelectTab(*tab),
            });
        }
    }

    fn draw_overview(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        top: f32,
        bottom: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;
        let mut y = top;

        // 1. Verdict Banner
        let verdict_col = verdict_color(state.ping.verdict, theme);
        let v_rect = rect(pad, y, w - pad, y + 32.0);
        fill_rounded(rt, v_rect, 8.0, with_alpha(verdict_col, 0.13));
        stroke_rounded(rt, v_rect, 8.0, with_alpha(verdict_col, 0.34), 1.0);
        fill_circle(rt, v_rect.left + 12.0, (v_rect.top + v_rect.bottom) * 0.5, 4.0, verdict_col);
        draw_text(
            rt,
            verdict_text(cfg.language, state.ping.verdict),
            &self.formats.small_bold,
            rect(v_rect.left + 24.0, v_rect.top, v_rect.right - 10.0, v_rect.bottom),
            theme.text_primary,
        );
        y += 40.0;

        // Optional compact Location Permission hint (Win11 24H2+)
        if state.wifi.connected && state.wifi.location_denied {
            let loc_rect = rect(pad, y, w - pad, y + 42.0);
            fill_rounded(rt, loc_rect, 8.0, with_alpha(theme.amber, 0.14));
            stroke_rounded(rt, loc_rect, 8.0, with_alpha(theme.amber, 0.38), 1.0);
            draw_text(
                rt,
                s.location_banner,
                &self.formats.wrap_small,
                rect(loc_rect.left + 10.0, loc_rect.top + 4.0, loc_rect.right - 112.0, loc_rect.bottom - 4.0),
                theme.text_primary,
            );
            let btn = rect(loc_rect.right - 106.0, loc_rect.top + 9.0, loc_rect.right - 6.0, loc_rect.bottom - 9.0);
            let btn_bg = if ui.hovered == Some(UiAction::OpenLocationSettings) {
                with_alpha(theme.amber, 0.35)
            } else {
                with_alpha(theme.amber, 0.22)
            };
            fill_rounded(rt, btn, 5.0, btn_bg);
            draw_text(rt, s.open_location_btn, &self.formats.small_center, btn, theme.text_primary);
            ui.hits.push(HitRegion {
                rect: btn,
                action: UiAction::OpenLocationSettings,
            });
            y += 50.0;
        }

        // 2. 4-Column Hero Metric Cards (Signal | TX Retry % | PHY Link | Traffic)
        let gap = 7.0;
        let card_w = (w - pad * 2.0 - gap * 3.0) / 4.0;
        let card_h = 70.0;

        // Card A: Signal RSSI + bar
        let c1 = rect(pad, y, pad + card_w, y + card_h);
        draw_card(rt, c1, theme);
        draw_text(rt, s.signal_label, &self.formats.small, rect(c1.left + 8.0, c1.top + 5.0, c1.right - 6.0, c1.top + 21.0), theme.text_secondary);
        let rssi_col = rssi_color(state.wifi.rssi_dbm, state.wifi.connected, theme);
        let rssi_val = if state.wifi.connected {
            format!("{}", state.wifi.rssi_dbm)
        } else {
            "-".to_string()
        };
        draw_text(rt, &rssi_val, &self.formats.metric_lg, rect(c1.left + 8.0, c1.top + 21.0, c1.right - 6.0, c1.top + 46.0), rssi_col);
        let bar_bg = rect(c1.left + 8.0, c1.bottom - 12.0, c1.right - 34.0, c1.bottom - 7.0);
        fill_rounded(rt, bar_bg, 2.5, theme.pill_bg);
        let frac = if state.wifi.connected {
            ((state.wifi.rssi_dbm + 95) as f32 / 55.0).clamp(0.05, 1.0)
        } else {
            0.0
        };
        if frac > 0.0 {
            let fill = rect(bar_bg.left, bar_bg.top, bar_bg.left + (bar_bg.right - bar_bg.left) * frac, bar_bg.bottom);
            fill_rounded(rt, fill, 2.5, rssi_col);
        }
        draw_text(rt, s.dbm_short, &self.formats.small_right, rect(c1.right - 32.0, c1.bottom - 18.0, c1.right - 6.0, c1.bottom - 2.0), theme.text_muted);

        // Card B: L2 TX Retry %
        let c2 = rect(c1.right + gap, y, c1.right + gap + card_w, y + card_h);
        draw_card(rt, c2, theme);
        draw_text(rt, s.retry_rate_label, &self.formats.small, rect(c2.left + 8.0, c2.top + 5.0, c2.right - 6.0, c2.top + 21.0), theme.text_secondary);
        let (retry_txt, retry_col) = if !state.wifi.connected {
            ("-".to_string(), theme.text_muted)
        } else if let Some(r) = state.rf.tx_retry_pct {
            let col = if r < 3.0 {
                theme.green
            } else if r < 12.0 {
                theme.amber
            } else {
                theme.red
            };
            (format!("{:.1}%", r), col)
        } else {
            ("-".to_string(), theme.text_muted)
        };
        draw_text(rt, &retry_txt, &self.formats.metric_lg, rect(c2.left + 8.0, c2.top + 21.0, c2.right - 6.0, c2.top + 46.0), retry_col);
        let fcs_sub = format!("FCS {}/s", state.rf.fcs_errors_per_sec);
        draw_text(rt, &fcs_sub, &self.formats.small, rect(c2.left + 8.0, c2.bottom - 19.0, c2.right - 6.0, c2.bottom - 3.0), theme.text_muted);

        // Card C: PHY Link Rate
        let c3 = rect(c2.right + gap, y, c2.right + gap + card_w, y + card_h);
        draw_card(rt, c3, theme);
        draw_text(rt, s.phy_rate_label, &self.formats.small, rect(c3.left + 8.0, c3.top + 5.0, c3.right - 6.0, c3.top + 21.0), theme.text_secondary);
        let phy_main = if state.wifi.connected && state.wifi.phy_rx_mbps > 0.1 {
            format!("{:.0}", state.wifi.phy_rx_mbps)
        } else {
            "-".to_string()
        };
        draw_text(rt, &phy_main, &self.formats.metric_lg, rect(c3.left + 8.0, c3.top + 21.0, c3.right - 6.0, c3.top + 46.0), theme.text_primary);
        let phy_sub = if state.wifi.connected {
            format!("Tx {:.0}", state.wifi.phy_tx_mbps)
        } else {
            s.mbps_short.to_string()
        };
        draw_text(rt, &phy_sub, &self.formats.small, rect(c3.left + 8.0, c3.bottom - 19.0, c3.right - 6.0, c3.bottom - 3.0), theme.text_muted);

        // Card D: Live Traffic Rx / Tx
        let c4 = rect(c3.right + gap, y, w - pad, y + card_h);
        draw_card(rt, c4, theme);
        draw_text(rt, s.throughput_label, &self.formats.small, rect(c4.left + 8.0, c4.top + 5.0, c4.right - 6.0, c4.top + 21.0), theme.text_secondary);
        let rx_str = format!("↓ {}", format_compact_bps(state.throughput.rx_bps));
        let tx_str = format!("↑ {}", format_compact_bps(state.throughput.tx_bps));
        draw_text(rt, &rx_str, &self.formats.body_bold, rect(c4.left + 8.0, c4.top + 25.0, c4.right - 6.0, c4.top + 44.0), theme.cyan);
        draw_text(rt, &tx_str, &self.formats.body_bold, rect(c4.left + 8.0, c4.top + 44.0, c4.right - 6.0, c4.top + 64.0), theme.accent_light);

        y += card_h + 10.0;

        // 3. MLO / Active Radio Links Card
        let link_rows = if !state.wifi.mlo_links.is_empty() {
            state.wifi.mlo_links.len().min(3)
        } else {
            1
        };
        let mlo_h = 26.0 + link_rows as f32 * 22.0 + 6.0;
        let mlo_rect = rect(pad, y, w - pad, y + mlo_h);
        draw_card(rt, mlo_rect, theme);

        let mlo_header = if state.wifi.is_mlo && state.wifi.mlo_links.len() > 1 {
            format!("{} ({})", s.mlo_links_label, state.wifi.mlo_links.len())
        } else if !state.wifi.security.is_empty() {
            format!("{} · {}", state.wifi.radio_standard, state.wifi.security)
        } else {
            state.wifi.radio_standard.clone()
        };
        draw_text(
            rt,
            &mlo_header,
            &self.formats.small_bold,
            rect(mlo_rect.left + 12.0, mlo_rect.top + 6.0, mlo_rect.right - 150.0, mlo_rect.top + 24.0),
            theme.text_secondary,
        );
        if state.wifi.connected {
            let mut rf_summary = Vec::new();
            if let Some(util) = state.rf.airtime_util_pct {
                rf_summary.push(format!("{}: {:.0}%", s.airtime_label, util));
            }
            if state.rf.bss_available {
                rf_summary.push(format!("CCI:{}", state.rf.cci_count));
            } else {
                rf_summary.push("CCI:-".to_string());
            }
            draw_text(
                rt,
                &rf_summary.join(" · "),
                &self.formats.small_right,
                rect(mlo_rect.right - 156.0, mlo_rect.top + 6.0, mlo_rect.right - 12.0, mlo_rect.top + 24.0),
                theme.text_muted,
            );
        }

        let mut ly = mlo_rect.top + 26.0;
        if !state.wifi.mlo_links.is_empty() {
            for link in state.wifi.mlo_links.iter().take(3) {
                let col = rssi_color(link.rssi_dbm, true, theme);
                let bw_txt = if link.bandwidth_mhz > 0 {
                    format!("{} {}", link.bandwidth_mhz, s.mhz_short)
                } else {
                    "-".to_string()
                };
                let left_txt = format!(
                    "{}  {} {}  {}",
                    link.band.short_label(),
                    s.ch_short,
                    link.channel,
                    bw_txt
                );
                draw_text(
                    rt,
                    &left_txt,
                    &self.formats.small,
                    rect(mlo_rect.left + 12.0, ly, mlo_rect.left + 210.0, ly + 20.0),
                    theme.text_primary,
                );
                let rssi_txt = format!("{} {}", link.rssi_dbm, s.dbm_short);
                draw_text(
                    rt,
                    &rssi_txt,
                    &self.formats.small_right,
                    rect(mlo_rect.left + 210.0, ly, mlo_rect.left + 278.0, ly + 20.0),
                    col,
                );
                let bar = rect(mlo_rect.left + 286.0, ly + 7.0, mlo_rect.right - 12.0, ly + 13.0);
                fill_rounded(rt, bar, 3.0, theme.pill_bg);
                let frac = ((link.rssi_dbm + 95) as f32 / 55.0).clamp(0.06, 1.0);
                fill_rounded(
                    rt,
                    rect(bar.left, bar.top, bar.left + (bar.right - bar.left) * frac, bar.bottom),
                    3.0,
                    col,
                );
                ly += 22.0;
            }
        } else {
            let col = rssi_color(state.wifi.rssi_dbm, state.wifi.connected, theme);
            let bw_txt = if state.wifi.bandwidth_mhz > 0 {
                let pfx = if state.wifi.bandwidth_estimated { s.estimated_prefix } else { "" };
                format!("{}{} {}", pfx, state.wifi.bandwidth_mhz, s.mhz_short)
            } else {
                "-".to_string()
            };
            let left_txt = if state.wifi.connected {
                format!(
                    "{}  {} {}  {}",
                    state.wifi.band.short_label(),
                    s.ch_short,
                    state.wifi.channel,
                    bw_txt
                )
            } else {
                s.status_disconnected.to_string()
            };
            draw_text(
                rt,
                &left_txt,
                &self.formats.small,
                rect(mlo_rect.left + 12.0, ly, mlo_rect.left + 210.0, ly + 20.0),
                theme.text_primary,
            );
            if state.wifi.connected {
                let rssi_txt = format!("{} {}", state.wifi.rssi_dbm, s.dbm_short);
                draw_text(
                    rt,
                    &rssi_txt,
                    &self.formats.small_right,
                    rect(mlo_rect.left + 210.0, ly, mlo_rect.left + 278.0, ly + 20.0),
                    col,
                );
                let bar = rect(mlo_rect.left + 286.0, ly + 7.0, mlo_rect.right - 12.0, ly + 13.0);
                fill_rounded(rt, bar, 3.0, theme.pill_bg);
                let frac = ((state.wifi.rssi_dbm + 95) as f32 / 55.0).clamp(0.06, 1.0);
                fill_rounded(
                    rt,
                    rect(bar.left, bar.top, bar.left + (bar.right - bar.left) * frac, bar.bottom),
                    3.0,
                    col,
                );
            }
        }

        y += mlo_h + 10.0;

        // 4. Latency & Jitter Live Sparkline Card (fills remaining vertical space!)
        let chart_card = rect(pad, y, w - pad, (bottom - 4.0).max(y + 118.0).min(bottom));
        draw_card(rt, chart_card, theme);

        // Card header: title + Bufferbloat grade pill + live Router / ISP / WAN legend
        draw_text(
            rt,
            s.latency_title,
            &self.formats.small_bold,
            rect(chart_card.left + 12.0, chart_card.top + 8.0, chart_card.left + 145.0, chart_card.top + 26.0),
            theme.text_secondary,
        );

        let bloat = &state.ping.bufferbloat;
        if bloat.grade != BufferbloatGrade::None {
            let b_col = match bloat.grade {
                BufferbloatGrade::APlus | BufferbloatGrade::A => theme.green,
                BufferbloatGrade::B => theme.cyan,
                BufferbloatGrade::C => theme.amber,
                BufferbloatGrade::D | BufferbloatGrade::F => theme.red,
                BufferbloatGrade::None => theme.text_muted,
            };
            let b_rect = rect(chart_card.left + 146.0, chart_card.top + 8.0, chart_card.left + 216.0, chart_card.top + 25.0);
            fill_rounded(rt, b_rect, 4.0, with_alpha(b_col, 0.16));
            draw_text(
                rt,
                &format!("{}: {}", s.bloat_label, bloat.grade.label()),
                &self.formats.small_center,
                b_rect,
                b_col,
            );
        }

        let gw_now = state
            .ping
            .gateway
            .current_ms
            .map(|v| format!("{:.1}{}", v, s.ms_short))
            .unwrap_or_else(|| "-".to_string());
        let wan_now = state
            .ping
            .wan
            .current_ms
            .map(|v| format!("{:.1}{}", v, s.ms_short))
            .unwrap_or_else(|| "-".to_string());

        let leg_wan = format!("● {} {}", s.internet_label, wan_now);
        let leg_gw = format!("● {} {}", s.router_label, gw_now);
        draw_text(
            rt,
            &leg_wan,
            &self.formats.small_right,
            rect(chart_card.right - 92.0, chart_card.top + 8.0, chart_card.right - 10.0, chart_card.top + 26.0),
            theme.accent_light,
        );
        draw_text(
            rt,
            &leg_gw,
            &self.formats.small_right,
            rect(chart_card.right - 186.0, chart_card.top + 8.0, chart_card.right - 94.0, chart_card.top + 26.0),
            theme.cyan,
        );

        // Graph plotting area
        let plot = rect(
            chart_card.left + 12.0,
            chart_card.top + 32.0,
            chart_card.right - 12.0,
            chart_card.bottom - 44.0,
        );
        ui.chart_rect = Some(plot);
        self.draw_latency_chart(rt, plot, state, cfg, theme, ui);

        // Stats footer inside latency card (Router row + ISP/WAN row)
        let gw = &state.ping.gateway;
        let hop = &state.ping.isp_hop;
        let wan = &state.ping.wan;
        let gw_line = format!(
            "{} ({}): {} {:.1}{} · {} {:.1}{} · {} {:.1}{} · {} {}",
            s.router_label,
            if gw.target_ip.is_empty() { "-" } else { &gw.target_ip },
            s.avg_label,
            gw.avg_ms,
            s.ms_short,
            s.jitter_label,
            gw.jitter_ms,
            s.ms_short,
            s.p95_label,
            gw.p95_ms,
            s.ms_short,
            s.spikes_label,
            gw.spike_count,
        );
        let hop_part = if !hop.target_ip.is_empty() && hop.sent > 0 {
            format!("{} {:.1}{} · ", s.isp_hop_label, hop.avg_ms, s.ms_short)
        } else {
            String::new()
        };
        let wan_line = format!(
            "{}{} ({}): {} {:.1}{} · {} {:.1}{} · {} {:.1}%",
            hop_part,
            s.internet_label,
            if wan.target_ip.is_empty() { &cfg.wan_target } else { &wan.target_ip },
            s.avg_label,
            wan.avg_ms,
            s.ms_short,
            s.jitter_label,
            wan.jitter_ms,
            s.ms_short,
            s.loss_label,
            wan.loss_pct,
        );
        draw_text(
            rt,
            &gw_line,
            &self.formats.small,
            rect(chart_card.left + 12.0, chart_card.bottom - 40.0, chart_card.right - 10.0, chart_card.bottom - 22.0),
            theme.text_primary,
        );
        draw_text(
            rt,
            &wan_line,
            &self.formats.small,
            rect(chart_card.left + 12.0, chart_card.bottom - 22.0, chart_card.right - 10.0, chart_card.bottom - 5.0),
            theme.text_secondary,
        );
    }

    fn draw_latency_chart(
        &self,
        rt: &ID2D1HwndRenderTarget,
        plot: D2D_RECT_F,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &UiState,
    ) {
        let s = tr(cfg.language);
        let pw = (plot.right - plot.left).max(10.0);
        let ph = (plot.bottom - plot.top).max(10.0);

        // Plot container background
        fill_rounded(rt, plot, 6.0, with_alpha(theme.pill_bg, 0.5));

        let hist = &state.ping.history;
        let max_val = hist
            .iter()
            .flat_map(|p| [p.gateway_ms, p.wan_ms])
            .flatten()
            .fold(20.0_f32, f32::max);
        let y_ceil = (max_val * 1.18).max(20.0).ceil();

        // Subtle horizontal gridlines (0%, 50%, 100%)
        for frac in [0.25_f32, 0.5, 0.75] {
            let gy = plot.top + ph * frac;
            draw_line(rt, plot.left + 4.0, gy, plot.right - 4.0, gy, theme.divider, 1.0);
        }
        draw_text(
            rt,
            &format!("{:.0}{}", y_ceil, s.ms_short),
            &self.formats.small,
            rect(plot.left + 6.0, plot.top + 2.0, plot.left + 60.0, plot.top + 16.0),
            theme.text_muted,
        );

        let n = hist.len();
        if n < 2 {
            draw_text(
                rt,
                s.verdict_measuring,
                &self.formats.small_center,
                plot,
                theme.text_muted,
            );
            return;
        }

        let map_x = |idx: usize| -> f32 {
            let denom = (crate::model::PING_HISTORY_CAP - 1) as f32;
            let offset = crate::model::PING_HISTORY_CAP.saturating_sub(n);
            plot.left + 4.0 + ((offset + idx) as f32 / denom) * (pw - 8.0)
        };
        let map_y = |ms: f32| -> f32 {
            let ratio = (ms / y_ceil).clamp(0.0, 1.0);
            plot.bottom - 4.0 - ratio * (ph - 10.0)
        };

        // Draw ISP Hop 2 series (subtle violet/amber dashed-feel line when discovered)
        let mut prev_hop: Option<(f32, f32)> = None;
        for (i, sample) in hist.iter().enumerate() {
            if let Some(ms) = sample.isp_hop_ms {
                let x = map_x(i);
                let y = map_y(ms);
                if let Some((px, py)) = prev_hop {
                    draw_line(rt, px, py, x, y, with_alpha(theme.amber, 0.55), 1.1);
                }
                prev_hop = Some((x, y));
            } else {
                prev_hop = None;
            }
        }

        // Draw WAN series (subtle accent line)
        let mut prev_wan: Option<(f32, f32)> = None;
        for (i, sample) in hist.iter().enumerate() {
            if let Some(ms) = sample.wan_ms {
                let x = map_x(i);
                let y = map_y(ms);
                if let Some((px, py)) = prev_wan {
                    draw_line(rt, px, py, x, y, with_alpha(theme.accent_light, 0.8), 1.5);
                }
                if sample.wan_spike {
                    fill_circle(rt, x, y, 3.0, theme.amber);
                }
                prev_wan = Some((x, y));
            } else {
                prev_wan = None;
            }
        }

        // Draw Gateway / Wi-Fi series (crisp cyan line + spike dots)
        let mut prev_gw: Option<(f32, f32)> = None;
        for (i, sample) in hist.iter().enumerate() {
            if let Some(ms) = sample.gateway_ms {
                let x = map_x(i);
                let y = map_y(ms);
                if let Some((px, py)) = prev_gw {
                    draw_line(rt, px, py, x, y, theme.cyan, 2.0);
                }
                if sample.gw_spike {
                    fill_circle(rt, x, y, 5.5, with_alpha(theme.red, 0.28));
                    fill_circle(rt, x, y, 3.0, theme.red);
                }
                prev_gw = Some((x, y));
            } else {
                // Draw subtle red tick at bottom on dropped gateway packet
                let x = map_x(i);
                draw_line(rt, x, plot.bottom - 10.0, x, plot.bottom - 3.0, theme.red, 2.0);
                prev_gw = None;
            }
        }

        // Interactive mouse hover crosshair & tooltip readout
        if let Some((mx, my)) = ui.mouse_dip {
            if mx >= plot.left && mx <= plot.right && my >= plot.top && my <= plot.bottom {
                let denom = (crate::model::PING_HISTORY_CAP - 1) as f32;
                let offset = crate::model::PING_HISTORY_CAP.saturating_sub(n);
                let slot = (((mx - (plot.left + 4.0)) / (pw - 8.0)) * denom).round() as isize;
                let idx_i = slot - offset as isize;
                if idx_i >= 0 && (idx_i as usize) < n {
                    let idx = idx_i as usize;
                    let sample = hist[idx];
                    let sx = map_x(idx);
                    draw_line(rt, sx, plot.top + 2.0, sx, plot.bottom - 2.0, with_alpha(theme.text_primary, 0.35), 1.0);

                    if let Some(ms) = sample.gateway_ms {
                        fill_circle(rt, sx, map_y(ms), 3.5, theme.cyan);
                    }
                    if let Some(ms) = sample.wan_ms {
                        fill_circle(rt, sx, map_y(ms), 3.0, theme.accent_light);
                    }

                    let tip_txt = format!(
                        "{}: {} | {}: {}",
                        s.router_label,
                        sample.gateway_ms.map(|v| format!("{:.1}{}", v, s.ms_short)).unwrap_or_else(|| "LOSS".into()),
                        s.internet_label,
                        sample.wan_ms.map(|v| format!("{:.1}{}", v, s.ms_short)).unwrap_or_else(|| "LOSS".into()),
                    );
                    let tip_w = 196.0;
                    let tx = (sx - tip_w * 0.5).clamp(plot.left + 4.0, plot.right - tip_w - 4.0);
                    let tip_rect = rect(tx, plot.top + 3.0, tx + tip_w, plot.top + 22.0);
                    let bg = if theme.dark_apps {
                        rgba_u8(20, 20, 24, 0.92)
                    } else {
                        rgba_u8(255, 255, 255, 0.95)
                    };
                    fill_rounded(rt, tip_rect, 5.0, bg);
                    stroke_rounded(rt, tip_rect, 5.0, theme.card_border, 1.0);
                    draw_text(rt, &tip_txt, &self.formats.small_center, tip_rect, theme.text_primary);
                }
            }
        }
    }

    fn draw_rf_tab(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        top: f32,
        bottom: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;

        // 1. Antenna Alignment & Real-Time L2 Signal Card
        let ant_h = 148.0;
        let a_rect = rect(pad, top, w - pad, top + ant_h);
        draw_card(rt, a_rect, theme);

        draw_text(
            rt,
            s.antenna_title,
            &self.formats.section,
            rect(a_rect.left + 12.0, a_rect.top + 8.0, a_rect.right - 122.0, a_rect.top + 28.0),
            theme.text_primary,
        );

        let ant_btn = rect(a_rect.right - 114.0, a_rect.top + 7.0, a_rect.right - 10.0, a_rect.top + 29.0);
        let ant_bg = if state.antenna.active {
            with_alpha(theme.cyan, 0.28)
        } else if ui.hovered == Some(UiAction::ToggleAntennaMode) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, ant_btn, 6.0, ant_bg);
        if state.antenna.active {
            stroke_rounded(rt, ant_btn, 6.0, with_alpha(theme.cyan, 0.65), 1.0);
        }
        draw_text(
            rt,
            if state.antenna.active { s.antenna_stop } else { s.antenna_start },
            &self.formats.small_center,
            ant_btn,
            if state.antenna.active { theme.cyan } else { theme.text_primary },
        );
        ui.hits.push(HitRegion {
            rect: ant_btn,
            action: UiAction::ToggleAntennaMode,
        });

        // Large live RSSI + Peak Hold
        let rssi_col = rssi_color(state.wifi.rssi_dbm, state.wifi.connected, theme);
        let rssi_str = if state.wifi.connected {
            format!("{} {}", state.wifi.rssi_dbm, s.dbm_short)
        } else {
            "-".to_string()
        };
        draw_text(
            rt,
            &rssi_str,
            &self.formats.metric_lg,
            rect(a_rect.left + 12.0, a_rect.top + 34.0, a_rect.left + 150.0, a_rect.top + 64.0),
            rssi_col,
        );

        let peak_txt = if state.antenna.active && state.antenna.samples > 0 {
            format!(
                "{}: {} {}  (min {})",
                s.antenna_peak, state.antenna.peak_rssi_dbm, s.dbm_short, state.antenna.min_rssi_dbm
            )
        } else {
            format!("{}% · {}", state.wifi.signal_pct, state.wifi.radio_standard)
        };
        draw_text(
            rt,
            &peak_txt,
            &self.formats.small_right,
            rect(a_rect.left + 150.0, a_rect.top + 38.0, a_rect.right - 12.0, a_rect.top + 58.0),
            if state.antenna.active { theme.cyan } else { theme.text_secondary },
        );

        // Live wide RSSI bar with peak marker
        let bar = rect(a_rect.left + 12.0, a_rect.top + 68.0, a_rect.right - 12.0, a_rect.top + 76.0);
        fill_rounded(rt, bar, 4.0, theme.pill_bg);
        if state.wifi.connected {
            let frac = ((state.wifi.rssi_dbm + 95) as f32 / 55.0).clamp(0.04, 1.0);
            fill_rounded(
                rt,
                rect(bar.left, bar.top, bar.left + (bar.right - bar.left) * frac, bar.bottom),
                4.0,
                rssi_col,
            );
            if state.antenna.active && state.antenna.samples > 0 {
                let pfrac = ((state.antenna.peak_rssi_dbm + 95) as f32 / 55.0).clamp(0.04, 1.0);
                let px = bar.left + (bar.right - bar.left) * pfrac;
                draw_line(rt, px, bar.top - 2.0, px, bar.bottom + 2.0, theme.text_primary, 2.0);
            }
        }

        // 3 RF L2/L4 counters row: TX Retry %, FCS Err/s, TCP Retrans/s
        let m_y = a_rect.top + 86.0;
        let m_w = (a_rect.right - a_rect.left - 24.0) / 3.0;
        let retry_val = state
            .rf
            .tx_retry_pct
            .map(|r| format!("{:.1}%", r))
            .unwrap_or_else(|| "-".to_string());
        let retry_col = match state.rf.tx_retry_pct {
            Some(r) if r >= 12.0 => theme.red,
            Some(r) if r >= 3.0 => theme.amber,
            Some(_) => theme.green,
            None => theme.text_muted,
        };
        let fcs_val = format!("{}", state.rf.fcs_errors_per_sec);
        let tcp_val = format!("{}", state.rf.tcp_retrans_per_sec);

        let metrics = [
            (s.retry_rate_label, retry_val, retry_col),
            (s.fcs_label, fcs_val, if state.rf.fcs_errors_per_sec > 20 { theme.amber } else { theme.text_primary }),
            (s.tcp_retrans_label, tcp_val, if state.rf.tcp_retrans_per_sec > 5 { theme.amber } else { theme.text_primary }),
        ];
        for (i, (lbl, val, col)) in metrics.iter().enumerate() {
            let mx = a_rect.left + 12.0 + i as f32 * m_w;
            let mr = rect(mx, m_y, mx + m_w - 6.0, m_y + 38.0);
            fill_rounded(rt, mr, 6.0, theme.pill_bg);
            draw_text(rt, lbl, &self.formats.small, rect(mr.left + 8.0, mr.top + 3.0, mr.right - 6.0, mr.top + 18.0), theme.text_secondary);
            draw_text(rt, val, &self.formats.body_bold, rect(mr.left + 8.0, mr.top + 18.0, mr.right - 6.0, mr.bottom - 2.0), *col);
        }

        draw_text(
            rt,
            s.antenna_hint,
            &self.formats.small,
            rect(a_rect.left + 12.0, a_rect.bottom - 22.0, a_rect.right - 12.0, a_rect.bottom - 4.0),
            theme.text_muted,
        );

        // 2. Band & MLO Smart Advisor Card
        let adv_top = a_rect.bottom + 8.0;
        let adv_rect = rect(pad, adv_top, w - pad, adv_top + 112.0);
        draw_card(rt, adv_rect, theme);

        draw_text(
            rt,
            s.advisor_title,
            &self.formats.section,
            rect(adv_rect.left + 12.0, adv_rect.top + 7.0, adv_rect.right - 148.0, adv_rect.top + 27.0),
            theme.text_primary,
        );
        let prof_btn = rect(adv_rect.right - 140.0, adv_rect.top + 6.0, adv_rect.right - 10.0, adv_rect.top + 26.0);
        let prof_bg = if ui.hovered == Some(UiAction::CycleAdviceProfile) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, prof_btn, 5.0, prof_bg);
        draw_text(
            rt,
            advice_profile_label(cfg.language, cfg.advice_profile),
            &self.formats.small_center,
            prof_btn,
            theme.cyan,
        );
        ui.hits.push(HitRegion {
            rect: prof_btn,
            action: UiAction::CycleAdviceProfile,
        });

        let adv_col = match state.advisor.severity {
            BandAdvisorSeverity::Optimal => theme.green,
            BandAdvisorSeverity::Tip => theme.cyan,
            BandAdvisorSeverity::Warning => theme.amber,
        };
        let (adv_head, adv_hint) = band_advisor_text(cfg.language, state.advisor.headline);
        fill_circle(rt, adv_rect.left + 18.0, adv_rect.top + 40.0, 4.0, adv_col);
        draw_text(
            rt,
            adv_head,
            &self.formats.small_bold,
            rect(adv_rect.left + 28.0, adv_rect.top + 30.0, adv_rect.right - 12.0, adv_rect.top + 50.0),
            theme.text_primary,
        );
        draw_text(
            rt,
            adv_hint,
            &self.formats.wrap_small,
            rect(adv_rect.left + 12.0, adv_rect.top + 51.0, adv_rect.right - 12.0, adv_rect.bottom - 22.0),
            theme.text_secondary,
        );
        if !state.advisor.detail_context.is_empty() {
            draw_text(
                rt,
                &state.advisor.detail_context,
                &self.formats.small,
                rect(adv_rect.left + 12.0, adv_rect.bottom - 20.0, adv_rect.right - 12.0, adv_rect.bottom - 4.0),
                theme.text_muted,
            );
        }

        // 3. Channel Utilization (QBSS), Interference & Neighbor APs Card
        let c_top = adv_rect.bottom + 8.0;
        let c_rect = rect(pad, c_top, w - pad, bottom);
        draw_card(rt, c_rect, theme);

        draw_text(
            rt,
            s.neighbors_title,
            &self.formats.section,
            rect(c_rect.left + 12.0, c_rect.top + 8.0, c_rect.right - 96.0, c_rect.top + 28.0),
            theme.text_primary,
        );

        let ref_btn = rect(c_rect.right - 88.0, c_rect.top + 7.0, c_rect.right - 10.0, c_rect.top + 27.0);
        let ref_bg = if ui.hovered == Some(UiAction::RefreshBss) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, ref_btn, 5.0, ref_bg);
        draw_text(rt, s.bss_refresh_btn, &self.formats.small_center, ref_btn, theme.text_primary);
        ui.hits.push(HitRegion {
            rect: ref_btn,
            action: UiAction::RefreshBss,
        });

        let mut cy = c_rect.top + 34.0;

        // Airtime Busy (QBSS Load IE 11) + AP Clients
        let airtime_str = state
            .rf
            .airtime_util_pct
            .map(|u| format!("{:.0}%", u))
            .unwrap_or_else(|| "-".to_string());
        let clients_str = state
            .rf
            .ap_station_count
            .map(|c| format!("{} {}", s.clients_label, c))
            .unwrap_or_else(|| format!("{} -", s.clients_label));
        draw_text(
            rt,
            &format!("{}: {}", s.airtime_label, airtime_str),
            &self.formats.small_bold,
            rect(c_rect.left + 12.0, cy, c_rect.left + 190.0, cy + 18.0),
            theme.text_primary,
        );
        draw_text(
            rt,
            &clients_str,
            &self.formats.small_right,
            rect(c_rect.left + 190.0, cy, c_rect.right - 12.0, cy + 18.0),
            theme.text_secondary,
        );
        cy += 20.0;

        let u_bar = rect(c_rect.left + 12.0, cy, c_rect.right - 12.0, cy + 7.0);
        fill_rounded(rt, u_bar, 3.5, theme.pill_bg);
        if let Some(u) = state.rf.airtime_util_pct {
            let u_col = if u < 35.0 {
                theme.green
            } else if u < 65.0 {
                theme.amber
            } else {
                theme.red
            };
            let u_frac = (u / 100.0).clamp(0.03, 1.0);
            fill_rounded(
                rt,
                rect(u_bar.left, u_bar.top, u_bar.left + (u_bar.right - u_bar.left) * u_frac, u_bar.bottom),
                3.5,
                u_col,
            );
        }
        cy += 14.0;

        // Summary pills: CCI / ACI / Recommended Channel / 802.11kvr
        let (cci_txt, aci_txt, rec_txt, kvr_txt, cci_col, aci_col) = if state.rf.bss_available {
            (
                format!("{}: {}", s.cci_label, state.rf.cci_count),
                format!("{}: {}", s.aci_label, state.rf.aci_count),
                match state.rf.recommended_channel {
                    Some(ch) => format!("{}: {}", s.rec_channel_label, ch),
                    None => format!("{}: -", s.rec_channel_label),
                },
                format!(
                    "11{}{}{}",
                    if state.rf.ap_80211k { "k" } else { "-" },
                    if state.rf.ap_80211v { "v" } else { "-" },
                    if state.rf.ap_80211r { "r" } else { "-" },
                ),
                if state.rf.cci_count > 1 { theme.amber } else { theme.green },
                if state.rf.aci_count > 2 { theme.amber } else { theme.text_secondary },
            )
        } else {
            (
                format!("{}: -", s.cci_label),
                format!("{}: -", s.aci_label),
                format!("{}: -", s.rec_channel_label),
                "11---".to_string(),
                theme.text_muted,
                theme.text_muted,
            )
        };

        let pills = [
            (cci_txt, cci_col),
            (aci_txt, aci_col),
            (rec_txt, theme.cyan),
            (kvr_txt, theme.text_secondary),
        ];
        let pw = (c_rect.right - c_rect.left - 24.0 - 12.0) / 4.0;
        for (i, (txt, col)) in pills.iter().enumerate() {
            let px = c_rect.left + 12.0 + i as f32 * (pw + 4.0);
            let pr = rect(px, cy, px + pw, cy + 22.0);
            fill_rounded(rt, pr, 5.0, theme.pill_bg);
            draw_text(rt, txt, &self.formats.small_center, pr, *col);
        }
        cy += 30.0;

        // Top interfering neighbor APs
        if !state.rf.bss_available {
            fill_circle(rt, c_rect.left + 20.0, cy + 16.0, 4.0, theme.amber);
            draw_text(
                rt,
                s.bss_unavailable,
                &self.formats.wrap_small,
                rect(c_rect.left + 32.0, cy + 4.0, c_rect.right - 12.0, cy + 36.0),
                theme.text_secondary,
            );
        } else if state.rf.neighbors.is_empty() {
            fill_circle(rt, c_rect.left + 20.0, cy + 16.0, 4.0, theme.green);
            draw_text(
                rt,
                s.no_neighbors,
                &self.formats.small,
                rect(c_rect.left + 32.0, cy + 6.0, c_rect.right - 12.0, cy + 26.0),
                theme.text_secondary,
            );
        } else {
            for nb in &state.rf.neighbors {
                if cy + 24.0 > c_rect.bottom - 6.0 {
                    break;
                }
                let nr = rect(c_rect.left + 12.0, cy, c_rect.right - 12.0, cy + 23.0);
                fill_rounded(rt, nr, 5.0, theme.pill_bg);
                let tag = if nb.same_channel { "CCI" } else { "ACI" };
                let tag_col = if nb.same_channel { theme.red } else { theme.amber };
                draw_text(
                    rt,
                    tag,
                    &self.formats.small_bold,
                    rect(nr.left + 8.0, nr.top, nr.left + 38.0, nr.bottom),
                    tag_col,
                );
                draw_text(
                    rt,
                    &nb.ssid,
                    &self.formats.small,
                    rect(nr.left + 40.0, nr.top, nr.right - 135.0, nr.bottom),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    &format!("{} {} · {} {}", s.ch_short, nb.channel, nb.rssi_dbm, s.dbm_short),
                    &self.formats.small_right,
                    rect(nr.right - 135.0, nr.top, nr.right - 8.0, nr.bottom),
                    theme.text_secondary,
                );
                cy += 27.0;
            }
        }
    }

    fn draw_diagnostics(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        top: f32,
        bottom: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;
        let anomaly_h = 132.0;

        // 1. Lag Cause Detector Card + Black-Box CSV Export
        let a_rect = rect(pad, top, w - pad, top + anomaly_h);
        draw_card(rt, a_rect, theme);

        draw_text(
            rt,
            s.lag_detector_title,
            &self.formats.section,
            rect(a_rect.left + 12.0, a_rect.top + 8.0, a_rect.right - 150.0, a_rect.top + 28.0),
            theme.text_primary,
        );

        let exported = ui
            .exported_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let exp_btn = rect(a_rect.right - 144.0, a_rect.top + 7.0, a_rect.right - 74.0, a_rect.top + 27.0);
        let exp_bg = if exported {
            with_alpha(theme.green, 0.22)
        } else if ui.hovered == Some(UiAction::ExportSessionCsv) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, exp_btn, 5.0, exp_bg);
        draw_text(
            rt,
            if exported { s.exported_csv } else { s.export_csv },
            &self.formats.small_center,
            exp_btn,
            if exported { theme.green } else { theme.cyan },
        );
        ui.hits.push(HitRegion {
            rect: exp_btn,
            action: UiAction::ExportSessionCsv,
        });

        let clr_btn = rect(a_rect.right - 68.0, a_rect.top + 7.0, a_rect.right - 10.0, a_rect.top + 27.0);
        let clr_bg = if ui.hovered == Some(UiAction::ClearAnomalies) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, clr_btn, 5.0, clr_bg);
        draw_text(rt, s.clear_log, &self.formats.small_center, clr_btn, theme.text_secondary);
        ui.hits.push(HitRegion {
            rect: clr_btn,
            action: UiAction::ClearAnomalies,
        });

        if state.anomalies.is_empty() {
            fill_circle(rt, a_rect.left + 20.0, a_rect.top + 56.0, 5.0, theme.green);
            draw_text(
                rt,
                s.no_anomalies,
                &self.formats.body,
                rect(a_rect.left + 32.0, a_rect.top + 44.0, a_rect.right - 12.0, a_rect.top + 72.0),
                theme.text_secondary,
            );
        } else {
            let mut ay = a_rect.top + 33.0;
            for ev in state.anomalies.iter().take(2) {
                if ay + 42.0 > a_rect.bottom - 4.0 {
                    break;
                }
                let sev_col = match ev.severity {
                    AnomalySeverity::Critical => theme.red,
                    AnomalySeverity::Warning => theme.amber,
                    AnomalySeverity::Info => theme.cyan,
                };
                fill_circle(rt, a_rect.left + 17.0, ay + 9.0, 3.8, sev_col);

                let title = anomaly_title(cfg.language, ev.kind);
                let head = if ev.count > 1 {
                    format!("{} (×{})", title, ev.count)
                } else {
                    title.to_string()
                };
                draw_text(
                    rt,
                    &head,
                    &self.formats.small_bold,
                    rect(a_rect.left + 28.0, ay, a_rect.right - 66.0, ay + 17.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    &ev.timestamp,
                    &self.formats.small_right,
                    rect(a_rect.right - 64.0, ay, a_rect.right - 12.0, ay + 17.0),
                    theme.text_muted,
                );

                let hint = anomaly_hint(cfg.language, ev.kind);
                let detail = localize_anomaly_detail(cfg.language, &ev.detail);
                let sub = if !hint.is_empty() && ev.severity != AnomalySeverity::Info {
                    format!("{} — {}", detail, hint)
                } else {
                    detail
                };
                draw_text(
                    rt,
                    &sub,
                    &self.formats.wrap_small,
                    rect(a_rect.left + 28.0, ay + 16.0, a_rect.right - 12.0, ay + 44.0),
                    theme.text_secondary,
                );
                ay += 44.0;
            }
        }

        // 2. On-Demand DNS & Path MTU Test Card
        let np_top = a_rect.bottom + 8.0;
        let np_rect = rect(pad, np_top, w - pad, np_top + 58.0);
        draw_card(rt, np_rect, theme);

        draw_text(
            rt,
            s.netprobe_title,
            &self.formats.section,
            rect(np_rect.left + 12.0, np_rect.top + 6.0, np_rect.right - 104.0, np_rect.top + 26.0),
            theme.text_primary,
        );
        let probe_btn = rect(np_rect.right - 96.0, np_rect.top + 6.0, np_rect.right - 10.0, np_rect.top + 26.0);
        let probe_bg = if state.net_probe.running {
            with_alpha(theme.cyan, 0.22)
        } else if ui.hovered == Some(UiAction::RunNetProbe) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, probe_btn, 5.0, probe_bg);
        draw_text(
            rt,
            if state.net_probe.running { s.netprobe_running } else { s.netprobe_run },
            &self.formats.small_center,
            probe_btn,
            if state.net_probe.running { theme.cyan } else { theme.text_primary },
        );
        ui.hits.push(HitRegion {
            rect: probe_btn,
            action: UiAction::RunNetProbe,
        });

        let np_row_y = np_rect.top + 31.0;
        if state.net_probe.completed_epoch == 0 {
            draw_text(
                rt,
                s.netprobe_idle,
                &self.formats.small,
                rect(np_rect.left + 12.0, np_row_y, np_rect.right - 12.0, np_rect.bottom - 5.0),
                theme.text_muted,
            );
        } else {
            let sys_txt = format!(
                "{}: {}",
                s.netprobe_sys_dns,
                state.net_probe.system_dns_ms.map(|v| format!("{:.0}{}", v, s.ms_short)).unwrap_or_else(|| "-".into())
            );
            let cf_txt = format!(
                "1.1.1.1: {}",
                state.net_probe.cloudflare_dns_ms.map(|v| format!("{:.0}{}", v, s.ms_short)).unwrap_or_else(|| "-".into())
            );
            let gg_txt = format!(
                "8.8.8.8: {}",
                state.net_probe.google_dns_ms.map(|v| format!("{:.0}{}", v, s.ms_short)).unwrap_or_else(|| "-".into())
            );
            let mtu_txt = format!(
                "{}: {}",
                s.netprobe_mtu,
                state.net_probe.path_mtu.map(|m| m.to_string()).unwrap_or_else(|| "-".into())
            );
            let mtu_col = match state.net_probe.path_mtu {
                Some(1500) => theme.green,
                Some(_) => theme.amber,
                None => theme.text_muted,
            };
            let dns_col = |v: Option<f32>| match v {
                Some(ms) if ms <= 25.0 => theme.green,
                Some(ms) if ms <= 60.0 => theme.amber,
                Some(_) => theme.red,
                None => theme.text_muted,
            };
            let cells = [
                (sys_txt, dns_col(state.net_probe.system_dns_ms)),
                (cf_txt, dns_col(state.net_probe.cloudflare_dns_ms)),
                (gg_txt, dns_col(state.net_probe.google_dns_ms)),
                (mtu_txt, mtu_col),
            ];
            let cw = (np_rect.right - np_rect.left - 24.0 - 12.0) / 4.0;
            for (i, (txt, col)) in cells.iter().enumerate() {
                let cx = np_rect.left + 12.0 + i as f32 * (cw + 4.0);
                let cr = rect(cx, np_row_y, cx + cw, np_rect.bottom - 6.0);
                fill_rounded(rt, cr, 5.0, theme.pill_bg);
                draw_text(rt, txt, &self.formats.small_center, cr, *col);
            }
        }

        // 3. Adapter Health Audit & Full Device Manager Parameters Card
        let audit_top = np_rect.bottom + 8.0;
        let u_rect = rect(pad, audit_top, w - pad, bottom);
        draw_card(rt, u_rect, theme);

        let title_str = if ui.show_device_params {
            s.adapter_params_title.to_string()
        } else {
            s.audit_title.to_string()
        };
        let title_right = if ui.show_device_params {
            u_rect.right - 236.0
        } else {
            u_rect.right - 216.0
        };
        draw_text(
            rt,
            &title_str,
            &self.formats.section,
            rect(u_rect.left + 12.0, u_rect.top + 8.0, title_right, u_rect.top + 28.0),
            theme.text_primary,
        );

        let (subview_btn, props_btn) = if ui.show_device_params {
            (
                rect(u_rect.right - 232.0, u_rect.top + 7.0, u_rect.right - 166.0, u_rect.top + 27.0),
                rect(u_rect.right - 162.0, u_rect.top + 7.0, u_rect.right - 98.0, u_rect.top + 27.0),
            )
        } else {
            (
                rect(u_rect.right - 214.0, u_rect.top + 7.0, u_rect.right - 146.0, u_rect.top + 27.0),
                rect(u_rect.right - 142.0, u_rect.top + 7.0, u_rect.right - 78.0, u_rect.top + 27.0),
            )
        };
        let props_bg = if ui.hovered == Some(UiAction::OpenAdapterProperties) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, props_btn, 5.0, props_bg);
        draw_text(rt, s.adapter_props_btn, &self.formats.small_center, props_btn, theme.text_primary);
        ui.hits.push(HitRegion {
            rect: props_btn,
            action: UiAction::OpenAdapterProperties,
        });

        let subview_bg = if ui.show_device_params {
            with_alpha(theme.cyan, 0.22)
        } else if ui.hovered == Some(UiAction::ToggleAuditSubView) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, subview_btn, 5.0, subview_bg);
        draw_text(
            rt,
            if ui.show_device_params { s.audit_summary_btn } else { s.audit_params_btn },
            &self.formats.small_center,
            subview_btn,
            if ui.show_device_params { theme.cyan } else { theme.text_primary },
        );
        ui.hits.push(HitRegion {
            rect: subview_btn,
            action: UiAction::ToggleAuditSubView,
        });

        let tip_box = rect(u_rect.left + 10.0, u_rect.bottom - 84.0, u_rect.right - 10.0, u_rect.bottom - 6.0);

        if ui.show_device_params {
            let params = &state.driver_profile.params;
            let page_size = 8usize;
            let total_pages = (params.len().max(1) + page_size - 1) / page_size;
            let page = ui.params_page.min(total_pages - 1);

            let prev_btn = rect(u_rect.right - 94.0, u_rect.top + 7.0, u_rect.right - 72.0, u_rect.top + 27.0);
            let page_lbl = rect(u_rect.right - 72.0, u_rect.top + 7.0, u_rect.right - 34.0, u_rect.top + 27.0);
            let next_btn = rect(u_rect.right - 34.0, u_rect.top + 7.0, u_rect.right - 10.0, u_rect.top + 27.0);
            let prev_bg = if ui.hovered == Some(UiAction::ParamsPagePrev) { theme.card_bg_hover } else { theme.pill_bg };
            let next_bg = if ui.hovered == Some(UiAction::ParamsPageNext) { theme.card_bg_hover } else { theme.pill_bg };
            fill_rounded(rt, prev_btn, 5.0, prev_bg);
            fill_rounded(rt, next_btn, 5.0, next_bg);
            draw_text(rt, "<", &self.formats.small_center, prev_btn, theme.text_primary);
            draw_text(rt, &format!("{}/{}", page + 1, total_pages), &self.formats.small_center, page_lbl, theme.text_secondary);
            draw_text(rt, ">", &self.formats.small_center, next_btn, theme.text_primary);
            ui.hits.push(HitRegion { rect: prev_btn, action: UiAction::ParamsPagePrev });
            ui.hits.push(HitRegion { rect: next_btn, action: UiAction::ParamsPageNext });

            let mut py = u_rect.top + 33.0;

            for (offset, p) in params.iter().skip(page * page_size).take(page_size).enumerate() {
                let global_idx = page * page_size + offset;
                if py + 20.0 > tip_box.top - 4.0 {
                    break;
                }
                let row_rect = rect(u_rect.left + 8.0, py, u_rect.right - 8.0, py + 20.0);
                let is_row_hover = ui.hovered == Some(UiAction::HoverParamRow(global_idx));
                if is_row_hover {
                    fill_rounded(rt, row_rect, 4.0, theme.card_bg_hover);
                    fill_rounded(rt, rect(row_rect.left + 2.0, row_rect.top + 3.0, row_rect.left + 4.5, row_rect.bottom - 3.0), 1.5, theme.accent_light);
                }

                let (status_txt, status_col) = match p.status {
                    AuditStatus::Pass => (s.audit_pass, theme.green),
                    AuditStatus::Warn => (s.audit_warn, theme.amber),
                    AuditStatus::Issue => (s.audit_issue, theme.red),
                    AuditStatus::Unknown => (s.audit_na, theme.text_muted),
                };
                draw_text(
                    rt,
                    &p.display_name,
                    &self.formats.small,
                    rect(u_rect.left + 14.0, py, u_rect.left + 220.0, py + 20.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    &localize_audit_value(cfg.language, &p.display_value),
                    &self.formats.small_right,
                    rect(u_rect.left + 220.0, py, u_rect.right - 86.0, py + 20.0),
                    theme.text_secondary,
                );
                let badge = rect(u_rect.right - 82.0, py + 1.5, u_rect.right - 10.0, py + 18.5);
                fill_rounded(rt, badge, 4.0, with_alpha(status_col, 0.16));
                draw_text(rt, status_txt, &self.formats.small_center, badge, status_col);
                ui.hits.push(HitRegion {
                    rect: row_rect,
                    action: UiAction::HoverParamRow(global_idx),
                });
                py += 21.5;
            }

            // Dynamic Hover Explanation Box
            let hovered_param = match ui.hovered {
                Some(UiAction::HoverParamRow(idx)) => params.get(idx),
                _ => None,
            };
            if let Some(hp) = hovered_param {
                let (hcol, hbg) = match hp.status {
                    AuditStatus::Issue => (theme.red, with_alpha(theme.red, 0.12)),
                    AuditStatus::Warn => (theme.amber, with_alpha(theme.amber, 0.12)),
                    AuditStatus::Pass => (theme.green, with_alpha(theme.green, 0.10)),
                    AuditStatus::Unknown => (theme.cyan, theme.pill_bg),
                };
                fill_rounded(rt, tip_box, 6.0, hbg);
                fill_circle(rt, tip_box.left + 12.0, tip_box.top + 11.0, 3.5, hcol);
                draw_text(
                    rt,
                    &format!(
                        "{} = {}",
                        hp.display_name,
                        localize_audit_value(cfg.language, &hp.display_value)
                    ),
                    &self.formats.small_bold,
                    rect(tip_box.left + 21.0, tip_box.top + 3.0, tip_box.right - 134.0, tip_box.top + 19.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    s.param_click_hint,
                    &self.formats.small_right,
                    rect(tip_box.right - 132.0, tip_box.top + 3.0, tip_box.right - 8.0, tip_box.top + 19.0),
                    theme.cyan,
                );
                draw_text(
                    rt,
                    param_hover_help(cfg.language, &hp.reg_key, hp.advice),
                    &self.formats.wrap_small,
                    rect(tip_box.left + 10.0, tip_box.top + 20.0, tip_box.right - 8.0, tip_box.bottom - 4.0),
                    theme.text_secondary,
                );
            } else {
                let first_warn = params
                    .iter()
                    .find(|p| p.status == AuditStatus::Issue && p.advice != ParamAdviceKind::None)
                    .or_else(|| params.iter().find(|p| p.status == AuditStatus::Warn && p.advice != ParamAdviceKind::None));
                fill_rounded(
                    rt,
                    tip_box,
                    6.0,
                    if first_warn.is_some() { with_alpha(theme.amber, 0.12) } else { with_alpha(theme.green, 0.10) },
                );
                let head_txt = first_warn
                    .map(|p| p.display_name.as_str())
                    .unwrap_or(s.audit_title);
                let body_txt = first_warn
                    .map(|p| param_advice_tip(cfg.language, p.advice))
                    .unwrap_or(s.hover_row_hint);
                draw_text(
                    rt,
                    head_txt,
                    &self.formats.small_bold,
                    rect(tip_box.left + 10.0, tip_box.top + 3.0, tip_box.right - 138.0, tip_box.top + 19.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    s.hover_row_short,
                    &self.formats.small_right,
                    rect(tip_box.right - 134.0, tip_box.top + 3.0, tip_box.right - 8.0, tip_box.top + 19.0),
                    theme.text_muted,
                );
                draw_text(
                    rt,
                    body_txt,
                    &self.formats.wrap_small,
                    rect(tip_box.left + 10.0, tip_box.top + 20.0, tip_box.right - 8.0, tip_box.bottom - 4.0),
                    theme.text_secondary,
                );
            }
        } else {
            let rescan_btn = rect(u_rect.right - 74.0, u_rect.top + 7.0, u_rect.right - 10.0, u_rect.top + 27.0);
            let refreshed = ui
                .audit_refreshed_until
                .map(|t| Instant::now() < t)
                .unwrap_or(false);
            let rescan_bg = if refreshed {
                with_alpha(theme.green, 0.22)
            } else if ui.hovered == Some(UiAction::RerunAudit) {
                theme.card_bg_hover
            } else {
                theme.pill_bg
            };
            fill_rounded(rt, rescan_btn, 5.0, rescan_bg);
            draw_text(
                rt,
                if refreshed { s.audit_refreshed } else { s.audit_rerun },
                &self.formats.small_center,
                rescan_btn,
                if refreshed { theme.green } else { theme.text_primary },
            );
            ui.hits.push(HitRegion {
                rect: rescan_btn,
                action: UiAction::RerunAudit,
            });

            let mut uy = u_rect.top + 33.0;
            let mut first_warn: Option<&crate::model::AuditCheck> = None;

            for (idx, check) in state.audit_checks.iter().enumerate() {
                if uy + 17.0 > tip_box.top - 4.0 {
                    break;
                }
                let row_rect = rect(u_rect.left + 8.0, uy, u_rect.right - 8.0, uy + 17.0);
                let is_row_hover = ui.hovered == Some(UiAction::HoverAuditRow(idx));
                if is_row_hover {
                    fill_rounded(rt, row_rect, 4.0, theme.card_bg_hover);
                    fill_rounded(rt, rect(row_rect.left + 2.0, row_rect.top + 2.0, row_rect.left + 4.5, row_rect.bottom - 2.0), 1.5, theme.accent_light);
                }

                let (label, _) = audit_strings(cfg.language, check.id);
                let (status_txt, status_col) = match check.status {
                    AuditStatus::Pass => (s.audit_pass, theme.green),
                    AuditStatus::Warn => {
                        if first_warn.is_none() {
                            first_warn = Some(check);
                        }
                        (s.audit_warn, theme.amber)
                    }
                    AuditStatus::Issue => {
                        first_warn = Some(check);
                        (s.audit_issue, theme.red)
                    }
                    AuditStatus::Unknown => (s.audit_na, theme.text_muted),
                };

                draw_text(
                    rt,
                    label,
                    &self.formats.small,
                    rect(u_rect.left + 14.0, uy, u_rect.left + 190.0, uy + 17.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    &localize_audit_value(cfg.language, &check.value),
                    &self.formats.small_right,
                    rect(u_rect.left + 190.0, uy, u_rect.right - 86.0, uy + 17.0),
                    theme.text_secondary,
                );

                let badge = rect(u_rect.right - 82.0, uy + 1.0, u_rect.right - 10.0, uy + 16.0);
                fill_rounded(rt, badge, 4.0, with_alpha(status_col, 0.16));
                draw_text(rt, status_txt, &self.formats.small_center, badge, status_col);
                ui.hits.push(HitRegion {
                    rect: row_rect,
                    action: UiAction::HoverAuditRow(idx),
                });
                uy += 17.5;
            }

            let hovered_check = match ui.hovered {
                Some(UiAction::HoverAuditRow(idx)) => state.audit_checks.get(idx),
                _ => None,
            };
            if let Some(hc) = hovered_check {
                let (lbl, _) = audit_strings(cfg.language, hc.id);
                let (hcol, hbg) = match hc.status {
                    AuditStatus::Issue => (theme.red, with_alpha(theme.red, 0.12)),
                    AuditStatus::Warn => (theme.amber, with_alpha(theme.amber, 0.12)),
                    AuditStatus::Pass => (theme.green, with_alpha(theme.green, 0.10)),
                    AuditStatus::Unknown => (theme.cyan, theme.pill_bg),
                };
                fill_rounded(rt, tip_box, 6.0, hbg);
                fill_circle(rt, tip_box.left + 12.0, tip_box.top + 11.0, 3.5, hcol);
                draw_text(
                    rt,
                    &format!(
                        "{} ({})",
                        lbl,
                        localize_audit_value(cfg.language, &hc.value)
                    ),
                    &self.formats.small_bold,
                    rect(tip_box.left + 21.0, tip_box.top + 3.0, tip_box.right - 150.0, tip_box.top + 19.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    audit_click_hint(cfg.language, hc.id),
                    &self.formats.small_right,
                    rect(tip_box.right - 148.0, tip_box.top + 3.0, tip_box.right - 8.0, tip_box.top + 19.0),
                    theme.cyan,
                );
                draw_text(
                    rt,
                    audit_hover_help(cfg.language, hc.id),
                    &self.formats.wrap_small,
                    rect(tip_box.left + 10.0, tip_box.top + 20.0, tip_box.right - 8.0, tip_box.bottom - 4.0),
                    theme.text_secondary,
                );
            } else if let Some(fc) = first_warn {
                let (lbl, tip) = audit_strings(cfg.language, fc.id);
                fill_rounded(rt, tip_box, 6.0, with_alpha(theme.amber, 0.12));
                draw_text(
                    rt,
                    lbl,
                    &self.formats.small_bold,
                    rect(tip_box.left + 10.0, tip_box.top + 3.0, tip_box.right - 138.0, tip_box.top + 19.0),
                    theme.text_primary,
                );
                draw_text(
                    rt,
                    s.hover_row_short,
                    &self.formats.small_right,
                    rect(tip_box.right - 134.0, tip_box.top + 3.0, tip_box.right - 8.0, tip_box.top + 19.0),
                    theme.text_muted,
                );
                draw_text(
                    rt,
                    tip,
                    &self.formats.wrap_small,
                    rect(tip_box.left + 10.0, tip_box.top + 20.0, tip_box.right - 8.0, tip_box.bottom - 4.0),
                    theme.text_secondary,
                );
            } else {
                fill_rounded(rt, tip_box, 6.0, with_alpha(theme.green, 0.10));
                draw_text(
                    rt,
                    s.hover_row_hint,
                    &self.formats.wrap_small,
                    rect(tip_box.left + 10.0, tip_box.top + 10.0, tip_box.right - 8.0, tip_box.bottom - 4.0),
                    theme.text_secondary,
                );
            }
        }
    }

    fn draw_settings(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        top: f32,
        bottom: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;
        let mut y = top;

        // 1. Language Segmented Selector
        let r1 = rect(pad, y, w - pad, y + 32.0);
        draw_card(rt, r1, theme);
        draw_text(
            rt,
            s.setting_language,
            &self.formats.small_bold,
            rect(r1.left + 14.0, r1.top, r1.left + 185.0, r1.bottom),
            theme.text_primary,
        );
        let langs = [
            (Language::En, "EN"),
            (Language::Ru, "RU"),
            (Language::Zh, "中文"),
        ];
        let bw = 54.0;
        let start_x = r1.right - 12.0 - (bw * 3.0 + 8.0);
        for (i, (lang, lbl)) in langs.iter().enumerate() {
            let bx = start_x + i as f32 * (bw + 4.0);
            let br = rect(bx, r1.top + 5.0, bx + bw, r1.bottom - 5.0);
            let active = cfg.language == *lang;
            let hovered = ui.hovered == Some(UiAction::SetLanguage(*lang));
            let bg = if active {
                theme.accent
            } else if hovered {
                theme.card_bg_hover
            } else {
                theme.pill_bg
            };
            fill_rounded(rt, br, 6.0, bg);
            let fg = if active {
                rgba_u8(16, 16, 20, 1.0)
            } else {
                theme.text_primary
            };
            draw_text(rt, lbl, &self.formats.small_center, br, fg);
            ui.hits.push(HitRegion {
                rect: br,
                action: UiAction::SetLanguage(*lang),
            });
        }
        y += 36.0;

        // 2. Taskbar Widget Toggle
        y = self.draw_setting_toggle_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_taskbar_widget,
            cfg.taskbar_widget,
            UiAction::ToggleTaskbarWidget,
            theme,
            ui,
        );

        // 3. Taskbar Widget Mode
        let wmode_label = match cfg.widget_mode {
            TaskbarWidgetMode::Sparkline => s.widget_mode_sparkline,
            TaskbarWidgetMode::Compact => s.widget_mode_compact,
            TaskbarWidgetMode::Minimal => s.widget_mode_minimal,
        };
        y = self.draw_setting_button_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_widget_mode,
            wmode_label,
            UiAction::CycleWidgetMode,
            theme,
            ui,
        );

        // 4. System Tray Icon Toggle
        y = self.draw_setting_toggle_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_show_tray_icon,
            cfg.show_tray_icon,
            UiAction::ToggleTrayIcon,
            theme,
            ui,
        );

        // 5. Tray Icon Style
        let style_label = match cfg.tray_style {
            TrayIconStyle::SignalDot => s.tray_style_signal,
            TrayIconStyle::PingMs => s.tray_style_ping,
            TrayIconStyle::RssiDbm => s.tray_style_rssi,
        };
        y = self.draw_setting_button_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_tray_icon,
            style_label,
            UiAction::CycleTrayStyle,
            theme,
            ui,
        );

        // 6. Internet Ping Target
        let wan_name = WAN_PRESETS
            .iter()
            .find(|(ip, _)| *ip == cfg.wan_target)
            .map(|(ip, name)| format!("{} ({})", ip, name))
            .unwrap_or_else(|| cfg.wan_target.clone());
        y = self.draw_setting_button_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_wan_target,
            &wan_name,
            UiAction::CycleWanTarget,
            theme,
            ui,
        );

        // 7. Router Spike Threshold
        let thresh_txt = format!("{:.0} {}", cfg.gateway_spike_ms, s.ms_short);
        y = self.draw_setting_button_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_spike_threshold,
            &thresh_txt,
            UiAction::CycleSpikeThreshold,
            theme,
            ui,
        );

        // 8. Advice Profile
        y = self.draw_setting_button_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_advice_profile,
            advice_profile_label(cfg.language, cfg.advice_profile),
            UiAction::CycleAdviceProfile,
            theme,
            ui,
        );

        // 9. Auto-Gaming Mode on Fullscreen
        y = self.draw_setting_toggle_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_auto_gaming,
            cfg.auto_gaming_mode,
            UiAction::ToggleAutoGamingMode,
            theme,
            ui,
        );

        // 10. Start with Windows Toggle
        let auto = is_autostart_enabled();
        y = self.draw_setting_toggle_row(
            rt,
            pad,
            w - pad,
            y,
            s.setting_autostart,
            auto,
            UiAction::ToggleAutostart,
            theme,
            ui,
        );

        // 11. Hardware / Driver / About Info Card
        if y + 76.0 <= bottom {
            let info = rect(pad, y, w - pad, bottom);
            draw_card(rt, info, theme);
            let adapter = if state.wifi.adapter_name.is_empty() {
                "-".to_string()
            } else {
                state.wifi.adapter_name.clone()
            };
            let bssid = if state.wifi.bssid.is_empty() {
                "-".to_string()
            } else {
                state.wifi.bssid.clone()
            };
            let sec = if state.wifi.security.is_empty() {
                "-".to_string()
            } else {
                state.wifi.security.clone()
            };
            let drv = if !state.driver_profile.driver_version.is_empty() {
                format!("Driver v{} ({})", state.driver_profile.driver_version, state.driver_profile.driver_date)
            } else {
                String::new()
            };
            draw_text(
                rt,
                &adapter,
                &self.formats.wrap_small,
                rect(info.left + 12.0, info.top + 6.0, info.right - 84.0, info.top + 36.0),
                theme.text_primary,
            );
            let pbtn = rect(info.right - 76.0, info.top + 7.0, info.right - 10.0, info.top + 26.0);
            let pbg = if ui.hovered == Some(UiAction::OpenAdapterProperties) {
                theme.card_bg_hover
            } else {
                theme.pill_bg
            };
            fill_rounded(rt, pbtn, 5.0, pbg);
            draw_text(rt, s.adapter_props_btn, &self.formats.small_center, pbtn, theme.accent_light);
            ui.hits.push(HitRegion {
                rect: pbtn,
                action: UiAction::OpenAdapterProperties,
            });

            draw_text(
                rt,
                &format!("BSSID: {}   ·   {}", bssid, sec),
                &self.formats.small,
                rect(info.left + 12.0, info.top + 36.0, info.right - 12.0, info.top + 52.0),
                theme.text_secondary,
            );
            if !drv.is_empty() {
                draw_text(
                    rt,
                    &drv,
                    &self.formats.small,
                    rect(info.left + 12.0, info.top + 52.0, info.right - 12.0, info.top + 68.0),
                    theme.text_secondary,
                );
            }
            draw_text(
                rt,
                "AirPulse v0.3.0 · Pure Rust + Win32 Direct2D · MIT License",
                &self.formats.small,
                rect(info.left + 12.0, info.bottom - 24.0, info.right - 12.0, info.bottom - 6.0),
                theme.text_muted,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_setting_toggle_row(
        &self,
        rt: &ID2D1HwndRenderTarget,
        left: f32,
        right: f32,
        y: f32,
        label: &str,
        on: bool,
        action: UiAction,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) -> f32 {
        let r = rect(left, y, right, y + 30.0);
        let bg = if ui.hovered == Some(action) {
            theme.card_bg_hover
        } else {
            theme.card_bg
        };
        fill_rounded(rt, r, 7.0, bg);
        stroke_rounded(rt, r, 7.0, theme.card_border, 1.0);
        draw_text(
            rt,
            label,
            &self.formats.small_bold,
            rect(r.left + 14.0, r.top, r.right - 76.0, r.bottom),
            theme.text_primary,
        );
        draw_toggle_switch(rt, r.right - 54.0, r.top + 4.5, on, theme);
        ui.hits.push(HitRegion { rect: r, action });
        y + 34.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_setting_button_row(
        &self,
        rt: &ID2D1HwndRenderTarget,
        left: f32,
        right: f32,
        y: f32,
        label: &str,
        value: &str,
        action: UiAction,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) -> f32 {
        let r = rect(left, y, right, y + 30.0);
        let bg = if ui.hovered == Some(action) {
            theme.card_bg_hover
        } else {
            theme.card_bg
        };
        fill_rounded(rt, r, 7.0, bg);
        stroke_rounded(rt, r, 7.0, theme.card_border, 1.0);
        draw_text(
            rt,
            label,
            &self.formats.small_bold,
            rect(r.left + 14.0, r.top, r.left + 205.0, r.bottom),
            theme.text_primary,
        );
        let pill = rect(r.right - 168.0, r.top + 4.0, r.right - 12.0, r.bottom - 4.0);
        fill_rounded(rt, pill, 5.0, theme.pill_bg);
        draw_text(rt, value, &self.formats.small_center, pill, theme.accent_light);
        ui.hits.push(HitRegion { rect: r, action });
        y + 34.0
    }

    fn draw_footer(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        h: f32,
        state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;
        let fy = h - 52.0;

        draw_line(rt, 0.0, fy, w, fy, theme.divider, 1.0);

        // Gaming Mode Toggle Button (left)
        let gm_rect = rect(pad, fy + 9.0, w - pad - 122.0, h - 9.0);
        let gm_bg = if state.gaming_mode {
            with_alpha(theme.cyan, 0.20)
        } else if ui.hovered == Some(UiAction::ToggleGamingMode) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        let gm_border = if state.gaming_mode {
            with_alpha(theme.cyan, 0.55)
        } else {
            theme.card_border
        };
        fill_rounded(rt, gm_rect, 8.0, gm_bg);
        stroke_rounded(rt, gm_rect, 8.0, gm_border, 1.0);

        draw_toggle_switch(rt, gm_rect.left + 10.0, gm_rect.top + 6.0, state.gaming_mode, theme);
        let gm_txt = if state.gaming_mode_auto {
            format!("{} ({}) · {}", s.gaming_mode, s.gaming_auto_tag, s.bg_scan_paused)
        } else if state.gaming_mode {
            format!("{} · {}", s.gaming_mode, s.bg_scan_paused)
        } else {
            s.gaming_mode.to_string()
        };
        draw_text(
            rt,
            &gm_txt,
            &self.formats.small_bold,
            rect(gm_rect.left + 58.0, gm_rect.top, gm_rect.right - 8.0, gm_rect.bottom),
            if state.gaming_mode { theme.cyan } else { theme.text_primary },
        );
        ui.hits.push(HitRegion {
            rect: gm_rect,
            action: UiAction::ToggleGamingMode,
        });

        // Copy Report Button (right)
        let cp_rect = rect(w - pad - 114.0, fy + 9.0, w - pad, h - 9.0);
        let copied = ui
            .copied_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let cp_bg = if copied {
            with_alpha(theme.green, 0.22)
        } else if ui.hovered == Some(UiAction::CopyReport) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, cp_rect, 8.0, cp_bg);
        stroke_rounded(rt, cp_rect, 8.0, theme.card_border, 1.0);
        draw_text(
            rt,
            if copied { s.report_copied } else { s.copy_report },
            &self.formats.small_center,
            cp_rect,
            if copied { theme.green } else { theme.text_primary },
        );
        ui.hits.push(HitRegion {
            rect: cp_rect,
            action: UiAction::CopyReport,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_about_modal(
        &self,
        rt: &ID2D1HwndRenderTarget,
        w: f32,
        h: f32,
        _state: &TelemetryState,
        cfg: &AppConfig,
        theme: &Win11Theme,
        ui: &mut UiState,
    ) {
        let s = tr(cfg.language);
        let pad = 16.0;

        // 1. Header bar: Mini AirPulse logo + Title + v0.3.0 pill + Close button
        draw_mini_brand_logo(rt, pad, 15.0, 26.0);
        draw_text(
            rt,
            s.about_title,
            &self.formats.title,
            rect(pad + 34.0, 14.0, w - 166.0, 42.0),
            theme.text_primary,
        );
        let ver_pill = rect(w - 162.0, 17.0, w - 106.0, 39.0);
        fill_rounded(rt, ver_pill, 6.0, with_alpha(theme.cyan, 0.16));
        stroke_rounded(rt, ver_pill, 6.0, with_alpha(theme.cyan, 0.45), 1.0);
        draw_text(rt, "v0.3.0", &self.formats.small_center, ver_pill, theme.cyan);

        let close_btn = rect(w - 100.0, 16.0, w - pad, 40.0);
        let close_bg = if ui.hovered == Some(UiAction::CloseAbout) {
            theme.card_bg_hover
        } else {
            theme.pill_bg
        };
        fill_rounded(rt, close_btn, 6.0, close_bg);
        stroke_rounded(rt, close_btn, 6.0, theme.card_border, 1.0);
        draw_text(rt, s.about_close, &self.formats.small_center, close_btn, theme.text_primary);
        ui.hits.push(HitRegion {
            rect: close_btn,
            action: UiAction::CloseAbout,
        });

        // 2. Project Overview Card
        let desc_card = rect(pad, 50.0, w - pad, 150.0);
        draw_card(rt, desc_card, theme);
        draw_text(
            rt,
            s.about_subtitle,
            &self.formats.small_bold,
            rect(desc_card.left + 12.0, desc_card.top + 8.0, desc_card.right - 12.0, desc_card.top + 26.0),
            theme.cyan,
        );
        draw_text(
            rt,
            s.about_desc,
            &self.formats.wrap_small,
            rect(desc_card.left + 12.0, desc_card.top + 28.0, desc_card.right - 12.0, desc_card.bottom - 24.0),
            theme.text_secondary,
        );
        draw_text(
            rt,
            "MIT License  ·  Author: Gumko  ·  github.com/Gumko/airpulse",
            &self.formats.small,
            rect(desc_card.left + 12.0, desc_card.bottom - 22.0, desc_card.right - 12.0, desc_card.bottom - 4.0),
            theme.text_muted,
        );

        // 3. GitHub Links & Sanitized Debug Report Card
        let links_card = rect(pad, 158.0, w - pad, 274.0);
        draw_card(rt, links_card, theme);

        let half_w = (links_card.right - links_card.left - 30.0) * 0.5;
        let rx0 = links_card.left + 12.0;
        let rx1 = rx0 + half_w + 6.0;

        let sanitized_copied = ui
            .sanitized_copied_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);

        let action_btns = [
            (rect(rx0, links_card.top + 10.0, rx0 + half_w, links_card.top + 38.0), s.about_github_btn, UiAction::OpenGithubRepo, false),
            (rect(rx1, links_card.top + 10.0, rx1 + half_w, links_card.top + 38.0), s.about_releases_btn, UiAction::OpenGithubReleases, false),
            (
                rect(rx0, links_card.top + 44.0, rx0 + half_w, links_card.top + 72.0),
                if sanitized_copied { s.about_copied_btn } else { s.about_debug_btn },
                UiAction::CopySanitizedReport,
                sanitized_copied,
            ),
            (rect(rx1, links_card.top + 44.0, rx1 + half_w, links_card.top + 72.0), s.about_bug_btn, UiAction::OpenGithubBugReport, false),
        ];

        for (br, lbl, act, is_ok) in action_btns {
            let bg = if is_ok {
                with_alpha(theme.green, 0.22)
            } else if ui.hovered == Some(act) {
                theme.card_bg_hover
            } else {
                theme.pill_bg
            };
            fill_rounded(rt, br, 6.0, bg);
            stroke_rounded(rt, br, 6.0, theme.card_border, 1.0);
            draw_text(
                rt,
                lbl,
                &self.formats.small_center,
                br,
                if is_ok { theme.green } else { theme.text_primary },
            );
            ui.hits.push(HitRegion { rect: br, action: act });
        }

        draw_text(
            rt,
            s.about_debug_hint,
            &self.formats.wrap_small,
            rect(links_card.left + 12.0, links_card.top + 78.0, links_card.right - 12.0, links_card.bottom - 6.0),
            theme.text_muted,
        );

        // 4. Support the Author Card (Wallets matching GeoGuard Anti-AI)
        let don_card = rect(pad, 282.0, w - pad, 502.0);
        draw_card(rt, don_card, theme);

        draw_text(
            rt,
            s.about_donate_title,
            &self.formats.section,
            rect(don_card.left + 12.0, don_card.top + 8.0, don_card.right - 12.0, don_card.top + 28.0),
            theme.amber,
        );
        draw_text(
            rt,
            s.about_donate_desc,
            &self.formats.wrap_small,
            rect(don_card.left + 12.0, don_card.top + 29.0, don_card.right - 12.0, don_card.top + 62.0),
            theme.text_secondary,
        );

        for (i, (coin, addr)) in DONATE_WALLETS.iter().enumerate() {
            let ry = don_card.top + 66.0 + i as f32 * 37.0;
            let row = rect(don_card.left + 12.0, ry, don_card.right - 12.0, ry + 32.0);
            fill_rounded(rt, row, 6.0, theme.pill_bg);

            draw_text(
                rt,
                coin,
                &self.formats.small_bold,
                rect(row.left + 8.0, row.top, row.left + 104.0, row.bottom),
                theme.text_primary,
            );
            let addr_shown = shorten_middle(addr, 28);
            draw_text(
                rt,
                &addr_shown,
                &self.formats.small,
                rect(row.left + 106.0, row.top, row.right - 78.0, row.bottom),
                theme.text_secondary,
            );

            let is_copied = ui
                .wallet_copied
                .is_some_and(|(idx, t)| idx == i && Instant::now() < t);
            let cbtn = rect(row.right - 74.0, row.top + 4.0, row.right - 4.0, row.bottom - 4.0);
            let cbg = if is_copied {
                with_alpha(theme.green, 0.22)
            } else if ui.hovered == Some(UiAction::CopyWallet(i)) {
                theme.card_bg_hover
            } else {
                theme.card_bg
            };
            fill_rounded(rt, cbtn, 5.0, cbg);
            stroke_rounded(rt, cbtn, 5.0, theme.card_border, 1.0);
            draw_text(
                rt,
                if is_copied { s.about_copied_btn } else { s.about_copy_btn },
                &self.formats.small_center,
                cbtn,
                if is_copied { theme.green } else { theme.text_primary },
            );
            ui.hits.push(HitRegion {
                rect: cbtn,
                action: UiAction::CopyWallet(i),
            });
        }

        // 5. Architecture & Native Windows APIs Card
        let tech_card = rect(pad, 510.0, w - pad, h - 14.0);
        draw_card(rt, tech_card, theme);
        draw_text(
            rt,
            s.about_tech_title,
            &self.formats.section,
            rect(tech_card.left + 12.0, tech_card.top + 8.0, tech_card.right - 12.0, tech_card.top + 28.0),
            theme.text_primary,
        );

        let apis = [
            ("Wi-Fi 7 / MLO & BSS", "wlanapi.dll (Opcode 19/10, Passive BSS)"),
            ("3-Hop MTR & DNS/MTU", "iphlpapi.dll (IcmpSendEcho DF), ws2_32.dll"),
            ("Lag Event Watcher", "wevtapi.dll (EvtSubscribe WLAN-AutoConfig)"),
            ("Device Mgr & Audit", "powrprof.dll, ToolHelp32, Ndi\\params"),
            ("Native Acrylic UI", "d2d1.dll, dwrite.dll, dwmapi.dll (No WebView)"),
        ];
        for (i, (k, v)) in apis.iter().enumerate() {
            let ay = tech_card.top + 32.0 + i as f32 * 24.5;
            if ay + 20.0 > tech_card.bottom - 4.0 {
                break;
            }
            draw_text(
                rt,
                k,
                &self.formats.small_bold,
                rect(tech_card.left + 12.0, ay, tech_card.left + 158.0, ay + 20.0),
                theme.text_primary,
            );
            draw_text(
                rt,
                v,
                &self.formats.small_right,
                rect(tech_card.left + 160.0, ay, tech_card.right - 12.0, ay + 20.0),
                theme.text_secondary,
            );
        }
    }
}

fn create_text_formats(dw: &IDWriteFactory) -> windows::core::Result<TextFormats> {
    let font = w!("Segoe UI Variable");
    let locale = w!("");

    let make = |size: f32,
                weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
                align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
                valign: windows::Win32::Graphics::DirectWrite::DWRITE_PARAGRAPH_ALIGNMENT,
                wrap: bool|
     -> windows::core::Result<IDWriteTextFormat> {
        let fmt = unsafe {
            dw.CreateTextFormat(
                font,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                locale,
            )?
        };
        unsafe {
            let _ = fmt.SetTextAlignment(align);
            let _ = fmt.SetParagraphAlignment(valign);
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
        }
        Ok(fmt)
    };

    Ok(TextFormats {
        title: make(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        section: make(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        body: make(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        body_bold: make(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        small: make(11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        small_bold: make(11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        small_right: make(11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        small_center: make(11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        metric_lg: make(18.5, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        tab_center: make(12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, false)?,
        wrap_small: make(10.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true)?,
    })
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn brush(rt: &ID2D1HwndRenderTarget, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
    unsafe { rt.CreateSolidColorBrush(&color, None).ok() }
}

fn fill_rect(rt: &ID2D1HwndRenderTarget, r: D2D_RECT_F, color: D2D1_COLOR_F) {
    if let Some(b) = brush(rt, color) {
        unsafe { rt.FillRectangle(&r, &b) };
    }
}

fn fill_rounded(rt: &ID2D1HwndRenderTarget, r: D2D_RECT_F, rad: f32, color: D2D1_COLOR_F) {
    if let Some(b) = brush(rt, color) {
        let rr = D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: rad,
            radiusY: rad,
        };
        unsafe { rt.FillRoundedRectangle(&rr, &b) };
    }
}

fn stroke_rounded(rt: &ID2D1HwndRenderTarget, r: D2D_RECT_F, rad: f32, color: D2D1_COLOR_F, width: f32) {
    if let Some(b) = brush(rt, color) {
        let rr = D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: rad,
            radiusY: rad,
        };
        unsafe { rt.DrawRoundedRectangle(&rr, &b, width, None) };
    }
}

fn draw_card(rt: &ID2D1HwndRenderTarget, r: D2D_RECT_F, theme: &Win11Theme) {
    fill_rounded(rt, r, 8.0, theme.card_bg);
    stroke_rounded(rt, r, 8.0, theme.card_border, 1.0);
}

fn fill_circle(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, radius: f32, color: D2D1_COLOR_F) {
    if let Some(b) = brush(rt, color) {
        let e = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe { rt.FillEllipse(&e, &b) };
    }
}

fn draw_line(rt: &ID2D1HwndRenderTarget, x0: f32, y0: f32, x1: f32, y1: f32, color: D2D1_COLOR_F, width: f32) {
    if let Some(b) = brush(rt, color) {
        unsafe {
            rt.DrawLine(
                D2D_POINT_2F { x: x0, y: y0 },
                D2D_POINT_2F { x: x1, y: y1 },
                &b,
                width,
                None,
            );
        }
    }
}

fn draw_text(
    rt: &ID2D1HwndRenderTarget,
    text: &str,
    fmt: &IDWriteTextFormat,
    r: D2D_RECT_F,
    color: D2D1_COLOR_F,
) {
    if text.is_empty() {
        return;
    }
    if let Some(b) = brush(rt, color) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            rt.DrawText(
                &wide,
                fmt,
                &r,
                &b,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

fn shorten_middle(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 5 {
        return text.to_string();
    }
    let keep = (max_chars - 1) / 2;
    let head: String = chars[..keep].iter().collect();
    let tail: String = chars[chars.len() - keep..].iter().collect();
    format!("{head}…{tail}")
}

fn draw_toggle_switch(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, on: bool, theme: &Win11Theme) {
    let track = rect(x, y, x + 40.0, y + 21.0);
    if on {
        fill_rounded(rt, track, 10.5, theme.accent);
        fill_circle(rt, x + 29.5, y + 10.5, 6.5, rgba_u8(16, 16, 20, 1.0));
    } else {
        fill_rounded(rt, track, 10.5, theme.pill_bg);
        stroke_rounded(rt, track, 10.5, theme.text_muted, 1.2);
        fill_circle(rt, x + 10.5, y + 10.5, 6.0, theme.text_secondary);
    }
}

fn grade_color(grade: HealthGrade, theme: &Win11Theme) -> D2D1_COLOR_F {
    match grade {
        HealthGrade::Excellent => theme.green,
        HealthGrade::Good => theme.cyan,
        HealthGrade::Degraded => theme.amber,
        HealthGrade::Poor => theme.red,
        HealthGrade::Disconnected => theme.text_muted,
    }
}

fn verdict_color(v: NetworkVerdict, theme: &Win11Theme) -> D2D1_COLOR_F {
    match v {
        NetworkVerdict::Stable => theme.green,
        NetworkVerdict::Measuring => theme.cyan,
        NetworkVerdict::WifiJitter | NetworkVerdict::IspLag => theme.amber,
        NetworkVerdict::WifiSpike | NetworkVerdict::PacketLoss => theme.red,
        NetworkVerdict::Disconnected => theme.text_muted,
    }
}

fn rssi_color(rssi: i32, connected: bool, theme: &Win11Theme) -> D2D1_COLOR_F {
    if !connected {
        return theme.text_muted;
    }
    if rssi >= -58 {
        theme.green
    } else if rssi >= -72 {
        theme.amber
    } else {
        theme.red
    }
}

fn audit_strings(lang: Language, id: AuditCheckId) -> (&'static str, &'static str) {
    let s = tr(lang);
    match id {
        AuditCheckId::BackgroundScan => (s.audit_bg_scan, s.audit_tip_bg_scan),
        AuditCheckId::WifiPowerPlan => (s.audit_wifi_power, s.audit_tip_wifi_power),
        AuditCheckId::PcieAspm => (s.audit_pcie_aspm, s.audit_tip_pcie_aspm),
        AuditCheckId::DriverIdlePower => (s.audit_driver_idle, s.audit_tip_driver_idle),
        AuditCheckId::DriverRss => (s.audit_driver_rss, s.audit_tip_driver_rss),
        AuditCheckId::DriverRoaming => (s.audit_driver_roam, s.audit_tip_driver_roam),
        AuditCheckId::VendorDriverTweaks => (s.audit_vendor_tweaks, s.audit_tip_vendor_tweaks),
        AuditCheckId::DeliveryOptimization => (s.audit_delivery_opt, s.audit_tip_delivery_opt),
        AuditCheckId::NetworkBloatware => (s.audit_bloatware, s.audit_tip_bloatware),
        AuditCheckId::ChannelDfsOrBand => (s.audit_channel_band, s.audit_tip_channel_band),
        AuditCheckId::SecondaryStaLoop => (s.audit_dual_sta, s.audit_tip_dual_sta),
    }
}

/// Renders the crisp frameless Variant 3 AirPulse emblem (#121d31 / #ffffff / #1fa8ef) in Direct2D.
fn draw_mini_brand_logo(rt: &ID2D1HwndRenderTarget, x: f32, y: f32, size: f32) {
    let s = size / 128.0;
    let navy = rgba_u8(18, 29, 49, 1.0);
    let white = rgba_u8(255, 255, 255, 1.0);
    let sky = rgba_u8(31, 168, 239, 1.0);

    fill_rounded(rt, rect(x, y, x + size, y + size), 22.0 * s, navy);

    // Top 2 white Wi-Fi arcs approximated with smooth multi-segment polylines
    let draw_arc = |cx: f32, cy: f32, r: f32, w: f32| {
        let steps = 10usize;
        let a0 = -2.38_f32;
        let a1 = -0.76_f32;
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            let px = x + (cx + r * a.cos()) * s;
            let py = y + (cy + r * a.sin()) * s;
            if let Some((x0, y0)) = prev {
                draw_line(rt, x0, y0, px, py, white, (w * s).max(1.3));
            }
            prev = Some((px, py));
        }
    };
    draw_arc(64.0, 74.0, 48.0, 9.5);
    draw_arc(64.0, 74.0, 31.0, 9.5);

    // Center sky-blue dot + pulse line
    fill_circle(rt, x + 64.0 * s, y + 65.0 * s, (6.0 * s).max(1.4), sky);
    let pts = [
        (22.0, 87.0),
        (42.0, 87.0),
        (51.0, 73.0),
        (63.0, 104.0),
        (75.0, 78.0),
        (84.0, 87.0),
        (106.0, 87.0),
    ];
    for pair in pts.windows(2) {
        draw_line(
            rt,
            x + pair[0].0 * s,
            y + pair[0].1 * s,
            x + pair[1].0 * s,
            y + pair[1].1 * s,
            sky,
            (8.0 * s).max(1.4),
        );
    }
}
