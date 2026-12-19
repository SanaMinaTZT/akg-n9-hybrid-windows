use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const RACE_CHANNEL: u8 = 0x05;
pub const RACE_CMD_NEED_RESP: u8 = 0x5A;
pub const RACE_RESPONSE: u8 = 0x5B;
pub const RACE_INDICATION: u8 = 0x5D;

// Verified Airoha AB1585 / Harman RACE IDs for AKG N9 Hybrid (PID 0x20D9 2.4GHz Dongle / 0x20D8 USB-C)
pub const RACE_GET_COLOR_INDEX: u16 = 0x000E;     // 14: MID / Color index (0x5D indication)
pub const RACE_SET_3D_SPATIAL: u16 = 0x0012;      // 18
pub const RACE_GET_3D_SPATIAL: u16 = 0x0013;      // 19
pub const RACE_GET_SAFE_SOUND: u16 = 0x0014;      // 20: Max Volume Limiter (85dB) get
pub const RACE_SET_SAFE_SOUND: u16 = 0x0015;      // 21: Max Volume Limiter (85dB) set
pub const RACE_SET_LR_BALANCE: u16 = 0x0036;      // 54
pub const RACE_GET_LR_BALANCE: u16 = 0x0037;      // 55
pub const RACE_SET_AUDIO_LIMITER: u16 = 0x0050;   // 80: Call Sound Level Optimizer set (AudioLimiter)
pub const RACE_GET_AUDIO_LIMITER: u16 = 0x0051;   // 81: Call Sound Level Optimizer get (AudioLimiter)
#[cfg(test)]
pub const RACE_SET_CHAT_OPTIMIZER: u16 = 0x0052;  // 82: Legacy Chat Optimizer set
pub const RACE_GET_CHAT_OPTIMIZER: u16 = 0x0053;  // 83: Legacy Chat Optimizer get
pub const RACE_SET_AUDIO_SOURCE: u16 = 0x0054;    // 84
pub const RACE_GET_AUDIO_SOURCE: u16 = 0x0055;    // 85
pub const RACE_CONNECT_BT_DEVICE: u16 = 0x0056;   // 86: Connect paired BT device by MAC
pub const RACE_GET_LOW_VOL_EQ: u16 = 0x0058;      // 88
pub const RACE_SET_LOW_VOL_EQ: u16 = 0x0059;      // 89
pub const RACE_GET_SMART_TALK: u16 = 0x0060;      // 96
pub const RACE_SET_SMART_TALK: u16 = 0x0061;      // 97
pub const RACE_GET_PERSONIFI: u16 = 0x0062;       // 98
pub const RACE_SET_PERSONIFI: u16 = 0x0063;       // 99
pub const RACE_GET_MIC_GAIN: u16 = 0x0064;        // 100
#[cfg(test)]
pub const RACE_SET_MIC_GAIN: u16 = 0x0065;        // 101
pub const RACE_GET_PAIRED_BT_LIST: u16 = 0x0066;  // 102: Paired & connected BT devices list
pub const RACE_GET_SILENT_NOW: u16 = 0x0068;      // 104
pub const RACE_SET_SILENT_NOW: u16 = 0x0069;      // 105
pub const RACE_GET_HIRES_AUDIO: u16 = 0x0075;     // 117
pub const RACE_SET_HIRES_AUDIO: u16 = 0x0076;     // 118
pub const RACE_MMI_SET_ENUM: u16 = 0x0900;        // 2304 (mod=0 PEQ, mod=1 VoicePrompt)
pub const RACE_MMI_GET_ENUM: u16 = 0x0901;        // 2305 (mod=0 PEQ, mod=1 VP, mod=5 ANC, mod=6 SmartAV, mod=7 AA)
pub const RACE_NVKEY_READFULLKEY: u16 = 0x0A00;   // 2560 (0xF2F0 = Wear detection IR)
pub const RACE_NVKEY_READ_V2: u16 = 0x0A0C;       // 2572 (0xF2D6 = Headset gestures)
pub const RACE_NVKEY_WRITE_V2: u16 = 0x0A0D;      // 2573 (0xF2D6 = Write headset gestures)
pub const RACE_RELOAD_NVKEY: u16 = 0x0A09;        // 2569 (Reload NVKey to RAM)
pub const RACE_TWS_GET_BATTERY: u16 = 0x0CD6;     // 3286
pub const RACE_DSP_REALTIME_PEQ: u16 = 0x0E03;    // 3587
pub const RACE_DSP_ANC_CTRL: u16 = 0x0E06;        // 3590
pub const RACE_DSP_ANC_AUTO_COMP_SET: u16 = 0x0E13; // 3603
pub const RACE_DSP_ANC_GAIN_CTRL: u16 = 0x0E17;   // 3607: EnvironmentDetection (Adaptive ANC on N9)
pub const RACE_DSP_FULL_ADAPTIVE_ANC: u16 = 0x0E26; // 3622: Used by N9 to read AutoComp status
pub const RACE_SEND_KEY_EVENT: u16 = 0x1101;      // 4353: SmartAV, BT Pair, PowerOff, FactoryReset
pub const RACE_FOTA_GET_VERSION: u16 = 0x1C07;    // 7175: Headset FW version string (0x5D)
pub const RACE_SET_MMI_COMMON_CFG: u16 = 0x2C82;  // 11394 (mod=1 APO, mod=6/7 VA, mod=9 VPLang, mod=19 CallEQ)
pub const RACE_GET_MMI_COMMON_CFG: u16 = 0x2C83;  // 11395
#[allow(dead_code)]
pub const RACE_DONGLE_LINK_IND: u16 = 0x2CB1;

// Official AKG N9 Hybrid 10-band PEQ frequencies (Hz), Q = 1.0 (from standard_preset_eq.json)
pub const AKG_N9_EQ_FREQS: [f64; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone)]
pub struct RaceFrame {
    pub frame_type: u8,
    pub race_id: u16,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedPeer {
    pub name: String,
    pub mac: String,
    pub connected: bool,
    pub active: bool,
}

/// Dynamic firmware feature probe flags so older/newer N9 firmware versions degrade gracefully.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareCapabilities {
    pub hi_res: bool,
    pub adaptive_anc: bool,
    pub auto_comp: bool,
    pub auto_play_pause: bool,
    pub max_vol_limiter: bool,
    pub smart_audio_video: bool,
    pub silent_now: bool,
    pub call_settings: bool,
    pub voice_prompts: bool,
    pub personi_fi: bool,
    pub gestures: bool,
}

