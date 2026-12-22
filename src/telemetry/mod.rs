pub mod advisor;
pub mod audit;
pub mod events;
pub mod netprobe;
pub mod ping;
pub mod rf;
pub mod throughput;
pub mod wifi;

use crate::config::AppConfig;
use crate::model::{
    AnomalyKind, AnomalySeverity, BufferbloatGrade, PING_HISTORY_CAP, PingSample, SESSION_LOG_CAP,
    SessionSample, TelemetryState, detect_spike_cadence, now_epoch_secs,
};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum TelemetryCommand {
    SetGamingMode(bool),
    SetAutoGamingActive(bool),
    SetAntennaMode(bool),
    ForceBssRefresh,
    RerunAudit,
    RunNetProbe,
    UpdateConfig(AppConfig),
    ClearAnomalies,
}

pub struct TelemetryEngine {
    pub state: Arc<RwLock<TelemetryState>>,
    cmd_queue: Arc<Mutex<Vec<TelemetryCommand>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    _event_watcher: Option<events::WlanEventWatcher>,
}

impl TelemetryEngine {
    pub fn start(config: AppConfig, notify_ui: Arc<dyn Fn() + Send + Sync>) -> Self {
        let state = Arc::new(RwLock::new(TelemetryState::default()));
        let cmd_queue: Arc<Mutex<Vec<TelemetryCommand>>> = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let event_watcher = Some(events::WlanEventWatcher::start(
            Arc::clone(&state),
            Arc::clone(&notify_ui),
        ));

        let state_bg = Arc::clone(&state);
        let cmd_bg = Arc::clone(&cmd_queue);
        let stop_bg = Arc::clone(&stop);
        let notify_bg = Arc::clone(&notify_ui);

        let worker = thread::Builder::new()
            .name("airpulse-telemetry".to_string())
            .spawn(move || {
                telemetry_loop(config, state_bg, cmd_bg, stop_bg, notify_bg);
            })
            .ok();

        Self {
            state,
            cmd_queue,
            stop,
            worker,
            _event_watcher: event_watcher,
        }
    }

    pub fn send(&self, cmd: TelemetryCommand) {
        if let Ok(mut q) = self.cmd_queue.lock() {
            q.push(cmd);
        }
    }
}

