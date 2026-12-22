//! Crash analysis from the Windows event logs (read-only):
//! - Application 1000 "Application Error" (faulting module, exception code)
//! - Application 1002 "Application Hang"
//! - Application 1001 "Windows Error Reporting" LiveKernelEvent 141/117/1a8 (GPU hang detected by Windows)
//! - System 4101 "Display": the graphics driver stopped responding and was reset (TDR)
//! Suggestions combine the crash type with what was measured during the session.

use crate::games::Game;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default)]
pub struct CrashEvent {
    pub ts: i64,
    /// app_crash | app_hang | gpu_reset | gpu_hang
    pub kind: String,
    pub app: String,
    pub module: String,
    pub code: String,
    pub detail: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct CrashInfo {
    pub ts: i64,
    pub summary: String,
    pub events: Vec<CrashEvent>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Suggestion {
    pub title: String,
    pub why: String,
    /// amd (apply `amd` settings) | shader_cache | open_adrenalin | info
    pub action: String,
    pub amd: Vec<crate::config::AmdSet>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Analysis {
    pub crashes: Vec<CrashInfo>,
    /// Graphics driver resets on the PC that could not be tied to this game (it was not tracked then)
    pub pc_gpu_resets: Vec<CrashInfo>,
    pub diagnosis: String,
    pub suggestions: Vec<Suggestion>,
}

fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.format("%Y-%m-%dT%H:%M:%S.000Z").to_string()).unwrap_or_default()
}

fn parse_ts(s: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(s).map(|d| d.timestamp_millis()).unwrap_or(0)
}

/// Split wevtutil XML output into (event id, provider, time ms, data[]).
pub fn parse_events(xml: &str) -> Vec<(u32, String, i64, Vec<String>)> {
    let mut out = vec![];
    for ev in xml.split("<Event ").skip(1) {
        let id = ev.split("<EventID").nth(1).and_then(|s| s.split('>').nth(1)).and_then(|s| s.split('<').next()).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let provider = ev.split("<Provider Name='").nth(1).and_then(|s| s.split('\'').next()).unwrap_or("").to_string();
        let ts = ev.split("SystemTime='").nth(1).and_then(|s| s.split('\'').next()).map(parse_ts).unwrap_or(0);
        let mut data = vec![];
        let mut rest = ev;
        while let Some(i) = rest.find("<Data") {
            rest = &rest[i + 5..];
            if rest.starts_with("/>") || rest.starts_with(" />") {
                data.push(String::new());
                continue;
            }
            let Some(gt) = rest.find('>') else { break };
            rest = &rest[gt + 1..];
            let end = rest.find("</Data>").unwrap_or(0);
            data.push(rest[..end].trim().replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">"));
            rest = &rest[end..];
        }
        out.push((id, provider, ts, data));
    }
    out
}

fn query(log: &str, ids: &[u32], from: i64, to: i64) -> String {
    let cond = ids.iter().map(|i| format!("EventID={i}")).collect::<Vec<_>>().join(" or ");
    let q = format!("/q:*[System[({cond}) and TimeCreated[@SystemTime>='{}' and @SystemTime<='{}']]]", iso(from), iso(to));
    crate::util::run_hidden("wevtutil.exe", &["qe", log, &q, "/f:xml", "/rd:true", "/c:200"]).unwrap_or_default()
}

