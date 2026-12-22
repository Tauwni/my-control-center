//! MY CONTROL CENTER backend (Tauri 2 / Rust).
//! Each integration lives in its own module; this file owns the shared state,
//! the monitoring loop and the commands exposed to the interface.

pub mod adlx;
pub mod amd;
pub mod automation;
pub mod components;
pub mod config;
pub mod nvml;
pub mod crash;
pub mod diagnostics;
pub mod discord;
pub mod energy;
pub mod cooling;
pub mod games;
pub mod gfx;
pub mod instance;
pub mod lang;
mod logger;
pub mod openrgb;
pub mod overlay;
pub mod playstation;
pub mod profiles;
pub mod remoteplay;
pub mod rgb;
pub mod rgbsoft;
pub mod sensors;
pub mod stats;
pub mod steam;
pub mod storage;
pub mod themes;
pub mod util;
pub mod wallpaper;
pub mod winmgr;

use automation::{AutoEvent, Event, Restore};
use config::AppConfig;
use sensors::{Snapshot, StaticInfo};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
    /// measured CPU + GPU power
    pub watts: Option<f64>,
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
    /// driver settings changed for the running games, with the way back
    pub gfx: Mutex<gfx::Engine>,
    /// what the driver reported for each game the last time its settings were applied
    pub gfx_last: Mutex<HashMap<String, Vec<gfx::Outcome>>>,
    /// games started from the app and not seen running yet
    pub launching: Mutex<HashMap<String, Instant>>,
    /// "off", "bad_id", "refused", "closed" or "connected"
    pub discord: Mutex<String>,
    /// Steam was not running when a game was started from here: we opened it
    pub steam_ours: AtomicBool,
    /// main window minimized
    pub asleep: AtomicBool,
    /// process id of the Steam we opened (0 = none): a Steam the user started again is theirs
    pub steam_pid: AtomicU32,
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

    /// What the rules propose for this game, from the driver, the screen and the sessions already measured.
    pub fn game_proposal(&self, g: &games::Game, screen: &mut (u32, bool)) -> (String, bool, Option<f64>, Vec<profiles::Choice>) {
        let (chosen, manual) = {
            let c = self.cfg.lock().unwrap();
            (c.games.kinds.get(&g.id).cloned(), c.games.amd.get(&g.id).cloned().unwrap_or_default())
        };
        let vendor = self.static_info.lock().unwrap().gpu_vendor.clone();
        let kind = chosen.clone().unwrap_or_else(|| profiles::guess_kind(&g.name).to_string());
        let (hz, fps) = self.with_db(|c| Ok((stats::game_hz(c, &g.id), stats::free_fps(c, &g.id)))).unwrap_or_default();
        *screen = match hz {
            Some(h) => (h, true),
            None => (winmgr::displays().iter().find(|d| d.primary).map(|d| d.hz).unwrap_or(0), false),
        };
        let settings = if vendor == "amd" {
            adlx::status().settings.into_iter().map(|s| profiles::Known { id: s.id, supported: s.supported, enabled: s.enabled, min: s.min, max: s.max }).collect()
        } else {
            vec![]
        };
        let choices = profiles::propose(&vendor, &profiles::Ctx { kind: kind.clone(), hz: screen.0, fps, settings, manual });
        (kind, chosen.is_some(), fps, choices)
    }

    /// Settings to apply while this game runs: the user's choices, plus the proposal in automatic mode.
    fn game_sets(&self, g: &games::Game) -> Vec<gfx::Row> {
        let (mut sets, auto) = {
            let c = self.cfg.lock().unwrap();
            (c.games.amd.get(&g.id).cloned().unwrap_or_default(), c.games.profile_mode == "auto")
        };
        if auto {
            let (_, _, _, choices) = self.game_proposal(g, &mut (0, false));
            sets.extend(choices.into_iter().flat_map(|c| c.sets));
        }
        sets.into_iter().map(|s| (s.id, s.field, s.value)).collect()
    }

    /// Apply the AMD settings of a game (before its launch, or as soon as it is seen running) and tell the
    /// interface what the driver reports afterwards.
    pub fn game_amd_start(&self, g: &games::Game) {
        let sim = self.cfg.lock().unwrap().general.simulation_mode;
        if sim || self.static_info.lock().unwrap().gpu_vendor != "amd" || self.gfx.lock().unwrap().has(&g.id) {
            return;
        }
        let sets = self.game_sets(g);
        if sets.is_empty() {
            return;
        }
        let r = self.gfx.lock().unwrap().start(&g.id, &sets);
        let (ok, text) = match &r {
            Ok(o) => {
                let names = |st: &str| o.iter().filter(|x| x.state == st).map(|x| x.label.as_str()).collect::<Vec<_>>().join(", ");
                let (no, never) = (names("refused"), names("unsupported"));
                let mut t = vec![];
                if o.iter().any(|x| x.state == "applied") {
                    t.push(format!("Réglages AMD appliqués : {}", names("applied")));
                }
                if !no.is_empty() {
                    t.push(format!("Refusé par le pilote : {no}"));
                }
                if !never.is_empty() {
                    t.push(format!("Non pris en charge : {never}"));
                }
                (no.is_empty() && never.is_empty(), t.join(". "))
            }
            Err(e) => (false, format!("Réglages AMD : {e}")),
        };
        if ok {
            logger::info("amd", format!("{} : {text}", g.name));
        } else {
            logger::warn("amd", format!("{} : {text}", g.name));
        }
        self.gfx_last.lock().unwrap().insert(g.id.clone(), r.unwrap_or_default());
        self.emit("game_amd", &serde_json::json!({"id": g.id, "ok": ok, "text": text}));
    }

    /// Game closed (or never started): put the previous AMD settings back.
    pub fn game_amd_stop(&self, game_id: &str) {
        let mut e = self.gfx.lock().unwrap();
        if !e.has(game_id) {
            return;
        }
        if self.cfg.lock().unwrap().general.simulation_mode {
            logger::info("simulation", "rétablissement des réglages AMD (fait au retour en mode normal)");
            return;
        }
        let left = e.stop(game_id);
        if left.is_empty() {
            logger::info("amd", "Réglages AMD d'avant le jeu rétablis et vérifiés");
        } else {
            logger::warn("amd", format!("Pas encore rétabli : {} (nouvel essai au prochain démarrage)", left.join(", ")));
        }
    }

    /// A Steam game was seen: once Steam confirms it, close the Steam window (Steam stays in the notification area).
    fn steam_hide(&self, app: u32) {
        let wanted = || {
            let c = self.cfg.lock().unwrap();
            c.steam.hide_window && !c.general.simulation_mode
        };
        if !wanted() {
            return;
        }
        for _ in 0..12 {
            std::thread::sleep(Duration::from_secs(5));
            if !wanted() || !self.running_games.lock().unwrap().contains_key(&format!("steam:{app}")) {
                return;
            }
            if steam::running_app() == Some(app) && steam::close_window(true) {
                logger::info("steam", "Fenêtre de Steam fermée, Steam reste en arrière-plan");
                return;
            }
        }
    }

    /// After a Steam game: close Steam if the user asked for it and nothing needs it.
    fn steam_after_game(&self) {
        let Some(root) = games::steam_root() else { return };
        let delay = self.cfg.lock().unwrap().steam.quit_delay_s.clamp(30, 900);
        for _ in 0..120 {
            let look = |downloading: bool| {
                let c = self.cfg.lock().unwrap();
                steam::Situation {
                    asked: c.steam.quit_after && !c.general.simulation_mode,
                    opened_by_us: steam::pid().is_some_and(|p| p == self.steam_pid.load(Ordering::Relaxed)),
                    game_running: steam::running_app().unwrap_or(0) != 0
                        || self.running_games.lock().unwrap().keys().any(|k| k.starts_with("steam:"))
                        || self.launching.lock().unwrap().keys().any(|k| k.starts_with("steam:")),
                    window_open: false,
                    downloading,
                }
            };
            if steam::may_quit(look(false)) == steam::Quit::No {
                return;
            }
            std::thread::sleep(Duration::from_secs(delay));
            let now = steam::Situation { window_open: steam::close_window(false), ..look(steam::downloading(&root)) };
            match steam::may_quit(now) {
                steam::Quit::No => return,
                steam::Quit::Later => logger::info("steam", "Téléchargement en cours : Steam reste ouvert pour l'instant"),
                steam::Quit::Yes => {
                    self.steam_pid.store(0, Ordering::Relaxed);
                    match steam::shutdown(&root) {
                        Ok(_) => logger::info("steam", "Partie finie : fermeture de Steam demandée (steam.exe -shutdown)"),
                        Err(e) => logger::warn("steam", format!("Fermeture de Steam : {e}")),
                    }
                    return;
                }
            }
        }
    }

    /// Settings left by a run that ended badly, or by a game still open when the app closes.
    pub fn gfx_restore_all(&self, why: &str) {
        let mut e = self.gfx.lock().unwrap();
        if !e.pending() || self.cfg.lock().unwrap().general.simulation_mode {
            return;
        }
        let left = e.restore_all();
        if left.is_empty() {
            logger::info("amd", format!("Réglages AMD rétablis ({why})"));
        } else {
            logger::warn("amd", format!("Réglages AMD pas encore rétablis ({why}) : {}", left.join(", ")));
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
        let (enabled, ids, sim) = {
            let c = self.cfg.lock().unwrap();
            (c.rgb.software.stop_before_apply && !c.general.simulation_mode, c.rgb.software.selected.clone(), c.general.simulation_mode)
        };
        if !sim {
            self.rgb.capture_original_once();
        }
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
    // Description of the PC: last known one right away, checked again in the background
    let (tx, fresh) = std::sync::mpsc::channel();
    let si = match sensors::cached_static_info() {
        Some(si) => {
            std::thread::spawn(move || {
                let _ = tx.send(sensors::load_static_info());
            });
            si
        }
        None => {
            let si = sensors::load_static_info();
            sensors::save_static_info(&si);
            si
        }
    };
    *st.static_info.lock().unwrap() = si.clone();
    let mut collector = sensors::Collector::new(si);
    let mut last_sample = Instant::now() - Duration::from_secs(3600);
    let mut last_proc = Instant::now() - Duration::from_secs(60);
    let mut last_purge = Instant::now() - Duration::from_secs(86400);
    let mut last_alert: HashMap<&'static str, Instant> = HashMap::new();
    let mut rp_running = false;
    let mut last_shown = Instant::now() - Duration::from_secs(60);
    let mut meter = energy::Meter::default();
    let mut screens: HashMap<i64, u32> = HashMap::new();
    let mut last_lhm_check = Instant::now() - Duration::from_secs(25);
    loop {
        let t0 = Instant::now();
        if let Ok(si) = fresh.try_recv() {
            if !si.gpu_name.is_empty() {
                sensors::save_static_info(&si);
                *st.static_info.lock().unwrap() = si.clone();
                collector.set_static_info(si);
            }
        }
        let cfg = st.cfg.lock().unwrap().clone();
        let mut snap = collector.collect(&cfg.hardware.lhm_url, &cfg.hardware.latency_host);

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
                watts: snap.cpu.power.zip(snap.gpu.power).map(|(a, b)| a + b),
            });
            while r.front().is_some_and(|p| p.ts < snap.ts - 600_000) || r.len() > 2400 {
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
            let playing: Vec<i64> = st.running_games.lock().unwrap().values().copied().filter(|id| *id > 0).collect();
            let sample = energy::Sample { ts: snap.ts, cpu: snap.cpu.power, gpu: snap.gpu.power, cpu_load: snap.cpu.load, gpu_load: snap.gpu.load.unwrap_or(0.0) };
            let _ = st.with_db(|c| {
                stats::insert_sample(c, &snap)?;
                meter.record(c, &cfg.power, cfg.stats.sample_interval_s, sample, &playing)
            });
            if last_purge.elapsed().as_secs() > 3600 {
                last_purge = Instant::now();
                // the daily summary first: samples are deleted only once summarized
                let _ = st.with_db(|c| energy::summarize_days(c).and_then(|_| stats::purge(c, cfg.stats.retention_days)));
                logger::purge_old(30);
            }
        }

        let awake = !st.asleep.load(Ordering::Relaxed);
        let playing = !st.running_games.lock().unwrap().is_empty();
        // the window is hidden: nothing to draw; during a game: what is behind it can wait
        if awake && (!playing || last_shown.elapsed().as_secs() >= 5) {
            last_shown = Instant::now();
            // the raw sensors (most of the message) are only for the Hardware page, which asks for them
            let sensors = std::mem::take(&mut snap.sensors);
            st.emit("snapshot", &snap);
            snap.sensors = sensors;
        }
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
                st.launching.lock().unwrap().remove(id);
                if let Some(app) = id.strip_prefix("steam:").and_then(|a| a.parse().ok()) {
                    let s2 = st.clone();
                    if st.steam_ours.swap(false, Ordering::Relaxed) {
                        st.steam_pid.store(steam::pid().unwrap_or(0), Ordering::Relaxed);
                    }
                    std::thread::spawn(move || s2.steam_hide(app));
                }
                {
                    let s2 = st.clone();
                    let game = g.clone();
                    std::thread::spawn(move || {
                        s2.game_amd_start(&game);
                        // settings in force during this session, for the before / after comparison
                        if s2.static_info.lock().unwrap().gpu_vendor == "amd" {
                            let sig = s2.gfx.lock().unwrap().signature();
                            let _ = s2.with_db(|c| Ok(stats::set_session_amd(c, sid, sig.as_deref())));
                        }
                    });
                }
                st.emit("game", &serde_json::json!({"event": "start", "id": id, "name": g.name}));
                let s2 = st.clone();
                let ev = Event::GameStart(id.clone());
                std::thread::spawn(move || automation::handle(&s2, ev));
            }
            for id in before.difference(&now_running) {
                if let Some(sid) = st.running_games.lock().unwrap().remove(id) {
                    let _ = st.with_db(|c| stats::end_session(c, sid));
                    let s2 = st.clone();
                    let (gid, start) = (id.clone(), st.with_db(|c| c.query_row("SELECT start FROM sessions WHERE id=?1", [sid], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())).unwrap_or(0));
                    std::thread::spawn(move || {
                        if s2.static_info.lock().unwrap().gpu_vendor == "amd" {
                            // changed during the game: this session says nothing about one setting or the other
                            let sig = s2.gfx.lock().unwrap().signature();
                            let _ = s2.with_db(|c| Ok(stats::check_session_amd(c, sid, sig.as_deref())));
                        }
                        s2.game_amd_stop(&gid);
                        if gid.starts_with("steam:") {
                            s2.steam_after_game();
                        }
                        // a crash report written by Windows for this game within the session = crash
                        std::thread::sleep(Duration::from_secs(4));
                        let g = s2.games.lock().unwrap().iter().find(|g| g.id == gid).cloned().unwrap_or_default();
                        if let Some(c) = crash::find_crash(&g, start, util::now_ms()) {
                            let _ = s2.with_db(|db| {
                                stats::mark_crashed(db, sid);
                                Ok(())
                            });
                            logger::warn("games", format!("{} s'est fermé sur un crash : {}", g.name, c.summary));
                            s2.emit("crash", &serde_json::json!({"game_id": gid, "name": g.name, "session": sid}));
                        }
                    });
                }
                st.emit("game", &serde_json::json!({"event": "stop", "id": id}));
                let s2 = st.clone();
                let ev = Event::GameStop(id.clone());
                std::thread::spawn(move || automation::handle(&s2, ev));
            }
            // started from the app but never seen: put its settings back
            let late: Vec<String> = {
                let mut l = st.launching.lock().unwrap();
                let v: Vec<String> = l.iter().filter(|(_, t)| t.elapsed() > LAUNCH_TIMEOUT).map(|(k, _)| k.clone()).collect();
                v.iter().for_each(|k| {
                    l.remove(k);
                });
                v
            };
            for id in late {
                if st.gfx.lock().unwrap().has(&id) {
                    let s2 = st.clone();
                    std::thread::spawn(move || {
                        s2.game_amd_stop(&id);
                        s2.emit("toast", &"Le jeu n'a pas démarré : vos réglages AMD habituels sont rétablis.");
                    });
                }
            }
            // screen of the game (once per session): the window in front belongs to it
            for (id, sid) in st.running_games.lock().unwrap().clone() {
                if screens.get(&sid).is_none() {
                    if let Some(hz) = games.iter().find(|g| g.id == id).and_then(winmgr::foreground_hz) {
                        screens.insert(sid, hz);
                        let _ = st.with_db(|c| Ok(stats::set_session_hz(c, sid, hz)));
                    }
                }
            }
            // FPS measured by the AMD driver for the running game(s)
            let sessions: Vec<i64> = st.running_games.lock().unwrap().values().copied().collect();
            if !sessions.is_empty() && !cfg.general.simulation_mode {
                if let Some(fps) = adlx::current_fps() {
                    if fps > 0 {
                        for sid in &sessions {
                            let _ = st.with_db(|c| {
                                stats::insert_fps(c, *sid, fps);
                                Ok(())
                            });
                        }
                    }
                }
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

        // LibreHardwareMonitor background mode: relaunch it (task, no prompt) if it was closed
        if cfg.hardware.lhm_background && last_lhm_check.elapsed().as_secs() >= 15 {
            last_lhm_check = Instant::now();
            let running = util::running_process_names().iter().any(|p| p == "librehardwaremonitor.exe");
            // LHM 0.9.6 bug: its window crashes with an error box after sleep / hardware changes;
            // the task restarts it cleanly (StopExisting), without any prompt.
            let crashed = running && sensors::lhm::error_dialog_open();
            if (!running || crashed) && sensors::lhm::task_exists() {
                match sensors::lhm::run_task() {
                    Ok(()) if crashed => logger::info("hardware", "LibreHardwareMonitor affichait une erreur (bug connu de LHM) : redémarré"),
                    Ok(()) => logger::info("hardware", "LibreHardwareMonitor relancé en arrière-plan"),
                    Err(e) => logger::warn("hardware", format!("Relance de LibreHardwareMonitor impossible : {e}")),
                }
            }
        }

        let mut poll = Duration::from_millis(cfg.hardware.poll_ms.clamp(250, 10_000));
        let overlay = cfg.overlay.enabled && !overlay::hidden_by_hotkey().0 && (!cfg.overlay.only_in_game || playing || rp_running);
        // nobody looks at the values: enough for the alerts, the FPS and the statistics
        if !overlay && (!awake || playing) {
            poll = poll.max(Duration::from_secs(3));
        }
        // short naps, to come back at once when the window is shown again
        while t0.elapsed() < poll {
            std::thread::sleep((poll - t0.elapsed().min(poll)).min(Duration::from_millis(250)));
            if watch_window(&st) && awake == st.asleep.load(Ordering::Relaxed) {
                break;
            }
        }
    }
}

