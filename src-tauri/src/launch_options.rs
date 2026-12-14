//! A channel build's launch options: `<package>\options.ini`, which the package's
//! `bin\launch.ps1` reads at each start and turns into the runtime's start-up switches
//! (`LARP_*` variables and command-line arguments). Everything here takes effect at the
//! game's next start.
//!
//! The file is `key = value` lines; `;` or `#` starts a comment; `launch.ps1` refuses a key it
//! does not know, so the launcher writes only the keys the package's `bin\features.json` lists
//! (package_features.rs), each checked against the values it lists or, for a number, this
//! table's range. A package without that file gets no key at all. Default removes the key's
//! line, so `launch.ps1` keeps its own default. Every other line stays as it was.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// The file, in the package's folder (beside `bin`).
pub(crate) const FILE: &str = "options.ini";

/// The value that leaves `launch.ps1`'s own: the key's line is removed.
pub(crate) const DEFAULT: &str = "default";

/// The file of a package.
pub(crate) fn path(package: &Path) -> PathBuf {
    package.join(FILE)
}

/// Where an option shows in the build's Game settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Group {
    Display,
    Advanced,
    Controller,
}

/// The values an option takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// One of these (the package's own list wins where it gives one).
    Choice(&'static [&'static str]),
    /// A whole number in this range.
    Whole { min: u64, max: u64 },
    /// A number with a decimal part, in this range.
    Decimal { min: f64, max: f64 },
}

/// One option `launch.ps1` may read.
pub(crate) struct LaunchOption {
    pub key: &'static str,
    pub group: Group,
    pub kind: Kind,
}

const SWITCH: &[&str] = &["off", "on"];

const fn option(key: &'static str, group: Group, kind: Kind) -> LaunchOption {
    LaunchOption { key, group, kind }
}

/// Every option the launcher knows, in the order the window shows them in their group. A key
/// the package lists that is not here is not offered.
pub(crate) const OPTIONS: &[LaunchOption] = &[
    option(
        "resolution",
        Group::Display,
        Kind::Choice(&[
            "auto",
            "3840x2400",
            "3840x2160",
            "2560x1600",
            "2560x1440",
            "1920x1200",
            "1920x1080",
            "1680x1050",
            "1664x936",
            "1280x800",
            "1280x720",
        ]),
    ),
    option("ultrawide", Group::Display, Kind::Choice(SWITCH)),
    option("vsync", Group::Display, Kind::Choice(SWITCH)),
    option("tearing", Group::Display, Kind::Choice(SWITCH)),
    option("hide_pipeline_banner", Group::Display, Kind::Choice(SWITCH)),
    option(
        "game_language",
        Group::Advanced,
        Kind::Choice(&[
            "auto", "en-us", "fr-fr", "de-de", "it-it", "es-es", "es-mx", "pt-br", "pt-pt",
            "ru-ru", "pl-pl", "ko-kr", "zh-cn", "zh-tw",
        ]),
    ),
    option(
        "dlss_preset",
        Group::Advanced,
        Kind::Choice(&["m", "l", "k", "j", "e", "d", "c", "b", "a"]),
    ),
    option("async_compute", Group::Advanced, Kind::Choice(SWITCH)),
    option("lazy_pipelines", Group::Advanced, Kind::Choice(SWITCH)),
    option(
        "rendering_threads",
        Group::Advanced,
        Kind::Choice(&["5", "6", "7", "8"]),
    ),
    option(
        "mip_bias",
        Group::Advanced,
        Kind::Decimal {
            min: -4.0,
            max: 4.0,
        },
    ),
    option(
        "stream_budget",
        Group::Advanced,
        Kind::Whole {
            min: 1,
            max: 9_999_999,
        },
    ),
    option(
        "card_budget",
        Group::Advanced,
        Kind::Whole {
            min: 1,
            max: 9_999_999,
        },
    ),
    option(
        "texture_cache_mb",
        Group::Advanced,
        Kind::Whole {
            min: 1,
            max: 9_999_999,
        },
    ),
    option(
        "dstorage_cache_gb",
        Group::Advanced,
        Kind::Whole { min: 0, max: 4096 },
    ),
    option("gpu_crash_details", Group::Advanced, Kind::Choice(SWITCH)),
    option(
        "ds_input",
        Group::Controller,
        Kind::Choice(&["auto", "native", "sdl"]),
    ),
    option("ds_triggers", Group::Controller, Kind::Choice(SWITCH)),
    option(
        "ds_trigger_strength",
        Group::Controller,
        Kind::Choice(&["strong", "medium", "weak", "off"]),
    ),
    option(
        "ds_lightbar",
        Group::Controller,
        Kind::Choice(&["dynamic", "off", "blue", "red", "amber", "magenta"]),
    ),
    option("ds_haptics", Group::Controller, Kind::Choice(SWITCH)),
];