/// All crash-related events between two times; app events are kept only for this game's executables.
pub fn events(exe_hints: &[String], from: i64, to: i64) -> Vec<CrashEvent> {
    let mut out = vec![];
    let hints: Vec<String> = exe_hints.iter().map(|h| h.to_lowercase()).collect();
    let is_game = |app: &str| {
        let a = app.to_lowercase();
        !hints.is_empty() && hints.iter().any(|h| a == *h || a.trim_end_matches(".exe") == h.trim_end_matches(".exe"))
    };
    for (id, provider, ts, d) in parse_events(&query("Application", &[1000, 1001, 1002], from, to)) {
        let g = |i: usize| d.get(i).cloned().unwrap_or_default();
        match id {
            1000 if provider == "Application Error" && is_game(&g(0)) => out.push(CrashEvent { ts, kind: "app_crash".into(), app: g(0), module: g(3), code: g(6), detail: g(11) }),
            1002 if is_game(&g(0)) => out.push(CrashEvent { ts, kind: "app_hang".into(), app: g(0), ..Default::default() }),
            1001 if g(2) == "LiveKernelEvent" && ["141", "117", "1a8", "1a1"].contains(&g(5).to_lowercase().as_str()) => {
                out.push(CrashEvent { ts, kind: "gpu_hang".into(), code: g(5), detail: "Windows a détecté un blocage du GPU".into(), ..Default::default() })
            }
            _ => {}
        }
    }
    for (_, provider, ts, d) in parse_events(&query("System", &[4101], from, to)) {
        if provider == "Display" {
            out.push(CrashEvent { ts, kind: "gpu_reset".into(), module: d.first().cloned().unwrap_or_default(), detail: "Le pilote graphique a cessé de répondre et a été réinitialisé".into(), ..Default::default() });
        }
    }
    out.sort_by_key(|e| e.ts);
    out.dedup_by(|a, b| a.kind == b.kind && a.code == b.code && (a.ts - b.ts).abs() < 3000);
    out
}

fn summary(evs: &[CrashEvent]) -> String {
    if let Some(e) = evs.iter().find(|e| e.kind == "app_crash") {
        let m = if e.module.is_empty() || e.module == "unknown" { "module inconnu".into() } else { e.module.clone() };
        let gpu = if evs.iter().any(|e| e.kind == "gpu_reset" || e.kind == "gpu_hang") { " après un plantage du pilote graphique" } else { "" };
        return format!("{} s'est arrêté ({m}, code {}){gpu}", e.app, e.code);
    }
    if evs.iter().any(|e| e.kind == "gpu_reset" || e.kind == "gpu_hang") {
        return "le pilote graphique a planté et a été relancé par Windows (TDR)".into();
    }
    if evs.iter().any(|e| e.kind == "app_hang") {
        return "le jeu a cessé de répondre".into();
    }
    String::new()
}

/// The crash that ended a session (if any): looks from the start of the session to 10 s after its end,
/// keeping only events in the last minutes before the end.
pub fn find_crash(g: &Game, start: i64, end: i64) -> Option<CrashInfo> {
    let evs: Vec<CrashEvent> = events(&g.exe_hints, start.max(end - 180_000), end + 10_000);
    let s = summary(&evs);
    if evs.is_empty() || s.is_empty() {
        return None;
    }
    Some(CrashInfo { ts: evs.last().map(|e| e.ts).unwrap_or(end), summary: s, events: evs })
}

/// Group events of the last `days` days into crashes (events less than 2 min apart = same crash).
/// Every graphics driver reset on the PC in the last `days` days, grouped (not tied to a game).
pub fn pc_gpu_resets(days: i64) -> Vec<CrashInfo> {
    let g = Game::default();
    let now = crate::util::now_ms();
    let evs = events(&g.exe_hints, now - days * 86_400_000, now);
    group(evs)
}

fn group(evs: Vec<CrashEvent>) -> Vec<CrashInfo> {
    let mut groups: Vec<Vec<CrashEvent>> = vec![];
    for e in evs {
        match groups.last_mut() {
            Some(gr) if e.ts - gr.last().map(|x| x.ts).unwrap_or(0) < 120_000 => gr.push(e),
            _ => groups.push(vec![e]),
        }
    }
    let mut out: Vec<CrashInfo> = groups
        .into_iter()
        .filter_map(|gr| {
            let s = summary(&gr);
            (!s.is_empty()).then(|| CrashInfo { ts: gr.last().map(|e| e.ts).unwrap_or(0), summary: s, events: gr })
        })
        .collect();
    out.reverse();
    out
}

