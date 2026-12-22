use crate::config::AdviceProfile;
use crate::model::{
    AdapterDriverProfile, AdapterParamInfo, AuditCheck, AuditCheckId, AuditStatus, ParamAdviceKind,
    RfStatsSnapshot, WifiBand, WifiSnapshot,
};
use std::mem::size_of;
use windows::Win32::Foundation::{CloseHandle, HLOCAL, LocalFree};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
    RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{GUID, PCWSTR, PWSTR, w};

// Windows Power Setting GUIDs
const SUBGROUP_WIRELESS: GUID = GUID::from_u128(0x19cbb8fa_5279_450e_9fac_8a3d5fedd0c1);
const SETTING_WIRELESS_POWER: GUID = GUID::from_u128(0x12bbebe6_58d6_4636_95bb_3217ef867c1a);

const SUBGROUP_PCIE: GUID = GUID::from_u128(0x501a4d13_42af_4429_9fd1_a8218c268e20);
const SETTING_PCIE_ASPM: GUID = GUID::from_u128(0xee12f906_d277_404b_b6da_e5fa1a576df5);

const NET_CLASS_KEY: PCWSTR =
    w!("SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e972-e325-11ce-bfc1-08002be10318}");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterVendor {
    Intel,
    Qualcomm,
    Realtek,
    MediaTek,
    Other,
}

pub fn detect_vendor(adapter_name: &str) -> AdapterVendor {
    let lower = adapter_name.to_ascii_lowercase();
    if lower.contains("intel") || lower.contains("killer") || lower.contains("be200") || lower.contains("ax2") {
        AdapterVendor::Intel
    } else if lower.contains("qualcomm") || lower.contains("fastconnect") || lower.contains("qcn") {
        AdapterVendor::Qualcomm
    } else if lower.contains("realtek") || lower.contains("rtl") {
        AdapterVendor::Realtek
    } else if lower.contains("mediatek") || lower.contains("mt79") || lower.contains("rz6") {
        AdapterVendor::MediaTek
    } else {
        AdapterVendor::Other
    }
}

