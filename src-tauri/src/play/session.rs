// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a Play keeps with the job while the game runs: its session (play_stats.rs), the
//! benchmark's observer (telemetry.rs), and what the game was started with, for its record.

use std::process::{Command, ExitStatus};

/// The Play's part of the job. A start after the F1 menu's restart adds to the same session.
#[derive(Default)]
pub(crate) struct PlaySession {
    pub(crate) play_stats: Option<crate::bench::play_stats::History>,
    pub(crate) session: Option<crate::bench::play_stats::Session>,
    /// The build's own output and the launcher's steps of this Play, for the benchmark.
    pub(crate) telemetry: Option<crate::bench::telemetry::Observer>,
    /// The environment and arguments the game's last start was given, for its session record.
    pub(crate) launch_env: Vec<(String, String)>,
    pub(crate) launch_args: Vec<String>,
    /// A build started through its own `play`: the F1 menu's file when the game closed.
    pub(crate) native_menu: Option<String>,
    /// The server the game plays on, while it runs online ([`crate::play::online_play`]).
    pub(crate) online: Option<crate::play::online_play::OnlinePlaying>,
    /// The launcher closes this game to start the next: what that is.
    pub(crate) after_exit: Option<crate::play::online_play::Next>,
    /// The anti-cheat beside it, while the game is on a server or on its way to one.
    pub(crate) guard: crate::play::guard::Seat,
}

impl PlaySession {
    /// The game started: the session begins (`key` is the project's), or a restart adds to it.
    /// True for the session's first start.
    pub(crate) fn begin(&mut self, key: impl FnOnce() -> String) -> bool {
        if let Some(session) = self.session.as_mut() {
            session.restarted();
            false
        } else {
            self.session = self.play_stats.take().map(|history| history.start(key()));
            true
        }
    }

    /// What this start of the game was given, while a session runs.
    pub(crate) fn spawned(&mut self, command: &Command) {
        if self.session.is_none() {
            return;
        }
        if let Some(telemetry) = self.telemetry.as_mut() {
            let set = command.get_envs().filter(|(_, value)| value.is_some());
            telemetry.spawned(crate::bench::telemetry::switch_count(
                set.map(|(name, _)| name),
            ));
        }
        self.launch_env = command
            .get_envs()
            .filter_map(|(key, value)| {
                Some((
                    key.to_string_lossy().into_owned(),
                    value?.to_string_lossy().into_owned(),
                ))
            })
            .collect();
        self.launch_args = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
    }

    /// A line of the game's output, while a session runs.
    pub(crate) fn observe(&mut self, line: &str) {
        if let Some(session) = &self.session {
            session.observe(line);
            if let Some(telemetry) = self.telemetry.as_mut() {
                telemetry.observe(line);
            }
        }
    }

    /// The game's process ended; `by_launcher` when the launcher closed it (the F1 restart).
    pub(crate) fn ended(
        &mut self,
        status: Option<ExitStatus>,
        by_launcher: bool,
        peak: crate::platform::ProcessPeak,
    ) {
        if let Some(session) = self.session.as_mut() {
            session.process_ended(status, by_launcher, peak);
        }
    }

    /// The session's line for the log, while one runs.
    pub(crate) fn summary(&self) -> Option<String> {
        self.session.as_ref().map(|session| session.summary())
    }
}
