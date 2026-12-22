use crate::model::{
    NeighborAp, RfStatsSnapshot, WifiBand, WifiSnapshot, freq_to_band_and_channel, is_dfs_channel,
};
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, ERROR_SUCCESS, HANDLE, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{GetTcpStatistics, MIB_TCPSTATS_LH};
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_BSS_ENTRY, WLAN_BSS_LIST, WLAN_PHY_FRAME_STATISTICS, WLAN_STATISTICS, WlanFreeMemory,
    WlanGetNetworkBssList, WlanQueryInterface, dot11_BSS_type_infrastructure,
    wlan_intf_opcode_statistics,
};
use windows::core::GUID;

#[derive(Debug, Clone, Default)]
pub struct ParsedBeaconIes {
    pub airtime_util_pct: Option<f32>,
    pub ap_station_count: Option<u16>,
    pub has_80211k: bool,
    pub has_80211v: bool,
    pub has_80211r: bool,
}

#[derive(Debug, Clone, Default)]
struct BssAnalysis {
    airtime_util_pct: Option<f32>,
    ap_station_count: Option<u16>,
    ap_80211k: bool,
    ap_80211v: bool,
    ap_80211r: bool,
    cci_count: u32,
    aci_count: u32,
    strongest_neighbor_dbm: Option<i32>,
    recommended_channel: Option<u32>,
    neighbors: Vec<NeighborAp>,
    strong_6ghz_ap_rssi: Option<i32>,
    available: bool,
}

pub struct RfProbe {
    has_prev: bool,
    ever_nonzero: bool,
    prev_tx: u64,
    prev_retry: u64,
    prev_multi_retry: u64,
    prev_failed: u64,
    prev_fcs: u64,
    prev_time: Instant,

    has_tcp_prev: bool,
    prev_tcp_retrans: u32,

    last_bss_poll: Instant,
    last_bssid: String,
    bss_cache: BssAnalysis,
    last_retry_pct: Option<f32>,
    last_multi_retry_pct: Option<f32>,
    window_tx: u64,
    window_retry: u64,
    window_multi_retry: u64,
    window_failed: u64,
    window_started: Instant,
}

impl RfProbe {
    pub fn new() -> Self {
        Self {
            has_prev: false,
            ever_nonzero: false,
            prev_tx: 0,
            prev_retry: 0,
            prev_multi_retry: 0,
            prev_failed: 0,
            prev_fcs: 0,
            prev_time: Instant::now(),
            has_tcp_prev: false,
            prev_tcp_retrans: 0,
            last_bss_poll: Instant::now() - Duration::from_secs(60),
            last_bssid: String::new(),
            bss_cache: BssAnalysis::default(),
            last_retry_pct: None,
            last_multi_retry_pct: None,
            window_tx: 0,
            window_retry: 0,
            window_multi_retry: 0,
            window_failed: 0,
            window_started: Instant::now(),
        }
    }

    pub fn invalidate_bss_cache(&mut self) {
        self.last_bss_poll = Instant::now() - Duration::from_secs(60);
    }

