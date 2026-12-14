//! What a channel build's runtime can do, as its package says: `bin\features.json`, written by
//! the package's own scripts.
//!
//! ```json
//! { "settings_live": true, "bindings_live": true, "perf_overlay": ["off","simple","advanced"],
//!   "menu_keys": false, "prepare_shaders": true,
//!   "options": { "resolution": ["auto","3840x2160"], "vsync": ["off","on"], "mip_bias": [] } }
//! ```
//!
//! - `settings_live`: the runtime watches its `settings.ini` and applies a change while it runs,
//!   so the launcher may change the file then (larp_settings.rs).
//! - `bindings_live`: the same for `bindings.ini` (mnk_bindings.rs).
//! - `perf_overlay`: the performance overlay's modes (`perf_overlay` in `settings.ini`).
//! - `menu_keys`: the runtime still opens its own menus over the game.
//! - `prepare_shaders`: the package has `bin\prepare-shaders.ps1`.
//! - `options`: the keys its `launch.ps1` reads from `options.ini`, each with its values; an
//!   empty list, or one that is not a list of values, leaves them to the launcher's own table
//!   (launch_options.rs: numbers).
//!
//! No file (a package made before it): the launcher behaves as it did, refusing changes while
//! the game runs and writing no `options.ini` key, which an older `launch.ps1` would refuse.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file, in the package's `bin` folder.
pub(crate) const FILE: &str = "features.json";

/// The largest file read.
const MOST: u64 = 1 << 20;

/// What the package's runtime can do.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Features {
    pub settings_live: bool,
    pub bindings_live: bool,
    pub perf_overlay: Vec<String>,
    pub menu_keys: bool,
    pub prepare_shaders: bool,
    /// `options.ini`'s keys, each with the values `launch.ps1` takes (empty: see the module).
    pub options: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    settings_live: Option<Value>,
    #[serde(default)]
    bindings_live: Option<Value>,
    #[serde(default)]
    perf_overlay: Option<Value>,
    #[serde(default)]
    menu_keys: Option<Value>,
    #[serde(default)]
    prepare_shaders: Option<Value>,
    #[serde(default)]
    options: Option<Value>,
}

/// A value that is true, or a non-empty list or text: the file's way of saying yes.
fn yes(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::String(s)) => matches!(s.trim(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// A list of values as text (numbers written as the file has them); anything else is empty.
fn values(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(s) => Some(s.trim().to_owned()),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(if *b { "on" } else { "off" }.to_owned()),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// The file's text read; None when it is not a JSON object.
pub(crate) fn parse(text: &str) -> Option<Features> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{FEFF}')).ok()?;
    if !value.is_object() {
        return None;
    }
    let raw: Raw = serde_json::from_value(value).ok()?;
    let options = match &raw.options {
        Some(Value::Object(map)) => map
            .iter()
            .filter(|(key, _)| safe_key(key))
            .map(|(key, value)| (key.to_ascii_lowercase(), values(value)))
            .collect(),
        Some(Value::Array(keys)) => keys
            .iter()
            .filter_map(Value::as_str)
            .filter(|key| safe_key(key))
            .map(|key| (key.to_ascii_lowercase(), Vec::new()))
            .collect(),
        _ => BTreeMap::new(),
    };
    Some(Features {
        settings_live: yes(raw.settings_live.as_ref()),
        bindings_live: yes(raw.bindings_live.as_ref()),
        perf_overlay: raw.perf_overlay.as_ref().map(values).unwrap_or_default(),
        menu_keys: yes(raw.menu_keys.as_ref()),
        prepare_shaders: yes(raw.prepare_shaders.as_ref()),
        options,
    })
}

/// A key `options.ini` may hold: letters, digits and `_`, as `launch.ps1` reads them.
fn safe_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The file of a package (the folder holding `bin\launch.ps1`).
pub(crate) fn path(package: &Path) -> PathBuf {
    package.join("bin").join(FILE)
}

/// What a package's runtime can do; None for a package without the file (or a broken one),
/// which the launcher treats as it did before the file existed.
pub(crate) fn read(package: &Path) -> Option<Features> {
    use std::io::Read;
    let file = std::fs::File::open(path(package)).ok()?;
    let mut text = String::new();
    file.take(MOST).read_to_string(&mut text).ok()?;
    parse(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plans_file_reads_as_written() {
        let f = parse(
            r#"{ "settings_live": true, "bindings_live": true, "perf_overlay": ["off","simple","advanced"],
                 "menu_keys": false, "prepare_shaders": true,
                 "options": { "resolution": ["auto","3840x2160"], "vsync": ["off","on"],
                              "mip_bias": [], "rendering_threads": [5, 6, 7, 8], "card_budget": {"min": 1} } }"#,
        )
        .unwrap();
        assert!(f.settings_live && f.bindings_live && f.prepare_shaders && !f.menu_keys);
        assert_eq!(f.perf_overlay, ["off", "simple", "advanced"]);
        assert_eq!(f.options["resolution"], ["auto", "3840x2160"]);
        assert_eq!(f.options["rendering_threads"], ["5", "6", "7", "8"]);
        // Listed, values left to the launcher.
        assert!(f.options["mip_bias"].is_empty());
        assert!(f.options["card_budget"].is_empty());
    }

    #[test]
    fn a_missing_or_broken_file_is_an_old_package() {
        let dir = std::env::temp_dir().join(format!("vil-features-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        assert_eq!(read(&dir), None);
        std::fs::write(path(&dir), "not json").unwrap();
        assert_eq!(read(&dir), None);
        std::fs::write(path(&dir), "[true]").unwrap();
        assert_eq!(read(&dir), None);
        std::fs::write(path(&dir), "\u{FEFF}{}").unwrap();
        assert_eq!(read(&dir), Some(Features::default()));
        std::fs::write(
            path(&dir),
            r#"{"settings_live": 1, "options": ["vsync", "a=b"]}"#,
        )
        .unwrap();
        let f = read(&dir).unwrap();
        assert!(f.settings_live);
        assert_eq!(f.options.keys().collect::<Vec<_>>(), ["vsync"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
