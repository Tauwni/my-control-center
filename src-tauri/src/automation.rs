//! Automation Center: rules fired by game / Remote Play start and stop events.
//! Before a rule changes something it records the previous state, so the matching
//! stop event can restore it (RGB profile, fan profile, power plan, wallpaper,
//! Game Mode, Remote Play process priority).

use crate::config::{Action, Rule};
use crate::logger;
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize, Clone)]
pub struct AutoEvent {
    pub ts: i64,
    pub rule: String,
    pub event: String,
    pub results: Vec<String>,
    pub simulated: bool,
}

#[derive(Default, Clone)]
pub struct Restore {
    pub rgb_profile: Option<String>,
    pub fan_profile: Option<String>,
    pub power_plan: Option<String>,
    pub wallpaper_paused: bool,
    pub wallpaper_file: Option<String>,
    pub game_mode: Option<bool>,
    pub rp_priority: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    GameStart(String),
    GameStop(String),
    RemotePlayStart,
    RemotePlayStop,
}

impl Event {
    pub fn kind(&self) -> &'static str {
        match self {
            Event::GameStart(_) => "game_start",
            Event::GameStop(_) => "game_stop",
            Event::RemotePlayStart => "remoteplay_start",
            Event::RemotePlayStop => "remoteplay_stop",
        }
    }
    fn game(&self) -> &str {
        match self {
            Event::GameStart(g) | Event::GameStop(g) => g,
            _ => "",
        }
    }
    /// The start event a stop event closes.
    fn start_kind(&self) -> Option<&'static str> {
        match self {
            Event::GameStop(_) => Some("game_start"),
            Event::RemotePlayStop => Some("remoteplay_start"),
            _ => None,
        }
    }
}

pub fn rule_matches(rule: &Rule, kind: &str, game: &str) -> bool {
    rule.enabled && rule.trigger.kind == kind && (rule.trigger.game_id.is_empty() || rule.trigger.game_id == game)
}

/// Rules that fire for an event: a game-specific rule wins over the "any game" rules.
pub fn select_rules<'a>(rules: &'a [Rule], kind: &str, game: &str) -> Vec<&'a Rule> {
    let specific: Vec<&Rule> = rules.iter().filter(|r| rule_matches(r, kind, game) && !r.trigger.game_id.is_empty()).collect();
    if !specific.is_empty() {
        return specific;
    }
    rules.iter().filter(|r| rule_matches(r, kind, game)).collect()
}

fn restore_key(rule_id: &str, game: &str) -> String {
    format!("{rule_id}|{game}")
}

pub fn handle(state: &Arc<AppState>, ev: Event) {
    let cfg = state.cfg.lock().unwrap().clone();
    if !cfg.automation.enabled {
        return;
    }
    let game = ev.game().to_string();
    // 1) rules triggered directly by this event
    for rule in select_rules(&cfg.automation.rules, ev.kind(), &game) {
        let (results, restore) = run_actions(state, &rule.actions, true);
        if rule.restore_on_stop && ev.start_kind().is_none() {
            state.restore.lock().unwrap().insert(restore_key(&rule.id, &game), restore);
        }
        log_event(state, rule, &ev, results, cfg.general.simulation_mode);
    }
    // 2) restore what start rules changed
    if let Some(start_kind) = ev.start_kind() {
        for rule in select_rules(&cfg.automation.rules, start_kind, &game) {
            if !rule.restore_on_stop {
                continue;
            }
            let saved = state.restore.lock().unwrap().remove(&restore_key(&rule.id, &game));
            if let Some(r) = saved {
                let results = apply_restore(state, &r);
                log_event(state, rule, &ev, results, cfg.general.simulation_mode);
            }
        }
    }
}

fn log_event(state: &Arc<AppState>, rule: &Rule, ev: &Event, results: Vec<String>, simulated: bool) {
    logger::info("automation", format!("{} [{}] : {}", rule.name, ev.kind(), results.join(" | ")));
    let e = AutoEvent { ts: crate::util::now_ms(), rule: rule.name.clone(), event: ev.kind().into(), results, simulated };
    let mut l = state.auto_log.lock().unwrap();
    l.push_front(e.clone());
    l.truncate(200);
    drop(l);
    state.emit("automation", &e);
}