    pub fn poll(
        &mut self,
        wlan_handle: HANDLE,
        guid: Option<GUID>,
        wifi: &WifiSnapshot,
        gaming_mode: bool,
    ) -> RfStatsSnapshot {
        let mut out = RfStatsSnapshot {
            is_dfs: is_dfs_channel(wifi.band, wifi.channel, wifi.bandwidth_mhz),
            ..Default::default()
        };

        if !wifi.connected {
            self.has_prev = false;
            self.bss_cache = BssAnalysis::default();
            self.last_bssid.clear();
            self.last_retry_pct = None;
            self.last_multi_retry_pct = None;
            self.reset_retry_window();
            return out;
        }

        // 1. Kernel TCP retransmissions/sec (GetTcpStatistics)
        let mut tcp = MIB_TCPSTATS_LH::default();
        if unsafe { GetTcpStatistics(&mut tcp) } == NO_ERROR.0 {
            if self.has_tcp_prev {
                out.tcp_retrans_per_sec = tcp.dwRetransSegs.saturating_sub(self.prev_tcp_retrans);
            }
            self.prev_tcp_retrans = tcp.dwRetransSegs;
            self.has_tcp_prev = true;
        }

        let Some(iface_guid) = guid else {
            return out;
        };
        if wlan_handle.is_invalid() || wlan_handle.0.is_null() {
            return out;
        }

        // 2. Native L2 WLAN_STATISTICS (TX Retry %, Multi-Retry %, Failed, FCS Errors)
        self.poll_wlan_stats(wlan_handle, &iface_guid, &mut out);

        // 3. Passive Beacon Cache Read (WlanGetNetworkBssList - NEVER triggers WlanScan!)
        // Refreshed every 15s (or on BSSID change) and skipped while Gaming Mode is ON.
        let bssid_changed = !wifi.bssid.is_empty() && wifi.bssid != self.last_bssid;
        if (!gaming_mode && self.last_bss_poll.elapsed() >= Duration::from_secs(15))
            || bssid_changed
        {
            self.last_bssid = wifi.bssid.clone();
            self.last_bss_poll = Instant::now();
            self.bss_cache = poll_passive_bss_list(wlan_handle, &iface_guid, wifi);
        }

        out.airtime_util_pct = self.bss_cache.airtime_util_pct;
        out.ap_station_count = self.bss_cache.ap_station_count;
        out.ap_80211k = self.bss_cache.ap_80211k;
        out.ap_80211v = self.bss_cache.ap_80211v;
        out.ap_80211r = self.bss_cache.ap_80211r;
        out.cci_count = self.bss_cache.cci_count;
        out.aci_count = self.bss_cache.aci_count;
        out.strongest_neighbor_dbm = self.bss_cache.strongest_neighbor_dbm;
        out.recommended_channel = self.bss_cache.recommended_channel;
        out.neighbors = self.bss_cache.neighbors.clone();
        out.strong_6ghz_ap_rssi = self.bss_cache.strong_6ghz_ap_rssi;
        out.bss_available = self.bss_cache.available;
        out
    }

