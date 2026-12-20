//! RGB Studio engine on top of the OpenRGB SDK.
//! - Static colors and hardware modes go straight to the devices.
//! - Software effects (breathing, rainbow, wave, color cycle) run in a thread that
//!   streams per-LED colors to devices in "Direct" mode (~30 FPS); devices without
//!   Direct mode get their closest hardware mode instead.

use crate::config::RgbProfile;
use crate::logger;
use crate::openrgb::{self, Client, Device, Rgb};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// The list of conflicting RGB software lives in rgbsoft.rs (detection, stop, restart).

#[derive(Serialize, Clone, Default)]
pub struct RgbStatus {
    pub connected: bool,
    pub error: String,
    pub protocol: u32,
    pub devices: Vec<Device>,
    pub openrgb_profiles: Vec<String>,
    pub openrgb_running: bool,
    pub conflicts: Vec<String>,
    pub effect_running: String,
}

pub struct RgbEngine {
    endpoint: Mutex<(String, u16)>,
    effect_stop: Arc<AtomicBool>,
    effect_thread: Mutex<Option<(String, JoinHandle<()>)>>,
}

pub const SOFTWARE_EFFECTS: &[&str] = &["static", "breathing", "rainbow", "wave", "cycle"];

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct OriginalMode {
    pub key: String,
    pub device: String,
    /// None = the device was driven by a program (Direct/Custom): use its own animated mode.
    pub mode: Option<openrgb::Mode>,
}

fn original_path() -> std::path::PathBuf {
    crate::util::app_data_dir().join("rgb_original.json")
}

fn device_key(d: &Device) -> String {
    format!("{}|{}|{}", d.name, d.location, d.serial)
}

pub fn is_program_mode(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(), "direct" | "custom" | "off")
}

/// The animated mode a device runs on its own (factory-like): first match in this order.
pub fn default_mode(d: &Device) -> Option<&openrgb::Mode> {
    ["Spectrum Cycle", "Rainbow Wave", "Color Cycle", "Rainbow", "Color Shift", "Color Wave", "Wave", "Static"]
        .iter()
        .find_map(|n| d.modes.iter().find(|m| m.name.eq_ignore_ascii_case(n)))
}

fn hw_mode_candidates(effect: &str) -> &'static [&'static str] {
    match effect {
        "static" => &["Static", "Direct"],
        "breathing" => &["Breathing", "Pulse", "Breathe"],
        "rainbow" => &["Rainbow", "Rainbow Wave", "Spectrum Cycle", "Color Cycle"],
        "wave" => &["Rainbow Wave", "Wave", "Color Wave", "Rainbow"],
        "cycle" => &["Spectrum Cycle", "Color Cycle", "Cycle", "Rainbow"],
        _ => &[],
    }
}

pub fn hsv(h: f64, s: f64, v: f64) -> Rgb {
    let h = (h.rem_euclid(1.0)) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f64;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Rgb { r: (r * 255.0) as u8, g: (g * 255.0) as u8, b: (b * 255.0) as u8 }
}

