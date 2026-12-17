// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How far a long job is: its tools' output lines read into a phase and a count, for the
//! window's bar ("Building · 120 of 340"). Git's and Cargo's progress, and the shader and
//! pipeline lines the VIctory forks print while they warm up (VIctory, cool_fox, DexNom,
//! larp, Kelvaroq and others: larp prints VIctory's own lines).
//!
//! The lines a tool redraws in place (`\r` without `\n`: git's "Receiving objects: 42%", Cargo's
//! "Building [==>  ] 120/340") are read for the count only and never reach the log.
//!
//! Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/ProgressParsers.cpp

use regex::Regex;
use serde::Serialize;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// What the job is doing now, as a fixed word the window names in the player's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Git downloading the project (and the host getting it ready).
    Receiving,
    /// Git putting the downloaded objects together.
    Resolving,
    /// Git writing the project's files.
    CheckingOut,
    /// Cargo building.
    Compiling,
    /// The game's shaders translated ahead.
    Translating,
    /// Pipelines made ahead into the driver's cache.
    Pipelines,
    /// Pipelines stored for loading (a fork's pipeline library).
    Storing,
}

/// The job's progress as the window shows it. `total` is unknown (`None`) for tools that
/// give none: the bar is then indeterminate, with the count alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: Option<u64>,
    /// What could not be made (shaders that do not translate, pipelines that failed).
    pub failed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failed {
    Keep,
    Set(u64),
    One,
}

/// What one line says. `None` fields keep what the phase had.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Update {
    phase: Phase,
    done: Option<u64>,
    total: Option<u64>,
    failed: Failed,
    /// The phase finished: the bar is full.
    complete: bool,
    /// Cargo's progress bar (its own count), not one "Compiling" line.
    bar: bool,
    /// One more crate compiled ("Compiling foo v1").
    step: bool,
}

impl Update {
    fn new(phase: Phase) -> Self {
        Self {
            phase,
            done: None,
            total: None,
            failed: Failed::Keep,
            complete: false,
            bar: false,
            step: false,
        }
    }
    fn count(phase: Phase, done: u64, total: Option<u64>) -> Self {
        Self {
            done: Some(done),
            total,
            ..Self::new(phase)
        }
    }
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("progress pattern"))
}

macro_rules! pattern {
    ($p:expr) => {{
        static CELL: OnceLock<Regex> = OnceLock::new();
        re(&CELL, $p)
    }};
}

fn num(text: &str) -> u64 {
    text.parse().unwrap_or(0)
}

/// Colour codes a tool may add (`\x1b[1;32m`), which the patterns do not expect.
fn plain(line: &str) -> std::borrow::Cow<'_, str> {
    if line.contains('\x1b') {
        pattern!(r"\x1b\[[0-9;?]*[A-Za-z]").replace_all(line, "")
    } else {
        line.into()
    }
}

/// What `line` says about the job's progress, if anything.
fn parse(line: &str) -> Option<Update> {
    let line = plain(line);
    let trimmed = line.trim();
    // Most lines (a game's own output while it plays) have no count at all.
    if !trimmed.bytes().any(|b| b.is_ascii_digit()) && !trimmed.starts_with("Compiling ") {
        return None;
    }
    git(trimmed)
        .or_else(|| cargo(trimmed))
        .or_else(|| prepared(trimmed))
        .or_else(|| shaders(trimmed, &line))
        .or_else(|| pipelines(trimmed))
}

/// A ROME VI package's shader preparation (`prepare-shaders.ps1`): "PROGRESS 120/3400".
fn prepared(line: &str) -> Option<Update> {
    let captures = pattern!(r"^PROGRESS (\d+)/(\d+)$").captures(line)?;
    let total = num(&captures[2]);
    Some(Update::count(
        Phase::Translating,
        num(&captures[1]),
        (total > 0).then_some(total),
    ))
}

