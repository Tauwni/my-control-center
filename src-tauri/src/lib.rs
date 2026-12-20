//! MY CONTROL CENTER backend (Tauri 2 / Rust).
//! Each integration lives in its own module; this file owns the shared state,
//! the monitoring loop and the commands exposed to the interface.

pub mod amd;
pub mod automation;
pub mod config;
pub mod cooling;
pub mod games;
pub mod logger;
pub mod openrgb;
pub mod playstation;
pub mod remoteplay;
pub mod rgb;
pub mod rgbsoft;
pub mod sensors;
pub mod stats;
pub mod util;
pub mod wallpaper;
pub mod winmgr;

use automation::{AutoEvent, Event, Restore};
use config::AppConfig;
use sensors::{Snapshot, StaticInfo};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize, Clone, Default)]
pub struct MiniPoint {
    pub ts: i64,
    pub cpu: f64,
    pub gpu: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub ram: f64,
    pub rx: f64,
    pub tx: f64,
}

pub struct AppState {
    pub cfg: Mutex<AppConfig>,
    pub snap: Mutex<Snapshot>,
    pub ring: Mutex<VecDeque<MiniPoint>>,
    pub static_info: Mutex<StaticInfo>,
    pub rgb: rgb::RgbEngine,
    pub db: Mutex<Option<rusqlite::Connection>>,
    pub games: Mutex<Vec<games::Game>>,
    /// game id -> session row id
    pub running_games: Mutex<HashMap<String, i64>>,
    pub rp_session: Mutex<Option<i64>>,
    pub restore: Mutex<HashMap<String, Restore>>,
    pub auto_log: Mutex<VecDeque<AutoEvent>>,
    pub app: Mutex<Option<AppHandle>>,
}

impl AppState {
    pub fn emit<T: Serialize + Clone>(&self, ev: &str, payload: &T) {
        if let Some(a) = self.app.lock().unwrap().as_ref() {
            let _ = a.emit(ev, payload.clone());
        }
    }

    fn with_db<T>(&self, f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
        let g = self.db.lock().unwrap();
        match g.as_ref() {
            Some(c) => f(c),
            None => Err("Base de statistiques indisponible".into()),
        }
    }

    pub fn apply_rgb_profile(&self, name: &str) -> Result<Vec<String>, String> {
        let p = {
            let c = self.cfg.lock().unwrap();
            c.rgb.profiles.iter().find(|p| p.name == name).cloned()
        }
        .ok_or_else(|| format!("Profil RGB inconnu : {name}"))?;
        let mut r = self.ensure_rgb_exclusive();
        r.extend(self.rgb.apply_profile(&p)?);
        let mut c = self.cfg.lock().unwrap();
        c.rgb.active_profile = name.into();
        let _ = config::save(&c);
        Ok(r)
    }

    /// If the user asked for it, stop the chosen RGB software before MY CONTROL CENTER drives the LEDs.
    /// Does nothing when none of them is running (so the administrator prompt appears at most once).
    pub fn ensure_rgb_exclusive(&self) -> Vec<String> {
        let (enabled, ids) = {
            let c = self.cfg.lock().unwrap();
            (c.rgb.software.stop_before_apply && !c.general.simulation_mode, c.rgb.software.selected.clone())
        };
        if !enabled || ids.is_empty() {
            return vec![];
        }
        self.stop_rgb_software(&ids)
    }

    pub fn stop_rgb_software(&self, ids: &[String]) -> Vec<String> {
        let (report, stopped) = rgbsoft::stop(ids);
        if !stopped.is_empty() {
            let mut c = self.cfg.lock().unwrap();
            rgbsoft::merge(&mut c.rgb.software.stopped, stopped);
            let _ = config::save(&c);
        }
        if !report.is_empty() {
            logger::info("rgb", format!("Logiciels RGB arrêtés : {}", report.join(" · ")));
        }
        report
    }

    pub fn restart_rgb_software(&self) -> Vec<String> {
        let list = self.cfg.lock().unwrap().rgb.software.stopped.clone();
        if list.is_empty() {
            return vec!["Aucun logiciel arrêté par MY CONTROL CENTER".into()];
        }
        self.rgb.stop_effect();
        let report = rgbsoft::restart(&list);
        let mut c = self.cfg.lock().unwrap();
        c.rgb.software.stopped.clear();
        let _ = config::save(&c);
        logger::info("rgb", format!("Logiciels RGB relancés : {}", report.join(" · ")));
        report
    }

    pub fn apply_fan_profile(&self, name: &str) -> Result<(), String> {
        let (exe, file) = {
            let c = self.cfg.lock().unwrap();
            let p = c.cooling.profiles.iter().find(|p| p.name == name).ok_or_else(|| format!("Profil de ventilation inconnu : {name}"))?;
            (c.cooling.fancontrol_path.clone(), p.config_file.clone())
        };
        cooling::switch_config(&exe, &file)?;
        let mut c = self.cfg.lock().unwrap();
        c.cooling.active_profile = name.into();
        let _ = config::save(&c);
        Ok(())
    }

