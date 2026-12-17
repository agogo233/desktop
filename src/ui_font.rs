//! The interface's fonts (Settings › Appearance): the sans nearly every control draws in,
//! and the mono of keys and code, picked from the fonts on this computer. Kept next to the
//! settings (`list_look.rs`).

use serde::{Deserialize, Serialize};

/// The default sans: Microsoft YaHei on Windows (Geist has no Chinese), Geist elsewhere.
pub const DEFAULT_SANS: &str = if cfg!(target_os = "windows") {
    "Microsoft YaHei"
} else {
    "Geist"
};

/// The default mono of keys and code, Geist Mono on every system: bundled, so it is there.
pub const DEFAULT_MONO: &str = "Geist Mono";

/// The families the interface draws in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiFont {
    pub sans: String,
    pub mono: String,
}

impl Default for UiFont {
    fn default() -> Self {
        UiFont {
            sans: DEFAULT_SANS.to_owned(),
            mono: DEFAULT_MONO.to_owned(),
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("ui-font.json")
}

pub fn load() -> UiFont {
    crate::window_frame::kept()
        .then(path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Blocking: call it off the main thread.
pub fn save(font: UiFont) {
    let Some(path) = path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    let written = serde_json::to_vec(&font)
        .map_err(std::io::Error::other)
        .and_then(|json| crate::folders::write_whole(&path, &json));
    if written.is_err() {
        eprintln!("nimbra: could not save the interface's fonts");
    }
}

// The families every `.font_family(crate::theme::sans())` and `text_width` reads. They start
// at the defaults, so what draws is right before the saved choice is applied (`init`).
static SANS: std::sync::RwLock<&'static str> = std::sync::RwLock::new(DEFAULT_SANS);
static MONO: std::sync::RwLock<&'static str> = std::sync::RwLock::new(DEFAULT_MONO);

fn read(slot: &std::sync::RwLock<&'static str>) -> &'static str {
    *slot.read().unwrap_or_else(|e| e.into_inner())
}

/// The sans nearly every control draws in.
pub fn sans() -> &'static str {
    read(&SANS)
}

/// The mono keys and code draw in.
pub fn mono() -> &'static str {
    read(&MONO)
}

/// Draws in these families from now on. Picking a font is rare, and a `&'static str` is what
/// `text_width` and every `.font_family()` want, so a name leaked a switch is fine.
pub fn apply(sans: &str, mono: &str) {
    if read(&SANS) != sans {
        *SANS.write().unwrap_or_else(|e| e.into_inner()) =
            Box::leak(sans.to_owned().into_boxed_str());
    }
    if read(&MONO) != mono {
        *MONO.write().unwrap_or_else(|e| e.into_inner()) =
            Box::leak(mono.to_owned().into_boxed_str());
    }
}

/// Draws in what was picked, before any window opens (`main.rs`, beside the settings).
pub fn init() {
    let font = load();
    apply(&font.sans, &font.mono);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_older_file_reads_as_the_defaults() {
        let none: UiFont = serde_json::from_str("{}").unwrap();
        assert_eq!(none, UiFont::default());
        assert!(!none.sans.is_empty());
        assert!(!none.mono.is_empty());
    }
}