/// Execute actions; returns per-action results and the state to restore later.
pub fn run_actions(state: &Arc<AppState>, actions: &[Action], record: bool) -> (Vec<String>, Restore) {
    let cfg = state.cfg.lock().unwrap().clone();
    let sim = cfg.general.simulation_mode;
    let mut out = Vec::new();
    let mut rs = Restore::default();
    for a in actions {
        let label = format!("{} {}", a.kind, a.value).trim().to_string();
        if sim {
            out.push(format!("[simulation] {label}"));
            continue;
        }
        let r: Result<String, String> = match a.kind.as_str() {
            "rgb_profile" => {
                if record {
                    rs.rgb_profile = Some(cfg.rgb.active_profile.clone());
                }
                state.apply_rgb_profile(&a.value).map(|_| format!("RGB → {}", a.value))
            }
            "rgb_off" => {
                if record {
                    rs.rgb_profile = Some(cfg.rgb.active_profile.clone());
                }
                state.rgb.off(&[]).map(|_| "RGB éteint".into())
            }
            "fan_profile" => {
                if record {
                    rs.fan_profile = Some(cfg.cooling.active_profile.clone());
                }
                state.apply_fan_profile(&a.value).map(|_| format!("Ventilation → {}", a.value))
            }
            "wallpaper_pause" => {
                if record {
                    rs.wallpaper_paused = true;
                }
                crate::wallpaper::control(&cfg.wallpaper.exe_path, &["pause"]).map(|_| "Wallpaper Engine en pause".into())
            }
            "wallpaper_play" => crate::wallpaper::control(&cfg.wallpaper.exe_path, &["play"]).map(|_| "Wallpaper Engine relancé".into()),
            "wallpaper_open" => {
                if record {
                    rs.wallpaper_file = crate::wallpaper::current_file(&cfg.wallpaper.exe_path);
                }
                crate::wallpaper::open_wallpaper(&cfg.wallpaper.exe_path, &a.value, None).map(|_| "Fond d'écran changé".into())
            }
            "power_plan" => {
                if record {
                    rs.power_plan = crate::winmgr::active_power_plan();
                }
                crate::winmgr::set_power_plan(&a.value).map(|_| "Mode d'alimentation changé".into())
            }
            "amd_profile" => {
                if record {
                    rs.power_plan = rs.power_plan.clone().or_else(crate::winmgr::active_power_plan);
                    rs.game_mode = crate::winmgr::game_mode();
                }
                state.apply_amd_profile(&a.value).map(|r| r.join(", "))
            }
            "rp_profile" => {
                if record {
                    rs.power_plan = rs.power_plan.clone().or_else(crate::winmgr::active_power_plan);
                    rs.game_mode = crate::winmgr::game_mode();
                    rs.rp_priority = true;
                }
                crate::remoteplay::apply_profile(state, &a.value).map(|r| r.join(", "))
            }
            "notify" => {
                state.emit("toast", &a.value);
                Ok(format!("Notification : {}", a.value))
            }
            k => Err(format!("action inconnue {k}")),
        };
        out.push(match r {
            Ok(s) => s,
            Err(e) => format!("{label} : échec ({e})"),
        });
    }
    (out, rs)
}

pub fn apply_restore(state: &Arc<AppState>, r: &Restore) -> Vec<String> {
    let cfg = state.cfg.lock().unwrap().clone();
    if cfg.general.simulation_mode {
        return vec!["[simulation] restauration".into()];
    }
    let mut out = Vec::new();
    let mut push = |label: &str, res: Result<(), String>| {
        out.push(match res {
            Ok(_) => format!("{label} restauré"),
            Err(e) => format!("{label} : échec de restauration ({e})"),
        })
    };
    if let Some(p) = &r.rgb_profile {
        if p.is_empty() {
            state.rgb.stop_effect();
            push("RGB (effet arrêté)", Ok(()));
        } else {
            push("Profil RGB", state.apply_rgb_profile(p).map(|_| ()));
        }
    }
    if let Some(p) = r.fan_profile.as_ref().filter(|p| !p.is_empty()) {
        push("Profil de ventilation", state.apply_fan_profile(p));
    }
    if let Some(g) = &r.power_plan {
        push("Mode d'alimentation", crate::winmgr::set_power_plan(g));
    }
    if let Some(gm) = r.game_mode {
        push("Mode Jeu Windows", crate::winmgr::set_game_mode(gm));
    }
    if r.wallpaper_paused {
        push("Wallpaper Engine", crate::wallpaper::control(&cfg.wallpaper.exe_path, &["play"]));
    }
    if let Some(f) = &r.wallpaper_file {
        push("Fond d'écran", crate::wallpaper::open_wallpaper(&cfg.wallpaper.exe_path, f, None));
    }
    if r.rp_priority && crate::playstation::rp_pid().is_some() {
        push("Priorité Remote Play", crate::playstation::set_priority(false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Trigger;
    fn rule(id: &str, kind: &str, game: &str) -> Rule {
        Rule { id: id.into(), name: id.into(), enabled: true, trigger: Trigger { kind: kind.into(), game_id: game.into() }, actions: vec![], restore_on_stop: true }
    }
    #[test]
    fn specific_rule_wins() {
        let rules = vec![rule("any", "game_start", ""), rule("spec", "game_start", "steam:1")];
        let s = select_rules(&rules, "game_start", "steam:1");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].id, "spec");
        let s2 = select_rules(&rules, "game_start", "steam:2");
        assert_eq!(s2[0].id, "any");
        assert!(select_rules(&rules, "remoteplay_start", "").is_empty());
    }
    #[test]
    fn disabled_rule_ignored() {
        let mut r = rule("x", "game_start", "");
        r.enabled = false;
        assert!(select_rules(&[r], "game_start", "a").is_empty());
    }
    #[test]
    fn stop_maps_to_start() {
        assert_eq!(Event::GameStop("a".into()).start_kind(), Some("game_start"));
        assert_eq!(Event::RemotePlayStop.start_kind(), Some("remoteplay_start"));
        assert_eq!(Event::GameStart("a".into()).start_kind(), None);
    }
}