impl Drop for TelemetryEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn telemetry_loop(
    mut config: AppConfig,
    state: Arc<RwLock<TelemetryState>>,
    cmd_queue: Arc<Mutex<Vec<TelemetryCommand>>>,
    stop: Arc<AtomicBool>,
    notify_ui: Arc<dyn Fn() + Send + Sync>,
) {
    let mut wifi_probe = wifi::WifiProbe::new();
    let mut tp_probe = throughput::ThroughputProbe::new();
    let mut rf_probe = rf::RfProbe::new();

    let mut cached_gw: Option<Ipv4Addr> = None;
    let mut cached_isp_hop: Option<Ipv4Addr> = None;
    let mut last_gw_refresh = Instant::now() - Duration::from_secs(60);
    let mut last_isp_discover = Instant::now() - Duration::from_secs(120);
    let mut need_audit = true;
    let mut manual_gaming_mode = false;
    let mut auto_gaming_active = false;
    let mut applied_gaming_mode = false;
    let mut antenna_mode = false;
    let mut antenna_tick: u32 = 0;

    // Previous Wi-Fi values for transition anomaly detection (be->ax, width drop, RSSI drop)
    let mut prev_wifi_gen: u8 = 0;
    let mut prev_bw_mhz: u32 = 0;
    let mut prev_rssi: i32 = 0;
    let mut prev_connected = false;
    let mut consecutive_gw_loss: u32 = 0;
    let start_instant = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        let tick_start = Instant::now();

        // 1. Drain pending UI commands
        let cmds: Vec<TelemetryCommand> = cmd_queue
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default();

        for cmd in cmds {
            match cmd {
                TelemetryCommand::SetGamingMode(enable) => {
                    manual_gaming_mode = enable;
                    let target_effective =
                        manual_gaming_mode || (config.auto_gaming_mode && auto_gaming_active);
                    if target_effective != applied_gaming_mode {
                        let _ = wifi_probe.set_gaming_mode(target_effective);
                        applied_gaming_mode = target_effective;
                        need_audit = true;
                    }
                    if let Ok(mut s) = state.write() {
                        s.gaming_mode = applied_gaming_mode;
                        s.gaming_mode_auto =
                            config.auto_gaming_mode && auto_gaming_active && !manual_gaming_mode;
                    }
                }
                TelemetryCommand::SetAutoGamingActive(active) => {
                    auto_gaming_active = active;
                    let target_effective =
                        manual_gaming_mode || (config.auto_gaming_mode && auto_gaming_active);
                    if target_effective != applied_gaming_mode {
                        let _ = wifi_probe.set_gaming_mode(target_effective);
                        applied_gaming_mode = target_effective;
                        need_audit = true;
                    }
                    if let Ok(mut s) = state.write() {
                        s.gaming_mode = applied_gaming_mode;
                        s.gaming_mode_auto =
                            config.auto_gaming_mode && auto_gaming_active && !manual_gaming_mode;
                    }
                }
                TelemetryCommand::SetAntennaMode(enable) => {
                    antenna_mode = enable;
                    antenna_tick = 0;
                    if let Ok(mut s) = state.write() {
                        s.antenna.active = enable;
                        if enable {
                            let cur = if s.wifi.connected { s.wifi.rssi_dbm } else { -100 };
                            s.antenna.peak_rssi_dbm = cur;
                            s.antenna.min_rssi_dbm = cur;
                            s.antenna.samples = 0;
                        }
                    }
                }
                TelemetryCommand::ForceBssRefresh => {
                    rf_probe.invalidate_bss_cache();
                }
                TelemetryCommand::RerunAudit => {
                    need_audit = true;
                }
                TelemetryCommand::RunNetProbe => {
                    let already_running = state
                        .read()
                        .map(|s| s.net_probe.running)
                        .unwrap_or(false);
                    if !already_running {
                        let guid_str = state
                            .read()
                            .map(|s| s.wifi.adapter_guid.clone())
                            .unwrap_or_default();
                        let wan_ip_probe = config
                            .wan_target
                            .parse::<Ipv4Addr>()
                            .unwrap_or(Ipv4Addr::new(1, 1, 1, 1));
                        if let Ok(mut s) = state.write() {
                            s.net_probe.running = true;
                        }
                        notify_ui();
                        let st_clone = Arc::clone(&state);
                        let ui_clone = Arc::clone(&notify_ui);
                        if thread::Builder::new()
                            .name("airpulse-netprobe".to_string())
                            .spawn(move || {
                                let res = netprobe::run_on_demand_probe(&guid_str, wan_ip_probe);
                                if let Ok(mut s) = st_clone.write() {
                                    s.net_probe = res;
                                }
                                ui_clone();
                            })
                            .is_err()
                        {
                            if let Ok(mut s) = state.write() {
                                s.net_probe.running = false;
                            }
                        }
                    }
                }
                TelemetryCommand::UpdateConfig(new_cfg) => {
                    let target_changed = new_cfg.wan_target != config.wan_target;
                    let profile_changed = new_cfg.advice_profile != config.advice_profile;
                    let auto_gaming_changed = new_cfg.auto_gaming_mode != config.auto_gaming_mode;
                    config = new_cfg;
                    if profile_changed {
                        need_audit = true;
                    }
                    if auto_gaming_changed {
                        let target_effective =
                            manual_gaming_mode || (config.auto_gaming_mode && auto_gaming_active);
                        if target_effective != applied_gaming_mode {
                            let _ = wifi_probe.set_gaming_mode(target_effective);
                            applied_gaming_mode = target_effective;
                            need_audit = true;
                        }
                        if let Ok(mut s) = state.write() {
                            s.gaming_mode = applied_gaming_mode;
                            s.gaming_mode_auto =
                                config.auto_gaming_mode && auto_gaming_active && !manual_gaming_mode;
                        }
                    }
                    if target_changed {
                        cached_isp_hop = None;
                        last_isp_discover = Instant::now() - Duration::from_secs(120);
                        if let Ok(mut s) = state.write() {
                            s.ping.wan.reset(config.wan_target.clone());
                            s.ping.isp_hop.reset(String::new());
                            s.ping.bufferbloat = Default::default();
                        }
                    }
                }
                TelemetryCommand::ClearAnomalies => {
                    if let Ok(mut s) = state.write() {
                        s.anomalies.clear();
                        s.spike_timestamps_ms.clear();
                        s.ping.gateway.spike_count = 0;
                        s.ping.wan.spike_count = 0;
                        s.secondary_sta_loop_detected = false;
                    }
                }
            }
        }

        // 2. Poll Wi-Fi, Throughput & CWNE RF Stats
        let wifi_snap = wifi_probe.poll();
        let active_guid = wifi_probe.active_interface_guid();
        let tp_snap = tp_probe.poll(active_guid);
        let gaming_on = state.read().map(|s| s.gaming_mode).unwrap_or(false);
        let rf_snap = rf_probe.poll(wifi_probe.raw_handle(), active_guid, &wifi_snap, gaming_on);

        // 3. Refresh default gateway every 10s or upon reconnect
        if wifi_snap.connected
            && (cached_gw.is_none()
                || !prev_connected
                || last_gw_refresh.elapsed() >= Duration::from_secs(10))
        {
            let new_gw = throughput::find_default_gateway_v4(active_guid);
            if new_gw != cached_gw {
                cached_gw = new_gw;
                cached_isp_hop = None;
                last_isp_discover = Instant::now() - Duration::from_secs(120);
                if let Ok(mut s) = state.write() {
                    s.ping
                        .gateway
                        .reset(cached_gw.map(|ip| ip.to_string()).unwrap_or_default());
                    s.ping.isp_hop.reset(String::new());
                }
            }
            last_gw_refresh = Instant::now();
        } else if !wifi_snap.connected {
            cached_gw = None;
            cached_isp_hop = None;
        }

        // 4. Discover ISP Hop 2 via TTL=2 every 60s (or on reconnect)
        let wan_ip = config.wan_target.parse::<Ipv4Addr>().ok();
        if wifi_snap.connected
            && (!prev_connected || last_isp_discover.elapsed() >= Duration::from_secs(60))
        {
            if let Some(wip) = wan_ip {
                let hop = ping::discover_isp_hop(wip, cached_gw, 450);
                if hop != cached_isp_hop {
                    cached_isp_hop = hop;
                    if let Ok(mut s) = state.write() {
                        s.ping
                            .isp_hop
                            .reset(cached_isp_hop.map(|ip| ip.to_string()).unwrap_or_default());
                    }
                }
            }
            last_isp_discover = Instant::now();
        }

        // 5. Triple-target ICMP Ping probe (~1 Hz even when Antenna Alignment runs at 4 Hz!)
        let do_ping = !antenna_mode || (antenna_tick % 4 == 0);
        antenna_tick = antenna_tick.wrapping_add(1);

        let (gw_rtt, hop_rtt, wan_rtt) = if wifi_snap.connected && do_ping {
            ping::ping_triple(cached_gw, cached_isp_hop, wan_ip, 650)
        } else {
            (None, None, None)
        };

        // 6. Run audit if requested (initial startup, reconnect, or user button)
        let audit_res = if need_audit || (wifi_snap.connected && !prev_connected) {
            need_audit = false;
            let dual_flag = state
                .read()
                .map(|s| s.secondary_sta_loop_detected)
                .unwrap_or(false);
            Some(audit::run_adapter_audit(
                &wifi_snap,
                &rf_snap,
                dual_flag,
                config.advice_profile,
            ))
        } else {
            None
        };

        // 7. Commit snapshot & run anomaly correlation engine
        if let Ok(mut s) = state.write() {
            if s.ping.wan.target_ip.is_empty() {
                s.ping.wan.target_ip = config.wan_target.clone();
            }

            // Update Antenna Alignment Peak Hold when active
            if antenna_mode && wifi_snap.connected && wifi_snap.rssi_dbm < 0 && wifi_snap.rssi_dbm > -100 {
                if s.antenna.samples == 0 {
                    s.antenna.peak_rssi_dbm = wifi_snap.rssi_dbm;
                    s.antenna.min_rssi_dbm = wifi_snap.rssi_dbm;
                } else {
                    s.antenna.peak_rssi_dbm = s.antenna.peak_rssi_dbm.max(wifi_snap.rssi_dbm);
                    s.antenna.min_rssi_dbm = s.antenna.min_rssi_dbm.min(wifi_snap.rssi_dbm);
                }
                s.antenna.samples = s.antenna.samples.saturating_add(1);
            }

            // Detect Wi-Fi link transitions (only when already connected on previous tick)
            if wifi_snap.connected && prev_connected {
                if prev_wifi_gen >= 7 && wifi_snap.wifi_gen > 0 && wifi_snap.wifi_gen < prev_wifi_gen {
                    s.push_anomaly(
                        AnomalySeverity::Warning,
                        AnomalyKind::PhyDowngrade,
                        format!("Wi-Fi {} -> {}", prev_wifi_gen, wifi_snap.radio_standard),
                        None,
                    );
                }
                if prev_bw_mhz >= 160
                    && wifi_snap.bandwidth_mhz > 0
                    && wifi_snap.bandwidth_mhz < prev_bw_mhz
                {
                    s.push_anomaly(
                        AnomalySeverity::Warning,
                        AnomalyKind::WidthDrop,
                        format!("{} MHz -> {} MHz", prev_bw_mhz, wifi_snap.bandwidth_mhz),
                        None,
                    );
                }
                if prev_rssi < 0 && wifi_snap.rssi_dbm < 0 && (prev_rssi - wifi_snap.rssi_dbm) >= 9 {
                    s.push_anomaly(
                        AnomalySeverity::Warning,
                        AnomalyKind::RssiDrop,
                        format!("{} dBm -> {} dBm", prev_rssi, wifi_snap.rssi_dbm),
                        None,
                    );
                }
            } else if wifi_snap.connected && !prev_connected && rf_snap.is_dfs {
                s.push_anomaly(
                    AnomalySeverity::Info,
                    AnomalyKind::DfsChannelRisk,
                    format!(
                        "5 GHz Ch {} ({} MHz) is in DFS radar band",
                        wifi_snap.channel, wifi_snap.bandwidth_mhz
                    ),
                    None,
                );
            }

            // High L2 TX Retry Rate alert
            if let Some(retry) = rf_snap.tx_retry_pct {
                if retry >= 15.0 && (tp_snap.rx_bps + tp_snap.tx_bps) > 100_000.0 {
                    s.push_anomaly(
                        AnomalySeverity::Warning,
                        AnomalyKind::HighRetryRate,
                        format!("TX Retry {:.1}% (airtime contention / weak uplink)", retry),
                        None,
                    );
                }
            }

            // Update ping stats, Bufferbloat EMA, & spike attribution (when ping ran this tick)
            if wifi_snap.connected && do_ping {
                let gw_spike = if cached_gw.is_some() {
                    s.ping.gateway.push_sample(gw_rtt, config.gateway_spike_ms)
                } else {
                    false
                };
                if cached_isp_hop.is_some() {
                    let _ = s.ping.isp_hop.push_sample(hop_rtt, config.wan_spike_ms);
                }
                let wan_spike = if wan_ip.is_some() {
                    s.ping.wan.push_sample(wan_rtt, config.wan_spike_ms)
                } else {
                    false
                };

                let now = now_epoch_secs();
                if s.ping.history.len() >= PING_HISTORY_CAP {
                    s.ping.history.pop_front();
                }
                s.ping.history.push_back(PingSample {
                    epoch_secs: now,
                    gateway_ms: gw_rtt,
                    isp_hop_ms: hop_rtt,
                    wan_ms: wan_rtt,
                    gw_spike,
                    wan_spike,
                });

                // Passive Bufferbloat Detector (idle < 2 Mbps vs loaded > 12 Mbps)
                let total_mbps = (tp_snap.rx_bps + tp_snap.tx_bps) / 1_000_000.0;
                if total_mbps < 2.0 && !gw_spike && !wan_spike {
                    if let Some(g) = gw_rtt {
                        s.ping.bufferbloat.idle_gw_ms = if s.ping.bufferbloat.idle_gw_ms <= 0.01 {
                            g
                        } else {
                            s.ping.bufferbloat.idle_gw_ms * 0.85 + g * 0.15
                        };
                    }
                    if let Some(w) = wan_rtt {
                        s.ping.bufferbloat.idle_wan_ms = if s.ping.bufferbloat.idle_wan_ms <= 0.01 {
                            w
                        } else {
                            s.ping.bufferbloat.idle_wan_ms * 0.85 + w * 0.15
                        };
                    }
                } else if total_mbps > 12.0 {
                    if let Some(g) = gw_rtt {
                        s.ping.bufferbloat.loaded_gw_ms = if s.ping.bufferbloat.loaded_gw_ms <= 0.01 {
                            g
                        } else {
                            s.ping.bufferbloat.loaded_gw_ms * 0.75 + g * 0.25
                        };
                    }
                    if let Some(w) = wan_rtt {
                        s.ping.bufferbloat.loaded_wan_ms = if s.ping.bufferbloat.loaded_wan_ms <= 0.01 {
                            w
                        } else {
                            s.ping.bufferbloat.loaded_wan_ms * 0.75 + w * 0.25
                        };
                    }
                    s.ping.bufferbloat.loaded_samples =
                        s.ping.bufferbloat.loaded_samples.saturating_add(1);

                    if s.ping.bufferbloat.idle_gw_ms > 0.05 && s.ping.bufferbloat.loaded_samples >= 3
                    {
                        let wb = (s.ping.bufferbloat.loaded_gw_ms - s.ping.bufferbloat.idle_gw_ms)
                            .max(0.0);
                        let ib = (s.ping.bufferbloat.loaded_wan_ms - s.ping.bufferbloat.idle_wan_ms)
                            .max(0.0);
                        s.ping.bufferbloat.wifi_bloat_ms = wb;
                        s.ping.bufferbloat.wan_bloat_ms = ib;
                        let grade = BufferbloatGrade::from_delta_ms(wb.max(ib));
                        s.ping.bufferbloat.grade = grade;

                        if s.ping.bufferbloat.loaded_samples >= 5 && (wb >= 30.0 || ib >= 45.0) {
                            s.push_anomaly(
                                AnomalySeverity::Warning,
                                AnomalyKind::BufferbloatDetected,
                                format!(
                                    "Grade {} (Wi-Fi +{:.0} ms / WAN +{:.0} ms under {:.0} Mbps load)",
                                    grade.label(),
                                    wb,
                                    ib,
                                    total_mbps
                                ),
                                None,
                            );
                        }
                    }
                }

                // Packet loss burst detection
                if cached_gw.is_some() && gw_rtt.is_none() {
                    consecutive_gw_loss += 1;
                    if consecutive_gw_loss == 2 {
                        let detail = format!(
                            "Router {} unreachable (2+ packets lost)",
                            s.ping.gateway.target_ip
                        );
                        s.push_anomaly(
                            AnomalySeverity::Critical,
                            AnomalyKind::PacketLossBurst,
                            detail,
                            None,
                        );
                    }
                } else {
                    consecutive_gw_loss = 0;
                }

                // Correlate gateway spike with WLAN-AutoConfig events & spike cadence fingerprint
                if gw_spike {
                    let rtt_val = gw_rtt.unwrap_or(0.0);
                    let now_ms = start_instant.elapsed().as_millis() as u64;
                    if s.spike_timestamps_ms.len() >= 24 {
                        s.spike_timestamps_ms.pop_front();
                    }
                    s.spike_timestamps_ms.push_back(now_ms);
                    let cadence_hit = detect_spike_cadence(&s.spike_timestamps_ms);

                    let recent_evt = now.saturating_sub(s.last_wlan_event_epoch) <= 3;
                    let last_eid = s.last_wlan_event_id;
                    let gw_avg = s.ping.gateway.avg_ms;

                    if recent_evt && matches!(last_eid, Some(8000 | 8002 | 11000)) {
                        s.push_anomaly(
                            AnomalySeverity::Critical,
                            AnomalyKind::SecondaryStaLoop,
                            format!(
                                "Router {:.1} ms (coincided with Event {})",
                                rtt_val,
                                last_eid.unwrap_or(0)
                            ),
                            last_eid,
                        );
                    } else if recent_evt && last_eid == Some(4001) {
                        s.push_anomaly(
                            AnomalySeverity::Warning,
                            AnomalyKind::BackgroundScanSpike,
                            format!("Router {:.1} ms (coincided with WLAN scan)", rtt_val),
                            Some(4001),
                        );
                    } else if let Some(cadence_kind) = cadence_hit {
                        s.push_anomaly(
                            AnomalySeverity::Warning,
                            cadence_kind,
                            format!("Recurring spike {:.1} ms (avg {:.1} ms)", rtt_val, gw_avg),
                            None,
                        );
                    } else {
                        s.push_anomaly(
                            AnomalySeverity::Warning,
                            AnomalyKind::GatewaySpike,
                            format!("Router {:.1} ms (avg {:.1} ms)", rtt_val, gw_avg),
                            None,
                        );
                    }
                } else if wan_spike && gw_rtt.map_or(false, |g| g < config.gateway_spike_ms) {
                    let wan_val = wan_rtt.unwrap_or(0.0);
                    s.push_anomaly(
                        AnomalySeverity::Info,
                        AnomalyKind::WanSpike,
                        format!(
                            "WAN {:.1} ms while router stayed {:.1} ms",
                            wan_val,
                            gw_rtt.unwrap_or(0.0)
                        ),
                        None,
                    );
                }

                // Append 1 Hz sample to RAM Black-Box circular buffer (zero disk I/O until exported)
                let ev_tag = if gw_rtt.is_none() && cached_gw.is_some() {
                    "LOSS".to_string()
                } else if gw_spike {
                    if now.saturating_sub(s.last_wlan_event_epoch) <= 3 {
                        format!("GW_SPIKE_EVT_{}", s.last_wlan_event_id.unwrap_or(0))
                    } else {
                        "GW_SPIKE".to_string()
                    }
                } else if wan_spike {
                    "WAN_SPIKE".to_string()
                } else {
                    String::new()
                };
                if s.session_log.len() >= SESSION_LOG_CAP {
                    s.session_log.pop_front();
                }
                let gw_jit = s.ping.gateway.jitter_ms;
                s.session_log.push_back(SessionSample {
                    epoch_secs: now,
                    rssi_dbm: wifi_snap.rssi_dbm,
                    band: wifi_snap.band,
                    channel: wifi_snap.channel,
                    bandwidth_mhz: wifi_snap.bandwidth_mhz,
                    phy_rx_mbps: wifi_snap.phy_rx_mbps.round() as u32,
                    tx_retry_pct: rf_snap.tx_retry_pct,
                    airtime_pct: rf_snap.airtime_util_pct,
                    gw_ms: gw_rtt,
                    isp_ms: hop_rtt,
                    wan_ms: wan_rtt,
                    gw_jitter_ms: gw_jit,
                    rx_mbps: tp_snap.rx_bps / 1_000_000.0,
                    tx_mbps: tp_snap.tx_bps / 1_000_000.0,
                    event_tag: ev_tag,
                });
            }

            s.wifi = wifi_snap.clone();
            s.throughput = tp_snap;
            s.rf = rf_snap;
            if let Some((checks, bloatware, driver_profile)) = audit_res {
                s.audit_checks = checks;
                s.detected_bloatware = bloatware;
                s.driver_profile = driver_profile;
            }
            s.advisor = advisor::evaluate_band_and_mlo(
                &s.wifi,
                &s.rf,
                &s.ping,
                &s.driver_profile,
                config.advice_profile,
            );
            s.refresh_health();
        }

        prev_connected = wifi_snap.connected;
        if wifi_snap.connected {
            if wifi_snap.wifi_gen > 0 {
                prev_wifi_gen = wifi_snap.wifi_gen;
            }
            if wifi_snap.bandwidth_mhz > 0 {
                prev_bw_mhz = wifi_snap.bandwidth_mhz;
            }
            if wifi_snap.rssi_dbm < 0 && wifi_snap.rssi_dbm > -100 {
                prev_rssi = wifi_snap.rssi_dbm;
            }
        }

        // Notify UI thread (taskbar widget + tray icon + flyout if visible)
        notify_ui();

        let target_ms = if antenna_mode {
            250
        } else {
            config.poll_interval_ms.clamp(500, 5000)
        };
        let target_dur = Duration::from_millis(target_ms);
        while tick_start.elapsed() < target_dur && !stop.load(Ordering::Relaxed) {
            let has_cmd = cmd_queue.lock().map(|q| !q.is_empty()).unwrap_or(false);
            if has_cmd {
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
    }
}
