//! PlayStation Center.
//! - PS5 status on the LAN: the console answers a read-only "SRCH" discovery query
//!   (UDP 9302, the same query the official Remote Play app sends). No login, no
//!   credentials, no wake-up, no control: only power state, name and firmware.
//!   The format is not officially documented by Sony: shown as experimental.
//! - PS Remote Play: the official Sony client is launched and managed as a window
//!   (focus, maximize, close). Its video stream is never intercepted.
//! - DualSense: detected through Windows Plug and Play (Sony VID 054C).

use serde::Serialize;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct Console {
    pub ip: String,
    pub status_code: u32,
    /// "on" | "standby" | "unknown"
    pub state: String,
    pub host_name: String,
    pub host_type: String,
    pub host_id: String,
    pub system_version: String,
    pub running_app: String,
}

pub fn parse_discovery(ip: &str, msg: &str) -> Option<Console> {
    let mut lines = msg.lines();
    let first = lines.next()?;
    if !first.starts_with("HTTP/1.1") {
        return None;
    }
    let code: u32 = first.split_whitespace().nth(1)?.parse().ok()?;
    let mut c = Console {
        ip: ip.into(),
        status_code: code,
        state: match code {
            200 => "on".into(),
            620 => "standby".into(),
            _ => "unknown".into(),
        },
        ..Default::default()
    };
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            let v = v.trim().to_string();
            match k.trim() {
                "host-name" => c.host_name = v,
                "host-type" => c.host_type = v,
                "host-id" => c.host_id = v,
                "system-version" => c.system_version = v,
                "running-app-name" => c.running_app = v,
                _ => {}
            }
        }
    }
    Some(c)
}

/// Broadcast (and optional unicast to `ip`) a discovery query; collect answers for `wait_ms`.
pub fn discover(ip: &str, wait_ms: u64) -> Result<Vec<Console>, String> {
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    sock.set_broadcast(true).map_err(|e| e.to_string())?;
    sock.set_read_timeout(Some(Duration::from_millis(200))).ok();
    let q = b"SRCH * HTTP/1.1\ndevice-discovery-protocol-version:00030010\n";
    let _ = sock.send_to(q, "255.255.255.255:9302");
    if !ip.is_empty() {
        let _ = sock.send_to(q, format!("{ip}:9302"));
    }
    let mut out: Vec<Console> = Vec::new();
    let start = Instant::now();
    let mut buf = [0u8; 2048];
    while start.elapsed() < Duration::from_millis(wait_ms) {
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            let msg = String::from_utf8_lossy(&buf[..n]);
            if let Some(c) = parse_discovery(&from.ip().to_string(), &msg) {
                if !out.iter().any(|x| x.ip == c.ip) {
                    out.push(c);
                }
            }
        }
    }
    Ok(out)
}

// ------------------------------------------------------------ Remote Play client

pub const RP_CANDIDATES: &[&str] = &[
    r"C:\Program Files (x86)\Sony\PS Remote Play\RemotePlay.exe",
    r"C:\Program Files\Sony\PS Remote Play\RemotePlay.exe",
];
pub const RP_DOWNLOAD: &str = "https://remoteplay.dl.playstation.net/remoteplay/lang/fr/index.html";

pub fn find_client(configured: &str) -> Option<String> {
    if !configured.is_empty() && std::path::Path::new(configured).exists() {
        return Some(configured.into());
    }
    RP_CANDIDATES.iter().find(|p| std::path::Path::new(p).exists()).map(|s| s.to_string())
}

#[derive(Serialize, Clone, Default)]
pub struct RpWindow {
    pub hwnd: isize,
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct RemotePlayStatus {
    pub installed: bool,
    pub exe: String,
    pub running: bool,
    pub pid: Option<u32>,
    pub window: Option<RpWindow>,
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub mem_mb: Option<f64>,
    pub download_url: String,
}

pub fn rp_pid() -> Option<u32> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
    let mut sys = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()));
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes().iter().find(|(_, p)| p.name().to_string_lossy().eq_ignore_ascii_case("RemotePlay.exe")).map(|(pid, _)| pid.as_u32())
}

