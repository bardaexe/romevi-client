// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode's test harness: one headless start of an installed build under a scenario
//! (how long it must stay up, which output lines pass or fail it), and a machine-readable verdict.
//!
//! A run is a `Kind::Harness` job: `play()` the way Run in console does it (no session record, the
//! command saved as a script and the output kept in `logs/devrun/`), with a watcher that stops the
//! program at the scenario's timeout, on a fail marker, or on a pass marker once it was up long
//! enough. The verdict goes to `<workspace>/logs/harness/<slug>-<stamp>.json`, scrubbed, the newest
//! [`KEEP`] per project.
//!
//! Scenarios: the built-in `boot`, `smoke` and `soak`, then the project's own
//! `.romevi/harness.json` in its clone, then `<workspace>/harness/*.json`. A later one with
//! the same name replaces an earlier one. A file holds one scenario, a list of them, or
//! `{"scenarios": [...]}` (JSON: the launcher has no TOML parser).
//!
//! The pure parts (parsing, checking, marker matching, when to stop, the verdict) are functions
//! with tests at the end; launcher.rs feeds them.

use crate::platform::ProcessPeak;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Verdicts kept per project.
pub(crate) const KEEP: usize = 50;
/// The verdict file's format.
const VERSION: u32 = 1;
/// The largest scenario file read.
const MAX_FILE: u64 = 256 * 1024;
const MAX_MARKERS: usize = 32;
const MAX_MARKER_CHARS: usize = 500;
const MAX_ARGS: usize = 32;
/// Marker hits kept in a verdict (the first ones; the decision uses all).
const MAX_HITS: usize = 20;
/// The longest line kept in a verdict.
const LINE_CHARS: usize = 300;
/// Lines of new crashes.log output kept in a verdict.
const CRASH_LINES: usize = 40;
/// The most new crashes.log bytes read per file.
const CRASH_BYTES: u64 = 64 * 1024;

/// Fail markers every scenario gets on a VIctory build: a Rust panic, DXGI's device removed
/// (0x887A0006 hung, and the renderer's own line), and a lost device.
pub(crate) const VICTORY_FAIL_MARKERS: &[&str] = &[
    "panicked at",
    "0x887A0006",
    "ERROR.*device lost",
    "host GPU device removed",
];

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
        base("boot", "Still running after 60 s, with no crash.", 60, 60),
        Scenario {
            // VIctory's renderer: the first frame (VIctory-NVIDIA) or the first fps reading.
            pass_markers: vec![
                "first frame presented".into(),
                r"victory_gpu::host.*\d fps, ".into(),
            ],
            ..base(
                "smoke",
                "The first frame (or a pass marker) within 5 minutes, with no crash.",
                300,
                0,
            )
        },
        base(
            "soak",
            "Runs for 10 minutes (--minutes to change): peak memory and frame rate.",
            600,
            600,
        ),
    ]
}

