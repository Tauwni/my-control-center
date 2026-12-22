//! AMD Center.
//! What is real here:
//! - Radeon monitoring (performance counters + LibreHardwareMonitor) — see sensors.
//! - Driver / AMD Software: Adrenalin Edition detection (files, registry, WMI).
//! - Feature availability for the detected GPU, from AMD's published support lists.
//! - Profiles that change only documented Windows settings (power plan, Game Mode,
//!   per-app GPU preference) + an Adrenalin checklist with a shortcut to open it.
//! Anti-Lag, Chill, Boost, AFMF, RSR, sharpening, FPS limit and sync are read and written elsewhere:
//! - adlx.rs: AMD's official ADLX library (the driver itself, no registry key).
//! - gfx.rs: settings applied while a game runs, checked by reading them back, then restored.
//! - profiles.rs: which settings suit which game, and why.
//! Adrenalin's own registry keys are undocumented and are never written by this app.

use serde::Serialize;
use std::path::Path;

pub const ADRENALIN_EXE: &str = r"C:\Program Files\AMD\CNext\CNext\RadeonSoftware.exe";
pub const PRESENTMON_EXE: &str = r"C:\Program Files\AMD\CNext\CNext\PresentMon-x64.exe";

#[derive(Serialize, Clone, Default)]
pub struct Feature {
    pub name: String,
    pub available: bool,
    /// Where it is controlled: "jeu", "Adrenalin", "Windows"
    pub control: String,
    pub detail: String,
}

#[derive(Serialize, Clone, Default)]
pub struct AmdStatus {
    pub gpu: String,
    pub is_amd: bool,
    pub rdna_gen: u32,
    pub driver_version: String,
    pub driver_date: String,
    pub adrenalin_installed: bool,
    pub adrenalin_version: String,
    pub presentmon_available: bool,
    pub features: Vec<Feature>,
    pub hags: Option<bool>,
    pub game_mode: Option<bool>,
    pub windowed_opt: Option<bool>,
}

/// RDNA generation from the marketing name (RX 9000 = RDNA 4, 7000 = 3, 6000 = 2, 5000 = 1).
pub fn rdna_generation(name: &str) -> u32 {
    let n = name.to_uppercase();
    let digits: String = n.split("RX").nth(1).unwrap_or("").chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    match digits.chars().next() {
        Some('9') if digits.len() == 4 => 4,
        Some('7') if digits.len() == 4 => 3,
        Some('6') if digits.len() == 4 => 2,
        Some('5') if digits.len() == 4 => 1,
        _ => 0,
    }
}

pub fn features_for(gen: u32) -> Vec<Feature> {
    let f = |name: &str, available: bool, control: &str, detail: &str| Feature { name: name.into(), available, control: control.into(), detail: detail.into() };
    vec![
        f("AMD FSR 4 (upscaling ML)", gen >= 4, "jeu / Adrenalin", "Exclusif RDNA 4. Intégré au jeu, ou remplacement de FSR 3.1 activé dans Adrenalin pour les jeux compatibles."),
        f("AMD FSR 3.1 / 2 (upscaling + génération d'images)", gen >= 1, "jeu", "Option du jeu lui-même : fonctionne seulement si le jeu l'intègre."),
        f("Radeon Super Resolution (RSR)", gen >= 1, "Adrenalin", "Upscaling spatial du pilote (base FSR 1) pour jeux en plein écran rendus à une définition inférieure."),
        f("AMD Fluid Motion Frames 2 (AFMF)", gen >= 2, "Adrenalin", "Génération d'images au niveau du pilote, jeux DirectX 11/12 (et Vulkan/OpenGL selon pilote) en plein écran."),
        f("Radeon Anti-Lag / Anti-Lag 2", gen >= 1, "Adrenalin / jeu", "Anti-Lag : pilote. Anti-Lag 2 : intégré au jeu."),
        f("Radeon Chill", gen >= 1, "Adrenalin", "Limite dynamique des FPS pour réduire chaleur et consommation."),
        f("Radeon Boost", gen >= 1, "Adrenalin", "Baisse dynamique de la définition pendant les mouvements, jeux compatibles."),
        f("Radeon Image Sharpening 2", gen >= 1, "Adrenalin", "Netteté appliquée par le pilote."),
        f("HYPR-RX", gen >= 3, "Adrenalin", "Active en un clic Anti-Lag + Boost + RSR/AFMF selon le jeu."),
        f("AMD FreeSync", gen >= 1, "Adrenalin / Windows", "Dépend de l'écran."),
    ]
}

