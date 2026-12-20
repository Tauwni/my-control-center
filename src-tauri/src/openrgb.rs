//! Client for the OpenRGB SDK network protocol (documented in OpenRGB's
//! Documentation/OpenRGBSDK.md). OpenRGB must run with "SDK Server" enabled.
//! Protocol version 3 is requested so the controller layout is stable.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const CLIENT_PROTOCOL: u32 = 3;

pub const REQUEST_CONTROLLER_COUNT: u32 = 0;
pub const REQUEST_CONTROLLER_DATA: u32 = 1;
pub const REQUEST_PROTOCOL_VERSION: u32 = 40;
pub const SET_CLIENT_NAME: u32 = 50;
pub const DEVICE_LIST_UPDATED: u32 = 100;
pub const REQUEST_PROFILE_LIST: u32 = 150;
pub const REQUEST_LOAD_PROFILE: u32 = 152;
pub const UPDATE_LEDS: u32 = 1050;
pub const UPDATE_ZONE_LEDS: u32 = 1051;
pub const SET_CUSTOM_MODE: u32 = 1100;
pub const UPDATE_MODE: u32 = 1101;

pub const MODE_FLAG_HAS_SPEED: u32 = 1 << 0;
pub const MODE_FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
pub const MODE_FLAG_HAS_MODE_SPECIFIC_COLOR: u32 = 1 << 6;

