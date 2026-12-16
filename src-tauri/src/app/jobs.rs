// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The jobs the launcher runs: their kinds, one at a time per install folder.

use crate::app::Job;
use crate::core::text::slug;
use crate::saves;
use std::sync::Arc;
use std::sync::Mutex;
#[derive(Default)]
pub(crate) struct ProjectBuilds(pub(crate) std::collections::BTreeMap<String, Arc<Mutex<Job>>>);

impl ProjectBuilds {
    pub(crate) fn key(repo: &str) -> String {
        // Use the install folder identity, including Windows' case insensitivity.
        slug(repo).to_ascii_lowercase()
    }

    pub(crate) fn get(&self, repo: &str) -> Option<&Arc<Mutex<Job>>> {
        self.0.get(&Self::key(repo))
    }

    pub(crate) fn start(&mut self, repo: &str, generation: u64) -> Option<Arc<Mutex<Job>>> {
        if self
            .get(repo)
            .is_some_and(|job| job.lock().unwrap().state.running)
        {
            return None;
        }
        let job = Arc::new(Mutex::new(Job {
            state: crate::job::JobState {
                running: true,
                generation,
                repo: Some(repo.to_owned()),
                ..Default::default()
            },
            ..Job::default()
        }));
        self.0.insert(Self::key(repo), job.clone());
        Some(job)
    }

    pub(crate) fn running(&self) -> usize {
        self.0
            .values()
            .filter(|job| job.lock().unwrap().state.running)
            .count()
    }
}

/// How often installed projects are checked for updates: every 15 minutes.
pub(crate) const AUTO_CHECK_SECS: f64 = 15.0 * 60.0;

/// What the background job does.
#[derive(Clone, PartialEq)]
pub(crate) enum Kind {
    Install,
    Play(saves::LaunchSave),
    Uninstall,
    /// Shaders into the cache ahead of time, without playing.
    Warm,
    /// A ROME VI build's shaders prepared by its package (`bin\prepare-shaders.ps1`).
    PrepareShaders,
    /// A ROME VI build's runtimes (`bin\runtimes.json`) repaired: the required ones, or the one
    /// component named (an optional one is installed).
    Runtimes(Option<String>),
    /// Known problems: fix and verify them without playing.
    Fix,
    /// The player's "Clear shader cache" (opt-in), through the same fix step as Fix.
    ClearCache,
    /// Swap the installed build with the previous one (previous.rs).
    Rollback,
    /// Developer mode's "Run in console": one start the way Play does it, with no session
    /// record, its output kept live in a file and its command saved as a script (dev_run.rs).
    DevRun,
    /// Developer mode's test harness (harness.rs): a developer run watched by a scenario, which
    /// stops it and writes a verdict.
    Harness(Box<crate::dev::harness::Scenario>),
    /// Open the project's own launcher, fetching it from the release first (own_launcher.rs).
    OwnLauncher,
    /// Set the NVIDIA driver's shader heap for a launch profile's program (larp's
    /// `nv-profile`), as administrator.
    ShaderHeap,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_builds_reserve_each_install_folder_and_keep_separate_logs() {
        let mut builds = ProjectBuilds::default();
        let first = builds.start("owner/example", 1).unwrap();
        let second = builds.start("owner/other", 2).unwrap();
        assert!(builds.start("Owner/EXAMPLE", 3).is_none());
        first.lock().unwrap().state.log.push("first".into());
        second.lock().unwrap().state.log.push("second".into());
        assert_eq!(builds.running(), 2);
        assert_eq!(
            builds
                .get("owner/example")
                .unwrap()
                .lock()
                .unwrap()
                .state
                .log,
            ["first"]
        );
        assert_eq!(
            builds.get("owner/other").unwrap().lock().unwrap().state.log,
            ["second"]
        );
        first.lock().unwrap().state.running = false;
        assert_eq!(builds.running(), 1);
        assert!(builds.start("owner/example", 3).is_some());
    }
}
