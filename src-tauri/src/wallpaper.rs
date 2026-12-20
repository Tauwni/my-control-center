//! Wallpaper Engine integration through its documented command line
//! (https://help.wallpaperengine.io/en/functionality/cli.html):
//!   wallpaper64.exe -control pause | play | stop | mute | unmute | nextWallpaper
//!   wallpaper64.exe -control openWallpaper -file "<project file>" [-monitor N]
//!   wallpaper64.exe -control openProfile -profile "<name>"
//! The wallpaper list is read from the local Workshop / projects folders.

use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Default)]
pub struct WpItem {
    pub title: String,
    pub kind: String,
    pub file: String,
    pub preview: String,
    pub folder: String,
}

#[derive(Serialize, Clone, Default)]
pub struct WpStatus {
    pub installed: bool,
    pub running: bool,
    pub exe: String,
    pub current: Vec<(String, String)>,
    pub profiles: Vec<String>,
    pub wallpapers: Vec<WpItem>,
}

fn install_dir(exe: &str) -> PathBuf {
    Path::new(exe).parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

fn read_project(dir: &Path) -> Option<WpItem> {
    let s = std::fs::read_to_string(dir.join("project.json")).ok()?;
    let v: Value = serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()?;
    let file = v["file"].as_str().unwrap_or("");
    let preview = v["preview"].as_str().unwrap_or("");
    // openWallpaper wants the project file; for scenes the .pkg may replace scene.json
    let mut target = dir.join(file);
    if file.is_empty() || !target.is_file() {
        let pkg = dir.join("scene.pkg");
        if pkg.exists() {
            target = pkg;
        } else {
            target = dir.join("project.json");
        }
    }
    Some(WpItem {
        title: v["title"].as_str().unwrap_or("Sans titre").to_string(),
        kind: v["type"].as_str().unwrap_or("").to_lowercase(),
        file: target.to_string_lossy().replace('\\', "/"),
        preview: if preview.is_empty() { String::new() } else { dir.join(preview).to_string_lossy().to_string() },
        folder: dir.to_string_lossy().to_string(),
    })
}

pub fn status(exe: &str) -> WpStatus {
    let mut st = WpStatus { exe: exe.into(), installed: Path::new(exe).exists(), ..Default::default() };
    st.running = crate::util::running_process_names().iter().any(|p| p == "wallpaper64.exe" || p == "wallpaper32.exe");
    if !st.installed {
        return st;
    }
    let dir = install_dir(exe);
    // current selection + profiles from config.json (per Windows user)
    if let Ok(s) = std::fs::read_to_string(dir.join("config.json")) {
        if let Ok(v) = serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) {
            if let Some(obj) = v.as_object() {
                for (_user, u) in obj.iter().filter(|(_, u)| u.get("general").is_some()) {
                    if let Some(sel) = u["general"]["wallpaperconfig"]["selectedwallpapers"].as_object() {
                        for (mon, w) in sel {
                            st.current.push((mon.clone(), w["file"].as_str().unwrap_or("").to_string()));
                        }
                    }
                    if let Some(p) = u["general"]["profiles"].as_array() {
                        for pr in p {
                            if let Some(n) = pr["name"].as_str() {
                                st.profiles.push(n.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    // workshop items: <steamapps>/workshop/content/431960/*
    let mut roots: Vec<PathBuf> = vec![dir.join("projects").join("myprojects"), dir.join("projects").join("defaultprojects")];
    if let Some(steamapps) = dir.parent().and_then(|p| p.parent()) {
        roots.push(steamapps.join("workshop").join("content").join("431960"));
    }
    for r in roots {
        if let Ok(rd) = std::fs::read_dir(&r) {
            for e in rd.flatten() {
                if let Some(item) = read_project(&e.path()) {
                    st.wallpapers.push(item);
                }
            }
        }
    }
    st.wallpapers.sort_by_key(|w| w.title.to_lowercase());
    st
}

/// Run a documented control command.
pub fn control(exe: &str, args: &[&str]) -> Result<(), String> {
    if !Path::new(exe).exists() {
        return Err("Wallpaper Engine introuvable".into());
    }
    let mut full = vec!["-control"];
    full.extend_from_slice(args);
    crate::util::spawn_detached(exe, &full)
}

pub fn open_wallpaper(exe: &str, file: &str, monitor: Option<u32>) -> Result<(), String> {
    let m = monitor.map(|m| m.to_string());
    let mut args = vec!["openWallpaper", "-file", file];
    if let Some(m) = m.as_deref() {
        args.push("-monitor");
        args.push(m);
    }
    control(exe, &args)
}

/// Currently selected wallpaper file on the first monitor (used to restore after a game).
pub fn current_file(exe: &str) -> Option<String> {
    status(exe).current.first().map(|c| c.1.clone()).filter(|s| !s.is_empty())
}
