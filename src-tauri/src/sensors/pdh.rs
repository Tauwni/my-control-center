//! GPU load / VRAM through the documented Windows performance counters
//! ("GPU Engine" and "GPU Adapter Memory"), the same source Task Manager uses.
//! Works without administrator rights and without LibreHardwareMonitor.

use std::collections::HashMap;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Performance::*;

pub struct GpuCounters {
    query: PDH_HQUERY,
    engine: PDH_HCOUNTER,
    dedicated: PDH_HCOUNTER,
    primed: bool,
}

#[derive(Default, Clone, Debug)]
pub struct GpuReading {
    /// Max engine utilisation of the busiest adapter (Task Manager style), 0-100.
    pub load: Option<f64>,
    /// Dedicated VRAM used, bytes.
    pub vram_used: Option<f64>,
    /// GPU usage per process id (3D engine), 0-100.
    pub per_pid: HashMap<u32, f64>,
}

fn read_array(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    let mut size: u32 = 0;
    let mut count: u32 = 0;
    unsafe {
        let _ = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        if size == 0 {
            return vec![];
        }
        // buffer in u64 units for alignment
        let mut buf: Vec<u64> = vec![0; (size as usize + 7) / 8 + 1];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        let st = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items));
        if st != 0 {
            return vec![];
        }
        let slice = std::slice::from_raw_parts(items, count as usize);
        slice
            .iter()
            .filter(|it| it.FmtValue.CStatus == 0)
            .map(|it| (it.szName.to_string().unwrap_or_default(), it.FmtValue.Anonymous.doubleValue))
            .collect()
    }
}

fn luid_of(instance: &str) -> String {
    // "pid_1234_luid_0x00000000_0x0000D1F2_phys_0_eng_0_engtype_3D"
    match instance.find("luid_") {
        Some(i) => instance[i..].split("_phys").next().unwrap_or("").to_string(),
        None => String::new(),
    }
}

impl GpuCounters {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                return None;
            }
            let mut eng = PDH_HCOUNTER::default();
            let mut ded = PDH_HCOUNTER::default();
            let p1 = HSTRING::from(r"\GPU Engine(*)\Utilization Percentage");
            let p2 = HSTRING::from(r"\GPU Adapter Memory(*)\Dedicated Usage");
            if PdhAddEnglishCounterW(q, &p1, 0, &mut eng) != 0 {
                let _ = PdhCloseQuery(q);
                return None;
            }
            let _ = PdhAddEnglishCounterW(q, &p2, 0, &mut ded);
            let _ = PdhCollectQueryData(q);
            Some(Self { query: q, engine: eng, dedicated: ded, primed: false })
        }
    }

    pub fn read(&mut self) -> GpuReading {
        unsafe {
            let _ = PdhCollectQueryData(self.query);
        }
        if !self.primed {
            // Rate counters need two samples.
            self.primed = true;
        }
        let engines = read_array(self.engine);
        // luid -> engtype -> sum
        let mut by_luid: HashMap<String, HashMap<String, f64>> = HashMap::new();
        let mut per_pid: HashMap<u32, f64> = HashMap::new();
        for (name, v) in &engines {
            let luid = luid_of(name);
            let engtype = name.rsplit("engtype_").next().unwrap_or("").to_string();
            *by_luid.entry(luid).or_default().entry(engtype.clone()).or_default() += v;
            if engtype.eq_ignore_ascii_case("3D") {
                if let Some(pid) = name.strip_prefix("pid_").and_then(|r| r.split('_').next()).and_then(|p| p.parse::<u32>().ok()) {
                    *per_pid.entry(pid).or_default() += v;
                }
            }
        }
        let mem = read_array(self.dedicated);
        // Discrete GPU = adapter with the largest dedicated memory in use.
        let main = mem
            .iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(n, v)| (luid_of(n), *v));
        let load = match &main {
            Some((luid, _)) => by_luid.get(luid).map(|m| m.values().cloned().fold(0.0, f64::max).min(100.0)),
            None => by_luid.values().map(|m| m.values().cloned().fold(0.0, f64::max)).reduce(f64::max),
        };
        GpuReading { load, vram_used: main.map(|m| m.1), per_pid }
    }
}

impl Drop for GpuCounters {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn luid_parsing() {
        assert_eq!(super::luid_of("pid_1_luid_0x00000000_0x0000D1F2_phys_0_eng_0_engtype_3D"), "luid_0x00000000_0x0000D1F2");
        assert_eq!(super::luid_of("luid_0x00000000_0x0000D1F2_phys_0"), "luid_0x00000000_0x0000D1F2");
    }
}
