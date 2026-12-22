# <img src="docs/logo.svg" width="32" height="32" align="absmiddle" alt="AirPulse" /> AirPulse

[English](README.md) | **Русский** | [简体中文](README.zh-CN.md)

[![Release](https://img.shields.io/github/v/release/Gumko/airpulse?style=flat-square&color=38bdf8)](https://github.com/Gumko/airpulse/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Gumko/airpulse/total?style=flat-square&color=0ea5e9)](https://github.com/Gumko/airpulse/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/Gumko/airpulse/ci.yml?style=flat-square&label=CI)](https://github.com/Gumko/airpulse/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-34d399?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=flat-square)](README.ru.md)
[![Pure Rust](https://img.shields.io/badge/Rust-Win32%20%2B%20Direct2D-f97316?style=flat-square&logo=rust)](Cargo.toml)

<p>
  <a href="#quick-start">Быстрый старт</a> •
  <a href="#features">Возможности</a> •
  <a href="#comparison">Почему AirPulse</a> •
  <a href="#how-it-works">Как это работает</a> •
  <a href="#security">Безопасность</a> •
  <a href="#roadmap">Планы</a> •
  <a href="llms.txt">llms.txt</a>
</p>

**Сверхлёгкий нативный монитор Wi-Fi 7, RSSI, джиттера и причин лагов для Windows 11** — на чистом **Rust + Win32 + Direct2D** (без Electron, без WebView2, без инъекций в `explorer.exe`).

AirPulse ставит компактный **виджет на панель задач слева от стрелки трея (`^`)** и по клику открывает нативное **Acrylic-меню Windows 11**. Он показывает точный RSSI, MLO Wi-Fi 7, TX Retry, пинг по 3 хопам, джиттер, bufferbloat и события Windows, из-за которых внезапно растёт задержка.

![AirPulse — обзор, английский интерфейс](docs/screenshot-overview.png)

<p align="center">
  <img src="docs/screenshot-widget.png" alt="Виджет AirPulse на панели задач" /><br/>
  <sub><i>Виджет слева от стрелки трея Windows 11: живой пинг до роутера и RSSI</i></sub>
</p>

---

<a id="quick-start"></a>
## 🚀 Быстрый старт (меньше 30 секунд)

### Вариант 1: одна строка PowerShell (портативный `.exe`)
Скачайте последний релиз с GitHub и запустите его (Rust не нужен):
```powershell
irm https://github.com/Gumko/airpulse/releases/latest/download/airpulse-windows-x86_64.exe -OutFile airpulse.exe; .\airpulse.exe
```
Или скачайте файл вручную со страницы [**Releases**](https://github.com/Gumko/airpulse/releases/latest) и сверьте `SHA256SUMS.txt` (`Get-FileHash .\airpulse-windows-x86_64.exe -Algorithm SHA256`).

> **Windows 11 24H2+:** для SSID / BSSID и пассивного списка соседних сетей нужна **геолокация** для классических приложений. RSSI, диапазон, канал, PHY, пинг и джиттер работают и при выключенной геолокации.

<details>
<summary><b>Вариант 2: сборка из исходников (Rust Edition 2024)</b></summary>

```powershell
git clone https://github.com/Gumko/airpulse.git
cd airpulse
cargo test --locked
cargo build --release --locked
```

Готовый файл: `target\release\airpulse.exe`.

</details>

---

<a id="features"></a>
## ✨ Возможности

- **Нативный виджет слева от `^`** и опциональная иконка в трее. Три стиля: Sparkline, Compact и Minimal. Скрывается в полноэкранных играх. Без инъекций в `explorer.exe`.
- **Acrylic-флайаут Windows 11** с вкладками Обзор, Эфир и сигнал, Диагностика и Настройки. Тёмная/светлая тема, акцентный цвет и Per-Monitor V2 DPI.
- **Телеметрия Wi-Fi 7 / 6E:** RSSI, линки MLO, диапазон, канал, ширина, PHY, TX Retry %, ошибки FCS и ретрансмиты TCP. На 24H2+ используется `WLAN_REALTIME_CONNECTION_QUALITY`, для старых сборок есть запасной путь.
- **Пассивное RF-ядро:** `WlanGetNetworkBssList` без активного `WlanScan`. Эфир QBSS, 802.11r/k/v, CCI/ACI, DFS и советник диапазона / MLO. Если геолокация закрывает список соседей, AirPulse пишет, что скан недоступен, и не называет канал чистым.
- **Mini-MTR на 3 хопа:** шлюз, 2-й хоп провайдера и WAN через нативный `IcmpSendEcho`. Джиттер RFC 3550, P95, потери, спайки и пассивная оценка bufferbloat.
- **Детектор причин лагов:** события `WLAN-AutoConfig` и периодичность спайков для циклов DualWifi / Secondary STA, роуминга, отката PHY и сужения канала.
- **Игровой режим:** ставит фоновое сканирование Windows на паузу и может включаться сам в полноэкранном режиме. После выхода настройки возвращаются.
- **Аудит адаптера + инспектор `Ndi\params`:** 11 проверок низкой задержки, свойства «Дополнительно», тест DNS / Path MTU по кнопке и CSV «чёрного ящика» за ~30 минут в RAM.
- **Три языка интерфейса:** English, Русский и 简体中文, с определением языка Windows при первом запуске.

<p align="center">
  <img src="docs/screenshot-rf.png" width="280" alt="Вкладка эфира AirPulse" />
  <img src="docs/screenshot-diagnostics.png" width="280" alt="Вкладка диагностики AirPulse" />
  <img src="docs/screenshot-settings.png" width="280" alt="Вкладка настроек AirPulse" />
</p>

---

<a id="comparison"></a>
## ⚖️ Почему AirPulse?

| Возможность | AirPulse | Значок Wi-Fi Windows | Типичные оверлеи |
| :--- | :---: | :---: | :---: |
| **Точный RSSI, MLO, TX Retry, джиттер** | ✅ | ❌ только 3 полоски | ⚠️ по-разному |
| **Нативный виджет, без инъекции в explorer** | ✅ | ❌ | ❌ часто оверлей / инъекция |
| **Один `.exe` на чистом Rust (~710 КБ)** | ✅ | — | ❌ Electron / лишние рантаймы |
| **События причин лагов + ритм DualWifi** | ✅ | ❌ | ⚠️ только график пинга |
| **Пассивный BSS-скан без рывка `WlanScan`** | ✅ | ❌ | ⚠️ часто активный скан |
| **Интерфейс `EN` / `RU` / `ZH`** | ✅ | только язык ОС | ⚠️ редко |

---

<a id="roadmap"></a>
## 🗺️ Планы

- [x] Виджет на панели задач, Acrylic-флайаут, MLO Wi-Fi 7, пинг на 3 хопа, джиттер и детектор причин лагов
- [x] Пассивный RF-советник, игровой режим, аудит адаптера, DNS/MTU и CSV «чёрный ящик»
- [x] Интерфейс на английском, русском и упрощённом китайском
- [x] Честный статус эфира, когда геолокация Windows закрывает список соседних BSS
- [ ] Опциональный оверлей для приложений без риска для античита
- [ ] Сравнение сессий после экспорта CSV

---

## 💡 Частые сценарии

<details>
<summary><b>Открыть частые сценарии и решение проблем</b></summary>

- **Персонажа отбрасывает примерно раз в 60 секунд:** откройте **Диагностику** и найдите события Secondary STA / DualWifi. В играх Valve радио может подвисать с таким ритмом; детектор показывает совпавшие события WLAN.
- **Сильный сигнал 6 ГГц, но высокий TX Retry:** откройте **Эфир и сигнал**. Советник может предложить проверить антенну, занятость аплинка или сузить канал 320→160 МГц.
- **SSID скрыт / геолокация выключена:** включите **Параметры → Конфиденциальность и защита → Местоположение** и разрешите классические приложения. RSSI, пинг и джиттер работают и без этого.
- **Нужен отчёт для issue на GitHub:** О программе → **Копировать безопасный отчёт**. Он убирает SSID, BSSID и локальные IP.
- **Для ИИ-агентов и краулеров:** см. [llms.txt](llms.txt).

</details>

---

<a id="how-it-works"></a>
## ⚙️ Как это работает

AirPulse работает только на этом компьютере. Данные берутся из WLAN, ICMP, IP Helper и событий WLAN-AutoConfig. Ничего не отправляется наружу.

```mermaid
flowchart LR
  WLAN["wlanapi / ICMP / IP Helper"] --> Core["Телеметрия AirPulse"]
  EVT["События WLAN-AutoConfig"] --> Core
  Core --> Widget["Виджет на панели задач"]
  Core --> Flyout["Acrylic-флайаут"]
  Core --> CSV["Чёрный ящик в RAM / CSV"]
```

1. **Сэмпл Wi-Fi:** RSSI, PHY, MLO и счётчики MAC из `wlanapi`. Фоновое `WlanScan` не вызывается.
2. **Сэмпл пути:** параллельный ICMP до шлюза, 2-го хопа провайдера и WAN-цели, с джиттером и потерями в скользящем окне.
3. **Сэмпл причины:** события WLAN и ритм спайков сопоставляются с живым графиком пинга.

---

<a id="security"></a>
## 🛡️ Безопасность и конфиденциальность

> Подробности: **[SECURITY.md](SECURITY.md)**. В релизах публикуются `airpulse-windows-x86_64.exe` и `SHA256SUMS.txt`.

| Критерий | Статус | Детали |
| :--- | :--- | :--- |
| **SHA-256** | ✅ **Публикуется** | `SHA256SUMS.txt` в каждом [**релизе**](https://github.com/Gumko/airpulse/releases/latest) |
| **Сеть** | ✅ **Локальная телеметрия** | Сессии никуда не загружаются |
| **Конфиденциальность** | ✅ **Безопасный отчёт** | Убирает SSID, BSSID и локальные IP |
| **Инъекции** | ✅ **Без хука explorer** | Отдельное layered-окно, безопасно для античита |
| **Исходники** | ✅ **Открытый Rust** | Win32 + Direct2D, без встроенного рантайма |

*Примечание:* портативный `.exe` без подписи, поэтому SmartScreen может показать предупреждение неизвестного издателя. Сверьте `SHA256SUMS.txt` или соберите программу из исходников.

---

## ⭐ История звёзд

[![Star History Chart](https://api.star-history.com/svg?repos=Gumko/airpulse&type=Date)](https://www.star-history.com/#Gumko/airpulse&Date)

---

## 🤝 Участие

Правки, отчёты по адаптерам и баг-репорты приветствуются.
- Прочитайте [CONTRIBUTING.md](CONTRIBUTING.md) и [Кодекс поведения](CODE_OF_CONDUCT.md)
- Откройте [баг-репорт](https://github.com/Gumko/airpulse/issues/new?template=bug_report.yml) или [запрос функции](https://github.com/Gumko/airpulse/issues/new?template=feature_request.yml)

> Если **AirPulse** помог найти причину лага по Wi-Fi, поставьте репозиторию ⭐ — так проект проще найти другим.

---

## ☕ Поддержать проект

AirPulse бесплатный и с открытым исходным кодом. Если он помог увидеть то, что скрывает значок Wi-Fi Windows, добровольная поддержка будет очень кстати:

| Монета / сеть | Адрес |
| :--- | :--- |
| **USDT (TRC-20)** | `TATdZicvZd18KQ3L8MqtNuw2t9cLL4WmKu` |
| **TON / GRAM** | `UQApB3sRWs_IygkQLdPznIDHQcECTC6AC2oW_wUp1YZPibsx` |
| **Bitcoin (BTC)** | `bc1qa9p2t2fckj7u2ld22yk6xye5du0pg9r80c6n43` |
| **Ethereum (ETH)** | `0xCF6d5504aBb02763bc150011015baDCcfd70FBbd` |

---

## 📄 Лицензия

MIT — см. [LICENSE](LICENSE).