/// Follows the main window: when it is minimized, WebView2 stops drawing (official IsVisible switch) and the
/// interface stops asking for data. Returns true when the state changed.
fn watch_window(st: &AppState) -> bool {
    let Some(w) = st.app.lock().unwrap().as_ref().and_then(|a| a.get_webview_window("main")) else { return false };
    let asleep = w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(true);
    if st.asleep.swap(asleep, Ordering::Relaxed) == asleep {
        return false;
    }
    let view: &tauri::Webview = w.as_ref();
    let _ = if asleep { view.hide() } else { view.show() };
    st.emit("asleep", &asleep);
    true
}

/// How long a game started from the app may take before its settings are put back (launcher updating it…).
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(240);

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
        cfg.hardware.lhm_background = cur.hardware.lhm_background;
        cfg.general.setup_done = cfg.general.setup_done || cur.general.setup_done;
        cur.general.start_with_windows
    };
    config::save(&cfg)?;
    lang::set(&cfg.general.language);
    st.rgb.set_endpoint(&cfg.rgb.host, cfg.rgb.port);
    if old_autostart != cfg.general.start_with_windows && simulated(&st, "démarrage avec Windows").is_none() {
        winmgr::set_self_autostart(cfg.general.start_with_windows)?;
    }
    let simulation = cfg.general.simulation_mode;
    let before = std::mem::replace(&mut *st.cfg.lock().unwrap(), cfg);
    let left_simulation = before.general.simulation_mode && !simulation;
    if left_simulation && st.running_games.lock().unwrap().is_empty() {
        st.gfx_restore_all("retour en mode normal");
    }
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
    lang::set(&c.general.language);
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
    lang::set(&c.general.language);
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
        Ok(components::find("lhm").map(|p| p.to_string_lossy().to_string()))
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
            return Err("Indiquez l'emplacement de LibreHardwareMonitor.exe dans Paramètres > Matériel".into());
        }
        let changed = sensors::lhm::enable_web_server(&exe)?;
        let running = util::running_process_names().iter().any(|p| p == "librehardwaremonitor.exe");
        if !running && sensors::lhm::task_exists() {
            sensors::lhm::run_task()?;
            return Ok("LibreHardwareMonitor démarré en arrière-plan".into());
        }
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

