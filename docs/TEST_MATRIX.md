# Test & Verification Matrix / 测试与验证存档

> Persistent per-module verification log for **AKG N9 Hybrid for Windows** so unchanged components do not need redundant re-testing on every release.
>
> **Reference Hardware**: AKG N9 Hybrid (Global/AU unit) · Headset FW `v3.9.0` · 2.4GHz Dongle FW `0.3.4` · Windows 11 x64.

---

## 1. Automated Unit Tests (CI & Local)

Command: `cd src-tauri && cargo test`

| Module / Test | Scope | Status | Last Verified | Notes |
| :--- | :--- | :--- | :--- | :--- |
| `protocol::tests::test_live_captured_frames` | Battery, FW string, Call EQ (`mod=19`), inverted AutoComp polarity, PEQ packet length | **PASS** | `v0.2.1-beta` | Deterministic captured byte vectors |
| `protocol::tests::test_collect_race_response_waits_for_indication` | Shared `collect_race_response` waits across `Idle` chunks between `0x5B` ACK and `0x5D` indication | **PASS** | `v0.2.1-beta` | Caught & fixed premature `Idle` break bug |
| `protocol::tests::test_collect_race_response_propagates_read_err` | Shared `collect_race_response` returns transport error codes immediately | **PASS** | `v0.2.1-beta` | Triggers handle/socket cleanup + failover |
| `tests::test_ping_link_retries_once_and_updates_battery` | Generic `ping_link<T>` retry & latency/battery state update | **PASS** | `v0.2.1-beta` | Covers both Dongle & BT via trait |
| `tests::test_ping_link_returns_false_after_two_failures` | Generic `ping_link<T>` offline return after 2 failed attempts | **PASS** | `v0.2.1-beta` | Zero false online state |

---

## 2. Live 2.4GHz USB-C HID Hardware Verification (`PID_20D9`)

Command: `cd src-tauri && cargo test live_rust_hid_diag -- --ignored --nocapture`

| Feature / RACE ID | Verification Type | Status | Last Verified | Result / Notes |
| :--- | :--- | :--- | :--- | :--- |
| Dongle connect + FW (`HidP_GetCaps`) | Live read | **PASS** | `v0.2.1-beta` | `USB 0x20D9 (Dongle)`, FW `0.3.4` |
| Headset FW (`0x1C07` `0x5D`) | Live read | **PASS** | `v0.2.1-beta` | `v3.9.0` |
| ANC Modes (`0x0E06`: `anc`/`talkthru`/`ambient`/`off`) | Write + readback | **PASS** | `v0.2.1-beta` | All 4 modes stick (34–51ms); off-head returns `0x01` wear-sensor lock |
| Adaptive ANC (`0x0E17`) | Write ON/OFF + restore | **PASS** | `v0.2.1-beta` | `status=0x00` (78–81ms) |
| Auto Compensation (`0x0E13`/`0x0E26`, inverted) | Write ON/OFF + restore | **PASS** | `v0.2.1-beta` | `status=0x00` (74–76ms) |
| Auto Play & Pause (`0x2C82`/`0x2C83` `mod=2`) | Toggle + readback + restore | **PASS** | `v0.2.1-beta` | Verified round-trip (37–47ms) |
| Max Volume Limiter (`0x0014`/`0x0015`) | Write + readback + restore | **PASS** | `v0.2.1-beta` | `status=0x00` (64–75ms) |
| Call Listen/Voice EQ (`0x2C82`/`0x2C83` `mod=19`) | Write + readback + restore | **PASS** | `v0.2.1-beta` | Listen=6, Voice=2 verified |
| Legacy Chat Optimizer (`0x0052`/`0x0053`) | Write + readback (test-only) | **PASS** | `v0.2.1-beta` | Superseded in UI by `AudioLimiter 0x0050/0x0051` |
| Mic Gain (`0x0064`/`0x0065`) | Write + readback | **FW NO-OP** | `v0.2.1-beta` | ACK `0x00` but readback stays `0` (non-functional on N9; removed from UI) |
| SilentNow (`0x0068`/`0x0069`) | Read + write OFF | **PASS** | `v0.2.1-beta` | `status=0x00` (47ms) |
| Voice Prompt On/Off & Lang (`0x0900`/`0x2C83`) | Write + readback + restore | **PASS** | `v0.2.1-beta` | `status=0x00` (47–52ms) |
| Ear-Cup Gestures (`NVKey 0xF2D6` + `0x0A09` reload) | Parse + write + reload | **PASS** | `v0.2.1-beta` | `status=0x00` (49–89ms) |
| Personi-Fi (`0x0062`) | Live read | **PASS** | `v0.2.1-beta` | Parses cleanly |
| 10-Band Real-Time PEQ (`0x0E03`) | Write 2 presets (`Extreme Bass` / `Studio`) | **PASS** | `v0.2.1-beta` | `status=0x00` (228–407ms) |
| Smart Audio & Video (`0x1101` `0xA9`/`0xA8`) | Switch `0→2→0` + readback | **PASS** | `v0.2.1-beta` | Verified after link restart |
| AudioSource (`0x0055`) + Paired BT List (`0x0066`) | Live read | **PASS** | `v0.2.1-beta` | Returns real-time source & paired peers |
| Heartbeat Stress Test (15 consecutive retries) | Live stress | **PASS** | `v0.2.1-beta` | `15/15` hits |