/// "Receiving objects:  42% (420/1000), 1.2 MiB | 2 MiB/s", "Resolving deltas: 30% (3/10)",
/// "Updating files: 50% (5/10)", and the host's own ("remote: Counting objects: 50% (5/10)").
fn git(line: &str) -> Option<Update> {
    let captures =
        pattern!(r"^(remote: )?([A-Za-z][A-Za-z ]+):\s+\d+% \((\d+)/(\d+)\)").captures(line)?;
    if captures.get(1).is_some() {
        // The host getting the download ready: the download has begun, with no count of its own yet.
        return Some(Update::new(Phase::Receiving));
    }
    let phase = match &captures[2] {
        "Receiving objects" => Phase::Receiving,
        "Resolving deltas" => Phase::Resolving,
        "Updating files" | "Checking out files" => Phase::CheckingOut,
        _ => return None,
    };
    Some(Update::count(
        phase,
        num(&captures[3]),
        Some(num(&captures[4])),
    ))
}

/// Cargo's bar ("Building [=====>    ] 120/340: serde, syn") and its "Compiling foo v1" lines.
fn cargo(line: &str) -> Option<Update> {
    if let Some(captures) = pattern!(r"^Building \[[ =>-]*\]\s+(\d+)/(\d+)").captures(line) {
        return Some(Update {
            bar: true,
            ..Update::count(Phase::Compiling, num(&captures[1]), Some(num(&captures[2])))
        });
    }
    if pattern!(r"^Compiling \S+ v\d").is_match(line) {
        return Some(Update {
            step: true,
            ..Update::new(Phase::Compiling)
        });
    }
    None
}

/// The game's shaders translated ahead (`victory shaders`, `translate --cache`, `warm` on DexNom).
fn shaders(line: &str, untrimmed: &str) -> Option<Update> {
    let phase = Phase::Translating;
    // VIctory, cool_fox, larp: "N shaders in the cache, S s" now and then, no total.
    if let Some(captures) = pattern!(r"^(\d+) shaders in the cache, \d+ s$").captures(line) {
        return Some(Update::count(phase, num(&captures[1]), None));
    }
    // ... and at the end "N shaders in the cache, B do not translate, S s" (other forks' too).
    if let Some(captures) =
        pattern!(r"^(\d+) shaders in the cache, (\d+) do not translate, \d+ s$").captures(line)
    {
        return Some(Update {
            failed: Failed::Set(num(&captures[2])),
            complete: true,
            ..Update::count(phase, num(&captures[1]), None)
        });
    }
    // A fork's preload: "S shaders in the cache, file F of T (33 %, 41 % of bytes), 173 s".
    if let Some(captures) =
        pattern!(r"^\d+ shaders in the cache, file (\d+) of (\d+)\b").captures(line)
    {
        return Some(Update::count(
            phase,
            num(&captures[1]),
            Some(num(&captures[2])),
        ));
    }
    // DexNom: "   12 s  2000 shaders", then its summary.
    if let Some(captures) = pattern!(r"^ *\d+ s  (\d+) shaders$").captures(untrimmed.trim_end()) {
        return Some(Update::count(phase, num(&captures[1]), None));
    }
    if let Some(captures) = pattern!(r"^warm +(\d+) translated, (\d+) refused;").captures(line) {
        return Some(Update {
            failed: Failed::Set(num(&captures[2])),
            complete: true,
            ..Update::count(phase, num(&captures[1]), None)
        });
    }
    None
}

