// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The update check of every installed project: at start, then every 15 minutes for the projects of
//! others. Its only caller is the launcher's background loop (the window's `setup`), so one owner
//! decides when.
//!
//! ROME VI's own builds (Release, Dev) are looked for at start only, a few times more when that
//! failed, and then updated by themselves, always: there is no setting and no "later" for them. A game that runs is never cut short, and without the portal the
//! installed build plays as ever.

use crate::app::jobs::AUTO_CHECK_SECS;
use crate::app::App;
use crate::app::Kind;
use crate::core::notify::Ctx;
use crate::projects::installed::project_installed;
#[cfg(feature = "updater")]
use crate::selfupdate::{State, Updater, INSTALLS_UPDATES};
use std::time::{Duration, Instant};

/// How long after an update of a ROME VI build began the next try for it may begin: one that
/// failed is not downloaded over and over.
const UPDATE_AGAIN: Duration = Duration::from_secs(30 * 60);
/// How often a newest version of a ROME VI build that could not be read at start is asked for again.
const MOST_AGAIN: u32 = 4;
/// How often the portal is asked for once an update ended without a connection.
const ASK_AGAIN: Duration = Duration::from_secs(60);

/// How long after start, in seconds, the first check waits for the project list before it
/// goes ahead with the installed projects it knows.
const FIRST_CHECK_WAIT_SECS: f64 = 10.0;

impl App {
    /// At start every installed project is checked for a newer version online (no download; `git
    /// ls-remote`), and every 15 minutes the ones [`looked_for`] says.
    pub(crate) fn auto_check(&mut self, ctx: &Ctx) {
        let listed = self.library.projects.lock().unwrap().is_some();
        let due = match self.library.last_auto_check {
            None => listed || self.started.elapsed().as_secs_f64() > FIRST_CHECK_WAIT_SECS,
            Some(at) => at.elapsed().as_secs_f64() > AUTO_CHECK_SECS,
        };
        if !due {
            return;
        }
        if self
            .library
            .last_auto_check
            .replace(Instant::now())
            .is_none()
        {
            self.library.asked_again.clear();
        }
        for project in self.all_projects() {
            if !project.is_git() || !project_installed(&project.repo) {
                continue;
            }
            let state = self.state_of(&project.repo);
            let ours = crate::online::channels::of(&project.repo).is_some();
            let again = self.library.asked_again.get(&project.repo).copied();
            if !looked_for(
                ours,
                again,
                state.is_some_and(|state| state.remote.is_some()),
            ) {
                continue;
            }
            let times = again.map_or(0, |times| times + 1);
            self.library.asked_again.insert(project.repo.clone(), times);
            self.check_repo(ctx, &project);
        }
    }

    #[cfg(feature = "updater")]
    /// Updates the installed ROME VI builds the last check found a newer version of, one after
    /// the other, once nothing runs: no job, no game of the build, no game of another launcher
    /// this one answers. The launcher's own update goes first, as it starts the launcher again.
    pub(crate) fn auto_update(&mut self, ctx: &Ctx) {
        if self.job_running().0
            || launcher_goes_first(&self.services.updater)
            || crate::online::attached::after::playing()
        {
            return;
        }
        let outdated = self.all_projects().into_iter().find(|project| {
            crate::online::channels::of(&project.repo).is_some()
                && (may_try(self.library.auto_updated.get(&project.repo).copied())
                    || self.connection_is_back(&project.repo))
                && self.newer_for(project).is_some()
        });
        let Some(project) = outdated else { return };
        // Asked last, as it looks at every process. The install would end what runs from there.
        let package = crate::build::source::channel::package_folder(&project.repo);
        if package.exists() && crate::platform::programs_running_under(&package) {
            return;
        }
        self.library
            .auto_updated
            .insert(project.repo.clone(), Instant::now());
        self.jobs.automatic = true;
        self.start(ctx, project, Kind::Install);
        // Nothing started: the next job is not this one.
        self.jobs.automatic = false;
    }

    /// Whether an update of `repo` that ended without a connection can go on.
    fn connection_is_back(&self, repo: &str) -> bool {
        let job = self.jobs.builds.get(repo);
        job.is_some_and(|job| job.lock().unwrap().state.back)
    }
}

#[cfg(feature = "updater")]
/// Whether this launcher is about to install its own update. Not one that could not be put in
/// place: the builds go on without it.
fn launcher_goes_first(updater: &Updater) -> bool {
    INSTALLS_UPDATES
        && updater.restart_error.is_none()
        && matches!(
            updater.state,
            State::Available(_) | State::Downloading | State::Downloaded(_)
        )
}

/// Returns once the portal answers again.
pub(crate) fn wait_for_the_portal() {
    loop {
        std::thread::sleep(ASK_AGAIN);
        if crate::online::portal_reach::check().is_ok() {
            return;
        }
    }
}

/// Whether an installed project's newest version is asked for now. `again`: how often it was asked for
/// again since the start, none before the first time; `known`: whether an answer came. A build of ROME
/// VI's own is asked for once, and [`MOST_AGAIN`] times more at most when there was no answer.
fn looked_for(ours: bool, again: Option<u32>, known: bool) -> bool {
    !ours || again.is_none_or(|times| !known && times < MOST_AGAIN)
}

fn may_try(last: Option<Instant>) -> bool {
    last.is_none_or(|last| last.elapsed() >= UPDATE_AGAIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Saved;

    #[test]
    fn our_own_builds_are_looked_for_at_start_only() {
        assert!(looked_for(true, None, false));
        assert!(!looked_for(true, Some(0), true));
        // No answer at start: a few times more, then not until the next start.
        assert!(looked_for(true, Some(0), false));
        assert!(!looked_for(true, Some(MOST_AGAIN), false));
        // Projects of others go on being looked at.
        assert!(looked_for(false, Some(MOST_AGAIN), true));
    }

    #[test]
    fn a_failed_update_is_tried_again_after_a_while() {
        assert!(may_try(None));
        assert!(!may_try(Some(Instant::now())));
        let earlier = Instant::now().checked_sub(UPDATE_AGAIN);
        assert!(earlier.is_none_or(|earlier| may_try(Some(earlier))));
    }

    #[cfg(feature = "updater")]
    #[test]
    fn nothing_starts_without_an_installed_build_or_beside_a_job() {
        let ctx = Ctx::new(|| {});
        let mut app = App::without_background(ctx.clone(), Saved::default());
        app.auto_update(&ctx);
        app.jobs.job.lock().unwrap().state.running = true;
        app.auto_update(&ctx);
        assert_eq!(app.jobs.builds.running(), 0);
        assert!(app.library.auto_updated.is_empty());
    }
}
