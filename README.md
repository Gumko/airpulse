# <img src="docs/logo.svg" width="32" height="32" align="absmiddle" alt="AirPulse" /> AirPulse

**English** | [Русский](README.ru.md) | [简体中文](README.zh-CN.md)

[![Release](https://img.shields.io/github/v/release/Gumko/airpulse?style=flat-square&color=38bdf8)](https://github.com/Gumko/airpulse/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Gumko/airpulse/total?style=flat-square&color=0ea5e9)](https://github.com/Gumko/airpulse/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/Gumko/airpulse/ci.yml?style=flat-square&label=CI)](https://github.com/Gumko/airpulse/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-34d399?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=flat-square)](README.md)
[![Pure Rust](https://img.shields.io/badge/Rust-Win32%20%2B%20Direct2D-f97316?style=flat-square&logo=rust)](Cargo.toml)

<p>
  <a href="#quick-start">Quick Start</a> •
  <a href="#features">Features</a> •
  <a href="#comparison">Why AirPulse</a> •
  <a href="#how-it-works">How It Works</a> •
  <a href="#security">Security</a> •
  <a href="#roadmap">Roadmap</a> •
  <a href="llms.txt">llms.txt</a>
</p>

**Ultra-lightweight native Windows 11 Wi-Fi 7, RSSI, jitter, and lag-cause monitor** — built with pure **Rust + Win32 + Direct2D** (zero Electron, zero WebView2, zero `explorer.exe` injection).

AirPulse docks a compact **taskbar widget left of the system tray chevron (`^`)** and opens a native **Windows 11 Acrylic flyout**. It shows exact RSSI, Wi-Fi 7 MLO, TX Retry, 3-hop ping, jitter, bufferbloat, and the Windows events behind sudden lag spikes.

![AirPulse Overview — English UI](docs/screenshot-overview.png)

<p align="center">
  <img src="docs/screenshot-widget.png" alt="AirPulse taskbar widget" /><br/>
  <sub><i>Taskbar widget left of the Windows 11 tray chevron: live router ping and RSSI</i></sub>
</p>

---

<a id="quick-start"></a>
## 🚀 Quick Start (Under 30 Seconds)

### Option 1: One-Line PowerShell (Portable `.exe`)
Download the latest release directly from GitHub and launch it (no Rust required):
```powershell
irm https://github.com/Gumko/airpulse/releases/latest/download/airpulse-windows-x86_64.exe -OutFile airpulse.exe; .\airpulse.exe
```
Or download manually from [**Releases**](https://github.com/Gumko/airpulse/releases/latest) and verify `SHA256SUMS.txt` (`Get-FileHash .\airpulse-windows-x86_64.exe -Algorithm SHA256`).

> **Windows 11 24H2+:** SSID / BSSID and the passive neighbor scan need **Location** permission for desktop apps. RSSI, band, channel, PHY, ping, and jitter still work when Location is off.

<details>
<summary><b>Option 2: Build from Source (Rust Edition 2024)</b></summary>

```powershell
git clone https://github.com/Gumko/airpulse.git
cd airpulse
cargo test --locked
cargo build --release --locked
```

The standalone binary is created at `target\release\airpulse.exe`.

</details>

---

<a id="features"></a>
## ✨ Features

- **Native taskbar widget left of `^`**, with optional dynamic tray icon. Three widget styles: Sparkline, Compact, and Minimal. Auto-hides in fullscreen games. No `explorer.exe` injection.
- **Windows 11 Acrylic flyout** with Overview, RF & Signal, Diagnostics, and Settings. Dark/Light theme, accent color, and Per-Monitor V2 DPI.
- **Wi-Fi 7 / 6E telemetry:** RSSI, MLO links, band, channel, width, PHY rate, TX Retry %, FCS errors, and TCP retransmits. Uses `WLAN_REALTIME_CONNECTION_QUALITY` on 24H2+ with fallback for older builds.
- **Passive RF core:** `WlanGetNetworkBssList` without active `WlanScan`. QBSS airtime, 802.11r/k/v, CCI/ACI, DFS, and a Band & MLO advisor. If Location denies the neighbor list, AirPulse shows the scan as unavailable instead of calling the channel clean.
- **3-hop Mini-MTR:** gateway, ISP hop 2, and WAN via native `IcmpSendEcho`. RFC 3550 jitter, P95, loss, spike counts, and a passive bufferbloat grade.
- **Lag Cause Detector:** push-based `WLAN-AutoConfig` events plus spike-cadence matching for DualWifi / Secondary STA loops, roaming, PHY downgrades, and channel-width drops.
- **Gaming Mode:** pauses Windows background scans and can start automatically in fullscreen. Restores defaults on exit.
- **Adapter audit + `Ndi\params` inspector:** 11 low-latency checks, Device Manager Advanced properties, on-demand DNS / Path MTU, and a 30-minute RAM black-box CSV export.
- **Trilingual UI:** English, Russian, and Simplified Chinese, with Windows language detection on first launch.

<p align="center">
  <img src="docs/screenshot-rf.png" width="280" alt="AirPulse RF and Signal tab" />
  <img src="docs/screenshot-diagnostics.png" width="280" alt="AirPulse Diagnostics tab" />
  <img src="docs/screenshot-settings.png" width="280" alt="AirPulse Settings tab" />
</p>

---

<a id="comparison"></a>
## ⚖️ Why AirPulse?

| Capability | AirPulse | Windows Wi-Fi tray | Typical overlay tools |
| :--- | :---: | :---: | :---: |
| **Exact RSSI, MLO, TX Retry, jitter** | ✅ | ❌ 3 bars only | ⚠️ Varies |
| **Native taskbar widget, no explorer injection** | ✅ | ❌ | ❌ Often overlay / inject |
| **Pure Rust single `.exe` (~549 KB)** | ✅ | — | ❌ Electron / extra runtimes |
| **Lag-cause events + DualWifi cadence** | ✅ | ❌ | ⚠️ Ping graph only |
| **Passive BSS scan, no `WlanScan` hitch** | ✅ | ❌ | ⚠️ Often active scan |
| **Trilingual UI (`EN` / `RU` / `ZH`)** | ✅ | OS language only | ⚠️ Rare |

---

<a id="roadmap"></a>
## 🗺️ Roadmap

- [x] Taskbar widget, Acrylic flyout, Wi-Fi 7 MLO, 3-hop ping, jitter, and lag-cause detector
- [x] Passive RF advisor, Gaming Mode, adapter audit, DNS/MTU probe, and CSV black box
- [x] English / Russian / Simplified Chinese UI
- [x] Honest RF state when Windows Location denies the neighbor BSS list
- [ ] Optional per-app overlay that stays anti-cheat safe
- [ ] Historical session compare after CSV export

---

## 💡 Common Use Cases & FAQ

<details>
<summary><b>Click to expand common use cases &amp; troubleshooting</b></summary>

- **Game rubberbanding every ~60 seconds:** open **Diagnostics** and look for Secondary STA / DualWifi events. Valve titles can hitch the radio on that cadence; the detector surfaces the matching WLAN events.
- **Strong 6 GHz signal but high TX Retry:** open **RF & Signal**. The advisor can recommend checking antenna aim, uplink contention, or narrowing 320→160 MHz.
- **SSID shows as hidden / Location Off:** enable **Settings → Privacy & security → Location** and allow desktop apps. AirPulse keeps RSSI, ping, and jitter without it.
- **Need a report for a GitHub issue:** About → **Copy Debug Report (Safe)**. It strips SSID, BSSID, and local IPs.
- **For AI Agents & Crawlers:** see [llms.txt](llms.txt).

</details>

---

<a id="how-it-works"></a>
## ⚙️ How It Works

AirPulse stays on the local machine. Telemetry comes from Windows WLAN, ICMP, IP Helper, and WLAN-AutoConfig events. Nothing is uploaded.

```mermaid
flowchart LR
  WLAN["wlanapi / ICMP / IP Helper"] --> Core["AirPulse telemetry"]
  EVT["WLAN-AutoConfig events"] --> Core
  Core --> Widget["Taskbar widget"]
  Core --> Flyout["Acrylic flyout"]
  Core --> CSV["RAM black box / CSV"]
```

1. **Wi-Fi sample:** RSSI, PHY, MLO, and MAC counters from `wlanapi`. Background `WlanScan` is never triggered.
2. **Path sample:** parallel ICMP to the gateway, ISP hop 2, and the WAN target, with jitter and loss over a rolling window.
3. **Cause sample:** subscribed WLAN events and spike cadence are correlated with the live ping graph.

| Module | Native API | Purpose |
| --- | --- | --- |
| `src/telemetry/wifi.rs` | `wlanapi.dll` | Wi-Fi 7 MLO, RSSI, PHY, Gaming Mode |
| `src/telemetry/rf.rs` | `WlanGetNetworkBssList`, TCP stats | TX Retry, FCS, CCI/ACI |
| `src/telemetry/ping.rs` | `IcmpSendEcho` | 3-hop Mini-MTR and jitter |
| `src/telemetry/events.rs` | `wevtapi.dll` | Lag-cause detector |
| `src/ui/` | Direct2D / DirectWrite / DWM | Widget, tray, Acrylic flyout |

---

<a id="security"></a>
## 🛡️ Security & Privacy

> Full details: **[SECURITY.md](SECURITY.md)**. Releases publish `airpulse-windows-x86_64.exe` and `SHA256SUMS.txt`.

| Audit Criterion | Status | Details |
| :--- | :--- | :--- |
| **SHA-256 Checksums** | ✅ **Published** | `SHA256SUMS.txt` on every [**Release**](https://github.com/Gumko/airpulse/releases/latest) |
| **Network Policy** | ✅ **Local telemetry** | No session upload; ping targets are the gateway, ISP hop, and the configured WAN host |
| **Privacy** | ✅ **Sanitized report** | Safe debug report strips SSID, BSSID, and local IPs |
| **Injection** | ✅ **No explorer hook** | Separate layered widget window, anti-cheat safe |
| **Source Code** | ✅ **Open Rust** | Win32 + Direct2D, no bundled runtime |

*Note:* the portable `.exe` is unsigned, so Windows SmartScreen may show an unknown publisher prompt. Verify `SHA256SUMS.txt` or build from source.

---

## ⭐ Star History

[![Star History Chart](https://api.star-history.com/svg?repos=Gumko/airpulse&type=Date)](https://www.star-history.com/#Gumko/airpulse&Date)

---

## 🤝 Contributing

Contributions, adapter reports, and bug reports are welcome!
- Read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md)
- Open a [Bug Report](https://github.com/Gumko/airpulse/issues/new?template=bug_report.yml) or [Feature Request](https://github.com/Gumko/airpulse/issues/new?template=feature_request.yml)

> If **AirPulse** helped you find a Wi-Fi lag spike, consider giving the repository a ⭐ — it helps others discover the project!

---

## ☕ Support the Project

AirPulse is 100% free and open-source. If it helped you see what the Windows Wi-Fi icon hides, voluntary donations are greatly appreciated:

| Coin / Network | Address |
| :--- | :--- |
| **USDT (TRC-20)** | `TATdZicvZd18KQ3L8MqtNuw2t9cLL4WmKu` |
| **TON / GRAM** | `UQApB3sRWs_IygkQLdPznIDHQcECTC6AC2oW_wUp1YZPibsx` |
| **Bitcoin (BTC)** | `bc1qa9p2t2fckj7u2ld22yk6xye5du0pg9r80c6n43` |
| **Ethereum (ETH)** | `0xCF6d5504aBb02763bc150011015baDCcfd70FBbd` |

---

## 📄 License

MIT — see [LICENSE](LICENSE).
