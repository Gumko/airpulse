use crate::model::{
    MloLinkInfo, WifiBand, WifiSnapshot, estimate_channel_width_mhz, freq_to_band_and_channel,
};
use std::ffi::c_void;
use std::mem::size_of;
use windows::Win32::Foundation::{BOOL, ERROR_ACCESS_DENIED, ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM, DOT11_PHY_TYPE, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_INTERFACE_INFO_LIST, WLAN_INTF_OPCODE, WLAN_RATE_SET, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, WlanSetInterface,
    DOT11_AUTH_ALGO_80211_OPEN, DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_RSNA_PSK,
    DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_CCMP, DOT11_CIPHER_ALGO_GCMP,
    DOT11_CIPHER_ALGO_GCMP_256, DOT11_CIPHER_ALGO_NONE, DOT11_CIPHER_ALGO_TKIP,
    dot11_phy_type_eht, dot11_phy_type_erp, dot11_phy_type_he, dot11_phy_type_ht,
    dot11_phy_type_ofdm, dot11_phy_type_vht, wlan_interface_state_connected,
    wlan_intf_opcode_background_scan_enabled, wlan_intf_opcode_channel_number,
    wlan_intf_opcode_current_connection, wlan_intf_opcode_media_streaming_mode,
    wlan_intf_opcode_rssi,
};
use windows::core::GUID;

/// Windows 11 24H2+ opcode (SDK 10.0.26100): queries live PHY/RSSI/MLO link data
/// without requiring Windows Location privacy permissions.
const WLAN_INTF_OPCODE_REALTIME_CONNECTION_QUALITY: WLAN_INTF_OPCODE = WLAN_INTF_OPCODE(19);

#[repr(C)]
#[derive(Clone, Copy)]
struct WlanRealtimeConnectionQualityLinkInfo {
    uc_link_id: u8,
    ul_channel_center_frequency_mhz: u32,
    ul_bandwidth: u32,
    l_rssi: i32,
    wlan_rate_set: WLAN_RATE_SET,
}

#[repr(C)]
struct WlanRealtimeConnectionQuality {
    dot11_phy_type: DOT11_PHY_TYPE,
    ul_link_quality: u32,
    ul_rx_rate: u32,
    ul_tx_rate: u32,
    b_is_mlo_connection: BOOL,
    ul_num_links: u32,
    links_info: [WlanRealtimeConnectionQualityLinkInfo; 1],
}

pub struct WifiProbe {
    handle: HANDLE,
    active_guid: Option<GUID>,
    original_bg_scan: Option<bool>,
    gaming_active: bool,
}

