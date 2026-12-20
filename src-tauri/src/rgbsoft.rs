//! Other RGB software (Razer Synapse, Armoury Crate, Mystic Light, iCUE…) that fights OpenRGB
//! for the same devices. The user chooses which ones MY CONTROL CENTER may stop, and whether
//! they are restarted afterwards.
//!
//! How it is done, without bypassing anything:
//! - their programs in the user's session are closed normally (taskkill), no admin needed;
//! - their Windows services are stopped / started through an elevated PowerShell, so Windows
//!   shows its own administrator prompt; nothing is disabled or uninstalled, the services keep
//!   their startup type and come back at the next Windows start anyway;
//! - restart = start the same services again + relaunch the programs with the exact command
//!   line of their Windows startup entry ("Run" key).

use crate::config::StoppedSoftware;
use crate::util;
use serde::Serialize;

pub struct Vendor {
    pub id: &'static str,
    pub label: &'static str,
    /// Programs in the user's session (image names).
    pub processes: &'static [&'static str],
    /// Windows services driving the lighting.
    pub services: &'static [&'static str],
    /// Name of the "Run" startup entry used to relaunch the program.
    pub run_entry: &'static str,
    pub warning: &'static str,
}

pub const VENDORS: &[Vendor] = &[
    Vendor {
        id: "razer",
        label: "Razer Synapse / Chroma",
        processes: &["RazerAppEngine.exe", "Razer Synapse 3.exe", "Razer Synapse Service Process.exe"],
        services: &["Razer Chroma SDK Server", "Razer Chroma SDK Service"],
        run_entry: "RazerAppEngine",
        warning: "La souris et le clavier gardent les réglages enregistrés dans leur mémoire interne (DPI, profils embarqués). Les macros, profils et effets gérés par Synapse sont inactifs tant qu'il est arrêté.",
    },
    Vendor {
        id: "asus",
        label: "ASUS Armoury Crate / Aura",
        processes: &["ArmouryCrate.UserSessionHelper.exe", "ArmourySocketServer.exe", "ArmourySwAgent.exe", "ArmouryCrate.exe"],
        services: &["ArmouryCrateService", "LightingService"],
        run_entry: "",
        warning: "Les autres fonctions d'Armoury Crate (mises à jour, réglages des périphériques ASUS) sont suspendues tant qu'il est arrêté.",
    },
    Vendor {
        id: "msi",
        label: "MSI Mystic Light",
        processes: &["LEDKeeper2.exe"],
        services: &["Mystic_Light_Service"],
        run_entry: "",
        warning: "Seul l'éclairage (Mystic Light) est arrêté : le reste de MSI Center continue de fonctionner.",
    },
    Vendor {
        id: "corsair",
        label: "Corsair iCUE",
        processes: &["iCUE.exe", "iCUE Launcher.exe"],
        services: &["CorsairDeviceControlService"],
        run_entry: "Corsair iCUE5 Software",
        warning: "La RAM Corsair et les autres appareils Corsair ne sont plus gérés par iCUE tant qu'il est arrêté.",
    },
    Vendor { id: "nzxt", label: "NZXT CAM", processes: &["NZXT CAM.exe"], services: &[], run_entry: "NZXT.CAM", warning: "CAM gère aussi les pompes et ventilateurs NZXT." },
    Vendor { id: "signalrgb", label: "SignalRGB", processes: &["SignalRgb.exe", "SignalRgbLauncher.exe"], services: &[], run_entry: "SignalRGB", warning: "" },
    Vendor { id: "logitech", label: "Logitech G HUB", processes: &["lghub.exe", "lghub_agent.exe"], services: &[], run_entry: "LGHUB", warning: "Les profils et macros G HUB sont inactifs tant qu'il est arrêté." },
    Vendor { id: "gigabyte", label: "Gigabyte RGB Fusion", processes: &["RGBFusion.exe"], services: &[], run_entry: "", warning: "" },
];

pub fn vendor(id: &str) -> Option<&'static Vendor> {
    VENDORS.iter().find(|v| v.id == id)
}

#[derive(Serialize, Clone)]
pub struct VendorState {
    pub id: String,
    pub label: String,
    pub warning: String,
    /// At least one of its programs or services is present on this PC.
    pub installed: bool,
    pub running: bool,
    pub processes: Vec<String>,
    pub services: Vec<String>,
    pub needs_admin: bool,
    /// Stopped by MY CONTROL CENTER and not restarted yet.
    pub stopped_by_app: bool,
}

/// Service state via `sc query` (works without admin). None = service not installed.
pub fn service_running(name: &str) -> Option<bool> {
    match util::run_hidden("sc.exe", &["query", name]) {
        Ok(out) => Some(parse_sc_running(&out)),
        Err(_) => None,
    }
}