fn name_ok(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// A switch a scenario may set: `VICTORY_*` or `KLBF_*`, never the data, cache or game folder.
pub(crate) fn env_ok(name: &str) -> bool {
    (name.starts_with("VICTORY_") || name.starts_with("KLBF_"))
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !matches!(
            name,
            "VICTORY_DATA_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_GAME_DIR"
        )
}

/// Whether a scenario can run: its name, times, markers, switches and arguments.
pub(crate) fn check(s: &Scenario) -> Result<(), String> {
    if !name_ok(&s.name) {
        return Err(format!(
            "name {:?}: use 1 to 40 of a-z, 0-9, - and _",
            s.name
        ));
    }
    if s.timeout_s == 0 || s.timeout_s > 86_400 {
        return Err(format!("{}: timeout_s must be 1 to 86400", s.name));
    }
    if s.min_alive_s > s.timeout_s {
        return Err(format!(
            "{}: min_alive_s may not be more than timeout_s",
            s.name
        ));
    }
    for list in [&s.pass_markers, &s.fail_markers] {
        if list.len() > MAX_MARKERS {
            return Err(format!(
                "{}: at most {MAX_MARKERS} markers of each kind",
                s.name
            ));
        }
        for marker in list {
            if marker.is_empty() || marker.chars().count() > MAX_MARKER_CHARS {
                return Err(format!(
                    "{}: a marker must be 1 to {MAX_MARKER_CHARS} characters",
                    s.name
                ));
            }
            Regex::new(marker).map_err(|e| format!("{}: marker {marker:?}: {e}", s.name))?;
        }
    }
    for (name, value) in &s.env {
        if !env_ok(name) {
            return Err(format!(
                "{}: env {name}: only VICTORY_* and KLBF_* switches, and not the data, cache or game folder",
                s.name
            ));
        }
        if value.len() > 1000 || value.chars().any(char::is_control) {
            return Err(format!("{}: env {name}: a value of one line", s.name));
        }
    }
    if s.args.len() > MAX_ARGS
        || s.args
            .iter()
            .any(|a| a.is_empty() || a.len() > 500 || a.chars().any(char::is_control))
    {
        return Err(format!(
            "{}: at most {MAX_ARGS} arguments, each one line",
            s.name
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
            let mut s: Scenario = serde_json::from_value(item).map_err(|e| e.to_string())?;
            check(&s)?;
            s.source = source.into();
            Ok(s)
        })
        .collect()
}

/// A small text file, not through a link; None when there is no file.
fn read_small(path: &Path) -> Option<Result<String, String>> {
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
        for s in list {
            self.scenarios.retain(|have| have.name != s.name);
            self.scenarios.push(s);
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
        Some(Err(e)) => found.problems.push(format!(".romevi/harness.json: {e}")),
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
            Some(Err(e)) => found.problems.push(format!("harness/{name}: {e}")),
            None => {}
        }
    }
    found
}

/// `scenario` run for `minutes`: its timeout, and a soak-like one (up for all of it) also its
/// time to stay up.
pub(crate) fn with_minutes(mut s: Scenario, minutes: u32) -> Scenario {
    let timeout = u64::from(minutes.clamp(1, 1440)) * 60;
    s.min_alive_s = if s.min_alive_s == s.timeout_s {
        timeout
    } else {
        s.min_alive_s.min(timeout)
    };
    s.timeout_s = timeout;
    s
}

/// Why the harness stopped the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stop {
    Timeout,
    PassMarker,
    FailMarker,
}

/// When the harness stops the program, `elapsed_s` after it started.
pub(crate) fn stop_due(
    s: &Scenario,
    elapsed_s: f64,
    pass_hit: bool,
    fail_hit: bool,
) -> Option<Stop> {
    if fail_hit {
        Some(Stop::FailMarker)
    } else if !s.pass_markers.is_empty() && pass_hit && elapsed_s >= s.min_alive_s as f64 {
        Some(Stop::PassMarker)
    } else if elapsed_s >= s.timeout_s as f64 {
        Some(Stop::Timeout)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Pass,
    Fail,
    #[default]
    Error,
}

impl Outcome {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Fail => "fail",
            Outcome::Error => "error",
        }
    }
}

/// One marker seen in the output.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct MarkerHit {
    /// `pass` or `fail`.
    pub kind: String,
    pub pattern: String,
    pub line: String,
    pub at_s: f64,
}

/// How the program ended: an exit code, or a signal on macOS and Linux.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Exit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl Exit {
    pub(crate) fn of(status: &std::process::ExitStatus) -> Exit {
        #[cfg(unix)]
        let signal = {
            use std::os::unix::process::ExitStatusExt;
            status.signal()
        };
        #[cfg(not(unix))]
        let signal = None;
        Exit {
            code: status.code(),
            signal,
        }
    }
}

/// What a run gave, for [`decide`].
#[derive(Debug, Default)]
pub(crate) struct Facts {
    /// The program started.
    pub started: bool,
    /// Why the job failed, when it did.
    pub job_error: Option<String>,
    pub stopped_by_player: bool,
    /// Seconds from the start until the program ended (or the harness stopped it).
    pub alive_s: f64,
    pub stop: Option<Stop>,
    pub exit: Option<Exit>,
    pub pass_hit: bool,
    /// The fail markers' lines, as `/pattern/ at Ns: line`.
    pub fail_lines: Vec<String>,
    /// crashes.log grew during the run.
    pub crashes_grew: bool,
}