/// The option a key names.
pub(crate) fn option_of(key: &str) -> Option<&'static LaunchOption> {
    OPTIONS.iter().find(|o| o.key.eq_ignore_ascii_case(key))
}

/// A line's key and value as `launch.ps1` reads them: comments cut, both trimmed, lower case.
fn entry(line: &str) -> Option<(String, String)> {
    let t = line.trim_start_matches('\u{FEFF}');
    let t = t.split([';', '#']).next().unwrap_or("").trim();
    if t.is_empty() {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    Some((
        key.trim().to_ascii_lowercase(),
        value.trim().to_ascii_lowercase(),
    ))
}

/// The value the file gives a key (its last line), else [`DEFAULT`].
pub(crate) fn current(text: &str, key: &str) -> String {
    let key = key.to_ascii_lowercase();
    text.lines()
        .rev()
        .filter_map(entry)
        .find(|(k, _)| *k == key)
        .map_or_else(|| DEFAULT.to_owned(), |(_, v)| v)
}

/// The file with `key = value` in place of the key's lines (the last one keeps its place and
/// line ending, earlier ones go), at the end when it has none; [`DEFAULT`] removes them. Every
/// other line stays byte for byte.
pub(crate) fn set(text: &str, key: &str, value: &str) -> String {
    let key = key.to_ascii_lowercase();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let matching: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| entry(l).is_some_and(|(k, _)| k == key))
        .map(|(i, _)| i)
        .collect();
    let mut out = String::with_capacity(text.len() + 32);
    let last = matching.last().copied();
    for (i, line) in lines.iter().enumerate() {
        if !matching.contains(&i) {
            out.push_str(line);
            continue;
        }
        if Some(i) == last && value != DEFAULT {
            let body = line.trim_end_matches(['\r', '\n']);
            let end = &line[body.len()..];
            out.push_str(&format!("{key} = {value}{end}"));
        }
    }
    if last.is_none() && value != DEFAULT {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(newline);
        }
        out.push_str(&format!("{key} = {value}{newline}"));
    }
    out
}

/// Why a change is refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The package does not list the key (or has no `features.json`), or the launcher does not
    /// know it.
    NotOffered,
    UnknownValue,
}

/// The values a choice option offers for a package: its own list (without `default`) where it
/// gives one, else the table's.
fn choices(o: &LaunchOption, listed: &[String]) -> Vec<String> {
    let Kind::Choice(table) = o.kind else {
        return Vec::new();
    };
    let own: Vec<String> = listed
        .iter()
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty() && v != DEFAULT)
        .collect();
    if own.is_empty() {
        table.iter().map(|v| (*v).to_owned()).collect()
    } else {
        own
    }
}

/// A value checked against an option's values; the value as written (lower case, numbers
/// tidied), or None.
fn checked(o: &LaunchOption, listed: &[String], value: &str) -> Option<String> {
    let value = value.trim().to_ascii_lowercase();
    if value == DEFAULT || value.is_empty() {
        return Some(DEFAULT.to_owned());
    }
    match o.kind {
        Kind::Choice(_) => choices(o, listed).contains(&value).then_some(value),
        Kind::Whole { min, max } => value
            .parse::<u64>()
            .ok()
            .filter(|n| (min..=max).contains(n))
            .map(|n| n.to_string()),
        Kind::Decimal { min, max } => value
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && (min..=max).contains(n))
            .map(|n| {
                let text = format!("{n:.3}");
                text.trim_end_matches('0').trim_end_matches('.').to_owned()
            })
            .map(|t| if t == "-0" { "0".to_owned() } else { t }),
    }
}

