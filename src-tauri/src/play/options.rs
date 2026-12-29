// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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

use crate::game_settings::package_features::{Features, NumberSpec, OptionSpec};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The file, in the package's folder (beside `bin`).
pub(crate) const FILE: &str = "options.ini";

/// The value that leaves `launch.ps1`'s own: the key's line is removed.
pub(crate) const DEFAULT: &str = "default";

/// Bytes a rewritten file may grow by before its text is moved to a larger buffer.
const REWRITE_SLACK_BYTES: usize = 32;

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

/// The values an option takes where the package's `features.json` does not say (an older form
/// of the file): the package's own `values` and `number` always win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// One of these, in the case `launch.ps1` lists them.
    Choice(&'static [&'static str]),
    /// A number in this range with this many decimal places (0: whole).
    Number { min: f64, max: f64, decimals: u32 },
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

const fn whole(min: f64, max: f64) -> Kind {
    Kind::Number {
        min,
        max,
        decimals: 0,
    }
}

/// Every option the window offers, in the order it shows them. A key the package lists that is
/// not here (`intro`, which the build's Skip intro row covers; `overlay_theme`, the launcher's
/// own) is not offered.
pub(crate) const OPTIONS: &[LaunchOption] = &[
    option(
        "resolution",
        Group::Display,
        Kind::Choice(&[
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
            "auto", "en-US", "fr-FR", "de-DE", "it-IT", "es-ES", "es-MX", "pt-BR", "pt-PT",
            "ru-RU", "pl-PL", "ko-KR", "zh-CN", "zh-TW",
        ]),
    ),
    option(
        "dlss_preset",
        Group::Advanced,
        Kind::Choice(&["M", "L", "K", "J"]),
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
        Kind::Number {
            min: -4.0,
            max: 4.0,
            decimals: 2,
        },
    ),
    option("stream_budget", Group::Advanced, whole(1.0, 9_999_999.0)),
    option("card_budget", Group::Advanced, whole(1.0, 9_999_999.0)),
    option("texture_cache_mb", Group::Advanced, whole(1.0, 9_999_999.0)),
    option("dstorage_cache_gb", Group::Advanced, whole(0.0, 9999.0)),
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
        Kind::Choice(&["dynamic", "off", "blue", "red", "amber", "magenta", "white"]),
    ),
    option("ds_haptics", Group::Controller, Kind::Choice(SWITCH)),
];

/// Values the window no longer offers, whatever the package lists: DLSS presets A to E, which
/// current DLSS files no longer have. A file that still names one is read as [`DEFAULT`].
const RETIRED: &[(&str, &[&str])] = &[("dlss_preset", &["A", "B", "C", "D", "E"])];

/// Whether an option's value is one of the [`RETIRED`] ones.
fn retired(key: &str, value: &str) -> bool {
    RETIRED.iter().any(|(option, values)| {
        option.eq_ignore_ascii_case(key)
            && values
                .iter()
                .any(|known| known.eq_ignore_ascii_case(value.trim()))
    })
}

/// `text` without the lines whose value is retired, so that every package starts with its own
/// default: an older one would still take the value.
fn without_retired(text: &str) -> String {
    RETIRED
        .iter()
        .filter(|(key, _)| retired(key, &current(text, key)))
        .fold(text.to_owned(), |text, (key, _)| set(&text, key, DEFAULT))
}

/// The option a key names.
pub(crate) fn option_of(key: &str) -> Option<&'static LaunchOption> {
    OPTIONS
        .iter()
        .find(|launch_option| launch_option.key.eq_ignore_ascii_case(key))
}

/// A line's key (lower case) and value as `launch.ps1` reads them: comments cut, both trimmed.
fn entry(line: &str) -> Option<(String, String)> {
    let code = line.trim_start_matches('\u{FEFF}');
    let code = code.split([';', '#']).next().unwrap_or("").trim();
    if code.is_empty() {
        return None;
    }
    let (key, value) = code.split_once('=')?;
    Some((key.trim().to_ascii_lowercase(), value.trim().to_owned()))
}

/// The value the file gives a key (its last line), as written, else [`DEFAULT`].
pub(crate) fn current(text: &str, key: &str) -> String {
    let key = key.to_ascii_lowercase();
    text.lines()
        .rev()
        .filter_map(entry)
        .find(|(name, _)| *name == key)
        .map_or_else(|| DEFAULT.to_owned(), |(_, value)| value)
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
        .filter(|(_, line)| entry(line).is_some_and(|(name, _)| name == key))
        .map(|(i, _)| i)
        .collect();
    let mut out = String::with_capacity(text.len() + REWRITE_SLACK_BYTES);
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
    /// The package does not list the key (or has no `features.json`), or the window does not
    /// offer it.
    NotOffered,
    UnknownValue,
}

