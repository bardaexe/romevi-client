// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the launcher does on each look from the window: the background work that finished, the
//! results jobs left, the bulk queue's next job, the drive search's answer and the file check.

use crate::app::App;
use crate::app::Job;
use crate::core::text::project_key;
use crate::fix::fixers::graphics::merge_switches;
use std::sync::Arc;
use std::sync::Mutex;
impl App {
    /// What background work finished since the last look.
    pub(crate) fn tick(&mut self) {
        #[cfg(feature = "updater")]
        self.services.updater.poll();
        crate::play::runner::apply(&self.settings.saved.mac_runner);
        self.apply_all_job_results();
        self.advance_bulk();
        self.take_found_game();
        self.check_files();
    }

    /// The drive search's answer, once it is in: the game folder it found, or why not.
    fn take_found_game(&mut self) {
        let found = {
            let mut finding = self.gamefiles.finding.lock().unwrap();
            if matches!(*finding, Some(Some(_))) {
                finding.take().flatten()
            } else {
                None
            }
        };
        match found {
            Some(Ok(dir)) => {
                self.settings.saved.game_dir = dir;
                self.gamefiles.files.clear();
                self.gamefiles.find_error = None;
            }
            Some(Err(error)) => self.gamefiles.find_error = Some(error),
            None => {}
        }
    }

    /// What every finished job left for the launcher: an imported or removed project, a
    /// found game folder, changed settings. Before the bulk queue starts its next job, which
    /// would reset the shared one.
    pub(crate) fn apply_all_job_results(&mut self) {
        let builds: Vec<_> = self.jobs.builds.0.values().cloned().collect();
        for job in builds {
            self.apply_job_results(&job);
        }
        self.apply_job_results(&self.jobs.job.clone());
    }

    fn apply_job_results(&mut self, job: &Arc<Mutex<Job>>) {
        let (imported, removed, fixed_dir, adjusted, switches, taken_down) = {
            let mut job = job.lock().unwrap();
            (
                job.take_imported_project(),
                job.take_removed_archive(),
                job.take_fixed_game_dir(),
                job.take_adjusted_graphics(),
                job.take_adjusted_switches(),
                job.take_taken_down(),
            )
        };
        if let Some(repo) = taken_down {
            self.library.taken_down.insert(project_key(&repo));
        }
        if let Some(dir) = fixed_dir {
            self.settings.saved.game_dir = dir;
            self.gamefiles.files.clear();
            self.gamefiles.files_checked = None;
        }
        if let Some((repo, graphics)) = adjusted {
            let launch = self
                .settings
                .saved
                .project_launch
                .entry(project_key(&repo))
                .or_default();
            launch.graphics = Some(graphics);
        }
        if let Some((repo, pairs)) = switches {
            let launch = self
                .settings
                .saved
                .project_launch
                .entry(project_key(&repo))
                .or_default();
            launch.switches = Some(merge_switches(
                launch.switches.as_deref().unwrap_or(""),
                &pairs,
            ));
        }
        if let Some(project) = imported {
            self.settings.saved.selected = Some(project.repo.clone());
            self.settings.saved.custom.insert(0, *project);
        }
        if let Some(repo) = removed {
            self.settings
                .saved
                .custom
                .retain(|project| project.repo != repo);
            if self.settings.saved.selected.as_deref() == Some(&repo) {
                self.settings.saved.selected = None;
            }
        }
    }
}
