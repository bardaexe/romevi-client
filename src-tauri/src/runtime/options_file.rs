// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! larp's own game settings for a project: the file `<data>\7952987A\settings.ini`, which larp
//! writes with every option at `default` the first time the game runs and reads at each start.
//! Its `[picture]` options are the ones larp read the effect of in the game's code (and larp's
//! own); its `[untested]` ones are the game's quality settings larp passes on without knowing
//! what each changes.
//!
//! ROME VI's channel builds run VODKA, a larp fork, through their package's `bin\launch.ps1`,
//! which keeps the file in the package: `<package>\preferences\7952987A\settings.ini`
//! (`ROMEVI_PREFERENCES_DIR`), not in a data folder the launcher gives ([`package_file`]).
//! VODKA writes each option with its own comment above it (`; Name. What it does.` and
//! `; Values: default, a, b.`), and has options larp lacks and larp's older key names: the
//! options shown are then the ones the file documents ([`documented`]), with its values.
//!
//! The options and the file's rules are larp's (larpcity/larp, GPL-3.0-or-later:
//! `crates/larp-game/src/settings.rs`, `crates/larp-hle/src/settings/file.rs`): `key = value`
//! lines under `[section]` headers, `;` or `#` comments, a key's last line wins, a renamed
//! option's old key still counts. Changing one value rewrites only that value's line, under the
//! key the line already has (VODKA knows only the old names), keeping its inline comment; every
//! other byte of the file stays as it was. The editor itself is adapted from Ignition
//! (zro-zro-zro-zro/Ignition, MIT: `LarpSettings.cs`, `MainForm.Graphics.cs`).
//!
//! larp's own menu over the game saves the file as it read it at start, so a change made here
//! while the game runs would be lost: the launcher refuses then. A ROME VI package whose
//! `bin\features.json` says `settings_live` (package_features.rs) has a runtime that watches
//! the file and applies each change at once where it can: the launcher changes it while the
//! game runs, and reads what the game runs with from `settings.status.json` beside it
//! ([`Status`]), which the runtime writes after each change.
//!
//! What the window leaves out of a file is in [`super::options_left_out`].

use super::options_left_out::hidden;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file, inside the data folder larp is given (`LARP_DATA_DIR`).
pub(crate) const FILE: &str = "7952987A/settings.ini";

/// The file of a channel build, in its package (the folder holding `bin\launch.ps1`), which
/// gives the game `ROMEVI_PREFERENCES_DIR=<package>\preferences`.
pub(crate) fn package_file(package: &Path) -> PathBuf {
    package.join("preferences").join(FILE)
}

/// When a change of an option reaches a running game, as the runtime says (its `When`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum When {
    /// At once.
    Now,
    /// At once, by a short reset of the title's renderer.
    Reset,
    /// At the game's next start.
    Start,
}

impl When {
    /// The runtime's word for it (`settings.status.json`).
    fn of(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "now" => Some(When::Now),
            "reset" => Some(When::Reset),
            "start" => Some(When::Start),
            _ => None,
        }
    }

    /// From the rest of a `Values:` comment: `Takes effect at once.`, `Takes effect at once:
    /// the title makes its renderer's resources again.` or `Takes effect at the next start
    /// (why).`; with the reason in brackets for the last.
    fn from_comment(text: &str) -> Option<(Self, Option<String>)> {
        let at = text.find("Takes effect ")?;
        let rest = &text[at + "Takes effect ".len()..];
        if let Some(start) = rest.strip_prefix("at the next start") {
            let reason = start
                .trim_start()
                .strip_prefix('(')
                .and_then(|inner| inner.find(')').map(|end| inner[..end].trim().to_owned()))
                .filter(|reason| !reason.is_empty());
            return Some((When::Start, reason));
        }
        let once = rest.strip_prefix("at once")?;
        Some(if once.starts_with(':') {
            (When::Reset, None)
        } else {
            (When::Now, None)
        })
    }
}

/// The value that leaves the game's own (larp's own, for larp's options).
pub(crate) const DEFAULT: &str = "default";

/// The file's section an option is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Section {
    Picture,
    Untested,
    /// The controller's own options, which newer VODKA builds have.
    Controller,
}

impl Section {
    fn header(self) -> &'static str {
        match self {
            Section::Picture => "[picture]",
            Section::Untested => "[untested]",
            Section::Controller => "[controller]",
        }
    }
}

/// One option: its key in the file and the values larp offers (besides `default`).
pub(crate) struct Setting {
    pub key: &'static str,
    pub section: Section,
    pub choices: &'static [&'static str],
}

const SWITCH: &[&str] = &["off", "on"];
const QUALITY: &[&str] = &["low", "medium", "high", "ultra"];
const DISTANCE: &[&str] = &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"];