impl Default for FirmwareCapabilities {
    fn default() -> Self {
        Self {
            hi_res: true,
            adaptive_anc: true,
            auto_comp: true,
            auto_play_pause: true,
            max_vol_limiter: true,
            smart_audio_video: true,
            silent_now: true,
            call_settings: true,
            voice_prompts: true,
            personi_fi: true,
            gestures: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceState {
    pub dongle_present: bool,
    pub headset_connected: bool,
    pub connection_mode: String,  // "dongle" | "bluetooth" | "none"
    pub model_name: String,
    pub sku: String,              // "20D8 (Global)" | "20D9 (CN)" | "--"
    pub firmware_dongle: String,  // e.g. "0.3.4"
    pub firmware_headset: String, // e.g. "v3.9.0"
    pub color: String,            // "black" | "white"
    pub color_auto: bool,
    pub battery: Option<u8>, // 0..100
    // Ambient Sound Control
    pub anc_mode: String, // "anc" | "ambient" | "talkthru" | "off"
    pub anc_level: u8,    // 1..7
    pub adaptive_anc: bool,
    pub auto_compensation: bool,
    pub voice_aware_on: bool,
    pub voice_aware_level: u8, // 1=Low, 2=Med, 3=High
    // Audio & EQ
    pub eq_preset_id: i32, // 7=Studio, 3=Bass, 6=Club, 9=ExtremeBass, 2=Vocal, 1=Jazz, 101=Custom, -1=Off
    pub eq_gains: [f32; 10],
    pub peq_active_slot: u8, // Dynamic firmware PEQ slot (usually 1)
    pub hi_res_audio: bool,
    pub spatial_3d_on: bool,
    pub spatial_3d_mode: u8, // Official Spatial3DInfo: 1=Music, 2=Movie, 3=Game
    pub low_vol_eq: bool,
    pub personi_fi_on: bool,
    // Smart Playback & Protection
    pub smart_talk_on: bool,
    pub smart_talk_sec: u8, // 5, 15, 20
    pub lr_balance_on: bool,
    pub lr_balance_level: u8, // Official LeftRightBalanceCard: 84..116, 100=center (-16..+16)
    pub auto_power_off_on: bool,
    pub auto_power_off_min: u16, // 15, 30, 60, 120
    pub auto_play_pause: bool,   // Wear detection (IR)
    pub max_vol_limiter: bool,   // 85dB Safe Sound limiter
    pub smart_audio_video: u8,   // 0=Normal, 1=Audio, 2=Video
    // SilentNow
    pub silent_now_on: bool,
    pub silent_now_delay_min: u16,
    pub silent_now_duration_min: u16,
    pub silent_now_ringtone: bool,
    // Call / Chat Settings
    pub chat_optimizer_on: bool, // Sound Level Optimizer (AudioLimiter 0x0051/0x0050)
    pub call_audio_profile: u8,  // 8=Entertainment/Music, 9=Call
    pub call_listen_eq: u8,      // 4=Off, 5=Natural, 6=Treble+, 7=Bass+
    pub call_voice_eq: u8,       // 0=Off, 1=Natural, 2=Powerful, 3=Bright
    pub mic_gain_level: u8,      // 0..10 (retained for API compat)
    // Voice Prompts & Gestures
    pub voice_prompt_on: bool,
    pub voice_prompt_lang: u8,       // 0=EN, 1=ZH, ...
    pub left_single_tap_anc: u8,     // 11=ANC+AA, 9=ANC+AA+Off, 12=ANC+Off, 13=AA+Off
    pub left_double_tap_talkthru: bool,
    // Sources
    pub active_source: String, // "dongle" | "bluetooth" | "aux"
    pub aux_available: bool,
    pub focus_lock_24g: bool,
    pub paired_devices: Vec<ConnectedPeer>,
    pub latency_ms: u32,
    pub capabilities: FirmwareCapabilities,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            dongle_present: false,
            headset_connected: false,
            connection_mode: "none".to_string(),
            model_name: "AKG N9 Hybrid".to_string(),
            sku: "--".to_string(),
            firmware_dongle: "--".to_string(),
            firmware_headset: "--".to_string(),
            color: "black".to_string(),
            color_auto: false,
            battery: None,
            anc_mode: "anc".to_string(),
            anc_level: 7,
            adaptive_anc: false,
            auto_compensation: false,
            voice_aware_on: false,
            voice_aware_level: 2,
            eq_preset_id: 7,
            eq_gains: preset_gains_for_category(7),
            peq_active_slot: 1,
            hi_res_audio: true,
            spatial_3d_on: false,
            spatial_3d_mode: 1, // Music
            low_vol_eq: false,
            personi_fi_on: false,
            smart_talk_on: false,
            smart_talk_sec: 5,
            lr_balance_on: false,
            lr_balance_level: 100,
            auto_power_off_on: false,
            auto_power_off_min: 30,
            auto_play_pause: true,
            max_vol_limiter: false,
            smart_audio_video: 0,
            silent_now_on: false,
            silent_now_delay_min: 0,
            silent_now_duration_min: 30,
            silent_now_ringtone: true,
            chat_optimizer_on: false,
            call_audio_profile: 8,
            call_listen_eq: 5,
            call_voice_eq: 1,
            mic_gain_level: 0,
            voice_prompt_on: true,
            voice_prompt_lang: 0,
            left_single_tap_anc: 11,
            left_double_tap_talkthru: true,
            active_source: "dongle".to_string(),
            aux_available: false,
            focus_lock_24g: false,
            paired_devices: Vec::new(),
            latency_ms: 15,
            capabilities: FirmwareCapabilities::default(),
        }
    }
}

/// Official AKG N9 Hybrid 10-band preset gains (dB) extracted from `standard_preset_eq.json`
pub fn preset_gains_for_category(category_id: i32) -> [f32; 10] {
    match category_id {
        7 => [-2.0, -1.0, -1.0, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], // STUDIO
        1 => [4.0, 3.0, 1.0, 2.5, -1.5, -1.5, 0.0, 1.0, 3.0, 4.0],   // JAZZ
        3 => [4.0, 4.0, 3.0, 2.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0],     // BASS
        6 => [2.0, 1.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.0],     // CLUB
        2 => [-1.5, -3.0, -3.0, 1.0, 3.5, 3.5, 3.0, 1.5, 0.0, -1.5], // VOCAL
        9 => [4.0, 4.5, 4.5, 3.5, -1.0, 0.0, 0.0, 2.0, 2.0, 0.0],    // EXTREME BASS
        _ => [0.0; 10], // OFF / Flat
    }
}

pub fn build_race_cmd(race_id: u16, payload: &[u8]) -> Vec<u8> {
    assert!(
        payload.len() <= u16::MAX as usize - 2,
        "RACE payload exceeds u16 length"
    );
    let body_len = (2 + payload.len()) as u16;
    let mut pkt = Vec::with_capacity(6 + payload.len());
    pkt.push(RACE_CHANNEL);
    pkt.push(RACE_CMD_NEED_RESP);
    pkt.push((body_len & 0xFF) as u8);
    pkt.push(((body_len >> 8) & 0xFF) as u8);
    pkt.push((race_id & 0xFF) as u8);
    pkt.push(((race_id >> 8) & 0xFF) as u8);
    pkt.extend_from_slice(payload);
    pkt
}

/// Result of a single non-blocking or bounded transport read attempt.
pub enum ReadChunk {
    Data(usize),
    Idle,
    Err(&'static str),
}

pub fn is_final_race_frame(target_race_id: u16, frame: &RaceFrame) -> bool {
    if target_race_id == RACE_TWS_GET_BATTERY
        || target_race_id == RACE_GET_COLOR_INDEX
        || target_race_id == RACE_FOTA_GET_VERSION
    {
        frame.frame_type == RACE_INDICATION
    } else if target_race_id == RACE_GET_AUDIO_SOURCE {
        frame.frame_type == RACE_RESPONSE || frame.frame_type == RACE_INDICATION
    } else {
        frame.frame_type == RACE_RESPONSE
    }
}

/// Verify a received RACE frame matches the outgoing command's module/sub-command ID
/// for multiplexed opcodes (`0x0900`, `0x0901`, `0x2C82`, `0x2C83`, `0x1101`).
pub fn frame_matches_cmd(race_cmd: &[u8], target_race_id: u16, frame: &RaceFrame) -> bool {
    if frame.race_id != target_race_id {
        return false;
    }
    let Some(&sub) = race_cmd.get(6) else {
        return true;
    };
    match target_race_id {
        RACE_MMI_SET_ENUM | RACE_MMI_GET_ENUM => frame.payload.first() == Some(&sub),
        RACE_SET_MMI_COMMON_CFG | RACE_GET_MMI_COMMON_CFG | RACE_SEND_KEY_EVENT => {
            frame.payload.get(1) == Some(&sub)
        }
        _ => true,
    }
}

/// Shared RACE response collector used by both 2.4GHz USB HID and Windows Bluetooth RFCOMM.
pub fn collect_race_response<F>(
    race_cmd: &[u8],
    target_race_id: u16,
    timeout_ms: u64,
    start: std::time::Instant,
    mut read_chunk: F,
) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String>
where
    F: FnMut(std::time::Duration, &mut [u8]) -> ReadChunk,
{
    let mut raw_stream = Vec::new();
    let mut frames = Vec::new();
    let mut consumed = 0usize;
    let mut latency_ms = 0u32;
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    let mut buf = [0u8; 512];

    while std::time::Instant::now() < deadline {
        let rem = deadline.saturating_duration_since(std::time::Instant::now());
        match read_chunk(rem, &mut buf) {
            ReadChunk::Err(code) => return Err(code.to_string()),
            ReadChunk::Idle => continue,
            ReadChunk::Data(n) => {
                raw_stream.extend_from_slice(&buf[..n]);
                let (new_frames, next_offset) =
                    parse_race_frames_with_offset(&raw_stream[consumed..]);
                consumed += next_offset;
                if !new_frames.is_empty() {
                    frames.extend(new_frames);
                    for f in &frames {
                        if frame_matches_cmd(race_cmd, target_race_id, f) {
                            if latency_ms == 0 {
                                latency_ms = start.elapsed().as_millis() as u32;
                            }
                            if is_final_race_frame(target_race_id, f) {
                                return Ok((frames, raw_stream, latency_ms));
                            }
                        }
                    }
                }
            }
        }
    }

    if latency_ms == 0 {
        latency_ms = start.elapsed().as_millis() as u32;
    }
    Ok((frames, raw_stream, latency_ms))
}

/// Extract complete RACE frames (`05 5B ...` or `05 5D ...`) and stop cleanly before any
/// incomplete trailing frame so payload bytes cannot produce false sync frames.
pub fn parse_race_frames_with_offset(buf: &[u8]) -> (Vec<RaceFrame>, usize) {
    let mut frames = Vec::new();
    let mut i = 0;
    while i + 6 <= buf.len() {
        if buf[i] == RACE_CHANNEL && (buf[i + 1] == RACE_RESPONSE || buf[i + 1] == RACE_INDICATION)
        {
            let body_len = (buf[i + 2] as usize) | ((buf[i + 3] as usize) << 8);
            let total_len = 4 + body_len;
            if body_len >= 2 && body_len <= 1024 {
                if i + total_len > buf.len() {
                    // Wait for the remaining bytes of this frame instead of scanning inside its payload
                    return (frames, i);
                }
                let race_id = (buf[i + 4] as u16) | ((buf[i + 5] as u16) << 8);
                let payload = buf[i + 6..i + total_len].to_vec();
                frames.push(RaceFrame {
                    frame_type: buf[i + 1],
                    race_id,
                    payload,
                });
                i += total_len;
                continue;
            }
        }
        i += 1;
    }
    (frames, i)
}

/// Extract all complete RACE response/indication frames (`05 5B ...` or `05 5D ...`) from a byte stream.
#[cfg(test)]
pub fn parse_race_frames(buf: &[u8]) -> Vec<RaceFrame> {
    parse_race_frames_with_offset(buf).0
}

// --- Command Builders (All Verified Against Official AKG N9 APK + Live Hardware) ---

pub fn cmd_get_battery() -> Vec<u8> {
    build_race_cmd(RACE_TWS_GET_BATTERY, &[0x00])
}

pub fn cmd_get_color_index() -> Vec<u8> {
    build_race_cmd(RACE_GET_COLOR_INDEX, &[])
}

pub fn cmd_get_headset_fw() -> Vec<u8> {
    // RaceCmdFotaGetVersion (0x1C07), role=0 (Agent) -> 0x5D indication with ASCII FW string
    build_race_cmd(RACE_FOTA_GET_VERSION, &[0x00])
}

pub fn cmd_get_anc_status() -> Vec<u8> {
    build_race_cmd(RACE_MMI_GET_ENUM, &[0x05, 0x00])
}

pub fn cmd_get_aa_level() -> Vec<u8> {
    build_race_cmd(RACE_MMI_GET_ENUM, &[0x07, 0x00])
}

pub fn cmd_set_anc_off() -> Vec<u8> {
    build_race_cmd(RACE_DSP_ANC_CTRL, &[0x00, 0x0B])
}

pub fn cmd_set_anc_mode(mode: &str) -> Vec<u8> {
    match mode {
        "off" => cmd_set_anc_off(),
        "ambient" => build_race_cmd(RACE_DSP_ANC_CTRL, &[0x00, 0x0A, 0x0A, 0x04]),
        "talkthru" => build_race_cmd(RACE_DSP_ANC_CTRL, &[0x00, 0x0A, 0x09, 0x04]),
        _ => build_race_cmd(RACE_DSP_ANC_CTRL, &[0x00, 0x0A, 0x01, 0x00]),
    }
}

pub fn cmd_set_anc_level(level: u8) -> Vec<u8> {
    let clamped = level.clamp(1, 7) as u16;
    build_race_cmd(
        RACE_DSP_ANC_CTRL,
        &[0x00, 0x1E, (clamped & 0xFF) as u8, ((clamped >> 8) & 0xFF) as u8],
    )
}

pub fn cmd_get_auto_comp() -> Vec<u8> {
    build_race_cmd(RACE_DSP_FULL_ADAPTIVE_ANC, &[0x00, 0x0D, 0x00, 0x00])
}

pub fn cmd_set_auto_comp(enabled: bool) -> Vec<u8> {
    // On AKG N9 Hybrid (20D8 & 20D9), Auto Compensation polarity is INVERTED (0 = ON, 1 = OFF)
    build_race_cmd(RACE_DSP_ANC_AUTO_COMP_SET, &[0x05, u8::from(!enabled)])
}

pub fn cmd_get_adaptive_anc() -> Vec<u8> {
    build_race_cmd(RACE_DSP_ANC_GAIN_CTRL, &[0x03, 0x02])
}

pub fn cmd_set_adaptive_anc(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_DSP_ANC_GAIN_CTRL, &[0x03, u8::from(enabled)])
}

pub fn cmd_get_peq_index() -> Vec<u8> {
    build_race_cmd(RACE_MMI_GET_ENUM, &[0x00, 0x00])
}

pub fn cmd_set_peq_group_idx(airoha_idx: u8) -> Vec<u8> {
    build_race_cmd(RACE_MMI_SET_ENUM, &[0x00, 0x00, airoha_idx])
}

fn pack_airoha_i32(val: i32, out: &mut Vec<u8>) {
    let masked = (val as u32) & 0xFFFF_FF00;
    let hi = ((masked >> 16) & 0xFFFF) as u16;
    let lo = (masked & 0xFFFF) as u16;
    out.extend_from_slice(&hi.to_le_bytes());
    out.extend_from_slice(&lo.to_le_bytes());
}

fn float_to_q(val: f64, q_bits: u32, min_f: f64, max_f: f64) -> i32 {
    let clamped = val.clamp(min_f, max_f);
    let scale = (1u64 << q_bits) as f64;
    let raw = (clamped * scale).round();
    raw.clamp(i32::MIN as f64, (i32::MAX - 255) as f64) as i32
}

fn rbj_peaking_biquad(freq: f64, gain_db: f64, q: f64, fs: f64) -> (f64, f64, f64, f64, f64) {
    let a_amp = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * freq / fs;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q);

