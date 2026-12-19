#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_log;
mod autostart;
mod bt_transport;
mod hid_transport;
mod protocol;
mod tray_icon;

use app_log::AppLogger;
use bt_transport::BluetoothTransport;
use hid_transport::DongleTransport;
use protocol::*;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveLink {
    None,
    Dongle,
    Bluetooth,
}

trait RaceTransport {
    fn send_race_and_collect(
        &mut self,
        race_cmd: &[u8],
        target_race_id: u16,
        timeout_ms: u64,
    ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String>;
}

impl RaceTransport for DongleTransport {
    fn send_race_and_collect(
        &mut self,
        race_cmd: &[u8],
        target_race_id: u16,
        timeout_ms: u64,
    ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
        DongleTransport::send_race_and_collect(self, race_cmd, target_race_id, timeout_ms)
    }
}

impl RaceTransport for BluetoothTransport {
    fn send_race_and_collect(
        &mut self,
        race_cmd: &[u8],
        target_race_id: u16,
        timeout_ms: u64,
    ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
        BluetoothTransport::send_race_and_collect(self, race_cmd, target_race_id, timeout_ms)
    }
}

fn ping_link<T: RaceTransport>(
    link: &mut T,
    state: &mut DeviceState,
    timeout_ms: u64,
    retry_delay_ms: u64,
) -> bool {
    for attempt in 0..2 {
        if let Ok((frames, _, lat)) =
            link.send_race_and_collect(&cmd_get_battery(), RACE_TWS_GET_BATTERY, timeout_ms)
        {
            let mut got = false;
            for f in &frames {
                if f.race_id == RACE_TWS_GET_BATTERY && f.frame_type == RACE_INDICATION {
                    got = true;
                }
                apply_frame(state, f);
            }
            if got {
                state.latency_ms = lat.max(1);
                return true;
            }
        }
        if attempt == 0 {
            std::thread::sleep(Duration::from_millis(retry_delay_ms));
        }
    }
    false
}

const PEQ_MIN_WRITE_GAP_MS: u64 = 300;
const BT_FAILOVER_MIN_TIMEOUT_MS: u64 = 700;

fn peq_cooldown_remaining(last_write: Option<Instant>, now: Instant, min_gap: Duration) -> Duration {
    match last_write {
        Some(prev) => min_gap.saturating_sub(now.saturating_duration_since(prev)),
        None => Duration::ZERO,
    }
}

fn failover_timeout_ms(alt: ActiveLink, base_timeout_ms: u64) -> u64 {
    match alt {
        ActiveLink::Bluetooth => base_timeout_ms.max(BT_FAILOVER_MIN_TIMEOUT_MS),
        ActiveLink::Dongle => base_timeout_ms.max(300),
        ActiveLink::None => base_timeout_ms,
    }
}

/// Unified dual-mode transport: automatically prefers 2.4GHz USB-C Dongle HID when linked,
/// seamlessly fails over to native Windows Bluetooth RFCOMM (`Airoha_APP`) on both heartbeat
/// and command paths, avoids wasted Dongle timeouts while actively running over Bluetooth,
/// and enforces a minimum cooldown between real-time PEQ uploads to protect the headset DSP.
struct AkgTransport {
    dongle: DongleTransport,
    bt: BluetoothTransport,
    active: ActiveLink,
    bt_probe_tick: u32,
    pending_resync: bool,
    last_peq_write: Option<Instant>,
    logger: Option<AppLogger>,
}

impl AkgTransport {
    fn new() -> Self {
        Self {
            dongle: DongleTransport::new(),
            bt: BluetoothTransport::new(),
            active: ActiveLink::None,
            bt_probe_tick: 0,
            pending_resync: false,
            last_peq_write: None,
            logger: None,
        }
    }

    fn set_logger(&mut self, logger: AppLogger) {
        self.logger = Some(logger);
    }

    fn enforce_peq_cooldown(&mut self) {
        let wait = peq_cooldown_remaining(
            self.last_peq_write,
            Instant::now(),
            Duration::from_millis(PEQ_MIN_WRITE_GAP_MS),
        );
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
        self.last_peq_write = Some(Instant::now());
    }

    fn take_pending_resync(&mut self) -> bool {
        let was = self.pending_resync;
        self.pending_resync = false;
        was
    }

    fn drain_buffer(&mut self) {
        match self.active {
            ActiveLink::Dongle => self.dongle.drain_buffer(),
            ActiveLink::Bluetooth => self.bt.drain_buffer(),
            ActiveLink::None => {}
        }
    }

    fn try_send_on_opts(
        &mut self,
        link: ActiveLink,
        race_cmd: &[u8],
        target_race_id: u16,
        timeout_ms: u64,
        allow_bt_wake: bool,
    ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
        match link {
            ActiveLink::Dongle => {
                if !self.dongle.ensure_connected() {
                    return Err("DONGLE_NOT_CONNECTED".to_string());
                }
                self.dongle
                    .send_race_and_collect(race_cmd, target_race_id, timeout_ms)
            }
            ActiveLink::Bluetooth => {
                if !self.bt.is_open() && !self.bt.ensure_connected(allow_bt_wake) {
                    return Err("BT_NOT_CONNECTED".to_string());
                }
                self.bt
                    .send_race_and_collect(race_cmd, target_race_id, timeout_ms)
            }
            ActiveLink::None => Err("NO_LINK_CONNECTED".to_string()),
        }
    }

    fn sync_active_meta(&self, state: &mut DeviceState) {
        let dongle_open = self.dongle.is_open();
        state.dongle_present = dongle_open;
        state.firmware_dongle = self
            .dongle
            .firmware_ver
            .clone()
            .unwrap_or_else(|| "--".to_string());
        match self.active {
            ActiveLink::Dongle => {
                state.headset_connected = true;
                state.connection_mode = "dongle".to_string();
                if let Some(sku) = &self.dongle.sku {
                    state.sku = sku.clone();
                }
            }
            ActiveLink::Bluetooth => {
                state.headset_connected = true;
                state.connection_mode = "bluetooth".to_string();
                if let Some(mac) = &self.bt.device_mac {
                    state.sku = format!("BT SPP ({mac})");
                } else {
                    state.sku = "BT SPP".to_string();
                }
            }
            ActiveLink::None => {}
        }
    }

    /// Switch away from the currently active link when a write receives no hardware response
    /// (e.g. USB-C dongle still plugged in while the headset moved to Bluetooth-only).
    /// Only commits the switch and closes the previous socket after verifying the alternate responds.
    fn switch_to_alternate_link(&mut self, state: &mut DeviceState) -> bool {
        let prev = self.active;
        let alt = match prev {
            ActiveLink::Dongle => ActiveLink::Bluetooth,
            ActiveLink::Bluetooth => ActiveLink::Dongle,
            ActiveLink::None => return false,
        };
        let alt_responsive = match alt {
            ActiveLink::Bluetooth => {
                let connected =
                    self.bt.ensure_connected(false) || self.bt.ensure_connected(true);
                connected && ping_link(&mut self.bt, state, 650, 80)
            }
            ActiveLink::Dongle => {
                self.dongle.ensure_connected() && ping_link(&mut self.dongle, state, 280, 55)
            }
            ActiveLink::None => false,
        };
        if alt_responsive {
            if alt == ActiveLink::Dongle && self.bt.is_open() {
                self.bt.disconnect();
            }
            self.active = alt;
            self.bt_probe_tick = 0;
            self.pending_resync = true;
            self.sync_active_meta(state);
            return true;
        }
        if alt == ActiveLink::Bluetooth && prev != ActiveLink::Bluetooth && self.bt.is_open() {
            self.bt.disconnect();
        }
        false
    }

    fn send_race_and_collect(
        &mut self,
        race_cmd: &[u8],
        target_race_id: u16,
        timeout_ms: u64,
    ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
        self.send_race_and_collect_opts(race_cmd, target_race_id, timeout_ms, true)
    }