/// Runs a zero-process, read-only native Win32 audit of Windows Wi-Fi & low-latency settings.
pub fn run_adapter_audit(
    wifi: &WifiSnapshot,
    rf: &RfStatsSnapshot,
    dual_sta_loop_detected: bool,
    profile: AdviceProfile,
) -> (Vec<AuditCheck>, Vec<String>, AdapterDriverProfile) {
    let mut checks = Vec::with_capacity(11);
    let vendor = detect_vendor(&wifi.adapter_name);

    // 1. Background Scan status
    checks.push(match wifi.background_scan_enabled {
        Some(false) => AuditCheck {
            id: AuditCheckId::BackgroundScan,
            status: AuditStatus::Pass,
            value: "Paused".to_string(),
        },
        Some(true) => AuditCheck {
            id: AuditCheckId::BackgroundScan,
            status: AuditStatus::Warn,
            value: "Active".to_string(),
        },
        None => AuditCheck {
            id: AuditCheckId::BackgroundScan,
            status: AuditStatus::Unknown,
            value: "-".to_string(),
        },
    });

    // 2. Windows Power Plan: Wireless Adapter Power Saving Mode
    checks.push(audit_power_setting(
        AuditCheckId::WifiPowerPlan,
        &SUBGROUP_WIRELESS,
        &SETTING_WIRELESS_POWER,
        |idx| match idx {
            0 => (AuditStatus::Pass, "Max Performance".to_string()),
            1 => (AuditStatus::Warn, "Low Power Saving".to_string()),
            2 => (AuditStatus::Issue, "Medium Power Saving".to_string()),
            3 => (AuditStatus::Issue, "Max Power Saving".to_string()),
            v => (AuditStatus::Unknown, format!("Mode {}", v)),
        },
    ));

    // 3. Windows Power Plan: PCIe Link State Power Management (ASPM)
    checks.push(audit_power_setting(
        AuditCheckId::PcieAspm,
        &SUBGROUP_PCIE,
        &SETTING_PCIE_ASPM,
        |idx| match idx {
            0 => (AuditStatus::Pass, "Off".to_string()),
            1 => (AuditStatus::Warn, "Moderate".to_string()),
            2 => (AuditStatus::Issue, "Max Power Saving".to_string()),
            v => (AuditStatus::Unknown, format!("Mode {}", v)),
        },
    ));

    // 4-7. Active Wi-Fi Adapter Registry Properties (Qualcomm / Intel / MediaTek / Realtek)
    let drv = inspect_adapter_registry(&wifi.adapter_guid, vendor, wifi, rf, profile);
    checks.push(drv.idle_power);
    checks.push(drv.rss);
    checks.push(drv.roaming);
    checks.push(drv.vendor_tweaks);

    // 8. Windows 11 Delivery Optimization P2P check
    checks.push(audit_delivery_optimization());

    // 9. Known Lag-Inducing Network Bloatware check (Killer / cFosSpeed / GameFirst / SmartByte)
    let bloat = detect_network_bloatware();
    checks.push(if bloat.is_empty() {
        AuditCheck {
            id: AuditCheckId::NetworkBloatware,
            status: AuditStatus::Pass,
            value: "Clean".to_string(),
        }
    } else {
        AuditCheck {
            id: AuditCheckId::NetworkBloatware,
            status: AuditStatus::Issue,
            value: bloat.join(", "),
        }
    });

    // 10. Band & DFS risk check
    checks.push(if !wifi.connected {
        AuditCheck {
            id: AuditCheckId::ChannelDfsOrBand,
            status: AuditStatus::Unknown,
            value: "-".to_string(),
        }
    } else if wifi.band == WifiBand::Band24Ghz {
        AuditCheck {
            id: AuditCheckId::ChannelDfsOrBand,
            status: AuditStatus::Issue,
            value: format!("2.4 GHz Ch {}", wifi.channel),
        }
    } else if rf.is_dfs {
        AuditCheck {
            id: AuditCheckId::ChannelDfsOrBand,
            status: AuditStatus::Warn,
            value: format!("DFS Ch {}", wifi.channel),
        }
    } else {
        AuditCheck {
            id: AuditCheckId::ChannelDfsOrBand,
            status: AuditStatus::Pass,
            value: if rf.bss_available {
                format!("Clean {} Ch {}", wifi.band.short_label(), wifi.channel)
            } else {
                format!("{} Ch {}", wifi.band.short_label(), wifi.channel)
            },
        }
    });

    // 11. Secondary STA / DualWifi loop detector
    checks.push(if dual_sta_loop_detected {
        AuditCheck {
            id: AuditCheckId::SecondaryStaLoop,
            status: AuditStatus::Issue,
            value: "Event 8002 Loop!".to_string(),
        }
    } else {
        AuditCheck {
            id: AuditCheckId::SecondaryStaLoop,
            status: AuditStatus::Pass,
            value: "Clean".to_string(),
        }
    });

    (checks, bloat, drv.profile)
}

fn audit_power_setting<F>(
    id: AuditCheckId,
    subgroup: &GUID,
    setting: &GUID,
    classify: F,
) -> AuditCheck
where
    F: FnOnce(u32) -> (AuditStatus, String),
{
    unsafe {
        let mut scheme_ptr: *mut GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut scheme_ptr).0 != 0 || scheme_ptr.is_null() {
            return AuditCheck {
                id,
                status: AuditStatus::Unknown,
                value: "-".to_string(),
            };
        }

        let mut val = 0u32;
        let err = PowerReadACValueIndex(
            None,
            Some(scheme_ptr as *const GUID),
            Some(subgroup as *const GUID),
            Some(setting as *const GUID),
            &mut val,
        );
        let _ = LocalFree(HLOCAL(scheme_ptr as *mut _));

        if err.0 == 0 {
            let (status, value) = classify(val);
            AuditCheck { id, status, value }
        } else {
            AuditCheck {
                id,
                status: AuditStatus::Unknown,
                value: "-".to_string(),
            }
        }
    }
}

struct DriverAudit {
    idle_power: AuditCheck,
    rss: AuditCheck,
    roaming: AuditCheck,
    vendor_tweaks: AuditCheck,
    profile: AdapterDriverProfile,
}

