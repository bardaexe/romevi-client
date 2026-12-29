// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The same job for several projects, one after another: install, update, warm up shaders
//! or uninstall. A project that cannot be done is noted and the next one goes on; Stop on a
//! project's job, or on the queue itself, drops the ones still waiting.
//!
//! It is also the queue of builds (#334): Install or Update pressed while another project
//! builds joins it instead of building beside it, and the player can move a waiting project
//! up or down or take it out.

use crate::api::actions::InstallAction;
use crate::api::actions::PlayAction;
use crate::api::Action;
use crate::app::jobs::ProjectBuilds;
use crate::app::App;
use crate::app::Job;
use crate::core::text::project_key;
use crate::projects::Project;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BulkKind {
    Install,
    Update,
    Warm,
    Uninstall,
}

impl BulkKind {
    /// Installs and updates run as the project's own build job; the others share the
    /// launcher's one job, which the next project's start resets.
    fn shares_job(self) -> bool {
        matches!(self, BulkKind::Warm | BulkKind::Uninstall)
    }
}

/// How a project's job ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Done,
    Failed,
    Stopped,
}

/// A project in the queue and what it waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Queued {
    pub(crate) repo: String,
    pub(crate) kind: BulkKind,
    /// Install or Update pressed on its own while another build ran: started as that press,
    /// with only its own checks (a reinstall has no update, a source ZIP is not a Git repo).
    pub(crate) pressed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) repo: String,
    /// Why it was not started; none when its job failed (the log says why).
    pub(crate) reason: Option<String>,
}

pub(crate) struct Bulk {
    pub(crate) kind: BulkKind,
    pub(crate) total: usize,
    pub(crate) done: usize,
    pub(crate) waiting: VecDeque<Queued>,
    /// The project at work and its job's generation.
    pub(crate) current: Option<(Queued, u64)>,
    pub(crate) failed: Vec<Failure>,
}

impl Bulk {
    /// None when no project is left once repeated ones are dropped.
    fn new(kind: BulkKind, repos: Vec<String>) -> Option<Bulk> {
        let mut waiting: VecDeque<Queued> = VecDeque::new();
        for repo in repos {
            if !waiting
                .iter()
                .any(|other| project_key(&other.repo) == project_key(&repo))
            {
                waiting.push_back(Queued {
                    repo,
                    kind,
                    pressed: false,
                });
            }
        }
        (!waiting.is_empty()).then(|| Bulk {
            kind,
            total: waiting.len(),
            done: 0,
            waiting,
            current: None,
            failed: Vec::new(),
        })
    }

    pub(crate) fn running(&self) -> bool {
        self.current.is_some() || !self.waiting.is_empty()
    }

    /// What the queue is doing now: the kind of the project at work, else the queue's own.
    pub(crate) fn kind_now(&self) -> BulkKind {
        self.current
            .as_ref()
            .map_or(self.kind, |(item, _)| item.kind)
    }

    /// Whether `repo` is at work or waiting.
    pub(crate) fn holds(&self, repo: &str) -> bool {
        let key = project_key(repo);
        self.current
            .iter()
            .map(|(item, _)| item)
            .chain(&self.waiting)
            .any(|item| project_key(&item.repo) == key)
    }

    fn waiting_index(&self, repo: &str) -> Option<usize> {
        let key = project_key(repo);
        self.waiting
            .iter()
            .position(|item| project_key(&item.repo) == key)
    }

    /// Moves a waiting project one place up (sooner) or down. False when it is not waiting.
    pub(crate) fn move_waiting(&mut self, repo: &str, up: bool) -> bool {
        let Some(at) = self.waiting_index(repo) else {
            return false;
        };
        let to = if up { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(to) = to.filter(|to| *to < self.waiting.len()) {
            self.waiting.swap(at, to);
        }
        true
    }

    /// Takes a waiting project out of the queue: it no longer counts. False when it is not waiting.
    pub(crate) fn remove_waiting(&mut self, repo: &str) -> bool {
        let Some(at) = self.waiting_index(repo) else {
            return false;
        };
        self.waiting.remove(at);
        self.total -= 1;
        true
    }

    fn record(&mut self, outcome: Outcome) {
        let Some((Queued { repo, .. }, _)) = self.current.take() else {
            return;
        };
        match outcome {
            Outcome::Done => self.done += 1,
            Outcome::Failed => self.failed.push(Failure { repo, reason: None }),
            Outcome::Stopped => self.waiting.clear(),
        }
    }
}

impl App {
    /// A listed project not yet trusted on this PC: asked about before its first install.
    /// Added projects went through the import warning, and ROME VI's own channels never are.
    fn needs_trust(&self, project: &Project) -> bool {
        !project.custom
            && !project.is_channel()
            && !self.settings.saved.trusted.contains(&project.repo)
    }

