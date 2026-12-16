// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing, updating and removing builds, and the queue.

use crate::api::Outcome;
use crate::app::jobs::ProjectBuilds;
use crate::app::App;
use crate::app::Kind;
use crate::build::install::may_compile;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::projects::installed::previous_dir;
use crate::projects::Project;
use crate::settings::Saved;
use serde::Deserialize;
use serde_json::Value;

/// Installing, updating and removing builds, and the queue.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum InstallAction {
    /// Install, update or reinstall.
    Install {
        repo: String,
    },
    /// The same job for several projects, one after another (bulk.rs).
    StartBulk {
        kind: crate::app::bulk::BulkKind,
        repos: Vec<String>,
    },
    /// Drops the projects still waiting; after the end, drops the summary.
    StopBulk,
    /// Moves a project waiting in the queue one place up (sooner) or down.
    MoveQueued {
        repo: String,
        up: bool,
    },
    /// Takes a project out of the queue before it starts.
    Unqueue {
        repo: String,
    },
    /// Swap the installed build with the one before the last update.
    Rollback {
        repo: String,
    },
    /// Install a version from the Changes tab's list (versions.rs).
    InstallVersion {
        repo: String,
        version: String,
    },
    Uninstall {
        repo: String,
    },
    /// Deletes the build kept for rollback, if there is one.
    ClearPrevious {
        repo: String,
    },
    /// The branch a git project is built from; `None` goes back to the feed's branch.
    SetProjectBranch {
        repo: String,
        value: Option<String>,
    },
}

impl App {
    pub(super) fn act_install(
        &mut self,
        action: InstallAction,
        ctx: Ctx,
    ) -> Result<Outcome, String> {
        let value = match action {
            InstallAction::Install { repo } => {
                let project = self.project(&repo)?;
                if self
                    .jobs
                    .bulk
                    .as_ref()
                    .is_some_and(|bulk| bulk.holds(&project.repo))
                {
                    // Already waiting (or at work): pressing again changes nothing.
                    return Ok(Outcome::Value(Value::Null));
                }
                if self.should_queue(&project) {
                    install_allowed(&self.settings.saved, &project)?;
                    let kind = if self.installed_on_disk(&project) {
                        crate::app::bulk::BulkKind::Update
                    } else {
                        crate::app::bulk::BulkKind::Install
                    };
                    self.enqueue_build(project.repo, kind);
                } else {
                    self.start_install(project)?;
                }
                Value::Null
            }
            InstallAction::StartBulk { kind, repos } => {
                self.start_bulk(kind, repos)?;
                Value::Null
            }
            InstallAction::StopBulk => {
                self.stop_bulk();
                Value::Null
            }
            InstallAction::MoveQueued { repo, up } => {
                if !self
                    .jobs
                    .bulk
                    .as_mut()
                    .is_some_and(|bulk| bulk.move_waiting(&repo, up))
                {
                    return Err(msg_str!("It is not waiting in the queue.").into());
                }
                Value::Null
            }
            InstallAction::Unqueue { repo } => {
                if !self
                    .jobs
                    .bulk
                    .as_mut()
                    .is_some_and(|bulk| bulk.remove_waiting(&repo))
                {
                    return Err(msg_str!("It is not waiting in the queue.").into());
                }
                Value::Null
            }
            InstallAction::Rollback { repo } => {
                let project = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if crate::build::previous::previous_commit(&previous_dir(&project.repo)).is_none() {
                    return Err(msg_str!(
                        "There is no previous build to restore for this project."
                    )
                    .into());
                }
                self.start(&ctx, project, Kind::Rollback);
                Value::Null
            }
            InstallAction::InstallVersion { repo, version } => {
                self.install_version(&repo, &version)?;
                Value::Null
            }
            InstallAction::Uninstall { repo } => {
                // A program found on this PC is forgotten, never deleted.
                if self.forget_found_program(&repo) {
                    return Ok(Outcome::Value(Value::Null));
                }
                let project = self.project(&repo)?;
                self.start(&ctx, project, Kind::Uninstall);
                Value::Null
            }
            InstallAction::ClearPrevious { repo } => {
                let project = self.project(&repo)?;
                self.clear_folder(&project, "previous")?;
                Value::Null
            }
            InstallAction::SetProjectBranch { repo, value } => {
                let value = value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
                if let Some(branch) = &value {
                    if !crate::core::text::valid_branch(branch) {
                        return Err(msg_str!("That is not a branch name.").into());
                    }
                }
                self.settings.saved.branches.retain(|(saved, _)| {
                    crate::core::text::project_key(saved) != crate::core::text::project_key(&repo)
                });
                if let Some(branch) = value {
                    self.settings.saved.branches.push((repo, branch));
                }
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// Whether Install or Update of `project` waits in the queue instead of starting now (#334):
    /// while a queue runs, or while another project compiles. A project that downloads a
    /// ready-made program compiles nothing, so it starts beside the builds when nothing
    /// else (a game, a warm-up) runs.
    pub(crate) fn should_queue(&self, project: &Project) -> bool {
        if !self.jobs.job.lock().unwrap().state.running && !may_compile(project) {
            return false;
        }
        if self
            .jobs
            .bulk
            .as_ref()
            .is_some_and(crate::app::bulk::Bulk::running)
        {
            return true;
        }
        let key = ProjectBuilds::key(&project.repo);
        self.jobs.builds.0.iter().any(|(other, job)| {
            other != &key && {
                let job = job.lock().unwrap();
                job.state.running
                    && job
                        .state
                        .repo
                        .as_deref()
                        .and_then(|repo| self.project(repo).ok())
                        .is_none_or(|other| may_compile(&other))
            }
        })
    }

    pub(crate) fn start_install(&mut self, project: Project) -> Result<(), String> {
        install_allowed(&self.settings.saved, &project)?;
        if self.jobs.job.lock().unwrap().state.running
            || self
                .jobs
                .builds
                .get(&project.repo)
                .is_some_and(|job| job.lock().unwrap().state.running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let ctx = self.ctx.clone();
        self.start(&ctx, project, Kind::Install);
        Ok(())
    }
}

/// What stops an install or update of `project` whenever it would start: a taken-down project,
/// or add-ons whose patches the update would drop.
pub(crate) fn install_allowed(saved: &Saved, project: &Project) -> Result<(), String> {
    // A taken-down project is not installed or updated again; its installed copy still plays.
    if project.listing.nuked.is_some() {
        return Err(msg!(
            "This project was taken down, so it cannot be installed or updated. An installed copy can still be played."
        ));
    }
    // An update resets the project's code, which would drop an add-on's patches
    // while its switches stayed on. Turn the add-ons off first.
    let on = saved
        .project_launch
        .get(&project_key(&project.repo))
        .map(|launch| launch.addons.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    if !on.is_empty() {
        let addons = on.join(", ");
        return Err(msg!(
            "Turn off {addons} before updating this project: an update resets its code, and the add-on's patches would be lost."
        ));
    }
    Ok(())
}
