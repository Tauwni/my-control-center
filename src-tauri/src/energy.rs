//! Electricity used by the PC: watts -> kWh -> euros.
//! - Measured: processor and graphics card (sensors). Everything else is an estimate the user can change.
//! - Energy is integrated over the real time between two samples; gaps (PC off, sleep, app closed) count for nothing.
//! - Times are UTC milliseconds, so the clock change cannot add or remove an hour.
//! - Costs are computed once, when the energy is recorded: a later price change never rewrites them.

use crate::config::PowerCfg;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::BTreeMap;

const HOUR: i64 = 3_600_000;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub ts: i64,
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub cpu_load: f64,
    pub gpu_load: f64,
}

impl Sample {
    /// Both sensors, or nothing: half a measurement would look like a cheap hour.
    fn watts(&self) -> Option<(f64, f64)> {
        let ok = |v: Option<f64>, min: f64, max: f64| v.filter(|w| w.is_finite() && *w > min && *w < max);
        Some((ok(self.cpu, 0.0, 600.0)?, ok(self.gpu, -0.001, 1200.0)?))
    }
}

/// Estimated power taken from the socket for this measured power.
pub fn wall(cfg: &PowerCfg, measured: f64) -> f64 {
    (measured + cfg.base_w.clamp(0.0, 1000.0)) / (cfg.psu_efficiency.clamp(50.0, 100.0) / 100.0)
}

fn minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Is this minute of the day inside one of the off-peak ranges? ("22:00" -> "06:00" crosses midnight)
pub fn off_peak(cfg: &PowerCfg, minute: u32) -> bool {
    cfg.off_peak.iter().any(|r| match (minutes(&r.from), minutes(&r.to)) {
        (Some(a), Some(b)) if a < b => (a..b).contains(&minute),
        (Some(a), Some(b)) if a > b => minute >= a || minute < b,
        _ => false,
    })
}

/// Price of a kWh at this moment (local clock).
pub fn price_at(cfg: &PowerCfg, ts: i64) -> f64 {
    if cfg.option != "hphc" {
        return cfg.price_base;
    }
    let t = local(ts);
    if off_peak(cfg, t.hour() * 60 + t.minute()) { cfg.price_off_peak } else { cfg.price_peak }
}