    pub fn apply_amd_profile(&self, name: &str) -> Result<Vec<String>, String> {
        let p = {
            let c = self.cfg.lock().unwrap();
            c.amd.profiles.iter().find(|p| p.name == name).cloned()
        }
        .ok_or_else(|| format!("Profil AMD inconnu : {name}"))?;
        let mut out = Vec::new();
        if !p.power_plan.is_empty() {
            out.push(match winmgr::set_power_plan(&p.power_plan) {
                Ok(_) => "mode d'alimentation appliqué".to_string(),
                Err(e) => format!("mode d'alimentation : {e}"),
            });
        }
        if let Some(gm) = p.game_mode {
            out.push(match winmgr::set_game_mode(gm) {
                Ok(_) => format!("Mode Jeu {}", if gm { "activé" } else { "désactivé" }),
                Err(e) => format!("Mode Jeu : {e}"),
            });
        }
        if p.high_perf_gpu {
            // apply to running games' executables
            let games = self.games.lock().unwrap().clone();
            let running: Vec<String> = self.running_games.lock().unwrap().keys().cloned().collect();
            for g in games.iter().filter(|g| running.contains(&g.id)) {
                for exe in running_exes_in(&g.install_dir) {
                    if winmgr::set_gpu_preference(&exe, true).is_ok() {
                        out.push(format!("GPU hautes performances : {}", std::path::Path::new(&exe).file_name().unwrap_or_default().to_string_lossy()));
                    }
                }
            }
        }
        let mut c = self.cfg.lock().unwrap();
        c.amd.active_profile = name.into();
        let _ = config::save(&c);
        Ok(out)
    }
}

fn running_exes_in(dir: &str) -> Vec<String> {
    let d = dir.to_lowercase();
    if d.len() < 4 {
        return vec![];
    }
    process_list().into_iter().filter(|(_, p)| p.starts_with(&d)).map(|(_, p)| p).collect()
}

/// (lowercase name, lowercase full path) of every process.
pub fn process_list() -> Vec<(String, String)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet));
    sys.processes()
        .values()
        .map(|p| {
            (
                p.name().to_string_lossy().to_lowercase(),
                p.exe().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(),
            )
        })
        .collect()
}

type Shared<'a> = State<'a, Arc<AppState>>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

fn simulated(st: &AppState, what: &str) -> Option<String> {
    if st.cfg.lock().unwrap().general.simulation_mode {
        logger::info("simulation", what.to_string());
        Some(format!("[simulation] {what}"))
    } else {
        None
    }
}

// ============================================================ monitoring loop

