// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a harness run ended as: the facts it saw, and the verdict and summary they decide.

use crate::dev::harness::Scenario;
use serde::{Deserialize, Serialize};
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
    scenario: &Scenario,
    elapsed_s: f64,
    pass_hit: bool,
    fail_hit: bool,
) -> Option<Stop> {
    if fail_hit {
        Some(Stop::FailMarker)
    } else if !scenario.pass_markers.is_empty()
        && pass_hit
        && elapsed_s >= scenario.min_alive_s as f64
    {
        Some(Stop::PassMarker)
    } else if elapsed_s >= scenario.timeout_s as f64 {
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
pub(crate) fn decide(scenario: &Scenario, facts: &Facts) -> (Outcome, Vec<String>) {
    if facts.stopped_by_player {
        return (Outcome::Error, vec!["Stopped by the player.".into()]);
    }
    if !facts.started {
        let why = facts
            .job_error
            .clone()
            .unwrap_or_else(|| "The program did not start.".into());
        return (
            Outcome::Error,
            vec![format!("The program did not start: {why}")],
        );
    }
    let mut reasons: Vec<String> = facts
        .fail_lines
        .iter()
        .map(|line| format!("Fail marker {line}"))
        .collect();
    if facts.crashes_grew {
        reasons.push("crashes.log grew during the run.".into());
    }
    let wants_marker = !scenario.pass_markers.is_empty();
    match facts.stop {
        Some(Stop::Timeout) if wants_marker && !facts.pass_hit => {
            reasons.push(format!("No pass marker within {} s.", scenario.timeout_s))
        }
        Some(_) => {}
        None => {
            let exit = facts.exit.unwrap_or_default();
            let clean = exit.code == Some(0);
            let passed_early = wants_marker && facts.pass_hit && clean;
            if let Some(signal) = exit.signal {
                reasons.push(format!(
                    "Ended by signal {signal} after {:.0} s.",
                    facts.alive_s
                ));
            } else if !clean {
                let code = exit.code.map_or("unknown".into(), |c| c.to_string());
                reasons.push(format!(
                    "Ended with exit code {code} after {:.0} s.",
                    facts.alive_s
                ));
            }
            if !passed_early && facts.alive_s < scenario.min_alive_s as f64 {
                reasons.push(format!(
                    "Ended after {:.0} s, before the {} s it must stay up.",
                    facts.alive_s, scenario.min_alive_s
                ));
            }
            if wants_marker && !facts.pass_hit {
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
    pub(crate) fn of(file: String, value: &Verdict) -> Summary {
        Summary {
            file,
            repo: value.repo.clone(),
            scenario: value.scenario.clone(),
            result: value.result,
            finished_at: value.finished_at,
            duration_s: value.duration_s,
            reasons: value.reasons.clone(),
        }
    }
}
