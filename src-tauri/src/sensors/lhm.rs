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
    let cfg = std::path::Path::new(lhm_exe).with_file_name("LibreHardwareMonitor.config");
    let s = std::fs::read_to_string(&cfg).map_err(|e| format!("{}: {e}", cfg.display()))?;
    if s.contains("key=\"runWebServerMenuItem\" value=\"true\"") {
        return Ok(false);
    }
    let backup = cfg.with_extension("config.mcc-backup");
    if !backup.exists() {
        let _ = std::fs::write(&backup, &s);
    }
    let new = if s.contains("key=\"runWebServerMenuItem\"") {
        s.replace("key=\"runWebServerMenuItem\" value=\"false\"", "key=\"runWebServerMenuItem\" value=\"true\"")
    } else {
        s.replacen("<appSettings>", "<appSettings>\n    <add key=\"runWebServerMenuItem\" value=\"true\" />", 1)
    };
    std::fs::write(&cfg, new).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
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