/// The verdict and its reasons.
pub(crate) fn decide(s: &Scenario, f: &Facts) -> (Outcome, Vec<String>) {
    if f.stopped_by_player {
        return (Outcome::Error, vec!["Stopped by the player.".into()]);
    }
    if !f.started {
        let why = f
            .job_error
            .clone()
            .unwrap_or_else(|| "The program did not start.".into());
        return (
            Outcome::Error,
            vec![format!("The program did not start: {why}")],
        );
    }
    let mut reasons: Vec<String> = f
        .fail_lines
        .iter()
        .map(|line| format!("Fail marker {line}"))
        .collect();
    if f.crashes_grew {
        reasons.push("crashes.log grew during the run.".into());
    }
    let wants_marker = !s.pass_markers.is_empty();
    match f.stop {
        Some(Stop::Timeout) if wants_marker && !f.pass_hit => {
            reasons.push(format!("No pass marker within {} s.", s.timeout_s))
        }
        Some(_) => {}
        None => {
            let exit = f.exit.unwrap_or_default();
            let clean = exit.code == Some(0);
            let passed_early = wants_marker && f.pass_hit && clean;
            if let Some(signal) = exit.signal {
                reasons.push(format!(
                    "Ended by signal {signal} after {:.0} s.",
                    f.alive_s
                ));
            } else if !clean {
                let code = exit.code.map_or("unknown".into(), |c| c.to_string());
                reasons.push(format!(
                    "Ended with exit code {code} after {:.0} s.",
                    f.alive_s
                ));
            }
            if !passed_early && f.alive_s < s.min_alive_s as f64 {
                reasons.push(format!(
                    "Ended after {:.0} s, before the {} s it must stay up.",
                    f.alive_s, s.min_alive_s
                ));
            }
            if wants_marker && !f.pass_hit {
                reasons.push("Ended without a pass marker.".into());
            }
        }
    }
    if reasons.is_empty() {
        (Outcome::Pass, Vec::new())
    } else {
        (Outcome::Fail, reasons)
    }
}

/// The frame rate the renderer printed, and its first frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Frames {
    pub readings: u32,
    pub fps_min: Option<f64>,
    pub fps_avg: Option<f64>,
    pub fps_max: Option<f64>,
    /// Seconds from the start to the first frame (VIctory-NVIDIA's own line).
    pub first_frame_s: Option<f64>,
}

/// A run's verdict, as written to `logs/harness/`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Verdict {
    pub version: u32,
    pub repo: String,
    pub scenario: String,
    pub result: Outcome,
    pub reasons: Vec<String>,
    /// Unix seconds.
    pub finished_at: u64,
    pub duration_s: f64,
    pub timeout_s: u64,
    pub min_alive_s: u64,
    pub stopped_by: Option<Stop>,
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    pub markers: Vec<MarkerHit>,
    pub peak_ram_bytes: Option<u64>,
    pub peak_vram_bytes: Option<u64>,
    pub frames: Option<Frames>,
    /// Run in console's live log and script for this run (`logs/devrun/`).
    pub run_log: Option<String>,
    pub run_script: Option<String>,
    /// New crashes.log lines from this run, the last [`CRASH_LINES`].
    pub crashes: Vec<String>,
    /// The commit the build was made from (`built-from.txt`).
    pub commit: Option<String>,
}

/// A verdict as the window lists it.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Summary {
    /// The file's name in `logs/harness/`.
    pub file: String,
    pub repo: String,
    pub scenario: String,
    pub result: Outcome,
    pub finished_at: u64,
    pub duration_s: f64,
    pub reasons: Vec<String>,
}

impl Summary {
    pub(crate) fn of(file: String, v: &Verdict) -> Summary {
        Summary {
            file,
            repo: v.repo.clone(),
            scenario: v.scenario.clone(),
            result: v.result,
            finished_at: v.finished_at,
            duration_s: v.duration_s,
            reasons: v.reasons.clone(),
        }
    }
}

/// One run while it goes: the output's markers and frames, the stop, the exit and the memory.
pub(crate) struct Live {
    pub scenario: Scenario,
    pass: Vec<Regex>,
    fail: Vec<(String, Regex)>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    spawned: Option<Instant>,
    ended_s: Option<f64>,
    pass_hit: bool,
    fail_lines: Vec<String>,
    hits: Vec<MarkerHit>,
    stop: Option<Stop>,
    exit: Option<Exit>,
    peak: ProcessPeak,
    fps_count: u32,
    fps_sum: f64,
    fps_min: Option<f64>,
    fps_max: Option<f64>,
    first_frame_s: Option<f64>,
    run_log: Option<PathBuf>,
    run_script: Option<PathBuf>,
}

fn short(line: &str) -> String {
    let line = line.trim();
    if line.chars().count() <= LINE_CHARS {
        line.to_string()
    } else {
        let mut s: String = line.chars().take(LINE_CHARS).collect();
        s.push('…');
        s
    }
}

