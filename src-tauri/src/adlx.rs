//! AMD settings through ADLX, AMD's official SDK (amdadlx64.dll, installed with the Radeon driver).
//! The interfaces are C vtables; the slot numbers below come from the SDK's public headers
//! (GPUOpen-LibrariesAndSDKs/ADLX, SDK/Include/ISystem.h, I3DSettings*.h, IPerformanceMonitoring.h).
//! These are the same "Global Graphics" settings as AMD Software: Adrenalin Edition.
//! Nothing here writes registry keys or hardware registers.

use serde::Serialize;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, OnceLock};
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type Obj = *mut c_void;
fn ok(r: i32) -> bool {
    r == 0 || r == 1 || r == 2 // ADLX_OK, ALREADY_ENABLED, ALREADY_INITIALIZED
}
fn err(r: i32) -> String {
    match r {
        3 => "échec".into(),
        4 => "valeur refusée".into(),
        9 => "introuvable".into(),
        12 => "non supporté par ce GPU/pilote".into(),
        14 => "GPU inactif".into(),
        18 => "désactivé (une autre option est active)".into(),
        x => format!("code ADLX {x}"),
    }
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct IntRange {
    min: i32,
    max: i32,
    step: i32,
}

unsafe fn slot(o: Obj, i: usize) -> *const c_void {
    let vtbl = *(o as *const *const *const c_void);
    *vtbl.add(i)
}
macro_rules! call {
    ($o:expr, $i:expr, fn($($t:ty),*) $(, $a:expr)*) => {{
        let f: extern "C" fn(Obj $(, $t)*) -> i32 = std::mem::transmute(slot($o, $i));
        f($o $(, $a)*)
    }};
}
unsafe fn release(o: Obj) {
    if !o.is_null() {
        call!(o, 1, fn());
    }
}

// IADLX3DSettingsServices slots
const S_ANTILAG: usize = 3;
const S_CHILL: usize = 4;
const S_BOOST: usize = 5;
const S_SHARPEN: usize = 6;
const S_ESYNC: usize = 7;
const S_VSYNC: usize = 8;
const S_FRTC: usize = 9;
const S_RSR: usize = 14; // no GPU argument
const S_SHADER: usize = 15;
const S_AFMF: usize = 17; // IADLX3DSettingsServices1, no GPU argument

struct Adlx {
    gpu: Obj,
    gpu_name: String,
    s3d: Obj,
    s3d1: Obj,
    perf: Obj,
    version: String,
}
unsafe impl Send for Adlx {}

static ADLX: OnceLock<Mutex<Result<Adlx, String>>> = OnceLock::new();

fn init() -> Result<Adlx, String> {
    unsafe {
        let lib = LoadLibraryW(w!("amdadlx64.dll")).map_err(|_| "amdadlx64.dll absent (pilote AMD non installé)".to_string())?;
        let q = GetProcAddress(lib, s!("ADLXQueryFullVersion")).ok_or("ADLXQueryFullVersion absent")?;
        let initf = GetProcAddress(lib, s!("ADLXInitialize")).ok_or("ADLXInitialize absent")?;
        let qv: extern "C" fn(*mut u64) -> i32 = std::mem::transmute(q);
        let mut ver = 0u64;
        if !ok(qv(&mut ver)) {
            return Err("version ADLX illisible".into());
        }
        let initf: extern "C" fn(u64, *mut Obj) -> i32 = std::mem::transmute(initf);
        let mut sys: Obj = std::ptr::null_mut();
        let r = initf(ver, &mut sys);
        if !ok(r) || sys.is_null() {
            return Err(format!("initialisation ADLX : {}", err(r)));
        }
        // IADLXSystem has no Acquire/Release: slot 1 = GetGPUs, 7 = Get3DSettingsServices, 9 = GetPerformanceMonitoringServices
        let mut list: Obj = std::ptr::null_mut();
        let r = call!(sys, 1, fn(*mut Obj), &mut list);
        if !ok(r) || list.is_null() {
            return Err(format!("liste des GPU : {}", err(r)));
        }
        let size: extern "C" fn(Obj) -> u32 = std::mem::transmute(slot(list, 3));
        let n = size(list);
        let mut gpu: Obj = std::ptr::null_mut();
        let mut gpu_name = String::new();
        for i in 0..n {
            let mut g: Obj = std::ptr::null_mut();
            if ok(call!(list, 11, fn(u32, *mut Obj), i, &mut g)) && !g.is_null() {
                let mut name: *const c_char = std::ptr::null();
                call!(g, 7, fn(*mut *const c_char), &mut name);
                let nm = if name.is_null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().to_string() };
                let mut ext = 0u8;
                call!(g, 6, fn(*mut u8), &mut ext);
                // prefer the discrete GPU
                if gpu.is_null() || ext != 0 {
                    if !gpu.is_null() {
                        release(gpu);
                    }
                    gpu = g;
                    gpu_name = nm;
                } else {
                    release(g);
                }
            }
        }
        release(list);
        if gpu.is_null() {
            return Err("aucun GPU AMD vu par ADLX".into());
        }
        let mut s3d: Obj = std::ptr::null_mut();
        let r = call!(sys, 7, fn(*mut Obj), &mut s3d);
        if !ok(r) {
            return Err(format!("services 3D : {}", err(r)));
        }
        let mut s3d1: Obj = std::ptr::null_mut();
        let iid1: Vec<u16> = "IADLX3DSettingsServices1\0".encode_utf16().collect();
        if !ok(call!(s3d, 2, fn(*const u16, *mut Obj), iid1.as_ptr(), &mut s3d1)) {
            s3d1 = std::ptr::null_mut();
        }
        let mut perf: Obj = std::ptr::null_mut();
        if !ok(call!(sys, 9, fn(*mut Obj), &mut perf)) {
            perf = std::ptr::null_mut();
        }
        let version = format!("{}.{}.{}", ver >> 48, (ver >> 32) & 0xffff, (ver >> 16) & 0xffff);
        Ok(Adlx { gpu, gpu_name, s3d, s3d1, perf, version })
    }
}

