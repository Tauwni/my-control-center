//! Remote Play AMD Optimizer.
//! Profiles change only settings this app can really reach:
//! - Windows: power plan, Game Mode, per-app GPU preference for RemotePlay.exe
//! - the Remote Play process priority and window state (maximized)
//! Everything else (stream resolution / framerate in the Sony client, AFMF / RSR in
//! Adrenalin) is listed as a manual checklist, never simulated.
//! The test bench measures the real effect of a profile (GPU/CPU load, latency to
//! the PS5, Remote Play process load, and presented FPS when PresentMon can run).

use crate::AppState;
use serde::Serialize;
use std::sync::Arc;

const HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

#[derive(Serialize, Clone)]
pub struct RpProfile {
    pub name: &'static str,
    pub description: &'static str,
    pub high_priority: bool,
    pub power_plan: Option<&'static str>,
    pub game_mode: Option<bool>,
    pub gpu_high_perf: bool,
    pub maximize: bool,
    pub experimental: bool,
    /// Settings to make by hand in PS Remote Play / Adrenalin
    pub manual: Vec<&'static str>,
}

pub fn profiles() -> Vec<RpProfile> {
    vec![
        RpProfile {
            name: "Quality",
            description: "Image la plus propre : définition maximale côté PS5, fenêtre agrandie.",
            high_priority: false,
            power_plan: Some(BALANCED),
            game_mode: Some(true),
            gpu_high_perf: true,
            maximize: true,
            experimental: false,
            manual: vec!["PS Remote Play > Paramètres > Qualité vidéo : Définition 1080p (ou 1440p/4K si PS5 + réseau le permettent)", "Fréquence d'images : Élevée", "Optionnel, à tester : Radeon Image Sharpening 2 sur un profil RemotePlay.exe dans Adrenalin"],
        },
        RpProfile {
            name: "Balanced",
            description: "Compromis par défaut.",
            high_priority: false,
            power_plan: Some(BALANCED),
            game_mode: Some(true),
            gpu_high_perf: true,
            maximize: true,
            experimental: false,
            manual: vec!["PS Remote Play : Définition 1080p, Fréquence d'images Standard ou Élevée selon le réseau"],
        },
        RpProfile {
            name: "Performance",
            description: "CPU/GPU du PC en mode hautes performances pendant la session.",
            high_priority: true,
            power_plan: Some(HIGH_PERF),
            game_mode: Some(true),
            gpu_high_perf: true,
            maximize: true,
            experimental: false,
            manual: vec!["PS Remote Play : Fréquence d'images Élevée"],
        },
        RpProfile {
            name: "Low Latency",
            description: "Réactivité d'abord : priorité haute, aucun traitement d'image ajouté.",
            high_priority: true,
            power_plan: Some(HIGH_PERF),
            game_mode: Some(true),
            gpu_high_perf: true,
            maximize: true,
            experimental: false,
            manual: vec!["Câble Ethernet sur le PC ET la PS5 si possible (sinon Wi-Fi 5 GHz)", "PS Remote Play : Définition 720p/1080p, Fréquence d'images Élevée", "Adrenalin : AFMF DÉSACTIVÉ pour RemotePlay.exe (la génération d'images ajoute de la latence)", "Adrenalin : Radeon Chill désactivé pour RemotePlay.exe"],
        },
        RpProfile {
            name: "Experimental Upscaling",
            description: "Expérimental. Mise à l'échelle côté PC du flux reçu. Voir l'étude : RSR ne s'applique pas à une fenêtre ; aucun upscaler FSR intégré n'est livré dans cette version.",
            high_priority: false,
            power_plan: Some(BALANCED),
            game_mode: Some(true),
            gpu_high_perf: true,
            maximize: true,
            experimental: true,
            manual: vec!["PS Remote Play en plein écran (le client met lui-même le flux à l'échelle de l'écran)", "À tester : Adrenalin > Radeon Image Sharpening 2 sur un profil RemotePlay.exe (prise en charge du client non confirmée)","Comparer avant/après avec le banc de test ci-dessous"],
        },
        RpProfile {
            name: "Frame Generation Test",
            description: "Expérimental. Test d'AMD Fluid Motion Frames sur le client Remote Play. AFMF est activé dans Adrenalin, jamais par cette application.",
            high_priority: false,
            power_plan: Some(HIGH_PERF),
            game_mode: Some(true),
            gpu_high_perf: true,
            maximize: true,
            experimental: true,
            manual: vec!["Adrenalin > Jeux > ajouter RemotePlay.exe > AMD Fluid Motion Frames : Activé", "Passer PS Remote Play en plein écran (AFMF ne s'active qu'en plein écran)", "Lancer le banc de test : si les FPS présentés ne doublent pas, AFMF ne prend pas le client en charge", "Vérifier la latence ressentie : AFMF ajoute au moins une image de retard"],
        },
    ]
}

