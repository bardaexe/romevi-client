// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The update check of every installed project: at start, then every 15 minutes. Its only
//! caller is the launcher's background loop (the window's `setup`), so one owner decides when.

use crate::app::jobs::AUTO_CHECK_SECS;
use crate::app::App;
use crate::core::notify::Ctx;
use crate::projects::installed::project_installed;
use std::time::Instant;
impl App {
    /// At start and every 15 minutes: every installed project is checked for
    /// a newer version online (no download; `git ls-remote`).
    pub(crate) fn auto_check(&mut self, ctx: &Ctx) {
        let listed = self.library.projects.lock().unwrap().is_some();
        let due = match self.library.last_auto_check {
            None => listed || self.started.elapsed().as_secs_f64() > 10.0,
            Some(at) => at.elapsed().as_secs_f64() > AUTO_CHECK_SECS,
        };
        if !due {
            return;
        }
        self.library.last_auto_check = Some(Instant::now());
        for p in self.all_projects() {
            if p.is_git() && project_installed(&p.repo) {
                self.check_repo(ctx, &p);
            }
        }
    }
}