const fn picture(key: &'static str, choices: &'static [&'static str]) -> Setting {
    Setting {
        key,
        section: Section::Picture,
        choices,
    }
}

const fn untested(key: &'static str, choices: &'static [&'static str]) -> Setting {
    Setting {
        key,
        section: Section::Untested,
        choices,
    }
}

/// Every option shown, in larp's order (its `SETTINGS`).
pub(crate) const SETTINGS: &[Setting] = &[
    picture(
        "resolution",
        &[
            "3840x2160",
            "5120x1440",
            "3440x1440",
            "2560x1440",
            "1920x1080",
            "1664x936",
            "1280x720",
        ],
    ),
    picture("upscaler", &["off", "dlss", "fsr", "dittosr"]),
    picture(
        "upscaler_mode",
        &[
            "native",
            "ultra quality",
            "quality",
            "balanced",
            "performance",
            "ultra performance",
        ],
    ),
    picture(
        "upscaler_sharpening",
        &[
            "off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1",
        ],
    ),
    picture("hud_placement", &["centered", "screen edges"]),
    picture("hud_scale", &["50%", "75%", "100%", "125%", "150%"]),
    picture(
        "exposure",
        &[
            "-2.0", "-1.5", "-1.0", "-0.75", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+0.75",
            "+1.0", "+1.5", "+2.0",
        ],
    ),
    picture("frame_generation", &["off", "2x", "3x", "4x", "5x", "6x"]),
    picture("frame_generator", &["dlss", "fsr", "mvfg", "ditto"]),
    picture("reflex", &["off", "on", "boost"]),
    picture("texture_detail", &["full", "1 level down", "2 levels down"]),
    picture("nvapi_cvv", SWITCH),
    picture("first_person", SWITCH),
    picture(
        "scaling_mode",
        &[
            "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30",
        ],
    ),
    picture("taa", &["0", "1", "2"]),
    picture("motion_blur", SWITCH),
    picture("motion_blur_limit", &["4", "8", "12", "16", "24", "32"]),
    picture(
        "motion_blur_scale",
        &["0.25", "0.5", "0.75", "1", "1.5", "2"],
    ),
    picture(
        "gamma",
        &[
            "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15",
            "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29",
            "30",
        ],
    ),
    untested("desired_fps", &["30", "40", "60"]),
    untested("directional_shadow_quality", QUALITY),
    untested("global_illumination_quality", QUALITY),
    untested("graphics_quality_preset", &["0", "1", "2", "3"]),
    untested("lighting_quality", QUALITY),
    untested("local_shadow_quality", QUALITY),
    untested("mirror_quality", QUALITY),
    untested("particle_quality", QUALITY),
    untested("reflection_quality", QUALITY),
    untested("subsurface_scatter_quality", QUALITY),
    untested("tessellation", QUALITY),
    untested("texture_quality", QUALITY),
    untested("volumetrics_quality", QUALITY),
    untested("water_quality", QUALITY),
    untested("async_compute_enabled", SWITCH),
    untested("alpha_transmission", QUALITY),
    untested("bvh_quality", QUALITY),
    untested("damage_models_enabled", SWITCH),
    untested("decal_quality", QUALITY),
    untested("decoration_texture_shift", &["0", "1", "2", "3"]),
    untested("deepsurface_quality", QUALITY),
    untested(
        "directional_screen_space_shadow_quality",
        &["0", "1", "2", "3"],
    ),
    untested("fur_display_quality", QUALITY),
    untested("grass_lod", DISTANCE),
    untested("hair_gpu_memory_budget", QUALITY),
    untested("hair_simulation_quality", QUALITY),
    untested("object_detail_distance", DISTANCE),
    untested("texture_distance_all", DISTANCE),
    untested(
        "texture_distance_high_mat",
        &["0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"],
    ),
    untested(
        "texture_distance_medium_mat",
        &["0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"],
    ),
    untested("texture_distance_low_mat", DISTANCE),
    untested("texture_distance_buildings", DISTANCE),
    untested("texture_distance_objects", DISTANCE),
    untested("texture_distance_hd_models", DISTANCE),
    untested("texture_distance_lone_hd", DISTANCE),
    untested(
        "texture_distance_distant",
        &["0.5", "1", "1.5", "2", "3", "4", "8"],
    ),
    untested(
        "texture_distance_far_1",
        &["1", "2", "3", "4", "6", "8", "16"],
    ),
    untested(
        "texture_distance_far_2",
        &["2", "4", "6", "8", "12", "16", "32"],
    ),
    untested(
        "texture_distance_far_3",
        &["4", "8", "12", "16", "24", "32", "64"],
    ),
    untested(
        "texture_distance_far_4",
        &["8", "16", "24", "32", "48", "64", "128"],
    ),
    untested("small_cull_threshold", &["0", "0.5", "1", "2", "4"]),
    untested(
        "texture_upgrades_a_frame",
        &["1", "2", "5", "10", "20", "40"],
    ),
    untested("texture_streaming_quality", QUALITY),
    untested(
        "lens_flares_screen_res_div_exponent",
        &["0", "1", "2", "3", "4"],
    ),
    untested("people_texture_limit", QUALITY),
    untested("people_props_texture_limit", QUALITY),
    untested("pom_quality", QUALITY),
    untested("rt_directional_shadows", QUALITY),
    untested("rt_local_shadows", QUALITY),
    untested("rt_lod_light_shadows", SWITCH),
    untested("rt_dynamic_shadows", SWITCH),
    untested("shadow_alpha_shadow_quality", QUALITY),
    untested("shadow_alpha_tinted_shadows", SWITCH),
    untested("shadow_grass_shadows", QUALITY),
    untested("shadow_long_shadows", SWITCH),
    untested("shadow_particle_shadows", SWITCH),
    untested("shadow_soft_shadows", QUALITY),
    untested(
        "sharpen_intensity",
        &["0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"],
    ),
    untested("ssro_sample_count", &["1", "2", "4", "8"]),
    untested("transfer_queues_enabled", SWITCH),
    untested("tree_quality", QUALITY),
    untested("tree_tessellation_enabled", SWITCH),
    untested("imposter_quality", QUALITY),
    untested("vehicle_lod_bias", &["-1", "-0.5", "0", "0.5", "1"]),
    untested("vehicle_texture_limit", QUALITY),
    untested("vehicle_hd_count", &["0", "1", "2", "3", "4", "6", "8"]),
    untested("volumetrics_lighting_quality", QUALITY),
    untested("volumetrics_raymarch_resolution_unclamped", SWITCH),
    untested("water_lighting_quality", QUALITY),
    untested("water_reflection_res_x", &["256", "512", "1024", "2048"]),
    untested("water_reflection_res_y", &["128", "256", "512", "1024"]),
    untested("water_reflection_ssr", SWITCH),
    untested("water_simulation_quality", QUALITY),
    untested("water_surface_wave_sim_quality", QUALITY),
    untested("water_tessellation_quality", QUALITY),
    untested("weapon_texture_limit", QUALITY),
    untested("world_height_shadow_quality", &["0", "1", "2", "3"]),
    untested("map_msaa", SWITCH),
    untested("vrs_enabled", SWITCH),
    untested("timecycle_quality", QUALITY),
    untested("texture_level_bias", &["-2", "-1", "-0.5", "0", "0.5", "1"]),
];

/// Keys larp renamed (old, current): a file made by an older larp still has the old one, and
/// larp reads it as the current one (its `RENAMED_KEYS`).
const RENAMED_KEYS: &[(&str, &str)] = &[
    ("lod_scale", "object_detail_distance"),
    ("tex_lod_scale_global", "texture_distance_all"),
    ("tex_lod_scale_mat_high", "texture_distance_high_mat"),
    ("tex_lod_scale_mat_med", "texture_distance_medium_mat"),
    ("tex_lod_scale_mat_low", "texture_distance_low_mat"),
    ("tex_lod_scale_buildings", "texture_distance_buildings"),
    ("tex_lod_scale_objects", "texture_distance_objects"),
    ("tex_lod_scale_hd", "texture_distance_hd_models"),
    ("tex_lod_scale_orphan_hd", "texture_distance_lone_hd"),
    ("tex_lod_scale_lod", "texture_distance_distant"),
    ("tex_lod_scale_slod1", "texture_distance_far_1"),
    ("tex_lod_scale_slod2", "texture_distance_far_2"),
    ("tex_lod_scale_slod3", "texture_distance_far_3"),
    ("tex_lod_scale_slod4", "texture_distance_far_4"),
    ("max_tex_upgrades_per_frame", "texture_upgrades_a_frame"),
    ("decoration_resolution_shift", "decoration_texture_shift"),
    ("manual_mip_bias", "texture_level_bias"),
    ("ped_max_texture_quality", "people_texture_limit"),
    ("ped_prop_max_texture_quality", "people_props_texture_limit"),
    ("vehicle_max_texture_quality", "vehicle_texture_limit"),
    ("weapon_max_texture_quality", "weapon_texture_limit"),
];

/// The option a key of the file stands for: itself, or the current name of an old key.
fn current_key(key: &str) -> &str {
    RENAMED_KEYS
        .iter()
        .find(|(old, _)| *old == key)
        .map_or(key, |(_, new)| new)
}

/// A line's key and value, as larp reads them: a `key = value` line, both trimmed, the value
/// without an inline `;` or `#` comment.
fn entry(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start_matches('\u{FEFF}').trim();
    if trimmed.is_empty() || trimmed.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = trimmed.split_once('=')?;
    let value = value.split([';', '#']).next().unwrap_or("");
    Some((key.trim(), value.trim()))
}

/// A `key = value` line's inline comment, from its `;` or `#` on, trailing spaces left out.
fn inline_comment(line: &str) -> Option<&str> {
    let (_, value) = line.split_once('=')?;
    let at = value.find([';', '#'])?;
    Some(value[at..].trim_end())
}

/// The file's lines, each with its own line ending (none on a last line without one).
fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// A line without its line ending, and the ending.
fn split_end(line: &str) -> (&str, &str) {
    let body = line.trim_end_matches(['\r', '\n']);
    (body, &line[body.len()..])
}

/// The value the file gives an option: its key's last line (under its old name too), else
/// `default`.
pub(crate) fn current(text: &str, key: &str) -> String {
    lines(text)
        .iter()
        .rev()
        .filter_map(|line| entry(split_end(line).0))
        .find(|(name, _)| current_key(name) == key)
        .map_or_else(|| DEFAULT.to_owned(), |(_, value)| value.to_owned())
}

/// The file with `key = value` in place of the key's last line (keeping that line's inline
/// comment and line ending); a key the file lacks goes after the last entry of its section, a
/// section it lacks at the end. Every other line stays byte for byte.
pub(crate) fn set(text: &str, key: &str, value: &str, section: Section) -> String {
    let mut out: Vec<String> = lines(text).into_iter().map(str::to_owned).collect();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let fresh = format!("{key} = {value}");
    if let Some(i) = out.iter().rposition(|line| {
        entry(split_end(line).0).is_some_and(|(name, _)| current_key(name) == key)
    }) {
        let (body, end) = split_end(&out[i]);
        // The line keeps its own key: an old name is the only one VODKA knows.
        let own = entry(body).map_or(key, |(name, _)| name);
        let fresh = format!("{own} = {value}");
        let bom = if body.starts_with('\u{FEFF}') {
            "\u{FEFF}"
        } else {
            ""
        };
        let line = match inline_comment(body) {
            Some(comment) => format!("{bom}{fresh} {comment}{end}"),
            None => format!("{bom}{fresh}{end}"),
        };
        out[i] = line;
        return out.concat();
    }
    // The last line gets an ending before anything goes after it.
    let ended = |out: &mut Vec<String>, i: usize| {
        if !out[i].ends_with('\n') {
            out[i].push_str(newline);
        }
    };
    let header = out.iter().position(|line| {
        split_end(line)
            .0
            .trim_start_matches('\u{FEFF}')
            .trim()
            .eq(section.header())
    });
    match header {
        Some(start) => {
            let end = out[start + 1..]
                .iter()
                .position(|line| split_end(line).0.trim().starts_with('['))
                .map_or(out.len(), |offset| start + 1 + offset);
            let after = (start + 1..end)
                .rev()
                .find(|&i| entry(split_end(&out[i]).0).is_some())
                .unwrap_or(start);
            ended(&mut out, after);
            out.insert(after + 1, format!("{fresh}{newline}"));
        }
        None => {
            if let Some(last) = out.len().checked_sub(1) {
                ended(&mut out, last);
                out.push(newline.to_owned());
            }
            out.push(format!("{}{newline}", section.header()));
            out.push(format!("{fresh}{newline}"));
        }
    }
    out.concat()
}

/// One option as the window shows it.
#[derive(Debug, Serialize)]
pub(crate) struct OptionView {
    /// The option's current key (an old key the file uses is shown under its new name).
    pub key: String,
    pub section: Section,
    /// The values offered, without `default`; a value the file has that larp doesn't offer
    /// (a hand-edited one) is added at the end, so it shows.
    pub choices: Vec<String>,
    /// The file's value, `default` when it has none.
    pub value: String,
    /// The option's name and what it does, as the file's own comment gives them (English);
    /// None where the file does not document its options.
    pub name: Option<String>,
    pub about: Option<String>,
    /// When a change reaches the running game: the running game's word ([`Status`]), else the
    /// file's comment; None where neither says.
    pub when: Option<When>,
    /// Why it waits for the next start, in the runtime's words (English).
    pub reason: Option<String>,
    /// The value the running game uses ([`Status`]); None when the game does not run or did
    /// not say.
    pub running: Option<String>,
    /// The runtime's own line on its state (which DLSS, a hook missing), English.
    pub status: Option<String>,
    /// The title's own value, which Default leaves.
    pub title: Option<String>,
}

/// larp's settings for a project, as the window shows them.
#[derive(Debug, Serialize)]
pub(crate) struct View {
    /// Whether the file exists: larp writes it at the game's first start.
    pub exists: bool,
    /// Whether the project's game runs (nothing can be changed then, unless `live`).
    pub running: bool,
    /// Whether the options are the ones the file documents (VODKA's), not larp's list.
    pub documented: bool,
    /// Whether the runtime applies a change while it runs (package_features.rs).
    pub live: bool,
    /// Whether the running game said what it runs with ([`Status`]).
    pub status: bool,
    pub options: Vec<OptionView>,
}

impl View {
    /// What the running game says it runs with, on each option it names.
    pub(crate) fn with_status(mut self, status: &Status) -> Self {
        self.status = true;
        for option in &mut self.options {
            let Some(applied) = status
                .options
                .iter()
                .find(|(key, _)| current_key(key) == option.key)
                .map(|(_, applied)| applied)
            else {
                continue;
            };
            if let Some(when) = applied.when.as_deref().and_then(When::of) {
                option.when = Some(when);
                option.reason = applied.reason.clone().or(option.reason.take());
            }
            // Set for this run by a start variable, or a title whose settings the runtime
            // cannot reach while it runs: the file's value waits for the next start.
            if applied.fixed.is_some() || status.live == Some(false) {
                option.when = Some(When::Start);
            }
            option.running = applied.running.clone();
            option.status = applied.status.clone();
            option.title = applied.title.clone();
        }
        self
    }
}

/// `settings.status.json`, beside the settings file: what the running game applied, written by
/// the runtime after each change it read (the status lines larp's menu showed, for the launcher).
///
/// ```json
/// { "format": 1, "pid": 1234, "rev": 7, "live": true,
///   "options": { "upscaler": { "wanted": "dlss", "running": "dlss", "when": "reset", "status": "DLSS 310.x" },
///                "hdr": { "wanted": "on", "running": "default", "when": "start", "reason": "..." },
///                "frame_rate": { "wanted": "60", "running": "60", "when": "now", "fixed": "LARP_FRAME_RATE" } } }
/// ```
///
/// `live`: the title's settings are reached while it runs (false: every change waits for the
/// next start). `fixed`: a start variable sets the option for this run, and the file's value is
/// kept for the next one.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub(crate) struct Status {
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub rev: Option<u64>,
    #[serde(default)]
    pub live: Option<bool>,
    #[serde(default)]
    pub options: BTreeMap<String, OptionStatus>,
}

/// One option in [`Status`]. Values are taken as text, whatever JSON type the runtime wrote.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub(crate) struct OptionStatus {
    #[serde(default, deserialize_with = "text")]
    pub running: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub when: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub reason: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub wanted: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub fixed: Option<String>,
}