/// Graphics driver resets concern the whole PC: they are counted for this game only when they
/// happened while it was running (`windows` = its play sessions, start/end in ms).
pub fn recent(g: &Game, days: i64, windows: &[(i64, i64)]) -> Vec<CrashInfo> {
    let now = crate::util::now_ms();
    let evs: Vec<CrashEvent> = events(&g.exe_hints, now - days * 86_400_000, now)
        .into_iter()
        .filter(|e| e.kind.starts_with("app_") || windows.iter().any(|(a, b)| e.ts >= a - 10_000 && e.ts <= b + 60_000))
        .collect();
    group(evs)
}

pub struct Measured {
    pub max_vram_pct: Option<f64>,
    pub max_hotspot: Option<f64>,
    pub max_gpu_temp: Option<f64>,
}

fn amd(id: &str, field: &str, value: i32) -> crate::config::AmdSet {
    crate::config::AmdSet { id: id.into(), field: field.into(), value }
}

/// Turn crashes + measurements + current AMD settings into plain-language advice.
/// `vendor` = "amd", "nvidia" or anything else (suggestions then stay generic).
pub fn analyse(crashes: Vec<CrashInfo>, m: &Measured, amd_now: &[crate::adlx::Setting], overlay_hooked: bool, vendor: &str) -> Analysis {
    let is_amd = vendor == "amd";
    let is_nv = vendor == "nvidia";
    let drv_name = if is_amd { "AMD" } else if is_nv { "NVIDIA" } else { "graphique" };
    let all: Vec<&CrashEvent> = crashes.iter().flat_map(|c| c.events.iter()).collect();
    let gpu = all.iter().any(|e| e.kind == "gpu_reset" || e.kind == "gpu_hang");
    let driver_module = all.iter().any(|e| {
        let m = e.module.to_lowercase();
        m.starts_with("amd") || m.starts_with("atiu") || m.starts_with("atidx") || m.starts_with("nvwgf") || m.starts_with("nvd3d") || m.starts_with("nvlddmkm") || m.contains("d3d12") || m.contains("dxgi")
    });
    let mem = all.iter().any(|e| e.code.eq_ignore_ascii_case("c0000005"));
    let on = |id: &str| amd_now.iter().any(|s| s.id == id && s.supported && s.enabled);
    let mut sug = vec![];
    let diagnosis = if crashes.is_empty() {
        "Aucun crash de ce jeu dans les journaux Windows sur la période.".to_string()
    } else if gpu || driver_module {
        format!("{} crash(s) liés à la carte graphique : le pilote {drv_name} a été réinitialisé par Windows (« TDR »). C'est typique de réglages trop lourds (Ultra, ray tracing), d'une VRAM pleine ou d'une option du pilote instable sur ce jeu.", crashes.len())
    } else if mem {
        format!("{} crash(s) du jeu lui-même (accès mémoire invalide). Souvent : un overlay injecté, des fichiers de jeu abîmés ou une mémoire instable.", crashes.len())
    } else {
        format!("{} arrêt(s) anormal(aux) du jeu.", crashes.len())
    };
    if crashes.is_empty() {
        return Analysis { crashes, diagnosis, suggestions: sug, ..Default::default() };
    }
    if let Some(v) = m.max_vram_pct.filter(|v| *v >= 90.0) {
        sug.push(Suggestion {
            title: "Baisser la qualité des textures".into(),
            why: format!("La mémoire de la carte graphique a atteint {v:.0} % pendant la partie : quand elle est pleine, le jeu saccade puis peut planter. Passez Textures de Ultra à Élevé dans le jeu."),
            action: "info".into(),
            ..Default::default()
        });
    }
    if gpu || driver_module {
        if on("afmf") {
            sug.push(Suggestion { title: "Désactiver AMD Fluid Motion Frames".into(), why: "La génération d'images du pilote ajoute une couche au rendu ; c'est une cause fréquente de plantages du pilote.".into(), action: "amd".into(), amd: vec![amd("afmf", "enabled", 0)] });
        }
        if on("rsr") {
            sug.push(Suggestion { title: "Désactiver Radeon Super Resolution".into(), why: "RSR change la résolution du jeu en plein écran ; à couper pour isoler la cause.".into(), action: "amd".into(), amd: vec![amd("rsr", "enabled", 0)] });
        }
        if on("boost") {
            sug.push(Suggestion { title: "Désactiver Radeon Boost".into(), why: "Boost change la résolution pendant les mouvements, ce qui peut déstabiliser certains jeux.".into(), action: "amd".into(), amd: vec![amd("boost", "enabled", 0)] });
        }
        if on("anti_lag") {
            sug.push(Suggestion { title: "Désactiver Anti-Lag".into(), why: "Anti-Lag modifie la file d'images du jeu ; certains jeux le supportent mal.".into(), action: "amd".into(), amd: vec![amd("anti_lag", "enabled", 0)] });
        }
        if is_nv {
            sug.push(Suggestion { title: "Couper la génération d'images (DLSS Frame Generation)".into(), why: "La génération d'images ajoute une couche au rendu : à désactiver dans les options graphiques du jeu pour isoler la cause.".into(), action: "info".into(), ..Default::default() });
            sug.push(Suggestion { title: "Limiter les FPS".into(), why: "Plafonner à 60 FPS (NVIDIA App > Graphismes > Limiteur d'images par seconde, ou dans le jeu) soulage la carte et évite les pics qui font planter le pilote.".into(), action: "open_nvidia".into(), ..Default::default() });
        }
        if is_amd {
        sug.push(Suggestion {
            title: "Limiter les FPS (Frame Rate Target Control)".into(),
            why: "Plafonner à 60 FPS soulage la carte et évite les pics de charge qui font planter le pilote. Vous pourrez remonter ensuite.".into(),
            action: "amd".into(),
            amd: vec![amd("frtc", "enabled", 1), amd("frtc", "value", 60)],
        });
        }
        sug.push(Suggestion {
            title: "Passer le jeu de Ultra à Élevé (et couper le ray tracing)".into(),
            why: "Les préréglages Ultra et le ray tracing sont les plus gourmands en mémoire vidéo et en puissance : c'est le premier réglage à baisser quand le pilote plante.".into(),
            action: "info".into(),
            ..Default::default()
        });
        if is_amd {
        sug.push(Suggestion { title: "Vider le cache de shaders AMD".into(), why: "Un cache abîmé après une mise à jour du jeu ou du pilote provoque des plantages ; il se reconstruit au prochain lancement (premier chargement plus long).".into(), action: "shader_cache".into(), ..Default::default() });
        } else {
            sug.push(Suggestion { title: "Vider le cache de shaders".into(), why: "Un cache abîmé après une mise à jour du jeu ou du pilote provoque des plantages. Disque > Nettoyage > caches DirectX / NVIDIA ; il se reconstruit au prochain lancement.".into(), action: "info".into(), ..Default::default() });
        }
    }
    if let Some(t) = m.max_hotspot.filter(|t| *t >= 100.0) {
        sug.push(Suggestion { title: "Mieux refroidir la carte graphique".into(), why: format!("Le point chaud du GPU est monté à {t:.0} °C : une courbe de ventilateur plus forte (page Ventilation) ou un boîtier mieux ventilé aidera."), action: "info".into(), ..Default::default() });
    } else if let Some(t) = m.max_gpu_temp.filter(|t| *t >= 85.0) {
        sug.push(Suggestion { title: "Mieux refroidir la carte graphique".into(), why: format!("La carte a atteint {t:.0} °C pendant la partie."), action: "info".into(), ..Default::default() });
    }
    if overlay_hooked || mem {
        let (title, why, action) = if is_amd {
            ("Couper l'overlay AMD et les autres overlays", "Les overlays (AMD Software, Discord, Overwolf…) s'injectent dans le jeu. Dans AMD Software : Paramètres > Préférences > Overlay en jeu = désactivé, et Enregistrement & diffusion désactivé.", "open_adrenalin")
        } else if is_nv {
            ("Couper l'overlay NVIDIA et les autres overlays", "Les overlays (NVIDIA App, Discord, Overwolf…) s'injectent dans le jeu. Dans NVIDIA App : Paramètres > Fonctionnalités > Overlay NVIDIA = désactivé.", "open_nvidia")
        } else {
            ("Couper les overlays", "Les overlays (Discord, Steam, Overwolf, enregistreurs…) s'injectent dans le jeu : désactivez-les pour tester.", "info")
        };
        sug.push(Suggestion { title: title.into(), why: why.into(), action: action.into(), ..Default::default() });
    }
    if mem && !gpu {
        sug.push(Suggestion { title: "Vérifier les fichiers du jeu".into(), why: "Depuis le lanceur (Steam : Propriétés > Fichiers installés > Vérifier ; Xbox : Gérer > Fichiers > Vérifier et réparer).".into(), action: "info".into(), ..Default::default() });
    }
    if is_amd {
        sug.push(Suggestion { title: "Mettre à jour le pilote AMD".into(), why: "Les nouveaux pilotes corrigent souvent des plantages sur les jeux récents (AMD Software > Pilote et logiciel).".into(), action: "open_adrenalin".into(), ..Default::default() });
    } else if is_nv {
        sug.push(Suggestion { title: "Mettre à jour le pilote NVIDIA".into(), why: "Les nouveaux pilotes Game Ready corrigent souvent des plantages sur les jeux récents (NVIDIA App > Pilotes).".into(), action: "open_nvidia".into(), ..Default::default() });
    } else {
        sug.push(Suggestion { title: "Mettre à jour le pilote graphique".into(), why: "Les nouveaux pilotes corrigent souvent des plantages sur les jeux récents (site du fabricant de la carte graphique).".into(), action: "info".into(), ..Default::default() });
    }
    Analysis { crashes, diagnosis, suggestions: sug, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_wevtutil_xml() {
        let x = "<Event xmlns='x'><System><Provider Name='Application Error'/><EventID Qualifiers='0'>1000</EventID><TimeCreated SystemTime='2026-12-20T15:07:56.3117363Z'/></System><EventData><Data>RemotePlay.exe</Data><Data>9.5</Data><Data>6b</Data><Data>unknown</Data><Data>0.0.0.0</Data><Data>0</Data><Data>c0000005</Data><Data/></EventData></Event>";
        let e = parse_events(x);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].0, 1000);
        assert_eq!(e[0].1, "Application Error");
        assert_eq!(e[0].3[0], "RemotePlay.exe");
        assert_eq!(e[0].3[6], "c0000005");
        assert_eq!(e[0].3.len(), 8);
        assert!(e[0].2 > 0);
    }
    #[test]
    fn gpu_crash_suggestions() {
        let c = CrashInfo { ts: 1, summary: "x".into(), events: vec![CrashEvent { kind: "gpu_reset".into(), ..Default::default() }] };
        let s = vec![crate::adlx::Setting { id: "afmf".into(), supported: true, enabled: true, ..Default::default() }];
        let a = analyse(vec![c], &Measured { max_vram_pct: Some(97.0), max_hotspot: None, max_gpu_temp: None }, &s, false, "amd");
        assert!(a.suggestions.iter().any(|x| x.amd.iter().any(|m| m.id == "afmf" && m.value == 0)));
        assert!(a.suggestions.iter().any(|x| x.title.contains("textures")));
        assert!(a.diagnosis.contains("TDR"));
    }
}
