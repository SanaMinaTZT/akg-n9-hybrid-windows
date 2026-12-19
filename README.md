# AKG N9 Hybrid for Windows

**English** | [简体中文](README.zh-CN.md)

> Unofficial open-source native Windows x64 desktop console for **AKG N9 Hybrid** — supporting **both 2.4GHz USB-C Dongle** (`VID_0ECB`, `PID_20D9` / `PID_20D8`) **and direct native Windows Bluetooth RFCOMM** (`Airoha_APP` SPP, no dongle required), built with **Tauri v2 (Rust + pure Win32 HID/Bluetooth + React/TypeScript)**.

![AKG N9 Hybrid for Windows Console](docs/screenshots/console-audio-en.png)

<details>
<summary>More Screenshots (Call &amp; Smart · Device &amp; Controls · Bluetooth Mode · System Tray Flyout)</summary>

| Call &amp; Smart | Device &amp; Controls |
| :---: | :---: |
| ![Call & Smart](docs/screenshots/console-call-en.png) | ![Device & Controls](docs/screenshots/console-device-en.png) |

| Bluetooth RFCOMM Mode (ZH UI) | System Tray Flyout (ZH UI) |
| :---: | :---: |
| ![Bluetooth Mode](docs/screenshots/console-bt-zh.png) | ![System Tray Flyout](docs/screenshots/tray-flyout-zh.png) |

</details>

---

## Features

Full local feature parity with the official AKG Headphones mobile app (excluding cloud OTA firmware downloads and the initial mobile hearing-test calibration):

- **Dual-Mode Seamless Transport (`2.4GHz USB-C Dongle` + `Native Windows Bluetooth RFCOMM`)**
  - **2.4GHz USB-C HID Tunnel**: Native Win32 `HidP_GetCaps` dynamic endpoint discovery (`UsagePage 0xFF13`, `Output 0x06` / `Input 0x07` Airoha AB1585 RACE protocol) — zero Zadig/WinUSB drivers required.
  - **Direct Windows Bluetooth RFCOMM (`Airoha_APP`)**: Pure Win32 `BluetoothFindFirstDevice` + Winsock2 `AF_BTH` / `BTHPROTO_RFCOMM` connection directly to the headset's Airoha RACE service UUID (`00000000-0000-0000-0099-AABBCCDDEEFF`) — works even without the USB dongle plugged in, and automatically reads the headset's **hardware colorway index (`0x000E`)**.
  - **Auto-Failover Priority**: Prefers the 2.4GHz Dongle when connected for ultra-low-latency desktop use, and seamlessly switches to Windows Bluetooth RFCOMM when the dongle is unplugged.
  - Supports both Global/AU and CN AKG N9 Hybrid units (`PID_20D9` Dongle, `PID_20D8` USB, and Bluetooth Classic).
- **Dynamic Live Battery % Windows System Tray Icon**
  - Renders live battery percentage directly in the Windows taskbar tray icon with a color-coded ring (**Amber** = 2.4GHz Dongle, **Cyan-Blue** = Bluetooth RFCOMM, **Red** = ≤20% low battery).
- **Audio &amp; ANC**
  - Noise Control: `ANC` / `Ambient Aware` / `TalkThru` / `Off` + 1–7 intensity slider (with clear off-head wear-sensor feedback when `0x0E06` returns `status=0x01`)
  - `Adaptive ANC` (Environment Detection) &amp; `Auto Compensation` (Leakage Compensation)
  - `VoiceAware` (Sidetone: Off / Low / Med / High)
  - **10-Band Parametric Studio EQ**: All 6 official AKG N9 presets (`Studio`, `Jazz`, `Bass`, `Club`, `Vocal`, `Extreme Bass`, `Off`) + real-time draggable 10-band DSP EQ (`0x0E03` 4-sample-rate RBJ biquad synthesis, verified over both 2.4GHz and Bluetooth)
  - `Hi-Res 96kHz Audio`, `Spatial 3D` (`Music` / `Movie` / `Game` — official enum `1 / 2 / 3`), `Low-Volume EQ`, `Personi-Fi`, `Smart Talk` (5/15/20s), `L/R Balance` (`-16..+16` / `84..116` with 1-click Center reset), `Auto Power Off` (15/30/60/120m)
