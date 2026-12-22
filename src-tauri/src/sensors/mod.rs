//! Hardware monitoring: merges three real sources.
//! - sysinfo (Windows APIs): CPU load/frequency, RAM, disks, network (always available)
//! - Windows performance counters: GPU load, VRAM, per-process GPU usage (always available)
//! - LibreHardwareMonitor web server: temperatures, power, voltages, fans, clocks (when running)
//! A value that no source provides is sent as null and shown as "indisponible".

pub mod lhm;
pub mod pdh;

use serde::Serialize;
use std::collections::HashMap;
use std::time::Instant;
use sysinfo::{Disks, Networks, System};

pub use lhm::Sensor;

#[derive(Clone, Serialize, Default)]
pub struct CpuInfo {
    pub name: String,
    pub cores: usize,
    pub threads: usize,
    pub load: f64,
    pub per_core: Vec<f64>,
    pub freq_mhz: Vec<u64>,
    pub temp: Option<f64>,
    pub power: Option<f64>,
    pub voltage: Option<f64>,
}

#[derive(Clone, Serialize, Default)]
pub struct GpuInfo {
    pub name: String,
    pub driver: String,
    pub load: Option<f64>,
    pub temp: Option<f64>,
    pub hotspot: Option<f64>,
    pub mem_temp: Option<f64>,
    pub core_clock: Option<f64>,
    pub mem_clock: Option<f64>,
    pub vram_used_mb: Option<f64>,
    pub vram_total_mb: Option<f64>,
    pub power: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub fan_percent: Option<f64>,
}

#[derive(Clone, Serialize, Default)]
pub struct RamInfo {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub percent: f64,
    pub speed_mhz: Option<u64>,
}

#[derive(Clone, Serialize, Default)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub fs: String,
    pub kind: String,
    pub total: u64,
    pub free: u64,
    pub temp: Option<f64>,
    pub health: Option<f64>,
}

#[derive(Clone, Serialize, Default)]
pub struct NetInfo {
    pub name: String,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub ips: Vec<String>,
}

#[derive(Clone, Serialize, Default)]
pub struct NamedValue {
    pub hardware: String,
    pub name: String,
    pub value: Option<f64>,
    pub unit: String,
    pub id: String,
}

#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    pub ts: i64,
    pub cpu: CpuInfo,
    pub gpu: GpuInfo,
    pub ram: RamInfo,
    pub disks: Vec<DiskInfo>,
    pub net: Vec<NetInfo>,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    pub latency_ms: Option<f64>,
    pub latency_host: String,
    pub fans: Vec<NamedValue>,
    pub temps: Vec<NamedValue>,
    pub lhm_ok: bool,
    pub lhm_error: String,
    pub gpu_counters_ok: bool,
    /// Raw LHM sensors for the Hardware page detail view.
    pub sensors: Vec<Sensor>,
    #[serde(skip)]
    pub gpu_per_pid: HashMap<u32, f64>,
}

#[derive(Clone, Default, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StaticInfo {
    pub gpu_name: String,
    /// "amd", "nvidia", "intel" or "other": decides which GPU pages and driver APIs are used.
    pub gpu_vendor: String,
    pub gpu_driver: String,
    pub gpu_driver_date: String,
    pub gpu_vram_mb: Option<f64>,
    pub ram_speed: Option<u64>,
    pub os: String,
    pub board: String,
    pub gateway: String,
}

pub fn gpu_vendor(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("nvidia") || n.contains("geforce") || n.contains("quadro") || n.contains("rtx") {
        "nvidia"
    } else if n.contains("radeon") || n.contains("amd") {
        "amd"
    } else if n.contains("intel") || n.contains("arc") {
        "intel"
    } else {
        "other"
    }
}

fn static_info_path() -> std::path::PathBuf {
    crate::util::app_data_dir().join("pc.json")
}

/// PC description of the previous run: asking Windows takes about 3 s, the hardware almost never changes.
pub fn cached_static_info() -> Option<StaticInfo> {
    let si: StaticInfo = serde_json::from_str(&std::fs::read_to_string(static_info_path()).ok()?).ok()?;
    (!si.gpu_name.is_empty()).then_some(si)
}

pub fn save_static_info(si: &StaticInfo) {
    if !si.gpu_name.is_empty() {
        let _ = std::fs::write(static_info_path(), serde_json::to_string(si).unwrap_or_default());
    }
}

