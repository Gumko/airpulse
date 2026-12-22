# Contributing to AirPulse

Thank you for your interest in improving AirPulse.

## Development Setup

1. Install [Rust](https://rustup.rs/) (Edition 2024) on Windows 10/11.
2. Clone the repository:
   ```powershell
   git clone https://github.com/Gumko/airpulse.git
   cd airpulse
   ```
3. Run the verification suite before opening a PR:
   ```powershell
   cargo test --locked
   cargo clippy --all-targets --locked
   cargo build --release --locked
   ```

## Guidelines

- **Pure Rust and native Win32:** keep the app on Direct2D / DirectWrite / WLAN / ICMP. Do not add Electron, WebView2, or helper processes such as `netsh.exe` or `ping.exe`.
- **No explorer injection:** the taskbar widget must stay anti-cheat safe.
- **Privacy:** never commit real SSIDs, BSSIDs, adapter serials, or local IP addresses in tests, logs, or screenshots.
- **Localization:** UI changes need English, Russian, and Simplified Chinese strings.
- **Scope:** keep pull requests focused and add unit tests for verdict, RF, or advisor logic when it changes.

## Code of Conduct

Please review and follow our [Code of Conduct](CODE_OF_CONDUCT.md).