fn file_version(path: &str) -> String {
    crate::util::powershell(&format!("(Get-Item '{}').VersionInfo.ProductVersion", path.replace('\'', "''")))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn status(si: &crate::sensors::StaticInfo) -> AmdStatus {
    let gpu = si.gpu_name.clone();
    let is_amd = gpu.to_uppercase().contains("AMD") || gpu.to_uppercase().contains("RADEON");
    let gen = rdna_generation(&gpu);
    let adrenalin_installed = Path::new(ADRENALIN_EXE).exists();
    AmdStatus {
        is_amd,
        rdna_gen: gen,
        driver_version: si.gpu_driver.clone(),
        driver_date: si.gpu_driver_date.clone(),
        adrenalin_version: if adrenalin_installed { file_version(ADRENALIN_EXE).split(';').next().unwrap_or("").trim().to_string() } else { String::new() },
        adrenalin_installed,
        presentmon_available: Path::new(PRESENTMON_EXE).exists(),
        features: if is_amd { features_for(gen) } else { vec![] },
        hags: crate::winmgr::hags_enabled(),
        game_mode: crate::winmgr::game_mode(),
        windowed_opt: crate::winmgr::windowed_optimizations(),
        gpu,
    }
}

pub fn open_adrenalin() -> Result<(), String> {
    if !Path::new(ADRENALIN_EXE).exists() {
        return Err("AMD Software: Adrenalin Edition introuvable".into());
    }
    crate::util::shell_open(ADRENALIN_EXE)
}

#[derive(Serialize, Clone, Default)]
pub struct FrameStats {
    pub process: String,
    pub seconds: u32,
    pub frames: usize,
    pub avg_fps: Option<f64>,
    pub p1_low_fps: Option<f64>,
    pub avg_frametime_ms: Option<f64>,
    pub present_mode: String,
    pub error: String,
}

/// Measure presented frames of a process with the PresentMon copy shipped by AMD Software.
/// PresentMon uses ETW: it needs administrator rights (or "Performance Log Users").
pub fn measure_fps(process: &str, seconds: u32) -> FrameStats {
    let mut st = FrameStats { process: process.into(), seconds, ..Default::default() };
    if !Path::new(PRESENTMON_EXE).exists() {
        st.error = "PresentMon introuvable (fourni avec AMD Software)".into();
        return st;
    }
    let csv = std::env::temp_dir().join(format!("mcc-presentmon-{}.csv", std::process::id()));
    let _ = std::fs::remove_file(&csv);
    let secs = seconds.to_string();
    let csv_s = csv.to_string_lossy().to_string();
    let r = crate::util::run_hidden(
        PRESENTMON_EXE,
        &["--process_name", process, "--timed", &secs, "--terminate_after_timed", "--output_file", &csv_s, "--stop_existing_session", "--session_name", "MyControlCenter", "--no_console_stats"],
    );
    let data = std::fs::read_to_string(&csv).unwrap_or_default();
    let _ = std::fs::remove_file(&csv);
    if data.is_empty() {
        st.error = match r {
            Err(e) => format!("PresentMon : {e}. Droits administrateur requis pour la capture ETW."),
            Ok(o) => format!("Aucune image capturée. {}", o.lines().last().unwrap_or("")),
        };
        return st;
    }
    let mut lines = data.lines();
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let col = |names: &[&str]| header.iter().position(|h| names.iter().any(|n| h.eq_ignore_ascii_case(n)));
    let ft_col = col(&["MsBetweenPresents", "FrameTime", "MsBetweenDisplayChange"]);
    let mode_col = col(&["PresentMode"]);
    let mut fts: Vec<f64> = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        if let Some(c) = ft_col {
            if let Some(v) = f.get(c).and_then(|x| x.parse::<f64>().ok()) {
                if v > 0.0 {
                    fts.push(v);
                }
            }
        }
        if st.present_mode.is_empty() {
            if let Some(m) = mode_col.and_then(|c| f.get(c)) {
                st.present_mode = m.to_string();
            }
        }
    }
    st.frames = fts.len();
    if !fts.is_empty() {
        let avg = fts.iter().sum::<f64>() / fts.len() as f64;
        st.avg_frametime_ms = Some(avg);
        st.avg_fps = Some(1000.0 / avg);
        let mut s = fts.clone();
        s.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let n = (s.len() / 100).max(1);
        let worst = s[..n].iter().sum::<f64>() / n as f64;
        st.p1_low_fps = Some(1000.0 / worst);
    }
    st
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rdna() {
        assert_eq!(rdna_generation("AMD Radeon RX 9060 XT"), 4);
        assert_eq!(rdna_generation("AMD Radeon RX 7800 XT"), 3);
        assert_eq!(rdna_generation("AMD Radeon RX 6600"), 2);
        assert_eq!(rdna_generation("AMD Radeon RX 580"), 0);
        assert_eq!(rdna_generation("NVIDIA GeForce RTX 4070"), 0);
    }
    #[test]
    fn fsr4_only_rdna4() {
        assert!(features_for(4)[0].available);
        assert!(!features_for(3)[0].available);
    }
}
