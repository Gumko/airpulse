# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :---: |
| `0.3.x` (`main`) | Yes |

## Security and Privacy Guarantees

- **Local telemetry only:** AirPulse reads Wi-Fi, ping, and adapter state on the machine. It does not upload session logs or diagnostic reports.
- **No explorer injection:** the taskbar widget is a separate layered window docked left of the tray chevron.
- **Sanitized reports:** About → Copy Debug Report (Safe) strips SSID, BSSID, gateway/ISP/DNS IPs, and adapter instance IDs.
- **Location privacy:** on Windows 11 24H2+, SSID/BSSID and the passive BSS neighbor list require Windows Location permission. AirPulse keeps working without it and does not invent a clean-channel verdict when the neighbor scan is denied.
- **Release integrity:** GitHub Releases publish `airpulse-windows-x86_64.exe` and `SHA256SUMS.txt`.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Use **GitHub Private Vulnerability Reporting** in the repository **Security → Advisories** tab so the issue can be investigated and fixed before public disclosure.