    let a0 = 1.0 + alpha / a_amp;
    let b0 = (1.0 + alpha * a_amp) / a0;
    let b1 = (-2.0 * cos_w0) / a0;
    let b2 = (1.0 - alpha * a_amp) / a0;
    let a1 = (-2.0 * cos_w0) / a0;
    let a2 = (1.0 - alpha / a_amp) / a0;
    (b0, b1, b2, a1, a2)
}

fn compute_peak_boost_db(bands: &[(f64, f64)], fs: f64) -> f64 {
    let biquads: Vec<(f64, f64, f64, f64, f64)> = bands
        .iter()
        .filter(|(f, _)| *f < fs * 0.45)
        .map(|&(f, g)| rbj_peaking_biquad(f, g, 1.0, fs))
        .collect();

    let mut max_db = 0.0_f64;
    let steps = 64;
    let log_min = 20.0_f64.ln();
    let log_max = (fs * 0.45).min(20000.0).ln();
    for s in 0..=steps {
        let freq = (log_min + (log_max - log_min) * (s as f64 / steps as f64)).exp();
        let w = 2.0 * PI * freq / fs;
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let mut mag_sq_total = 1.0_f64;
        for &(b0, b1, b2, a1, a2) in &biquads {
            let num_re = b0 + b1 * cos_w + b2 * cos_2w;
            let num_im = -(b1 * sin_w + b2 * sin_2w);
            let den_re = 1.0 + a1 * cos_w + a2 * cos_2w;
            let den_im = -(a1 * sin_w + a2 * sin_2w);
            let den_sq = (den_re * den_re + den_im * den_im).max(1e-18);
            mag_sq_total *= (num_re * num_re + num_im * num_im) / den_sq;
        }
        let db = 10.0 * mag_sq_total.max(1e-12).log10();
        if db > max_db {
            max_db = db;
        }
    }
    max_db
}

