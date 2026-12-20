//! Cooling Center on top of FanControl (Rem0o/FanControl.Releases).
//! MY CONTROL CENTER never writes to fan controllers itself: FanControl owns the
//! hardware. We read its configurations and switch between them with its
//! documented command line (`FanControl.exe --config <file>`).
//! Fan speeds / temperatures shown come from LibreHardwareMonitor.

use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Default)]
pub struct Curve {
    pub name: String,
    /// graph | linear | flat | mix | sync | trigger | other
    pub kind: String,
    /// (temperature °C, fan %) when the curve is a graph/linear
    pub points: Vec<(f64, f64)>,
    pub sensor: String,
}

#[derive(Serialize, Clone, Default)]
pub struct Control {
    pub name: String,
    pub identifier: String,
    pub enabled: bool,
    pub curve: String,
    pub manual: bool,
    pub manual_value: Option<f64>,
}

#[derive(Serialize, Clone, Default)]
pub struct FcConfig {
    pub file: String,
    pub name: String,
    pub curves: Vec<Curve>,
    pub controls: Vec<Control>,
    pub error: String,
}

#[derive(Serialize, Clone, Default)]
pub struct CoolingStatus {
    pub installed: bool,
    pub running: bool,
    pub exe: String,
    pub version: String,
    pub configs: Vec<FcConfig>,
    pub config_dir: String,
}

pub fn config_dir(exe: &str) -> PathBuf {
    Path::new(exe).with_file_name("Configurations")
}

fn parse_points(v: &Value) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    for p in v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if let Some(s) = p.as_str() {
            let mut it = s.split(',').map(|x| x.trim().parse::<f64>());
            if let (Some(Ok(a)), Some(Ok(b))) = (it.next(), it.next()) {
                pts.push((a, b));
            }
        } else if let (Some(a), Some(b)) = (p["X"].as_f64(), p["Y"].as_f64()) {
            pts.push((a, b));
        }
    }
    pts
}

pub fn parse_config(path: &Path) -> FcConfig {
    let mut c = FcConfig {
        file: path.to_string_lossy().to_string(),
        name: path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        ..Default::default()
    };
    let s = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            c.error = e.to_string();
            return c;
        }
    };
    let v: Value = match serde_json::from_str(s.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(e) => {
            c.error = format!("JSON invalide: {e}");
            return c;
        }
    };
    let fc = &v["FanControl"];
    for cu in fc["FanCurves"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        let kind = if cu.get("Points").is_some() {
            "graph"
        } else if cu.get("MinTemperature").is_some() || cu.get("MinimumTemperature").is_some() {
            "linear"
        } else if cu.get("Percent").is_some() {
            "flat"
        } else if cu.get("SelectedFanCurves").is_some() {
            "mix"
        } else if cu.get("IdleTemperature").is_some() {
            "trigger"
        } else {
            "other"
        };
        let mut points = parse_points(&cu["Points"]);
        if kind == "linear" {
            let t0 = cu["MinTemperature"].as_f64().or(cu["MinimumTemperature"].as_f64()).unwrap_or(30.0);
            let t1 = cu["MaxTemperature"].as_f64().or(cu["MaximumTemperature"].as_f64()).unwrap_or(80.0);
            let p0 = cu["MinFanSpeed"].as_f64().unwrap_or(20.0);
            let p1 = cu["MaxFanSpeed"].as_f64().unwrap_or(100.0);
            points = vec![(t0, p0), (t1, p1)];
        }
        if kind == "flat" {
            let p = cu["Percent"].as_f64().unwrap_or(0.0);
            points = vec![(20.0, p), (100.0, p)];
        }
        c.curves.push(Curve {
            name: cu["Name"].as_str().unwrap_or("").into(),
            kind: kind.into(),
            points,
            sensor: cu["SelectedTempSource"]["Identifier"].as_str().unwrap_or("").into(),
        });
    }
    for ct in fc["Controls"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        c.controls.push(Control {
            name: ct["Name"].as_str().unwrap_or("").into(),
            identifier: ct["Identifier"].as_str().unwrap_or("").into(),
            enabled: ct["Enable"].as_bool().unwrap_or(false),
            curve: ct["SelectedFanCurve"]["Name"].as_str().unwrap_or("").into(),
            manual: ct["ManualControl"].as_bool().unwrap_or(false),
            manual_value: ct["ManualControlValue"].as_f64(),
        });
    }
    c
}

pub fn status(exe: &str) -> CoolingStatus {
    let installed = Path::new(exe).exists();
    let mut st = CoolingStatus {
        installed,
        exe: exe.into(),
        running: crate::util::running_process_names().iter().any(|p| p == "fancontrol.exe"),
        ..Default::default()
    };
    if !installed {
        return st;
    }
    let dir = config_dir(exe);
    st.config_dir = dir.to_string_lossy().to_string();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && p.extension().map(|x| x == "json").unwrap_or(false) {
                st.configs.push(parse_config(&p));
            }
        }
    }
    if let Some(v) = st
        .configs
        .first()
        .and_then(|c| std::fs::read_to_string(&c.file).ok())
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
    {
        st.version = v["__VERSION__"].as_str().unwrap_or("").into();
    }
    st
}

/// Switch FanControl to another configuration (starts FanControl if needed).
pub fn switch_config(exe: &str, file: &str) -> Result<(), String> {
    if !Path::new(file).exists() {
        return Err(format!("Configuration introuvable : {file}"));
    }
    // Validate it parses before handing it to FanControl.
    let parsed = parse_config(Path::new(file));
    if !parsed.error.is_empty() {
        return Err(parsed.error);
    }
    crate::util::spawn_detached(exe, &["--config", file, "--minimized"])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_fancontrol_config() {
        let dir = std::env::temp_dir().join("mcc-test-fc");
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("t.json");
        std::fs::write(&f, r#"{"__VERSION__":"268","FanControl":{"Controls":[{"Name":"CPU fan","Identifier":"/lpc/x/control/0","Enable":true,"SelectedFanCurve":{"Name":"Silent"}}],
          "FanCurves":[{"Name":"Plat","Percent":50},{"Name":"Silent","Points":["30,20","60,45","80,100"],"SelectedTempSource":{"Identifier":"/amdcpu/0/temperature/2"}}]}}"#).unwrap();
        let c = parse_config(&f);
        assert_eq!(c.curves.len(), 2);
        assert_eq!(c.curves[0].kind, "flat");
        assert_eq!(c.curves[1].points, vec![(30.0, 20.0), (60.0, 45.0), (80.0, 100.0)]);
        assert_eq!(c.controls[0].curve, "Silent");
    }
}