pub const COLOR_MODE_NONE: u32 = 0;
pub const COLOR_MODE_PER_LED: u32 = 1;
pub const COLOR_MODE_MODE_SPECIFIC: u32 = 2;

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn from_hex(s: &str) -> Option<Rgb> {
        let h = s.trim().trim_start_matches('#');
        if h.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some(Rgb { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 })
    }
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
    pub fn scale(self, f: f64) -> Rgb {
        let f = f.clamp(0.0, 1.0);
        Rgb { r: (self.r as f64 * f) as u8, g: (self.g as f64 * f) as u8, b: (self.b as f64 * f) as u8 }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Mode {
    pub index: usize,
    pub name: String,
    pub value: i32,
    pub flags: u32,
    pub speed_min: u32,
    pub speed_max: u32,
    pub brightness_min: u32,
    pub brightness_max: u32,
    pub colors_min: u32,
    pub colors_max: u32,
    pub speed: u32,
    pub brightness: u32,
    pub direction: u32,
    pub color_mode: u32,
    pub colors: Vec<Rgb>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct Zone {
    pub name: String,
    pub zone_type: i32,
    pub leds_min: u32,
    pub leds_max: u32,
    pub leds_count: u32,
    pub matrix: Option<(u32, u32)>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct Device {
    pub index: u32,
    pub device_type: i32,
    pub type_name: String,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub version: String,
    pub serial: String,
    pub location: String,
    pub active_mode: i32,
    pub modes: Vec<Mode>,
    pub zones: Vec<Zone>,
    pub leds: Vec<String>,
    pub colors: Vec<Rgb>,
}

impl Device {
    pub fn direct_mode(&self) -> Option<&Mode> {
        self.modes
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case("Direct"))
            .or_else(|| self.modes.iter().find(|m| m.name.eq_ignore_ascii_case("Custom") || m.name.eq_ignore_ascii_case("Static") && m.color_mode == COLOR_MODE_PER_LED))
    }
}

pub fn device_type_name(t: i32) -> &'static str {
    match t {
        0 => "Carte mère",
        1 => "Mémoire (DRAM)",
        2 => "Carte graphique",
        3 => "Refroidissement",
        4 => "Bande LED",
        5 => "Clavier",
        6 => "Souris",
        7 => "Tapis de souris",
        8 => "Casque",
        9 => "Support de casque",
        10 => "Manette",
        11 => "Lumière",
        12 => "Haut-parleur",
        13 => "Virtuel",
        14 => "Stockage",
        15 => "Boîtier",
        16 => "Microphone",
        17 => "Accessoire",
        18 => "Clavier secondaire",
        _ => "Inconnu",
    }
}

// ---------------------------------------------------------------- parsing

pub struct Reader<'a> {
    b: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Self { b, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.b.len() {
            return Err(format!("Paquet OpenRGB tronqué (offset {}, besoin {n})", self.pos));
        }
        let s = &self.b[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    pub fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn string(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        let raw = self.take(n)?;
        let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
        Ok(String::from_utf8_lossy(raw).to_string())
    }
    pub fn color(&mut self) -> Result<Rgb, String> {
        let c = self.take(4)?;
        Ok(Rgb { r: c[0], g: c[1], b: c[2] })
    }
}

pub fn parse_device(index: u32, data: &[u8], proto: u32) -> Result<Device, String> {
    let mut r = Reader::new(data);
    let _size = r.u32()?;
    let mut d = Device { index, ..Default::default() };
    d.device_type = r.i32()?;
    d.type_name = device_type_name(d.device_type).to_string();
    d.name = r.string()?;
    if proto >= 1 {
        d.vendor = r.string()?;
    }
    d.description = r.string()?;
    d.version = r.string()?;
    d.serial = r.string()?;
    d.location = r.string()?;
    let num_modes = r.u16()?;
    d.active_mode = r.i32()?;
    for i in 0..num_modes as usize {
        let mut m = Mode { index: i, ..Default::default() };
        m.name = r.string()?;
        m.value = r.i32()?;
        m.flags = r.u32()?;
        m.speed_min = r.u32()?;
        m.speed_max = r.u32()?;
        if proto >= 3 {
            m.brightness_min = r.u32()?;
            m.brightness_max = r.u32()?;
        }
        m.colors_min = r.u32()?;
        m.colors_max = r.u32()?;
        m.speed = r.u32()?;
        if proto >= 3 {
            m.brightness = r.u32()?;
        }
        m.direction = r.u32()?;
        m.color_mode = r.u32()?;
        let nc = r.u16()?;
        for _ in 0..nc {
            m.colors.push(r.color()?);
        }
        d.modes.push(m);
    }
    let num_zones = r.u16()?;
    for _ in 0..num_zones {
        let mut z = Zone { name: r.string()?, zone_type: r.i32()?, ..Default::default() };
        z.leds_min = r.u32()?;
        z.leds_max = r.u32()?;
        z.leds_count = r.u32()?;
        let matrix_len = r.u16()? as usize;
        if matrix_len > 0 {
            let h = r.u32()?;
            let w = r.u32()?;
            z.matrix = Some((h, w));
            r.take(matrix_len - 8)?;
        }
        if proto >= 4 {
            let segs = r.u16()?;
            for _ in 0..segs {
                r.string()?;
                r.i32()?;
                r.u32()?;
                r.u32()?;
            }
        }
        d.zones.push(z);
    }
    let num_leds = r.u16()?;
    for _ in 0..num_leds {
        d.leds.push(r.string()?);
        r.u32()?;
    }
    let num_colors = r.u16()?;
    for _ in 0..num_colors {
        d.colors.push(r.color()?);
    }
    Ok(d)
}

fn push_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&((bytes.len() + 1) as u16).to_le_bytes());
    out.extend_from_slice(bytes);
    out.push(0);
}

pub fn encode_mode(mode_index: usize, m: &Mode, proto: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&(mode_index as i32).to_le_bytes());
    push_string(&mut b, &m.name);
    b.extend_from_slice(&m.value.to_le_bytes());
    b.extend_from_slice(&m.flags.to_le_bytes());
    b.extend_from_slice(&m.speed_min.to_le_bytes());
    b.extend_from_slice(&m.speed_max.to_le_bytes());
    if proto >= 3 {
        b.extend_from_slice(&m.brightness_min.to_le_bytes());
        b.extend_from_slice(&m.brightness_max.to_le_bytes());
    }
    b.extend_from_slice(&m.colors_min.to_le_bytes());
    b.extend_from_slice(&m.colors_max.to_le_bytes());
    b.extend_from_slice(&m.speed.to_le_bytes());
    if proto >= 3 {
        b.extend_from_slice(&m.brightness.to_le_bytes());
    }
    b.extend_from_slice(&m.direction.to_le_bytes());
    b.extend_from_slice(&m.color_mode.to_le_bytes());
    b.extend_from_slice(&(m.colors.len() as u16).to_le_bytes());
    for c in &m.colors {
        b.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    let size = (b.len() + 4) as u32;
    let mut out = size.to_le_bytes().to_vec();
    out.extend(b);
    out
}

