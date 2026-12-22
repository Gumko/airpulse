use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PING_HISTORY_CAP: usize = 90;
pub const ANOMALY_LOG_CAP: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthGrade {
    Excellent,
    Good,
    Degraded,
    Poor,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkVerdict {
    Measuring,
    Stable,
    WifiJitter,
    WifiSpike,
    IspLag,
    PacketLoss,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiBand {
    Unknown,
    Band24Ghz,
    Band5Ghz,
    Band6Ghz,
}

impl WifiBand {
    pub fn short_label(self) -> &'static str {
        match self {
            WifiBand::Band6Ghz => "6 GHz",
            WifiBand::Band5Ghz => "5 GHz",
            WifiBand::Band24Ghz => "2.4 GHz",
            WifiBand::Unknown => "-",
        }
    }

    pub fn from_freq_mhz(freq_mhz: u32) -> Self {
        match freq_mhz {
            2400..=2500 => WifiBand::Band24Ghz,
            4900..=5925 => WifiBand::Band5Ghz,
            5926..=7125 => WifiBand::Band6Ghz,
            _ => WifiBand::Unknown,
        }
    }

    pub fn from_channel(channel: u32) -> Self {
        match channel {
            1..=14 => WifiBand::Band24Ghz,
            32..=177 => WifiBand::Band5Ghz,
            _ => WifiBand::Unknown,
        }
    }
}

/// Convert a center frequency (either MHz like 6135 or kHz like 6135000) into (Band, Channel).
pub fn freq_to_band_and_channel(raw_freq: u32) -> (WifiBand, u32) {
    let mhz = if raw_freq > 100_000 {
        raw_freq / 1000
    } else {
        raw_freq
    };
    let band = WifiBand::from_freq_mhz(mhz);
    let ch = match band {
        WifiBand::Band24Ghz => {
            if mhz == 2484 {
                14
            } else if mhz >= 2412 {
                (mhz - 2407) / 5
            } else {
                0
            }
        }
        WifiBand::Band5Ghz => {
            if mhz >= 5000 {
                (mhz - 5000) / 5
            } else {
                0
            }
        }
        WifiBand::Band6Ghz => {
            if mhz == 5935 {
                2
            } else if mhz >= 5955 {
                (mhz - 5950) / 5
            } else {
                0
            }
        }
        WifiBand::Unknown => 0,
    };
    (band, ch)
}

/// Estimate channel width (MHz) when Windows does not expose explicit BW (non-MLO).
pub fn estimate_channel_width_mhz(rx_mbps: f32, tx_mbps: f32, phy_gen: u8) -> u32 {
    let rate = rx_mbps.max(tx_mbps);
    if rate <= 0.1 {
        return 0;
    }
    if phy_gen >= 7 {
        if rate > 2883.0 {
            320
        } else if rate > 1442.0 {
            160
        } else if rate > 689.0 {
            80
        } else if rate > 345.0 {
            40
        } else {
            20
        }
    } else if phy_gen == 6 {
        if rate > 1201.0 {
            160
        } else if rate > 574.0 {
            80
        } else if rate > 287.0 {
            40
        } else {
            20
        }
    } else if rate > 867.0 {
        160
    } else if rate > 400.0 {
        80
    } else if rate > 180.0 {
        40
    } else {
        20
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MloLinkInfo {
    pub link_id: u8,
    pub band: WifiBand,
    pub channel: u32,
    pub freq_mhz: u32,
    pub bandwidth_mhz: u32,
    pub rssi_dbm: i32,
}

#[derive(Debug, Clone)]
pub struct WifiSnapshot {
    pub connected: bool,
    pub adapter_name: String,
    pub adapter_guid: String,
    pub ssid: String,
    pub bssid: String,
    pub radio_standard: String, // e.g. "Wi-Fi 7 (802.11be)"
    pub wifi_gen: u8,           // 4, 5, 6, 7
    pub security: String,
    pub signal_pct: u32,
    pub rssi_dbm: i32,
    pub band: WifiBand,
    pub channel: u32,
    pub bandwidth_mhz: u32,
    pub bandwidth_estimated: bool,
    pub is_mlo: bool,
    pub mlo_links: Vec<MloLinkInfo>,
    pub phy_rx_mbps: f32,
    pub phy_tx_mbps: f32,
    pub location_denied: bool,
    pub background_scan_enabled: Option<bool>,
    pub media_streaming_mode: Option<bool>,
    pub secondary_sta_count: usize,
}

impl Default for WifiSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            adapter_name: String::new(),
            adapter_guid: String::new(),
            ssid: String::new(),
            bssid: String::new(),
            radio_standard: "-".to_string(),
            wifi_gen: 0,
            security: String::new(),
            signal_pct: 0,
            rssi_dbm: -100,
            band: WifiBand::Unknown,
            channel: 0,
            bandwidth_mhz: 0,
            bandwidth_estimated: false,
            is_mlo: false,
            mlo_links: Vec::new(),
            phy_rx_mbps: 0.0,
            phy_tx_mbps: 0.0,
            location_denied: false,
            background_scan_enabled: None,
            media_streaming_mode: None,
            secondary_sta_count: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct ThroughputSnapshot {
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub peak_rx_bps: f64,
    pub peak_tx_bps: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct PingSample {
    pub epoch_secs: u64,
    pub gateway_ms: Option<f32>,
    pub isp_hop_ms: Option<f32>,
    pub wan_ms: Option<f32>,
    pub gw_spike: bool,
    pub wan_spike: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BufferbloatGrade {
    #[default]
    None,
    APlus,
    A,
    B,
    C,
    D,
    F,
}

impl BufferbloatGrade {
    pub fn label(self) -> &'static str {
        match self {
            BufferbloatGrade::None => "-",
            BufferbloatGrade::APlus => "A+",
            BufferbloatGrade::A => "A",
            BufferbloatGrade::B => "B",
            BufferbloatGrade::C => "C",
            BufferbloatGrade::D => "D",
            BufferbloatGrade::F => "F",
        }
    }

    pub fn from_delta_ms(delta: f32) -> Self {
        if delta < 5.0 {
            BufferbloatGrade::APlus
        } else if delta < 15.0 {
            BufferbloatGrade::A
        } else if delta < 30.0 {
            BufferbloatGrade::B
        } else if delta < 60.0 {
            BufferbloatGrade::C
        } else if delta < 120.0 {
            BufferbloatGrade::D
        } else {
            BufferbloatGrade::F
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BufferbloatSnapshot {
    pub idle_gw_ms: f32,
    pub loaded_gw_ms: f32,
    pub wifi_bloat_ms: f32,
    pub idle_wan_ms: f32,
    pub loaded_wan_ms: f32,
    pub wan_bloat_ms: f32,
    pub loaded_samples: u32,
    pub grade: BufferbloatGrade,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct NeighborAp {
    pub ssid: String,
    pub bssid: String,
    pub band: WifiBand,
    pub channel: u32,
    pub rssi_dbm: i32,
    pub same_channel: bool,
    pub overlapping: bool,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct RfStatsSnapshot {
    pub stats_supported: bool,
    pub tx_retry_pct: Option<f32>,
    pub multi_retry_pct: Option<f32>,
    pub tx_failed_per_sec: u32,
    pub fcs_errors_per_sec: u32,
    pub tcp_retrans_per_sec: u32,
    pub airtime_util_pct: Option<f32>,
    pub ap_station_count: Option<u16>,
    pub ap_80211k: bool,
    pub ap_80211v: bool,
    pub ap_80211r: bool,
    pub cci_count: u32,
    pub aci_count: u32,
    pub strongest_neighbor_dbm: Option<i32>,
    pub recommended_channel: Option<u32>,
    pub neighbors: Vec<NeighborAp>,
    pub is_dfs: bool,
    pub strong_6ghz_ap_rssi: Option<i32>,
    pub bss_available: bool,
}

#[derive(Debug, Clone, Default)]
pub struct AntennaAlignSnapshot {
    pub active: bool,
    pub peak_rssi_dbm: i32,
    pub min_rssi_dbm: i32,
    pub samples: u32,
}

pub fn is_dfs_channel(band: WifiBand, channel: u32, bw_mhz: u32) -> bool {
    if band != WifiBand::Band5Ghz {
        return false;
    }
    (52..=144).contains(&channel) || (bw_mhz >= 160 && (36..=64).contains(&channel))
}

#[derive(Debug, Clone)]
pub struct TargetStats {
    pub target_ip: String,
    pub current_ms: Option<f32>,
    pub avg_ms: f32,
    pub p95_ms: f32,
    pub max_ms: f32,
    pub jitter_ms: f32,
    pub loss_pct: f32,
    pub spike_count: u32,
    pub sent: u32,
    pub lost: u32,
    prev_rtt: Option<f32>,
    rfc_jitter: f32,
    window: VecDeque<Option<f32>>,
}

impl Default for TargetStats {
    fn default() -> Self {
        Self {
            target_ip: String::new(),
            current_ms: None,
            avg_ms: 0.0,
            p95_ms: 0.0,
            max_ms: 0.0,
            jitter_ms: 0.0,
            loss_pct: 0.0,
            spike_count: 0,
            sent: 0,
            lost: 0,
            prev_rtt: None,
            rfc_jitter: 0.0,
            window: VecDeque::with_capacity(PING_HISTORY_CAP),
        }
    }
}

impl TargetStats {
    pub fn reset(&mut self, target_ip: String) {
        *self = Self {
            target_ip,
            ..Self::default()
        };
    }

    /// Push a single ICMP RTT result (None = timeout / lost), returning whether it's a spike.
    pub fn push_sample(&mut self, rtt_ms: Option<f32>, spike_threshold_ms: f32) -> bool {
        self.sent = self.sent.saturating_add(1);
        self.current_ms = rtt_ms;

        if self.window.len() >= PING_HISTORY_CAP {
            self.window.pop_front();
        }
        self.window.push_back(rtt_ms);

        let mut is_spike = false;
        if let Some(rtt) = rtt_ms {
            if let Some(prev) = self.prev_rtt {
                // RFC 3550 smoothed interarrival jitter
                let diff = (rtt - prev).abs();
                self.rfc_jitter += (diff - self.rfc_jitter) / 8.0;
            }
            self.prev_rtt = Some(rtt);

            // Detect spike against configured floor OR > 3x baseline + 10ms
            let dynamic_floor = if self.avg_ms > 0.5 {
                (self.avg_ms * 3.0 + 10.0).min(spike_threshold_ms * 2.5)
            } else {
                spike_threshold_ms
            };
            if rtt >= spike_threshold_ms.max(dynamic_floor * 0.65) {
                is_spike = true;
                self.spike_count = self.spike_count.saturating_add(1);
            }
        } else {
            self.lost = self.lost.saturating_add(1);
        }

        self.recompute_window_stats();
        is_spike
    }

    fn recompute_window_stats(&mut self) {
        let total = self.window.len();
        if total == 0 {
            return;
        }
        let mut valid: Vec<f32> = self.window.iter().filter_map(|v| *v).collect();
        let lost_in_window = total - valid.len();
        self.loss_pct = (lost_in_window as f32 / total as f32) * 100.0;

        if valid.is_empty() {
            self.avg_ms = 0.0;
            self.p95_ms = 0.0;
            self.max_ms = 0.0;
            self.jitter_ms = 0.0;
            return;
        }

        let sum: f32 = valid.iter().sum();
        self.avg_ms = sum / valid.len() as f32;
        valid.sort_by(|a, b| a.total_cmp(b));
        self.max_ms = *valid.last().unwrap_or(&0.0);
        let p95_idx = ((valid.len() as f32 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(valid.len() - 1);
        self.p95_ms = valid[p95_idx];
        self.jitter_ms = self.rfc_jitter;
    }
}

#[derive(Debug, Clone)]
pub struct PingSnapshot {
    pub gateway: TargetStats,
    pub isp_hop: TargetStats,
    pub wan: TargetStats,
    pub bufferbloat: BufferbloatSnapshot,
    pub history: VecDeque<PingSample>,
    pub verdict: NetworkVerdict,
}

impl Default for PingSnapshot {
    fn default() -> Self {
        Self {
            gateway: TargetStats::default(),
            isp_hop: TargetStats::default(),
            wan: TargetStats::default(),
            bufferbloat: BufferbloatSnapshot::default(),
            history: VecDeque::with_capacity(PING_HISTORY_CAP),
            verdict: NetworkVerdict::Measuring,
        }
    }
}

pub fn classify_verdict(wifi: &WifiSnapshot, gw: &TargetStats, wan: &TargetStats) -> NetworkVerdict {
    if !wifi.connected {
        return NetworkVerdict::Disconnected;
    }
    if gw.sent < 2 && wan.sent < 2 {
        return NetworkVerdict::Measuring;
    }
    if gw.loss_pct >= 5.0 || wan.loss_pct >= 5.0 {
        return NetworkVerdict::PacketLoss;
    }
    // A single timeout leaves current_ms empty. Use the window average instead of
    // treating the miss as a 999 ms spike when overall loss is still below 5%.
    let gw_now = gw.current_ms.unwrap_or(gw.avg_ms);
    let wan_now = wan.current_ms.unwrap_or(wan.avg_ms);
    if gw.current_ms.is_some()
        && (gw_now >= 25.0 || (gw.avg_ms > 0.5 && gw_now > gw.avg_ms * 3.5 + 12.0))
    {
        return NetworkVerdict::WifiSpike;
    }
    if gw.jitter_ms >= 5.0 || gw.p95_ms >= 20.0 {
        return NetworkVerdict::WifiJitter;
    }
    if wan.avg_ms > 1.0
        && ((wan.current_ms.is_some() && wan_now >= wan.avg_ms * 2.5 + 25.0) || wan.jitter_ms >= 12.0)
    {
        return NetworkVerdict::IspLag;
    }
    NetworkVerdict::Stable
}

pub fn compute_health_score(
    wifi: &WifiSnapshot,
    ping: &PingSnapshot,
    rf: &RfStatsSnapshot,
) -> (u8, HealthGrade) {
    if !wifi.connected {
        return (0, HealthGrade::Disconnected);
    }

    let mut score: f32 = 100.0;

    // Signal penalty (ideal >= -58 dBm)
    if wifi.rssi_dbm < -58 {
        score -= ((-58 - wifi.rssi_dbm) as f32 * 1.4).min(35.0);
    }

    // Gateway jitter penalty (ideal < 2 ms)
    if ping.gateway.jitter_ms > 2.0 {
        score -= ((ping.gateway.jitter_ms - 2.0) * 4.5).min(30.0);
    }

    // Gateway P95 latency penalty (ideal < 8 ms)
    if ping.gateway.p95_ms > 8.0 {
        score -= ((ping.gateway.p95_ms - 8.0) * 1.2).min(25.0);
    }

    // Packet loss penalty (harsh!)
    let worst_loss = ping.gateway.loss_pct.max(ping.wan.loss_pct);
    score -= (worst_loss * 5.0).min(45.0);

    // Recent spike penalty
    let recent_gw_spikes = ping
        .history
        .iter()
        .rev()
        .take(30)
        .filter(|s| s.gw_spike)
        .count();
    score -= (recent_gw_spikes as f32 * 6.0).min(24.0);

    // L2 RF TX Retry penalty (ideal < 5%, elevated > 10%)
    if let Some(retry) = rf.tx_retry_pct {
        if retry > 10.0 {
            score -= ((retry - 10.0) * 0.9).min(18.0);
        }
    }

    // QBSS Airtime Utilization penalty (ideal < 50%, congested > 60%)
    if let Some(util) = rf.airtime_util_pct {
        if util > 60.0 {
            score -= ((util - 60.0) * 0.35).min(10.0);
        }
    }

    let final_score = score.clamp(0.0, 100.0).round() as u8;
    let grade = match final_score {
        85..=100 => HealthGrade::Excellent,
        68..=84 => HealthGrade::Good,
        45..=67 => HealthGrade::Degraded,
        _ => HealthGrade::Poor,
    };
    (final_score, grade)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnomalySeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnomalyKind {
    SecondaryStaLoop,
    BackgroundScanSpike,
    PeriodicSpike60s,
    PeriodicSpike34s,
    BufferbloatDetected,
    HighRetryRate,
    DfsChannelRisk,
    RoamingHandoff,
    Disconnect,
    PhyDowngrade,
    WidthDrop,
    RssiDrop,
    GatewaySpike,
    WanSpike,
    PacketLossBurst,
}

pub fn detect_spike_cadence(timestamps_ms: &VecDeque<u64>) -> Option<AnomalyKind> {
    if timestamps_ms.len() < 4 {
        return None;
    }
    let recent: Vec<u64> = timestamps_ms.iter().rev().take(8).copied().collect();
    let mut hits_60 = 0usize;
    let mut hits_34 = 0usize;

    for pair in recent.windows(2) {
        let dt_secs = pair[0].saturating_sub(pair[1]) as f64 / 1000.0;
        if (53.0..=67.0).contains(&dt_secs) {
            hits_60 += 1;
        } else if (28.0..=39.0).contains(&dt_secs) {
            hits_34 += 1;
        }
    }

    if hits_60 >= 3 {
        Some(AnomalyKind::PeriodicSpike60s)
    } else if hits_34 >= 3 {
        Some(AnomalyKind::PeriodicSpike34s)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct AnomalyEvent {
    pub timestamp: String,
    pub epoch_secs: u64,
    pub severity: AnomalySeverity,
    pub kind: AnomalyKind,
    pub detail: String,
    pub event_id: Option<u32>,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditStatus {
    Pass,
    Warn,
    Issue,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditCheckId {
    BackgroundScan,
    WifiPowerPlan,
    PcieAspm,
    DriverIdlePower,
    DriverRss,
    DriverRoaming,
    VendorDriverTweaks,
    DeliveryOptimization,
    NetworkBloatware,
    ChannelDfsOrBand,
    SecondaryStaLoop,
}

#[derive(Debug, Clone)]
pub struct AuditCheck {
    pub id: AuditCheckId,
    pub status: AuditStatus,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamAdviceKind {
    None,
    Prefer6GhzOr5Ghz,
    ChannelWidth24Use20,
    ChannelWidthNarrowForWeakSignal,
    RoamingTooHigh,
    IdlePowerAllowSleep,
    RssDisabled,
    RssBaseCoreZero,
    LsoOnInGaming,
    LsoOffInMaxSpeed,
    ThroughputAccelOff,
    WakeOnLanActive,
    WirelessModeSuboptimal,
    VendorPowerSaveOn,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct AdapterParamInfo {
    pub reg_key: String,
    pub display_name: String,
    pub raw_value: String,
    pub display_value: String,
    pub default_value: String,
    pub status: AuditStatus,
    pub advice: ParamAdviceKind,
}

#[derive(Debug, Clone, Default)]
pub struct AdapterDriverProfile {
    pub driver_version: String,
    pub driver_date: String,
    pub pnp_instance_id: String,
    pub params: Vec<AdapterParamInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BandAdvisorSeverity {
    #[default]
    Optimal,
    Tip,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BandAdvisorKind {
    #[default]
    Disconnected,
    Clean6GhzNoMloNeeded,
    MloAsymmetricRisk,
    Weak6GhzEnableMloOrNarrow,
    HighRetryOnStrong6Ghz,
    MloHealthy,
    UpgradeToVisible6Ghz,
    FiveGhzDfsWarning,
    FiveGhzWeakNarrow80,
    FiveGhzClean,
    TwoFourGhzGamingRisk,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct BandAdvisorSnapshot {
    pub severity: BandAdvisorSeverity,
    pub headline: BandAdvisorKind,
    pub tips: Vec<BandAdvisorKind>,
    pub detail_context: String,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct NetProbeSnapshot {
    pub running: bool,
    pub completed_epoch: u64,
    pub system_dns_ip: String,
    pub system_dns_ms: Option<f32>,
    pub cloudflare_dns_ms: Option<f32>,
    pub google_dns_ms: Option<f32>,
    pub path_mtu: Option<u16>,
    pub mtu_target: String,
}

pub const SESSION_LOG_CAP: usize = 1800;

#[derive(Debug, Clone)]
pub struct SessionSample {
    pub epoch_secs: u64,
    pub rssi_dbm: i32,
    pub band: WifiBand,
    pub channel: u32,
    pub bandwidth_mhz: u32,
    pub phy_rx_mbps: u32,
    pub tx_retry_pct: Option<f32>,
    pub airtime_pct: Option<f32>,
    pub gw_ms: Option<f32>,
    pub isp_ms: Option<f32>,
    pub wan_ms: Option<f32>,
    pub gw_jitter_ms: f32,
    pub rx_mbps: f64,
    pub tx_mbps: f64,
    pub event_tag: String,
}

#[derive(Debug, Clone)]
pub struct TelemetryState {
    pub wifi: WifiSnapshot,
    pub throughput: ThroughputSnapshot,
    pub ping: PingSnapshot,
    pub rf: RfStatsSnapshot,
    pub antenna: AntennaAlignSnapshot,
    pub detected_bloatware: Vec<String>,
    pub spike_timestamps_ms: VecDeque<u64>,
    pub anomalies: VecDeque<AnomalyEvent>,
    pub audit_checks: Vec<AuditCheck>,
    pub driver_profile: AdapterDriverProfile,
    pub advisor: BandAdvisorSnapshot,
    pub net_probe: NetProbeSnapshot,
    pub session_log: VecDeque<SessionSample>,
    pub gaming_mode: bool,
    pub gaming_mode_auto: bool,
    pub health_score: u8,
    pub health_grade: HealthGrade,
    pub secondary_sta_loop_detected: bool,
    pub last_wlan_event_epoch: u64,
    pub last_wlan_event_id: Option<u32>,
}

impl Default for TelemetryState {
    fn default() -> Self {
        Self {
            wifi: WifiSnapshot::default(),
            throughput: ThroughputSnapshot::default(),
            ping: PingSnapshot::default(),
            rf: RfStatsSnapshot::default(),
            antenna: AntennaAlignSnapshot::default(),
            detected_bloatware: Vec::new(),
            spike_timestamps_ms: VecDeque::with_capacity(24),
            anomalies: VecDeque::with_capacity(ANOMALY_LOG_CAP),
            audit_checks: Vec::new(),
            driver_profile: AdapterDriverProfile::default(),
            advisor: BandAdvisorSnapshot::default(),
            net_probe: NetProbeSnapshot::default(),
            session_log: VecDeque::with_capacity(SESSION_LOG_CAP),
            gaming_mode: false,
            gaming_mode_auto: false,
            health_score: 0,
            health_grade: HealthGrade::Disconnected,
            secondary_sta_loop_detected: false,
            last_wlan_event_epoch: 0,
            last_wlan_event_id: None,
        }
    }
}

impl TelemetryState {
    pub fn push_anomaly(
        &mut self,
        severity: AnomalySeverity,
        kind: AnomalyKind,
        detail: String,
        event_id: Option<u32>,
    ) {
        let now = now_epoch_secs();
        let ts = format_local_hms();

        // Coalesce identical consecutive anomaly within 90s to avoid spamming the list
        if let Some(front) = self.anomalies.front_mut() {
            if front.kind == kind && now.saturating_sub(front.epoch_secs) <= 90 {
                front.count = front.count.saturating_add(1);
                front.epoch_secs = now;
                front.timestamp = ts;
                front.detail = detail;
                if severity == AnomalySeverity::Critical {
                    front.severity = AnomalySeverity::Critical;
                }
                return;
            }
        }

        if self.anomalies.len() >= ANOMALY_LOG_CAP {
            self.anomalies.pop_back();
        }
        self.anomalies.push_front(AnomalyEvent {
            timestamp: ts,
            epoch_secs: now,
            severity,
            kind,
            detail,
            event_id,
            count: 1,
        });
    }

    pub fn refresh_health(&mut self) {
        self.ping.verdict = classify_verdict(&self.wifi, &self.ping.gateway, &self.ping.wan);
        let (score, grade) = compute_health_score(&self.wifi, &self.ping, &self.rf);
        self.health_score = score;
        self.health_grade = grade;
    }
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn format_local_hms() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
}

pub fn format_bps(bps: f64, mbps_unit: &str, kbps_unit: &str) -> String {
    let mbps = bps / 1_000_000.0;
    if mbps >= 100.0 {
        format!("{:.0} {}", mbps, mbps_unit)
    } else if mbps >= 10.0 {
        format!("{:.1} {}", mbps, mbps_unit)
    } else if mbps >= 1.0 {
        format!("{:.2} {}", mbps, mbps_unit)
    } else {
        let kbps = (bps / 1_000.0).max(0.0);
        format!("{:.0} {}", kbps, kbps_unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_freq_to_band_and_channel() {
        assert_eq!(freq_to_band_and_channel(6135), (WifiBand::Band6Ghz, 37));
        assert_eq!(freq_to_band_and_channel(6135000), (WifiBand::Band6Ghz, 37));
        assert_eq!(freq_to_band_and_channel(5200), (WifiBand::Band5Ghz, 40));
        assert_eq!(freq_to_band_and_channel(5200000), (WifiBand::Band5Ghz, 40));
        assert_eq!(freq_to_band_and_channel(2412), (WifiBand::Band24Ghz, 1));
        assert_eq!(freq_to_band_and_channel(2484), (WifiBand::Band24Ghz, 14));
    }

    #[test]
    fn test_estimate_channel_width_wifi7() {
        assert_eq!(estimate_channel_width_mhz(5764.8, 5764.8, 7), 320);
        assert_eq!(estimate_channel_width_mhz(2882.4, 2882.4, 7), 160);
        assert_eq!(estimate_channel_width_mhz(1441.2, 1441.2, 7), 80);
        assert_eq!(estimate_channel_width_mhz(688.2, 688.2, 7), 40);
        assert_eq!(estimate_channel_width_mhz(288.2, 288.2, 7), 20);
    }

    #[test]
    fn test_jitter_and_spike_stats() {
        let mut stats = TargetStats::default();
        stats.reset("192.168.1.1".into());
        for &ms in &[2.0, 2.2, 1.9, 2.1, 2.0, 2.3] {
            assert!(!stats.push_sample(Some(ms), 15.0));
        }
        assert!(stats.jitter_ms < 0.5);
        assert_eq!(stats.loss_pct, 0.0);
        assert!(stats.push_sample(Some(145.0), 15.0));
        assert_eq!(stats.spike_count, 1);
        assert_eq!(stats.max_ms, 145.0);
    }

    #[test]
    fn test_verdict_separates_wifi_from_isp() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.rssi_dbm = -47;

        let mut gw = TargetStats::default();
        gw.reset("192.168.1.1".into());
        let mut wan = TargetStats::default();
        wan.reset("1.1.1.1".into());

        for _ in 0..5 {
            gw.push_sample(Some(2.0), 15.0);
            wan.push_sample(Some(18.0), 50.0);
        }
        assert_eq!(classify_verdict(&wifi, &gw, &wan), NetworkVerdict::Stable);

        // ISP spikes while router stays at 2ms -> IspLag
        gw.push_sample(Some(2.1), 15.0);
        wan.push_sample(Some(160.0), 50.0);
        assert_eq!(classify_verdict(&wifi, &gw, &wan), NetworkVerdict::IspLag);

        // Router itself spikes -> WifiSpike
        gw.push_sample(Some(180.0), 15.0);
        wan.push_sample(Some(195.0), 50.0);
        assert_eq!(classify_verdict(&wifi, &gw, &wan), NetworkVerdict::WifiSpike);

        // One lost router ping with low overall loss must not look like a 999 ms spike.
        gw.reset("192.168.1.1".into());
        wan.reset("1.1.1.1".into());
        for _ in 0..20 {
            gw.push_sample(Some(2.0), 15.0);
            wan.push_sample(Some(18.0), 50.0);
        }
        gw.push_sample(None, 15.0);
        wan.push_sample(Some(18.0), 50.0);
        assert_eq!(classify_verdict(&wifi, &gw, &wan), NetworkVerdict::Stable);
    }

    #[test]
    fn test_health_score_excellent_wifi7() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.rssi_dbm = -47;
        let mut ping = PingSnapshot::default();
        for _ in 0..10 {
            ping.gateway.push_sample(Some(2.0), 15.0);
            ping.wan.push_sample(Some(15.0), 50.0);
        }
        let rf = RfStatsSnapshot::default();
        let (score, grade) = compute_health_score(&wifi, &ping, &rf);
        assert_eq!(score, 100);
        assert_eq!(grade, HealthGrade::Excellent);
    }

    #[test]
    fn test_dfs_channel_detection() {
        assert!(!is_dfs_channel(WifiBand::Band6Ghz, 37, 320));
        assert!(!is_dfs_channel(WifiBand::Band5Ghz, 40, 80));
        assert!(is_dfs_channel(WifiBand::Band5Ghz, 40, 160));
        assert!(is_dfs_channel(WifiBand::Band5Ghz, 52, 80));
        assert!(is_dfs_channel(WifiBand::Band5Ghz, 100, 80));
        assert!(!is_dfs_channel(WifiBand::Band5Ghz, 149, 80));
    }

    #[test]
    fn test_bufferbloat_grading() {
        assert_eq!(BufferbloatGrade::from_delta_ms(2.5), BufferbloatGrade::APlus);
        assert_eq!(BufferbloatGrade::from_delta_ms(10.0), BufferbloatGrade::A);
        assert_eq!(BufferbloatGrade::from_delta_ms(22.0), BufferbloatGrade::B);
        assert_eq!(BufferbloatGrade::from_delta_ms(45.0), BufferbloatGrade::C);
        assert_eq!(BufferbloatGrade::from_delta_ms(95.0), BufferbloatGrade::D);
        assert_eq!(BufferbloatGrade::from_delta_ms(180.0), BufferbloatGrade::F);
    }

    #[test]
    fn test_spike_cadence_fingerprinting() {
        let mut q60 = VecDeque::new();
        for t in [1_000, 61_000, 121_500, 181_200] {
            q60.push_back(t);
        }
        assert_eq!(detect_spike_cadence(&q60), Some(AnomalyKind::PeriodicSpike60s));

        let mut q34 = VecDeque::new();
        for t in [1_000, 35_000, 69_200, 103_400] {
            q34.push_back(t);
        }
        assert_eq!(detect_spike_cadence(&q34), Some(AnomalyKind::PeriodicSpike34s));
    }

    #[test]
    fn test_format_bps_units() {
        assert_eq!(format_bps(500_000.0, "Mbps", "Kbps"), "500 Kbps");
        assert_eq!(format_bps(12_500_000.0, "Mbps", "Kbps"), "12.5 Mbps");
        assert_eq!(format_bps(450_000_000.0, "Mbps", "Kbps"), "450 Mbps");
    }

    #[test]
    fn test_i18n_languages_non_empty() {
        use crate::config::Language;
        use crate::i18n::{anomaly_title, tr, verdict_text};
        for lang in [Language::En, Language::Ru, Language::Zh] {
            let s = tr(lang);
            assert!(!s.tab_overview.is_empty());
            assert!(!s.tab_diagnostics.is_empty());
            assert!(!s.tab_settings.is_empty());
            assert!(!verdict_text(lang, NetworkVerdict::Stable).is_empty());
            assert!(!anomaly_title(lang, AnomalyKind::SecondaryStaLoop).is_empty());
        }
    }
}
