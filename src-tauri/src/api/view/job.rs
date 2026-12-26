// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The job's view: its stage, the bulk queue, and the log.

use crate::app::App;
use crate::app::Job;
use crate::core::i18n::{localize, localize_opt};
use crate::play::online_play::{Going, OnlinePlaying};
use serde::Serialize;

/// The queue of the same job for several projects (bulk.rs).
#[derive(Serialize)]
pub(crate) struct BulkView {
    kind: crate::app::bulk::BulkKind,
    running: bool,
    total: usize,
    done: usize,
    /// The projects still waiting, in the order they start.
    waiting: Vec<String>,
    /// The project at work.
    current: Option<String>,
    failed: Vec<BulkFailureView>,
}

#[derive(Serialize)]
pub(crate) struct BulkFailureView {
    repo: String,
    /// Why it was not started, translated; none: its job failed, see its log.
    reason: Option<String>,
}

impl From<&crate::app::bulk::Bulk> for BulkView {
    fn from(bulk: &crate::app::bulk::Bulk) -> Self {
        Self {
            kind: bulk.kind_now(),
            running: bulk.running(),
            total: bulk.total,
            done: bulk.done,
            waiting: bulk.waiting.iter().map(|item| item.repo.clone()).collect(),
            current: bulk.current.as_ref().map(|(item, _)| item.repo.clone()),
            failed: bulk
                .failed
                .iter()
                .map(|failure| BulkFailureView {
                    repo: failure.repo.clone(),
                    reason: localize_opt(failure.reason.as_deref()),
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct JobView {
    running: bool,
    generation: u64,
    repo: Option<String>,
    /// What the job is doing, for the player (translated).
    stage: String,
    /// The stage as a fixed word the window can act on (see `stage_kind`).
    stage_kind: &'static str,
    failed: bool,
    stoppable: bool,
    /// How far the stage is, while the job runs, when its tools say (progress.rs).
    progress: Option<crate::job::progress::Progress>,
    log_lines: usize,
    import_error: Option<String>,
    /// The session of the game that plays, as far as it got.
    session: Option<crate::bench::play_stats::SoFar>,
    /// The join waits for the player's answer about the server's files and what it wants to be allowed
    /// (online/join_prompt.rs): the dialog the window shows, above everything, until answered.
    join_prompt: Option<crate::online::join_prompt::PromptView>,
}

impl From<&Job> for JobView {
    fn from(job: &Job) -> Self {
        Self {
            running: job.state.running,
            generation: job.state.generation,
            repo: job.state.repo.clone(),
            stage: localize(&job.state.stage),
            stage_kind: if job.state.failed && !job.state.stage.starts_with("Update failed:") {
                "failed"
            } else if job.state.running && job.play.online.is_some() {
                // A switch's stages are the game's play too.
                "playing"
            } else {
                stage_kind(&job.state.stage)
            },
            failed: job.state.failed,
            stoppable: job.state.running && job.process.stoppable,
            progress: job
                .state
                .running
                .then(|| job.state.progress.view())
                .flatten(),
            log_lines: job.state.omitted_log_lines + job.state.log.len(),
            import_error: localize_opt(job.import_error().map(String::as_str)),
            session: (job.play.session.as_ref())
                .filter(|_| job.state.running)
                .map(|session| session.so_far()),
            join_prompt: crate::online::join_prompt::current(),
        }
    }
}

/// The game playing on a server: which one, and where it goes, another or single player
/// (`api/actions/switch.rs`). Back in single player it is of no server: no address, and no name.
#[derive(Serialize)]
pub(crate) struct PlayView {
    /// The server's id (the portal's, or `local-<world>` for one on this PC that names none).
    server_id: String,
    /// Its address (`host:port`).
    address: String,
    name: String,
    /// The server runs on this PC.
    local: bool,
    /// How the game is connected to that server now; none in single player.
    connection: Option<crate::online::connection::Connection>,
    /// The name of the server a switch goes to, while one is under way.
    switching_to: Option<String>,
    /// The game goes back to single player.
    leaving: bool,
    /// The game has covered its screen for that switch: nothing over it is of use any more.
    covered: bool,
    /// A Join of another server switches the game there now.
    can_switch: bool,
    /// Why the last switch was refused (translated), with its number so the window says each
    /// once; the game stayed where it is.
    switch_error: Option<SwitchErrorView>,
    /// What is known of a game another launcher started, with ROME VI in it as a mod; none for one
    /// this launcher started.
    attached: Option<crate::online::attached::View>,
}

#[derive(Serialize)]
pub(crate) struct SwitchErrorView {
    id: u64,
    text: String,
}

impl PlayView {
    /// The view of the job's online game, while one plays.
    pub(crate) fn of(job: &Job) -> Option<Self> {
        let online = job.play.online.as_ref().filter(|_| job.state.running)?;
        Some(Self::of_game(online))
    }

    /// The view of the game another launcher started.
    pub(crate) fn of_attached(online: &OnlinePlaying) -> Self {
        Self {
            attached: crate::online::attached::view(),
            ..Self::of_game(online)
        }
    }

    fn of_game(online: &OnlinePlaying) -> Self {
        if online.left {
            return Self::from_single_player(online);
        }
        let host = online
            .server
            .address
            .rsplit_once(':')
            .map_or("", |(host, _)| host);
        let local = host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
        Self {
            server_id: online.server.id.clone(),
            address: online.server.address.clone(),
            name: online.server.name.clone(),
            local,
            connection: online.control.connection(),
            ..Self::from_single_player(online)
        }
    }

    /// Of no server, with where the game goes.
    fn from_single_player(online: &OnlinePlaying) -> Self {
        Self {
            server_id: String::new(),
            address: String::new(),
            name: String::new(),
            local: false,
            connection: None,
            switching_to: match &online.going {
                Some(Going::To(to)) => Some(to.name.clone()),
                Some(Going::Home) | None => None,
            },
            leaving: matches!(online.going, Some(Going::Home)),
            covered: (online.control.switch_now().0).is_some_and(|switch| switch.stage.is_some()),
            can_switch: online.going.is_none(),
            switch_error: online
                .switch_error
                .as_ref()
                .map(|(id, text)| SwitchErrorView {
                    id: *id,
                    text: localize(text),
                }),
            attached: None,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct LogView {
    /// The number of the first line given, counting lines dropped from the buffer.
    pub(crate) from: usize,
    pub(crate) lines: Vec<String>,
    pub(crate) omitted: usize,
}

/// What a job's stage (as the launcher writes it, in English) is about, as a
/// fixed word: the window acts on it ("playing" shows Stop) and shortens it
/// ("building") without reading the stage's own words.
pub(crate) fn stage_kind(stage: &str) -> &'static str {
    match stage {
        "" => "none",
        "Playing" => "playing",
        text if text.starts_with("Update failed:") => "update_failed",
        text if text.starts_with("Downloading") => "downloading",
        text if text.starts_with("Building") => "building",
        text if text.starts_with("Warming")
            || text.starts_with("Preparing the game's shaders")
            || text.starts_with("Preparing the pipelines of earlier runs") =>
        {
            "warming"
        }
        text if text.starts_with("Installing tools") => "installing_tools",
        text if text.starts_with("Uninstalling") => "uninstalling",
        text if text.starts_with("Moving") => "moving",
        text if text.starts_with("Extracting") => "importing",
        text if text.starts_with("Checking") => "checking",
        "Waiting for the other build to finish" => "queued",
        _ => "other",
    }
}

#[test]
pub(crate) fn shader_preparation_uses_the_compact_stage_without_changing_the_detail() {
    for detail in [
        "Preparing the game's shaders for this build (once per build)",
        "Preparing the game's shaders (the first time takes minutes)",
        "Preparing the game's shaders and pipelines (the first time can take long)",
        "Preparing the pipelines of earlier runs (only new ones)",
        "Warming up shaders and pipelines (this can take hours)",
        "Warming up shaders (the first time takes minutes)",
    ] {
        let job = Job {
            state: crate::job::JobState {
                stage: detail.into(),
                ..Default::default()
            },
            ..Job::default()
        };
        let view = JobView::from(&job);
        assert_eq!(view.stage_kind, "warming");
        assert_eq!(view.stage, crate::core::i18n::localize(detail));
        assert_eq!(job.state.stage, detail);
    }
    assert_eq!(stage_kind("Playing"), "playing");
    assert_eq!(stage_kind("Unexpected diagnostic"), "other");
}

#[test]
pub(crate) fn failed_jobs_have_compact_kinds_but_keep_their_detail_and_running_state() {
    for (detail, kind) in [
        (
            "Update failed: the old version is still installed (see the log)",
            "update_failed",
        ),
        ("Install failed (see the log)", "failed"),
        ("Warm-up failed (see the log)", "failed"),
        ("An unexpected failure with diagnostic details", "failed"),
    ] {
        for running in [false, true] {
            let job = Job {
                state: crate::job::JobState {
                    stage: detail.into(),
                    failed: true,
                    running,
                    ..Default::default()
                },
                ..Job::default()
            };
            let view = JobView::from(&job);
            assert_eq!(view.stage_kind, kind);
            assert_eq!(view.stage, crate::core::i18n::localize(detail));
            assert!(view.failed);
            assert_eq!(view.running, running);
            assert_eq!(job.state.stage, detail);
        }
    }
}

impl App {
    /// The log from line `from` on (lines dropped from the buffer are skipped).
    pub(crate) fn log_from(&self, from: usize) -> LogView {
        self.project_log_from(None, from)
    }

    pub(crate) fn project_log_from(&self, repo: Option<&str>, from: usize) -> LogView {
        let job = match repo {
            Some(repo) => self.project_job(repo),
            None => Some(&self.jobs.job),
        };
        let Some(job) = job else {
            return LogView {
                from: 0,
                lines: Vec::new(),
                omitted: 0,
            };
        };
        let locked = job.lock().unwrap();
        let start = from.max(locked.state.omitted_log_lines);
        let skip = start - locked.state.omitted_log_lines;
        LogView {
            from: start,
            lines: locked.state.log.iter().skip(skip).cloned().collect(),
            omitted: locked.state.omitted_log_lines,
        }
    }

    pub(crate) fn whole_log(&self, repo: Option<&str>) -> String {
        match repo {
            Some(repo) => self.project_job(repo),
            None => Some(&self.jobs.job),
        }
        .map(|job| job.lock().unwrap().state.log.join("\n"))
        .unwrap_or_default()
    }
}
