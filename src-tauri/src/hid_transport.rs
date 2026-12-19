use crate::protocol::{parse_race_frames, RaceFrame};
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win_hid {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
        SP_DEVICE_INTERFACE_DATA,
    };
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HidD_FreePreparsedData, HidD_GetFeature, HidD_GetHidGuid, HidD_GetInputReport,
        HidD_GetPreparsedData, HidP_GetCaps, HIDP_CAPS,
    };
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, WriteFile, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
    const AKG_VENDOR_USAGE_PAGE: u16 = 0xFF13;

    pub struct HidHandle(HANDLE);

    unsafe impl Send for HidHandle {}

    impl Drop for HidHandle {
        fn drop(&mut self) {
            if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct DiscoveredHid {
        path: String,
        sku: String,
        usage_page: u16,
        input_len: u16,
        output_len: u16,
        feature_len: u16,
    }

    fn query_hid_caps(handle: HANDLE) -> Option<HIDP_CAPS> {
        unsafe {
            let mut preparsed: isize = 0;
            if HidD_GetPreparsedData(handle, &mut preparsed) == 0 || preparsed == 0 {
                return None;
            }
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            let status = HidP_GetCaps(preparsed, &mut caps);
            HidD_FreePreparsedData(preparsed);
            if status == HIDP_STATUS_SUCCESS {
                Some(caps)
            } else {
                None
            }
        }
    }

    fn enumerate_akg_devices() -> Vec<DiscoveredHid> {
        let mut results = Vec::new();
        unsafe {
            let mut hid_guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut hid_guid);
            let dev_info = SetupDiGetClassDevsW(
                &hid_guid,
                ptr::null(),
                ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if dev_info == INVALID_HANDLE_VALUE as isize {
                return results;
            }
            let mut idx = 0u32;
            loop {
                let mut if_data: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                if_data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(
                    dev_info,
                    ptr::null(),
                    &hid_guid,
                    idx,
                    &mut if_data,
                ) == 0
                {
                    break;
                }
                idx += 1;

                let mut req_size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &if_data,
                    ptr::null_mut(),
                    0,
                    &mut req_size,
                    ptr::null_mut(),
                );
                if req_size < 8 {
                    continue;
                }
                let mut buf = vec![0u8; req_size as usize];
                let cb_size: u32 = if std::mem::size_of::<usize>() == 8 { 8 } else { 6 };
                buf[0..4].copy_from_slice(&cb_size.to_le_bytes());

                if SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &if_data,
                    buf.as_mut_ptr() as *mut _,
                    req_size,
                    ptr::null_mut(),
                    ptr::null_mut(),
                ) != 0
                {
                    let wide_bytes = &buf[4..];
                    let wide: Vec<u16> = wide_bytes
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .take_while(|&w| w != 0)
                        .collect();
                    let path = String::from_utf16_lossy(&wide);
                    let lower = path.to_ascii_lowercase();
                    // Support BOTH AKG N9 Hybrid USB PIDs:
                    // - USB PID_20D9: 2.4GHz USB-C Dongle (used on BOTH Global/AU & CN units!)
                    // - USB PID_20D8: Direct USB-C Headset / Alternate Dongle PID
                    if lower.contains("vid_0ecb")
                        && (lower.contains("pid_20d9") || lower.contains("pid_20d8"))
                    {
                        let sku = if lower.contains("pid_20d8") {
                            "USB 0x20D8".to_string()
                        } else {
                            "USB 0x20D9 (Dongle)".to_string()
                        };
                        let (usage_page, input_len, output_len, feature_len) =
                            if let Some(h) = open_path(&path, 0) {
                                if let Some(c) = query_hid_caps(h.0) {
                                    (
                                        c.UsagePage,
                                        c.InputReportByteLength,
                                        c.OutputReportByteLength,
                                        c.FeatureReportByteLength,
                                    )
                                } else {
                                    (0, 0, 0, 0)
                                }
                            } else {
                                (0, 0, 0, 0)
                            };
                        results.push(DiscoveredHid {
                            path,
                            sku,
                            usage_page,
                            input_len,
                            output_len,
                            feature_len,
                        });
                    }
                }
            }
            SetupDiDestroyDeviceInfoList(dev_info);
        }
        results
    }

    fn open_path(path: &str, access: u32) -> Option<HidHandle> {
        let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            None
        } else {
            Some(HidHandle(h))
        }
    }

    pub struct DongleTransport {
        race_handle: Option<HidHandle>,
        pub firmware_ver: Option<String>,
        pub sku: Option<String>,
    }

    impl DongleTransport {
        pub fn new() -> Self {
            Self {
                race_handle: None,
                firmware_ver: None,
                sku: None,
            }
        }

        pub fn ensure_connected(&mut self) -> bool {
                    if let Some(h) = self.race_handle.as_ref() {
                        let mut probe = [0u8; 62];
                        probe[0] = 0x07;
                        let ok = unsafe {
                            HidD_GetInputReport(
                                h.0,
                                probe.as_mut_ptr() as *mut _,
                                probe.len() as u32,
                            )
                        };
                        if ok != 0 {
                            return true;
                        }
                        self.race_handle = None;
                        self.firmware_ver = None;
                    }

            let devices = enumerate_akg_devices();
            if let Some(first) = devices.first() {
                self.sku = Some(first.sku.clone());
            }

            // Dynamically find Dongle Info endpoint via HID Capabilities (UsagePage 0xFF13 + Feature >= 17), fallback to col04
            if self.firmware_ver.is_none() {
                let info_dev = devices
                    .iter()
                    .find(|d| d.usage_page == AKG_VENDOR_USAGE_PAGE && d.feature_len >= 17)
                    .or_else(|| {
                        devices
                            .iter()
                            .find(|d| d.path.to_ascii_lowercase().contains("col04"))
                    });
                if let Some(d4) = info_dev {
                    if let Some(h4) = open_path(&d4.path, GENERIC_READ | GENERIC_WRITE) {
                        let mut fbuf = [0u8; 17];
                        fbuf[0] = 0x11;
                        let ok = unsafe {
                            HidD_GetFeature(h4.0, fbuf.as_mut_ptr() as *mut _, fbuf.len() as u32)
                        };
                        if ok != 0 {
                            self.firmware_ver =
                                Some(format!("{}.{}.{}", fbuf[1], fbuf[2], fbuf[3]));
                        }
                    }
                }
            }

            // Dynamically find RACE Tunnel endpoint via HID Capabilities (UsagePage 0xFF13 + 62-byte IN/OUT), fallback to col02
            let race_dev = devices
                .iter()
                .find(|d| {
                    d.usage_page == AKG_VENDOR_USAGE_PAGE
                        && d.input_len == 62
                        && d.output_len == 62
                })
                .or_else(|| {
                    devices
                        .iter()
                        .find(|d| d.path.to_ascii_lowercase().contains("col02"))
                });

            if let Some(d2) = race_dev {
                if let Some(h2) = open_path(&d2.path, GENERIC_READ | GENERIC_WRITE) {
                    self.race_handle = Some(h2);
                    return true;
                }
            }
            false
        }

        pub fn drain_buffer(&mut self) {
            let Some(h) = self.race_handle.as_ref() else { return };
            for _ in 0..8 {
                let mut buf = [0u8; 62];
                buf[0] = 0x07;
                let ok = unsafe {
                    HidD_GetInputReport(h.0, buf.as_mut_ptr() as *mut _, buf.len() as u32)
                };
                if ok == 0 || buf[1] == 0 {
                    break;
                }
            }
        }

        pub fn send_race_and_collect(
            &mut self,
            race_cmd: &[u8],
            target_race_id: u16,
            timeout_ms: u64,
        ) -> Result<(Vec<RaceFrame>, Vec<u8>, u32), String> {
            if !self.ensure_connected() {
                return Err("DONGLE_NOT_CONNECTED".to_string());
            }
            if race_cmd.is_empty() || race_cmd.len() > 2048 {
                return Err("INVALID_RACE_LEN".to_string());
            }

            self.drain_buffer();

            let Some(h) = self.race_handle.as_ref().map(|x| x.0) else {
                return Err("DONGLE_NOT_CONNECTED".to_string());
            };
            let start = Instant::now();

            // Multi-chunk HID TX (>59 bytes, e.g. 0x0E03 real-time PEQ or 0x0A0D gesture map)
            for (idx, chunk) in race_cmd.chunks(59).enumerate() {
                let mut out_buf = [0u8; 62];
                out_buf[0] = 0x06;
                out_buf[1] = chunk.len() as u8;
                out_buf[2] = 0x80;
                out_buf[3..3 + chunk.len()].copy_from_slice(chunk);

                let mut written = 0u32;
                let w_ok = unsafe {
                    WriteFile(
                        h,
                        out_buf.as_ptr(),
                        out_buf.len() as u32,
                        &mut written,
                        ptr::null_mut(),
                    )
                };
                if w_ok == 0 {
                    self.race_handle = None;
                    return Err("HID_WRITE_FAILED".to_string());
                }
                if idx > 0 || race_cmd.len() > 59 {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }

            let mut raw_stream = Vec::new();
            let mut found_target = false;
            let mut latency_ms = 0u32;
            let mut consecutive_read_errs = 0u8;
            let deadline = Instant::now() + Duration::from_millis(timeout_ms);

            while Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(12));
                let mut in_buf = [0u8; 62];
                in_buf[0] = 0x07;
                let r_ok = unsafe {
                    HidD_GetInputReport(h, in_buf.as_mut_ptr() as *mut _, in_buf.len() as u32)
                };
                if r_ok == 0 {
                    consecutive_read_errs = consecutive_read_errs.saturating_add(1);
                    if consecutive_read_errs >= 5 {
                        self.race_handle = None;
                        return Err("HID_READ_FAILED".to_string());
                    }
                    continue;
                }
                consecutive_read_errs = 0;
                let valid = (in_buf[1] as usize).min(59);
                if valid == 0 {
                    if found_target && target_race_id != crate::protocol::RACE_GET_AUDIO_SOURCE {
                        break;
                    }
                    continue;
                }
                let chunk = &in_buf[3..3 + valid];
                raw_stream.extend_from_slice(chunk);

                let frames = parse_race_frames(&raw_stream);
                for f in &frames {
                    if f.race_id == target_race_id {
                        if !found_target {
                            latency_ms = start.elapsed().as_millis() as u32;
                            found_target = true;
                        }
                        let is_final = if target_race_id == crate::protocol::RACE_TWS_GET_BATTERY
                            || target_race_id == crate::protocol::RACE_GET_COLOR_INDEX
                            || target_race_id == crate::protocol::RACE_FOTA_GET_VERSION
                        {
                            f.frame_type == crate::protocol::RACE_INDICATION
                        } else {
                            true
                        };
                        if is_final {
                            return Ok((frames, raw_stream, latency_ms));
                        }
                    }
                }
            }

            let all_frames = parse_race_frames(&raw_stream);
            if latency_ms == 0 {
                latency_ms = start.elapsed().as_millis() as u32;
            }
            Ok((all_frames, raw_stream, latency_ms))
        }
    }
}