    fn poll_wlan_stats(&mut self, handle: HANDLE, guid: &GUID, out: &mut RfStatsSnapshot) {
        let mut size = 0u32;
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let err = unsafe {
            WlanQueryInterface(
                handle,
                guid,
                wlan_intf_opcode_statistics,
                None,
                &mut size,
                &mut ptr,
                None,
            )
        };
        if err != ERROR_SUCCESS.0 || ptr.is_null() || (size as usize) < size_of::<WLAN_STATISTICS>()
        {
            if !ptr.is_null() {
                unsafe { WlanFreeMemory(ptr) };
            }
            out.tx_retry_pct = self.last_retry_pct;
            out.multi_retry_pct = self.last_multi_retry_pct;
            return;
        }

        let stats = unsafe { &*(ptr as *const WLAN_STATISTICS) };
        let phy_offset = std::mem::offset_of!(WLAN_STATISTICS, PhyCounters);
        let max_phys = (size as usize).saturating_sub(phy_offset)
            / size_of::<WLAN_PHY_FRAME_STATISTICS>();
        let num_phys = (stats.dwNumberOfPhys as usize).min(max_phys).min(8);
        let phys = unsafe { std::slice::from_raw_parts(stats.PhyCounters.as_ptr(), num_phys) };

        let mut tx_frames = 0u64;
        let mut retries = 0u64;
        let mut multi_retries = 0u64;
        let mut failed = 0u64;
        let mut fcs = 0u64;

        for p in phys {
            tx_frames = tx_frames.saturating_add(p.ullTransmittedFrameCount);
            retries = retries.saturating_add(p.ullRetryCount);
            multi_retries = multi_retries.saturating_add(p.ullMultipleRetryCount);
            failed = failed.saturating_add(p.ullFailedCount);
            fcs = fcs.saturating_add(p.ullFCSErrorCount);
        }

        if tx_frames == 0 {
            tx_frames = stats.MacUcastCounters.ullTransmittedFrameCount;
        }

        unsafe { WlanFreeMemory(ptr) };

        if tx_frames > 0 || retries > 0 || fcs > 0 {
            self.ever_nonzero = true;
        }
        out.stats_supported = self.ever_nonzero;

        let now = Instant::now();
        if self.has_prev && self.ever_nonzero {
            let dt = now.duration_since(self.prev_time).as_secs_f64().max(0.2);
            let counters_reset = tx_frames < self.prev_tx
                || retries < self.prev_retry
                || multi_retries < self.prev_multi_retry
                || failed < self.prev_failed;
            if counters_reset {
                self.reset_retry_window();
                out.tx_retry_pct = self.last_retry_pct;
                out.multi_retry_pct = self.last_multi_retry_pct;
            } else {
                let d_tx = tx_frames.saturating_sub(self.prev_tx);
                let d_ret = retries.saturating_sub(self.prev_retry);
                let d_mret = multi_retries.saturating_sub(self.prev_multi_retry);
                let d_fail = failed.saturating_sub(self.prev_failed);
                let d_fcs = fcs.saturating_sub(self.prev_fcs);

                self.window_tx = self.window_tx.saturating_add(d_tx);
                self.window_retry = self.window_retry.saturating_add(d_ret);
                self.window_multi_retry = self.window_multi_retry.saturating_add(d_mret);
                self.window_failed = self.window_failed.saturating_add(d_fail);

                let window_attempts = self
                    .window_tx
                    .saturating_add(self.window_retry)
                    .saturating_add(self.window_failed);
                let window_ready = self.window_started.elapsed() >= Duration::from_secs(2)
                    && window_attempts >= 12;
                if let Some((retry, multi)) = retry_pct_from_window(
                    self.window_tx,
                    self.window_retry,
                    self.window_multi_retry,
                    self.window_failed,
                    window_ready,
                ) {
                    self.last_retry_pct = Some(retry);
                    self.last_multi_retry_pct = Some(multi);
                    self.reset_retry_window();
                }
                // Short windows with a handful of frames often contain zero retries
                // and would otherwise flash 0% between real samples.
                out.tx_retry_pct = self.last_retry_pct;
                out.multi_retry_pct = self.last_multi_retry_pct;
                out.tx_failed_per_sec = ((d_fail as f64) / dt).round() as u32;
                out.fcs_errors_per_sec = ((d_fcs as f64) / dt).round() as u32;
            }
        }

        self.prev_tx = tx_frames;
        self.prev_retry = retries;
        self.prev_multi_retry = multi_retries;
        self.prev_failed = failed;
        self.prev_fcs = fcs;
        self.prev_time = now;
        self.has_prev = true;
    }

    fn reset_retry_window(&mut self) {
        self.window_tx = 0;
        self.window_retry = 0;
        self.window_multi_retry = 0;
        self.window_failed = 0;
        self.window_started = Instant::now();
    }
}

fn retry_pct_from_window(
    window_tx: u64,
    window_retry: u64,
    window_multi_retry: u64,
    window_failed: u64,
    window_ready: bool,
) -> Option<(f32, f32)> {
    if !window_ready {
        return None;
    }
    let total_attempts = window_tx
        .saturating_add(window_retry)
        .saturating_add(window_failed);
    if total_attempts < 12 {
        return None;
    }
    let retry = ((window_retry as f64 / total_attempts as f64) * 100.0).min(100.0) as f32;
    let multi = ((window_multi_retry as f64 / total_attempts as f64) * 100.0).min(100.0) as f32;
    Some((retry, multi))
}