fn inspect_adapter_registry(
    target_guid: &str,
    vendor: AdapterVendor,
    wifi: &WifiSnapshot,
    rf: &RfStatsSnapshot,
    profile: AdviceProfile,
) -> DriverAudit {
    let mut out = DriverAudit {
        idle_power: AuditCheck {
            id: AuditCheckId::DriverIdlePower,
            status: AuditStatus::Unknown,
            value: "-".to_string(),
        },
        rss: AuditCheck {
            id: AuditCheckId::DriverRss,
            status: AuditStatus::Unknown,
            value: "-".to_string(),
        },
        roaming: AuditCheck {
            id: AuditCheckId::DriverRoaming,
            status: AuditStatus::Unknown,
            value: "-".to_string(),
        },
        vendor_tweaks: AuditCheck {
            id: AuditCheckId::VendorDriverTweaks,
            status: AuditStatus::Unknown,
            value: "-".to_string(),
        },
        profile: AdapterDriverProfile {
            pnp_instance_id: read_pnp_instance_id(target_guid).unwrap_or_default(),
            ..Default::default()
        },
    };

    if target_guid.is_empty() {
        return out;
    }

    unsafe {
        let mut class_key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            NET_CLASS_KEY,
            0,
            KEY_READ,
            &mut class_key,
        )
        .is_err()
        {
            return out;
        }

        let mut idx = 0u32;
        let mut name_buf = [0u16; 64];
        loop {
            let mut name_len = name_buf.len() as u32;
            let enum_res = RegEnumKeyExW(
                class_key,
                idx,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                PWSTR::null(),
                None,
                None,
            );
            if enum_res.is_err() {
                break;
            }
            idx += 1;

            let sub_name = &name_buf[..name_len as usize];
            if sub_name.len() != 4 || !sub_name.iter().all(|c| *c >= b'0' as u16 && *c <= b'9' as u16) {
                continue;
            }

            let mut sub_z = Vec::with_capacity(sub_name.len() + 1);
            sub_z.extend_from_slice(sub_name);
            sub_z.push(0);

            let mut sub_key = HKEY::default();
            if RegOpenKeyExW(
                class_key,
                PCWSTR(sub_z.as_ptr()),
                0,
                KEY_READ,
                &mut sub_key,
            )
            .is_err()
            {
                continue;
            }

            let guid_val = reg_read_string(sub_key, w!("NetCfgInstanceId"));
            let matched = guid_val
                .as_deref()
                .map(|g| g.eq_ignore_ascii_case(target_guid))
                .unwrap_or(false);

            if matched {
                out.profile.driver_version =
                    reg_read_string(sub_key, w!("DriverVersion")).unwrap_or_default();
                out.profile.driver_date =
                    reg_read_string(sub_key, w!("DriverDate")).unwrap_or_default();
                out.profile.params = enum_ndi_params(sub_key, wifi, rf, profile);

                // 1. Idle Power Down Restriction (Qualcomm *IdleRestriction / IdlePowerDownRestriction) / uAPSDSupport
                if let Some(v) = reg_read_int(sub_key, w!("*IdleRestriction"))
                    .or_else(|| reg_read_int(sub_key, w!("IdlePowerDownRestriction")))
                {
                    out.idle_power = if v >= 1 {
                        AuditCheck {
                            id: AuditCheckId::DriverIdlePower,
                            status: AuditStatus::Pass,
                            value: "Restricted (No Sleep)".to_string(),
                        }
                    } else {
                        AuditCheck {
                            id: AuditCheckId::DriverIdlePower,
                            status: AuditStatus::Issue,
                            value: "Sleep Allowed".to_string(),
                        }
                    };
                } else if let Some(v) = reg_read_int(sub_key, w!("uAPSDSupport")) {
                    out.idle_power = if v == 0 {
                        AuditCheck {
                            id: AuditCheckId::DriverIdlePower,
                            status: AuditStatus::Pass,
                            value: "U-APSD Off".to_string(),
                        }
                    } else {
                        AuditCheck {
                            id: AuditCheckId::DriverIdlePower,
                            status: AuditStatus::Warn,
                            value: "U-APSD On".to_string(),
                        }
                    };
                }

                // 2. Receive Side Scaling (*RSS)
                if let Some(v) = reg_read_int(sub_key, w!("*RSS")) {
                    out.rss = if v >= 1 {
                        AuditCheck {
                            id: AuditCheckId::DriverRss,
                            status: AuditStatus::Pass,
                            value: "Enabled".to_string(),
                        }
                    } else {
                        AuditCheck {
                            id: AuditCheckId::DriverRss,
                            status: AuditStatus::Issue,
                            value: "Disabled".to_string(),
                        }
                    };
                }

                // 3. Roaming Aggressiveness (Qualcomm: roamPolicy/RoamAggressiveness, Intel: RoamingPreferredBandType/RoamAggressiveness)
                if let Some(v) = reg_read_int(sub_key, w!("RoamAggressiveness"))
                    .or_else(|| reg_read_int(sub_key, w!("roamPolicy")))
                {
                    out.roaming = match v {
                        0 | 1 => AuditCheck {
                            id: AuditCheckId::DriverRoaming,
                            status: AuditStatus::Pass,
                            value: "Lowest".to_string(),
                        },
                        2 => AuditCheck {
                            id: AuditCheckId::DriverRoaming,
                            status: AuditStatus::Pass,
                            value: "Medium-Low".to_string(),
                        },
                        3 => AuditCheck {
                            id: AuditCheckId::DriverRoaming,
                            status: AuditStatus::Warn,
                            value: "Medium".to_string(),
                        },
                        _ => AuditCheck {
                            id: AuditCheckId::DriverRoaming,
                            status: AuditStatus::Issue,
                            value: "Aggressive".to_string(),
                        },
                    };
                }

                // 4. Vendor-specific low-latency driver checks
                out.vendor_tweaks = match vendor {
                    AdapterVendor::Intel => {
                        let s_low = reg_read_int(sub_key, w!("ScanDisableOnLowTraffic")).unwrap_or(0);
                        let s_qos = reg_read_int(sub_key, w!("ScanDisableOnLowLatencyOrQos")).unwrap_or(0);
                        let lprx = reg_read_int(sub_key, w!("LprxEnable"));
                        if lprx == Some(1) {
                            AuditCheck {
                                id: AuditCheckId::VendorDriverTweaks,
                                status: AuditStatus::Warn,
                                value: "Intel LprxEnable=1".to_string(),
                            }
                        } else if s_low >= 1 && s_qos >= 1 {
                            AuditCheck {
                                id: AuditCheckId::VendorDriverTweaks,
                                status: AuditStatus::Pass,
                                value: "Intel ScanDisabled".to_string(),
                            }
                        } else {
                            AuditCheck {
                                id: AuditCheckId::VendorDriverTweaks,
                                status: AuditStatus::Warn,
                                value: "Intel BG Scan Open".to_string(),
                            }
                        }
                    }
                    AdapterVendor::Qualcomm => {
                        // Look up via parsed Ndi\params first because FastConnect 7800 maps enableWmmTxop=0 to "Enable"
                        if let Some(p) = out
                            .profile
                            .params
                            .iter()
                            .find(|p| p.reg_key == "enableWmmTxop" || p.reg_key == "ThroughputAcceleration")
                        {
                            let enabled = is_label_enabled(&p.display_value, &p.raw_value);
                            if enabled {
                                AuditCheck {
                                    id: AuditCheckId::VendorDriverTweaks,
                                    status: AuditStatus::Pass,
                                    value: "QCA Accel On".to_string(),
                                }
                            } else {
                                AuditCheck {
                                    id: AuditCheckId::VendorDriverTweaks,
                                    status: AuditStatus::Warn,
                                    value: "QCA Accel Off".to_string(),
                                }
                            }
                        } else {
                            AuditCheck {
                                id: AuditCheckId::VendorDriverTweaks,
                                status: AuditStatus::Pass,
                                value: "QCA Standard".to_string(),
                            }
                        }
                    }
                    AdapterVendor::Realtek | AdapterVendor::MediaTek => {
                        let usb_ss = reg_read_int(sub_key, w!("EnableUsbSS"));
                        let roam_sens = reg_read_int(sub_key, w!("RegROAMSensitiveLevel"));
                        if usb_ss == Some(1) {
                            AuditCheck {
                                id: AuditCheckId::VendorDriverTweaks,
                                status: AuditStatus::Issue,
                                value: "EnableUsbSS=1".to_string(),
                            }
                        } else if let Some(lvl) = roam_sens {
                            if lvl >= 100 {
                                AuditCheck {
                                    id: AuditCheckId::VendorDriverTweaks,
                                    status: AuditStatus::Pass,
                                    value: "Roam Locked".to_string(),
                                }
                            } else {
                                AuditCheck {
                                    id: AuditCheckId::VendorDriverTweaks,
                                    status: AuditStatus::Warn,
                                    value: format!("RoamSens={}", lvl),
                                }
                            }
                        } else {
                            AuditCheck {
                                id: AuditCheckId::VendorDriverTweaks,
                                status: AuditStatus::Pass,
                                value: "Standard".to_string(),
                            }
                        }
                    }
                    AdapterVendor::Other => AuditCheck {
                        id: AuditCheckId::VendorDriverTweaks,
                        status: AuditStatus::Unknown,
                        value: "-".to_string(),
                    },
                };

                let _ = RegCloseKey(sub_key);
                break;
            }

            let _ = RegCloseKey(sub_key);
        }

        let _ = RegCloseKey(class_key);
    }

    out
}

