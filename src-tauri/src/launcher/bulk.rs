//! The same job for several projects, one after another: install, update, warm up shaders
//! or uninstall. A project that cannot be done is noted and the next one goes on; Stop on a
//! project's job, or on the queue itself, drops the ones still waiting.

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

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
    pub(crate) waiting: VecDeque<String>,
    /// The project at work and its job's generation.
    pub(crate) current: Option<(String, u64)>,
    pub(crate) failed: Vec<Failure>,
}

impl Bulk {
    /// None when no project is left once repeated ones are dropped.
    fn new(kind: BulkKind, repos: Vec<String>) -> Option<Bulk> {
        let mut waiting: VecDeque<String> = VecDeque::new();
        for repo in repos {
            if !waiting
                .iter()
                .any(|other| project_key(other) == project_key(&repo))
            {
                waiting.push_back(repo);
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

    fn record(&mut self, outcome: Outcome) {
        let Some((repo, _)) = self.current.take() else {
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
    pub(crate) fn start_bulk(&mut self, kind: BulkKind, repos: Vec<String>) -> Result<(), String> {
        if self.bulk.as_ref().is_some_and(Bulk::running) {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        for repo in &repos {
            self.project(repo)?;
        }
        self.bulk = Some(Bulk::new(kind, repos).ok_or(msg_str!("No project was chosen."))?);
        self.advance_bulk();
        Ok(())
    }

    /// Drops the projects still waiting; a finished queue's summary goes away.
    pub(crate) fn stop_bulk(&mut self) {
        match &mut self.bulk {
            Some(bulk) if bulk.running() => bulk.waiting.clear(),
            _ => self.bulk = None,
        }
    }

    /// Notes a project that ended and starts the next one, once nothing else runs.
    /// Called from the snapshot, and from a timer so the queue goes on while a minimised
    /// window asks for none.
    pub(crate) fn advance_bulk(&mut self) {
        let Some(kind) = self.bulk.as_ref().map(|bulk| bulk.kind) else {
            return;
        };
        // What the jobs that ended left (an uninstalled ZIP build to drop from the list,
        // say) is taken before the next start resets the shared job.
        self.apply_all_job_results();
        if let Some((repo, generation)) = self.bulk.as_ref().and_then(|bulk| bulk.current.clone()) {
            let Some(outcome) = self.bulk_outcome(kind, &repo, generation) else {
                return;
            };
            if let Some(bulk) = &mut self.bulk {
                bulk.record(outcome);
            }
        }
        while !self.job_running().0 {
            let Some(repo) = self.bulk.as_mut().and_then(|bulk| bulk.waiting.pop_front()) else {
                return;
            };
            if kind.shares_job() {
                self.keep_failed_shared_job();
            }
            let before = self.next_generation;
            let started = self.start_bulk_item(kind, &repo);
            let generation = self.next_generation;
            let Some(bulk) = &mut self.bulk else {
                return;
            };
            match started {
                Ok(()) if generation != before => {
                    bulk.current = Some((repo, generation));
                    self.ctx.request_repaint();
                    return;
                }
                started => bulk.failed.push(Failure {
                    repo,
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
            let job = self.job.lock().unwrap();
            let Some(repo) = job.repo.clone().filter(|_| job.failed && !job.running) else {
                return;
            };
            if self
                .builds
                .get(&repo)
                .is_some_and(|build| build.lock().unwrap().running)
            {
                return;
            }
            (
                repo.clone(),
                Job {
                    generation: job.generation,
                    repo: Some(repo),
                    stage: job.stage.clone(),
                    log: job.log.clone(),
                    omitted_log_lines: job.omitted_log_lines,
                    failed: true,
                    stopped: job.stopped,
                    ..Job::default()
                },
            )
        };
        let (repo, job) = kept;
        self.builds
            .0
            .insert(ProjectBuilds::key(&repo), Arc::new(Mutex::new(job)));
    }

    /// None while the job still runs.
    fn bulk_outcome(&self, kind: BulkKind, repo: &str, generation: u64) -> Option<Outcome> {
        let job = if kind.shares_job() {
            &self.job
        } else {
            self.builds.get(repo)?
        };
        let job = job.lock().unwrap();
        if job.generation != generation {
            // Another job took its place: how it ended is no longer known.
            return Some(Outcome::Failed);
        }
        if job.running {
            return None;
        }
        Some(match (job.stopped, job.failed) {
            (true, _) => Outcome::Stopped,
            (_, true) => Outcome::Failed,
            _ => Outcome::Done,
        })
    }

    /// The single project's own action, with its own checks.
    fn start_bulk_item(&mut self, kind: BulkKind, repo: &str) -> Result<(), String> {
        let p = self.project(repo)?;
        let installed = self.installed_on_disk(&p) && p.local_exe.is_none();
        let repo = repo.to_owned();
        let action = match kind {
            BulkKind::Install if self.installed_on_disk(&p) => {
                return Err(msg_str!("It is already installed.").into());
            }
            BulkKind::Install if !p.is_git() => {
                return Err(msg_str!("It is not installed by VILauncher.").into());
            }
            // Asked once per project before its first install (the confirmation lists them).
            BulkKind::Install if !p.custom && !self.saved.trusted.contains(&p.repo) => {
                return Err(msg_str!("It was not marked as trusted.").into());
            }
            BulkKind::Install => Action::Install { repo },
            _ if !installed => {
                return Err(msg_str!("It is not installed by VILauncher.").into());
            }
            BulkKind::Update if self.update_for(&p).is_none() => {
                return Err(msg_str!("There is no update for it.").into());
            }
            BulkKind::Update => Action::Install { repo },
            BulkKind::Warm if p.runs_standalone() => {
                return Err(msg_str!("It has no shaders to warm up.").into());
            }
            BulkKind::Warm if !self.files_ok() => {
                return Err(msg_str!("Choose the folder with your game files first.").into());
            }
            BulkKind::Warm => Action::Warm { repo },
            BulkKind::Uninstall => Action::Uninstall { repo },
        };
        self.act(action).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bulk(repos: &[&str]) -> Bulk {
        Bulk::new(
            BulkKind::Update,
            repos.iter().map(|r| r.to_string()).collect(),
        )
        .unwrap()
    }

    fn take(bulk: &mut Bulk, outcome: Outcome) {
        let repo = bulk.waiting.pop_front().unwrap();
        bulk.current = Some((repo, 1));
        assert!(bulk.running());
        bulk.record(outcome);
    }

    #[test]
    fn repeated_projects_are_queued_once() {
        let b = bulk(&["a/One", "b/two", "A/one"]);
        assert_eq!((b.total, b.waiting.len()), (2, 2));
        assert!(Bulk::new(BulkKind::Warm, Vec::new()).is_none());
    }

    #[test]
    fn a_failure_does_not_stop_the_others() {
        let mut b = bulk(&["a/a", "b/b", "c/c"]);
        take(&mut b, Outcome::Done);
        take(&mut b, Outcome::Failed);
        take(&mut b, Outcome::Done);
        assert!(!b.running());
        assert_eq!(b.done, 2);
        assert_eq!(b.failed.len(), 1);
        assert_eq!(b.failed[0].repo, "b/b");
    }

    #[test]
    fn stopping_one_drops_the_rest() {
        let mut b = bulk(&["a/a", "b/b", "c/c"]);
        take(&mut b, Outcome::Done);
        take(&mut b, Outcome::Stopped);
        assert!(!b.running());
        assert_eq!((b.done, b.failed.len(), b.total), (1, 0, 3));
    }

    fn app() -> App {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        app.saved.custom = ["x/one", "x/two"]
            .into_iter()
            .map(|repo| Project {
                repo: format!("vilauncher-bulk-test-{}/{repo}", std::process::id()),
                ..test_project()
            })
            .collect();
        app
    }

    #[test]
    fn projects_that_cannot_be_done_are_noted_and_nothing_starts() {
        let mut app = app();
        let repos: Vec<String> = app.saved.custom.iter().map(|p| p.repo.clone()).collect();
        assert!(app
            .start_bulk(BulkKind::Uninstall, vec!["no/such".into()])
            .is_err());
        assert!(app.start_bulk(BulkKind::Uninstall, Vec::new()).is_err());
        // Nothing is installed, so nothing may run: no uninstall, no build.
        for kind in [BulkKind::Uninstall, BulkKind::Update, BulkKind::Warm] {
            app.start_bulk(kind, repos.clone()).unwrap();
            let bulk = app.bulk.as_ref().unwrap();
            assert!(!bulk.running());
            assert_eq!((bulk.done, bulk.failed.len()), (0, 2));
            assert!(bulk.failed.iter().all(|f| f.reason.is_some()));
        }
        assert_eq!(app.next_generation, 0);
        app.stop_bulk();
        assert!(app.bulk.is_none());
    }

    #[test]
    fn an_untrusted_listed_project_is_not_installed() {
        let mut app = app();
        let listed = Project {
            custom: false,
            ..app.saved.custom.remove(0)
        };
        *app.projects.lock().unwrap() = Some(Ok(vec![listed.clone()]));
        app.start_bulk(BulkKind::Install, vec![listed.repo.clone()])
            .unwrap();
        let bulk = app.bulk.as_ref().unwrap();
        assert_eq!(bulk.failed.len(), 1);
        assert_eq!(
            bulk.failed[0].reason.as_deref(),
            Some(msg_str!("It was not marked as trusted."))
        );
        assert_eq!(app.next_generation, 0);
    }

    #[test]
    fn the_queue_waits_for_the_running_job() {
        let mut app = app();
        let repos: Vec<String> = app.saved.custom.iter().map(|p| p.repo.clone()).collect();
        app.job.lock().unwrap().running = true;
        app.start_bulk(BulkKind::Uninstall, repos.clone()).unwrap();
        assert_eq!(app.bulk.as_ref().unwrap().waiting.len(), 2);
        assert!(app.start_bulk(BulkKind::Uninstall, repos).is_err());
        // Cancelled while waiting: nothing is left to run when the other job ends.
        app.stop_bulk();
        app.job.lock().unwrap().running = false;
        app.advance_bulk();
        let bulk = app.bulk.as_ref().unwrap();
        assert!(!bulk.running());
        assert!(bulk.failed.is_empty());
    }

    #[test]
    fn a_failed_shared_job_keeps_its_log_for_its_project() {
        let mut app = app();
        let repo = app.saved.custom[0].repo.clone();
        {
            let mut job = app.job.lock().unwrap();
            job.repo = Some(repo.clone());
            job.failed = true;
            job.log = vec!["ERROR: the warm-up failed".into()];
        }
        app.keep_failed_shared_job();
        // Its next start would reset the shared job; the project's own log stays.
        *app.job.lock().unwrap() = Job::default();
        assert_eq!(
            app.project_log_from(Some(&repo), 0).lines,
            ["ERROR: the warm-up failed"]
        );
        // A job that did not fail is not kept.
        let other = app.saved.custom[1].repo.clone();
        app.job.lock().unwrap().repo = Some(other.clone());
        app.keep_failed_shared_job();
        assert!(app.builds.get(&other).is_none());
    }

    #[test]
    fn results_of_an_ended_job_are_taken_before_the_next_start() {
        let mut app = app();
        let gone = app.saved.custom[1].repo.clone();
        app.bulk = Bulk::new(BulkKind::Uninstall, vec![app.saved.custom[0].repo.clone()]);
        // A minimised window asks for no snapshot: the timer's call still drops the build.
        app.job.lock().unwrap().removed_archive = Some(gone.clone());
        app.advance_bulk();
        assert!(app.saved.custom.iter().all(|p| p.repo != gone));
    }
}
