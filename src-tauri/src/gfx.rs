//! Graphics settings applied while a game runs, then put back.
//! Not tied to one brand: `Driver` is the only thing a graphics card maker has to provide (today: AMD through ADLX).
//!
//! What is written to disk (amd_restore.json) before the first write is enough to put everything back after a crash
//! of the game, of the app or of the PC:
//!   baseline = the user's settings, applied = what the driver reported after our writes, games = who asked for what.
//! A value that is no longer the one we wrote was changed by the user meanwhile: it is kept, never overwritten.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// (setting, field, value); field = enabled | value | value2 | mode
pub type Row = (String, String, i32);

pub trait Driver: Send {
    /// Every supported setting, as the driver reports it now.
    fn read(&self) -> Vec<Row>;
    fn write(&self, id: &str, field: &str, value: i32) -> Result<(), String>;
    fn label(&self, id: &str) -> String;
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
struct Pending {
    baseline: Vec<Row>,
    applied: Vec<Row>,
    games: Vec<(String, Vec<Row>)>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Outcome {
    pub id: String,
    pub label: String,
    /// "applied", "refused" or "unsupported": from what the driver reports after the write, never from the request
    pub state: String,
}

pub struct Engine {
    driver: Box<dyn Driver>,
    path: PathBuf,
    p: Pending,
}

fn get(rows: &[Row], id: &str, field: &str) -> Option<i32> {
    rows.iter().find(|r| r.0 == id && r.1 == field).map(|r| r.2)
}

fn put(rows: &mut Vec<Row>, r: &Row) {
    match rows.iter_mut().find(|x| x.0 == r.0 && x.1 == r.1) {
        Some(x) => x.2 = r.2,
        None => rows.push(r.clone()),
    }
}

/// Writes that turn `cur` into `target`, in an order the driver accepts: it only takes values while a feature is on,
/// and features that exclude each other must be switched off before another one is switched on.
fn plan(cur: &[Row], target: &[Row]) -> Vec<Row> {
    let mut ids: Vec<&str> = vec![];
    for r in target {
        if !ids.contains(&r.0.as_str()) {
            ids.push(&r.0);
        }
    }
    let on = |rows: &[Row], id: &str| get(rows, id, "enabled") == Some(1);
    let values = |id: &str| target.iter().filter(|r| r.0 == id && r.1.starts_with("value") && get(cur, id, &r.1) != Some(r.2)).cloned().collect::<Vec<_>>();
    let mut out = vec![];
    for id in ids.iter().filter(|id| get(target, id, "enabled") == Some(0) && on(cur, id)) {
        out.extend(values(id));
        out.push((id.to_string(), "enabled".into(), 0));
    }
    for id in ids.iter().filter(|id| on(target, id)) {
        if !on(cur, id) {
            out.push((id.to_string(), "enabled".into(), 1));
        }
        out.extend(values(id));
    }
    // values asked without an on/off state: only meaningful when the feature is on
    for id in ids.iter().filter(|id| get(target, id, "enabled").is_none() && on(cur, id)) {
        out.extend(values(id));
    }
    out.extend(target.iter().filter(|r| r.1 == "mode" && get(cur, &r.0, "mode") != Some(r.2)).cloned());
    out
}

/// Same settings for the user? The values of a feature that is off do not matter.
fn differs(asked: &Row, read: &[Row]) -> bool {
    let off = get(read, &asked.0, "enabled") == Some(0) && asked.1.starts_with("value");
    !off && get(read, &asked.0, &asked.1) != Some(asked.2)
}

fn outcomes(driver: &dyn Driver, asked: &[Row], read: &[Row]) -> Vec<Outcome> {
    let mut out: Vec<Outcome> = vec![];
    for r in asked {
        let on_wanted = get(asked, &r.0, "enabled") != Some(0);
        let state = if !read.iter().any(|x| x.0 == r.0) {
            "unsupported"
        } else if (r.1.starts_with("value") && !on_wanted) || get(read, &r.0, &r.1) == Some(r.2) {
            "applied"
        } else {
            "refused"
        };
        match out.iter_mut().find(|o| o.id == r.0) {
            Some(o) if state != "applied" => o.state = state.into(),
            Some(_) => {}
            None => out.push(Outcome { id: r.0.clone(), label: driver.label(&r.0), state: state.into() }),
        }
    }
    out
}

impl Engine {
    /// Driver settings are changed for a game right now.
    pub fn busy(&self) -> bool {
        !self.p.games.is_empty()
    }