#[derive(Serialize)]
struct LhmBackground {
    enabled: bool,
    task: bool,
    running: bool,
    exe: String,
    /// task made by an older version: cannot restart LHM after its known crash
    outdated: bool,
}

#[tauri::command]
async fn lhm_background_status(st: Shared<'_>) -> Result<LhmBackground, String> {
    let st = st.inner().clone();
    blocking(move || {
        let c = st.cfg.lock().unwrap().hardware.clone();
        Ok(LhmBackground {
            enabled: c.lhm_background,
            task: sensors::lhm::task_exists(),
            outdated: sensors::lhm::task_exists() && !sensors::lhm::task_restarts_existing(),
            running: util::running_process_names().iter().any(|p| p == "librehardwaremonitor.exe"),
            exe: c.lhm_path,
        })
    })
    .await
}

/// Turn background mode on (one administrator prompt to create the logon task) or off.
#[tauri::command]
async fn lhm_background_set(st: Shared<'_>, enable: bool) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("LibreHardwareMonitor en arrière-plan : {enable}")) {
            return Ok(s);
        }
        let exe = st.cfg.lock().unwrap().hardware.lhm_path.clone();
        let msg = if enable {
            if exe.is_empty() || !std::path::Path::new(&exe).exists() {
                return Err("LibreHardwareMonitor.exe introuvable : indiquez son emplacement dans Paramètres > Matériel".into());
            }
            sensors::lhm::enable_background_options(&exe)?;
            let user = util::run_hidden("whoami.exe", &[]).map(|s| s.trim().to_string()).unwrap_or_default();
            if user.is_empty() {
                return Err("Utilisateur Windows introuvable".into());
            }
            let out = util::powershell_elevated(&sensors::lhm::install_task_script(&exe, &user), 60_000)?;
            if !out.contains("OK") {
                return Err(format!("Création de la tâche impossible : {}", out.trim()));
            }
            let running = util::running_process_names().iter().any(|p| p == "librehardwaremonitor.exe");
            if !running {
                sensors::lhm::run_task()?;
            }
            if running {
                "Arrière-plan activé. LibreHardwareMonitor est déjà ouvert : fermez-le (Fichier > Quitter), il sera relancé caché automatiquement."
            } else {
                "LibreHardwareMonitor tourne maintenant en arrière-plan et démarrera avec Windows."
            }
        } else {
            if sensors::lhm::task_exists() {
                util::powershell_elevated(&sensors::lhm::uninstall_task_script(), 60_000)?;
            }
            "Arrière-plan désactivé (LibreHardwareMonitor reste ouvert jusqu'à sa fermeture)."
        };
        let mut c = st.cfg.lock().unwrap();
        c.hardware.lhm_background = enable;
        let _ = config::save(&c);
        Ok(msg.to_string())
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

