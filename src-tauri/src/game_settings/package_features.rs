// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a channel build's runtime can do, as its package says: `bin\features.json`, written by
//! the package's own scripts.
//!
//! ```json
//! { "format": 1, "settings_live": true, "status_file": "preferences/7952987A/settings.status.json",
//!   "frame_rate_in_settings": true, "perf_overlay": ["off", "simple", "advanced"],
//!   "bindings_live": true, "menu_keys": false, "prepare_shaders": true,
//!   "prepare_shaders_script": "bin/prepare-shaders.ps1", "runtimes": "bin/runtimes.json",
//!   "cache_from_launcher": true, "single_player": true,
//!   "options": {
//!     "vsync": { "values": ["default", "off", "on"], "default_is": "off" },
//!     "mip_bias": { "values": ["default", "auto", "auto-soft", "off"], "default_is": "auto",
//!                   "number": { "min": -4, "max": 4, "decimals": 2 } },
//!     "stream_budget": { "values": ["default"], "number": { "min": 1, "max": 9999999, "unit": "MB" } },
//!     "overlay_theme": { "values": ["default"], "theme": { "presets": ["ember", "zinc"] } } } }
//! ```
//!
//! - `settings_live`: the runtime watches its `settings.ini` and applies a change while it runs,
//!   so the launcher may change the file then (runtime/options_file.rs); `status_file` is where it says
//!   what it runs with.
//! - `frame_rate_in_settings`: the frame-rate cap is `settings.ini`'s `frame_rate` (the package's
//!   `launch.ps1` moved it there once); `options.ini` no longer sets it.
//! - `bindings_live`: the same for `bindings.ini` (mnk_bindings.rs).
//! - `perf_overlay`: the performance overlay's modes (`perf_overlay` in `settings.ini`).
//! - `menu_keys`: the runtime still opens its own menus over the game.
//! - `prepare_shaders`: the package prepares its shaders without starting the game, through
//!   `prepare_shaders_script`. `runtimes`: the list of its runtime files (client_runtimes.rs).
//! - `cache_from_launcher`: its shader and pipeline cache is the folder the launcher names in
//!   `ROMEVI_CACHE_DIR` (one for each channel, shared by its builds); without it, the package
//!   keeps its own `cache` folder.
//! - `single_player`: its `launch.ps1` takes `-SinglePlayer`, the plain game with no framework,
//!   server or online mode, its own saves kept apart from the online ones (Developer mode's
//!   "Launch single-player").
//! - `options`: exactly the keys its `launch.ps1` reads from `options.ini` (it stops a launch on
//!   any other), each with its `values` (the first is `default`), what `default` behaves as
//!   (`default_is`), a `number` range it also takes, and a `theme`'s presets. An older form, a
//!   plain list of values per key, is read too.
//!
//! No file (a package made before it): the launcher behaves as it did, refusing changes while
//! the game runs and writing no `options.ini` key, which an older `launch.ps1` would refuse.

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file, in the package's `bin` folder.
pub(crate) const FILE: &str = "features.json";

/// The largest file read, in bytes (1 MiB).
const MOST: u64 = 1 << 20;
/// The most decimals a number option is shown with.
const MAX_DECIMALS: u64 = 6;
/// The longest option key taken, in characters.
const KEY_MAX_CHARS: usize = 64;

/// What the package's runtime can do.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Features {
    pub settings_live: bool,
    pub bindings_live: bool,
    pub frame_rate_in_settings: bool,
    pub perf_overlay: Vec<String>,
    pub menu_keys: bool,
    pub prepare_shaders: bool,
    /// The shader cache is the folder `ROMEVI_CACHE_DIR` names, not the package's `cache`.
    pub cache_from_launcher: bool,
    /// `launch.ps1 -SinglePlayer` starts the plain game, without the framework or a server.
    pub single_player: bool,
    /// Paths in the package, `/`-separated and checked to stay inside it.
    pub status_file: Option<String>,
    pub prepare_shaders_script: Option<String>,
    pub runtimes: Option<String>,
    /// `options.ini`'s keys (lower case), each with what `launch.ps1` takes for it.
    pub options: BTreeMap<String, OptionSpec>,
}

