// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A harness scenario: the built-in ones and the project's own, checked, with their limits.

use crate::dev::harness::MAX_ARGS;
use crate::dev::harness::MAX_FILE;
use crate::dev::harness::MAX_MARKERS;
use crate::dev::harness::MAX_MARKER_CHARS;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The longest scenario name, in characters.
const NAME_MAX_CHARS: usize = 40;
/// The longest switch name a scenario may set, in bytes.
const ENV_NAME_MAX_LEN: usize = 64;
/// The longest switch value a scenario may set, in bytes.
const ENV_VALUE_MAX_LEN: usize = 1000;
/// The longest argument a scenario may add, in bytes.
const ARG_MAX_LEN: usize = 500;
/// The longest timeout a scenario may have, in seconds: a day.
const TIMEOUT_MAX_SECS: u64 = 86_400;
/// The longest `--minutes` a run may ask for: a day.
const MINUTES_MAX: u32 = 1440;
/// Seconds in a minute.
const SECS_PER_MINUTE: u64 = 60;
/// `boot`: how long the build must stay up, in seconds.
const BOOT_SECS: u64 = 60;
/// `smoke`: how long the first frame may take, in seconds.
const SMOKE_TIMEOUT_SECS: u64 = 300;
/// `soak`: how long the build runs, and must stay up, in seconds.
const SOAK_SECS: u64 = 600;
/// One way to run a build and judge it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scenario {
    /// 1 to 40 of `a-z`, `0-9`, `-` and `_`.
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The harness stops the program after this many seconds.
    pub timeout_s: u64,
    /// The program must not end on its own before this (a pass marker with exit code 0 excepted).
    #[serde(default)]
    pub min_alive_s: u64,
    /// Regexes on output lines: with any, one must be seen; the run then stops once
    /// `min_alive_s` has passed.
    #[serde(default)]
    pub pass_markers: Vec<String>,
    /// Regexes on output lines: one seen fails the run and stops it.
    #[serde(default)]
    pub fail_markers: Vec<String>,
    /// More switches for this run: `VICTORY_*` and `KLBF_*` only.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// More arguments for the build's `run` command (after the player's own).
    #[serde(default)]
    pub args: Vec<String>,
    /// `builtin`, `repo` or `workspace`: set when loaded, never read from a file.
    #[serde(default, skip_deserializing)]
    pub source: String,
}

/// The built-in scenarios.
pub(crate) fn builtin() -> Vec<Scenario> {
    let base = |name: &str, description: &str, timeout_s, min_alive_s| Scenario {
        name: name.into(),
        description: description.into(),
        timeout_s,
        min_alive_s,
        pass_markers: Vec::new(),
        fail_markers: Vec::new(),
        env: BTreeMap::new(),
        args: Vec::new(),
        source: "builtin".into(),
    };
    vec![
        base(
            "boot",
            "Still running after 60 s, with no crash.",
            BOOT_SECS,
            BOOT_SECS,
        ),
        Scenario {
            // VIctory's renderer: the first frame (VIctory-NVIDIA) or the first fps reading.
            pass_markers: vec![
                "first frame presented".into(),
                r"victory_gpu::host.*\d fps, ".into(),
            ],
            ..base(
                "smoke",
                "The first frame (or a pass marker) within 5 minutes, with no crash.",
                SMOKE_TIMEOUT_SECS,
                0,
            )
        },
        base(
            "soak",
            "Runs for 10 minutes (--minutes to change): peak memory and frame rate.",
            SOAK_SECS,
            SOAK_SECS,
        ),
    ]
}

