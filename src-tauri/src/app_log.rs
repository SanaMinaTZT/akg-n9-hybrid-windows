use serde::Serialize;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const LOG_FILE_NAME: &str = "akg.log";
const LOG_BACKUP_NAME: &str = "akg.log.1";
const LOG_MAX_BYTES: u64 = 1_048_576; // 1 MiB per file, 1 rotated backup (<= 2 MiB total)
const RING_MAX_LINES: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogInfo {
    pub log_dir: String,
    pub log_path: String,
    pub writable: bool,
    pub file_size_bytes: u64,
}

struct LogInner {
    dir: Option<PathBuf>,
    path: Option<PathBuf>,
    writable: bool,
    ring: VecDeque<String>,
}

#[derive(Clone)]
pub struct AppLogger {
    inner: Arc<Mutex<LogInner>>,
}

/// Ordered candidate directories so logging works cleanly on any Windows PC,
/// including Unicode usernames, redirected `%LOCALAPPDATA%`, or restricted temp environments.
pub fn candidate_log_dirs(
    tauri_local_data: Option<PathBuf>,
    env_local_appdata: Option<PathBuf>,
    temp_dir: PathBuf,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = tauri_local_data {
        out.push(p.join("logs"));
    }
    if let Some(p) = env_local_appdata {
        let cand = p.join("com.openakg.n9hybrid.windows").join("logs");
        if !out.contains(&cand) {
            out.push(cand);
        }
    }
    let fallback = temp_dir.join("akg-n9-hybrid-windows").join("logs");
    if !out.contains(&fallback) {
        out.push(fallback);
    }
    out
}

fn try_prepare_writable_dir(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let log_path = dir.join(LOG_FILE_NAME);
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .is_ok()
}