fn poll_passive_bss_list(handle: HANDLE, guid: &GUID, wifi: &WifiSnapshot) -> BssAnalysis {
    let mut out = BssAnalysis::default();
    let mut list_ptr: *mut WLAN_BSS_LIST = std::ptr::null_mut();

    let err = unsafe {
        WlanGetNetworkBssList(
            handle,
            guid,
            None,
            dot11_BSS_type_infrastructure,
            BOOL(0),
            None,
            &mut list_ptr,
        )
    };
    if err != ERROR_SUCCESS.0 || list_ptr.is_null() {
        if !list_ptr.is_null() {
            unsafe { WlanFreeMemory(list_ptr as *const c_void) };
        }
        return out;
    }
    out.available = true;

    unsafe {
        let total_size = (*list_ptr).dwTotalSize as usize;
        let list_base = list_ptr as usize;
        let list_end = list_base.saturating_add(total_size);
        let items = (*list_ptr).dwNumberOfItems as usize;
        let header_offset = std::mem::offset_of!(WLAN_BSS_LIST, wlanBssEntries);
        let max_items = total_size.saturating_sub(header_offset) / size_of::<WLAN_BSS_ENTRY>();
        let count = items.min(max_items).min(256);
        let entries = std::slice::from_raw_parts((*list_ptr).wlanBssEntries.as_ptr(), count);

        let mut band_neighbors: Vec<(u32, i32)> = Vec::new();
        let mut all_neighbors: Vec<NeighborAp> = Vec::new();
        let mut matched_our_ap = false;
        let mut strong_6ghz_same_ssid: Option<i32> = None;
        let mut strong_6ghz_any: Option<i32> = None;

        for entry in entries {
            let b = entry.dot11Bssid;
            let bssid = format!(
                "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                b[0], b[1], b[2], b[3], b[4], b[5]
            );
            let ssid_len = (entry.dot11Ssid.uSSIDLength as usize).min(32);
            let ssid = String::from_utf8_lossy(&entry.dot11Ssid.ucSSID[..ssid_len]).into_owned();
            let (band, ch) = freq_to_band_and_channel(entry.ulChCenterFrequency);

            if band == WifiBand::Band6Ghz && entry.lRssi >= -85 && entry.lRssi < 0 {
                if !wifi.ssid.is_empty() && ssid == wifi.ssid {
                    strong_6ghz_same_ssid = Some(
                        strong_6ghz_same_ssid.map_or(entry.lRssi, |cur| cur.max(entry.lRssi)),
                    );
                } else {
                    strong_6ghz_any = Some(
                        strong_6ghz_any.map_or(entry.lRssi, |cur| cur.max(entry.lRssi)),
                    );
                }
            }

            // Extract raw 802.11 Information Elements safely
            let entry_base = entry as *const WLAN_BSS_ENTRY as usize;
            let ie_start = entry_base.saturating_add(entry.ulIeOffset as usize);
            let ie_end = ie_start.saturating_add(entry.ulIeSize as usize);
            let ies = if ie_start >= list_base && ie_end <= list_end && entry.ulIeSize <= 4096 {
                std::slice::from_raw_parts(ie_start as *const u8, entry.ulIeSize as usize)
            } else {
                &[]
            };

            let same_mlo_ap = !wifi.ssid.is_empty()
                && ssid == wifi.ssid
                && band == wifi.band
                && ch == wifi.channel
                && (entry.lRssi - wifi.rssi_dbm).abs() <= 8;
            let is_ours =
                (!wifi.bssid.is_empty() && bssid.eq_ignore_ascii_case(&wifi.bssid)) || same_mlo_ap;
            if is_ours {
                let parsed = parse_beacon_ies(ies);
                out.airtime_util_pct = parsed.airtime_util_pct;
                out.ap_station_count = parsed.ap_station_count;
                out.ap_80211k = parsed.has_80211k;
                out.ap_80211v = parsed.has_80211v;
                out.ap_80211r = parsed.has_80211r;
                matched_our_ap = true;
                continue;
            }

            if band == wifi.band && band != WifiBand::Unknown && entry.lRssi >= -85 && ch > 0 {
                band_neighbors.push((ch, entry.lRssi));

                let same_channel = ch == wifi.channel;
                let bw = wifi.bandwidth_mhz.max(20);
                let overlapping = if same_channel {
                    false
                } else {
                    match band {
                        WifiBand::Band24Ghz => ch.abs_diff(wifi.channel) <= 4,
                        WifiBand::Band5Ghz | WifiBand::Band6Ghz => {
                            let half_span = (bw / 10).max(2);
                            ch.abs_diff(wifi.channel) <= half_span
                        }
                        WifiBand::Unknown => false,
                    }
                };

                if same_channel {
                    out.cci_count = out.cci_count.saturating_add(1);
                } else if overlapping {
                    out.aci_count = out.aci_count.saturating_add(1);
                }

                if same_channel || overlapping {
                    if out
                        .strongest_neighbor_dbm
                        .map_or(true, |cur| entry.lRssi > cur)
                    {
                        out.strongest_neighbor_dbm = Some(entry.lRssi);
                    }
                    all_neighbors.push(NeighborAp {
                        ssid: if ssid.is_empty() { "<hidden>".to_string() } else { ssid },
                        bssid,
                        band,
                        channel: ch,
                        rssi_dbm: entry.lRssi,
                        same_channel,
                        overlapping,
                    });
                }
            }
        }

        // Fallback match by SSID if BSSID differs on MLO multi-link
        if !matched_our_ap && !wifi.ssid.is_empty() {
            for entry in entries {
                let ssid_len = (entry.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&entry.dot11Ssid.ucSSID[..ssid_len]);
                if ssid == wifi.ssid {
                    let entry_base = entry as *const WLAN_BSS_ENTRY as usize;
                    let ie_start = entry_base.saturating_add(entry.ulIeOffset as usize);
                    let ie_end = ie_start.saturating_add(entry.ulIeSize as usize);
                    if ie_start >= list_base && ie_end <= list_end && entry.ulIeSize <= 4096 {
                        let ies = std::slice::from_raw_parts(
                            ie_start as *const u8,
                            entry.ulIeSize as usize,
                        );
                        let parsed = parse_beacon_ies(ies);
                        if parsed.airtime_util_pct.is_some()
                            || parsed.has_80211k
                            || parsed.has_80211v
                            || parsed.has_80211r
                        {
                            out.airtime_util_pct = parsed.airtime_util_pct;
                            out.ap_station_count = parsed.ap_station_count;
                            out.ap_80211k = parsed.has_80211k;
                            out.ap_80211v = parsed.has_80211v;
                            out.ap_80211r = parsed.has_80211r;
                            break;
                        }
                    }
                }
            }
        }

        all_neighbors.sort_by(|a, b| b.rssi_dbm.cmp(&a.rssi_dbm));
        all_neighbors.truncate(4);
        out.neighbors = all_neighbors;
        out.recommended_channel = pick_best_channel(wifi.band, wifi.channel, &band_neighbors);
        out.strong_6ghz_ap_rssi = strong_6ghz_same_ssid.or(strong_6ghz_any);

        WlanFreeMemory(list_ptr as *const c_void);
    }

    out
}