/// Pipelines made ahead (`warm --used`, `warm`, a fork's `preload`, Kelvaroq's `precompile`).
fn pipelines(line: &str) -> Option<Update> {
    let (phase, store) = (Phase::Pipelines, Phase::Storing);
    // "9000 pipelines known, 7000 made before (last run), 4 bad; 1996 to make, 16 processes"
    if let Some(captures) =
        pattern!(r"^\d+ pipelines known, .*; (\d+) to make, \d+ processes$").captures(line)
    {
        return Some(Update::count(phase, 0, Some(num(&captures[1]))));
    }
    // A fork's preload: "into the pipeline library: 5595 pipelines (...)", "1000 of 5595 in the library, 12 s"
    if let Some(captures) = pattern!(
        r"^(?:into the pipeline library: |host pipeline library: making )(\d+) pipelines\b"
    )
    .captures(line)
    {
        return Some(Update::count(store, 0, Some(num(&captures[1]))));
    }
    if let Some(captures) = pattern!(r"^(\d+) of (\d+) in the library, \d+ s$").captures(line) {
        return Some(Update::count(
            store,
            num(&captures[1]),
            Some(num(&captures[2])),
        ));
    }
    // "500 of 1996, 40 s"
    if let Some(captures) = pattern!(r"^(\d+) of (\d+), \d+ s$").captures(line) {
        return Some(Update::count(
            phase,
            num(&captures[1]),
            Some(num(&captures[2])),
        ));
    }
    // "pipeline 17 00ff13a2c4b5d6e7aa: the compiler ended the process"
    if pattern!(r"^pipeline \d+ \S+: .+$").is_match(line) {
        return Some(Update {
            failed: Failed::One,
            ..Update::new(phase)
        });
    }
    // "2101 made in 133 s (2 have no host pipeline, 1 ended their process); ms each: ..."
    if let Some(captures) =
        pattern!(r"^(\d+) made in \d+ s \((\d+) have no host pipeline, (\d+) ended their process\)")
            .captures(line)
    {
        return Some(Update {
            failed: Failed::Set(num(&captures[2]) + num(&captures[3])),
            complete: true,
            ..Update::count(phase, num(&captures[1]), None)
        });
    }
    // Kelvaroq: "precompile-check 812", then "precompile 120 812 2" (done, total, failed).
    if let Some(captures) = pattern!(r"^precompile-check (\d+)$").captures(line) {
        return Some(Update::count(phase, 0, Some(num(&captures[1]))));
    }
    if let Some(captures) = pattern!(r"^precompile (\d+) (\d+) (\d+)$").captures(line) {
        return Some(Update {
            failed: Failed::Set(num(&captures[3])),
            ..Update::count(phase, num(&captures[1]), Some(num(&captures[2])))
        });
    }
    None
}

/// The shortest time between two repaints for progress alone (log lines repaint anyway).
const REPAINT_GAP: Duration = Duration::from_millis(120);

/// A job's progress, fed its output lines one by one ([`Tracker::observe`]).
#[derive(Default)]
pub struct Tracker {
    now: Option<Progress>,
    /// Cargo's own bar was seen: its count is used, not the "Compiling" lines.
    bar: bool,
    /// How many crates the build has, when known (Cargo.lock): "Compiling" lines count against it.
    crates: Option<u64>,
    compiled: u64,
    repainted: Option<Instant>,
}

impl Tracker {
    /// The job moved on to another stage: what this one counted no longer applies.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The build about to start has about `crates` crates (an upper bound: those for other
    /// systems are not built), for when Cargo shows no bar of its own.
    pub fn expect_crates(&mut self, crates: Option<u64>) {
        self.crates = crates.filter(|&n| n > 0);
    }

    pub fn view(&self) -> Option<Progress> {
        self.now.clone()
    }

    /// Reads one output line; true when the window should be told now. A change it is not told
    /// of goes out with the next one (or the next log line).
    pub fn observe(&mut self, line: &str) -> bool {
        let Some(update) = parse(line) else {
            return false;
        };
        let before = self.now.clone();
        self.apply(update);
        if self.now == before {
            return false;
        }
        let phase_changed = before.map(|p| p.phase) != self.now.as_ref().map(|p| p.phase);
        let due = self.repainted.is_none_or(|at| at.elapsed() >= REPAINT_GAP);
        if phase_changed || due {
            self.repainted = Some(Instant::now());
            return true;
        }
        false
    }

    /// A count the launcher keeps itself (a server's streamed assets, online/asset_download.rs);
    /// true when the window should be told now.
    pub fn count(&mut self, phase: Phase, done: u64, total: u64) -> bool {
        let before = self.now.clone();
        self.apply(Update::count(phase, done, Some(total)));
        let due = self.repainted.is_none_or(|at| at.elapsed() >= REPAINT_GAP);
        if self.now != before && due {
            self.repainted = Some(Instant::now());
            return true;
        }
        false
    }

    fn apply(&mut self, update: Update) {
        if update.step && self.bar {
            // Cargo's bar counts these already.
            return;
        }
        if update.bar {
            self.bar = true;
        }
        let same = self
            .now
            .as_ref()
            .is_some_and(|progress| progress.phase == update.phase);
        let mut progress = match self.now.take() {
            Some(progress) if same => progress,
            _ => Progress {
                phase: update.phase,
                done: 0,
                total: None,
                failed: 0,
            },
        };
        if update.step {
            self.compiled += 1;
            progress.done = self.compiled;
            // A count past the lock's (it is only an upper bound... usually) leaves the bar unsure.
            progress.total = self.crates.filter(|&n| n > self.compiled);
        }
        if let Some(done) = update.done {
            progress.done = done;
        }
        if update.total.is_some() {
            progress.total = update.total;
        }
        match update.failed {
            Failed::Keep => {}
            Failed::Set(count) => progress.failed = count,
            Failed::One => progress.failed += 1,
        }
        if update.complete {
            let total = progress.total.unwrap_or(progress.done).max(progress.done);
            progress.done = total;
            progress.total = Some(total);
        }
        self.now = Some(progress);
    }
}

