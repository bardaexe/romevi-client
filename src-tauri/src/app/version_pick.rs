// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's side of the Changes tab's versions (versions.rs): where a project's versions
//! come from, and Install this version.
//!
//! Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/RunnerManager.cpp
//! (installing a picked version, keeping the one it replaces to go back to).

use crate::app::App;
use crate::build::source::link::is_download;
use crate::core::dirs::target_dir;
use crate::projects::installed::project_installed;

impl App {
    /// Where `repo`'s versions come from; None when it has none to pick (an imported build or
    /// source, a download link, a taken-down project).
    pub(crate) fn versions_source(&self, repo: &str) -> Option<crate::projects::versions::Source> {
        let project = self
            .all_projects()
            .into_iter()
            .find(|project| project.repo == repo)?;
        if !project.is_git()
            || project.is_channel()
            || project.is_source_archive()
            || is_download(&project)
            || project.listing.nuked.is_some()
        {
            return None;
        }
        let from_release = crate::build::release::read(&target_dir(repo)).is_some_and(|release| {
            release.kind != crate::build::release::Kind::Repo
                && release.kind != crate::build::release::Kind::Source
        });
        Some(crate::projects::versions::Source {
            github: project
                .listing
                .mirror
                .is_none()
                .then(|| crate::build::release::github_repo(&project.repo))
                .flatten(),
            branch: project.branch.clone(),
            clone_url: project.clone_url(),
            releases: from_release
                .then(|| crate::build::release::Pc::this(self.hardware().os_build)),
        })
    }

    /// Installs the version `id` from the list last shown for `repo`, through the normal
    /// install: a build keeps the one it replaces for Restore (previous.rs).
    pub(crate) fn install_version(&mut self, repo: &str, id: &str) -> Result<(), String> {
        let project = self.project(repo)?;
        let source = self
            .versions_source(repo)
            .ok_or(msg_str!("This project has no versions to choose from."))?;
        let wanted = crate::projects::versions::Wanted::parse(id)
            .filter(|_| crate::projects::versions::listed(&source, id))
            .ok_or(msg_str!(
                "That version is not in this project's list. Open the list again and pick it there."
            ))?;
        if !project_installed(repo) {
            return Err(msg_str!("Install the project first.").into());
        }
        let running = |app: &App| {
            app.jobs
                .builds
                .get(repo)
                .is_some_and(|job| job.lock().unwrap().state.running)
        };
        // A pin is only set while no install of this project runs: it would change that one's.
        if running(self)
            || self.jobs.job.lock().unwrap().state.running
            || self.should_queue(&project)
            || self.jobs.bulk.as_ref().is_some_and(|bulk| bulk.holds(repo))
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        crate::projects::versions::pin(repo, wanted);
        let started = self.start_install(project);
        let running = running(self);
        if started.is_err() || !running {
            crate::projects::versions::unpin(repo);
        }
        started
    }
}
