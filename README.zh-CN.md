# AKG N9 Hybrid for Windows

[English](README.md) | **简体中文**

> 专为 **AKG N9 Hybrid** 打造的第三方开源 Windows x64 原生桌面控制台——同时支持 **2.4GHz USB-C 接收器直连**（`VID_0ECB`、`PID_20D9` / `PID_20D8`）与 **Windows 原生蓝牙 RFCOMM 直连**（`Airoha_APP` SPP，无需插接收器），基于 **Tauri v2（Rust + 纯 Win32 HID/Bluetooth + React/TypeScript）** 构建。

![AKG N9 Hybrid for Windows 控制台（简体中文）](docs/screenshots/console-audio-zh.png)

<details>
<summary>更多界面预览（蓝牙直连 · 托盘悬浮窗 · 通话与智能 · 设备与触控）</summary>

| 蓝牙直连模式 | 托盘悬浮窗 |
| :---: | :---: |
| ![蓝牙直连模式](docs/screenshots/console-bt-zh.png) | ![托盘悬浮窗](docs/screenshots/tray-flyout-zh.png) |

| 通话与智能（英文界面示例） | 设备与触控（英文界面示例） |
| :---: | :---: |
| ![通话与智能](docs/screenshots/console-call-en.png) | ![设备与触控](docs/screenshots/console-device-en.png) |

</details>

---

## 核心功能

完整覆盖官方 AKG Headphones 手机 App 的全部本地控制功能（不含云端 OTA 固件下载与首次手机听力校准测试）：

- **双模无缝传输（2.4GHz USB-C 接收器 + Windows 原生蓝牙 RFCOMM）**
  - **2.4GHz USB-C HID 通道**：基于纯 Win32 `HidP_GetCaps` 动态发现通信端点（`UsagePage 0xFF13`，`Output 0x06` / `Input 0x07` Airoha AB1585 RACE 协议），无需安装 Zadig / WinUSB 等第三方驱动。
  - **Windows 原生蓝牙 RFCOMM 直连（`Airoha_APP`）**：基于纯 Win32 `BluetoothFindFirstDevice` + Winsock2 `AF_BTH` / `BTHPROTO_RFCOMM` 直接连接耳机 RACE 服务 UUID（`00000000-0000-0000-0099-AABBCCDDEEFF`），不插接收器也可完整调节，并支持自动读取耳机**硬件配色索引（`0x000E`）**。
  - **自动优先级切换**：插入接收器时优先使用低延迟 2.4GHz 通道；拔出接收器或仅连蓝牙时自动无缝切换至蓝牙直连。
  - 同时兼容国行与国际/澳行 AKG N9 Hybrid（`PID_20D9` 接收器、`PID_20D8` USB 及经典蓝牙）。
- **Windows 任务栏动态电量数字托盘图标**
  - 直接在系统托盘图标中实时渲染当前电量百分比与彩色状态环（**琥珀金** = 2.4GHz 接收器、**青蓝色** = 蓝牙直连、**红色** = ≤20% 低电量）。
- **降噪与音效**
  - 环境声音控制：`主动降噪` / `环境感知` / `自由通话` / `关闭` + 1–7 档强度调节（未佩戴导致耳机返回 `status=0x01` 时提供明确中文提示）
  - `自适应降噪`（环境检测）与 `耳道漏音补偿`（Auto Compensation）
  - `VoiceAware` 通话侧音（关闭 / 低 / 中 / 高）
  - **10 段参量均衡器（DSP EQ）**：内置全部 6 款官方预设（录音室、爵士、重低音、俱乐部、人声、极致低音、关闭）及可实时拖拽的 10 段自定义曲线（`0x0E03` 四采样率 RBJ 双二阶滤波合成，2.4GHz 与蓝牙均已实机验证）
  - `Hi-Res 96kHz 高解析`、`3D 空间音频`（音乐 / 电影 / 游戏 — 官方枚举 `1 / 2 / 3`）、`低音量动态均衡`、`Personi-Fi 听力定制`、`Smart Talk 智能免摘`（5/15/20 秒）、`左右声道平衡`（`-16..+16` / `84..116`，支持一键居中）、`自动定时关机`（15/30/60/120 分钟）
