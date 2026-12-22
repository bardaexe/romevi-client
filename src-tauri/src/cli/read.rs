// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The commands that need the launcher: reading its state, `set`, and the harness lists.

use crate::api::actions::DeveloperAction;
use crate::api::{Action, Outcome};
use crate::app::App;
use crate::cli::fail;
use crate::cli::new_app;
use crate::cli::on;
use crate::cli::out;
use crate::cli::run_harness;
use crate::cli::run_job;
use crate::cli::scrub_value;
use crate::cli::settings_json;
use crate::cli::Cmd;
use crate::cli::DevKey;
use crate::cli::FAILURE;
use crate::cli::OK;
use serde_json::{json, Value};
use std::time::Duration;

/// How many times a snapshot is asked for before the CLI goes on without the project list
/// (with [`SNAPSHOT_POLL`], 20 s).
const SNAPSHOT_TRIES: u32 = 80;
/// The try after which the CLI stops waiting for the PC's look (about 19 s): the last
/// second is left for the list.
const SYSTEM_LAST_TRY: u32 = 76;
/// How long the CLI waits between two snapshots.
const SNAPSHOT_POLL: Duration = Duration::from_millis(250);
/// How many of a built commit's characters the CLI shows as its version.
const SHORT_COMMIT_CHARS: usize = 10;
/// How many verdicts `harness-results` lists when not told.
const DEFAULT_VERDICTS: usize = 10;

/// A snapshot once the project list arrived (or after 20 s); with `system`, also the PC's look.
pub(crate) fn wait_snapshot(app: &mut App, system: bool) -> Value {
    let mut snapshot = Value::Null;
    for tries in 0..SNAPSHOT_TRIES {
        let ready = app.list_ready();
        snapshot = serde_json::to_value(app.snapshot()).unwrap_or(Value::Null);
        if ready && !system {
            break;
        }
        if snapshot["list"]["status"] != "loading"
            && (!system || !snapshot["system"].is_null() || tries >= SYSTEM_LAST_TRY)
        {
            break;
        }
        std::thread::sleep(SNAPSHOT_POLL);
    }
    snapshot
}

/// Every project the snapshot knows: the list's and the player's own.
pub(crate) fn all_projects(snapshot: &Value) -> Vec<&Value> {
    let list = snapshot["list"]["items"].as_array().into_iter().flatten();
    let custom = snapshot["custom"].as_array().into_iter().flatten();
    list.chain(custom).collect()
}

pub(crate) fn find_project<'a>(snapshot: &'a Value, repo: &str) -> Option<&'a Value> {
    let all = all_projects(snapshot);
    all.iter()
        .find(|project| project["repo"] == repo)
        .or_else(|| {
            all.iter().find(|project| {
                project["repo"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(repo))
            })
        })
        .copied()
}

pub(crate) fn version_of(project: &Value) -> Option<String> {
    if let Some(tag) = project["release"]["tag"].as_str() {
        return Some(tag.to_string());
    }
    project["built"]
        .as_str()
        .map(|commit| commit.chars().take(SHORT_COMMIT_CHARS).collect())
}

/// The commands that need the launcher itself.
pub(crate) fn with_app(cmd: Cmd, json: bool) -> i32 {
    let mut app = new_app();
    let private = app.private_text();
    match cmd {
        Cmd::Status => status(&mut app, json, &private),
        Cmd::Projects { installed } => projects(&mut app, installed, json, &private),
        Cmd::Project { repo } => project(&mut app, repo, json, &private),
        Cmd::Logs { repo, tail } => logs(&mut app, repo, tail, json, &private),
        Cmd::Deps { repo } => deps(&mut app, repo, json, &private),
        Cmd::Snapshot => snapshot(&mut app, json, &private),
        Cmd::Set { key, value } => set(&mut app, key, value, json, &private),
        Cmd::Job { kind, repo } => run_job(&mut app, kind, &repo, json, &private),
        Cmd::Harness {
            repo,
            scenario,
            minutes,
        } => run_harness(&mut app, &repo, scenario, minutes, json, &private),
        Cmd::HarnessList { repo } => harness_list(&mut app, repo, json, &private),
        Cmd::HarnessResults { repo, last } => harness_results(&mut app, repo, last, json, &private),
        Cmd::Help | Cmd::Version | Cmd::Settings => OK,
    }
}