/// Biggest visible top-level window of a process.
pub fn main_window(pid: u32) -> Option<RpWindow> {
    use windows::Win32::Foundation::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    struct Ctx {
        pid: u32,
        best: Option<(HWND, i32)>,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let ctx = &mut *(l.0 as *mut Ctx);
        let mut p = 0u32;
        GetWindowThreadProcessId(h, Some(&mut p));
        if p == ctx.pid && IsWindowVisible(h).as_bool() {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let area = (r.right - r.left) * (r.bottom - r.top);
            if ctx.best.map(|b| area > b.1).unwrap_or(true) {
                ctx.best = Some((h, area));
            }
        }
        windows::core::BOOL(1)
    }
    let mut ctx = Ctx { pid, best: None };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    let (h, _) = ctx.best?;
    unsafe {
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(h, &mut buf);
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        Some(RpWindow {
            hwnd: h.0 as isize,
            title: String::from_utf16_lossy(&buf[..n as usize]),
            width: r.right - r.left,
            height: r.bottom - r.top,
            maximized: IsZoomed(h).as_bool(),
        })
    }
}

pub fn window_action(action: &str) -> Result<(), String> {
    use windows::Win32::Foundation::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let pid = rp_pid().ok_or("PS Remote Play n'est pas lancé")?;
    let w = main_window(pid).ok_or("Fenêtre PS Remote Play introuvable")?;
    let h = HWND(w.hwnd as *mut _);
    unsafe {
        match action {
            "focus" => {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
            "maximize" => {
                let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                let _ = SetForegroundWindow(h);
            }
            "close" => {
                PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|e| e.to_string())?;
            }
            _ => return Err(format!("Action inconnue : {action}")),
        }
    }
    Ok(())
}

pub fn set_priority(high: bool) -> Result<(), String> {
    let p = if high { "High" } else { "Normal" };
    crate::util::powershell(&format!("Get-Process RemotePlay -ErrorAction Stop | ForEach-Object {{ $_.PriorityClass = '{p}' }}")).map(|_| ())
}

// ------------------------------------------------------------ DualSense

#[derive(Serialize, Clone, Default)]
pub struct Controller {
    pub name: String,
    pub model: String,
    pub connection: String,
    pub status: String,
}

pub fn controllers() -> Vec<Controller> {
    let script = "Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match 'VID_054C|054C_PID|VID&0002054C' } | Select-Object FriendlyName,InstanceId,Status,Class | ConvertTo-Json -Compress";
    let Ok(s) = crate::util::powershell(script) else { return vec![] };
    let v: serde_json::Value = serde_json::from_str(s.trim()).unwrap_or_default();
    let arr = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => vec![],
    };
    let mut out: Vec<Controller> = Vec::new();
    for d in arr {
        let id = d["InstanceId"].as_str().unwrap_or("").to_uppercase();
        let model = if id.contains("0CE6") {
            "DualSense"
        } else if id.contains("0DF2") {
            "DualSense Edge"
        } else if id.contains("09CC") || id.contains("05C4") {
            "DualShock 4"
        } else {
            continue;
        };
        let connection = if id.starts_with("BTH") || id.contains("{00001124") { "Bluetooth" } else { "USB" };
        if out.iter().any(|c| c.model == model && c.connection == connection) {
            continue;
        }
        out.push(Controller {
            name: d["FriendlyName"].as_str().unwrap_or("").into(),
            model: model.into(),
            connection: connection.into(),
            status: d["Status"].as_str().unwrap_or("").into(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_standby() {
        let m = "HTTP/1.1 620 Server Standby\nhost-id:ABCDEF\nhost-type:PS5\nhost-name:PS5-123\nhost-request-port:997\ndevice-discovery-protocol-version:00030010\nsystem-version:09060000\n";
        let c = parse_discovery("192.168.1.20", m).unwrap();
        assert_eq!(c.state, "standby");
        assert_eq!(c.host_type, "PS5");
        assert_eq!(c.host_name, "PS5-123");
        assert_eq!(c.system_version, "09060000");
    }
    #[test]
    fn parse_on() {
        let c = parse_discovery("1.2.3.4", "HTTP/1.1 200 Ok\nhost-type:PS5\n").unwrap();
        assert_eq!(c.state, "on");
        assert!(parse_discovery("1.2.3.4", "garbage").is_none());
    }
}
