#[cfg(windows)]
mod win_bt {
    use crate::protocol::{collect_race_response, RaceFrame, ReadChunk};
    use std::mem::{size_of, zeroed};
    use std::sync::Once;
    use std::time::{Duration, Instant};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Devices::Bluetooth::{
        BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindNextDevice,
        BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
    };
    use windows_sys::Win32::Networking::WinSock::{
        closesocket, connect, getsockopt, ioctlsocket, recv, select, send, setsockopt, socket,
        WSAGetLastError, WSAStartup, FD_SET, FIONBIO, INVALID_SOCKET, SOCKADDR, SOCKET,
        SOCKET_ERROR, SOCK_STREAM, SOL_SOCKET, SO_ERROR, SO_RCVTIMEO, SO_SNDTIMEO, TIMEVAL,
        WSADATA, WSAEINPROGRESS, WSAEWOULDBLOCK,
    };

    const AF_BTH: u16 = 32;
    const BTHPROTO_RFCOMM: i32 = 3;

    /// Official Airoha SPP RFCOMM UUID from `UuidTable.AIROHA_SPP_UUID` (`00000000-0000-0000-0099-AABBCCDDEEFF`)
    const AIROHA_SPP_GUID: GUID = GUID {
        data1: 0x0000_0000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0x00, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF],
    };

    /// Win32 `SOCKADDR_BTH` (`ws2bth.h` uses `#include <pshpack1.h>`, exact size = 30 bytes)
    #[repr(C, packed(1))]
    struct SockAddrBth {
        address_family: u16,
        bt_addr: u64,
        service_class_id: GUID,
        port: u32,
    }

    static WSA_INIT: Once = Once::new();
    static mut WSA_OK: bool = false;

    fn ensure_wsa() -> bool {
        WSA_INIT.call_once(|| unsafe {
            let mut wsa: WSADATA = zeroed();
            WSA_OK = WSAStartup(0x0202, &mut wsa) == 0;
        });
        unsafe { WSA_OK }
    }

    #[derive(Debug, Clone)]
    pub struct PairedAkgBt {
        pub name: String,
        pub bt_addr: u64,
        pub mac_str: String,
        pub connected: bool,
    }

    fn format_bt_addr(addr: u64) -> String {
        format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            (addr >> 40) & 0xFF,
            (addr >> 32) & 0xFF,
            (addr >> 24) & 0xFF,
            (addr >> 16) & 0xFF,
            (addr >> 8) & 0xFF,
            addr & 0xFF
        )
    }

    /// Instantaneous enumeration of paired AKG N9 Bluetooth devices (no inquiry scan lag).
    pub fn find_akg_bt_devices() -> Vec<PairedAkgBt> {
        let mut results = Vec::new();
        unsafe {
            let mut params: BLUETOOTH_DEVICE_SEARCH_PARAMS = zeroed();
            params.dwSize = size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32;
            params.fReturnAuthenticated = 1;
            params.fReturnRemembered = 1;
            params.fReturnConnected = 1;
            params.fReturnUnknown = 0;
            params.fIssueInquiry = 0;
            params.cTimeoutMultiplier = 0;

            let mut info: BLUETOOTH_DEVICE_INFO = zeroed();
            info.dwSize = size_of::<BLUETOOTH_DEVICE_INFO>() as u32;

            let h_find = BluetoothFindFirstDevice(&params, &mut info);
            if h_find.is_null() {
                return results;
            }

            loop {
                let end = info
                    .szName
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szName.len());
                let name = String::from_utf16_lossy(&info.szName[..end]);
                let upper = name.to_ascii_uppercase();
                if upper.contains("AKG N9") || upper.contains("AKG N5") {
                    let bt_addr = info.Address.Anonymous.ullLong;
                    results.push(PairedAkgBt {
                        name,
                        bt_addr,
                        mac_str: format_bt_addr(bt_addr),
                        connected: info.fConnected != 0,
                    });
                }

                info = zeroed();
                info.dwSize = size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
                if BluetoothFindNextDevice(h_find, &mut info) == 0 {
                    break;
                }
            }
            BluetoothFindDeviceClose(h_find);
        }
        // Prefer actively connected Bluetooth devices first
        results.sort_by(|a, b| b.connected.cmp(&a.connected));
        results
    }

    pub struct BluetoothTransport {
        sock: Option<SOCKET>,
        pub device_mac: Option<String>,
        pub device_name: Option<String>,
    }

    impl Drop for BluetoothTransport {
        fn drop(&mut self) {
            self.disconnect();
        }
    }

    impl BluetoothTransport {
        pub fn new() -> Self {
            Self {
                sock: None,
                device_mac: None,
                device_name: None,
            }
        }

        pub fn is_open(&self) -> bool {
            self.sock.is_some()
        }

        pub fn is_device_still_connected(&self) -> bool {
            let Some(mac) = &self.device_mac else {
                return false;
            };
            find_akg_bt_devices()
                .iter()
                .any(|d| d.connected && &d.mac_str == mac)
        }

        pub fn disconnect(&mut self) {
            if let Some(s) = self.sock.take() {
                unsafe {
                    closesocket(s);
                }
            }
            self.device_mac = None;
            self.device_name = None;
        }

        /// Connect to an actively connected (or optionally paired) AKG N9 via Win32 RFCOMM SPP (`Airoha_APP`).
        pub fn ensure_connected(&mut self, allow_unconnected_wake: bool) -> bool {
            if self.sock.is_some() {
                return true;
            }
            if !ensure_wsa() {
                return false;
            }

            let candidates = find_akg_bt_devices();
            let target = candidates
                .into_iter()
                .find(|d| d.connected || allow_unconnected_wake);
            let Some(dev) = target else {
                return false;
            };

            unsafe {
                let s = socket(AF_BTH as i32, SOCK_STREAM, BTHPROTO_RFCOMM);
                if s == INVALID_SOCKET {
                    return false;
                }

                // Put socket in non-blocking mode for bounded connect timeout (2.2s)
                let mut nonblocking: u32 = 1;
                let _ = ioctlsocket(s, FIONBIO, &mut nonblocking);

                let addr = SockAddrBth {
                    address_family: AF_BTH,
                    bt_addr: dev.bt_addr,
                    service_class_id: AIROHA_SPP_GUID,
                    port: 0, // Auto SDP resolve for Airoha_APP UUID
                };

                let rc = connect(
                    s,
                    (&addr as *const SockAddrBth) as *const SOCKADDR,
                    size_of::<SockAddrBth>() as i32,
                );

                let mut connected_ok = rc == 0;
                if !connected_ok {
                    let err = WSAGetLastError();
                    if err == WSAEWOULDBLOCK || err == WSAEINPROGRESS {
                        // Wait up to 2200ms for async non-blocking RFCOMM connect to complete
                        let mut write_fds: FD_SET = zeroed();
                        write_fds.fd_count = 1;
                        write_fds.fd_array[0] = s;
                        let mut err_fds: FD_SET = zeroed();
                        err_fds.fd_count = 1;
                        err_fds.fd_array[0] = s;
                        let tv = TIMEVAL {
                            tv_sec: 2,
                            tv_usec: 200_000,
                        };
                        let sel = select(0, std::ptr::null_mut(), &mut write_fds, &mut err_fds, &tv);
                        if sel > 0 && write_fds.fd_count > 0 && err_fds.fd_count == 0 {
                            let mut so_err: i32 = 0;
                            let mut so_len: i32 = size_of::<i32>() as i32;
                            let gok = getsockopt(
                                s,
                                SOL_SOCKET,
                                SO_ERROR,
                                (&mut so_err as *mut i32) as *mut u8,
                                &mut so_len,
                            );
                            if gok == 0 && so_err == 0 {
                                connected_ok = true;
                            }
                        }
                    }
                }

                if connected_ok {
                    // Restore blocking mode after bounded non-blocking connect so large PEQ frames
                    // cannot falsely fail with WSAEWOULDBLOCK, and apply bounded send/recv timeouts.
                    let mut blocking: u32 = 0;
                    let _ = ioctlsocket(s, FIONBIO, &mut blocking);
                    let io_timeout_ms: u32 = 800;
                    let _ = setsockopt(
                        s,
                        SOL_SOCKET,
                        SO_SNDTIMEO,
                        (&io_timeout_ms as *const u32) as *const u8,
                        size_of::<u32>() as i32,
                    );
                    let _ = setsockopt(
                        s,
                        SOL_SOCKET,
                        SO_RCVTIMEO,
                        (&io_timeout_ms as *const u32) as *const u8,
                        size_of::<u32>() as i32,
                    );
                    self.sock = Some(s);
                    self.device_mac = Some(dev.mac_str);
                    self.device_name = Some(dev.name);
                    true
                } else {
                    closesocket(s);
                    false
                }
            }
        }

        pub fn drain_buffer(&mut self) {
            let Some(s) = self.sock else { return };
            let mut tmp = [0u8; 512];
            for _ in 0..8 {
                let ready = unsafe {
                    let mut rfds: FD_SET = zeroed();
                    rfds.fd_count = 1;
                    rfds.fd_array[0] = s;
                    let tv = TIMEVAL {
                        tv_sec: 0,
                        tv_usec: 5_000,
                    };
                    select(0, &mut rfds, std::ptr::null_mut(), std::ptr::null_mut(), &tv)
                };
                if ready <= 0 {
                    break;
                }
                let n = unsafe { recv(s, tmp.as_mut_ptr(), tmp.len() as i32, 0) };
                if n <= 0 {
                    if n == 0 {
                        self.disconnect();
                    }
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
            if !self.ensure_connected(false) {
                return Err("BT_NOT_CONNECTED".to_string());
            }
            if race_cmd.is_empty() || race_cmd.len() > 2048 {
                return Err("INVALID_RACE_LEN".to_string());
            }

            self.drain_buffer();

            let Some(s) = self.sock else {
                return Err("BT_NOT_CONNECTED".to_string());
            };
            let start = Instant::now();

            // Write full RACE frame atomically over RFCOMM stream (handle partial sends & WSAEWOULDBLOCK cleanly)
            let send_deadline = Instant::now() + Duration::from_millis(800);
            let mut sent = 0usize;
            while sent < race_cmd.len() {
                let n = unsafe {
                    send(
                        s,
                        race_cmd[sent..].as_ptr(),
                        (race_cmd.len() - sent) as i32,
                        0,
                    )
                };
                if n == SOCKET_ERROR || n < 0 {
                    let err = unsafe { WSAGetLastError() };
                    if err == WSAEWOULDBLOCK && Instant::now() < send_deadline {
                        let rem = send_deadline.saturating_duration_since(Instant::now());
                        let wait_us = rem.as_micros().clamp(5_000, 40_000) as i32;
                        let ready = unsafe {
                            let mut wfds: FD_SET = zeroed();
                            wfds.fd_count = 1;
                            wfds.fd_array[0] = s;
                            let tv = TIMEVAL {
                                tv_sec: 0,
                                tv_usec: wait_us,
                            };
                            select(0, std::ptr::null_mut(), &mut wfds, std::ptr::null_mut(), &tv)
                        };
                        if ready >= 0 {
                            continue;
                        }
                    }
                    self.disconnect();
                    return Err("BT_WRITE_FAILED".to_string());
                }
                if n == 0 {
                    self.disconnect();
                    return Err("BT_WRITE_FAILED".to_string());
                }
                sent += n as usize;
            }

            let res = collect_race_response(race_cmd, target_race_id, timeout_ms, start, |rem, buf| {
                let wait_us = rem.as_micros().clamp(5_000, 40_000) as i32;
                let ready = unsafe {
                    let mut rfds: FD_SET = zeroed();
                    rfds.fd_count = 1;
                    rfds.fd_array[0] = s;
                    let tv = TIMEVAL {
                        tv_sec: 0,
                        tv_usec: wait_us,
                    };
                    select(0, &mut rfds, std::ptr::null_mut(), std::ptr::null_mut(), &tv)
                };
                if ready < 0 {
                    return ReadChunk::Err("BT_READ_FAILED");
                }
                if ready == 0 {
                    return ReadChunk::Idle;
                }
                let n = unsafe { recv(s, buf.as_mut_ptr(), buf.len() as i32, 0) };
                if n <= 0 {
                    return ReadChunk::Err("BT_READ_FAILED");
                }
                ReadChunk::Data(n as usize)
            });
            if res.is_err() {
                self.disconnect();
            }
            res
        }
    }
}

#[cfg(windows)]
pub use win_bt::BluetoothTransport;
#[cfg(all(test, windows))]
pub use win_bt::find_akg_bt_devices;

#[cfg(all(test, windows))]
mod bt_live_tests {
    use super::*;
    use crate::protocol::*;

    #[test]
    #[ignore]
    fn live_bt_rfcomm_probe() {
        let devs = find_akg_bt_devices();
        println!("Paired AKG BT devices: {:?}", devs);
        assert!(!devs.is_empty(), "No paired AKG N9 Bluetooth device found!");

        let mut bt = BluetoothTransport::new();
        assert!(
            bt.ensure_connected(true),
            "Failed to open Win32 RFCOMM SPP socket to Airoha_APP UUID!"
        );
        println!(
            "BT RFCOMM Connected! name={:?} mac={:?}",
            bt.device_name, bt.device_mac
        );

        let mut st = DeviceState::default();
        for (label, cmd, rid, ms) in [
            ("Battery", cmd_get_battery(), RACE_TWS_GET_BATTERY, 600u64),
            ("HeadsetFW", cmd_get_headset_fw(), RACE_FOTA_GET_VERSION, 600),
            ("ColorIndex", cmd_get_color_index(), RACE_GET_COLOR_INDEX, 500),
            ("ANC", cmd_get_anc_status(), RACE_MMI_GET_ENUM, 400),
            ("AudioSource", cmd_get_audio_source(), RACE_GET_AUDIO_SOURCE, 400),
            ("PairedBT", cmd_get_paired_bt_list(), RACE_GET_PAIRED_BT_LIST, 600),
        ] {
            let res = bt.send_race_and_collect(&cmd, rid, ms);
            match res {
                Ok((frames, _, lat)) => {
                    for f in &frames {
                        apply_frame(&mut st, f);
                    }
                    println!("  [OK] {label:<12} ({lat:>3}ms) frames={:02X?}", frames);
                }
                Err(e) => println!("  [ERR] {label:<12}: {e}"),
            }
        }
        println!(
            "Parsed BT State: bat={:?}% fw={} color={} (auto={}) anc={} src={} peers={:?}",
            st.battery,
            st.firmware_headset,
            st.color,
            st.color_auto,
            st.anc_mode,
            st.active_source,
            st.paired_devices
        );
        assert!(st.battery.is_some(), "Did not receive battery over BT RFCOMM!");
        assert_ne!(st.firmware_headset, "--", "Did not receive Headset FW over BT RFCOMM!");
        assert!(st.color_auto, "Did not auto-detect color over BT RFCOMM!");

        // Live write + readback verification over pure Windows Bluetooth RFCOMM!
        let orig_anc = st.anc_mode.clone();
        // 1. ANC mode toggle over BT (respects headset off-head wear sensor status=0x01 lock)
        let (r1, _, lat1) = bt.send_race_and_collect(&cmd_set_anc_mode("ambient"), RACE_DSP_ANC_CTRL, 400).unwrap();
        let anc_status = r1.iter().find(|f| f.race_id == RACE_DSP_ANC_CTRL).unwrap().payload[0];
        assert!(anc_status == 0 || anc_status == 1, "Unexpected ANC status 0x{anc_status:02X}");
        if anc_status == 0 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let (r2, _, _) = bt.send_race_and_collect(&cmd_get_anc_status(), RACE_MMI_GET_ENUM, 400).unwrap();
            assert_eq!(r2.iter().find(|f| f.race_id == RACE_MMI_GET_ENUM && f.payload[0] == 5).unwrap().payload[3], 10);
            println!("  [OK] BT ANC -> ambient ({lat1}ms, readback verified)");
            let _ = bt.send_race_and_collect(&cmd_set_anc_mode(&orig_anc), RACE_DSP_ANC_CTRL, 400);
        } else {
            println!("  [OK] BT ANC command acknowledged ({lat1}ms, status=0x01 off-head wear-sensor lock)");
        }

        // 2. Official Sound Level Optimizer (AudioLimiter 0x0050 / 0x0051) over BT
        let (al0, _, _) = bt.send_race_and_collect(&cmd_get_audio_limiter(), RACE_GET_AUDIO_LIMITER, 400).unwrap();
        let orig_al = al0.iter().find(|f| f.race_id == RACE_GET_AUDIO_LIMITER).unwrap().payload[1] != 0;
        let (al_w, _, _) = bt.send_race_and_collect(&cmd_set_audio_limiter(!orig_al), RACE_SET_AUDIO_LIMITER, 400).unwrap();
        assert_eq!(al_w.iter().find(|f| f.race_id == RACE_SET_AUDIO_LIMITER).unwrap().payload[0], 0);
        let (al1, _, _) = bt.send_race_and_collect(&cmd_get_audio_limiter(), RACE_GET_AUDIO_LIMITER, 400).unwrap();
        assert_eq!(al1.iter().find(|f| f.race_id == RACE_GET_AUDIO_LIMITER).unwrap().payload[1] != 0, !orig_al);
        let _ = bt.send_race_and_collect(&cmd_set_audio_limiter(orig_al), RACE_SET_AUDIO_LIMITER, 400);
        println!("  [OK] BT Sound Level Optimizer (0x0050/0x0051) write+readback verified");

        // 3. Official Call Audio Profile (8=Entertainment / 9=Call) over BT
        let (cp_w, _, _) = bt.send_race_and_collect(&cmd_set_voice_eq_mode(9), RACE_SET_MMI_COMMON_CFG, 400).unwrap();
        assert_eq!(cp_w.iter().find(|f| f.race_id == RACE_SET_MMI_COMMON_CFG).unwrap().payload[0], 0);
        let (cp_r, _, _) = bt.send_race_and_collect(&cmd_get_voice_eq_mode(), RACE_GET_MMI_COMMON_CFG, 400).unwrap();
        assert_eq!(cp_r.iter().find(|f| f.race_id == RACE_GET_MMI_COMMON_CFG).unwrap().payload[5], 9);
        let _ = bt.send_race_and_collect(&cmd_set_voice_eq_mode(8), RACE_SET_MMI_COMMON_CFG, 400);
        println!("  [OK] BT Call Audio Profile (8/9) write+readback verified");

        // 4. Official Spatial 3D (1=Music, 2=Movie, 3=Game) over BT
        let (sp0, _, _) = bt.send_race_and_collect(&cmd_get_spatial_3d(), RACE_GET_3D_SPATIAL, 400).unwrap();
        let spf0 = sp0.iter().find(|f| f.race_id == RACE_GET_3D_SPATIAL).unwrap();
        let (orig_sp_on, orig_sp_mode) = (spf0.payload[1] != 0, spf0.payload[2].clamp(1, 3));
        let (sp_w, _, _) = bt.send_race_and_collect(&cmd_set_spatial_3d(true, 2), RACE_SET_3D_SPATIAL, 400).unwrap();
        assert_eq!(sp_w.iter().find(|f| f.race_id == RACE_SET_3D_SPATIAL).unwrap().payload[0], 0);
        let (sp1, _, _) = bt.send_race_and_collect(&cmd_get_spatial_3d(), RACE_GET_3D_SPATIAL, 400).unwrap();
        let spf1 = sp1.iter().find(|f| f.race_id == RACE_GET_3D_SPATIAL).unwrap();
        assert_eq!((spf1.payload[1], spf1.payload[2]), (1, 2));
        let _ = bt.send_race_and_collect(&cmd_set_spatial_3d(orig_sp_on, orig_sp_mode), RACE_SET_3D_SPATIAL, 400);
        println!("  [OK] BT Spatial 3D (1=Music/2=Movie/3=Game) write+readback verified");

        // 5. Official L/R Balance (84..116, center 100) over BT
        let (bal0, _, _) = bt.send_race_and_collect(&cmd_get_lr_balance(), RACE_GET_LR_BALANCE, 400).unwrap();
        let balf0 = bal0.iter().find(|f| f.race_id == RACE_GET_LR_BALANCE).unwrap();
        let (orig_bal_on, orig_bal) = (balf0.payload[1] != 0, balf0.payload[2].clamp(84, 116));
        let (bal_w, _, _) = bt.send_race_and_collect(&cmd_set_lr_balance(true, 108), RACE_SET_LR_BALANCE, 400).unwrap();
        assert_eq!(bal_w.iter().find(|f| f.race_id == RACE_SET_LR_BALANCE).unwrap().payload[0], 0);
        let (bal1, _, _) = bt.send_race_and_collect(&cmd_get_lr_balance(), RACE_GET_LR_BALANCE, 400).unwrap();
        let balf1 = bal1.iter().find(|f| f.race_id == RACE_GET_LR_BALANCE).unwrap();
        assert_eq!((balf1.payload[1], balf1.payload[2]), (1, 108));
        let _ = bt.send_race_and_collect(&cmd_set_lr_balance(orig_bal_on, orig_bal), RACE_SET_LR_BALANCE, 400);
        println!("  [OK] BT L/R Balance (84..116) write+readback verified");

        // 6. Burst real-time 10-band PEQ (5x consecutive 480+ byte frames!) to verify blocking RFCOMM send
        for i in 0..5 {
            let cat = if i % 2 == 0 { 9 } else { 7 };
            let peq = cmd_set_realtime_peq(&preset_gains_for_category(cat));
            let (peq_r, _, peq_lat) = bt.send_race_and_collect(&peq, RACE_DSP_REALTIME_PEQ, 800).unwrap();
            assert_eq!(peq_r.iter().find(|f| f.race_id == RACE_DSP_REALTIME_PEQ).unwrap().payload[0], 0);
            println!("  [OK] BT 10-band PEQ burst {}/5 ({}B, {peq_lat}ms, status=0x00)", i + 1, peq.len());
        }
        println!("=== WINDOWS BLUETOOTH RFCOMM FULL WRITE+READBACK VERIFIED ===");
    }
}
