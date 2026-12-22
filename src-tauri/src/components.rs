//! Companion programs MY CONTROL CENTER drives (all free, official packages through winget,
//! the Windows package manager). Detection looks at the usual install folders.

use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize, Clone, Default)]
pub struct Component {
    pub id: String,
    pub label: String,
    pub why: String,
    pub winget: String,
    pub installed: bool,
    pub path: String,
}

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_default()
}

/// winget "portable" packages live in %LOCALAPPDATA%\Microsoft\WinGet\Packages\<id>_*\...
fn winget_portable(id: &str, exe: &str) -> Option<PathBuf> {
    let root = PathBuf::from(env("LOCALAPPDATA")).join(r"Microsoft\WinGet\Packages");
    for e in std::fs::read_dir(root).ok()?.flatten() {
        if e.file_name().to_string_lossy().starts_with(&format!("{id}_")) {
            let mut stack = vec![e.path()];
            while let Some(d) = stack.pop() {
                for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = f.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(exe)).unwrap_or(false) {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn first_existing(c: &[String]) -> Option<PathBuf> {
    c.iter().map(PathBuf::from).find(|p| p.exists())
}

pub fn find(id: &str) -> Option<PathBuf> {
    let pf = env("ProgramFiles");
    let pf86 = env("ProgramFiles(x86)");
    let la = env("LOCALAPPDATA");
    match id {
        "lhm" => first_existing(&[format!(r"{pf}\LibreHardwareMonitor\LibreHardwareMonitor.exe"), format!(r"{pf86}\LibreHardwareMonitor\LibreHardwareMonitor.exe")])
            .or_else(|| winget_portable("LibreHardwareMonitor.LibreHardwareMonitor", "LibreHardwareMonitor.exe")),
        "openrgb" => first_existing(&[format!(r"{pf}\OpenRGB\OpenRGB.exe"), format!(r"{pf86}\OpenRGB\OpenRGB.exe")]).or_else(|| winget_portable("OpenRGB.OpenRGB", "OpenRGB.exe")),
        "fancontrol" => first_existing(&[format!(r"{pf86}\FanControl\FanControl.exe"), format!(r"{pf}\FanControl\FanControl.exe"), format!(r"{la}\Programs\FanControl\FanControl.exe")])
            .or_else(|| winget_portable("Rem0o.FanControl", "FanControl.exe")),
        "remoteplay" => first_existing(&[format!(r"{pf86}\Sony\PS Remote Play\RemotePlay.exe"), format!(r"{pf}\Sony\PS Remote Play\RemotePlay.exe")]),
        _ => None,
    }
}

const LIST: &[(&str, &str, &str, &str)] = &[
    ("lhm", "LibreHardwareMonitor", "Températures, ventilateurs et consommation (page Hardware, alertes).", "LibreHardwareMonitor.LibreHardwareMonitor"),
    ("openrgb", "OpenRGB", "Pilote l'éclairage RGB de la RAM, carte mère, carte graphique et périphériques.", "OpenRGB.OpenRGB"),
    ("fancontrol", "FanControl", "Courbes de ventilateurs (page Ventilation).", "Rem0o.FanControl"),
    ("remoteplay", "PS Remote Play", "Jouer à la PS5 sur le PC (page PlayStation).", "PlayStation.PSRemotePlay"),
];

/// `configured`: paths already set in the settings (a program unpacked anywhere counts as installed).
pub fn list(configured: &[(&str, String)]) -> Vec<Component> {
    LIST.iter()
        .map(|(id, label, why, winget)| {
            let p = configured
                .iter()
                .find(|(k, v)| k == id && !v.is_empty() && std::path::Path::new(v).exists())
                .map(|(_, v)| PathBuf::from(v))
                .or_else(|| find(id));
            Component { id: id.to_string(), label: label.to_string(), why: why.to_string(), winget: winget.to_string(), installed: p.is_some(), path: p.map(|p| p.to_string_lossy().to_string()).unwrap_or_default() }
        })
        .collect()
}

pub fn winget_available() -> bool {
    crate::util::run_hidden("winget.exe", &["--version"]).is_ok()
}

/// Install one component with winget (silent; Windows may show its own administrator prompt).
pub fn install(id: &str) -> Result<String, String> {
    let c = LIST.iter().find(|c| c.0 == id).ok_or("Composant inconnu")?;
    if find(id).is_some() {
        return Ok(format!("{} déjà installé", c.1));
    }
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("winget.exe")
        .args(["install", "--id", c.3, "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"])
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("winget : {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if find(id).is_some() {
        return Ok(format!("{} installé", c.1));
    }
    if out.status.success() {
        return Ok(format!("{} installé (redémarrage de l'application conseillé)", c.1));
    }
    let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
    Err(format!("{} : échec de l'installation ({last})", c.1))
}