    pub fn new(driver: Box<dyn Driver>, path: PathBuf) -> Self {
        let p = std::fs::read_to_string(&path).ok().map(|s| parse(&s)).unwrap_or_default();
        Self { driver, path, p }
    }

    pub fn has(&self, game: &str) -> bool {
        self.p.games.iter().any(|g| g.0 == game)
    }

    pub fn pending(&self) -> bool {
        !self.p.baseline.is_empty()
    }

    fn save(&self) -> Result<(), String> {
        if !self.pending() {
            let _ = std::fs::remove_file(&self.path);
            return Ok(());
        }
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string(&self.p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    /// Settings changed by hand since our last write become the user's settings, and no game touches them any more.
    fn keep_user_changes(&mut self, now: &[Row]) {
        if self.p.applied.is_empty() {
            return;
        }
        let changed: Vec<Row> = now.iter().filter(|r| get(&self.p.applied, &r.0, &r.1).is_some_and(|v| v != r.2)).cloned().collect();
        for r in &changed {
            put(&mut self.p.baseline, r);
            for g in self.p.games.iter_mut() {
                g.1.retain(|x| x.0 != r.0);
            }
        }
        if !changed.is_empty() {
            crate::logger::info("amd", format!("Réglages changés à la main pendant la partie, conservés : {}", changed.iter().map(|r| self.driver.label(&r.0)).collect::<Vec<_>>().join(", ")));
        }
    }

    /// Bring the driver to: the user's settings + what the running games ask for (the last started wins).
    fn settle(&mut self, now: Vec<Row>) -> Vec<Row> {
        let mut asked: Vec<Row> = vec![];
        for r in self.p.games.iter().flat_map(|g| &g.1).filter(|r| now.iter().any(|x| x.0 == r.0)) {
            put(&mut asked, r);
        }
        // what the games ask for comes last, and is the only thing checked again: when it excludes a feature
        // the user had on, the driver switches that one off and it must stay off during the game
        let of_game = |id: &str| asked.iter().any(|a| a.0 == id);
        let mut target: Vec<Row> = self.p.baseline.iter().filter(|r| !of_game(&r.0)).cloned().collect();
        target.extend(self.p.baseline.iter().filter(|r| of_game(&r.0)).cloned());
        asked.iter().for_each(|r| put(&mut target, r));
        let mut cur = now;
        for pass in 0..2 {
            let mut todo = plan(&cur, &target);
            if pass > 0 && !asked.is_empty() {
                todo.retain(|r| asked.iter().any(|a| a.0 == r.0));
            }
            if todo.is_empty() {
                break;
            }
            for (id, field, v) in todo {
                if let Err(e) = self.driver.write(&id, &field, v) {
                    crate::logger::warn("amd", format!("{} : {e}", self.driver.label(&id)));
                }
            }
            cur = self.driver.read();
        }
        cur
    }

    /// Apply the settings of a game. Returns what the driver reports for each of them.
    pub fn start(&mut self, game: &str, sets: &[Row]) -> Result<Vec<Outcome>, String> {
        let now = self.driver.read();
        if now.is_empty() {
            return Err("Le pilote ne donne aucun réglage".into());
        }
        if self.pending() {
            self.keep_user_changes(&now);
        } else {
            self.p.baseline = now.clone();
        }
        self.p.games.retain(|g| g.0 != game);
        self.p.games.push((game.into(), sets.to_vec()));
        self.p.applied.clear();
        if let Err(e) = self.save() {
            // no way back on disk: change nothing
            self.p = Pending::default();
            return Err(format!("Sauvegarde des réglages impossible, rien n'a été changé : {e}"));
        }
        let after = self.settle(now);
        let out = outcomes(self.driver.as_ref(), sets, &after);
        self.p.applied = after;
        let _ = self.save();
        Ok(out)
    }

    /// The game is over: back to the user's settings (or to what the other running games need).
    /// Returns the settings that could not be put back; they are tried again at the next start of the app.
    pub fn stop(&mut self, game: &str) -> Vec<String> {
        if !self.has(game) {
            return vec![];
        }
        self.leave(|g| g != game)
    }

    /// Put everything back (app closing, or settings left by a run that ended badly).
    pub fn restore_all(&mut self) -> Vec<String> {
        if !self.pending() {
            return vec![];
        }
        self.leave(|_| false)
    }

    fn leave(&mut self, keep: impl Fn(&str) -> bool) -> Vec<String> {
        let now = self.driver.read();
        if now.is_empty() {
            return vec!["pilote AMD".into()]; // driver restarting: the file stays for the next start
        }
        self.keep_user_changes(&now);
        self.p.games.retain(|g| keep(&g.0));
        let after = self.settle(now);
        let mut left = vec![];
        if self.p.games.is_empty() {
            for r in self.p.baseline.iter().filter(|r| differs(r, &after)) {
                let l = self.driver.label(&r.0);
                if !left.contains(&l) {
                    left.push(l);
                }
            }
            if left.is_empty() {
                self.p = Pending::default();
            }
        }
        if self.pending() {
            self.p.applied = after;
        }
        let _ = self.save();
        left
    }

    /// Settings in force, as a short text stored with the session ({"frtc.enabled":1,…}); None when unreadable.
    pub fn signature(&self) -> Option<String> {
        signature(&self.driver.read())
    }
}

pub fn signature(rows: &[Row]) -> Option<String> {
    let m: std::collections::BTreeMap<String, i32> = rows
        .iter()
        .filter(|r| !(r.1.starts_with("value") && get(rows, &r.0, "enabled") == Some(0)))
        .map(|r| (format!("{}.{}", r.0, r.1), r.2))
        .collect();
    (!m.is_empty()).then(|| serde_json::to_string(&m).unwrap_or_default())
}

/// File of this version, or of v0.3 ({"game": [previous values]}).
fn parse(s: &str) -> Pending {
    if let Ok(old) = serde_json::from_str::<HashMap<String, Vec<Row>>>(s) {
        let mut p = Pending::default();
        for r in old.values().flatten() {
            put(&mut p.baseline, r);
        }
        return p;
    }
    serde_json::from_str(s).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Behaves like the AMD driver: values only while on, Chill and Anti-Lag exclude each other, no AFMF.
    #[derive(Clone)]
    struct Fake(Arc<Mutex<Vec<Row>>>, Arc<Mutex<Vec<String>>>);
    impl Driver for Fake {
        fn read(&self) -> Vec<Row> {
            self.0.lock().unwrap().clone()
        }
        fn write(&self, id: &str, field: &str, value: i32) -> Result<(), String> {
            let mut s = self.0.lock().unwrap();
            self.1.lock().unwrap().push(format!("{id}.{field}={value}"));
            if get(&s, id, field).is_none() {
                return Err("non pris en charge".into());
            }
            if field == "value" && get(&s, id, "enabled") != Some(1) {
                return Err("désactivé".into());
            }
            if id == "boost" && value == 1 {
                return Err("refusé".into());
            }
            put(&mut s, &(id.into(), field.into(), value));
            if field == "enabled" && value == 1 {
                let other = if id == "chill" { "anti_lag" } else if id == "anti_lag" { "chill" } else { return Ok(()) };
                put(&mut s, &(other.into(), "enabled".into(), 0));
            }
            Ok(())
        }
        fn label(&self, id: &str) -> String {
            id.into()
        }
    }
    fn r(id: &str, f: &str, v: i32) -> Row {
        (id.into(), f.into(), v)
    }
    fn user() -> Vec<Row> {
        vec![r("anti_lag", "enabled", 0), r("chill", "enabled", 1), r("chill", "value", 90), r("boost", "enabled", 0), r("frtc", "enabled", 0), r("frtc", "value", 60), r("vsync", "mode", 1)]
    }
    fn setup(name: &str) -> (Fake, PathBuf) {
        let path = std::env::temp_dir().join(format!("mcc-gfx-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (Fake(Arc::new(Mutex::new(user())), Default::default()), path)
    }
    fn cap() -> Vec<Row> {
        vec![r("anti_lag", "enabled", 1), r("frtc", "enabled", 1), r("frtc", "value", 141)]
    }
    /// The user's settings, except values of features that are off (the driver refuses to write them).
    fn is_user(f: &Fake) -> bool {
        user().iter().all(|x| !differs(x, &f.read()))
    }

    #[test]
    fn applied_checked_then_put_back() {
        let (f, path) = setup("simple");
        let mut e = Engine::new(Box::new(f.clone()), path.clone());
        let mut sets = cap();
        sets.extend([r("boost", "enabled", 1), r("afmf", "enabled", 1)]);
        let o = e.start("a", &sets).unwrap();
        let st = |id: &str| o.iter().find(|x| x.id == id).unwrap().state.clone();
        assert_eq!((st("anti_lag"), st("frtc"), st("boost"), st("afmf")), ("applied".into(), "applied".into(), "refused".into(), "unsupported".into()));
        assert_eq!(get(&f.read(), "frtc", "value"), Some(141));
        assert!(path.exists());
        assert!(e.stop("a").is_empty());
        assert!(is_user(&f) && !path.exists());
        assert_eq!(get(&f.read(), "frtc", "value"), Some(60), "value put back while the limiter is still on");
    }

    #[test]
    fn app_killed_during_the_game() {
        let (f, path) = setup("killed");
        Engine::new(Box::new(f.clone()), path.clone()).start("a", &cap()).unwrap();
        // new run of the app
        let mut e = Engine::new(Box::new(f.clone()), path.clone());
        assert!(e.pending());
        assert!(e.restore_all().is_empty());
        assert!(is_user(&f) && !path.exists());
    }

    #[test]
    fn two_games_whatever_the_order_they_close() {
        for first in ["a", "b"] {
            let (f, path) = setup(&format!("two-{first}"));
            let mut e = Engine::new(Box::new(f.clone()), path);
            e.start("a", &cap()).unwrap();
            e.start("b", &[r("frtc", "enabled", 1), r("frtc", "value", 60)]).unwrap();
            assert_eq!(get(&f.read(), "frtc", "value"), Some(60));
            e.stop(first);
            assert_eq!(get(&f.read(), "frtc", "value"), Some(if first == "a" { 60 } else { 141 }), "the other game keeps its settings");
            e.stop(if first == "a" { "b" } else { "a" });
            assert!(is_user(&f));
        }
    }

    #[test]
    fn a_change_made_by_hand_during_the_game_is_kept() {
        let (f, path) = setup("hand");
        let mut e = Engine::new(Box::new(f.clone()), path);
        e.start("a", &cap()).unwrap();
        put(&mut f.0.lock().unwrap(), &r("vsync", "mode", 3));
        put(&mut f.0.lock().unwrap(), &r("frtc", "value", 100));
        assert!(e.stop("a").is_empty());
        let now = f.read();
        assert_eq!((get(&now, "vsync", "mode"), get(&now, "chill", "enabled"), get(&now, "anti_lag", "enabled")), (Some(3), Some(1), Some(0)));
    }

    #[test]
    fn nothing_is_written_when_nothing_changes() {
        let (f, path) = setup("same");
        let mut e = Engine::new(Box::new(f.clone()), path);
        e.start("a", &[r("anti_lag", "enabled", 0)]).unwrap();
        e.stop("a");
        assert!(f.1.lock().unwrap().is_empty());
    }

    #[test]
    fn file_of_the_previous_version() {
        let (f, path) = setup("old");
        put(&mut f.0.lock().unwrap(), &r("vsync", "mode", 3));
        std::fs::write(&path, r#"{"steam:1":[["vsync","mode",1]]}"#).unwrap();
        let mut e = Engine::new(Box::new(f.clone()), path.clone());
        assert!(e.restore_all().is_empty());
        assert!(is_user(&f) && !path.exists());
    }

    #[test]
    fn signature_ignores_values_of_disabled_features() {
        assert_eq!(signature(&[r("frtc", "enabled", 0), r("frtc", "value", 60), r("vsync", "mode", 1)]).unwrap(), r#"{"frtc.enabled":0,"vsync.mode":1}"#);
        assert_eq!(signature(&[]), None);
    }
}
