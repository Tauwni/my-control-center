//! NVIDIA GPUs: live readings through NVML (nvml.dll, shipped with every GeForce/RTX driver,
//! documented by NVIDIA: https://docs.nvidia.com/deploy/nvml-api/). Read-only: MY CONTROL CENTER
//! never changes NVIDIA clocks, power limits or fans.

use serde::Serialize;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, OnceLock};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type Dev = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}

struct Nvml {
    dev: usize, // nvmlDevice_t of GPU 0
    temp: unsafe extern "system" fn(Dev, u32, *mut u32) -> i32,
    power: unsafe extern "system" fn(Dev, *mut u32) -> i32,
    clock: unsafe extern "system" fn(Dev, u32, *mut u32) -> i32,
    fan: unsafe extern "system" fn(Dev, *mut u32) -> i32,
    util: unsafe extern "system" fn(Dev, *mut Utilization) -> i32,
    mem: unsafe extern "system" fn(Dev, *mut Memory) -> i32,
    name: String,
    driver: String,
    power_limit_w: Option<f64>,
}

static NVML: OnceLock<Mutex<Result<Nvml, String>>> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn sym<T>(lib: windows::Win32::Foundation::HMODULE, name: &str) -> Result<T, String> {
    let c = format!("{name}\0");
    let p = GetProcAddress(lib, PCSTR(c.as_ptr())).ok_or(format!("{name} absent de nvml.dll"))?;
    Ok(std::mem::transmute_copy(&p))
}

fn load() -> Result<Nvml, String> {
    unsafe {
        let pf = std::env::var("ProgramFiles").unwrap_or_default();
        let candidates = ["nvml.dll".to_string(), format!(r"{pf}\NVIDIA Corporation\NVSMI\nvml.dll")];
        let lib = candidates
            .iter()
            .find_map(|p| LoadLibraryW(PCWSTR(wide(p).as_ptr())).ok())
            .ok_or("nvml.dll absent (pilote NVIDIA non installé)")?;
        let init: unsafe extern "system" fn() -> i32 = sym(lib, "nvmlInit_v2")?;
        let r = init();
        if r != 0 {
            return Err(format!("nvmlInit : code {r}"));
        }
        let by_index: unsafe extern "system" fn(u32, *mut Dev) -> i32 = sym(lib, "nvmlDeviceGetHandleByIndex_v2")?;
        let mut dev: Dev = std::ptr::null_mut();
        if by_index(0, &mut dev) != 0 || dev.is_null() {
            return Err("aucun GPU NVIDIA".into());
        }
        let get_name: unsafe extern "system" fn(Dev, *mut c_char, u32) -> i32 = sym(lib, "nvmlDeviceGetName")?;
        let mut buf = [0 as c_char; 96];
        let name = if get_name(dev, buf.as_mut_ptr(), 96) == 0 { CStr::from_ptr(buf.as_ptr()).to_string_lossy().to_string() } else { String::new() };
        let drv: unsafe extern "system" fn(*mut c_char, u32) -> i32 = sym(lib, "nvmlSystemGetDriverVersion")?;
        let mut b2 = [0 as c_char; 96];
        let driver = if drv(b2.as_mut_ptr(), 96) == 0 { CStr::from_ptr(b2.as_ptr()).to_string_lossy().to_string() } else { String::new() };
        let limit: Result<unsafe extern "system" fn(Dev, *mut u32) -> i32, _> = sym(lib, "nvmlDeviceGetPowerManagementLimit");
        let power_limit_w = limit.ok().and_then(|f| {
            let mut v = 0u32;
            (f(dev, &mut v) == 0).then_some(v as f64 / 1000.0)
        });
        Ok(Nvml {
            dev: dev as usize,
            temp: sym(lib, "nvmlDeviceGetTemperature")?,
            power: sym(lib, "nvmlDeviceGetPowerUsage")?,
            clock: sym(lib, "nvmlDeviceGetClockInfo")?,
            fan: sym(lib, "nvmlDeviceGetFanSpeed")?,
            util: sym(lib, "nvmlDeviceGetUtilizationRates")?,
            mem: sym(lib, "nvmlDeviceGetMemoryInfo")?,
            name,
            driver,
            power_limit_w,
        })
    }
}

fn with<T>(f: impl FnOnce(&Nvml) -> T) -> Result<T, String> {
    let m = NVML.get_or_init(|| Mutex::new(load()));
    let g = m.lock().unwrap();
    match &*g {
        Ok(n) => Ok(f(n)),
        Err(e) => Err(e.clone()),
    }
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct NvMetrics {
    pub usage: Option<f64>,
    pub temp: Option<f64>,
    pub power: Option<f64>,
    pub power_limit: Option<f64>,
    pub clock: Option<f64>,
    pub mem_clock: Option<f64>,
    pub fan_percent: Option<f64>,
    pub vram_used_mb: Option<f64>,
    pub vram_total_mb: Option<f64>,
}

pub fn metrics() -> Option<NvMetrics> {
    with(|n| unsafe {
        let d = n.dev as Dev;
        let u32v = |f: &dyn Fn(*mut u32) -> i32| {
            let mut v = 0u32;
            (f(&mut v) == 0).then_some(v as f64)
        };
        let mut u = Utilization::default();
        let mut m = Memory::default();
        let util_ok = (n.util)(d, &mut u) == 0;
        let mem_ok = (n.mem)(d, &mut m) == 0;
        NvMetrics {
            usage: util_ok.then_some(u.gpu as f64),
            temp: u32v(&|p| (n.temp)(d, 0, p)),
            power: u32v(&|p| (n.power)(d, p)).map(|mw| mw / 1000.0),
            power_limit: n.power_limit_w,
            clock: u32v(&|p| (n.clock)(d, 0, p)),
            mem_clock: u32v(&|p| (n.clock)(d, 2, p)),
            fan_percent: u32v(&|p| (n.fan)(d, p)),
            vram_used_mb: mem_ok.then_some(m.used as f64 / 1048576.0),
            vram_total_mb: mem_ok.then_some(m.total as f64 / 1048576.0),
        }
    })
    .ok()
}

#[derive(Serialize, Default)]
pub struct NvStatus {
    pub available: bool,
    pub error: String,
    pub name: String,
    pub driver: String,
    pub nvidia_app: String,
}

/// NVIDIA App (or the older GeForce Experience / Control Panel) for game settings.
pub fn nvidia_app() -> Option<std::path::PathBuf> {
    let pf = std::env::var("ProgramFiles").unwrap_or_default();
    [
        format!(r"{pf}\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe"),
        format!(r"{pf}\NVIDIA Corporation\NVIDIA GeForce Experience\NVIDIA GeForce Experience.exe"),
    ]
    .into_iter()
    .map(std::path::PathBuf::from)
    .find(|p| p.exists())
}

pub fn status() -> NvStatus {
    let app = nvidia_app().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    match with(|n| (n.name.clone(), n.driver.clone())) {
        Ok((name, driver)) => NvStatus { available: true, error: String::new(), name, driver, nvidia_app: app },
        Err(e) => NvStatus { available: false, error: e, nvidia_app: app, ..Default::default() },
    }
}