/// A JSON string, number or bool as text; null or anything else as None.
fn text<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::String(text) => Some(text).filter(|text| !text.trim().is_empty()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        serde_json::Value::Bool(flag) => Some(if flag { "on" } else { "off" }.to_owned()),
        _ => None,
    })
}

/// The largest status file read, in bytes (1 MiB).
const STATUS_MAX_BYTES: u64 = 1 << 20;

/// The status file's name, beside `settings.ini`.
pub(crate) const STATUS_FILE: &str = "settings.status.json";

/// The status file beside a settings file.
pub(crate) fn status_file(settings: &Path) -> PathBuf {
    settings.with_file_name(STATUS_FILE)
}

/// The status file's text read; None when it is not one.
pub(crate) fn parse_status(text: &str) -> Option<Status> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{FEFF}')).ok()?;
    value
        .is_object()
        .then(|| serde_json::from_value(value).ok())
        .flatten()
}

/// The status beside a settings file, when there is one (at most 1 MiB read).
pub(crate) fn read_status(settings: &Path) -> Option<Status> {
    use std::io::Read;
    let file = std::fs::File::open(status_file(settings)).ok()?;
    let mut text = String::new();
    file.take(STATUS_MAX_BYTES).read_to_string(&mut text).ok()?;
    parse_status(&text)
}

