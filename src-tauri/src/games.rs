//! Game library: reads each launcher's own local install records.
//! Steam: libraryfolders.vdf + appmanifest_*.acf      launch: steam://rungameid/<id>
//! Epic:  ProgramData\Epic\...\Manifests\*.item         launch: com.epicgames.launcher://apps/...
//! Xbox:  <drive>:\XboxGames\*\Content\MicrosoftGame.config  launch: shell:AppsFolder\<PFN>!<AppId>
//! Ubisoft: registry Ubisoft\Launcher\Installs          launch: uplay://launch/<id>/0
//! Riot:  ProgramData\Riot Games\Metadata\*             launch: RiotClientServices --launch-product
//! EA / Battle.net: uninstall registry (detection; opened through their launcher)
//! Manual: executables added by the user.

use crate::config::GamesCfg;
use serde::Serialize;
use std::path::{Path, PathBuf};
use winreg::enums::*;
use winreg::RegKey;

#[derive(Clone, Serialize, Debug, Default)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub install_dir: String,
    /// URI or executable path
    pub launch: String,
    pub launch_args: String,
    /// local file path (served through the asset protocol) or https URL; empty = generated tile
    pub cover: String,
    pub hero: String,
    pub category: String,
    pub favorite: bool,
    /// false = detection only (launch opens the platform launcher)
    pub direct_launch: bool,
    /// Executables names used to detect the running game (lowercase)
    pub exe_hints: Vec<String>,
    /// Official icon (local file) shown big when there is no cover art.
    pub icon: String,
}

// ------------------------------------------------------------------ cover art
//
// Order: launcher's own local files (Steam cache, Xbox logos) → Epic's local catalogue
// (catcache.bin keyImages) → Steam store search by exact name. Images are downloaded once
// into %APPDATA%\MyControlCenter\covers; "none" results are remembered too.

