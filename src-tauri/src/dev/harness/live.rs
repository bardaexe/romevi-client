// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Watching a harness run while it goes: markers, frames, exits, and the crash log's growth.

use crate::dev::harness::check;
use crate::dev::harness::decide;
use crate::dev::harness::stop_due;
use crate::dev::harness::Exit;
use crate::dev::harness::Facts;
use crate::dev::harness::Frames;
use crate::dev::harness::MarkerHit;
use crate::dev::harness::Scenario;
use crate::dev::harness::Stop;
use crate::dev::harness::Verdict;
use crate::dev::harness::CRASH_BYTES;
use crate::dev::harness::CRASH_LINES;
use crate::dev::harness::LINE_CHARS;
use crate::dev::harness::MAX_HITS;
use crate::dev::harness::VERSION;
use crate::platform::ProcessPeak;
use regex::Regex;
use std::collections::BTreeMap;
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

/// Milliseconds in a second.
const MS_PER_SEC: f64 = 1000.0;
/// Times and frame rates in a verdict are rounded to a tenth.
const TENTHS: f64 = 10.0;
/// One run while it goes: the output's markers and frames, the stop, the exit and the memory.
pub(crate) struct Live {
    pub scenario: Scenario,
    pass: Vec<Regex>,
    fail: Vec<(String, Regex)>,
    state: Mutex<State>,
}

#[derive(Default)]
pub(crate) struct State {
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

pub(crate) fn short(line: &str) -> String {
    let line = line.trim();
    if line.chars().count() <= LINE_CHARS {
        line.to_string()
    } else {
        let mut shown: String = line.chars().take(LINE_CHARS).collect();
        shown.push('…');
        shown
    }
}

/// `first frame presented ms=41234` (VIctory-NVIDIA), in seconds.
pub(crate) fn first_frame(line: &str) -> Option<f64> {
    let rest = line.split_once("first frame presented")?.1;
    let ms = rest.split_once("ms=")?.1;
    let digits: String = ms.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<f64>().ok().map(|ms| ms / MS_PER_SEC)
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
        for marker in scenario
            .fail_markers
            .iter()
            .map(String::as_str)
            .chain(extra_fail.iter().copied())
        {
            if !fail.iter().any(|(have, _)| have == marker) {
                fail.push((
                    marker.to_string(),
                    Regex::new(marker).map_err(|e| e.to_string())?,
                ));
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
        let line = crate::bench::telemetry::strip_ansi(raw);
        let line = line.as_ref();
        let mut guard = self.state.lock().unwrap();
        let state = &mut *guard;
        let at_s = (Self::elapsed(state) * TENTHS).round() / TENTHS;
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
        if let Some(fps) = crate::bench::play_stats::renderer_fps(line) {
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
        let tenth = |value: f64| (value * TENTHS).round() / TENTHS;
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
    crash_growth_keeping(data, before, |_| false)
}

/// [`crash_growth`], and before the last lines every earlier line `keep` takes (the game
/// client's stall samples' heads, which its stacks push far up).
pub(crate) fn crash_growth_keeping(
    data: &Path,
    before: &BTreeMap<String, u64>,
    keep: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    for (title, size) in crash_sizes(data) {
        let old = before.get(&title).copied().unwrap_or(0);
        if size <= old {
            continue;
        }
        let from = old.max(size.saturating_sub(CRASH_BYTES));
        let mut text = Vec::new();
        let read =
            std::fs::File::open(data.join(&title).join("crashes.log")).and_then(|mut file| {
                file.seek(SeekFrom::Start(from))?;
                file.take(CRASH_BYTES).read_to_end(&mut text)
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
    let tail = lines.split_off(lines.len().saturating_sub(CRASH_LINES));
    let mut kept: Vec<String> = lines.into_iter().filter(|line| keep(line)).collect();
    kept.extend(tail);
    kept
}
