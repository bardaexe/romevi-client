// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! App's upkeep: installing the build tools, choosing and moving the install folder, and the
//! automatic update check.

use crate::app::jobs::AUTO_CHECK_SECS;
use crate::app::App;
use crate::app::Job;
use crate::core::dirs::default_workspace;
use crate::core::dirs::has_projects;
use crate::core::dirs::move_dir;
use crate::core::dirs::set_install_dir;
use crate::core::dirs::workspace;
use crate::core::dirs::PROJECT_PARTS;
use crate::core::notify::Ctx;
use crate::fix::fixers::tools::install_missing_tools;
use crate::projects::installed::project_installed;
use crate::tools;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
impl App {
    /// Installs what is missing (winget on Windows, rustup elsewhere), then looks again.
    pub(crate) fn start_tools(&mut self, ctx: &Ctx) {
        if self.builds.running() > 0 {
            return;
        }
        let job = self.job.clone();
        {
            let mut j = job.lock().unwrap();
            if j.state.running {
                return;
            }
            *j = Job {
                state: crate::job::JobState {
                    running: true,
                    stage: if cfg!(windows) {
                        msg_str!("Installing tools (Windows will ask for permission)")
                    } else {
                        msg_str!("Setting up the missing tools")
                    }
                    .into(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = install_missing_tools(&job, &ctx);
            let now = tools::detect();
            let mut j = job.lock().unwrap();
            j.state.running = false;
            match result {
                Ok(()) if now.ready() => {
                    j.state.stage = msg_str!("Tools installed: ready to install projects").into()
                }
                Ok(()) => {
                    j.state.failed = true;
                    j.state.stage = msg!(
                        "Still missing: {tools}. A restart of Windows can help.",
                        tools = now.missing().join(", ")
                    );
                }
                Err(e) => {
                    j.state.failed = true;
                    j.state.stage = msg_str!("Tools not installed (see the log)").into();
                    j.state.log.push(format!("ERROR: {e}"));
                }
            }
            ctx.request_repaint();
        });
    }

    /// A new install folder: asks first if projects are installed in the old one.
    pub(crate) fn choose_install_dir(&mut self, new: PathBuf) {
        let old = workspace();
        if new == old {
            return;
        }
        if has_projects(&old) {
            self.pending_move = Some((old, new));
        } else {
            self.apply_install_dir(&new);
        }
    }

    pub(crate) fn apply_install_dir(&mut self, new: &Path) {
        self.saved.install_dir = if new == default_workspace() {
            String::new()
        } else {
            new.display().to_string()
        };
        set_install_dir(&self.saved.install_dir);
        // What is installed where is looked at again.
        self.repos.lock().unwrap().clear();
        self.last_auto_check = None;
    }

    /// Moves every installed project from `old` to `new`, then uses `new`.
    pub(crate) fn start_move(&mut self, ctx: &Ctx, old: PathBuf, new: PathBuf) {
        if self.builds.running() > 0 {
            return;
        }
        let job = self.job.clone();
        {
            let mut j = job.lock().unwrap();
            if j.state.running {
                return;
            }
            *j = Job {
                state: crate::job::JobState {
                    running: true,
                    stage: msg_str!("Moving installed projects").into(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        let (ctx, repos) = (ctx.clone(), self.repos.clone());
        std::thread::spawn(move || {
            let log = |line: String| {
                job.lock().unwrap().state.log.push(line);
                ctx.request_repaint();
            };
            let mut result = Ok(());
            for part in PROJECT_PARTS {
                log(format!("moving {}", old.join(part).display()));
                if let Err(e) = move_dir(&old.join(part), &new.join(part), &log) {
                    result = Err(format!("could not move {}: {e}", old.join(part).display()));
                    break;
                }
            }
            let mut j = job.lock().unwrap();
            j.state.running = false;
            match result {
                Ok(()) => j.state.stage = msg_str!("Moved: projects are in the new folder").into(),
                Err(e) => {
                    j.state.failed = true;
                    j.state.stage = msg_str!("Failed").into();
                    j.state.log.push(format!("ERROR: {e}"));
                }
            }
            repos.lock().unwrap().clear();
            ctx.request_repaint();
        });
    }

    /// At start and every 15 minutes: every installed project is checked for
    /// a newer version online (no download; `git ls-remote`).
    pub(crate) fn auto_check(&mut self, ctx: &Ctx) {
        let listed = self.projects.lock().unwrap().is_some();
        let due = match self.last_auto_check {
            None => listed || self.started.elapsed().as_secs_f64() > 10.0,
            Some(at) => at.elapsed().as_secs_f64() > AUTO_CHECK_SECS,
        };
        if !due {
            return;
        }
        self.last_auto_check = Some(Instant::now());
        for p in self.all_projects() {
            if p.is_git() && project_installed(&p.repo) {
                self.check_repo(ctx, &p);
            }
        }
    }
}