impl WifiProbe {
    pub fn new() -> Self {
        let mut version = 0u32;
        let mut handle = HANDLE::default();
        let status = unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) };
        if status != ERROR_SUCCESS.0 {
            handle = HANDLE::default();
        }
        Self {
            handle,
            active_guid: None,
            original_bg_scan: None,
            gaming_active: false,
        }
    }

    fn ensure_handle(&mut self) -> bool {
        if !self.handle.is_invalid() && !self.handle.0.is_null() {
            return true;
        }
        let mut version = 0u32;
        let mut handle = HANDLE::default();
        let status = unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) };
        if status == ERROR_SUCCESS.0 {
            self.handle = handle;
            true
        } else {
            false
        }
    }

    pub fn active_interface_guid(&self) -> Option<GUID> {
        self.active_guid
    }

    pub fn raw_handle(&self) -> HANDLE {
        self.handle
    }

    pub fn poll(&mut self) -> WifiSnapshot {
        let mut snap = WifiSnapshot::default();
        if !self.ensure_handle() {
            return snap;
        }

        unsafe {
            let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            let err = WlanEnumInterfaces(self.handle, None, &mut list_ptr);
            if err != ERROR_SUCCESS.0 || list_ptr.is_null() {
                if err == ERROR_ACCESS_DENIED.0 {
                    snap.location_denied = true;
                }
                return snap;
            }

            let count = (*list_ptr).dwNumberOfItems as usize;
            let interfaces = std::slice::from_raw_parts(
                (*list_ptr).InterfaceInfo.as_ptr(),
                count,
            );

            // Pick connected interface first; otherwise first available interface.
            let chosen = interfaces
                .iter()
                .find(|i| i.isState == wlan_interface_state_connected)
                .or_else(|| interfaces.first());

            let Some(iface) = chosen else {
                WlanFreeMemory(list_ptr as *const c_void);
                self.active_guid = None;
                return snap;
            };

            let guid = iface.InterfaceGuid;
            let is_connected = iface.isState == wlan_interface_state_connected;
            let adapter_name = utf16_z_to_string(&iface.strInterfaceDescription);
            let secondary_count = count.saturating_sub(1);

            WlanFreeMemory(list_ptr as *const c_void);

            self.active_guid = Some(guid);
            snap.connected = is_connected;
            snap.adapter_name = adapter_name;
            snap.adapter_guid = format_guid(&guid);
            snap.secondary_sta_count = secondary_count;

            // Query background scan & media streaming states
            snap.background_scan_enabled = query_bool_opcode(
                self.handle,
                &guid,
                wlan_intf_opcode_background_scan_enabled,
            );
            snap.media_streaming_mode = query_bool_opcode(
                self.handle,
                &guid,
                wlan_intf_opcode_media_streaming_mode,
            );

            if !is_connected {
                return snap;
            }

            // 1. Query Windows 11 24H2+ Realtime Connection Quality (supports Wi-Fi 7 MLO + works even if Location is Off!)
            let mut got_realtime = false;
            let mut rcq_size = 0u32;
            let mut rcq_ptr: *mut c_void = std::ptr::null_mut();
            let rcq_err = WlanQueryInterface(
                self.handle,
                &guid,
                WLAN_INTF_OPCODE_REALTIME_CONNECTION_QUALITY,
                None,
                &mut rcq_size,
                &mut rcq_ptr,
                None,
            );
            if rcq_err == ERROR_SUCCESS.0
                && !rcq_ptr.is_null()
                && (rcq_size as usize) >= size_of::<WlanRealtimeConnectionQuality>()
            {
                let rcq = &*(rcq_ptr as *const WlanRealtimeConnectionQuality);
                got_realtime = true;
                let (std_label, wifi_gen) = phy_type_label(rcq.dot11_phy_type);
                snap.radio_standard = std_label.to_string();
                snap.wifi_gen = wifi_gen;
                snap.signal_pct = rcq.ul_link_quality.min(100);
                snap.phy_rx_mbps = rcq.ul_rx_rate as f32 / 1000.0;
                snap.phy_tx_mbps = rcq.ul_tx_rate as f32 / 1000.0;
                snap.is_mlo = rcq.b_is_mlo_connection.as_bool();

                let header_offset = std::mem::offset_of!(WlanRealtimeConnectionQuality, links_info);
                let link_size = size_of::<WlanRealtimeConnectionQualityLinkInfo>();
                let max_fit = (rcq_size as usize)
                    .saturating_sub(header_offset)
                    / link_size;
                let num_links = (rcq.ul_num_links as usize).min(max_fit).min(8);

                let links_slice = std::slice::from_raw_parts(rcq.links_info.as_ptr(), num_links);
                let mut mlo_links = Vec::with_capacity(num_links);
                for link in links_slice {
                    let raw_freq = link.ul_channel_center_frequency_mhz;
                    let freq_mhz = if raw_freq > 100_000 {
                        raw_freq / 1000
                    } else {
                        raw_freq
                    };
                    let (band, ch) = freq_to_band_and_channel(raw_freq);
                    let bw = normalize_bandwidth_mhz(link.ul_bandwidth);
                    mlo_links.push(MloLinkInfo {
                        link_id: link.uc_link_id,
                        band,
                        channel: ch,
                        freq_mhz,
                        bandwidth_mhz: bw,
                        rssi_dbm: link.l_rssi,
                    });
                }

                // Sort links: 6 GHz -> 5 GHz -> 2.4 GHz
                mlo_links.sort_by_key(|l| match l.band {
                    WifiBand::Band6Ghz => 0u8,
                    WifiBand::Band5Ghz => 1,
                    WifiBand::Band24Ghz => 2,
                    WifiBand::Unknown => 3,
                });

                if let Some(primary) = mlo_links.first() {
                    snap.band = primary.band;
                    snap.channel = primary.channel;
                    snap.rssi_dbm = primary.rssi_dbm;
                    if primary.bandwidth_mhz > 0 {
                        snap.bandwidth_mhz = primary.bandwidth_mhz;
                        snap.bandwidth_estimated = false;
                    }
                }
                if mlo_links.len() > 1 {
                    snap.is_mlo = true;
                }
                snap.mlo_links = mlo_links;
                WlanFreeMemory(rcq_ptr);
            } else if !rcq_ptr.is_null() {
                WlanFreeMemory(rcq_ptr);
            }

            // 2. Query Current Connection Attributes (SSID, BSSID, Security + fallback metrics)
            let mut conn_size = 0u32;
            let mut conn_ptr: *mut c_void = std::ptr::null_mut();
            let conn_err = WlanQueryInterface(
                self.handle,
                &guid,
                wlan_intf_opcode_current_connection,
                None,
                &mut conn_size,
                &mut conn_ptr,
                None,
            );
            if conn_err == ERROR_SUCCESS.0
                && !conn_ptr.is_null()
                && (conn_size as usize) >= size_of::<WLAN_CONNECTION_ATTRIBUTES>()
            {
                let attr = &*(conn_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
                let assoc = &attr.wlanAssociationAttributes;
                let ssid_len = (assoc.dot11Ssid.uSSIDLength as usize).min(32);
                snap.ssid = String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..ssid_len]).into_owned();
                let b = assoc.dot11Bssid;
                snap.bssid = format!(
                    "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                    b[0], b[1], b[2], b[3], b[4], b[5]
                );
                snap.security = format_security(
                    attr.wlanSecurityAttributes.dot11AuthAlgorithm,
                    attr.wlanSecurityAttributes.dot11CipherAlgorithm,
                );

                if !got_realtime || snap.wifi_gen == 0 {
                    let (std_label, wifi_gen) = phy_type_label(assoc.dot11PhyType);
                    snap.radio_standard = std_label.to_string();
                    snap.wifi_gen = wifi_gen;
                }
                if !got_realtime || snap.signal_pct == 0 {
                    snap.signal_pct = assoc.wlanSignalQuality.min(100);
                }
                if !got_realtime || snap.phy_rx_mbps <= 0.1 {
                    snap.phy_rx_mbps = assoc.ulRxRate as f32 / 1000.0;
                    snap.phy_tx_mbps = assoc.ulTxRate as f32 / 1000.0;
                }

                WlanFreeMemory(conn_ptr);
            } else {
                if !conn_ptr.is_null() {
                    WlanFreeMemory(conn_ptr);
                }
                if conn_err == ERROR_ACCESS_DENIED.0 {
                    snap.location_denied = true;
                }
            }

            // 3. Query RSSI directly if realtime opcode didn't supply a realistic dBm
            if snap.rssi_dbm <= -100 || snap.rssi_dbm >= 0 {
                let mut rssi_size = 0u32;
                let mut rssi_ptr: *mut c_void = std::ptr::null_mut();
                let rssi_err = WlanQueryInterface(
                    self.handle,
                    &guid,
                    wlan_intf_opcode_rssi,
                    None,
                    &mut rssi_size,
                    &mut rssi_ptr,
                    None,
                );
                if rssi_err == ERROR_SUCCESS.0
                    && !rssi_ptr.is_null()
                    && (rssi_size as usize) >= size_of::<i32>()
                {
                    snap.rssi_dbm = *(rssi_ptr as *const i32);
                    WlanFreeMemory(rssi_ptr);
                } else {
                    if !rssi_ptr.is_null() {
                        WlanFreeMemory(rssi_ptr);
                    }
                    // Fallback linear approximation from signal_pct
                    if snap.signal_pct > 0 {
                        snap.rssi_dbm = -100 + (snap.signal_pct as i32 / 2);
                    }
                }
            }

            // 4. Query Channel number if not yet set
            if snap.channel == 0 {
                let mut ch_size = 0u32;
                let mut ch_ptr: *mut c_void = std::ptr::null_mut();
                let ch_err = WlanQueryInterface(
                    self.handle,
                    &guid,
                    wlan_intf_opcode_channel_number,
                    None,
                    &mut ch_size,
                    &mut ch_ptr,
                    None,
                );
                if ch_err == ERROR_SUCCESS.0
                    && !ch_ptr.is_null()
                    && (ch_size as usize) >= size_of::<u32>()
                {
                    let ch = *(ch_ptr as *const u32);
                    snap.channel = ch;
                    if snap.band == WifiBand::Unknown {
                        snap.band = WifiBand::from_channel(ch);
                    }
                    WlanFreeMemory(ch_ptr);
                } else if !ch_ptr.is_null() {
                    WlanFreeMemory(ch_ptr);
                }
            }

            // 5. Estimate bandwidth when explicit BW isn't provided (non-MLO / older Windows)
            if snap.bandwidth_mhz == 0 {
                let est = estimate_channel_width_mhz(snap.phy_rx_mbps, snap.phy_tx_mbps, snap.wifi_gen);
                if est > 0 {
                    snap.bandwidth_mhz = est;
                    snap.bandwidth_estimated = true;
                }
            }

            // Refine label for Wi-Fi 6E when 802.11ax operates on 6 GHz
            if snap.wifi_gen == 6 && snap.band == WifiBand::Band6Ghz {
                snap.radio_standard = "Wi-Fi 6E (802.11ax)".to_string();
            }
        }

        snap
    }

    pub fn set_gaming_mode(&mut self, enable: bool) -> bool {
        if !self.ensure_handle() {
            return false;
        }
        let Some(guid) = self.active_guid else {
            return false;
        };

        unsafe {
            if enable {
                if self.original_bg_scan.is_none() {
                    self.original_bg_scan = query_bool_opcode(
                        self.handle,
                        &guid,
                        wlan_intf_opcode_background_scan_enabled,
                    );
                }
                let bg_off: BOOL = BOOL(0);
                let r1 = WlanSetInterface(
                    self.handle,
                    &guid,
                    wlan_intf_opcode_background_scan_enabled,
                    size_of::<BOOL>() as u32,
                    &bg_off as *const BOOL as *const c_void,
                    None,
                );
                let media_on: BOOL = BOOL(1);
                let _r2 = WlanSetInterface(
                    self.handle,
                    &guid,
                    wlan_intf_opcode_media_streaming_mode,
                    size_of::<BOOL>() as u32,
                    &media_on as *const BOOL as *const c_void,
                    None,
                );
                self.gaming_active = true;
                r1 == ERROR_SUCCESS.0
            } else {
                let restore_bg = self.original_bg_scan.unwrap_or(true);
                let bg_val: BOOL = BOOL(if restore_bg { 1 } else { 0 });
                let r1 = WlanSetInterface(
                    self.handle,
                    &guid,
                    wlan_intf_opcode_background_scan_enabled,
                    size_of::<BOOL>() as u32,
                    &bg_val as *const BOOL as *const c_void,
                    None,
                );
                let media_off: BOOL = BOOL(0);
                let _r2 = WlanSetInterface(
                    self.handle,
                    &guid,
                    wlan_intf_opcode_media_streaming_mode,
                    size_of::<BOOL>() as u32,
                    &media_off as *const BOOL as *const c_void,
                    None,
                );
                self.gaming_active = false;
                r1 == ERROR_SUCCESS.0
            }
        }
    }
}