/// Redacts colon-separated Bluetooth MAC addresses (`AA:BB:CC:DD:EE:FF` -> `AA:BB:**:**:EE:FF`)
/// so users can safely attach logs or diagnostic summaries to public GitHub Issues.
pub fn redact_macs(input: &str) -> String {
    let bytes = input.as_bytes();
    if bytes.len() < 17 {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 17 <= bytes.len() && is_mac_slice(&bytes[i..i + 17]) {
            out.push_str(&input[i..i + 6]); // "AA:BB:"
            out.push_str("**:**");
            out.push_str(&input[i + 11..i + 17]); // ":EE:FF"
            i += 17;
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn is_mac_slice(s: &[u8]) -> bool {
    if s.len() != 17 {
        return false;
    }
    for (idx, &b) in s.iter().enumerate() {
        if matches!(idx, 2 | 5 | 8 | 11 | 14) {
            if b != b':' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn rotate_if_needed(log_path: &Path, incoming_len: u64, max_bytes: u64) {
    let cur_len = fs::metadata(log_path).map(|m| m.len()).unwrap_or(0);
    if cur_len + incoming_len <= max_bytes {
        return;
    }
    let backup = log_path.with_file_name(LOG_BACKUP_NAME);
    let _ = fs::remove_file(&backup);
    let _ = fs::rename(log_path, &backup);
}

#[cfg(windows)]
fn now_timestamp() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
    )
}

#[cfg(not(windows))]
fn now_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("unix:{secs}")
}

/// Returns a username-safe path display for public GitHub Issue snippets.
pub fn sanitize_log_path_for_report(path: &Path, writable: bool) -> String {
    if !writable {
        return "in-memory only (disk path unavailable)".to_string();
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(LOG_FILE_NAME);
    if path.to_string_lossy().contains("com.openakg.n9hybrid.windows") {
        format!("%LOCALAPPDATA%\\com.openakg.n9hybrid.windows\\logs\\{file_name}")
    } else {
        format!("%TEMP%\\akg-n9-hybrid-windows\\logs\\{file_name}")
    }
}

impl AppLogger {
    pub fn init(tauri_local_data: Option<PathBuf>) -> Self {
        let env_local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let candidates = candidate_log_dirs(tauri_local_data, env_local, std::env::temp_dir());
        let mut chosen_dir: Option<PathBuf> = None;
        let mut chosen_path: Option<PathBuf> = None;
        let mut writable = false;

        for dir in candidates {
            if try_prepare_writable_dir(&dir) {
                chosen_path = Some(dir.join(LOG_FILE_NAME));
                chosen_dir = Some(dir);
                writable = true;
                break;
            }
        }

        let logger = Self {
            inner: Arc::new(Mutex::new(LogInner {
                dir: chosen_dir,
                path: chosen_path,
                writable,
                ring: VecDeque::with_capacity(RING_MAX_LINES),
            })),
        };
        logger.info("startup", &format!("Logger initialized (disk_writable={writable})"));
        logger
    }

    pub fn info(&self, tag: &str, msg: &str) {
        self.write("INFO", tag, msg);
    }

    pub fn warn(&self, tag: &str, msg: &str) {
        self.write("WARN", tag, msg);
    }

    pub fn error(&self, tag: &str, msg: &str) {
        self.write("ERROR", tag, msg);
    }

    fn write(&self, level: &str, tag: &str, msg: &str) {
        let clean = redact_macs(msg).replace(['\r', '\n'], " ");
        let line = format!("[{}] [{}] [{}] {}", now_timestamp(), level, tag, clean);
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.ring.len() >= RING_MAX_LINES {
            guard.ring.pop_front();
        }
        guard.ring.push_back(line.clone());

        if let Some(ref path) = guard.path {
            let line_with_nl = format!("{line}\r\n");
            rotate_if_needed(path, line_with_nl.len() as u64, LOG_MAX_BYTES);
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                if f.write_all(line_with_nl.as_bytes()).is_ok() {
                    guard.writable = true;
                    return;
                }
            }
            guard.writable = false;
        }
    }

    pub fn info_snapshot(&self) -> LogInfo {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let file_size_bytes = guard
            .path
            .as_ref()
            .and_then(|p| fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);
        LogInfo {
            log_dir: guard
                .dir
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            log_path: guard
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            writable: guard.writable,
            file_size_bytes,
        }
    }

    pub fn dir_path(&self) -> Option<PathBuf> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.dir.clone()
    }

    pub fn recent_lines(&self, limit: usize) -> Vec<String> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let skip = guard.ring.len().saturating_sub(limit);
        guard.ring.iter().skip(skip).cloned().collect()
    }

    pub fn report_log_location(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match &guard.path {
            Some(p) => sanitize_log_path_for_report(p, guard.writable),
            None => "in-memory only (disk path unavailable)".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_candidate_log_dirs_fallback_order_and_dedup() {
        let tauri_dir = PathBuf::from(r"X:\Local\com.openakg.n9hybrid.windows");
        let env_dir = PathBuf::from(r"X:\Local");
        let temp_dir = PathBuf::from(r"X:\Temp");
        let dirs = candidate_log_dirs(Some(tauri_dir), Some(env_dir), temp_dir);
        assert_eq!(dirs.len(), 2);
        assert_eq!(dirs[0], PathBuf::from(r"X:\Local\com.openakg.n9hybrid.windows\logs"));
        assert_eq!(dirs[1], PathBuf::from(r"X:\Temp\akg-n9-hybrid-windows\logs"));

        let fallback_only = candidate_log_dirs(None, None, PathBuf::from(r"Y:\Tmp"));
        assert_eq!(fallback_only, vec![PathBuf::from(r"Y:\Tmp\akg-n9-hybrid-windows\logs")]);
    }

    #[test]
    fn test_redact_macs_masks_middle_octets_only() {
        assert_eq!(
            redact_macs("BT SPP (00:A4:1C:AF:B4:B4) linked"),
            "BT SPP (00:A4:**:**:B4:B4) linked"
        );
        assert_eq!(
            redact_macs("no mac here: 12:34:56 or zz:aa:bb:cc:dd:ee"),
            "no mac here: 12:34:56 or zz:aa:bb:cc:dd:ee"
        );
    }

    #[test]
    fn test_rotate_if_needed_moves_file_to_backup() {
        let base = std::env::temp_dir().join(format!(
            "akg_log_rotate_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let log_path = base.join(LOG_FILE_NAME);
        fs::write(&log_path, b"0123456789abcdef").unwrap();

        rotate_if_needed(&log_path, 4, 16);
        assert!(!log_path.exists());
        let backup = base.join(LOG_BACKUP_NAME);
        assert!(backup.exists());
        assert_eq!(fs::read(&backup).unwrap(), b"0123456789abcdef");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_sanitize_log_path_hides_windows_username() {
        let p = Path::new(r"C:\Users\Alice\AppData\Local\com.openakg.n9hybrid.windows\logs\akg.log");
        assert_eq!(
            sanitize_log_path_for_report(p, true),
            r"%LOCALAPPDATA%\com.openakg.n9hybrid.windows\logs\akg.log"
        );
        assert_eq!(
            sanitize_log_path_for_report(p, false),
            "in-memory only (disk path unavailable)"
        );
    }
}
