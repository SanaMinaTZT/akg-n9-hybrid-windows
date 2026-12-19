# Test & Verification Matrix / 测试与验证存档

> Persistent per-module verification log for **AKG N9 Hybrid for Windows** so unchanged components do not need redundant re-testing on every release.
>
> **Reference Hardware**: AKG N9 Hybrid (Global/AU unit) · Headset FW `v3.9.0` · 2.4GHz Dongle FW `0.3.4` · Windows 11 x64.

---

## 1. Automated Unit Tests (CI & Local)

Command: `cd src-tauri && cargo test` (`20/20` PASS, `0` warnings)

| Module / Test | Scope | Status | Last Verified | Notes |
| :--- | :--- | :--- | :--- | :--- |
| `protocol::tests::test_live_captured_frames` | Battery, FW string, Call EQ (`mod=19`), inverted AutoComp polarity, PEQ packet length | **PASS** | `v0.2.2-beta` | Deterministic captured byte vectors |
| `protocol::tests::test_collect_race_response_waits_for_indication` | Shared `collect_race_response` waits across `Idle` chunks between `0x5B` ACK and `0x5D` indication | **PASS** | `v0.2.2-beta` | Verifies incremental offset parser |
| `protocol::tests::test_collect_race_response_propagates_read_err` | Shared `collect_race_response` returns transport error codes immediately | **PASS** | `v0.2.2-beta` | Triggers cleanup + failover |
| `protocol::tests::test_parse_race_frames_partial_and_sticky_no_false_sync` | Stops cleanly before trailing incomplete frames containing fake `05 5B` sync bytes | **PASS** | `v0.2.2-beta` | Red-team audit fix |
| `protocol::tests::test_frame_matches_cmd_filters_multiplexed_mod_id` | Filters `0x2C83` / `0x0901` / `0x1101` replies by outgoing `mod_id` / sub-command | **PASS** | `v0.2.2-beta` | Prevents cross-talk |
| `protocol::tests::test_gesture_nv_len_and_rmw_preserves_custom_right_and_states` | Honors `nv_len`, ignores trailing padding, preserves Right Ear gestures & `state0..3` | **PASS** | `v0.2.2-beta` | NVKey `0xF2D6` RMW verified |
| `protocol::tests::test_connect_bt_device_strict_mac_validation` | Rejects malformed octets (`ZZ:11:...`, short octets, non-hex) | **PASS** | `v0.2.2-beta` | Strict 6×2-hex check |
| `protocol::tests::test_realtime_peq_handles_non_finite_and_max_boost` | Drops `NaN`/`±Inf` cleanly and safely handles all `+6dB` boost (`-12dB` master headroom) | **PASS** | `v0.2.2-beta` | Caught `filter` ordering bug |
| `tests::test_ping_link_retries_once_and_updates_battery` | Generic `ping_link<T>` retry & latency/battery state update | **PASS** | `v0.2.2-beta` | Covers Dongle & BT via trait |
| `tests::test_ping_link_returns_false_after_two_failures` | Generic `ping_link<T>` offline return after 2 failed attempts | **PASS** | `v0.2.2-beta` | Zero false online state |
| `tests::test_mark_offline_clears_transient_state` | Clears `connection_mode`, `battery`, `color_auto`, `paired_devices`, and stale FW | **PASS** | `v0.2.2-beta` | Consistent offline transition |
| `tests::test_frame_matches_invalid_race_len_never_touches_hardware` | Empty cmd fails immediately without opening USB/BT links | **PASS** | `v0.2.2-beta` | Zero hardware side effects |
| `tests::test_peq_cooldown_and_failover_timeout_math` | Enforces `300ms` PEQ write cooldown and `700ms`/`300ms` failover timeout floors | **PASS** | `v0.2.3-beta` | Protects AB1585 DSP & BT failover |
| `tests::test_low_battery_tracker_hysteresis` | Fires once at `<=20%` / `<=10%` with `10%`-step-aware hysteresis (`>=30%`/`>=20%`) | **PASS** | `v0.3.0-beta` | Zero double-fire or reconnect spam |
| `app_log::tests::test_candidate_log_dirs_fallback_order_and_dedup` | Cross-PC log dir fallback (`app_local_data_dir` → `%LOCALAPPDATA%` → `%TEMP%`) | **PASS** | `v0.3.0-beta` | Works on any Windows user profile |
| `app_log::tests::test_redact_macs_masks_middle_octets_only` | Masks `AA:BB:CC:DD:EE:FF` → `AA:BB:**:**:EE:FF` in logs & diagnostics | **PASS** | `v0.3.0-beta` | Safe for public GitHub Issues |
| `app_log::tests::test_rotate_if_needed_moves_file_to_backup` | Rotates `akg.log` → `akg.log.1` cleanly on Windows before exceeding `1 MiB` | **PASS** | `v0.3.0-beta` | Bounded disk usage (`<= 2 MiB`) |
| `app_log::tests::test_sanitize_log_path_hides_windows_username` | Replaces profile prefix with `%LOCALAPPDATA%` / `%TEMP%` in Issue snippets | **PASS** | `v0.3.0-beta` | Prevents username leak |
| `autostart::tests::test_format_run_command_quotes_spaces_and_rejects_bad_paths` | Quotes exe paths with spaces + `--minimized`, rejects empty/NUL/quotes | **PASS** | `v0.3.0-beta` | Safe `HKCU\...\Run` entry |
| `autostart::tests::test_has_minimized_arg` | Parses `--minimized` startup flag cleanly | **PASS** | `v0.3.0-beta` | Silent tray boot |