fn pick_best_channel(band: WifiBand, current_ch: u32, neighbors: &[(u32, i32)]) -> Option<u32> {
    let candidates: &[u32] = match band {
        WifiBand::Band24Ghz => &[1, 6, 11],
        WifiBand::Band5Ghz => &[36, 40, 44, 48, 149, 153, 157, 161],
        WifiBand::Band6Ghz => &[5, 21, 37, 53, 69, 85, 101, 117],
        WifiBand::Unknown => return None,
    };

    let mut best: Option<(f32, u32)> = None;
    for &cand in candidates {
        let mut penalty = 0.0_f32;
        for &(n_ch, n_rssi) in neighbors {
            let weight = (n_rssi + 95).max(1) as f32;
            if n_ch == cand {
                penalty += weight * 2.0;
            } else if band == WifiBand::Band24Ghz && n_ch.abs_diff(cand) <= 4 {
                penalty += weight * 1.2;
            } else if band != WifiBand::Band24Ghz && n_ch.abs_diff(cand) <= 8 {
                penalty += weight * 0.7;
            }
        }
        // Slight preference for current channel on ties
        if cand == current_ch {
            penalty -= 0.5;
        }
        if best.map_or(true, |(bp, _)| penalty < bp) {
            best = Some((penalty, cand));
        }
    }
    best.map(|(_, ch)| ch)
}