pub(crate) fn yes_no(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

pub(crate) fn deps_lines(report: &Value) -> Vec<String> {
    let mut lines = vec![format!(
        "Runtime on this PC ({}):",
        report["system"].as_str().unwrap_or("unknown")
    )];
    for dep in report["deps"].as_array().into_iter().flatten() {
        let mark = if dep["found"] == true {
            "ok     "
        } else if dep["required"] == true {
            "MISSING"
        } else {
            "absent "
        };
        let detail = dep["detail"]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(|text| format!("  ({text})"))
            .unwrap_or_default();
        lines.push(format!(
            "  {mark} {}{detail}",
            dep["name"].as_str().unwrap_or_default()
        ));
    }
    if let Some(program) = report["program"].as_str() {
        lines.push(format!(
            "Program: {program} ({})",
            report["program_kind"].as_str().unwrap_or("unknown")
        ));
        for library in report["libraries"].as_array().into_iter().flatten() {
            let found = library["path"].as_str().is_some();
            lines.push(format!(
                "  {} {}",
                if found { "ok     " } else { "MISSING" },
                library["name"].as_str().unwrap_or_default()
            ));
        }
    }
    for note in report["notes"].as_array().into_iter().flatten() {
        lines.push(format!("Note: {}", note.as_str().unwrap_or_default()));
    }
    lines
}

pub(super) fn status(app: &mut App, json: bool, private: &[String]) -> i32 {
    let settings = settings_json();
    let snap = wait_snapshot(app, false);
    let projects = all_projects(&snap);
    let installed = projects.iter().filter(|p| p["installed"] == true).count();
    let (running, stage) = app.job_running();
    let job = json!({
        "running": running,
        "repo": snap["job"]["repo"],
        "stage": stage,
        "failed": snap["job"]["failed"],
        "active_builds": snap["active_builds"],
    });
    let workspace = if snap["settings"]["install_dir_custom"] == true {
        "custom"
    } else {
        "default"
    };
    let data = json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "developer_mode": on(&settings, "developer_mode") || on(&settings, "agent_access"),
        "agent_access": on(&settings, "agent_access"),
        "workspace": workspace,
        "list": snap["list"]["status"],
        "job": job,
        "projects": projects.len(),
        "installed": installed,
    });
    let lines = vec![
        format!("ROME VI {}", data["version"].as_str().unwrap_or_default()),
        format!(
            "Developer mode:  {}",
            yes_no(data["developer_mode"] == true)
        ),
        format!("Agent access:    {}", yes_no(data["agent_access"] == true)),
        format!(
            "Workspace:       {}",
            data["workspace"].as_str().unwrap_or_default()
        ),
        format!(
            "Job:             {}",
            if running {
                format!(
                    "{} ({})",
                    stage,
                    snap["job"]["repo"].as_str().unwrap_or("a build")
                )
            } else {
                "none running".into()
            }
        ),
        format!(
            "Projects:        {} ({} installed, list {})",
            projects.len(),
            installed,
            data["list"].as_str().unwrap_or("unknown")
        ),
    ];
    out(json, data, lines, private);
    OK
}

