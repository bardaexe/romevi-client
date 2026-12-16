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
    let t = line.trim();
    // Most lines (a game's own output while it plays) have no count at all.
    if !t.bytes().any(|b| b.is_ascii_digit()) && !t.starts_with("Compiling ") {
        return None;
    }
    git(t)
        .or_else(|| cargo(t))
        .or_else(|| prepared(t))
        .or_else(|| shaders(t, &line))
        .or_else(|| pipelines(t))
}

/// A ROME VI package's shader preparation (`prepare-shaders.ps1`): "PROGRESS 120/3400".
fn prepared(t: &str) -> Option<Update> {
    let m = pattern!(r"^PROGRESS (\d+)/(\d+)$").captures(t)?;
    let total = num(&m[2]);
    Some(Update::count(
        Phase::Translating,
        num(&m[1]),
        (total > 0).then_some(total),
    ))
}

/// "Receiving objects:  42% (420/1000), 1.2 MiB | 2 MiB/s", "Resolving deltas: 30% (3/10)",
/// "Updating files: 50% (5/10)", and the host's own ("remote: Counting objects: 50% (5/10)").
fn git(t: &str) -> Option<Update> {
    let m = pattern!(r"^(remote: )?([A-Za-z][A-Za-z ]+):\s+\d+% \((\d+)/(\d+)\)").captures(t)?;
    if m.get(1).is_some() {
        // The host getting the download ready: the download has begun, with no count of its own yet.
        return Some(Update::new(Phase::Receiving));
    }
    let phase = match &m[2] {
        "Receiving objects" => Phase::Receiving,
        "Resolving deltas" => Phase::Resolving,
        "Updating files" | "Checking out files" => Phase::CheckingOut,
        _ => return None,
    };
    Some(Update::count(phase, num(&m[3]), Some(num(&m[4]))))
}

/// Cargo's bar ("Building [=====>    ] 120/340: serde, syn") and its "Compiling foo v1" lines.
fn cargo(t: &str) -> Option<Update> {
    if let Some(m) = pattern!(r"^Building \[[ =>-]*\]\s+(\d+)/(\d+)").captures(t) {
        return Some(Update {
            bar: true,
            ..Update::count(Phase::Compiling, num(&m[1]), Some(num(&m[2])))
        });
    }
    if pattern!(r"^Compiling \S+ v\d").is_match(t) {
        return Some(Update {
            step: true,
            ..Update::new(Phase::Compiling)
        });
    }
    None
}

/// The game's shaders translated ahead (`victory shaders`, `translate --cache`, `warm` on DexNom).
fn shaders(t: &str, untrimmed: &str) -> Option<Update> {
    let p = Phase::Translating;
    // VIctory, cool_fox, larp: "N shaders in the cache, S s" now and then, no total.
    if let Some(m) = pattern!(r"^(\d+) shaders in the cache, \d+ s$").captures(t) {
        return Some(Update::count(p, num(&m[1]), None));
    }
    // ... and at the end "N shaders in the cache, B do not translate, S s" (other forks' too).
    if let Some(m) =
        pattern!(r"^(\d+) shaders in the cache, (\d+) do not translate, \d+ s$").captures(t)
    {
        return Some(Update {
            failed: Failed::Set(num(&m[2])),
            complete: true,
            ..Update::count(p, num(&m[1]), None)
        });
    }
    // A fork's preload: "S shaders in the cache, file F of T (33 %, 41 % of bytes), 173 s".
    if let Some(m) = pattern!(r"^\d+ shaders in the cache, file (\d+) of (\d+)\b").captures(t) {
        return Some(Update::count(p, num(&m[1]), Some(num(&m[2]))));
    }
    // DexNom: "   12 s  2000 shaders", then its summary.
    if let Some(m) = pattern!(r"^ *\d+ s  (\d+) shaders$").captures(untrimmed.trim_end()) {
        return Some(Update::count(p, num(&m[1]), None));
    }
    if let Some(m) = pattern!(r"^warm +(\d+) translated, (\d+) refused;").captures(t) {
        return Some(Update {
            failed: Failed::Set(num(&m[2])),
            complete: true,
            ..Update::count(p, num(&m[1]), None)
        });
    }
    None
}