fn with<T>(f: impl FnOnce(&Adlx) -> Result<T, String>) -> Result<T, String> {
    let m = ADLX.get_or_init(|| Mutex::new(init()));
    let g = m.lock().unwrap();
    match &*g {
        Ok(a) => f(a),
        Err(e) => Err(e.clone()),
    }
}

/// One AMD setting as shown in the interface.
#[derive(Serialize, Clone, Default, Debug)]
pub struct Setting {
    pub id: String,
    pub supported: bool,
    pub enabled: bool,
    /// main value (sharpness %, FPS target, Boost min resolution %, Chill max FPS, Anti-Lag level, VSync mode)
    pub value: Option<i32>,
    /// second value (Chill min FPS)
    pub value2: Option<i32>,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub error: String,
}

#[derive(Serialize, Clone, Default)]
pub struct AdlxStatus {
    pub available: bool,
    pub error: String,
    pub version: String,
    pub gpu: String,
    pub settings: Vec<Setting>,
}

unsafe fn get_iface(a: &Adlx, id: &str) -> Result<Obj, String> {
    let mut o: Obj = std::ptr::null_mut();
    let r = match id {
        "anti_lag" => call!(a.s3d, S_ANTILAG, fn(Obj, *mut Obj), a.gpu, &mut o),
        "chill" => call!(a.s3d, S_CHILL, fn(Obj, *mut Obj), a.gpu, &mut o),
        "boost" => call!(a.s3d, S_BOOST, fn(Obj, *mut Obj), a.gpu, &mut o),
        "sharpening" => call!(a.s3d, S_SHARPEN, fn(Obj, *mut Obj), a.gpu, &mut o),
        "enhanced_sync" => call!(a.s3d, S_ESYNC, fn(Obj, *mut Obj), a.gpu, &mut o),
        "vsync" => call!(a.s3d, S_VSYNC, fn(Obj, *mut Obj), a.gpu, &mut o),
        "frtc" => call!(a.s3d, S_FRTC, fn(Obj, *mut Obj), a.gpu, &mut o),
        "rsr" => call!(a.s3d, S_RSR, fn(*mut Obj), &mut o),
        "shader_cache" => call!(a.s3d, S_SHADER, fn(Obj, *mut Obj), a.gpu, &mut o),
        "afmf" if !a.s3d1.is_null() => call!(a.s3d1, S_AFMF, fn(*mut Obj), &mut o),
        "afmf" => 12,
        _ => return Err(format!("réglage inconnu {id}")),
    };
    if !ok(r) || o.is_null() {
        return Err(err(r));
    }
    Ok(o)
}