/// "Revenir à l'éclairage d'origine": stop MY CONTROL CENTER's lighting, put each device back in
/// its recorded (or own animated) mode and relaunch the RGB programs it had stopped.
#[tauri::command]
async fn rgb_restore_original(st: Shared<'_>) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, "retour à l'éclairage d'origine") {
            return Ok(vec![s]);
        }
        let mut report = st.rgb.restore_original().unwrap_or_else(|e| vec![format!("OpenRGB : {e}")]);
        {
            let mut c = st.cfg.lock().unwrap();
            c.rgb.active_profile.clear();
            let _ = config::save(&c);
        }
        if !st.cfg.lock().unwrap().rgb.software.stopped.is_empty() {
            report.extend(st.restart_rgb_software());
        }
        let running: Vec<String> = rgbsoft::detect(&[]).into_iter().filter(|v| v.running).map(|v| v.label).collect();
        if !running.is_empty() {
            report.push(format!("{} reprend la main sur ses appareils", running.join(", ")));
        }
        logger::info("rgb", format!("Éclairage d'origine : {}", report.join(" · ")));
        Ok(report)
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
        if let Some(s) = simulated(&st, &format!("lancement {}", g.name)) {
            return Ok(s);
        }
        // before the game starts, so that it finds them in place; put back if it never starts
        st.game_amd_start(&g);
        if g.id.starts_with("steam:") && !process_list().iter().any(|(n, _)| n == "steam.exe") {
            st.steam_ours.store(true, Ordering::Relaxed);
        }
        if let Err(e) = games::launch(&g) {
            st.game_amd_stop(&g.id);
            return Err(e);
        }
        st.launching.lock().unwrap().insert(g.id.clone(), Instant::now());
        let _ = st.with_db(|c| {
            stats::record_launch(c, &g.id, &g.name);
            Ok(())
        });
        logger::info("games", format!("Lancement : {} ({})", g.name, g.platform));
        Ok(if g.direct_launch { "Programme du jeu démarré".to_string() } else { format!("Demande envoyée à {}", g.platform) })
    })
    .await
}

