//! Persistent JSON configuration (%APPDATA%\MyControlCenter\config.json).
//! Every field has a default so older / partial files always load.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub general: General,
    pub appearance: Appearance,
    pub hardware: HardwareCfg,
    pub stats: StatsCfg,
    pub power: PowerCfg,
    pub rgb: RgbCfg,
    pub cooling: CoolingCfg,
    pub games: GamesCfg,
    pub amd: AmdCfg,
    pub wallpaper: WallpaperCfg,
    pub automation: AutomationCfg,
    pub remote_play: RemotePlayCfg,
    pub notifications: NotificationsCfg,
    pub discord: DiscordCfg,
    pub steam: SteamCfg,
    pub dashboard_shortcuts: Vec<Shortcut>,
    pub overlay: OverlayCfg,
    pub input_overlay: InputOverlayCfg,
    /// themes made by the user (or imported from a file)
    pub overlay_themes: Vec<SavedTheme>,
}

/// A personal overlay theme: the style settings of one overlay.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SavedTheme {
    pub id: String,
    pub name: String,
    /// "stats" or "input"
    pub kind: String,
    pub author: String,
    pub created: i64,
    pub data: serde_json::Value,
}

/// In-game statistics overlay (native window, no injection into games).
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayCfg {
    pub enabled: bool,
    /// show only while a tracked game (or PS Remote Play) is running
    pub only_in_game: bool,
    /// top_left, top_right, bottom_left, bottom_right, top_center
    pub position: String,
    pub offset_x: i32,
    pub offset_y: i32,
    /// text colour "#RRGGBB"
    pub color: String,
    /// colour for the labels
    pub label_color: String,
    pub background: bool,
    /// 20..100
    pub opacity: u8,
    pub font_size: i32,
    /// "horizontal" (one line) or "vertical"
    pub layout: String,
    /// fps, frametime, cpu_load, cpu_temp, gpu_load, gpu_temp, gpu_hotspot, gpu_power, vram, ram, clock
    pub items: Vec<String>,
    /// colour values that pass a threshold (temperatures, load)
    pub alert_colors: bool,
    /// font family: "Segoe UI", "Bahnschrift", "Consolas", "Arial Black"…
    pub font: String,
    /// animated rainbow: off, labels, all
    pub rgb_mode: String,
    /// coloured frame around the background
    pub border: bool,
    /// preset chosen in the theme gallery ("custom" once edited)
    pub theme: String,
    pub bg_color: String,
    /// empty = label colour
    pub border_color: String,
    pub border_width: u32,
    pub radius: u32,
    pub padding: u32,
    /// line height in % of the font height
    pub line_spacing: u32,
    pub show_labels: bool,
    /// dark outline around the text when there is no background
    pub text_outline: bool,
    pub warm_color: String,
    pub hot_color: String,
    /// own names for the lines: FPS, GPU, CPU, VRAM, RAM, Hotspot, Heure
    pub labels: std::collections::HashMap<String, String>,
}
impl Default for OverlayCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            only_in_game: true,
            position: "top_left".into(),
            offset_x: 12,
            offset_y: 12,
            color: "#FFFFFF".into(),
            label_color: "#FF3B5C".into(),
            background: true,
            opacity: 85,
            font_size: 15,
            layout: "vertical".into(),
            items: ["fps", "gpu_load", "gpu_temp", "cpu_load", "cpu_temp", "vram"].iter().map(|s| s.to_string()).collect(),
            alert_colors: true,
            font: "Segoe UI".into(),
            rgb_mode: "off".into(),
            border: false,
            theme: "gaming".into(),
            bg_color: "#111721".into(),
            border_color: String::new(),
            border_width: 2,
            radius: 10,
            padding: 8,
            line_spacing: 100,
            show_labels: true,
            text_outline: true,
            warm_color: "#F59E0B".into(),
            hot_color: "#EF4444".into(),
            labels: Default::default(),
        }
    }
}