fn local(ts: i64) -> DateTime<Local> {
    DateTime::from_timestamp_millis(ts).unwrap_or_default().with_timezone(&Local)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Piece {
    pub hour: i64,
    pub ms: i64,
    pub missing_ms: i64,
    pub cpu_wh: f64,
    pub gpu_wh: f64,
    pub other_wh: f64,
    pub cost: f64,
    pub idle: bool,
    pub cpu_w: f64,
    pub gpu_w: f64,
    pub total_w: f64,
}

/// Energy between two samples. None = gap, clock set back, or same instant.
pub fn between(cfg: &PowerCfg, a: &Sample, b: &Sample, max_gap_ms: i64) -> Option<Piece> {
    let dt = b.ts - a.ts;
    if dt <= 0 || dt > max_gap_ms {
        return None;
    }
    let hour = a.ts.div_euclid(HOUR) * HOUR;
    let (Some((c0, g0)), Some((c1, g1))) = (a.watts(), b.watts()) else {
        return Some(Piece { hour, missing_ms: dt, ..Default::default() });
    };
    let h = dt as f64 / HOUR as f64;
    let (cpu, gpu) = ((c0 + c1) / 2.0, (g0 + g1) / 2.0);
    let total = wall(cfg, cpu + gpu);
    Some(Piece {
        hour,
        ms: dt,
        missing_ms: 0,
        cpu_wh: cpu * h,
        gpu_wh: gpu * h,
        other_wh: (total - cpu - gpu) * h,
        cost: total * h / 1000.0 * price_at(cfg, a.ts),
        idle: a.cpu_load < 25.0 && a.gpu_load < 20.0,
        cpu_w: c1,
        gpu_w: g1,
        total_w: wall(cfg, c1 + g1),
    })
}

/// Longest time between two samples that still counts as "the PC was on".
pub fn max_gap(interval_s: u64) -> i64 {
    (interval_s.max(1) as i64 * 3000).max(30_000)
}

#[derive(Clone, Copy, Debug, Default)]
struct Row {
    ms: i64,
    missing_ms: i64,
    cpu_wh: f64,
    gpu_wh: f64,
    other_wh: f64,
    cost: f64,
    game_ms: i64,
    game_wh: f64,
    idle_ms: i64,
    idle_wh: f64,
    peak_w: f64,
    cpu_peak: f64,
    gpu_peak: f64,
}

impl Row {
    fn add(&mut self, p: &Piece, in_game: bool) {
        let wh = p.cpu_wh + p.gpu_wh + p.other_wh;
        self.ms += p.ms;
        self.missing_ms += p.missing_ms;
        self.cpu_wh += p.cpu_wh;
        self.gpu_wh += p.gpu_wh;
        self.other_wh += p.other_wh;
        self.cost += p.cost;
        if in_game {
            self.game_ms += p.ms;
            self.game_wh += wh;
        } else if p.idle {
            self.idle_ms += p.ms;
            self.idle_wh += wh;
        }
        self.peak_w = self.peak_w.max(p.total_w);
        self.cpu_peak = self.cpu_peak.max(p.cpu_w);
        self.gpu_peak = self.gpu_peak.max(p.gpu_w);
    }
}

const COLS: &str = "ms, missing_ms, cpu_wh, gpu_wh, other_wh, cost, game_ms, game_wh, idle_ms, idle_wh, peak_w, cpu_peak, gpu_peak";

fn save_row(c: &Connection, hour: i64, r: &Row) -> rusqlite::Result<()> {
    c.prepare_cached(&format!(
        "INSERT INTO energy(hour, {COLS}) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
         ON CONFLICT(hour) DO UPDATE SET ms=ms+?2, missing_ms=missing_ms+?3, cpu_wh=cpu_wh+?4, gpu_wh=gpu_wh+?5, other_wh=other_wh+?6,
           cost=cost+?7, game_ms=game_ms+?8, game_wh=game_wh+?9, idle_ms=idle_ms+?10, idle_wh=idle_wh+?11,
           peak_w=MAX(peak_w,?12), cpu_peak=MAX(cpu_peak,?13), gpu_peak=MAX(gpu_peak,?14)"
    ))?
    .execute(params![hour, r.ms, r.missing_ms, r.cpu_wh, r.gpu_wh, r.other_wh, r.cost, r.game_ms, r.game_wh, r.idle_ms, r.idle_wh, r.peak_w, r.cpu_peak, r.gpu_peak])
    .map(|_| ())
}

fn add_to_session(c: &Connection, id: i64, ms: i64, measured: f64, total: f64, cost: f64) -> rusqlite::Result<()> {
    c.prepare_cached("UPDATE sessions SET e_ms=COALESCE(e_ms,0)+?2, m_wh=COALESCE(m_wh,0)+?3, wh=COALESCE(wh,0)+?4, cost=COALESCE(cost,0)+?5 WHERE id=?1")?
        .execute(params![id, ms, measured, total, cost])
        .map(|_| ())
}

pub fn init(c: &Connection) -> Result<(), String> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS energy(
            hour INTEGER PRIMARY KEY, ms INTEGER, missing_ms INTEGER, cpu_wh REAL, gpu_wh REAL, other_wh REAL, cost REAL,
            game_ms INTEGER, game_wh REAL, idle_ms INTEGER, idle_wh REAL, peak_w REAL, cpu_peak REAL, gpu_peak REAL);
         CREATE TABLE IF NOT EXISTS days(
            day TEXT PRIMARY KEY, samples INTEGER, cpu_temp REAL, gpu_temp REAL, cpu_temp_max REAL, gpu_temp_max REAL, hotspot_max REAL,
            cpu_w REAL, gpu_w REAL, cpu_load REAL, gpu_load REAL,
            cpu_temp_idle REAL, gpu_temp_idle REAL, cpu_temp_busy REAL, gpu_temp_busy REAL);",
    )
    .map_err(|e| e.to_string())?;
    for col in ["e_ms INTEGER", "m_wh REAL", "wh REAL", "cost REAL", "avg_cpu_temp REAL", "avg_gpu_temp REAL", "avg_gpu_w REAL", "fps_n INTEGER", "amd TEXT", "hz INTEGER"] {
        let _ = c.execute(&format!("ALTER TABLE sessions ADD COLUMN {col}"), []);
    }
    Ok(())
}