/// Whether the app carries its own Discord application (then nobody has an ID to enter).
#[tauri::command]
fn discord_builtin() -> bool {
    discord::valid_id(discord::APP_ID)
}

/// Whether a new version may be installed now without being asked: the app restarts, so never around a game.
#[tauri::command]
fn update_allowed(st: Shared<'_>) -> bool {
    let (on, simulated) = {
        let c = st.cfg.lock().unwrap();
        (c.general.auto_update, c.general.simulation_mode)
    };
    on && !simulated
        && st.running_games.lock().unwrap().is_empty()
        && st.launching.lock().unwrap().is_empty()
        && st.rp_session.lock().unwrap().is_none()
        && !st.gfx.lock().unwrap().busy()
}

/// Language of the interface, asked before it loads.
#[tauri::command]
fn language() -> &'static str {
    lang::code()
}

/// State of the Discord connection, for the settings page.
#[tauri::command]
fn discord_status(st: Shared<'_>) -> String {
    st.discord.lock().unwrap().clone()
}

#[derive(Serialize)]
struct GameProfile {
    kind: String,
    /// chosen by the user (false = guessed from the name, or unknown)
    kind_chosen: bool,
    hz: u32,
    /// screen the game was really seen on (false = main screen)
    hz_seen: bool,
    fps: Option<f64>,
    choices: Vec<profiles::Choice>,
    last: Vec<gfx::Outcome>,
}