fn audit_delivery_optimization() -> AuditCheck {
    let policy_mode = read_hklm_dword(
        w!("SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization"),
        w!("DODownloadMode"),
    );
    let cfg_mode = read_hklm_dword(
        w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Config"),
        w!("DODownloadMode"),
    );
    let mode = policy_mode.or(cfg_mode);
    match mode {
        Some(0 | 99 | 100) => AuditCheck {
            id: AuditCheckId::DeliveryOptimization,
            status: AuditStatus::Pass,
            value: "HTTP Only / Off".to_string(),
        },
        Some(m @ (1..=3)) => AuditCheck {
            id: AuditCheckId::DeliveryOptimization,
            status: AuditStatus::Warn,
            value: format!("P2P Active (Mode {})", m),
        },
        Some(m) => AuditCheck {
            id: AuditCheckId::DeliveryOptimization,
            status: AuditStatus::Pass,
            value: format!("Mode {}", m),
        },
        // Default on Windows 11 when unset is P2P on LAN (mode 1)
        None => AuditCheck {
            id: AuditCheckId::DeliveryOptimization,
            status: AuditStatus::Warn,
            value: "Default (LAN P2P)".to_string(),
        },
    }
}

fn read_hklm_dword(subkey: PCWSTR, name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let val = reg_read_int(hkey, name);
        let _ = RegCloseKey(hkey);
        val
    }
}