    pub(crate) fn start_bulk(&mut self, kind: BulkKind, repos: Vec<String>) -> Result<(), String> {
        for repo in &repos {
            self.project(repo)?;
        }
        if let Some(bulk) = self.jobs.bulk.as_mut().filter(|bulk| bulk.running()) {
            // Installs and updates join a queue of builds (Update all while one builds, #334).
            if kind.shares_job() || bulk.kind_now().shares_job() || bulk.kind.shares_job() {
                return Err(msg_str!("Wait for the current job to finish.").into());
            }
            let Some(more) = Bulk::new(kind, repos) else {
                return Err(msg_str!("No project was chosen.").into());
            };
            for item in more.waiting {
                if !bulk.holds(&item.repo) {
                    bulk.waiting.push_back(item);
                    bulk.total += 1;
                }
            }
            self.advance_bulk();
            return Ok(());
        }
        self.jobs.bulk = Some(Bulk::new(kind, repos).ok_or(msg_str!("No project was chosen."))?);
        self.advance_bulk();
        Ok(())
    }

    /// Drops the projects still waiting; a finished queue's summary goes away.
    pub(crate) fn stop_bulk(&mut self) {
        match &mut self.jobs.bulk {
            Some(bulk) if bulk.running() => bulk.waiting.clear(),
            _ => self.jobs.bulk = None,
        }
    }

    /// Install or Update pressed while another project builds: `repo` waits at the end of
    /// the queue (a new one when none runs), and starts once the builds before it are done.
    pub(crate) fn enqueue_build(&mut self, repo: String, kind: BulkKind) {
        let item = Queued {
            repo,
            kind,
            pressed: true,
        };
        match &mut self.jobs.bulk {
            Some(bulk) if bulk.running() => {
                if !bulk.holds(&item.repo) {
                    bulk.waiting.push_back(item);
                    bulk.total += 1;
                }
            }
            _ => {
                self.jobs.bulk = Some(Bulk {
                    kind,
                    total: 1,
                    done: 0,
                    waiting: VecDeque::from([item]),
                    current: None,
                    failed: Vec::new(),
                });
            }
        }
        self.advance_bulk();
    }

    /// Notes a project that ended and starts the next one, once nothing else runs.
    /// Called from the snapshot, and from a timer so the queue goes on while a minimised
    /// window asks for none.
    pub(crate) fn advance_bulk(&mut self) {
        if self.jobs.bulk.is_none() {
            return;
        }
        // What the jobs that ended left (an uninstalled ZIP build to drop from the list,
        // say) is taken before the next start resets the shared job.
        self.apply_all_job_results();
        if let Some((item, generation)) = self
            .jobs
            .bulk
            .as_ref()
            .and_then(|bulk| bulk.current.clone())
        {
            let Some(outcome) = self.bulk_outcome(item.kind, &item.repo, generation) else {
                return;
            };
            if let Some(bulk) = &mut self.jobs.bulk {
                bulk.record(outcome);
            }
        }
        while !self.job_running().0 {
            let Some(item) = self
                .jobs
                .bulk
                .as_mut()
                .and_then(|bulk| bulk.waiting.pop_front())
            else {
                return;
            };
            if item.kind.shares_job() {
                self.keep_failed_shared_job();
            }
            let before = self.jobs.next_generation;
            let started = self.start_bulk_item(&item);
            let generation = self.jobs.next_generation;
            let Some(bulk) = &mut self.jobs.bulk else {
                return;
            };
            match started {
                Ok(()) if generation != before => {
                    bulk.current = Some((item, generation));
                    self.ctx.request_repaint();
                    return;
                }
                started => bulk.failed.push(Failure {
                    repo: item.repo,
                    reason: started.err(),
                }),
            }
        }
    }