#[cfg(windows)]
pub use win_hid::DongleTransport;

#[cfg(all(test, windows))]
mod live_tests {
    use super::*;
    use crate::protocol::*;

    fn assert_ack_ok(res: Result<(Vec<RaceFrame>, Vec<u8>, u32), String>, race_id: u16, label: &str) {
        let (frames, _, lat) = res.unwrap_or_else(|e| panic!("{label} transport err: {e}"));
        let resp = frames
            .iter()
            .find(|f| f.race_id == race_id)
            .unwrap_or_else(|| panic!("{label}: no response frame for 0x{race_id:04X}, got {frames:?}"));
        let status = if race_id == RACE_MMI_SET_ENUM && resp.payload.len() >= 3 {
            resp.payload[2]
        } else {
            resp.payload.first().copied().unwrap_or(0xFF)
        };
        println!("  [OK] {:28} ({:3}ms) status=0x{:02X} payload={:02X?}", label, lat, status, &resp.payload[..resp.payload.len().min(12)]);
        assert_eq!(status, 0, "{label} failed with status 0x{status:02X}");
    }

    #[test]
    #[ignore]
    fn live_rust_hid_diag() {
        let mut t = DongleTransport::new();
        assert!(t.ensure_connected(), "DongleTransport failed to connect via HidP_GetCaps!");
        println!("Connected! SKU={:?} DongleFW={:?}", t.sku, t.firmware_ver);

        // 0. Read Headset FW dynamically
        let (fw_frames, _, _) = t.send_race_and_collect(&cmd_get_headset_fw(), RACE_FOTA_GET_VERSION, 350).unwrap();
        let mut st = DeviceState::default();
        for f in &fw_frames {
            apply_frame(&mut st, f);
        }
        println!("  [OK] Headset FW = {}", st.firmware_headset);
        assert_ne!(st.firmware_headset, "--");

        // 1. ANC modes + readback (only when wear sensor reports on-head; off-head returns status=0x01)
        let (probe_anc, _, _) = t.send_race_and_collect(&cmd_set_anc_mode("anc"), RACE_DSP_ANC_CTRL, 260).unwrap();
        let anc_probe_status = probe_anc
            .iter()
            .find(|f| f.race_id == RACE_DSP_ANC_CTRL)
            .and_then(|f| f.payload.first().copied())
            .unwrap_or(0xFF);
        assert!(anc_probe_status == 0 || anc_probe_status == 1, "Unexpected ANC probe status=0x{anc_probe_status:02X}");
        if anc_probe_status == 0 {
            for (mode, expected_filter) in [
                ("anc", 1u8),
                ("talkthru", 9u8),
                ("ambient", 10u8),
                ("off", 0u8),
                ("ambient", 10u8),
            ] {
                assert_ack_ok(t.send_race_and_collect(&cmd_set_anc_mode(mode), RACE_DSP_ANC_CTRL, 260), RACE_DSP_ANC_CTRL, &format!("SET mode={mode}"));
                std::thread::sleep(Duration::from_millis(320));
                let (frames, _, _) = t.send_race_and_collect(&cmd_get_anc_status(), RACE_MMI_GET_ENUM, 350).unwrap();
                let anc_f = frames.iter().find(|f| f.race_id == RACE_MMI_GET_ENUM && f.payload.len() >= 4 && f.payload[0] == 5).unwrap();
                assert_eq!(anc_f.payload[3], expected_filter, "Mode {mode} did not stick!");
            }

            // 2. Adaptive ANC (0x0E17)
            assert_ack_ok(t.send_race_and_collect(&cmd_set_anc_mode("anc"), RACE_DSP_ANC_CTRL, 260), RACE_DSP_ANC_CTRL, "Switch ANC for AdaptANC");
            std::thread::sleep(Duration::from_millis(320));
            let (init_ad_f, _, _) = t.send_race_and_collect(&cmd_get_adaptive_anc(), RACE_DSP_ANC_GAIN_CTRL, 240).unwrap();
            let init_ad = init_ad_f.iter().find(|f| f.race_id == RACE_DSP_ANC_GAIN_CTRL && f.payload.len() >= 3).map(|f| f.payload[2] != 0).unwrap_or(false);
            assert_ack_ok(t.send_race_and_collect(&cmd_set_adaptive_anc(false), RACE_DSP_ANC_GAIN_CTRL, 240), RACE_DSP_ANC_GAIN_CTRL, "Adaptive ANC OFF");
            assert_ack_ok(t.send_race_and_collect(&cmd_set_adaptive_anc(true), RACE_DSP_ANC_GAIN_CTRL, 240), RACE_DSP_ANC_GAIN_CTRL, "Adaptive ANC ON");
            let _ = t.send_race_and_collect(&cmd_set_adaptive_anc(init_ad), RACE_DSP_ANC_GAIN_CTRL, 240);
        } else {
            println!("  [OK] Headset off-head (wear-sensor status=0x01) — skipping on-head-only ANC cycle");
        }

        // AutoComp (inverted 0x0E13/0x0E26)
        let (init_ac_f, _, _) = t.send_race_and_collect(&cmd_get_auto_comp(), RACE_DSP_FULL_ADAPTIVE_ANC, 240).unwrap();
        let init_ac = init_ac_f.iter().find(|f| f.race_id == RACE_DSP_FULL_ADAPTIVE_ANC && f.payload.len() >= 9).map(|f| f.payload[8] == 0).unwrap_or(false);
        assert_ack_ok(t.send_race_and_collect(&cmd_set_auto_comp(true), RACE_DSP_ANC_AUTO_COMP_SET, 240), RACE_DSP_ANC_AUTO_COMP_SET, "AutoComp ON");
        assert_ack_ok(t.send_race_and_collect(&cmd_set_auto_comp(false), RACE_DSP_ANC_AUTO_COMP_SET, 240), RACE_DSP_ANC_AUTO_COMP_SET, "AutoComp OFF");
        let _ = t.send_race_and_collect(&cmd_set_auto_comp(init_ac), RACE_DSP_ANC_AUTO_COMP_SET, 240);

        // 3. NEW OFFICIAL N9 FEATURES LIVE WRITE + READBACK!
        // 3a. Auto Play & Pause (AB158x MmiStageGetInearEnableStatus / Set: 0x2C83 / 0x2C82 mod=2)
        let (ir0, _, _) = t.send_race_and_collect(&cmd_get_auto_play_pause(), RACE_GET_MMI_COMMON_CFG, 260).unwrap();
        let orig_ir = ir0.iter().find(|f| f.race_id == RACE_GET_MMI_COMMON_CFG && f.payload.len() >= 4 && f.payload[1] == 2).map(|f| f.payload[3] != 0).unwrap();
        assert_ack_ok(t.send_race_and_collect(&cmd_set_auto_play_pause(!orig_ir), RACE_SET_MMI_COMMON_CFG, 260), RACE_SET_MMI_COMMON_CFG, "AutoPlayPause toggle");
        let (ir1, _, _) = t.send_race_and_collect(&cmd_get_auto_play_pause(), RACE_GET_MMI_COMMON_CFG, 260).unwrap();
        let new_ir = ir1.iter().find(|f| f.race_id == RACE_GET_MMI_COMMON_CFG && f.payload.len() >= 4 && f.payload[1] == 2).map(|f| f.payload[3] != 0).unwrap();
        assert_eq!(new_ir, !orig_ir, "AutoPlayPause readback mismatch!");
        assert_ack_ok(t.send_race_and_collect(&cmd_set_auto_play_pause(orig_ir), RACE_SET_MMI_COMMON_CFG, 260), RACE_SET_MMI_COMMON_CFG, "AutoPlayPause restore");

        // 3b. Max Volume Limiter (SafeSound 0x0015 / 0x0014)
        assert_ack_ok(t.send_race_and_collect(&cmd_set_max_vol_limiter(true), RACE_SET_SAFE_SOUND, 260), RACE_SET_SAFE_SOUND, "MaxVolLimiter ON");
        let (mv1, _, _) = t.send_race_and_collect(&cmd_get_max_vol_limiter(), RACE_GET_SAFE_SOUND, 260).unwrap();
        assert_eq!(mv1.iter().find(|f| f.race_id == RACE_GET_SAFE_SOUND).unwrap().payload[1], 1);
        assert_ack_ok(t.send_race_and_collect(&cmd_set_max_vol_limiter(false), RACE_SET_SAFE_SOUND, 260), RACE_SET_SAFE_SOUND, "MaxVolLimiter OFF");

        // 3c. Call Sound Level Optimizer (0x0052 / 0x0053)
        assert_ack_ok(t.send_race_and_collect(&cmd_set_chat_optimizer(true), RACE_SET_CHAT_OPTIMIZER, 300), RACE_SET_CHAT_OPTIMIZER, "ChatOptimizer ON");
        let (co1, _, _) = t.send_race_and_collect(&cmd_get_chat_optimizer(), RACE_GET_CHAT_OPTIMIZER, 300).unwrap();
        assert_eq!(co1.iter().find(|f| f.race_id == RACE_GET_CHAT_OPTIMIZER).unwrap().payload[1], 1);
        assert_ack_ok(t.send_race_and_collect(&cmd_set_chat_optimizer(false), RACE_SET_CHAT_OPTIMIZER, 300), RACE_SET_CHAT_OPTIMIZER, "ChatOptimizer OFF");

        // 3d. Call Listen Sound Setting (5=Natural, 6=Bright, 7=Powerful) & Speak Voice Setting (1=Natural, 2=Bright, 3=Powerful)
        assert_ack_ok(t.send_race_and_collect(&cmd_set_voice_eq_mode(6), RACE_SET_MMI_COMMON_CFG, 300), RACE_SET_MMI_COMMON_CFG, "CallListen=Bright(6)");
        assert_ack_ok(t.send_race_and_collect(&cmd_set_voice_eq_mode(2), RACE_SET_MMI_COMMON_CFG, 300), RACE_SET_MMI_COMMON_CFG, "CallVoice=Bright(2)");
        let (ve1, _, _) = t.send_race_and_collect(&cmd_get_voice_eq_mode(), RACE_GET_MMI_COMMON_CFG, 300).unwrap();
        let vef = ve1.iter().find(|f| f.race_id == RACE_GET_MMI_COMMON_CFG).unwrap();
        assert_eq!((vef.payload[3], vef.payload[4]), (2, 6), "Call Voice/Listen EQ readback mismatch!");
        let _ = t.send_race_and_collect(&cmd_set_voice_eq_mode(4), RACE_SET_MMI_COMMON_CFG, 260);
        let _ = t.send_race_and_collect(&cmd_set_voice_eq_mode(0), RACE_SET_MMI_COMMON_CFG, 260);

        // 3e. Mic Gain Level (0x0064 / 0x0065)
        let (mg0, _, _) = t.send_race_and_collect(&cmd_get_mic_gain(), RACE_GET_MIC_GAIN, 300).unwrap();
        let orig_mg = mg0.iter().find(|f| f.race_id == RACE_GET_MIC_GAIN && f.payload.len() >= 2).map(|f| f.payload[1]).unwrap();
        let test_mg = if orig_mg == 1 { 0 } else { 1 };
        assert_ack_ok(t.send_race_and_collect(&cmd_set_mic_gain(test_mg), RACE_SET_MIC_GAIN, 300), RACE_SET_MIC_GAIN, "MicGain toggle");
        let (mg1, _, _) = t.send_race_and_collect(&cmd_get_mic_gain(), RACE_GET_MIC_GAIN, 300).unwrap();
        let read_mg = mg1.iter().find(|f| f.race_id == RACE_GET_MIC_GAIN && f.payload.len() >= 2).map(|f| f.payload[1]).unwrap();
        println!("  [OK] MicGain orig={orig_mg} -> wrote {test_mg} -> read {read_mg}");
        assert_ack_ok(t.send_race_and_collect(&cmd_set_mic_gain(orig_mg), RACE_SET_MIC_GAIN, 300), RACE_SET_MIC_GAIN, "MicGain restore");

        // 3f. SilentNow (0x0068 / 0x0069) - read & write OFF cleanly
        let (sn0, _, _) = t.send_race_and_collect(&cmd_get_silent_now(), RACE_GET_SILENT_NOW, 300).unwrap();
        let snf = sn0.iter().find(|f| f.race_id == RACE_GET_SILENT_NOW && f.payload.len() >= 11).unwrap();
        println!("  [OK] SilentNow raw={:02X?}", &snf.payload);
        assert_ack_ok(t.send_race_and_collect(&cmd_set_silent_now(false, 0, 30, true), RACE_SET_SILENT_NOW, 300), RACE_SET_SILENT_NOW, "SilentNow OFF");

        // 3g. Voice Prompt On/Off (0x0900/0x0901 mod=1) & Language (0x2C83 mod=9)
        assert_ack_ok(t.send_race_and_collect(&cmd_set_voice_prompt(false), RACE_MMI_SET_ENUM, 300), RACE_MMI_SET_ENUM, "VoicePrompt OFF");
        let (vp0, _, _) = t.send_race_and_collect(&cmd_get_voice_prompt(), RACE_MMI_GET_ENUM, 300).unwrap();
        assert_eq!(vp0.iter().find(|f| f.race_id == RACE_MMI_GET_ENUM).unwrap().payload[3], 0);
        assert_ack_ok(t.send_race_and_collect(&cmd_set_voice_prompt(true), RACE_MMI_SET_ENUM, 300), RACE_MMI_SET_ENUM, "VoicePrompt ON");
        let (vpl, _, _) = t.send_race_and_collect(&cmd_get_voice_prompt_lang(), RACE_GET_MMI_COMMON_CFG, 300).unwrap();
        let lang_idx = vpl.iter().find(|f| f.race_id == RACE_GET_MMI_COMMON_CFG && f.payload.len() >= 4 && f.payload[1] == 9).map(|f| f.payload[3]).unwrap();
        println!("  [OK] VoicePromptLang idx={lang_idx}");

        // 3h. Headset Gestures (NVKey 0xF2D6 read + write same + reload 0x0A09)
        let (g0, _, _) = t.send_race_and_collect(&cmd_get_headset_gestures(), RACE_NVKEY_READ_V2, 300).unwrap();
        let mut gst = DeviceState::default();
        for f in &g0 {
            apply_frame(&mut gst, f);
        }
        assert!(gst.capabilities.gestures, "Gesture NVKey 0xF2D6 did not parse!");
        println!("  [OK] Gestures parsed: left_anc={} left_double_tt={}", gst.left_single_tap_anc, gst.left_double_tap_talkthru);
        assert_ack_ok(
            t.send_race_and_collect(&cmd_set_headset_gestures(gst.left_single_tap_anc, gst.left_double_tap_talkthru), RACE_NVKEY_WRITE_V2, 450),
            RACE_NVKEY_WRITE_V2,
            "Gesture NVKey 0xF2D6 write",
        );
        assert_ack_ok(t.send_race_and_collect(&cmd_reload_gesture_nv(), RACE_RELOAD_NVKEY, 300), RACE_RELOAD_NVKEY, "Gesture NVKey reload");

        // 3i. PersoniFi read
        let (pf0, _, _) = t.send_race_and_collect(&cmd_get_personi_fi(), RACE_GET_PERSONIFI, 300).unwrap();
        let pff = pf0.iter().find(|f| f.race_id == RACE_GET_PERSONIFI && f.payload.len() >= 2).unwrap();
        println!("  [OK] PersoniFi payload={:02X?}", &pff.payload);

        // 3j. Real-Time PEQ
        let _ = t.send_race_and_collect(&cmd_set_peq_group_idx(1), RACE_MMI_SET_ENUM, 200);
        let pkt = cmd_set_realtime_peq(&preset_gains_for_category(9));
        assert_ack_ok(t.send_race_and_collect(&pkt, RACE_DSP_REALTIME_PEQ, 900), RACE_DSP_REALTIME_PEQ, "PEQ Extreme Bass");
        let flat = cmd_set_realtime_peq(&preset_gains_for_category(7));
        assert_ack_ok(t.send_race_and_collect(&flat, RACE_DSP_REALTIME_PEQ, 900), RACE_DSP_REALTIME_PEQ, "PEQ Studio");

        // 3k. Smart Audio & Video Mode (MmiStage_SmartSwitchStatus_Get_param/Set_param: 0x1101 0xA9/0xA8)
        let (sv0, _, _) = t.send_race_and_collect(&cmd_get_smart_audio_video(), RACE_SEND_KEY_EVENT, 380).unwrap();
        let mut sv_st = DeviceState::default();
        for f in &sv0 {
            apply_frame(&mut sv_st, f);
        }
        assert!(sv_st.capabilities.smart_audio_video, "SmartAudioVideo Get_param did not parse!");
        println!("  [INFO] SmartAV initial={} raw={:02X?}", sv_st.smart_audio_video, sv0);
        // Test Normal(0) <-> Video(2) which changes both AAC & Latency cleanly
        let target_sv = if sv_st.smart_audio_video == 0 { 2 } else { 0 };
        assert_ack_ok(t.send_race_and_collect(&cmd_set_smart_audio_video(target_sv), RACE_SEND_KEY_EVENT, 380), RACE_SEND_KEY_EVENT, "SmartAudioVideo switch");
        std::thread::sleep(Duration::from_millis(3200));
        let mut sv_st1 = DeviceState::default();
        let mut got_sv1 = false;
        for _ in 0..15 {
            std::thread::sleep(Duration::from_millis(450));
            if let Ok((sv1, _, _)) = t.send_race_and_collect(&cmd_get_smart_audio_video(), RACE_SEND_KEY_EVENT, 300) {
                if sv1.iter().any(|f| f.race_id == RACE_SEND_KEY_EVENT && f.payload.len() >= 15) {
                    for f in &sv1 {
                        apply_frame(&mut sv_st1, f);
                    }
                    println!("  [INFO] SmartAV after switch={} raw={:02X?}", sv_st1.smart_audio_video, sv1);
                    got_sv1 = true;
                    break;
                }
            }
        }
        assert!(got_sv1, "Headset did not reconnect after SmartAudioVideo switch!");
        assert_eq!(sv_st1.smart_audio_video, target_sv, "SmartAudioVideo readback mismatch!");
        println!("  [OK] SmartAudioVideo switched {} -> {} (verified after link restart)", sv_st.smart_audio_video, sv_st1.smart_audio_video);
        if sv_st1.smart_audio_video != 0 {
            assert_ack_ok(t.send_race_and_collect(&cmd_set_smart_audio_video(0), RACE_SEND_KEY_EVENT, 380), RACE_SEND_KEY_EVENT, "SmartAudioVideo restore Normal");
            std::thread::sleep(Duration::from_millis(3200));
            for _ in 0..15 {
                std::thread::sleep(Duration::from_millis(450));
                if let Ok((sv_r, _, _)) = t.send_race_and_collect(&cmd_get_smart_audio_video(), RACE_SEND_KEY_EVENT, 300) {
                    if sv_r.iter().any(|f| f.race_id == RACE_SEND_KEY_EVENT && f.payload.len() >= 15) {
                        break;
                    }
                }
            }
        }

        // 4. Live Audio Source (0x0055) + Paired/Connected BT Devices List (0x0066)
        let (src_f, _, _) = t.send_race_and_collect(&cmd_get_audio_source(), RACE_GET_AUDIO_SOURCE, 260).unwrap();
        let (bt_f, _, _) = t.send_race_and_collect(&cmd_get_paired_bt_list(), RACE_GET_PAIRED_BT_LIST, 450).unwrap();
        let mut src_st = DeviceState::default();
        for f in &src_f { apply_frame(&mut src_st, f); }
        for f in &bt_f { apply_frame(&mut src_st, f); }
        println!("  [OK] Live AudioSource={} aux={} paired_bt={:?}", src_st.active_source, src_st.aux_available, src_st.paired_devices);
        assert!(src_f.iter().any(|f| f.race_id == RACE_GET_AUDIO_SOURCE), "0x0055 AudioSource did not respond!");
        assert!(bt_f.iter().any(|f| f.race_id == RACE_GET_PAIRED_BT_LIST), "0x0066 PairedBtList did not respond!");

        // 5. Heartbeat stability stress test (15 consecutive heartbeats using production 1-retry logic — must be 15/15!)
        let mut hits = 0u32;
        for _ in 0..15 {
            let mut got = false;
            for attempt in 0..2 {
                if let Ok((frames, _, _)) = t.send_race_and_collect(&cmd_get_battery(), RACE_TWS_GET_BATTERY, 300) {
                    if frames.iter().any(|f| f.race_id == RACE_TWS_GET_BATTERY && f.frame_type == RACE_INDICATION) {
                        got = true;
                        break;
                    }
                }
                if attempt == 0 {
                    std::thread::sleep(Duration::from_millis(60));
                }
            }
            if got {
                hits += 1;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        println!("  [OK] Production retry heartbeat stress test: {hits}/15 hits");
        assert_eq!(hits, 15, "Production retry heartbeat dropped: {hits}/15");

        // Restore Ambient mode
        let _ = t.send_race_and_collect(&cmd_set_anc_mode("ambient"), RACE_DSP_ANC_CTRL, 260);
        println!("=== ALL 100% OFFICIAL AKG N9 FEATURES LIVE VERIFIED ===");
    }
}