/// Settings proposed for this game (nothing is written).
#[tauri::command]
async fn game_profile(st: Shared<'_>, id: String) -> Result<GameProfile, String> {
    let st = st.inner().clone();
    blocking(move || {
        let g = st.games.lock().unwrap().iter().find(|g| g.id == id).cloned().ok_or("Jeu introuvable")?;
        let mut screen = (0, false);
        let (kind, kind_chosen, fps, choices) = st.game_proposal(&g, &mut screen);
        let last = st.gfx_last.lock().unwrap().get(&id).cloned().unwrap_or_default();
        Ok(GameProfile { kind, kind_chosen, hz: screen.0, hz_seen: screen.1, fps, choices, last })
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
    if let Some(cat) = category.clone() {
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
    drop(c);
    // only this game: the others keep the category found by the scan ("Application" = never counted as a game)
    if let Some(game) = st.games.lock().unwrap().iter_mut().find(|g| g.id == id) {
        if let Some(f) = favorite {
            game.favorite = f;
        }
        if let Some(cat) = category {
            game.category = cat;
        }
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

// ============================================================ commands: components

#[derive(Serialize)]
struct ComponentsState {
    winget: bool,
    list: Vec<components::Component>,
}

#[tauri::command]
async fn components_status(st: Shared<'_>) -> Result<ComponentsState, String> {
    let conf = configured_paths(&st.cfg.lock().unwrap());
    blocking(move || Ok(ComponentsState { winget: components::winget_available(), list: components::list(&conf) })).await
}

fn configured_paths(c: &config::AppConfig) -> Vec<(&'static str, String)> {
    vec![("lhm", c.hardware.lhm_path.clone()), ("openrgb", c.rgb.openrgb_path.clone()), ("fancontrol", c.cooling.fancontrol_path.clone())]
}

/// Point every companion program setting at where it really is on this PC
/// (only when the configured path does not exist).
fn adopt_component_paths(c: &mut config::AppConfig) -> bool {
    let mut changed = false;
    let fix = |cur: &mut String, id: &str, changed: &mut bool| {
        if cur.is_empty() || !std::path::Path::new(cur.as_str()).exists() {
            if let Some(p) = components::find(id) {
                *cur = p.to_string_lossy().to_string();
                *changed = true;
            }
        }
    };
    fix(&mut c.hardware.lhm_path, "lhm", &mut changed);
    fix(&mut c.rgb.openrgb_path, "openrgb", &mut changed);
    fix(&mut c.cooling.fancontrol_path, "fancontrol", &mut changed);
    changed
}

/// Install the chosen components one by one (progress through "components" events), then point
/// the app at what was installed.
#[tauri::command]
async fn components_install(st: Shared<'_>, ids: Vec<String>) -> Result<Vec<String>, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("installation : {}", ids.join(", "))) {
            return Ok(vec![s]);
        }
        let mut report = vec![];
        for id in &ids {
            st.emit("components", &serde_json::json!({ "id": id, "state": "installing" }));
            let r = components::install(id);
            st.emit("components", &serde_json::json!({ "id": id, "state": if r.is_ok() { "done" } else { "error" } }));
            logger::info("setup", format!("{id} : {}", r.as_ref().map(|s| s.as_str()).unwrap_or_else(|e| e.as_str())));
            report.push(r.unwrap_or_else(|e| e));
        }
        {
            let mut c = st.cfg.lock().unwrap();
            adopt_component_paths(&mut c);
            let _ = config::save(&c);
        }
        Ok(report)
    })
    .await
}

/// PS Remote Play crashes in the last 7 days (Windows logs) and whether the AMD overlay hook is on.
#[derive(Serialize)]
struct RpCrashes {
    count: usize,
    last: i64,
    module: String,
    amd_overlay: bool,
}

#[tauri::command]
async fn rp_crashes() -> Result<RpCrashes, String> {
    blocking(|| {
        let now = util::now_ms();
        let evs: Vec<crash::CrashEvent> = crash::events(&["remoteplay.exe".to_string()], now - 7 * 86_400_000, now).into_iter().filter(|e| e.kind == "app_crash").collect();
        let amd_overlay = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\AMD\DVR")
            .and_then(|k| k.get_value::<u32, _>("DvrEnabled"))
            .map(|v| v == 1)
            .unwrap_or(false);
        Ok(RpCrashes { count: evs.len(), last: evs.last().map(|e| e.ts).unwrap_or(0), module: evs.last().map(|e| e.module.clone()).unwrap_or_default(), amd_overlay })
    })
    .await
}

#[tauri::command]
async fn nv_status() -> Result<nvml::NvStatus, String> {
    blocking(|| Ok(nvml::status())).await
}

#[tauri::command]
fn nv_open_app() -> Result<(), String> {
    match nvml::nvidia_app() {
        Some(p) => std::process::Command::new(p).spawn().map(|_| ()).map_err(|e| e.to_string()),
        None => util::shell_open("https://www.nvidia.com/fr-fr/software/nvidia-app/"),
    }
}

#[tauri::command]
fn setup_done(st: Shared<'_>) {
    let mut c = st.cfg.lock().unwrap();
    c.general.setup_done = true;
    let _ = config::save(&c);
}

// ============================================================ commands: storage

#[tauri::command]
fn storage_scan(st: Shared<'_>, root: String) -> Result<(), String> {
    let st = st.inner().clone();
    if !std::path::Path::new(&root).exists() {
        return Err(format!("{root} introuvable"));
    }
    storage::start(root, std::sync::Arc::new(move |p: &storage::Progress| st.emit("storage", p)))
}

/// Show a file or folder selected in Explorer (never opens/runs it).
#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.replace('"', ""))).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn storage_cancel() {
    storage::cancel();
}

#[derive(Serialize)]
struct StorageState {
    progress: storage::Progress,
    summary: Option<storage::Summary>,
}

#[tauri::command]
fn storage_state() -> StorageState {
    StorageState { progress: storage::progress(), summary: storage::summary() }
}

#[tauri::command]
async fn storage_children(dir: String) -> Result<Vec<storage::Entry>, String> {
    blocking(move || Ok(storage::children(&dir))).await
}

#[tauri::command]
async fn storage_recycle(st: Shared<'_>, paths: Vec<String>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("corbeille : {} élément(s)", paths.len())) {
            return Ok(s);
        }
        let freed = storage::recycle(&paths)?;
        logger::info("storage", format!("{} élément(s) mis à la corbeille ({} Mo)", paths.len(), freed / 1_048_576));
        Ok(format!("{} élément(s) mis à la corbeille · {:.1} Go récupérables (videz la corbeille pour libérer l'espace)", paths.len(), freed as f64 / 1_073_741_824.0))
    })
    .await
}

#[tauri::command]
async fn storage_clean_targets() -> Result<Vec<storage::CleanTarget>, String> {
    blocking(|| Ok(storage::clean_targets())).await
}

#[tauri::command]
async fn storage_clean(st: Shared<'_>, id: String) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, &format!("nettoyage {id}")) {
            return Ok(s);
        }
        let freed = storage::clean(&id)?;
        logger::info("storage", format!("Nettoyage {id} : {} Mo libérés", freed / 1_048_576));
        Ok(format!("{:.2} Go libérés", freed as f64 / 1_073_741_824.0))
    })
    .await
}

