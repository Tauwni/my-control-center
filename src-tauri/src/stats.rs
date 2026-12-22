//! Statistics Center storage (SQLite, %APPDATA%\MyControlCenter\stats.db).

use crate::sensors::Snapshot;
use rusqlite::{params, Connection};
use serde::Serialize;

pub fn open() -> Result<Connection, String> {
    let path = crate::util::app_data_dir().join("stats.db");
    let c = Connection::open(path).map_err(|e| e.to_string())?;
    init(&c)?;
    Ok(c)
}

pub fn init(c: &Connection) -> Result<(), String> {
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE IF NOT EXISTS samples(
            ts INTEGER PRIMARY KEY,
            cpu_load REAL, cpu_temp REAL, cpu_power REAL, cpu_clock REAL,
            gpu_load REAL, gpu_temp REAL, gpu_hotspot REAL, gpu_power REAL, gpu_clock REAL,
            ram_pct REAL, vram_mb REAL, net_rx REAL, net_tx REAL, latency REAL);
         CREATE TABLE IF NOT EXISTS sessions(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL, game_id TEXT, name TEXT, platform TEXT,
            start INTEGER NOT NULL, end INTEGER,
            avg_cpu REAL, avg_gpu REAL, max_cpu_temp REAL, max_gpu_temp REAL);
         CREATE TABLE IF NOT EXISTS launches(ts INTEGER, game_id TEXT, name TEXT);
         CREATE TABLE IF NOT EXISTS rp_tests(
            id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER, profile TEXT, seconds INTEGER,
            avg_gpu REAL, avg_cpu REAL, avg_latency REAL, max_latency REAL, lost_pings INTEGER,
            rp_gpu REAL, rp_cpu REAL, fps REAL, low_fps REAL, note TEXT);
         CREATE TABLE IF NOT EXISTS fps(ts INTEGER, session INTEGER, fps INTEGER);
         CREATE INDEX IF NOT EXISTS fps_session ON fps(session);",
    )
    .map_err(|e| e.to_string())?;
    // columns added after the first release (ignored when they already exist)
    for col in ["avg_fps REAL", "low_fps REAL", "max_vram REAL", "max_hotspot REAL", "crashed INTEGER"] {
        let _ = c.execute(&format!("ALTER TABLE sessions ADD COLUMN {col}"), []);
    }
    crate::energy::init(c)
}

/// FPS measured by the AMD driver during a session.
pub fn insert_fps(c: &Connection, session: i64, fps: i32) {
    let _ = c.execute("INSERT INTO fps VALUES(?1,?2,?3)", params![crate::util::now_ms(), session, fps]);
}

/// Play sessions of a game since `since` (start, end).
pub fn session_windows(c: &Connection, game_id: &str, since: i64) -> Vec<(i64, i64)> {
    let now = crate::util::now_ms();
    let Ok(mut st) = c.prepare("SELECT start, COALESCE(end, ?3) FROM sessions WHERE game_id = ?1 AND start >= ?2") else { return vec![] };
    st.query_map(params![game_id, since, now], |r| Ok((r.get(0)?, r.get(1)?))).map(|r| r.flatten().collect()).unwrap_or_default()
}

/// AMD settings in force at the start of a session.
pub fn set_session_amd(c: &Connection, session: i64, sig: Option<&str>) {
    let _ = c.execute("UPDATE sessions SET amd = ?2 WHERE id = ?1", params![session, sig]);
}

/// At the end: other settings than at the start = unknown.
pub fn check_session_amd(c: &Connection, session: i64, sig: Option<&str>) {
    let _ = c.execute("UPDATE sessions SET amd = NULL WHERE id = ?1 AND amd IS NOT ?2", params![session, sig]);
}

pub fn set_session_hz(c: &Connection, session: i64, hz: u32) {
    let _ = c.execute("UPDATE sessions SET hz = ?2 WHERE id = ?1", params![session, hz]);
}

/// Refresh rate of the screen this game was last seen on.
pub fn game_hz(c: &Connection, game_id: &str) -> Option<u32> {
    c.query_row("SELECT hz FROM sessions WHERE game_id = ?1 AND hz > 0 ORDER BY start DESC LIMIT 1", [game_id], |r| r.get(0)).ok()
}