/// The option a key names.
pub(crate) fn setting(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|setting| setting.key == key)
}

/// One option as the file documents it: the comment lines just above its `key = value` line
/// give its name and what it does (`; Name. What it does.`) and its values
/// (`; Values: default, a, b. Takes effect ...`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Documented {
    /// The key as the file names it (maybe an old name: see [`current_key`]).
    pub key: String,
    pub section: Section,
    pub name: Option<String>,
    pub about: Option<String>,
    /// The values offered, without `default`.
    pub choices: Vec<String>,
    /// When a change takes effect, and why it waits, from the `Values:` comment's rest.
    pub when: Option<When>,
    pub reason: Option<String>,
}

/// The most whole numbers a `Values:` comment's "0 to 30" range may stand for, less one.
const VALUE_RANGE_MAX: i64 = 1000;

/// A `Values:` comment's values, without `default`: the list ends at the first sentence's end
/// (". " or a last "."), and "0 to 30" stands for each whole number between.
fn documented_values(list: &str) -> Vec<String> {
    let list = list.trim();
    let list = match list.find(". ") {
        Some(at) => &list[..at],
        None => list.strip_suffix('.').unwrap_or(list),
    };
    let mut values = Vec::new();
    for item in list
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
    {
        let range = item.split_once(" to ").and_then(|(from, to)| {
            let (from, to) = (
                from.trim().parse::<i64>().ok()?,
                to.trim().parse::<i64>().ok()?,
            );
            (from <= to && to - from <= VALUE_RANGE_MAX).then_some((from, to))
        });
        match range {
            Some((from, to)) => values.extend((from..=to).map(|number| number.to_string())),
            None if item.eq_ignore_ascii_case(DEFAULT) => {}
            None => values.push(item.to_owned()),
        }
    }
    values
}

/// The options the file documents in its `[picture]`, `[untested]` and `[controller]` sections, in
/// its order (each key once); empty for a file without `Values:` comments (larp's own, or none yet).
pub(crate) fn documented(text: &str) -> Vec<Documented> {
    let mut out: Vec<Documented> = Vec::new();
    let mut section = None;
    let mut comments: Vec<&str> = Vec::new();
    for line in lines(text) {
        let trimmed = split_end(line).0.trim_start_matches('\u{FEFF}').trim();
        if trimmed.is_empty() {
            comments.clear();
        } else if trimmed.starts_with('[') {
            section = match trimmed {
                "[picture]" => Some(Section::Picture),
                "[untested]" => Some(Section::Untested),
                "[controller]" => Some(Section::Controller),
                _ => None,
            };
            comments.clear();
        } else if let Some(comment) = trimmed.strip_prefix([';', '#']) {
            comments.push(comment.trim());
        } else if let (Some(section), Some((key, _))) = (section, entry(trimmed)) {
            let values_comment = comments
                .iter()
                .find_map(|comment| comment.strip_prefix("Values:"));
            let values = values_comment.map(documented_values).unwrap_or_default();
            let (when, reason) = values_comment
                .and_then(When::from_comment)
                .map_or((None, None), |(when, reason)| (Some(when), reason));
            let described = comments
                .iter()
                .find(|comment| !comment.starts_with("Values:"));
            let (name, about) = match described.map(|comment| comment.split_once(". ")) {
                Some(Some((name, about))) => (Some(name.trim()), Some(about.trim())),
                Some(None) => (
                    described.map(|comment| comment.trim_end_matches('.').trim()),
                    None,
                ),
                None => (None, None),
            };
            if !values.is_empty()
                && !out
                    .iter()
                    .any(|have| current_key(&have.key) == current_key(key))
            {
                out.push(Documented {
                    key: key.to_owned(),
                    section,
                    name: name.filter(|name| !name.is_empty()).map(str::to_owned),
                    about: about.filter(|about| !about.is_empty()).map(str::to_owned),
                    choices: values,
                    when,
                    reason,
                });
            }
            comments.clear();
        } else {
            comments.clear();
        }
    }
    out
}