pub fn cmd_set_realtime_peq(gains_db: &[f32; 10]) -> Vec<u8> {
    let mut active_bands: Vec<(f64, f64)> = AKG_N9_EQ_FREQS
        .iter()
        .zip(gains_db.iter())
        .filter(|(_, &g)| g.is_finite() && g.abs() >= 0.05)
        .map(|(&f, &g)| {
            let safe = if g.is_finite() { g as f64 } else { 0.0 };
            (f, safe.clamp(-12.0, 12.0))
        })
        .collect();

    if active_bands.is_empty() {
        active_bands.push((1000.0, 0.0));
    }

    let peak_boost_db = compute_peak_boost_db(&active_bands, 48000.0);
    let master_attenuation_db = -peak_boost_db.clamp(0.0, 12.0);
    let master_gain_lin = 10.0_f64.powf(master_attenuation_db / 20.0);

    const RATES: [(u16, f64); 4] = [
        (1, 44100.0),
        (2, 48000.0),
        (5, 88200.0),
        (6, 96000.0),
    ];

    let mut payload = Vec::with_capacity(5 + RATES.len() * (10 + active_bands.len() * 20));
    payload.push(0x00);
    payload.extend_from_slice(&(RATES.len() as u16).to_le_bytes());
    payload.extend_from_slice(&[0x00, 0x00]);

    for &(rate_id, fs) in &RATES {
        let mut rate_bands = Vec::new();
        for &(freq, gain_db) in &active_bands {
            if freq < fs * 0.45 {
                rate_bands.push((freq, gain_db));
            }
        }
        if rate_bands.is_empty() {
            rate_bands.push((1000.0, 0.0));
        }

        let num_biquads = rate_bands.len() as u16;
        let param_count: u16 = 1 + num_biquads * 10 + 2;

        payload.extend_from_slice(&rate_id.to_le_bytes());
        payload.extend_from_slice(&param_count.to_le_bytes());
        payload.extend_from_slice(&num_biquads.to_le_bytes());

        let mut total_rescale = master_gain_lin;

        for (idx, &(freq, gain_db)) in rate_bands.iter().enumerate() {
            let (mut b0, mut b1, mut b2, a1, a2) = rbj_peaking_biquad(freq, gain_db, 1.0, fs);
            let norm = b0
                .abs()
                .max(b1.abs() / 1.995)
                .max(b2.abs() / 0.995)
                .max(1.0);
            b0 /= norm;
            b1 /= norm;
            b2 /= norm;
            total_rescale *= norm;

            if idx == 0 {
                let s0 = 0.840336_f64;
                b0 *= s0;
                b1 *= s0;
                b2 *= s0;
                total_rescale /= s0;
            }

            pack_airoha_i32(float_to_q(b0, 31, -0.999999, 0.9999998), &mut payload);
            pack_airoha_i32(float_to_q(b1, 30, -1.999999, 1.999999), &mut payload);
            pack_airoha_i32(float_to_q(b2, 31, -0.999999, 0.9999998), &mut payload);
            pack_airoha_i32(float_to_q(a1, 30, -1.999999, 1.999999), &mut payload);
            pack_airoha_i32(float_to_q(a2, 31, -0.999999, 0.9999998), &mut payload);
        }

        pack_airoha_i32(float_to_q(total_rescale, 26, 0.01, 31.99), &mut payload);
    }

    build_race_cmd(RACE_DSP_REALTIME_PEQ, &payload)
}

pub fn cmd_get_hires() -> Vec<u8> {
    build_race_cmd(RACE_GET_HIRES_AUDIO, &[])
}
pub fn cmd_set_hires(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_HIRES_AUDIO, &[u8::from(enabled)])
}

pub fn cmd_get_spatial_3d() -> Vec<u8> {
    build_race_cmd(RACE_GET_3D_SPATIAL, &[])
}
pub fn cmd_set_spatial_3d(enabled: bool, mode: u8) -> Vec<u8> {
    // Official Spatial3DInfo: 1=Music, 2=Movie, 3=Game
    build_race_cmd(RACE_SET_3D_SPATIAL, &[u8::from(enabled), mode.clamp(1, 3)])
}

pub fn cmd_get_low_vol_eq() -> Vec<u8> {
    build_race_cmd(RACE_GET_LOW_VOL_EQ, &[])
}
pub fn cmd_set_low_vol_eq(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_LOW_VOL_EQ, &[u8::from(enabled)])
}

pub fn cmd_get_personi_fi() -> Vec<u8> {
    build_race_cmd(RACE_GET_PERSONIFI, &[])
}
pub fn cmd_set_personi_fi(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_PERSONIFI, &[u8::from(enabled), 0, 0, 0])
}

pub fn cmd_get_smart_talk() -> Vec<u8> {
    build_race_cmd(RACE_GET_SMART_TALK, &[])
}
pub fn cmd_set_smart_talk(enabled: bool, sec: u8) -> Vec<u8> {
    build_race_cmd(RACE_SET_SMART_TALK, &[u8::from(enabled), sec])
}

pub fn cmd_get_lr_balance() -> Vec<u8> {
    build_race_cmd(RACE_GET_LR_BALANCE, &[])
}
pub fn cmd_set_lr_balance(enabled: bool, level: u8) -> Vec<u8> {
    // Official LeftRightBalanceCard: -16..+16 -> 84..116 (100 = Center)
    build_race_cmd(RACE_SET_LR_BALANCE, &[u8::from(enabled), level.clamp(84, 116)])
}

pub fn cmd_get_voice_aware_state() -> Vec<u8> {
    build_race_cmd(RACE_GET_MMI_COMMON_CFG, &[0x07, 0x00])
}
pub fn cmd_set_voice_aware_state(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_MMI_COMMON_CFG, &[0x07, 0x00, u8::from(enabled)])
}

pub fn cmd_get_voice_aware_level() -> Vec<u8> {
    build_race_cmd(RACE_GET_MMI_COMMON_CFG, &[0x06, 0x00])
}
pub fn cmd_set_voice_aware_level(level: u8) -> Vec<u8> {
    let lvl = level.clamp(1, 3) as u16;
    build_race_cmd(
        RACE_SET_MMI_COMMON_CFG,
        &[0x06, 0x00, (lvl & 0xFF) as u8, ((lvl >> 8) & 0xFF) as u8],
    )
}

pub fn cmd_get_auto_power_off() -> Vec<u8> {
    build_race_cmd(RACE_GET_MMI_COMMON_CFG, &[0x01, 0x00])
}
pub fn cmd_set_auto_power_off(enabled: bool, minutes: u16) -> Vec<u8> {
    let sec = minutes.saturating_mul(60);
    build_race_cmd(
        RACE_SET_MMI_COMMON_CFG,
        &[
            0x01,
            0x00,
            u8::from(enabled),
            0x00,
            (sec & 0xFF) as u8,
            ((sec >> 8) & 0xFF) as u8,
        ],
    )
}

// --- New Official AKG N9 Features ---

pub fn cmd_get_auto_play_pause() -> Vec<u8> {
    // MmiStageGetInearEnableStatus (AB1568/AB158x): RACE_GET_MMI_COMMON_CFG (0x2C83) MODULE_ID=2
    build_race_cmd(RACE_GET_MMI_COMMON_CFG, &[0x02, 0x00])
}
pub fn cmd_set_auto_play_pause(enabled: bool) -> Vec<u8> {
    // MmiStageSetInearEnableStatus (AB1568/AB158x): RACE_SET_MMI_COMMON_CFG (0x2C82) MODULE_ID=2
    build_race_cmd(RACE_SET_MMI_COMMON_CFG, &[0x02, 0x00, u8::from(enabled)])
}