/// Average FPS of the last sessions played without limiter nor added images (10 minutes of measurements at least):
/// a session already limited would say the limit is not needed.
pub fn free_fps(c: &Connection, game_id: &str) -> Option<f64> {
    let mut st = c
        .prepare(
            "SELECT avg_fps, fps_n FROM sessions WHERE game_id = ?1 AND avg_fps > 0 AND fps_n > 0
               AND COALESCE(amd, '') NOT LIKE '%\"frtc.enabled\":1%' AND COALESCE(amd, '') NOT LIKE '%\"chill.enabled\":1%' AND COALESCE(amd, '') NOT LIKE '%\"afmf.enabled\":1%'
             ORDER BY start DESC LIMIT 10",
        )
        .ok()?;
    let v: Vec<(f64, i64)> = st.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?))).ok()?.flatten().collect();
    let n: i64 = v.iter().map(|x| x.1).sum();
    (n >= 200).then(|| v.iter().map(|x| x.0 * x.1 as f64).sum::<f64>() / n as f64)
}

pub fn mark_crashed(c: &Connection, session: i64) {
    let _ = c.execute("UPDATE sessions SET crashed = 1 WHERE id = ?1", params![session]);
}

#[derive(Serialize, Default, Clone)]
pub struct GameSession {
    pub id: i64,
    pub start: i64,
    pub end: Option<i64>,
    pub avg_fps: Option<f64>,
    pub low_fps: Option<f64>,
    pub avg_gpu: Option<f64>,
    pub max_gpu_temp: Option<f64>,
    pub max_hotspot: Option<f64>,
    pub max_vram: Option<f64>,
    pub crashed: bool,
    /// energy: whole PC (estimate included), its cost, and the measured CPU + GPU power
    pub kwh: Option<f64>,
    pub cost: Option<f64>,
    pub avg_w: Option<f64>,
    pub avg_gpu_temp: Option<f64>,
    pub fps_n: i64,
    /// AMD settings read in the driver during the session (JSON), None = unknown or changed meanwhile
    pub amd: Option<String>,
}

#[derive(Serialize, Default, Clone)]
pub struct GameDetail {
    pub total_ms: i64,
    pub sessions: i64,
    pub last: Option<i64>,
    pub avg_fps: Option<f64>,
    pub low_fps: Option<f64>,
    pub fps_samples: i64,
    pub history: Vec<GameSession>,
}

pub fn game_detail(c: &Connection, game_id: &str) -> Result<GameDetail, String> {
    let now = crate::util::now_ms();
    let mut d = GameDetail::default();
    c.query_row(
        "SELECT COALESCE(SUM(COALESCE(end, ?2) - start),0), COUNT(*), MAX(start) FROM sessions WHERE game_id = ?1",
        params![game_id, now],
        |r| {
            d.total_ms = r.get(0)?;
            d.sessions = r.get(1)?;
            d.last = r.get(2)?;
            Ok(())
        },
    )
    .map_err(|e| e.to_string())?;
    let _ = c.query_row(
        "SELECT AVG(f.fps), COUNT(f.fps) FROM fps f JOIN sessions s ON s.id = f.session WHERE s.game_id = ?1 AND f.fps > 0",
        params![game_id],
        |r| {
            d.avg_fps = r.get(0)?;
            d.fps_samples = r.get(1)?;
            Ok(())
        },
    );
    d.low_fps = low_fps(c, "SELECT f.fps FROM fps f JOIN sessions s ON s.id = f.session WHERE s.game_id = ?1 AND f.fps > 0 ORDER BY f.fps", game_id);
    let mut st = c
        .prepare(
            "SELECT id,start,end,avg_fps,low_fps,avg_gpu,max_gpu_temp,max_hotspot,max_vram,COALESCE(crashed,0),
                    wh / 1000.0, cost, CASE WHEN e_ms > 0 THEN m_wh * 3600000.0 / e_ms END, avg_gpu_temp, COALESCE(fps_n,0), amd
             FROM sessions WHERE game_id = ?1 ORDER BY start DESC LIMIT 60",
        )
        .map_err(|e| e.to_string())?;
    d.history = st
        .query_map(params![game_id], |r| {
            Ok(GameSession {
                id: r.get(0)?,
                start: r.get(1)?,
                end: r.get(2)?,
                avg_fps: r.get(3)?,
                low_fps: r.get(4)?,
                avg_gpu: r.get(5)?,
                max_gpu_temp: r.get(6)?,
                max_hotspot: r.get(7)?,
                max_vram: r.get(8)?,
                crashed: r.get::<_, i64>(9)? != 0,
                kwh: r.get(10)?,
                cost: r.get(11)?,
                avg_w: r.get(12)?,
                avg_gpu_temp: r.get(13)?,
                fps_n: r.get(14)?,
                amd: r.get(15)?,
            })
        })
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    Ok(d)
}