fn monitor_loop(st: Arc<AppState>) {
    let si = sensors::load_static_info();
    *st.static_info.lock().unwrap() = si.clone();
    let mut collector = sensors::Collector::new(si);
    let mut last_sample = Instant::now() - Duration::from_secs(3600);
    let mut last_proc = Instant::now() - Duration::from_secs(60);
    let mut last_purge = Instant::now() - Duration::from_secs(86400);
    let mut last_alert: HashMap<&'static str, Instant> = HashMap::new();
    let mut rp_running = false;
    loop {
        let t0 = Instant::now();
        let cfg = st.cfg.lock().unwrap().clone();
        let snap = collector.collect(&cfg.hardware.lhm_url, &cfg.hardware.latency_host);

        // ring buffer for dashboard charts (10 min at 1 s)
        {
            let mut r = st.ring.lock().unwrap();
            r.push_back(MiniPoint {
                ts: snap.ts,
                cpu: snap.cpu.load,
                gpu: snap.gpu.load,
                cpu_temp: snap.cpu.temp,
                gpu_temp: snap.gpu.temp,
                ram: snap.ram.percent,
                rx: snap.net_rx_bps,
                tx: snap.net_tx_bps,
            });
            while r.len() > 600 {
                r.pop_front();
            }
        }

        // temperature alerts (1 per minute per sensor)
        if cfg.notifications.temp_alerts {
            let checks: [(&'static str, Option<f64>, f64); 2] =
                [("CPU", snap.cpu.temp, cfg.hardware.cpu_temp_alert), ("GPU", snap.gpu.temp, cfg.hardware.gpu_temp_alert)];
            for (name, v, limit) in checks {
                if let Some(v) = v {
                    if v >= limit && last_alert.get(name).map(|t| t.elapsed().as_secs() > 60).unwrap_or(true) {
                        last_alert.insert(name, Instant::now());
                        let msg = format!("Température {name} élevée : {v:.0} °C (seuil {limit:.0} °C)");
                        logger::warn("hardware", msg.clone());
                        st.emit("alert", &msg);
                    }
                }
            }
        }

        // statistics
        if cfg.stats.enabled && last_sample.elapsed().as_secs() >= cfg.stats.sample_interval_s.max(1) {
            last_sample = Instant::now();
            let _ = st.with_db(|c| stats::insert_sample(c, &snap));
            if last_purge.elapsed().as_secs() > 3600 {
                last_purge = Instant::now();
                let _ = st.with_db(|c| stats::purge(c, cfg.stats.retention_days));
                logger::purge_old(30);
            }
        }

        st.emit("snapshot", &snap);
        *st.snap.lock().unwrap() = snap;

        // games & Remote Play detection every 3 s
        if last_proc.elapsed().as_secs() >= 3 {
            last_proc = Instant::now();
            let procs = process_list();
            let games = st.games.lock().unwrap().clone();
            let now_running: HashSet<String> = games::running(&games, &procs).into_iter().collect();
            let before: HashSet<String> = st.running_games.lock().unwrap().keys().cloned().collect();
            for id in now_running.difference(&before) {
                let g = games.iter().find(|g| &g.id == id).cloned().unwrap_or_default();
                let sid = st.with_db(|c| stats::start_session(c, "game", id, &g.name, &g.platform)).unwrap_or(-1);
                st.running_games.lock().unwrap().insert(id.clone(), sid);
                logger::info("games", format!("Jeu détecté : {}", g.name));
                st.emit("game", &serde_json::json!({"event": "start", "id": id, "name": g.name}));
                let s2 = st.clone();
                let ev = Event::GameStart(id.clone());
                std::thread::spawn(move || automation::handle(&s2, ev));
            }
            for id in before.difference(&now_running) {
                if let Some(sid) = st.running_games.lock().unwrap().remove(id) {
                    let _ = st.with_db(|c| stats::end_session(c, sid));
                }
                st.emit("game", &serde_json::json!({"event": "stop", "id": id}));
                let s2 = st.clone();
                let ev = Event::GameStop(id.clone());
                std::thread::spawn(move || automation::handle(&s2, ev));
            }
            let rp = procs.iter().any(|(n, _)| n == "remoteplay.exe");
            if rp != rp_running {
                rp_running = rp;
                if rp {
                    let sid = st.with_db(|c| stats::start_session(c, "remoteplay", "ps5:remoteplay", "PS Remote Play", "PlayStation")).ok();
                    *st.rp_session.lock().unwrap() = sid;
                } else if let Some(sid) = st.rp_session.lock().unwrap().take() {
                    let _ = st.with_db(|c| stats::end_session(c, sid));
                }
                st.emit("remoteplay", &rp);
                let s2 = st.clone();
                let ev = if rp { Event::RemotePlayStart } else { Event::RemotePlayStop };
                std::thread::spawn(move || automation::handle(&s2, ev));
            }
        }

        let poll = Duration::from_millis(cfg.hardware.poll_ms.clamp(250, 10_000));
        let el = t0.elapsed();
        if el < poll {
            std::thread::sleep(poll - el);
        }
    }
}

// ============================================================ commands: general

#[tauri::command]
fn get_config(st: Shared) -> AppConfig {
    st.cfg.lock().unwrap().clone()
}

#[tauri::command]
async fn save_config(st: Shared<'_>, mut cfg: AppConfig) -> Result<(), String> {
    let old_autostart = {
        // "active profile" fields are runtime state owned by the backend: never overwritten by the UI copy.
        let cur = st.cfg.lock().unwrap();
        cfg.rgb.active_profile = cur.rgb.active_profile.clone();
        cfg.cooling.active_profile = cur.cooling.active_profile.clone();
        cfg.amd.active_profile = cur.amd.active_profile.clone();
        cfg.remote_play.active_profile = cur.remote_play.active_profile.clone();
        cfg.rgb.software.stopped = cur.rgb.software.stopped.clone();
        cur.general.start_with_windows
    };
    config::save(&cfg)?;
    st.rgb.set_endpoint(&cfg.rgb.host, cfg.rgb.port);
    if old_autostart != cfg.general.start_with_windows && simulated(&st, "démarrage avec Windows").is_none() {
        winmgr::set_self_autostart(cfg.general.start_with_windows)?;
    }
    *st.cfg.lock().unwrap() = cfg;
    Ok(())
}

#[tauri::command]
async fn export_config(st: Shared<'_>, path: String) -> Result<(), String> {
    let c = st.cfg.lock().unwrap().clone();
    std::fs::write(&path, serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_config(st: Shared<'_>, path: String) -> Result<AppConfig, String> {
    let s = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let c: AppConfig = serde_json::from_str(&s).map_err(|e| format!("Fichier invalide : {e}"))?;
    config::save(&c)?;
    *st.cfg.lock().unwrap() = c.clone();
    logger::info("config", format!("Configuration importée depuis {path}"));
    Ok(c)
}

#[tauri::command]
async fn reset_config(st: Shared<'_>) -> Result<AppConfig, String> {
    let backup = config::config_path().with_extension("json.before-reset");
    let _ = std::fs::copy(config::config_path(), backup);
    let c = AppConfig::default();
    config::save(&c)?;
    *st.cfg.lock().unwrap() = c.clone();
    Ok(c)
}

#[tauri::command]
fn get_logs() -> Vec<logger::LogEntry> {
    logger::recent()
}

#[tauri::command]
async fn open_target(target: String) -> Result<(), String> {
    blocking(move || util::shell_open(&target)).await
}

#[tauri::command]
fn data_dir() -> String {
    util::app_data_dir().to_string_lossy().to_string()
}

#[derive(Serialize)]
struct ModuleDiag {
    module: String,
    status: String, // ok | partial | missing | error
    detail: String,
}

#[tauri::command]
async fn diagnostics(st: Shared<'_>) -> Result<Vec<ModuleDiag>, String> {
    let st = st.inner().clone();
    blocking(move || {
        let cfg = st.cfg.lock().unwrap().clone();
        // At startup the first measurement may not exist yet: wait for it (max 5 s).
        for _ in 0..50 {
            if st.snap.lock().unwrap().cpu.threads > 0 { break; }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let snap = st.snap.lock().unwrap().clone();
        let si = st.static_info.lock().unwrap().clone();
        let procs = util::running_process_names();
        let m = |module: &str, status: &str, detail: String| ModuleDiag { module: module.into(), status: status.into(), detail };
        let mut v = vec![];
        v.push(m("Monitoring Windows (CPU, RAM, disques, réseau)", "ok", format!("{} threads, {} disques", snap.cpu.threads, snap.disks.len())));
        v.push(if snap.gpu_counters_ok { m("Compteurs GPU Windows", "ok", "Charge GPU et VRAM".into()) } else { m("Compteurs GPU Windows", "error", "Compteurs « GPU Engine » indisponibles".into()) });
        let lhm_exe = if cfg.hardware.lhm_path.is_empty() { "non configuré".to_string() } else { cfg.hardware.lhm_path.clone() };
        v.push(if snap.lhm_ok {
            m("LibreHardwareMonitor", "ok", format!("{} capteurs", snap.sensors.len()))
        } else {
            m("LibreHardwareMonitor", "partial", format!("{} — températures/ventilateurs/puissance indisponibles. Exécutable : {lhm_exe}", snap.lhm_error))
        });
        let r = st.rgb.connect();
        v.push(match r {
            Ok(c) => m("OpenRGB SDK", "ok", format!("protocole {}", c.protocol)),
            Err(e) => m("OpenRGB SDK", if procs.iter().any(|p| p == "openrgb.exe") { "error" } else { "missing" }, e),
        });
        let fc = cooling::status(&cfg.cooling.fancontrol_path);
        v.push(if !fc.installed {
            m("FanControl", "missing", "Non installé".into())
        } else {
            let controls: usize = fc.configs.iter().map(|c| c.controls.len()).max().unwrap_or(0);
            m("FanControl", if controls > 0 { "ok" } else { "partial" }, format!("{} configuration(s), {} ventilateur(s) pilotable(s) configuré(s), {}", fc.configs.len(), controls, if fc.running { "lancé" } else { "arrêté" }))
        });
        let wp = wallpaper::status(&cfg.wallpaper.exe_path);
        v.push(if wp.installed { m("Wallpaper Engine", "ok", format!("{} fonds, {}", wp.wallpapers.len(), if wp.running { "lancé" } else { "arrêté" })) } else { m("Wallpaper Engine", "missing", "Non trouvé".into()) });
        let a = amd::status(&si);
        v.push(if a.adrenalin_installed { m("AMD Software: Adrenalin", "ok", format!("{} — pilote {}", a.adrenalin_version, a.driver_version)) } else { m("AMD Software: Adrenalin", "missing", "Non trouvé".into()) });
        v.push(match playstation::find_client(&cfg.remote_play.exe_path) {
            Some(p) => m("PS Remote Play", "ok", p),
            None => m("PS Remote Play", "missing", "Client officiel non installé".into()),
        });
        let n = st.games.lock().unwrap().len();
        v.push(m("Bibliothèque de jeux", if n > 0 { "ok" } else { "partial" }, format!("{n} jeux détectés")));
        v.push(match st.db.lock().unwrap().as_ref() {
            Some(_) => m("Statistiques (SQLite)", "ok", util::app_data_dir().join("stats.db").to_string_lossy().to_string()),
            None => m("Statistiques (SQLite)", "error", "Base non ouverte".into()),
        });
        v.push(m("Droits administrateur", if util::is_admin() { "ok" } else { "partial" }, if util::is_admin() { "Oui".into() } else { "Non : PresentMon et certains capteurs demandent l'administrateur".into() }));
        if cfg.general.simulation_mode {
            v.push(m("Mode simulation", "partial", "Activé : aucune modification système n'est appliquée".into()));
        }
        Ok(v)
    })
    .await
}

// ============================================================ commands: hardware

#[tauri::command]
fn get_snapshot(st: Shared) -> Snapshot {
    st.snap.lock().unwrap().clone()
}

#[tauri::command]
fn get_recent(st: Shared) -> Vec<MiniPoint> {
    st.ring.lock().unwrap().iter().cloned().collect()
}

#[tauri::command]
fn get_static_info(st: Shared) -> StaticInfo {
    st.static_info.lock().unwrap().clone()
}

#[tauri::command]
async fn lhm_find() -> Result<Option<String>, String> {
    blocking(|| {
        let candidates = [r"C:\Program Files\LibreHardwareMonitor\LibreHardwareMonitor.exe", r"D:\gta6\librehardware\LibreHardwareMonitor.exe"];
        Ok(candidates.iter().find(|p| std::path::Path::new(p).exists()).map(|s| s.to_string()))
    })
    .await
}

/// Enable LHM's web server in its config and start it elevated (UAC shown to the user).
#[tauri::command]
async fn lhm_start(st: Shared<'_>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        let exe = st.cfg.lock().unwrap().hardware.lhm_path.clone();
        if exe.is_empty() || !std::path::Path::new(&exe).exists() {
            return Err("Indiquez l'emplacement de LibreHardwareMonitor.exe dans Paramètres > Hardware".into());
        }
        let changed = sensors::lhm::enable_web_server(&exe)?;
        let running = util::running_process_names().iter().any(|p| p == "librehardwaremonitor.exe");
        if running && changed {
            return Ok("Serveur web activé dans la configuration : fermez puis relancez LibreHardwareMonitor.".into());
        }
        if running {
            return Ok("LibreHardwareMonitor est déjà lancé. Vérifiez Options > Remote Web Server > Run.".into());
        }
        util::shell_runas(&exe, "")?;
        Ok("LibreHardwareMonitor démarré (validez la demande d'administrateur).".into())
    })
    .await
}

// ============================================================ commands: RGB

#[tauri::command]
async fn rgb_status(st: Shared<'_>) -> Result<rgb::RgbStatus, String> {
    let st = st.inner().clone();
    blocking(move || Ok(st.rgb.status())).await
}

fn parse_colors(c: &[String]) -> Vec<openrgb::Rgb> {
    c.iter().filter_map(|h| openrgb::Rgb::from_hex(h)).collect()
}

#[tauri::command]
async fn rgb_effect(st: Shared<'_>, effect: String, colors: Vec<String>, speed: u32, brightness: u32, devices: Vec<String>) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("RGB effet {effect}")) {
            return Ok(vec![s]);
        }
        let mut r = st.ensure_rgb_exclusive();
        r.extend(st.rgb.start_effect(&effect, parse_colors(&colors), speed, brightness, devices)?);
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn rgbsoft_status(st: Shared<'_>) -> Result<Vec<rgbsoft::VendorState>, String> {
    let st = st.inner().clone();
    blocking(move || {
        let stopped = st.cfg.lock().unwrap().rgb.software.stopped.clone();
        Ok(rgbsoft::detect(&stopped))
    })
    .await
}

/// Stop the given RGB software now (ids empty = the ones selected in the settings).
#[tauri::command]
async fn rgbsoft_stop(st: Shared<'_>, ids: Vec<String>) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        let ids = if ids.is_empty() { st.cfg.lock().unwrap().rgb.software.selected.clone() } else { ids };
        if ids.is_empty() {
            return Err("Aucun logiciel sélectionné".into());
        }
        if let Some(s) = simulated(&st, &format!("arrêt des logiciels RGB {}", ids.join(", "))) {
            return Ok(vec![s]);
        }
        let r = st.stop_rgb_software(&ids);
        Ok(if r.is_empty() { vec!["Aucun de ces logiciels ne tournait".into()] } else { r })
    })
    .await
}

#[tauri::command]
async fn rgbsoft_restart(st: Shared<'_>) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, "relance des logiciels RGB") {
            return Ok(vec![s]);
        }
        Ok(st.restart_rgb_software())
    })
    .await
}