/// `first frame presented ms=41234` (VIctory-NVIDIA), in seconds.
fn first_frame(line: &str) -> Option<f64> {
    let rest = line.split_once("first frame presented")?.1;
    let ms = rest.split_once("ms=")?.1;
    let digits: String = ms.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<f64>().ok().map(|ms| ms / 1000.0)
}

impl Live {
    /// A run of `scenario` (checked), with `extra_fail` markers (a VIctory build's defaults).
    pub(crate) fn new(scenario: Scenario, extra_fail: &[&str]) -> Result<Live, String> {
        check(&scenario)?;
        let pass = scenario
            .pass_markers
            .iter()
            .map(|m| Regex::new(m).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        let mut fail = Vec::new();
        for m in scenario
            .fail_markers
            .iter()
            .map(String::as_str)
            .chain(extra_fail.iter().copied())
        {
            if !fail.iter().any(|(have, _)| have == m) {
                fail.push((m.to_string(), Regex::new(m).map_err(|e| e.to_string())?));
            }
        }
        Ok(Live {
            scenario,
            pass,
            fail,
            state: Mutex::new(State::default()),
        })
    }

    fn elapsed(state: &State) -> f64 {
        state.spawned.map_or(0.0, |at| at.elapsed().as_secs_f64())
    }

    /// The program started. The clock runs from the first start; a restart (the F1 menu's) is
    /// watched again until it ends.
    pub(crate) fn spawned(&self) {
        let mut state = self.state.lock().unwrap();
        state.spawned.get_or_insert_with(Instant::now);
        state.ended_s = None;
        state.exit = None;
    }

    /// The program ended with `exit`.
    pub(crate) fn ended(&self, exit: Exit, peak: ProcessPeak) {
        let mut state = self.state.lock().unwrap();
        state.ended_s = Some(Self::elapsed(&state));
        state.exit = Some(exit);
        state.peak.merge(peak);
    }

    /// Run in console's files for this run.
    pub(crate) fn files(&self, log: &Path, script: &Path) {
        let mut state = self.state.lock().unwrap();
        state.run_log = Some(log.to_path_buf());
        state.run_script = Some(script.to_path_buf());
    }

    /// One output line.
    pub(crate) fn line(&self, raw: &str) {
        let line = crate::telemetry::strip_ansi(raw);
        let line = line.as_ref();
        let mut guard = self.state.lock().unwrap();
        let state = &mut *guard;
        let at_s = (Self::elapsed(state) * 10.0).round() / 10.0;
        let hit = |state: &mut State, kind: &str, pattern: &str| {
            if state.hits.len() < MAX_HITS {
                state.hits.push(MarkerHit {
                    kind: kind.into(),
                    pattern: pattern.into(),
                    line: short(line),
                    at_s,
                });
            }
        };
        for (pattern, regex) in &self.fail {
            if regex.is_match(line) {
                if state.fail_lines.len() < MAX_HITS {
                    state
                        .fail_lines
                        .push(format!("/{pattern}/ at {at_s:.0} s: {}", short(line)));
                }
                hit(state, "fail", pattern);
            }
        }
        if !state.pass_hit {
            if let Some((i, _)) = self.pass.iter().enumerate().find(|(_, r)| r.is_match(line)) {
                state.pass_hit = true;
                hit(state, "pass", &self.scenario.pass_markers[i]);
            }
        }
        if let Some(fps) = crate::play_stats::renderer_fps(line) {
            state.fps_count += 1;
            state.fps_sum += fps;
            state.fps_min = Some(state.fps_min.map_or(fps, |m| m.min(fps)));
            state.fps_max = Some(state.fps_max.map_or(fps, |m| m.max(fps)));
        }
        if state.first_frame_s.is_none() {
            state.first_frame_s = first_frame(line);
        }
    }

    /// Whether the harness should stop the program now; the first reason is kept.
    pub(crate) fn should_stop(&self) -> Option<Stop> {
        let mut state = self.state.lock().unwrap();
        if state.stop.is_some() || state.spawned.is_none() || state.ended_s.is_some() {
            return None;
        }
        let stop = stop_due(
            &self.scenario,
            Self::elapsed(&state),
            state.pass_hit,
            !state.fail_lines.is_empty(),
        );
        state.stop = stop;
        stop
    }

    /// The verdict once the job ended.
    pub(crate) fn verdict(
        &self,
        repo: &str,
        job_error: Option<String>,
        stopped_by_player: bool,
        crashes: Vec<String>,
        commit: Option<String>,
    ) -> Verdict {
        let state = self.state.lock().unwrap();
        let alive_s = state.ended_s.unwrap_or_else(|| Self::elapsed(&state));
        let facts = Facts {
            started: state.spawned.is_some(),
            job_error: job_error.clone(),
            stopped_by_player,
            alive_s,
            stop: state.stop,
            exit: state.exit,
            pass_hit: state.pass_hit,
            fail_lines: state.fail_lines.clone(),
            crashes_grew: !crashes.is_empty(),
        };
        let (result, reasons) = decide(&self.scenario, &facts);
        let tenth = |v: f64| (v * 10.0).round() / 10.0;
        let frames = (state.fps_count > 0 || state.first_frame_s.is_some()).then(|| Frames {
            readings: state.fps_count,
            fps_min: state.fps_min.map(tenth),
            fps_avg: (state.fps_count > 0)
                .then(|| tenth(state.fps_sum / f64::from(state.fps_count))),
            fps_max: state.fps_max.map(tenth),
            first_frame_s: state.first_frame_s.map(tenth),
        });
        let path = |p: &Option<PathBuf>| p.as_ref().map(|p| p.display().to_string());
        Verdict {
            version: VERSION,
            repo: repo.into(),
            scenario: self.scenario.name.clone(),
            result,
            reasons,
            finished_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            duration_s: tenth(alive_s),
            timeout_s: self.scenario.timeout_s,
            min_alive_s: self.scenario.min_alive_s,
            stopped_by: state.stop,
            exit_code: state.exit.and_then(|e| e.code),
            signal: state.exit.and_then(|e| e.signal),
            markers: state.hits.clone(),
            peak_ram_bytes: state.peak.ram_bytes,
            peak_vram_bytes: state.peak.vram_bytes,
            frames,
            run_log: path(&state.run_log),
            run_script: path(&state.run_script),
            crashes,
            commit,
        }
    }
}

/// The sizes of `<data>/<title id>/crashes.log`, before a run. Only files named exactly
/// `crashes.log`, one folder below the data folder, are looked at.
pub(crate) fn crash_sizes(data: &Path) -> BTreeMap<String, u64> {
    let mut sizes = BTreeMap::new();
    for entry in std::fs::read_dir(data).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let file = entry.path().join("crashes.log");
        if let Ok(meta) = std::fs::symlink_metadata(&file) {
            if meta.is_file() {
                sizes.insert(entry.file_name().to_string_lossy().into_owned(), meta.len());
            }
        }
    }
    sizes
}