/// Slots per interface: (is_enabled, set_enabled, range, get_value, set_value, get_value2, set_value2)
fn layout(id: &str) -> (usize, usize, Option<usize>, Option<usize>, Option<usize>, Option<usize>, Option<usize>) {
    match id {
        "anti_lag" | "enhanced_sync" | "afmf" => (4, 5, None, None, None, None, None),
        // Chill: GetFPSRange 5, GetMinFPS 6, GetMaxFPS 7, SetEnabled 8, SetMinFPS 9, SetMaxFPS 10
        "chill" => (4, 8, Some(5), Some(7), Some(10), Some(6), Some(9)),
        // Boost / Sharpening / FRTC: range 5, get 6, SetEnabled 7, set 8
        "boost" | "sharpening" | "frtc" => (4, 7, Some(5), Some(6), Some(8), None, None),
        // RSR: SetEnabled 5, GetSharpnessRange 6, GetSharpness 7, SetSharpness 8
        "rsr" => (4, 5, Some(6), Some(7), Some(8), None, None),
        // VSync: IsEnabled 4, GetMode 5, SetMode 6 (no SetEnabled)
        "vsync" => (4, usize::MAX, None, Some(5), Some(6), None, None),
        _ => (4, 5, None, None, None, None, None),
    }
}

pub const IDS: &[&str] = &["anti_lag", "chill", "boost", "sharpening", "rsr", "afmf", "frtc", "enhanced_sync", "vsync"];

unsafe fn read(a: &Adlx, id: &str) -> Setting {
    let mut s = Setting { id: id.into(), ..Default::default() };
    let o = match get_iface(a, id) {
        Ok(o) => o,
        Err(e) => {
            s.error = e;
            return s;
        }
    };
    let mut b = 0u8;
    s.supported = ok(call!(o, 3, fn(*mut u8), &mut b)) && b != 0;
    if s.supported {
        let (is_en, _, range, get, _, get2, _) = layout(id);
        let mut e = 0u8;
        if ok(call!(o, is_en, fn(*mut u8), &mut e)) {
            s.enabled = e != 0;
        }
        if let Some(i) = range {
            let mut r = IntRange::default();
            if ok(call!(o, i, fn(*mut IntRange), &mut r)) {
                (s.min, s.max, s.step) = (r.min, r.max, r.step.max(1));
            }
        }
        let mut v = 0i32;
        if let Some(i) = get {
            if ok(call!(o, i, fn(*mut i32), &mut v)) {
                s.value = Some(v);
            }
        }
        if let Some(i) = get2 {
            if ok(call!(o, i, fn(*mut i32), &mut v)) {
                s.value2 = Some(v);
            }
        }
        if id == "anti_lag" {
            // IADLX3DAntiLag1: GetLevel 6 (0 = Anti-Lag, 1 = Anti-Lag 2)
            let iid: Vec<u16> = "IADLX3DAntiLag1\0".encode_utf16().collect();
            let mut o1: Obj = std::ptr::null_mut();
            if ok(call!(o, 2, fn(*const u16, *mut Obj), iid.as_ptr(), &mut o1)) && !o1.is_null() {
                if ok(call!(o1, 6, fn(*mut i32), &mut v)) {
                    s.value = Some(v);
                    (s.min, s.max, s.step) = (0, 1, 1);
                }
                release(o1);
            }
        }
        if id == "vsync" {
            (s.min, s.max, s.step) = (0, 3, 1);
        }
    }
    release(o);
    s
}

pub fn status() -> AdlxStatus {
    match with(|a| unsafe { Ok((a.version.clone(), a.gpu_name.clone(), IDS.iter().map(|id| read(a, id)).collect::<Vec<_>>())) }) {
        Ok((version, gpu, settings)) => AdlxStatus { available: true, version, gpu, settings, ..Default::default() },
        Err(e) => AdlxStatus { error: e, ..Default::default() },
    }
}

