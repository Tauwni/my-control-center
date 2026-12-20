//! LibreHardwareMonitor integration through its documented built-in web server
//! ("Options > Remote Web Server > Run", JSON tree at /data.json).

use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Sensor {
    /// Hardware name, e.g. "AMD Ryzen 5 5600X"
    pub hardware: String,
    /// cpu | gpu | ram | storage | motherboard | superio | network | fan | other
    pub hw_kind: String,
    /// Group label from LHM, e.g. "Temperatures", "Load", "Clocks", "Fans", "Powers"
    pub group: String,
    pub name: String,
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: String,
    /// LHM SensorId when exposed (e.g. "/amdcpu/0/temperature/2")
    pub id: String,
}

/// Parse "45,3 °C" / "1 234.5 MHz" / "12.0 %" into (number, unit).
pub fn parse_value(s: &str) -> (Option<f64>, String) {
    let s = s.trim();
    if s.is_empty() || s == "-" {
        return (None, String::new());
    }
    let mut num = String::new();
    let mut rest_start = s.len();
    for (i, ch) in s.char_indices() {
        if ch.is_ascii_digit() || ch == '-' || ch == '.' {
            num.push(ch);
        } else if ch == ',' {
            num.push('.');
        } else if ch == ' ' || ch == '\u{a0}' || ch == '\u{202f}' {
            // thousands separator or separator before unit: peek next char
            let next = s[i + ch.len_utf8()..].chars().next();
            if next.map(|c| c.is_ascii_digit()).unwrap_or(false) && !num.is_empty() {
                continue;
            }
            rest_start = i;
            break;
        } else {
            rest_start = i;
            break;
        }
    }
    let unit = s[rest_start.min(s.len())..].trim().to_string();
    (num.parse::<f64>().ok(), unit)
}

fn kind_from_image(img: &str) -> &'static str {
    let i = img.to_lowercase();
    if i.contains("cpu") {
        "cpu"
    } else if i.contains("ati") || i.contains("amd") || i.contains("nvidia") || i.contains("intel") || i.contains("gpu") {
        "gpu"
    } else if i.contains("ram") {
        "ram"
    } else if i.contains("hdd") || i.contains("storage") || i.contains("nvme") {
        "storage"
    } else if i.contains("mainboard") {
        "motherboard"
    } else if i.contains("chip") {
        "superio"
    } else if i.contains("nic") || i.contains("network") || i.contains("ethernet") {
        "network"
    } else {
        "other"
    }
}

/// Flatten the LHM JSON tree.
pub fn parse_tree(root: &Value) -> Vec<Sensor> {
    let mut out = Vec::new();
    // root -> computer -> hardware...
    let computers = root["Children"].as_array().cloned().unwrap_or_default();
    for comp in &computers {
        for hw in comp["Children"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
            walk_hardware(hw, None, &mut out);
        }
    }
    out
}

fn walk_hardware(hw: &Value, parent_kind: Option<&str>, out: &mut Vec<Sensor>) {
    let name = hw["Text"].as_str().unwrap_or("").to_string();
    let img = hw["ImageURL"].as_str().unwrap_or("");
    let kind = match kind_from_image(img) {
        "other" => parent_kind.unwrap_or("other"),
        k => k,
    }
    .to_string();
    for child in hw["Children"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
        let kids = child["Children"].as_array().map(|v| v.as_slice()).unwrap_or(&[]);
        let has_children = !kids.is_empty();
        let is_leaf = |n: &Value| n["Children"].as_array().map(|a| a.is_empty()).unwrap_or(true);
        if has_children && kids.iter().all(is_leaf) {
            // sensor group: Temperatures, Load ...
            let group = child["Text"].as_str().unwrap_or("").to_string();
            for s in child["Children"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
                let (value, unit) = parse_value(s["Value"].as_str().unwrap_or(""));
                let (min, _) = parse_value(s["Min"].as_str().unwrap_or(""));
                let (max, _) = parse_value(s["Max"].as_str().unwrap_or(""));
                out.push(Sensor {
                    hardware: name.clone(),
                    hw_kind: kind.clone(),
                    group: group.clone(),
                    name: s["Text"].as_str().unwrap_or("").to_string(),
                    value,
                    min,
                    max,
                    unit,
                    id: s["SensorId"].as_str().unwrap_or("").to_string(),
                });
            }
        } else if has_children {
            // sub-hardware (e.g. Super I/O chip under the motherboard)
            walk_hardware(child, Some(&kind), out);
        }
    }
}