/// What `launch.ps1` takes for one `options.ini` key.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OptionSpec {
    /// The listed values, in the listed case, without `default` (which every key takes).
    pub values: Vec<String>,
    /// The listed value `default` behaves as.
    pub default_is: Option<String>,
    /// A number it also takes.
    pub number: Option<NumberSpec>,
    /// A colour theme's presets.
    pub presets: Vec<String>,
}

/// A number range an option takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct NumberSpec {
    pub min: f64,
    pub max: f64,
    /// Decimal places; 0 is a whole number.
    pub decimals: u32,
    pub unit: Option<String>,
}

impl Features {
    /// The package's file at a relative path it names, else at `fallback`.
    pub(crate) fn file(&self, package: &Path, named: Option<&String>, fallback: &str) -> PathBuf {
        let relative = named
            .map(String::as_str)
            .filter(|path| inside(path))
            .unwrap_or(fallback);
        relative
            .split('/')
            .fold(package.to_path_buf(), |path, part| path.join(part))
    }
}

/// A relative path that stays inside the package: no root, no drive, no `..`.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with(['/', '\\'])
        && !path.contains(':')
        && path
            .split(['/', '\\'])
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// A value that is true, or a non-empty list or text: the file's way of saying yes.
fn yes(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        Some(Value::String(text)) => matches!(text.trim(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// A list of values as text (numbers written as the file has them); anything else is empty.
fn values(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text.trim().to_owned()),
                Value::Number(number) => Some(number.to_string()),
                Value::Bool(flag) => Some(if *flag { "on" } else { "off" }.to_owned()),
                _ => None,
            })
            .filter(|text| !text.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Text, trimmed, when the value is a non-empty string.
fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// One option's entry: an object as built, or an older plain list of values.
fn spec(value: &Value) -> OptionSpec {
    let listed = |list: Option<&Value>| -> Vec<String> {
        values(list)
            .into_iter()
            .filter(|word| !word.eq_ignore_ascii_case("default"))
            .collect()
    };
    let Value::Object(map) = value else {
        return OptionSpec {
            values: listed(Some(value)),
            ..OptionSpec::default()
        };
    };
    let number = map
        .get("number")
        .and_then(Value::as_object)
        .and_then(|spec| {
            let min = spec.get("min")?.as_f64()?;
            let max = spec.get("max")?.as_f64()?;
            (min.is_finite() && max.is_finite() && min <= max).then(|| NumberSpec {
                min,
                max,
                decimals: spec
                    .get("decimals")
                    .and_then(Value::as_u64)
                    .map_or(0, |decimals| decimals.min(MAX_DECIMALS) as u32),
                unit: text(spec.get("unit")),
            })
        });
    let words = listed(map.get("values"));
    let default_is = text(map.get("default_is")).and_then(|named| {
        words
            .iter()
            .find(|word| word.eq_ignore_ascii_case(&named))
            .cloned()
    });
    let presets = map
        .get("theme")
        .and_then(Value::as_object)
        .map(|theme| values(theme.get("presets")))
        .unwrap_or_default();
    OptionSpec {
        values: words,
        default_is,
        number,
        presets,
    }
}

/// The file's text read; None when it is not a JSON object.
pub(crate) fn parse(text_in: &str) -> Option<Features> {
    let value: Value = serde_json::from_str(text_in.trim_start_matches('\u{FEFF}')).ok()?;
    let Value::Object(raw) = value else {
        return None;
    };
    let options = match raw.get("options") {
        Some(Value::Object(map)) => map
            .iter()
            .filter(|(key, _)| safe_key(key))
            .map(|(key, value)| (key.to_ascii_lowercase(), spec(value)))
            .collect(),
        Some(Value::Array(keys)) => keys
            .iter()
            .filter_map(Value::as_str)
            .filter(|key| safe_key(key))
            .map(|key| (key.to_ascii_lowercase(), OptionSpec::default()))
            .collect(),
        _ => BTreeMap::new(),
    };
    let path = |key: &str| text(raw.get(key)).filter(|relative| inside(relative));
    Some(Features {
        settings_live: yes(raw.get("settings_live")),
        bindings_live: yes(raw.get("bindings_live")),
        frame_rate_in_settings: yes(raw.get("frame_rate_in_settings")),
        perf_overlay: values(raw.get("perf_overlay")),
        menu_keys: yes(raw.get("menu_keys")),
        prepare_shaders: yes(raw.get("prepare_shaders")),
        cache_from_launcher: yes(raw.get("cache_from_launcher")),
        single_player: yes(raw.get("single_player")),
        status_file: path("status_file"),
        prepare_shaders_script: path("prepare_shaders_script"),
        runtimes: path("runtimes"),
        options,
    })
}
/// A key `options.ini` may hold: letters, digits and `_`, as `launch.ps1` reads them.
fn safe_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= KEY_MAX_CHARS
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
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
    fn the_packages_file_reads_as_built() {
        let features = parse(
            r#"{ "format": 1, "settings_live": true, "status_file": "preferences/7952987A/settings.status.json",
                 "frame_rate_in_settings": true, "perf_overlay": ["off","simple","advanced"],
                 "bindings_live": true, "menu_keys": false, "prepare_shaders": true,
                 "prepare_shaders_script": "bin/prepare-shaders.ps1", "runtimes": "../outside.json",
                 "cache_from_launcher": true, "single_player": true,
                 "options": {
                   "vsync": { "values": ["default", "off", "on"], "default_is": "off" },
                   "game_language": { "values": ["default", "auto", "en-US"], "default_is": "auto" },
                   "mip_bias": { "values": ["default","auto","auto-soft","off"], "default_is": "auto",
                                 "number": { "min": -4, "max": 4, "decimals": 2 } },
                   "stream_budget": { "values": ["default"], "number": { "min": 1, "max": 9999999, "unit": "MB" } },
                   "overlay_theme": { "values": ["default"], "theme": { "presets": ["ember", "zinc"], "colours": ["bg"] } },
                   "a=b": { "values": ["x"] } } }"#,
        )
        .unwrap();
        assert!(
            features.settings_live
                && features.bindings_live
                && features.prepare_shaders
                && features.frame_rate_in_settings
                && features.cache_from_launcher
                && features.single_player
                && !features.menu_keys
        );
        assert_eq!(features.perf_overlay, ["off", "simple", "advanced"]);
        assert_eq!(
            features.prepare_shaders_script.as_deref(),
            Some("bin/prepare-shaders.ps1")
        );
        // A path out of the package is not taken.
        assert_eq!(features.runtimes, None);
        assert_eq!(
            features.file(
                Path::new("pkg"),
                features.runtimes.as_ref(),
                "bin/runtimes.json"
            ),
            Path::new("pkg").join("bin").join("runtimes.json")
        );
        assert_eq!(
            features.options.keys().collect::<Vec<_>>(),
            [
                "game_language",
                "mip_bias",
                "overlay_theme",
                "stream_budget",
                "vsync"
            ]
        );
        assert_eq!(features.options["vsync"].values, ["off", "on"]);
        assert_eq!(features.options["vsync"].default_is.as_deref(), Some("off"));
        assert_eq!(features.options["game_language"].values, ["auto", "en-US"]);
        let mip = &features.options["mip_bias"];
        assert_eq!(mip.values, ["auto", "auto-soft", "off"]);
        let number = mip.number.as_ref().unwrap();
        assert_eq!((number.min, number.max, number.decimals), (-4.0, 4.0, 2));
        let budget = features.options["stream_budget"].number.as_ref().unwrap();
        assert_eq!((budget.decimals, budget.unit.as_deref()), (0, Some("MB")));
        assert!(features.options["stream_budget"].values.is_empty());
        assert_eq!(features.options["overlay_theme"].presets, ["ember", "zinc"]);
    }

    #[test]
    fn the_older_list_form_reads_too() {
        let features = parse(r#"{ "options": { "resolution": ["auto","3840x2160"], "rendering_threads": [5, 6], "mip_bias": [] } }"#).unwrap();
        assert_eq!(features.options["resolution"].values, ["auto", "3840x2160"]);
        assert_eq!(features.options["rendering_threads"].values, ["5", "6"]);
        assert!(features.options["mip_bias"].values.is_empty());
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
            "{\r\n\"settings_live\": 1, \"options\": [\"vsync\", \"a=b\"]}",
        )
        .unwrap();
        let features = read(&dir).unwrap();
        assert!(features.settings_live);
        assert_eq!(features.options.keys().collect::<Vec<_>>(), ["vsync"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