#[tauri::command]
async fn adlx_status() -> Result<adlx::AdlxStatus, String> {
    blocking(|| Ok(adlx::status())).await
}

/// Change one AMD setting (field: enabled | value | value2). Returns the setting as the driver now reports it.
#[tauri::command]
async fn adlx_set(st: Shared<'_>, id: String, field: String, value: i32) -> Result<adlx::Setting, String> {
    let st = st.inner().clone();
    blocking(move || {
        if simulated(&st, &format!("AMD {id}.{field} = {value}")).is_some() {
            return adlx::get(&id);
        }
        adlx::set(&id, &field, value)?;
        // the driver may accept the call and keep its own value: only what it reports counts
        let now = adlx::get(&id)?;
        let got = match field.as_str() {
            "enabled" => Some(now.enabled as i32),
            "value" => now.value,
            _ => now.value2,
        };
        if got != Some(value) && !(id == "vsync" && field == "enabled") {
            return Err("Refusé par le pilote : le réglage n'a pas changé".into());
        }
        logger::info("amd", format!("Réglage AMD {id}.{field} = {value} (vérifié)"));
        Ok(now)
    })
    .await
}

#[tauri::command]
async fn adlx_reset_shader_cache(st: Shared<'_>) -> Result<String, String> {
    let st = st.inner().clone();
    blocking(move || {
        if let Some(s) = simulated(&st, "vidage du cache de shaders AMD") {
            return Ok(s);
        }
        adlx::reset_shader_cache()?;
        logger::info("amd", "Cache de shaders AMD vidé");
        Ok("Cache de shaders vidé : il se reconstruit au prochain lancement des jeux".into())
    })
    .await
}

#[tauri::command]
async fn game_detail(st: Shared<'_>, id: String) -> Result<stats::GameDetail, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| stats::game_detail(c, &id))).await
}

#[tauri::command]
async fn diag_report(app: AppHandle, st: Shared<'_>) -> Result<diagnostics::Report, String> {
    let st = st.inner().clone();
    let v = app.package_info().version.to_string();
    blocking(move || Ok(diagnostics::collect(&st, &v))).await
}

/// Opens the pre-filled GitHub issue in the browser: the user reads it and submits it themselves.
#[tauri::command]
async fn diag_open_issue(report: diagnostics::Report, comment: String) -> Result<(), String> {
    util::shell_open(&diagnostics::issue_url(&report, &comment))
}

#[tauri::command]
fn diag_issue_text(report: diagnostics::Report, comment: String) -> String {
    format!("{}\n\n{}", diagnostics::issue_title(&report), diagnostics::issue_body(&report, &comment))
}

#[tauri::command]
fn theme_export(path: String, theme: config::SavedTheme) -> Result<(), String> {
    themes::export(&path, &theme)
}

#[tauri::command]
fn theme_import(path: String) -> Result<config::SavedTheme, String> {
    themes::import(&path)
}

#[tauri::command]
fn dev_mode() -> bool {
    diagnostics::dev_mode()
}

#[tauri::command]
async fn dev_reports() -> Result<Vec<diagnostics::Received>, String> {
    if !diagnostics::dev_mode() {
        return Err("Mode développeur non activé sur ce PC".into());
    }
    blocking(diagnostics::fetch_reports).await
}

#[tauri::command]
async fn games_overview(st: Shared<'_>, days: i64) -> Result<stats::GamesOverview, String> {
    let st = st.inner().clone();
    let since = util::now_ms() - days.clamp(1, 3650) * 86_400_000;
    blocking(move || st.with_db(|c| stats::games_overview(c, since))).await
}

/// Crashes of this game over the last `days` days (Windows logs) + advice.
#[tauri::command]
async fn game_crash_analysis(st: Shared<'_>, id: String, days: i64) -> Result<crash::Analysis, String> {
    let st = st.inner().clone();
    blocking(move || {
        let g = st.games.lock().unwrap().iter().find(|g| g.id == id).cloned().ok_or("Jeu introuvable")?;
        let days = days.clamp(1, 90);
        let windows = st.with_db(|c| Ok(stats::session_windows(c, &id, util::now_ms() - days * 86_400_000))).unwrap_or_default();
        let crashes = crash::recent(&g, days, &windows);
        let detail = st.with_db(|c| stats::game_detail(c, &id)).unwrap_or_default();
        let total_vram = st.static_info.lock().unwrap().gpu_vram_mb;
        let mx = |f: fn(&stats::GameSession) -> Option<f64>| detail.history.iter().filter_map(f).fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v))));
        let measured = crash::Measured {
            max_vram_pct: mx(|s| s.max_vram).zip(total_vram).map(|(u, t)| u / t * 100.0),
            max_hotspot: mx(|s| s.max_hotspot),
            max_gpu_temp: mx(|s| s.max_gpu_temp),
        };
        let vendor = st.static_info.lock().unwrap().gpu_vendor.clone();
        let amd_now = if vendor == "amd" { adlx::status().settings } else { vec![] };
        // AMD Record & Stream / in-game overlay hooks into games (amdihk64.dll)
        let overlay = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\AMD\DVR")
            .and_then(|k| k.get_value::<u32, _>("DvrEnabled"))
            .map(|v| v == 1)
            .unwrap_or(false);
        if !crashes.is_empty() {
            return Ok(crash::analyse(crashes, &measured, &amd_now, overlay && vendor == "amd", &vendor));
        }
        // Nothing tied to this game (it may not have been tracked): show the PC's driver resets.
        let pc = crash::pc_gpu_resets(days);
        if pc.is_empty() {
            return Ok(crash::analyse(vec![], &measured, &amd_now, overlay && vendor == "amd", &vendor));
        }
        let mut a = crash::analyse(pc.clone(), &measured, &amd_now, overlay && vendor == "amd", &vendor);
        a.diagnosis = format!(
            "Aucun crash enregistré pendant une partie de ce jeu suivie par MY CONTROL CENTER. En revanche, le pilote graphique a planté {} fois sur le PC ces {days} derniers jours (« TDR »). Si ce jeu se fermait à ces moments-là, les conseils ci-dessous s'appliquent.",
            pc.len()
        );
        a.crashes.clear();
        a.pc_gpu_resets = pc;
        Ok(a)
    })
    .await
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
    blocking(move || st.with_db(|c| c.execute_batch("DELETE FROM samples; DELETE FROM sessions; DELETE FROM launches; DELETE FROM rp_tests; DELETE FROM fps; DELETE FROM energy; DELETE FROM days;").map_err(|e| e.to_string()))).await
}

