use crate::config::{AdviceProfile, Language};
use crate::model::{
    AnomalyKind, AuditCheckId, BandAdvisorKind, HealthGrade, NetworkVerdict, ParamAdviceKind,
};

pub struct Strings {
    pub app_name: &'static str,
    pub tab_overview: &'static str,
    pub tab_rf: &'static str,
    pub tab_diagnostics: &'static str,
    pub tab_settings: &'static str,

    pub status_disconnected: &'static str,
    pub status_excellent: &'static str,
    pub status_good: &'static str,
    pub status_degraded: &'static str,
    pub status_poor: &'static str,

    pub signal_label: &'static str,
    pub retry_rate_label: &'static str,
    pub phy_rate_label: &'static str,
    pub throughput_label: &'static str,
    pub mlo_links_label: &'static str,

    pub latency_title: &'static str,
    pub router_label: &'static str,
    pub isp_hop_label: &'static str,
    pub internet_label: &'static str,
    pub jitter_label: &'static str,
    pub loss_label: &'static str,
    pub p95_label: &'static str,
    pub spikes_label: &'static str,
    pub avg_label: &'static str,
    pub bloat_label: &'static str,

    pub gaming_mode: &'static str,
    pub bg_scan_paused: &'static str,

    pub location_banner: &'static str,
    pub open_location_btn: &'static str,

    // RF & Antenna Alignment Tab
    pub antenna_title: &'static str,
    pub antenna_start: &'static str,
    pub antenna_stop: &'static str,
    pub antenna_peak: &'static str,
    pub antenna_hint: &'static str,
    pub fcs_label: &'static str,
    pub tcp_retrans_label: &'static str,
    pub airtime_label: &'static str,
    pub clients_label: &'static str,
    pub cci_label: &'static str,
    pub aci_label: &'static str,
    pub rec_channel_label: &'static str,
    pub dfs_badge: &'static str,
    pub bss_refresh_btn: &'static str,
    pub neighbors_title: &'static str,
    pub no_neighbors: &'static str,
    pub bss_unavailable: &'static str,

    pub lag_detector_title: &'static str,
    pub no_anomalies: &'static str,
    pub audit_title: &'static str,
    pub audit_rerun: &'static str,
    pub audit_refreshed: &'static str,
    pub copy_report: &'static str,
    pub report_copied: &'static str,
    pub clear_log: &'static str,

    pub setting_language: &'static str,
    pub setting_taskbar_widget: &'static str,
    pub setting_widget_mode: &'static str,
    pub setting_show_tray_icon: &'static str,
    pub setting_tray_icon: &'static str,
    pub setting_wan_target: &'static str,
    pub setting_autostart: &'static str,
    pub setting_spike_threshold: &'static str,
    pub setting_advice_profile: &'static str,
    pub setting_auto_gaming: &'static str,

    pub profile_gaming: &'static str,
    pub profile_balanced: &'static str,
    pub profile_max_speed: &'static str,

    pub advisor_title: &'static str,
    pub gaming_auto_tag: &'static str,
    pub export_csv: &'static str,
    pub exported_csv: &'static str,
    pub audit_params_btn: &'static str,
    pub audit_summary_btn: &'static str,
    pub adapter_params_title: &'static str,
    pub adapter_props_btn: &'static str,
    pub param_click_hint: &'static str,
    pub hover_row_hint: &'static str,
    pub hover_row_short: &'static str,
    pub netprobe_title: &'static str,
    pub netprobe_run: &'static str,
    pub netprobe_running: &'static str,
    pub netprobe_idle: &'static str,
    pub netprobe_sys_dns: &'static str,
    pub netprobe_mtu: &'static str,

    pub widget_mode_sparkline: &'static str,
    pub widget_mode_compact: &'static str,
    pub widget_mode_minimal: &'static str,

    pub tray_style_signal: &'static str,
    pub tray_style_ping: &'static str,
    pub tray_style_rssi: &'static str,

    pub menu_open: &'static str,
    pub menu_gaming: &'static str,
    pub menu_auto_gaming: &'static str,
    pub menu_taskbar_widget: &'static str,
    pub menu_widget_mode: &'static str,
    pub menu_show_tray_icon: &'static str,
    pub menu_tray_style: &'static str,
    pub menu_language: &'static str,
    pub menu_autostart: &'static str,
    pub menu_about: &'static str,
    pub menu_exit: &'static str,

    pub about_title: &'static str,
    pub about_close: &'static str,
    pub about_subtitle: &'static str,
    pub about_desc: &'static str,
    pub about_github_btn: &'static str,
    pub about_releases_btn: &'static str,
    pub about_debug_btn: &'static str,
    pub about_bug_btn: &'static str,
    pub about_debug_hint: &'static str,
    pub about_donate_title: &'static str,
    pub about_donate_desc: &'static str,
    pub about_copy_btn: &'static str,
    pub about_copied_btn: &'static str,
    pub about_tech_title: &'static str,

    pub verdict_stable: &'static str,
    pub verdict_wifi_jitter: &'static str,
    pub verdict_wifi_spike: &'static str,
    pub verdict_isp_lag: &'static str,
    pub verdict_packet_loss: &'static str,
    pub verdict_disconnected: &'static str,
    pub verdict_measuring: &'static str,

    pub audit_bg_scan: &'static str,
    pub audit_wifi_power: &'static str,
    pub audit_pcie_aspm: &'static str,
    pub audit_driver_idle: &'static str,
    pub audit_driver_rss: &'static str,
    pub audit_driver_roam: &'static str,
    pub audit_vendor_tweaks: &'static str,
    pub audit_delivery_opt: &'static str,
    pub audit_bloatware: &'static str,
    pub audit_channel_band: &'static str,
    pub audit_dual_sta: &'static str,

    pub audit_pass: &'static str,
    pub audit_warn: &'static str,
    pub audit_issue: &'static str,
    pub audit_na: &'static str,

    pub audit_tip_bg_scan: &'static str,
    pub audit_tip_wifi_power: &'static str,
    pub audit_tip_pcie_aspm: &'static str,
    pub audit_tip_driver_idle: &'static str,
    pub audit_tip_driver_rss: &'static str,
    pub audit_tip_driver_roam: &'static str,
    pub audit_tip_vendor_tweaks: &'static str,
    pub audit_tip_delivery_opt: &'static str,
    pub audit_tip_bloatware: &'static str,
    pub audit_tip_channel_band: &'static str,
    pub audit_tip_dual_sta: &'static str,

    pub hidden_ssid_hint: &'static str,
    pub estimated_prefix: &'static str,
    pub ch_short: &'static str,
    pub mhz_short: &'static str,
    pub dbm_short: &'static str,
    pub ms_short: &'static str,
    pub mbps_short: &'static str,
    pub kbps_short: &'static str,
}