#[tauri::command]
async fn rgb_stop(st: Shared<'_>) -> Result<(), String> {
    let st = st.inner().clone();
    blocking(move || {
        st.rgb.stop_effect();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn rgb_mode(st: Shared<'_>, device: u32, mode: String, colors: Vec<String>, speed: Option<u32>, brightness: Option<u32>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("RGB mode {mode} sur appareil {device}")) {
            return Ok(s);
        }
        st.ensure_rgb_exclusive();
        st.rgb.set_hardware_mode(device, &mode, &parse_colors(&colors), speed, brightness).map(|_| format!("Mode « {mode} » appliqué"))
    })
    .await
}

#[tauri::command]
async fn rgb_device_color(st: Shared<'_>, device: u32, color: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("RGB couleur {color} sur appareil {device}")) {
            return Ok(s);
        }
        let c = openrgb::Rgb::from_hex(&color).ok_or("Couleur invalide")?;
        st.ensure_rgb_exclusive();
        st.rgb.set_device_color(device, c)
    })
    .await
}

#[tauri::command]
async fn rgb_apply_profile(st: Shared<'_>, name: String) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("profil RGB {name}")) {
            return Ok(vec![s]);
        }
        st.apply_rgb_profile(&name)
    })
    .await
}

#[tauri::command]
async fn rgb_start_openrgb(st: Shared<'_>) -> Result<String, String> {
    let exe = st.cfg.lock().unwrap().rgb.openrgb_path.clone();
    blocking(move || {
        if !std::path::Path::new(&exe).exists() {
            return Err(format!("OpenRGB introuvable : {exe}"));
        }
        util::spawn_detached(&exe, &["--server", "--startminimized"])?;
        Ok("OpenRGB lancé avec le serveur SDK".into())
    })
    .await
}