/// What the crashes.log files gained since `before`: their new lines, the last
/// [`CRASH_LINES`], each file's under a `<title id>/crashes.log:` line. Empty: none grew.
pub(crate) fn crash_growth(data: &Path, before: &BTreeMap<String, u64>) -> Vec<String> {
    let mut lines = Vec::new();
    for (title, size) in crash_sizes(data) {
        let old = before.get(&title).copied().unwrap_or(0);
        if size <= old {
            continue;
        }
        let from = old.max(size.saturating_sub(CRASH_BYTES));
        let mut text = Vec::new();
        let read = std::fs::File::open(data.join(&title).join("crashes.log")).and_then(|mut f| {
            f.seek(SeekFrom::Start(from))?;
            f.take(CRASH_BYTES).read_to_end(&mut text)
        });
        lines.push(format!("{title}/crashes.log:"));
        if read.is_ok() {
            lines.extend(
                String::from_utf8_lossy(&text)
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(short),
            );
        }
    }
    let keep = lines.len().saturating_sub(CRASH_LINES);
    lines.split_off(keep)
}

/// `<workspace>/logs/harness`.
pub(crate) fn dir(workspace: &Path) -> PathBuf {
    workspace.join("logs").join("harness")
}

/// `20261201T093012Z`.
fn is_stamp(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 16
        && b[8] == b'T'
        && b[15] == b'Z'
        && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit)
}

/// A verdict file's project part and stamp: `<file name>-<stamp>.json`.
fn split_name(name: &str) -> Option<(&str, &str)> {
    let stem = name.strip_suffix(".json")?;
    let (file, stamp) = stem.rsplit_once('-')?;
    (is_stamp(stamp) && !file.is_empty()).then_some((file, stamp))
}