pub fn encode_leds(colors: &[Rgb]) -> Vec<u8> {
    let size = (4 + 2 + colors.len() * 4) as u32;
    let mut b = size.to_le_bytes().to_vec();
    b.extend_from_slice(&(colors.len() as u16).to_le_bytes());
    for c in colors {
        b.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    b
}

// ---------------------------------------------------------------- client

pub struct Client {
    stream: TcpStream,
    pub protocol: u32,
    pub list_changed: bool,
}

impl Client {
    pub fn connect(host: &str, port: u16) -> Result<Client, String> {
        let addr: SocketAddr = format!("{host}:{port}")
            .to_socket_addrs()
            .map_err(|e| e.to_string())?
            .next()
            .ok_or("Adresse OpenRGB invalide")?;
        let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800))
            .map_err(|e| format!("Serveur SDK OpenRGB injoignable sur {host}:{port} ({e})"))?;
        stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
        stream.set_nodelay(true).ok();
        let mut c = Client { stream, protocol: 0, list_changed: false };
        c.send(0, REQUEST_PROTOCOL_VERSION, &CLIENT_PROTOCOL.to_le_bytes())?;
        // Servers older than protocol 1 never answer: treat a timeout as version 0.
        c.stream.set_read_timeout(Some(Duration::from_millis(800))).ok();
        let server = match c.recv(REQUEST_PROTOCOL_VERSION) {
            Ok(d) if d.len() >= 4 => u32::from_le_bytes(d[0..4].try_into().unwrap()),
            _ => 0,
        };
        c.stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
        c.protocol = server.min(CLIENT_PROTOCOL);
        let mut name = b"MY CONTROL CENTER".to_vec();
        name.push(0);
        c.send(0, SET_CLIENT_NAME, &name)?;
        Ok(c)
    }

    pub fn send(&mut self, dev: u32, id: u32, data: &[u8]) -> Result<(), String> {
        let mut p = Vec::with_capacity(16 + data.len());
        p.extend_from_slice(b"ORGB");
        p.extend_from_slice(&dev.to_le_bytes());
        p.extend_from_slice(&id.to_le_bytes());
        p.extend_from_slice(&(data.len() as u32).to_le_bytes());
        p.extend_from_slice(data);
        self.stream.write_all(&p).map_err(|e| format!("Envoi OpenRGB: {e}"))
    }

    /// Read packets until one with `id` arrives (skipping device-list notifications).
    pub fn recv(&mut self, id: u32) -> Result<Vec<u8>, String> {
        loop {
            let mut h = [0u8; 16];
            self.stream.read_exact(&mut h).map_err(|e| format!("Lecture OpenRGB: {e}"))?;
            if &h[0..4] != b"ORGB" {
                return Err("Réponse OpenRGB invalide".into());
            }
            let pid = u32::from_le_bytes(h[8..12].try_into().unwrap());
            let len = u32::from_le_bytes(h[12..16].try_into().unwrap()) as usize;
            let mut data = vec![0u8; len];
            self.stream.read_exact(&mut data).map_err(|e| format!("Lecture OpenRGB: {e}"))?;
            if pid == DEVICE_LIST_UPDATED {
                self.list_changed = true;
                continue;
            }
            if pid == id {
                return Ok(data);
            }
        }
    }

    pub fn controller_count(&mut self) -> Result<u32, String> {
        self.send(0, REQUEST_CONTROLLER_COUNT, &[])?;
        let d = self.recv(REQUEST_CONTROLLER_COUNT)?;
        Ok(u32::from_le_bytes(d.get(0..4).ok_or("Réponse vide")?.try_into().unwrap()))
    }

    pub fn controller(&mut self, idx: u32) -> Result<Device, String> {
        let payload = if self.protocol > 0 { self.protocol.to_le_bytes().to_vec() } else { vec![] };
        self.send(idx, REQUEST_CONTROLLER_DATA, &payload)?;
        let d = self.recv(REQUEST_CONTROLLER_DATA)?;
        parse_device(idx, &d, self.protocol)
    }

    pub fn devices(&mut self) -> Result<Vec<Device>, String> {
        let n = self.controller_count()?;
        let mut v = Vec::new();
        for i in 0..n {
            v.push(self.controller(i)?);
        }
        self.list_changed = false;
        Ok(v)
    }

    pub fn update_mode(&mut self, dev: u32, mode_index: usize, mode: &Mode) -> Result<(), String> {
        let data = encode_mode(mode_index, mode, self.protocol);
        self.send(dev, UPDATE_MODE, &data)
    }

    pub fn set_custom_mode(&mut self, dev: u32) -> Result<(), String> {
        self.send(dev, SET_CUSTOM_MODE, &[])
    }

    pub fn update_leds(&mut self, dev: u32, colors: &[Rgb]) -> Result<(), String> {
        self.send(dev, UPDATE_LEDS, &encode_leds(colors))
    }

    pub fn profiles(&mut self) -> Result<Vec<String>, String> {
        if self.protocol < 2 {
            return Err("Profils OpenRGB non supportés par ce serveur (protocole < 2)".into());
        }
        self.send(0, REQUEST_PROFILE_LIST, &[])?;
        let d = self.recv(REQUEST_PROFILE_LIST)?;
        let mut r = Reader::new(&d);
        let _size = r.u32()?;
        let n = r.u16()?;
        (0..n).map(|_| r.string()).collect()
    }

    pub fn load_profile(&mut self, name: &str) -> Result<(), String> {
        let mut b = name.as_bytes().to_vec();
        b.push(0);
        self.send(0, REQUEST_LOAD_PROFILE, &b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_device(proto: u32) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&2i32.to_le_bytes()); // GPU
        push_string(&mut b, "Test GPU");
        if proto >= 1 {
            push_string(&mut b, "Vendor");
        }
        push_string(&mut b, "Desc");
        push_string(&mut b, "1.0");
        push_string(&mut b, "SN");
        push_string(&mut b, "loc");
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        let m = Mode { name: "Direct".into(), flags: MODE_FLAG_HAS_PER_LED_COLOR, color_mode: COLOR_MODE_PER_LED, ..Default::default() };
        let enc = encode_mode(0, &m, proto);
        b.extend_from_slice(&enc[8..]); // strip size + index
        b.extend_from_slice(&1u16.to_le_bytes());
        push_string(&mut b, "Zone");
        b.extend_from_slice(&1i32.to_le_bytes());
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&3u16.to_le_bytes());
        for i in 0..3 {
            push_string(&mut b, &format!("LED {i}"));
            b.extend_from_slice(&0u32.to_le_bytes());
        }
        b.extend_from_slice(&3u16.to_le_bytes());
        for _ in 0..3 {
            b.extend_from_slice(&[255, 0, 128, 0]);
        }
        let mut out = ((b.len() + 4) as u32).to_le_bytes().to_vec();
        out.extend(b);
        out
    }

    #[test]
    fn parse_roundtrip_v3() {
        let d = parse_device(0, &build_device(3), 3).unwrap();
        assert_eq!(d.name, "Test GPU");
        assert_eq!(d.vendor, "Vendor");
        assert_eq!(d.modes.len(), 1);
        assert_eq!(d.modes[0].name, "Direct");
        assert_eq!(d.zones[0].leds_count, 3);
        assert_eq!(d.leds.len(), 3);
        assert_eq!(d.colors[0], Rgb { r: 255, g: 0, b: 128 });
    }

    #[test]
    fn parse_v0() {
        let d = parse_device(0, &build_device(0), 0).unwrap();
        assert_eq!(d.vendor, "");
        assert_eq!(d.colors.len(), 3);
    }

    #[test]
    fn leds_packet() {
        let p = encode_leds(&[Rgb { r: 1, g: 2, b: 3 }]);
        assert_eq!(p, vec![10, 0, 0, 0, 1, 0, 1, 2, 3, 0]);
    }

    #[test]
    fn hex() {
        assert_eq!(Rgb::from_hex("#ff8000"), Some(Rgb { r: 255, g: 128, b: 0 }));
        assert_eq!(Rgb { r: 255, g: 128, b: 0 }.to_hex(), "#ff8000");
        assert_eq!(Rgb::from_hex("zz"), None);
    }
}