const EN: Strings = Strings {
    app_name: "AirPulse",
    tab_overview: "Overview",
    tab_rf: "RF & Signal",
    tab_diagnostics: "Diagnostics",
    tab_settings: "Settings",

    status_disconnected: "Disconnected",
    status_excellent: "Excellent",
    status_good: "Good",
    status_degraded: "Unstable",
    status_poor: "Poor",

    signal_label: "Signal",
    retry_rate_label: "TX Retry",
    phy_rate_label: "PHY Link",
    throughput_label: "Traffic",
    mlo_links_label: "MLO Active Links",

    latency_title: "Latency & Jitter (90s)",
    router_label: "Router",
    isp_hop_label: "ISP",
    internet_label: "WAN",
    jitter_label: "Jitter",
    loss_label: "Loss",
    p95_label: "P95",
    spikes_label: "Spikes",
    avg_label: "Avg",
    bloat_label: "Bloat",

    gaming_mode: "Gaming Mode",
    bg_scan_paused: "BG Scan Paused",

    location_banner: "Enable Windows Location for desktop apps to display SSID/BSSID",
    open_location_btn: "Open Settings",

    antenna_title: "Antenna Alignment (4 Hz)",
    antenna_start: "Start 4 Hz Tune",
    antenna_stop: "Stop Tuning",
    antenna_peak: "Peak",
    antenna_hint: "Move PC antenna gently to maximize signal and minimize TX Retry %.",
    fcs_label: "FCS Err/s",
    tcp_retrans_label: "TCP Retrans/s",
    airtime_label: "Airtime Busy",
    clients_label: "AP Clients",
    cci_label: "Same Ch (CCI)",
    aci_label: "Overlap (ACI)",
    rec_channel_label: "Best Ch",
    dfs_badge: "DFS",
    bss_refresh_btn: "Refresh RF",
    neighbors_title: "Channel & Neighbor Interference",
    no_neighbors: "No interfering neighbor APs detected on your band.",
    bss_unavailable: "Neighbor scan needs Windows Location permission. RF interference data is unavailable.",

    lag_detector_title: "Lag Cause Detector",
    no_anomalies: "No Wi-Fi anomalies or lag spikes detected yet.",
    audit_title: "Adapter & Low-Latency Audit",
    audit_rerun: "Refresh",
    audit_refreshed: "Done ✓",
    copy_report: "Copy Report",
    report_copied: "Copied!",
    clear_log: "Clear",

    setting_language: "Language",
    setting_taskbar_widget: "Taskbar Widget",
    setting_widget_mode: "Widget Style",
    setting_show_tray_icon: "System Tray Icon",
    setting_tray_icon: "Tray Icon Style",
    setting_wan_target: "Internet Ping Target",
    setting_autostart: "Start with Windows",
    setting_spike_threshold: "Router Spike Threshold",
    setting_advice_profile: "Advice Profile",
    setting_auto_gaming: "Auto-Gaming (Fullscreen)",

    profile_gaming: "Gaming (Low Ping)",
    profile_balanced: "Balanced",
    profile_max_speed: "Max Speed",

    advisor_title: "Band & MLO Advisor",
    gaming_auto_tag: "Auto-Fullscreen",
    export_csv: "CSV",
    exported_csv: "Saved!",
    audit_params_btn: "Params",
    audit_summary_btn: "Summary",
    adapter_params_title: "Adapter Parameters",
    adapter_props_btn: "Props",
    param_click_hint: "Click: Properties ↗",
    hover_row_hint: "Hover any row to see what it affects and what value to set.",
    hover_row_short: "Hover a row",
    netprobe_title: "DNS & Path MTU Test",
    netprobe_run: "Run Test",
    netprobe_running: "Probing...",
    netprobe_idle: "Click Run Test to benchmark DNS latency and check Path MTU (0% idle load).",
    netprobe_sys_dns: "Sys",
    netprobe_mtu: "MTU",

    widget_mode_sparkline: "Sparkline (Graph)",
    widget_mode_compact: "Compact (Auto-Fit)",
    widget_mode_minimal: "Minimal (1-Line)",

    tray_style_signal: "Signal + Health Dot",
    tray_style_ping: "Live Ping (ms)",
    tray_style_rssi: "Live RSSI (dBm)",

    menu_open: "Open AirPulse",
    menu_gaming: "Gaming Mode (Pause BG Scan)",
    menu_auto_gaming: "Auto-Gaming in Fullscreen",
    menu_taskbar_widget: "Show Taskbar Widget",
    menu_widget_mode: "Taskbar Widget Style",
    menu_show_tray_icon: "Show System Tray Icon",
    menu_tray_style: "Tray Icon Style",
    menu_language: "Language",
    menu_autostart: "Start with Windows",
    menu_about: "About AirPulse",
    menu_exit: "Exit",

    about_title: "About AirPulse",
    about_close: "✕ Close",
    about_subtitle: "Native Windows 11 Wi-Fi 7, Signal, Jitter & Lag-Cause Monitor",
    about_desc: "Pure Rust + Win32 + Direct2D taskbar monitor with zero external DLLs, anti-cheat safe rendering, passive BSS RF analysis, 3-hop Mini-MTR, and < 0.1% idle CPU.",
    about_github_btn: "GitHub Repo ↗",
    about_releases_btn: "Releases / Updates ↗",
    about_debug_btn: "Copy Debug Report (Safe)",
    about_bug_btn: "Report Bug on GitHub ↗",
    about_debug_hint: "Strips SSID, BSSID & local IPs — keeps Wi-Fi metrics, driver version & audit.",
    about_donate_title: "Support the Author",
    about_donate_desc: "AirPulse is 100% free & open-source. If it helped fix your Wi-Fi lag, you can support development:",
    about_copy_btn: "Copy",
    about_copied_btn: "Copied ✓",
    about_tech_title: "Architecture & Native Windows APIs",

    verdict_stable: "Wi-Fi link is rock-solid — low latency & jitter",
    verdict_wifi_jitter: "Elevated Wi-Fi jitter to router — check interference or power save",
    verdict_wifi_spike: "Wi-Fi lag spike to router — check Diagnostics tab for root cause",
    verdict_isp_lag: "Wi-Fi is clean — latency spike is outside your LAN (ISP / Server)",
    verdict_packet_loss: "Packet loss detected — check signal strength or channel congestion",
    verdict_disconnected: "No active Wi-Fi connection detected",
    verdict_measuring: "Collecting baseline latency samples...",

    audit_bg_scan: "Background Scan",
    audit_wifi_power: "Windows Wi-Fi Power",
    audit_pcie_aspm: "PCIe Link Power (ASPM)",
    audit_driver_idle: "Driver Idle Power",
    audit_driver_rss: "Receive Side Scaling",
    audit_driver_roam: "Roaming Aggressiveness",
    audit_vendor_tweaks: "Vendor Driver Tweaks",
    audit_delivery_opt: "Delivery Optimization",
    audit_bloatware: "Network Bloatware",
    audit_channel_band: "Band / DFS Radar",
    audit_dual_sta: "Secondary STA / DualWifi",

    audit_pass: "Optimal",
    audit_warn: "Check",
    audit_issue: "Action",
    audit_na: "N/A",

    audit_tip_bg_scan: "Enable Gaming Mode while playing to block periodic scan hitches.",
    audit_tip_wifi_power: "Set Wireless Adapter Power Saving to Maximum Performance.",
    audit_tip_pcie_aspm: "Set PCIe Link State Power Management to Off for lower ping.",
    audit_tip_driver_idle: "Set Idle Power Down Restriction = Enabled in Device Manager.",
    audit_tip_driver_rss: "Enable RSS in adapter Advanced settings for multi-gigabit speeds.",
    audit_tip_driver_roam: "Set Roaming Aggressiveness to Lowest for a single access point.",
    audit_tip_vendor_tweaks: "Intel: set ScanDisableOn* = 1 & LprxEnable = 0; Realtek: EnableUsbSS = 0.",
    audit_tip_delivery_opt: "Disable Windows Delivery Optimization P2P in Windows Update settings.",
    audit_tip_bloatware: "Uninstall Killer Suite / cFosSpeed / GameFirst — they cause bufferbloat.",
    audit_tip_channel_band: "Avoid 2.4 GHz (BT/USB3 noise) or 5 GHz DFS radar channels (use 36-48 or 6 GHz).",
    audit_tip_dual_sta: "60s Secondary STA loops detected! For Valve games add: +net_option DualWifi_Enable 0",

    hidden_ssid_hint: "Wi-Fi Connected (Location Off)",
    estimated_prefix: "~",
    ch_short: "Ch",
    mhz_short: "MHz",
    dbm_short: "dBm",
    ms_short: "ms",
    mbps_short: "Mbps",
    kbps_short: "Kbps",
};

const RU: Strings = Strings {
    app_name: "AirPulse",
    tab_overview: "Обзор",
    tab_rf: "Эфир и РФ",
    tab_diagnostics: "Диагностика",
    tab_settings: "Настройки",

    status_disconnected: "Отключено",
    status_excellent: "Отлично",
    status_good: "Хорошо",
    status_degraded: "Нестабильно",
    status_poor: "Плохо",

    signal_label: "Сигнал",
    retry_rate_label: "Ретраи TX",
    phy_rate_label: "PHY линк",
    throughput_label: "Трафик",
    mlo_links_label: "Активные MLO-линки",

    latency_title: "Пинг и джиттер (90с)",
    router_label: "Роутер",
    isp_hop_label: "ISP",
    internet_label: "WAN",
    jitter_label: "Джиттер",
    loss_label: "Потери",
    p95_label: "P95",
    spikes_label: "Спайки",
    avg_label: "Средн.",
    bloat_label: "Bloat",

    gaming_mode: "Игровой режим",
    bg_scan_paused: "Фон. скан пауза",

    location_banner: "Включите геолокацию Windows для приложений, чтобы видеть SSID/BSSID",
    open_location_btn: "Открыть настройки",

    antenna_title: "Юстировка антенны (4 Гц)",
    antenna_start: "Замер 4 Гц",
    antenna_stop: "Стоп замер",
    antenna_peak: "Пик",
    antenna_hint: "Плавно двигайте антенну ПК — ищите макс. сигнал и мин. ретраев TX.",
    fcs_label: "FCS ош/с",
    tcp_retrans_label: "TCP ретр/с",
    airtime_label: "Занятость эфира",
    clients_label: "Клиенты AP",
    cci_label: "Тот же кан.",
    aci_label: "Соседние",
    rec_channel_label: "Лучш. кан.",
    dfs_badge: "DFS",
    bss_refresh_btn: "Обновить",
    neighbors_title: "Загруженность канала и соседи",
    no_neighbors: "Сильных соседских помех в вашем диапазоне не найдено.",
    bss_unavailable: "Для списка соседей нужна геолокация Windows. Данные о помехах сейчас недоступны.",

    lag_detector_title: "Детектор причин лагов",
    no_anomalies: "Аномалий Wi-Fi и скачков пинга пока не зафиксировано.",
    audit_title: "Аудит адаптера и задержек",
    audit_rerun: "Обновить",
    audit_refreshed: "Готово ✓",
    copy_report: "Копировать отчёт",
    report_copied: "Скопировано!",
    clear_log: "Очистить",

    setting_language: "Язык интерфейса",
    setting_taskbar_widget: "Виджет на панели задач",
    setting_widget_mode: "Стиль виджета",
    setting_show_tray_icon: "Иконка в системном трее",
    setting_tray_icon: "Стиль иконки в трее",
    setting_wan_target: "Сервер пинга (Интернет)",
    setting_autostart: "Запуск с Windows",
    setting_spike_threshold: "Порог спайка до роутера",
    setting_advice_profile: "Профиль советов",
    setting_auto_gaming: "Авто-Игровой (полн. экран)",

    profile_gaming: "Игры (мин. пинг)",
    profile_balanced: "Сбалансированный",
    profile_max_speed: "Макс. скорость",

    advisor_title: "Советник диапазонов и MLO",
    gaming_auto_tag: "Авто (Игра)",
    export_csv: "CSV",
    exported_csv: "Сохранено",
    audit_params_btn: "Параметры",
    audit_summary_btn: "Сводка",
    adapter_params_title: "Параметры адаптера",
    adapter_props_btn: "Свойства",
    param_click_hint: "Клик: Свойства ↗",
    hover_row_hint: "Наведите на любую строку — покажу, на что влияет настройка и что выбрать.",
    hover_row_short: "Наведите на строку",
    netprobe_title: "Тест DNS и Path MTU",
    netprobe_run: "Запуск теста",
    netprobe_running: "Проверка...",
    netprobe_idle: "Нажмите «Запуск теста» для замера DNS и Path MTU (0% нагрузки в фоне).",
    netprobe_sys_dns: "Сист",
    netprobe_mtu: "MTU",

    widget_mode_sparkline: "С графиком (Спарклайн)",
    widget_mode_compact: "Компактный (Авто)",
    widget_mode_minimal: "Минимальный (1 строка)",

    tray_style_signal: "Сигнал + индикатор",
    tray_style_ping: "Пинг цифрами (мс)",
    tray_style_rssi: "RSSI цифрами (дБм)",

    menu_open: "Открыть AirPulse",
    menu_gaming: "Игровой режим (Стоп фон. скана)",
    menu_auto_gaming: "Авто-Игровой в полном экране",
    menu_taskbar_widget: "Виджет на панели задач",
    menu_widget_mode: "Стиль виджета на панели",
    menu_show_tray_icon: "Иконка в системном трее",
    menu_tray_style: "Стиль иконки в трее",
    menu_language: "Язык",
    menu_autostart: "Запуск с Windows",
    menu_about: "О программе",
    menu_exit: "Выход",

    about_title: "О программе AirPulse",
    about_close: "✕ Закрыть",
    about_subtitle: "Нативный монитор Wi-Fi 7, сигнала, джиттера и причин лагов",
    about_desc: "Чистый Rust + Win32 + Direct2D без сторонних DLL и без инъекций в explorer.exe. Безопасно для античитов, пассивный анализ эфира и < 0.1% CPU в простое.",
    about_github_btn: "GitHub репозиторий ↗",
    about_releases_btn: "Обновления / Релизы ↗",
    about_debug_btn: "Debug-отчёт (без личных)",
    about_bug_btn: "Баг-репорт на GitHub ↗",
    about_debug_hint: "Содержит только метрики Wi-Fi, версию драйвера и аудит — SSID, BSSID и IP вырезаются.",
    about_donate_title: "Поддержать автора",
    about_donate_desc: "AirPulse на 100% бесплатен и открыт. Если он помог победить лаги, вы можете поддержать развитие:",
    about_copy_btn: "Копировать",
    about_copied_btn: "Готово ✓",
    about_tech_title: "Архитектура и нативные API Windows",

    verdict_stable: "Wi-Fi стабилен — минимальный пинг и джиттер",
    verdict_wifi_jitter: "Повышен джиттер до роутера — проверьте помехи или энергосбережение",
    verdict_wifi_spike: "Скачок пинга по Wi-Fi — смотрите причину во вкладке «Диагностика»",
    verdict_isp_lag: "Wi-Fi в норме — задержка за пределами роутера (провайдер / сервер)",
    verdict_packet_loss: "Потеря пакетов — проверьте сигнал или загруженность канала",
    verdict_disconnected: "Нет активного подключения Wi-Fi",
    verdict_measuring: "Сбор базовых замеров пинга...",

    audit_bg_scan: "Фоновое сканирование",
    audit_wifi_power: "Питание Wi-Fi Windows",
    audit_pcie_aspm: "Питание PCIe (ASPM)",
    audit_driver_idle: "Микросон адаптера",
    audit_driver_rss: "Receive Side Scaling",
    audit_driver_roam: "Агрессивность роуминга",
    audit_vendor_tweaks: "Твики драйвера чипа",
    audit_delivery_opt: "P2P обновлений Win11",
    audit_bloatware: "Конфликтный софт",
    audit_channel_band: "Диапазон / DFS радар",
    audit_dual_sta: "Secondary STA / DualWifi",

    audit_pass: "Норма",
    audit_warn: "Проверить",
    audit_issue: "Проблема",
    audit_na: "Н/Д",

    audit_tip_bg_scan: "Включите Игровой режим во время игры, чтобы убрать фризы от сканирования.",
    audit_tip_wifi_power: "В схеме электропитания выберите «Максимальная производительность» для Wi-Fi.",
    audit_tip_pcie_aspm: "Отключите управление питанием состояния связи PCI Express.",
    audit_tip_driver_idle: "В Диспетчере устройств включите Idle Power Down Restriction = Enabled.",
    audit_tip_driver_rss: "Включите RSS в свойствах адаптера для полной мультигигабитной скорости.",
    audit_tip_driver_roam: "Для одной точки доступа ставьте Roaming Aggressiveness = Lowest.",
    audit_tip_vendor_tweaks: "Intel: ScanDisableOn*=1 и LprxEnable=0; Realtek: EnableUsbSS=0 в реестре.",
    audit_tip_delivery_opt: "Отключите раздачу обновлений другим ПК (Delivery Optimization) в Win11.",
    audit_tip_bloatware: "Удалите Killer Suite / cFosSpeed / GameFirst — они ломают очередь пакетов.",
    audit_tip_channel_band: "Избегайте 2.4 ГГц (USB3/BT шум) и DFS-каналов 5 ГГц (лучше 36-48 или 6 ГГц).",
    audit_tip_dual_sta: "Найдены 60-сек циклы Secondary STA! Для игр Valve: +net_option DualWifi_Enable 0",

    hidden_ssid_hint: "Wi-Fi подключён (без геолокации)",
    estimated_prefix: "~",
    ch_short: "Кан",
    mhz_short: "МГц",
    dbm_short: "дБм",
    ms_short: "мс",
    mbps_short: "Мбит/с",
    kbps_short: "Кбит/с",
};