- **Call &amp; Smart**
  - `Sound Level Optimizer` (`0x0050/0x0051` AudioLimiter), `Listen Sound Setting` (`Off` / `Natural` / `Treble+` / `Bass+`), `Speak Voice Setting` (`Off` / `Natural` / `Powerful` / `Bright`), and `Audio Mode Profile` (`Entertainment / Music` vs `Call Mode`)
  - `Auto Play & Pause` (Wear Sensor), `Max Volume Limiter` (85dB), `Smart Audio & Video` (`Normal` / `Audio` / `Video`)
  - `SilentNow` isolation mode (start delay, duration, wake-up tone)
- **Device, Live Sources &amp; Controls**
  - Real-time Audio Sources (`2.4GHz PC`, `3.5mm AUX`, and live Paired &amp; Connected Bluetooth device list with 1-click reconnect) + **2.4GHz Focus Lock** (prevents mobile Bluetooth from hijacking PC audio)
  - Customizable **Ear-Cup Gestures** (NVKey `0xF2D6` write + live RAM reload), **Voice Prompts**, **Bluetooth Pairing**, **Remote Power Off**, and **Factory Reset**
  - **Cross-Firmware Adaptation**: Dynamic Headset FW, Dongle FW, and per-feature capability probing so older/newer firmware versions degrade gracefully.
  - **Bilingual UI (English / Simplified Chinese)**, System Tray Quick Flyout, Connection Toast, Single-Instance Guard, and automatic/manual Obsidian Black / Mica White visual theme.

---

## Tested Hardware, Beta Notice &amp; Feedback

- **Verified on**: AKG N9 Hybrid (Global/AU unit) · Headset FW **`v3.9.0`** · 2.4GHz Dongle FW **`0.3.4`** · Windows 11 x64 — **both 2.4GHz USB-C HID and native Windows Bluetooth RFCOMM** tested live end-to-end (read + write + readback). See full per-module verification records in [docs/TEST_MATRIX.md](docs/TEST_MATRIX.md).
- Because hardware verification has currently been performed on one unit &amp; firmware combination, **`v0.3.0-beta`** is published as a **Pre-release**.
- **Feedback Channels**:
  - **Report a Bug**: [Open a Bug Report](https://github.com/SanaMinaTZT/akg-n9-hybrid-windows/issues/new?template=bug_report.yml)
  - **Firmware Compatibility &amp; Feature Requests**: [Submit Compatibility / Feature Report](https://github.com/SanaMinaTZT/akg-n9-hybrid-windows/issues/new?template=firmware_compat.yml)
  - **General Q&amp;A &amp; Discussion**: [GitHub Discussions](https://github.com/SanaMinaTZT/akg-n9-hybrid-windows/discussions)
- **Windows SmartScreen Note**: Release binaries are unsigned (standard for independent open-source projects), so Windows SmartScreen may show an "Unknown publisher" warning on first run. All official Release artifacts are built transparently from this repository's source code via **GitHub Actions** (with `SHA256SUMS.txt` included), or you can build locally from source below.

---

## Build from Source

Prerequisites: [Node.js 20+](https://nodejs.org/), [Rust (MSVC toolchain)](https://rustup.rs/), and WebView2 (pre-installed on Windows 11).

```bash
npm install
npm run tauri dev      # Development mode
npm run tauri build    # Release executable + NSIS installer
```

---

## Credits &amp; Acknowledgements

- **Core Development &amp; Engineering**: **Antigravity (Google DeepMind)** — independently performed protocol reverse-engineering, Rust Win32 HID &amp; Bluetooth RFCOMM (`Airoha_APP`) transport implementation, Tauri v2 desktop architecture, dynamic tray battery renderer, bilingual UI/UX design, headless browser visual auditing, and automated hardware verification.
- **Prompting, Direction &amp; Real-Hardware Testing**: **[@SanaMinaTZT](https://github.com/SanaMinaTZT)** — initiated the project, guided requirements via prompts, supplied real AKG N9 Hybrid hardware for live testing over both 2.4GHz and Bluetooth, and reported real-world QA bugs.
- **Community Reference**: Special thanks to [`johnsigma/n9ctrl`](https://github.com/johnsigma/n9ctrl) for inspiring the live battery % tray icon and helping cross-verify AKG N9 RACE protocol details (`Spatial 3D 1/2/3`, `L/R Balance 84..116`, `AudioLimiter 0x0050/0x0051`, and `Call Audio Profile 8/9`) against the official AKG firmware.

## Disclaimer &amp; License

This is an independent, community open-source project and is **not affiliated with, endorsed by, or sponsored by AKG Acoustics or Harman International**. All trademarks belong to their respective owners.

Licensed under the [MIT License](LICENSE).