fn detect_network_bloatware() -> Vec<String> {
    let mut found = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..end]).to_ascii_lowercase();

                let label = if exe.contains("killercontrolcenter") || exe.contains("killernetwork") {
                    Some("Killer Suite")
                } else if exe.contains("cfosspeed") {
                    Some("cFosSpeed")
                } else if exe.contains("gamefirst") {
                    Some("ASUS GameFirst")
                } else if exe.contains("smartbyte") {
                    Some("Dell SmartByte")
                } else if exe.contains("dragoncenter") {
                    Some("MSI DragonCenter")
                } else {
                    None
                };

                if let Some(name) = label {
                    let s = name.to_string();
                    if !found.contains(&s) {
                        found.push(s);
                    }
                }

                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    found
}

unsafe fn reg_read_string(hkey: HKEY, name: PCWSTR) -> Option<String> {
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    if unsafe { RegQueryValueExW(hkey, name, None, Some(&mut ty), None, Some(&mut size)) }.is_err()
        || size == 0
    {
        return None;
    }
    if ty != REG_SZ {
        return None;
    }
    let mut buf = vec![0u16; (size as usize / 2) + 1];
    if unsafe {
        RegQueryValueExW(
            hkey,
            name,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
    }
    .is_err()
    {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

unsafe fn reg_read_int(hkey: HKEY, name: PCWSTR) -> Option<u32> {
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    if unsafe { RegQueryValueExW(hkey, name, None, Some(&mut ty), None, Some(&mut size)) }.is_err()
        || size == 0
    {
        return None;
    }
    if ty == REG_DWORD && size >= 4 {
        let mut val = 0u32;
        if unsafe {
            RegQueryValueExW(
                hkey,
                name,
                None,
                Some(&mut ty),
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut size),
            )
        }
        .is_ok()
        {
            return Some(val);
        }
    } else if ty == REG_SZ {
        if let Some(s) = unsafe { reg_read_string(hkey, name) } {
            return s.trim().parse::<u32>().ok();
        }
    }
    None
}

unsafe fn reg_read_value_str(hkey: HKEY, name: PCWSTR) -> Option<String> {
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    if unsafe { RegQueryValueExW(hkey, name, None, Some(&mut ty), None, Some(&mut size)) }.is_err()
        || size == 0
    {
        return None;
    }
    if ty == REG_SZ {
        unsafe { reg_read_string(hkey, name) }
    } else if ty == REG_DWORD && size >= 4 {
        let mut val = 0u32;
        if unsafe {
            RegQueryValueExW(
                hkey,
                name,
                None,
                Some(&mut ty),
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut size),
            )
        }
        .is_ok()
        {
            Some(val.to_string())
        } else {
            None
        }
    } else {
        None
    }
}

fn read_pnp_instance_id(target_guid: &str) -> Option<String> {
    if target_guid.is_empty() {
        return None;
    }
    let path = format!(
        "SYSTEM\\CurrentControlSet\\Control\\Network\\{{4D36E972-E325-11CE-BFC1-08002BE10318}}\\{}\\Connection",
        target_guid
    );
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let val = reg_read_string(hkey, w!("PnpInstanceID"));
        let _ = RegCloseKey(hkey);
        val
    }
}