fn covers_dir() -> PathBuf {
    let d = crate::util::app_data_dir().join("covers");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn cover_index() -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(covers_dir().join("index.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Epic catalogue cached by the Epic launcher: catalog item id → tall cover URL.
pub fn epic_catalog_covers() -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    let Ok(raw) = std::fs::read_to_string(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Catalog\catcache.bin") else { return m };
    use base64::Engine;
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw.trim()) else { return m };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return m };
    for item in v.as_array().into_iter().flatten() {
        let id = item["id"].as_str().unwrap_or("");
        let imgs = item["keyImages"].as_array();
        let pick = |t: &str| imgs.and_then(|a| a.iter().find(|i| i["type"] == t)).and_then(|i| i["url"].as_str()).map(String::from);
        if let Some(u) = pick("DieselGameBoxTall").or_else(|| pick("DieselGameBox")) {
            m.insert(id.to_string(), u);
        }
    }
    m
}

/// "Rocket League®" → "rocketleague"
pub fn norm_name(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn steam_search_appid(name: &str) -> Option<u64> {
    let url = format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US", urlencode(name));
    let v: serde_json::Value = ureq::get(&url).timeout(std::time::Duration::from_secs(6)).call().ok()?.into_json().ok()?;
    let want = norm_name(name);
    v["items"].as_array()?.iter().find(|i| norm_name(i["name"].as_str().unwrap_or("")) == want).and_then(|i| i["id"].as_u64())
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn download(url: &str, dest: &Path) -> bool {
    let Ok(resp) = ureq::get(url).timeout(std::time::Duration::from_secs(10)).call() else { return false };
    if !resp.content_type().starts_with("image/") {
        return false;
    }
    let mut buf = Vec::new();
    use std::io::Read;
    if resp.into_reader().take(8 * 1024 * 1024).read_to_end(&mut buf).is_err() || buf.len() < 2048 {
        return false;
    }
    std::fs::write(dest, buf).is_ok()
}

/// Fill missing covers (network only for games never looked up before).
pub fn fill_covers(games: &mut [Game]) {
    let mut idx = cover_index();
    let epic = epic_catalog_covers();
    let dir = covers_dir();
    let mut changed = false;
    for g in games.iter_mut() {
        if !g.cover.is_empty() || g.platform == "Riot" {
            continue;
        }
        if let Some(v) = idx.get(&g.id) {
            if v != "none" && Path::new(v).exists() {
                g.cover = v.clone();
                continue;
            }
            if v == "none" {
                continue;
            }
        }
        let file = dir.join(format!("{}.jpg", norm_name(&g.id)));
        let mut found = false;
        if let Some(item) = g.hero.strip_prefix("epic-item:") {
            if let Some(u) = epic.get(item) {
                found = download(&format!("{u}?h=900&w=600&resize=1"), &file) || download(u, &file);
            }
        }
        if !found && !g.name.is_empty() {
            if let Some(appid) = steam_search_appid(&g.name) {
                let base = format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{appid}");
                found = download(&format!("{base}/library_600x900.jpg"), &file) || download(&format!("{base}/header.jpg"), &file);
            }
        }
        let val = if found { file.to_string_lossy().to_string() } else { "none".to_string() };
        if found {
            g.cover = val.clone();
        }
        idx.insert(g.id.clone(), val);
        changed = true;
    }
    for g in games.iter_mut() {
        if g.hero.starts_with("epic-item:") {
            g.hero.clear();
        }
    }
    if changed {
        let _ = std::fs::write(dir.join("index.json"), serde_json::to_string_pretty(&idx).unwrap_or_default());
    }
}

/// Forget a "none" result so the next scan looks again.
pub fn reset_cover(id: &str) {
    let mut idx = cover_index();
    if idx.remove(id).is_some() {
        let _ = std::fs::write(covers_dir().join("index.json"), serde_json::to_string_pretty(&idx).unwrap_or_default());
    }
}

const STEAM_NON_GAMES: &[&str] = &["228980", "1070560", "1391110", "1628350", "1493710", "2180100", "250820"];

pub fn steam_root() -> Option<PathBuf> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(k) = hk.open_subkey(r"Software\Valve\Steam") {
        if let Ok(p) = k.get_value::<String, _>("SteamPath") {
            let p = PathBuf::from(p.replace('/', "\\"));
            if p.exists() {
                return Some(p);
            }
        }
    }
    let d = PathBuf::from(r"C:\Program Files (x86)\Steam");
    d.exists().then_some(d)
}

/// Minimal VDF/ACF reader: returns every "key" "value" pair (flat).
pub fn vdf_pairs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in s.lines() {
        let parts: Vec<&str> = line.split('"').collect();
        // "key"  "value"  => ["", key, ws, value, ""]
        if parts.len() >= 5 {
            out.push((parts[1].to_string(), parts[3].replace("\\\\", "\\")));
        }
    }
    out
}

fn find_file(dir: &Path, names: &[&str], depth: u32) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subdirs = vec![];
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
            if names.iter().any(|x| n.eq_ignore_ascii_case(x)) {
                return Some(p);
            }
        }
    }
    if depth > 0 {
        for d in subdirs {
            if let Some(f) = find_file(&d, names, depth - 1) {
                return Some(f);
            }
        }
    }
    None
}

/// Every Steam library folder of this PC.
pub fn steam_libs(root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_path_buf()];
    if let Ok(s) = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
        for (k, v) in vdf_pairs(&s) {
            if k == "path" {
                let p = PathBuf::from(&v);
                let key = v.to_lowercase().trim_end_matches('\\').to_string();
                if !libs.iter().any(|l| l.to_string_lossy().to_lowercase().trim_end_matches('\\') == key) {
                    libs.push(p);
                }
            }
        }
    }
    libs
}