pub fn load_static_info() -> StaticInfo {
    let script = r#"
$g = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Parsec|DisplayLink|Virtual|Basic|Remote|Meta' } | Sort-Object @{ Expression = { if ($_.Name -match 'NVIDIA|GeForce|RTX|Radeon RX|Radeon Pro|Arc') { 0 } elseif ($_.Name -match 'Radeon') { 1 } else { 2 } } } | Select-Object -First 1
$m = Get-CimInstance Win32_PhysicalMemory | Select-Object -First 1
$o = Get-CimInstance Win32_OperatingSystem
$b = Get-CimInstance Win32_BaseBoard
$gw = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric | Select-Object -First 1).NextHop
$q = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' -ErrorAction SilentlyContinue | Where-Object { $_.DriverDesc -eq $g.Name } | Select-Object -First 1).'HardwareInformation.qwMemorySize'
[pscustomobject]@{ gpu=$g.Name; drv=$g.DriverVersion; date= if($g.DriverDate){$g.DriverDate.ToString('yyyy-MM-dd')}else{''}; vram=$q; ram=$m.ConfiguredClockSpeed; os="$($o.Caption) $($o.Version)"; board="$($b.Manufacturer) $($b.Product)"; gw=$gw } | ConvertTo-Json -Compress
"#;
    let mut si = StaticInfo::default();
    if let Ok(out) = crate::util::powershell(script) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) {
            si.gpu_name = v["gpu"].as_str().unwrap_or("").trim().to_string();
            si.gpu_vendor = gpu_vendor(&si.gpu_name).into();
            si.gpu_driver = v["drv"].as_str().unwrap_or("").to_string();
            si.gpu_driver_date = v["date"].as_str().unwrap_or("").to_string();
            si.gpu_vram_mb = v["vram"].as_f64().map(|b| b / 1048576.0);
            si.ram_speed = v["ram"].as_u64();
            si.os = v["os"].as_str().unwrap_or("").to_string();
            si.board = v["board"].as_str().unwrap_or("").trim().to_string();
            si.gateway = v["gw"].as_str().unwrap_or("").to_string();
        }
    }
    si
}

/// ICMP echo (documented IP Helper API). Returns round-trip time in ms.
pub fn ping(host: &str, timeout_ms: u32) -> Option<f64> {
    use windows::Win32::NetworkManagement::IpHelper::*;
    let ip: std::net::Ipv4Addr = host.parse().ok()?;
    unsafe {
        let h = IcmpCreateFile().ok()?;
        let data = [0x4du8; 32];
        let mut reply = vec![0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + 32 + 8];
        let n = IcmpSendEcho(
            h,
            u32::from_ne_bytes(ip.octets()),
            data.as_ptr() as *const _,
            data.len() as u16,
            None,
            reply.as_mut_ptr() as *mut _,
            reply.len() as u32,
            timeout_ms,
        );
        let _ = IcmpCloseHandle(h);
        if n == 0 {
            return None;
        }
        let r = &*(reply.as_ptr() as *const ICMP_ECHO_REPLY);
        if r.Status == 0 {
            Some(r.RoundTripTime as f64)
        } else {
            None
        }
    }
}

pub struct Collector {
    sys: System,
    disks: Disks,
    networks: Networks,
    gpu: Option<pdh::GpuCounters>,
    last_net: Instant,
    last_disk_refresh: Instant,
    last_ping: Instant,
    last_latency: Option<f64>,
    lhm_retry_at: Instant,
    lhm_last_error: String,
    pub static_info: StaticInfo,
}