const ZH: Strings = Strings {
    app_name: "AirPulse",
    tab_overview: "概览",
    tab_rf: "射频分析",
    tab_diagnostics: "诊断",
    tab_settings: "设置",

    status_disconnected: "未连接",
    status_excellent: "极佳",
    status_good: "良好",
    status_degraded: "波动",
    status_poor: "较差",

    signal_label: "信号强度",
    retry_rate_label: "重传率",
    phy_rate_label: "协商速率",
    throughput_label: "实时流量",
    mlo_links_label: "MLO 多链路状态",

    latency_title: "延迟与抖动 (90秒)",
    router_label: "路由器",
    isp_hop_label: "ISP",
    internet_label: "公网",
    jitter_label: "抖动",
    loss_label: "丢包",
    p95_label: "P95",
    spikes_label: "波动次数",
    avg_label: "均值",
    bloat_label: "膨胀",

    gaming_mode: "游戏模式",
    bg_scan_paused: "后台扫描已暂停",

    location_banner: "开启 Windows 桌面应用定位权限以显示 SSID/BSSID",
    open_location_btn: "打开设置",

    antenna_title: "天线微调模式 (4 Hz)",
    antenna_start: "开启 4Hz 校准",
    antenna_stop: "停止校准",
    antenna_peak: "峰值",
    antenna_hint: "轻移电脑天线以寻找最高信号强度和最低 TX 重传率。",
    fcs_label: "FCS 错包/秒",
    tcp_retrans_label: "TCP 重传/秒",
    airtime_label: "信道占用",
    clients_label: "AP 客户端",
    cci_label: "同频干扰",
    aci_label: "邻频干扰",
    rec_channel_label: "推荐信道",
    dfs_badge: "DFS",
    bss_refresh_btn: "刷新射频",
    neighbors_title: "信道拥堵与周边干扰",
    no_neighbors: "当前频段未检测到明显周边 AP 干扰。",
    bss_unavailable: "扫描周边网络需要 Windows 定位权限，当前无法提供干扰数据。",

    lag_detector_title: "卡顿原因检测",
    no_anomalies: "暂未检测到 Wi-Fi 异常或延迟抖动。",
    audit_title: "网卡与低延迟体检",
    audit_rerun: "刷新",
    audit_refreshed: "完成 ✓",
    copy_report: "复制报告",
    report_copied: "已复制!",
    clear_log: "清空",

    setting_language: "界面语言",
    setting_taskbar_widget: "任务栏小组件",
    setting_widget_mode: "小组件样式",
    setting_show_tray_icon: "系统托盘图标",
    setting_tray_icon: "托盘图标样式",
    setting_wan_target: "公网 Ping 目标",
    setting_autostart: "开机自启动",
    setting_spike_threshold: "路由波动告警阈值",
    setting_advice_profile: "调优策略",
    setting_auto_gaming: "全屏自动游戏模式",

    profile_gaming: "游戏低延迟",
    profile_balanced: "均衡模式",
    profile_max_speed: "极速吞吐",

    advisor_title: "频段与 MLO 智能顾问",
    gaming_auto_tag: "全屏自动",
    export_csv: "导出 CSV",
    exported_csv: "已保存!",
    audit_params_btn: "高级参数",
    audit_summary_btn: "体检摘要",
    adapter_params_title: "网卡高级参数",
    adapter_props_btn: "网卡属性",
    param_click_hint: "点击: 打开属性 ↗",
    hover_row_hint: "悬停任意行即可查看该项的作用、对延迟的影响及推荐值。",
    hover_row_short: "悬停查看详情",
    netprobe_title: "DNS 与 Path MTU 检测",
    netprobe_run: "立即检测",
    netprobe_running: "检测中...",
    netprobe_idle: "点击「立即检测」测试 DNS 响应并探测 Path MTU（后台零占用）。",
    netprobe_sys_dns: "系统",
    netprobe_mtu: "MTU",

    widget_mode_sparkline: "带实时波形图",
    widget_mode_compact: "自适应紧凑",
    widget_mode_minimal: "极简单行",

    tray_style_signal: "信号 + 状态点",
    tray_style_ping: "实时延迟 (ms)",
    tray_style_rssi: "实时信号 (dBm)",

    menu_open: "打开 AirPulse",
    menu_gaming: "游戏模式 (暂停后台扫描)",
    menu_auto_gaming: "全屏自动游戏模式",
    menu_taskbar_widget: "显示任务栏小组件",
    menu_widget_mode: "任务栏小组件样式",
    menu_show_tray_icon: "显示系统托盘图标",
    menu_tray_style: "托盘图标样式",
    menu_language: "语言",
    menu_autostart: "开机自启动",
    menu_about: "关于 AirPulse",
    menu_exit: "退出",

    about_title: "关于 AirPulse",
    about_close: "✕ 关闭",
    about_subtitle: "Windows 11 原生 Wi-Fi 7 信号、抖动与卡顿根因监控工具",
    about_desc: "纯 Rust + Win32 + Direct2D 打造，零第三方 DLL 依赖、不注入 explorer.exe、兼容游戏反作弊，支持无感射频分析与 < 0.1% 空载 CPU。",
    about_github_btn: "GitHub 仓库 ↗",
    about_releases_btn: "检查更新 / 发布页 ↗",
    about_debug_btn: "复制调试报告 (脱敏)",
    about_bug_btn: "在 GitHub 反馈 Bug ↗",
    about_debug_hint: "仅包含 Wi-Fi 指标、驱动版本与体检结果，自动剔除 SSID、BSSID 与本地 IP。",
    about_donate_title: "赞助作者",
    about_donate_desc: "AirPulse 100% 免费开源。如果它帮您解决了 Wi-Fi 卡顿，欢迎自愿支持项目维护：",
    about_copy_btn: "复制",
    about_copied_btn: "已复制 ✓",
    about_tech_title: "技术架构与原生 Windows API",

    verdict_stable: "Wi-Fi 连接稳定 — 延迟与抖动极低",
    verdict_wifi_jitter: "到路由器抖动偏高 — 请检查信道干扰或网卡节能",
    verdict_wifi_spike: "检测到 Wi-Fi 延迟突刺 — 请在「诊断」页查看根因",
    verdict_isp_lag: "Wi-Fi 正常 — 延迟来自外网（运营商或游戏服务器）",
    verdict_packet_loss: "检测到丢包 — 请检查信号强度或信道拥堵",
    verdict_disconnected: "当前未连接 Wi-Fi 网络",
    verdict_measuring: "正在采集基准延迟数据...",

    audit_bg_scan: "后台自动扫描",
    audit_wifi_power: "Wi-Fi 电源策略",
    audit_pcie_aspm: "PCIe 链路电源",
    audit_driver_idle: "网卡空闲休眠",
    audit_driver_rss: "接收端缩放 (RSS)",
    audit_driver_roam: "漫游主动性",
    audit_vendor_tweaks: "厂商驱动优化",
    audit_delivery_opt: "传递优化 P2P",
    audit_bloatware: "网络冲突软件",
    audit_channel_band: "频段 / DFS 雷达",
    audit_dual_sta: "Secondary STA",

    audit_pass: "正常",
    audit_warn: "建议检查",
    audit_issue: "异常",
    audit_na: "未知",

    audit_tip_bg_scan: "游戏时开启游戏模式可避免后台扫描引起的周期性卡顿。",
    audit_tip_wifi_power: "在电源选项中将无线适配器节能模式设为「最高性能」。",
    audit_tip_pcie_aspm: "将 PCIe 链接状态电源管理设为「关闭」以降低空闲延迟。",
    audit_tip_driver_idle: "在设备管理器网卡高级属性中启用 Idle Power Down Restriction。",
    audit_tip_driver_rss: "启用 RSS 以充分发挥多千兆 Wi-Fi 吞吐能力。",
    audit_tip_driver_roam: "单台路由器环境建议将漫游主动性设为最低 (Lowest)。",
    audit_tip_vendor_tweaks: "Intel 建议注册表启用 ScanDisableOn* 并关闭 LprxEnable；Realtek 关闭 EnableUsbSS。",
    audit_tip_delivery_opt: "请在 Windows 更新高级选项中关闭「允许从其他设备下载」P2P。",
    audit_tip_bloatware: "建议卸载 Killer 控制中心 / cFosSpeed / GameFirst，它们易引发队列膨胀。",
    audit_tip_channel_band: "避开 2.4 GHz (USB3/蓝牙干扰) 与 5 GHz DFS 雷达信道，优先 36-48 或 6 GHz。",
    audit_tip_dual_sta: "检测到 60 秒 Secondary STA 异常重试！Valve 游戏请添加启动项: +net_option DualWifi_Enable 0",

    hidden_ssid_hint: "Wi-Fi 已连接 (定位权限未开)",
    estimated_prefix: "~",
    ch_short: "信道",
    mhz_short: "MHz",
    dbm_short: "dBm",
    ms_short: "ms",
    mbps_short: "Mbps",
    kbps_short: "Kbps",
};