/// What an option takes in a package: its words and its number range.
struct Takes {
    choices: Vec<String>,
    number: Option<NumberSpec>,
}

/// The package's own values (but the retired ones) and number where it gives them, else the
/// table's.
fn takes(launch_option: &LaunchOption, spec: &OptionSpec) -> Takes {
    let (table_choices, table_number) = match launch_option.kind {
        Kind::Choice(values) => (
            values.iter().map(|value| (*value).to_owned()).collect(),
            None,
        ),
        Kind::Number { min, max, decimals } => (
            Vec::new(),
            Some(NumberSpec {
                min,
                max,
                decimals,
                unit: None,
            }),
        ),
    };
    let listed = !spec.values.is_empty() || spec.number.is_some();
    Takes {
        choices: if listed {
            spec.values
                .iter()
                .filter(|value| !retired(launch_option.key, value))
                .cloned()
                .collect()
        } else {
            table_choices
        },
        number: if listed {
            spec.number.clone()
        } else {
            table_number
        },
    }
}

/// A number written as `launch.ps1` takes it: within the range, at most `decimals` places.
fn number(spec: &NumberSpec, value: &str) -> Option<String> {
    let parsed = value
        .parse::<f64>()
        .ok()
        .filter(|parsed| parsed.is_finite())?;
    if parsed < spec.min || parsed > spec.max {
        return None;
    }
    if spec.decimals == 0 {
        return (parsed.fract() == 0.0).then(|| format!("{}", parsed as i64));
    }
    let places = spec.decimals as usize;
    let text = format!("{parsed:.places$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    Some(if text == "-0" { "0" } else { text }.to_owned())
}

/// A value checked against what an option takes: a listed word, in its listed case, or a
/// number; None when it takes neither.
fn checked(takes: &Takes, value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case(DEFAULT) {
        return Some(DEFAULT.to_owned());
    }
    if let Some(word) = takes
        .choices
        .iter()
        .find(|choice| choice.eq_ignore_ascii_case(value))
    {
        return Some(word.clone());
    }
    takes.number.as_ref().and_then(|spec| number(spec, value))
}

/// `text` with one option changed, after checking it against what the package lists.
pub(crate) fn change(
    text: &str,
    features: Option<&Features>,
    key: &str,
    value: &str,
) -> Result<String, Refused> {
    let features = features.ok_or(Refused::NotOffered)?;
    let launch_option = option_of(key).ok_or(Refused::NotOffered)?;
    let spec = features
        .options
        .get(launch_option.key)
        .ok_or(Refused::NotOffered)?;
    let value = checked(&takes(launch_option, spec), value).ok_or(Refused::UnknownValue)?;
    Ok(set(text, launch_option.key, &value))
}

/// One option as the window shows it.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct OptionView {
    pub key: &'static str,
    pub group: Group,
    /// The words offered, without `default`, in the package's case.
    pub choices: Vec<String>,
    /// A number it also takes: its range, decimal places and unit.
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub decimals: u32,
    pub unit: Option<String>,
    /// The listed value `default` behaves as, where the package says.
    pub default_is: Option<String>,
    /// The file's value (a listed word in its listed case), `default` when it has none.
    pub value: String,
    /// The value the running game started with; None when it does not run.
    pub started: Option<String>,
}

/// The options a package offers, in the table's order, with the file's values. `started`: the
/// file as it was when the running game started (None when it does not run).
pub(crate) fn view(
    text: &str,
    features: Option<&Features>,
    started: Option<&str>,
) -> Vec<OptionView> {
    let Some(features) = features else {
        return Vec::new();
    };
    OPTIONS
        .iter()
        .filter_map(|launch_option| {
            let spec = features.options.get(launch_option.key)?;
            let takes = takes(launch_option, spec);
            let shown = |value: String| {
                if retired(launch_option.key, &value) {
                    return DEFAULT.to_owned();
                }
                takes
                    .choices
                    .iter()
                    .find(|choice| choice.eq_ignore_ascii_case(&value))
                    .cloned()
                    .unwrap_or(value)
            };
            Some(OptionView {
                key: launch_option.key,
                group: launch_option.group,
                min: takes.number.as_ref().map(|number| number.min),
                max: takes.number.as_ref().map(|number| number.max),
                decimals: takes.number.as_ref().map_or(0, |number| number.decimals),
                unit: takes.number.as_ref().and_then(|number| number.unit.clone()),
                default_is: spec.default_is.clone(),
                value: shown(current(text, launch_option.key)),
                started: started.map(|at_start| shown(current(at_start, launch_option.key))),
                choices: takes.choices,
            })
        })
        .collect()
}