pub fn cmd_get_max_vol_limiter() -> Vec<u8> {
    build_race_cmd(RACE_GET_SAFE_SOUND, &[])
}
pub fn cmd_set_max_vol_limiter(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_SAFE_SOUND, &[u8::from(enabled)])
}

pub fn cmd_get_smart_audio_video() -> Vec<u8> {
    // MmiStage_SmartSwitchStatus_Get_param: 0x1101 [0xA9, 0x00]
    build_race_cmd(RACE_SEND_KEY_EVENT, &[0xA9, 0x00])
}
pub fn cmd_set_smart_audio_video(mode: u8) -> Vec<u8> {
    // MmiStage_SmartSwitchStatus_Set_param: 0x1101 [0xA8, 0x00, aac:u16LE, sbc:u16LE, lat:u32LE, lat2:u32LE]
    // Authoritative AKG N9 Hybrid (20D8/20D9) tuples from product_list.json:
    //   0 = Normal: [256, 46, 130, 230]
    //   1 = Audio:  [256, 53, 130, 230]
    //   2 = Video:  [197, 46, 100, 230]
    let (aac, sbc, lat, lat2): (u16, u16, u32, u32) = match mode {
        1 => (256, 53, 130, 230),
        2 => (197, 46, 100, 230),
        _ => (256, 46, 130, 230),
    };
    let mut payload = Vec::with_capacity(14);
    payload.extend_from_slice(&[0xA8, 0x00]);
    payload.extend_from_slice(&aac.to_le_bytes());
    payload.extend_from_slice(&sbc.to_le_bytes());
    payload.extend_from_slice(&lat.to_le_bytes());
    payload.extend_from_slice(&lat2.to_le_bytes());
    build_race_cmd(RACE_SEND_KEY_EVENT, &payload)
}

pub fn cmd_get_silent_now() -> Vec<u8> {
    build_race_cmd(RACE_GET_SILENT_NOW, &[])
}
pub fn cmd_set_silent_now(
    active: bool,
    delay_min: u16,
    duration_min: u16,
    ringtone: bool,
) -> Vec<u8> {
    // MmiStage_SetSilentNowStatus (0x0069): 10 bytes
    let sleep_on = u8::from(active);
    let wake_on = u8::from(active && duration_min > 0);
    let ring = u8::from(ringtone);
    build_race_cmd(
        RACE_SET_SILENT_NOW,
        &[
            u8::from(active),
            sleep_on,
            wake_on,
            ring,
            (delay_min & 0xFF) as u8,
            ((delay_min >> 8) & 0xFF) as u8,
            (duration_min & 0xFF) as u8,
            ((duration_min >> 8) & 0xFF) as u8,
            (delay_min & 0xFF) as u8,
            ((delay_min >> 8) & 0xFF) as u8,
        ],
    )
}

pub fn cmd_get_audio_limiter() -> Vec<u8> {
    build_race_cmd(RACE_GET_AUDIO_LIMITER, &[])
}
pub fn cmd_set_audio_limiter(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_AUDIO_LIMITER, &[u8::from(enabled)])
}
#[cfg(test)]
pub fn cmd_get_chat_optimizer() -> Vec<u8> {
    build_race_cmd(RACE_GET_CHAT_OPTIMIZER, &[])
}
#[cfg(test)]
pub fn cmd_set_chat_optimizer(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_SET_CHAT_OPTIMIZER, &[u8::from(enabled)])
}

pub fn cmd_get_voice_eq_mode() -> Vec<u8> {
    build_race_cmd(RACE_GET_MMI_COMMON_CFG, &[19, 0])
}
pub fn cmd_set_voice_eq_mode(mode: u8) -> Vec<u8> {
    // 0..3 = Mic/Voice EQ, 4..7 = Listen/Sound EQ, 8..9 = Music/Call Audio
    build_race_cmd(RACE_SET_MMI_COMMON_CFG, &[19, 0, mode])
}

#[cfg(test)]
pub fn cmd_get_mic_gain() -> Vec<u8> {
    build_race_cmd(RACE_GET_MIC_GAIN, &[])
}
#[cfg(test)]
pub fn cmd_set_mic_gain(level: u8) -> Vec<u8> {
    build_race_cmd(RACE_SET_MIC_GAIN, &[level.min(10)])
}

pub fn cmd_get_voice_prompt() -> Vec<u8> {
    build_race_cmd(RACE_MMI_GET_ENUM, &[0x01, 0x00])
}
pub fn cmd_set_voice_prompt(enabled: bool) -> Vec<u8> {
    build_race_cmd(RACE_MMI_SET_ENUM, &[0x01, 0x00, u8::from(enabled)])
}

pub fn cmd_get_voice_prompt_lang() -> Vec<u8> {
    build_race_cmd(RACE_GET_MMI_COMMON_CFG, &[0x09, 0x00])
}
pub fn cmd_set_voice_prompt_lang(idx: u8) -> Vec<u8> {
    build_race_cmd(RACE_SET_MMI_COMMON_CFG, &[0x09, 0x00, idx])
}

pub fn cmd_get_headset_gestures() -> Vec<u8> {
    // NVKey 0xF2D6 (-3370) via RACE_NVKEY_READ_V2 (0x0A0C)
    build_race_cmd(RACE_NVKEY_READ_V2, &[0xD6, 0xF2, 0x64, 0x00])
}

/// Extract raw 8-byte gesture entries from a `RACE_NVKEY_READ_V2 (0xF2D6)` response frame,
/// strictly honoring `nv_len` so trailing padding bytes are ignored.
pub fn extract_gesture_nv_entries(payload: &[u8]) -> Option<&[u8]> {
    if payload.len() < 5 || payload[0] != 0 || payload[1] != 0xD6 || payload[2] != 0xF2 {
        return None;
    }
    let nv_len = u16::from_le_bytes([payload[3], payload[4]]) as usize;
    let end = (5 + nv_len).min(payload.len());
    let usable = (end - 5) / 8 * 8;
    if usable < 8 {
        return None;
    }
    Some(&payload[5..5 + usable])
}

/// Build NVKey `0xF2D6` write packet using read-modify-write when existing entries are known,
/// preserving any custom Right Ear-cup gestures, extra entries, and `state0..3` masks verbatim.
pub fn cmd_set_headset_gestures_rmw(
    existing_entries: Option<&[u8]>,
    left_anc_action: u8,
    left_double_talkthru: bool,
) -> Vec<u8> {
    // 8-byte entry format: [keyType, keyID, keyEventL, keyEventH, state0..3]
    // Left keyID = 126 (0x7E), Right keyID = 130 (0x82)
    let anc_event: u16 = match left_anc_action {
        9 => (-4055i16) as u16,  // SWITCH_ANC_AND_AMBIENT_AWARE_AND_OFF (0xF029)
        12 => (-4057i16) as u16, // SWITCH_ANC_AND_OFF (0xF027)
        13 => (-4056i16) as u16, // SWITCH_AMBIENT_AWARE_AND_OFF (0xF028)
        _ => (-4058i16) as u16,  // SWITCH_AMBIENT_AWARE_AND_ANC (0xF026)
    };
    let mut payload = vec![0xD6, 0xF2]; // NVKey ID 0xF2D6
    let push_entry = |buf: &mut Vec<u8>, key_type: u8, key_id: u8, ev: u16, states: [u8; 4]| {
        buf.push(key_type);
        buf.push(key_id);
        buf.push((ev & 0xFF) as u8);
        buf.push(((ev >> 8) & 0xFF) as u8);
        buf.extend_from_slice(&states);
    };

    let mut left_single_states = [0u8; 4];
    let mut left_double_states = [0u8; 4];
    let mut preserved: Vec<[u8; 8]> = Vec::new();

    if let Some(raw) = existing_entries {
        for chunk in raw.chunks_exact(8) {
            let key_type = chunk[0];
            let key_id = chunk[1];
            let ev = u16::from_le_bytes([chunk[2], chunk[3]]);
            if key_id == 0x7E && key_type == 1 {
                left_single_states.copy_from_slice(&chunk[4..8]);
                continue;
            }
            if key_id == 0x7E && key_type == 2 && ev == 144 {
                left_double_states.copy_from_slice(&chunk[4..8]);
                continue;
            }
            let mut e = [0u8; 8];
            e.copy_from_slice(chunk);
            preserved.push(e);
        }
    }

    // Left Ear-cup entries
    push_entry(&mut payload, 1, 0x7E, anc_event, left_single_states);
    if left_double_talkthru {
        push_entry(&mut payload, 2, 0x7E, 144, left_double_states);
    }

    if !preserved.is_empty() {
        for e in preserved {
            payload.extend_from_slice(&e);
        }
    } else {
        // Fallback default Right Ear-cup entries when NVKey read failed
        let z = [0u8; 4];
        push_entry(&mut payload, 1, 0x82, 83, z); // Play
        push_entry(&mut payload, 1, 0x82, 85, z); // Pause
        push_entry(&mut payload, 2, 0x82, 90, z); // Next track
        push_entry(&mut payload, 3, 0x82, 91, z); // Previous track
        push_entry(&mut payload, 4, 0x82, 32, z); // Wake Voice Assistant
        push_entry(&mut payload, 1, 0x82, 35, z); // Interrupt VA
        push_entry(&mut payload, 4, 0x82, 35, z); // Interrupt VA
    }

    build_race_cmd(RACE_NVKEY_WRITE_V2, &payload)
}