impl Collector {
    pub fn new(static_info: StaticInfo) -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        Self {
            sys,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            gpu: pdh::GpuCounters::new(),
            last_net: Instant::now(),
            last_disk_refresh: Instant::now(),
            last_ping: Instant::now() - std::time::Duration::from_secs(60),
            last_latency: None,
            lhm_retry_at: Instant::now(),
            lhm_last_error: String::new(),
            static_info,
        }
    }

    pub fn set_static_info(&mut self, si: StaticInfo) {
        self.static_info = si;
    }

    pub fn collect(&mut self, lhm_url: &str, latency_host: &str) -> Snapshot {
        let mut s = Snapshot { ts: crate::util::now_ms(), ..Default::default() };

        // ---- CPU (native)
        self.sys.refresh_cpu_all();
        let physical = self.sys.physical_core_count();
        let cpus = self.sys.cpus();
        s.cpu.name = cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
        s.cpu.threads = cpus.len();
        s.cpu.cores = physical.unwrap_or(cpus.len());
        s.cpu.load = self.sys.global_cpu_usage() as f64;
        s.cpu.per_core = cpus.iter().map(|c| c.cpu_usage() as f64).collect();
        s.cpu.freq_mhz = cpus.iter().map(|c| c.frequency()).collect();

        // ---- RAM (native)
        self.sys.refresh_memory();
        s.ram.total = self.sys.total_memory();
        s.ram.available = self.sys.available_memory();
        s.ram.used = s.ram.total.saturating_sub(s.ram.available);
        s.ram.percent = if s.ram.total > 0 { s.ram.used as f64 * 100.0 / s.ram.total as f64 } else { 0.0 };
        s.ram.speed_mhz = self.static_info.ram_speed;

        // ---- Disks (native, refreshed every 10 s)
        if self.last_disk_refresh.elapsed().as_secs() >= 10 {
            self.disks.refresh(true);
            self.last_disk_refresh = Instant::now();
        }
        s.disks = self
            .disks
            .list()
            .iter()
            .map(|d| DiskInfo {
                name: d.name().to_string_lossy().to_string(),
                mount: d.mount_point().to_string_lossy().to_string(),
                fs: d.file_system().to_string_lossy().to_string(),
                kind: format!("{:?}", d.kind()),
                total: d.total_space(),
                free: d.available_space(),
                temp: None,
                health: None,
            })
            .collect();

        // ---- Network (native)
        let dt = self.last_net.elapsed().as_secs_f64().max(0.001);
        self.networks.refresh(true);
        self.last_net = Instant::now();
        for (name, data) in self.networks.list() {
            let ips: Vec<String> = data
                .ip_networks()
                .iter()
                .filter(|n| n.addr.is_ipv4())
                .map(|n| n.addr.to_string())
                .collect();
            if ips.is_empty() && data.total_received() == 0 {
                continue;
            }
            let rx = data.received() as f64 / dt;
            let tx = data.transmitted() as f64 / dt;
            s.net_rx_bps += rx;
            s.net_tx_bps += tx;
            s.net.push(NetInfo { name: name.clone(), rx_bps: rx, tx_bps: tx, ips });
        }
        s.net.sort_by(|a, b| (b.rx_bps + b.tx_bps).partial_cmp(&(a.rx_bps + a.tx_bps)).unwrap_or(std::cmp::Ordering::Equal));

        // ---- Latency (ICMP every 5 s)
        let host = if latency_host.is_empty() { self.static_info.gateway.clone() } else { latency_host.to_string() };
        if !host.is_empty() && self.last_ping.elapsed().as_secs() >= 5 {
            self.last_latency = ping(&host, 800);
            self.last_ping = Instant::now();
        }
        s.latency_ms = self.last_latency;
        s.latency_host = host;

        // ---- GPU (performance counters)
        s.gpu.name = self.static_info.gpu_name.clone();
        s.gpu.driver = self.static_info.gpu_driver.clone();
        s.gpu.vram_total_mb = self.static_info.gpu_vram_mb;
        if let Some(g) = self.gpu.as_mut() {
            let r = g.read();
            s.gpu_counters_ok = true;
            s.gpu.load = r.load;
            s.gpu.vram_used_mb = r.vram_used.map(|b| b / 1048576.0);
            s.gpu_per_pid = r.per_pid;
        }

        // ---- LibreHardwareMonitor (optional, richer data)
        // When LHM is not running, only retry every 10 s so the loop stays fast.
        if Instant::now() >= self.lhm_retry_at {
            match lhm::fetch(lhm_url) {
                Ok(sensors) => {
                    s.lhm_ok = true;
                    self.lhm_last_error.clear();
                    apply_lhm(&mut s, &sensors);
                    s.sensors = sensors;
                }
                Err(e) => {
                    self.lhm_last_error = e;
                    self.lhm_retry_at = Instant::now() + std::time::Duration::from_secs(10);
                }
            }
        }
        s.lhm_error = self.lhm_last_error.clone();

        // ---- GPU driver APIs: temperatures, power, fan and clocks without administrator rights
        if self.static_info.gpu_vendor == "nvidia" {
            if let Some(m) = crate::nvml::metrics() {
                s.gpu.temp = s.gpu.temp.or(m.temp);
                s.gpu.power = s.gpu.power.or(m.power);
                s.gpu.core_clock = s.gpu.core_clock.or(m.clock);
                s.gpu.mem_clock = s.gpu.mem_clock.or(m.mem_clock);
                s.gpu.fan_percent = s.gpu.fan_percent.or(m.fan_percent);
                s.gpu.load = s.gpu.load.or(m.usage);
                s.gpu.vram_used_mb = s.gpu.vram_used_mb.or(m.vram_used_mb);
                s.gpu.vram_total_mb = s.gpu.vram_total_mb.or(m.vram_total_mb);
            }
        }
        if self.static_info.gpu_vendor == "amd" {
            if let Some(m) = crate::adlx::gpu_metrics() {
                s.gpu.temp = s.gpu.temp.or(m.temp);
                s.gpu.hotspot = s.gpu.hotspot.or(m.hotspot);
                s.gpu.power = s.gpu.power.or(m.power);
                s.gpu.core_clock = s.gpu.core_clock.or(m.clock);
                s.gpu.mem_clock = s.gpu.mem_clock.or(m.mem_clock);
                s.gpu.fan_rpm = s.gpu.fan_rpm.or(m.fan_rpm);
                s.gpu.load = s.gpu.load.or(m.usage);
            }
        }
        s
    }
}

