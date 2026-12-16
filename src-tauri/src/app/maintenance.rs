// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! App's upkeep: installing the build tools, choosing and moving the install folder, and the
//! automatic update check.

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
use std::path::Path;
use std::path::PathBuf;
impl App {
    /// Installs what is missing (winget on Windows, rustup elsewhere), then looks again.
    pub(crate) fn start_tools(&mut self, ctx: &Ctx) {
        if self.jobs.builds.running() > 0 {
            return;
        }
        let job = self.jobs.job.clone();
        {
            let mut locked = job.lock().unwrap();
            if locked.state.running {
                return;
            }
            *locked = Job {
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
            let now = crate::build::tools::detect();
            let mut locked = job.lock().unwrap();
            locked.state.running = false;
            match result {
                Ok(()) if now.ready() => {
                    locked.state.stage =
                        msg_str!("Tools installed: ready to install projects").into()
                }
                Ok(()) => {
                    locked.state.failed = true;
                    locked.state.stage = msg!(
                        "Still missing: {tools}. A restart of Windows can help.",
                        tools = now.missing().join(", ")
                    );
                }
                Err(error) => {
                    locked.state.failed = true;
                    locked.state.stage = msg_str!("Tools not installed (see the log)").into();
                    locked.state.log.push(format!("ERROR: {error}"));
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
            self.settings.pending_move = Some((old, new));
        } else {
            self.apply_install_dir(&new);
        }
    }

    pub(crate) fn apply_install_dir(&mut self, new: &Path) {
        self.settings.saved.install_dir = if new == default_workspace() {
            String::new()
        } else {
            new.display().to_string()
        };
        set_install_dir(&self.settings.saved.install_dir);
        // What is installed where is looked at again.
        self.library.repos.lock().unwrap().clear();
        self.library.last_auto_check = None;
    }

    /// Moves every installed project from `old` to `new`, then uses `new`.
    pub(crate) fn start_move(&mut self, ctx: &Ctx, old: PathBuf, new: PathBuf) {
        if self.jobs.builds.running() > 0 {
            return;
        }
        let job = self.jobs.job.clone();
        {
            let mut locked = job.lock().unwrap();
            if locked.state.running {
                return;
            }
            *locked = Job {
                state: crate::job::JobState {
                    running: true,
                    stage: msg_str!("Moving installed projects").into(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        let (ctx, repos) = (ctx.clone(), self.library.repos.clone());
        std::thread::spawn(move || {
            let log = |line: String| {
                job.lock().unwrap().state.log.push(line);
                ctx.request_repaint();
            };
            let mut result = Ok(());
            for part in PROJECT_PARTS {
                log(format!("moving {}", old.join(part).display()));
                if let Err(error) = move_dir(&old.join(part), &new.join(part), &log) {
                    result = Err(format!(
                        "could not move {}: {error}",
                        old.join(part).display()
                    ));
                    break;
                }
            }
            let mut locked = job.lock().unwrap();
            locked.state.running = false;
            match result {
                Ok(()) => {
                    locked.state.stage = msg_str!("Moved: projects are in the new folder").into()
                }
                Err(error) => {
                    locked.state.failed = true;
                    locked.state.stage = msg_str!("Failed").into();
                    locked.state.log.push(format!("ERROR: {error}"));
                }
            }
            repos.lock().unwrap().clear();
            ctx.request_repaint();
        });
    }
}