/// Parses raw 802.11 Beacon / Probe Response Information Elements safely.
pub fn parse_beacon_ies(ies: &[u8]) -> ParsedBeaconIes {
    let mut out = ParsedBeaconIes::default();
    let mut idx = 0usize;

    while idx + 2 <= ies.len() {
        let id = ies[idx];
        let len = ies[idx + 1] as usize;
        let payload_start = idx + 2;
        let payload_end = payload_start.saturating_add(len);
        if payload_end > ies.len() {
            break;
        }
        let payload = &ies[payload_start..payload_end];

        match id {
            // 11: QBSS Load (Station Count u16 LE, Channel Utilization u8 / 255, Available Admission Capacity u16 LE)
            11 if payload.len() >= 3 => {
                let stas = u16::from_le_bytes([payload[0], payload[1]]);
                let util_pct = (payload[2] as f32 / 255.0) * 100.0;
                out.ap_station_count = Some(stas);
                out.airtime_util_pct = Some(util_pct);
            }
            // 54: Mobility Domain (802.11r Fast BSS Transition)
            54 if !payload.is_empty() => {
                out.has_80211r = true;
            }
            // 70: RM Enabled Capabilities (802.11k Radio Measurement)
            70 if !payload.is_empty() => {
                out.has_80211k = true;
            }
            // 127: Extended Capabilities — bit 19 (byte 2 bit 3) = BSS Transition (802.11v)
            127 if payload.len() >= 3 => {
                if (payload[2] & 0x08) != 0 {
                    out.has_80211v = true;
                }
            }
            _ => {}
        }

        idx = payload_end;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_beacon_ies_qbss_and_kvr() {
        // IE 11 (QBSS Load): 7 clients, util = 102 (~40%), admission = 0
        // IE 54 (802.11r), IE 70 (802.11k), IE 127 (802.11v bit in byte 2 = 0x08)
        let ies: &[u8] = &[
            11, 5, 0x07, 0x00, 102, 0x00, 0x00,
            54, 3, 0x11, 0x22, 0x00,
            70, 5, 0x01, 0x00, 0x00, 0x00, 0x00,
            127, 4, 0x00, 0x00, 0x08, 0x00,
        ];
        let parsed = parse_beacon_ies(ies);
        assert_eq!(parsed.ap_station_count, Some(7));
        let util = parsed.airtime_util_pct.unwrap();
        assert!((util - 40.0).abs() < 0.2);
        assert!(parsed.has_80211r);
        assert!(parsed.has_80211k);
        assert!(parsed.has_80211v);
    }

    #[test]
    fn test_parse_beacon_ies_truncated_safe() {
        let truncated: &[u8] = &[11, 5, 0x02, 0x00]; // claims len 5, only 2 bytes present
        let parsed = parse_beacon_ies(truncated);
        assert_eq!(parsed.ap_station_count, None);
        assert_eq!(parsed.airtime_util_pct, None);
    }

    #[test]
    fn test_retry_window_ignores_short_zero_retry_bursts() {
        assert_eq!(retry_pct_from_window(4, 0, 0, 0, false), None);
        assert_eq!(retry_pct_from_window(4, 0, 0, 0, true), None);
        let sample = retry_pct_from_window(30, 6, 1, 0, true).unwrap();
        assert!((sample.0 - 16.666).abs() < 0.2);
    }
}
