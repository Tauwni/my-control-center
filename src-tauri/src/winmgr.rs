//! Windows Manager: documented Windows settings and APIs only.
//! - Theme: HKCU Themes\Personalize (Apps/SystemUsesLightTheme) + WM_SETTINGCHANGE
//! - Static wallpaper: SystemParametersInfo(SPI_SETDESKWALLPAPER)
//! - Startup apps: HKCU Run + StartupApproved (same switch as Task Manager)
//! - Power plans: powercfg
//! - Displays: EnumDisplayDevices / EnumDisplaySettings
//! - Game Mode / per-app GPU preference: HKCU GameBar / DirectX\UserGpuPreferences
//! - Lock / sleep / restart / shutdown: LockWorkStation, SetSuspendState, shutdown.exe

use serde::Serialize;
use winreg::enums::*;
use winreg::RegKey;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

#[derive(Serialize, Clone, Default)]
pub struct ThemeInfo {
    pub apps_light: bool,
    pub system_light: bool,
    pub accent: String,
    pub transparency: bool,
    pub wallpaper: String,
}

pub fn theme() -> ThemeInfo {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let mut t = ThemeInfo::default();
    if let Ok(k) = hk.open_subkey(PERSONALIZE) {
        t.apps_light = k.get_value::<u32, _>("AppsUseLightTheme").map(|v| v == 1).unwrap_or(false);
        t.system_light = k.get_value::<u32, _>("SystemUsesLightTheme").map(|v| v == 1).unwrap_or(false);
        t.transparency = k.get_value::<u32, _>("EnableTransparency").map(|v| v == 1).unwrap_or(true);
    }
    if let Ok(k) = hk.open_subkey(r"Software\Microsoft\Windows\DWM") {
        if let Ok(v) = k.get_value::<u32, _>("AccentColor") {
            // stored as 0xAABBGGRR
            t.accent = format!("#{:02x}{:02x}{:02x}", v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff);
        }
    }
    if let Ok(k) = hk.open_subkey(r"Control Panel\Desktop") {
        t.wallpaper = k.get_value("WallPaper").unwrap_or_default();
    }
    t
}

fn broadcast_setting_change(area: &str) {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let s = HSTRING::from(area);
    unsafe {
        let mut res = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(s.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            500,
            Some(&mut res),
        );
    }
}

pub fn set_dark_mode(dark: bool, apps: bool, system: bool) -> Result<(), String> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let (k, _) = hk.create_subkey(PERSONALIZE).map_err(|e| e.to_string())?;
    let v: u32 = if dark { 0 } else { 1 };
    if apps {
        k.set_value("AppsUseLightTheme", &v).map_err(|e| e.to_string())?;
    }
    if system {
        k.set_value("SystemUsesLightTheme", &v).map_err(|e| e.to_string())?;
    }
    broadcast_setting_change("ImmersiveColorSet");
    Ok(())
}

pub fn set_wallpaper(path: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::*;
    if !std::path::Path::new(path).exists() {
        return Err("Image introuvable".into());
    }
    let p = HSTRING::from(path);
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(p.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| e.to_string())
    }
}

// ------------------------------------------------------------ startup apps

#[derive(Serialize, Clone, Default)]
pub struct StartupApp {
    pub name: String,
    pub command: String,
    pub scope: String,
    pub enabled: bool,
    pub editable: bool,
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn approved_enabled(root: &RegKey, name: &str) -> bool {
    root.open_subkey(APPROVED)
        .ok()
        .and_then(|k| k.get_raw_value(name).ok())
        .map(|v| v.bytes.first().map(|b| b % 2 == 0).unwrap_or(true))
        .unwrap_or(true)
}

pub fn startup_apps() -> Vec<StartupApp> {
    let mut out = Vec::new();
    for (root, scope, editable) in [(HKEY_CURRENT_USER, "Utilisateur", true), (HKEY_LOCAL_MACHINE, "Machine", false)] {
        let r = RegKey::predef(root);
        if let Ok(k) = r.open_subkey(RUN) {
            for (name, val) in k.enum_values().flatten() {
                out.push(StartupApp {
                    enabled: approved_enabled(&r, &name),
                    command: val.to_string(),
                    name,
                    scope: scope.into(),
                    editable,
                });
            }
        }
    }
    out
}

/// Enable/disable a per-user startup entry the way Task Manager does (no deletion).
pub fn set_startup_enabled(name: &str, enabled: bool) -> Result<(), String> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let (k, _) = hk.create_subkey(APPROVED).map_err(|e| e.to_string())?;
    let mut bytes = vec![0u8; 12];
    if enabled {
        bytes[0] = 2;
    } else {
        bytes[0] = 3;
        let ft = (chrono::Utc::now().timestamp() as u64 + 11_644_473_600) * 10_000_000;
        bytes[4..12].copy_from_slice(&ft.to_le_bytes());
    }
    k.set_raw_value(name, &winreg::RegValue { bytes: bytes.into(), vtype: REG_BINARY }).map_err(|e| e.to_string())
}