---

## 2. Live 2.4GHz USB-C HID Hardware Verification (`PID_20D9`)

Command: `cd src-tauri && cargo test live_rust_hid_diag -- --ignored --nocapture`

| Feature / RACE ID | Verification Type | Status | Last Verified | Result / Notes |
| :--- | :--- | :--- | :--- | :--- |
| Dongle connect + FW (`HidP_GetCaps`, `Vec<u32>` aligned) | Live read | **PASS** | `v0.2.2-beta` | `USB 0x20D9 (Dongle)`, FW `0.3.4` |
| Headset FW (`0x1C07` `0x5D`) | Live read | **PASS** | `v0.2.2-beta` | `v3.9.0` |
| ANC Modes (`0x0E06`: `anc`/`talkthru`/`ambient`/`off`) | Write + readback | **PASS** | `v0.2.2-beta` | All 4 modes stick (34–89ms) |
| Adaptive ANC (`0x0E17`) | Write ON/OFF + restore | **PASS** | `v0.2.2-beta` | `status=0x00` (62–75ms) |
| Auto Compensation (`0x0E13`/`0x0E26`, inverted) | Write ON/OFF + restore | **PASS** | `v0.2.2-beta` | `status=0x00` (33–47ms) |
| Auto Play & Pause (`0x2C82`/`0x2C83` `mod=2`) | Toggle + readback + restore | **PASS** | `v0.2.2-beta` | Round-trip verified (47–61ms) |
| Max Volume Limiter (`0x0014`/`0x0015`) | Write + readback + restore | **PASS** | `v0.2.2-beta` | `status=0x00` (48–62ms) |
| Call Listen/Voice EQ (`0x2C82`/`0x2C83` `mod=19`) | Write + readback + restore | **PASS** | `v0.2.2-beta` | Cross-checked APK: Listen `5=Natural,6=Treble+,7=Bass+`; Voice `1=Natural,2=Powerful,3=Bright` |
| Legacy Chat Optimizer (`0x0052`/`0x0053`) | Write + readback (test-only) | **PASS** | `v0.2.2-beta` | Superseded in UI by `AudioLimiter 0x0050/0x0051` |
| Mic Gain (`0x0064`/`0x0065`) | Write + readback | **FW NO-OP** | `v0.2.2-beta` | Readback stays `0`; IPC removed from `main.rs` |
| SilentNow (`0x0068`/`0x0069`) | Read + write OFF | **PASS** | `v0.2.2-beta` | `status=0x00` (47ms) |
| Voice Prompt On/Off & Lang (`0x0900`/`0x2C83`) | Write + readback + restore | **PASS** | `v0.2.2-beta` | `status=0x00` (46–47ms) |
| Ear-Cup Gestures (`NVKey 0xF2D6` + `0x0A09` reload) | Parse + write + reload | **PASS** | `v0.2.2-beta` | `status=0x00` (69–74ms); UI now uses RMW & verifies reload ACK |
| Personi-Fi (`0x0062`) | Live read | **PASS** | `v0.2.2-beta` | Parses cleanly |
| 10-Band Real-Time PEQ (`0x0E03`) | Write 2 presets (`Extreme Bass` / `Studio`) | **PASS** | `v0.2.2-beta` | `status=0x00` (268–375ms) |
| Smart Audio & Video (`0x1101` `0xA9`/`0xA8`) | Switch `0→2→0` + readback | **PASS** | `v0.2.2-beta` | Verified after link restart |
| AudioSource (`0x0055`) + Paired BT List (`0x0066`) | Live read | **PASS** | `v0.2.2-beta` | Returns real-time source & paired peers |
| Heartbeat Stress Test (15 consecutive retries) | Live stress | **PASS** | `v0.2.2-beta` | `15/15` hits |