unsafe fn enum_ndi_params(
    sub_key: HKEY,
    wifi: &WifiSnapshot,
    rf: &RfStatsSnapshot,
    profile: AdviceProfile,
) -> Vec<AdapterParamInfo> {
    let mut params = Vec::new();
    let mut ndi_key = HKEY::default();
    if unsafe { RegOpenKeyExW(sub_key, w!("Ndi\\params"), 0, KEY_READ, &mut ndi_key) }.is_err() {
        return params;
    }

    let mut idx = 0u32;
    let mut name_buf = [0u16; 128];
    let mut sortable: Vec<(u8, AdapterParamInfo)> = Vec::new();

    loop {
        let mut name_len = name_buf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                ndi_key,
                idx,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                PWSTR::null(),
                None,
                None,
            )
        };
        if res.is_err() {
            break;
        }
        idx += 1;

        let param_slice = &name_buf[..name_len as usize];
        let reg_key = String::from_utf16_lossy(param_slice);
        let mut param_z = Vec::with_capacity(param_slice.len() + 1);
        param_z.extend_from_slice(param_slice);
        param_z.push(0);

        let mut p_key = HKEY::default();
        if unsafe { RegOpenKeyExW(ndi_key, PCWSTR(param_z.as_ptr()), 0, KEY_READ, &mut p_key) }
            .is_err()
        {
            continue;
        }

        let display_name = unsafe { reg_read_value_str(p_key, w!("ParamDesc")) }
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| reg_key.clone());
        let default_value = unsafe { reg_read_value_str(p_key, w!("default")) }.unwrap_or_default();
        let raw_value = unsafe { reg_read_value_str(sub_key, PCWSTR(param_z.as_ptr())) }
            .unwrap_or_else(|| default_value.clone());

        let mut enum_label = None;
        if !raw_value.is_empty() {
            let mut enum_key = HKEY::default();
            if unsafe { RegOpenKeyExW(p_key, w!("enum"), 0, KEY_READ, &mut enum_key) }.is_ok() {
                let raw_z: Vec<u16> = raw_value.encode_utf16().chain(std::iter::once(0)).collect();
                enum_label = unsafe { reg_read_value_str(enum_key, PCWSTR(raw_z.as_ptr())) };
                let _ = unsafe { RegCloseKey(enum_key) };
            }
        }
        let _ = unsafe { RegCloseKey(p_key) };

        let display_value = enum_label
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if raw_value.is_empty() {
                    "-".to_string()
                } else {
                    raw_value.clone()
                }
            });

        let (status, advice, prio) = classify_adapter_param(
            &reg_key,
            &display_name,
            &raw_value,
            &display_value,
            profile,
            wifi,
            rf,
        );

        let sev_rank: u8 = match status {
            AuditStatus::Issue => 0,
            AuditStatus::Warn => 1,
            AuditStatus::Pass => 2,
            AuditStatus::Unknown => 3,
        };
        sortable.push((
            sev_rank.saturating_mul(16).saturating_add(prio),
            AdapterParamInfo {
                reg_key,
                display_name,
                raw_value,
                display_value,
                default_value,
                status,
                advice,
            },
        ));
    }

    let _ = unsafe { RegCloseKey(ndi_key) };

    sortable.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.display_name.to_lowercase().cmp(&b.1.display_name.to_lowercase()))
    });
    params.extend(sortable.into_iter().map(|(_, p)| p));
    params
}