    /// A failed warm-up or uninstall keeps its log as its project's last job, so its
    /// Activity tab and log export still show why after the next project resets the
    /// shared job.
    fn keep_failed_shared_job(&mut self) {
        let kept = {
            let job = self.jobs.job.lock().unwrap();
            let Some(repo) = job
                .state
                .repo
                .clone()
                .filter(|_| job.state.failed && !job.state.running)
            else {
                return;
            };
            if self
                .jobs
                .builds
                .get(&repo)
                .is_some_and(|build| build.lock().unwrap().state.running)
            {
                return;
            }
            (
                repo.clone(),
                Job {
                    state: crate::job::JobState {
                        generation: job.state.generation,
                        repo: Some(repo),
                        stage: job.state.stage.clone(),
                        log: job.state.log.clone(),
                        omitted_log_lines: job.state.omitted_log_lines,
                        failed: true,
                        ..Default::default()
                    },
                    process: crate::job::JobProcess {
                        stopped: job.process.stopped,
                        ..Default::default()
                    },
                    ..Job::default()
                },
            )
        };
        let (repo, job) = kept;
        self.jobs
            .builds
            .0
            .insert(ProjectBuilds::key(&repo), Arc::new(Mutex::new(job)));
    }

    /// None while the job still runs.
    fn bulk_outcome(&self, kind: BulkKind, repo: &str, generation: u64) -> Option<Outcome> {
        let job = if kind.shares_job() {
            &self.jobs.job
        } else {
            self.jobs.builds.get(repo)?
        };
        let job = job.lock().unwrap();
        if job.state.generation != generation {
            // Another job took its place: how it ended is no longer known.
            return Some(Outcome::Failed);
        }
        if job.state.running {
            return None;
        }
        Some(match (job.process.stopped, job.state.failed) {
            (true, _) => Outcome::Stopped,
            (_, true) => Outcome::Failed,
            _ => Outcome::Done,
        })
    }