/// "1 % low": average of the slowest 1 % of the samples (at least one sample).
fn low_fps(c: &Connection, sql: &str, arg: impl rusqlite::ToSql) -> Option<f64> {
    let mut st = c.prepare(sql).ok()?;
    let v: Vec<i64> = st.query_map(params![arg], |r| r.get(0)).ok()?.flatten().collect();
    if v.is_empty() {
        return None;
    }
    let n = (v.len() / 100).max(1);
    Some(v[..n].iter().sum::<i64>() as f64 / n as f64)
}

pub fn insert_sample(c: &Connection, s: &Snapshot) -> Result<(), String> {
    let avg_clock = if s.cpu.freq_mhz.is_empty() { None } else { Some(s.cpu.freq_mhz.iter().sum::<u64>() as f64 / s.cpu.freq_mhz.len() as f64) };
    c.execute(
        "INSERT OR REPLACE INTO samples VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        params![
            s.ts, s.cpu.load, s.cpu.temp, s.cpu.power, avg_clock,
            s.gpu.load, s.gpu.temp, s.gpu.hotspot, s.gpu.power, s.gpu.core_clock,
            s.ram.percent, s.gpu.vram_used_mb, s.net_rx_bps, s.net_tx_bps, s.latency_ms
        ],
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub fn purge(c: &Connection, retention_days: u32) -> Result<usize, String> {
    let limit = crate::util::now_ms() - retention_days as i64 * 86_400_000;
    c.execute("DELETE FROM samples WHERE ts < ?1", params![limit]).map_err(|e| e.to_string())
}

#[derive(Serialize, Default, Clone)]
pub struct Point {
    pub ts: i64,
    pub cpu_load: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub cpu_power: Option<f64>,
    pub gpu_load: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub gpu_power: Option<f64>,
    pub ram_pct: Option<f64>,
    pub vram_mb: Option<f64>,
    pub cpu_clock: Option<f64>,
    pub gpu_clock: Option<f64>,
}

/// Averages over buckets of `bucket_ms` between `from` and `to`.
pub fn history(c: &Connection, from: i64, to: i64, bucket_ms: i64) -> Result<Vec<Point>, String> {
    let b = bucket_ms.max(1000);
    let mut st = c
        .prepare(
            "SELECT (ts / ?3) * ?3 AS b, AVG(cpu_load), AVG(cpu_temp), AVG(cpu_power), AVG(gpu_load), AVG(gpu_temp),
                    AVG(gpu_power), AVG(ram_pct), AVG(vram_mb), AVG(cpu_clock), AVG(gpu_clock)
             FROM samples WHERE ts BETWEEN ?1 AND ?2 GROUP BY b ORDER BY b",
        )
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map(params![from, to, b], |r| {
            Ok(Point {
                ts: r.get(0)?,
                cpu_load: r.get(1)?,
                cpu_temp: r.get(2)?,
                cpu_power: r.get(3)?,
                gpu_load: r.get(4)?,
                gpu_temp: r.get(5)?,
                gpu_power: r.get(6)?,
                ram_pct: r.get(7)?,
                vram_mb: r.get(8)?,
                cpu_clock: r.get(9)?,
                gpu_clock: r.get(10)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[derive(Serialize, Default, Clone)]
pub struct Session {
    pub id: i64,
    pub kind: String,
    pub game_id: String,
    pub name: String,
    pub platform: String,
    pub start: i64,
    pub end: Option<i64>,
    pub avg_cpu: Option<f64>,
    pub avg_gpu: Option<f64>,
    pub max_cpu_temp: Option<f64>,
    pub max_gpu_temp: Option<f64>,
}

pub fn start_session(c: &Connection, kind: &str, game_id: &str, name: &str, platform: &str) -> Result<i64, String> {
    c.execute(
        "INSERT INTO sessions(kind, game_id, name, platform, start) VALUES(?1,?2,?3,?4,?5)",
        params![kind, game_id, name, platform, crate::util::now_ms()],
    )
    .map_err(|e| e.to_string())?;
    Ok(c.last_insert_rowid())
}

/// Close a session and compute its averages from the samples recorded during it.
pub fn end_session(c: &Connection, id: i64) -> Result<(), String> {
    let now = crate::util::now_ms();
    c.execute(
        "UPDATE sessions SET end = ?2,
            avg_cpu = (SELECT AVG(cpu_load) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
            avg_gpu = (SELECT AVG(gpu_load) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
            max_cpu_temp = (SELECT MAX(cpu_temp) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
            max_gpu_temp = (SELECT MAX(gpu_temp) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
            max_hotspot = (SELECT MAX(gpu_hotspot) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
            max_vram = (SELECT MAX(vram_mb) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
            avg_fps = (SELECT AVG(fps) FROM fps WHERE session = ?1 AND fps > 0)
         WHERE id = ?1",
        params![id, now],
    )
    .map_err(|e| e.to_string())?;
    c.execute(&format!("UPDATE sessions SET {} WHERE id = ?1", crate::energy::SESSION_AVG), params![id, now]).map_err(|e| e.to_string())?;
    if let Some(l) = low_fps(c, "SELECT fps FROM fps WHERE session = ?1 AND fps > 0 ORDER BY fps", id) {
        let _ = c.execute("UPDATE sessions SET low_fps = ?2 WHERE id = ?1", params![id, l]);
    }
    Ok(())
}

/// Sessions left open by a crash are closed at their last sample.
pub fn close_dangling(c: &Connection) {
    let _ = c.execute(
        "UPDATE sessions SET end = COALESCE((SELECT MAX(ts) FROM samples WHERE ts >= sessions.start), start) WHERE end IS NULL",
        [],
    );
}

pub fn sessions(c: &Connection, limit: u32) -> Result<Vec<Session>, String> {
    let mut st = c
        .prepare("SELECT id,kind,COALESCE(game_id,''),COALESCE(name,''),COALESCE(platform,''),start,end,avg_cpu,avg_gpu,max_cpu_temp,max_gpu_temp FROM sessions ORDER BY start DESC LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map(params![limit], |r| {
            Ok(Session {
                id: r.get(0)?,
                kind: r.get(1)?,
                game_id: r.get(2)?,
                name: r.get(3)?,
                platform: r.get(4)?,
                start: r.get(5)?,
                end: r.get(6)?,
                avg_cpu: r.get(7)?,
                avg_gpu: r.get(8)?,
                max_cpu_temp: r.get(9)?,
                max_gpu_temp: r.get(10)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[derive(Serialize, Default, Clone)]
pub struct PlayTime {
    pub game_id: String,
    pub name: String,
    pub total_ms: i64,
    pub sessions: i64,
    pub last: i64,
}

pub fn playtime(c: &Connection, since: i64) -> Result<Vec<PlayTime>, String> {
    let mut st = c
        .prepare(
            "SELECT game_id, MAX(name), SUM(COALESCE(end, ?2) - start), COUNT(*), MAX(start) FROM sessions
             WHERE start >= ?1 GROUP BY game_id ORDER BY 3 DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map(params![since, crate::util::now_ms()], |r| {
            Ok(PlayTime { game_id: r.get::<_, Option<String>>(0)?.unwrap_or_default(), name: r.get::<_, Option<String>>(1)?.unwrap_or_default(), total_ms: r.get(2)?, sessions: r.get(3)?, last: r.get(4)? })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

pub fn record_launch(c: &Connection, game_id: &str, name: &str) {
    let _ = c.execute("INSERT INTO launches VALUES(?1,?2,?3)", params![crate::util::now_ms(), game_id, name]);
}

pub fn recent_launches(c: &Connection, limit: u32) -> Vec<(i64, String, String)> {
    let Ok(mut st) = c.prepare("SELECT ts, game_id, name FROM launches ORDER BY ts DESC LIMIT ?1") else { return vec![] };
    st.query_map(params![limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|r| r.flatten().collect()).unwrap_or_default()
}

pub fn export_csv(c: &Connection, from: i64, to: i64, path: &std::path::Path) -> Result<usize, String> {
    use std::io::Write;
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    writeln!(f, "horodatage;cpu_charge_%;cpu_temp_C;cpu_puissance_W;cpu_freq_MHz;gpu_charge_%;gpu_temp_C;gpu_hotspot_C;gpu_puissance_W;gpu_freq_MHz;ram_%;vram_Mo;reseau_rx_o_s;reseau_tx_o_s;latence_ms").map_err(|e| e.to_string())?;
    let mut st = c.prepare("SELECT * FROM samples WHERE ts BETWEEN ?1 AND ?2 ORDER BY ts").map_err(|e| e.to_string())?;
    let mut rows = st.query(params![from, to]).map_err(|e| e.to_string())?;
    let mut n = 0;
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        let ts: i64 = r.get(0).map_err(|e| e.to_string())?;
        let dt = chrono::DateTime::from_timestamp_millis(ts).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default();
        let mut line = dt;
        for i in 1..15 {
            let v: Option<f64> = r.get(i).map_err(|e| e.to_string())?;
            line.push(';');
            if let Some(v) = v {
                line.push_str(&format!("{v:.2}").replace('.', ","));
            }
        }
        writeln!(f, "{line}").map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

#[derive(Serialize, Default, Clone)]
pub struct RpTest {
    pub id: i64,
    pub ts: i64,
    pub profile: String,
    pub seconds: i64,
    pub avg_gpu: Option<f64>,
    pub avg_cpu: Option<f64>,
    pub avg_latency: Option<f64>,
    pub max_latency: Option<f64>,
    pub lost_pings: i64,
    pub rp_gpu: Option<f64>,
    pub rp_cpu: Option<f64>,
    pub fps: Option<f64>,
    pub low_fps: Option<f64>,
    pub note: String,
}

pub fn insert_rp_test(c: &Connection, t: &RpTest) -> Result<(), String> {
    c.execute(
        "INSERT INTO rp_tests(ts,profile,seconds,avg_gpu,avg_cpu,avg_latency,max_latency,lost_pings,rp_gpu,rp_cpu,fps,low_fps,note) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        params![t.ts, t.profile, t.seconds, t.avg_gpu, t.avg_cpu, t.avg_latency, t.max_latency, t.lost_pings, t.rp_gpu, t.rp_cpu, t.fps, t.low_fps, t.note],
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub fn rp_tests(c: &Connection) -> Vec<RpTest> {
    let Ok(mut st) = c.prepare("SELECT id,ts,profile,seconds,avg_gpu,avg_cpu,avg_latency,max_latency,lost_pings,rp_gpu,rp_cpu,fps,low_fps,COALESCE(note,'') FROM rp_tests ORDER BY ts DESC LIMIT 50") else { return vec![] };
    st.query_map([], |r| {
        Ok(RpTest {
            id: r.get(0)?,
            ts: r.get(1)?,
            profile: r.get(2)?,
            seconds: r.get(3)?,
            avg_gpu: r.get(4)?,
            avg_cpu: r.get(5)?,
            avg_latency: r.get(6)?,
            max_latency: r.get(7)?,
            lost_pings: r.get(8)?,
            rp_gpu: r.get(9)?,
            rp_cpu: r.get(10)?,
            fps: r.get(11)?,
            low_fps: r.get(12)?,
            note: r.get(13)?,
        })
    })
    .map(|r| r.flatten().collect())
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sessions_and_history() {
        let c = Connection::open_in_memory().unwrap();
        init(&c).unwrap();
        let mut s = Snapshot::default();
        s.ts = crate::util::now_ms() - 1000;
        s.cpu.load = 40.0;
        s.cpu.temp = Some(60.0);
        insert_sample(&c, &s).unwrap();
        let id = start_session(&c, "game", "steam:1", "Jeu", "Steam").unwrap();
        c.execute("UPDATE sessions SET start = ?1 WHERE id = ?2", params![s.ts - 10, id]).unwrap();
        end_session(&c, id).unwrap();
        let ss = sessions(&c, 10).unwrap();
        assert_eq!(ss.len(), 1);
        assert_eq!(ss[0].avg_cpu, Some(40.0));
        assert_eq!(ss[0].max_cpu_temp, Some(60.0));
        let h = history(&c, 0, i64::MAX, 60_000).unwrap();
        assert_eq!(h.len(), 1);
        let pt = playtime(&c, 0).unwrap();
        assert_eq!(pt[0].sessions, 1);
    }
}

/// One game's totals over a period (Gaming Hub > Performances).
#[derive(Serialize, Default, Clone)]
pub struct GameAgg {
    pub game_id: String,
    pub name: String,
    pub platform: String,
    pub total_ms: i64,
    pub sessions: i64,
    pub last: i64,
    pub avg_fps: Option<f64>,
    pub low_fps: Option<f64>,
    pub avg_cpu: Option<f64>,
    pub avg_gpu: Option<f64>,
    pub max_gpu_temp: Option<f64>,
    pub max_hotspot: Option<f64>,
    pub max_cpu_temp: Option<f64>,
    pub max_vram: Option<f64>,
    pub crashes: i64,
    /// screen the game was last seen on
    pub hz: Option<u32>,
}

#[derive(Serialize, Default)]
pub struct GamesOverview {
    pub games: Vec<GameAgg>,
    /// play time per day (local date "YYYY-MM-DD", minutes), oldest first
    pub per_day: Vec<(String, f64)>,
    pub total_ms: i64,
    pub sessions: i64,
}

pub fn games_overview(c: &Connection, since: i64) -> Result<GamesOverview, String> {
    let now = crate::util::now_ms();
    let mut st = c
        .prepare(
            "SELECT game_id, MAX(name), MAX(platform), SUM(COALESCE(end, ?2) - start), COUNT(*), MAX(start),
                    AVG(avg_cpu), AVG(avg_gpu), MAX(max_gpu_temp), MAX(max_hotspot), MAX(max_cpu_temp), MAX(max_vram),
                    SUM(COALESCE(crashed, 0))
             FROM sessions WHERE kind = 'game' AND game_id IS NOT NULL AND start >= ?1
             GROUP BY game_id ORDER BY 4 DESC",
        )
        .map_err(|e| e.to_string())?;
    let mut games: Vec<GameAgg> = st
        .query_map(params![since, now], |r| {
            Ok(GameAgg {
                game_id: r.get(0)?,
                name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                platform: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                total_ms: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                sessions: r.get(4)?,
                last: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                avg_cpu: r.get(6)?,
                avg_gpu: r.get(7)?,
                max_gpu_temp: r.get(8)?,
                max_hotspot: r.get(9)?,
                max_cpu_temp: r.get(10)?,
                max_vram: r.get(11)?,
                crashes: r.get::<_, Option<i64>>(12)?.unwrap_or(0),
                ..Default::default()
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    for g in games.iter_mut() {
        g.hz = game_hz(c, &g.game_id);
        let _ = c.query_row(
            "SELECT AVG(f.fps) FROM fps f JOIN sessions s ON s.id = f.session WHERE s.game_id = ?1 AND s.start >= ?2 AND f.fps > 0",
            params![g.game_id, since],
            |r| {
                g.avg_fps = r.get(0)?;
                Ok(())
            },
        );
        if g.avg_fps.is_some() {
            g.low_fps = low_fps(c, "SELECT f.fps FROM fps f JOIN sessions s ON s.id = f.session WHERE s.game_id = ?1 AND f.fps > 0 ORDER BY f.fps", &g.game_id);
        }
    }
    // play time per local day (sessions split at midnight is not worth it: counted on their start day)
    let mut per: std::collections::BTreeMap<String, f64> = Default::default();
    let days = ((now - since) / 86_400_000).clamp(1, 120);
    for i in (0..days).rev() {
        let d = chrono::Local::now() - chrono::Duration::days(i);
        per.insert(d.format("%Y-%m-%d").to_string(), 0.0);
    }
    let mut st = c
        .prepare("SELECT start, COALESCE(end, ?2) - start FROM sessions WHERE kind = 'game' AND start >= ?1")
        .map_err(|e| e.to_string())?;
    let rows = st.query_map(params![since, now], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).map_err(|e| e.to_string())?;
    for (start, dur) in rows.flatten() {
        if let Some(dt) = chrono::DateTime::from_timestamp_millis(start) {
            let key = dt.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string();
            *per.entry(key).or_insert(0.0) += dur as f64 / 60_000.0;
        }
    }
    let total_ms = games.iter().map(|g| g.total_ms).sum();
    let sessions = games.iter().map(|g| g.sessions).sum();
    Ok(GamesOverview { games, per_day: per.into_iter().collect(), total_ms, sessions })
}