impl Drop for WifiProbe {
    fn drop(&mut self) {
        if self.gaming_active {
            let _ = self.set_gaming_mode(false);
        }
        if !self.handle.is_invalid() && !self.handle.0.is_null() {
            unsafe {
                let _ = WlanCloseHandle(self.handle, None);
            }
        }
    }
}

unsafe fn query_bool_opcode(handle: HANDLE, guid: &GUID, opcode: WLAN_INTF_OPCODE) -> Option<bool> {
    let mut size = 0u32;
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let err = unsafe { WlanQueryInterface(handle, guid, opcode, None, &mut size, &mut ptr, None) };
    if err == ERROR_SUCCESS.0 && !ptr.is_null() && (size as usize) >= size_of::<BOOL>() {
        let val = unsafe { *(ptr as *const BOOL) }.as_bool();
        unsafe { WlanFreeMemory(ptr) };
        Some(val)
    } else {
        if !ptr.is_null() {
            unsafe { WlanFreeMemory(ptr) };
        }
        None
    }
}

fn normalize_bandwidth_mhz(raw: u32) -> u32 {
    match raw {
        20 | 40 | 80 | 160 | 240 | 320 => raw,
        20_000..=320_000 => raw / 1000,
        _ => 0,
    }
}

fn phy_type_label(phy: DOT11_PHY_TYPE) -> (&'static str, u8) {
    if phy == dot11_phy_type_eht {
        ("Wi-Fi 7 (802.11be)", 7)
    } else if phy == dot11_phy_type_he {
        ("Wi-Fi 6 (802.11ax)", 6)
    } else if phy == dot11_phy_type_vht {
        ("Wi-Fi 5 (802.11ac)", 5)
    } else if phy == dot11_phy_type_ht {
        ("Wi-Fi 4 (802.11n)", 4)
    } else if phy == dot11_phy_type_erp {
        ("802.11g", 3)
    } else if phy == dot11_phy_type_ofdm {
        ("802.11a", 2)
    } else {
        ("802.11", 0)
    }
}