    /// The single project's own action, with its own checks.
    fn start_bulk_item(&mut self, item: &Queued) -> Result<(), String> {
        let (kind, repo) = (item.kind, item.repo.as_str());
        let project = self.project(repo)?;
        if item.pressed {
            return self.start_install(project);
        }
        let installed = self.installed_on_disk(&project) && project.local_exe.is_none();
        let action = match kind {
            BulkKind::Install if self.installed_on_disk(&project) => {
                return Err(msg_str!("It is already installed.").into());
            }
            BulkKind::Install if !project.is_git() => {
                return Err(msg_str!("It is not installed by ROME VI.").into());
            }
            // Asked once per project before its first install (the confirmation lists them);
            // ROME VI's own channels never are.
            BulkKind::Install if self.needs_trust(&project) => {
                return Err(msg_str!("It was not marked as trusted.").into());
            }
            BulkKind::Install => return self.start_install(project),
            _ if !installed => {
                return Err(msg_str!("It is not installed by ROME VI.").into());
            }
            BulkKind::Update if self.update_for(&project).is_none() => {
                return Err(msg_str!("There is no update for it.").into());
            }
            BulkKind::Update => return self.start_install(project),
            BulkKind::Warm if project.runs_standalone() => {
                return Err(msg_str!("It has no shaders to warm up.").into());
            }
            BulkKind::Warm if !self.files_ok() => {
                return Err(msg_str!("Choose the folder with your game files first.").into());
            }
            BulkKind::Warm => Action::Play(PlayAction::Warm { repo: project.repo }),
            BulkKind::Uninstall => Action::Install(InstallAction::Uninstall { repo: project.repo }),
        };
        self.act(action).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::notify::Ctx;
    #[cfg(test)]
    use crate::projects::model::test_project;
    use crate::settings::Saved;

    fn bulk(repos: &[&str]) -> Bulk {
        Bulk::new(
            BulkKind::Update,
            repos.iter().map(|r| r.to_string()).collect(),
        )
        .unwrap()
    }

    fn take(bulk: &mut Bulk, outcome: Outcome) {
        let item = bulk.waiting.pop_front().unwrap();
        bulk.current = Some((item, 1));
        assert!(bulk.running());
        bulk.record(outcome);
    }

    #[test]
    fn repeated_projects_are_queued_once() {
        let queue = bulk(&["a/One", "b/two", "A/one"]);
        assert_eq!((queue.total, queue.waiting.len()), (2, 2));
        assert!(Bulk::new(BulkKind::Warm, Vec::new()).is_none());
    }

    #[test]
    fn a_failure_does_not_stop_the_others() {
        let mut queue = bulk(&["a/a", "b/b", "c/c"]);
        take(&mut queue, Outcome::Done);
        take(&mut queue, Outcome::Failed);
        take(&mut queue, Outcome::Done);
        assert!(!queue.running());
        assert_eq!(queue.done, 2);
        assert_eq!(queue.failed.len(), 1);
        assert_eq!(queue.failed[0].repo, "b/b");
    }

    #[test]
    fn stopping_one_drops_the_rest() {
        let mut queue = bulk(&["a/a", "b/b", "c/c"]);
        take(&mut queue, Outcome::Done);
        take(&mut queue, Outcome::Stopped);
        assert!(!queue.running());
        assert_eq!((queue.done, queue.failed.len(), queue.total), (1, 0, 3));
    }

    fn app() -> App {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        app.settings.saved.custom = ["x/one", "x/two"]
            .into_iter()
            .map(|repo| Project {
                repo: format!("romevi-bulk-test-{}/{repo}", std::process::id()),
                ..test_project()
            })
            .collect();
        // The library lists only what its list holds (the channels): the test projects go there.
        *app.library.projects.lock().unwrap() = Some(Ok(app.settings.saved.custom.clone()));
        app
    }

    #[test]
    fn projects_that_cannot_be_done_are_noted_and_nothing_starts() {
        let mut app = app();
        let repos: Vec<String> = app
            .settings
            .saved
            .custom
            .iter()
            .map(|p| p.repo.clone())
            .collect();
        assert!(app
            .start_bulk(BulkKind::Uninstall, vec!["no/such".into()])
            .is_err());
        assert!(app.start_bulk(BulkKind::Uninstall, Vec::new()).is_err());
        // Nothing is installed, so nothing may run: no uninstall, no build.
        for kind in [BulkKind::Uninstall, BulkKind::Update, BulkKind::Warm] {
            app.start_bulk(kind, repos.clone()).unwrap();
            let bulk = app.jobs.bulk.as_ref().unwrap();
            assert!(!bulk.running());
            assert_eq!((bulk.done, bulk.failed.len()), (0, 2));
            assert!(bulk.failed.iter().all(|f| f.reason.is_some()));
        }
        assert_eq!(app.jobs.next_generation, 0);
        app.stop_bulk();
        assert!(app.jobs.bulk.is_none());
    }

    #[test]
    fn an_untrusted_listed_project_is_not_installed() {
        let mut app = app();
        let listed = Project {
            custom: false,
            ..app.settings.saved.custom.remove(0)
        };
        *app.library.projects.lock().unwrap() = Some(Ok(vec![listed.clone()]));
        app.start_bulk(BulkKind::Install, vec![listed.repo.clone()])
            .unwrap();
        let bulk = app.jobs.bulk.as_ref().unwrap();
        assert_eq!(bulk.failed.len(), 1);
        assert_eq!(
            bulk.failed[0].reason.as_deref(),
            Some(msg_str!("It was not marked as trusted."))
        );
        assert_eq!(app.jobs.next_generation, 0);
    }

    #[test]
    fn a_channel_needs_no_trust() {
        let app = app();
        let listed = Project {
            custom: false,
            ..test_project()
        };
        assert!(app.needs_trust(&listed));
        let channel = Project {
            repo: "romevi://dev".into(),
            ..listed
        };
        assert!(!app.needs_trust(&channel));
    }

    #[test]
    fn the_queue_waits_for_the_running_job() {
        let mut app = app();
        let repos: Vec<String> = app
            .settings
            .saved
            .custom
            .iter()
            .map(|p| p.repo.clone())
            .collect();
        app.jobs.job.lock().unwrap().state.running = true;
        app.start_bulk(BulkKind::Uninstall, repos.clone()).unwrap();
        assert_eq!(app.jobs.bulk.as_ref().unwrap().waiting.len(), 2);
        assert!(app.start_bulk(BulkKind::Uninstall, repos).is_err());
        // Cancelled while waiting: nothing is left to run when the other job ends.
        app.stop_bulk();
        app.jobs.job.lock().unwrap().state.running = false;
        app.advance_bulk();
        let bulk = app.jobs.bulk.as_ref().unwrap();
        assert!(!bulk.running());
        assert!(bulk.failed.is_empty());
    }

    #[test]
    fn waiting_projects_move_and_leave_the_queue() {
        let mut queue = bulk(&["a/a", "b/b", "c/c"]);
        assert!(queue.move_waiting("C/c", true));
        assert!(queue.move_waiting("a/a", true), "the first stays first");
        let order = |queue: &Bulk| {
            queue
                .waiting
                .iter()
                .map(|i| i.repo.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&queue), ["a/a", "c/c", "b/b"]);
        assert!(queue.move_waiting("a/a", false));
        assert_eq!(order(&queue), ["c/c", "a/a", "b/b"]);
        assert!(queue.remove_waiting("a/a"));
        assert_eq!(
            (order(&queue), queue.total),
            (vec!["c/c".to_owned(), "b/b".to_owned()], 2)
        );
        assert!(!queue.remove_waiting("a/a"));
        assert!(!queue.move_waiting("x/x", true));
        take(&mut queue, Outcome::Done);
        // The project at work is not waiting: it cannot be moved or taken out.
        queue.current = Some((queue.waiting.pop_front().unwrap(), 2));
        assert!(queue.holds("b/b"));
        assert!(!queue.remove_waiting("b/b"));
    }

    #[cfg(feature = "updater")]
    #[test]
    fn installs_pressed_while_one_builds_join_one_queue() {
        let mut app = app();
        let repos: Vec<String> = app
            .settings
            .saved
            .custom
            .iter()
            .map(|p| p.repo.clone())
            .collect();
        // Another project builds: the pressed ones wait, in the order pressed, once each.
        let other = app.jobs.builds.start("x/building", 1).unwrap();
        assert!(app.should_queue(&app.project(&repos[0]).unwrap()));
        app.act(Action::Install(InstallAction::Install {
            repo: repos[0].clone(),
        }))
        .unwrap();
        app.act(Action::Install(InstallAction::Install {
            repo: repos[1].clone(),
        }))
        .unwrap();
        app.act(Action::Install(InstallAction::Install {
            repo: repos[0].clone(),
        }))
        .unwrap();
        let bulk = app.jobs.bulk.as_ref().unwrap();
        assert_eq!(bulk.total, 2);
        assert!(bulk
            .waiting
            .iter()
            .all(|item| item.pressed && item.kind == BulkKind::Install));
        assert_eq!(bulk.waiting[0].repo, repos[0]);
        assert_eq!(
            app.jobs.next_generation, 0,
            "nothing starts beside the build"
        );
        // Update all while the queue runs joins it; a project already in it is not added twice.
        app.start_bulk(BulkKind::Update, vec![repos[1].clone()])
            .unwrap();
        assert_eq!(app.jobs.bulk.as_ref().unwrap().total, 2);
        app.act(Action::Install(InstallAction::MoveQueued {
            repo: repos[1].clone(),
            up: true,
        }))
        .unwrap();
        assert_eq!(app.jobs.bulk.as_ref().unwrap().waiting[0].repo, repos[1]);
        app.act(Action::Install(InstallAction::Unqueue {
            repo: repos[1].clone(),
        }))
        .unwrap();
        assert!(app
            .act(Action::Install(InstallAction::Unqueue {
                repo: repos[1].clone()
            }))
            .is_err());
        assert_eq!(app.jobs.bulk.as_ref().unwrap().total, 1);
        // A warm-up cannot join a queue of builds.
        assert!(app
            .start_bulk(BulkKind::Warm, vec![repos[0].clone()])
            .is_err());
        // Nothing started while the other build runs.
        app.advance_bulk();
        assert_eq!(app.jobs.next_generation, 0);
        other.lock().unwrap().state.running = false;
    }

    #[test]
    fn a_failed_shared_job_keeps_its_log_for_its_project() {
        let mut app = app();
        let repo = app.settings.saved.custom[0].repo.clone();
        {
            let mut job = app.jobs.job.lock().unwrap();
            job.state.repo = Some(repo.clone());
            job.state.failed = true;
            job.state.log = vec!["ERROR: the warm-up failed".into()];
        }
        app.keep_failed_shared_job();
        // Its next start would reset the shared job; the project's own log stays.
        *app.jobs.job.lock().unwrap() = Job::default();
        assert_eq!(
            app.project_log_from(Some(&repo), 0).lines,
            ["ERROR: the warm-up failed"]
        );
        // A job that did not fail is not kept.
        let other = app.settings.saved.custom[1].repo.clone();
        app.jobs.job.lock().unwrap().state.repo = Some(other.clone());
        app.keep_failed_shared_job();
        assert!(app.jobs.builds.get(&other).is_none());
    }

    #[test]
    fn results_of_an_ended_job_are_taken_before_the_next_start() {
        let mut app = app();
        let gone = app.settings.saved.custom[1].repo.clone();
        app.jobs.bulk = Bulk::new(
            BulkKind::Uninstall,
            vec![app.settings.saved.custom[0].repo.clone()],
        );
        // A minimised window asks for no snapshot: the timer's call still drops the build.
        app.jobs
            .job
            .lock()
            .unwrap()
            .set_removed_archive(Some(gone.clone()));
        app.advance_bulk();
        assert!(app.settings.saved.custom.iter().all(|p| p.repo != gone));
    }
}