/// MY CONTROL CENTER itself in HKCU Run.
pub fn set_self_autostart(enable: bool) -> Result<(), String> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let (k, _) = hk.create_subkey(RUN).map_err(|e| e.to_string())?;
    if enable {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        k.set_value("MyControlCenter", &format!("\"{}\" --minimized", exe.display())).map_err(|e| e.to_string())
    } else {
        let _ = k.delete_value("MyControlCenter");
        Ok(())
    }
}

// ------------------------------------------------------------ power plans

#[derive(Serialize, Clone, Default)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

pub fn parse_powercfg_list(s: &str) -> Vec<PowerPlan> {
    let mut v = Vec::new();
    for line in s.lines() {
        let Some(i) = line.find(':') else { continue };
        let rest = line[i + 1..].trim();
        let Some(guid) = rest.split_whitespace().next() else { continue };
        if guid.len() != 36 || guid.matches('-').count() != 4 {
            continue;
        }
        let name = rest.find('(').and_then(|a| rest.rfind(')').map(|b| rest[a + 1..b].to_string())).unwrap_or_default();
        v.push(PowerPlan { guid: guid.to_string(), name, active: rest.trim_end().ends_with('*') });
    }
    v
}

pub fn power_plans() -> Vec<PowerPlan> {
    // Through PowerShell so the OEM code page output is decoded (accents in French names).
    crate::util::powershell("[Console]::OutputEncoding=[System.Text.Encoding]::GetEncoding([Globalization.CultureInfo]::CurrentCulture.TextInfo.OEMCodePage); $o = powercfg /list | Out-String; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $o")
        .map(|s| parse_powercfg_list(&s))
        .unwrap_or_default()
}

pub fn active_power_plan() -> Option<String> {
    power_plans().into_iter().find(|p| p.active).map(|p| p.guid)
}

pub fn set_power_plan(guid: &str) -> Result<(), String> {
    if !power_plans().iter().any(|p| p.guid.eq_ignore_ascii_case(guid)) {
        return Err(format!("Mode d'alimentation {guid} absent de ce PC"));
    }
    crate::util::run_hidden("powercfg", &["/setactive", guid]).map(|_| ())
}

// ------------------------------------------------------------ gaming settings

pub fn game_mode() -> Option<bool> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\GameBar")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("AutoGameModeEnabled").ok())
        .map(|v| v == 1)
        .or(Some(true)) // Windows default is on
}

pub fn set_game_mode(on: bool) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\GameBar").map_err(|e| e.to_string())?;
    k.set_value("AutoGameModeEnabled", &(on as u32)).map_err(|e| e.to_string())
}

const GPU_PREF: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

/// Windows "Graphics settings" per-app GPU preference (2 = high performance).
pub fn set_gpu_preference(exe: &str, high_perf: bool) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(GPU_PREF).map_err(|e| e.to_string())?;
    let pref = if high_perf { "GpuPreference=2;" } else { "GpuPreference=0;" };
    k.set_value(exe, &pref.to_string()).map_err(|e| e.to_string())
}

pub fn gpu_preference(exe: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(GPU_PREF).ok().and_then(|k| k.get_value(exe).ok())
}

/// "Optimizations for windowed games" (DirectX flip model upgrade), global user setting.
pub fn windowed_optimizations() -> Option<bool> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(GPU_PREF)
        .ok()
        .and_then(|k| k.get_value::<String, _>("DirectXUserGlobalSettings").ok())
        .map(|s| s.contains("SwapEffectUpgradeEnable=1"))
}

pub fn hags_enabled() -> Option<bool> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("HwSchMode").ok())
        .map(|v| v == 2)
}

// ------------------------------------------------------------ displays

#[derive(Serialize, Clone, Default)]
pub struct Display {
    pub device: String,
    pub adapter: String,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    pub bits: u32,
    pub primary: bool,
}

/// Path of a program, in lower case.
pub fn process_path(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::System::Threading::*;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut buf, mut n) = ([0u16; 1024], 1024u32);
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]).to_lowercase())
    }
}

