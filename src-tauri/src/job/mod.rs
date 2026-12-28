// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Layer 2: the background job (download, build, play) as far as every area shares it.
//!
//! - [`JobState`]: what the window shows: whether it runs, its project, stage, progress and log.
//! - [`JobProcess`]: the program it runs now, and how that ends (Stop, the launcher's restart).
//! - [`JobParts`]: how the job's runner reaches both inside the app's own job, which also holds
//!   what the areas keep with it (results, the Play's session, a developer run).
//! - [`process`]: start a program, read its output into the log, wait for it, stop it.
//! - [`progress`]: how far a stage is, read from its tools' output.
//! - [`log`]: the log file a job leaves behind.

pub(crate) mod log;
pub(crate) mod process;
pub(crate) mod progress;

/// The most log lines the job keeps; past it, the oldest thousand go.
const LOG_KEEP: usize = 4000;
/// How many of the oldest log lines go at once when the log is full.
const LOG_DROP: usize = 1000;

/// What the window shows of the job.
#[derive(Default)]
pub(crate) struct JobState {
    pub(crate) running: bool,
    pub(crate) generation: u64,
    /// The project the job works on.
    pub(crate) repo: Option<String>,
    pub(crate) stage: String,
    /// How far the stage is, read from its tools' output (progress.rs).
    pub(crate) progress: progress::Tracker,
    pub(crate) log: Vec<String>,
    pub(crate) omitted_log_lines: usize,
    pub(crate) failed: bool,
    /// A download of the job waits for the connection, or the job ended as it did.
    pub(crate) away: bool,
    /// The connection such a job ended without is back.
    pub(crate) back: bool,
    /// An update that began by itself: it never keeps the player waiting without a connection.
    pub(crate) automatic: bool,
    /// The last job's output, for a finding that is fixed before the next Play.
    pub(crate) last_log: Vec<String>,
}

impl JobState {
    /// Adds a line of a program's output, dropping the oldest when the log is long.
    pub(crate) fn push_output(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > LOG_KEEP {
            self.log.drain(..LOG_DROP);
            self.omitted_log_lines += LOG_DROP;
        }
    }
}

/// The program the job runs now.
#[derive(Default)]
pub(crate) struct JobProcess {
    /// The process running now, while the player may stop it (a warm-up).
    pub(crate) pid: Option<u32>,
    pub(crate) stoppable: bool,
    /// The player pressed Stop.
    pub(crate) stopped: bool,
    /// The launcher closed the game itself (the F1 menu's restart): not the player, not a crash.
    pub(crate) ended_by_launcher: bool,
    /// The program runs through a runner on a Mac (runner.rs), so Stop can end it in its bottle.
    pub(crate) through_runner: bool,
}

/// The parts of the app's job that [`process`] works on.
pub(crate) trait JobParts: Send + 'static {
    fn state(&mut self) -> &mut JobState;
    fn process(&mut self) -> &mut JobProcess;
}
