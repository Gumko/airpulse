use crate::model::ThroughputSnapshot;
use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::time::Instant;
use windows::Win32::Foundation::NO_ERROR;
use windows::Win32::NetworkManagement::IpHelper::{
    ConvertInterfaceGuidToLuid, FreeMibTable, GetIfEntry2, GetIpForwardTable2, MIB_IF_ROW2,
    MIB_IPFORWARD_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::NET_LUID_LH;
use windows::Win32::Networking::WinSock::AF_INET;
use windows::core::GUID;

pub struct ThroughputProbe {
    last_luid: u64,
    last_in_octets: u64,
    last_out_octets: u64,
    last_time: Option<Instant>,
    peak_rx_bps: f64,
    peak_tx_bps: f64,
    session_rx_bytes: u64,
    session_tx_bytes: u64,
}

impl ThroughputProbe {
    pub fn new() -> Self {
        Self {
            last_luid: 0,
            last_in_octets: 0,
            last_out_octets: 0,
            last_time: None,
            peak_rx_bps: 0.0,
            peak_tx_bps: 0.0,
            session_rx_bytes: 0,
            session_tx_bytes: 0,
        }
    }

    pub fn poll(&mut self, interface_guid: Option<GUID>) -> ThroughputSnapshot {
        let Some(guid) = interface_guid else {
            self.last_time = None;
            return ThroughputSnapshot::default();
        };

        let Some(luid) = guid_to_luid(&guid) else {
            return ThroughputSnapshot::default();
        };

        let mut row = MIB_IF_ROW2 {
            InterfaceLuid: luid,
            ..Default::default()
        };

        let err = unsafe { GetIfEntry2(&mut row) };
        if err != NO_ERROR {
            return ThroughputSnapshot::default();
        }

        let now = Instant::now();
        let luid_val = unsafe { luid.Value };
        let in_octets = row.InOctets;
        let out_octets = row.OutOctets;

        if self.last_luid != luid_val || self.last_time.is_none() {
            self.last_luid = luid_val;
            self.last_in_octets = in_octets;
            self.last_out_octets = out_octets;
            self.last_time = Some(now);
            self.peak_rx_bps = 0.0;
            self.peak_tx_bps = 0.0;
            self.session_rx_bytes = 0;
            self.session_tx_bytes = 0;
            return ThroughputSnapshot::default();
        }

        let dt = now
            .duration_since(self.last_time.unwrap())
            .as_secs_f64()
            .max(0.05);
        let d_rx = in_octets.saturating_sub(self.last_in_octets);
        let d_tx = out_octets.saturating_sub(self.last_out_octets);

        self.last_in_octets = in_octets;
        self.last_out_octets = out_octets;
        self.last_time = Some(now);
        self.session_rx_bytes = self.session_rx_bytes.saturating_add(d_rx);
        self.session_tx_bytes = self.session_tx_bytes.saturating_add(d_tx);

        let rx_bps = (d_rx as f64 * 8.0) / dt;
        let tx_bps = (d_tx as f64 * 8.0) / dt;
        if rx_bps > self.peak_rx_bps {
            self.peak_rx_bps = rx_bps;
        }
        if tx_bps > self.peak_tx_bps {
            self.peak_tx_bps = tx_bps;
        }

        ThroughputSnapshot {
            rx_bps,
            tx_bps,
            peak_rx_bps: self.peak_rx_bps,
            peak_tx_bps: self.peak_tx_bps,
            total_rx_bytes: self.session_rx_bytes,
            total_tx_bytes: self.session_tx_bytes,
        }
    }
}

pub fn guid_to_luid(guid: &GUID) -> Option<NET_LUID_LH> {
    let mut luid = NET_LUID_LH::default();
    let err = unsafe { ConvertInterfaceGuidToLuid(guid, &mut luid) };
    if err == NO_ERROR { Some(luid) } else { None }
}

/// Auto-discover the default IPv4 gateway (preferring the active Wi-Fi interface LUID).
pub fn find_default_gateway_v4(preferred_guid: Option<GUID>) -> Option<Ipv4Addr> {
    let preferred_luid = preferred_guid
        .and_then(|g| guid_to_luid(&g))
        .map(|l| unsafe { l.Value });

    unsafe {
        let mut table_ptr: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
        if GetIpForwardTable2(AF_INET, &mut table_ptr) != NO_ERROR || table_ptr.is_null() {
            return None;
        }

        let count = (*table_ptr).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);

        let mut best_preferred: Option<(u32, Ipv4Addr)> = None;
        let mut best_any: Option<(u32, Ipv4Addr)> = None;

        for row in rows {
            if row.DestinationPrefix.PrefixLength != 0 {
                continue;
            }
            let raw_ip = row.NextHop.Ipv4.sin_addr.S_un.S_addr;
            if raw_ip == 0 {
                continue;
            }
            let ip = Ipv4Addr::from(raw_ip.to_ne_bytes());
            if ip.is_unspecified() || ip.is_loopback() {
                continue;
            }
            let metric = row.Metric;
            let row_luid = row.InterfaceLuid.Value;

            if preferred_luid == Some(row_luid) {
                if best_preferred.map_or(true, |(m, _)| metric < m) {
                    best_preferred = Some((metric, ip));
                }
            }
            if best_any.map_or(true, |(m, _)| metric < m) {
                best_any = Some((metric, ip));
            }
        }

        FreeMibTable(table_ptr as *const c_void);
        best_preferred.or(best_any).map(|(_, ip)| ip)
    }
}
