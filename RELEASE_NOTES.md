# AirPulse v0.3.0

### Monitor
- Native taskbar widget left of the Windows 11 tray chevron, with Sparkline / Compact / Minimal styles.
- Acrylic flyout with Overview, RF & Signal, Diagnostics, and Settings.
- Wi-Fi 7 MLO, RSSI, TX Retry, 3-hop ping, jitter, bufferbloat, DNS/MTU, and lag-cause detection.

### Accuracy and UI
- Neighbor RF data no longer reports a clean channel when Windows Location denies the BSS list.
- TX Retry is averaged over a short window so idle ticks do not flash 0%.
- A single lost ping no longer looks like a 999 ms Wi-Fi spike.
- Russian and Chinese UI strings cover audit values, anomaly details, and adapter parameters.

### Privacy
- The sanitized debug report strips SSID, BSSID, and local IPs.
- Location remains optional: RSSI, band, channel, PHY, ping, and jitter stay available when Location is off.