// ============================================================ commands: cooling

#[tauri::command]
async fn cooling_status(st: Shared<'_>) -> Result<cooling::CoolingStatus, String> {
    let exe = st.cfg.lock().unwrap().cooling.fancontrol_path.clone();
    blocking(move || Ok(cooling::status(&exe))).await
}

#[tauri::command]
async fn cooling_switch(st: Shared<'_>, file: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("FanControl --config {file}")) {
            return Ok(s);
        }
        let exe = st.cfg.lock().unwrap().cooling.fancontrol_path.clone();
        cooling::switch_config(&exe, &file)?;
        Ok("Configuration FanControl chargée".into())
    })
    .await
}

#[tauri::command]
async fn cooling_apply_profile(st: Shared<'_>, name: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("profil ventilation {name}")) {
            return Ok(s);
        }
        st.apply_fan_profile(&name).map(|_| format!("Profil « {name} » appliqué"))
    })
    .await
}

/// Switch back to the configuration marked safe (default: FanControl's userConfig.json).
#[tauri::command]
async fn cooling_restore_safe(st: Shared<'_>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        let (exe, safe) = {
            let c = st.cfg.lock().unwrap();
            (c.cooling.fancontrol_path.clone(), c.cooling.safe_config.clone())
        };
        let file = if safe.is_empty() { cooling::config_dir(&exe).join("userConfig.json").to_string_lossy().to_string() } else { safe };
        if let Some(s) = simulated(&st, &format!("restauration ventilation {file}")) {
            return Ok(s);
        }
        cooling::switch_config(&exe, &file)?;
        st.cfg.lock().unwrap().cooling.active_profile.clear();
        Ok(format!("Configuration sûre restaurée : {file}"))
    })
    .await
}

// ============================================================ commands: games

#[tauri::command]
async fn games_list(st: Shared<'_>, refresh: bool) -> Result<Vec<games::Game>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if refresh || st.games.lock().unwrap().is_empty() {
            let cfg = st.cfg.lock().unwrap().games.clone();
            let list = games::scan(&cfg);
            *st.games.lock().unwrap() = list;
        }
        Ok(st.games.lock().unwrap().clone())
    })
    .await
}

#[derive(Serialize)]
struct GameExtra {
    running: Vec<String>,
    playtime: Vec<stats::PlayTime>,
    launches: Vec<(i64, String, String)>,
}

#[tauri::command]
async fn games_extra(st: Shared<'_>) -> Result<GameExtra, String> {
    let st = st.inner().clone();
    blocking(move || {
        Ok(GameExtra {
            running: st.running_games.lock().unwrap().keys().cloned().collect(),
            playtime: st.with_db(|c| stats::playtime(c, 0)).unwrap_or_default(),
            launches: st.with_db(|c| Ok(stats::recent_launches(c, 20))).unwrap_or_default(),
        })
    })
    .await
}

#[tauri::command]
async fn game_launch(st: Shared<'_>, id: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        let g = st.games.lock().unwrap().iter().find(|g| g.id == id).cloned().ok_or("Jeu introuvable")?;
        let _ = st.with_db(|c| {
            stats::record_launch(c, &g.id, &g.name);
            Ok(())
        });
        if let Some(s) = simulated(&st, &format!("lancement {}", g.name)) {
            return Ok(s);
        }
        games::launch(&g)?;
        logger::info("games", format!("Lancement : {} ({})", g.name, g.platform));
        Ok(if g.direct_launch { format!("{} lancé", g.name) } else { format!("Lanceur {} ouvert", g.platform) })
    })
    .await
}

