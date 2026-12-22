//! Driver settings proposed for a game, each with its reason. Pure rules, no driver call.
//! A setting chosen by the user for this game is never part of a proposal.

use crate::config::AmdSet;
use serde::Serialize;

#[derive(Default, Clone, Debug)]
pub struct Known {
    pub id: String,
    pub supported: bool,
    pub enabled: bool,
    pub min: i32,
    pub max: i32,
}

#[derive(Default, Clone, Debug)]
pub struct Ctx {
    /// "competitive", "solo" or "" (unknown)
    pub kind: String,
    /// refresh rate of the screen the game uses
    pub hz: u32,
    /// average FPS measured without any limiter
    pub fps: Option<f64>,
    pub settings: Vec<Known>,
    /// what the user chose for this game
    pub manual: Vec<AmdSet>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub sets: Vec<AmdSet>,
    pub why: String,
}

const COMPETITIVE: &[&str] = &[
    "valorant", "counterstrike", "leagueoflegends", "dota2", "rocketleague", "fortnite", "overwatch", "apexlegends", "rainbowsix", "aimlab", "thefinals",
    "pubg", "callofdutywarzone", "streetfighter", "tekken", "marvelrivals", "smite", "splitgate", "xdefiant", "teamfortress2", "brawlhalla",
];

/// Type of game guessed from well-known names only; everything else stays unknown.
pub fn guess_kind(name: &str) -> &'static str {
    let n: String = name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if COMPETITIVE.iter().any(|k| n.starts_with(k)) { "competitive" } else { "" }
}

/// Proposal for this card. Brands without a driver module get nothing.
pub fn propose(vendor: &str, c: &Ctx) -> Vec<Choice> {
    match vendor {
        "amd" => amd(c),
        _ => vec![],
    }
}

fn amd(c: &Ctx) -> Vec<Choice> {
    let set = |id: &str, field: &str, value: i32| AmdSet { id: id.into(), field: field.into(), value };
    let mine = |id: &str| c.manual.iter().any(|s| s.id == id);
    let on = |id: &str| match c.manual.iter().find(|s| s.id == id && s.field == "enabled") {
        Some(s) => s.value != 0,
        None => c.settings.iter().any(|s| s.id == id && s.enabled),
    };
    let known = |id: &str| c.settings.iter().find(|s| s.id == id && s.supported);
    let free = |id: &str| known(id).is_some() && !mine(id);
    let mut out: Vec<Choice> = vec![];
    let mut add = |id: &str, sets: Vec<AmdSet>, why: String| out.push(Choice { id: id.into(), sets, why });

    if c.kind == "competitive" {
        // Chill and Anti-Lag exclude each other: a Chill (or Boost) the user chose for this game wins
        let chosen = |id: &str| mine(id) && on(id);
        if free("anti_lag") && !chosen("chill") && !chosen("boost") {
            add("anti_lag", vec![set("anti_lag", "enabled", 1)], "Jeu compétitif : l'image réagit plus vite à la souris ou à la manette.".into());
        }
        for (id, why) in [
            ("afmf", "Jeu compétitif : les images ajoutées par le pilote augmentent le délai de réaction."),
            ("boost", "Jeu compétitif : la résolution ne doit pas baisser quand vous tournez vite."),
            ("chill", "Jeu compétitif : il freine les FPS et ne fonctionne pas avec Anti-Lag."),
        ] {
            if free(id) {
                add(id, vec![set(id, "enabled", 0)], why.into());
            }
        }
    }

    let hz = c.hz as f64;
    if let Some(fps) = c.fps.filter(|_| c.hz >= 50) {
        let afmf_on = on("afmf") && c.kind != "competitive" || (mine("afmf") && on("afmf"));
        let chill_on = mine("chill") && on("chill") || (c.kind != "competitive" && on("chill"));
        if fps > hz * 1.25 && c.kind != "competitive" {
            // how the limiter counts the images added by AFMF is not documented: never both
            if free("frtc") && !afmf_on && !chill_on {
                let k = known("frtc").unwrap();
                let cap = (c.hz as i32 - 3).clamp(k.min.max(1), k.max.max(c.hz as i32));
                add("frtc", vec![set("frtc", "enabled", 1), set("frtc", "value", cap)], format!("{fps:.0} FPS mesurés pour un écran {} Hz : une limite à {cap} donne la même image avec moins de chaleur et de bruit.", c.hz));
            }
        } else if c.kind == "solo" && fps >= 55.0 && fps < hz * 0.6 && free("afmf") && !on("frtc") && !chill_on {
            add("afmf", vec![set("afmf", "enabled", 1)], format!("{fps:.0} FPS mesurés pour un écran {} Hz : le pilote ajoute des images pour plus de fluidité. À couper si l'image a des défauts.", c.hz));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(kind: &str, hz: u32, fps: Option<f64>) -> Ctx {
        let settings = ["anti_lag", "afmf", "boost", "chill", "frtc"].iter().map(|id| Known { id: id.to_string(), supported: true, enabled: false, min: 15, max: 1000 }).collect();
        Ctx { kind: kind.into(), hz, fps, settings, manual: vec![] }
    }
    fn ids(c: &Ctx) -> Vec<(String, i32)> {
        propose("amd", c).into_iter().map(|x| (x.id, x.sets.last().unwrap().value)).collect()
    }
    fn hand(id: &str, v: i32) -> AmdSet {
        AmdSet { id: id.into(), field: "enabled".into(), value: v }
    }

    #[test]
    fn competitive() {
        assert_eq!(ids(&ctx("competitive", 144, Some(400.0))), [("anti_lag".into(), 1), ("afmf".into(), 0), ("boost".into(), 0), ("chill".into(), 0)]);
    }

    #[test]
    fn unknown_game_stays_careful() {
        assert!(ids(&ctx("", 144, None)).is_empty());
        assert!(ids(&ctx("", 144, Some(80.0))).is_empty());
        assert_eq!(ids(&ctx("", 144, Some(295.0))), [("frtc".into(), 141)]);
        assert!(ids(&ctx("", 144, Some(160.0))).is_empty());
    }

    #[test]
    fn solo_far_below_the_screen() {
        assert_eq!(ids(&ctx("solo", 180, Some(70.0))), [("afmf".into(), 1)]);
        assert!(ids(&ctx("solo", 180, Some(35.0))).is_empty(), "too few real images to add others");
    }

    #[test]
    fn choices_of_the_user_are_left_alone() {
        let mut c = ctx("competitive", 144, None);
        c.manual = vec![hand("chill", 1), hand("afmf", 1)];
        assert_eq!(ids(&c), [("boost".into(), 0)], "Chill chosen by hand: no Anti-Lag, no change of Chill or AFMF");
        let mut c = ctx("", 144, Some(295.0));
        c.manual = vec![hand("afmf", 1)];
        assert!(ids(&c).is_empty(), "no limit together with AFMF");
        c.manual = vec![hand("frtc", 0)];
        assert!(ids(&c).is_empty());
    }

    #[test]
    fn unsupported_or_other_brand() {
        let mut c = ctx("competitive", 144, None);
        c.settings.retain(|s| s.id == "anti_lag");
        assert_eq!(ids(&c).len(), 1);
        assert!(propose("nvidia", &c).is_empty());
    }

    #[test]
    fn names() {
        assert_eq!(guess_kind("VALORANT"), "competitive");
        assert_eq!(guess_kind("Counter-Strike 2"), "competitive");
        assert_eq!(guess_kind("Dead by Daylight"), "");
    }
}