/// `text` with one option changed, after checking it against what the package lists.
pub(crate) fn change(
    text: &str,
    features: Option<&crate::package_features::Features>,
    key: &str,
    value: &str,
) -> Result<String, Refused> {
    let features = features.ok_or(Refused::NotOffered)?;
    let o = option_of(key).ok_or(Refused::NotOffered)?;
    let listed = features.options.get(o.key).ok_or(Refused::NotOffered)?;
    let value = checked(o, listed, value).ok_or(Refused::UnknownValue)?;
    Ok(set(text, o.key, &value))
}

/// One option as the window shows it.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct OptionView {
    pub key: &'static str,
    pub group: Group,
    /// The values offered, without `default`; empty for a number.
    pub choices: Vec<String>,
    /// For a number: its range, and whether it takes a decimal part.
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub decimal: bool,
    /// The file's value, `default` when it has none.
    pub value: String,
    /// The value the running game started with; None when it does not run.
    pub started: Option<String>,
}

/// The options a package offers, in the table's order, with the file's values. `started`: the
/// file as it was when the running game started (None when it does not run).
pub(crate) fn view(
    text: &str,
    features: Option<&crate::package_features::Features>,
    started: Option<&str>,
) -> Vec<OptionView> {
    let Some(features) = features else {
        return Vec::new();
    };
    OPTIONS
        .iter()
        .filter_map(|o| {
            let listed = features.options.get(o.key)?;
            let (min, max, decimal) = match o.kind {
                Kind::Choice(_) => (None, None, false),
                Kind::Whole { min, max } => (Some(min as f64), Some(max as f64), false),
                Kind::Decimal { min, max } => (Some(min), Some(max), true),
            };
            Some(OptionView {
                key: o.key,
                group: o.group,
                choices: choices(o, listed),
                min,
                max,
                decimal,
                value: current(text, o.key),
                started: started.map(|s| current(s, o.key)),
            })
        })
        .collect()
}

/// Where the launcher keeps the file as the running game started with it.
pub(crate) fn started_file(state: &Path) -> PathBuf {
    state.join("options-at-start.ini")
}

/// The overlays' colours (`overlay_theme`): not a choice of the player's, but the launcher's own
/// neutral dark look, where the package lists a preset for it. None: the package takes none.
pub(crate) fn overlay_theme(features: &crate::package_features::Features) -> Option<&'static str> {
    let listed = features.options.get("overlay_theme")?;
    ["zinc", "ink"]
        .into_iter()
        .find(|preset| listed.iter().any(|v| v.eq_ignore_ascii_case(preset)))
}