/// `choices` with the file's own value added at the end when it is not one of them (a
/// hand-edited value), so it shows.
fn with_value(mut choices: Vec<String>, value: &str) -> Vec<String> {
    let known = value.eq_ignore_ascii_case(DEFAULT)
        || choices
            .iter()
            .any(|choice| choice.eq_ignore_ascii_case(value));
    if !known && !value.is_empty() {
        choices.push(value.to_owned());
    }
    choices
}

/// The view of `text` (None: no file yet): the options the file documents, else larp's.
/// `live`: the package's runtime applies changes while it runs.
pub(crate) fn view(text: Option<&str>, running: bool, live: bool) -> View {
    let docs = text.map(documented).unwrap_or_default();
    let is_documented = !docs.is_empty();
    let options = if docs.is_empty() {
        SETTINGS
            .iter()
            .map(|setting| {
                let value =
                    text.map_or_else(|| DEFAULT.to_owned(), |text| current(text, setting.key));
                let choices = setting
                    .choices
                    .iter()
                    .map(|choice| (*choice).to_owned())
                    .collect();
                OptionView {
                    key: setting.key.to_owned(),
                    section: setting.section,
                    choices: with_value(choices, &value),
                    value,
                    name: None,
                    about: None,
                    when: None,
                    reason: None,
                    running: None,
                    status: None,
                    title: None,
                }
            })
            .collect()
    } else {
        let text = text.unwrap_or_default();
        docs.into_iter()
            .filter(|doc| !hidden(current_key(&doc.key), live))
            .map(|doc| {
                let key = current_key(&doc.key).to_owned();
                let value = current(text, &key);
                OptionView {
                    choices: with_value(doc.choices, &value),
                    key,
                    section: doc.section,
                    value,
                    name: doc.name,
                    about: doc.about,
                    when: doc.when,
                    reason: doc.reason,
                    running: None,
                    status: None,
                    title: None,
                }
            })
            .collect()
    };
    View {
        exists: text.is_some(),
        running,
        documented: is_documented,
        live,
        status: false,
        options,
    }
}

/// The section and the values offered for an option of `text`: the ones the file documents,
/// else larp's. None: no option the window offers. `live` as for [`view`].
pub(crate) fn offered(text: &str, key: &str, live: bool) -> Option<(Section, Vec<String>)> {
    if hidden(key, live) {
        return None;
    }
    let docs = documented(text);
    if docs.is_empty() {
        let known = setting(key)?;
        return Some((
            known.section,
            known
                .choices
                .iter()
                .map(|choice| (*choice).to_owned())
                .collect(),
        ));
    }
    docs.into_iter()
        .find(|doc| current_key(&doc.key) == key)
        .map(|doc| (doc.section, doc.choices))
}

/// Why a change is refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    UnknownKey,
    UnknownValue,
}

/// `text` with one option changed, after checking the option and its value: `default`, a
/// value offered (the file's own list where it documents one, else larp's), or the value the
/// file already has. `live` as for [`view`].
pub(crate) fn change(text: &str, key: &str, value: &str, live: bool) -> Result<String, Refused> {
    let (section, choices) = offered(text, key, live).ok_or(Refused::UnknownKey)?;
    let value = value.trim();
    let offered = value == DEFAULT || choices.iter().any(|choice| choice == value);
    if !offered && current(text, key) != value {
        return Err(Refused::UnknownValue);
    }
    Ok(set(text, key, value, section))
}

/// How often a rename the running game's read of the file is in the way of is tried, and the
/// wait between tries.
const RENAME_TRIES: u32 = 3;
/// The wait between two tries of the rename.
const RENAME_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// Writes `text` to `path` through a file beside it, so a failed write leaves the old file. The
/// rename is tried again a few times: a running game may have the file open for a moment, as
/// it reads it for changes.
pub(crate) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    std::fs::write(&part, text)?;
    let mut tries = 0;
    loop {
        match std::fs::rename(&part, path) {
            Ok(()) => return Ok(()),
            Err(error) => {
                tries += 1;
                if tries >= RENAME_TRIES || !in_use(&error) {
                    let _ = std::fs::remove_file(&part);
                    return Err(error);
                }
                std::thread::sleep(RENAME_WAIT);
            }
        }
    }
}

