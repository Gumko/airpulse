# AirPulse v0.3.1

### Taskbar widget
- The widget is docked inside the Windows taskbar, so it stays visible when Start opens, windows minimize, or the flyout opens.
- A compatibility manifest lets the layered widget live as a taskbar child window.
- Taskbar frame lookup no longer blocks the UI thread, so the widget stays clickable.
- The flyout uses the monitor DPI on first open after a scale change.

### Monitor
- Native taskbar widget left of the Windows 11 tray chevron, with Sparkline / Compact / Minimal styles.
- Acrylic flyout with Overview, RF & Signal, Diagnostics, and Settings.
- Wi-Fi 7 MLO, RSSI, TX Retry, 3-hop ping, jitter, bufferbloat, DNS/MTU, and lag-cause detection.