/// `text` with the launcher's own keys set for a start (the overlay theme), when the package
/// takes them.
pub(crate) fn for_start(
    text: &str,
    features: Option<&crate::package_features::Features>,
) -> String {
    match features.and_then(overlay_theme) {
        Some(theme) if current(text, "overlay_theme") != theme => set(text, "overlay_theme", theme),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package_features::Features;

    fn features(keys: &[(&str, &[&str])]) -> Features {
        Features {
            settings_live: true,
            options: keys
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
                .collect(),
            ..Features::default()
        }
    }

    const TEXT: &str = "; mine\r\nstream_budget = 2000 ; MB\r\nvsync = on\r\n";

    #[test]
    fn only_listed_keys_and_values_are_written() {
        let f = features(&[
            ("vsync", &["off", "on"]),
            ("stream_budget", &[]),
            ("mip_bias", &[]),
            ("resolution", &["auto", "1920x1080"]),
        ]);
        // A key the package does not list, one the launcher does not know.
        assert_eq!(
            change(TEXT, Some(&f), "ultrawide", "on"),
            Err(Refused::NotOffered)
        );
        assert_eq!(
            change(TEXT, Some(&f), "frame_rate", "30"),
            Err(Refused::NotOffered)
        );
        // The package's own list wins over the table.
        assert_eq!(
            change(TEXT, Some(&f), "resolution", "3840x2160"),
            Err(Refused::UnknownValue)
        );
        let changed = change(TEXT, Some(&f), "resolution", "1920X1080").unwrap();
        assert!(changed.ends_with("vsync = on\r\nresolution = 1920x1080\r\n"));
        // Numbers in range only, tidied.
        assert_eq!(
            change(TEXT, Some(&f), "stream_budget", "0"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            change(TEXT, Some(&f), "stream_budget", "lots"),
            Err(Refused::UnknownValue)
        );
        let changed = change(TEXT, Some(&f), "stream_budget", "3000").unwrap();
        assert_eq!(changed, TEXT.replace("2000 ; MB", "3000"));
        let changed = change(TEXT, Some(&f), "mip_bias", "-0.50").unwrap();
        assert_eq!(current(&changed, "mip_bias"), "-0.5");
        assert_eq!(
            change(TEXT, Some(&f), "mip_bias", "9"),
            Err(Refused::UnknownValue)
        );
    }

    #[test]
    fn an_old_package_gets_no_key() {
        assert_eq!(change("", None, "vsync", "on"), Err(Refused::NotOffered));
        assert!(view(TEXT, None, None).is_empty());
    }

    #[test]
    fn default_removes_the_line_and_every_other_byte_stays() {
        let f = features(&[("vsync", &[]), ("stream_budget", &[])]);
        let changed = change(TEXT, Some(&f), "vsync", "default").unwrap();
        assert_eq!(changed, "; mine\r\nstream_budget = 2000 ; MB\r\n");
        assert_eq!(current(&changed, "vsync"), DEFAULT);
        // A key twice: the last line keeps its place, the earlier one goes.
        let twice = "vsync = off\nx = 1\nVSYNC = on\n";
        assert_eq!(set(twice, "vsync", "off"), "x = 1\nvsync = off\n");
        // No last line ending: one is added before the new key.
        assert_eq!(set("a = 1", "vsync", "on"), "a = 1\nvsync = on\n");
        assert_eq!(set("", "vsync", "on"), "vsync = on\n");
    }

    #[test]
    fn the_view_lists_what_the_package_offers_with_what_the_game_started_with() {
        let f = features(&[
            ("vsync", &[]),
            ("card_budget", &[]),
            ("unknown_key", &["a"]),
        ]);
        let v = view(TEXT, Some(&f), Some("vsync = off\n"));
        let keys: Vec<&str> = v.iter().map(|o| o.key).collect();
        assert_eq!(keys, ["vsync", "card_budget"]);
        assert_eq!(v[0].choices, ["off", "on"]);
        assert_eq!(v[0].value, "on");
        assert_eq!(v[0].started.as_deref(), Some("off"));
        assert_eq!(v[1].value, DEFAULT);
        assert_eq!(v[1].min, Some(1.0));
        assert!(!v[1].decimal);
    }

    #[test]
    fn the_overlay_theme_is_the_launchers_where_the_package_takes_one() {
        assert_eq!(for_start(TEXT, None), TEXT);
        let none = features(&[("vsync", &[])]);
        assert_eq!(for_start(TEXT, Some(&none)), TEXT);
        let other = features(&[("overlay_theme", &["ember", "paper"])]);
        assert_eq!(for_start(TEXT, Some(&other)), TEXT);
        let f = features(&[("overlay_theme", &["ember", "zinc", "ink"])]);
        let text = for_start(TEXT, Some(&f));
        assert_eq!(current(&text, "overlay_theme"), "zinc");
        assert_eq!(for_start(&text, Some(&f)), text);
        // Not a player's option.
        assert_eq!(
            change(TEXT, Some(&f), "overlay_theme", "ink"),
            Err(Refused::NotOffered)
        );
    }

    #[test]
    fn every_option_is_known_once() {
        for (i, o) in OPTIONS.iter().enumerate() {
            assert!(
                OPTIONS[i + 1..].iter().all(|other| other.key != o.key),
                "{}",
                o.key
            );
            if let Kind::Choice(values) = o.kind {
                assert!(
                    !values.is_empty() && !values.contains(&DEFAULT),
                    "{}",
                    o.key
                );
                assert!(
                    values.iter().all(|v| *v == v.to_ascii_lowercase()),
                    "{}",
                    o.key
                );
            }
        }
    }
}