pub(super) fn projects(app: &mut App, installed: bool, json: bool, private: &[String]) -> i32 {
    let snap = wait_snapshot(app, false);
    let rows: Vec<Value> = all_projects(&snap)
        .into_iter()
        .filter(|project| !installed || project["installed"] == true)
        .map(|project| {
            json!({
                "repo": project["repo"],
                "name": project["name"],
                "installed": project["installed"],
                "version": version_of(project),
                "kind": project["kind"],
            })
        })
        .collect();
    let lines = rows
        .iter()
        .map(|row| {
            format!(
                "{:<44} {:<5} {:<12} {:<6} {}",
                row["repo"].as_str().unwrap_or_default(),
                if row["installed"] == true {
                    "yes"
                } else {
                    "no"
                },
                row["version"].as_str().unwrap_or("-"),
                row["kind"].as_str().unwrap_or_default(),
                row["name"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    out(
        json,
        json!({ "ok": true, "projects": rows }),
        lines,
        private,
    );
    OK
}

pub(super) fn project(app: &mut App, repo: String, json: bool, private: &[String]) -> i32 {
    let snap = wait_snapshot(app, false);
    let Some(project) = find_project(&snap, &repo) else {
        return fail(FAILURE, &format!("no project {repo} in the list"), json);
    };
    let mut data = json!({ "ok": true, "project": project });
    scrub_value(&mut data, private);
    if json {
        out(json, data, Vec::new(), private);
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&data["project"]).unwrap_or_default()
        );
    }
    OK
}

pub(super) fn logs(
    _app: &mut App,
    repo: String,
    tail: Option<usize>,
    json: bool,
    private: &[String],
) -> i32 {
    let lines = crate::job::log::read_tail(
        &crate::core::dirs::workspace(),
        &crate::core::text::slug(&repo),
        tail.unwrap_or(usize::MAX),
    );
    match lines {
        Some(lines) => {
            out(
                json,
                json!({ "ok": true, "repo": repo, "lines": lines }),
                lines.clone(),
                private,
            );
            OK
        }
        None => {
            out(
                json,
                json!({ "ok": true, "repo": repo, "lines": null }),
                vec![format!("No job log for {repo} yet.")],
                private,
            );
            OK
        }
    }
}

pub(super) fn deps(app: &mut App, repo: Option<String>, json: bool, private: &[String]) -> i32 {
    if repo.is_some() {
        wait_snapshot(app, false);
    }
    match app.act(Action::Developer(DeveloperAction::RuntimeDeps { repo })) {
        Ok(Outcome::Value(mut report)) => {
            if let Value::Object(map) = &mut report {
                map.insert("ok".into(), Value::Bool(true));
            }
            let lines = deps_lines(&report);
            out(json, report, lines, private);
            OK
        }
        Ok(_) => OK,
        Err(error) => fail(FAILURE, &crate::fix::report::scrub(&error, private), json),
    }
}

pub(super) fn snapshot(app: &mut App, json: bool, private: &[String]) -> i32 {
    let mut snap = wait_snapshot(app, true);
    if snap["list"]["status"] == "loading" {
        return fail(FAILURE, "the project list did not arrive in 20 s", json);
    }
    scrub_value(&mut snap, private);
    println!(
        "{}",
        serde_json::to_string_pretty(&snap).unwrap_or_default()
    );
    OK
}

pub(super) fn set(app: &mut App, key: DevKey, value: bool, json: bool, private: &[String]) -> i32 {
    let (keep, verbose, diag) = match key {
        DevKey::KeepLogHistory => (Some(value), None, None),
        DevKey::VerboseBuilds => (None, Some(value), None),
        DevKey::DiagnosticsBuilds => (None, None, Some(value)),
    };
    if let Err(error) = app.act(Action::Developer(DeveloperAction::SetDeveloper {
        developer_mode: None,
        keep_log_history: keep,
        verbose_builds: verbose,
        diagnostics_builds: diag,
        switch_in_place: None,
    })) {
        return fail(FAILURE, &error, json);
    }
    crate::settings::store::save(&app.settings.saved, &mut String::new());
    let name = match key {
        DevKey::KeepLogHistory => "keep_log_history",
        DevKey::VerboseBuilds => "verbose_builds",
        DevKey::DiagnosticsBuilds => "diagnostics_builds",
    };
    let mut data = json!({ "ok": true });
    data[name] = Value::Bool(value);
    out(json, data, vec![format!("{name} is now {value}.")], private);
    OK
}

pub(super) fn harness_list(app: &mut App, repo: String, json: bool, private: &[String]) -> i32 {
    wait_snapshot(app, false);
    match app.act(Action::Developer(DeveloperAction::HarnessScenarios {
        repo: repo.clone(),
    })) {
        Ok(Outcome::Value(mut found)) => {
            let mut lines = vec![format!("Test harness scenarios for {repo}:")];
            for scenario in found["scenarios"].as_array().into_iter().flatten() {
                lines.push(format!(
                    "  {:<16} {:<9} {:>6} s  {}",
                    scenario["name"].as_str().unwrap_or_default(),
                    scenario["source"].as_str().unwrap_or_default(),
                    scenario["timeout_s"],
                    scenario["description"].as_str().unwrap_or_default()
                ));
            }
            for problem in found["problems"].as_array().into_iter().flatten() {
                lines.push(format!("Skipped: {}", problem.as_str().unwrap_or_default()));
            }
            found["ok"] = Value::Bool(true);
            found["repo"] = Value::String(repo);
            out(json, found, lines, private);
            OK
        }
        Ok(_) => OK,
        Err(error) => fail(FAILURE, &crate::fix::report::scrub(&error, private), json),
    }
}

pub(super) fn harness_results(
    app: &mut App,
    repo: String,
    last: Option<usize>,
    json: bool,
    private: &[String],
) -> i32 {
    wait_snapshot(app, false);
    match app.act(Action::Developer(DeveloperAction::HarnessResults {
        repo: Some(repo.clone()),
        last: Some(last.unwrap_or(DEFAULT_VERDICTS)),
    })) {
        Ok(Outcome::Value(list)) => {
            let items = list.as_array().cloned().unwrap_or_default();
            let mut lines = vec![if items.is_empty() {
                format!("No test harness verdicts for {repo} yet.")
            } else {
                format!("Test harness verdicts for {repo} (newest first):")
            }];
            for verdict in &items {
                lines.push(format!(
                    "  {:<5} {:<16} {:>7} s  {}",
                    verdict["result"]
                        .as_str()
                        .unwrap_or_default()
                        .to_uppercase(),
                    verdict["scenario"].as_str().unwrap_or_default(),
                    verdict["duration_s"],
                    verdict["file"].as_str().unwrap_or_default()
                ));
            }
            out(
                json,
                json!({ "ok": true, "repo": repo, "verdicts": items }),
                lines,
                private,
            );
            OK
        }
        Ok(_) => OK,
        Err(error) => fail(FAILURE, &crate::fix::report::scrub(&error, private), json),
    }
}