/// Keyboard / mouse display for streams and tutorials.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InputOverlayCfg {
    pub enabled: bool,
    /// movement (ZQSD/WASD cluster), 60, tkl, full
    pub layout: String,
    /// physical format: iso (Europe, extra key left of Z) or ansi (US)
    pub iso: bool,
    pub show_keyboard: bool,
    pub show_mouse: bool,
    pub position: String,
    pub offset_x: i32,
    pub offset_y: i32,
    /// 50..200 %
    pub scale: u32,
    pub key_color: String,
    pub pressed_color: String,
    pub text_color: String,
    pub opacity: u8,
    /// animated rainbow: off, pressed (pressed keys), wave (whole keyboard)
    pub rgb_mode: String,
    /// keys drawn as outlines, filled only when pressed
    pub outline: bool,
    /// glow that fades after a key is released (0 = none)
    pub fade_ms: u32,
    pub rounded: bool,
    pub font: String,
    pub theme: String,
    /// space between keys, % of a key
    pub key_gap: u32,
    pub show_labels: bool,
    /// text size, % of the default
    pub text_scale: u32,
    /// border drawn on every key (empty = none)
    pub border_color: String,
    /// mouse body colour (empty = key colour)
    pub mouse_color: String,
}
impl Default for InputOverlayCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            layout: "movement".into(),
            iso: true,
            show_keyboard: true,
            show_mouse: true,
            position: "bottom_left".into(),
            offset_x: 20,
            offset_y: 20,
            scale: 100,
            key_color: "#1E2230".into(),
            pressed_color: "#FF3B5C".into(),
            text_color: "#FFFFFF".into(),
            opacity: 85,
            rgb_mode: "off".into(),
            outline: false,
            fade_ms: 0,
            rounded: true,
            font: "Segoe UI".into(),
            theme: "dark".into(),
            key_gap: 6,
            show_labels: true,
            text_scale: 100,
            border_color: String::new(),
            mouse_color: String::new(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            general: General::default(),
            appearance: Appearance::default(),
            hardware: HardwareCfg::default(),
            stats: StatsCfg::default(),
            power: PowerCfg::default(),
            rgb: RgbCfg::default(),
            cooling: CoolingCfg::default(),
            games: GamesCfg::default(),
            amd: AmdCfg::default(),
            wallpaper: WallpaperCfg::default(),
            automation: AutomationCfg::default(),
            remote_play: RemotePlayCfg::default(),
            notifications: NotificationsCfg::default(),
            discord: DiscordCfg::default(),
            steam: SteamCfg::default(),
            overlay: OverlayCfg::default(),
            input_overlay: InputOverlayCfg::default(),
            overlay_themes: vec![],
            dashboard_shortcuts: vec![
                Shortcut { label: "Gestionnaire des tâches".into(), target: "taskmgr.exe".into() },
                Shortcut { label: "Paramètres d'affichage".into(), target: "ms-settings:display".into() },
                Shortcut { label: "Son".into(), target: "ms-settings:sound".into() },
            ],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// When true, every action that changes the system is only logged.
    pub simulation_mode: bool,
    pub start_with_windows: bool,
    pub minimize_to_tray: bool,
    /// First-run component setup shown and closed by the user.
    pub setup_done: bool,
    /// "auto" (language of Windows), "fr", "en", "de" or "es"
    pub language: String,
    /// install new versions by itself, when nothing is running
    pub auto_update: bool,
}
impl Default for General {
    fn default() -> Self {
        Self { simulation_mode: false, start_with_windows: false, minimize_to_tray: false, setup_done: false, language: "auto".into(), auto_update: true }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    pub primary: String,
    pub secondary: String,
    pub background: String,
    pub transparency: f32,
    pub scale: f32,
    pub animations: bool,
    pub density: String,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            primary: "#ff3b5c".into(),
            secondary: "#7c5cff".into(),
            background: "#0b0d12".into(),
            transparency: 0.85,
            scale: 1.0,
            animations: true,
            density: "comfortable".into(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HardwareCfg {
    pub poll_ms: u64,
    pub lhm_url: String,
    pub lhm_path: String,
    pub cpu_temp_alert: f64,
    pub gpu_temp_alert: f64,
    pub latency_host: String,
    /// Keep LibreHardwareMonitor running in the background (scheduled task, started at logon).
    pub lhm_background: bool,
}
impl Default for HardwareCfg {
    fn default() -> Self {
        Self {
            poll_ms: 1000,
            lhm_url: "http://127.0.0.1:8085/data.json".into(),
            lhm_path: String::new(),
            cpu_temp_alert: 85.0,
            gpu_temp_alert: 90.0,
            latency_host: String::new(),
            lhm_background: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StatsCfg {
    pub enabled: bool,
    pub sample_interval_s: u64,
    pub retention_days: u32,
}
impl Default for StatsCfg {
    fn default() -> Self {
        Self { enabled: true, sample_interval_s: 10, retention_days: 90 }
    }
}

/// A time range of the day, "HH:MM" (may cross midnight).
#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub struct HourRange {
    pub from: String,
    pub to: String,
}

/// Electricity: what the sensors cannot see, and the price of a kWh.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerCfg {
    /// motherboard, RAM, disks, fans (estimate, W)
    pub base_w: f64,
    /// efficiency of the power supply (estimate, %)
    pub psu_efficiency: f64,
    /// "base" (one price) or "hphc" (peak / off-peak)
    pub option: String,
    /// euros per kWh, taxes included
    pub price_base: f64,
    pub price_peak: f64,
    pub price_off_peak: f64,
    pub off_peak: Vec<HourRange>,
    /// date of these prices, "YYYY-MM-DD"
    pub price_date: String,
}
impl Default for PowerCfg {
    fn default() -> Self {
        Self {
            base_w: 45.0,
            psu_efficiency: 88.0,
            option: "base".into(),
            price_base: 0.2001,
            price_peak: 0.2142,
            price_off_peak: 0.1589,
            off_peak: vec![HourRange { from: "22:00".into(), to: "06:00".into() }],
            price_date: "2026-12-01".into(),
        }
    }
}

/// One saved RGB state, applied to every device or to listed devices.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RgbProfile {
    pub name: String,
    /// "static" | "hardware" | "software" | "off" | "openrgb"
    pub kind: String,
    /// static color / effect colors, "#rrggbb"
    pub colors: Vec<String>,
    /// software effect name (breathing, rainbow, wave, cycle) or hardware mode name
    pub effect: String,
    pub speed: u32,
    pub brightness: u32,
    /// Empty = all devices. Otherwise device names.
    pub devices: Vec<String>,
    /// For kind == "openrgb": name of an OpenRGB .orp profile.
    pub openrgb_profile: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RgbCfg {
    pub host: String,
    pub port: u16,
    pub openrgb_path: String,
    pub profiles: Vec<RgbProfile>,
    pub active_profile: String,
    /// Other RGB software that MY CONTROL CENTER may stop (user's choice).
    pub software: RgbSoftwareCfg,
}

/// What was stopped, so it can be restarted later (even after an app restart).
#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub struct StoppedSoftware {
    pub id: String,
    /// Windows services that were running and were stopped.
    pub services: Vec<String>,
    /// Command lines to relaunch in the user session (from the Windows "Run" startup entries).
    pub relaunch: Vec<String>,
    pub ts: i64,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct RgbSoftwareCfg {
    /// Vendor ids chosen by the user (see rgbsoft::VENDORS).
    pub selected: Vec<String>,
    /// Stop the selected software automatically before applying a color / effect / profile.
    pub stop_before_apply: bool,
    /// Relaunch what was stopped when MY CONTROL CENTER closes.
    pub restart_on_exit: bool,
    /// Runtime state owned by the backend.
    pub stopped: Vec<StoppedSoftware>,
}
impl Default for RgbSoftwareCfg {
    fn default() -> Self {
        Self { selected: vec![], stop_before_apply: false, restart_on_exit: true, stopped: vec![] }
    }
}

impl Default for RgbCfg {
    fn default() -> Self {
        let p = |name: &str, kind: &str, colors: &[&str], effect: &str, speed: u32, br: u32| RgbProfile {
            name: name.into(),
            kind: kind.into(),
            colors: colors.iter().map(|s| s.to_string()).collect(),
            effect: effect.into(),
            speed,
            brightness: br,
            devices: vec![],
            openrgb_profile: String::new(),
        };
        Self {
            host: "127.0.0.1".into(),
            port: 6742,
            openrgb_path: r"C:\Program Files\OpenRGB\OpenRGB.exe".into(),
            profiles: vec![
                p("Desktop", "static", &["#7c5cff"], "", 50, 100),
                p("Gaming", "software", &["#ff3b5c", "#7c5cff"], "wave", 60, 100),
                p("Night", "static", &["#200010"], "", 50, 25),
                p("Performance", "software", &["#ff0000"], "breathing", 70, 100),
                p("PlayStation Remote Play", "software", &["#0070d1", "#ffffff"], "breathing", 40, 100),
            ],
            active_profile: String::new(),
            software: RgbSoftwareCfg::default(),
        }
    }
}

/// A fan profile = a FanControl configuration file to switch to.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FanProfile {
    pub name: String,
    /// Absolute path of the FanControl .json configuration.
    pub config_file: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CoolingCfg {
    pub fancontrol_path: String,
    pub profiles: Vec<FanProfile>,
    pub active_profile: String,
    /// Configuration used by "restaurer la configuration sûre".
    pub safe_config: String,
}
impl Default for CoolingCfg {
    fn default() -> Self {
        Self {
            fancontrol_path: r"C:\Program Files (x86)\FanControl\FanControl.exe".into(),
            profiles: vec![],
            active_profile: String::new(),
            safe_config: String::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ManualGame {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub args: String,
    pub cover: String,
    pub category: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GamesCfg {
    pub manual: Vec<ManualGame>,
    pub favorites: Vec<String>,
    pub hidden: Vec<String>,
    /// game id -> category label
    pub categories: std::collections::HashMap<String, String>,
    /// game id -> AMD settings applied while the game runs (restored when it closes)
    pub amd: std::collections::HashMap<String, Vec<AmdSet>>,
    /// proposed driver settings: "off", "suggest" (shown only) or "auto" (applied while the game runs)
    pub profile_mode: String,
    /// game id -> "competitive", "solo" or "" (told by the user; missing = guessed from the name)
    pub kinds: std::collections::HashMap<String, String>,
}
impl Default for GamesCfg {
    fn default() -> Self {
        Self {
            manual: vec![],
            favorites: vec![],
            hidden: vec![],
            categories: Default::default(),
            amd: Default::default(),
            profile_mode: "suggest".into(),
            kinds: Default::default(),
        }
    }
}

/// One AMD (ADLX) setting: id = anti_lag, chill, boost, sharpening, rsr, afmf, frtc,
/// enhanced_sync, vsync; field = enabled | value | value2 | mode.
#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub struct AmdSet {
    pub id: String,
    pub field: String,
    pub value: i32,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AmdProfile {
    pub name: String,
    /// Windows power plan GUID to activate ("" = unchanged)
    pub power_plan: String,
    /// Windows Game Mode on/off (None = unchanged)
    pub game_mode: Option<bool>,
    /// Ask Windows to run the games of this profile on the high-performance GPU.
    pub high_perf_gpu: bool,
    /// Checklist of Adrenalin settings to set by hand (Adrenalin has no public API for them).
    pub adrenalin_notes: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AmdCfg {
    pub profiles: Vec<AmdProfile>,
    pub active_profile: String,
}
impl Default for AmdCfg {
    fn default() -> Self {
        let p = |name: &str, plan: &str, gm: Option<bool>, notes: &[&str]| AmdProfile {
            name: name.into(),
            power_plan: plan.into(),
            game_mode: gm,
            high_perf_gpu: true,
            adrenalin_notes: notes.iter().map(|s| s.to_string()).collect(),
        };
        Self {
            profiles: vec![
                p("Silencieux", "a1841308-3541-4fab-bc81-f71556f20b4a", Some(true), &["Radeon Chill : activé (ex. 60-90 FPS)", "Limite de FPS proche de la fréquence de l'écran"]),
                p("Équilibré", "381b4222-f694-41f0-9685-ff5bb260df2e", Some(true), &["Radeon Anti-Lag : activé", "FSR / RSR : selon le jeu"]),
                p("Performance", "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", Some(true), &["Radeon Anti-Lag : activé", "Radeon Boost : activé si supporté", "AMD Fluid Motion Frames : selon le jeu"]),
            ],
            active_profile: String::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperCfg {
    pub exe_path: String,
}
impl Default for WallpaperCfg {
    fn default() -> Self {
        Self { exe_path: r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe".into() }
    }
}

#[derive(Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Trigger {
    /// game_start | game_stop | remoteplay_start | remoteplay_stop
    pub kind: String,
    /// For game triggers: specific game id, or "" for any game.
    pub game_id: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Action {
    /// rgb_profile | rgb_off | fan_profile | wallpaper_pause | wallpaper_play |
    /// wallpaper_open | power_plan | amd_profile | rp_profile | notify
    pub kind: String,
    pub value: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: Trigger,
    pub actions: Vec<Action>,
    /// Restore the previous state when the matching stop event happens.
    pub restore_on_stop: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationCfg {
    pub enabled: bool,
    pub rules: Vec<Rule>,
}
impl Default for AutomationCfg {
    fn default() -> Self {
        let a = |k: &str, v: &str| Action { kind: k.into(), value: v.into() };
        Self {
            enabled: true,
            rules: vec![
                Rule {
                    id: "default-game".into(),
                    name: "Tout jeu : profil Gaming".into(),
                    enabled: false,
                    trigger: Trigger { kind: "game_start".into(), game_id: String::new() },
                    actions: vec![a("rgb_profile", "Gaming"), a("wallpaper_pause", "")],
                    restore_on_stop: true,
                },
                Rule {
                    id: "default-remoteplay".into(),
                    name: "Remote Play : ambiance PlayStation".into(),
                    enabled: false,
                    trigger: Trigger { kind: "remoteplay_start".into(), game_id: String::new() },
                    actions: vec![a("rgb_profile", "PlayStation Remote Play"), a("rp_profile", "Low Latency")],
                    restore_on_stop: true,
                },
            ],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RemotePlayCfg {
    pub exe_path: String,
    pub ps5_ip: String,
    pub active_profile: String,
}
impl Default for RemotePlayCfg {
    fn default() -> Self {
        Self {
            exe_path: r"C:\Program Files (x86)\Sony\PS Remote Play\RemotePlay.exe".into(),
            ps5_ip: String::new(),
            active_profile: "Balanced".into(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationsCfg {
    pub temp_alerts: bool,
    pub automation_toasts: bool,
}
impl Default for NotificationsCfg {
    fn default() -> Self {
        Self { temp_alerts: true, automation_toasts: true }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordCfg {
    pub enabled: bool,
    /// application ID of the Discord developer portal (public, not a secret). Empty = the one built into the app
    pub app_id: String,
}
impl Default for DiscordCfg {
    fn default() -> Self {
        Self { enabled: true, app_id: String::new() }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamCfg {
    /// put the Steam window away once a Steam game runs
    pub hide_window: bool,
    /// close Steam after the game, when the app opened it
    pub quit_after: bool,
    /// time left to the cloud saves, in seconds
    pub quit_delay_s: u64,
}
impl Default for SteamCfg {
    fn default() -> Self {
        Self { hide_window: true, quit_after: false, quit_delay_s: 60 }
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shortcut {
    pub label: String,
    pub target: String,
}

pub fn config_path() -> PathBuf {
    crate::util::app_data_dir().join("config.json")
}

pub fn load() -> AppConfig {
    let p = config_path();
    match std::fs::read_to_string(&p) {
        Ok(s) => match serde_json::from_str::<AppConfig>(&s) {
            Ok(c) => c,
            Err(e) => {
                // Keep the broken file for inspection, start from defaults.
                let _ = std::fs::copy(&p, p.with_extension("json.broken"));
                crate::logger::error("config", format!("Configuration illisible, valeurs par défaut utilisées: {e}"));
                AppConfig::default()
            }
        },
        Err(_) => AppConfig::default(),
    }
}

pub fn save(cfg: &AppConfig) -> Result<(), String> {
    let p = config_path();
    let tmp = p.with_extension("json.tmp");
    let s = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_config_loads_with_defaults() {
        let c: AppConfig = serde_json::from_str(r#"{"general":{"simulation_mode":true}}"#).unwrap();
        assert!(c.general.simulation_mode);
        assert_eq!(c.rgb.port, 6742);
        assert_eq!(c.rgb.profiles.len(), 5);
    }
    #[test]
    fn roundtrip() {
        let c = AppConfig::default();
        let s = serde_json::to_string(&c).unwrap();
        let back: AppConfig = serde_json::from_str(&s).unwrap();
        assert_eq!(back.automation.rules.len(), c.automation.rules.len());
    }
}