#[tauri::command]
async fn game_update(st: Shared<'_>, id: String, favorite: Option<bool>, category: Option<String>, hidden: Option<bool>) -> Result<(), String> {
    let mut c = st.cfg.lock().unwrap();
    if let Some(f) = favorite {
        c.games.favorites.retain(|x| x != &id);
        if f {
            c.games.favorites.push(id.clone());
        }
    }
    if let Some(cat) = category {
        if cat.is_empty() {
            c.games.categories.remove(&id);
        } else {
            c.games.categories.insert(id.clone(), cat);
        }
    }
    if let Some(h) = hidden {
        c.games.hidden.retain(|x| x != &id);
        if h {
            c.games.hidden.push(id.clone());
        }
    }
    config::save(&c)?;
    let g = c.games.clone();
    drop(c);
    for game in st.games.lock().unwrap().iter_mut() {
        game.favorite = g.favorites.contains(&game.id);
        game.category = g.categories.get(&game.id).cloned().unwrap_or_default();
    }
    Ok(())
}

#[tauri::command]
async fn game_add_manual(st: Shared<'_>, name: String, exe: String, args: String, cover: String, category: String) -> Result<(), String> {
    if !std::path::Path::new(&exe).exists() {
        return Err("Exécutable introuvable".into());
    }
    let mut c = st.cfg.lock().unwrap();
    c.games.manual.push(config::ManualGame { id: format!("manual:{}", util::now_ms()), name, exe, args, cover, category });
    config::save(&c)
}

#[tauri::command]
async fn game_remove_manual(st: Shared<'_>, id: String) -> Result<(), String> {
    let mut c = st.cfg.lock().unwrap();
    c.games.manual.retain(|g| g.id != id);
    config::save(&c)
}

// ============================================================ commands: AMD

#[tauri::command]
async fn amd_status(st: Shared<'_>) -> Result<amd::AmdStatus, String> {
    let si = st.static_info.lock().unwrap().clone();
    blocking(move || Ok(amd::status(&si))).await
}

#[tauri::command]
async fn amd_apply_profile(st: Shared<'_>, name: String) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("profil AMD {name}")) {
            return Ok(vec![s]);
        }
        st.apply_amd_profile(&name)
    })
    .await
}

#[tauri::command]
async fn amd_open_adrenalin() -> Result<(), String> {
    blocking(amd::open_adrenalin).await
}

#[tauri::command]
async fn amd_measure_fps(process: String, seconds: u32) -> Result<amd::FrameStats, String> {
    blocking(move || Ok(amd::measure_fps(&process, seconds.clamp(3, 120)))).await
}

// ============================================================ commands: wallpaper

#[tauri::command]
async fn wp_status(st: Shared<'_>) -> Result<wallpaper::WpStatus, String> {
    let exe = st.cfg.lock().unwrap().wallpaper.exe_path.clone();
    blocking(move || Ok(wallpaper::status(&exe))).await
}

#[tauri::command]
async fn wp_control(st: Shared<'_>, command: String) -> Result<String, String> {
    let allowed = ["pause", "play", "stop", "mute", "unmute", "nextWallpaper"];
    if !allowed.contains(&command.as_str()) {
        return Err("Commande non autorisée".into());
    }
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("Wallpaper Engine {command}")) {
            return Ok(s);
        }
        let exe = st.cfg.lock().unwrap().wallpaper.exe_path.clone();
        wallpaper::control(&exe, &[&command]).map(|_| "Commande envoyée".into())
    })
    .await
}

#[tauri::command]
async fn wp_open(st: Shared<'_>, file: String, monitor: Option<u32>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("Wallpaper Engine ouvrir {file}")) {
            return Ok(s);
        }
        let exe = st.cfg.lock().unwrap().wallpaper.exe_path.clone();
        wallpaper::open_wallpaper(&exe, &file, monitor).map(|_| "Fond d'écran appliqué".into())
    })
    .await
}

#[tauri::command]
async fn wp_profile(st: Shared<'_>, name: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("Wallpaper Engine profil {name}")) {
            return Ok(s);
        }
        let exe = st.cfg.lock().unwrap().wallpaper.exe_path.clone();
        wallpaper::control(&exe, &["openProfile", "-profile", &name]).map(|_| "Profil chargé".into())
    })
    .await
}

// ============================================================ commands: Windows

#[derive(Serialize)]
struct WinInfo {
    theme: winmgr::ThemeInfo,
    startup: Vec<winmgr::StartupApp>,
    power_plans: Vec<winmgr::PowerPlan>,
    displays: Vec<winmgr::Display>,
    audio: Vec<winmgr::AudioDevice>,
    game_mode: Option<bool>,
    hags: Option<bool>,
    windowed_opt: Option<bool>,
    static_info: StaticInfo,
    uptime_s: u64,
    computer: String,
    user: String,
}

#[tauri::command]
async fn win_info(st: Shared<'_>) -> Result<WinInfo, String> {
    let si = st.static_info.lock().unwrap().clone();
    blocking(move || {
        Ok(WinInfo {
            theme: winmgr::theme(),
            startup: winmgr::startup_apps(),
            power_plans: winmgr::power_plans(),
            displays: winmgr::displays(),
            audio: winmgr::audio_devices(),
            game_mode: winmgr::game_mode(),
            hags: winmgr::hags_enabled(),
            windowed_opt: winmgr::windowed_optimizations(),
            static_info: si,
            uptime_s: sysinfo::System::uptime(),
            computer: sysinfo::System::host_name().unwrap_or_default(),
            user: std::env::var("USERNAME").unwrap_or_default(),
        })
    })
    .await
}

