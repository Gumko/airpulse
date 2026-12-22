use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{PCWSTR, w};

const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("AirPulse");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Ru,
    Zh,
}

impl Language {
    pub fn detect_system() -> Self {
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        let primary = lang_id & 0x03FF;
        match primary {
            0x19 => Language::Ru, // LANG_RUSSIAN
            0x04 => Language::Zh, // LANG_CHINESE
            _ => Language::En,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Language::En => "EN",
            Language::Ru => "RU",
            Language::Zh => "中文",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Language::En => Language::Ru,
            Language::Ru => Language::Zh,
            Language::Zh => Language::En,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayIconStyle {
    SignalDot,
    PingMs,
    RssiDbm,
}

impl TrayIconStyle {
    pub fn next(self) -> Self {
        match self {
            TrayIconStyle::SignalDot => TrayIconStyle::PingMs,
            TrayIconStyle::PingMs => TrayIconStyle::RssiDbm,
            TrayIconStyle::RssiDbm => TrayIconStyle::SignalDot,
        }
    }
}

pub const WAN_PRESETS: &[(&str, &str)] = &[
    ("1.1.1.1", "Cloudflare"),
    ("8.8.8.8", "Google"),
    ("9.9.9.9", "Quad9"),
    ("223.5.5.5", "AliDNS"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarWidgetMode {
    Sparkline,
    Compact,
    Minimal,
}

impl TaskbarWidgetMode {
    pub fn next(self) -> Self {
        match self {
            TaskbarWidgetMode::Sparkline => TaskbarWidgetMode::Compact,
            TaskbarWidgetMode::Compact => TaskbarWidgetMode::Minimal,
            TaskbarWidgetMode::Minimal => TaskbarWidgetMode::Sparkline,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdviceProfile {
    Gaming,
    Balanced,
    MaxSpeed,
}

impl AdviceProfile {
    pub fn next(self) -> Self {
        match self {
            AdviceProfile::Gaming => AdviceProfile::Balanced,
            AdviceProfile::Balanced => AdviceProfile::MaxSpeed,
            AdviceProfile::MaxSpeed => AdviceProfile::Gaming,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

fn default_widget_mode() -> TaskbarWidgetMode {
    TaskbarWidgetMode::Sparkline
}

fn default_advice_profile() -> AdviceProfile {
    AdviceProfile::Gaming
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: Language,
    pub tray_style: TrayIconStyle,
    pub wan_target: String,
    pub gateway_spike_ms: f32,
    pub wan_spike_ms: f32,
    pub poll_interval_ms: u64,
    #[serde(default = "default_true")]
    pub taskbar_widget: bool,
    #[serde(default = "default_false")]
    pub show_tray_icon: bool,
    #[serde(default = "default_widget_mode")]
    pub widget_mode: TaskbarWidgetMode,
    #[serde(default = "default_advice_profile")]
    pub advice_profile: AdviceProfile,
    #[serde(default = "default_false")]
    pub auto_gaming_mode: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::detect_system(),
            tray_style: TrayIconStyle::SignalDot,
            wan_target: "1.1.1.1".to_string(),
            gateway_spike_ms: 15.0,
            wan_spike_ms: 50.0,
            poll_interval_ms: 1000,
            taskbar_widget: true,
            show_tray_icon: false,
            widget_mode: TaskbarWidgetMode::Sparkline,
            advice_profile: AdviceProfile::Gaming,
            auto_gaming_mode: false,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("AirPulse").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(&path, json);
        }
    }

    pub fn cycle_wan_target(&mut self) {
        let idx = WAN_PRESETS
            .iter()
            .position(|(ip, _)| *ip == self.wan_target)
            .map(|i| (i + 1) % WAN_PRESETS.len())
            .unwrap_or(0);
        self.wan_target = WAN_PRESETS[idx].0.to_string();
    }
}

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut size = 0u32;
        let exists = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, None, None, Some(&mut size)).is_ok();
        let _ = RegCloseKey(hkey);
        exists && size > 2
    }
}

pub fn set_autostart_enabled(enabled: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_WRITE, &mut hkey).is_err() {
            return false;
        }
        let ok = if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.display());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            RegDeleteValueW(hkey, RUN_VALUE_NAME).is_ok()
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}