/// How many crates a workspace's Cargo.lock names, for [`Tracker::expect_crates`].
pub fn crates_in_lock(workspace: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(workspace.join("Cargo.lock")).ok()?;
    Some(text.lines().filter(|l| l.trim() == "[[package]]").count() as u64)
}

/// Asks Cargo to draw its progress bar though its output is not a terminal, so the window
/// gets its count ("Building [==>  ] 120/340"). Only the bar's redraws carry it; the log is
/// as before.
pub fn cargo_bar(command: &mut std::process::Command) {
    command
        .env("CARGO_TERM_PROGRESS_WHEN", "always")
        .env("CARGO_TERM_PROGRESS_WIDTH", CARGO_BAR_WIDTH);
}

/// The width, in columns, Cargo draws its progress bar at for [`cargo_bar`].
const CARGO_BAR_WIDTH: &str = "120";

/// One piece of a program's output: a line, or a line it redraws in place (`redraw`: it ended
/// at `\r`). `again`: a line ended by `\r\n`, already given as a redraw just before.
#[derive(Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub redraw: bool,
    pub again: bool,
}

/// A program's output in [`Segment`]s, as it comes: a redraw is given at its `\r`, without
/// waiting for what follows.
pub struct Segments<R> {
    reader: BufReader<R>,
    /// The last redraw, given again as a line if a `\n` follows its `\r`.
    after_cr: Option<String>,
}

impl<R: Read> Segments<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
            after_cr: None,
        }
    }
}

impl<R: Read> Iterator for Segments<R> {
    type Item = Segment;

    fn next(&mut self) -> Option<Segment> {
        let mut buf = Vec::new();
        loop {
            let available = match self.reader.fill_buf() {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => &[],
            };
            if available.is_empty() {
                self.after_cr = None;
                return (!buf.is_empty()).then(|| segment(buf, false, false));
            }
            if let Some(redraw) = self.after_cr.take() {
                if available[0] == b'\n' {
                    self.reader.consume(1);
                    return Some(Segment {
                        text: redraw,
                        redraw: false,
                        again: true,
                    });
                }
            }
            match available.iter().position(|&b| b == b'\n' || b == b'\r') {
                Some(at) => {
                    let carriage_return = available[at] == b'\r';
                    buf.extend_from_slice(&available[..at]);
                    self.reader.consume(at + 1);
                    let piece = segment(buf, carriage_return, false);
                    if carriage_return {
                        self.after_cr = Some(piece.text.clone());
                    }
                    return Some(piece);
                }
                None => {
                    let len = available.len();
                    buf.extend_from_slice(available);
                    self.reader.consume(len);
                }
            }
        }
    }
}