#[tauri::command]
async fn win_set(st: Shared<'_>, setting: String, value: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("Windows {setting} = {value}")) {
            return Ok(s);
        }
        match setting.as_str() {
            "dark_mode" => winmgr::set_dark_mode(value == "true", true, true).map(|_| "Thème appliqué".into()),
            "apps_dark" => winmgr::set_dark_mode(value == "true", true, false).map(|_| "Thème des applications appliqué".into()),
            "system_dark" => winmgr::set_dark_mode(value == "true", false, true).map(|_| "Thème système appliqué".into()),
            "wallpaper" => winmgr::set_wallpaper(&value).map(|_| "Fond d'écran appliqué".into()),
            "power_plan" => winmgr::set_power_plan(&value).map(|_| "Mode d'alimentation activé".into()),
            "game_mode" => winmgr::set_game_mode(value == "true").map(|_| "Mode Jeu mis à jour".into()),
            s if s.starts_with("startup:") => winmgr::set_startup_enabled(&s[8..], value == "true").map(|_| "Démarrage mis à jour".into()),
            _ => Err(format!("Paramètre inconnu : {setting}")),
        }
    })
    .await
}

/// Sensitive actions: the interface asks for confirmation before calling this.
#[tauri::command]
async fn win_action(st: Shared<'_>, action: String, confirmed: bool) -> Result<String, String> {
    if !confirmed && action != "lock" && action != "cancel" {
        return Err("Confirmation requise".into());
    }
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("action système {action}")) {
            return Ok(s);
        }
        logger::info("windows", format!("Action système : {action}"));
        match action.as_str() {
            "lock" => winmgr::lock().map(|_| "Session verrouillée".into()),
            "sleep" => winmgr::sleep().map(|_| "Mise en veille".into()),
            "restart" => winmgr::restart().map(|_| "Redémarrage dans 10 s (annulable)".into()),
            "shutdown" => winmgr::shutdown().map(|_| "Arrêt dans 10 s (annulable)".into()),
            "cancel" => winmgr::cancel_shutdown().map(|_| "Arrêt/redémarrage annulé".into()),
            _ => Err("Action inconnue".into()),
        }
    })
    .await
}

// ============================================================ commands: PlayStation

#[derive(Serialize)]
struct PsStatus {
    remote_play: playstation::RemotePlayStatus,
    controllers: Vec<playstation::Controller>,
    active_profile: String,
}

#[tauri::command]
async fn ps_status(st: Shared<'_>) -> Result<PsStatus, String> {
    let st = st.inner().clone();
    blocking(move || {
        let cfg = st.cfg.lock().unwrap().clone();
        let exe = playstation::find_client(&cfg.remote_play.exe_path);
        let pid = playstation::rp_pid();
        let mut rp = playstation::RemotePlayStatus {
            installed: exe.is_some(),
            exe: exe.unwrap_or_default(),
            running: pid.is_some(),
            pid,
            download_url: playstation::RP_DOWNLOAD.into(),
            ..Default::default()
        };
        if let Some(p) = pid {
            rp.window = playstation::main_window(p);
            rp.gpu = st.snap.lock().unwrap().gpu_per_pid.get(&p).copied();
            use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
            let mut sys = System::new();
            let pp = Pid::from_u32(p);
            sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pp]), true, ProcessRefreshKind::nothing().with_cpu().with_memory());
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(250)));
            sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pp]), true, ProcessRefreshKind::nothing().with_cpu().with_memory());
            if let Some(pr) = sys.process(pp) {
                let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
                rp.cpu = Some(pr.cpu_usage() as f64 / n);
                rp.mem_mb = Some(pr.memory() as f64 / 1048576.0);
            }
        }
        Ok(PsStatus { remote_play: rp, controllers: playstation::controllers(), active_profile: cfg.remote_play.active_profile })
    })
    .await
}

#[tauri::command]
async fn ps_discover(st: Shared<'_>) -> Result<Vec<playstation::Console>, String> {
    let ip = st.cfg.lock().unwrap().remote_play.ps5_ip.clone();
    blocking(move || {
        let mut found = playstation::discover(&ip, 1500)?;
        found.sort_by(|a, b| a.ip.cmp(&b.ip));
        Ok(found)
    })
    .await
}

#[tauri::command]
async fn ps_ping(ip: String) -> Result<Option<f64>, String> {
    blocking(move || Ok(sensors::ping(&ip, 800))).await
}

#[tauri::command]
async fn rp_launch(st: Shared<'_>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        let exe = playstation::find_client(&st.cfg.lock().unwrap().remote_play.exe_path).ok_or("PS Remote Play n'est pas installé")?;
        if let Some(s) = simulated(&st, "lancement PS Remote Play") {
            return Ok(s);
        }
        if playstation::rp_pid().is_some() {
            playstation::window_action("focus")?;
            return Ok("PS Remote Play mis au premier plan".into());
        }
        util::shell_open(&exe)?;
        Ok("PS Remote Play lancé".into())
    })
    .await
}

#[tauri::command]
async fn rp_window(st: Shared<'_>, action: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if action == "close" {
            if let Some(s) = simulated(&st, "fermeture PS Remote Play") {
                return Ok(s);
            }
        }
        playstation::window_action(&action).map(|_| "OK".into())
    })
    .await
}

#[tauri::command]
fn rp_profiles() -> Vec<remoteplay::RpProfile> {
    remoteplay::profiles()
}

#[tauri::command]
async fn rp_apply_profile(st: Shared<'_>, name: String) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || remoteplay::apply_profile(&st, &name)).await
}

#[tauri::command]
async fn rp_run_test(st: Shared<'_>, profile: String, seconds: u32, with_fps: bool) -> Result<stats::RpTest, String> {
    let st = st.inner().clone();
    blocking(move || {
        let t = remoteplay::run_test(&st, &profile, seconds.clamp(5, 120), with_fps);
        let _ = st.with_db(|c| stats::insert_rp_test(c, &t));
        Ok(t)
    })
    .await
}

#[tauri::command]
async fn rp_tests(st: Shared<'_>) -> Result<Vec<stats::RpTest>, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| Ok(stats::rp_tests(c)))).await
}