pub fn tr(lang: Language) -> &'static Strings {
    match lang {
        Language::En => &EN,
        Language::Ru => &RU,
        Language::Zh => &ZH,
    }
}

pub fn grade_label(lang: Language, grade: HealthGrade) -> &'static str {
    let s = tr(lang);
    match grade {
        HealthGrade::Excellent => s.status_excellent,
        HealthGrade::Good => s.status_good,
        HealthGrade::Degraded => s.status_degraded,
        HealthGrade::Poor => s.status_poor,
        HealthGrade::Disconnected => s.status_disconnected,
    }
}

pub fn verdict_text(lang: Language, verdict: NetworkVerdict) -> &'static str {
    let s = tr(lang);
    match verdict {
        NetworkVerdict::Stable => s.verdict_stable,
        NetworkVerdict::WifiJitter => s.verdict_wifi_jitter,
        NetworkVerdict::WifiSpike => s.verdict_wifi_spike,
        NetworkVerdict::IspLag => s.verdict_isp_lag,
        NetworkVerdict::PacketLoss => s.verdict_packet_loss,
        NetworkVerdict::Disconnected => s.verdict_disconnected,
        NetworkVerdict::Measuring => s.verdict_measuring,
    }
}

pub fn anomaly_title(lang: Language, kind: AnomalyKind) -> &'static str {
    match (lang, kind) {
        (Language::En, AnomalyKind::SecondaryStaLoop) => "Secondary STA / DualWifi loop",
        (Language::Ru, AnomalyKind::SecondaryStaLoop) => "Цикл Secondary STA / DualWifi",
        (Language::Zh, AnomalyKind::SecondaryStaLoop) => "Secondary STA / DualWifi 异常重试",

        (Language::En, AnomalyKind::BackgroundScanSpike) => "Background Wi-Fi scan hitch",
        (Language::Ru, AnomalyKind::BackgroundScanSpike) => "Лаг от фонового сканирования",
        (Language::Zh, AnomalyKind::BackgroundScanSpike) => "后台 Wi-Fi 扫描引发卡顿",

        (Language::En, AnomalyKind::PeriodicSpike60s) => "Periodic ~60s Wi-Fi lag pattern",
        (Language::Ru, AnomalyKind::PeriodicSpike60s) => "Периодический лаг каждые ~60с",
        (Language::Zh, AnomalyKind::PeriodicSpike60s) => "每 ~60 秒周期性延迟波动",

        (Language::En, AnomalyKind::PeriodicSpike34s) => "Periodic ~34s driver scan/roam spike",
        (Language::Ru, AnomalyKind::PeriodicSpike34s) => "Периодический спайк каждые ~34с",
        (Language::Zh, AnomalyKind::PeriodicSpike34s) => "每 ~34 秒驱动漫游/扫描突刺",

        (Language::En, AnomalyKind::BufferbloatDetected) => "Bufferbloat under traffic load",
        (Language::Ru, AnomalyKind::BufferbloatDetected) => "Bufferbloat под нагрузкой",
        (Language::Zh, AnomalyKind::BufferbloatDetected) => "高负载下发生缓冲膨胀",

        (Language::En, AnomalyKind::HighRetryRate) => "High L2 TX Retry Rate",
        (Language::Ru, AnomalyKind::HighRetryRate) => "Высокий % повторов (TX Retry)",
        (Language::Zh, AnomalyKind::HighRetryRate) => "L2 无线重传率过高",

        (Language::En, AnomalyKind::DfsChannelRisk) => "Connected to 5 GHz DFS channel",
        (Language::Ru, AnomalyKind::DfsChannelRisk) => "Подключение к DFS-каналу 5 ГГц",
        (Language::Zh, AnomalyKind::DfsChannelRisk) => "当前位于 5 GHz DFS 雷达信道",

        (Language::En, AnomalyKind::RoamingHandoff) => "Wi-Fi roaming / BSSID switch",
        (Language::Ru, AnomalyKind::RoamingHandoff) => "Роуминг / смена BSSID",
        (Language::Zh, AnomalyKind::RoamingHandoff) => "Wi-Fi 漫游 / BSSID 切换",

        (Language::En, AnomalyKind::Disconnect) => "Wi-Fi disconnect / auth error",
        (Language::Ru, AnomalyKind::Disconnect) => "Разрыв Wi-Fi / ошибка связи",
        (Language::Zh, AnomalyKind::Disconnect) => "Wi-Fi 断开 / 认证异常",

        (Language::En, AnomalyKind::PhyDowngrade) => "Wi-Fi standard downgraded",
        (Language::Ru, AnomalyKind::PhyDowngrade) => "Откат стандарта Wi-Fi",
        (Language::Zh, AnomalyKind::PhyDowngrade) => "Wi-Fi 协议降级",

        (Language::En, AnomalyKind::WidthDrop) => "Channel width narrowed",
        (Language::Ru, AnomalyKind::WidthDrop) => "Сужение ширины канала",
        (Language::Zh, AnomalyKind::WidthDrop) => "信道频宽回落",

        (Language::En, AnomalyKind::RssiDrop) => "Sudden signal drop",
        (Language::Ru, AnomalyKind::RssiDrop) => "Резкая просадка сигнала",
        (Language::Zh, AnomalyKind::RssiDrop) => "信号强度骤降",

        (Language::En, AnomalyKind::GatewaySpike) => "Router latency spike (Wi-Fi)",
        (Language::Ru, AnomalyKind::GatewaySpike) => "Скачок пинга до роутера (Wi-Fi)",
        (Language::Zh, AnomalyKind::GatewaySpike) => "路由器延迟突刺 (Wi-Fi)",

        (Language::En, AnomalyKind::WanSpike) => "Internet latency spike (ISP)",
        (Language::Ru, AnomalyKind::WanSpike) => "Скачок пинга в интернет (ISP)",
        (Language::Zh, AnomalyKind::WanSpike) => "公网延迟突刺 (运营商)",

        (Language::En, AnomalyKind::PacketLossBurst) => "Packet loss burst",
        (Language::Ru, AnomalyKind::PacketLossBurst) => "Потеря пакетов",
        (Language::Zh, AnomalyKind::PacketLossBurst) => "连续丢包",
    }
}

