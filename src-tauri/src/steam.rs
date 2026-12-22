//! Steam around a game: put its window away once the game runs, and (only if asked) close it afterwards.
//! Steam is never killed: many games need it for their protection, multiplayer and cloud saves.

use crate::games::vdf_pairs;
use std::path::Path;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

/// App ID of the game Steam says is running (0 = none), written by Steam itself in the registry.
pub fn running_app() -> Option<u32> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?.get_value("RunningAppID").ok()
}

/// Process of the running Steam. None = closed (Steam leaves the old number behind when it crashes: checked).
pub fn pid() -> Option<u32> {
    let p: u32 = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess").ok()?.get_value("pid").ok()?;
    crate::winmgr::process_path(p).filter(|x| x.ends_with(r"\steam.exe")).map(|_| p)
}

/// Same as clicking the cross of the main Steam window: Steam stays in the notification area.
/// Only a visible window titled exactly "Steam", owned by Steam. Returns true if there was one.
pub fn close_window(send: bool) -> bool {
    use windows::Win32::Foundation::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> windows::core::BOOL {
        let mut b = [0u16; 16];
        if IsWindowVisible(h).as_bool() {
            let n = GetWindowTextW(h, &mut b);
            if String::from_utf16_lossy(&b[..n as usize]) == "Steam" {
                (*(lp.0 as *mut Vec<HWND>)).push(h);
            }
        }
        windows::core::BOOL(1)
    }
    let mut found: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    found.retain(|h| owner(*h).is_some_and(|p| p.ends_with("\\steam.exe") || p.ends_with("\\steamwebhelper.exe")));
    if send {
        for h in &found {
            let _ = unsafe { PostMessageW(Some(*h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }
    !found.is_empty()
}

fn owner(h: windows::Win32::Foundation::HWND) -> Option<String> {
    let mut pid = 0;
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, Some(&mut pid)) };
    crate::winmgr::process_path(pid)
}

// StateFlags of appmanifest_*.acf
const PAUSED: u32 = 512;
const WORKING: u32 = 256 | 1024 | 65536 | 131072 | 262144 | 524288 | 1048576 | 2097152 | 4194304;

fn is_working(flags: u32) -> bool {
    flags & PAUSED == 0 && flags & WORKING != 0
}

/// A game being downloaded or updated, as written by Steam in its own files (Workshop downloads are not listed there).
pub fn downloading(root: &Path) -> bool {
    crate::games::steam_libs(root).iter().any(|lib| {
        std::fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("appmanifest_")
                && n.ends_with(".acf")
                && std::fs::read_to_string(e.path()).is_ok_and(|s| vdf_pairs(&s).iter().any(|(k, v)| k == "StateFlags" && v.parse().is_ok_and(is_working)))
        })
    })
}

/// What stops Steam from being closed after a game. None = it can be closed.
#[derive(Clone, Copy, Default, Debug)]
pub struct Situation {
    pub asked: bool,
    pub opened_by_us: bool,
    pub game_running: bool,
    pub window_open: bool,
    pub downloading: bool,
}

#[derive(PartialEq, Debug)]
pub enum Quit {
    Yes,
    /// a download is going on: look again later
    Later,
    No,
}

pub fn may_quit(s: Situation) -> Quit {
    if !s.asked || !s.opened_by_us || s.game_running || s.window_open {
        Quit::No
    } else if s.downloading {
        Quit::Later
    } else {
        Quit::Yes
    }
}

/// Clean exit requested from Steam itself.
pub fn shutdown(root: &Path) -> Result<(), String> {
    let exe = root.join("steam.exe");
    crate::util::spawn_detached(&exe.to_string_lossy(), &["-shutdown"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_of_a_download() {
        assert!(!is_working(4) && !is_working(6), "installed, or update waiting");
        assert!(is_working(1026) && is_working(4 | 2 | 1048576));
        assert!(!is_working(1026 | 512), "paused");
    }

    #[test]
    fn steam_is_only_closed_when_everything_allows_it() {
        let ok = Situation { asked: true, opened_by_us: true, ..Default::default() };
        assert_eq!(may_quit(ok), Quit::Yes);
        assert_eq!(may_quit(Situation { downloading: true, ..ok }), Quit::Later);
        for s in [Situation { asked: false, ..ok }, Situation { opened_by_us: false, ..ok }, Situation { game_running: true, ..ok }, Situation { window_open: true, ..ok }] {
            assert_eq!(may_quit(s), Quit::No);
        }
    }
}
