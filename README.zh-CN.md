# <img src="docs/logo.svg" width="32" height="32" align="absmiddle" alt="AirPulse" /> AirPulse

[English](README.md) | [Русский](README.ru.md) | **简体中文**

[![Release](https://img.shields.io/github/v/release/Gumko/airpulse?style=flat-square&color=38bdf8)](https://github.com/Gumko/airpulse/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Gumko/airpulse/total?style=flat-square&color=0ea5e9)](https://github.com/Gumko/airpulse/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/Gumko/airpulse/ci.yml?style=flat-square&label=CI)](https://github.com/Gumko/airpulse/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-34d399?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=flat-square)](README.zh-CN.md)
[![Pure Rust](https://img.shields.io/badge/Rust-Win32%20%2B%20Direct2D-f97316?style=flat-square&logo=rust)](Cargo.toml)

<p>
  <a href="#quick-start">快速开始</a> •
  <a href="#features">功能</a> •
  <a href="#comparison">为什么选择 AirPulse</a> •
  <a href="#how-it-works">工作原理</a> •
  <a href="#security">安全</a> •
  <a href="#roadmap">路线图</a> •
  <a href="llms.txt">llms.txt</a>
</p>

**基于纯 Rust + Win32 + Direct2D 的 Windows 11 原生超轻量 Wi-Fi 7、RSSI、抖动与卡顿根因监控工具**（无 Electron、无 WebView2、无 `explorer.exe` 注入）。

AirPulse 将紧凑**任务栏小组件停靠在系统托盘折叠箭头（`^`）左侧**，点击后打开原生 **Windows 11 Acrylic 浮窗**。它显示精确 RSSI、Wi-Fi 7 MLO、TX Retry、三跳延迟、抖动、Bufferbloat，以及导致突然卡顿的 Windows 事件。

![AirPulse 概览 — 英文界面](docs/screenshot-overview.png)

<p align="center">
  <img src="docs/screenshot-widget.png" alt="AirPulse 任务栏小组件" /><br/>
  <sub><i>位于 Windows 11 托盘箭头左侧的任务栏小组件：实时路由延迟与 RSSI</i></sub>
</p>

---

<a id="quick-start"></a>
## 🚀 快速开始（30 秒内）

### 方式 1：一行 PowerShell（便携 `.exe`）
从 GitHub 下载最新版本并启动（无需安装 Rust）：
```powershell
irm https://github.com/Gumko/airpulse/releases/latest/download/airpulse-windows-x86_64.exe -OutFile airpulse.exe; .\airpulse.exe
```
也可以从 [**Releases**](https://github.com/Gumko/airpulse/releases/latest) 手动下载，并用 `SHA256SUMS.txt` 校验（`Get-FileHash .\airpulse-windows-x86_64.exe -Algorithm SHA256`）。

> **Windows 11 24H2+：** 读取 SSID / BSSID 以及被动邻居扫描需要为桌面应用开启**位置**权限。关闭定位后，RSSI、频段、信道、PHY、延迟和抖动仍然可用。

<details>
<summary><b>方式 2：从源码编译（Rust Edition 2024）</b></summary>

```powershell
git clone https://github.com/Gumko/airpulse.git
cd airpulse
cargo test --locked
cargo build --release --locked
```

生成的独立程序位于 `target\release\airpulse.exe`。

</details>

---

<a id="features"></a>
## ✨ 功能

- **`^` 左侧原生任务栏小组件**，可选动态托盘图标。三种样式：Sparkline、Compact、Minimal。全屏游戏时自动隐藏。不注入 `explorer.exe`。
- **Windows 11 Acrylic 浮窗**，包含概览、射频与信号、诊断、设置。支持深色/浅色主题、强调色和 Per-Monitor V2 DPI。
- **Wi-Fi 7 / 6E 遥测：** RSSI、MLO 链路、频段、信道、频宽、PHY、TX Retry %、FCS 错误和 TCP 重传。24H2+ 使用 `WLAN_REALTIME_CONNECTION_QUALITY`，旧版本自动回退。
- **被动射频核心：** 使用 `WlanGetNetworkBssList`，不触发主动 `WlanScan`。提供 QBSS 占用、802.11r/k/v、CCI/ACI、DFS，以及频段与 MLO 顾问。若定位权限拒绝邻居列表，AirPulse 会标明扫描不可用，而不会把信道报成干净。
- **三跳 Mini-MTR：** 通过原生 `IcmpSendEcho` 探测网关、运营商第二跳和 WAN。提供 RFC 3550 抖动、P95、丢包、突刺计数和被动 Bufferbloat 评级。
- **卡顿根因检测：** 订阅 `WLAN-AutoConfig` 事件，并结合突刺周期识别 DualWifi / Secondary STA 循环、漫游、PHY 降级和频宽回落。
- **游戏模式：** 暂停 Windows 后台扫描，也可在全屏时自动开启，退出后恢复默认设置。
- **网卡体检 + `Ndi\params` 检查器：** 11 项低延迟检查、设备管理器高级属性、按需 DNS / Path MTU，以及约 30 分钟内存黑匣子 CSV 导出。
- **三语界面：** English、Русский、简体中文，首次启动跟随 Windows 语言。

<p align="center">
  <img src="docs/screenshot-rf.png" width="280" alt="AirPulse 射频标签页" />
  <img src="docs/screenshot-diagnostics.png" width="280" alt="AirPulse 诊断标签页" />
  <img src="docs/screenshot-settings.png" width="280" alt="AirPulse 设置标签页" />
</p>

---

<a id="comparison"></a>
## ⚖️ 为什么选择 AirPulse？

| 能力 | AirPulse | Windows Wi-Fi 图标 | 常见叠加层工具 |
| :--- | :---: | :---: | :---: |
| **精确 RSSI、MLO、TX Retry、抖动** | ✅ | ❌ 只有信号格 | ⚠️ 视工具而定 |
| **原生任务栏小组件，不注入 explorer** | ✅ | ❌ | ❌ 常见叠加层 / 注入 |
| **纯 Rust 单文件 `.exe`（约 549 KB）** | ✅ | — | ❌ Electron / 额外运行时 |
| **卡顿事件 + DualWifi 周期识别** | ✅ | ❌ | ⚠️ 通常只有延迟曲线 |
| **被动 BSS 扫描，无 `WlanScan` 卡顿** | ✅ | ❌ | ⚠️ 常见主动扫描 |
| **三语界面（`EN` / `RU` / `ZH`）** | ✅ | 仅系统语言 | ⚠️ 较少 |

---

<a id="roadmap"></a>
## 🗺️ 路线图

- [x] 任务栏小组件、Acrylic 浮窗、Wi-Fi 7 MLO、三跳延迟、抖动与卡顿根因检测
- [x] 被动射频顾问、游戏模式、网卡体检、DNS/MTU 探测与 CSV 黑匣子
- [x] 英语 / 俄语 / 简体中文界面
- [x] 当 Windows 定位拒绝邻居 BSS 列表时，如实显示射频状态
- [ ] 可选且不影响反作弊的应用内叠加层
- [ ] CSV 导出后的历史会话对比

---

## 💡 常见用法

<details>
<summary><b>展开常见用法与排查说明</b></summary>

- **游戏大约每 60 秒回弹一次：** 打开 **诊断**，查看 Secondary STA / DualWifi 事件。部分 Valve 游戏会按这个周期卡住无线网卡；检测器会列出对应的 WLAN 事件。
- **6 GHz 信号很强但 TX Retry 偏高：** 打开 **射频与信号**。顾问可能建议检查天线朝向、上行拥塞，或将 320 MHz 收窄到 160 MHz。
- **SSID 被隐藏 / 定位关闭：** 打开 **设置 → 隐私和安全性 → 位置**，并允许桌面应用。即使不开启，RSSI、延迟和抖动仍然可用。
- **需要提交 GitHub issue 报告：** 关于 → **复制安全调试报告**。报告会去掉 SSID、BSSID 和本地 IP。
- **给 AI 代理与爬虫：** 见 [llms.txt](llms.txt)。

</details>

---

<a id="how-it-works"></a>
## ⚙️ 工作原理

AirPulse 只在本机运行。遥测来自 Windows WLAN、ICMP、IP Helper 和 WLAN-AutoConfig 事件，不会上传。

```mermaid
flowchart LR
  WLAN["wlanapi / ICMP / IP Helper"] --> Core["AirPulse 遥测"]
  EVT["WLAN-AutoConfig 事件"] --> Core
  Core --> Widget["任务栏小组件"]
  Core --> Flyout["Acrylic 浮窗"]
  Core --> CSV["内存黑匣子 / CSV"]
```

1. **Wi-Fi 采样：** 从 `wlanapi` 读取 RSSI、PHY、MLO 和 MAC 计数器，从不触发后台 `WlanScan`。
2. **路径采样：** 并行 ICMP 探测网关、运营商第二跳和 WAN 目标，并在滚动窗口中计算抖动与丢包。
3. **原因采样：** 将 WLAN 事件和突刺周期与实时延迟曲线对齐。

---

<a id="security"></a>
## 🛡️ 安全与隐私

> 完整说明见 **[SECURITY.md](SECURITY.md)**。发行版会发布 `airpulse-windows-x86_64.exe` 和 `SHA256SUMS.txt`。

| 审核项 | 状态 | 说明 |
| :--- | :--- | :--- |
| **SHA-256** | ✅ **已发布** | 每个 [**Release**](https://github.com/Gumko/airpulse/releases/latest) 都附带 `SHA256SUMS.txt` |
| **网络策略** | ✅ **本地遥测** | 不上传会话数据 |
| **隐私** | ✅ **安全报告** | 安全调试报告会去掉 SSID、BSSID 和本地 IP |
| **注入** | ✅ **不挂钩 explorer** | 独立 layered 窗口，兼容反作弊 |
| **源码** | ✅ **开放 Rust** | Win32 + Direct2D，无捆绑运行时 |

*说明：* 便携 `.exe` 未签名，Windows SmartScreen 可能提示未知发布者。请核对 `SHA256SUMS.txt`，或从源码自行编译。

---

## ⭐ Star 历史

[![Star History Chart](https://api.star-history.com/svg?repos=Gumko/airpulse&type=Date)](https://www.star-history.com/#Gumko/airpulse&Date)

---

## 🤝 贡献

欢迎提交改进、网卡报告和问题反馈。
- 请阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [行为准则](CODE_OF_CONDUCT.md)
- 提交 [Bug 报告](https://github.com/Gumko/airpulse/issues/new?template=bug_report.yml) 或 [功能请求](https://github.com/Gumko/airpulse/issues/new?template=feature_request.yml)

> 如果 **AirPulse** 帮你找到了 Wi-Fi 卡顿原因，欢迎给仓库点一个 ⭐，方便其他人发现这个项目。

---

## ☕ 支持项目

AirPulse 完全免费且开源。如果它帮你看到了 Windows Wi-Fi 图标没有显示的信息，欢迎自愿支持：

| 币种 / 网络 | 地址 |
| :--- | :--- |
| **USDT (TRC-20)** | `TATdZicvZd18KQ3L8MqtNuw2t9cLL4WmKu` |
| **TON / GRAM** | `UQApB3sRWs_IygkQLdPznIDHQcECTC6AC2oW_wUp1YZPibsx` |
| **Bitcoin (BTC)** | `bc1qa9p2t2fckj7u2ld22yk6xye5du0pg9r80c6n43` |
| **Ethereum (ETH)** | `0xCF6d5504aBb02763bc150011015baDCcfd70FBbd` |

---

## 📄 许可证

MIT — 见 [LICENSE](LICENSE)。