pub fn localize_anomaly_detail(lang: Language, detail: &str) -> String {
    if lang == Language::En {
        return detail.to_string();
    }
    let pairs: &[(&str, &str)] = match lang {
        Language::Ru => &[
            ("airtime contention / weak uplink", "занятость эфира / слабый аплинк"),
            ("unreachable (2+ packets lost)", "недоступен (потеряно 2+ пакета)"),
            ("coincided with WLAN scan", "совпало со сканированием WLAN"),
            ("coincided with Event", "совпало с событием"),
            ("Recurring spike", "Повторяющийся скачок"),
            ("while router stayed", "при пинге роутера"),
            ("under", "при нагрузке"),
            ("Mbps load", "Мбит/с"),
            ("WLAN AutoConfig scan", "сканирование WLAN AutoConfig"),
            ("Secondary STA", "Secondary STA"),
            ("Router ", "Роутер "),
            ("Grade ", "Оценка "),
            ("Event ", "Событие "),
        ],
        Language::Zh => &[
            ("airtime contention / weak uplink", "信道拥堵 / 上行偏弱"),
            ("unreachable (2+ packets lost)", "不可达（连续丢包 2+）"),
            ("coincided with WLAN scan", "与 WLAN 扫描同时发生"),
            ("coincided with Event", "与事件同时发生"),
            ("Recurring spike", "周期性突刺"),
            ("while router stayed", "当时路由器延迟"),
            ("under", "负载"),
            ("Mbps load", "Mbps"),
            ("WLAN AutoConfig scan", "WLAN AutoConfig 扫描"),
            ("Router ", "路由器 "),
            ("Grade ", "评级 "),
            ("Event ", "事件 "),
        ],
        Language::En => &[],
    };
    let mut out = detail.to_string();
    for (from, to) in pairs {
        out = out.replace(from, to);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localize_retry_detail_into_russian() {
        let src = "TX Retry 29.4% (airtime contention / weak uplink)";
        let ru = localize_anomaly_detail(Language::Ru, src);
        assert!(ru.contains("занятость эфира / слабый аплинк"));
        assert!(!ru.contains("airtime contention"));
        assert_eq!(localize_anomaly_detail(Language::En, src), src);
    }

    #[test]
    fn localize_audit_values_into_russian() {
        assert_eq!(localize_audit_value(Language::Ru, "Active"), "Активно");
        assert_eq!(
            localize_audit_value(Language::Ru, "Max Performance"),
            "Макс. производительность"
        );
        assert_eq!(localize_audit_value(Language::Ru, "Clean"), "Чисто");
        assert_eq!(
            localize_audit_value(Language::Ru, "Clean 6 GHz Ch 37"),
            "Чисто 6 GHz Ch 37"
        );
        assert_eq!(localize_audit_value(Language::Ru, "Off"), "Выкл.");
        assert_eq!(localize_audit_value(Language::Ru, "Enable"), "Вкл.");
        assert_eq!(localize_audit_value(Language::Ru, "Enabled"), "Включено");
        assert_eq!(localize_audit_value(Language::Ru, "1.Lowest"), "1.Минимальный");
        assert_eq!(localize_audit_value(Language::En, "Active"), "Active");
    }
}

pub fn localize_audit_value(lang: Language, value: &str) -> String {
    if lang == Language::En || value.is_empty() || value == "-" {
        return value.to_string();
    }
    let pairs: &[(&str, &str)] = match lang {
        Language::Ru => &[
            ("Restricted (No Sleep)", "Без сна"),
            ("Sleep Allowed", "Сон разрешён"),
            ("Max Performance", "Макс. производительность"),
            ("Low Power Saving", "Слабое энергосбережение"),
            ("Medium Power Saving", "Среднее энергосбережение"),
            ("Max Power Saving", "Макс. энергосбережение"),
            ("HTTP Only / Off", "Только HTTP / выкл."),
            ("Default (LAN P2P)", "По умолчанию (P2P в LAN)"),
            ("P2P Active (Mode ", "P2P активен (режим "),
            ("Event 8002 Loop!", "Цикл Event 8002!"),
            ("Intel BG Scan Open", "Фоновое сканирование Intel"),
            ("Intel ScanDisabled", "Скан Intel выключен"),
            ("QCA Accel On", "Ускорение QCA вкл."),
            ("QCA Accel Off", "Ускорение QCA выкл."),
            ("QCA Standard", "Стандарт QCA"),
            ("U-APSD Off", "U-APSD выкл."),
            ("U-APSD On", "U-APSD вкл."),
            ("Medium-Low", "Ниже среднего"),
            ("Aggressive", "Агрессивный"),
            ("Roam Locked", "Роуминг зафиксирован"),
            ("Paused", "Пауза"),
            ("Active", "Активно"),
            ("Off", "Выкл."),
            ("Rx & Tx Enable", "Приём и передача"),
            ("6Ghz Band Preferred", "Предпочтителен 6 ГГц"),
            ("6GHz Band Preferred", "Предпочтителен 6 ГГц"),
            ("5Ghz Band Preferred", "Предпочтителен 5 ГГц"),
            ("5GHz Band Preferred", "Предпочтителен 5 ГГц"),
            ("Enabled", "Включено"),
            ("Disabled", "Выключено"),
            ("Enable", "Вкл."),
            ("Disable", "Выкл."),
            ("Lowest", "Минимальный"),
            ("Auto", "Авто"),
            ("Medium", "Средний"),
            ("Moderate", "Умеренно"),
            ("Standard", "Стандарт"),
            ("Clean ", "Чисто "),
            ("Clean", "Чисто"),
            ("DFS Ch ", "DFS кан. "),
            ("Mode ", "Режим "),
        ],
        Language::Zh => &[
            ("Restricted (No Sleep)", "禁止休眠"),
            ("Sleep Allowed", "允许休眠"),
            ("Max Performance", "最高性能"),
            ("Low Power Saving", "低节能"),
            ("Medium Power Saving", "中节能"),
            ("Max Power Saving", "最高节能"),
            ("HTTP Only / Off", "仅 HTTP / 关闭"),
            ("Default (LAN P2P)", "默认（局域网 P2P）"),
            ("P2P Active (Mode ", "P2P 已启用（模式 "),
            ("Event 8002 Loop!", "Event 8002 循环！"),
            ("Intel BG Scan Open", "Intel 后台扫描开启"),
            ("Intel ScanDisabled", "Intel 扫描已关闭"),
            ("QCA Accel On", "QCA 加速开"),
            ("QCA Accel Off", "QCA 加速关"),
            ("QCA Standard", "QCA 标准"),
            ("U-APSD Off", "U-APSD 关"),
            ("U-APSD On", "U-APSD 开"),
            ("Medium-Low", "中低"),
            ("Aggressive", "激进"),
            ("Roam Locked", "漫游已锁定"),
            ("Paused", "已暂停"),
            ("Active", "活动"),
            ("Off", "关闭"),
            ("Rx & Tx Enable", "接收和发送"),
            ("6Ghz Band Preferred", "首选 6 GHz"),
            ("6GHz Band Preferred", "首选 6 GHz"),
            ("5Ghz Band Preferred", "首选 5 GHz"),
            ("5GHz Band Preferred", "首选 5 GHz"),
            ("Enabled", "已启用"),
            ("Disabled", "已禁用"),
            ("Enable", "启用"),
            ("Disable", "禁用"),
            ("Lowest", "最低"),
            ("Auto", "自动"),
            ("Medium", "中等"),
            ("Moderate", "中等"),
            ("Standard", "标准"),
            ("Clean ", "干净 "),
            ("Clean", "干净"),
            ("DFS Ch ", "DFS 信道 "),
            ("Mode ", "模式 "),
        ],
        Language::En => &[],
    };
    let mut out = value.to_string();
    for (from, to) in pairs {
        out = out.replace(from, to);
    }
    out
}

pub fn anomaly_hint(lang: Language, kind: AnomalyKind) -> &'static str {
    match (lang, kind) {
        (Language::En, AnomalyKind::SecondaryStaLoop) => {
            "Steam/Valve games trigger 60s DualWifi probes. Add launch option: +net_option DualWifi_Enable 0"
        }
        (Language::Ru, AnomalyKind::SecondaryStaLoop) => {
            "Игры Valve вызывают 60-сек попытки DualWifi. Добавьте в параметры запуска: +net_option DualWifi_Enable 0"
        }
        (Language::Zh, AnomalyKind::SecondaryStaLoop) => {
            "Valve/Steam 游戏会每 60 秒触发 DualWifi 探测，请添加启动参数: +net_option DualWifi_Enable 0"
        }

        (Language::En, AnomalyKind::BackgroundScanSpike) => {
            "Toggle Gaming Mode below to suspend Windows background Wi-Fi scanning."
        }
        (Language::Ru, AnomalyKind::BackgroundScanSpike) => {
            "Включите «Игровой режим», чтобы остановить фоновое сканирование Windows."
        }
        (Language::Zh, AnomalyKind::BackgroundScanSpike) => {
            "开启下方「游戏模式」可暂停 Windows 后台 Wi-Fi 扫描。"
        }

        (Language::En, AnomalyKind::PeriodicSpike60s) => {
            "Classic 60s signature: Intel/Windows BG scan or Valve DualWifi. Try Gaming Mode or ScanDisableOn*."
        }
        (Language::Ru, AnomalyKind::PeriodicSpike60s) => {
            "Сигнатура ~60с: фоновый скан Intel/Windows или DualWifi Valve. Включите Игровой режим."
        }
        (Language::Zh, AnomalyKind::PeriodicSpike60s) => {
            "典型 60 秒特征：Intel/Windows 后台扫描或 Valve DualWifi，请开启游戏模式或检查网卡注册表。"
        }

        (Language::En, AnomalyKind::PeriodicSpike34s) => {
            "Classic ~34s Realtek/MediaTek roaming/USB suspend timer. Set Roam Lowest & EnableUsbSS = 0."
        }
        (Language::Ru, AnomalyKind::PeriodicSpike34s) => {
            "Сигнатура ~34с: таймер роуминга/сна Realtek или MediaTek. Отключите EnableUsbSS и роуминг."
        }
        (Language::Zh, AnomalyKind::PeriodicSpike34s) => {
            "典型 34 秒 Realtek/MediaTek 漫游或 USB 休眠定时突刺，请关闭 EnableUsbSS 并降低漫游主动性。"
        }

        (Language::En, AnomalyKind::BufferbloatDetected) => {
            "Enable SQM (FQ-CoDel / CAKE) or QoS on your router to stop downloads spiking ping."
        }
        (Language::Ru, AnomalyKind::BufferbloatDetected) => {
            "Включите SQM (FQ-CoDel / CAKE) или QoS на роутере, чтобы трафик не раздувал пинг."
        }
        (Language::Zh, AnomalyKind::BufferbloatDetected) => {
            "请在路由器上开启 SQM (FQ-CoDel / CAKE) 或 QoS 以避免下载/上传拉高延迟。"
        }

        (Language::En, AnomalyKind::HighRetryRate) => {
            "Adjust PC antenna (RF tab), check neighbor interference, or balance AP TX power."
        }
        (Language::Ru, AnomalyKind::HighRetryRate) => {
            "Подстройте антенну ПК (вкладка Эфир), проверьте соседей или мощность роутера."
        }
        (Language::Zh, AnomalyKind::HighRetryRate) => {
            "请在「射频分析」页微调天线位置、排查同频干扰或调整路由器发射功率。"
        }

        (Language::En, AnomalyKind::DfsChannelRisk) => {
            "Radar hits on DFS channels can drop Wi-Fi for 1-5s or narrow width. Prefer Ch 36-48 or 6 GHz."
        }
        (Language::Ru, AnomalyKind::DfsChannelRisk) => {
            "Радар на DFS-канале может рвать связь на 1-5с. Для игр лучше не-DFS каналы 36-48 или 6 ГГц."
        }
        (Language::Zh, AnomalyKind::DfsChannelRisk) => {
            "DFS 信道检测到雷达时会强制断连或降频宽，游戏建议固定 36-48 非 DFS 信道或使用 6 GHz。"
        }

        (Language::En, AnomalyKind::PhyDowngrade) => {
            "Check WPA3-only SSID, driver version, or reconnect to restore 802.11be / Wi-Fi 7."
        }
        (Language::Ru, AnomalyKind::PhyDowngrade) => {
            "Проверьте чистый WPA3, версию драйвера или переподключитесь для возврата 802.11be."
        }
        (Language::Zh, AnomalyKind::PhyDowngrade) => {
            "请检查是否使用纯 WPA3、更新网卡驱动或重新连接以恢复 Wi-Fi 7。"
        }

        (Language::En, AnomalyKind::WidthDrop) => {
            "Possible DFS radar event or driver power-save fallback on 5/6 GHz."
        }
        (Language::Ru, AnomalyKind::WidthDrop) => {
            "Возможен DFS-радар на 5 ГГц или откат ширины драйвером адаптера."
        }
        (Language::Zh, AnomalyKind::WidthDrop) => {
            "可能是 5 GHz DFS 雷达退避或网卡驱动节能回落所致。"
        }

        (Language::En, AnomalyKind::GatewaySpike) => {
            "Spike happened on local Wi-Fi hop (interference, power save, or background scan)."
        }
        (Language::Ru, AnomalyKind::GatewaySpike) => {
            "Скачок произошёл именно на Wi-Fi участке (помехи, сон адаптера или скан)."
        }
        (Language::Zh, AnomalyKind::GatewaySpike) => {
            "延迟突刺发生在本地 Wi-Fi 链路（干扰、网卡休眠或后台扫描）。"
        }

        (Language::En, AnomalyKind::WanSpike) => {
            "Router ping stayed low — issue is on ISP routing or remote server, not your Wi-Fi."
        }
        (Language::Ru, AnomalyKind::WanSpike) => {
            "Пинг до роутера остался низким — проблема на стороне провайдера или сервера."
        }
        (Language::Zh, AnomalyKind::WanSpike) => {
            "路由器延迟正常 — 问题出在运营商链路或远端服务器，非 Wi-Fi 原因。"
        }

        _ => "",
    }
}

pub fn advice_profile_label(lang: Language, p: AdviceProfile) -> &'static str {
    let s = tr(lang);
    match p {
        AdviceProfile::Gaming => s.profile_gaming,
        AdviceProfile::Balanced => s.profile_balanced,
        AdviceProfile::MaxSpeed => s.profile_max_speed,
    }
}