/// Refresh rate of the screen showing this game, when its window is in front.
/// Only the path of the process is read (same as the Task Manager): the game is not touched.
pub fn foreground_hz(g: &crate::games::Game) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let w = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        let path = process_path(pid)?;
        let name = path.rsplit('\\').next().unwrap_or("").to_string();
        if crate::games::running(std::slice::from_ref(g), &[(name, path)]).is_empty() {
            return None;
        }
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi.monitorInfo).as_bool() {
            return None;
        }
        let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        EnumDisplaySettingsW(PCWSTR(mi.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).as_bool().then_some(dm.dmDisplayFrequency).filter(|h| *h > 1)
    }
}

pub fn displays() -> Vec<Display> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::*;
    let mut out = Vec::new();
    unsafe {
        let mut i = 0;
        loop {
            let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            if !EnumDisplayDevicesW(PCWSTR::null(), i, &mut dd, 0).as_bool() {
                break;
            }
            i += 1;
            if (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP).0 == 0 {
                continue;
            }
            let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
            if EnumDisplaySettingsW(PCWSTR(dd.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
                let w = |a: &[u16]| String::from_utf16_lossy(&a[..a.iter().position(|&c| c == 0).unwrap_or(a.len())]);
                out.push(Display {
                    device: w(&dd.DeviceName),
                    adapter: w(&dd.DeviceString),
                    width: dm.dmPelsWidth,
                    height: dm.dmPelsHeight,
                    hz: dm.dmDisplayFrequency,
                    bits: dm.dmBitsPerPel,
                    primary: (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE).0 != 0,
                });
            }
        }
    }
    out
}

// ------------------------------------------------------------ audio

#[derive(Serialize, Clone, Default)]
pub struct AudioDevice {
    pub name: String,
    pub kind: String,
    pub status: String,
}

pub fn audio_devices() -> Vec<AudioDevice> {
    let script = "Get-PnpDevice -Class AudioEndpoint -PresentOnly -ErrorAction SilentlyContinue | Select-Object FriendlyName,Status,InstanceId | ConvertTo-Json -Compress";
    let Ok(s) = crate::util::powershell(script) else { return vec![] };
    let v: serde_json::Value = serde_json::from_str(s.trim()).unwrap_or_default();
    let arr = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => vec![],
    };
    arr.iter()
        .map(|d| {
            let id = d["InstanceId"].as_str().unwrap_or("");
            AudioDevice {
                name: d["FriendlyName"].as_str().unwrap_or("").into(),
                // {0.0.0.00000000} = render, {0.0.1.00000000} = capture
                kind: if id.contains("{0.0.1.") { "Entrée".into() } else { "Sortie".into() },
                status: d["Status"].as_str().unwrap_or("").into(),
            }
        })
        .collect()
}

// ------------------------------------------------------------ system actions

pub fn lock() -> Result<(), String> {
    unsafe { windows::Win32::System::Shutdown::LockWorkStation().map_err(|e| e.to_string()) }
}

pub fn sleep() -> Result<(), String> {
    let ok = unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) };
    if ok { Ok(()) } else { Err("Mise en veille refusée par Windows".into()) }
}

/// Restart / shutdown with a 10 s delay (cancellable with `shutdown /a`).
pub fn restart() -> Result<(), String> {
    crate::util::run_hidden("shutdown", &["/r", "/t", "10", "/c", crate::lang::pick(["MY CONTROL CENTER : redémarrage dans 10 s", "MY CONTROL CENTER: restarting in 10 s", "MY CONTROL CENTER: Neustart in 10 s", "MY CONTROL CENTER: reinicio en 10 s"])]).map(|_| ())
}
pub fn shutdown() -> Result<(), String> {
    crate::util::run_hidden("shutdown", &["/s", "/t", "10", "/c", crate::lang::pick(["MY CONTROL CENTER : arrêt dans 10 s", "MY CONTROL CENTER: shutting down in 10 s", "MY CONTROL CENTER: Herunterfahren in 10 s", "MY CONTROL CENTER: apagado en 10 s"])]).map(|_| ())
}
pub fn cancel_shutdown() -> Result<(), String> {
    crate::util::run_hidden("shutdown", &["/a"]).map(|_| ())
}

#[cfg(test)]
mod tests {
    #[test]
    fn powercfg_fr_en() {
        let fr = "Modes de gestion de l'alimentation existants (* Actif)\n-----------------------------------\nGUID du mode de gestion de l'alimentation : 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale) *\nGUID du mode de gestion de l'alimentation : 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (Performances élevées)";
        let p = super::parse_powercfg_list(fr);
        assert_eq!(p.len(), 2);
        assert!(p[0].active);
        assert_eq!(p[1].name, "Performances élevées");
        let en = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *";
        assert_eq!(super::parse_powercfg_list(en)[0].name, "Balanced");
    }
}
