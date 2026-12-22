//! Language of the few texts Windows, Discord or the native overlay show directly.
//! Everything else stays in French here and is translated by the interface (src/lib/i18n.ts).

use std::sync::atomic::{AtomicUsize, Ordering};

const CODES: [&str; 4] = ["fr", "en", "de", "es"];
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Language of a Windows LANGID; English for the languages the app does not speak.
fn of_langid(id: u16) -> usize {
    match id & 0x3ff {
        0x0c => 0,
        0x07 => 2,
        0x0a => 3,
        _ => 1,
    }
}

/// `wanted`: "fr", "en", "de", "es", or "auto" for the language of Windows.
pub fn set(wanted: &str) {
    let i = CODES.iter().position(|c| *c == wanted).unwrap_or_else(|| of_langid(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }));
    CURRENT.store(i, Ordering::Relaxed);
}

pub fn code() -> &'static str {
    CODES[CURRENT.load(Ordering::Relaxed)]
}

/// The text for the current language, given in the order French, English, German, Spanish.
pub fn pick<'a>(texts: [&'a str; 4]) -> &'a str {
    texts[CURRENT.load(Ordering::Relaxed)]
}

/// Name printed on a key, from its French name.
pub fn key(fr: &str) -> &str {
    let t = match fr {
        "Échap" => ["Échap", "Esc", "Esc", "Esc"],
        "Maj" => ["Maj", "Shift", "Umsch", "Mayús"],
        "Ctrl" => ["Ctrl", "Ctrl", "Strg", "Ctrl"],
        "Espace" => ["Espace", "Space", "Leer", "Espacio"],
        "Impr" => ["Impr", "PrtSc", "Druck", "Impr"],
        "Défil" => ["Défil", "ScrLk", "Rollen", "Despl"],
        "Pause" => ["Pause", "Pause", "Pause", "Pausa"],
        "Retour" => ["Retour", "Back", "Rück", "Retroc"],
        "Entrée" => ["Entrée", "Enter", "Enter", "Intro"],
        "Verr Maj" => ["Verr Maj", "Caps", "Feststell", "Bloq Mayús"],
        "Inser" => ["Inser", "Ins", "Einfg", "Ins"],
        "Suppr" => ["Suppr", "Del", "Entf", "Supr"],
        "Début" => ["Début", "Home", "Pos1", "Inicio"],
        "Fin" => ["Fin", "End", "Ende", "Fin"],
        "Verr" => ["Verr", "Num", "Num", "Bloq"],
        _ => return fr,
    };
    pick(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_of_windows() {
        // fr-FR, fr-CA, en-US, de-AT, es-MX, ja-JP
        assert_eq!([0x040c, 0x0c0c, 0x0409, 0x0c07, 0x080a, 0x0411].map(of_langid), [0, 0, 1, 2, 3, 1]);
    }
}