fn find<'a>(sensors: &'a [Sensor], kind: &str, group: &str, names: &[&str]) -> Option<&'a Sensor> {
    for n in names {
        if let Some(x) = sensors.iter().find(|s| {
            s.hw_kind == kind && s.group.eq_ignore_ascii_case(group) && s.name.to_lowercase().contains(&n.to_lowercase()) && s.value.is_some()
        }) {
            return Some(x);
        }
    }
    None
}

fn val(sensors: &[Sensor], kind: &str, group: &str, names: &[&str]) -> Option<f64> {
    find(sensors, kind, group, names).and_then(|s| s.value)
}

pub fn apply_lhm(s: &mut Snapshot, sensors: &[Sensor]) {
    s.cpu.temp = val(sensors, "cpu", "Temperatures", &["Tctl", "Package", "Core (Tdie)", "CPU", "Core"]);
    s.cpu.power = val(sensors, "cpu", "Powers", &["Package", "CPU"]);
    s.cpu.voltage = val(sensors, "cpu", "Voltages", &["Core (SVI2", "Core", "VID"]);

    s.gpu.temp = val(sensors, "gpu", "Temperatures", &["GPU Core", "Core", "GPU"]);
    s.gpu.hotspot = val(sensors, "gpu", "Temperatures", &["Hot Spot", "Hotspot", "Junction"]);
    s.gpu.mem_temp = val(sensors, "gpu", "Temperatures", &["Memory"]);
    s.gpu.core_clock = val(sensors, "gpu", "Clocks", &["GPU Core", "Core"]);
    s.gpu.mem_clock = val(sensors, "gpu", "Clocks", &["GPU Memory", "Memory"]);
    s.gpu.power = val(sensors, "gpu", "Powers", &["GPU Package", "PPT", "Total", "GPU Core", "GPU"]);
    s.gpu.fan_rpm = val(sensors, "gpu", "Fans", &["GPU Fan", "Fan"]);
    s.gpu.fan_percent = val(sensors, "gpu", "Controls", &["GPU Fan", "Fan"]);
    if s.gpu.load.is_none() {
        s.gpu.load = val(sensors, "gpu", "Load", &["GPU Core", "D3D 3D", "Core"]);
    }
    if let Some(u) = val(sensors, "gpu", "Data", &["GPU Memory Used", "D3D Dedicated Memory Used", "Memory Used"]) {
        // LHM reports MB in "SmallData" and GB in "Data"; normalise
        s.gpu.vram_used_mb.get_or_insert(if u < 64.0 { u * 1024.0 } else { u });
    }
    if s.gpu.vram_total_mb.is_none() {
        s.gpu.vram_total_mb = val(sensors, "gpu", "Data", &["GPU Memory Total", "Memory Total"]).map(|u| if u < 64.0 { u * 1024.0 } else { u });
    }

    s.fans = sensors
        .iter()
        .filter(|x| x.group == "Fans")
        .map(|x| NamedValue { hardware: x.hardware.clone(), name: x.name.clone(), value: x.value, unit: x.unit.clone(), id: x.id.clone() })
        .collect();
    s.temps = sensors
        .iter()
        .filter(|x| x.group == "Temperatures" && x.value.is_some())
        .map(|x| NamedValue { hardware: x.hardware.clone(), name: x.name.clone(), value: x.value, unit: x.unit.clone(), id: x.id.clone() })
        .collect();
    // Storage temperatures / SMART life are shown from the raw `sensors` list (hw_kind == "storage")
    // on the Hardware page: LHM names drives by model, Windows by volume, so no guessed mapping.
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sensor(kind: &str, group: &str, name: &str, v: f64) -> Sensor {
        Sensor { hardware: "X".into(), hw_kind: kind.into(), group: group.into(), name: name.into(), value: Some(v), min: None, max: None, unit: String::new(), id: String::new() }
    }
    #[test]
    fn lhm_merge_picks_expected_sensors() {
        let mut s = Snapshot::default();
        let sensors = vec![
            sensor("cpu", "Temperatures", "Core (Tctl/Tdie)", 55.0),
            sensor("cpu", "Powers", "Package", 61.0),
            sensor("gpu", "Temperatures", "GPU Core", 48.0),
            sensor("gpu", "Temperatures", "GPU Hot Spot", 63.0),
            sensor("gpu", "Fans", "GPU Fan", 1200.0),
            sensor("superio", "Fans", "Fan #2", 900.0),
        ];
        apply_lhm(&mut s, &sensors);
        assert_eq!(s.cpu.temp, Some(55.0));
        assert_eq!(s.cpu.power, Some(61.0));
        assert_eq!(s.gpu.temp, Some(48.0));
        assert_eq!(s.gpu.hotspot, Some(63.0));
        assert_eq!(s.fans.len(), 2);
    }
}
