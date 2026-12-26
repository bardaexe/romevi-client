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
//!
//! - [`live`]: watching a run.
//! - [`results`]: the result files.
//! - [`scenario`]: the scenarios.
//! - [`verdict`]: the verdict.

pub(crate) mod live;
pub(crate) mod results;
pub(crate) mod scenario;
pub(crate) mod verdict;

pub(crate) use live::*;
pub(crate) use results::*;
pub(crate) use scenario::*;
pub(crate) use verdict::*;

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
/// Lines of new crashes.log output kept in a verdict: a whole crash report of the game client (its
/// head, up to 40 frames, 8 lines the game said, and its thread and up to 16 registers).
const CRASH_LINES: usize = 80;
/// The most new crashes.log bytes read per file: enough for the game client's two stall
/// samples of every thread's stack before the crash that follows them.
const CRASH_BYTES: u64 = 1024 * 1024;

/// Fail markers every scenario gets on a VIctory build: a Rust panic, DXGI's device removed
/// (0x887A0006 hung, and the renderer's own line), and a lost device.
pub(crate) const VICTORY_FAIL_MARKERS: &[&str] = &[
    "panicked at",
    "0x887A0006",
    "ERROR.*device lost",
    "host GPU device removed",
];

#[cfg(test)]
mod tests;