// ============================================================ commands: electricity

#[tauri::command]
async fn power_report(st: Shared<'_>, period: String) -> Result<energy::Report, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| energy::report(c, &period))).await
}

#[tauri::command]
async fn power_month(st: Shared<'_>, year: i32, month: u32) -> Result<energy::MonthReport, String> {
    let st = st.inner().clone();
    blocking(move || st.with_db(|c| energy::month(c, year, month))).await
}

#[tauri::command]
async fn power_summary(st: Shared<'_>) -> Result<energy::Summary, String> {
    let st = st.inner().clone();
    let cfg = st.cfg.lock().unwrap().power.clone();
    blocking(move || st.with_db(|c| energy::summary(c, &cfg))).await
}

// ============================================================ entry point

pub fn run() {
    if !instance::acquire() {
        return;
    }
    let cfg = config::load();
    lang::set(&cfg.general.language);
    logger::info("app", "Démarrage de MY CONTROL CENTER");
    let db = match stats::open() {
        Ok(mut c) => {
            stats::close_dangling(&c);
            let manual: Vec<String> = cfg.games.manual.iter().map(|g| g.id.clone()).collect();
            match energy::backfill(&mut c, &cfg.power, cfg.stats.sample_interval_s, &manual) {
                Ok(true) => logger::info("stats", "Consommation calculée pour l'historique déjà enregistré"),
                Ok(false) => {}
                Err(e) => logger::error("stats", format!("Consommation de l'historique : {e}")),
            }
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
        gfx: Mutex::new(gfx::Engine::new(Box::new(adlx::AmdDriver), util::app_data_dir().join("amd_restore.json"))),
        gfx_last: Mutex::new(HashMap::new()),
        launching: Mutex::new(HashMap::new()),
        discord: Mutex::new("off".into()),
        steam_ours: AtomicBool::new(false),
        asleep: AtomicBool::new(false),
        steam_pid: AtomicU32::new(0),
    });
    // AMD settings left changed by a previous run (closed while a game was running)
    state.gfx_restore_all("laissés par le dernier arrêt");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(state.clone())
        .setup(move |app| {
            *state.app.lock().unwrap() = Some(app.handle().clone());
            // adapt to this PC: find LibreHardwareMonitor, OpenRGB and FanControl wherever they are
            {
                let mut c = state.cfg.lock().unwrap();
                if adopt_component_paths(&mut c) {
                    let _ = config::save(&c);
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
            let s2 = state.clone();
            std::thread::spawn(move || {
                let wanted = || {
                    let c = s2.cfg.lock().unwrap();
                    let on = c.discord.enabled && !c.general.simulation_mode;
                    let own = c.discord.app_id.trim();
                    let app_id = if !on { String::new() } else if own.is_empty() { discord::APP_ID.to_string() } else { own.to_string() };
                    drop(c);
                    let playing = !s2.running_games.lock().unwrap().is_empty();
                    Some(discord::Wanted { app_id, text: (!playing).then(|| lang::pick(["Sur le launcher", "In the launcher", "Im Launcher", "En el launcher"]).to_string()), button: lang::pick(["Voir sur GitHub", "View on GitHub", "Auf GitHub ansehen", "Ver en GitHub"]).to_string() })
                };
                discord::run(wanted, |s| {
                    let mut now = s2.discord.lock().unwrap();
                    if *now != s {
                        *now = s.into();
                    }
                });
            });
            overlay::start(state.clone());
            {
                let app = app.handle().clone();
                instance::on_second_start(move || {
                    if let Some(w) = app.get_webview_window("main") {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                });
            }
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
            rgbsoft_status, rgbsoft_stop, rgbsoft_restart, lhm_background_status, lhm_background_set, rgb_restore_original,
            cooling_status, cooling_switch, cooling_apply_profile, cooling_restore_safe,
            games_list, games_extra, game_launch, discord_status, discord_builtin, language, update_allowed, game_profile, game_update, game_add_manual, game_remove_manual,
            amd_status, amd_apply_profile, amd_open_adrenalin, amd_measure_fps, adlx_status, adlx_set, adlx_reset_shader_cache, game_detail, game_crash_analysis, storage_scan, storage_cancel, reveal_path, components_status, components_install, setup_done, rp_crashes, games_overview, diag_report, diag_open_issue, diag_issue_text, dev_mode, dev_reports, theme_export, theme_import, nv_status, nv_open_app, storage_state, storage_children, storage_recycle, storage_clean_targets, storage_clean,
            wp_status, wp_control, wp_open, wp_profile,
            win_info, win_set, win_action,
            ps_status, ps_discover, ps_ping, rp_launch, rp_window, rp_profiles, rp_apply_profile, rp_run_test, rp_tests,
            automation_log, automation_test,
            stats_history, stats_sessions, stats_playtime, stats_export, stats_clear, power_report, power_month, power_summary,
        ])
        .build(tauri::generate_context!())
        .expect("erreur au démarrage de MY CONTROL CENTER")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Relaunch the RGB software we stopped, if the user asked for it.
                let st = app.state::<Arc<AppState>>().inner().clone();
                st.gfx_restore_all("fermeture de l'application");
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