fn segment(bytes: Vec<u8>, redraw: bool, again: bool) -> Segment {
    Segment {
        text: String::from_utf8_lossy(&bytes).into_owned(),
        redraw,
        again,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(lines: &[&str]) -> Option<Progress> {
        let mut tracker = Tracker::default();
        for line in lines {
            tracker.observe(line);
        }
        tracker.view()
    }

    fn at(phase: Phase, done: u64, total: Option<u64>, failed: u64) -> Option<Progress> {
        Some(Progress {
            phase,
            done,
            total,
            failed,
        })
    }

    #[test]
    fn a_rome_vi_packages_shader_preparation() {
        assert_eq!(
            seen(&[
                "Preparing shaders for D:\\Game into D:\\pkg\\cache\\shaders",
                "PROGRESS 120/3400"
            ]),
            at(Phase::Translating, 120, Some(3400), 0)
        );
        assert_eq!(seen(&["PROGRESS 0/0"]), at(Phase::Translating, 0, None, 0));
    }

    #[test]
    fn git_download() {
        assert_eq!(
            seen(&[
                "Cloning into 'x'...",
                "remote: Counting objects:  50% (5/10)"
            ]),
            at(Phase::Receiving, 0, None, 0)
        );
        assert_eq!(
            seen(&[
                "remote: Compressing objects: 100% (9/9), done.",
                "Receiving objects:  42% (420/1000), 1.2 MiB | 2.0 MiB/s"
            ]),
            at(Phase::Receiving, 420, Some(1000), 0)
        );
        assert_eq!(
            seen(&[
                "Receiving objects: 100% (1000/1000), done.",
                "Resolving deltas:  30% (3/10)"
            ]),
            at(Phase::Resolving, 3, Some(10), 0)
        );
        assert_eq!(
            seen(&["Updating files:  50% (5/10)"]),
            at(Phase::CheckingOut, 5, Some(10), 0)
        );
        assert_eq!(seen(&["Filtering content:  50% (5/10)"]), None);
    }

    #[test]
    fn cargo_bar_and_steps() {
        assert_eq!(
            seen(&["    Building [=====>      ] 120/300: serde, syn"]),
            at(Phase::Compiling, 120, Some(300), 0)
        );
        // Once the bar is seen, its count stands: "Compiling" lines add nothing.
        assert_eq!(
            seen(&[
                "    Building [=====>      ] 120/300: serde",
                "   Compiling serde v1.0.200"
            ]),
            at(Phase::Compiling, 120, Some(300), 0)
        );
        // No bar: "Compiling" lines counted against the lock's crates.
        let mut tracker = Tracker::default();
        tracker.expect_crates(Some(3));
        tracker.observe("   Compiling serde v1.0.200");
        assert_eq!(tracker.view(), at(Phase::Compiling, 1, Some(3), 0));
        tracker.observe("   Compiling syn v2.0.1");
        tracker.observe("   Compiling victory v0.1.0 (C:\\x)");
        // Past the lock's count: unsure, the count alone.
        assert_eq!(tracker.view(), at(Phase::Compiling, 3, None, 0));
        // Without a crate count, the count alone.
        assert_eq!(
            seen(&["   Compiling serde v1.0.200"]),
            at(Phase::Compiling, 1, None, 0)
        );
        assert_eq!(
            seen(&["    Finished `release` profile [optimized] target(s) in 1m 02s"]),
            None
        );
        // Colour codes, should a tool add them.
        assert_eq!(
            seen(&["\x1b[1m\x1b[36m    Building\x1b[0m [==> ] 5/10: a"]),
            at(Phase::Compiling, 5, Some(10), 0)
        );
    }

    #[test]
    fn victory_shaders() {
        assert_eq!(
            seen(&["4000 shaders in the cache, 12 s"]),
            at(Phase::Translating, 4000, None, 0)
        );
        assert_eq!(
            seen(&[
                "4000 shaders in the cache, 12 s",
                "41906 shaders in the cache, 3 do not translate, 95 s"
            ]),
            at(Phase::Translating, 41906, Some(41906), 3)
        );
    }

    #[test]
    fn a_forks_preload() {
        assert_eq!(
            seen(&["25000 shaders in the cache, file 812 of 2410 (33 %, 41 % of bytes), 173 s"]),
            at(Phase::Translating, 812, Some(2410), 0)
        );
        assert_eq!(
            seen(&[
                "25000 shaders in the cache, file 812 of 2410 (33 %, 41 % of bytes), 173 s",
                "41906 shaders in the cache, 3 do not translate, 95 s",
            ]),
            at(Phase::Translating, 41906, Some(41906), 3)
        );
        let header = "83559 pipelines known, 83559 to warm, named in 2.1 s (12 have no host pipeline here); 21000 made before by what is in them (marks, on RTX), 40 the same as another, 3 bad; 62500 to make, 10 processes";
        assert_eq!(seen(&[header]), at(Phase::Pipelines, 0, Some(62500), 0));
        assert_eq!(
            seen(&[header, "3000 of 62500, 95 s"]),
            at(Phase::Pipelines, 3000, Some(62500), 0)
        );
        assert_eq!(
            seen(&["into the pipeline library: 5595 pipelines (loading and slow ones), 8 threads"]),
            at(Phase::Storing, 0, Some(5595), 0)
        );
        assert_eq!(
            seen(&["1000 of 5595 in the library, 12 s"]),
            at(Phase::Storing, 1000, Some(5595), 0)
        );
    }

    #[test]
    fn victory_warm() {
        let header =
            "9000 pipelines known, 7000 made before (last run), 4 bad; 1996 to make, 16 processes";
        assert_eq!(
            seen(&[header, "500 of 1996, 40 s"]),
            at(Phase::Pipelines, 500, Some(1996), 0)
        );
        assert_eq!(
            seen(&[
                header,
                "500 of 1996, 40 s",
                "pipeline 17 00ff13a2c4b5d6e7aa: the compiler ended the process"
            ]),
            at(Phase::Pipelines, 500, Some(1996), 1)
        );
        assert_eq!(
            seen(&[
                header,
                "1000 of 1996, 61 s",
                "1993 made in 133 s (2 have no host pipeline, 1 ended their process); ms each: median 9.1, p90 30.2, p99 120.0, most 900, sum 40 s",
            ]),
            at(Phase::Pipelines, 1996, Some(1996), 3)
        );
    }

    #[test]
    fn dexnom_and_kelvaroq() {
        assert_eq!(
            seen(&["   12 s  2000 shaders"]),
            at(Phase::Translating, 2000, None, 0)
        );
        assert_eq!(
            seen(&["warm         4210 translated, 3 refused; 812 compute pipelines, 0 refused; 0 omitted by ray-tracing mode; 7 s"]),
            at(Phase::Translating, 4210, Some(4210), 3)
        );
        assert_eq!(
            seen(&["precompile-check 812"]),
            at(Phase::Pipelines, 0, Some(812), 0)
        );
        assert_eq!(
            seen(&["precompile 120 812 2"]),
            at(Phase::Pipelines, 120, Some(812), 2)
        );
    }

    #[test]
    fn other_lines_say_nothing() {
        for line in [
            "",
            "== Building (the first time takes several minutes)",
            "Preloading shaders: every shader of the title is translated",
            "presenting to a window",
            "error[E0433]: failed to resolve: use of undeclared crate",
            "frame 120/340 took 16 ms",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }

    #[test]
    fn a_new_phase_starts_its_count_again() {
        assert_eq!(
            seen(&[
                "Receiving objects: 100% (10/10), done.",
                "    Building [=>   ] 1/300: a"
            ]),
            at(Phase::Compiling, 1, Some(300), 0)
        );
        let mut tracker = Tracker::default();
        tracker.observe("500 of 1996, 40 s");
        tracker.reset();
        assert_eq!(tracker.view(), None);
    }

    #[test]
    fn observe_tells_the_window_of_changes_not_repeats() {
        let mut tracker = Tracker::default();
        assert!(tracker.observe("Receiving objects:  1% (1/100)"));
        assert!(!tracker.observe("Receiving objects:  1% (1/100)"));
        assert!(!tracker.observe("a line of the game"));
        // A new phase is told at once.
        assert!(tracker.observe("Resolving deltas:  1% (1/100)"));
        // Within the gap a change waits for the next repaint, but is kept.
        assert!(!tracker.observe("Resolving deltas:  2% (2/100)"));
        assert_eq!(tracker.view().unwrap().done, 2);
    }

    #[test]
    fn segments_split_redraws_from_lines() {
        let out = b"Cloning into 'x'...\nReceiving objects:  1% (1/100)\rReceiving objects: 100% (100/100), done.\nwin line\r\nlast";
        let got: Vec<Segment> = Segments::new(&out[..]).collect();
        let expected = |text: &str, redraw, again| Segment {
            text: text.into(),
            redraw,
            again,
        };
        assert_eq!(
            got,
            vec![
                expected("Cloning into 'x'...", false, false),
                expected("Receiving objects:  1% (1/100)", true, false),
                expected("Receiving objects: 100% (100/100), done.", false, false),
                expected("win line", true, false),
                expected("win line", false, true),
                expected("last", false, false),
            ]
        );
    }

    #[test]
    fn segments_end_like_lines() {
        let got: Vec<Segment> = Segments::new(&b"a\n\nb\n"[..]).collect();
        let texts: Vec<&str> = got.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["a", "", "b"]);
        assert!(got.iter().all(|s| !s.redraw));
        assert_eq!(Segments::new(&b""[..]).count(), 0);
        // A redraw at the very end.
        let got: Vec<Segment> = Segments::new(&b"x\r"[..]).collect();
        assert_eq!(got.len(), 1);
        assert!(got[0].redraw);
    }
}
