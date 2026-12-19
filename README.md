# AKG Studio (Windows)

> Unofficial open-source native Windows desktop console for **AKG N9 Hybrid** over its **2.4GHz USB-C Dongle** (`VID_0ECB`, `PID_20D9` / `PID_20D8`), built with **Tauri v2 (Rust + Win32 HID + React/TypeScript)**.
>
> **AKG N9 Hybrid** 第三方开源 Windows 原生控制台——通过 **2.4GHz USB-C 接收器**直接控制耳机全部官方功能，无需连接电脑蓝牙。

![AKG Studio Console (EN)](docs/screenshots/console-audio-en.png)

<details>
<summary>More Screenshots / 更多界面预览 (简体中文 · 通话与智能 · 设备与触控 · 托盘悬浮窗)</summary>

| 降噪与音效 (简体中文) | Call & Smart |
| :---: | :---: |
| ![Audio ZH](docs/screenshots/console-audio-zh.png) | ![Call EN](docs/screenshots/console-call-en.png) |

| Device & Controls | 托盘悬浮窗 (System Tray Flyout) |
| :---: | :---: |
| ![Device EN](docs/screenshots/console-device-en.png) | ![Flyout ZH](docs/screenshots/tray-flyout-zh.png) |

</details>

---

## Features / 核心功能

100% local feature parity with the official AKG Headphones mobile app (excluding cloud OTA downloads and initial mobile hearing-test calibration):

- **Direct 2.4GHz USB-C HID Tunnel (Zero Bluetooth Required)**
  - Native Win32 `HidP_GetCaps` dynamic endpoint discovery (`UsagePage 0xFF13`, `Output 0x06` / `Input 0x07` Airoha AB1585 RACE protocol).
  - Supports both Global/AU and CN AKG N9 Hybrid units (`PID_20D9` Dongle & `PID_20D8` USB).
- **Audio & ANC (`降噪与音效`)**
  - Noise Control: `ANC` / `Ambient Aware` / `TalkThru` / `Off` + 1–7 intensity slider
  - `Adaptive ANC` (Environment Detection) & `Auto Compensation` (Leakage Compensation)
  - `VoiceAware` (Sidetone: Off / Low / Med / High)
  - **10-Band Parametric Studio EQ**: All 6 official AKG N9 presets (`Studio`, `Jazz`, `Bass`, `Club`, `Vocal`, `Extreme Bass`, `Off`) + real-time draggable 10-band DSP EQ (`0x0E03` 4-sample-rate RBJ biquad synthesis)
  - `Hi-Res 96kHz Audio`, `Spatial 3D` (Movie / Music / Game), `Low-Volume EQ`, `Personi-Fi`, `Smart Talk` (5/15/20s), `L/R Balance` (with 1-click Center reset), `Auto Power Off` (15/30/60/120m)
- **Call & Smart (`通话与智能`)**
  - `Sound Level Optimizer`, `Listen Sound EQ`, `Speak Voice EQ`, `Microphone Gain` (0–10)
  - `Auto Play & Pause` (Wear Sensor), `Max Volume Limiter` (85dB), `Smart Audio & Video` (Normal / Audio / Video)
  - `SilentNow` isolation mode (start delay, duration, wake-up tone)
- **Device, Live Sources & Controls (`设备与触控`)**
  - Real-time Audio Sources (`2.4GHz PC`, `3.5mm AUX`, and live Paired & Connected Bluetooth device list with 1-click reconnect) + **2.4GHz Focus Lock** (prevents mobile Bluetooth from hijacking PC audio)
  - Customizable **Ear-Cup Gestures** (NVKey `0xF2D6` write + live RAM reload), **Voice Prompts**, **Bluetooth Pairing**, **Remote Power Off**, and **Factory Reset**
  - **Cross-Firmware Adaptation**: Dynamic Headset FW, Dongle FW, and per-feature capability probing so older/newer firmware versions degrade gracefully.
  - **Bilingual (`中文 / English`) UI**, System Tray Quick Flyout, Connection Toast, Single-Instance Guard, and persistent Obsidian Black / Mica White visual mode.

---

## Tested Hardware & Beta Notice / 实机验证与 Beta 说明

- **Verified on**: AKG N9 Hybrid (Global/AU unit) · Headset FW **`v3.9.0`** · 2.4GHz Dongle FW **`0.3.4`** · Windows 11 x64.
- Because hardware verification has currently been performed on one unit & firmware combination, **`v0.1.0-beta`** is published as a **Pre-release**. Issues and firmware compatibility reports from other AKG N9 Hybrid owners are very welcome!
- **Windows SmartScreen Note**: Release binaries are unsigned (standard for independent open-source projects), so Windows SmartScreen may show an "Unknown publisher" warning on first run. All official Release artifacts are built transparently from this repository's source code via **GitHub Actions** (with `SHA256SUMS.txt` included), or you can build locally from source below.

---

## Build from Source / 从源码编译

Prerequisites: [Node.js 20+](https://nodejs.org/), [Rust (MSVC toolchain)](https://rustup.rs/), and WebView2 (pre-installed on Windows 11).

```bash
npm install
npm run tauri dev      # Development mode
npm run tauri build    # Release executable + NSIS installer
```

---

## Credits & Authorship / 致谢与开发说明

- **Core Development & Engineering**: **Antigravity (Google DeepMind)** — independently performed protocol reverse-engineering, Rust Win32 HID & Airoha RACE transport implementation, Tauri v2 desktop architecture, bilingual UI/UX design, headless browser visual auditing, and automated hardware verification.
- **Prompting, Direction & Real-Hardware Testing**: **[@SanaMinaTZT](https://github.com/SanaMinaTZT)** — initiated the project, guided requirements via prompts, supplied real AKG N9 Hybrid hardware for live testing, and reported real-world QA bugs.

## Disclaimer & License

This is an independent, community open-source project and is **not affiliated with, endorsed by, or sponsored by AKG Acoustics or Harman International**. All trademarks belong to their respective owners.

Licensed under the [MIT License](LICENSE).
