use crate::config::AdviceProfile;
use crate::model::{
    AdapterDriverProfile, BandAdvisorKind, BandAdvisorSeverity, BandAdvisorSnapshot, PingSnapshot,
    RfStatsSnapshot, WifiBand, WifiSnapshot, is_dfs_channel,
};

/// Evaluates current band, channel width, RSSI, RF contention, and Wi-Fi 7 MLO links
/// using CWNE engineering heuristics tailored to the selected `AdviceProfile`.
pub fn evaluate_band_and_mlo(
    wifi: &WifiSnapshot,
    rf: &RfStatsSnapshot,
    ping: &PingSnapshot,
    _driver: &AdapterDriverProfile,
    profile: AdviceProfile,
) -> BandAdvisorSnapshot {
    if !wifi.connected {
        return BandAdvisorSnapshot {
            severity: BandAdvisorSeverity::Tip,
            headline: BandAdvisorKind::Disconnected,
            tips: Vec::new(),
            detail_context: String::new(),
        };
    }

    let retry = rf.tx_retry_pct.unwrap_or(0.0);
    let bw = wifi.bandwidth_mhz;
    let is_mlo = wifi.mlo_links.len() >= 2;
    let mut tips = Vec::new();

    if is_mlo {
        let has_24 = wifi.mlo_links.iter().any(|l| l.band == WifiBand::Band24Ghz);
        let max_rssi = wifi
            .mlo_links
            .iter()
            .map(|l| l.rssi_dbm)
            .filter(|&r| r < 0 && r > -100)
            .max()
            .unwrap_or(wifi.rssi_dbm);
        let min_rssi = wifi
            .mlo_links
            .iter()
            .map(|l| l.rssi_dbm)
            .filter(|&r| r < 0 && r > -100)
            .min()
            .unwrap_or(wifi.rssi_dbm);
        let spread = max_rssi.saturating_sub(min_rssi);
        let has_6g_strong = wifi
            .mlo_links
            .iter()
            .any(|l| l.band == WifiBand::Band6Ghz && l.rssi_dbm >= -62 && l.bandwidth_mhz >= 160);
        let secondary_dfs = wifi
            .mlo_links
            .iter()
            .any(|l| is_dfs_channel(l.band, l.channel, l.bandwidth_mhz));

        let ctx = format!(
            "MLO {} links · RSSI {}..{} dBm · Retry {:.1}%",
            wifi.mlo_links.len(),
            min_rssi,
            max_rssi,
            retry
        );

        let asymmetric_risk = profile != AdviceProfile::MaxSpeed
            && (has_24
                || (has_6g_strong
                    && (spread >= 10
                        || secondary_dfs
                        || rf.cci_count > 1
                        || ping.gateway.jitter_ms >= 3.5)));

        return if asymmetric_risk {
            BandAdvisorSnapshot {
                severity: BandAdvisorSeverity::Warning,
                headline: BandAdvisorKind::MloAsymmetricRisk,
                tips,
                detail_context: ctx,
            }
        } else {
            BandAdvisorSnapshot {
                severity: BandAdvisorSeverity::Optimal,
                headline: BandAdvisorKind::MloHealthy,
                tips,
                detail_context: ctx,
            }
        };
    }

    // Single-link evaluation
    let ctx = format!(
        "{} Ch {} ({} MHz) · {} dBm · Retry {:.1}%",
        wifi.band.short_label(),
        wifi.channel,
        bw,
        wifi.rssi_dbm,
        retry
    );

    match wifi.band {
        WifiBand::Band6Ghz => {
            if wifi.rssi_dbm <= -67 {
                if bw >= 320 && wifi.rssi_dbm <= -68 {
                    tips.push(BandAdvisorKind::Weak6GhzEnableMloOrNarrow);
                }
                BandAdvisorSnapshot {
                    severity: BandAdvisorSeverity::Warning,
                    headline: BandAdvisorKind::Weak6GhzEnableMloOrNarrow,
                    tips,
                    detail_context: ctx,
                }
            } else if retry >= 8.0 {
                BandAdvisorSnapshot {
                    severity: BandAdvisorSeverity::Warning,
                    headline: BandAdvisorKind::HighRetryOnStrong6Ghz,
                    tips,
                    detail_context: ctx,
                }
            } else {
                BandAdvisorSnapshot {
                    severity: BandAdvisorSeverity::Optimal,
                    headline: BandAdvisorKind::Clean6GhzNoMloNeeded,
                    tips,
                    detail_context: ctx,
                }
            }
        }
        WifiBand::Band5Ghz => {
            if rf.strong_6ghz_ap_rssi.is_some_and(|r| r >= -66) {
                if rf.is_dfs && profile == AdviceProfile::Gaming {
                    tips.push(BandAdvisorKind::FiveGhzDfsWarning);
                }
                return BandAdvisorSnapshot {
                    severity: BandAdvisorSeverity::Tip,
                    headline: BandAdvisorKind::UpgradeToVisible6Ghz,
                    tips,
                    detail_context: format!(
                        "{} · 6 GHz AP {} dBm",
                        ctx,
                        rf.strong_6ghz_ap_rssi.unwrap_or(-65)
                    ),
                };
            }

            if rf.is_dfs && profile == AdviceProfile::Gaming {
                if bw >= 160 && (wifi.rssi_dbm < -66 || rf.cci_count > 0) {
                    tips.push(BandAdvisorKind::FiveGhzWeakNarrow80);
                }
                return BandAdvisorSnapshot {
                    severity: BandAdvisorSeverity::Warning,
                    headline: BandAdvisorKind::FiveGhzDfsWarning,
                    tips,
                    detail_context: ctx,
                };
            }

            if bw >= 160 && (wifi.rssi_dbm < -67 || rf.cci_count > 0 || retry >= 6.0) {
                return BandAdvisorSnapshot {
                    severity: BandAdvisorSeverity::Tip,
                    headline: BandAdvisorKind::FiveGhzWeakNarrow80,
                    tips,
                    detail_context: ctx,
                };
            }

            BandAdvisorSnapshot {
                severity: BandAdvisorSeverity::Optimal,
                headline: BandAdvisorKind::FiveGhzClean,
                tips,
                detail_context: ctx,
            }
        }
        WifiBand::Band24Ghz => {
            if rf.strong_6ghz_ap_rssi.is_some_and(|r| r >= -70) {
                tips.push(BandAdvisorKind::UpgradeToVisible6Ghz);
            }
            BandAdvisorSnapshot {
                severity: BandAdvisorSeverity::Warning,
                headline: BandAdvisorKind::TwoFourGhzGamingRisk,
                tips,
                detail_context: ctx,
            }
        }
        WifiBand::Unknown => BandAdvisorSnapshot {
            severity: BandAdvisorSeverity::Tip,
            headline: BandAdvisorKind::FiveGhzClean,
            tips,
            detail_context: ctx,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MloLinkInfo;

    #[test]
    fn test_advisor_clean_6ghz_no_mlo_needed() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.band = WifiBand::Band6Ghz;
        wifi.channel = 37;
        wifi.bandwidth_mhz = 320;
        wifi.rssi_dbm = -44;
        let rf = RfStatsSnapshot {
            tx_retry_pct: Some(0.5),
            cci_count: 0,
            ..Default::default()
        };
        let res = evaluate_band_and_mlo(
            &wifi,
            &rf,
            &PingSnapshot::default(),
            &AdapterDriverProfile::default(),
            AdviceProfile::Gaming,
        );
        assert_eq!(res.severity, BandAdvisorSeverity::Optimal);
        assert_eq!(res.headline, BandAdvisorKind::Clean6GhzNoMloNeeded);
    }

    #[test]
    fn test_advisor_mlo_asymmetric_warning_in_gaming() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.band = WifiBand::Band6Ghz;
        wifi.rssi_dbm = -48;
        wifi.mlo_links = vec![
            MloLinkInfo {
                link_id: 0,
                band: WifiBand::Band6Ghz,
                channel: 37,
                freq_mhz: 6135,
                bandwidth_mhz: 320,
                rssi_dbm: -48,
            },
            MloLinkInfo {
                link_id: 1,
                band: WifiBand::Band5Ghz,
                channel: 100,
                freq_mhz: 5500,
                bandwidth_mhz: 160,
                rssi_dbm: -63,
            },
        ];
        let rf = RfStatsSnapshot::default();
        let res = evaluate_band_and_mlo(
            &wifi,
            &rf,
            &PingSnapshot::default(),
            &AdapterDriverProfile::default(),
            AdviceProfile::Gaming,
        );
        assert_eq!(res.severity, BandAdvisorSeverity::Warning);
        assert_eq!(res.headline, BandAdvisorKind::MloAsymmetricRisk);
    }

    #[test]
    fn test_advisor_weak_6ghz_narrow_or_mlo() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.band = WifiBand::Band6Ghz;
        wifi.channel = 37;
        wifi.bandwidth_mhz = 320;
        wifi.rssi_dbm = -71;
        let rf = RfStatsSnapshot {
            tx_retry_pct: Some(11.0),
            ..Default::default()
        };
        let res = evaluate_band_and_mlo(
            &wifi,
            &rf,
            &PingSnapshot::default(),
            &AdapterDriverProfile::default(),
            AdviceProfile::Gaming,
        );
        assert_eq!(res.severity, BandAdvisorSeverity::Warning);
        assert_eq!(res.headline, BandAdvisorKind::Weak6GhzEnableMloOrNarrow);
    }

    #[test]
    fn test_advisor_strong_6ghz_high_retry_is_not_weak_signal() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.band = WifiBand::Band6Ghz;
        wifi.channel = 37;
        wifi.bandwidth_mhz = 320;
        wifi.rssi_dbm = -39;
        let rf = RfStatsSnapshot {
            tx_retry_pct: Some(19.0),
            ..Default::default()
        };
        let res = evaluate_band_and_mlo(
            &wifi,
            &rf,
            &PingSnapshot::default(),
            &AdapterDriverProfile::default(),
            AdviceProfile::Gaming,
        );
        assert_eq!(res.severity, BandAdvisorSeverity::Warning);
        assert_eq!(res.headline, BandAdvisorKind::HighRetryOnStrong6Ghz);
    }

    #[test]
    fn test_advisor_5ghz_upgrade_to_6ghz() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.band = WifiBand::Band5Ghz;
        wifi.channel = 36;
        wifi.bandwidth_mhz = 160;
        wifi.rssi_dbm = -54;
        let rf = RfStatsSnapshot {
            strong_6ghz_ap_rssi: Some(-56),
            ..Default::default()
        };
        let res = evaluate_band_and_mlo(
            &wifi,
            &rf,
            &PingSnapshot::default(),
            &AdapterDriverProfile::default(),
            AdviceProfile::Balanced,
        );
        assert_eq!(res.severity, BandAdvisorSeverity::Tip);
        assert_eq!(res.headline, BandAdvisorKind::UpgradeToVisible6Ghz);
    }

    #[test]
    fn test_advisor_24ghz_warning() {
        let mut wifi = WifiSnapshot::default();
        wifi.connected = true;
        wifi.band = WifiBand::Band24Ghz;
        wifi.channel = 6;
        wifi.bandwidth_mhz = 40;
        wifi.rssi_dbm = -50;
        let res = evaluate_band_and_mlo(
            &wifi,
            &RfStatsSnapshot::default(),
            &PingSnapshot::default(),
            &AdapterDriverProfile::default(),
            AdviceProfile::Gaming,
        );
        assert_eq!(res.severity, BandAdvisorSeverity::Warning);
        assert_eq!(res.headline, BandAdvisorKind::TwoFourGhzGamingRisk);
    }
}