/// Pipelines made ahead (`warm --used`, `warm`, a fork's `preload`, Kelvaroq's `precompile`).
fn pipelines(t: &str) -> Option<Update> {
    let (p, store) = (Phase::Pipelines, Phase::Storing);
    // "9000 pipelines known, 7000 made before (last run), 4 bad; 1996 to make, 16 processes"
    if let Some(m) =
        pattern!(r"^\d+ pipelines known, .*; (\d+) to make, \d+ processes$").captures(t)
    {
        return Some(Update::count(p, 0, Some(num(&m[1]))));
    }
    // A fork's preload: "into the pipeline library: 5595 pipelines (...)", "1000 of 5595 in the library, 12 s"
    if let Some(m) = pattern!(
        r"^(?:into the pipeline library: |host pipeline library: making )(\d+) pipelines\b"
    )
    .captures(t)
    {
        return Some(Update::count(store, 0, Some(num(&m[1]))));
    }
    if let Some(m) = pattern!(r"^(\d+) of (\d+) in the library, \d+ s$").captures(t) {
        return Some(Update::count(store, num(&m[1]), Some(num(&m[2]))));
    }
    // "500 of 1996, 40 s"
    if let Some(m) = pattern!(r"^(\d+) of (\d+), \d+ s$").captures(t) {
        return Some(Update::count(p, num(&m[1]), Some(num(&m[2]))));
    }
    // "pipeline 17 00ff13a2c4b5d6e7aa: the compiler ended the process"
    if pattern!(r"^pipeline \d+ \S+: .+$").is_match(t) {
        return Some(Update {
            failed: Failed::One,
            ..Update::new(p)
        });
    }
    // "2101 made in 133 s (2 have no host pipeline, 1 ended their process); ms each: ..."
    if let Some(m) =
        pattern!(r"^(\d+) made in \d+ s \((\d+) have no host pipeline, (\d+) ended their process\)")
            .captures(t)
    {
        return Some(Update {
            failed: Failed::Set(num(&m[2]) + num(&m[3])),
            complete: true,
            ..Update::count(p, num(&m[1]), None)
        });
    }
    // Kelvaroq: "precompile-check 812", then "precompile 120 812 2" (done, total, failed).
    if let Some(m) = pattern!(r"^precompile-check (\d+)$").captures(t) {
        return Some(Update::count(p, 0, Some(num(&m[1]))));
    }
    if let Some(m) = pattern!(r"^precompile (\d+) (\d+) (\d+)$").captures(t) {
        return Some(Update {
            failed: Failed::Set(num(&m[3])),
            ..Update::count(p, num(&m[1]), Some(num(&m[2])))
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

    fn apply(&mut self, u: Update) {
        if u.step && self.bar {
            // Cargo's bar counts these already.
            return;
        }
        if u.bar {
            self.bar = true;
        }
        let same = self.now.as_ref().is_some_and(|p| p.phase == u.phase);
        let mut p = match self.now.take() {
            Some(p) if same => p,
            _ => Progress {
                phase: u.phase,
                done: 0,
                total: None,
                failed: 0,
            },
        };
        if u.step {
            self.compiled += 1;
            p.done = self.compiled;
            // A count past the lock's (it is only an upper bound... usually) leaves the bar unsure.
            p.total = self.crates.filter(|&n| n > self.compiled);
        }
        if let Some(done) = u.done {
            p.done = done;
        }
        if u.total.is_some() {
            p.total = u.total;
        }
        match u.failed {
            Failed::Keep => {}
            Failed::Set(n) => p.failed = n,
            Failed::One => p.failed += 1,
        }
        if u.complete {
            let total = p.total.unwrap_or(p.done).max(p.done);
            p.done = total;
            p.total = Some(total);
        }
        self.now = Some(p);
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
        .env("CARGO_TERM_PROGRESS_WIDTH", "120");
}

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
    pub fn new(r: R) -> Self {
        Self {
            reader: BufReader::new(r),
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
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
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
                    let cr = available[at] == b'\r';
                    buf.extend_from_slice(&available[..at]);
                    self.reader.consume(at + 1);
                    let s = segment(buf, cr, false);
                    if cr {
                        self.after_cr = Some(s.text.clone());
                    }
                    return Some(s);
                }
                None => {
                    let n = available.len();
                    buf.extend_from_slice(available);
                    self.reader.consume(n);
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
        let mut t = Tracker::default();
        for line in lines {
            t.observe(line);
        }
        t.view()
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
        let mut t = Tracker::default();
        t.expect_crates(Some(3));
        t.observe("   Compiling serde v1.0.200");
        assert_eq!(t.view(), at(Phase::Compiling, 1, Some(3), 0));
        t.observe("   Compiling syn v2.0.1");
        t.observe("   Compiling victory v0.1.0 (C:\\x)");
        // Past the lock's count: unsure, the count alone.
        assert_eq!(t.view(), at(Phase::Compiling, 3, None, 0));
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
        let mut t = Tracker::default();
        t.observe("500 of 1996, 40 s");
        t.reset();
        assert_eq!(t.view(), None);
    }

    #[test]
    fn observe_tells_the_window_of_changes_not_repeats() {
        let mut t = Tracker::default();
        assert!(t.observe("Receiving objects:  1% (1/100)"));
        assert!(!t.observe("Receiving objects:  1% (1/100)"));
        assert!(!t.observe("a line of the game"));
        // A new phase is told at once.
        assert!(t.observe("Resolving deltas:  1% (1/100)"));
        // Within the gap a change waits for the next repaint, but is kept.
        assert!(!t.observe("Resolving deltas:  2% (2/100)"));
        assert_eq!(t.view().unwrap().done, 2);
    }

    #[test]
    fn segments_split_redraws_from_lines() {
        let out = b"Cloning into 'x'...\nReceiving objects:  1% (1/100)\rReceiving objects: 100% (100/100), done.\nwin line\r\nlast";
        let got: Vec<Segment> = Segments::new(&out[..]).collect();
        let s = |text: &str, redraw, again| Segment {
            text: text.into(),
            redraw,
            again,
        };
        assert_eq!(
            got,
            vec![
                s("Cloning into 'x'...", false, false),
                s("Receiving objects:  1% (1/100)", true, false),
                s("Receiving objects: 100% (100/100), done.", false, false),
                s("win line", true, false),
                s("win line", false, true),
                s("last", false, false),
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