pub fn band_advisor_text(lang: Language, kind: BandAdvisorKind) -> (&'static str, &'static str) {
    match (lang, kind) {
        (Language::En, BandAdvisorKind::Disconnected) => (
            "Disconnected — connect to Wi-Fi for band & MLO analysis.",
            "Supports 2.4 / 5 / 6 GHz and Wi-Fi 7 MLO evaluation.",
        ),
        (Language::Ru, BandAdvisorKind::Disconnected) => (
            "Нет подключения — подключитесь к Wi-Fi для анализа диапазона и MLO.",
            "Поддерживает оценку 2.4 / 5 / 6 ГГц и Wi-Fi 7 MLO.",
        ),
        (Language::Zh, BandAdvisorKind::Disconnected) => (
            "未连接 — 连接 Wi-Fi 后即可评估频段与 MLO 策略。",
            "支持 2.4 / 5 / 6 GHz 与 Wi-Fi 7 MLO 链路分析。",
        ),

        (Language::En, BandAdvisorKind::Clean6GhzNoMloNeeded) => (
            "6 GHz single-link is optimal — MLO not needed here.",
            "Clean 6 GHz gives lowest jitter & avoids dual-band packet reordering.",
        ),
        (Language::Ru, BandAdvisorKind::Clean6GhzNoMloNeeded) => (
            "Чистый 6 ГГц оптимален — MLO сейчас не обязателен.",
            "Один линк 6 ГГц 160/320 МГц даёт мин. джиттер без переупорядочивания кадров MLO.",
        ),
        (Language::Zh, BandAdvisorKind::Clean6GhzNoMloNeeded) => (
            "纯净 6 GHz 单链路已达最优 — 无需开启 MLO。",
            "高信号 6 GHz 可提供最低抖动，避免多链路传输导致的乱序与延迟波动。",
        ),

        (Language::En, BandAdvisorKind::MloAsymmetricRisk) => (
            "Asymmetric MLO links may add gaming jitter.",
            "If router supports a pure 6 GHz SSID without MLO, prefer it for competitive games.",
        ),
        (Language::Ru, BandAdvisorKind::MloAsymmetricRisk) => (
            "Неравномерный MLO-линк может добавлять джиттер в играх.",
            "При сильном 6 ГГц отдельный SSID на 6 ГГц без MLO часто даёт более ровный P95.",
        ),
        (Language::Zh, BandAdvisorKind::MloAsymmetricRisk) => (
            "检测到 MLO 子链路差异较大，可能增加游戏抖动。",
            "若 6 GHz 信号优良，低延迟游戏建议优先使用纯 6 GHz SSID（关闭 MLO）。",
        ),

        (Language::En, BandAdvisorKind::Weak6GhzEnableMloOrNarrow) => (
            "6 GHz link is weak — enable MLO (5+6 GHz) or narrow 320->160 MHz.",
            "Halving width adds +3 dB SNR; MLO 5+6 GHz prevents micro-drops behind walls.",
        ),
        (Language::Ru, BandAdvisorKind::Weak6GhzEnableMloOrNarrow) => (
            "Слабый 6 ГГц — включите MLO (5+6 ГГц) или сузьте 320->160 МГц.",
            "Сужение канала даёт +3 дБ SNR, а MLO страхует от провалов за стенами.",
        ),
        (Language::Zh, BandAdvisorKind::Weak6GhzEnableMloOrNarrow) => (
            "6 GHz 信号偏弱 — 建议启用 MLO (5+6 GHz) 或收窄至 160 MHz。",
            "频宽减半可换取约 +3 dB 信噪比，MLO 可提供穿墙无缝备份。",
        ),

        (Language::En, BandAdvisorKind::HighRetryOnStrong6Ghz) => (
            "6 GHz signal is strong, but TX Retry is high.",
            "Check antenna aim and uplink contention; narrowing 320->160 MHz can stabilize retries.",
        ),
        (Language::Ru, BandAdvisorKind::HighRetryOnStrong6Ghz) => (
            "Сигнал 6 ГГц сильный, но TX Retry высокий.",
            "Проверьте антенну и занятость аплинка; сужение 320->160 МГц может стабилизировать повторы.",
        ),
        (Language::Zh, BandAdvisorKind::HighRetryOnStrong6Ghz) => (
            "6 GHz 信号很强，但 TX Retry 偏高。",
            "请检查天线指向与上行拥堵；将 320 收窄到 160 MHz 有助于稳定重传。",
        ),

        (Language::En, BandAdvisorKind::MloHealthy) => (
            "Wi-Fi 7 MLO links look well balanced.",
            "Both radio links are clean with low retry & stable latency.",
        ),
        (Language::Ru, BandAdvisorKind::MloHealthy) => (
            "Линки Wi-Fi 7 MLO сбалансированы.",
            "Оба радиоканала стабильны, низкий процент ретраев и ровный пинг.",
        ),
        (Language::Zh, BandAdvisorKind::MloHealthy) => (
            "Wi-Fi 7 MLO 多链路均衡且健康。",
            "各子链路信号与重传均正常，延迟表现平稳。",
        ),

        (Language::En, BandAdvisorKind::UpgradeToVisible6Ghz) => (
            "Strong 6 GHz AP detected nearby — switch adapter to 6 GHz!",
            "Avoid 5 GHz congestion/DFS: set Preferred Band = 6 GHz Preferred.",
        ),
        (Language::Ru, BandAdvisorKind::UpgradeToVisible6Ghz) => (
            "Рядом виден сильный 6 ГГц! Переключитесь с 5 ГГц на 6 ГГц.",
            "Меньше соседей и нет DFS-радаров. Проверьте Preferred Band = 6 GHz.",
        ),
        (Language::Zh, BandAdvisorKind::UpgradeToVisible6Ghz) => (
            "检测到附近存在强信号 6 GHz AP — 建议切换至 6 GHz！",
            "可避开 5 GHz 干扰与 DFS 雷达，建议首选频段设为 6 GHz。",
        ),

        (Language::En, BandAdvisorKind::FiveGhzDfsWarning) => (
            "5 GHz DFS radar channel in Gaming profile.",
            "Switch router to clean non-DFS 36-48 / 149-161 or 6 GHz to avoid 1-5s radar drops.",
        ),
        (Language::Ru, BandAdvisorKind::FiveGhzDfsWarning) => (
            "Вы на DFS-канале 5 ГГц (риск пауз от радаров).",
            "Для игр лучше выбрать не-DFS канал (36-48 / 149-161) или 6 ГГц.",
        ),
        (Language::Zh, BandAdvisorKind::FiveGhzDfsWarning) => (
            "当前处于 5 GHz DFS 雷达信道（游戏模式风险）。",
            "建议路由器固定非 DFS 信道（36-48 / 149-161）或升级至 6 GHz。",
        ),

        (Language::En, BandAdvisorKind::FiveGhzWeakNarrow80) => (
            "5 GHz 160 MHz has congestion/weak signal — try 80 MHz.",
            "80 MHz cuts noise floor & overlap in half, stabilizing TX Retry %.",
        ),
        (Language::Ru, BandAdvisorKind::FiveGhzWeakNarrow80) => (
            "Широкий 5 ГГц 160 МГц перегружен или слаб — попробуйте 80 МГц.",
            "80 МГц вдвое снижает помехи от соседей и стабилизирует TX Retry %.",
        ),
        (Language::Zh, BandAdvisorKind::FiveGhzWeakNarrow80) => (
            "5 GHz 160 MHz 存在干扰或信号偏弱 — 建议尝试 80 MHz。",
            "80 MHz 可减半邻频干扰并提升信噪比，降低重传波动。",
        ),

        (Language::En, BandAdvisorKind::FiveGhzClean) => (
            "5 GHz non-DFS channel is clean.",
            "Good link stability. 6 GHz would offer even lower interference if available.",
        ),
        (Language::Ru, BandAdvisorKind::FiveGhzClean) => (
            "Чистый не-DFS канал 5 ГГц — связь стабильна.",
            "Хороший результат; 6 ГГц даст ещё больше чистоты при наличии.",
        ),
        (Language::Zh, BandAdvisorKind::FiveGhzClean) => (
            "5 GHz 非 DFS 信道纯净稳定。",
            "当前链路表现良好；若支持 6 GHz 可进一步降低拥堵。",
        ),

        (Language::En, BandAdvisorKind::TwoFourGhzGamingRisk) => (
            "On 2.4 GHz — high Bluetooth/neighbor contention for gaming!",
            "Move to 5 GHz or 6 GHz; otherwise force 20 MHz width on Ch 1, 6, or 11.",
        ),
        (Language::Ru, BandAdvisorKind::TwoFourGhzGamingRisk) => (
            "Вы на 2.4 ГГц — высокий риск лагов от Bluetooth и соседей!",
            "Перейдите на 5/6 ГГц или хотя бы зафиксируйте ширину 20 МГц на канале 1/6/11.",
        ),
        (Language::Zh, BandAdvisorKind::TwoFourGhzGamingRisk) => (
            "当前位于 2.4 GHz — 易受蓝牙与邻频干扰导致游戏卡顿！",
            "强烈建议切换至 5/6 GHz；若仅用 2.4 GHz 请锁定 20 MHz 频宽。",
        ),
    }
}

