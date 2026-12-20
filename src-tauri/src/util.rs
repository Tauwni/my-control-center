//! Small shared helpers: hidden process execution, paths, time.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// CREATE_NO_WINDOW: never flash a console window when running helper commands.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Run a program without a console window and capture stdout (lossy UTF-8).
pub fn run_hidden(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("{program} a échoué ({})", out.status)
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Run a PowerShell snippet (no profile, hidden) and return stdout.
/// Output is forced to UTF-8 so accents survive.
pub fn powershell(script: &str) -> Result<String, String> {
    let full = format!(
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $ProgressPreference='SilentlyContinue'; {script}"
    );
    run_hidden(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &full],
    )
}

/// Start a detached program (does not wait).
pub fn spawn_detached(program: &str, args: &[&str]) -> Result<(), String> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{program}: {e}"))
}

/// Open a URI / file with the shell (steam://, ms-settings:, http(s), exe...).
pub fn shell_open(target: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op = HSTRING::from("open");
    let file = HSTRING::from(target);
    let r = unsafe {
        ShellExecuteW(None, &op, &file, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Impossible d'ouvrir {target} (code {})", r.0 as isize))
    }
}

/// Open an executable elevated (UAC prompt shown to the user).
pub fn shell_runas(exe: &str, args: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op = HSTRING::from("runas");
    let file = HSTRING::from(exe);
    let params = HSTRING::from(args);
    let r = unsafe { ShellExecuteW(None, &op, &file, &params, PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Lancement de {exe} refusé ou impossible (code {})", r.0 as isize))
    }
}

/// Run a PowerShell script elevated (Windows shows its UAC prompt) and wait for it.
/// The script's text output is read back through a result file.
/// Err if the user declines the prompt or the script times out.
pub fn powershell_elevated(script: &str, timeout_ms: u32) -> Result<String, String> {
    use base64::Engine;
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let out_file = app_data_dir().join(format!("elevated-{}.txt", now_ms()));
    let _ = std::fs::remove_file(&out_file);
    let full = format!(
        "$ProgressPreference='SilentlyContinue'; $__o = & {{ {script} }} 2>&1 | Out-String; Set-Content -LiteralPath '{}' -Value $__o -Encoding UTF8",
        out_file.display().to_string().replace('\'', "''")
    );
    let utf16: Vec<u8> = full.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let params = HSTRING::from(format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {encoded}"));

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: w!("powershell.exe"),
        lpParameters: windows::core::PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }.map_err(|_| "Autorisation administrateur refusée ou impossible".to_string())?;
    if info.hProcess.is_invalid() {
        return Err("Processus administrateur introuvable".into());
    }
    let waited = unsafe { WaitForSingleObject(info.hProcess, timeout_ms) };
    let mut code = 0u32;
    unsafe {
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
    }
    if waited != WAIT_OBJECT_0 {
        return Err("Délai dépassé pour l'opération administrateur".into());
    }
    let text = std::fs::read(&out_file).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()).unwrap_or_default();
    let _ = std::fs::remove_file(&out_file);
    if code != 0 && text.trim().is_empty() {
        return Err(format!("L'opération administrateur a échoué (code {code})"));
    }
    Ok(text)
}

/// Start a program from a full command line ("C:\x\a.exe" --flag ...), not elevated, detached.
pub fn spawn_command_line(cmdline: &str) -> Result<(), String> {
    let (exe, args) = split_command_line(cmdline);
    if exe.is_empty() {
        return Err("Ligne de commande vide".into());
    }
    let mut c = Command::new(&exe);
    if !args.is_empty() {
        c.raw_arg(&args);
    }
    if let Some(dir) = std::path::Path::new(&exe).parent() {
        c.current_dir(dir);
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|e| format!("{exe}: {e}"))
}

/// Split a Windows command line into (program, rest-of-arguments).
pub fn split_command_line(cmdline: &str) -> (String, String) {
    let s = cmdline.trim();
    if let Some(rest) = s.strip_prefix('"') {
        match rest.find('"') {
            Some(i) => (rest[..i].to_string(), rest[i + 1..].trim().to_string()),
            None => (rest.to_string(), String::new()),
        }
    } else {
        match s.find(' ') {
            Some(i) => (s[..i].to_string(), s[i + 1..].trim().to_string()),
            None => (s.to_string(), String::new()),
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let p = PathBuf::from(base).join("MyControlCenter");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Is a process with this image name (case-insensitive, with or without .exe) running?
pub fn running_process_names() -> Vec<String> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
    let mut sys = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()));
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

pub fn is_admin() -> bool {
    powershell("([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)")
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}