/// Where the launcher keeps the file as the running game started with it.
pub(crate) fn started_file(state: &Path) -> PathBuf {
    state.join("options-at-start.ini")
}

/// The overlays' colours (`overlay_theme`): not a choice of the player's, but the launcher's own
/// neutral dark look (`preset=<name>`), where the package offers such a preset. None: the
/// package takes none.
pub(crate) fn overlay_theme(features: &Features) -> Option<String> {
    let spec = features.options.get("overlay_theme")?;
    let offered = if spec.presets.is_empty() {
        &spec.values
    } else {
        &spec.presets
    };
    ["zinc", "ink"]
        .into_iter()
        .find(|preset| {
            offered
                .iter()
                .any(|value| value.eq_ignore_ascii_case(preset))
        })
        .map(|preset| format!("preset={preset}"))
}

/// `text` as a start needs it: without retired values, and with the launcher's own keys (the
/// overlay theme) where the package takes them. A theme the player wrote in the file by hand is
/// kept.
pub(crate) fn for_start(text: &str, features: Option<&Features>) -> String {
    let text = without_retired(text);
    match features.and_then(overlay_theme) {
        Some(theme) if current(&text, "overlay_theme") == DEFAULT => {
            set(&text, "overlay_theme", &theme)
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The package's file as built (the real one lists every key).
    const FEATURES: &str = r#"{ "settings_live": true, "options": {
        "vsync": { "values": ["default", "off", "on"], "default_is": "off" },
        "resolution": { "values": ["default", "1920x1080", "1280x720"] },
        "game_language": { "values": ["default", "auto", "en-US", "fr-FR"], "default_is": "auto" },
        "intro": { "values": ["default", "skip", "play"], "default_is": "skip" },
        "mip_bias": { "values": ["default", "auto", "auto-soft", "off"], "default_is": "auto",
                      "number": { "min": -4, "max": 4, "decimals": 2 } },
        "stream_budget": { "values": ["default"], "number": { "min": 1, "max": 9999999, "unit": "MB" } },
        "card_budget": { "values": ["default"], "number": { "min": 1, "max": 9999999, "unit": "MB" } },
        "overlay_theme": { "values": ["default"], "theme": { "presets": ["ember", "zinc", "ink"] } } } }"#;

    fn features() -> Features {
        crate::game_settings::package_features::parse(FEATURES).unwrap()
    }

    const TEXT: &str = "; mine\r\nstream_budget = 2000 ; MB\r\nvsync = on\r\n";

    #[test]
    fn only_listed_keys_and_values_are_written() {
        let features = features();
        // A key the package does not list, one the window does not offer.
        assert_eq!(
            change(TEXT, Some(&features), "ultrawide", "on"),
            Err(Refused::NotOffered)
        );
        assert_eq!(
            change(TEXT, Some(&features), "frame_rate", "30"),
            Err(Refused::NotOffered)
        );
        assert_eq!(
            change(TEXT, Some(&features), "intro", "play"),
            Err(Refused::NotOffered)
        );
        // The package's own list wins over the table.
        assert_eq!(
            change(TEXT, Some(&features), "resolution", "3840x2160"),
            Err(Refused::UnknownValue)
        );
        let changed = change(TEXT, Some(&features), "resolution", "1920X1080").unwrap();
        assert!(changed.ends_with("vsync = on\r\nresolution = 1920x1080\r\n"));
        // Words go back in the listed case.
        let changed = change(TEXT, Some(&features), "game_language", "fr-fr").unwrap();
        assert_eq!(current(&changed, "game_language"), "fr-FR");
        // Numbers in range only, whole where the package says so.
        assert_eq!(
            change(TEXT, Some(&features), "stream_budget", "0"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            change(TEXT, Some(&features), "stream_budget", "lots"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            change(TEXT, Some(&features), "stream_budget", "2.5"),
            Err(Refused::UnknownValue)
        );
        let changed = change(TEXT, Some(&features), "stream_budget", "3000").unwrap();
        assert_eq!(changed, TEXT.replace("2000 ; MB", "3000"));
        // A word or a number, with at most its decimal places.
        let changed = change(TEXT, Some(&features), "mip_bias", "-0.504").unwrap();
        assert_eq!(current(&changed, "mip_bias"), "-0.5");
        let changed = change(TEXT, Some(&features), "mip_bias", "AUTO-SOFT").unwrap();
        assert_eq!(current(&changed, "mip_bias"), "auto-soft");
        assert_eq!(
            change(TEXT, Some(&features), "mip_bias", "9"),
            Err(Refused::UnknownValue)
        );
    }

    #[test]
    fn an_old_package_gets_no_key() {
        assert_eq!(change("", None, "vsync", "on"), Err(Refused::NotOffered));
        assert!(view(TEXT, None, None).is_empty());
        assert_eq!(for_start(TEXT, None), TEXT);
    }

    #[test]
    fn a_retired_dlss_preset_is_not_offered_and_falls_back_to_default() {
        // An older package still lists it.
        let older = crate::game_settings::package_features::parse(
            r#"{"options":{"dlss_preset":{"values":["default","M","L","K","J","E","D"],"default_is":"K"}}}"#,
        )
        .unwrap();
        let saved = "vsync = on\ndlss_preset = e\n";
        let shown = view(saved, Some(&older), Some(saved));
        assert_eq!(shown[0].choices, ["M", "L", "K", "J"]);
        assert_eq!(shown[0].value, DEFAULT);
        assert_eq!(shown[0].started.as_deref(), Some(DEFAULT));
        assert_eq!(
            change(saved, Some(&older), "dlss_preset", "E"),
            Err(Refused::UnknownValue)
        );
        assert_eq!(for_start(saved, Some(&older)), "vsync = on\n");
        // One still offered stays.
        let kept = "dlss_preset = L\n";
        assert_eq!(for_start(kept, Some(&older)), kept);
    }

    #[test]
    fn default_removes_the_line_and_every_other_byte_stays() {
        let features = features();
        let changed = change(TEXT, Some(&features), "vsync", "default").unwrap();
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
        let features = features();
        let shown = view(
            "vsync = ON\ngame_language = en-us\n",
            Some(&features),
            Some("vsync = off\n"),
        );
        let keys: Vec<&str> = shown
            .iter()
            .map(|launch_option| launch_option.key)
            .collect();
        assert_eq!(
            keys,
            [
                "resolution",
                "vsync",
                "game_language",
                "mip_bias",
                "stream_budget",
                "card_budget"
            ]
        );
        let vsync = &shown[1];
        assert_eq!(vsync.choices, ["off", "on"]);
        assert_eq!(
            (vsync.value.as_str(), vsync.started.as_deref()),
            ("on", Some("off"))
        );
        assert_eq!(vsync.default_is.as_deref(), Some("off"));
        assert_eq!(shown[2].value, "en-US");
        let mip = &shown[3];
        assert_eq!(mip.choices, ["auto", "auto-soft", "off"]);
        assert_eq!((mip.min, mip.max, mip.decimals), (Some(-4.0), Some(4.0), 2));
        let card = &shown[5];
        assert!(card.choices.is_empty());
        assert_eq!(
            (card.value.as_str(), card.unit.as_deref()),
            (DEFAULT, Some("MB"))
        );
    }

    #[test]
    fn the_overlay_theme_is_the_launchers_where_the_package_takes_one() {
        let features = features();
        let text = for_start(TEXT, Some(&features));
        assert_eq!(current(&text, "overlay_theme"), "preset=zinc");
        assert_eq!(for_start(&text, Some(&features)), text);
        // The player's own theme stays.
        let own = "overlay_theme = preset=paper,accent=ff0000\n";
        assert_eq!(for_start(own, Some(&features)), own);
        let other = crate::game_settings::package_features::parse(
            r#"{"options":{"overlay_theme":{"theme":{"presets":["ember"]}}}}"#,
        )
        .unwrap();
        assert_eq!(for_start(TEXT, Some(&other)), TEXT);
        // Not a player's option.
        assert_eq!(
            change(TEXT, Some(&features), "overlay_theme", "preset=ink"),
            Err(Refused::NotOffered)
        );
    }

    #[test]
    fn the_real_packages_file_offers_every_option() {
        // The keys the package's launch.ps1 takes (the runtime's contract), each offered but
        // `intro` and `overlay_theme`.
        for launch_option in OPTIONS {
            assert!(
                launch_option
                    .key
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
                "{}",
                launch_option.key
            );
            assert!(
                OPTIONS
                    .iter()
                    .filter(|other| other.key == launch_option.key)
                    .count()
                    == 1,
                "{}",
                launch_option.key
            );
            if let Kind::Choice(values) = launch_option.kind {
                assert!(
                    !values.is_empty() && !values.contains(&DEFAULT),
                    "{}",
                    launch_option.key
                );
            }
        }
    }
}