---

## 3. Live Windows Bluetooth RFCOMM Verification (`Airoha_APP`)

Command: `cd src-tauri && cargo test live_bt_rfcomm_probe -- --ignored --nocapture`

| Feature / RACE ID | Verification Type | Status | Last Verified | Notes |
| :--- | :--- | :--- | :--- | :--- |
| RFCOMM SPP connect (`Airoha_APP` UUID, `SO_ERROR` + blocking) | Live connect | **PASS** | `v0.2.2-beta` | Connected <0.5s, zero extra drivers |
| Battery (`0x0CD6` `0x5D`) & Headset FW (`0x1C07` `0x5D`) | Live read | **PASS** | `v0.2.2-beta` | `90%` (37ms), `v3.9.0` (36ms) |
| Auto Color Index (`0x000E` `0x5D`) | Live read | **PASS** | `v0.2.2-beta` | `color_auto = true` (30ms, BT only) |
| ANC status (`0x0901`) & mode write (`0x0E06` → `ambient`) | On-head write + readback | **PASS** | `v0.2.2-beta` | 31ms, readback verified |
| Sound Level Optimizer (`0x0050`/`0x0051` AudioLimiter) | Write + readback + restore | **PASS** | `v0.2.2-beta` | Official ID verified |
| Call Audio Profile (`0x2C82`/`0x2C83` `mod=19`, `8/9`) | Write + readback + restore | **PASS** | `v0.2.2-beta` | Verified |
| Spatial 3D (`0x0012`/`0x0013`, `1/2/3`) | Write + readback + restore | **PASS** | `v0.2.2-beta` | Official enum `1=Music, 2=Movie, 3=Game` |
| L/R Balance (`0x0036`/`0x0037`, `84..116`) | Write + readback + restore | **PASS** | `v0.2.2-beta` | Official range `-16..+16` |
| AudioSource (`0x0055`) + Multipoint Paired BT List (`0x0066`) | Live read | **PASS** | `v0.2.2-beta` | 3 peers returned; 2 simultaneously connected (`active=true` vs `active=false`) |
| **Blocking Socket + `SO_ERROR` + `SO_RCVTIMEO` + 3× Spaced PEQ (`350ms` gap)** | Live write stress | **PASS** | `v0.2.3-beta` | `611B/371B/611B` in 27–45ms, `status=0x00`; 0ms-gap 5× burst caused DSP hang & was replaced by `300ms` backend cooldown + `350ms` test spacing; subsequent 2.4GHz HID diag passed |
| **Command-path Dongle→BT Unplug Failover** | Manual live | **PASS** | `v0.2.3-beta` | User verified unplugging 2.4GHz dongle switches cleanly to BT after raising failover timeout (`700ms`), `fConnected`-lag wake retry, removing premature socket teardown, and shortening offline poll sleep (`1000ms`) |

---

## 4. UI Visual & DOM Audit (Headless Edge CDP)

- **Last Full Audit**: `v0.3.0-beta` (12 views: `tab1/2/3` × `zh/en`, `tab1_bt` × `zh/en`, `flyout` × `zh/en`, `toast` × `zh/en`) — **0** DOM/overflow/switch-collapse issues, **0** console/runtime errors.
- Visually inspected `tab3_zh.png` & `tab3_en.png` (new `Launch at Login`, `Open Logs`, `Copy Diagnostics` row fits with `0px` overflow after `.tab3-card` vertical compaction).

---

## 5. CI / Security / Packaging

| Check | Status | Last Verified | Notes |
| :--- | :--- | :--- | :--- |
| `npm run build` (`tsc && vite build`) | **PASS** | `v0.3.0-beta` | Clean TypeScript & Vite build |
| `cargo test` (`0` compiler warnings) | **PASS** | `v0.3.0-beta` | `20/20` unit tests (local app kept untouched) |
| Minimal CSP (`tauri.conf.json`) + Least-Privilege Capabilities | **PASS** | `v0.3.0-beta` | `main` vs `secondary` (`flyout`/`toast`) split |
| Split CI Workflow (`contents: read` build / `contents: write` release) | **PASS** | `v0.3.0-beta` | Verified green on `v0.2.3-beta` release |
| Windows 11 App Icon (`16..256` ICO + PNGs) | **PASS** | `v0.2.3-beta` | Updated to N9 Hybrid white-on-obsidian-amber headphone icon (512px supersampled) |
