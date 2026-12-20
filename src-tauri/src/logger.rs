//! Structured (JSON lines) logger written to %APPDATA%\MyControlCenter\logs.
//! Keeps the last entries in memory for the Settings > Logs view.

use serde::Serialize;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::Mutex;

#[derive(Clone, Serialize)]
pub struct LogEntry {
    pub ts: i64,
    pub level: &'static str,
    pub module: String,
    pub message: String,
}

static RECENT: Mutex<VecDeque<LogEntry>> = Mutex::new(VecDeque::new());
const MAX_RECENT: usize = 500;

fn log_path() -> std::path::PathBuf {
    let dir = crate::util::app_data_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("mcc-{}.log", chrono::Local::now().format("%Y-%m-%d")))
}

pub fn log(level: &'static str, module: &str, message: impl Into<String>) {
    let e = LogEntry {
        ts: crate::util::now_ms(),
        level,
        module: module.to_string(),
        message: message.into(),
    };
    if let Ok(line) = serde_json::to_string(&e) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path()) {
            let _ = writeln!(f, "{line}");
        }
    }
    if let Ok(mut r) = RECENT.lock() {
        r.push_back(e);
        while r.len() > MAX_RECENT {
            r.pop_front();
        }
    }
}

pub fn info(module: &str, msg: impl Into<String>) {
    log("info", module, msg)
}
pub fn warn(module: &str, msg: impl Into<String>) {
    log("warn", module, msg)
}
pub fn error(module: &str, msg: impl Into<String>) {
    log("error", module, msg)
}

pub fn recent() -> Vec<LogEntry> {
    RECENT.lock().map(|r| r.iter().cloned().collect()).unwrap_or_default()
}

/// Delete log files older than `days`.
pub fn purge_old(days: u32) {
    let dir = crate::util::app_data_dir().join("logs");
    let limit = std::time::SystemTime::now() - std::time::Duration::from_secs(days as u64 * 86400);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for f in rd.flatten() {
            if let Ok(m) = f.metadata() {
                if m.modified().map(|t| t < limit).unwrap_or(false) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    }
}