fn is_label_enabled(display: &str, raw: &str) -> bool {
    let lower = display.to_ascii_lowercase();
    if lower.contains("disable") || lower.contains("выкл") || lower == "off" {
        return false;
    }
    if lower.contains("enable") || lower.contains("вкл") || lower == "on" {
        return true;
    }
    raw.trim() != "0"
}

pub fn classify_adapter_param(
    reg_key: &str,
    _display_name: &str,
    raw_value: &str,
    display_value: &str,
    profile: AdviceProfile,
    wifi: &WifiSnapshot,
    rf: &RfStatsSnapshot,
) -> (AuditStatus, ParamAdviceKind, u8) {
    let kl = reg_key.to_ascii_lowercase();
    let dl = display_value.to_ascii_lowercase();

    if kl == "*idlerestriction" || kl == "idlepowerdownrestriction" || kl == "uapsdsupport" {
        let good = if kl == "uapsdsupport" {
            !is_label_enabled(display_value, raw_value)
        } else {
            is_label_enabled(display_value, raw_value)
        };
        return if good {
            (AuditStatus::Pass, ParamAdviceKind::None, 1)
        } else {
            (AuditStatus::Issue, ParamAdviceKind::IdlePowerAllowSleep, 1)
        };
    }

    if kl == "*rss" {
        return if is_label_enabled(display_value, raw_value) {
            (AuditStatus::Pass, ParamAdviceKind::None, 2)
        } else {
            (AuditStatus::Issue, ParamAdviceKind::RssDisabled, 2)
        };
    }

    if kl == "*rssbaseprocnumber" {
        let core = raw_value.trim().parse::<u32>().unwrap_or(0);
        if core == 0 && profile == AdviceProfile::Gaming {
            return (AuditStatus::Warn, ParamAdviceKind::RssBaseCoreZero, 4);
        }
        return (AuditStatus::Pass, ParamAdviceKind::None, 6);
    }

    if kl == "roampolicy" || kl == "roamaggressiveness" {
        let lvl = raw_value.trim().parse::<u32>().unwrap_or(3);
        return match lvl {
            0..=2 => (AuditStatus::Pass, ParamAdviceKind::None, 2),
            3 if profile == AdviceProfile::Gaming => (AuditStatus::Warn, ParamAdviceKind::RoamingTooHigh, 2),
            3 => (AuditStatus::Pass, ParamAdviceKind::None, 2),
            _ => (AuditStatus::Issue, ParamAdviceKind::RoamingTooHigh, 2),
        };
    }

    if kl == "stapreferredband" || kl == "preferredband" {
        if dl.contains("6") || dl.contains("5") {
            return (AuditStatus::Pass, ParamAdviceKind::None, 1);
        }
        return (AuditStatus::Warn, ParamAdviceKind::Prefer6GhzOr5Ghz, 1);
    }

    if kl == "preferredchanwidth2g" {
        if dl.contains("20") {
            return (AuditStatus::Pass, ParamAdviceKind::None, 3);
        }
        if wifi.connected && wifi.band == WifiBand::Band24Ghz {
            return (AuditStatus::Warn, ParamAdviceKind::ChannelWidth24Use20, 3);
        }
        return (AuditStatus::Pass, ParamAdviceKind::None, 5);
    }

    if kl == "preferredchanwidth5g" || kl == "preferredchanwidth6g" {
        let weak_wide = wifi.connected
            && ((wifi.band == WifiBand::Band6Ghz && kl.ends_with("6g"))
                || (wifi.band == WifiBand::Band5Ghz && kl.ends_with("5g")))
            && wifi.rssi_dbm < -67
            && rf.tx_retry_pct.unwrap_or(0.0) >= 6.0;
        if weak_wide && dl.contains("auto") {
            return (
                AuditStatus::Warn,
                ParamAdviceKind::ChannelWidthNarrowForWeakSignal,
                3,
            );
        }
        return (AuditStatus::Pass, ParamAdviceKind::None, 4);
    }

    if kl == "*lsov2ipv4" || kl == "*lsov2ipv6" {
        let enabled = is_label_enabled(display_value, raw_value);
        return match (profile, enabled) {
            (AdviceProfile::Gaming, true) => (AuditStatus::Warn, ParamAdviceKind::LsoOnInGaming, 5),
            (AdviceProfile::MaxSpeed, false) => {
                (AuditStatus::Warn, ParamAdviceKind::LsoOffInMaxSpeed, 5)
            }
            _ => (AuditStatus::Pass, ParamAdviceKind::None, 7),
        };
    }

    if kl == "enablewmmtxop" || kl == "throughputacceleration" {
        return if is_label_enabled(display_value, raw_value) {
            (AuditStatus::Pass, ParamAdviceKind::None, 3)
        } else {
            (AuditStatus::Warn, ParamAdviceKind::ThroughputAccelOff, 3)
        };
    }

    if kl == "stawirelessmode" || kl.contains("wirelessmode") {
        let num = raw_value.trim().parse::<u32>().unwrap_or(0);
        if dl.contains("11be") || dl.contains("11ax") || dl.contains("auto") || num >= 10 {
            return (AuditStatus::Pass, ParamAdviceKind::None, 3);
        }
        return (AuditStatus::Warn, ParamAdviceKind::WirelessModeSuboptimal, 3);
    }

    if kl == "*wakeonmagicpacket" || kl == "*wakeonpattern" {
        if profile == AdviceProfile::Gaming && is_label_enabled(display_value, raw_value) {
            return (AuditStatus::Warn, ParamAdviceKind::WakeOnLanActive, 6);
        }
        return (AuditStatus::Pass, ParamAdviceKind::None, 8);
    }

    if kl == "lprxenable" || kl == "enableusbss" || kl == "powersavingmode" {
        return if is_label_enabled(display_value, raw_value) {
            (AuditStatus::Warn, ParamAdviceKind::VendorPowerSaveOn, 2)
        } else {
            (AuditStatus::Pass, ParamAdviceKind::None, 4)
        };
    }

    (AuditStatus::Unknown, ParamAdviceKind::None, 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_qualcomm_inverted_txop() {
        let wifi = WifiSnapshot::default();
        let rf = RfStatsSnapshot::default();
        // FastConnect 7800 maps enableWmmTxop=0 to "Enable"
        let (st, adv, _) = classify_adapter_param(
            "enableWmmTxop",
            "Throughput Acceleration",
            "0",
            "Enable",
            AdviceProfile::Gaming,
            &wifi,
            &rf,
        );
        assert_eq!(st, AuditStatus::Pass);
        assert_eq!(adv, ParamAdviceKind::None);

        let (st_off, adv_off, _) = classify_adapter_param(
            "enableWmmTxop",
            "Throughput Acceleration",
            "1",
            "Disable",
            AdviceProfile::Gaming,
            &wifi,
            &rf,
        );
        assert_eq!(st_off, AuditStatus::Warn);
        assert_eq!(adv_off, ParamAdviceKind::ThroughputAccelOff);
    }

    #[test]
    fn test_classify_rss_core_and_lso_profiles() {
        let wifi = WifiSnapshot::default();
        let rf = RfStatsSnapshot::default();

        let (st_core, adv_core, _) = classify_adapter_param(
            "*RssBaseProcNumber",
            "Base Processor Number",
            "0",
            "0",
            AdviceProfile::Gaming,
            &wifi,
            &rf,
        );
        assert_eq!(st_core, AuditStatus::Warn);
        assert_eq!(adv_core, ParamAdviceKind::RssBaseCoreZero);

        let (st_lso_g, adv_lso_g, _) = classify_adapter_param(
            "*LsoV2IPv4",
            "Large Send Offload V2 (IPv4)",
            "1",
            "Enable",
            AdviceProfile::Gaming,
            &wifi,
            &rf,
        );
        assert_eq!(st_lso_g, AuditStatus::Warn);
        assert_eq!(adv_lso_g, ParamAdviceKind::LsoOnInGaming);

        let (st_lso_m, adv_lso_m, _) = classify_adapter_param(
            "*LsoV2IPv4",
            "Large Send Offload V2 (IPv4)",
            "1",
            "Enable",
            AdviceProfile::MaxSpeed,
            &wifi,
            &rf,
        );
        assert_eq!(st_lso_m, AuditStatus::Pass);
        assert_eq!(adv_lso_m, ParamAdviceKind::None);
    }
}