/// Whether an error is another program having the file open (Windows' sharing violation, or
/// access denied while it is opened without sharing deletes).
fn in_use(error: &std::io::Error) -> bool {
    // Windows' system error codes (the "System Error Codes" page of the Windows docs).
    /// `ERROR_ACCESS_DENIED`.
    const ACCESS_DENIED: i32 = 5;
    /// `ERROR_SHARING_VIOLATION`.
    const SHARING_VIOLATION: i32 = 32;
    /// `ERROR_LOCK_VIOLATION`.
    const LOCK_VIOLATION: i32 = 33;
    matches!(
        error.raw_os_error(),
        Some(ACCESS_DENIED | SHARING_VIOLATION | LOCK_VIOLATION)
    ) || error.kind() == std::io::ErrorKind::PermissionDenied
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file as larp writes it, cut short, with a player's own comments and a `[layer]`
    /// section the launcher does not show.
    const FILE_TEXT: &str = "; The compatibility layer's settings for this title.\r\n\
;\r\n\
\r\n\
[picture]\r\n\
\r\n\
; Upscaler. What upscales the picture.\r\n\
upscaler = default\r\n\
upscaler_mode = quality ; mine\r\n\
reflex = on # boost stutters\r\n\
\r\n\
[untested]\r\n\
lod_scale = 2\r\n\
water_quality = default\r\n\
\r\n\
[layer]\r\n\
keep_graphics_pipelines = default\r\n";

    #[test]
    fn values_are_read_as_larp_reads_them() {
        assert_eq!(current(FILE_TEXT, "upscaler"), "default");
        assert_eq!(current(FILE_TEXT, "upscaler_mode"), "quality");
        assert_eq!(current(FILE_TEXT, "reflex"), "on");
        // An old key counts as the option's current one.
        assert_eq!(current(FILE_TEXT, "object_detail_distance"), "2");
        // Not in the file.
        assert_eq!(current(FILE_TEXT, "gamma"), "default");
        // The last line of a key wins, and a byte order mark does not hide the first line.
        assert_eq!(current("\u{FEFF}taa = 1\ntaa = 2\n", "taa"), "2");
        assert_eq!(current("\u{FEFF}taa = 1\n", "taa"), "1");
    }

    #[test]
    fn a_change_rewrites_only_its_own_line() {
        let changed = change(FILE_TEXT, "upscaler", "dlss", false).unwrap();
        assert_eq!(
            changed,
            FILE_TEXT.replace("upscaler = default\r\n", "upscaler = dlss\r\n")
        );
        // The line's inline comment and line ending stay.
        let changed = change(&changed, "reflex", "boost", false).unwrap();
        assert!(changed.contains("\r\nreflex = boost # boost stutters\r\n"));
        let changed = change(&changed, "upscaler_mode", "default", false).unwrap();
        assert!(changed.contains("\r\nupscaler_mode = default ; mine\r\n"));
        // An old key's line keeps its old key: VODKA knows only that one, and larp reads both.
        let changed = change(&changed, "object_detail_distance", "1", false).unwrap();
        assert!(changed.contains("\r\nlod_scale = 1\r\n"));
        assert!(!changed.contains("object_detail_distance"));
        // Back to where it started: every byte is the same.
        let back = change(&changed, "upscaler", "default", false).unwrap();
        let back = change(&back, "reflex", "on", false).unwrap();
        let back = change(&back, "upscaler_mode", "quality", false).unwrap();
        let back = change(&back, "object_detail_distance", "2", false).unwrap();
        assert_eq!(back, FILE_TEXT);
    }

    #[test]
    fn a_missing_key_goes_after_its_sections_last_entry() {
        let changed = change(FILE_TEXT, "gamma", "15", false).unwrap();
        assert!(changed.contains("reflex = on # boost stutters\r\ngamma = 15\r\n\r\n[untested]"));
        let changed = change(&changed, "map_msaa", "on", false).unwrap();
        assert!(changed.contains("water_quality = default\r\nmap_msaa = on\r\n\r\n[layer]"));
        assert!(changed.ends_with("[layer]\r\nkeep_graphics_pipelines = default\r\n"));
        assert_eq!(current(&changed, "gamma"), "15");
    }

    #[test]
    fn a_missing_section_goes_at_the_end() {
        assert_eq!(
            change("; mine\nupscaler = fsr", "map_msaa", "off", false).unwrap(),
            "; mine\nupscaler = fsr\n\n[untested]\nmap_msaa = off\n"
        );
        assert_eq!(
            change("", "taa", "0", false).unwrap(),
            "[picture]\ntaa = 0\n"
        );
        // A section whose last line has no line ending gets one before the new key.
        assert_eq!(
            change("[picture]\ntaa = 1", "gamma", "15", false).unwrap(),
            "[picture]\ntaa = 1\ngamma = 15\n"
        );
    }

    #[test]
    fn a_byte_order_mark_stays() {
        let changed = change("\u{FEFF}taa = 1\r\n", "taa", "2", false).unwrap();
        assert_eq!(changed, "\u{FEFF}taa = 2\r\n");
    }

    #[test]
    fn only_larps_options_and_values_are_written() {
        assert_eq!(
            change(FILE_TEXT, "frame_rate", "60", false),
            Err(Refused::UnknownKey)
        );
        assert_eq!(
            change(FILE_TEXT, "keep_graphics_pipelines", "on", false),
            Err(Refused::UnknownKey)
        );
        assert_eq!(
            change(FILE_TEXT, "upscaler", "xess", false),
            Err(Refused::UnknownValue)
        );
        // A hand-edited value the file has already may be chosen again.
        let edited = change(
            "[picture]\nresolution = 1440p\n",
            "resolution",
            "1440p",
            false,
        )
        .unwrap();
        assert_eq!(edited, "[picture]\nresolution = 1440p\n");
    }

    #[test]
    fn the_view_lists_every_option_and_a_hand_edited_value() {
        let missing = view(None, false, false);
        assert!(!missing.exists);
        assert!(missing.options.iter().all(|option| option.value == DEFAULT));
        let shown = view(
            Some("[picture]\nresolution = 1440p\nupscaler = DLSS\n"),
            true,
            false,
        );
        assert!(shown.exists && shown.running);
        assert_eq!(shown.options.len(), SETTINGS.len());
        let resolution = shown
            .options
            .iter()
            .find(|option| option.key == "resolution")
            .unwrap();
        assert_eq!(resolution.value, "1440p");
        assert_eq!(resolution.choices.last().map(String::as_str), Some("1440p"));
        // Another case of an offered value is no new choice.
        let upscaler = shown
            .options
            .iter()
            .find(|option| option.key == "upscaler")
            .unwrap();
        assert_eq!(upscaler.choices.len(), 4);
    }

    #[test]
    fn every_option_is_larps_once_and_renamed_keys_lead_to_one() {
        for (i, known) in SETTINGS.iter().enumerate() {
            assert!(
                SETTINGS[i + 1..].iter().all(|other| other.key != known.key),
                "{} twice",
                known.key
            );
            assert!(!known.choices.is_empty() && !known.choices.contains(&DEFAULT));
        }
        for (old, new) in RENAMED_KEYS {
            assert!(setting(new).is_some(), "{new} is no option");
            assert!(setting(old).is_none(), "{old} is still an option");
        }
        assert!(SETTINGS
            .iter()
            .any(|known| known.section == Section::Untested));
    }

    #[test]
    fn a_write_replaces_the_file() {
        let dir = std::env::temp_dir().join(format!("vil-larp-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        std::fs::write(&path, FILE_TEXT).unwrap();
        let changed = change(FILE_TEXT, "taa", "0", false).unwrap();
        write(&path, &changed).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), changed);
        assert!(!path.with_extension("ini.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The file as ROME VI's runtime (VODKA) writes it, cut short: every option with its own
    /// comment, options larp lacks, and larp's older key names.
    const VODKA_TEXT: &str = "; The compatibility layer's settings for this title.\r\n\
\r\n\
; Settings whose effect was read in the title's code.\r\n\
[picture]\r\n\
\r\n\
; Window mode. Borderless: fills the whole monitor. Windowed: a frame.\r\n\
; Values: default, borderless, windowed. Takes effect at once. LARP_DISPLAY_MODE wins over it.\r\n\
display_mode = default\r\n\
\r\n\
; Frame-rate cap. Frames a second the title aims for.\r\n\
; Values: default, 20, 30, 40, 60. Takes effect at once. LARP_FRAME_RATE wins over it.\r\n\
frame_rate = default\r\n\
\r\n\
; Upscaler. What upscales the picture: NVIDIA DLSS, or AMD FSR.\r\n\
; Values: default, off, dlss, fsr, xess. Takes effect at once: the title makes its renderer's resources again. LARP_UPSCALER wins over it.\r\n\
upscaler = default\r\n\
\r\n\
; Frame generation. Pictures generated between the title's frames.\r\n\
; Values: default, off, 2x, 3x, 4x. Takes effect at once.\r\n\
frame_generation = 2x\r\n\
\r\n\
; Gamma. The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).\r\n\
; Values: default, 0 to 30. Takes effect at once.\r\n\
gamma = default\r\n\
\r\n\
; Untested: settings the title reads whose effect on this host is not known.\r\n\
[untested]\r\n\
\r\n\
; Object detail distance. Distance scale of object detail.\r\n\
; Values: default, 0.25, 0.5, 0.75, 1, 1.5, 2, 4. Takes effect at once.\r\n\
lod_scale = default\r\n\
\r\n\
; Texture level bias. Texture level bias added by hand (below 0 sharper, above 0 blurrier).\r\n\
; Values: default, -2, -1, -0.5, 0, 0.5, 1. Takes effect at once.\r\n\
manual_mip_bias = default\r\n";

    #[test]
    fn a_vodka_file_offers_the_options_and_values_it_documents() {
        let docs = documented(VODKA_TEXT);
        let keys: Vec<&str> = docs.iter().map(|doc| doc.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "display_mode",
                "frame_rate",
                "upscaler",
                "frame_generation",
                "gamma",
                "lod_scale",
                "manual_mip_bias"
            ]
        );
        assert_eq!(docs[0].name.as_deref(), Some("Window mode"));
        assert_eq!(
            docs[0].about.as_deref(),
            Some("Borderless: fills the whole monitor. Windowed: a frame.")
        );
        assert_eq!(docs[2].choices, ["off", "dlss", "fsr", "xess"]);
        assert_eq!(docs[4].choices.len(), 31, "0 to 30");
        assert_eq!(docs[6].choices, ["-2", "-1", "-0.5", "0", "0.5", "1"]);

        let shown = view(Some(VODKA_TEXT), false, false);
        assert!(shown.exists && shown.documented);
        let keys: Vec<&str> = shown
            .options
            .iter()
            .map(|option| option.key.as_str())
            .collect();
        // The frame rate is the launcher's; old keys show under their current names.
        assert_eq!(
            keys,
            [
                "display_mode",
                "upscaler",
                "frame_generation",
                "gamma",
                "object_detail_distance",
                "texture_level_bias"
            ]
        );
        let frame_generation = shown
            .options
            .iter()
            .find(|option| option.key == "frame_generation")
            .unwrap();
        assert_eq!(frame_generation.value, "2x");
        assert_eq!(frame_generation.choices, ["off", "2x", "3x", "4x"]);
        assert_eq!(frame_generation.section, Section::Picture);
        assert_eq!(
            shown
                .options
                .iter()
                .find(|option| option.key == "texture_level_bias")
                .unwrap()
                .section,
            Section::Untested
        );
    }

    /// What newer VODKA builds add to the file, cut short.
    const NEWER_TEXT: &str = "[picture]\n\
; HDR peak brightness. Brightest highlights in HDR, in nits.\n\
; Values: default, 400, 1000. Takes effect at once.\n\
hdr_peak_brightness = default\n\
; Rain Fix override. Default follows the launcher.\n\
; Values: default, off, on. Takes effect at once.\n\
rain_fix = default\n\
; Neural Rendering passes. Extra passes cost GPU time.\n\
; Values: default, 1x, 2x. Takes effect at once.\n\
neural_rendering_passes = default\n\
\n\
[controller]\n\
; Cross / A. What this button presses while you play.\n\
; Values: default, cross / A, circle / B. Takes effect at once.\n\
controller_remap_cross = default\n\
; Trigger strength. DualSense: how strong the adaptive triggers are.\n\
; Values: default, off, 1, 2. Takes effect at once.\n\
controller_trigger_strength = default\n";

    #[test]
    fn the_controllers_options_are_read_and_changed_in_their_own_section() {
        let shown = view(Some(NEWER_TEXT), false, true);
        let options: Vec<(&str, Section)> = shown
            .options
            .iter()
            .map(|option| (option.key.as_str(), option.section))
            .collect();
        // The rain and what the packages lack the library for are left out.
        assert_eq!(
            options,
            [
                ("hdr_peak_brightness", Section::Picture),
                ("controller_remap_cross", Section::Controller),
                ("controller_trigger_strength", Section::Controller),
            ]
        );
        assert_eq!(shown.options[1].choices, ["cross / A", "circle / B"]);
        let changed = change(NEWER_TEXT, "controller_remap_cross", "circle / B", true).unwrap();
        assert_eq!(
            changed,
            NEWER_TEXT.replace(
                "controller_remap_cross = default",
                "controller_remap_cross = circle / B"
            )
        );
        for left_out in ["rain_fix", "neural_rendering_passes"] {
            assert_eq!(
                change(NEWER_TEXT, left_out, "default", true),
                Err(Refused::UnknownKey)
            );
        }
        // An older build's file has none of them.
        assert_eq!(
            change(VODKA_TEXT, "controller_trigger_strength", "2", true),
            Err(Refused::UnknownKey)
        );
    }

    #[test]
    fn a_vodka_file_is_changed_by_its_own_rules_and_keys() {
        // XeSS is VODKA's, DittoSR larp's: the file's own list decides.
        let changed = change(VODKA_TEXT, "upscaler", "xess", false).unwrap();
        assert_eq!(current(&changed, "upscaler"), "xess");
        assert!(changed.contains("\r\nupscaler = xess\r\n"));
        assert_eq!(
            change(VODKA_TEXT, "upscaler", "dittosr", false),
            Err(Refused::UnknownValue)
        );
        assert_eq!(
            change(VODKA_TEXT, "frame_generation", "6x", false),
            Err(Refused::UnknownValue)
        );
        // An option larp has but this file does not, and the launcher's frame rate, are refused.
        assert_eq!(
            change(VODKA_TEXT, "resolution", "1920x1080", false),
            Err(Refused::UnknownKey)
        );
        assert_eq!(
            change(VODKA_TEXT, "frame_rate", "30", false),
            Err(Refused::UnknownKey)
        );
        // An old key is changed under its old name, which is the one VODKA reads.
        let changed = change(VODKA_TEXT, "object_detail_distance", "1.5", false).unwrap();
        assert!(changed.contains("\r\nlod_scale = 1.5\r\n"));
        assert!(!changed.contains("object_detail_distance"));
        assert_eq!(
            changed,
            VODKA_TEXT.replace("lod_scale = default", "lod_scale = 1.5")
        );
        let changed = change(VODKA_TEXT, "display_mode", "windowed", false).unwrap();
        assert_eq!(current(&changed, "display_mode"), "windowed");
    }

    #[test]
    fn a_live_package_offers_the_frame_rate_and_says_when_each_change_lands() {
        let shown = view(Some(VODKA_TEXT), true, true);
        assert!(shown.live && shown.running && !shown.status);
        let keys: Vec<&str> = shown
            .options
            .iter()
            .map(|option| option.key.as_str())
            .collect();
        assert!(keys.contains(&"frame_rate"), "{keys:?}");
        let frame_rate = shown
            .options
            .iter()
            .find(|option| option.key == "frame_rate")
            .unwrap();
        assert_eq!(frame_rate.when, Some(When::Now));
        let up = shown
            .options
            .iter()
            .find(|option| option.key == "upscaler")
            .unwrap();
        assert_eq!(up.when, Some(When::Reset));
        // Only a live package lets the frame rate be written.
        let changed = change(VODKA_TEXT, "frame_rate", "30", true).unwrap();
        assert_eq!(current(&changed, "frame_rate"), "30");
        assert_eq!(
            change(VODKA_TEXT, "language", "en", true),
            Err(Refused::UnknownKey)
        );
    }

    #[test]
    fn the_comment_says_when_a_change_takes_effect() {
        assert_eq!(
            When::from_comment("default, off, on. Takes effect at once."),
            Some((When::Now, None))
        );
        assert_eq!(
            When::from_comment(
                "default, off, dlss. Takes effect at once: the title makes its renderer's resources again. LARP_UPSCALER wins over it."
            ),
            Some((When::Reset, None))
        );
        assert_eq!(
            When::from_comment(
                "default, off, on. Takes effect at the next start (the title queries HDR capability once at startup)."
            ),
            Some((
                When::Start,
                Some("the title queries HDR capability once at startup".into())
            ))
        );
        assert_eq!(When::from_comment("default, off, on."), None);
    }

    #[test]
    fn the_running_games_status_shows_on_each_option() {
        let status = parse_status(
            r#"{ "pid": 1234, "rev": 7,
                 "options": { "upscaler": { "running": "dlss", "when": "reset", "status": "DLSS 310.x", "title": 0 },
                              "lod_scale": { "running": "1", "when": "start", "reason": "read once" },
                              "gamma": { "running": 15, "when": "later" } } }"#,
        )
        .unwrap();
        assert_eq!(status.pid, Some(1234));
        let shown = view(Some(VODKA_TEXT), true, true).with_status(&status);
        assert!(shown.status);
        let up = shown
            .options
            .iter()
            .find(|option| option.key == "upscaler")
            .unwrap();
        assert_eq!(up.running.as_deref(), Some("dlss"));
        assert_eq!(up.status.as_deref(), Some("DLSS 310.x"));
        assert_eq!(up.title.as_deref(), Some("0"));
        // An old key in the status counts for the option's current one.
        let lod = shown
            .options
            .iter()
            .find(|option| option.key == "object_detail_distance")
            .unwrap();
        assert_eq!(lod.when, Some(When::Start));
        assert_eq!(lod.reason.as_deref(), Some("read once"));
        // A word the launcher does not know keeps the file's own.
        let gamma = shown
            .options
            .iter()
            .find(|option| option.key == "gamma")
            .unwrap();
        assert_eq!(gamma.when, Some(When::Now));
        assert_eq!(gamma.running.as_deref(), Some("15"));
        assert_eq!(parse_status("[1]"), None);
        // The runtime's file as built: a value a start variable fixes for this run waits for
        // the next start, and so does every change when the title's settings are not reached.
        let built = parse_status(
            r#"{"format":1,"pid":1234,"rev":7,"live":true,"options":{
                 "gamma":{"wanted":"20","running":"15","when":"now","fixed":"LARP_GAMMA"},
                 "upscaler":{"wanted":"dlss","running":"dlss","when":"reset"}}}"#,
        )
        .unwrap();
        assert_eq!(built.live, Some(true));
        assert_eq!(built.options["gamma"].wanted.as_deref(), Some("20"));
        let shown = view(Some(VODKA_TEXT), true, true).with_status(&built);
        let when = |key: &str| {
            shown
                .options
                .iter()
                .find(|option| option.key == key)
                .unwrap()
                .when
        };
        assert_eq!(when("gamma"), Some(When::Start));
        assert_eq!(when("upscaler"), Some(When::Reset));
        let unreached =
            parse_status(r#"{"live":false,"options":{"upscaler":{"when":"reset"}}}"#).unwrap();
        let shown = view(Some(VODKA_TEXT), true, true).with_status(&unreached);
        assert_eq!(
            shown
                .options
                .iter()
                .find(|option| option.key == "upscaler")
                .unwrap()
                .when,
            Some(When::Start)
        );
        let folder = Path::new("p").join("preferences").join("7952987A");
        assert_eq!(
            status_file(&folder.join("settings.ini")),
            folder.join("settings.status.json")
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_write_waits_a_moment_for_a_game_reading_the_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("vil-larp-busy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        std::fs::write(&path, "taa = 1\n").unwrap();
        // Opened without sharing, as a reader may: the rename fails until it is closed.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let reader = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            drop(held);
        });
        write(&path, "taa = 2\n").unwrap();
        reader.join().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "taa = 2\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_channel_builds_file_is_in_its_packages_preferences() {
        let package = Path::new(r"C:\Games\romevi\target\x\from-release\app");
        assert_eq!(
            package_file(package),
            package
                .join("preferences")
                .join("7952987A")
                .join("settings.ini")
        );
    }
}