fn steam_games() -> Vec<Game> {
    let Some(root) = steam_root() else { return vec![] };
    let cache = root.join(r"appcache\librarycache");
    let mut out = Vec::new();
    for lib in steam_libs(&root) {
        let apps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&apps) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(s) = std::fs::read_to_string(e.path()) else { continue };
            let kv = vdf_pairs(&s);
            let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone()).unwrap_or_default();
            let appid = get("appid");
            if appid.is_empty() || STEAM_NON_GAMES.contains(&appid.as_str()) {
                continue;
            }
            let name = get("name");
            let dir = apps.join("common").join(get("installdir"));
            let cdir = cache.join(&appid);
            let cover = find_file(&cdir, &["library_600x900.jpg", "library_600x900_2x.jpg", "library_capsule.jpg"], 2)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg"));
            let hero = find_file(&cdir, &["library_hero.jpg"], 2)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_hero.jpg"));
            out.push(Game {
                id: format!("steam:{appid}"),
                category: if appid == "431960" { "Application".into() } else { String::new() },
                name,
                platform: "Steam".into(),
                install_dir: dir.to_string_lossy().to_string(),
                launch: format!("steam://rungameid/{appid}"),
                cover,
                hero,
                direct_launch: true,
                ..Default::default()
            });
        }
    }
    out
}

fn epic_games() -> Vec<Game> {
    let dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&dir) else { return out };
    for e in rd.flatten() {
        if e.path().extension().map(|x| x != "item").unwrap_or(true) {
            continue;
        }
        let Ok(s) = std::fs::read_to_string(e.path()) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) else { continue };
        let st = |k: &str| v[k].as_str().unwrap_or("").to_string();
        if v["bIsIncompleteInstall"].as_bool().unwrap_or(false) {
            continue;
        }
        let (ns, item, app) = (st("CatalogNamespace"), st("CatalogItemId"), st("AppName"));
        let exe = st("LaunchExecutable");
        out.push(Game {
            id: format!("epic:{app}"),
            name: st("DisplayName"),
            platform: "Epic Games".into(),
            install_dir: st("InstallLocation"),
            launch: format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action=launch&silent=true"),
            // temporary marker read by fill_covers (Epic catalogue lookup), cleared afterwards
            hero: format!("epic-item:{item}"),
            direct_launch: true,
            exe_hints: Path::new(&exe).file_name().map(|f| vec![f.to_string_lossy().to_lowercase()]).unwrap_or_default(),
            ..Default::default()
        });
    }
    out
}

fn attr(xml: &str, tag: &str, name: &str) -> Option<String> {
    let i = xml.find(&format!("<{tag} "))?;
    let rest = &xml[i..];
    let end = rest.find('>')?;
    let el = &rest[..end];
    let k = el.find(&format!(" {name}=\""))? + name.len() + 3;
    let v = &el[k..];
    Some(v[..v.find('"')?].to_string())
}

fn xbox_games() -> Vec<Game> {
    let mut out = Vec::new();
    for drive in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\XboxGames", drive as char));
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let content = e.path().join("Content");
            let Ok(xml) = std::fs::read_to_string(content.join("MicrosoftGame.config")) else { continue };
            let identity = attr(&xml, "Identity", "Name").unwrap_or_default();
            let exe = attr(&xml, "Executable", "Name").unwrap_or_default();
            let app_id = attr(&xml, "Executable", "Id").unwrap_or_else(|| "Game".into());
            let name = attr(&xml, "Executable", "OverrideDisplayName")
                .or_else(|| attr(&xml, "ShellVisuals", "DefaultDisplayName"))
                .unwrap_or_else(|| e.file_name().to_string_lossy().to_string());
            let logo = attr(&xml, "ShellVisuals", "Square150x150Logo").map(|l| content.join(l)).filter(|p| p.exists());
            out.push(Game {
                id: format!("xbox:{identity}"),
                name,
                platform: "Xbox".into(),
                install_dir: content.to_string_lossy().to_string(),
                // resolved to shell:AppsFolder\<PackageFamilyName>!<AppId> at launch
                launch: format!("xbox:{identity}!{app_id}"),
                cover: logo.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                direct_launch: true,
                exe_hints: if exe.is_empty() { vec![] } else { vec![exe.to_lowercase()] },
                ..Default::default()
            });
        }
    }
    out
}