    fn send_race_and_collect_opts(
        &mut self,
        race_cmd: &[u8],
        target_race_id: u16,
        timeout_ms: u64,
        allow_failover: bool,
    ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
        if race_cmd.is_empty() || race_cmd.len() > 2048 {
            return Err("INVALID_RACE_LEN".to_string());
        }
        let (primary, secondary) = match self.active {
            ActiveLink::Dongle => (ActiveLink::Dongle, Some(ActiveLink::Bluetooth)),
            ActiveLink::Bluetooth => (ActiveLink::Bluetooth, Some(ActiveLink::Dongle)),
            ActiveLink::None => (ActiveLink::Dongle, Some(ActiveLink::Bluetooth)),
        };

        let mut primary_timeout_res: Option<(Vec<RaceFrame>, Vec<u8>, u32)> = None;
        let primary_err = match self.try_send_on_opts(primary, race_cmd, target_race_id, timeout_ms, false) {
            Ok(res) => {
                let matched = res
                    .0
                    .iter()
                    .any(|f| frame_matches_cmd(race_cmd, target_race_id, f));
                if matched {
                    if self.active != primary {
                        self.active = primary;
                        self.bt_probe_tick = 0;
                        self.pending_resync = true;
                    }
                    return Ok(res);
                }
                if !allow_failover {
                    return Ok(res);
                }
                primary_timeout_res = Some(res);
                "NO_RESPONSE".to_string()
            }
            Err(e) if e == "INVALID_RACE_LEN" => return Err(e),
            Err(e) => {
                if primary == ActiveLink::Bluetooth && self.bt.is_open() {
                    self.bt.disconnect();
                }
                self.active = ActiveLink::None;
                if !allow_failover {
                    return Err(e);
                }
                e
            }
        };

        if let Some(alt) = secondary {
            let alt_timeout = failover_timeout_ms(alt, timeout_ms);
            let mut alt_res = self.try_send_on_opts(alt, race_cmd, target_race_id, alt_timeout, false);
            if matches!(alt_res, Err(ref e) if e == "BT_NOT_CONNECTED") && alt == ActiveLink::Bluetooth {
                // Windows BluetoothFindFirstDevice fConnected flag can lag briefly after dongle unplug;
                // attempt one direct RFCOMM connect on an explicit failover command.
                alt_res = self.try_send_on_opts(alt, race_cmd, target_race_id, alt_timeout, true);
            }
            if let Ok(res) = alt_res {
                let matched = res
                    .0
                    .iter()
                    .any(|f| frame_matches_cmd(race_cmd, target_race_id, f));
                if matched {
                    if alt == ActiveLink::Dongle && self.bt.is_open() {
                        self.bt.disconnect();
                    }
                    self.active = alt;
                    self.bt_probe_tick = 0;
                    self.pending_resync = true;
                    if let Some(ref log) = self.logger {
                        log.info(
                            "failover",
                            &format!("{primary:?} ({primary_err}) -> {alt:?} ok"),
                        );
                    }
                    return Ok(res);
                }
            }
            if alt == ActiveLink::Bluetooth && self.active != ActiveLink::Bluetooth && self.bt.is_open() {
                self.bt.disconnect();
            }
        }

        if let Some(res) = primary_timeout_res {
            return Ok(res);
        }
        let err_code = if primary_err == "DONGLE_NOT_CONNECTED" || primary_err == "BT_NOT_CONNECTED" {
            "NO_LINK_CONNECTED".to_string()
        } else {
            primary_err
        };
        if let Some(ref log) = self.logger {
            log.warn(
                "transport",
                &format!("cmd=0x{target_race_id:04X} primary={primary:?} err={err_code}"),
            );
        }
        Err(err_code)
    }

    fn activate_dongle(&mut self, state: &mut DeviceState) {
        if self.bt.is_open() {
            self.bt.disconnect();
        }
        self.active = ActiveLink::Dongle;
        self.bt_probe_tick = 0;
        state.connection_mode = "dongle".to_string();
        if let Some(sku) = &self.dongle.sku {
            state.sku = sku.clone();
        }
    }

    fn activate_bluetooth(&mut self, state: &mut DeviceState) {
        if self.active != ActiveLink::Bluetooth {
            self.bt_probe_tick = 0;
        }
        self.active = ActiveLink::Bluetooth;
        state.connection_mode = "bluetooth".to_string();
        if let Some(mac) = &self.bt.device_mac {
            state.sku = format!("BT SPP ({mac})");
        } else {
            state.sku = "BT SPP".to_string();
        }
    }

    /// Probes 2.4GHz Dongle first normally; when actively running over Bluetooth,
    /// checks Bluetooth first to avoid burning 2x280ms Dongle timeouts every 2.5s tick,
    /// only re-checking the Dongle every 4th tick (~10s) or immediately if Bluetooth fails.
    fn probe_and_heartbeat(&mut self, state: &mut DeviceState) -> bool {
        let dongle_ok = self.dongle.ensure_connected();
        state.dongle_present = dongle_ok;
        if let Some(ver) = &self.dongle.firmware_ver {
            state.firmware_dongle = ver.clone();
        } else {
            state.firmware_dongle = "--".to_string();
        }

        if self.active == ActiveLink::Bluetooth {
            self.bt_probe_tick = self.bt_probe_tick.wrapping_add(1);
            let check_dongle_now = dongle_ok && self.bt_probe_tick % 4 == 0;
            if check_dongle_now && ping_link(&mut self.dongle, state, 280, 55) {
                self.activate_dongle(state);
                return true;
            }
            if self.bt.ensure_connected(false) && ping_link(&mut self.bt, state, 500, 70) {
                self.activate_bluetooth(state);
                return true;
            }
            // BT just failed — immediately check Dongle right away (don't wait 10s!)
            if dongle_ok && !check_dongle_now && ping_link(&mut self.dongle, state, 280, 55) {
                self.activate_dongle(state);
                return true;
            }
        } else {
            // 1. Prefer 2.4GHz Dongle when present & headset responds
            if dongle_ok && ping_link(&mut self.dongle, state, 280, 55) {
                self.activate_dongle(state);
                return true;
            }
            // 2. Fallback / direct mode: Windows Bluetooth RFCOMM SPP
            if self.bt.ensure_connected(false) && ping_link(&mut self.bt, state, 500, 70) {
                self.activate_bluetooth(state);
                return true;
            }
        }

        if self.bt.is_open() {
            self.bt.disconnect();
        }
        self.active = ActiveLink::None;
        self.bt_probe_tick = 0;
        // Do NOT clear state.connection_mode / state.sku here so 3-miss hysteresis in bg_thread
        // doesn't briefly flash green "2.4GHz" during a single transient Bluetooth miss.
        false
    }
}

struct LowBatteryTracker {
    notified_20: bool,
    notified_10: bool,
}

impl LowBatteryTracker {
    fn new() -> Self {
        Self {
            notified_20: false,
            notified_10: false,
        }
    }

    /// Fires once at <=20% and once at <=10% (never double-fires on jump from 30%->10%),
    /// with 10%-step-aware hysteresis (>=30% clears 20%, >=20% clears 10%) so 10%-quantized
    /// headset firmware never misses a threshold or spams reconnects.
    fn update(&mut self, battery: u8) -> Option<u8> {
        if battery >= 30 {
            self.notified_20 = false;
            self.notified_10 = false;
            return None;
        }
        if battery >= 20 {
            self.notified_10 = false;
        }
        if battery <= 10 && !self.notified_10 {
            self.notified_10 = true;
            self.notified_20 = true;
            return Some(10);
        }
        if battery <= 20 && !self.notified_20 {
            self.notified_20 = true;
            return Some(20);
        }
        None
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToastPayload {
    #[serde(flatten)]
    state: DeviceState,
    kind: &'static str,
    battery_threshold: Option<u8>,
}

struct AppState {
    transport: Arc<Mutex<AkgTransport>>,
    device: Arc<Mutex<DeviceState>>,
    logger: AppLogger,
    focus_lock_24g: Arc<AtomicBool>,
    manual_color: Arc<Mutex<Option<String>>>,
    poll_pause_until: Arc<Mutex<Instant>>,
    need_full_resync: Arc<AtomicBool>,
    reset_was_connected: Arc<AtomicBool>,
    state_seq: Arc<AtomicU64>,
    toast_gen: Arc<AtomicU64>,
    tray_icon_gen: Arc<AtomicU64>,
    last_tray_icon_key: Arc<Mutex<(Option<u8>, String)>>,
    lang: Arc<Mutex<String>>, // "zh" | "en"
}

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance_or_focus_existing() -> Option<SingleInstanceGuard> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let mutex_name: Vec<u16> = OsStr::new("Local\\AKG_N9_Hybrid_Windows_SingleInstance_v1")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let h = unsafe { CreateMutexW(ptr::null(), 0, mutex_name.as_ptr()) };
    if !h.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title: Vec<u16> = OsStr::new("AKG N9 Hybrid for Windows")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let hwnd = unsafe { FindWindowW(ptr::null(), title.as_ptr()) };
        if !hwnd.is_null() {
            unsafe {
                let cmd = if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW };
                ShowWindow(hwnd, cmd);
                SetForegroundWindow(hwnd);
            }
        }
        unsafe {
            CloseHandle(h);
        }
        return None;
    }
    Some(SingleInstanceGuard(h))
}

fn is_en(lang: &Arc<Mutex<String>>) -> bool {
    lang.lock().map(|l| l.as_str() == "en").unwrap_or(false)
}

