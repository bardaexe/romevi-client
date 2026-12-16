// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A developer switch that times the launcher's start: with `ROMEVI_STARTUP_TRACE=1` in the
//! environment, each step of the start prints `startup <milliseconds> <step>` to stderr, counted
//! from the first mark. Without it, a mark does nothing.

use std::sync::OnceLock;
use std::time::Instant;

/// The environment variable that turns the marks on.
const SWITCH: &str = "ROMEVI_STARTUP_TRACE";

/// When the first mark was made, if the switch is on.
fn started() -> Option<&'static Instant> {
    static STARTED: OnceLock<Option<Instant>> = OnceLock::new();
    STARTED
        .get_or_init(|| (std::env::var(SWITCH).as_deref() == Ok("1")).then(Instant::now))
        .as_ref()
}

/// Prints how long the start has taken when `step` ends, if the switch is on.
pub(crate) fn mark(step: &str) {
    if let Some(started) = started() {
        eprintln!("startup {} {step}", started.elapsed().as_millis());
    }
}

/// Marks `step` the first time it happens only (the first snapshot, of many).
pub(crate) fn mark_once(step: &'static str, done: &OnceLock<()>) {
    if done.set(()).is_ok() {
        mark(step);
    }
}