/// The verdict files of `slug` (all projects: None), newest first.
pub(crate) fn files(workspace: &Path, slug: Option<&str>) -> Vec<String> {
    let want = slug.map(crate::job::log::file_name);
    let mut names: Vec<String> = std::fs::read_dir(dir(workspace))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            split_name(name).is_some_and(|(file, _)| want.as_deref().is_none_or(|w| w == file))
        })
        .collect();
    names.sort_by(|a, b| {
        let stamp = |n: &str| {
            split_name(n)
                .map(|(_, s)| s.to_string())
                .unwrap_or_default()
        };
        stamp(b).cmp(&stamp(a)).then_with(|| b.cmp(a))
    });
    names
}

/// Whether `name` is a verdict file's name (no folders).
pub(crate) fn is_file_name(name: &str) -> bool {
    split_name(name).is_some()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// The newest `last` verdicts of `slug` (all projects: None), newest first, with their file names.
pub(crate) fn results(workspace: &Path, slug: Option<&str>, last: usize) -> Vec<(String, Verdict)> {
    files(workspace, slug)
        .into_iter()
        .filter_map(|name| {
            let text = std::fs::read_to_string(dir(workspace).join(&name)).ok()?;
            let verdict = serde_json::from_str(&text).ok()?;
            Some((name, verdict))
        })
        .take(last)
        .collect()
}

fn scrub_value(value: &mut Value, private: &[String]) {
    match value {
        Value::String(s) => *s = crate::report::scrub(s, private),
        Value::Array(items) => items.iter_mut().for_each(|v| scrub_value(v, private)),
        Value::Object(map) => map.values_mut().for_each(|v| scrub_value(v, private)),
        _ => {}
    }
}

/// Writes `verdict`, scrubbed, as `logs/harness/<slug>-<stamp>.json` and keeps the newest
/// [`KEEP`] of the project. Returns the file.
pub(crate) fn write(
    workspace: &Path,
    slug: &str,
    verdict: &Verdict,
    private: &[String],
) -> Result<PathBuf, String> {
    let dir = dir(workspace);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::job::log::history_stamp(SystemTime::now());
    let path = dir.join(format!("{}-{stamp}.json", crate::job::log::file_name(slug)));
    let mut value = serde_json::to_value(verdict).map_err(|e| e.to_string())?;
    scrub_value(&mut value, private);
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    for old in files(workspace, Some(slug)).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario(json: &str) -> Scenario {
        parse_file(json, "test").unwrap().remove(0)
    }

    #[test]
    fn builtins_are_valid() {
        let all = builtin();
        assert_eq!(
            all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["boot", "smoke", "soak"]
        );
        for s in &all {
            check(s).unwrap();
        }
        assert!(VICTORY_FAIL_MARKERS.iter().all(|m| Regex::new(m).is_ok()));
    }

    #[test]
    fn files_hold_one_a_list_or_scenarios() {
        let one = r#"{"name":"menu","timeout_s":90,"pass_markers":["main menu"]}"#;
        assert_eq!(parse_file(one, "repo").unwrap()[0].source, "repo");
        assert_eq!(parse_file(&format!("[{one},{one}]"), "x").unwrap().len(), 2);
        let wrapped = format!(r#"{{"scenarios":[{one}]}}"#);
        let s = &parse_file(&wrapped, "x").unwrap()[0];
        assert_eq!((s.timeout_s, s.min_alive_s), (90, 0));
        assert!(parse_file("3", "x").is_err());
        assert!(parse_file(r#"{"scenarios":3}"#, "x").is_err());
    }

    #[test]
    fn bad_scenarios_are_refused() {
        for bad in [
            r#"{"name":"Bad Name","timeout_s":10}"#,
            r#"{"name":"a","timeout_s":0}"#,
            r#"{"name":"a","timeout_s":10,"min_alive_s":11}"#,
            r#"{"name":"a","timeout_s":10,"fail_markers":["("]}"#,
            r#"{"name":"a","timeout_s":10,"env":{"PATH":"x"}}"#,
            r#"{"name":"a","timeout_s":10,"env":{"VICTORY_DATA_DIR":"x"}}"#,
            r#"{"name":"a","timeout_s":10,"env":{"VICTORY_X":"a\nb"}}"#,
            r#"{"name":"a","timeout_s":10,"args":["a\nb"]}"#,
            r#"{"name":"a","timeout_s":10,"source":"builtin"}"#,
            r#"{"name":"a"}"#,
        ] {
            assert!(parse_file(bad, "x").is_err(), "{bad}");
        }
        let ok = r#"{"name":"rt-off","timeout_s":60,"env":{"VICTORY_RT":"0","KLBF_FPS_CAP":"60"},"args":["--strict"]}"#;
        assert_eq!(scenario(ok).env.len(), 2);
    }

    #[test]
    fn later_files_replace_earlier_scenarios() {
        let root = std::env::temp_dir().join(format!("vil-harness-{}", std::process::id()));
        let (repo, ws) = (root.join("repo"), root.join("ws"));
        std::fs::create_dir_all(repo.join(".romevi")).unwrap();
        std::fs::create_dir_all(ws.join("harness")).unwrap();
        std::fs::write(
            repo.join(".romevi").join("harness.json"),
            r#"{"name":"smoke","timeout_s":30,"pass_markers":["ready"]}"#,
        )
        .unwrap();
        std::fs::write(
            ws.join("harness").join("a.json"),
            r#"[{"name":"menu","timeout_s":5}]"#,
        )
        .unwrap();
        std::fs::write(ws.join("harness").join("b.json"), "not json").unwrap();
        std::fs::write(ws.join("harness").join("notes.txt"), "ignored").unwrap();
        let found = scenarios(&repo, &ws);
        let smoke = found.get("smoke").unwrap();
        assert_eq!((smoke.timeout_s, smoke.source.as_str()), (30, "repo"));
        assert_eq!(found.get("menu").unwrap().source, "workspace");
        assert!(found.get("boot").is_some());
        assert_eq!(found.problems.len(), 1);
        assert!(found.problems[0].starts_with("harness/b.json"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn minutes_change_the_timeout_and_a_soak_stays_up_for_all_of_it() {
        let soak = builtin().remove(2);
        let s = with_minutes(soak, 2);
        assert_eq!((s.timeout_s, s.min_alive_s), (120, 120));
        let smoke = with_minutes(builtin().remove(1), 1);
        assert_eq!((smoke.timeout_s, smoke.min_alive_s), (60, 0));
    }

    #[test]
    fn the_harness_stops_on_fail_on_pass_once_up_and_at_the_timeout() {
        let s = scenario(r#"{"name":"a","timeout_s":60,"min_alive_s":10,"pass_markers":["ok"]}"#);
        assert_eq!(stop_due(&s, 1.0, false, true), Some(Stop::FailMarker));
        assert_eq!(stop_due(&s, 5.0, true, false), None);
        assert_eq!(stop_due(&s, 10.0, true, false), Some(Stop::PassMarker));
        assert_eq!(stop_due(&s, 59.0, false, false), None);
        assert_eq!(stop_due(&s, 60.0, false, false), Some(Stop::Timeout));
        let boot = builtin().remove(0);
        assert_eq!(stop_due(&boot, 30.0, true, false), None);
    }

    #[test]
    fn markers_match_lines_without_colour_codes() {
        let s = scenario(
            r#"{"name":"a","timeout_s":60,"pass_markers":["first frame"],"fail_markers":["boom \\d+"]}"#,
        );
        let live = Live::new(s, VICTORY_FAIL_MARKERS).unwrap();
        live.spawned();
        live.line("\x1b[2mINFO\x1b[0m victory_gpu::host: first frame presented ms=4100");
        live.line(
            "2026 INFO victory_gpu::host: 30.0 fps, 33.3 ms/frame (1 preparing), 1 draws/frame",
        );
        live.line(
            "2026 INFO victory_gpu::host: 50.0 fps, 20.0 ms/frame (1 preparing), 1 draws/frame",
        );
        live.line("nothing here");
        assert_eq!(live.should_stop(), Some(Stop::PassMarker));
        live.line("thread 'main' panicked at src/main.rs:1:1");
        live.line("boom 42");
        live.ended(
            Exit {
                code: Some(1),
                signal: None,
            },
            ProcessPeak::default(),
        );
        let v = live.verdict("o/r", None, false, Vec::new(), Some("abc".into()));
        // The harness stopped it on the pass marker: the later panic still fails it.
        assert_eq!(v.result, Outcome::Fail);
        assert_eq!(v.stopped_by, Some(Stop::PassMarker));
        assert_eq!(v.markers.iter().filter(|m| m.kind == "fail").count(), 2);
        assert!(v.reasons.iter().any(|r| r.contains("panicked at")));
        let frames = v.frames.unwrap();
        assert_eq!(
            (frames.readings, frames.fps_avg, frames.first_frame_s),
            (2, Some(40.0), Some(4.1))
        );
        assert_eq!(v.commit.as_deref(), Some("abc"));
    }

    fn facts() -> Facts {
        Facts {
            started: true,
            alive_s: 60.0,
            ..Facts::default()
        }
    }

    #[test]
    fn verdicts() {
        let boot = builtin().remove(0);
        let smoke = builtin().remove(1);
        let pass = |s: &Scenario, f: &Facts| decide(s, f).0;
        // Up until the harness stopped it.
        let timed_out = Facts {
            stop: Some(Stop::Timeout),
            ..facts()
        };
        assert_eq!(pass(&boot, &timed_out), Outcome::Pass);
        // A smoke test that timed out without its marker.
        assert_eq!(pass(&smoke, &timed_out), Outcome::Fail);
        // Ended on its own too early, or with an error code, or by a signal.
        let early = Facts {
            alive_s: 12.0,
            exit: Some(Exit {
                code: Some(0),
                signal: None,
            }),
            ..facts()
        };
        assert_eq!(pass(&boot, &early), Outcome::Fail);
        let code = Facts {
            exit: Some(Exit {
                code: Some(3),
                signal: None,
            }),
            ..facts()
        };
        assert!(decide(&boot, &code).1[0].contains("exit code 3"));
        let signal = Facts {
            exit: Some(Exit {
                code: None,
                signal: Some(11),
            }),
            ..facts()
        };
        assert!(decide(&boot, &signal).1[0].contains("signal 11"));
        // A smoke test that saw its marker and closed cleanly early passes.
        let clean = Facts {
            alive_s: 5.0,
            pass_hit: true,
            exit: Some(Exit {
                code: Some(0),
                signal: None,
            }),
            ..facts()
        };
        assert_eq!(pass(&smoke, &clean), Outcome::Pass);
        // Crashes and fail markers fail; a player's stop or no start is an error.
        let crashed = Facts {
            crashes_grew: true,
            ..timed_out
        };
        assert_eq!(pass(&boot, &crashed), Outcome::Fail);
        assert_eq!(
            pass(
                &boot,
                &Facts {
                    stopped_by_player: true,
                    ..facts()
                }
            ),
            Outcome::Error
        );
        let none = Facts {
            job_error: Some("not installed".into()),
            ..Facts::default()
        };
        let (outcome, reasons) = decide(&boot, &none);
        assert_eq!(outcome, Outcome::Error);
        assert!(reasons[0].contains("not installed"));
    }

    #[test]
    fn crash_growth_reads_only_new_lines_of_crashes_logs() {
        let data = std::env::temp_dir().join(format!("vil-harness-data-{}", std::process::id()));
        std::fs::create_dir_all(data.join("4D5307E6")).unwrap();
        std::fs::write(data.join("4D5307E6").join("crashes.log"), "old crash\n").unwrap();
        std::fs::write(data.join("other.log"), "never read\n").unwrap();
        let before = crash_sizes(&data);
        assert!(crash_growth(&data, &before).is_empty());
        std::fs::write(
            data.join("4D5307E6").join("crashes.log"),
            "old crash\nnew crash at 0x1\n",
        )
        .unwrap();
        assert_eq!(
            crash_growth(&data, &before),
            ["4D5307E6/crashes.log:", "new crash at 0x1"]
        );
        let _ = std::fs::remove_dir_all(data);
    }

    #[test]
    fn verdicts_are_written_scrubbed_listed_newest_first_and_pruned() {
        let ws = std::env::temp_dir().join(format!("vil-harness-ws-{}", std::process::id()));
        let dir = dir(&ws);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..(KEEP + 3) {
            std::fs::write(
                dir.join(format!("o_r-20260101T0000{:02}Z.json", i % 60)),
                "{}",
            )
            .unwrap();
        }
        std::fs::write(dir.join("o_r-x-20260101T000000Z.json"), "{}").unwrap();
        let verdict = Verdict {
            repo: "o/r".into(),
            reasons: vec!["at /home/secret-name/x".into()],
            ..Verdict::default()
        };
        let path = write(&ws, "o/r", &verdict, &["/home/secret-name".into()]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("secret-name"));
        let names = files(&ws, Some("o/r"));
        assert_eq!(names.len(), KEEP);
        assert_eq!(names[0], path.file_name().unwrap().to_string_lossy());
        assert!(is_file_name(&names[0]));
        assert!(!is_file_name("../o_r-20260101T000000Z.json"));
        let newest = results(&ws, None, 1);
        assert_eq!(newest[0].1.repo, "o/r");
        let _ = std::fs::remove_dir_all(ws);
    }
}