pub fn get(id: &str) -> Result<Setting, String> {
    with(|a| unsafe { Ok(read(a, id)) })
}

/// field: "enabled" (0/1), "value", "value2".
pub fn set(id: &str, field: &str, value: i32) -> Result<(), String> {
    with(|a| unsafe {
        let o = get_iface(a, id)?;
        let (_, set_en, _, _, set_v, _, set_v2) = layout(id);
        let r = match field {
            "enabled" if id == "vsync" => call!(o, 6, fn(i32), if value != 0 { 3 } else { 1 }),
            "enabled" => call!(o, set_en, fn(u8), (value != 0) as u8),
            "value" if id == "anti_lag" => {
                let iid: Vec<u16> = "IADLX3DAntiLag1\0".encode_utf16().collect();
                let mut o1: Obj = std::ptr::null_mut();
                let r = call!(o, 2, fn(*const u16, *mut Obj), iid.as_ptr(), &mut o1);
                if ok(r) && !o1.is_null() {
                    let r2 = call!(o1, 7, fn(i32), value.clamp(0, 1));
                    release(o1);
                    r2
                } else {
                    12
                }
            }
            "value" => match set_v {
                Some(i) => call!(o, i, fn(i32), value),
                None => 12,
            },
            "value2" => match set_v2 {
                Some(i) => call!(o, i, fn(i32), value),
                None => 12,
            },
            _ => 4,
        };
        release(o);
        if ok(r) {
            Ok(())
        } else {
            Err(format!("{id} : {}", err(r)))
        }
    })
}

pub fn reset_shader_cache() -> Result<(), String> {
    with(|a| unsafe {
        let o = get_iface(a, "shader_cache")?;
        let r = call!(o, 4, fn());
        release(o);
        if ok(r) {
            Ok(())
        } else {
            Err(err(r))
        }
    })
}

/// FPS of the 3D application in the foreground, measured by the AMD driver (None when no game).
pub fn current_fps() -> Option<i32> {
    with(|a| unsafe {
        if a.perf.is_null() {
            return Err(String::new());
        }
        let mut f: Obj = std::ptr::null_mut();
        if !ok(call!(a.perf, 20, fn(*mut Obj), &mut f)) || f.is_null() {
            return Err(String::new());
        }
        let mut v = -1i32;
        let r = call!(f, 4, fn(*mut i32), &mut v);
        release(f);
        if ok(r) && v >= 0 {
            Ok(v)
        } else {
            Err(String::new())
        }
    })
    .ok()
}

/// Values of the given settings, to put them back later: (id, field, value).
pub fn snapshot(ids: &[String]) -> Vec<(String, String, i32)> {
    let mut out = vec![];
    for id in ids {
        if let Ok(s) = get(id) {
            if !s.supported {
                continue;
            }
            if id == "vsync" {
                if let Some(v) = s.value {
                    out.push((id.clone(), "mode".into(), v));
                }
                continue;
            }
            out.push((id.clone(), "enabled".into(), s.enabled as i32));
            if let Some(v) = s.value {
                out.push((id.clone(), "value".into(), v));
            }
            if let Some(v) = s.value2 {
                out.push((id.clone(), "value2".into(), v));
            }
        }
    }
    out
}