fn localize_transport_err(code: &str, en: bool) -> String {
    match code {
        "NO_LINK_CONNECTED" => {
            if en { "AKG N9 is not connected via 2.4GHz Dongle or Windows Bluetooth".to_string() }
            else { "未检测到 AKG N9 连接（请插入 2.4GHz 接收器或通过 Windows 蓝牙连接耳机）".to_string() }
        }
        "DONGLE_NOT_CONNECTED" => {
            if en { "AKG N9 2.4GHz USB-C Dongle is not connected".to_string() }
            else { "AKG N9 2.4GHz USB-C 接收器未连接".to_string() }
        }
        "BT_NOT_CONNECTED" => {
            if en { "AKG N9 Bluetooth RFCOMM link is not connected".to_string() }
            else { "AKG N9 蓝牙直连通道未连接".to_string() }
        }
        "BT_WRITE_FAILED" | "BT_READ_FAILED" => {
            if en { "Bluetooth RFCOMM link interrupted — check headset connection".to_string() }
            else { "蓝牙直连通道中断，请确认耳机仍与电脑蓝牙保持连接".to_string() }
        }
        "HID_WRITE_FAILED" => {
            if en { "USB HID write failed — dongle may have been unplugged".to_string() }
            else { "USB HID 写入失败，接收器可能已拔出".to_string() }
        }
        "HID_READ_FAILED" => {
            if en { "USB HID read interrupted — dongle may have been unplugged".to_string() }
            else { "USB HID 读取中断，接收器可能已拔出".to_string() }
        }
        "INVALID_RACE_LEN" => {
            if en { "Invalid RACE packet length".to_string() }
            else { "RACE 指令长度非法".to_string() }
        }
        other => other.to_string(),
    }
}

fn send_write_verified(
    t: &mut AkgTransport,
    d: &mut DeviceState,
    cmd: &[u8],
    race_id: u16,
    timeout_ms: u64,
    label_zh: &str,
    label_en: &str,
    en: bool,
) -> Result<Vec<RaceFrame>, String> {
    send_write_verified_opts(t, d, cmd, race_id, timeout_ms, label_zh, label_en, en, true)
}

fn send_write_once(
    t: &mut AkgTransport,
    d: &mut DeviceState,
    cmd: &[u8],
    race_id: u16,
    timeout_ms: u64,
    label_zh: &str,
    label_en: &str,
    en: bool,
) -> Result<Vec<RaceFrame>, String> {
    send_write_verified_opts(t, d, cmd, race_id, timeout_ms, label_zh, label_en, en, false)
}

#[allow(clippy::too_many_arguments)]
fn send_write_verified_opts(
    t: &mut AkgTransport,
    d: &mut DeviceState,
    cmd: &[u8],
    race_id: u16,
    timeout_ms: u64,
    label_zh: &str,
    label_en: &str,
    en: bool,
    allow_retry: bool,
) -> Result<Vec<RaceFrame>, String> {
    let label = if en { label_en } else { label_zh };
    let attempts = if allow_retry { 2 } else { 1 };
    for attempt in 0..attempts {
        let (frames, _, _) = t
            .send_race_and_collect_opts(cmd, race_id, timeout_ms, allow_retry)
            .map_err(|e| localize_transport_err(&e, en))?;
        if let Some(resp) = frames.iter().find(|f| {
            f.frame_type == RACE_RESPONSE && frame_matches_cmd(cmd, race_id, f)
        }) {
            // RACE_MMI_SET_ENUM (0x0900) response layout is [mod_id_L, mod_id_H, status]
            let status_opt = if race_id == RACE_MMI_SET_ENUM && resp.payload.len() >= 3 {
                Some(resp.payload[2])
            } else {
                resp.payload.first().copied()
            };
            if let Some(status) = status_opt {
                if status != 0 {
                    if race_id == RACE_DSP_ANC_CTRL && status == 1 {
                        return Err(if en {
                            format!("{label} rejected (0x01) — headset wear sensor detects off-head; please put on the headphones")
                        } else {
                            format!("{label}被耳机拒绝 (0x01) — 佩戴传感器检测到未佩戴耳机，请先戴上耳机再切换降噪/环境音")
                        });
                    }
                    return Err(if en {
                        format!("{label} rejected by headset (status=0x{status:02X})")
                    } else {
                        format!("{label}被耳机拒绝 (status=0x{status:02X})")
                    });
                }
            }
            return Ok(frames);
        }
        if allow_retry && attempt == 0 {
            if !t.switch_to_alternate_link(d) {
                std::thread::sleep(Duration::from_millis(60));
            }
        }
    }
    Err(if en {
        format!("{label}: no response from headset — ensure it is powered on")
    } else {
        format!("{label}无硬件响应，请确认耳机已开机并连接 2.4GHz 或蓝牙")
    })
}

fn mark_offline_state(t: &mut AkgTransport, d: &mut DeviceState) {
    d.headset_connected = false;
    d.battery = None;
    d.connection_mode = "none".to_string();
    d.color_auto = false;
    d.paired_devices.clear();
    d.dongle_present = t.dongle.is_open();
    if d.dongle_present {
        if let Some(sku) = &t.dongle.sku {
            d.sku = sku.clone();
        }
    } else {
        d.sku = "--".to_string();
        d.firmware_headset = "--".to_string();
    }
}

fn emit_cmd_state(
    app: &AppHandle,
    state: &AppState,
    t: &AkgTransport,
    d: &mut DeviceState,
    en: bool,
    force_tray: bool,
) -> DeviceState {
    let prev_mode = d.connection_mode.clone();
    t.sync_active_meta(d);
    let snap = d.clone();
    state.state_seq.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit("akg://state", snap.clone());
    if force_tray || snap.connection_mode != prev_mode {
        update_tray_tooltip(app, &snap, en);
        update_tray_battery_icon(app, &snap, &state.last_tray_icon_key, &state.tray_icon_gen);
    }
    snap
}

fn pause_polling_for(pause_until: &Arc<Mutex<Instant>>, ms: u64) {
    if let Ok(mut until) = pause_until.lock() {
        let target = Instant::now() + Duration::from_millis(ms);
        if target > *until {
            *until = target;
        }
    }
}

fn poll_full_state(
    transport: &mut AkgTransport,
    state: &mut DeviceState,
    manual_color: &Option<String>,
    skip_heartbeat: bool,
) {
    if !skip_heartbeat {
        let linked = transport.probe_and_heartbeat(state);
        state.headset_connected = linked;
        if !linked {
            mark_offline_state(transport, state);
            return;
        }
    }

    transport.drain_buffer();

    let prev_fw = state.firmware_headset.clone();

    // Query Headset FW first so we only reset capability flags when a different non-empty FW connects
    if let Ok((frames, _, _)) =
        transport.send_race_and_collect(&cmd_get_headset_fw(), RACE_FOTA_GET_VERSION, 360)
    {
        for f in &frames {
            apply_frame(state, f);
        }
    }

    let fw_changed = prev_fw != "--" && state.firmware_headset != "--" && state.firmware_headset != prev_fw;
    if fw_changed {
        state.capabilities = FirmwareCapabilities::default();
    }

    let queries: Vec<(Vec<u8>, u16, u64)> = vec![
        (cmd_get_color_index(), RACE_GET_COLOR_INDEX, 180),
        (cmd_get_anc_status(), RACE_MMI_GET_ENUM, 220),
        (cmd_get_aa_level(), RACE_MMI_GET_ENUM, 220),
        (cmd_get_adaptive_anc(), RACE_DSP_ANC_GAIN_CTRL, 220),
        (cmd_get_auto_comp(), RACE_DSP_FULL_ADAPTIVE_ANC, 220),
        (cmd_get_peq_index(), RACE_MMI_GET_ENUM, 220),
        (cmd_get_hires(), RACE_GET_HIRES_AUDIO, 220),
        (cmd_get_spatial_3d(), RACE_GET_3D_SPATIAL, 220),
        (cmd_get_low_vol_eq(), RACE_GET_LOW_VOL_EQ, 220),
        (cmd_get_personi_fi(), RACE_GET_PERSONIFI, 220),
        (cmd_get_smart_talk(), RACE_GET_SMART_TALK, 220),
        (cmd_get_lr_balance(), RACE_GET_LR_BALANCE, 220),
        (cmd_get_voice_aware_state(), RACE_GET_MMI_COMMON_CFG, 220),
        (cmd_get_voice_aware_level(), RACE_GET_MMI_COMMON_CFG, 220),
        (cmd_get_auto_power_off(), RACE_GET_MMI_COMMON_CFG, 220),
        (cmd_get_auto_play_pause(), RACE_GET_MMI_COMMON_CFG, 220),
        (cmd_get_max_vol_limiter(), RACE_GET_SAFE_SOUND, 220),
        (cmd_get_smart_audio_video(), RACE_SEND_KEY_EVENT, 260),
        (cmd_get_silent_now(), RACE_GET_SILENT_NOW, 220),
        (cmd_get_audio_limiter(), RACE_GET_AUDIO_LIMITER, 220),
        (cmd_get_voice_eq_mode(), RACE_GET_MMI_COMMON_CFG, 220),
        (cmd_get_voice_prompt(), RACE_MMI_GET_ENUM, 220),
        (cmd_get_voice_prompt_lang(), RACE_GET_MMI_COMMON_CFG, 220),
        (cmd_get_headset_gestures(), RACE_NVKEY_READ_V2, 260),
        (cmd_get_audio_source(), RACE_GET_AUDIO_SOURCE, 240),
        (cmd_get_paired_bt_list(), RACE_GET_PAIRED_BT_LIST, 400),
    ];

    for (cmd, id, timeout) in queries {
        let mut matched = false;
        for attempt in 0..2 {
            if let Ok((frames, _, _)) = transport.send_race_and_collect(&cmd, id, timeout) {
                for f in &frames {
                    if frame_matches_cmd(&cmd, id, f) {
                        matched = true;
                    }
                    apply_frame(state, f);
                    if id == RACE_GET_AUDIO_SOURCE
                        && f.race_id == RACE_GET_AUDIO_SOURCE
                        && state.paired_devices.is_empty()
                    {
                        let peers = extract_bt_device_names_from_raw(&f.payload);
                        if !peers.is_empty() {
                            state.paired_devices = peers;
                        }
                    }
                }
            }
            if matched || id == RACE_GET_COLOR_INDEX {
                break;
            }
            if attempt == 0 {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }

    if let Some(override_color) = manual_color {
        state.color = override_color.clone();
    }
}

fn position_bottom_right(window: &tauri::WebviewWindow, width: i32, height: i32, margin_bottom: i32) {
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let area = monitor.work_area();
        let x = area.position.x + (area.size.width as i32) - width - 16;
        let y = area.position.y + (area.size.height as i32) - height - margin_bottom;
        let _ = window.set_position(PhysicalPosition::new(x.max(area.position.x), y.max(area.position.y)));
    }
}

fn show_toast_payload(
    app: &AppHandle,
    payload: ToastPayload,
    toast_gen: &Arc<AtomicU64>,
    duration_ms: u64,
) {
    let my_gen = toast_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = app.emit("akg://state", payload.state.clone());
    if let Some(toast) = app.get_webview_window("toast") {
        let scale = toast.scale_factor().unwrap_or(1.0);
        position_bottom_right(
            &toast,
            (340.0 * scale) as i32,
            (230.0 * scale) as i32,
            (64.0 * scale) as i32,
        );
        let _ = toast.show();
        let _ = toast.emit("akg://toast-show", payload);
        let app_clone = app.clone();
        let gen_clone = Arc::clone(toast_gen);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(duration_ms));
            if gen_clone.load(Ordering::SeqCst) == my_gen {
                if let Some(w) = app_clone.get_webview_window("toast") {
                    let _ = w.hide();
                }
            }
        });
    }
}