/// `sc query` prints "STATE : 4  RUNNING" (the state name is not translated).
pub fn parse_sc_running(out: &str) -> bool {
    out.lines().any(|l| l.contains(':') && l.split(':').nth(1).map(|v| v.trim_start().starts_with("4 ") || v.contains("RUNNING")).unwrap_or(false))
}

fn lower_procs() -> Vec<String> {
    util::running_process_names()
}

pub fn detect(stopped: &[StoppedSoftware]) -> Vec<VendorState> {
    let procs = lower_procs();
    VENDORS
        .iter()
        .map(|v| {
            let running_procs: Vec<String> = v.processes.iter().filter(|p| procs.contains(&p.to_lowercase())).map(|p| p.to_string()).collect();
            let mut installed = !running_procs.is_empty();
            let mut running_svcs = vec![];
            for s in v.services {
                if let Some(r) = service_running(s) {
                    installed = true;
                    if r {
                        running_svcs.push(s.to_string());
                    }
                }
            }
            let stopped_by_app = stopped.iter().any(|s| s.id == v.id);
            VendorState {
                id: v.id.into(),
                label: v.label.into(),
                warning: v.warning.into(),
                installed: installed || stopped_by_app,
                running: !running_procs.is_empty() || !running_svcs.is_empty(),
                needs_admin: !running_svcs.is_empty(),
                processes: running_procs,
                services: running_svcs,
                stopped_by_app,
            }
        })
        .collect()
}