pub(crate) fn name_ok(name: &str) -> bool {
    (1..=NAME_MAX_CHARS).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// A switch a scenario may set: `VICTORY_*` or `KLBF_*`, never the data, cache or game folder.
pub(crate) fn env_ok(name: &str) -> bool {
    (name.starts_with("VICTORY_") || name.starts_with("KLBF_"))
        && name.len() <= ENV_NAME_MAX_LEN
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !matches!(
            name,
            "VICTORY_DATA_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_GAME_DIR"
        )
}

/// Whether a scenario can run: its name, times, markers, switches and arguments.
pub(crate) fn check(scenario: &Scenario) -> Result<(), String> {
    if !name_ok(&scenario.name) {
        return Err(format!(
            "name {:?}: use 1 to {NAME_MAX_CHARS} of a-z, 0-9, - and _",
            scenario.name
        ));
    }
    if scenario.timeout_s == 0 || scenario.timeout_s > TIMEOUT_MAX_SECS {
        return Err(format!(
            "{}: timeout_s must be 1 to {TIMEOUT_MAX_SECS}",
            scenario.name
        ));
    }
    if scenario.min_alive_s > scenario.timeout_s {
        return Err(format!(
            "{}: min_alive_s may not be more than timeout_s",
            scenario.name
        ));
    }
    for list in [&scenario.pass_markers, &scenario.fail_markers] {
        if list.len() > MAX_MARKERS {
            return Err(format!(
                "{}: at most {MAX_MARKERS} markers of each kind",
                scenario.name
            ));
        }
        for marker in list {
            if marker.is_empty() || marker.chars().count() > MAX_MARKER_CHARS {
                return Err(format!(
                    "{}: a marker must be 1 to {MAX_MARKER_CHARS} characters",
                    scenario.name
                ));
            }
            Regex::new(marker).map_err(|e| format!("{}: marker {marker:?}: {e}", scenario.name))?;
        }
    }
    for (name, value) in &scenario.env {
        if !env_ok(name) {
            return Err(format!(
                "{}: env {name}: only VICTORY_* and KLBF_* switches, and not the data, cache or game folder",
                scenario.name
            ));
        }
        if value.len() > ENV_VALUE_MAX_LEN || value.chars().any(char::is_control) {
            return Err(format!(
                "{}: env {name}: a value of one line",
                scenario.name
            ));
        }
    }
    if scenario.args.len() > MAX_ARGS
        || scenario.args.iter().any(|arg| {
            arg.is_empty() || arg.len() > ARG_MAX_LEN || arg.chars().any(char::is_control)
        })
    {
        return Err(format!(
            "{}: at most {MAX_ARGS} arguments, each one line",
            scenario.name
        ));
    }
    Ok(())
}

/// A scenario file's scenarios: one, a list, or `{"scenarios": [...]}`, each checked.
pub(crate) fn parse_file(text: &str, source: &str) -> Result<Vec<Scenario>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let items = match value {
        Value::Array(items) => items,
        Value::Object(mut map) if map.contains_key("scenarios") => match map.remove("scenarios") {
            Some(Value::Array(items)) => items,
            _ => return Err("scenarios must be a list".into()),
        },
        one @ Value::Object(_) => vec![one],
        _ => return Err(r#"expected a scenario, a list of them, or {"scenarios": [...]}"#.into()),
    };
    items
        .into_iter()
        .map(|item| {
            let mut scenario: Scenario = serde_json::from_value(item).map_err(|e| e.to_string())?;
            check(&scenario)?;
            scenario.source = source.into();
            Ok(scenario)
        })
        .collect()
}

/// A small text file, not through a link; None when there is no file.
pub(crate) fn read_small(path: &Path) -> Option<Result<String, String>> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    if meta.len() > MAX_FILE {
        return Some(Err("larger than 256 KB".into()));
    }
    Some(std::fs::read_to_string(path).map_err(|e| e.to_string()))
}

/// The scenarios a project can run, and what was wrong with the files that were skipped.
#[derive(Debug, Default, Serialize)]
pub(crate) struct Found {
    pub scenarios: Vec<Scenario>,
    pub problems: Vec<String>,
}

impl Found {
    fn add(&mut self, list: Vec<Scenario>) {
        for scenario in list {
            self.scenarios.retain(|have| have.name != scenario.name);
            self.scenarios.push(scenario);
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Scenario> {
        self.scenarios.iter().find(|s| s.name == name)
    }
}

/// The built-in scenarios, the clone's `.romevi/harness.json` and `<workspace>/harness/*.json`.
pub(crate) fn scenarios(repo_dir: &Path, workspace: &Path) -> Found {
    let mut found = Found {
        scenarios: builtin(),
        problems: Vec::new(),
    };
    let file = repo_dir.join(".romevi").join("harness.json");
    match read_small(&file).map(|text| text.and_then(|t| parse_file(&t, "repo"))) {
        Some(Ok(list)) => found.add(list),
        Some(Err(error)) => found
            .problems
            .push(format!(".romevi/harness.json: {error}")),
        None => {}
    }
    let mut names: Vec<String> = std::fs::read_dir(workspace.join("harness"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    for name in names {
        let path = workspace.join("harness").join(&name);
        match read_small(&path).map(|text| text.and_then(|t| parse_file(&t, "workspace"))) {
            Some(Ok(list)) => found.add(list),
            Some(Err(error)) => found.problems.push(format!("harness/{name}: {error}")),
            None => {}
        }
    }
    found
}

/// `scenario` run for `minutes`: its timeout, and a soak-like one (up for all of it) also its
/// time to stay up.
pub(crate) fn with_minutes(mut scenario: Scenario, minutes: u32) -> Scenario {
    let timeout = u64::from(minutes.clamp(1, MINUTES_MAX)) * SECS_PER_MINUTE;
    scenario.min_alive_s = if scenario.min_alive_s == scenario.timeout_s {
        timeout
    } else {
        scenario.min_alive_s.min(timeout)
    };
    scenario.timeout_s = timeout;
    scenario
}