pub fn apply_profile(state: &Arc<AppState>, name: &str) -> Result<Vec<String>, String> {
    let p = profiles().into_iter().find(|p| p.name == name).ok_or_else(|| format!("Profil Remote Play inconnu : {name}"))?;
    let cfg = state.cfg.lock().unwrap().clone();
    if cfg.general.simulation_mode {
        return Ok(vec![format!("[simulation] profil Remote Play {name}")]);
    }
    let mut out = Vec::new();
    let mut note = |label: &str, r: Result<(), String>| {
        out.push(match r {
            Ok(_) => label.to_string(),
            Err(e) => format!("{label} : échec ({e})"),
        })
    };
    if let Some(plan) = p.power_plan {
        note("Mode d'alimentation", crate::winmgr::set_power_plan(plan));
    }
    if let Some(gm) = p.game_mode {
        note("Mode Jeu Windows", crate::winmgr::set_game_mode(gm));
    }
    if let Some(exe) = crate::playstation::find_client(&cfg.remote_play.exe_path) {
        if p.gpu_high_perf {
            note("GPU hautes performances pour RemotePlay.exe", crate::winmgr::set_gpu_preference(&exe, true));
        }
    }
    if crate::playstation::rp_pid().is_some() {
        note(if p.high_priority { "Priorité haute" } else { "Priorité normale" }, crate::playstation::set_priority(p.high_priority));
        if p.maximize {
            if let Some(w) = crate::playstation::rp_pid().and_then(crate::playstation::main_window) {
                if !w.maximized {
                    note("Fenêtre agrandie", crate::playstation::window_action("maximize"));
                }
            }
        }
    }
    {
        let mut c = state.cfg.lock().unwrap();
        c.remote_play.active_profile = name.into();
        let _ = crate::config::save(&c);
    }
    Ok(out)
}

/// Run the measurement bench for `seconds`: samples every second from the live
/// snapshot, pings the PS5, and optionally captures presented frames with PresentMon.
pub fn run_test(state: &Arc<AppState>, profile: &str, seconds: u32, with_fps: bool) -> crate::stats::RpTest {
    let ip = state.cfg.lock().unwrap().remote_play.ps5_ip.clone();
    let fps_thread = if with_fps {
        Some(std::thread::spawn(move || crate::amd::measure_fps("RemotePlay.exe", seconds)))
    } else {
        None
    };
    let mut gpu = vec![];
    let mut cpu = vec![];
    let mut lat = vec![];
    let mut lost = 0;
    let mut rp_gpu = vec![];
    let mut rp_cpu = vec![];
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new();
    let pid = crate::playstation::rp_pid();
    for _ in 0..seconds {
        let t0 = std::time::Instant::now();
        {
            let s = state.snap.lock().unwrap();
            if let Some(g) = s.gpu.load {
                gpu.push(g);
            }
            cpu.push(s.cpu.load);
            if let Some(p) = pid {
                if let Some(v) = s.gpu_per_pid.get(&p) {
                    rp_gpu.push(*v);
                }
            }
        }
        if let Some(p) = pid {
            sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[Pid::from_u32(p)]), true, ProcessRefreshKind::nothing().with_cpu());
            if let Some(pr) = sys.process(Pid::from_u32(p)) {
                rp_cpu.push(pr.cpu_usage() as f64 / num_cpus());
            }
        }
        if !ip.is_empty() {
            match crate::sensors::ping(&ip, 500) {
                Some(ms) => lat.push(ms),
                None => lost += 1,
            }
        }
        let el = t0.elapsed();
        if el < std::time::Duration::from_secs(1) {
            std::thread::sleep(std::time::Duration::from_secs(1) - el);
        }
    }
    let avg = |v: &Vec<f64>| if v.is_empty() { None } else { Some(v.iter().sum::<f64>() / v.len() as f64) };
    let mut t = crate::stats::RpTest {
        ts: crate::util::now_ms(),
        profile: profile.into(),
        seconds: seconds as i64,
        avg_gpu: avg(&gpu),
        avg_cpu: avg(&cpu),
        avg_latency: avg(&lat),
        max_latency: lat.iter().cloned().reduce(f64::max),
        lost_pings: lost,
        rp_gpu: avg(&rp_gpu),
        rp_cpu: avg(&rp_cpu),
        ..Default::default()
    };
    let mut notes = vec![];
    if pid.is_none() {
        notes.push("PS Remote Play n'était pas lancé".to_string());
    }
    if ip.is_empty() {
        notes.push("IP de la PS5 non renseignée : latence non mesurée".into());
    }
    if let Some(h) = fps_thread {
        if let Ok(f) = h.join() {
            t.fps = f.avg_fps;
            t.low_fps = f.p1_low_fps;
            if !f.error.is_empty() {
                notes.push(f.error);
            } else if !f.present_mode.is_empty() {
                notes.push(format!("Mode de présentation : {}", f.present_mode));
            }
        }
    }
    t.note = notes.join(" · ");
    t
}

fn num_cpus() -> f64 {
    std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(1.0)
}