/// Command line of a "Run" startup entry (current user first, then machine).
pub fn run_entry_command(name: &str) -> Option<String> {
    use winreg::enums::*;
    use winreg::RegKey;
    if name.is_empty() {
        return None;
    }
    let keys = [
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
    ];
    keys.iter().find_map(|(hive, path)| RegKey::predef(*hive).open_subkey(path).ok()?.get_value::<String, _>(name).ok())
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// PowerShell run elevated: stop the services, then any program still alive (elevated ones).
pub fn stop_script(services: &[String], processes: &[String]) -> String {
    let svc = services.iter().map(|s| ps_quote(s)).collect::<Vec<_>>().join(",");
    let prc = processes.iter().map(|p| ps_quote(p.trim_end_matches(".exe").trim_end_matches(".EXE"))).collect::<Vec<_>>().join(",");
    format!(
        "foreach($s in @({svc})){{ try {{ Stop-Service -Name $s -Force -ErrorAction Stop; \"OK $s\" }} catch {{ \"ERR $s : $($_.Exception.Message)\" }} }}; \
         foreach($p in @({prc})){{ Get-Process -Name $p -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }}"
    )
}

pub fn start_script(services: &[String]) -> String {
    let svc = services.iter().map(|s| ps_quote(s)).collect::<Vec<_>>().join(",");
    format!("foreach($s in @({svc})){{ try {{ Start-Service -Name $s -ErrorAction Stop; \"OK $s\" }} catch {{ \"ERR $s : $($_.Exception.Message)\" }} }}")
}

/// Stop the given vendors. Returns (report lines, what was stopped).
pub fn stop(ids: &[String]) -> (Vec<String>, Vec<StoppedSoftware>) {
    let mut report = vec![];
    let mut stopped = vec![];
    let mut svc_to_stop: Vec<String> = vec![];
    let mut leftovers: Vec<String> = vec![];
    let procs = lower_procs();
    for id in ids {
        let Some(v) = vendor(id) else { continue };
        let running_procs: Vec<&str> = v.processes.iter().copied().filter(|p| procs.contains(&p.to_lowercase())).collect();
        let running_svcs: Vec<String> = v.services.iter().filter(|s| service_running(s) == Some(true)).map(|s| s.to_string()).collect();
        if running_procs.is_empty() && running_svcs.is_empty() {
            continue;
        }
        let relaunch: Vec<String> = if running_procs.is_empty() { vec![] } else { run_entry_command(v.run_entry).into_iter().collect() };
        for p in &running_procs {
            if util::run_hidden("taskkill.exe", &["/F", "/T", "/IM", p]).is_err() {
                leftovers.push(p.to_string());
            }
        }
        svc_to_stop.extend(running_svcs.iter().cloned());
        stopped.push(StoppedSoftware { id: v.id.into(), services: running_svcs, relaunch, ts: util::now_ms() });
        report.push(format!("{} : arrêt demandé", v.label));
    }
    // Programs that refused (elevated) are retried in the administrator step.
    std::thread::sleep(std::time::Duration::from_millis(600));
    let now = lower_procs();
    leftovers.retain(|p| now.contains(&p.to_lowercase()));
    if !svc_to_stop.is_empty() || !leftovers.is_empty() {
        match util::powershell_elevated(&stop_script(&svc_to_stop, &leftovers), 60_000) {
            Ok(out) => {
                for l in out.lines().filter(|l| l.starts_with("ERR")) {
                    report.push(format!("Service : {}", l.trim_start_matches("ERR ").trim()));
                }
                if !svc_to_stop.is_empty() {
                    report.push(format!("{} service(s) Windows arrêté(s)", svc_to_stop.len() - out.lines().filter(|l| l.starts_with("ERR")).count()));
                }
            }
            Err(e) => {
                report.push(format!("Services non arrêtés : {e}"));
                // Services still run: keep only what really stopped in the record.
                for s in stopped.iter_mut() {
                    s.services.clear();
                }
            }
        }
    }
    (report, stopped)
}

/// Restart what was stopped: services (administrator prompt) then the programs.
pub fn restart(list: &[StoppedSoftware]) -> Vec<String> {
    let mut report = vec![];
    let services: Vec<String> = list.iter().flat_map(|s| s.services.iter().cloned()).collect();
    if !services.is_empty() {
        match util::powershell_elevated(&start_script(&services), 60_000) {
            Ok(out) => {
                let errs: Vec<&str> = out.lines().filter(|l| l.starts_with("ERR")).collect();
                report.push(format!("{} service(s) relancé(s)", services.len() - errs.len()));
                report.extend(errs.iter().map(|l| format!("Service : {}", l.trim_start_matches("ERR ").trim())));
            }
            Err(e) => report.push(format!("Services non relancés : {e}")),
        }
    }
    for s in list {
        let label = vendor(&s.id).map(|v| v.label).unwrap_or(&s.id);
        for cmd in &s.relaunch {
            match util::spawn_command_line(cmd) {
                Ok(()) => report.push(format!("{label} relancé")),
                Err(e) => report.push(format!("{label} : {e}")),
            }
        }
        if s.relaunch.is_empty() && s.services.is_empty() {
            report.push(format!("{label} : rien à relancer automatiquement (relancez-le depuis le menu Démarrer)"));
        }
    }
    report
}

/// Merge a new stop record into the persisted list (one entry per vendor; keep the
/// earliest record because it describes the state before anything was stopped).
pub fn merge(into: &mut Vec<StoppedSoftware>, new: Vec<StoppedSoftware>) {
    for n in new {
        match into.iter_mut().find(|s| s.id == n.id) {
            Some(e) => {
                for s in n.services {
                    if !e.services.contains(&s) {
                        e.services.push(s);
                    }
                }
                for r in n.relaunch {
                    if !e.relaunch.contains(&r) {
                        e.relaunch.push(r);
                    }
                }
            }
            None => into.push(n),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sc_output_parsing() {
        let running = "SERVICE_NAME: Mystic_Light_Service\n        TYPE               : 10  WIN32_OWN_PROCESS\n        STATE              : 4  RUNNING\n";
        let stopped = "SERVICE_NAME: x\n        TYPE               : 10  WIN32_OWN_PROCESS\n        ÉTAT              : 1  STOPPED\n";
        assert!(parse_sc_running(running));
        assert!(!parse_sc_running(stopped));
    }

    #[test]
    fn command_line_split() {
        assert_eq!(
            util::split_command_line(r#""C:\Program Files\Razer\RazerAppEngine\RazerAppEngine.exe" --url-params=apps=synapse --autoStart=1"#),
            (r"C:\Program Files\Razer\RazerAppEngine\RazerAppEngine.exe".to_string(), "--url-params=apps=synapse --autoStart=1".to_string())
        );
        assert_eq!(util::split_command_line(r"C:\a\b.exe -x"), (r"C:\a\b.exe".to_string(), "-x".to_string()));
        assert_eq!(util::split_command_line(r#""C:\a b\c.exe""#), (r"C:\a b\c.exe".to_string(), String::new()));
    }

    #[test]
    fn scripts_quote_names() {
        let s = stop_script(&["Razer Chroma SDK Server".into()], &["RazerAppEngine.exe".into()]);
        assert!(s.contains("'Razer Chroma SDK Server'"));
        assert!(s.contains("'RazerAppEngine'"));
        assert!(start_script(&["it's".into()]).contains("'it''s'"));
    }

    #[test]
    fn merge_keeps_one_entry_per_vendor() {
        let mut v = vec![StoppedSoftware { id: "razer".into(), services: vec!["A".into()], relaunch: vec!["x".into()], ts: 1 }];
        merge(&mut v, vec![StoppedSoftware { id: "razer".into(), services: vec!["A".into(), "B".into()], relaunch: vec![], ts: 2 }]);
        merge(&mut v, vec![StoppedSoftware { id: "msi".into(), services: vec!["M".into()], relaunch: vec![], ts: 3 }]);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].services, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(v[0].relaunch, vec!["x".to_string()]);
        assert_eq!(v[0].ts, 1);
    }

    #[test]
    fn vendor_ids_unique() {
        for (i, a) in VENDORS.iter().enumerate() {
            assert!(VENDORS.iter().skip(i + 1).all(|b| b.id != a.id));
        }
    }
}