fn lerp(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t) as u8;
    Rgb { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

/// Color of LED `i` of `n` at time `t` seconds. Pure function (unit-tested).
pub fn effect_color(effect: &str, colors: &[Rgb], speed: u32, brightness: u32, t: f64, i: usize, n: usize) -> Rgb {
    let sp = 0.05 + speed.min(100) as f64 / 100.0 * 1.5; // cycles / s
    let br = brightness.min(100) as f64 / 100.0;
    let c0 = colors.first().copied().unwrap_or(Rgb { r: 255, g: 255, b: 255 });
    let pos = if n > 1 { i as f64 / n as f64 } else { 0.0 };
    let c = match effect {
        "breathing" => {
            let phase = (t * sp) % (colors.len().max(1) as f64);
            let idx = phase.floor() as usize;
            let k = (1.0 - (phase.fract() * std::f64::consts::TAU).cos()) / 2.0;
            colors.get(idx).copied().unwrap_or(c0).scale(k)
        }
        "rainbow" => hsv(t * sp * 0.5, 1.0, 1.0),
        "wave" => {
            if colors.len() >= 2 {
                let x = ((pos - t * sp * 0.5).rem_euclid(1.0) * colors.len() as f64).max(0.0);
                let a = colors[x.floor() as usize % colors.len()];
                let b = colors[(x.floor() as usize + 1) % colors.len()];
                lerp(a, b, x.fract())
            } else {
                hsv(pos - t * sp * 0.5, 1.0, 1.0)
            }
        }
        "cycle" => {
            if colors.len() >= 2 {
                let x = (t * sp * 0.5).rem_euclid(colors.len() as f64);
                lerp(colors[x.floor() as usize], colors[(x.floor() as usize + 1) % colors.len()], x.fract())
            } else {
                hsv(t * sp * 0.25, 1.0, 1.0)
            }
        }
        _ => c0,
    };
    c.scale(br)
}

impl RgbEngine {
    pub fn new(host: &str, port: u16) -> Self {
        Self {
            endpoint: Mutex::new((host.into(), port)),
            effect_stop: Arc::new(AtomicBool::new(false)),
            effect_thread: Mutex::new(None),
        }
    }

    pub fn set_endpoint(&self, host: &str, port: u16) {
        *self.endpoint.lock().unwrap() = (host.into(), port);
    }

    pub fn connect(&self) -> Result<Client, String> {
        let (h, p) = self.endpoint.lock().unwrap().clone();
        Client::connect(&h, p)
    }

    pub fn status(&self) -> RgbStatus {
        let procs = crate::util::running_process_names();
        let mut st = RgbStatus {
            openrgb_running: procs.iter().any(|p| p == "openrgb.exe"),
            conflicts: crate::rgbsoft::detect(&[]).into_iter().filter(|v| v.running).map(|v| v.label).collect(),
            effect_running: self.effect_thread.lock().ok().and_then(|g| g.as_ref().map(|(n, _)| n.clone())).unwrap_or_default(),
            ..Default::default()
        };
        match self.connect() {
            Ok(mut c) => {
                st.protocol = c.protocol;
                match c.devices() {
                    Ok(d) => {
                        st.connected = true;
                        st.devices = d;
                    }
                    Err(e) => st.error = e,
                }
                st.openrgb_profiles = c.profiles().unwrap_or_default();
            }
            Err(e) => st.error = e,
        }
        st
    }

    pub fn stop_effect(&self) {
        if let Ok(mut g) = self.effect_thread.lock() {
            if let Some((_, h)) = g.take() {
                self.effect_stop.store(true, Ordering::SeqCst);
                let _ = h.join();
                self.effect_stop.store(false, Ordering::SeqCst);
            }
        }
    }

    fn filter<'a>(devs: &'a [Device], names: &[String]) -> Vec<&'a Device> {
        devs.iter().filter(|d| names.is_empty() || names.iter().any(|n| n == &d.name)).collect()
    }

    /// Set one color on devices (empty = all).
    pub fn set_static(&self, color: Rgb, brightness: u32, devices: &[String]) -> Result<Vec<String>, String> {
        self.stop_effect();
        let mut c = self.connect()?;
        let devs = c.devices()?;
        let col = color.scale(brightness.min(100) as f64 / 100.0);
        let mut report = Vec::new();
        for d in Self::filter(&devs, devices) {
            let r = Self::static_on(&mut c, d, col);
            report.push(match r {
                Ok(how) => format!("{} : {how}", d.name),
                Err(e) => format!("{} : échec ({e})", d.name),
            });
        }
        Ok(report)
    }

    fn static_on(c: &mut Client, d: &Device, col: Rgb) -> Result<&'static str, String> {
        if d.direct_mode().is_some() && !d.colors.is_empty() {
            c.set_custom_mode(d.index)?;
            c.update_leds(d.index, &vec![col; d.colors.len()])?;
            return Ok("couleur directe");
        }
        if let Some(m) = d.modes.iter().find(|m| m.name.eq_ignore_ascii_case("Static")) {
            let mut m2 = m.clone();
            if m2.color_mode == openrgb::COLOR_MODE_MODE_SPECIFIC || m2.colors_max > 0 {
                m2.colors = vec![col; m2.colors_min.max(1) as usize];
                m2.color_mode = openrgb::COLOR_MODE_MODE_SPECIFIC;
            } else if m2.color_mode == openrgb::COLOR_MODE_PER_LED {
                c.update_leds(d.index, &vec![col; d.colors.len()])?;
            }
            c.update_mode(d.index, m.index, &m2)?;
            return Ok("mode Static");
        }
        Err("aucun mode couleur fixe".into())
    }

    /// Apply a hardware mode by name on one device.
    pub fn set_hardware_mode(&self, device_index: u32, mode_name: &str, colors: &[Rgb], speed: Option<u32>, brightness: Option<u32>) -> Result<(), String> {
        self.stop_effect();
        let mut c = self.connect()?;
        let d = c.controller(device_index)?;
        let m = d.modes.iter().find(|m| m.name == mode_name).ok_or_else(|| format!("Mode {mode_name} absent sur {}", d.name))?;
        let mut m2 = m.clone();
        if !colors.is_empty() && m2.colors_max > 0 {
            let n = (colors.len() as u32).clamp(m2.colors_min.max(1), m2.colors_max) as usize;
            m2.colors = (0..n).map(|i| colors[i % colors.len()]).collect();
            m2.color_mode = openrgb::COLOR_MODE_MODE_SPECIFIC;
        }
        if let Some(s) = speed {
            if m2.flags & openrgb::MODE_FLAG_HAS_SPEED != 0 {
                // percentage -> device range (min may be greater than max on some devices)
                let (a, b) = (m2.speed_min as f64, m2.speed_max as f64);
                m2.speed = (a + (b - a) * s.min(100) as f64 / 100.0).round() as u32;
            }
        }
        if let Some(br) = brightness {
            if m2.flags & openrgb::MODE_FLAG_HAS_BRIGHTNESS != 0 {
                let (a, b) = (m2.brightness_min as f64, m2.brightness_max as f64);
                m2.brightness = (a + (b - a) * br.min(100) as f64 / 100.0).round() as u32;
            }
        }
        if m2.color_mode == openrgb::COLOR_MODE_PER_LED && !colors.is_empty() {
            c.update_mode(d.index, m.index, &m2)?;
            c.update_leds(d.index, &(0..d.colors.len()).map(|i| colors[i % colors.len()]).collect::<Vec<_>>())?;
            return Ok(());
        }
        c.update_mode(d.index, m.index, &m2)
    }

    /// Per-device static color (custom zone painting).
    pub fn set_device_color(&self, device_index: u32, color: Rgb) -> Result<String, String> {
        self.stop_effect();
        let mut c = self.connect()?;
        let d = c.controller(device_index)?;
        Self::static_on(&mut c, &d, color).map(|s| s.to_string())
    }

    pub fn off(&self, devices: &[String]) -> Result<Vec<String>, String> {
        self.set_static(Rgb::default(), 100, devices)
    }

    /// Start a software effect; devices without Direct mode get a matching hardware mode.
    pub fn start_effect(&self, effect: &str, colors: Vec<Rgb>, speed: u32, brightness: u32, devices: Vec<String>) -> Result<Vec<String>, String> {
        if !SOFTWARE_EFFECTS.contains(&effect) {
            return Err(format!("Effet inconnu : {effect}"));
        }
        self.stop_effect();
        if effect == "static" {
            return self.set_static(colors.first().copied().unwrap_or(Rgb { r: 255, g: 255, b: 255 }), brightness, &devices);
        }
        let mut c = self.connect()?;
        let devs = c.devices()?;
        let mut direct: Vec<(u32, usize)> = Vec::new();
        let mut report = Vec::new();
        for d in Self::filter(&devs, &devices) {
            if d.direct_mode().is_some() && !d.colors.is_empty() {
                c.set_custom_mode(d.index)?;
                direct.push((d.index, d.colors.len()));
                report.push(format!("{} : effet logiciel", d.name));
            } else if let Some(m) = hw_mode_candidates(effect).iter().find_map(|n| d.modes.iter().find(|m| m.name.eq_ignore_ascii_case(n))) {
                let r = self.set_hardware_mode_inner(&mut c, d, m, &colors, speed, brightness);
                report.push(match r {
                    Ok(_) => format!("{} : mode matériel « {} »", d.name, m.name),
                    Err(e) => format!("{} : échec ({e})", d.name),
                });
            } else {
                report.push(format!("{} : effet non supporté", d.name));
            }
        }
        if direct.is_empty() {
            return Ok(report);
        }
        let stop = self.effect_stop.clone();
        let name = effect.to_string();
        let eff = effect.to_string();
        let total: usize = direct.iter().map(|d| d.1).sum();
        let handle = std::thread::spawn(move || {
            let start = Instant::now();
            let frame = Duration::from_millis(33);
            let mut errors = 0;
            while !stop.load(Ordering::SeqCst) {
                let t = start.elapsed().as_secs_f64();
                let mut offset = 0;
                for (dev, n) in &direct {
                    let cols: Vec<Rgb> = (0..*n).map(|i| effect_color(&eff, &colors, speed, brightness, t, offset + i, total)).collect();
                    offset += n;
                    if c.update_leds(*dev, &cols).is_err() {
                        errors += 1;
                    }
                }
                if errors > 30 {
                    logger::error("rgb", "Effet logiciel arrêté : connexion OpenRGB perdue");
                    break;
                }
                std::thread::sleep(frame);
            }
        });
        if let Ok(mut g) = self.effect_thread.lock() {
            *g = Some((name, handle));
        }
        Ok(report)
    }

    fn set_hardware_mode_inner(&self, c: &mut Client, d: &Device, m: &openrgb::Mode, colors: &[Rgb], speed: u32, brightness: u32) -> Result<(), String> {
        let mut m2 = m.clone();
        if !colors.is_empty() && m2.colors_max > 0 {
            let n = (colors.len() as u32).clamp(m2.colors_min.max(1), m2.colors_max) as usize;
            m2.colors = (0..n).map(|i| colors[i % colors.len()]).collect();
            m2.color_mode = openrgb::COLOR_MODE_MODE_SPECIFIC;
        }
        if m2.flags & openrgb::MODE_FLAG_HAS_SPEED != 0 {
            let (a, b) = (m2.speed_min as f64, m2.speed_max as f64);
            m2.speed = (a + (b - a) * speed.min(100) as f64 / 100.0).round() as u32;
        }
        if m2.flags & openrgb::MODE_FLAG_HAS_BRIGHTNESS != 0 {
            let (a, b) = (m2.brightness_min as f64, m2.brightness_max as f64);
            m2.brightness = (a + (b - a) * brightness.min(100) as f64 / 100.0).round() as u32;
        }
        c.update_mode(d.index, m.index, &m2)
    }

    /// Before MY CONTROL CENTER writes to a device for the first time, remember the hardware mode
    /// the device was in (mode, colors, speed, brightness). "Direct"/"Custom" are not recorded:
    /// they only mean "driven by a program", there is nothing to restore from them.
    pub fn capture_original_once(&self) {
        let path = original_path();
        let mut saved: Vec<OriginalMode> = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let Ok(mut c) = self.connect() else { return };
        let Ok(devs) = c.devices() else { return };
        let mut changed = false;
        for d in &devs {
            let key = device_key(d);
            if saved.iter().any(|o| o.key == key) {
                continue;
            }
            let Some(m) = usize::try_from(d.active_mode).ok().and_then(|i| d.modes.get(i)) else { continue };
            let mode = if is_program_mode(&m.name) { None } else { Some(m.clone()) };
            saved.push(OriginalMode { key, device: d.name.clone(), mode });
            changed = true;
        }
        if changed {
            let _ = std::fs::write(&path, serde_json::to_string_pretty(&saved).unwrap_or_default());
        }
    }

    /// Put every device back as it was before MY CONTROL CENTER: the recorded hardware mode,
    /// otherwise the device's own animated mode (the one most firmwares start with).
    pub fn restore_original(&self) -> Result<Vec<String>, String> {
        self.stop_effect();
        let saved: Vec<OriginalMode> = std::fs::read_to_string(original_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut c = self.connect()?;
        let devs = c.devices()?;
        let mut report = vec![];
        for d in &devs {
            let rec = saved.iter().find(|o| o.key == device_key(d)).and_then(|o| o.mode.clone());
            let target = match &rec {
                Some(m) => d.modes.iter().find(|x| x.name == m.name).map(|x| (x, Some(m))),
                None => default_mode(d).map(|x| (x, None)),
            };
            let Some((m, saved_mode)) = target else {
                report.push(format!("{} : aucun mode autonome", d.name));
                continue;
            };
            let to_write = saved_mode.cloned().map(|mut s| {
                s.index = m.index;
                s
            });
            let r = match to_write {
                Some(s) => c.update_mode(d.index, m.index, &s),
                None => c.update_mode(d.index, m.index, m),
            };
            report.push(match r {
                Ok(()) if saved_mode.is_some() => format!("{} : réglage d'origine « {} »", d.name, m.name),
                Ok(()) => format!("{} : mode autonome « {} »", d.name, m.name),
                Err(e) => format!("{} : échec ({e})", d.name),
            });
        }
        Ok(report)
    }

    pub fn apply_profile(&self, p: &RgbProfile) -> Result<Vec<String>, String> {
        let colors: Vec<Rgb> = p.colors.iter().filter_map(|h| Rgb::from_hex(h)).collect();
        match p.kind.as_str() {
            "off" => self.off(&p.devices),
            "static" => self.set_static(colors.first().copied().unwrap_or_default(), p.brightness, &p.devices),
            "software" => self.start_effect(&p.effect, colors, p.speed, p.brightness, p.devices.clone()),
            "hardware" => {
                self.stop_effect();
                let mut c = self.connect()?;
                let devs = c.devices()?;
                let mut rep = Vec::new();
                for d in Self::filter(&devs, &p.devices) {
                    match d.modes.iter().find(|m| m.name.eq_ignore_ascii_case(&p.effect)) {
                        Some(m) => rep.push(match self.set_hardware_mode_inner(&mut c, d, m, &colors, p.speed, p.brightness) {
                            Ok(_) => format!("{} : {}", d.name, m.name),
                            Err(e) => format!("{} : échec ({e})", d.name),
                        }),
                        None => rep.push(format!("{} : mode « {} » absent", d.name, p.effect)),
                    }
                }
                Ok(rep)
            }
            "openrgb" => {
                self.stop_effect();
                let mut c = self.connect()?;
                c.load_profile(&p.openrgb_profile)?;
                Ok(vec![format!("Profil OpenRGB « {} » chargé", p.openrgb_profile)])
            }
            k => Err(format!("Type de profil inconnu : {k}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsv_primaries() {
        assert_eq!(hsv(0.0, 1.0, 1.0), Rgb { r: 255, g: 0, b: 0 });
        assert_eq!(hsv(1.0 / 3.0, 1.0, 1.0).g, 255);
    }
    #[test]
    fn breathing_goes_dark_and_bright() {
        let c = [Rgb { r: 200, g: 100, b: 0 }];
        let dark = effect_color("breathing", &c, 0, 100, 0.0, 0, 1);
        assert_eq!(dark, Rgb { r: 0, g: 0, b: 0 });
        // speed 0 => 0.05 cycles/s => half cycle at t=10s => max brightness
        let bright = effect_color("breathing", &c, 0, 100, 10.0, 0, 1);
        assert_eq!(bright, Rgb { r: 200, g: 100, b: 0 });
    }
    #[test]
    fn brightness_scales() {
        let c = [Rgb { r: 200, g: 200, b: 200 }];
        assert_eq!(effect_color("static", &c, 50, 50, 0.0, 0, 1), Rgb { r: 100, g: 100, b: 100 });
    }
    #[test]
    fn wave_varies_along_strip() {
        let c = [Rgb { r: 255, g: 0, b: 0 }, Rgb { r: 0, g: 0, b: 255 }];
        let a = effect_color("wave", &c, 50, 100, 0.0, 0, 10);
        let b = effect_color("wave", &c, 50, 100, 0.0, 5, 10);
        assert_ne!(a, b);
    }
}