fn format_security(auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM) -> String {
    let a = if auth == DOT11_AUTH_ALGORITHM(9) {
        "WPA3-SAE"
    } else if auth == DOT11_AUTH_ALGORITHM(8) {
        "WPA3-Ent"
    } else if auth == DOT11_AUTH_ALGORITHM(10) {
        "OWE"
    } else if auth == DOT11_AUTH_ALGO_RSNA_PSK {
        "WPA2-PSK"
    } else if auth == DOT11_AUTH_ALGO_RSNA {
        "WPA2-Ent"
    } else if auth == DOT11_AUTH_ALGO_WPA_PSK {
        "WPA-PSK"
    } else if auth == DOT11_AUTH_ALGO_WPA {
        "WPA-Ent"
    } else if auth == DOT11_AUTH_ALGO_80211_OPEN {
        "Open"
    } else {
        "Secured"
    };

    let c = if cipher == DOT11_CIPHER_ALGO_GCMP_256 {
        "GCMP-256"
    } else if cipher == DOT11_CIPHER_ALGO_GCMP {
        "GCMP"
    } else if cipher == DOT11_CIPHER_ALGO_CCMP {
        "AES"
    } else if cipher == DOT11_CIPHER_ALGO_TKIP {
        "TKIP"
    } else if cipher == DOT11_CIPHER_ALGO_NONE {
        ""
    } else {
        ""
    };

    if c.is_empty() {
        a.to_string()
    } else {
        format!("{} · {}", a, c)
    }
}

pub fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

fn utf16_z_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}
