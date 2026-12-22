//! Discord Rich Presence through the local pipe of the Discord app (documented RPC protocol, no account, no token).
//! A thread of its own: Discord closed, started later or restarted never slows down nor disturbs the app.

use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

/// Discord application of MY CONTROL CENTER, shared by every installed copy: nobody has anything to set up.
/// An application ID is public (it is not the token nor the client secret).
pub const APP_ID: &str = "1585034923012788297";
/// Opened by a click on the text or on the button of the profile card.
const PAGE: &str = "https://github.com/Tauwni/my-control-center";

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// What the app wants to show.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Wanted {
    /// empty = feature off (or simulation mode)
    pub app_id: String,
    /// None = nothing shown: a game is running, Discord shows it by itself
    pub text: Option<String>,
    /// label of the button to the GitHub page (32 characters at most)
    pub button: String,
}

/// Application IDs are 17 to 20 digits.
pub fn valid_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

struct Pipe(File);

impl Pipe {
    fn open(prefix: &str) -> Option<Self> {
        (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!("{prefix}{i}")).ok()).map(Pipe)
    }
    fn send(&mut self, op: u32, v: &Value) -> Result<(), String> {
        let body = v.to_string();
        let mut b = Vec::with_capacity(8 + body.len());
        b.extend(op.to_le_bytes());
        b.extend((body.len() as u32).to_le_bytes());
        b.extend(body.as_bytes());
        self.0.write_all(&b).map_err(|e| e.to_string())
    }
    fn waiting(&self) -> Result<u32, String> {
        let mut n = 0;
        let h = windows::Win32::Foundation::HANDLE(self.0.as_raw_handle());
        unsafe { windows::Win32::System::Pipes::PeekNamedPipe(h, None, 0, None, Some(&mut n), None) }.map_err(|e| e.message())?;
        Ok(n)
    }
    /// Next message if there is one. Never waits for a Discord that says nothing.
    fn next(&mut self) -> Result<Option<(u32, Value)>, String> {
        if self.waiting()? < 8 {
            return Ok(None);
        }
        let mut h = [0u8; 8];
        self.0.read_exact(&mut h).map_err(|e| e.to_string())?;
        let op = u32::from_le_bytes(h[..4].try_into().unwrap());
        let len = u32::from_le_bytes(h[4..].try_into().unwrap());
        if len > 65536 {
            return Err("message trop long".into());
        }
        let end = Instant::now() + Duration::from_secs(2);
        while self.waiting()? < len {
            if Instant::now() > end {
                return Err("message incomplet".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut b = vec![0u8; len as usize];
        self.0.read_exact(&mut b).map_err(|e| e.to_string())?;
        Ok(Some((op, serde_json::from_slice(&b).unwrap_or(Value::Null))))
    }
}

enum End {
    /// Discord closed or restarted, or other settings
    Retry,
    /// Discord does not know this application ID: useless to insist
    Refused(String),
}

/// One connection, from the handshake until something ends it. `status` receives what the settings page shows.
fn session(mut p: Pipe, id: &str, wanted: &impl Fn() -> Option<Wanted>, status: &impl Fn(&str), step: Duration) -> End {
    if p.send(HANDSHAKE, &json!({"v": 1, "client_id": id})).is_err() {
        return End::Retry;
    }
    let (start, mut ready, mut shown, mut nonce) = (Instant::now(), false, None::<Option<String>>, 0u64);
    loop {
        loop {
            match p.next() {
                Ok(Some((FRAME, v))) if v["evt"] == "READY" => {
                    ready = true;
                    status("connected");
                }
                Ok(Some((FRAME, v))) if v["evt"] == "ERROR" => crate::logger::warn("discord", format!("Discord : {}", v["data"]["message"].as_str().unwrap_or("erreur"))),
                Ok(Some((PING, v))) => {
                    let _ = p.send(PONG, &v);
                }
                Ok(Some((CLOSE, v))) => {
                    let m = v["message"].as_str().unwrap_or("connexion fermée").to_string();
                    return if v["code"] == 4000 { End::Refused(m) } else { End::Retry };
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => return End::Retry,
            }
        }
        if !ready && start.elapsed() > Duration::from_secs(10) {
            return End::Retry;
        }
        let Some(w) = wanted() else { return End::Retry };
        let off = w.app_id != id;
        let text = if off { None } else { w.text };
        let button = w.button;
        if ready && shown.as_ref() != Some(&text) {
            nonce += 1;
            let activity = text.as_ref().map(|t| json!({"details": t, "details_url": PAGE, "buttons": [{"label": button, "url": PAGE}]}));
            let m = json!({"cmd": "SET_ACTIVITY", "nonce": nonce.to_string(), "args": {"pid": std::process::id(), "activity": activity}});
            if p.send(FRAME, &m).is_err() {
                return End::Retry;
            }
            shown = Some(text);
        }
        if off {
            return End::Retry; // presence cleared just above; closing the pipe clears it too
        }
        std::thread::sleep(step);
    }
}

/// Runs for the life of the app. `wanted` returns None when the app closes.
pub fn run(wanted: impl Fn() -> Option<Wanted>, status: impl Fn(&str)) {
    let prefix = std::env::var("MCC_DISCORD_PIPE").unwrap_or_else(|_| r"\\.\pipe\discord-ipc-".into());
    let mut refused = String::new();
    while let Some(w) = wanted() {
        if w.app_id.is_empty() {
            status("off");
        } else if !valid_id(&w.app_id) {
            status("bad_id");
        } else if w.app_id == refused {
            status("refused");
        } else if let Some(p) = Pipe::open(&prefix) {
            if let End::Refused(m) = session(p, &w.app_id, &wanted, &status, Duration::from_secs(1)) {
                crate::logger::warn("discord", format!("Identifiant d'application refusé par Discord : {m}"));
                refused = w.app_id;
            }
        } else {
            status("closed");
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc, Mutex};
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::*;

    const ID: &str = "123456789012345678";

    /// A Discord that answers `hello` to the handshake, reports what it receives, and leaves after `quit_after` messages.
    fn fake(name: &str, hello: (u32, Value), quit_after: usize) -> (String, mpsc::Receiver<Value>) {
        use std::os::windows::io::FromRawHandle;
        let prefix = format!(r"\\.\pipe\mcc-test-{name}-{}-", std::process::id());
        let (tx, rx) = mpsc::channel();
        let h = unsafe { CreateNamedPipeW(&HSTRING::from(format!("{prefix}0")), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 4096, 4096, 0, None) };
        assert!(!h.is_invalid());
        let h = h.0 as usize;
        std::thread::spawn(move || unsafe {
            let h = windows::Win32::Foundation::HANDLE(h as *mut _);
            let mut p = Pipe(File::from_raw_handle(h.0));
            while p.waiting().is_err() {
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut n = 0;
            while n < quit_after {
                match p.next() {
                    Ok(Some((op, v))) => {
                        n += 1;
                        let _ = tx.send(v);
                        if op == HANDSHAKE {
                            let _ = p.send(hello.0, &hello.1);
                            let _ = p.send(PING, &json!({"x": 1}));
                        }
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(5)),
                    Err(_) => return,
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        });
        (prefix, rx)
    }

    #[test]
    fn shows_clears_during_a_game_and_shows_again() {
        let (prefix, rx) = fake("full", (FRAME, json!({"cmd": "DISPATCH", "evt": "READY"})), 5);
        let want = Arc::new(Mutex::new(Wanted { app_id: ID.into(), text: Some("Sur le launcher".into()), button: "Voir sur GitHub".into() }));
        let w2 = want.clone();
        let t = std::thread::spawn(move || session(Pipe::open(&prefix).unwrap(), ID, &|| Some(w2.lock().unwrap().clone()), &|_| {}, Duration::from_millis(5)));
        let get = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(get()["client_id"], ID);
        assert_eq!(get(), json!({"x": 1}), "ping answered");
        let shown = get();
        assert_eq!((&shown["cmd"], &shown["args"]["activity"]["details"]), (&json!("SET_ACTIVITY"), &json!("Sur le launcher")));
        assert_eq!(shown["args"]["activity"]["details_url"], PAGE);
        assert_eq!(shown["args"]["activity"]["buttons"], json!([{"label": "Voir sur GitHub", "url": PAGE}]));
        want.lock().unwrap().text = None;
        assert!(get()["args"]["activity"].is_null());
        want.lock().unwrap().text = Some("Sur le launcher".into());
        assert_eq!(get()["args"]["activity"]["details"], "Sur le launcher");
        // the fake Discord closes here: the session ends by itself, without error
        assert!(matches!(t.join().unwrap(), End::Retry));
    }

    #[test]
    fn unknown_application() {
        let (prefix, _rx) = fake("bad", (CLOSE, json!({"code": 4000, "message": "Invalid Client ID"})), 1);
        let r = session(Pipe::open(&prefix).unwrap(), ID, &|| Some(Wanted { app_id: ID.into(), text: None, button: String::new() }), &|_| {}, Duration::from_millis(5));
        assert!(matches!(r, End::Refused(m) if m == "Invalid Client ID"));
    }

    #[test]
    fn discord_closed_and_ids() {
        assert!(Pipe::open(r"\\.\pipe\mcc-test-nobody-").is_none());
        assert!(valid_id(ID) && !valid_id("123") && !valid_id("12345678901234567a"));
    }
}