#[cfg(test)]
pub fn cmd_set_headset_gestures(left_anc_action: u8, left_double_talkthru: bool) -> Vec<u8> {
    cmd_set_headset_gestures_rmw(None, left_anc_action, left_double_talkthru)
}

pub fn cmd_reload_gesture_nv() -> Vec<u8> {
    build_race_cmd(RACE_RELOAD_NVKEY, &[0xD6, 0xF2])
}

pub fn cmd_get_audio_source() -> Vec<u8> {
    build_race_cmd(RACE_GET_AUDIO_SOURCE, &[])
}
pub fn cmd_get_paired_bt_list() -> Vec<u8> {
    build_race_cmd(RACE_GET_PAIRED_BT_LIST, &[])
}
pub fn cmd_set_audio_source(source: &str) -> Vec<u8> {
    let code: u8 = match source {
        "bluetooth" => 0,
        "dongle" => 1,
        "aux" => 2,
        _ => 1,
    };
    build_race_cmd(RACE_SET_AUDIO_SOURCE, &[code])
}
pub fn cmd_connect_bt_device(mac: &str) -> Option<Vec<u8>> {
    // MmiStage_ConnectBtDevice (0x0056): strict 6-octet hex MAC reversed
    let parts: Vec<&str> = mac.split(':').collect();
    if parts.len() != 6 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for (i, part) in parts.iter().enumerate() {
        let p = part.trim();
        if p.len() != 2 || !p.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        bytes[i] = u8::from_str_radix(p, 16).ok()?;
    }
    let rev = [bytes[5], bytes[4], bytes[3], bytes[2], bytes[1], bytes[0]];
    Some(build_race_cmd(RACE_CONNECT_BT_DEVICE, &rev))
}

pub fn cmd_pair_bt() -> Vec<u8> {
    build_race_cmd(RACE_SEND_KEY_EVENT, &[0x02, 0x00])
}
pub fn cmd_shutdown_headset() -> Vec<u8> {
    build_race_cmd(RACE_SEND_KEY_EVENT, &[0x18, 0x00])
}
pub fn cmd_factory_reset_headset() -> Vec<u8> {
    // Headband AGENT factory reset keycode (-107 = 0x95)
    build_race_cmd(RACE_SEND_KEY_EVENT, &[0x95, 0x00])
}

// --- Frame Application into DeviceState ---