/// Put back a snapshot (values first, then on/off state).
/// The driver only accepts values while the feature is on: features that were on are switched
/// on first and get their values; features that were off are simply switched off (their
/// values are kept when the driver allows it).
pub fn restore(snap: &[(String, String, i32)]) -> Vec<String> {
    let mut errs = vec![];
    let mut ids: Vec<&String> = vec![];
    for (id, _, _) in snap {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    for id in ids {
        let rows: Vec<&(String, String, i32)> = snap.iter().filter(|s| &s.0 == id).collect();
        if let Some(m) = rows.iter().find(|s| s.1 == "mode") {
            if let Err(e) = set_vsync_mode(m.2) {
                errs.push(e);
            }
            continue;
        }
        let on = rows.iter().find(|s| s.1 == "enabled").map(|s| s.2 != 0).unwrap_or(false);
        if on {
            if let Err(e) = set(id, "enabled", 1) {
                errs.push(e);
            }
        }
        for r in rows.iter().filter(|s| s.1 == "value" || s.1 == "value2") {
            if let Err(e) = set(id, &r.1, r.2) {
                if on {
                    errs.push(e);
                }
            }
        }
        if !on {
            if let Err(e) = set(id, "enabled", 0) {
                errs.push(e);
            }
        }
    }
    errs
}

/// Name shown to the user.
fn label(id: &str) -> &str {
    match id {
        "anti_lag" => "Anti-Lag",
        "chill" => "Radeon Chill",
        "boost" => "Radeon Boost",
        "sharpening" => "Netteté de l'image",
        "rsr" => "Radeon Super Resolution",
        "afmf" => "Fluid Motion Frames",
        "frtc" => "Limiteur de FPS",
        "enhanced_sync" => "Enhanced Sync",
        "vsync" => "Synchro verticale",
        _ => id,
    }
}

/// Settings whose requested value is not the one the driver reports after the write.
pub fn differences(asked: &[(String, String, i32)], read: &[(String, String, i32)]) -> Vec<String> {
    asked
        .iter()
        .filter_map(|(id, field, want)| {
            let got = read.iter().find(|r| &r.0 == id && (&r.1 == field || (r.1 == "mode" && field == "value"))).map(|r| r.2);
            match got {
                Some(v) if v == *want => None,
                Some(_) => Some(label(id).to_string()),
                None => Some(format!("{} (non pris en charge)", label(id))),
            }
        })
        .fold(Vec::new(), |mut v, s| {
            if !v.contains(&s) {
                v.push(s);
            }
            v
        })
}

/// Apply settings chosen by the user: on/off first, then values. Returns the errors.
pub fn apply(list: &[(String, String, i32)]) -> Vec<String> {
    restore(list)
}

pub fn set_vsync_mode(mode: i32) -> Result<(), String> {
    set("vsync", "value", mode.clamp(0, 3))
}

/// Live GPU readings from the AMD driver (no administrator rights needed).
#[derive(Serialize, Clone, Default, Debug)]
pub struct GpuMetrics {
    pub usage: Option<f64>,
    pub clock: Option<f64>,
    pub mem_clock: Option<f64>,
    pub temp: Option<f64>,
    pub hotspot: Option<f64>,
    pub power: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub vram_mb: Option<f64>,
}

pub fn gpu_metrics() -> Option<GpuMetrics> {
    with(|a| unsafe {
        if a.perf.is_null() {
            return Err(String::new());
        }
        let mut m: Obj = std::ptr::null_mut();
        // IADLXPerformanceMonitoringServices::GetCurrentGPUMetrics = slot 18
        if !ok(call!(a.perf, 18, fn(Obj, *mut Obj), a.gpu, &mut m)) || m.is_null() {
            return Err(String::new());
        }
        let d = |slot: usize| -> Option<f64> {
            let mut v = 0f64;
            ok(call!(m, slot, fn(*mut f64), &mut v)).then_some(v)
        };
        let i = |slot: usize| -> Option<f64> {
            let mut v = 0i32;
            ok(call!(m, slot, fn(*mut i32), &mut v)).then_some(v as f64)
        };
        let r = GpuMetrics {
            usage: d(4),
            clock: i(5),
            mem_clock: i(6),
            temp: d(7).filter(|t| *t > 0.0),
            hotspot: d(8).filter(|t| *t > 0.0),
            power: d(10).filter(|p| *p > 0.0).or_else(|| d(9).filter(|p| *p > 0.0)),
            fan_rpm: i(11).filter(|f| *f >= 0.0),
            vram_mb: i(12),
        };
        release(m);
        Ok(r)
    })
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readback_differences() {
        let r = |a: &str, b: &str, v| (a.to_string(), b.to_string(), v);
        let asked = [r("frtc", "enabled", 1), r("frtc", "value", 177), r("chill", "enabled", 0), r("vsync", "value", 2)];
        assert!(differences(&asked, &[r("frtc", "enabled", 1), r("frtc", "value", 177), r("chill", "enabled", 0), r("vsync", "mode", 2)]).is_empty());
        assert_eq!(differences(&asked, &[r("frtc", "enabled", 0), r("frtc", "value", 177), r("vsync", "mode", 2)]).len(), 2);
    }
}