---

## 3. Live Windows Bluetooth RFCOMM Verification (`Airoha_APP`)

Command: `cd src-tauri && cargo test live_bt_rfcomm_probe -- --ignored --nocapture`

| Feature / RACE ID | Verification Type | Status | Last Verified | Notes |
| :--- | :--- | :--- | :--- | :--- |
| RFCOMM SPP connect (`Airoha_APP` UUID) | Live connect | **PASS** | `v0.2.0-beta` | Connected <0.5s, zero extra drivers |
| Battery (`0x0CD6` `0x5D`) & Headset FW (`0x1C07` `0x5D`) | Live read | **PASS** | `v0.2.0-beta` | 33–72ms |
| Auto Color Index (`0x000E` `0x5D`) | Live read | **PASS** | `v0.2.0-beta` | `color_auto = true` (19ms, BT only) |
| ANC status (`0x0901`) & mode cmd (`0x0E06`) | Live read / ACK | **PASS (ACK)** | `v0.2.0-beta` | Off-head returned `0x01` wear-sensor lock; on-head write check pending |
| Sound Level Optimizer (`0x0050`/`0x0051` AudioLimiter) | Write + readback + restore | **PASS** | `v0.2.0-beta` | Official ID verified |
| Call Audio Profile (`0x2C82`/`0x2C83` `mod=19`, `8/9`) | Write + readback + restore | **PASS** | `v0.2.0-beta` | Verified |
| Spatial 3D (`0x0012`/`0x0013`, `1/2/3`) | Write + readback + restore | **PASS** | `v0.2.0-beta` | Official enum `1=Music, 2=Movie, 3=Game` |
| L/R Balance (`0x0036`/`0x0037`, `84..116`) | Write + readback + restore | **PASS** | `v0.2.0-beta` | Official range `-16..+16` |
| AudioSource (`0x0055`) + Paired BT List (`0x0066`) | Live read | **PASS** | `v0.2.0-beta` | Returned 3 paired peers |
| 10-Band Real-Time PEQ (`0x0E03`, single write) | Write | **PASS** | `v0.2.0-beta` | `status=0x00` (36ms) |
| **NEW: Blocking Socket + `SO_ERROR` + 5× PEQ Burst Stress** | Live burst stress | **PENDING** | `v0.2.1-beta` | Code updated & compiled; Windows BT radio was off during `v0.2.1-beta` build — re-run when BT is enabled |
| **NEW: Command-path Dongle→BT Unplug Failover** | Manual live | **PENDING** | `v0.2.1-beta` | Unplug 2.4GHz dongle and click any toggle to verify instant BT switch |

---

## 4. UI Visual & DOM Audit (Headless Edge CDP)

- **Last Full Audit**: `v0.2.0-beta` (12 views: `tab1/2/3` × `zh/en`, `tab1_bt` × `zh/en`, `flyout` × `zh/en`, `toast` × `zh/en`) — **0** DOM/overflow/switch-collapse issues, **0** console/runtime errors.
- **Unchanged in `v0.2.1-beta`**: No CSS or React component layout changes; only `src-tauri/` Rust code, icons, and docs changed.

---

## 5. CI / Packaging & Icons

| Check | Status | Last Verified | Notes |
| :--- | :--- | :--- | :--- |
| `npm run build` (`tsc && vite build`) | **PASS** | `v0.2.1-beta` | Checked after rename & version bump |
| `cargo test` (0 compiler warnings) | **PASS** | `v0.2.1-beta` | All 5 warnings eliminated |
| Windows 11 App Icon (`16..256` ICO + PNGs) | **PASS** | `v0.2.1-beta` | Multi-size PNG-in-ICO visually inspected |
| GitHub Actions `CI & Windows Release` | **PASS** | `main` (`17e7bf0`) | `v0.2.1-beta` triggers new `AKG-N9-Hybrid-for-Windows-*` asset names |
| Dynamic Battery % Tray Icon (`tray_icon.rs`) | **PASS** | `v0.2.0-beta` | Cache updated only after `set_icon` succeeds (`v0.2.1-beta`) |