pub fn apply_frame(state: &mut DeviceState, frame: &RaceFrame) {
    let p = &frame.payload;
    match frame.race_id {
        RACE_TWS_GET_BATTERY => {
            if frame.frame_type == RACE_INDICATION && p.len() >= 3 && p[0] == 0 && p[2] <= 100 {
                state.battery = Some(p[2]);
                state.headset_connected = true;
            }
        }
        RACE_GET_COLOR_INDEX => {
            if frame.frame_type == RACE_INDICATION && p.len() >= 2 && p[0] == 0 {
                state.color_auto = true;
                state.color = match p[1] {
                    1 | 2 | 5 => "white".to_string(),
                    _ => "black".to_string(),
                };
            }
        }
        RACE_FOTA_GET_VERSION => {
            // Indication: [status=00, role=00, len, ascii_bytes...]
            if frame.frame_type == RACE_INDICATION && p.len() >= 4 && p[0] == 0 {
                let slen = (p[2] as usize).min(p.len() - 3);
                if slen > 0 {
                    if let Ok(ver) = std::str::from_utf8(&p[3..3 + slen]) {
                        let clean = ver.trim_matches('\0').trim();
                        if !clean.is_empty() {
                            state.firmware_headset = clean.to_string();
                        }
                    }
                }
            }
        }
        RACE_MMI_GET_ENUM => {
            if p.len() >= 4 && p[2] == 0 {
                let mod_id = (p[0] as u16) | ((p[1] as u16) << 8);
                match mod_id {
                    0 => {
                        if p[3] == 0 {
                            state.eq_preset_id = -1;
                            state.eq_gains = [0.0; 10];
                        } else {
                            state.peq_active_slot = p[3];
                            if state.eq_preset_id < 0 {
                                state.eq_preset_id = 7;
                                state.eq_gains = preset_gains_for_category(7);
                            }
                        }
                    }
                    1 => {
                        state.voice_prompt_on = p[3] != 0;
                        state.capabilities.voice_prompts = true;
                    }
                    5 => {
                        state.anc_mode = match p[3] {
                            0 => "off".to_string(),
                            1..=4 => "anc".to_string(),
                            9 => "talkthru".to_string(),
                            10 => "ambient".to_string(),
                            _ => state.anc_mode.clone(),
                        };
                        if state.anc_mode == "anc" && p.len() >= 6 {
                            let lvl = (p[4] as u16) | ((p[5] as u16) << 8);
                            if (1..=7).contains(&lvl) {
                                state.anc_level = lvl as u8;
                            }
                        }
                    }
                    7 => {
                        if state.anc_mode == "ambient" && p.len() >= 5 {
                            let lvl = (p[3] as u16) | ((p[4] as u16) << 8);
                            if (1..=7).contains(&lvl) {
                                state.anc_level = lvl as u8;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        RACE_NVKEY_READFULLKEY => {
            // AutoPlayPause IR NVKey 0xF2F0: [lenL, lenH, onOff, ...]
            if p.len() >= 3 {
                let nv_len = (p[0] as u16) | ((p[1] as u16) << 8);
                if nv_len >= 1 && (p[2] == 0 || p[2] == 1) {
                    state.auto_play_pause = p[2] != 0;
                    state.capabilities.auto_play_pause = true;
                }
            }
        }
        RACE_NVKEY_READ_V2 => {
            // Headset Gesture NVKey 0xF2D6: [status=00, 0xD6, 0xF2, lenL, lenH, entries(8B each)...]
            if let Some(entries) = extract_gesture_nv_entries(p) {
                state.capabilities.gestures = true;
                let mut found_tt = false;
                for chunk in entries.chunks_exact(8) {
                    let key_type = chunk[0];
                    let key_id = chunk[1];
                    let ev = (chunk[2] as u16) | ((chunk[3] as u16) << 8);
                    if key_id == 0x7E && key_type == 1 {
                        state.left_single_tap_anc = match ev {
                            0xF029 => 9,  // ANC + Ambient + Off
                            0xF027 => 12, // ANC + Off
                            0xF028 => 13, // Ambient + Off
                            0xF026 => 11, // ANC + Ambient
                            _ => state.left_single_tap_anc,
                        };
                    }
                    if key_id == 0x7E && key_type == 2 && ev == 144 {
                        found_tt = true;
                    }
                }
                state.left_double_tap_talkthru = found_tt;
            }
        }
        RACE_GET_HIRES_AUDIO => {
            if p.len() >= 2 && p[0] == 0 {
                state.hi_res_audio = p[1] != 0;
                state.capabilities.hi_res = true;
            }
        }
        RACE_GET_3D_SPATIAL => {
            if p.len() >= 3 && p[0] == 0 {
                state.spatial_3d_on = p[1] != 0;
                if (1..=3).contains(&p[2]) {
                    state.spatial_3d_mode = p[2];
                }
            }
        }
        RACE_GET_LOW_VOL_EQ => {
            if p.len() >= 2 && p[0] == 0 {
                state.low_vol_eq = p[1] != 0;
            }
        }
        RACE_GET_PERSONIFI => {
            if p.len() >= 2 && p[0] == 0 {
                state.personi_fi_on = p[1] != 0;
                state.capabilities.personi_fi = true;
            }
        }
        RACE_GET_SAFE_SOUND => {
            if p.len() >= 2 && p[0] == 0 {
                state.max_vol_limiter = p[1] != 0;
                state.capabilities.max_vol_limiter = true;
            }
        }
        RACE_GET_SMART_TALK => {
            if p.len() >= 3 && p[0] == 0 {
                state.smart_talk_on = p[1] != 0;
                state.smart_talk_sec = p[2];
            }
        }
        RACE_GET_LR_BALANCE => {
            if p.len() >= 3 && p[0] == 0 {
                state.lr_balance_on = p[1] != 0;
                state.lr_balance_level = p[2].clamp(84, 116);
            }
        }
        RACE_GET_AUDIO_LIMITER | RACE_GET_CHAT_OPTIMIZER => {
            if p.len() >= 2 && p[0] == 0 {
                state.chat_optimizer_on = p[1] != 0;
                state.capabilities.call_settings = true;
            }
        }
        RACE_GET_MIC_GAIN => {
            if p.len() >= 2 && p[0] == 0 {
                state.mic_gain_level = p[1];
            }
        }
        RACE_GET_SILENT_NOW => {
            // [status=00, active, sleepOn, wakeOn, ringtone, durSleepL, durSleepH, durWakeL, durWakeH, cdL, cdH]
            if p.len() >= 11 && p[0] == 0 {
                state.silent_now_on = p[1] != 0;
                state.silent_now_ringtone = p[4] != 0;
                state.silent_now_delay_min = (p[5] as u16) | ((p[6] as u16) << 8);
                let dur = (p[7] as u16) | ((p[8] as u16) << 8);
                if dur > 0 {
                    state.silent_now_duration_min = dur;
                }
                state.capabilities.silent_now = true;
            }
        }
        RACE_DSP_ANC_GAIN_CTRL => {
            if p.len() >= 3 && p[0] == 0 && p[1] == 0x03 {
                state.adaptive_anc = p[2] != 0;
                state.capabilities.adaptive_anc = true;
            }
        }
        RACE_DSP_FULL_ADAPTIVE_ANC => {
            if p.len() >= 9 && p[0] == 0 && p[1] == 0x0D {
                if p[8] == 0 || p[8] == 1 {
                    state.auto_compensation = p[8] == 0;
                    state.capabilities.auto_comp = true;
                }
            }
        }
        RACE_GET_MMI_COMMON_CFG => {
            if p.len() >= 4 && p[0] == 0 {
                let mod_id = (p[1] as u16) | ((p[2] as u16) << 8);
                match mod_id {
                    1 if p.len() >= 7 => {
                        let on = (p[3] as u16) | ((p[4] as u16) << 8);
                        let sec = (p[5] as u16) | ((p[6] as u16) << 8);
                        state.auto_power_off_on = on != 0;
                        if sec > 0 {
                            state.auto_power_off_min = (sec / 60).max(1);
                        }
                    }
                    2 => {
                        state.auto_play_pause = p[3] != 0;
                        state.capabilities.auto_play_pause = true;
                    }
                    6 if p.len() >= 5 => {
                        let lvl = (p[3] as u16) | ((p[4] as u16) << 8);
                        if (1..=3).contains(&lvl) {
                            state.voice_aware_level = lvl as u8;
                        }
                    }
                    7 => {
                        state.voice_aware_on = p[3] != 0;
                    }
                    9 => {
                        state.voice_prompt_lang = p[3];
                    }
                    19 if p.len() >= 6 => {
                        state.call_voice_eq = p[3];
                        state.call_listen_eq = p[4];
                        if p[5] == 8 || p[5] == 9 {
                            state.call_audio_profile = p[5];
                        }
                        state.capabilities.call_settings = true;
                    }
                    _ => {}
                }
            }
        }
        RACE_SEND_KEY_EVENT => {
            // MmiStage_SmartSwitchStatus_Get_param response (0x1101):
            // [status=00, 0xA9, 0x00, aacL, aacH, sbcL, sbcH, lat0..3, lat2_0..3]
            if p.len() >= 15 && p[0] == 0 && p[1] == 0xA9 && p[2] == 0x00 {
                let aac = (p[3] as u16) | ((p[4] as u16) << 8);
                let sbc = (p[5] as u16) | ((p[6] as u16) << 8);
                let lat = u32::from_le_bytes([p[7], p[8], p[9], p[10]]);
                state.smart_audio_video = if aac == 197 || lat <= 110 {
                    2 // Video (Low Latency)
                } else if sbc >= 50 {
                    1 // Audio (High Bitrate)
                } else {
                    0 // Normal
                };
                state.capabilities.smart_audio_video = true;
            }
        }
        RACE_GET_AUDIO_SOURCE => {
            if p.len() >= 4 && p[0] == 0 {
                state.active_source = match p[1] {
                    0 => "bluetooth".to_string(),
                    1 => "dongle".to_string(),
                    2 => "aux".to_string(),
                    _ => state.active_source.clone(),
                };
                state.aux_available = p[2] != 0;
                if p[3] != 0 {
                    state.headset_connected = true;
                }
            }
        }
        RACE_GET_PAIRED_BT_LIST => {
            // MmiStage_GetPairedBtDeviceList (0x0066):
            // [status=00, count, (mac_rev[6], name_len, name[name_len], status(0=Paired,1=Conn,2=Unpaired), active(0/1), canDisc, isLe, needPwd)*]
            if p.len() >= 2 && p[0] == 0 {
                let count = p[1] as usize;
                let mut pos = 2usize;
                let mut peers = Vec::with_capacity(count);
                for _ in 0..count {
                    if pos + 7 > p.len() {
                        break;
                    }
                    let mac = format!(
                        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                        p[pos + 5],
                        p[pos + 4],
                        p[pos + 3],
                        p[pos + 2],
                        p[pos + 1],
                        p[pos]
                    );
                    let name_len = p[pos + 6] as usize;
                    let name_start = pos + 7;
                    let tail_start = name_start + name_len;
                    if tail_start + 5 > p.len() {
                        break;
                    }
                    let raw_name = &p[name_start..tail_start];
                    let end = raw_name.iter().position(|&b| b == 0).unwrap_or(raw_name.len());
                    let name = String::from_utf8_lossy(&raw_name[..end]).trim().to_string();
                    let status = p[tail_start]; // 0=Paired, 1=Connected, 2=Unpaired
                    let active = p[tail_start + 1] != 0;
                    pos = tail_start + 5;
                    if status != 2 && !name.is_empty() {
                        peers.push(ConnectedPeer {
                            name,
                            mac,
                            connected: status == 1,
                            active,
                        });
                    }
                }
                // Show active/connected BT devices first
                peers.sort_by(|a, b| b.active.cmp(&a.active).then(b.connected.cmp(&a.connected)));
                state.paired_devices = peers;
            }
        }
        _ => {}
    }
}

pub fn extract_bt_device_names_from_raw(raw: &[u8]) -> Vec<ConnectedPeer> {
    let mut peers = Vec::new();
    let mut i = 0;
    while i + 40 < raw.len() {
        if raw[i + 6] == 0x20 {
            let name_slice = &raw[i + 7..i + 39];
            let end = name_slice
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(name_slice.len());
            if end >= 3 {
                if let Ok(name) = std::str::from_utf8(&name_slice[..end]) {
                    let clean = name.trim();
                    if !clean.is_empty()
                        && clean.chars().all(|c| !c.is_control())
                        && clean.chars().any(|c| c.is_alphanumeric())
                    {
                        let mac = format!(
                            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                            raw[i + 5],
                            raw[i + 4],
                            raw[i + 3],
                            raw[i + 2],
                            raw[i + 1],
                            raw[i]
                        );
                        if !peers.iter().any(|p: &ConnectedPeer| p.name == clean) {
                            let active = raw.get(i + 40).copied().unwrap_or(0) == 1;
                            peers.push(ConnectedPeer {
                                name: clean.to_string(),
                                mac,
                                connected: active,
                                active,
                            });
                        }
                        i += 40;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    peers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_live_captured_frames() {
        let mut st = DeviceState::default();

        // Battery 100%
        let bat = [0x05, 0x5D, 0x05, 0x00, 0xD6, 0x0C, 0x00, 0x00, 0x64];
        for f in parse_race_frames(&bat) {
            apply_frame(&mut st, &f);
        }
        assert_eq!(st.battery, Some(100));
        assert!(st.headset_connected);

        // Headset FW "v3.9.0"
        let fw = [0x05, 0x5D, 0x0B, 0x00, 0x07, 0x1C, 0x00, 0x00, 0x06, b'v', b'3', b'.', b'9', b'.', b'0'];
        for f in parse_race_frames(&fw) {
            apply_frame(&mut st, &f);
        }
        assert_eq!(st.firmware_headset, "v3.9.0");

        // Call Voice/Listen EQ (mod=19): voice=2, listen=6
        let veq = [0x05, 0x5B, 0x08, 0x00, 0x83, 0x2C, 0x00, 19, 0, 2, 6, 8];
        for f in parse_race_frames(&veq) {
            apply_frame(&mut st, &f);
        }
        assert_eq!(st.call_voice_eq, 2);
        assert_eq!(st.call_listen_eq, 6);

        // AutoComp inverted on N9 (0=ON, 1=OFF)
        let ac_on = [0x05, 0x5B, 0x0C, 0x00, 0x26, 0x0E, 0x00, 0x0D, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x00];
        for f in parse_race_frames(&ac_on) {
            apply_frame(&mut st, &f);
        }
        assert!(st.auto_compensation);

        // Realtime PEQ packet check
        let flat_pkt = cmd_set_realtime_peq(&[0.0; 10]);
        assert_eq!(flat_pkt.len(), 131);
        let bass_pkt = cmd_set_realtime_peq(&preset_gains_for_category(9));
        assert!(bass_pkt.len() > 400);
    }

    #[test]
    fn test_collect_race_response_waits_for_indication() {
        let mut step = 0usize;
        let cmd = cmd_get_battery();
        let ack = [0x05, 0x5B, 0x03, 0x00, 0xD6, 0x0C, 0x00];
        let ind = [0x05, 0x5D, 0x05, 0x00, 0xD6, 0x0C, 0x00, 0x00, 0x55];
        let (frames, _, _) = collect_race_response(
            &cmd,
            RACE_TWS_GET_BATTERY,
            300,
            std::time::Instant::now(),
            |_rem, buf| {
                step += 1;
                match step {
                    1 => {
                        buf[..ack.len()].copy_from_slice(&ack);
                        ReadChunk::Data(ack.len())
                    }
                    2 => ReadChunk::Idle,
                    3 => {
                        buf[..ind.len()].copy_from_slice(&ind);
                        ReadChunk::Data(ind.len())
                    }
                    _ => ReadChunk::Idle,
                }
            },
        )
        .unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1].frame_type, RACE_INDICATION);
        assert_eq!(frames[1].payload, vec![0x00, 0x00, 0x55]);
    }

    #[test]
    fn test_collect_race_response_propagates_read_err() {
        let cmd = cmd_set_anc_mode("anc");
        let res = collect_race_response(
            &cmd,
            RACE_DSP_ANC_CTRL,
            200,
            std::time::Instant::now(),
            |_rem, _buf| ReadChunk::Err("BT_READ_FAILED"),
        );
        assert_eq!(res.unwrap_err(), "BT_READ_FAILED");
    }

    #[test]
    fn test_parse_race_frames_partial_and_sticky_no_false_sync() {
        let f1 = [0x05, 0x5D, 0x05, 0x00, 0xD6, 0x0C, 0x00, 0x00, 0x50];
        // Incomplete second frame whose payload contains a fake 05 5B header
        let partial = [0x05, 0x5B, 0x10, 0x00, 0x06, 0x0E, 0x05, 0x5B, 0x02, 0x00, 0x99, 0x99];
        let mut stream = Vec::new();
        stream.extend_from_slice(&f1);
        stream.extend_from_slice(&partial);
        let (frames, consumed) = parse_race_frames_with_offset(&stream);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].race_id, RACE_TWS_GET_BATTERY);
        assert_eq!(consumed, f1.len());
    }

    #[test]
    fn test_frame_matches_cmd_filters_multiplexed_mod_id() {
        let cmd = cmd_get_voice_eq_mode(); // 0x2C83 mod=19
        let wrong = RaceFrame {
            frame_type: RACE_RESPONSE,
            race_id: RACE_GET_MMI_COMMON_CFG,
            payload: vec![0x00, 0x02, 0x00, 0x01], // mod=2
        };
        let right = RaceFrame {
            frame_type: RACE_RESPONSE,
            race_id: RACE_GET_MMI_COMMON_CFG,
            payload: vec![0x00, 19, 0x00, 1, 5, 8],
        };
        assert!(!frame_matches_cmd(&cmd, RACE_GET_MMI_COMMON_CFG, &wrong));
        assert!(frame_matches_cmd(&cmd, RACE_GET_MMI_COMMON_CFG, &right));
    }

    #[test]
    fn test_gesture_nv_len_and_rmw_preserves_custom_right_and_states() {
        // Build 2 entries (16B) + 8B trailing garbage that nv_len excludes
        let mut resp = vec![0x00, 0xD6, 0xF2, 16, 0];
        resp.extend_from_slice(&[1, 0x7E, 0x29, 0xF0, 0x01, 0x02, 0x03, 0x04]); // Left single + states
        resp.extend_from_slice(&[1, 0x82, 0x55, 0x00, 0x0A, 0x0B, 0x0C, 0x0D]); // Custom right
        resp.extend_from_slice(&[2, 0x7E, 144, 0x00, 0x00, 0x00, 0x00, 0x00]); // Garbage outside nv_len
        let entries = extract_gesture_nv_entries(&resp).unwrap();
        assert_eq!(entries.len(), 16);

        let pkt = cmd_set_headset_gestures_rmw(Some(entries), 12, false);
        let body = &pkt[8..]; // Skip 6B header + 2B NVKey ID
        assert_eq!(body.len(), 16);
        assert_eq!(&body[0..8], &[1, 0x7E, 0x27, 0xF0, 0x01, 0x02, 0x03, 0x04]);
        assert_eq!(&body[8..16], &[1, 0x82, 0x55, 0x00, 0x0A, 0x0B, 0x0C, 0x0D]);
    }

    #[test]
    fn test_connect_bt_device_strict_mac_validation() {
        assert!(cmd_connect_bt_device("AA:BB:CC:11:22:33").is_some());
        assert!(cmd_connect_bt_device("ZZ:11:22:33:44:55:66").is_none());
        assert!(cmd_connect_bt_device("AA:BB:CC:11:22:3").is_none());
        assert!(cmd_connect_bt_device("AA:BB:CC:11:22:3G").is_none());
    }

    #[test]
    fn test_realtime_peq_handles_non_finite_and_max_boost() {
        let nan_pkt = cmd_set_realtime_peq(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(nan_pkt.len(), 131);
        let max_pkt = cmd_set_realtime_peq(&[6.0; 10]);
        assert!(max_pkt.len() > 400);
    }
}
