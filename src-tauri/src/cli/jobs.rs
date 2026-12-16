// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Jobs from the command line: install, update, play, fix, dev-run and the harness run.

use crate::api::actions::DeveloperAction;
use crate::api::actions::FixAction;
use crate::api::actions::InstallAction;
use crate::api::actions::PlayAction;
use crate::api::{Action, Outcome, SaveChoice};
use crate::app::App;
use crate::cli::fail;
use crate::cli::find_project;
use crate::cli::job_precheck;
use crate::cli::out;
use crate::cli::play_next;
use crate::cli::wait_snapshot;
use crate::cli::JobKind;
use crate::cli::PlayNext;
use crate::cli::FAILURE;
use crate::cli::OK;
use crate::cli::REFUSED;
use crate::cli::VERDICT_FAIL;
use serde_json::{json, Value};
use std::io::Write;
use std::time::Duration;

/// How often a running job's log and stage are read.
const JOB_POLL: Duration = Duration::from_millis(200);
/// How many of a job's last log lines its JSON answer carries.
const JOB_LOG_TAIL: usize = 400;
/// How many of a harness run's last log lines its JSON answer carries.
const HARNESS_LOG_TAIL: usize = 200;

/// Starts a job, prints its log as it comes, and ends with its stage.
pub(crate) fn run_job(
    app: &mut App,
    kind: JobKind,
    repo: &str,
    json: bool,
    private: &[String],
) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, repo) else {
        return fail(REFUSED, &format!("no project {repo} in the list"), json);
    };
    let repo = project["repo"].as_str().unwrap_or(repo).to_string();
    if snap["notice_accepted"] != true {
        return fail(
            REFUSED,
            "The legal notice was not accepted yet. Open ROME VI once and accept it.",
            json,
        );
    }
    let trusted: Vec<String> = snap["settings"]["trusted"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect();
    if let Err(reason) = job_precheck(kind, project, &trusted) {
        return fail(REFUSED, &reason, json);
    }
    if app.job_running().0 {
        return fail(REFUSED, "Wait for the current job to finish.", json);
    }
    let started = match kind {
        JobKind::Install | JobKind::Update => app.act(Action::Install(InstallAction::Install {
            repo: repo.clone(),
        })),
        JobKind::Fix => app.act(Action::Fix(FixAction::Fix { repo: repo.clone() })),
        JobKind::DevRun => app.act(Action::Developer(DeveloperAction::DevRun {
            repo: repo.clone(),
        })),
        JobKind::Play => match app.act(Action::Play(PlayAction::Play { repo: repo.clone() })) {
            Ok(Outcome::Value(answer)) => match play_next(&answer) {
                PlayNext::Started => Ok(Outcome::Value(Value::Null)),
                PlayNext::Saves => app.act(Action::Play(PlayAction::StartWithSave {
                    repo: repo.clone(),
                    choice: SaveChoice::Continue,
                })),
                PlayNext::Refuse(reason) => return fail(REFUSED, &reason, json),
            },
            other => other,
        },
    };
    if let Err(error) = started {
        return fail(REFUSED, &crate::fix::report::scrub(&error, private), json);
    }
    let mut from = 0;
    let mut log = Vec::new();
    let mut seen_running = false;
    let (stage, failed) = loop {
        let _ = app.snapshot();
        let state = app.project_job_state(&repo);
        // An install runs as one of the parallel builds; every other job is the launcher's own.
        let view = if matches!(kind, JobKind::Install | JobKind::Update) {
            app.project_log_from(Some(&repo), from)
        } else {
            app.log_from(from)
        };
        from = view.from + view.lines.len();
        for line in view.lines {
            let line = crate::fix::report::scrub(&line, private);
            if !json {
                println!("{line}");
            }
            log.push(line);
        }
        let _ = std::io::stdout().flush();
        match state {
            Some((true, _, _)) => seen_running = true,
            Some((false, stage, failed)) => break (stage, failed),
            // Not started (another job held the launcher): nothing ran.
            None if !seen_running => break (String::new(), true),
            None => break (String::new(), false),
        }
        std::thread::sleep(JOB_POLL);
    };
    let _ = app.snapshot();
    crate::settings::store::save(&app.settings.saved, &mut String::new());
    let stage = crate::fix::report::scrub(&stage, private);
    let failed = failed || stage.to_ascii_lowercase().contains("fail");
    if json {
        let keep = log.len().saturating_sub(JOB_LOG_TAIL);
        out(
            true,
            json!({
                "ok": !failed,
                "command": kind.word(),
                "repo": repo,
                "stage": stage,
                "failed": failed,
                "log": &log[keep..],
            }),
            Vec::new(),
            private,
        );
    } else {
        println!("STAGE: {stage}");
    }
    if failed {
        FAILURE
    } else {
        OK
    }
}