fn ubisoft_games() -> Vec<Game> {
    let mut out = Vec::new();
    let hk = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(k) = hk.open_subkey(r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs") else { return out };
    for id in k.enum_keys().flatten() {
        let Ok(g) = k.open_subkey(&id) else { continue };
        let dir: String = g.get_value("InstallDir").unwrap_or_default();
        if dir.is_empty() || !Path::new(&dir).exists() {
            continue;
        }
        let name = Path::new(dir.trim_end_matches(['/', '\\'])).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or(id.clone());
        out.push(Game {
            id: format!("ubisoft:{id}"),
            name,
            platform: "Ubisoft Connect".into(),
            install_dir: dir.replace('/', "\\"),
            launch: format!("uplay://launch/{id}/0"),
            direct_launch: true,
            ..Default::default()
        });
    }
    out
}

fn riot_games() -> Vec<Game> {
    let mut out = Vec::new();
    let meta = PathBuf::from(r"C:\ProgramData\Riot Games\Metadata");
    let client = std::fs::read_to_string(r"C:\ProgramData\Riot Games\RiotClientInstalls.json")
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["rc_default"].as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| r"C:\Riot Games\Riot Client\RiotClientServices.exe".into());
    let Ok(rd) = std::fs::read_dir(&meta) else { return out };
    for e in rd.flatten() {
        let folder = e.file_name().to_string_lossy().to_string();
        let Some((product, patchline)) = folder.split_once('.') else { continue };
        if patchline != "live" {
            continue;
        }
        let yaml = e.path().join(format!("{folder}.product_settings.yaml"));
        let Ok(s) = std::fs::read_to_string(&yaml) else { continue };
        let path = s
            .lines()
            .find_map(|l| l.trim().strip_prefix("product_install_full_path:"))
            .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
            .unwrap_or_default();
        if path.is_empty() || !Path::new(&path).exists() {
            continue;
        }
        let name = match product {
            "valorant" => "VALORANT",
            "league_of_legends" => "League of Legends",
            "bacon" => "Legends of Runeterra",
            "lion" => "2XKO",
            "teamfighttactics" => "Teamfight Tactics",
            p => p,
        };
        let ico = PathBuf::from(format!(r"C:\ProgramData\Riot Games\Metadata\{product}.live\{product}.live.ico"));
        out.push(Game {
            id: format!("riot:{product}"),
            icon: if ico.exists() { ico.to_string_lossy().to_string() } else { String::new() },
            name: name.into(),
            platform: "Riot".into(),
            install_dir: path.replace('/', "\\"),
            launch: client.clone(),
            launch_args: format!("--launch-product={product} --launch-patchline=live"),
            direct_launch: true,
            ..Default::default()
        });
    }
    out
}

/// EA app and Battle.net: detection through the uninstall registry (no public launch API).
fn uninstall_games() -> Vec<Game> {
    let mut out = Vec::new();
    for (root, path) in [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        let Ok(k) = RegKey::predef(root).open_subkey(path) else { continue };
        for sub in k.enum_keys().flatten() {
            let Ok(e) = k.open_subkey(&sub) else { continue };
            let publisher: String = e.get_value("Publisher").unwrap_or_default();
            let name: String = e.get_value("DisplayName").unwrap_or_default();
            let loc: String = e.get_value("InstallLocation").unwrap_or_default();
            let (platform, launcher) = if publisher.contains("Electronic Arts") && !name.starts_with("EA app") && !name.contains("Origin") {
                ("EA App", "origin2://")
            } else if publisher.contains("Blizzard") && !name.contains("Battle.net") {
                ("Battle.net", "battlenet://")
            } else {
                continue;
            };
            if loc.is_empty() {
                continue;
            }
            out.push(Game {
                id: format!("{}:{}", platform.to_lowercase().replace(' ', ""), sub),
                name,
                platform: platform.into(),
                install_dir: loc,
                launch: launcher.into(),
                direct_launch: false,
                ..Default::default()
            });
        }
    }
    out
}