// ============================================================ commands: automation

#[tauri::command]
fn automation_log(st: Shared) -> Vec<AutoEvent> {
    st.auto_log.lock().unwrap().iter().cloned().collect()
}

/// Run a rule's actions now (test button); nothing is recorded for restore.
#[tauri::command]
async fn automation_test(st: Shared<'_>, id: String) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        let rule = st.cfg.lock().unwrap().automation.rules.iter().find(|r| r.id == id).cloned().ok_or("Règle introuvable")?;
        let (r, _) = automation::run_actions(&st, &rule.actions, false);
        let simulated = st.cfg.lock().unwrap().general.simulation_mode;
        logger::info("automation", &format!("Test manuel « {} » : {}", rule.name, r.join(" · ")));
        let mut l = st.auto_log.lock().unwrap();
        l.push_front(AutoEvent { ts: util::now_ms(), rule: rule.name.clone(), event: "test manuel".into(), results: r.clone(), simulated });
        l.truncate(200);
        Ok(r)
    })
    .await
}

// ============================================================ commands: statistics

#[tauri::command]
async fn stats_history(st: Shared<'_>, from: i64, to: i64, bucket_ms: i64) -> Result<Vec<stats::Point>, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| stats::history(c, from, to, bucket_ms))).await
}

#[tauri::command]
async fn stats_sessions(st: Shared<'_>, limit: u32) -> Result<Vec<stats::Session>, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| stats::sessions(c, limit))).await
}

#[tauri::command]
async fn stats_playtime(st: Shared<'_>, since: i64) -> Result<Vec<stats::PlayTime>, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| stats::playtime(c, since))).await
}

#[tauri::command]
async fn stats_export(st: Shared<'_>, from: i64, to: i64, path: String) -> Result<usize, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| stats::export_csv(c, from, to, std::path::Path::new(&path)))).await
}

#[tauri::command]
async fn stats_clear(st: Shared<'_>) -> Result<(), String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| c.execute_batch("DELETE FROM samples; DELETE FROM sessions; DELETE FROM launches; DELETE FROM rp_tests;").map_err(|e| e.to_string()))).await
}

// ============================================================ entry point

pub fn run() {
    let cfg = config::load();
    logger::info("app", "Démarrage de MY CONTROL CENTER");
    let db = match stats::open() {
        Ok(c) => {
            stats::close_dangling(&c);
            Some(c)
        }
        Err(e) => {
            logger::error("stats", format!("SQLite : {e}"));
            None
        }
    };
    let state = Arc::new(AppState {
        rgb: rgb::RgbEngine::new(&cfg.rgb.host, cfg.rgb.port),
        cfg: Mutex::new(cfg),
        snap: Mutex::new(Snapshot::default()),
        ring: Mutex::new(VecDeque::new()),
        static_info: Mutex::new(StaticInfo::default()),
        db: Mutex::new(db),
        games: Mutex::new(Vec::new()),
        running_games: Mutex::new(HashMap::new()),
        rp_session: Mutex::new(None),
        restore: Mutex::new(HashMap::new()),
        auto_log: Mutex::new(VecDeque::new()),
        app: Mutex::new(None),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state.clone())
        .setup(move |app| {
            *state.app.lock().unwrap() = Some(app.handle().clone());
            // first-run: find LibreHardwareMonitor
            {
                let mut c = state.cfg.lock().unwrap();
                if c.hardware.lhm_path.is_empty() {
                    for p in [r"C:\Program Files\LibreHardwareMonitor\LibreHardwareMonitor.exe", r"D:\gta6\librehardware\LibreHardwareMonitor.exe"] {
                        if std::path::Path::new(p).exists() {
                            c.hardware.lhm_path = p.into();
                            let _ = config::save(&c);
                            break;
                        }
                    }
                }
            }
            let s1 = state.clone();
            std::thread::spawn(move || {
                let cfg = s1.cfg.lock().unwrap().games.clone();
                let list = games::scan(&cfg);
                logger::info("games", format!("{} jeux détectés", list.len()));
                *s1.games.lock().unwrap() = list;
            });
            let s2 = state.clone();
            std::thread::spawn(move || monitor_loop(s2));
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.minimize();
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config, save_config, export_config, import_config, reset_config, get_logs, open_target, data_dir, diagnostics,
            get_snapshot, get_recent, get_static_info, lhm_find, lhm_start,
            rgb_status, rgb_effect, rgb_stop, rgb_mode, rgb_device_color, rgb_apply_profile, rgb_start_openrgb,
            rgbsoft_status, rgbsoft_stop, rgbsoft_restart,
            cooling_status, cooling_switch, cooling_apply_profile, cooling_restore_safe,
            games_list, games_extra, game_launch, game_update, game_add_manual, game_remove_manual,
            amd_status, amd_apply_profile, amd_open_adrenalin, amd_measure_fps,
            wp_status, wp_control, wp_open, wp_profile,
            win_info, win_set, win_action,
            ps_status, ps_discover, ps_ping, rp_launch, rp_window, rp_profiles, rp_apply_profile, rp_run_test, rp_tests,
            automation_log, automation_test,
            stats_history, stats_sessions, stats_playtime, stats_export, stats_clear,
        ])
        .build(tauri::generate_context!())
        .expect("erreur au démarrage de MY CONTROL CENTER")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Relaunch the RGB software we stopped, if the user asked for it.
                let st = app.state::<Arc<AppState>>().inner().clone();
                let (restart, pending, sim) = {
                    let c = st.cfg.lock().unwrap();
                    (c.rgb.software.restart_on_exit, !c.rgb.software.stopped.is_empty(), c.general.simulation_mode)
                };
                if restart && pending && !sim {
                    st.restart_rgb_software();
                }
            }
        });
}
