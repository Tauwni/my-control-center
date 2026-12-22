//! One copy of the app at a time per data folder: two copies would restore the driver settings under each other's feet
//! and count the same electricity twice. A second start only brings the first window to the front.

use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, CloseHandle, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject, INFINITE};

fn name(what: &str) -> HSTRING {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    crate::util::app_data_dir().to_string_lossy().to_lowercase().hash(&mut h);
    HSTRING::from(format!("Local\\MyControlCenter-{what}-{:x}", h.finish()))
}

fn show_event() -> Option<HANDLE> {
    unsafe { CreateEventW(None, false, false, &name("show")).ok() }
}

/// false = another copy is running (it has been asked to show itself). An update or a restart as administrator
/// starts the new copy while the old one is still closing: wait for it a little.
pub fn acquire() -> bool {
    for _ in 0..24 {
        unsafe {
            match CreateMutexW(None, false, &name("one")) {
                Ok(h) if GetLastError() != ERROR_ALREADY_EXISTS => {
                    let _ = h; // kept open until the process ends
                    return true;
                }
                Ok(h) => {
                    let _ = CloseHandle(h);
                }
                Err(_) => {} // owned by a copy running as administrator
            }
        }
        if let Some(e) = show_event() {
            unsafe {
                let _ = SetEvent(e);
                let _ = CloseHandle(e);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    false
}

/// Calls `show` each time another copy is started.
pub fn on_second_start(show: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let Some(e) = show_event() else { return };
        while unsafe { WaitForSingleObject(e, INFINITE) }.0 == 0 {
            show();
        }
    });
}