pub fn param_advice_tip(lang: Language, kind: ParamAdviceKind) -> &'static str {
    match (lang, kind) {
        (Language::En, ParamAdviceKind::None) => "Configured cleanly for your profile.",
        (Language::Ru, ParamAdviceKind::None) => "Настроено оптимально для выбранного профиля.",
        (Language::Zh, ParamAdviceKind::None) => "当前配置符合所选调优策略。",

        (Language::En, ParamAdviceKind::Prefer6GhzOr5Ghz) => "Device Mgr: set Preferred Band -> 6 GHz (or 5 GHz) Preferred.",
        (Language::Ru, ParamAdviceKind::Prefer6GhzOr5Ghz) => "Диспетчер устр.: Preferred Band -> 6 GHz (или 5 GHz).",
        (Language::Zh, ParamAdviceKind::Prefer6GhzOr5Ghz) => "设备管理器：将 Preferred Band 设为优先 6 GHz 或 5 GHz。",

        (Language::En, ParamAdviceKind::ChannelWidth24Use20) => "Device Mgr: set 2.4GHz channel bandwidth -> 20 MHz Only.",
        (Language::Ru, ParamAdviceKind::ChannelWidth24Use20) => "Диспетчер устр.: 2.4GHz channel bandwidth -> 20 MHz (не 40/Auto).",
        (Language::Zh, ParamAdviceKind::ChannelWidth24Use20) => "设备管理器：将 2.4GHz 信道带宽设为仅 20 MHz。",

        (Language::En, ParamAdviceKind::ChannelWidthNarrowForWeakSignal) => "Signal < -67 dBm with retries: test capping 5/6GHz width in Device Mgr.",
        (Language::Ru, ParamAdviceKind::ChannelWidthNarrowForWeakSignal) => "Слабый сигнал + ретраи: попробуйте сузить ширину 5/6ГГц в свойствах.",
        (Language::Zh, ParamAdviceKind::ChannelWidthNarrowForWeakSignal) => "信号偏弱且存在重传：可尝试在属性中适当限制 5/6GHz 频宽。",

        (Language::En, ParamAdviceKind::RoamingTooHigh) => "Set Roaming Aggressiveness -> 1. Lowest for single-router setups.",
        (Language::Ru, ParamAdviceKind::RoamingTooHigh) => "Поставьте Roaming Aggressiveness -> 1. Lowest для одного роутера.",
        (Language::Zh, ParamAdviceKind::RoamingTooHigh) => "单路由环境建议将漫游主动性设为 1. Lowest。",

        (Language::En, ParamAdviceKind::IdlePowerAllowSleep) => "Set Idle Power Down Restriction -> Enabled to stop micro-sleep spikes.",
        (Language::Ru, ParamAdviceKind::IdlePowerAllowSleep) => "Включите Idle Power Down Restriction = Enabled против фризов сна.",
        (Language::Zh, ParamAdviceKind::IdlePowerAllowSleep) => "请开启 Idle Power Down Restriction 以防止网卡微休眠掉线。",

        (Language::En, ParamAdviceKind::RssDisabled) => "Enable Receive Side Scaling (RSS) for multi-core packet processing.",
        (Language::Ru, ParamAdviceKind::RssDisabled) => "Включите Receive Side Scaling (RSS) для многопоточной обработки.",
        (Language::Zh, ParamAdviceKind::RssDisabled) => "建议开启 Receive Side Scaling (RSS) 以提升多核收包效率。",

        (Language::En, ParamAdviceKind::RssBaseCoreZero) => "Base Processor Number = 0 shares Core 0 IRQs; try Core 2 or 4 for Gaming.",
        (Language::Ru, ParamAdviceKind::RssBaseCoreZero) => "Base Processor Number = 0 делит ядро 0 с ОС; для игр лучше 2 или 4.",
        (Language::Zh, ParamAdviceKind::RssBaseCoreZero) => "Base Processor Number 为 0 会与系统共享 0 号核心；游戏可尝试改 2 或 4。",

        (Language::En, ParamAdviceKind::LsoOnInGaming) => "Large Send Offload V2 bundles TCP bursts; test Disabled if micro-stuttering.",
        (Language::Ru, ParamAdviceKind::LsoOnInGaming) => "LSO V2 укрупняет TCP-пачки; в играх стоит проверить Disabled при микрофризах.",
        (Language::Zh, ParamAdviceKind::LsoOnInGaming) => "LSO V2 会合并 TCP 大包发送；若游戏有微卡顿可尝试设为 Disabled。",

        (Language::En, ParamAdviceKind::LsoOffInMaxSpeed) => "Enable LSO V2 (IPv4/IPv6) for lower CPU overhead in Max Speed profile.",
        (Language::Ru, ParamAdviceKind::LsoOffInMaxSpeed) => "Для макс. скорости включите Large Send Offload V2 (IPv4/IPv6).",
        (Language::Zh, ParamAdviceKind::LsoOffInMaxSpeed) => "极速吞吐模式下建议开启 Large Send Offload V2 以降低 CPU 占用。",

        (Language::En, ParamAdviceKind::ThroughputAccelOff) => "Enable Throughput Acceleration (WMM TXOP) for consistent burst scheduling.",
        (Language::Ru, ParamAdviceKind::ThroughputAccelOff) => "Включите Throughput Acceleration (WMM TXOP) в свойствах адаптера.",
        (Language::Zh, ParamAdviceKind::ThroughputAccelOff) => "建议开启 Throughput Acceleration (WMM TXOP) 提升调度效率。",

        (Language::En, ParamAdviceKind::WakeOnLanActive) => "Wake on Magic Packet/Pattern keeps standby filter active; optional Disabled.",
        (Language::Ru, ParamAdviceKind::WakeOnLanActive) => "Пробуждение по сети включено. Если Wake-on-WLAN не нужен, поставьте Disabled.",
        (Language::Zh, ParamAdviceKind::WakeOnLanActive) => "Wake on Magic/Pattern 处于开启状态；无需远程唤醒可关闭。",

        (Language::En, ParamAdviceKind::WirelessModeSuboptimal) => "Set Wireless Mode to 802.11be / Auto to avoid capping link speed.",
        (Language::Ru, ParamAdviceKind::WirelessModeSuboptimal) => "Установите Wireless Mode в 802.11be / Auto чтобы не резать стандарт.",
        (Language::Zh, ParamAdviceKind::WirelessModeSuboptimal) => "建议将无线模式设为 802.11be / Auto 以避免限制速率。",

        (Language::En, ParamAdviceKind::VendorPowerSaveOn) => "Disable LprxEnable / EnableUsbSS / PowerSavingMode to stop radio power dips.",
        (Language::Ru, ParamAdviceKind::VendorPowerSaveOn) => "Отключите LprxEnable / EnableUsbSS / PowerSavingMode в параметрах адаптера.",
        (Language::Zh, ParamAdviceKind::VendorPowerSaveOn) => "建议关闭 LprxEnable / EnableUsbSS / PowerSavingMode 避免射频降频。",
    }
}

pub fn param_hover_help(lang: Language, reg_key: &str, advice: ParamAdviceKind) -> &'static str {
    let kl = reg_key.to_ascii_lowercase();
    match lang {
        Language::Ru => {
            if kl == "preferredchanwidth2g" {
                "Ширина канала 2.4 ГГц. На 40 МГц часто ловит помехи от Bluetooth и соседей. На 5/6 ГГц не влияет; если играете на 2.4 ГГц — ставьте 20 MHz."
            } else if kl == "preferredchanwidth5g" || kl == "preferredchanwidth6g" {
                "Ширина канала 5/6 ГГц. Auto даёт макс. скорость (160/320 МГц). Если сигнал слабее -68 дБм и много ретраев — сужение вдвое убирает микролаги."
            } else if kl == "*rssbaseprocnumber" {
                if advice == ParamAdviceKind::RssBaseCoreZero {
                    "Совет (Игры): попробуйте 2 или 4. Ядро 0 перегружено системными прерываниями Windows; сдвиг на 2 или 4 снижает редкие DPC-фризы."
                } else {
                    "Стартовое ядро CPU для прерываний Wi-Fi (сейчас настроено не на нулевое ядро)."
                }
            } else if kl == "*rss" {
                "Receive Side Scaling распределяет входящие пакеты по нескольким ядрам CPU. Обязательно Enabled, иначе скорость и отклик упираются в 1 ядро."
            } else if kl == "*numrssqueues" || kl == "*rssprofile" {
                "Количество очередей и алгоритм балансировки RSS между ядрами процессора. Для современных ПК оптимально 4 очереди и NUMAScalingStatic."
            } else if kl == "*lsov2ipv4" || kl == "*lsov2ipv6" {
                if advice == ParamAdviceKind::LsoOnInGaming {
                    "Совет (Игры): попробуйте Disabled. LSO склеивает мелкие TCP-пакеты в пачки (полезно для торрентов/скачивания), но в играх может давать микро-джиттер."
                } else {
                    "Оптимально Enable для максимальной скорости: сетевая карта сама нарезает крупные TCP-блоки, снижая нагрузку на CPU."
                }
            } else if kl == "*wakeonmagicpacket" || kl == "*wakeonpattern" {
                if advice == ParamAdviceKind::WakeOnLanActive {
                    "Совет (Игры): можно поставить Disabled. Выключает фильтр ожидания сетевого пробуждения ПК — безвредная оптимизация для игр."
                } else {
                    "Пробуждение ПК по сети отключено (или разрешено в универсальном профиле)."
                }
            } else if kl == "*idlerestriction" || kl == "idlepowerdownrestriction" || kl == "uapsdsupport" {
                "Запрещает драйверу уводить Wi-Fi чип в микросон между пакетами. Главное лекарство от скачков пинга 50-150 мс в простое — должно быть Enabled (или U-APSD Off)."
            } else if kl == "stapreferredband" || kl == "preferredband" {
                "Предпочитаемый диапазон при первом поиске и роуминге. Для чистого эфира и Wi-Fi 7 выбирайте 6 GHz Band Preferred (или 5 GHz, если роутер без 6 ГГц)."
            } else if kl == "roampolicy" || kl == "roamaggressiveness" {
                "Насколько охотно адаптер ищет и переключается на другую точку доступа. Для домашнего одиночного роутера ставьте 1. Lowest, чтобы не ловить паузы при поиске."
            } else if kl == "enablewmmtxop" || kl == "throughputacceleration" {
                "Аппаратная пакетизация TXOP / ускорение WMM. Должно быть Enable (на Qualcomm это значение 0!). Без него падает стабильность и пропускная способность."
            } else if kl.contains("wirelessmode") {
                "Максимально разрешённый стандарт Wi-Fi на адаптере. Для Wi-Fi 7 выберите 802.11be (или Auto), иначе карта отрежет 6 ГГц или MLO."
            } else if kl.contains("checksumoffload") {
                "Переносит подсчёт контрольных сумм IP/TCP/UDP на чип Wi-Fi. Снижает нагрузку на CPU без вреда для пинга — лучше оставить Rx & Tx Enable."
            } else if kl == "networkaddress" {
                "Переопределение аппаратного MAC-адреса. Для обычной работы и приватности без проблем оставляйте пустым (по умолчанию)."
            } else if kl == "lprxenable" || kl == "enableusbss" || kl == "powersavingmode" {
                "Агрессивное энергосбережение чипа / USB-порта. Вызывает просадки скорости и спайки пинга; рекомендуется отключать."
            } else {
                param_advice_tip(lang, advice)
            }
        }
        Language::En => {
            if kl == "preferredchanwidth2g" {
                "2.4 GHz channel width. 40 MHz overlaps Bluetooth/neighbors. Unused on 5/6 GHz; if playing on 2.4 GHz, set 20 MHz Only."
            } else if kl == "preferredchanwidth5g" || kl == "preferredchanwidth6g" {
                "5/6 GHz width. Auto unlocks max speed (160/320 MHz). Only narrow if RSSI is weak (< -68 dBm) and TX Retry spikes."
            } else if kl == "*rssbaseprocnumber" {
                if advice == ParamAdviceKind::RssBaseCoreZero {
                    "Tip (Gaming): test Core 2 or 4. Core 0 is busy with OS/USB IRQs; shifting Wi-Fi IRQs can reduce micro-stutters."
                } else {
                    "First CPU core handling Wi-Fi interrupts (already shifted off Core 0)."
                }
            } else if kl == "*rss" {
                "Receive Side Scaling spreads packet processing across multiple CPU cores. Keep Enabled for full speed and low CPU load."
            } else if kl == "*numrssqueues" || kl == "*rssprofile" {
                "Number of CPU queues and RSS balancing policy. 4 queues + NUMAScalingStatic is ideal on modern CPUs."
            } else if kl == "*lsov2ipv4" || kl == "*lsov2ipv6" {
                if advice == ParamAdviceKind::LsoOnInGaming {
                    "Tip (Gaming): test Disabled. LSO bundles TCP packets into bursts (great for downloads), which can add slight burst jitter in games."
                } else {
                    "Keep Enable for peak throughput: offloads TCP segmentation from CPU to the NIC hardware."
                }
            } else if kl == "*wakeonmagicpacket" || kl == "*wakeonpattern" {
                if advice == ParamAdviceKind::WakeOnLanActive {
                    "Tip (Gaming): optional Disabled if you don't wake the PC over Wi-Fi — turns off the idle standby wake filter."
                } else {
                    "Wake-on-WLAN standby packet filter."
                }
            } else if kl == "*idlerestriction" || kl == "idlepowerdownrestriction" || kl == "uapsdsupport" {
                "Stops the radio from entering micro-sleep between packets. Critical to prevent 50-150 ms ping spikes — keep Enabled (U-APSD Off)."
            } else if kl == "stapreferredband" || kl == "preferredband" {
                "Band preference when connecting/roaming. Set 6 GHz Preferred (or 5 GHz) to avoid noisy 2.4 GHz."
            } else if kl == "roampolicy" || kl == "roamaggressiveness" {
                "How aggressively the NIC hunts for another AP. For a single router, set 1. Lowest to prevent scan pauses."
            } else if kl == "enablewmmtxop" || kl == "throughputacceleration" {
                "Hardware TXOP / WMM burst scheduling. Keep Enable (note: Qualcomm maps raw 0 to Enable)."
            } else if kl.contains("wirelessmode") {
                "Highest allowed Wi-Fi protocol on the NIC. Keep 802.11be / Auto for full Wi-Fi 7 & 6 GHz."
            } else if kl.contains("checksumoffload") {
                "Offloads IP/TCP/UDP checksums to the NIC hardware, reducing CPU load without adding lag — keep Rx & Tx Enable."
            } else {
                param_advice_tip(lang, advice)
            }
        }
        Language::Zh => {
            if kl == "preferredchanwidth2g" {
                "2.4 GHz 信道带宽。40 MHz 易与蓝牙/邻频冲突。连接 5/6 GHz 时此项无效；仅在 2.4 GHz 下建议锁定 20 MHz。"
            } else if kl == "preferredchanwidth5g" || kl == "preferredchanwidth6g" {
                "5/6 GHz 频宽。Auto 可跑满 160/320 MHz；仅在信号弱于 -68 dBm 且高重传时考虑适当收窄。"
            } else if kl == "*rssbaseprocnumber" {
                "Wi-Fi 网卡中断起始 CPU 核心。0 号核心系统中断繁忙，设为 2 或 4 有助于减少 DPC 微卡顿。"
            } else if kl == "*rss" {
                "接收端缩放将收包负载分散到多核 CPU。建议始终保持 Enabled。"
            } else if kl == "*lsov2ipv4" || kl == "*lsov2ipv6" {
                if advice == ParamAdviceKind::LsoOnInGaming {
                    "建议 (游戏模式)：可尝试设为 Disabled。LSO 会合并 TCP 大包（适合极速下载），在竞技游戏中可能增加轻微突发抖动。"
                } else {
                    "建议 Enable：由网卡硬件分担 TCP 分片，吞吐极高且省 CPU。"
                }
            } else if kl == "*wakeonmagicpacket" || kl == "*wakeonpattern" {
                if advice == ParamAdviceKind::WakeOnLanActive {
                    "建议 (游戏模式)：若无需无线唤醒电脑可改为 Disabled，以关闭空闲唤醒过滤。"
                } else {
                    "网络唤醒过滤已调整为低干扰状态。"
                }
            } else if kl == "*idlerestriction" || kl == "idlepowerdownrestriction" || kl == "uapsdsupport" {
                "阻止网卡在发包间隙微休眠，是消除 50-150ms 突刺的关键，务必保持 Enabled（或关闭 U-APSD）。"
            } else if kl == "stapreferredband" || kl == "preferredband" {
                "连接和漫游时的首选频段。建议设为主选 6 GHz（或 5 GHz）避开拥堵 2.4 GHz。"
            } else if kl == "roampolicy" || kl == "roamaggressiveness" {
                "主动寻找邻近热点的倾向。单台路由器环境下请设为 1. Lowest，避免游戏途中扫描卡顿。"
            } else if kl == "enablewmmtxop" || kl == "throughputacceleration" {
                "硬件 WMM TXOP 突发调度加速，建议保持 Enable（高通驱动中原始值 0 即为启用）。"
            } else if kl.contains("checksumoffload") {
                "由网卡硬件代算 IP/TCP/UDP 校验和以降低 CPU 占用且不增延迟，建议保持 Rx & Tx Enable。"
            } else {
                param_advice_tip(lang, advice)
            }
        }
    }
}