pub fn fetch(url: &str) -> Result<Vec<Sensor>, String> {
    // Fast probe: a refused localhost connect can take ~2 s on Windows through HTTP.
    if let Some(hostport) = url.strip_prefix("http://").and_then(|r| r.split('/').next()) {
        if let Ok(mut addrs) = std::net::ToSocketAddrs::to_socket_addrs(hostport) {
            if let Some(a) = addrs.next() {
                std::net::TcpStream::connect_timeout(&a, Duration::from_millis(250))
                    .map_err(|_| "LibreHardwareMonitor non lancé ou serveur web désactivé".to_string())?;
            }
        }
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(400))
        .timeout(Duration::from_millis(1500))
        .build();
    let v: Value = agent
        .get(url)
        .call()
        .map_err(|e| format!("LibreHardwareMonitor injoignable: {e}"))?
        .into_json()
        .map_err(|e| format!("Réponse LibreHardwareMonitor invalide: {e}"))?;
    Ok(parse_tree(&v))
}

/// Enable the web server in LibreHardwareMonitor.config (takes effect at next LHM start).
pub fn enable_web_server(lhm_exe: &str) -> Result<bool, String> {
    set_options(lhm_exe, &[("runWebServerMenuItem", "true")])
}

/// Background mode: web server on, start minimized, minimize to the notification area,
/// closing the window only hides it. Returns true when the file changed.
pub fn enable_background_options(lhm_exe: &str) -> Result<bool, String> {
    set_options(lhm_exe, &[("runWebServerMenuItem", "true"), ("startMinMenuItem", "true"), ("minTrayMenuItem", "true"), ("minCloseMenuItem", "true")])
}