pub fn scan(cfg: &GamesCfg) -> Vec<Game> {
    let mut all = Vec::new();
    all.extend(steam_games());
    all.extend(epic_games());
    all.extend(xbox_games());
    all.extend(ubisoft_games());
    all.extend(riot_games());
    all.extend(uninstall_games());
    for m in &cfg.manual {
        let exe = PathBuf::from(&m.exe);
        all.push(Game {
            id: m.id.clone(),
            name: m.name.clone(),
            platform: "Manuel".into(),
            install_dir: exe.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            launch: m.exe.clone(),
            launch_args: m.args.clone(),
            cover: m.cover.clone(),
            category: m.category.clone(),
            direct_launch: true,
            exe_hints: exe.file_name().map(|f| vec![f.to_string_lossy().to_lowercase()]).unwrap_or_default(),
            ..Default::default()
        });
    }
    for g in all.iter_mut() {
        g.favorite = cfg.favorites.contains(&g.id);
        if let Some(c) = cfg.categories.get(&g.id) {
            g.category = c.clone();
        }
    }
    all.retain(|g| !cfg.hidden.contains(&g.id));
    fill_covers(&mut all);
    all.sort_by_key(|g| g.name.to_lowercase());
    all
}

pub fn launch(g: &Game) -> Result<(), String> {
    if let Some(rest) = g.launch.strip_prefix("xbox:") {
        let (identity, app) = rest.split_once('!').unwrap_or((rest, "Game"));
        let pfn = crate::util::powershell(&format!("(Get-AppxPackage -Name '{}' | Select-Object -First 1).PackageFamilyName", identity.replace('\'', "")))?
            .trim()
            .to_string();
        if pfn.is_empty() {
            return Err("Paquet Xbox introuvable".into());
        }
        return crate::util::spawn_detached("explorer.exe", &[&format!("shell:AppsFolder\\{pfn}!{app}")]);
    }
    if g.launch.contains("://") {
        return crate::util::shell_open(&g.launch);
    }
    let args: Vec<&str> = g.launch_args.split_whitespace().collect();
    let dir = Path::new(&g.launch).parent().map(|p| p.to_path_buf());
    let mut cmd = std::process::Command::new(&g.launch);
    cmd.args(&args);
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("{}: {e}", g.launch))
}

/// Which games are running: a process whose executable lives inside the install dir,
/// or whose name matches an exe hint. Returns game ids.
pub fn running(games: &[Game], procs: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for g in games {
        if g.category == "Application" {
            continue;
        }
        let dir = g.install_dir.to_lowercase();
        let dir = dir.trim_end_matches('\\');
        let hit = procs.iter().any(|(name, path)| {
            (!dir.is_empty() && dir.len() > 3 && path.starts_with(dir) && path[dir.len()..].starts_with('\\'))
                || g.exe_hints.iter().any(|h| h == name)
        });
        if hit {
            out.push(g.id.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vdf() {
        let p = vdf_pairs("\"AppState\"\n{\n\t\"appid\"\t\t\"1623730\"\n\t\"name\"\t\t\"Palworld\"\n\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n}");
        assert_eq!(p[0], ("appid".into(), "1623730".into()));
        assert_eq!(p[1].1, "Palworld");
        assert_eq!(p[2].1, "D:\\SteamLibrary");
    }
    #[test]
    fn xml_attr() {
        let x = r#"<Identity Name="Microsoft.Forte" Publisher="CN=x" /><Executable Name="fh6.exe" Id="Fh6" OverrideDisplayName="Forza" />"#;
        assert_eq!(attr(x, "Identity", "Name").unwrap(), "Microsoft.Forte");
        assert_eq!(attr(x, "Executable", "Id").unwrap(), "Fh6");
        assert_eq!(attr(x, "Executable", "OverrideDisplayName").unwrap(), "Forza");
    }
    #[test]
    fn running_detection() {
        let g = Game { id: "a".into(), install_dir: r"D:\Games\Foo".into(), ..Default::default() };
        let procs = vec![("foo.exe".into(), r"d:\games\foo\bin\foo.exe".into())];
        assert_eq!(running(&[g.clone()], &procs), vec!["a".to_string()]);
        let procs2 = vec![("x.exe".into(), r"d:\games\foobar\x.exe".into())];
        assert!(running(&[g], &procs2).is_empty());
    }
}