/// First start of this version: energy of the samples already in the database (current price), once.
/// `known_manual`: manual games still in the library (a removed one may be a duplicate of a real game).
pub fn backfill(c: &mut Connection, cfg: &PowerCfg, interval_s: u64, known_manual: &[String]) -> Result<bool, String> {
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if v >= 1 {
        return Ok(false);
    }
    let tx = c.transaction().map_err(|e| e.to_string())?;
    let run = || -> rusqlite::Result<()> {
        let mut sessions: Vec<(i64, i64, i64)> = tx
            .prepare("SELECT id, start, end, COALESCE(game_id,'') FROM sessions WHERE kind='game' AND end IS NOT NULL ORDER BY start")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))?
            .flatten()
            .filter(|s| !s.3.starts_with("manual:") || known_manual.contains(&s.3))
            .map(|s| (s.0, s.1, s.2))
            .collect();
        sessions.reverse(); // the next one to start is at the end
        let mut active: Vec<(i64, i64)> = vec![];
        let mut hours: BTreeMap<i64, Row> = BTreeMap::new();
        let mut per: BTreeMap<i64, (i64, f64, f64, f64)> = BTreeMap::new();
        let mut prev: Option<Sample> = None;
        let mut st = tx.prepare("SELECT ts, cpu_power, gpu_power, COALESCE(cpu_load,0), COALESCE(gpu_load,0) FROM samples ORDER BY ts")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let s = Sample { ts: r.get(0)?, cpu: r.get(1)?, gpu: r.get(2)?, cpu_load: r.get(3)?, gpu_load: r.get(4)? };
            while sessions.last().is_some_and(|x| x.1 <= s.ts) {
                let x = sessions.pop().unwrap();
                active.push((x.0, x.2));
            }
            active.retain(|x| x.1 >= s.ts);
            if let Some(p) = prev.and_then(|a| between(cfg, &a, &s, max_gap(interval_s))) {
                hours.entry(p.hour).or_default().add(&p, !active.is_empty());
                let n = active.len() as f64;
                for (id, _) in &active {
                    let e = per.entry(*id).or_default();
                    e.0 += p.ms;
                    e.1 += (p.cpu_wh + p.gpu_wh) / n;
                    e.2 += (p.cpu_wh + p.gpu_wh + p.other_wh) / n;
                    e.3 += p.cost / n;
                }
            }
            prev = Some(s);
        }
        for (h, r) in &hours {
            save_row(&tx, *h, r)?;
        }
        for (id, e) in per.iter().filter(|(_, e)| e.0 > 0) {
            add_to_session(&tx, *id, e.0, e.1, e.2, e.3)?;
        }
        tx.execute(&format!("UPDATE sessions SET {} WHERE end IS NOT NULL", SESSION_AVG.replace("?2", "sessions.end")), [])?;
        tx.pragma_update(None, "user_version", 1)
    };
    run().map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(true)
}

