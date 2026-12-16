// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The update check of every installed project: at start, then every 15 minutes. Its only
//! caller is the launcher's background loop (the window's `setup`), so one owner decides when.

use crate::app::jobs::AUTO_CHECK_SECS;
use crate::app::App;
use crate::core::notify::Ctx;
use crate::projects::installed::project_installed;
use std::time::Instant;

/// How long after start, in seconds, the first check waits for the project list before it
/// goes ahead with the installed projects it knows.
const FIRST_CHECK_WAIT_SECS: f64 = 10.0;
impl App {
    /// At start and every 15 minutes: every installed project is checked for
    /// a newer version online (no download; `git ls-remote`).
    pub(crate) fn auto_check(&mut self, ctx: &Ctx) {
        let listed = self.library.projects.lock().unwrap().is_some();
        let due = match self.library.last_auto_check {
            None => listed || self.started.elapsed().as_secs_f64() > FIRST_CHECK_WAIT_SECS,
            Some(at) => at.elapsed().as_secs_f64() > AUTO_CHECK_SECS,
        };
        if !due {
            return;
        }
        self.library.last_auto_check = Some(Instant::now());
        for project in self.all_projects() {
            if project.is_git() && project_installed(&project.repo) {
                self.check_repo(ctx, &project);
            }
        }
    }
}