fn show_connect_toast(app: &AppHandle, state: &DeviceState, toast_gen: &Arc<AtomicU64>) {
    show_toast_payload(
        app,
        ToastPayload {
            state: state.clone(),
            kind: "connect",
            battery_threshold: None,
        },
        toast_gen,
        4200,
    );
}

fn show_low_battery_toast(
    app: &AppHandle,
    state: &DeviceState,
    threshold: u8,
    toast_gen: &Arc<AtomicU64>,
) {
    show_toast_payload(
        app,
        ToastPayload {
            state: state.clone(),
            kind: "low-battery",
            battery_threshold: Some(threshold),
        },
        toast_gen,
        5500,
    );
}

fn build_tray_menu(app: &AppHandle, en: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let (t_open, t_flyout, t_toast, t_quit) = if en {
        (
            "Open AKG N9 Hybrid for Windows",
            "Show Quick Flyout",
            "Preview Connection Toast",
            "Quit AKG N9 Hybrid for Windows",
        )
    } else {
        (
            "打开 AKG N9 Hybrid 主控台",
            "显示快捷悬浮窗",
            "预览连接动画弹窗",
            "退出 AKG N9 Hybrid for Windows",
        )
    };
    let open_item = MenuItem::with_id(app, "open", t_open, true, None::<&str>)?;
    let flyout_item = MenuItem::with_id(app, "flyout", t_flyout, true, None::<&str>)?;
    let toast_item = MenuItem::with_id(app, "toast", t_toast, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", t_quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open_item, &flyout_item, &toast_item, &quit_item])
}

fn update_tray_tooltip(app: &AppHandle, state: &DeviceState, en: bool) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let tip = if state.headset_connected {
            let link = if state.connection_mode == "bluetooth" {
                if en { "BT SPP" } else { "蓝牙" }
            } else {
                "2.4GHz"
            };
            format!(
                "AKG N9 Hybrid ({link}) • {}% • {}",
                state.battery.unwrap_or(0),
                state.anc_mode.to_uppercase()
            )
        } else if state.dongle_present {
            if en {
                "AKG N9 Hybrid • Dongle Ready (Headset Off)".to_string()
            } else {
                "AKG N9 Hybrid • 接收器待命 (耳机未开机)".to_string()
            }
        } else if en {
            "AKG N9 Hybrid for Windows • Connect 2.4GHz Dongle or Bluetooth".to_string()
        } else {
            "AKG N9 Hybrid for Windows • 未连接 (插 2.4GHz 接收器或连蓝牙)".to_string()
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn update_tray_battery_icon(
    app: &AppHandle,
    state: &DeviceState,
    cache: &Arc<Mutex<(Option<u8>, String)>>,
    icon_gen: &Arc<AtomicU64>,
) {
    let next_key = (
        if state.headset_connected {
            state.battery
        } else {
            None
        },
        state.connection_mode.clone(),
    );
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if *guard == next_key {
            return;
        }
    }
    let my_gen = icon_gen.fetch_add(1, Ordering::SeqCst) + 1;

    if let Some(tray) = app.tray_by_id("main-tray") {
        let rgba = tray_icon::render_battery_tray_rgba(next_key.0, &next_key.1);
        let img = tauri::image::Image::new_owned(rgba, 32, 32);
        if icon_gen.load(Ordering::SeqCst) != my_gen {
            return;
        }
        if tray.set_icon(Some(img)).is_ok() {
            let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
            if icon_gen.load(Ordering::SeqCst) == my_gen {
                *guard = next_key;
            }
        }
    }
}

// --- Tauri IPC Commands ---

#[tauri::command(async)]
fn get_device_state(
    app: AppHandle,
    state: State<'_, AppState>,
    force_refresh: Option<bool>,
) -> Result<DeviceState, String> {
    if !force_refresh.unwrap_or(false) {
        let d = state.device.lock().map_err(|e| e.to_string())?;
        return Ok(d.clone());
    }
    pause_polling_for(&state.poll_pause_until, 2500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    let mc = state.manual_color.lock().map_err(|e| e.to_string())?.clone();
    d.focus_lock_24g = state.focus_lock_24g.load(Ordering::Relaxed);
    poll_full_state(&mut t, &mut d, &mc, false);
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, true);
    Ok(snap)
}

#[tauri::command]
fn set_language(app: AppHandle, state: State<'_, AppState>, lang: String) -> Result<String, String> {
    let norm = if lang == "en" { "en" } else { "zh" }.to_string();
    {
        let mut l = state.lang.lock().map_err(|e| e.to_string())?;
        *l = norm.clone();
    }
    let en = norm == "en";
    if let Some(tray) = app.tray_by_id("main-tray") {
        if let Ok(menu) = build_tray_menu(&app, en) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    if let Ok(d) = state.device.lock() {
        update_tray_tooltip(&app, &d, en);
    }
    let _ = app.emit("akg://lang", norm.clone());
    Ok(norm)
}

#[tauri::command(async)]
fn set_anc_mode(app: AppHandle, state: State<'_, AppState>, mode: String) -> Result<DeviceState, String> {
    if !matches!(mode.as_str(), "anc" | "ambient" | "talkthru" | "off") {
        let en = is_en(&state.lang);
        return Err(if en { "Invalid ANC mode".to_string() } else { "无效的降噪模式".to_string() });
    }
    pause_polling_for(&state.poll_pause_until, 1800);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_anc_mode(&mode), RACE_DSP_ANC_CTRL, 260, "降噪模式切换", "ANC mode switch", en)?;
    d.anc_mode = mode.clone();
    if mode == "ambient" {
        if let Ok((frames, _, _)) = t.send_race_and_collect(&cmd_get_aa_level(), RACE_MMI_GET_ENUM, 120) {
            for f in &frames {
                apply_frame(&mut d, f);
            }
        }
    } else if mode == "anc" {
        std::thread::sleep(Duration::from_millis(80));
        if let Ok((frames, _, _)) = t.send_race_and_collect(&cmd_get_anc_status(), RACE_MMI_GET_ENUM, 160) {
            for f in &frames {
                if f.race_id == RACE_MMI_GET_ENUM && f.payload.len() >= 6 && f.payload[0] == 5 && f.payload[2] == 0 {
                    let lvl = (f.payload[4] as u16) | ((f.payload[5] as u16) << 8);
                    if (1..=7).contains(&lvl) {
                        d.anc_level = lvl as u8;
                    }
                }
            }
        }
        if let Ok((frames, _, _)) = t.send_race_and_collect(&cmd_get_adaptive_anc(), RACE_DSP_ANC_GAIN_CTRL, 160) {
            for f in &frames {
                apply_frame(&mut d, f);
            }
        }
    } else {
        d.adaptive_anc = false;
    }
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, true);
    Ok(snap)
}