pub fn audit_hover_help(lang: Language, id: AuditCheckId) -> &'static str {
    match (lang, id) {
        (Language::Ru, AuditCheckId::BackgroundScan) => "Периодический поиск соседних сетей Windows (~раз в 60с) замораживает радиоканал на 50-200 мс. Включайте Игровой режим или Авто-Игровой.",
        (Language::Ru, AuditCheckId::WifiPowerPlan) => "Схема питания Windows для Wi-Fi. Энергосбережение снижает мощность передатчика и включает сон. Поставьте «Максимальная производительность».",
        (Language::Ru, AuditCheckId::PcieAspm) => "Энергосбережение шины PCIe (ASPM) переводит Wi-Fi карту в сон в простое, давая редкие пики пинга при пробуждении. Лучше «Откл.».",
        (Language::Ru, AuditCheckId::DriverIdlePower) => "Внутренний микросон драйвера (Idle Power Down / U-APSD). Если разрешён сон — появляются скачки задержки при малом трафике.",
        (Language::Ru, AuditCheckId::DriverRss) => "Receive Side Scaling (RSS) распределяет пакеты по ядрам процессора. Должно быть Enabled для гигабитных скоростей и ровного пинга.",
        (Language::Ru, AuditCheckId::DriverRoaming) => "Частый поиск точек доступа рвёт связь. Для одного домашнего роутера лучше 1. Lowest / Medium-Low.",
        (Language::Ru, AuditCheckId::VendorDriverTweaks) => "Фирменные настройки драйвера (WMM TXOP у Qualcomm, ScanDisable/LPRX у Intel, USB Suspend у Realtek) — напрямую влияют на джиттер.",
        (Language::Ru, AuditCheckId::DeliveryOptimization) => "Служба Windows 11 может фоново раздавать скачанные обновления другим ПК в сети или интернете, забивая канал и повышая Bufferbloat.",
        (Language::Ru, AuditCheckId::NetworkBloatware) => "Программы-«ускорители» (Killer, cFosSpeed, GameFirst, SmartByte) часто ломают планировщик пакетов и создают ложные скачки пинга.",
        (Language::Ru, AuditCheckId::ChannelDfsOrBand) => "2.4 ГГц страдает от помех Bluetooth/USB3, а каналы DFS (52-144) на 5 ГГц могут прерываться на 1-5 сек при обнаружении радара.",
        (Language::Ru, AuditCheckId::SecondaryStaLoop) => "Баг игр на Source 2 (CS2/Deadlock/Dota 2): опрос DualWifi вешает карту каждые 60с. Лечится параметром запуска +net_option DualWifi_Enable 0.",

        (Language::En | Language::Zh, id) => {
            let s = tr(lang);
            match id {
                AuditCheckId::BackgroundScan => s.audit_tip_bg_scan,
                AuditCheckId::WifiPowerPlan => s.audit_tip_wifi_power,
                AuditCheckId::PcieAspm => s.audit_tip_pcie_aspm,
                AuditCheckId::DriverIdlePower => s.audit_tip_driver_idle,
                AuditCheckId::DriverRss => s.audit_tip_driver_rss,
                AuditCheckId::DriverRoaming => s.audit_tip_driver_roam,
                AuditCheckId::VendorDriverTweaks => s.audit_tip_vendor_tweaks,
                AuditCheckId::DeliveryOptimization => s.audit_tip_delivery_opt,
                AuditCheckId::NetworkBloatware => s.audit_tip_bloatware,
                AuditCheckId::ChannelDfsOrBand => s.audit_tip_channel_band,
                AuditCheckId::SecondaryStaLoop => s.audit_tip_dual_sta,
            }
        }
    }
}

pub fn audit_click_hint(lang: Language, id: AuditCheckId) -> &'static str {
    match (lang, id) {
        (Language::Ru, AuditCheckId::BackgroundScan) => "Клик: Игровой режим",
        (Language::Ru, AuditCheckId::WifiPowerPlan | AuditCheckId::PcieAspm) => "Клик: Питание ↗",
        (
            Language::Ru,
            AuditCheckId::DriverIdlePower
            | AuditCheckId::DriverRss
            | AuditCheckId::DriverRoaming
            | AuditCheckId::VendorDriverTweaks,
        ) => "Клик: Свойства ↗",
        (Language::Ru, AuditCheckId::DeliveryOptimization) => "Клик: Параметры ↗",
        (Language::Ru, AuditCheckId::NetworkBloatware) => "Клик: Приложения ↗",
        (Language::Ru, AuditCheckId::ChannelDfsOrBand) => "Клик: Эфир и РФ →",
        (Language::Ru, AuditCheckId::SecondaryStaLoop) => "Клик: Копировать",

        (Language::En, AuditCheckId::BackgroundScan) => "Click: Gaming Mode",
        (Language::En, AuditCheckId::WifiPowerPlan | AuditCheckId::PcieAspm) => "Click: Power ↗",
        (
            Language::En,
            AuditCheckId::DriverIdlePower
            | AuditCheckId::DriverRss
            | AuditCheckId::DriverRoaming
            | AuditCheckId::VendorDriverTweaks,
        ) => "Click: Properties ↗",
        (Language::En, AuditCheckId::DeliveryOptimization) => "Click: Settings ↗",
        (Language::En, AuditCheckId::NetworkBloatware) => "Click: Apps ↗",
        (Language::En, AuditCheckId::ChannelDfsOrBand) => "Click: RF Tab →",
        (Language::En, AuditCheckId::SecondaryStaLoop) => "Click: Copy Fix",

        (Language::Zh, AuditCheckId::BackgroundScan) => "点击: 开关游戏模式",
        (Language::Zh, AuditCheckId::WifiPowerPlan | AuditCheckId::PcieAspm) => "点击: 电源选项 ↗",
        (
            Language::Zh,
            AuditCheckId::DriverIdlePower
            | AuditCheckId::DriverRss
            | AuditCheckId::DriverRoaming
            | AuditCheckId::VendorDriverTweaks,
        ) => "点击: 网卡属性 ↗",
        (Language::Zh, AuditCheckId::DeliveryOptimization) => "点击: 系统设置 ↗",
        (Language::Zh, AuditCheckId::NetworkBloatware) => "点击: 应用管理 ↗",
        (Language::Zh, AuditCheckId::ChannelDfsOrBand) => "点击: 射频页 →",
        (Language::Zh, AuditCheckId::SecondaryStaLoop) => "点击: 复制命令",
    }
}