- **通话与智能**
  - `通话音量自动均衡`（`0x0050/0x0051` AudioLimiter）、`对方人声增强`（关闭 / 自然 / 高音增强 / 低音增强）、`自身麦克风音色`（关闭 / 自然 / 浑厚 / 明亮）以及 `耳机音频场景`（娱乐/音乐模式 vs 通话增强模式）
  - `佩戴自动播放/暂停`、`最大音量保护`（85dB 限制）、`智能音视频模式`（标准 / 音频优先 / 低延迟视频）
  - `SilentNow` 纯静音隔绝模式（延迟开启、持续时长、结束唤醒提示音）
- **设备、实时音源与触控**
  - 实时读取音频来源（`2.4GHz 接收器`、`3.5mm AUX` 以及已配对/已连接蓝牙设备列表，支持一键重连）+ **2.4G 音源锁定**（防止手机蓝牙抢占电脑音频）
  - 自定义**耳罩触控手势**（NVKey `0xF2D6` 写入并热重载生效）、**语音提示开关与语言**、**进入蓝牙配对**、**远程关机**及**恢复出厂设置**
  - **跨固件兼容探测**：动态读取耳机与接收器固件版本，并按硬件能力自动降级显示。
  - **中英双语界面**、系统托盘快捷悬浮窗、连接通知弹窗、单实例防多开保护，以及自动/手动曜石黑 / 云母白主题切换。

---

## 实机验证、Beta 说明与反馈渠道

- **已验证环境**：AKG N9 Hybrid（澳行/国际版）· 耳机固件 **`v3.9.0`** · 2.4GHz 接收器固件 **`0.3.4`** · Windows 11 x64 —— **2.4GHz USB-C HID 与 Windows 原生蓝牙 RFCOMM 双模均已完成端到端实机读写与回读验证**。各模块历史测试存档见 [docs/TEST_MATRIX.md](docs/TEST_MATRIX.md)。
- 由于目前仅在单台硬件与固件组合上完成实测，**`v0.2.1-beta`** 以**公开测试版（Pre-release）**形式发布。
- **试用反馈渠道**：
  - **提交 Bug 反馈**：[填写 Bug 反馈表](https://github.com/SanaMinaTZT/akg-n9-hybrid-windows/issues/new?template=bug_report.yml)
  - **固件兼容打卡 / 功能建议**：[提交兼容性报告或功能建议](https://github.com/SanaMinaTZT/akg-n9-hybrid-windows/issues/new?template=firmware_compat.yml)
  - **自由交流与答疑**：[GitHub Discussions 讨论区](https://github.com/SanaMinaTZT/akg-n9-hybrid-windows/discussions)
- **Windows SmartScreen 提示说明**：独立开源项目的 Release 二进制文件未购买商业代码签名证书，首次运行可能弹出“未知发布者”提示。所有官方安装包均由 **GitHub Actions** 基于本仓库源码公开透明构建（随附 `SHA256SUMS.txt` 校验文件），也可按下方步骤自行从源码编译。

---

## 从源码编译

环境要求：[Node.js 20+](https://nodejs.org/)、[Rust（MSVC 工具链）](https://rustup.rs/) 及 WebView2（Windows 11 默认自带）。

```bash
npm install
npm run tauri dev      # 开发模式
npm run tauri build    # 编译 Release 可执行文件与 NSIS 安装包
```

---

## 致谢与开发说明

- **核心开发与工程实现**：**Antigravity (Google DeepMind)** —— 独立完成协议逆向分析、Rust Win32 HID 与蓝牙 RFCOMM（`Airoha_APP`）通信层实现、Tauri v2 桌面端架构、动态电量托盘图标绘制、双语 UI/UX 设计、无头浏览器视觉审计及自动化实机验证。
- **需求提示与实机测试**：**[@SanaMinaTZT](https://github.com/SanaMinaTZT)** —— 发起项目、通过提示词指导方向、提供 AKG N9 Hybrid 真机进行 2.4G 与蓝牙双模实测并反馈体验问题。
- **社区参考**：特别感谢 [`johnsigma/n9ctrl`](https://github.com/johnsigma/n9ctrl) 提供任务栏动态电量图标灵感，并协助与官方固件交叉核验了部分 RACE 协议细节（`Spatial 3D 1/2/3`、`L/R Balance 84..116`、`AudioLimiter 0x0050/0x0051` 以及 `Call Audio Profile 8/9`）。

## 免责声明与开源协议

本项目为社区独立开源项目，**与 AKG Acoustics 或 Harman International（哈曼国际）无任何隶属、背书或赞助关系**。文中提及的所有商标归各自所有者所有。

本项目基于 [MIT License](LICENSE) 开源。