/// Averages of a session, from its samples (?2 = end). Kept for good: they outlive the samples.
pub const SESSION_AVG: &str = "avg_cpu_temp = (SELECT AVG(cpu_temp) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
    avg_gpu_temp = (SELECT AVG(gpu_temp) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
    avg_gpu_w = (SELECT AVG(gpu_power) FROM samples WHERE ts BETWEEN sessions.start AND ?2),
    fps_n = (SELECT COUNT(*) FROM fps WHERE session = sessions.id AND fps > 0)";

/// Live counter owned by the monitoring loop.
#[derive(Default)]
pub struct Meter {
    prev: Option<Sample>,
}

impl Meter {
    /// Add the energy since the previous sample; shared between the games that run at the same time.
    pub fn record(&mut self, c: &Connection, cfg: &PowerCfg, interval_s: u64, s: Sample, sessions: &[i64]) -> Result<(), String> {
        let prev = self.prev.replace(s);
        let Some(p) = prev.and_then(|a| between(cfg, &a, &s, max_gap(interval_s))) else { return Ok(()) };
        let mut row = Row::default();
        row.add(&p, !sessions.is_empty());
        save_row(c, p.hour, &row).map_err(|e| e.to_string())?;
        if p.ms > 0 {
            let n = sessions.len() as f64;
            let m = p.cpu_wh + p.gpu_wh;
            for id in sessions {
                add_to_session(c, *id, p.ms, m / n, (m + p.other_wh) / n, p.cost / n).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ daily summary (kept beyond the samples)

fn day_start(d: NaiveDate) -> i64 {
    // midnight does not exist on some clock-change days in some countries: take the first instant of the day
    (0..4).find_map(|h| Local.from_local_datetime(&d.and_hms_opt(h, 0, 0)?).earliest()).map(|t| t.timestamp_millis()).unwrap_or(0)
}

/// Write the summary of every finished day that has none yet.
pub fn summarize_days(c: &Connection) -> Result<usize, String> {
    let first: Option<i64> = c.query_row("SELECT MIN(ts) FROM samples", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let Some(first) = first else { return Ok(0) };
    let today = Local::now().date_naive();
    let mut d = local(first).date_naive();
    let mut n = 0;
    while d < today {
        let next = d + Duration::days(1);
        n += c
            .execute(
                "INSERT INTO days SELECT ?1, COUNT(*), AVG(cpu_temp), AVG(gpu_temp), MAX(cpu_temp), MAX(gpu_temp), MAX(gpu_hotspot),
                    AVG(cpu_power), AVG(gpu_power), AVG(cpu_load), AVG(gpu_load),
                    AVG(CASE WHEN cpu_load < 25 AND gpu_load < 20 THEN cpu_temp END), AVG(CASE WHEN cpu_load < 25 AND gpu_load < 20 THEN gpu_temp END),
                    AVG(CASE WHEN gpu_load >= 60 THEN cpu_temp END), AVG(CASE WHEN gpu_load >= 60 THEN gpu_temp END)
                 FROM samples WHERE ts >= ?2 AND ts < ?3 AND NOT EXISTS (SELECT 1 FROM days WHERE day = ?1) HAVING COUNT(*) > 0",
                params![d.format("%Y-%m-%d").to_string(), day_start(d), day_start(next)],
            )
            .map_err(|e| e.to_string())?;
        d = next;
    }
    Ok(n)
}

// ------------------------------------------------------------------ reports

#[derive(Serialize, Default, Clone)]
pub struct Bucket {
    pub ts: i64,
    pub cpu: f64,
    pub gpu: f64,
    pub other: f64,
    pub cost: f64,
    pub ms: i64,
}

#[derive(Serialize, Default, Clone)]
pub struct GamePower {
    pub game_id: String,
    pub name: String,
    pub ms: i64,
    pub kwh: f64,
    pub cost: f64,
    /// measured CPU + GPU, averaged over the measured time
    pub avg_w: Option<f64>,
    pub avg_fps: Option<f64>,
    pub fps_per_w: Option<f64>,
}

#[derive(Serialize, Default, Clone)]
pub struct Report {
    pub buckets: Vec<Bucket>,
    pub measured_kwh: f64,
    pub other_kwh: f64,
    pub cost: f64,
    pub ms: i64,
    pub missing_ms: i64,
    pub avg_w: Option<f64>,
    pub peak_w: Option<f64>,
    pub idle_w: Option<f64>,
    pub game_w: Option<f64>,
    pub games: Vec<GamePower>,
}

fn mean_w(wh: f64, ms: i64) -> Option<f64> {
    (ms > 0).then(|| wh * HOUR as f64 / ms as f64)
}

fn sum(c: &Connection, from: i64, to: i64) -> Result<Row, String> {
    c.query_row(
        "SELECT COALESCE(SUM(ms),0), COALESCE(SUM(missing_ms),0), COALESCE(SUM(cpu_wh),0.0), COALESCE(SUM(gpu_wh),0.0), COALESCE(SUM(other_wh),0.0), COALESCE(SUM(cost),0.0),
                COALESCE(SUM(game_ms),0), COALESCE(SUM(game_wh),0.0), COALESCE(SUM(idle_ms),0), COALESCE(SUM(idle_wh),0.0),
                COALESCE(MAX(peak_w),0.0), COALESCE(MAX(cpu_peak),0.0), COALESCE(MAX(gpu_peak),0.0) FROM energy WHERE hour >= ?1 AND hour < ?2",
        params![from, to],
        |r| {
            Ok(Row {
                ms: r.get(0)?, missing_ms: r.get(1)?, cpu_wh: r.get(2)?, gpu_wh: r.get(3)?, other_wh: r.get(4)?, cost: r.get(5)?,
                game_ms: r.get(6)?, game_wh: r.get(7)?, idle_ms: r.get(8)?, idle_wh: r.get(9)?, peak_w: r.get(10)?, cpu_peak: r.get(11)?, gpu_peak: r.get(12)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

/// `period`: "day" (last 24 hours, by hour), "week" / "month" (7 / 30 days, by day), "year" (12 months, by month).
pub fn report(c: &Connection, period: &str) -> Result<Report, String> {
    let now = Local::now();
    let today = now.date_naive();
    let starts: Vec<i64> = match period {
        "day" => {
            let h = now.timestamp_millis().div_euclid(HOUR) * HOUR;
            (0..24).rev().map(|i| h - i * HOUR).collect()
        }
        "year" => (0..12)
            .rev()
            .map(|i| {
                let m = today.year() * 12 + today.month0() as i32 - i;
                day_start(NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1).unwrap_or(today))
            })
            .collect(),
        _ => (0..if period == "week" { 7 } else { 30 }).rev().map(|i| day_start(today - Duration::days(i))).collect(),
    };
    let to = now.timestamp_millis() + HOUR;
    let mut out = Report { buckets: starts.iter().map(|ts| Bucket { ts: *ts, ..Default::default() }).collect(), ..Default::default() };
    let from = starts[0];
    let mut st = c.prepare("SELECT hour, cpu_wh, gpu_wh, other_wh, cost, ms FROM energy WHERE hour >= ?1 ORDER BY hour").map_err(|e| e.to_string())?;
    let rows = st
        .query_map([from], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?, r.get::<_, f64>(4)?, r.get::<_, i64>(5)?)))
        .map_err(|e| e.to_string())?;
    for (h, cpu, gpu, other, cost, ms) in rows.flatten() {
        let i = starts.partition_point(|s| *s <= h).saturating_sub(1);
        let b = &mut out.buckets[i];
        b.cpu += cpu / 1000.0;
        b.gpu += gpu / 1000.0;
        b.other += other / 1000.0;
        b.cost += cost;
        b.ms += ms;
    }
    let s = sum(c, from, to)?;
    out.measured_kwh = (s.cpu_wh + s.gpu_wh) / 1000.0;
    out.other_kwh = s.other_wh / 1000.0;
    (out.cost, out.ms, out.missing_ms) = (s.cost, s.ms, s.missing_ms);
    out.avg_w = mean_w(s.cpu_wh + s.gpu_wh + s.other_wh, s.ms);
    out.peak_w = (s.peak_w > 0.0).then_some(s.peak_w);
    out.idle_w = mean_w(s.idle_wh, s.idle_ms);
    out.game_w = mean_w(s.game_wh, s.game_ms);
    out.games = games(c, from, to)?;
    Ok(out)
}

fn games(c: &Connection, from: i64, to: i64) -> Result<Vec<GamePower>, String> {
    let mut st = c
        .prepare(
            "SELECT game_id, MAX(name), SUM(e_ms), SUM(wh), SUM(cost), SUM(m_wh),
                    SUM(CASE WHEN fps_n > 0 THEN avg_fps * fps_n END) / SUM(CASE WHEN fps_n > 0 THEN fps_n END),
                    SUM(CASE WHEN fps_n > 0 THEN m_wh END), SUM(CASE WHEN fps_n > 0 THEN e_ms END)
             FROM sessions WHERE kind = 'game' AND start >= ?1 AND start < ?2 AND e_ms > 0 GROUP BY game_id ORDER BY 4 DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map(params![from, to], |r| {
            let ms: i64 = r.get(2)?;
            let avg_w = mean_w(r.get(5)?, ms);
            let avg_fps: Option<f64> = r.get(6)?;
            let w_fps = mean_w(r.get::<_, Option<f64>>(7)?.unwrap_or(0.0), r.get::<_, Option<i64>>(8)?.unwrap_or(0));
            Ok(GamePower {
                game_id: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                ms,
                kwh: r.get::<_, f64>(3)? / 1000.0,
                cost: r.get(4)?,
                avg_w,
                avg_fps,
                fps_per_w: avg_fps.zip(w_fps).filter(|x| x.1 > 1.0).map(|(f, w)| f / w),
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

#[derive(Serialize, Default, Clone)]
pub struct MonthStats {
    pub play_ms: i64,
    pub top_game: Option<(String, i64)>,
    pub best_fps: Option<(String, f64)>,
    pub kwh: f64,
    pub cost: f64,
    /// time with a power measurement (0 = nothing recorded)
    pub ms: i64,
}

#[derive(Serialize, Default, Clone)]
pub struct MonthReport {
    pub year: i32,
    pub month: u32,
    /// the month is not over: the previous one is cut at the same point
    pub partial: bool,
    pub cur: MonthStats,
    pub prev: MonthStats,
}

/// Real time covered by these intervals: two games at once (or one recorded twice) count once.
pub fn union_ms(mut v: Vec<(i64, i64)>) -> i64 {
    v.sort();
    let (mut total, mut end) = (0, i64::MIN);
    for (a, b) in v {
        let a = a.max(end);
        if b > a {
            total += b - a;
            end = b;
        }
    }
    total
}

fn month_stats(c: &Connection, from: i64, to: i64) -> Result<MonthStats, String> {
    let now = crate::util::now_ms();
    let mut st = c
        .prepare("SELECT COALESCE(game_id,''), COALESCE(name,''), MAX(start, ?1), MIN(COALESCE(end, ?3), ?2) FROM sessions WHERE kind='game' AND start < ?2 AND COALESCE(end, ?3) > ?1")
        .map_err(|e| e.to_string())?;
    let rows: Vec<(String, String, i64, i64)> = st.query_map(params![from, to, now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(|e| e.to_string())?.flatten().collect();
    let mut per: BTreeMap<&str, (&str, i64)> = BTreeMap::new();
    for (id, name, a, b) in &rows {
        let e = per.entry(id).or_insert((name, 0));
        e.1 += (b - a).max(0);
    }
    let top_game = per.values().max_by_key(|x| x.1).map(|x| (x.0.to_string(), x.1));
    // at least 10 minutes of FPS (one measurement every 3 s)
    let best_fps = c
        .query_row(
            "SELECT s.name, AVG(f.fps) FROM fps f JOIN sessions s ON s.id = f.session WHERE f.fps > 0 AND f.ts >= ?1 AND f.ts < ?2 GROUP BY s.game_id HAVING COUNT(*) >= 200 ORDER BY 2 DESC LIMIT 1",
            params![from, to],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    let s = sum(c, from, to)?;
    Ok(MonthStats { play_ms: union_ms(rows.iter().map(|r| (r.2, r.3)).collect()), top_game, best_fps, kwh: (s.cpu_wh + s.gpu_wh + s.other_wh) / 1000.0, cost: s.cost, ms: s.ms })
}

pub fn month(c: &Connection, year: i32, month: u32) -> Result<MonthReport, String> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).ok_or("Mois invalide")?;
    let shift = |d: NaiveDate, n: i32| {
        let m = d.year() * 12 + d.month0() as i32 + n;
        NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1).unwrap_or(d)
    };
    let (from, to, prev) = (day_start(first), day_start(shift(first, 1)), day_start(shift(first, -1)));
    let now = crate::util::now_ms();
    let partial = now < to;
    let prev_to = if partial { (prev + (now - from).max(0)).min(from) } else { from };
    Ok(MonthReport { year, month, partial, cur: month_stats(c, from, to.min(now + 1).max(from))?, prev: month_stats(c, prev, prev_to)? })
}

#[derive(Serialize, Default, Clone)]
pub struct Psu {
    pub cpu_peak: Option<f64>,
    pub gpu_peak: Option<f64>,
    pub need_w: Option<f64>,
    pub advice_w: Option<i64>,
    /// time measured while playing: under an hour the peaks are probably not the real ones
    pub game_ms: i64,
}

/// Both peaks at the same time + the other parts, at two thirds of the rating, rounded up to 50 W.
pub fn psu(cfg: &PowerCfg, cpu_peak: f64, gpu_peak: f64) -> (f64, i64) {
    let need = cpu_peak + gpu_peak + cfg.base_w;
    (need, (((need * 1.5) / 50.0).ceil() as i64 * 50).max(450))
}

#[derive(Serialize, Default, Clone)]
pub struct DayTemp {
    pub day: String,
    pub cpu_busy: Option<f64>,
    pub gpu_busy: Option<f64>,
    pub cpu_idle: Option<f64>,
    pub gpu_idle: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct HeatSession {
    pub game: String,
    pub start: i64,
    pub ms: i64,
    pub gpu_temp: f64,
    pub gpu_w: f64,
}

#[derive(Serialize, Default, Clone, Debug, PartialEq)]
pub struct Heat {
    /// "none" (not enough data), "stable", "warmer"
    pub state: String,
    pub game: String,
    pub before: f64,
    pub now: f64,
}

/// Same game, same graphics card power (±10 %), a month apart or more: is the card warmer than before?
pub fn heat_trend(sessions: &[HeatSession], now: i64) -> Heat {
    const DAY: i64 = 86_400_000;
    let mut names: Vec<&String> = sessions.iter().map(|s| &s.game).collect();
    names.sort();
    names.dedup();
    let mut best = Heat { state: "none".into(), ..Default::default() };
    for name in names {
        let long = |s: &&HeatSession| &s.game == name && s.ms >= 15 * 60_000;
        let recent: Vec<&HeatSession> = sessions.iter().filter(long).filter(|s| now - s.start <= 21 * DAY).collect();
        if recent.len() < 3 {
            continue;
        }
        let avg = |v: &[&HeatSession], f: fn(&HeatSession) -> f64| v.iter().map(|s| f(s)).sum::<f64>() / v.len() as f64;
        let w = avg(&recent, |s| s.gpu_w);
        let old: Vec<&HeatSession> = sessions.iter().filter(long).filter(|s| now - s.start >= 51 * DAY && (s.gpu_w - w).abs() <= w * 0.1).collect();
        if old.len() < 3 {
            continue;
        }
        let (before, after) = (avg(&old, |s| s.gpu_temp), avg(&recent, |s| s.gpu_temp));
        let h = Heat { state: if after - before >= 5.0 { "warmer" } else { "stable" }.into(), game: name.clone(), before, now: after };
        if best.state == "none" || h.now - h.before > best.now - best.before {
            best = h;
        }
    }
    best
}

#[derive(Serialize, Default, Clone)]
pub struct Summary {
    pub psu: Psu,
    pub heat: Heat,
    pub days: Vec<DayTemp>,
    pub since: Option<i64>,
}

pub fn summary(c: &Connection, cfg: &PowerCfg) -> Result<Summary, String> {
    let all = sum(c, 0, i64::MAX)?;
    let known = all.cpu_peak > 0.0 && all.gpu_peak > 0.0;
    let (need, advice) = psu(cfg, all.cpu_peak, all.gpu_peak);
    let mut st = c.prepare("SELECT day, cpu_temp_busy, gpu_temp_busy, cpu_temp_idle, gpu_temp_idle FROM days ORDER BY day DESC LIMIT 730").map_err(|e| e.to_string())?;
    let mut days: Vec<DayTemp> = st
        .query_map([], |r| Ok(DayTemp { day: r.get(0)?, cpu_busy: r.get(1)?, gpu_busy: r.get(2)?, cpu_idle: r.get(3)?, gpu_idle: r.get(4)? }))
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    days.reverse();
    let mut st = c
        .prepare("SELECT COALESCE(name,''), start, end - start, avg_gpu_temp, avg_gpu_w FROM sessions WHERE kind='game' AND end IS NOT NULL AND avg_gpu_temp IS NOT NULL AND avg_gpu_w > 20")
        .map_err(|e| e.to_string())?;
    let heat: Vec<HeatSession> = st
        .query_map([], |r| Ok(HeatSession { game: r.get(0)?, start: r.get(1)?, ms: r.get(2)?, gpu_temp: r.get(3)?, gpu_w: r.get(4)? }))
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    Ok(Summary {
        psu: Psu { cpu_peak: known.then_some(all.cpu_peak), gpu_peak: known.then_some(all.gpu_peak), need_w: known.then_some(need), advice_w: known.then_some(advice), game_ms: all.game_ms },
        heat: heat_trend(&heat, crate::util::now_ms()),
        days,
        since: c.query_row("SELECT MIN(hour) FROM energy", [], |r| r.get(0)).ok().flatten(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::HourRange;

    fn cfg() -> PowerCfg {
        PowerCfg { base_w: 50.0, psu_efficiency: 100.0, option: "base".into(), price_base: 0.2, ..Default::default() }
    }
    fn s(ts: i64, cpu: f64, gpu: f64) -> Sample {
        Sample { ts, cpu: Some(cpu), gpu: Some(gpu), cpu_load: 50.0, gpu_load: 90.0 }
    }
    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        crate::stats::init(&c).unwrap();
        c
    }
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn one_hour_at_a_constant_power() {
        let (c, mut m) = (db(), Meter::default());
        for i in 0..=360 {
            m.record(&c, &cfg(), 10, s(i * 10_000, 50.0, 100.0), &[]).unwrap();
        }
        let r = sum(&c, 0, i64::MAX).unwrap();
        assert_eq!(r.ms, HOUR);
        assert!(close(r.cpu_wh, 50.0) && close(r.gpu_wh, 100.0) && close(r.other_wh, 50.0));
        assert!(close(r.cost, 0.2 * 0.2));
    }

    #[test]
    fn uneven_samples_use_the_real_time() {
        let p = between(&cfg(), &s(0, 0.1, 100.0), &s(17_000, 0.1, 200.0), 30_000).unwrap();
        assert_eq!(p.ms, 17_000);
        assert!(close(p.gpu_wh, 150.0 * 17.0 / 3600.0));
    }

    #[test]
    fn gaps_and_clock_set_back_count_for_nothing() {
        assert!(between(&cfg(), &s(0, 50.0, 100.0), &s(8 * HOUR, 50.0, 100.0), 30_000).is_none());
        assert!(between(&cfg(), &s(50_000, 50.0, 100.0), &s(40_000, 50.0, 100.0), 30_000).is_none());
    }

    #[test]
    fn a_missing_sensor_is_reported_not_guessed() {
        let half = Sample { cpu: None, ..s(10_000, 0.0, 100.0) };
        let p = between(&cfg(), &s(0, 50.0, 100.0), &half, 30_000).unwrap();
        assert_eq!((p.ms, p.missing_ms), (0, 10_000));
        assert_eq!(p.gpu_wh + p.cpu_wh + p.other_wh + p.cost, 0.0);
    }

    #[test]
    fn clock_change_does_not_add_an_hour() {
        // night of 25 October 2026 in France: 2:00 -> 3:00 lived twice, 10 s apart in real time
        let t = 1_792_890_000_000; // 2026-10-25T01:00:00Z
        let p = between(&cfg(), &s(t - 5_000, 50.0, 100.0), &s(t + 5_000, 50.0, 100.0), 30_000).unwrap();
        assert_eq!(p.ms, 10_000);
    }

    #[test]
    fn off_peak_ranges() {
        let mut c = cfg();
        c.off_peak = vec![HourRange { from: "22:30".into(), to: "06:30".into() }, HourRange { from: "12:00".into(), to: "14:00".into() }, HourRange { from: "x".into(), to: "".into() }];
        let at = |h: u32, m: u32| off_peak(&c, h * 60 + m);
        assert!(at(23, 0) && at(3, 0) && at(6, 29) && at(12, 0) && at(22, 30));
        assert!(!at(6, 30) && !at(14, 0) && !at(22, 29) && !at(18, 0));
    }

    #[test]
    fn a_new_price_keeps_the_old_costs() {
        let (c, mut m, mut p) = (db(), Meter::default(), cfg());
        for i in 0..=6 {
            m.record(&c, &p, 10, s(i * 10_000, 50.0, 100.0), &[]).unwrap();
        }
        let before = sum(&c, 0, i64::MAX).unwrap().cost;
        p.price_base = 0.4;
        for i in 7..=12 {
            m.record(&c, &p, 10, s(i * 10_000, 50.0, 100.0), &[]).unwrap();
        }
        assert!(close(sum(&c, 0, i64::MAX).unwrap().cost, before * 3.0));
    }

    #[test]
    fn games_share_the_energy_and_old_samples_are_counted_once() {
        let mut c = db();
        for i in 0..=360 {
            c.execute("INSERT INTO samples(ts,cpu_power,gpu_power,cpu_load,gpu_load) VALUES(?1,50,100,50,90)", [i * 10_000]).unwrap();
        }
        for (id, g) in [(1, "steam:1"), (2, "steam:2"), (3, "manual:9")] {
            c.execute("INSERT INTO sessions(id,kind,game_id,name,start,end) VALUES(?1,'game',?2,?2,0,3600000)", params![id, g]).unwrap();
        }
        assert!(backfill(&mut c, &cfg(), 10, &[]).unwrap());
        assert!(!backfill(&mut c, &cfg(), 10, &[]).unwrap());
        let r = sum(&c, 0, i64::MAX).unwrap();
        assert!(close(r.game_wh, 200.0) && close(r.cpu_wh + r.gpu_wh + r.other_wh, 200.0));
        let wh = |id: i64| c.query_row("SELECT wh FROM sessions WHERE id=?1", [id], |r| r.get::<_, Option<f64>>(0)).unwrap();
        assert!((wh(1).unwrap() - 100.0).abs() < 1.0 && (wh(2).unwrap() - 100.0).abs() < 1.0);
        assert_eq!(wh(3), None);
    }

    #[test]
    fn play_time_is_not_counted_twice() {
        assert_eq!(union_ms(vec![(0, 10), (5, 12), (20, 30), (21, 22)]), 22);
    }

    #[test]
    fn power_supply_has_a_margin() {
        assert_eq!(psu(&cfg(), 76.0, 180.0).1, 500);
        assert_eq!(psu(&cfg(), 30.0, 40.0).1, 450);
    }

    #[test]
    fn dust_needs_enough_comparable_sessions() {
        let day = 86_400_000;
        let h = |d: i64, t: f64, w: f64| HeatSession { game: "A".into(), start: (200 - d) * day, ms: HOUR, gpu_temp: t, gpu_w: w };
        let recent = [h(1, 70.0, 150.0), h(2, 71.0, 150.0), h(3, 72.0, 150.0)];
        assert_eq!(heat_trend(&recent, 200 * day).state, "none");
        let mut v = recent.to_vec();
        v.extend([h(90, 62.0, 152.0), h(91, 63.0, 148.0), h(92, 61.0, 150.0)]);
        assert_eq!(heat_trend(&v, 200 * day).state, "warmer");
        v.iter_mut().skip(3).for_each(|s| s.gpu_w = 90.0); // lighter load then: not comparable
        assert_eq!(heat_trend(&v, 200 * day).state, "none");
    }

    #[test]
    fn finished_days_are_summarized_once() {
        let c = db();
        let yesterday = day_start(Local::now().date_naive() - Duration::days(1)) + HOUR;
        for i in 0..10 {
            c.execute("INSERT INTO samples(ts,cpu_temp,gpu_temp,cpu_load,gpu_load) VALUES(?1,50,40,5,2)", [yesterday + i * 10_000]).unwrap();
        }
        assert_eq!(summarize_days(&c).unwrap(), 1);
        assert_eq!(summarize_days(&c).unwrap(), 0);
    }
}
