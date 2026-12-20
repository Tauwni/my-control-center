//! Diagnostic reports: what works and what fails on this PC (GPU APIs, sensors, companions).
//!
//! Nothing is ever sent by the app. The user sees the whole report, then chooses to open a
//! pre-filled GitHub issue that they submit themselves. Personal data is removed first
//! (user folder, user and computer names, IP addresses).
//! The developer page (unlocked only by a `developer` file in the data folder) reads those
//! public issues and sums them up per GPU brand.

use crate::AppState;
use serde::{Deserialize, Serialize};

pub const REPO: &str = "Tauwni/my-control-center";
const MARK: &str = "```json mcc-diagnostic";

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Check {
    pub id: String,
    pub label: String,
    /// ok, missing (no value / not found), error, na (not applicable here)
    pub status: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Report {
    pub schema: u32,
    pub app_version: String,
    pub os: String,
    pub gpu_vendor: String,
    pub gpu_name: String,
    pub gpu_driver: String,
    pub vram_gb: Option<f64>,
    pub cpu: String,
    pub checks: Vec<Check>,
    pub errors: Vec<String>,
}

fn ck(id: &str, label: &str, status: &str, detail: impl Into<String>) -> Check {
    Check { id: id.into(), label: label.into(), status: status.into(), detail: detail.into() }
}

fn val(id: &str, label: &str, v: Option<f64>, unit: &str) -> Check {
    match v {
        Some(x) => ck(id, label, "ok", format!("{x:.0} {unit}").trim().to_string()),
        None => ck(id, label, "missing", ""),
    }
}

/// Removes what could identify the person: user folder, names, IP addresses.
pub fn redact(s: &str) -> String {
    let mut out = s.to_string();
    for (var, repl) in [("USERPROFILE", "%USERPROFILE%"), ("COMPUTERNAME", "<PC>"), ("USERNAME", "<user>")] {
        if let Ok(v) = std::env::var(var) {
            if v.len() >= 3 {
                out = replace_ci(&out, &v, repl);
            }
        }
    }
    hide_ips(&out)
}

fn replace_ci(s: &str, needle: &str, repl: &str) -> String {
    let lower = s.to_lowercase();
    let n = needle.to_lowercase();
    if lower.len() != s.len() {
        return s.replace(needle, repl);
    }
    let mut out = String::new();
    let mut i = 0;
    while let Some(p) = lower[i..].find(&n) {
        out.push_str(&s[i..i + p]);
        out.push_str(repl);
        i += p + n.len();
    }
    out.push_str(&s[i..]);
    out
}

fn hide_ips(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        // try to read a.b.c.d with 1-3 digits each, not glued to other digits or dots
        let start_ok = i == 0 || !(b[i - 1].is_ascii_digit() || b[i - 1] == '.');
        if start_ok && b[i].is_ascii_digit() {
            let mut j = i;
            let mut groups = 0;
            loop {
                let g0 = j;
                while j < b.len() && b[j].is_ascii_digit() && j - g0 < 3 {
                    j += 1;
                }
                if j == g0 {
                    break;
                }
                groups += 1;
                if groups == 4 || j >= b.len() || b[j] != '.' {
                    break;
                }
                j += 1;
            }
            let end_ok = j >= b.len() || !(b[j].is_ascii_digit());
            if groups == 4 && end_ok {
                out.push_str("x.x.x.x");
                i = j;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

pub fn collect(st: &AppState, version: &str) -> Report {
    let si = st.static_info.lock().unwrap().clone();
    let snap = st.snap.lock().unwrap().clone();
    let cfg = st.cfg.lock().unwrap().clone();
    let mut checks = vec![];

    // GPU driver APIs
    match si.gpu_vendor.as_str() {
        "nvidia" => {
            let s = crate::nvml::status();
            checks.push(ck("nvml.init", "NVML (pilote NVIDIA)", if s.available { "ok" } else { "error" }, if s.available { s.driver.clone() } else { s.error.clone() }));
            if let Some(m) = crate::nvml::metrics() {
                checks.push(val("nvml.usage", "NVML charge", m.usage, "%"));
                checks.push(val("nvml.temp", "NVML température", m.temp, "°C"));
                checks.push(val("nvml.power", "NVML consommation", m.power, "W"));
                checks.push(val("nvml.power_limit", "NVML limite de puissance", m.power_limit, "W"));
                checks.push(val("nvml.clock", "NVML fréquence", m.clock, "MHz"));
                checks.push(val("nvml.mem_clock", "NVML fréquence mémoire", m.mem_clock, "MHz"));
                checks.push(val("nvml.fan", "NVML ventilateur", m.fan_percent, "%"));
                checks.push(val("nvml.vram", "NVML mémoire vidéo", m.vram_used_mb, "Mo"));
            }
            checks.push(ck("nvidia.app", "NVIDIA App trouvée", if s.nvidia_app.is_empty() { "missing" } else { "ok" }, ""));
            checks.push(ck("fps", "FPS en jeu", "na", "non disponible sur NVIDIA pour l'instant"));
        }
        "amd" => {
            let s = crate::adlx::status();
            checks.push(ck("adlx.init", "ADLX (pilote AMD)", if s.available { "ok" } else { "error" }, if s.available { s.version.clone() } else { s.error.clone() }));
            checks.push(ck("adlx.settings", "ADLX réglages lus", if s.settings.is_empty() { "missing" } else { "ok" }, format!("{}", s.settings.len())));
            if let Some(m) = crate::adlx::gpu_metrics() {
                checks.push(val("adlx.usage", "ADLX charge", m.usage, "%"));
                checks.push(val("adlx.temp", "ADLX température", m.temp, "°C"));
                checks.push(val("adlx.hotspot", "ADLX hotspot", m.hotspot, "°C"));
                checks.push(val("adlx.power", "ADLX consommation", m.power, "W"));
                checks.push(val("adlx.clock", "ADLX fréquence", m.clock, "MHz"));
                checks.push(val("adlx.fan", "ADLX ventilateur", m.fan_rpm, "tr/min"));
                checks.push(val("adlx.vram", "ADLX mémoire vidéo", m.vram_mb, "Mo"));
            } else {
                checks.push(ck("adlx.metrics", "ADLX mesures", "error", ""));
            }
            let in_game = !st.running_games.lock().unwrap().is_empty();
            checks.push(match crate::adlx::current_fps() {
                Some(f) if f > 0 => ck("fps", "FPS en jeu", "ok", f.to_string()),
                _ if in_game => ck("fps", "FPS en jeu", "missing", "jeu lancé mais pas de FPS"),
                _ => ck("fps", "FPS en jeu", "na", "aucun jeu lancé"),
            });
        }
        v => checks.push(ck("gpu.api", "API du pilote graphique", "na", format!("marque : {v}"))),
    }

    // what the pages actually show
    checks.push(val("sensor.cpu_temp", "Température CPU", snap.cpu.temp, "°C"));
    checks.push(val("sensor.cpu_power", "Consommation CPU", snap.cpu.power, "W"));
    checks.push(val("sensor.gpu_load", "Charge GPU", snap.gpu.load, "%"));
    checks.push(val("sensor.gpu_temp", "Température GPU", snap.gpu.temp, "°C"));
    checks.push(val("sensor.gpu_hotspot", "Hotspot GPU", snap.gpu.hotspot, "°C"));
    checks.push(val("sensor.gpu_power", "Consommation GPU", snap.gpu.power, "W"));
    checks.push(val("sensor.vram", "Mémoire vidéo utilisée", snap.gpu.vram_used_mb, "Mo"));
    checks.push(ck("sensor.fans", "Ventilateurs détectés", if snap.fans.is_empty() { "missing" } else { "ok" }, snap.fans.len().to_string()));
    checks.push(ck("sensor.gpu_counters", "Compteurs GPU Windows", if snap.gpu_counters_ok { "ok" } else { "missing" }, ""));
    checks.push(ck("lhm.web", "LibreHardwareMonitor (serveur web)", if snap.lhm_ok { "ok" } else { "error" }, redact(&snap.lhm_error)));
    checks.push(ck("lhm.task", "LibreHardwareMonitor en arrière-plan", if crate::sensors::lhm::task_exists() { "ok" } else { "missing" }, ""));

    // companion programs
    let conf = vec![("lhm", cfg.hardware.lhm_path.clone()), ("openrgb", cfg.rgb.openrgb_path.clone()), ("fancontrol", cfg.cooling.fancontrol_path.clone())];
    for c in crate::components::list(&conf) {
        checks.push(ck(&format!("component.{}", c.id), &c.label, if c.installed { "ok" } else { "missing" }, ""));
    }
    checks.push(ck("overlay", "Overlay natif", if crate::overlay::ready() { "ok" } else { "error" }, ""));
    checks.push(ck("simulation", "Mode simulation", if cfg.general.simulation_mode { "error" } else { "ok" }, if cfg.general.simulation_mode { "activé : les mesures sont fictives" } else { "" }));

    let errors = crate::logger::recent()
        .into_iter()
        .rev()
        .filter(|e| e.level == "warn" || e.level == "error")
        .take(10)
        .map(|e| {
            let m = redact(&format!("[{}] {}", e.module, e.message));
            if m.chars().count() > 160 { m.chars().take(160).collect::<String>() + "…" } else { m }
        })
        .collect();

    Report {
        schema: 1,
        app_version: version.into(),
        os: redact(&si.os),
        gpu_vendor: si.gpu_vendor.clone(),
        gpu_name: si.gpu_name.clone(),
        gpu_driver: si.gpu_driver.clone(),
        vram_gb: si.gpu_vram_mb.map(|m| (m / 1024.0).round()),
        cpu: snap.cpu.name.trim().to_string(),
        checks,
        errors,
    }
}

fn pct_encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

pub fn issue_title(r: &Report) -> String {
    format!("[Diagnostic] {} — v{}", if r.gpu_name.is_empty() { r.gpu_vendor.clone() } else { r.gpu_name.clone() }, r.app_version)
}

pub fn issue_body(r: &Report, comment: &str) -> String {
    let bad: Vec<String> = r.checks.iter().filter(|c| c.status == "error" || c.status == "missing").map(|c| format!("- {} : {}", c.label, if c.status == "error" { "erreur" } else { "absent" })).collect();
    let json = serde_json::to_string(r).unwrap_or_default();
    format!(
        "Rapport envoyé depuis MY CONTROL CENTER (anonymisé, relu par l'utilisateur).\n\n{}\n\n**Ne marche pas :**\n{}\n\n<details><summary>Données</summary>\n\n{MARK}\n{json}\n```\n</details>\n",
        if comment.trim().is_empty() { String::new() } else { format!("**Commentaire :** {}", redact(comment.trim())) },
        if bad.is_empty() { "- rien".to_string() } else { bad.join("\n") },
    )
}

pub fn issue_url(r: &Report, comment: &str) -> String {
    format!("https://github.com/{REPO}/issues/new?title={}&body={}", pct_encode(&issue_title(r)), pct_encode(&issue_body(r, comment)))
}

pub fn dev_mode() -> bool {
    crate::util::app_data_dir().join("developer").exists()
}

#[derive(Serialize)]
pub struct Received {
    pub number: i64,
    pub url: String,
    pub created_at: String,
    pub state: String,
    pub report: Report,
}

/// Reads the diagnostic issues of the public repository (no account needed).
pub fn fetch_reports() -> Result<Vec<Received>, String> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build();
    let mut out = vec![];
    for page in 1..=5 {
        let url = format!("https://api.github.com/repos/{REPO}/issues?state=all&per_page=100&page={page}");
        let list: serde_json::Value = agent
            .get(&url)
            .set("User-Agent", "MyControlCenter")
            .set("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("GitHub : {e}"))?
            .into_json()
            .map_err(|e| e.to_string())?;
        let arr = list.as_array().cloned().unwrap_or_default();
        for it in &arr {
            if it.get("pull_request").is_some() {
                continue;
            }
            let body = it.get("body").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(r) = parse_body(body) {
                out.push(Received {
                    number: it.get("number").and_then(|v| v.as_i64()).unwrap_or(0),
                    url: it.get("html_url").and_then(|v| v.as_str()).unwrap_or("").into(),
                    created_at: it.get("created_at").and_then(|v| v.as_str()).unwrap_or("").into(),
                    state: it.get("state").and_then(|v| v.as_str()).unwrap_or("").into(),
                    report: r,
                });
            }
        }
        if arr.len() < 100 {
            break;
        }
    }
    Ok(out)
}

pub fn parse_body(body: &str) -> Option<Report> {
    let start = body.find(MARK)? + MARK.len();
    let rest = &body[start..];
    let end = rest.find("```")?;
    serde_json::from_str(rest[..end].trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ips_are_hidden() {
        assert_eq!(hide_ips("ps5 192.168.1.42 ok"), "ps5 x.x.x.x ok");
        assert_eq!(hide_ips("v0.2.2 et 1.2.3"), "v0.2.2 et 1.2.3");
        assert_eq!(hide_ips("10.0.0.1:8085"), "x.x.x.x:8085");
    }

    #[test]
    fn report_round_trips_through_the_issue_body() {
        let r = Report { schema: 1, app_version: "0.3.0".into(), gpu_vendor: "nvidia".into(), checks: vec![ck("nvml.temp", "NVML température", "missing", "")], ..Default::default() };
        let body = issue_body(&r, "écran noir");
        let back = parse_body(&body).unwrap();
        assert_eq!(back.gpu_vendor, "nvidia");
        assert_eq!(back.checks[0].status, "missing");
        assert!(body.contains("NVML température : absent"));
        assert!(issue_url(&r, "").starts_with("https://github.com/Tauwni/my-control-center/issues/new?title=%5BDiagnostic%5D"));
    }

    #[test]
    fn case_insensitive_replace() {
        assert_eq!(replace_ci(r"C:\USERS\Bob\x", r"C:\Users\bob", "%USERPROFILE%"), r"%USERPROFILE%\x");
    }
}