#[tauri::command(async)]
fn set_anc_level(app: AppHandle, state: State<'_, AppState>, level: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_anc_level(level), RACE_DSP_ANC_CTRL, 240, "降噪/环境声强度", "ANC / Ambient level", en)?;
    d.anc_level = level.clamp(1, 7);
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_adaptive_anc(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 2000);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    if d.anc_mode != "anc" {
        send_write_verified(&mut t, &mut d, &cmd_set_anc_mode("anc"), RACE_DSP_ANC_CTRL, 260, "切换至主动降噪", "Switch to ANC", en)?;
        d.anc_mode = "anc".to_string();
        std::thread::sleep(Duration::from_millis(320));
    }
    send_write_verified(&mut t, &mut d, &cmd_set_adaptive_anc(enabled), RACE_DSP_ANC_GAIN_CTRL, 260, "自适应降噪", "Adaptive ANC", en)?;
    d.adaptive_anc = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, true);
    Ok(snap)
}

#[tauri::command(async)]
fn set_auto_compensation(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_auto_comp(enabled), RACE_DSP_ANC_AUTO_COMP_SET, 260, "耳道漏音补偿", "Auto Compensation", en)?;
    d.auto_compensation = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_voice_aware(app: AppHandle, state: State<'_, AppState>, enabled: bool, level: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_voice_aware_state(enabled), RACE_SET_MMI_COMMON_CFG, 220, "VoiceAware 开关", "VoiceAware toggle", en)?;
    if enabled {
        send_write_verified(&mut t, &mut d, &cmd_set_voice_aware_level(level), RACE_SET_MMI_COMMON_CFG, 220, "VoiceAware 强度", "VoiceAware level", en)?;
    }
    d.voice_aware_on = enabled;
    d.voice_aware_level = level.clamp(1, 3);
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_eq_preset(app: AppHandle, state: State<'_, AppState>, category_id: i32) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1600);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;

    if category_id < 0 {
        send_write_verified(&mut t, &mut d, &cmd_set_peq_group_idx(0), RACE_MMI_SET_ENUM, 240, "关闭 EQ", "Disable EQ", en)?;
        d.eq_preset_id = -1;
        d.eq_gains = [0.0; 10];
    } else {
        let gains = preset_gains_for_category(category_id);
        let slot = d.peq_active_slot.max(1);
        t.enforce_peq_cooldown();
        let _ = t.send_race_and_collect(&cmd_set_peq_group_idx(slot), RACE_MMI_SET_ENUM, 200);
        let peq_pkt = cmd_set_realtime_peq(&gains);
        send_write_verified(&mut t, &mut d, &peq_pkt, RACE_DSP_REALTIME_PEQ, 900, "实时 PEQ 写入", "Real-time PEQ upload", en)?;
        d.eq_preset_id = category_id;
        d.eq_gains = gains;
    }

    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_custom_eq(app: AppHandle, state: State<'_, AppState>, gains: Vec<f32>) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1600);
    let en = is_en(&state.lang);
    let mut arr = [0.0_f32; 10];
    for (i, v) in gains.iter().take(10).enumerate() {
        arr[i] = if v.is_finite() { v.clamp(-6.0, 6.0) } else { 0.0 };
    }

    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    let slot = d.peq_active_slot.max(1);
    t.enforce_peq_cooldown();
    let _ = t.send_race_and_collect(&cmd_set_peq_group_idx(slot), RACE_MMI_SET_ENUM, 200);
    let peq_pkt = cmd_set_realtime_peq(&arr);
    send_write_verified(&mut t, &mut d, &peq_pkt, RACE_DSP_REALTIME_PEQ, 900, "自定义 10 段 EQ 写入", "Custom 10-band EQ upload", en)?;
    d.eq_preset_id = 101;
    d.eq_gains = arr;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_hires_audio(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 5000);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    // Switching Hi-Res restarts the audio link; never auto-retry across links.
    send_write_once(&mut t, &mut d, &cmd_set_hires(enabled), RACE_SET_HIRES_AUDIO, 300, "Hi-Res Audio 切换", "Hi-Res Audio toggle", en)?;
    d.hi_res_audio = enabled;
    if enabled {
        d.spatial_3d_on = false;
        d.low_vol_eq = false;
        d.personi_fi_on = false;
        d.lr_balance_on = false;
    }
    state.need_full_resync.store(true, Ordering::Relaxed);
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_spatial_3d(app: AppHandle, state: State<'_, AppState>, enabled: bool, mode: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let clamped = mode.clamp(1, 3);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_spatial_3d(enabled, clamped), RACE_SET_3D_SPATIAL, 260, "Spatial 3D 空间音频", "Spatial 3D audio", en)?;
    d.spatial_3d_on = enabled;
    d.spatial_3d_mode = clamped;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_low_vol_eq(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_low_vol_eq(enabled), RACE_SET_LOW_VOL_EQ, 260, "低音量补偿 EQ", "Low-Volume EQ", en)?;
    d.low_vol_eq = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_personi_fi(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_personi_fi(enabled), RACE_SET_PERSONIFI, 260, "PersoniFi 听力增强", "PersoniFi", en)?;
    d.personi_fi_on = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_smart_talk(app: AppHandle, state: State<'_, AppState>, enabled: bool, sec: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_smart_talk(enabled, sec), RACE_SET_SMART_TALK, 260, "Smart Talk 智能通话", "Smart Talk", en)?;
    d.smart_talk_on = enabled;
    d.smart_talk_sec = sec;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_lr_balance(app: AppHandle, state: State<'_, AppState>, enabled: bool, level: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let clamped = level.clamp(84, 116);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_lr_balance(enabled, clamped), RACE_SET_LR_BALANCE, 260, "左右声道平衡", "L/R Balance", en)?;
    d.lr_balance_on = enabled;
    d.lr_balance_level = clamped;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_auto_power_off(app: AppHandle, state: State<'_, AppState>, enabled: bool, minutes: u16) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_auto_power_off(enabled, minutes), RACE_SET_MMI_COMMON_CFG, 260, "自动关机设置", "Auto Power Off", en)?;
    d.auto_power_off_on = enabled;
    d.auto_power_off_min = minutes;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_auto_play_pause(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_auto_play_pause(enabled), RACE_SET_MMI_COMMON_CFG, 260, "佩戴自动播放/暂停", "Auto Play & Pause", en)?;
    d.auto_play_pause = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_max_vol_limiter(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_max_vol_limiter(enabled), RACE_SET_SAFE_SOUND, 260, "最大音量限制 (85dB)", "Max Volume Limiter", en)?;
    d.max_vol_limiter = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_smart_audio_video(app: AppHandle, state: State<'_, AppState>, mode: u8) -> Result<DeviceState, String> {
    // Switching Smart Audio & Video restarts the A2DP/2.4G audio stack; never auto-retry across links.
    pause_polling_for(&state.poll_pause_until, 5500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_once(&mut t, &mut d, &cmd_set_smart_audio_video(mode), RACE_SEND_KEY_EVENT, 380, "智能音视频模式", "Smart Audio & Video", en)?;
    d.smart_audio_video = mode.min(2);
    state.need_full_resync.store(true, Ordering::Relaxed);
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_silent_now(
    app: AppHandle,
    state: State<'_, AppState>,
    active: bool,
    delay_min: u16,
    duration_min: u16,
    ringtone: bool,
) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(
        &mut t,
        &mut d,
        &cmd_set_silent_now(active, delay_min, duration_min, ringtone),
        RACE_SET_SILENT_NOW,
        260,
        "SilentNow 纯静音模式",
        "SilentNow",
        en,
    )?;
    d.silent_now_on = active;
    d.silent_now_delay_min = delay_min;
    d.silent_now_duration_min = duration_min;
    d.silent_now_ringtone = ringtone;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_chat_optimizer(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    // Official SoundLevelOptimizerCard uses AudioLimiter (0x0050 / 0x0051)
    send_write_verified(&mut t, &mut d, &cmd_set_audio_limiter(enabled), RACE_SET_AUDIO_LIMITER, 260, "通话音量自动均衡", "Sound Level Optimizer", en)?;
    d.chat_optimizer_on = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_call_audio_profile(app: AppHandle, state: State<'_, AppState>, profile: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mode = if profile == 9 { 9 } else { 8 };
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_voice_eq_mode(mode), RACE_SET_MMI_COMMON_CFG, 260, "音频场景模式", "Audio Profile", en)?;
    d.call_audio_profile = mode;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_call_listen_eq(app: AppHandle, state: State<'_, AppState>, mode: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let clamped = mode.clamp(4, 7);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_voice_eq_mode(clamped), RACE_SET_MMI_COMMON_CFG, 260, "通话听筒人声设置", "Call Sound Setting", en)?;
    d.call_listen_eq = clamped;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_call_voice_eq(app: AppHandle, state: State<'_, AppState>, mode: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let clamped = mode.min(3);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_voice_eq_mode(clamped), RACE_SET_MMI_COMMON_CFG, 260, "通话麦克风音色", "Call Voice Setting", en)?;
    d.call_voice_eq = clamped;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_voice_prompt(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_voice_prompt(enabled), RACE_MMI_SET_ENUM, 260, "语音提示开关", "Voice Prompts", en)?;
    d.voice_prompt_on = enabled;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_voice_prompt_lang(app: AppHandle, state: State<'_, AppState>, idx: u8) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1500);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_voice_prompt_lang(idx), RACE_SET_MMI_COMMON_CFG, 260, "提示音语言切换", "Voice Prompt Language", en)?;
    d.voice_prompt_lang = idx;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_headset_gestures(
    app: AppHandle,
    state: State<'_, AppState>,
    left_anc_action: u8,
    left_double_talkthru: bool,
) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 2000);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    // Read-Modify-Write NVKey 0xF2D6 so custom Right Ear-cup gestures & state masks are preserved
    let existing_bytes: Option<Vec<u8>> = t
        .send_race_and_collect(&cmd_get_headset_gestures(), RACE_NVKEY_READ_V2, 320)
        .ok()
        .and_then(|(frames, _, _)| {
            frames
                .into_iter()
                .find(|f| f.race_id == RACE_NVKEY_READ_V2 && f.frame_type == RACE_RESPONSE)
                .and_then(|f| extract_gesture_nv_entries(&f.payload).map(|s| s.to_vec()))
        });
    let write_pkt = cmd_set_headset_gestures_rmw(
        existing_bytes.as_deref(),
        left_anc_action,
        left_double_talkthru,
    );
    send_write_once(
        &mut t,
        &mut d,
        &write_pkt,
        RACE_NVKEY_WRITE_V2,
        450,
        "耳罩触控配置写入",
        "Gesture mapping write",
        en,
    )?;
    send_write_once(
        &mut t,
        &mut d,
        &cmd_reload_gesture_nv(),
        RACE_RELOAD_NVKEY,
        300,
        "耳罩触控配置热重载",
        "Gesture mapping reload",
        en,
    )?;
    d.left_single_tap_anc = left_anc_action;
    d.left_double_tap_talkthru = left_double_talkthru;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_audio_source(app: AppHandle, state: State<'_, AppState>, source: String) -> Result<DeviceState, String> {
    if !matches!(source.as_str(), "dongle" | "bluetooth" | "aux") {
        let en = is_en(&state.lang);
        return Err(if en { "Invalid audio source".to_string() } else { "无效的音频来源".to_string() });
    }
    pause_polling_for(&state.poll_pause_until, 1800);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd_set_audio_source(&source), RACE_SET_AUDIO_SOURCE, 260, "音源切换", "Audio source switch", en)?;
    d.active_source = source;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn connect_bt_device(app: AppHandle, state: State<'_, AppState>, mac: String) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 2500);
    let en = is_en(&state.lang);
    let cmd = cmd_connect_bt_device(&mac).ok_or_else(|| {
        if en {
            "Invalid Bluetooth MAC address".to_string()
        } else {
            "蓝牙 MAC 地址格式无效".to_string()
        }
    })?;
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_verified(&mut t, &mut d, &cmd, RACE_CONNECT_BT_DEVICE, 320, "连接蓝牙设备", "Connect Bluetooth device", en)?;
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_focus_lock_24g(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 1200);
    state.focus_lock_24g.store(enabled, Ordering::Relaxed);
    let en = is_en(&state.lang);
    // Strict global lock order: transport -> device -> manual_color
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    d.focus_lock_24g = enabled;
    if enabled && d.connection_mode == "dongle" && d.active_source != "dongle" {
        if send_write_verified(&mut t, &mut d, &cmd_set_audio_source("dongle"), RACE_SET_AUDIO_SOURCE, 220, "锁定 2.4GHz 音源", "Lock 2.4GHz source", en).is_ok() {
            d.active_source = "dongle".to_string();
        }
    }
    let snap = emit_cmd_state(&app, &state, &t, &mut d, en, false);
    Ok(snap)
}

#[tauri::command(async)]
fn set_color_override(app: AppHandle, state: State<'_, AppState>, color: String) -> Result<DeviceState, String> {
    if !matches!(color.as_str(), "black" | "white" | "auto") {
        let en = is_en(&state.lang);
        return Err(if en { "Invalid color option".to_string() } else { "无效的配色选项".to_string() });
    }
    // Strict global lock order: transport -> device -> manual_color
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    let mut mc = state.manual_color.lock().map_err(|e| e.to_string())?;
    if color == "auto" {
        *mc = None;
        state.need_full_resync.store(true, Ordering::Relaxed);
    } else {
        *mc = Some(color.clone());
        d.color = color;
    }
    let snap = d.clone();
    state.state_seq.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit("akg://state", snap.clone());
    Ok(snap)
}

#[tauri::command(async)]
fn pair_bluetooth(state: State<'_, AppState>) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 2000);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    send_write_once(&mut t, &mut d, &cmd_pair_bt(), RACE_SEND_KEY_EVENT, 260, "进入蓝牙配对模式", "Enter Bluetooth pairing", en)?;
    Ok(d.clone())
}

#[tauri::command(async)]
fn power_off_headset(app: AppHandle, state: State<'_, AppState>) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 3000);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    // Destructive command: never retry or cross-link resend
    send_write_once(&mut t, &mut d, &cmd_shutdown_headset(), RACE_SEND_KEY_EVENT, 300, "远程关机", "Remote power off", en)?;
    t.bt.disconnect();
    t.active = ActiveLink::None;
    t.bt_probe_tick = 0;
    mark_offline_state(&mut t, &mut d);
    state.reset_was_connected.store(true, Ordering::Relaxed);
    state.state_seq.fetch_add(1, Ordering::SeqCst);
    let snap = d.clone();
    let _ = app.emit("akg://state", snap.clone());
    update_tray_tooltip(&app, &snap, en);
    update_tray_battery_icon(&app, &snap, &state.last_tray_icon_key, &state.tray_icon_gen);
    Ok(snap)
}

#[tauri::command(async)]
fn factory_reset_headset(app: AppHandle, state: State<'_, AppState>) -> Result<DeviceState, String> {
    pause_polling_for(&state.poll_pause_until, 4000);
    let en = is_en(&state.lang);
    let mut t = state.transport.lock().map_err(|e| e.to_string())?;
    let mut d = state.device.lock().map_err(|e| e.to_string())?;
    // Destructive command: never retry or cross-link resend
    send_write_once(&mut t, &mut d, &cmd_factory_reset_headset(), RACE_SEND_KEY_EVENT, 400, "恢复出厂设置", "Factory reset", en)?;
    t.bt.disconnect();
    t.active = ActiveLink::None;
    t.bt_probe_tick = 0;
    mark_offline_state(&mut t, &mut d);
    state.reset_was_connected.store(true, Ordering::Relaxed);
    state.state_seq.fetch_add(1, Ordering::SeqCst);
    let snap = d.clone();
    let _ = app.emit("akg://state", snap.clone());
    update_tray_tooltip(&app, &snap, en);
    update_tray_battery_icon(&app, &snap, &state.last_tray_icon_key, &state.tray_icon_gen);
    Ok(snap)
}

#[tauri::command]
fn open_main_console(app: AppHandle) {
    if let Some(f) = app.get_webview_window("flyout") {
        let _ = f.hide();
    }
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.show();
        let _ = m.unminimize();
        let _ = m.set_focus();
    }
}

#[tauri::command]
fn preview_connect_toast(app: AppHandle, state: State<'_, AppState>) {
    let snap = state.device.lock().ok().map(|d| d.clone());
    if let Some(d) = snap {
        show_connect_toast(&app, &d, &state.toast_gen);
    }
}

#[tauri::command]
fn get_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        autostart::is_enabled()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[tauri::command]
fn set_autostart_enabled(state: State<'_, AppState>, enabled: bool) -> Result<bool, String> {
    #[cfg(windows)]
    {
        autostart::set_enabled(enabled).map_err(|e| {
            state.logger.error("autostart", &format!("toggle={enabled} err={e}"));
            e
        })?;
        state.logger.info("autostart", &format!("enabled={enabled}"));
        Ok(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = state;
        let _ = enabled;
        Err("UNSUPPORTED_OS".to_string())
    }
}

#[tauri::command]
fn open_log_dir(state: State<'_, AppState>) -> Result<String, String> {
    let Some(dir) = state.logger.dir_path() else {
        return Err("LOG_DIR_UNAVAILABLE".to_string());
    };
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("OPEN_LOG_DIR_FAILED:{e}"))?;
    }
    Ok(state.logger.report_log_location())
}

#[tauri::command]
fn get_diagnostics_summary(state: State<'_, AppState>) -> Result<String, String> {
    let log_info = state.logger.info_snapshot();
    let d = state.device.lock().map_err(|e| e.to_string())?.clone();
    let lines = state.logger.recent_lines(25);
    let mode = &d.connection_mode;
    let bat = d
        .battery
        .map(|b| format!("{b}%"))
        .unwrap_or_else(|| "--".to_string());
    let link_label = if mode == "bluetooth" {
        "BT SPP (MAC redacted)"
    } else if d.sku.contains("0x20D8") {
        "USB 0x20D8"
    } else if d.sku.contains("0x20D9") {
        "USB 0x20D9 (Dongle)"
    } else {
        "none"
    };
    let recent = if lines.is_empty() {
        "(empty)".to_string()
    } else {
        lines.join("\n")
    };
    Ok(format!(
        "### AKG N9 Hybrid for Windows Diagnostics\n\
         - **App Version**: `v{}`\n\
         - **OS / Arch**: `{}` / `{}`\n\
         - **Connection**: `{mode}` ({link_label})\n\
         - **Headset FW / Dongle FW**: `{}` / `{}`\n\
         - **Battery**: `{bat}` · **Control RTT**: `{}ms`\n\
         - **Log File**: `{}` (writable={}, {} B)\n\
         \n```text\n{recent}\n```",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        d.firmware_headset,
        d.firmware_dongle,
        d.latency_ms,
        state.logger.report_log_location(),
        log_info.writable,
        log_info.file_size_bytes,
    ))
}

#[tauri::command]
fn get_log_info(state: State<'_, AppState>) -> app_log::LogInfo {
    state.logger.info_snapshot()
}

fn main() {
    #[cfg(windows)]
    let _single_instance_mutex = match acquire_single_instance_or_focus_existing() {
        Some(h) => h,
        None => return,
    };

    let transport = Arc::new(Mutex::new(AkgTransport::new()));
    let device = Arc::new(Mutex::new(DeviceState::default()));
    let focus_lock_24g = Arc::new(AtomicBool::new(false));
    let manual_color: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let poll_pause_until = Arc::new(Mutex::new(Instant::now()));
    let need_full_resync = Arc::new(AtomicBool::new(false));
    let reset_was_connected = Arc::new(AtomicBool::new(false));
    let state_seq = Arc::new(AtomicU64::new(0));
    let toast_gen = Arc::new(AtomicU64::new(0));
    let tray_icon_gen = Arc::new(AtomicU64::new(0));
    let last_tray_icon_key: Arc<Mutex<(Option<u8>, String)>> =
        Arc::new(Mutex::new((None, String::new())));
    let last_flyout_blur: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    let lang = Arc::new(Mutex::new("zh".to_string()));

    let start_minimized = autostart::has_minimized_arg(&std::env::args().collect::<Vec<_>>());
    let bg_transport = Arc::clone(&transport);
    let bg_device = Arc::clone(&device);
    let bg_focus = Arc::clone(&focus_lock_24g);
    let bg_color = Arc::clone(&manual_color);
    let bg_pause = Arc::clone(&poll_pause_until);
    let bg_resync = Arc::clone(&need_full_resync);
    let bg_reset_was = Arc::clone(&reset_was_connected);
    let bg_state_seq = Arc::clone(&state_seq);
    let bg_toast_gen = Arc::clone(&toast_gen);
    let bg_tray_gen = Arc::clone(&tray_icon_gen);
    let bg_tray_cache = Arc::clone(&last_tray_icon_key);
    let bg_lang = Arc::clone(&lang);
    let tray_blur = Arc::clone(&last_flyout_blur);
    let flyout_blur = Arc::clone(&last_flyout_blur);

    tauri::Builder::default()
        .setup(move |app| {
            let local_data = app.path().app_local_data_dir().ok();
            let logger = AppLogger::init(local_data);
            logger.info(
                "app",
                &format!(
                    "v{} started (os={} arch={} minimized={})",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    start_minimized
                ),
            );
            if let Ok(mut t) = transport.lock() {
                t.set_logger(logger.clone());
            }
            let bg_logger = logger.clone();
            app.manage(AppState {
                transport,
                device,
                logger,
                focus_lock_24g,
                manual_color,
                poll_pause_until,
                need_full_resync,
                reset_was_connected,
                state_seq,
                toast_gen,
                tray_icon_gen,
                last_tray_icon_key,
                lang,
            });
            let menu = build_tray_menu(app.handle(), false)?;

            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("AKG N9 Hybrid for Windows")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => open_main_console(app.clone()),
                    "flyout" => {
                        if let Some(f) = app.get_webview_window("flyout") {
                            let scale = f.scale_factor().unwrap_or(1.0);
                            position_bottom_right(&f, (360.0 * scale) as i32, (500.0 * scale) as i32, (58.0 * scale) as i32);
                            let _ = f.show();
                            let _ = f.set_focus();
                        }
                    }
                    "toast" => {
                        if let Some(st) = app.try_state::<AppState>() {
                            let snap = st.device.lock().ok().map(|d| d.clone());
                            if let Some(d) = snap {
                                show_connect_toast(app, &d, &st.toast_gen);
                            }
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(move |tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(f) = app.get_webview_window("flyout") {
                            let just_blurred = tray_blur
                                .lock()
                                .ok()
                                .and_then(|g| *g)
                                .map(|ts| ts.elapsed() < Duration::from_millis(250))
                                .unwrap_or(false);
                            if f.is_visible().unwrap_or(false) {
                                let _ = f.hide();
                            } else if !just_blurred {
                                let scale = f.scale_factor().unwrap_or(1.0);
                                position_bottom_right(&f, (360.0 * scale) as i32, (500.0 * scale) as i32, (58.0 * scale) as i32);
                                let _ = f.show();
                                let _ = f.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;

            if let Some(main_win) = app.get_webview_window("main") {
                if !start_minimized {
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
                let mw = main_win.clone();
                main_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = mw.hide();
                    }
                });
            }

            if let Some(flyout_win) = app.get_webview_window("flyout") {
                let fw = flyout_win.clone();
                flyout_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(false) = event {
                        if fw.is_visible().unwrap_or(false) {
                            if let Ok(mut g) = flyout_blur.lock() {
                                *g = Some(Instant::now());
                            }
                        }
                        let _ = fw.hide();
                    }
                });
            }

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut was_connected = false;
                let mut prev_logged_mode = String::from("none");
                let mut first_run = true;
                let mut consecutive_misses: u8 = 0;
                let mut poll_tick: u32 = 0;
                let mut last_auto_toast: Option<Instant> = None;
                let mut low_bat = LowBatteryTracker::new();

                loop {
                    let paused = bg_pause
                        .lock()
                        .map(|until| Instant::now() < *until)
                        .unwrap_or(false);
                    if paused && !first_run {
                        std::thread::sleep(Duration::from_millis(400));
                        continue;
                    }

                    let is_initial = first_run;
                    let (snapshot, seq) = {
                        let mut t = bg_transport.lock().unwrap_or_else(|e| e.into_inner());
                        let mut d = bg_device.lock().unwrap_or_else(|e| e.into_inner());
                        let mc = bg_color.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        d.focus_lock_24g = bg_focus.load(Ordering::Relaxed);
                        if bg_reset_was.swap(false, Ordering::Relaxed) {
                            was_connected = false;
                            consecutive_misses = 3;
                        }

                        if first_run {
                            poll_full_state(&mut t, &mut d, &mc, false);
                            first_run = false;
                            consecutive_misses = if d.headset_connected { 0 } else { 3 };
                        } else {
                            let prev_mode = d.connection_mode.clone();
                            let linked = t.probe_and_heartbeat(&mut d);
                            if linked {
                                consecutive_misses = 0;
                                d.headset_connected = true;
                                let force_resync = bg_resync.swap(false, Ordering::Relaxed)
                                    || t.take_pending_resync();
                                if !was_connected || force_resync || d.connection_mode != prev_mode {
                                    poll_full_state(&mut t, &mut d, &mc, true);
                                } else {
                                    if let Ok((frames, _, _)) = t.send_race_and_collect(
                                        &cmd_get_anc_status(),
                                        RACE_MMI_GET_ENUM,
                                        180,
                                    ) {
                                        for f in &frames {
                                            apply_frame(&mut d, f);
                                        }
                                    }
                                    if d.anc_mode == "ambient" {
                                        if let Ok((frames, _, _)) = t.send_race_and_collect(
                                            &cmd_get_aa_level(),
                                            RACE_MMI_GET_ENUM,
                                            180,
                                        ) {
                                            for f in &frames {
                                                apply_frame(&mut d, f);
                                            }
                                        }
                                    }
                                    // Always poll real-time active audio source (0x0055) every cycle
                                    let prev_source = d.active_source.clone();
                                    if let Ok((frames, _, _)) = t.send_race_and_collect(
                                        &cmd_get_audio_source(),
                                        RACE_GET_AUDIO_SOURCE,
                                        200,
                                    ) {
                                        for f in &frames {
                                            apply_frame(&mut d, f);
                                        }
                                        if d.connection_mode == "dongle"
                                            && d.focus_lock_24g
                                            && d.active_source != "dongle"
                                        {
                                            let _ = t.send_race_and_collect(
                                                &cmd_set_audio_source("dongle"),
                                                RACE_SET_AUDIO_SOURCE,
                                                220,
                                            );
                                            d.active_source = "dongle".to_string();
                                        }
                                    }
                                    // Refresh paired/connected BT device list (0x0066) every 3 cycles (~7.5s) or on source change
                                    poll_tick = poll_tick.wrapping_add(1);
                                    if poll_tick % 3 == 0 || d.active_source != prev_source {
                                        if let Ok((frames, _, _)) = t.send_race_and_collect(
                                            &cmd_get_paired_bt_list(),
                                            RACE_GET_PAIRED_BT_LIST,
                                            380,
                                        ) {
                                            for f in &frames {
                                                apply_frame(&mut d, f);
                                            }
                                        }
                                    }
                                }
                            } else {
                                // Hysteresis: require 3 consecutive missed heartbeats (~7.5s) before declaring offline
                                consecutive_misses = consecutive_misses.saturating_add(1);
                                if consecutive_misses >= 3 || !d.headset_connected {
                                    mark_offline_state(&mut t, &mut d);
                                }
                            }
                        }
                        let s = bg_state_seq.fetch_add(1, Ordering::SeqCst) + 1;
                        (d.clone(), s)
                    };

                    if bg_state_seq.load(Ordering::SeqCst) == seq {
                        update_tray_tooltip(&handle, &snapshot, is_en(&bg_lang));
                        update_tray_battery_icon(&handle, &snapshot, &bg_tray_cache, &bg_tray_gen);
                        let _ = handle.emit("akg://state", snapshot.clone());
                    }

                    if snapshot.connection_mode != prev_logged_mode {
                        bg_logger.info(
                            "link",
                            &format!(
                                "{} -> {} (hs_fw={} dg_fw={} bat={:?} rtt={}ms)",
                                prev_logged_mode,
                                snapshot.connection_mode,
                                snapshot.firmware_headset,
                                snapshot.firmware_dongle,
                                snapshot.battery,
                                snapshot.latency_ms
                            ),
                        );
                        prev_logged_mode = snapshot.connection_mode.clone();
                    }

                    // Show connection popup ONLY on a genuine offline -> online transition
                    // (never spam on initial launch when main console is already open, and enforce 30s cooldown).
                    if snapshot.headset_connected && !was_connected && !is_initial {
                        let cooldown_ok = last_auto_toast
                            .map(|prev| prev.elapsed() >= Duration::from_secs(30))
                            .unwrap_or(true);
                        if cooldown_ok {
                            last_auto_toast = Some(Instant::now());
                            show_connect_toast(&handle, &snapshot, &bg_toast_gen);
                        }
                    } else if snapshot.headset_connected {
                        if let Some(bat) = snapshot.battery {
                            if let Some(threshold) = low_bat.update(bat) {
                                bg_logger.warn(
                                    "battery",
                                    &format!("low battery alert triggered: bat={bat}% threshold={threshold}%"),
                                );
                                show_low_battery_toast(&handle, &snapshot, threshold, &bg_toast_gen);
                            }
                        }
                    }
                    was_connected = snapshot.headset_connected;

                    let sleep_ms = if snapshot.headset_connected { 2500 } else { 1000 };
                    std::thread::sleep(Duration::from_millis(sleep_ms));
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_device_state,
            set_language,
            set_anc_mode,
            set_anc_level,
            set_adaptive_anc,
            set_auto_compensation,
            set_voice_aware,
            set_eq_preset,
            set_custom_eq,
            set_hires_audio,
            set_spatial_3d,
            set_low_vol_eq,
            set_personi_fi,
            set_smart_talk,
            set_lr_balance,
            set_auto_power_off,
            set_auto_play_pause,
            set_max_vol_limiter,
            set_smart_audio_video,
            set_silent_now,
            set_chat_optimizer,
            set_call_audio_profile,
            set_call_listen_eq,
            set_call_voice_eq,
            set_voice_prompt,
            set_voice_prompt_lang,
            set_headset_gestures,
            set_audio_source,
            connect_bt_device,
            set_focus_lock_24g,
            set_color_override,
            pair_bluetooth,
            power_off_headset,
            factory_reset_headset,
            open_main_console,
            preview_connect_toast,
            get_autostart_enabled,
            set_autostart_enabled,
            open_log_dir,
            get_diagnostics_summary,
            get_log_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AKG N9 Hybrid for Windows");
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeLink {
        responses: Vec<Result<(Vec<RaceFrame>, Vec<u8>, u32), String>>,
        idx: usize,
    }

    impl RaceTransport for FakeLink {
        fn send_race_and_collect(
            &mut self,
            _race_cmd: &[u8],
            _target_race_id: u16,
            _timeout_ms: u64,
        ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
            let r = self
                .responses
                .get(self.idx)
                .cloned()
                .unwrap_or_else(|| Err("EXHAUSTED".to_string()));
            self.idx += 1;
            r
        }
    }

    #[test]
    fn test_ping_link_retries_once_and_updates_battery() {
        let mut fake = FakeLink {
            responses: vec![
                Ok((
                    vec![RaceFrame {
                        frame_type: RACE_RESPONSE,
                        race_id: RACE_TWS_GET_BATTERY,
                        payload: vec![0x00],
                    }],
                    vec![],
                    10,
                )),
                Ok((
                    vec![RaceFrame {
                        frame_type: RACE_INDICATION,
                        race_id: RACE_TWS_GET_BATTERY,
                        payload: vec![0x00, 0x00, 0x5A],
                    }],
                    vec![],
                    28,
                )),
            ],
            idx: 0,
        };
        let mut st = DeviceState::default();
        assert!(ping_link(&mut fake, &mut st, 200, 1));
        assert_eq!(st.battery, Some(90));
        assert_eq!(st.latency_ms, 28);
        assert_eq!(fake.idx, 2);
    }

    #[test]
    fn test_ping_link_returns_false_after_two_failures() {
        let mut fake = FakeLink {
            responses: vec![
                Err("HID_WRITE_FAILED".to_string()),
                Err("HID_READ_FAILED".to_string()),
            ],
            idx: 0,
        };
        let mut st = DeviceState::default();
        assert!(!ping_link(&mut fake, &mut st, 200, 1));
        assert_eq!(st.battery, None);
        assert_eq!(fake.idx, 2);
    }

    #[test]
    fn test_mark_offline_clears_transient_state() {
        let mut t = AkgTransport::new();
        let mut st = DeviceState::default();
        st.headset_connected = true;
        st.battery = Some(82);
        st.connection_mode = "bluetooth".to_string();
        st.color_auto = true;
        st.firmware_headset = "v3.9.0".to_string();
        st.paired_devices.push(ConnectedPeer {
            name: "Phone".to_string(),
            mac: "AA:BB:CC:11:22:33".to_string(),
            connected: true,
            active: true,
        });
        mark_offline_state(&mut t, &mut st);
        assert!(!st.headset_connected);
        assert_eq!(st.battery, None);
        assert_eq!(st.connection_mode, "none");
        assert!(!st.color_auto);
        assert!(st.paired_devices.is_empty());
        assert_eq!(st.firmware_headset, "--");
    }

    #[test]
    fn test_frame_matches_invalid_race_len_never_touches_hardware() {
        let mut t = AkgTransport::new();
        let err = t
            .send_race_and_collect_opts(&[], RACE_SEND_KEY_EVENT, 50, false)
            .unwrap_err();
        assert_eq!(err, "INVALID_RACE_LEN");
        assert_eq!(t.active, ActiveLink::None);
    }

    #[test]
    fn test_peq_cooldown_and_failover_timeout_math() {
        let base = Instant::now();
        let min_gap = Duration::from_millis(PEQ_MIN_WRITE_GAP_MS);
        assert_eq!(peq_cooldown_remaining(None, base, min_gap), Duration::ZERO);
        assert_eq!(
            peq_cooldown_remaining(Some(base), base + Duration::from_millis(80), min_gap),
            Duration::from_millis(220)
        );
        assert_eq!(
            peq_cooldown_remaining(Some(base), base + Duration::from_millis(350), min_gap),
            Duration::ZERO
        );
        assert_eq!(failover_timeout_ms(ActiveLink::Bluetooth, 260), 700);
        assert_eq!(failover_timeout_ms(ActiveLink::Bluetooth, 900), 900);
        assert_eq!(failover_timeout_ms(ActiveLink::Dongle, 220), 300);
    }

    #[test]
    fn test_low_battery_tracker_hysteresis() {
        let mut t = LowBatteryTracker::new();
        assert_eq!(t.update(80), None);
        assert_eq!(t.update(30), None);
        assert_eq!(t.update(20), Some(20));
        assert_eq!(t.update(20), None); // no spam on same reading
        assert_eq!(t.update(10), Some(10));
        assert_eq!(t.update(10), None);
        assert_eq!(t.update(20), None); // resets 10% flag, keeps 20% latched
        assert_eq!(t.update(10), Some(10));
        assert_eq!(t.update(30), None); // recovers >=30%, resets both
        assert_eq!(t.update(10), Some(10)); // jump 30%->10% fires 10% once (not double 20%+10%)
        assert_eq!(t.update(20), None);
    }
}