/// One test harness run: started like dev-run, followed until it ends, then its verdict.
/// Exit 0 pass, 4 fail, 3 error (or no verdict).
pub(crate) fn run_harness(
    app: &mut App,
    repo: &str,
    scenario: Option<String>,
    minutes: Option<u32>,
    json: bool,
    private: &[String],
) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, repo) else {
        return fail(REFUSED, &format!("no project {repo} in the list"), json);
    };
    let repo = project["repo"].as_str().unwrap_or(repo).to_string();
    if snap["notice_accepted"] != true {
        return fail(
            REFUSED,
            "The legal notice was not accepted yet. Open ROME VI once and accept it.",
            json,
        );
    }
    if let Err(reason) = job_precheck(JobKind::DevRun, project, &[]) {
        return fail(REFUSED, &reason, json);
    }
    if app.job_running().0 {
        return fail(REFUSED, "Wait for the current job to finish.", json);
    }
    let started = app.act(Action::Developer(DeveloperAction::HarnessRun {
        repo: repo.clone(),
        scenario: scenario.unwrap_or_else(|| "boot".into()),
        minutes,
    }));
    if let Err(error) = started {
        return fail(REFUSED, &crate::fix::report::scrub(&error, private), json);
    }
    let mut from = 0;
    let mut log = Vec::new();
    loop {
        let _ = app.snapshot();
        let state = app.project_job_state(&repo);
        let view = app.log_from(from);
        from = view.from + view.lines.len();
        for line in view.lines {
            let line = crate::fix::report::scrub(&line, private);
            if !json {
                println!("{line}");
            }
            log.push(line);
        }
        let _ = std::io::stdout().flush();
        if !matches!(state, Some((true, _, _))) {
            break;
        }
        std::thread::sleep(JOB_POLL);
    }
    let _ = app.snapshot();
    let Some((verdict, file)) = app.harness_verdict() else {
        return fail(
            FAILURE,
            "The run ended without a verdict (see the log).",
            json,
        );
    };
    let code = match verdict.result {
        crate::dev::harness::Outcome::Pass => OK,
        crate::dev::harness::Outcome::Fail => VERDICT_FAIL,
        crate::dev::harness::Outcome::Error => FAILURE,
    };
    let file = file.map(|path| path.display().to_string());
    let mut lines = vec![format!(
        "VERDICT: {} ({}, {} s)",
        verdict.result.word().to_uppercase(),
        verdict.scenario,
        verdict.duration_s
    )];
    lines.extend(verdict.reasons.iter().map(|r| format!("  {r}")));
    if let Some(file) = &file {
        lines.push(format!("Verdict file: {file}"));
    }
    let keep = log.len().saturating_sub(HARNESS_LOG_TAIL);
    out(
        json,
        json!({
            "ok": code == OK,
            "command": "harness",
            "repo": repo,
            "result": verdict.result.word(),
            "verdict": verdict,
            "file": file,
            "log": &log[keep..],
        }),
        lines,
        private,
    );
    code
}