/// Set `<add key="k" value="v" />` entries in LibreHardwareMonitor.config (backup made once).
pub fn set_options(lhm_exe: &str, opts: &[(&str, &str)]) -> Result<bool, String> {
    let cfg = std::path::Path::new(lhm_exe).with_file_name("LibreHardwareMonitor.config");
    let s = std::fs::read_to_string(&cfg).unwrap_or_else(|_| "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <appSettings>\n  </appSettings>\n</configuration>\n".into());
    let new = apply_options(&s, opts);
    if new == s {
        return Ok(false);
    }
    let backup = cfg.with_extension("config.mcc-backup");
    if !backup.exists() && cfg.exists() {
        let _ = std::fs::write(&backup, &s);
    }
    std::fs::write(&cfg, new).map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn apply_options(s: &str, opts: &[(&str, &str)]) -> String {
    let mut out = s.to_string();
    for (k, v) in opts {
        let prefix = format!("key=\"{k}\" value=\"");
        if let Some(i) = out.find(&prefix) {
            let start = i + prefix.len();
            if let Some(end) = out[start..].find('"') {
                out.replace_range(start..start + end, v);
            }
        } else {
            out = out.replacen("<appSettings>", &format!("<appSettings>\n    <add key=\"{k}\" value=\"{v}\" />"), 1);
        }
    }
    out
}

pub const TASK_NAME: &str = r"\MyControlCenter\LibreHardwareMonitor";

/// Does the background task exist? (schtasks /Query works without admin)
/// Older tasks (MY CONTROL CENTER 0.2.0) ignored a new start while LHM was running.
pub fn task_restarts_existing() -> bool {
    crate::util::run_hidden("schtasks.exe", &["/Query", "/TN", TASK_NAME, "/XML"]).map(|x| x.contains("StopExisting")).unwrap_or(false)
}

pub fn task_exists() -> bool {
    crate::util::run_hidden("schtasks.exe", &["/Query", "/TN", TASK_NAME]).is_ok()
}

/// Start LibreHardwareMonitor through the task: runs elevated, no prompt. The task replaces a
/// running copy ("StopExisting"), which is how a crashed LHM gets restarted.
pub fn run_task() -> Result<(), String> {
    crate::util::run_hidden("schtasks.exe", &["/Run", "/TN", TASK_NAME]).map(|_| ())
}

/// LibreHardwareMonitor 0.9.6 has a known bug (upstream issue #688): its sensor tree crashes
/// with an "unhandled exception" window when hardware appears or disappears (sleep, drivers).
/// True when that .NET error window ("Microsoft .NET Framework", button Continue) is open in an LHM process.
pub fn error_dialog_open() -> bool {
    error_dialog_in("LibreHardwareMonitor.exe")
}

/// Same check for any .NET WinForms program (also used by the tests).
pub fn error_dialog_in(exe_name: &str) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumWindows, GetWindowThreadProcessId, InternalGetWindowText, IsWindowVisible};
    let mut sys = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()));
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let pids: Vec<u32> = sys.processes().iter().filter(|(_, p)| p.name().to_string_lossy().eq_ignore_ascii_case(exe_name)).map(|(pid, _)| pid.as_u32()).collect();
    if pids.is_empty() {
        return false;
    }
    struct Ctx {
        pids: Vec<u32>,
        found: bool,
        buttons: u8,
    }
    fn text(h: HWND) -> String {
        let mut buf = [0u16; 64];
        let n = unsafe { InternalGetWindowText(h, &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize]).replace('&', "").to_lowercase()
    }
    unsafe extern "system" fn child(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let ctx = &mut *(l.0 as *mut Ctx);
        let t = text(h);
        if t == "continuer" || t == "continue" {
            ctx.buttons |= 1;
        }
        windows::core::BOOL(1)
    }
    unsafe extern "system" fn top(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let ctx = &mut *(l.0 as *mut Ctx);
        let mut p = 0u32;
        GetWindowThreadProcessId(h, Some(&mut p));
        // the .NET error box is titled "Microsoft .NET Framework" and has a Continue button
        if ctx.pids.contains(&p) && IsWindowVisible(h).as_bool() && text(h).contains(".net framework") {
            ctx.buttons = 0;
            let _ = EnumChildWindows(Some(h), Some(child), l);
            if ctx.buttons & 1 == 1 {
                ctx.found = true;
            }
        }
        windows::core::BOOL(1)
    }
    let mut ctx = Ctx { pids, found: false, buttons: 0 };
    unsafe {
        let _ = EnumWindows(Some(top), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

/// PowerShell (run elevated once) creating the logon task: highest privileges, no time limit,
/// also on battery, for this user only.
pub fn install_task_script(lhm_exe: &str, user: &str) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let dir = std::path::Path::new(lhm_exe).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    format!(
        "$a = New-ScheduledTaskAction -Execute {exe} -WorkingDirectory {dir}; \
         $t = New-ScheduledTaskTrigger -AtLogOn -User {user}; $t.Delay = 'PT15S'; \
         $p = New-ScheduledTaskPrincipal -UserId {user} -LogonType Interactive -RunLevel Highest; \
         $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances StopExisting; \
         Register-ScheduledTask -TaskPath '\\MyControlCenter\\' -TaskName 'LibreHardwareMonitor' -Action $a -Trigger $t -Principal $p -Settings $s -Description 'Capteurs pour MY CONTROL CENTER' -Force | Out-Null; 'OK'",
        exe = q(lhm_exe),
        dir = q(&dir),
        user = q(user)
    )
}

pub fn uninstall_task_script() -> String {
    "Unregister-ScheduledTask -TaskPath '\\MyControlCenter\\' -TaskName 'LibreHardwareMonitor' -Confirm:$false; 'OK'".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_options() {
        let s = "<configuration>\n  <appSettings>\n    <add key=\"runWebServerMenuItem\" value=\"false\" />\n  </appSettings>\n</configuration>";
        let o = apply_options(s, &[("runWebServerMenuItem", "true"), ("minTrayMenuItem", "true")]);
        assert!(o.contains("key=\"runWebServerMenuItem\" value=\"true\""));
        assert!(o.contains("key=\"minTrayMenuItem\" value=\"true\""));
        assert_eq!(apply_options(&o, &[("minTrayMenuItem", "true")]), o);
        assert!(install_task_script(r"D:\x y\L'H.exe", "PC\\User").contains("'D:\\x y\\L''H.exe'"));
    }
    #[test]
    fn parses_values() {
        assert_eq!(parse_value("45,3 °C"), (Some(45.3), "°C".into()));
        assert_eq!(parse_value("1 234.5 MHz"), (Some(1234.5), "MHz".into()));
        assert_eq!(parse_value("12.0 %"), (Some(12.0), "%".into()));
        assert_eq!(parse_value("-"), (None, String::new()));
        assert_eq!(parse_value("850 RPM"), (Some(850.0), "RPM".into()));
    }
    #[test]
    fn parses_tree() {
        let j: Value = serde_json::from_str(r#"{"id":0,"Text":"Sensor","Children":[{"id":1,"Text":"PC","ImageURL":"images_icon/computer.png","Children":[
          {"id":2,"Text":"AMD Ryzen 5 5600X","ImageURL":"images_icon/cpu.png","Children":[
            {"id":3,"Text":"Temperatures","ImageURL":"images/temperature.png","Children":[
              {"id":4,"Text":"Core (Tctl/Tdie)","Min":"30,0 °C","Value":"45,5 °C","Max":"70,0 °C","SensorId":"/amdcpu/0/temperature/2","Type":"Temperature","ImageURL":"images/temperature.png","Children":[]}
            ]}]},
          {"id":5,"Text":"ASUS PRIME","ImageURL":"images_icon/mainboard.png","Children":[
            {"id":6,"Text":"Nuvoton NCT6797D","ImageURL":"images_icon/chip.png","Children":[
              {"id":7,"Text":"Fans","ImageURL":"images/fan.png","Children":[
                {"id":8,"Text":"Fan #1","Min":"0 RPM","Value":"812 RPM","Max":"900 RPM","SensorId":"/lpc/nct6797d/0/fan/0","ImageURL":"images/fan.png","Children":[]}
              ]}]}]}
        ]}]}"#).unwrap();
        let s = parse_tree(&j);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].hw_kind, "cpu");
        assert_eq!(s[0].value, Some(45.5));
        assert_eq!(s[1].hw_kind, "superio");
        assert_eq!(s[1].group, "Fans");
        assert_eq!(s[1].value, Some(812.0));
    }
}
