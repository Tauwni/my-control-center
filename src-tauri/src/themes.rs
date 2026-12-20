//! Overlay theme files (.mcctheme): export a personal theme, import one made by someone else.
//! Imported files are untrusted: only known style settings with the right type are kept.

use crate::config::{InputOverlayCfg, OverlayCfg, SavedTheme};
use serde_json::{Map, Value};

const FORMAT: &str = "mcc-overlay-theme";
const MAX_FILE: u64 = 64 * 1024;

/// Settings that are preferences of the person, not part of a look.
fn excluded(kind: &str) -> &'static [&'static str] {
    if kind == "stats" {
        &["enabled", "only_in_game", "theme"]
    } else {
        &["enabled", "theme", "layout", "iso", "show_keyboard", "show_mouse"]
    }
}

/// Keeps only the style settings this version knows, with the type of their default value.
pub fn sanitize(kind: &str, data: &Value) -> Result<Value, String> {
    let defaults = match kind {
        "stats" => serde_json::to_value(OverlayCfg::default()),
        "input" => serde_json::to_value(InputOverlayCfg::default()),
        _ => return Err("Type de thème inconnu".into()),
    }
    .map_err(|e| e.to_string())?;
    let (Some(def), Some(src)) = (defaults.as_object(), data.as_object()) else {
        return Err("Thème illisible".into());
    };
    let mut out = Map::new();
    for (k, dv) in def {
        if excluded(kind).contains(&k.as_str()) {
            continue;
        }
        let Some(v) = src.get(k) else { continue };
        let ok = match (dv, v) {
            (Value::Bool(_), Value::Bool(_)) => true,
            (Value::Number(_), Value::Number(n)) => n.as_i64().map(|x| (-10_000..=10_000).contains(&x)).unwrap_or(false),
            (Value::String(_), Value::String(t)) => t.chars().count() <= 40,
            (Value::Array(_), Value::Array(a)) => a.len() <= 20 && a.iter().all(|x| x.as_str().map(|t| t.len() <= 20).unwrap_or(false)),
            (Value::Object(_), Value::Object(o)) => o.len() <= 20 && o.iter().all(|(k, x)| k.len() <= 20 && x.as_str().map(|t| t.chars().count() <= 16).unwrap_or(false)),
            _ => false,
        };
        if ok {
            out.insert(k.clone(), v.clone());
        }
    }
    if out.is_empty() {
        return Err("Ce fichier ne contient aucun réglage d'overlay reconnu".into());
    }
    Ok(Value::Object(out))
}

pub fn export(path: &str, t: &SavedTheme) -> Result<(), String> {
    let data = sanitize(&t.kind, &t.data)?;
    let v = serde_json::json!({
        "format": FORMAT,
        "version": 1,
        "name": t.name.chars().take(40).collect::<String>(),
        "author": t.author.chars().take(40).collect::<String>(),
        "kind": t.kind,
        "data": data,
    });
    std::fs::write(path, serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn import(path: &str) -> Result<SavedTheme, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_FILE {
        return Err("Fichier trop gros pour un thème".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "Ce fichier n'est pas un thème MY CONTROL CENTER".to_string())?;
    if v.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err("Ce fichier n'est pas un thème MY CONTROL CENTER".into());
    }
    let kind = v.get("kind").and_then(|k| k.as_str()).unwrap_or("").to_string();
    let data = sanitize(&kind, v.get("data").unwrap_or(&Value::Null))?;
    let clean = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().filter(|c| !c.is_control()).take(40).collect::<String>();
    let name = clean("name");
    Ok(SavedTheme {
        id: format!("t{}", crate::util::now_ms()),
        name: if name.trim().is_empty() { "Thème importé".into() } else { name },
        kind,
        author: clean("author"),
        created: crate::util::now_ms(),
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_keeps_known_style_keys_only() {
        let d = serde_json::json!({"color": "#FF0000", "enabled": true, "font_size": 20, "evil": "x", "border": "yes", "labels": {"GPU": "Carte"}});
        let s = sanitize("stats", &d).unwrap();
        assert_eq!(s["color"], "#FF0000");
        assert_eq!(s["font_size"], 20);
        assert_eq!(s["labels"]["GPU"], "Carte");
        assert!(s.get("enabled").is_none(), "preferences are not part of a theme");
        assert!(s.get("evil").is_none());
        assert!(s.get("border").is_none(), "wrong type dropped");
        assert!(sanitize("other", &d).is_err());
    }

    #[test]
    fn export_then_import_round_trip() {
        let dir = std::env::temp_dir().join(format!("mcc-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.mcctheme");
        let t = SavedTheme { name: "Mon néon".into(), kind: "input".into(), data: serde_json::json!({"key_color": "#00E5FF", "layout": "full", "fade_ms": 300}), ..Default::default() };
        export(p.to_str().unwrap(), &t).unwrap();
        let back = import(p.to_str().unwrap()).unwrap();
        assert_eq!(back.name, "Mon néon");
        assert_eq!(back.data["key_color"], "#00E5FF");
        assert!(back.data.get("layout").is_none());
        std::fs::write(&p, "{\"format\":\"autre\"}").unwrap();
        assert!(import(p.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
